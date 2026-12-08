//! Commands the wifishare pages call: settings, mode, pairing, screens, sound, shared folders.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use wifishare::autostart;
use wifishare::config::{AudioCfg, Config, Identity, Mode, Peers, PhoneCfg, Role, ShareCfg};
use wifishare::files::{Files, Pending};
use wifishare::geom::Side;
use wifishare::platform;
use wifishare::proto::DirEntry;

use super::{Res, Ws, err, view};

/// Runs engine calls (start and stop wait for the network side) on a plain thread: the engine
/// drives its own tokio runtime, which must not be entered from inside Tauri's.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Res<T> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.await.map_err(|_| "the operation stopped unexpectedly".to_string())
}

/// Applies config changes a running engine picks up live (layout, sound).
fn reload(ws: &Ws) {
    ws.hub.reload.send_modify(|v| *v += 1);
}

fn persist(ws: &Ws, cfg: &Config) -> Res<()> {
    cfg.save(&ws.paths).map_err(|e| format!("Could not save settings: {e:#}"))?;
    ws.poke();
    Ok(())
}

/// Facts about this computer and the settings file, for Settings and the first paint.
#[tauri::command]
pub fn ws_info(ws: State<Ws>) -> Value {
    let cfg = ws.config();
    let key = Identity::load_or_create(&ws.paths).map(|id| id.fingerprint()).unwrap_or_default();
    let screen = platform::screen().unwrap_or_else(|_| platform::fallback_screen());
    json!({
        "config": cfg,
        "key": key,
        "configFile": ws.paths.config_file(),
        "screen": screen,
        "autostart": autostart::is_enabled(),
        "launcherInstalled": autostart::launcher_installed(),
        "canSendAudio": wifishare::audio::can_send(),
        "hasTray": super::tray::available(),
        "os": std::env::consts::OS,
        "version": env!("CARGO_PKG_VERSION"),
        "defaultInbox": PhoneCfg::default().inbox_dir(),
        "home": dirs::home_dir(),
    })
}

#[tauri::command]
pub fn ws_status(ws: State<Ws>) -> Value {
    let peers = view::peers_json(&ws);
    view::status_json(&ws, &peers)
}

/// Saves the settings. Sharing restarts if it runs, as most settings apply on start.
#[tauri::command]
pub async fn ws_save_config(app: AppHandle, config: Config) -> Res<Config> {
    blocking(move || {
        let ws = app.state::<Ws>();
        persist(&ws, &config)?;
        let running = ws.hub.snapshot().running;
        if running && let Some(mode) = config.mode {
            ws.engine.lock().unwrap().start(mode);
        }
        ws.hub.update(|s| s.notice = Some(("Settings saved".into(), Instant::now())));
        Ok(config)
    })
    .await?
}

#[tauri::command]
pub async fn ws_set_mode(app: AppHandle, mode: Mode) -> Res<Config> {
    blocking(move || {
        let ws = app.state::<Ws>();
        let mut cfg = ws.config();
        cfg.mode = Some(mode);
        persist(&ws, &cfg)?;
        ws.engine.lock().unwrap().start(mode);
        Ok(cfg)
    })
    .await?
}

#[tauri::command]
pub async fn ws_start(app: AppHandle) -> Res<()> {
    blocking(move || {
        let ws = app.state::<Ws>();
        let mode = ws.config().mode.ok_or("Choose what this computer does first")?;
        ws.engine.lock().unwrap().start(mode);
        Ok(())
    })
    .await?
}

#[tauri::command]
pub async fn ws_stop(app: AppHandle) -> Res<()> {
    blocking(move || app.state::<Ws>().engine.lock().unwrap().stop()).await
}

/// Puts a client on another edge of this screen; applies without restarting.
#[tauri::command]
pub fn ws_move_client(ws: State<Ws>, name: String, side: Side) -> Res<Config> {
    let mut cfg = ws.config();
    cfg.set_side(&name, side);
    persist(&ws, &cfg)?;
    reload(&ws);
    log::info!("{name} is now on the {side} edge");
    Ok(cfg)
}

/// Unpairs a computer or phone.
#[tauri::command]
pub async fn ws_forget(app: AppHandle, name: String) -> Res<()> {
    blocking(move || {
        let ws = app.state::<Ws>();
        let mut peers = Peers::load(&ws.paths).map_err(err)?;
        // A server is followed, and a phone may still be connected: both need a fresh start.
        let restart = peers.peers.iter().any(|p| p.name == name && matches!(p.role, Role::Server | Role::Phone));
        peers.peers.retain(|p| p.name != name);
        peers.save(&ws.paths).map_err(err)?;
        log::info!("forgot {name}");
        if restart
            && ws.hub.snapshot().running
            && let Some(mode) = ws.config().mode
        {
            ws.engine.lock().unwrap().start(mode);
        }
        ws.poke();
        Ok(())
    })
    .await?
}

/// Starts pairing with a server; the outcome arrives as a notice in the status.
#[tauri::command]
pub async fn ws_pair(app: AppHandle, target: String) -> Res<()> {
    blocking(move || app.state::<Ws>().engine.lock().unwrap().pair(target.trim().to_string())).await
}

#[tauri::command]
pub fn ws_answer_pair(ws: State<Ws>, id: u64, accept: bool) {
    ws.hub.answer_pair(id, accept);
}

#[tauri::command]
pub fn ws_set_audio(ws: State<Ws>, audio: AudioCfg) -> Res<Config> {
    let mut cfg = ws.config();
    cfg.audio = audio;
    persist(&ws, &cfg)?;
    reload(&ws);
    Ok(cfg)
}

/// Changes which folders this computer shares (read on every request, so no restart).
#[tauri::command]
pub fn ws_set_shares(ws: State<Ws>, shares: Vec<ShareCfg>) -> Res<Config> {
    let mut cfg = ws.config();
    cfg.files.shares = shares;
    persist(&ws, &cfg)?;
    Ok(cfg)
}

#[tauri::command]
pub fn ws_set_autostart(on: bool) -> Res<bool> {
    autostart::set_enabled(on).map_err(|e| format!("Could not change the login item: {e:#}"))?;
    Ok(autostart::is_enabled())
}

#[tauri::command]
pub fn ws_install_launcher() -> Res<()> {
    autostart::install_launcher().map_err(|e| format!("Could not add the launcher: {e:#}"))
}

#[tauri::command]
pub fn ws_log() -> Vec<String> {
    wifishare::logger::recent()
}

// ---- files ----

#[derive(Serialize)]
pub struct Item {
    name: String,
    dir: bool,
    size: u64,
}

fn sorted(mut items: Vec<Item>) -> Vec<Item> {
    items.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    items
}

fn from_entries(entries: Vec<DirEntry>) -> Vec<Item> {
    sorted(entries.into_iter().map(|e| Item { name: e.name, dir: e.dir, size: e.size }).collect())
}

/// A folder on this computer (`None`: the home folder).
#[tauri::command]
pub fn ws_local_list(dir: Option<PathBuf>) -> Res<Value> {
    let dir = dir.filter(|d| !d.as_os_str().is_empty()).or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from("/"));
    let rd = std::fs::read_dir(&dir).map_err(|e| format!("Cannot open this folder: {e}"))?;
    let mut items = Vec::new();
    for e in rd.flatten() {
        let Ok(meta) = e.metadata() else { continue };
        // Follow links to see what they point at; a broken link is skipped.
        let meta = if meta.file_type().is_symlink() { std::fs::metadata(e.path()).ok() } else { Some(meta) };
        let Some(meta) = meta else { continue };
        items.push(Item { name: e.file_name().to_string_lossy().into_owned(), dir: meta.is_dir(), size: meta.len() });
    }
    Ok(json!({ "dir": dir, "parent": dir.parent(), "items": sorted(items) }))
}

#[tauri::command]
pub fn ws_local_mkdir(dir: PathBuf, name: String) -> Res<()> {
    let name = name.trim();
    if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
        return Err("That is not a folder name.".into());
    }
    std::fs::create_dir(dir.join(name)).map_err(|e| format!("Could not create the folder: {e}"))
}

fn files(ws: &Ws) -> Res<Arc<Files>> {
    ws.hub.files().ok_or_else(|| "Sharing is stopped. Start it to see the other computer's files.".to_string())
}

/// Waits for an answer from the other computer.
async fn wait<T: Send + 'static>(p: Pending<T>) -> Res<T> {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(r) = p.take() {
            return r;
        }
        if Instant::now() > deadline {
            return Err("The other computer did not answer.".into());
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

#[tauri::command]
pub async fn ws_remote_shares(app: AppHandle, peer: String) -> Res<Vec<Value>> {
    let f = files(&app.state::<Ws>())?;
    let shares = wait(f.shares(&peer)).await?;
    let mut out: Vec<Value> = shares.into_iter().map(|s| json!({ "name": s.name, "write": s.write })).collect();
    out.sort_by_key(|s| s["name"].as_str().unwrap_or_default().to_lowercase());
    Ok(out)
}

#[tauri::command]
pub async fn ws_remote_list(app: AppHandle, peer: String, share: String, path: String) -> Res<Vec<Item>> {
    let f = files(&app.state::<Ws>())?;
    Ok(from_entries(wait(f.list(&peer, &share, &path)).await?))
}

#[tauri::command]
pub async fn ws_remote_mkdir(app: AppHandle, peer: String, share: String, path: String) -> Res<()> {
    let f = files(&app.state::<Ws>())?;
    wait(f.mkdir(&peer, &share, &path)).await
}

#[tauri::command]
pub fn ws_upload(ws: State<Ws>, peer: String, share: String, dir: String, sources: Vec<PathBuf>) -> Res<()> {
    files(&ws)?.upload(&peer, &share, &dir, sources);
    ws.poke();
    Ok(())
}

#[tauri::command]
pub fn ws_download(ws: State<Ws>, peer: String, share: String, dir: String, names: Vec<String>, dest: PathBuf) -> Res<()> {
    files(&ws)?.download(&peer, &share, &dir, names, dest);
    ws.poke();
    Ok(())
}

#[tauri::command]
pub fn ws_job_cancel(ws: State<Ws>, id: usize) {
    if let Some(f) = ws.hub.files()
        && let Some(job) = f.jobs().into_iter().find(|j| Arc::as_ptr(j) as usize == id)
    {
        job.cancel();
    }
    ws.poke();
}

#[tauri::command]
pub fn ws_jobs_clear(ws: State<Ws>) {
    if let Some(f) = ws.hub.files() {
        f.clear_finished();
    }
    ws.poke();
}

#[tauri::command]
pub fn ws_open_folder(app: AppHandle, path: String) -> Res<()> {
    app.opener().open_path(&path, None::<&str>).map_err(err)
}

/// Opens a system settings page that fixes a warning (macOS Accessibility).
#[tauri::command]
pub fn ws_open_settings_url(app: AppHandle, url: String) -> Res<()> {
    if !url.starts_with("x-apple.systempreferences:") {
        return Err("not a settings link".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(err)
}

#[tauri::command]
pub fn ws_open_manager(app: AppHandle, view: Option<String>) {
    super::open_manager(&app, view.as_deref());
}

#[tauri::command]
pub fn ws_quit(app: AppHandle) {
    super::quit(app);
}
