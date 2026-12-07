//! Mutagen project files (mutagen.yml): what they define, and whether the project is running.
//!
//! `mutagen project start -f <file>` writes `<file>.lock` holding the project's identifier, and labels each session
//! it creates `io.mutagen.project=<identifier>`; that is how the GUI matches sessions to projects.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Serialize;
use serde_yaml::Value;

pub const PROJECT_LABEL: &str = "io.mutagen.project";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub path: PathBuf,
    pub exists: bool,
    /// The YAML parses.
    pub valid: bool,
    pub error: Option<String>,
    /// Names under `sync:` (without `defaults`).
    pub syncs: Vec<String>,
    /// Names under `forward:` (without `defaults`).
    pub forwards: Vec<String>,
    /// Names under `commands:`, for `mutagen project run <name>`.
    pub commands: Vec<String>,
    /// Shell commands under `beforeCreate`, `afterCreate`, `beforeTerminate`, `afterTerminate`.
    pub hooks: Vec<String>,
    /// From the lock file, when the project has been started.
    pub identifier: Option<String>,
}

pub fn lock_path(file: &Path) -> PathBuf {
    let mut s = file.as_os_str().to_owned();
    s.push(".lock");
    PathBuf::from(s)
}

/// The project identifier from `<file>.lock`, if the project is started. The lock is a small protobuf message holding
/// the identifier as its one string field; the identifier is the run of id characters after the "proj_" prefix.
pub fn read_identifier(file: &Path) -> Option<String> {
    let bytes = std::fs::read(lock_path(file)).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let start = text.find("proj_")?;
    let id: String = text[start..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    (id.len() > 5).then_some(id)
}

fn keys(v: &Value, section: &str) -> Vec<String> {
    v.get(section)
        .and_then(Value::as_mapping)
        .map(|m| {
            m.keys()
                .filter_map(|k| k.as_str().map(str::to_string))
                .filter(|k| k != "defaults")
                .collect()
        })
        .unwrap_or_default()
}

pub fn inspect(file: &Path) -> ProjectInfo {
    let mut info = ProjectInfo {
        path: file.to_path_buf(),
        exists: file.is_file(),
        valid: false,
        error: None,
        syncs: vec![],
        forwards: vec![],
        commands: vec![],
        hooks: vec![],
        identifier: read_identifier(file),
    };
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            info.error = Some(e.to_string());
            return info;
        }
    };
    match serde_yaml::from_str::<Value>(&text) {
        Ok(v) => {
            info.valid = true;
            info.syncs = keys(&v, "sync");
            info.forwards = keys(&v, "forward");
            info.commands = keys(&v, "commands");
            for h in ["beforeCreate", "afterCreate", "beforeTerminate", "afterTerminate"] {
                if let Some(list) = v.get(h).and_then(Value::as_sequence) {
                    info.hooks.extend(list.iter().filter_map(|c| c.as_str()).map(|c| format!("{h}: {c}")));
                }
            }
        }
        Err(e) => info.error = Some(e.to_string()),
    }
    info
}

/// Checks YAML before saving (a project or the global configuration).
pub fn check_yaml(text: &str) -> Result<()> {
    serde_yaml::from_str::<Value>(text).map(|_| ()).context("not valid YAML")
}

pub const PROJECT_TEMPLATE: &str = r#"# Mutagen project file. Start it with "Start" in Mutagen GUI (mutagen project start).
# Paths are relative to this file's folder.

sync:
  defaults:
    mode: two-way-safe
    ignore:
      vcs: true
      paths:
        - node_modules/
        - "*.log"
  code:
    alpha: "."
    beta: "user@example-host:~/project"

# forward:
#   web:
#     source: "tcp:localhost:8080"
#     destination: "user@example-host:tcp:localhost:8080"

# Run with "mutagen project run <name>" (or the Run buttons in the app).
# commands:
#   test: "ssh user@example-host 'cd ~/project && make test'"

# beforeCreate:
#   - "echo starting"
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sections_and_lock() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("mutagen.yml");
        std::fs::write(&f, PROJECT_TEMPLATE.replace("# commands:\n#   test:", "commands:\n  test:")).unwrap();
        let i = inspect(&f);
        assert!(i.valid, "{:?}", i.error);
        assert_eq!(i.syncs, ["code"]);
        assert_eq!(i.commands, ["test"]);
        assert!(i.identifier.is_none());
        std::fs::write(lock_path(&f), b"\n\x30proj_AbC123xyz\x12").unwrap();
        assert_eq!(read_identifier(&f).as_deref(), Some("proj_AbC123xyz"));
        std::fs::write(&f, "sync: [unclosed").unwrap();
        assert!(!inspect(&f).valid);
    }
}
