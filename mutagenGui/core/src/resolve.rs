//! Conflict resolution and endpoint helpers.
//!
//! Mutagen has no "resolve" command: in the safe modes a conflict stays until one side's copy is deleted, after which
//! the other side's copy wins on the next cycle. This deletes the losing copy on a local, SSH or Docker endpoint.

use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;

use crate::cli::{augmented_path, hide_window};

/// Refuses absolute paths and ".." so a conflict path can't reach outside the session's root.
fn safe_relative(rel: &str) -> Result<PathBuf> {
    let p = Path::new(rel);
    if rel.is_empty() {
        bail!("the conflict is at the session root; resolve it by hand");
    }
    for c in p.components() {
        match c {
            Component::Normal(_) => {}
            Component::CurDir => {}
            _ => bail!("refusing unusual conflict path {rel:?}"),
        }
    }
    Ok(p.to_path_buf())
}

/// The local folder of a local endpoint, or None for a remote one.
pub fn local_root(endpoint: &Value) -> Option<PathBuf> {
    let proto = endpoint["protocol"].as_str().unwrap_or("local");
    (proto == "local").then(|| PathBuf::from(endpoint["path"].as_str().unwrap_or_default()))
}

/// Removes `rel` (file or folder) under the endpoint's root.
pub fn remove_on_endpoint(endpoint: &Value, rel: &str) -> Result<String> {
    let relp = safe_relative(rel)?;
    let proto = endpoint["protocol"].as_str().unwrap_or("local");
    let root = endpoint["path"].as_str().unwrap_or_default();
    match proto {
        "local" => {
            let target = Path::new(root).join(&relp);
            let meta = std::fs::symlink_metadata(&target).with_context(|| format!("{} isn't there", target.display()))?;
            if meta.is_dir() {
                std::fs::remove_dir_all(&target)?;
            } else {
                std::fs::remove_file(&target)?;
            }
            Ok(format!("Deleted {}", target.display()))
        }
        "ssh" => {
            let host = endpoint["host"].as_str().ok_or_else(|| anyhow!("the endpoint has no host"))?;
            let dest = match endpoint["user"].as_str() {
                Some(u) if !u.is_empty() => format!("{u}@{host}"),
                _ => host.to_string(),
            };
            let script = format!("rm -rf -- {}", remote_path(root, rel));
            let mut cmd = Command::new("ssh");
            cmd.args(["-o", "BatchMode=yes"]);
            if let Some(port) = endpoint["port"].as_u64().filter(|p| *p != 0) {
                cmd.args(["-p", &port.to_string()]);
            }
            cmd.arg("--").arg(dest).arg(script);
            run(cmd, endpoint)
        }
        "docker" => {
            let container = endpoint["host"].as_str().ok_or_else(|| anyhow!("the endpoint has no container"))?;
            let mut cmd = Command::new("docker");
            cmd.arg("exec");
            if let Some(u) = endpoint["user"].as_str().filter(|u| !u.is_empty()) {
                cmd.args(["--user", u]);
            }
            cmd.args([container, "sh", "-c", &format!("rm -rf -- {}", remote_path(root, rel))]);
            run(cmd, endpoint)
        }
        other => bail!("can't delete files on a {other} endpoint from here"),
    }
}

fn run(mut cmd: Command, endpoint: &Value) -> Result<String> {
    cmd.env("PATH", augmented_path()).stdin(Stdio::null());
    if let Some(env) = endpoint["environment"].as_object() {
        for (k, v) in env {
            if let Some(v) = v.as_str() {
                cmd.env(k, v);
            }
        }
    }
    hide_window(&mut cmd);
    let out = cmd.output().context("couldn't run the remote delete")?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok("Deleted on the remote side".into())
}

/// A POSIX-shell word for root/rel, keeping a leading "~" working (as "$HOME").
fn remote_path(root: &str, rel: &str) -> String {
    let joined = if root.is_empty() {
        rel.to_string()
    } else {
        format!("{}/{}", root.trim_end_matches('/'), rel)
    };
    let q = |s: &str| format!("'{}'", s.replace('\'', "'\\''"));
    if joined == "~" {
        "\"$HOME\"".into()
    } else if let Some(rest) = joined.strip_prefix("~/") {
        format!("\"$HOME\"/{}", q(rest))
    } else {
        q(&joined)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_delete_and_guards() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("d/sub")).unwrap();
        std::fs::write(t.path().join("f.txt"), "x").unwrap();
        let ep = serde_json::json!({"protocol": "local", "path": t.path()});
        remove_on_endpoint(&ep, "f.txt").unwrap();
        assert!(!t.path().join("f.txt").exists());
        remove_on_endpoint(&ep, "d").unwrap();
        assert!(!t.path().join("d").exists());
        assert!(remove_on_endpoint(&ep, "../x").is_err());
        assert!(remove_on_endpoint(&ep, "/etc/passwd").is_err());
        assert!(remove_on_endpoint(&ep, "").is_err());
    }

    #[test]
    fn remote_quoting() {
        assert_eq!(remote_path("~/proj", "a b.txt"), "\"$HOME\"/'proj/a b.txt'");
        assert_eq!(remote_path("/srv/x", "it's"), "'/srv/x/it'\\''s'");
        assert_eq!(remote_path("proj", "f"), "'proj/f'");
    }
}
