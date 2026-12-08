//! Installing Mutagen from its GitHub releases into the app's own folder, checked against the release's SHA256SUMS,
//! and putting a `mutagen` command on the user's PATH.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[cfg(windows)]
use crate::cli::hide_window;
use crate::locate::{app_data_dir, exe_name, managed_dir, version_of, AGENT_BUNDLE};

const RELEASES_URL: &str = "https://api.github.com/repos/mutagen-io/mutagen/releases?per_page=40";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub tag: String,
    /// The tag without its leading "v".
    pub version: String,
    pub prerelease: bool,
    pub published: String,
    pub page_url: String,
    /// The archive for this computer, if the release has one.
    pub asset: Option<Asset>,
    pub sums_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// "download", "verify", "extract", "swap" or "done".
    pub phase: &'static str,
    pub done: u64,
    pub total: u64,
}

/// Mutagen's names for this OS and processor, as used in its release archives.
pub fn platform() -> Option<(&'static str, &'static str)> {
    let os = match std::env::consts::OS {
        "linux" => "linux",
        "macos" => "darwin",
        "windows" => "windows",
        "freebsd" => "freebsd",
        _ => return None,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "x86" => "386",
        "arm" => "arm",
        "riscv64" => "riscv64",
        _ => return None,
    };
    Some((os, arch))
}

fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig};
    ureq::Agent::config_builder()
        .user_agent("mutagen-gui")
        // the OS's trusted certificates, so downloads also work behind a company proxy that inspects HTTPS
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .timeout_connect(Some(Duration::from_secs(20)))
        .build()
        .into()
}

pub fn fetch_releases() -> Result<Vec<Release>> {
    let mut resp = agent()
        .get(RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
        .call()
        .context("couldn't reach GitHub to list Mutagen releases")?;
    let v: Value = resp.body_mut().with_config().limit(20 * 1024 * 1024).read_json()?;
    parse_releases(&v, platform())
}

pub fn parse_releases(v: &Value, plat: Option<(&str, &str)>) -> Result<Vec<Release>> {
    let arr = v.as_array().ok_or_else(|| anyhow!("GitHub answered with something other than a release list"))?;
    let mut out = Vec::new();
    for r in arr {
        if r["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let tag = r["tag_name"].as_str().unwrap_or_default().to_string();
        if tag.is_empty() {
            continue;
        }
        let version = tag.trim_start_matches('v').to_string();
        let assets = r["assets"].as_array().cloned().unwrap_or_default();
        let find = |name: &str| {
            assets.iter().find(|a| a["name"].as_str() == Some(name)).map(|a| Asset {
                name: name.to_string(),
                url: a["browser_download_url"].as_str().unwrap_or_default().to_string(),
                size: a["size"].as_u64().unwrap_or(0),
            })
        };
        let asset = plat.and_then(|(os, arch)| {
            let stem = format!("mutagen_{os}_{arch}_{tag}");
            if os == "windows" {
                find(&format!("{stem}.zip")).or_else(|| find(&format!("{stem}.tar.gz")))
            } else {
                find(&format!("{stem}.tar.gz"))
            }
        });
        out.push(Release {
            version,
            prerelease: r["prerelease"].as_bool().unwrap_or(false),
            published: r["published_at"].as_str().unwrap_or_default().to_string(),
            page_url: r["html_url"].as_str().unwrap_or_default().to_string(),
            sums_url: find("SHA256SUMS").map(|a| a.url),
            asset,
            tag,
        });
    }
    Ok(out)
}

/// Downloads, checks and unpacks `release` into the app's Mutagen folder. `before_swap` runs just before the old
/// copy is replaced: stop the daemon there (a running daemon holds the old binary open, and a daemon of another
/// version won't talk to the new command line). Returns the new binary's path.
pub fn install(
    release: &Release,
    progress: &mut dyn FnMut(Progress),
    before_swap: &mut dyn FnMut() -> Result<()>,
) -> Result<PathBuf> {
    let asset = release.asset.as_ref().ok_or_else(|| {
        anyhow!("Mutagen {} has no download for this computer ({} {})", release.version, std::env::consts::OS, std::env::consts::ARCH)
    })?;
    let sums_url = release.sums_url.as_ref().ok_or_else(|| anyhow!("Mutagen {} has no SHA256SUMS to check the download against", release.version))?;

    let base = app_data_dir();
    let stage = base.join("download");
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).with_context(|| format!("couldn't create {}", stage.display()))?;

    // checksums first: small, and a failure here saves a 100 MB download
    let sums = agent()
        .get(sums_url)
        .call()
        .context("couldn't download SHA256SUMS")?
        .body_mut()
        .read_to_string()?;
    let expected = expected_sum(&sums, &asset.name)
        .ok_or_else(|| anyhow!("SHA256SUMS has no line for {}", asset.name))?;

    // download, hashing as it arrives
    let archive = stage.join(&asset.name);
    let mut resp = agent().get(&asset.url).call().with_context(|| format!("couldn't download {}", asset.name))?;
    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(asset.size);
    let mut reader = resp.body_mut().with_config().limit(u64::MAX).reader();
    let mut file = fs::File::create(&archive)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    let mut last = 0u64;
    progress(Progress { phase: "download", done: 0, total });
    loop {
        let n = reader.read(&mut buf).context("the download was interrupted")?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n])?;
        done += n as u64;
        if done - last >= 512 * 1024 {
            last = done;
            progress(Progress { phase: "download", done, total });
        }
    }
    file.flush()?;
    drop(file);
    progress(Progress { phase: "verify", done, total });
    let got = hex(&hasher.finalize());
    if !got.eq_ignore_ascii_case(&expected) {
        let _ = fs::remove_dir_all(&stage);
        bail!("the download doesn't match SHA256SUMS (expected {expected}, got {got}); nothing was installed");
    }

    progress(Progress { phase: "extract", done: 0, total: 0 });
    let unpacked = stage.join("unpacked");
    fs::create_dir_all(&unpacked)?;
    extract(&archive, &unpacked)?;
    let new_exe = unpacked.join(exe_name());
    if !new_exe.is_file() {
        bail!("the archive has no {} in it", exe_name());
    }
    if !unpacked.join(AGENT_BUNDLE).is_file() {
        bail!("the archive has no {AGENT_BUNDLE} in it");
    }
    let got_version = version_of(&new_exe).ok_or_else(|| anyhow!("the downloaded mutagen doesn't run on this computer"))?;
    let _ = fs::remove_file(&archive);

    progress(Progress { phase: "swap", done: 0, total: 0 });
    before_swap()?;
    let target = managed_dir();
    let old = target.with_extension("old");
    let _ = fs::remove_dir_all(&old);
    if target.exists() {
        fs::rename(&target, &old).with_context(|| {
            format!("couldn't move the old Mutagen aside ({}); is something still using it?", target.display())
        })?;
    }
    if let Err(e) = fs::rename(&unpacked, &target) {
        if old.exists() {
            let _ = fs::rename(&old, &target);
        }
        return Err(e).with_context(|| format!("couldn't put Mutagen in {}", target.display()));
    }
    let _ = fs::remove_dir_all(&old);
    let _ = fs::remove_dir_all(&stage);
    fs::write(target.join("VERSION"), &got_version)?;
    // a PATH shim made earlier keeps pointing at the same path, so it follows the update
    progress(Progress { phase: "done", done: 0, total: 0 });
    Ok(target.join(exe_name()))
}

/// Removes the app's own copy of Mutagen (the caller stops its daemon first).
pub fn uninstall_managed() -> Result<()> {
    let dir = managed_dir();
    if dir.exists() {
        fs::remove_dir_all(&dir).with_context(|| format!("couldn't remove {}", dir.display()))?;
    }
    Ok(())
}

fn expected_sum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let mut parts = l.split_whitespace();
        let sum = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == name).then(|| sum.to_string())
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Unpacks only the two files Mutagen needs (by base name), wherever they sit in the archive.
fn extract(archive: &Path, into: &Path) -> Result<()> {
    let wanted = [exe_name(), AGENT_BUNDLE];
    let name = archive.file_name().unwrap_or_default().to_string_lossy().to_string();
    if name.ends_with(".zip") {
        let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let base = Path::new(entry.name()).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if entry.is_file() && wanted.contains(&base.as_str()) {
                let mut out = fs::File::create(into.join(&base))?;
                std::io::copy(&mut entry, &mut out)?;
            }
        }
    } else {
        let gz = flate2::read::GzDecoder::new(fs::File::open(archive)?);
        let mut tar = tar::Archive::new(gz);
        for entry in tar.entries()? {
            let mut entry = entry?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let base = entry.path()?.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if wanted.contains(&base.as_str()) {
                let mut out = fs::File::create(into.join(&base))?;
                std::io::copy(&mut entry, &mut out)?;
            }
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let exe = into.join(exe_name());
        if exe.exists() {
            fs::set_permissions(&exe, fs::Permissions::from_mode(0o755))?;
        }
    }
    Ok(())
}

// --- a `mutagen` command on the PATH --------------------------------------------------------------------------------

#[cfg(not(windows))]
const SHIM_MARK: &str = "# created by Mutagen GUI";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathStatus {
    /// Where the shim lives (Linux/macOS) or the folder added to the user PATH (Windows).
    pub location: PathBuf,
    /// The shim / PATH entry exists and points at the app's copy.
    pub installed: bool,
    /// That folder is on the PATH new terminals get.
    pub on_path: bool,
    /// Something else already sits there (not made by this app).
    pub foreign: bool,
}

#[cfg(not(windows))]
fn shim_path() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join(".local").join("bin").join("mutagen")
}

pub fn path_status() -> PathStatus {
    #[cfg(windows)]
    {
        let dir = managed_dir();
        let user_path = windows_user_path().unwrap_or_default();
        let has = std::env::split_paths(&user_path).any(|p| same_dir(&p, &dir));
        PathStatus { location: dir, installed: has, on_path: has, foreign: false }
    }
    #[cfg(not(windows))]
    {
        let shim = shim_path();
        let text = fs::read_to_string(&shim).ok();
        let ours = text.as_deref().map(|t| t.contains(SHIM_MARK)).unwrap_or(false);
        let foreign = shim.exists() && !ours;
        let dir = shim.parent().unwrap().to_path_buf();
        PathStatus { on_path: login_path_has(&dir), installed: ours, foreign, location: shim }
    }
}

#[cfg(not(windows))]
fn login_path_has(dir: &Path) -> bool {
    // the app's own PATH may come from a desktop session; ask a login shell what terminals will see
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    let out = std::process::Command::new(shell).args(["-lc", "printf %s \"$PATH\""]).stdin(std::process::Stdio::null()).output();
    let path = match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => std::env::var("PATH").unwrap_or_default(),
    };
    std::env::split_paths(&path).any(|p| same_dir(&p, dir))
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let (a, b) = (norm(a), norm(b));
    if cfg!(windows) {
        a.to_string_lossy().trim_end_matches('\\').eq_ignore_ascii_case(b.to_string_lossy().trim_end_matches('\\'))
    } else {
        a == b
    }
}

/// Puts `mutagen` on the PATH for new terminals, pointing at `exe`: a small script in ~/.local/bin on Linux and macOS
/// (a script, not a symlink, so Mutagen still finds its agent bundle beside the real binary), or the app's Mutagen
/// folder added to the user PATH on Windows.
pub fn add_to_path(exe: &Path) -> Result<PathStatus> {
    #[cfg(windows)]
    {
        let dir = exe.parent().ok_or_else(|| anyhow!("bad path"))?.to_path_buf();
        let current = windows_user_path().unwrap_or_default();
        if !std::env::split_paths(&current).any(|p| same_dir(&p, &dir)) {
            let new = if current.trim().is_empty() {
                dir.to_string_lossy().into_owned()
            } else {
                format!("{};{}", current.trim_end_matches(';'), dir.display())
            };
            set_windows_user_path(&new)?;
        }
        return Ok(path_status());
    }
    #[cfg(not(windows))]
    {
        let shim = shim_path();
        if shim.exists() && !fs::read_to_string(&shim).map(|t| t.contains(SHIM_MARK)).unwrap_or(false) {
            bail!("{} already exists and wasn't made by this app; remove it first", shim.display());
        }
        fs::create_dir_all(shim.parent().unwrap())?;
        let body = format!("#!/bin/sh\n{SHIM_MARK}\nexec '{}' \"$@\"\n", exe.to_string_lossy().replace('\'', "'\\''"));
        fs::write(&shim, body)?;
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o755))?;
        Ok(path_status())
    }
}

pub fn remove_from_path() -> Result<PathStatus> {
    #[cfg(windows)]
    {
        let dir = managed_dir();
        let current = windows_user_path().unwrap_or_default();
        let kept: Vec<_> = std::env::split_paths(&current).filter(|p| !same_dir(p, &dir) && !p.as_os_str().is_empty()).collect();
        let joined = std::env::join_paths(kept).map_err(|e| anyhow!("{e}"))?;
        set_windows_user_path(&joined.to_string_lossy())?;
        return Ok(path_status());
    }
    #[cfg(not(windows))]
    {
        let shim = shim_path();
        if fs::read_to_string(&shim).map(|t| t.contains(SHIM_MARK)).unwrap_or(false) {
            fs::remove_file(&shim)?;
        }
        Ok(path_status())
    }
}

#[cfg(windows)]
fn powershell(script: &str) -> Result<String> {
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    hide_window(&mut cmd);
    let out = cmd.output().context("couldn't run PowerShell")?;
    if !out.status.success() {
        bail!("PowerShell: {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end_matches(['\r', '\n']).to_string())
}

#[cfg(windows)]
fn windows_user_path() -> Result<String> {
    powershell("[Environment]::GetEnvironmentVariable('Path','User')")
}

#[cfg(windows)]
fn set_windows_user_path(value: &str) -> Result<()> {
    // SetEnvironmentVariable also tells running programs (Explorer, new terminals) that the PATH changed
    let quoted = value.replace('\'', "''");
    powershell(&format!("[Environment]::SetEnvironmentVariable('Path','{quoted}','User')")).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_platform_asset_and_sums() {
        let v: Value = serde_json::json!([
            {"tag_name":"v0.18.1","prerelease":false,"draft":false,"published_at":"2025-02-24T22:22:07Z","html_url":"u",
             "assets":[
                {"name":"mutagen_linux_amd64_v0.18.1.tar.gz","browser_download_url":"L","size":10},
                {"name":"mutagen_windows_amd64_v0.18.1.tar.gz","browser_download_url":"WT","size":10},
                {"name":"mutagen_windows_amd64_v0.18.1.zip","browser_download_url":"WZ","size":10},
                {"name":"SHA256SUMS","browser_download_url":"S","size":1}]},
            {"tag_name":"v0.19.0-rc1","prerelease":true,"draft":true,"assets":[]}
        ]);
        let l = parse_releases(&v, Some(("linux", "amd64"))).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].version, "0.18.1");
        assert_eq!(l[0].asset.as_ref().unwrap().url, "L");
        assert_eq!(l[0].sums_url.as_deref(), Some("S"));
        let w = parse_releases(&v, Some(("windows", "amd64"))).unwrap();
        assert_eq!(w[0].asset.as_ref().unwrap().url, "WZ");
        let m = parse_releases(&v, Some(("darwin", "arm64"))).unwrap();
        assert!(m[0].asset.is_none());
    }

    #[test]
    fn sums_lookup() {
        let s = "abc123  mutagen_linux_amd64_v0.18.1.tar.gz\ndef456 *mutagen_windows_amd64_v0.18.1.zip\n";
        assert_eq!(expected_sum(s, "mutagen_windows_amd64_v0.18.1.zip").as_deref(), Some("def456"));
        assert_eq!(expected_sum(s, "mutagen_linux_amd64_v0.18.1.tar.gz").as_deref(), Some("abc123"));
        assert!(expected_sum(s, "other").is_none());
    }

    #[test]
    fn extracts_only_needed_files() {
        let t = tempfile::tempdir().unwrap();
        let archive = t.path().join("m.tar.gz");
        {
            let gz = flate2::write::GzEncoder::new(fs::File::create(&archive).unwrap(), flate2::Compression::fast());
            let mut b = tar::Builder::new(gz);
            for (name, data) in [(exe_name(), &b"bin"[..]), (AGENT_BUNDLE, b"agents"), ("README.md", b"x")] {
                let mut h = tar::Header::new_gnu();
                h.set_size(data.len() as u64);
                h.set_mode(0o644);
                h.set_cksum();
                b.append_data(&mut h, name, data).unwrap();
            }
            b.into_inner().unwrap().finish().unwrap();
        }
        let out = t.path().join("out");
        fs::create_dir_all(&out).unwrap();
        extract(&archive, &out).unwrap();
        assert!(out.join(exe_name()).is_file());
        assert!(out.join(AGENT_BUNDLE).is_file());
        assert!(!out.join("README.md").exists());
    }
}
