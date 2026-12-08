//! The window (Tauri + the Svelte UI in ../ui), with the engine running in the same process.
//! Where a tray exists, closing the window keeps sharing running and the tray brings it back.
//!
//! Two windows: "main" (wifishare) and "mutagen" (the full Mutagen manager, opened from the Sync
//! page or the tray). Both load the same UI, which picks its layout from the window's label.

mod mutagen;
mod tray;
mod view;
mod ws;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use anyhow::Result;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use wifishare::config::{Config, Paths};
use wifishare::engine::Engine;
use wifishare::instance;
use wifishare::status::{Approval, Hub, LinkState, Status};

pub type Res<T> = std::result::Result<T, String>;

pub fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

/// What the wifishare side of the window needs.
pub struct Ws {
    pub engine: Arc<Mutex<Engine>>,
    pub hub: Arc<Hub>,
    pub paths: Paths,
    /// Set by the engine's hub on every change; the status feed waits on it.
    pub changed: Arc<(Mutex<bool>, Condvar)>,
    pub quitting: AtomicBool,
}

impl Ws {
    pub fn config(&self) -> Config {
        Config::load(&self.paths).unwrap_or_default()
    }

    pub fn poke(&self) {
        let (m, c) = &*self.changed;
        *m.lock().unwrap() = true;
        c.notify_all();
    }
}

pub fn run(paths: Paths, cfg: Config, background: bool) -> Result<()> {
    if instance::signal_existing(cfg.port) {
        log::info!("wifishare is already running; brought its window forward");
        return Ok(());
    }
    let hub = Hub::new(Approval::Gui);
    let engine = Arc::new(Mutex::new(Engine::new(paths.clone(), hub.clone())));
    if cfg.gui.start_sharing
        && let Some(mode) = cfg.mode
    {
        engine.lock().unwrap().start(mode);
    }
    let changed: Arc<(Mutex<bool>, Condvar)> = Arc::default();
    {
        let changed = changed.clone();
        hub.set_listener(Some(Arc::new(move || {
            let (m, c) = &*changed;
            *m.lock().unwrap() = true;
            c.notify_all();
        })));
    }
    let ws = Ws { engine: engine.clone(), hub, paths, changed, quitting: AtomicBool::new(false) };
    let port = cfg.port;

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .manage(ws)
        .manage(mutagen::AppState::new())
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::create(&handle)?;
            let keep = tray::available() && Config::load(&handle.state::<Ws>().paths).map(|c| c.gui.keep_running).unwrap_or(true);
            let main = main_window(&handle)?;
            if !background || !keep {
                let _ = main.show();
                if background {
                    let _ = main.minimize();
                }
            }
            // A second launch (or `wifishare` from a terminal) brings the window forward.
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            instance::listen(port, tx, (), || {});
            let h = handle.clone();
            std::thread::spawn(move || {
                while rx.recv().is_ok() {
                    show_main(&h);
                }
            });
            let h = handle.clone();
            std::thread::spawn(move || view::feed(h));
            let h = handle.clone();
            std::thread::spawn(move || mutagen::poll_loop(h));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
            {
                let app = window.app_handle();
                let ws = app.state::<Ws>();
                if ws.quitting.load(Ordering::Relaxed) {
                    return;
                }
                api.prevent_close();
                if tray::available() && ws.config().gui.keep_running {
                    let _ = window.hide();
                } else {
                    quit(app.clone());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            ws::ws_info,
            ws::ws_status,
            ws::ws_save_config,
            ws::ws_set_mode,
            ws::ws_start,
            ws::ws_stop,
            ws::ws_move_client,
            ws::ws_forget,
            ws::ws_pair,
            ws::ws_answer_pair,
            ws::ws_set_audio,
            ws::ws_set_shares,
            ws::ws_set_autostart,
            ws::ws_install_launcher,
            ws::ws_log,
            ws::ws_local_list,
            ws::ws_local_mkdir,
            ws::ws_remote_shares,
            ws::ws_remote_list,
            ws::ws_remote_mkdir,
            ws::ws_upload,
            ws::ws_download,
            ws::ws_job_cancel,
            ws::ws_jobs_clear,
            ws::ws_open_folder,
            ws::ws_open_settings_url,
            ws::ws_open_manager,
            ws::ws_quit,
            mutagen::env_info,
            mutagen::get_settings,
            mutagen::save_settings,
            mutagen::locate_all,
            mutagen::refresh,
            mutagen::last_snapshot,
            mutagen::start_job,
            mutagen::job_input,
            mutagen::job_kill,
            mutagen::run_quick,
            mutagen::preview_create,
            mutagen::create_session,
            mutagen::daemon,
            mutagen::daemon_autostart,
            mutagen::set_daemon_autostart,
            mutagen::releases,
            mutagen::install_release,
            mutagen::uninstall_managed,
            mutagen::path_status,
            mutagen::path_set,
            mutagen::resolve_conflict,
            mutagen::open_path,
            mutagen::open_url,
            mutagen::projects,
            mutagen::project_add,
            mutagen::project_remove,
            mutagen::read_text,
            mutagen::write_text,
            mutagen::check_yaml,
            mutagen::activity,
            mutagen::clear_activity,
            mutagen::quit,
        ])
        .build(tauri::generate_context!())
        .map_err(|e| anyhow::anyhow!("could not open the window: {e}"))?;

    app.run_return(|app, event| match event {
        // Closing the Mutagen window while the main one is hidden must not end the app.
        RunEvent::ExitRequested { api, code: None, .. } if !app.state::<Ws>().quitting.load(Ordering::Relaxed) => {
            api.prevent_exit();
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_main(app),
        _ => {}
    });
    engine.lock().unwrap().stop();
    Ok(())
}

fn main_window(app: &AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    if let Some(w) = app.get_webview_window("main") {
        return Ok(w);
    }
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("wifishare")
        .inner_size(1040.0, 740.0)
        .min_inner_size(780.0, 520.0)
        .visible(false)
        .build()
}

pub fn show_main(app: &AppHandle) {
    if let Ok(w) = main_window(app) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Opens (or brings forward) the Mutagen manager, on `view` if given.
pub fn open_manager(app: &AppHandle, view: Option<&str>) {
    let w = match app.get_webview_window("mutagen") {
        Some(w) => w,
        None => {
            let url = match view {
                Some(v) => format!("index.html#{v}"),
                None => "index.html".into(),
            };
            match WebviewWindowBuilder::new(app, "mutagen", WebviewUrl::App(url.into()))
                .title("Sync manager — wifishare")
                .inner_size(1240.0, 800.0)
                .min_inner_size(820.0, 520.0)
                .build()
            {
                Ok(w) => w,
                Err(e) => {
                    log::error!("could not open the Sync manager: {e}");
                    return;
                }
            }
        }
    };
    let _ = w.show();
    let _ = w.unminimize();
    let _ = w.set_focus();
    if let Some(v) = view {
        let _ = app.emit_to("mutagen", "ui-command", format!("view:{v}"));
    }
}

/// Stops sharing and ends the app.
pub fn quit(app: AppHandle) {
    app.state::<Ws>().quitting.store(true, Ordering::Relaxed);
    app.state::<mutagen::AppState>().quitting.store(true, Ordering::Relaxed);
    // Stopping hands the cursor back first, which can take a moment: not on the UI thread.
    std::thread::spawn(move || {
        app.state::<Ws>().engine.lock().unwrap().stop();
        app.exit(0);
    });
}

/// True while a window of the app is on screen (polling slows down otherwise).
pub fn any_visible(app: &AppHandle) -> bool {
    app.webview_windows().values().any(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
}

/// One line describing the state, for the tray.
pub fn summary(st: &Status) -> String {
    if !st.running {
        return "Sharing stopped".into();
    }
    match &st.link {
        LinkState::Connected { server, .. } => format!("Connected to {server}"),
        LinkState::Searching { server, .. } => format!("Looking for {server}…"),
        LinkState::Unpaired => "Not paired".into(),
        LinkState::Idle => match (st.clients.len(), &st.active) {
            (_, Some(active)) => format!("Controlling {active}"),
            (0, _) => "Waiting for computers".into(),
            (1, _) => format!("Sharing with {}", st.clients[0].name),
            (n, _) => format!("Sharing with {n} computers"),
        },
    }
}

pub fn sleep_ms(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
