//! Running the Mutagen command line and reading its state as JSON (`--template '{{json .}}'`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use serde_json::Value;

use crate::locate::extra_bin_dirs;

/// Keeps console programs started by the GUI from flashing a console window on Windows.
pub fn hide_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// The PATH for Mutagen runs: the app's own PATH plus the usual tool folders, so a daemon started from the GUI can
/// find ssh and docker even when the desktop gave the app a short PATH (macOS Finder, Dock).
pub fn augmented_path() -> OsString {
    let mut dirs: Vec<PathBuf> =
        std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    for d in extra_bin_dirs() {
        if !dirs.contains(&d) && d.is_dir() {
            dirs.push(d);
        }
    }
    if !cfg!(windows) {
        for d in ["/usr/bin", "/bin", "/usr/sbin", "/sbin"] {
            let d = PathBuf::from(d);
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
    }
    std::env::join_paths(dirs).unwrap_or_default()
}

#[derive(Debug, Clone)]
pub struct Mutagen {
    pub exe: PathBuf,
    /// MUTAGEN_DATA_DIRECTORY, when the user runs a separate Mutagen data folder (and so a separate daemon).
    pub data_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunOutput {
    pub ok: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl RunOutput {
    /// The message to show for a failed run: Mutagen's "Error: ..." line, else the last lines of output.
    pub fn error_message(&self) -> String {
        let text = format!("{}\n{}", self.stderr, self.stdout);
        let clean = strip_progress(&text);
        if let Some(l) = clean.lines().rev().find(|l| l.trim_start().starts_with("Error:")) {
            return l.trim().trim_start_matches("Error:").trim().to_string();
        }
        let lines: Vec<&str> = clean.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let tail = &lines[lines.len().saturating_sub(3)..];
        if tail.is_empty() {
            format!("mutagen exited with code {}", self.code.map(|c| c.to_string()).unwrap_or("?".into()))
        } else {
            tail.join("\n")
        }
    }
}

/// Mutagen redraws status lines with carriage returns and pads them with spaces; keep only each line's final text.
pub fn strip_progress(s: &str) -> String {
    let s = strip_ansi(s);
    s.split('\n')
        .map(|line| line.rsplit('\r').find(|seg| !seg.trim().is_empty()).unwrap_or("").trim_end().to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            match chars.peek() {
                Some('[') => {
                    chars.next();
                    while let Some(&n) = chars.peek() {
                        chars.next();
                        if ('@'..='~').contains(&n) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    // OSC: until BEL or ESC \
                    chars.next();
                    while let Some(n) = chars.next() {
                        if n == '\u{7}' {
                            break;
                        }
                        if n == '\u{1b}' {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {
                    chars.next();
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", tag = "state", content = "message")]
pub enum DaemonState {
    Running,
    Stopped,
    /// The CLI and the running daemon are different Mutagen versions; the daemon needs a restart.
    VersionMismatch(String),
    Error(String),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub daemon: DaemonState,
    pub sync: Vec<Value>,
    pub forward: Vec<Value>,
}

impl Mutagen {
    pub fn new(exe: impl Into<PathBuf>, data_dir: Option<PathBuf>) -> Self {
        Mutagen { exe: exe.into(), data_dir }
    }

    /// A Command for `mutagen <args>` with the app's environment. `autostart: false` stops the run from starting
    /// the daemon as a side effect (state polling must not undo a "Stop daemon").
    pub fn command<I, S>(&self, args: I, autostart: bool) -> Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<std::ffi::OsStr>,
    {
        let mut cmd = Command::new(&self.exe);
        cmd.args(args);
        self.apply_env(&mut cmd);
        if !autostart {
            cmd.env("MUTAGEN_DISABLE_AUTOSTART", "1");
        }
        cmd.stdin(Stdio::null());
        hide_window(&mut cmd);
        cmd
    }

    pub fn apply_env(&self, cmd: &mut Command) {
        cmd.env("PATH", augmented_path());
        if let Some(d) = &self.data_dir {
            cmd.env("MUTAGEN_DATA_DIRECTORY", d);
        }
    }

    /// The environment, as pairs, for runs that don't go through std::process (the pseudo-terminal runner).
    pub fn env_pairs(&self, autostart: bool) -> Vec<(String, String)> {
        let mut v = vec![("PATH".to_string(), augmented_path().to_string_lossy().into_owned())];
        if let Some(d) = &self.data_dir {
            v.push(("MUTAGEN_DATA_DIRECTORY".into(), d.to_string_lossy().into_owned()));
        }
        if !autostart {
            v.push(("MUTAGEN_DISABLE_AUTOSTART".into(), "1".into()));
        }
        v
    }

    pub fn run<S: AsRef<str>>(&self, args: &[S], autostart: bool) -> Result<RunOutput> {
        let out = self
            .command(args.iter().map(|a| a.as_ref()), autostart)
            .output()
            .with_context(|| format!("couldn't run {}", self.exe.display()))?;
        Ok(RunOutput {
            ok: out.status.success(),
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }

    /// Runs and turns a failure into an error carrying Mutagen's own message.
    pub fn run_ok<S: AsRef<str>>(&self, args: &[S], autostart: bool) -> Result<RunOutput> {
        let out = self.run(args, autostart)?;
        if out.ok {
            Ok(out)
        } else {
            Err(anyhow!(out.error_message()))
        }
    }

    fn list_json(&self, kind: &str) -> Result<std::result::Result<Vec<Value>, DaemonState>> {
        let out = self.run(&[kind, "list", "--template", "{{json .}}"], false)?;
        if !out.ok {
            return Ok(Err(classify_failure(&out)));
        }
        let text = out.stdout.trim();
        if text.is_empty() {
            return Ok(Ok(Vec::new()));
        }
        let v: Value = serde_json::from_str(text).with_context(|| format!("unexpected `{kind} list` output"))?;
        Ok(Ok(match v {
            Value::Array(a) => a,
            Value::Null => Vec::new(),
            other => vec![other],
        }))
    }

    /// Daemon state plus every sync and forward session. Never starts the daemon.
    pub fn snapshot(&self) -> Snapshot {
        match self.list_json("sync") {
            Err(e) => Snapshot { daemon: DaemonState::Error(e.to_string()), sync: vec![], forward: vec![] },
            Ok(Err(state)) => Snapshot { daemon: state, sync: vec![], forward: vec![] },
            Ok(Ok(sync)) => match self.list_json("forward") {
                Ok(Ok(forward)) => Snapshot { daemon: DaemonState::Running, sync, forward },
                Ok(Err(state)) => Snapshot { daemon: state, sync, forward: vec![] },
                Err(e) => Snapshot { daemon: DaemonState::Error(e.to_string()), sync, forward: vec![] },
            },
        }
    }

    pub fn daemon_start(&self) -> Result<RunOutput> {
        self.run_ok(&["daemon", "start"], true)
    }

    pub fn daemon_stop(&self) -> Result<RunOutput> {
        self.run_ok(&["daemon", "stop"], false)
    }

    /// The Mutagen data folder in use: MUTAGEN_DATA_DIRECTORY or ~/.mutagen.
    pub fn data_folder(&self) -> PathBuf {
        self.data_dir.clone().unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".mutagen"))
    }
}

/// The global configuration file Mutagen reads for defaults: ~/.mutagen.yml (also with a custom data folder).
pub fn global_config_path() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join(".mutagen.yml")
}

fn classify_failure(out: &RunOutput) -> DaemonState {
    let msg = out.error_message();
    let lower = msg.to_lowercase();
    if lower.contains("version mismatch") || lower.contains("daemon restart recommended") {
        DaemonState::VersionMismatch(msg)
    } else if lower.contains("unable to connect to daemon") || lower.contains("is the daemon running") {
        DaemonState::Stopped
    } else {
        DaemonState::Error(msg)
    }
}

/// Quotes an argument list as one line for the user to copy into a terminal.
pub fn shell_line(exe: &Path, args: &[String]) -> String {
    let prog = if exe.file_stem().map(|s| s == "mutagen").unwrap_or(false) && on_path_is(exe) {
        "mutagen".to_string()
    } else {
        quote(&exe.to_string_lossy())
    };
    std::iter::once(prog).chain(args.iter().map(|a| quote(a))).collect::<Vec<_>>().join(" ")
}

fn on_path_is(exe: &Path) -> bool {
    let Some(p) = std::env::var_os("PATH") else { return false };
    let target = std::fs::canonicalize(exe).ok();
    std::env::split_paths(&p).any(|d| {
        let c = d.join(crate::locate::exe_name());
        c.is_file() && std::fs::canonicalize(&c).ok() == target
    })
}

pub fn quote(s: &str) -> String {
    let plain = !s.is_empty()
        && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=@,+%~".contains(c))
        && !s.starts_with('~');
    if plain {
        return s.to_string();
    }
    if cfg!(windows) {
        format!("\"{}\"", s.replace('"', "\\\""))
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_lines_collapse() {
        let s = "Creating session...          \rCreated session sync_abc\n";
        assert_eq!(strip_progress(s).trim(), "Created session sync_abc");
        let o = RunOutput {
            ok: false,
            code: Some(1),
            stdout: String::new(),
            stderr: "Connecting...\r\x1b[2KError: unable to connect to daemon: timed out\n".into(),
        };
        assert_eq!(o.error_message(), "unable to connect to daemon: timed out");
        assert_eq!(classify_failure(&o), DaemonState::Stopped);
    }

    #[test]
    fn quoting() {
        assert_eq!(quote("abc/def"), "abc/def");
        if !cfg!(windows) {
            assert_eq!(quote("a b"), "'a b'");
            assert_eq!(quote("it's"), "'it'\\''s'");
            assert_eq!(quote("{{json .}}"), "'{{json .}}'");
        }
    }
}
