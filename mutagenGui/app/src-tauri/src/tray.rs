//! The tray icon: its colour shows the overall state, its menu has the everyday actions.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde_json::Value;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::{show_main, AppState};

static AVAILABLE: AtomicBool = AtomicBool::new(false);

const ICON_OK: &[u8] = include_bytes!("../icons/tray/ok.png");
const ICON_BUSY: &[u8] = include_bytes!("../icons/tray/busy.png");
const ICON_WARN: &[u8] = include_bytes!("../icons/tray/warn.png");
const ICON_ERROR: &[u8] = include_bytes!("../icons/tray/error.png");
const ICON_OFF: &[u8] = include_bytes!("../icons/tray/off.png");

struct Handles {
    status: MenuItem<tauri::Wry>,
    daemon: MenuItem<tauri::Wry>,
    last: Mutex<(String, String)>,
}

pub fn available() -> bool {
    AVAILABLE.load(Ordering::Relaxed)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Reading Mutagen state…", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Mutagen GUI", true, None::<&str>)?;
    let new_sync = MenuItem::with_id(app, "new-sync", "New sync session…", true, None::<&str>)?;
    let flush = MenuItem::with_id(app, "flush-all", "Flush all syncs", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause-all", "Pause all syncs", true, None::<&str>)?;
    let resume = MenuItem::with_id(app, "resume-all", "Resume all syncs", true, None::<&str>)?;
    let daemon = MenuItem::with_id(app, "daemon", "Stop daemon", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Mutagen GUI", true, None::<&str>)?;
    let sep = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(app, &[&status, &sep()?, &open, &new_sync, &sep()?, &flush, &pause, &resume, &sep()?, &daemon, &sep()?, &quit])?;

    let built = TrayIconBuilder::with_id("main")
        .icon(Image::from_bytes(ICON_OFF)?)
        .tooltip("Mutagen GUI")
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
            app.manage(Handles { status, daemon, last: Mutex::new((String::new(), String::new())) });
        }
        Err(e) => eprintln!("mutagen-gui: no tray icon ({e}); closing the window will quit"),
    }
    Ok(())
}

fn on_menu(app: &AppHandle, id: &str) {
    let app = app.clone();
    match id {
        "open" => show_main(&app),
        "quit" => crate::quit(app),
        "new-sync" => {
            show_main(&app);
            let _ = app.emit("ui-command", "new-sync");
        }
        "flush-all" | "pause-all" | "resume-all" | "daemon" => {
            let id = id.to_string();
            std::thread::spawn(move || {
                let st = app.state::<AppState>();
                let Ok(m) = st.mutagen() else { return };
                let running = st.snapshot.lock().unwrap()["daemon"]["state"] == "running";
                let res = match id.as_str() {
                    "flush-all" => m.run(&["sync", "flush", "--all", "--skip-wait"], true).map(|_| ()),
                    "pause-all" => m.run(&["sync", "pause", "--all"], true).map(|_| ()),
                    "resume-all" => m.run(&["sync", "resume", "--all"], true).map(|_| ()),
                    _ if running => mutagen_gui_core::autostart::stop_daemon(&m),
                    _ => mutagen_gui_core::autostart::start_daemon(&m),
                };
                if let Err(e) = res {
                    eprintln!("mutagen-gui: {id}: {e:#}");
                }
                st.wake();
            });
        }
        _ => {}
    }
}

/// Sets the icon, tooltip and menu text from a state snapshot.
pub fn update(app: &AppHandle, snap: &Value) {
    let Some(h) = app.try_state::<Handles>() else { return };
    let daemon = snap["daemon"]["state"].as_str().unwrap_or("error");
    let sync = snap["sync"].as_array().cloned().unwrap_or_default();
    let fwd = snap["forward"].as_array().cloned().unwrap_or_default();
    let conflicts: usize = sync.iter().map(|s| s["conflicts"].as_array().map_or(0, |a| a.len())).sum();
    let problems: usize = sync.iter().map(crate::count_problems).sum();
    let errors = sync.iter().chain(fwd.iter()).filter(|s| s["lastError"].as_str().is_some_and(|e| !e.is_empty())).count();
    let halted = sync.iter().filter(|s| s["status"].as_str().is_some_and(|x| x.starts_with("halted"))).count();
    let disconnected = sync.iter().chain(fwd.iter()).filter(|s| s["status"] == "disconnected" && s["paused"] != true).count();
    let busy = sync.iter().any(|s| {
        matches!(s["status"].as_str(), Some("scanning" | "reconciling" | "staging-alpha" | "staging-beta" | "transitioning" | "saving" | "connecting-alpha" | "connecting-beta"))
    });

    let (icon, text) = match daemon {
        "missing" => ("off", "Mutagen isn't installed".to_string()),
        "stopped" => ("off", "Daemon stopped".to_string()),
        "versionMismatch" => ("error", "Daemon needs a restart (version mismatch)".to_string()),
        "running" => {
            let mut parts = vec![format!("{} sync{}", sync.len(), if sync.len() == 1 { "" } else { "s" })];
            if !fwd.is_empty() {
                parts.push(format!("{} forward{}", fwd.len(), if fwd.len() == 1 { "" } else { "s" }));
            }
            if conflicts > 0 {
                parts.push(format!("{conflicts} conflict{}", if conflicts == 1 { "" } else { "s" }));
            }
            if problems > 0 {
                parts.push(format!("{problems} problem{}", if problems == 1 { "" } else { "s" }));
            }
            if errors + halted + disconnected > 0 {
                parts.push(format!("{} need{} attention", errors + halted + disconnected, if errors + halted + disconnected == 1 { "s" } else { "" }));
            }
            let icon = if errors + halted + disconnected > 0 {
                "error"
            } else if conflicts + problems > 0 {
                "warn"
            } else if busy {
                "busy"
            } else {
                "ok"
            };
            (icon, parts.join(" · "))
        }
        _ => ("error", "Can't read Mutagen's state".to_string()),
    };

    let mut last = h.last.lock().unwrap();
    if last.0 != icon {
        if let Some(tray) = app.tray_by_id("main") {
            let bytes = match icon {
                "ok" => ICON_OK,
                "busy" => ICON_BUSY,
                "warn" => ICON_WARN,
                "error" => ICON_ERROR,
                _ => ICON_OFF,
            };
            if let Ok(img) = Image::from_bytes(bytes) {
                let _ = tray.set_icon(Some(img));
            }
        }
    }
    if last.1 != text {
        let _ = h.status.set_text(&text);
        if let Some(tray) = app.tray_by_id("main") {
            let _ = tray.set_tooltip(Some(format!("Mutagen GUI — {text}")));
        }
        let _ = h.daemon.set_text(if daemon == "running" || daemon == "versionMismatch" { "Stop daemon" } else { "Start daemon" });
        let _ = h.daemon.set_enabled(daemon != "missing");
    }
    *last = (icon.to_string(), text);
}
