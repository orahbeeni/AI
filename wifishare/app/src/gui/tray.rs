//! The tray (menu bar on macOS): sharing state, sync state, and the everyday actions.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use wifishare::status::Status;

use super::mutagen::{AppState, count_problems};
use super::{Ws, open_manager, show_main};

static AVAILABLE: AtomicBool = AtomicBool::new(false);

struct Handles {
    sharing: MenuItem<tauri::Wry>,
    sync: MenuItem<tauri::Wry>,
    toggle: MenuItem<tauri::Wry>,
    /// Last texts shown: sharing line, sync line.
    last: Mutex<(String, String)>,
}

pub fn available() -> bool {
    AVAILABLE.load(Ordering::Relaxed)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let sharing = MenuItem::with_id(app, "sharing", "Starting…", false, None::<&str>)?;
    let sync = MenuItem::with_id(app, "sync", "Sync: reading Mutagen state…", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open wifishare", true, None::<&str>)?;
    let manager = MenuItem::with_id(app, "manager", "Open Sync manager", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Stop sharing", true, None::<&str>)?;
    let flush = MenuItem::with_id(app, "flush-all", "Sync now (flush all)", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause-all", "Pause all syncs", true, None::<&str>)?;
    let resume = MenuItem::with_id(app, "resume-all", "Resume all syncs", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit wifishare", true, None::<&str>)?;
    let sep = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[&sharing, &sync, &sep()?, &open, &manager, &sep()?, &toggle, &sep()?, &flush, &pause, &resume, &sep()?, &quit],
    )?;
    let size = 64;
    let icon = Image::new_owned(wifishare::icon::rgba(size), size, size);
    let built = TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("wifishare")
        .menu(&menu)
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|app, ev| on_menu(app, ev.id().as_ref()))
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                show_main(tray.app_handle());
            }
        })
        .build(app);
    match built {
        Ok(_) => {
            AVAILABLE.store(true, Ordering::Relaxed);
            app.manage(Handles { sharing, sync, toggle, last: Mutex::new((String::new(), String::new())) });
        }
        Err(e) => log::info!("no tray available ({e}); closing the window will quit"),
    }
    Ok(())
}

fn on_menu(app: &AppHandle, id: &str) {
    let app = app.clone();
    match id {
        "open" => show_main(&app),
        "manager" => open_manager(&app, None),
        "quit" => super::quit(app),
        "toggle" => {
            std::thread::spawn(move || {
                let ws = app.state::<Ws>();
                let running = ws.hub.snapshot().running;
                let mut engine = ws.engine.lock().unwrap();
                if running {
                    engine.stop();
                } else if let Some(mode) = ws.config().mode {
                    engine.start(mode);
                } else {
                    drop(engine);
                    show_main(&app);
                }
            });
        }
        "flush-all" | "pause-all" | "resume-all" => {
            let id = id.to_string();
            std::thread::spawn(move || {
                let st = app.state::<AppState>();
                let Ok(m) = st.mutagen() else { return };
                let args: &[&str] = match id.as_str() {
                    "flush-all" => &["sync", "flush", "--all", "--skip-wait"],
                    "pause-all" => &["sync", "pause", "--all"],
                    _ => &["sync", "resume", "--all"],
                };
                if let Err(e) = m.run(args, true) {
                    log::warn!("{id}: {e:#}");
                }
                st.wake();
            });
        }
        _ => {}
    }
}

fn tooltip(app: &AppHandle, h: &Handles) {
    let last = h.last.lock().unwrap();
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_tooltip(Some(format!("wifishare — {}\n{}", last.0, last.1)));
    }
}

/// The sharing line and the Start/Stop item.
pub fn update_ws(app: &AppHandle, st: &Status) {
    let Some(h) = app.try_state::<Handles>() else { return };
    let text = super::summary(st);
    let changed = {
        let mut last = h.last.lock().unwrap();
        let changed = last.0 != text;
        last.0 = text.clone();
        changed
    };
    if changed {
        let _ = h.sharing.set_text(&text);
        let _ = h.toggle.set_text(if st.running { "Stop sharing" } else { "Start sharing" });
        tooltip(app, &h);
    }
}

/// The sync line, from a Mutagen state snapshot.
pub fn update_sync(app: &AppHandle, snap: &Value) {
    let Some(h) = app.try_state::<Handles>() else { return };
    let daemon = snap["daemon"]["state"].as_str().unwrap_or("error");
    let sync = snap["sync"].as_array().cloned().unwrap_or_default();
    let conflicts: usize = sync.iter().map(|s| s["conflicts"].as_array().map_or(0, |a| a.len())).sum();
    let problems: usize = sync.iter().map(count_problems).sum();
    let attention = sync
        .iter()
        .filter(|s| s["lastError"].as_str().is_some_and(|e| !e.is_empty()) || s["status"].as_str().is_some_and(|x| x.starts_with("halted")))
        .count();
    let text = match daemon {
        "missing" => "Sync: Mutagen isn't installed".to_string(),
        "stopped" => "Sync: daemon stopped".to_string(),
        "versionMismatch" => "Sync: daemon needs a restart".to_string(),
        "running" => {
            let n = sync.len();
            let mut parts = vec![format!("Sync: {n} session{}", if n == 1 { "" } else { "s" })];
            if conflicts > 0 {
                parts.push(format!("{conflicts} conflict{}", if conflicts == 1 { "" } else { "s" }));
            }
            if problems > 0 {
                parts.push(format!("{problems} problem{}", if problems == 1 { "" } else { "s" }));
            }
            if attention > 0 {
                parts.push(format!("{attention} need{} attention", if attention == 1 { "s" } else { "" }));
            }
            parts.join(" · ")
        }
        _ => "Sync: can't read Mutagen's state".to_string(),
    };
    let changed = {
        let mut last = h.last.lock().unwrap();
        let changed = last.1 != text;
        last.1 = text.clone();
        changed
    };
    if changed {
        let _ = h.sync.set_text(&text);
        tooltip(app, &h);
    }
}
