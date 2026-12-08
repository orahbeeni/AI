//! Finding Mutagen on this machine: the copy this app installed, one the user picked, or one on the PATH or in a
//! usual install folder (Homebrew, Scoop, Chocolatey, /usr/local/bin ...).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::cli::hide_window;

/// The name of the agent bundle Mutagen needs (next to the binary or in ../libexec) for SSH and Docker endpoints.
pub const AGENT_BUNDLE: &str = "mutagen-agents.tar.gz";

pub fn exe_name() -> &'static str {
    if cfg!(windows) {
        "mutagen.exe"
    } else {
        "mutagen"
    }
}

/// Where this app keeps the Mutagen it installs: ~/.local/share/MutagenGUI/mutagen,
/// ~/Library/Application Support/MutagenGUI/mutagen or %LOCALAPPDATA%\MutagenGUI\mutagen.
pub fn managed_dir() -> PathBuf {
    app_data_dir().join("mutagen")
}

pub fn app_data_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("MutagenGUI")
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// Chosen by hand in the app's settings.
    Custom,
    /// Installed by this app.
    Managed,
    /// Found on the PATH.
    Path,
    /// Found in a usual install folder that is not on the PATH (GUI apps on macOS get a very short PATH).
    Common,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub path: PathBuf,
    pub source: Source,
    pub version: Option<String>,
    /// The agent bundle Mutagen will use, if there is one. Without it only local sessions work.
    pub agent_bundle: Option<PathBuf>,
}

/// Folders that commonly hold tools a desktop app's PATH may lack. Also added to the PATH of every Mutagen run, so
/// the daemon it starts can find ssh and docker.
pub fn extra_bin_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    let home = dirs::home_dir();
    if cfg!(windows) {
        if let Some(local) = dirs::data_local_dir() {
            v.push(local.join("Programs").join("Mutagen"));
            v.push(local.join("Programs").join("mutagen"));
        }
        if let Some(h) = &home {
            v.push(h.join("scoop").join("shims"));
            v.push(h.join("go").join("bin"));
        }
        v.push(PathBuf::from(r"C:\ProgramData\chocolatey\bin"));
        v.push(PathBuf::from(r"C:\Program Files\Docker\Docker\resources\bin"));
        v.push(PathBuf::from(r"C:\Windows\System32\OpenSSH"));
    } else {
        v.push(PathBuf::from("/opt/homebrew/bin"));
        v.push(PathBuf::from("/usr/local/bin"));
        v.push(PathBuf::from("/home/linuxbrew/.linuxbrew/bin"));
        if let Some(h) = &home {
            v.push(h.join(".local").join("bin"));
            v.push(h.join("go").join("bin"));
            v.push(h.join("bin"));
            v.push(h.join(".linuxbrew").join("bin"));
        }
        v.push(PathBuf::from("/Applications/Docker.app/Contents/Resources/bin"));
        v.push(PathBuf::from("/snap/bin"));
    }
    v
}

fn path_dirs() -> Vec<PathBuf> {
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default()
}

/// Every Mutagen binary found, best first: the custom choice, this app's own copy, the PATH, then usual folders.
pub fn find_all(custom: Option<&Path>) -> Vec<Found> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut consider = |p: PathBuf, source: Source| {
        if !is_file(&p) {
            return;
        }
        let key = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        if !seen.insert(key) {
            return;
        }
        out.push(Found { version: version_of(&p), agent_bundle: agent_bundle_for(&p), path: p, source });
    };
    if let Some(c) = custom {
        consider(c.to_path_buf(), Source::Custom);
    }
    consider(managed_dir().join(exe_name()), Source::Managed);
    for d in path_dirs() {
        consider(d.join(exe_name()), Source::Path);
    }
    for d in extra_bin_dirs() {
        consider(d.join(exe_name()), Source::Common);
    }
    out
}

fn is_file(p: &Path) -> bool {
    std::fs::metadata(p).map(|m| m.is_file()).unwrap_or(false)
}

/// `mutagen version`, e.g. "0.18.1".
pub fn version_of(exe: &Path) -> Option<String> {
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("version").stdin(std::process::Stdio::null());
    hide_window(&mut cmd);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!v.is_empty()).then_some(v)
}

/// Mutagen looks for its agent bundle next to the running executable, or in ../libexec when the binary sits in a
/// bin folder. The executable path may be a symlink (Homebrew), so both the link's and the target's folders count.
pub fn agent_bundle_for(exe: &Path) -> Option<PathBuf> {
    let mut exes = vec![exe.to_path_buf()];
    if let Ok(real) = std::fs::canonicalize(exe) {
        exes.push(real);
    }
    for e in exes {
        let Some(dir) = e.parent() else { continue };
        let beside = dir.join(AGENT_BUNDLE);
        if is_file(&beside) {
            return Some(beside);
        }
        if let Some(up) = dir.parent() {
            let libexec = up.join("libexec").join(AGENT_BUNDLE);
            if is_file(&libexec) {
                return Some(libexec);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_beside_and_in_libexec() {
        let t = tempfile::tempdir().unwrap();
        let bin = t.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join(exe_name());
        std::fs::write(&exe, b"").unwrap();
        assert!(agent_bundle_for(&exe).is_none());
        std::fs::create_dir_all(t.path().join("libexec")).unwrap();
        std::fs::write(t.path().join("libexec").join(AGENT_BUNDLE), b"x").unwrap();
        assert_eq!(agent_bundle_for(&exe).unwrap(), t.path().join("libexec").join(AGENT_BUNDLE));
        std::fs::write(bin.join(AGENT_BUNDLE), b"x").unwrap();
        assert_eq!(agent_bundle_for(&exe).unwrap(), bin.join(AGENT_BUNDLE));
    }
}
