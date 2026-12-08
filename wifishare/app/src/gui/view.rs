//! The engine's live state as JSON for the UI ("ws-status" events), sent when it changes.
//! Times go out as Unix milliseconds so the UI can show "for 3 min" without asking again.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};

use wifishare::config::{Peers, Role, fingerprint};
use wifishare::files::{JobKind, JobState};
use wifishare::proto::Os;
use wifishare::status::{LinkState, Rtt, Status};

use super::Ws;

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// An `Instant` as Unix milliseconds. Measured from one fixed anchor, so the same instant always
/// gives the same number and an unchanged state serializes the same way.
fn at(i: &Instant) -> u64 {
    static ANCHOR: std::sync::OnceLock<(Instant, u64)> = std::sync::OnceLock::new();
    let (base, base_ms) = *ANCHOR.get_or_init(|| (Instant::now(), now_ms()));
    match i.checked_duration_since(base) {
        Some(after) => base_ms + after.as_millis() as u64,
        None => base_ms.saturating_sub(base.duration_since(*i).as_millis() as u64),
    }
}

fn rtt(r: &Rtt) -> Value {
    r.get().map_or(Value::Null, |v| json!(v))
}

pub fn os_name(os: Os) -> &'static str {
    match os {
        Os::Linux => "Linux",
        Os::MacOs => "macOS",
        Os::Windows => "Windows",
        Os::Other => "other",
        Os::Android => "Android",
    }
}

fn role(r: Role) -> &'static str {
    match r {
        Role::Server => "server",
        Role::Client => "client",
        Role::Phone => "phone",
    }
}

pub fn peers_json(ws: &Ws) -> Value {
    let peers = Peers::load(&ws.paths).map(|p| p.peers).unwrap_or_default();
    Value::Array(
        peers
            .iter()
            .map(|p| {
                let key = hex::decode(&p.key).map(|k| fingerprint(&k)).unwrap_or_default();
                json!({ "name": p.name, "key": p.key, "fingerprint": key, "role": role(p.role), "lastAddr": p.last_addr })
            })
            .collect(),
    )
}

/// Everything the window shows about the engine.
pub fn status_json(ws: &Ws, peers: &Value) -> Value {
    let st: Status = ws.hub.snapshot();
    let link = match &st.link {
        LinkState::Idle => json!({ "state": "idle" }),
        LinkState::Unpaired => json!({ "state": "unpaired" }),
        LinkState::Searching { server, since, error } => json!({ "state": "searching", "server": server, "since": at(since), "error": error }),
        LinkState::Connected { server, addr, since, rtt: r } => {
            json!({ "state": "connected", "server": server, "addr": addr.ip().to_string(), "since": at(since), "rtt": rtt(r) })
        }
    };
    let paired_keys: Vec<String> = peers.as_array().into_iter().flatten().filter_map(|p| p["key"].as_str().map(str::to_string)).collect();
    let jobs: Vec<Value> = ws
        .hub
        .files()
        .map(|f| f.jobs())
        .unwrap_or_default()
        .iter()
        .map(|j| {
            let (state, reason) = match j.state() {
                JobState::Running => ("running", None),
                JobState::Waiting(why) => ("waiting", Some(why)),
                JobState::Done => ("done", None),
                JobState::Failed(why) => ("failed", Some(why)),
                JobState::Cancelled => ("cancelled", None),
            };
            json!({
                "id": std::sync::Arc::as_ptr(j) as usize,
                "kind": if j.kind == JobKind::Download { "download" } else { "upload" },
                "peer": j.peer, "what": j.what, "place": j.place,
                "done": j.done.load(Ordering::Relaxed), "total": j.total.load(Ordering::Relaxed),
                "state": state, "reason": reason,
            })
        })
        .collect();
    json!({
        "running": st.running,
        "error": st.error,
        "warnings": st.warnings,
        "localScreen": st.local_screen,
        "capturing": st.capturing,
        "clients": st.clients.iter().map(|c| json!({
            "name": c.name, "os": os_name(c.os), "addr": c.addr.to_string(), "screen": c.screen,
            "side": c.side, "since": at(&c.since), "rtt": rtt(&c.rtt),
        })).collect::<Vec<_>>(),
        "phones": st.phones.iter().map(|p| json!({
            "name": p.name, "addr": p.addr.to_string(), "since": at(&p.since), "rtt": rtt(&p.rtt),
        })).collect::<Vec<_>>(),
        "active": st.active,
        "link": link,
        "discovered": st.discovered.iter().map(|d| {
            let key = hex::encode(&d.key);
            json!({ "name": d.name, "addr": d.addr.ip().to_string(), "paired": paired_keys.contains(&key), "key": key })
        }).collect::<Vec<_>>(),
        "clipboard": st.clipboard.as_ref().map(|c| json!({ "text": c.text, "at": at(&c.at) })),
        "transfers": st.transfers.iter().map(|t| json!({ "label": t.label, "done": t.done.load(Ordering::Relaxed), "total": t.total })).collect::<Vec<_>>(),
        "audio": st.audio.iter().map(|a| json!({
            "peer": a.peer, "sending": a.sending, "since": at(&a.since),
            "packets": a.packets.load(Ordering::Relaxed), "lost": a.lost.load(Ordering::Relaxed),
        })).collect::<Vec<_>>(),
        "notice": st.notice.as_ref().map(|(text, t)| json!({ "text": text, "at": at(t) })),
        "pairPrompts": ws.hub.pair_prompts().iter().map(|p| json!({
            "id": p.id, "peer": p.peer, "os": os_name(p.os), "addr": p.addr.to_string(), "code": p.code, "incoming": p.incoming,
        })).collect::<Vec<_>>(),
        "jobs": jobs,
        "peers": peers,
        "filesReady": ws.hub.files().is_some(),
    })
}

/// Sends "ws-status" whenever the state changes, and while something is moving, a few times a
/// second so progress bars run smoothly.
pub fn feed(app: AppHandle) {
    let mut last = String::new();
    let mut peers = Value::Null;
    let mut peers_read = Instant::now() - Duration::from_secs(60);
    loop {
        let ws = app.state::<Ws>();
        if ws.quitting.load(Ordering::Relaxed) {
            return;
        }
        if peers_read.elapsed() > Duration::from_secs(2) {
            peers = peers_json(&ws);
            peers_read = Instant::now();
        }
        let v = status_json(&ws, &peers);
        let busy = !v["transfers"].as_array().is_none_or(|a| a.is_empty())
            || v["jobs"].as_array().into_iter().flatten().any(|j| j["state"] == "running");
        let text = v.to_string();
        if text != last {
            let _ = app.emit("ws-status", &v);
            super::tray::update_ws(&app, &ws.hub.snapshot());
            last = text;
        }
        let wait = if busy { 200 } else { 1000 };
        let (m, c) = &*ws.changed.clone();
        let guard = m.lock().unwrap();
        let (mut guard, _) = c.wait_timeout_while(guard, Duration::from_millis(wait), |changed| !*changed).unwrap();
        *guard = false;
        drop(guard);
        // Let a burst of changes settle into one update.
        super::sleep_ms(40);
    }
}
