//! Mutagen GUI: the window, the tray, and the commands the Svelte UI calls.

mod tray;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mutagen_gui_core::args::{create_args, CreateSpec};
use mutagen_gui_core::cli::{global_config_path, shell_line, strip_progress, Mutagen, RunOutput, Snapshot};
use mutagen_gui_core::install::{self, PathStatus, Progress, Release};
use mutagen_gui_core::locate::{self, Found};
use mutagen_gui_core::project::{self, ProjectInfo};
use mutagen_gui_core::settings::Settings;
use mutagen_gui_core::{autostart, pty, resolve};
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

type Res<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e:#}")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    id: u64,
    time: u64,
    title: String,
    command: String,
    /// None while running.
    ok: Option<bool>,
    output: String,
}

#[derive(Default)]
struct Tracked {
    conflicts: usize,
    problems: usize,
    error: bool,
    halted: bool,
}

pub struct AppState {
    settings: Mutex<Settings>,
    mutagen: Mutex<Option<Mutagen>>,
    snapshot: Mutex<Value>,
    jobs: Mutex<HashMap<u64, pty::PtyJob>>,
    next_id: AtomicU64,
    wake: (Mutex<bool>, Condvar),
    log: Mutex<VecDeque<LogEntry>>,
    installing: AtomicBool,
    tracked: Mutex<Option<HashMap<String, Tracked>>>,
    quitting: AtomicBool,
}

impl AppState {
    fn new() -> Self {
        let settings = Settings::load();
        let mutagen = pick_mutagen(&settings);
        AppState {
            settings: Mutex::new(settings),
            mutagen: Mutex::new(mutagen),
            snapshot: Mutex::new(Value::Null),
            jobs: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            wake: (Mutex::new(false), Condvar::new()),
            log: Mutex::new(VecDeque::new()),
            installing: AtomicBool::new(false),
            tracked: Mutex::new(None),
            quitting: AtomicBool::new(false),
        }
    }

    fn mutagen(&self) -> Res<Mutagen> {
        self.mutagen.lock().unwrap().clone().ok_or_else(|| "Mutagen isn't installed (see Setup)".to_string())
    }

    fn wake(&self) {
        let (m, c) = &self.wake;
        *m.lock().unwrap() = true;
        c.notify_all();
    }

    fn id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    fn push_log(&self, app: &AppHandle, entry: LogEntry) {
        let mut log = self.log.lock().unwrap();
        if let Some(e) = log.iter_mut().find(|e| e.id == entry.id) {
            *e = entry.clone();
        } else {
            log.push_front(entry.clone());
            log.truncate(300);
        }
        let _ = app.emit("activity", entry);
    }
}

fn pick_mutagen(s: &Settings) -> Option<Mutagen> {
    let found = locate::find_all(s.mutagen_path.as_deref());
    // a hand-picked binary that has gone missing shouldn't silently become another one
    if let Some(p) = &s.mutagen_path {
        if !found.iter().any(|f| &f.path == p) {
            return None;
        }
    }
    found.into_iter().next().map(|f| Mutagen::new(f.path, s.data_dir.clone()))
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// --- state polling -----------------------------------------------------------------------------------------------

fn snapshot_value(st: &AppState) -> Value {
    let m = st.mutagen.lock().unwrap().clone();
    let v = match m {
        None => json!({ "daemon": { "state": "missing" }, "sync": [], "forward": [], "time": now_ms() }),
        Some(m) => {
            let Snapshot { daemon, sync, forward } = m.snapshot();
            json!({ "daemon": daemon, "sync": sync, "forward": forward, "time": now_ms(), "exe": m.exe })
        }
    };
    *st.snapshot.lock().unwrap() = v.clone();
    v
}

fn poll_loop(app: AppHandle) {
    loop {
        let st = app.state::<AppState>();
        if st.quitting.load(Ordering::Relaxed) {
            return;
        }
        let snap = snapshot_value(&st);
        let _ = app.emit("snapshot", &snap);
        tray::update(&app, &snap);
        notify_changes(&app, &st, &snap);
        let ms = st.settings.lock().unwrap().poll_ms.clamp(500, 60_000);
        let (m, c) = &st.wake;
        let guard = m.lock().unwrap();
        let (mut guard, _) = c.wait_timeout_while(guard, Duration::from_millis(ms), |woken| !*woken).unwrap();
        *guard = false;
    }
}

fn session_label(s: &Value) -> String {
    s["name"].as_str().filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| {
        let id = s["identifier"].as_str().unwrap_or("session");
        id.chars().take(14).collect()
    })
}

fn count_problems(s: &Value) -> usize {
    ["alpha", "beta"]
        .iter()
        .map(|side| {
            s[side]["scanProblems"].as_array().map_or(0, |a| a.len()) + s[side]["transitionProblems"].as_array().map_or(0, |a| a.len())
        })
        .sum()
}

fn notify_changes(app: &AppHandle, st: &AppState, snap: &Value) {
    let mut now: HashMap<String, Tracked> = HashMap::new();
    for s in snap["sync"].as_array().into_iter().flatten() {
        let id = s["identifier"].as_str().unwrap_or_default().to_string();
        now.insert(
            id,
            Tracked {
                conflicts: s["conflicts"].as_array().map_or(0, |a| a.len()),
                problems: count_problems(s),
                error: s["lastError"].as_str().is_some_and(|e| !e.is_empty()),
                halted: s["status"].as_str().is_some_and(|x| x.starts_with("halted")),
            },
        );
    }
    for s in snap["forward"].as_array().into_iter().flatten() {
        let id = s["identifier"].as_str().unwrap_or_default().to_string();
        now.insert(id, Tracked { error: s["lastError"].as_str().is_some_and(|e| !e.is_empty()), ..Default::default() });
    }
    let mut prev = st.tracked.lock().unwrap();
    let notify = st.settings.lock().unwrap().notify;
    if let (Some(prev), true) = (prev.as_ref(), notify) {
        let all: Vec<&Value> = snap["sync"].as_array().into_iter().flatten().chain(snap["forward"].as_array().into_iter().flatten()).collect();
        for s in all {
            let id = s["identifier"].as_str().unwrap_or_default();
            let (Some(n), p) = (now.get(id), prev.get(id)) else { continue };
            let p = p.unwrap_or(&Tracked { conflicts: 0, problems: 0, error: false, halted: false });
            let name = session_label(s);
            let msg = if n.halted && !p.halted {
                Some((format!("{name} has halted"), s["status"].as_str().unwrap_or("").replace('-', " ")))
            } else if n.conflicts > p.conflicts {
                Some((format!("Conflicts in {name}"), format!("{} file(s) changed on both sides", n.conflicts)))
            } else if n.error && !p.error {
                Some((format!("{name} reported an error"), s["lastError"].as_str().unwrap_or("").chars().take(180).collect()))
            } else if n.problems > p.problems && p.problems == 0 {
                Some((format!("Problems in {name}"), format!("{} file(s) couldn't be scanned or written", n.problems)))
            } else {
                None
            };
            if let Some((title, body)) = msg {
                let _ = app.notification().builder().title(title).body(body).show();
            }
        }
    }
    *prev = Some(now);
}

// --- commands: environment and settings ------------------------------------------------------------------------

#[tauri::command]
fn env_info(st: State<AppState>) -> Value {
    let m = st.mutagen.lock().unwrap().clone();
    json!({
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "platform": install::platform().map(|(o, a)| format!("{o}_{a}")),
        "appVersion": env!("CARGO_PKG_VERSION"),
        "managedDir": locate::managed_dir(),
        "globalConfig": global_config_path(),
        "dataFolder": m.as_ref().map(|m| m.data_folder()),
        "exe": m.as_ref().map(|m| m.exe.clone()),
        "version": m.as_ref().and_then(|m| locate::version_of(&m.exe)),
        "home": std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from),
    })
}

#[tauri::command]
fn get_settings(st: State<AppState>) -> Settings {
    st.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(app: AppHandle, st: State<AppState>, settings: Settings) -> Res<Settings> {
    settings.save().map_err(err)?;
    *st.mutagen.lock().unwrap() = pick_mutagen(&settings);
    *st.settings.lock().unwrap() = settings.clone();
    st.wake();
    let _ = app.emit("settings", &settings);
    Ok(settings)
}

#[tauri::command]
async fn locate_all(st: State<'_, AppState>) -> Res<Vec<Found>> {
    let custom = st.settings.lock().unwrap().mutagen_path.clone();
    Ok(tauri::async_runtime::spawn_blocking(move || locate::find_all(custom.as_deref())).await.map_err(err)?)
}

#[tauri::command]
async fn refresh(st: State<'_, AppState>) -> Res<Value> {
    // re-resolve too: Mutagen may have been installed or removed outside the app
    let settings = st.settings.lock().unwrap().clone();
    let found = tauri::async_runtime::spawn_blocking(move || pick_mutagen(&settings)).await.map_err(err)?;
    *st.mutagen.lock().unwrap() = found;
    st.wake();
    Ok(st.snapshot.lock().unwrap().clone())
}

#[tauri::command]
fn last_snapshot(st: State<AppState>) -> Value {
    st.snapshot.lock().unwrap().clone()
}

// --- commands: running Mutagen -----------------------------------------------------------------------------------

/// Runs `mutagen <args>` in a pseudo-terminal (so it can ask for passwords). Output arrives as "job-data" events,
/// the end as "job-exit"; the run is also kept in the activity log.
#[tauri::command]
fn start_job(app: AppHandle, st: State<AppState>, args: Vec<String>, title: String, cwd: Option<PathBuf>) -> Res<u64> {
    let m = st.mutagen()?;
    let id = st.id();
    let command = shell_line(&m.exe, &args);
    st.push_log(&app, LogEntry { id, time: now_ms(), title: title.clone(), command: command.clone(), ok: None, output: String::new() });
    let buf = Arc::new(Mutex::new(String::new()));
    let (a1, a2, b1, b2) = (app.clone(), app.clone(), buf.clone(), buf);
    let job = pty::spawn(
        &m.exe,
        &args,
        &m.env_pairs(true),
        cwd.as_deref(),
        move |data| {
            b1.lock().unwrap().push_str(&data);
            let _ = a1.emit("job-data", json!({ "id": id, "data": data }));
        },
        move |code| {
            let st = a2.state::<AppState>();
            st.jobs.lock().unwrap().remove(&id);
            let ok = code == Some(0);
            let output = strip_progress(&b2.lock().unwrap()).trim().to_string();
            st.push_log(&a2, LogEntry { id, time: now_ms(), title, command, ok: Some(ok), output: output.clone() });
            let _ = a2.emit("job-exit", json!({ "id": id, "code": code, "ok": ok, "output": output }));
            st.wake();
        },
    )
    .map_err(err)?;
    st.jobs.lock().unwrap().insert(id, job);
    Ok(id)
}

#[tauri::command]
fn job_input(st: State<AppState>, id: u64, text: String) -> Res<()> {
    let mut jobs = st.jobs.lock().unwrap();
    let job = jobs.get_mut(&id).ok_or("that command has already finished")?;
    job.write(&text).map_err(err)
}

#[tauri::command]
fn job_kill(st: State<AppState>, id: u64) -> Res<()> {
    if let Some(job) = st.jobs.lock().unwrap().get_mut(&id) {
        job.kill().map_err(err)?;
    }
    Ok(())
}

/// A quick, non-interactive run (e.g. `version`), logged.
#[tauri::command]
async fn run_quick(app: AppHandle, st: State<'_, AppState>, args: Vec<String>, title: String) -> Res<RunOutput> {
    let m = st.mutagen()?;
    let id = st.id();
    let command = shell_line(&m.exe, &args);
    let out = tauri::async_runtime::spawn_blocking(move || m.run(&args, true)).await.map_err(err)?.map_err(err)?;
    let output = strip_progress(&format!("{}{}", out.stdout, out.stderr)).trim().to_string();
    st.push_log(&app, LogEntry { id, time: now_ms(), title, command, ok: Some(out.ok), output });
    st.wake();
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    args: Vec<String>,
    line: String,
}

#[tauri::command]
fn preview_create(st: State<AppState>, spec: CreateSpec) -> Res<Preview> {
    let args = create_args(&spec).map_err(err)?;
    let exe = st.mutagen.lock().unwrap().as_ref().map(|m| m.exe.clone()).unwrap_or_else(|| PathBuf::from("mutagen"));
    Ok(Preview { line: shell_line(&exe, &args), args })
}

#[tauri::command]
fn create_session(app: AppHandle, st: State<AppState>, spec: CreateSpec) -> Res<u64> {
    let args = create_args(&spec).map_err(err)?;
    {
        let mut s = st.settings.lock().unwrap();
        s.remember_endpoint(&spec.first);
        s.remember_endpoint(&spec.second);
        let _ = s.save();
    }
    let title = format!("Create {} {}", spec.kind.word(), if spec.name.is_empty() { "session" } else { &spec.name });
    start_job(app, st, args, title, None)
}

// --- commands: daemon --------------------------------------------------------------------------------------------

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(err)?.map_err(err)
}

fn log_simple(app: &AppHandle, st: &AppState, title: &str, res: &Res<()>) {
    let id = st.id();
    let (ok, output) = match res {
        Ok(()) => (true, String::new()),
        Err(e) => (false, e.clone()),
    };
    st.push_log(app, LogEntry { id, time: now_ms(), title: title.into(), command: String::new(), ok: Some(ok), output });
}

#[tauri::command]
async fn daemon(app: AppHandle, st: State<'_, AppState>, action: String) -> Res<()> {
    let m = st.mutagen()?;
    let a = action.clone();
    let res = blocking(move || match a.as_str() {
        "start" => autostart::start_daemon(&m),
        "stop" => autostart::stop_daemon(&m),
        "restart" => {
            let _ = autostart::stop_daemon(&m);
            std::thread::sleep(Duration::from_millis(300));
            autostart::start_daemon(&m)
        }
        _ => Err(anyhow::anyhow!("unknown daemon action")),
    })
    .await;
    log_simple(&app, &st, &format!("Daemon: {action}"), &res);
    st.wake();
    res
}

#[tauri::command]
async fn daemon_autostart(st: State<'_, AppState>) -> Res<autostart::AutostartStatus> {
    let m = st.mutagen.lock().unwrap().clone();
    blocking(move || Ok(autostart::status(m.as_ref()))).await
}

#[tauri::command]
async fn set_daemon_autostart(app: AppHandle, st: State<'_, AppState>, enable: bool) -> Res<autostart::AutostartStatus> {
    let m = st.mutagen()?;
    let res = blocking(move || autostart::set(&m, enable)).await;
    log_simple(&app, &st, if enable { "Start daemon at login: on" } else { "Start daemon at login: off" }, &res.as_ref().map(|_| ()).map_err(|e| e.clone()));
    st.wake();
    res
}

#[tauri::command]
fn gui_autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn set_gui_autostart(app: AppHandle, enable: bool) -> Res<bool> {
    let l = app.autolaunch();
    if enable { l.enable() } else { l.disable() }.map_err(err)?;
    Ok(l.is_enabled().unwrap_or(false))
}

// --- commands: installing Mutagen ------------------------------------------------------------------------------

#[tauri::command]
async fn releases() -> Res<Vec<Release>> {
    blocking(install::fetch_releases).await
}

#[tauri::command]
async fn install_release(app: AppHandle, st: State<'_, AppState>, release: Release) -> Res<String> {
    if st.installing.swap(true, Ordering::SeqCst) {
        return Err("an install is already running".into());
    }
    let current = st.mutagen.lock().unwrap().clone();
    let data_dir = st.settings.lock().unwrap().data_dir.clone();
    let a = app.clone();
    let version = release.version.clone();
    let res = blocking(move || {
        let mut progress = |p: Progress| {
            let _ = a.emit("install-progress", &p);
        };
        let mut before_swap = || {
            // the daemon runs from the binary being replaced, or is a version the new CLI won't talk to
            if let Some(m) = &current {
                let _ = autostart::stop_daemon(m);
            }
            Ok(())
        };
        let exe = install::install(&release, &mut progress, &mut before_swap)?;
        let m = Mutagen::new(&exe, data_dir);
        let _ = autostart::start_daemon(&m);
        Ok(exe)
    })
    .await;
    st.installing.store(false, Ordering::SeqCst);
    log_simple(&app, &st, &format!("Install Mutagen {version}"), &res.as_ref().map(|_| ()).map_err(|e| e.clone()));
    let exe = res?;
    // use the new copy unless the user pinned another binary
    let settings = st.settings.lock().unwrap().clone();
    *st.mutagen.lock().unwrap() = pick_mutagen(&settings);
    st.wake();
    Ok(exe.display().to_string())
}

#[tauri::command]
async fn uninstall_managed(app: AppHandle, st: State<'_, AppState>) -> Res<()> {
    let managed = locate::managed_dir().join(locate::exe_name());
    let current = st.mutagen.lock().unwrap().clone();
    let res = blocking(move || {
        if let Some(m) = current.filter(|m| m.exe == managed) {
            let _ = autostart::stop_daemon(&m);
            if autostart::status(Some(&m)).enabled {
                let _ = autostart::set(&m, false);
                let _ = autostart::stop_daemon(&m);
            }
        }
        let _ = install::remove_from_path();
        install::uninstall_managed()
    })
    .await;
    log_simple(&app, &st, "Remove the app's Mutagen", &res);
    let settings = st.settings.lock().unwrap().clone();
    *st.mutagen.lock().unwrap() = pick_mutagen(&settings);
    st.wake();
    res
}

#[tauri::command]
async fn path_status() -> Res<PathStatus> {
    blocking(|| Ok(install::path_status())).await
}

#[tauri::command]
async fn path_set(st: State<'_, AppState>, add: bool) -> Res<PathStatus> {
    let exe = st.mutagen()?.exe;
    blocking(move || if add { install::add_to_path(&exe) } else { install::remove_from_path() }).await
}

// --- commands: conflicts and files ---------------------------------------------------------------------------------

#[tauri::command]
async fn resolve_conflict(app: AppHandle, st: State<'_, AppState>, session: String, root: String, keep: String) -> Res<String> {
    let snap = st.snapshot.lock().unwrap().clone();
    let s = snap["sync"]
        .as_array()
        .and_then(|a| a.iter().find(|s| s["identifier"].as_str() == Some(&session)))
        .cloned()
        .ok_or("that session is gone")?;
    let lose = match keep.as_str() {
        "alpha" => "beta",
        "beta" => "alpha",
        _ => return Err("keep must be alpha or beta".into()),
    };
    let endpoint = s[lose].clone();
    let r = root.clone();
    let res = blocking(move || resolve::remove_on_endpoint(&endpoint, &r)).await;
    log_simple(&app, &st, &format!("Resolve conflict {root}: keep {keep}"), &res.as_ref().map(|_| ()).map_err(|e| e.clone()));
    let msg = res?;
    // nudge a cycle so the kept copy propagates now
    if let Ok(m) = st.mutagen() {
        let id = session.clone();
        let _ = blocking(move || m.run(&["sync", "flush", "--skip-wait", &id], false).map(|_| ())).await;
    }
    st.wake();
    Ok(msg)
}

#[tauri::command]
fn open_path(app: AppHandle, path: String, reveal: bool) -> Res<()> {
    if reveal {
        app.opener().reveal_item_in_dir(&path).map_err(err)
    } else {
        app.opener().open_path(&path, None::<&str>).map_err(err)
    }
}

#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Res<()> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("only web links".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(err)
}

// --- commands: projects and configuration ---------------------------------------------------------------------------

#[tauri::command]
fn projects(st: State<AppState>) -> Vec<ProjectInfo> {
    st.settings.lock().unwrap().projects.iter().map(|p| project::inspect(p)).collect()
}

#[tauri::command]
fn project_add(app: AppHandle, st: State<AppState>, path: PathBuf, create: bool) -> Res<Vec<ProjectInfo>> {
    if create && !path.exists() {
        std::fs::write(&path, project::PROJECT_TEMPLATE).map_err(err)?;
    }
    if !path.is_file() {
        return Err(format!("{} isn't a file", path.display()));
    }
    let mut s = st.settings.lock().unwrap().clone();
    if !s.projects.contains(&path) {
        s.projects.push(path);
    }
    save_settings(app, st.clone(), s)?;
    Ok(projects(st))
}

#[tauri::command]
fn project_remove(app: AppHandle, st: State<AppState>, path: PathBuf) -> Res<Vec<ProjectInfo>> {
    let mut s = st.settings.lock().unwrap().clone();
    s.projects.retain(|p| p != &path);
    save_settings(app, st.clone(), s)?;
    Ok(projects(st))
}

fn editable(st: &AppState, path: &PathBuf) -> bool {
    path == &global_config_path() || st.settings.lock().unwrap().projects.contains(path)
}

#[tauri::command]
fn read_text(st: State<AppState>, path: PathBuf) -> Res<String> {
    if !editable(&st, &path) {
        return Err("not a file this app edits".into());
    }
    match std::fs::read_to_string(&path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(err(e)),
    }
}

#[tauri::command]
fn write_text(st: State<AppState>, path: PathBuf, text: String) -> Res<()> {
    if !editable(&st, &path) {
        return Err("not a file this app edits".into());
    }
    project::check_yaml(&text).map_err(|e| format!("{}: {}", e, e.root_cause()))?;
    std::fs::write(&path, text).map_err(err)
}

#[tauri::command]
fn check_yaml(text: String) -> Option<String> {
    project::check_yaml(&text).err().map(|e| e.root_cause().to_string())
}

#[tauri::command]
fn activity(st: State<AppState>) -> Vec<LogEntry> {
    st.log.lock().unwrap().iter().cloned().collect()
}

#[tauri::command]
fn clear_activity(st: State<AppState>) {
    st.log.lock().unwrap().retain(|e| e.ok.is_none());
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.state::<AppState>().quitting.store(true, Ordering::Relaxed);
    app.exit(0);
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let hidden = std::env::args().any(|a| a == "--hidden");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .manage(AppState::new())
        .setup(move |app| {
            tray::create(app.handle())?;
            if !hidden {
                show_main(app.handle());
            }
            let h = app.handle().clone();
            std::thread::spawn(move || poll_loop(h));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let st = app.state::<AppState>();
                if window.label() == "main" && st.settings.lock().unwrap().close_to_tray && !st.quitting.load(Ordering::Relaxed) && tray::available() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            env_info,
            get_settings,
            save_settings,
            locate_all,
            refresh,
            last_snapshot,
            start_job,
            job_input,
            job_kill,
            run_quick,
            preview_create,
            create_session,
            daemon,
            daemon_autostart,
            set_daemon_autostart,
            gui_autostart,
            set_gui_autostart,
            releases,
            install_release,
            uninstall_managed,
            path_status,
            path_set,
            resolve_conflict,
            open_path,
            open_url,
            projects,
            project_add,
            project_remove,
            read_text,
            write_text,
            check_yaml,
            activity,
            clear_activity,
            quit,
        ])
        .build(tauri::generate_context!())
        .expect("error while starting Mutagen GUI")
        .run(|_app, _event| {
            // macOS: clicking the Dock icon brings back a window that was closed to the tray
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                show_main(_app);
            }
        });
}
