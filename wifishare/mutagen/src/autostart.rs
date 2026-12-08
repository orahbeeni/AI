//! Starting the Mutagen daemon when the user logs in.
//!
//! - macOS and Windows: Mutagen's own `mutagen daemon register` (a launchd agent / a Run registry value).
//! - Linux: a systemd user service running `mutagen daemon run` (as Mutagen's docs suggest), or an XDG autostart
//!   entry running `mutagen daemon start` where there is no systemd user session.

#[cfg(target_os = "linux")]
use std::path::PathBuf;

use anyhow::Result;
#[cfg(target_os = "linux")]
use anyhow::{bail, Context};
use serde::Serialize;

use crate::cli::Mutagen;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutostartStatus {
    pub enabled: bool,
    /// "systemd", "xdg", "launchd" or "registry".
    pub method: &'static str,
    /// The file or registry value that does it, for display.
    pub location: String,
    /// The daemon is started and stopped through systemd while the service is enabled.
    pub systemd_managed: bool,
}

#[cfg(target_os = "linux")]
const UNIT: &str = "mutagen-gui-daemon.service";

#[cfg(target_os = "linux")]
fn unit_path() -> PathBuf {
    dirs::config_dir().unwrap_or_default().join("systemd").join("user").join(UNIT)
}

#[cfg(target_os = "linux")]
fn xdg_path() -> PathBuf {
    dirs::config_dir().unwrap_or_default().join("autostart").join("mutagen-gui-daemon.desktop")
}

#[cfg(target_os = "linux")]
fn systemctl(args: &[&str]) -> Result<std::process::Output> {
    let out = std::process::Command::new("systemctl")
        .arg("--user")
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .context("couldn't run systemctl")?;
    Ok(out)
}

#[cfg(target_os = "linux")]
fn has_systemd_user() -> bool {
    systemctl(&["show-environment"]).map(|o| o.status.success()).unwrap_or(false)
}

pub fn status(_m: Option<&Mutagen>) -> AutostartStatus {
    #[cfg(target_os = "linux")]
    {
        let unit = unit_path();
        if unit.exists() {
            let enabled = systemctl(&["is-enabled", UNIT]).map(|o| o.status.success()).unwrap_or(false);
            return AutostartStatus { enabled, method: "systemd", location: unit.display().to_string(), systemd_managed: enabled };
        }
        let xdg = xdg_path();
        if xdg.exists() {
            return AutostartStatus { enabled: true, method: "xdg", location: xdg.display().to_string(), systemd_managed: false };
        }
        let method = if has_systemd_user() { "systemd" } else { "xdg" };
        let location = if method == "systemd" { unit } else { xdg };
        AutostartStatus { enabled: false, method, location: location.display().to_string(), systemd_managed: false }
    }
    #[cfg(target_os = "macos")]
    {
        let plist = dirs::home_dir().unwrap_or_default().join("Library/LaunchAgents/io.mutagen.mutagen.plist");
        AutostartStatus { enabled: plist.exists(), method: "launchd", location: plist.display().to_string(), systemd_managed: false }
    }
    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("reg");
        cmd.args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "Mutagen"]);
        crate::cli::hide_window(&mut cmd);
        let enabled = cmd.output().map(|o| o.status.success()).unwrap_or(false);
        AutostartStatus {
            enabled,
            method: "registry",
            location: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Mutagen".into(),
            systemd_managed: false,
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        AutostartStatus { enabled: false, method: "none", location: String::new(), systemd_managed: false }
    }
}

/// Turns login start on or off. The daemon is stopped and started again around the change (Mutagen refuses to
/// change its registration while the daemon runs), so it keeps running afterwards.
pub fn set(m: &Mutagen, enable: bool) -> Result<AutostartStatus> {
    #[cfg(target_os = "linux")]
    {
        if enable {
            let _ = m.daemon_stop();
            if has_systemd_user() {
                let unit = unit_path();
                std::fs::create_dir_all(unit.parent().unwrap())?;
                let mut env = String::new();
                if let Some(d) = &m.data_dir {
                    env.push_str(&format!("Environment=\"MUTAGEN_DATA_DIRECTORY={}\"\n", d.display()));
                }
                env.push_str(&format!("Environment=\"PATH={}\"\n", crate::cli::augmented_path().to_string_lossy()));
                let body = format!(
                    "[Unit]\nDescription=Mutagen daemon (set up by Mutagen GUI)\n\n[Service]\n{env}ExecStart=\"{}\" daemon run\nRestart=on-failure\nRestartSec=3\n\n[Install]\nWantedBy=default.target\n",
                    m.exe.display()
                );
                std::fs::write(&unit, body)?;
                systemctl(&["daemon-reload"])?;
                let out = systemctl(&["enable", "--now", UNIT])?;
                if !out.status.success() {
                    bail!("systemctl enable failed: {}", String::from_utf8_lossy(&out.stderr).trim());
                }
            } else {
                let p = xdg_path();
                std::fs::create_dir_all(p.parent().unwrap())?;
                let mut exec = format!("\"{}\" daemon start", m.exe.display());
                if let Some(d) = &m.data_dir {
                    exec = format!("env MUTAGEN_DATA_DIRECTORY=\"{}\" {exec}", d.display());
                }
                std::fs::write(
                    &p,
                    format!("[Desktop Entry]\nType=Application\nName=Mutagen daemon\nComment=Set up by Mutagen GUI\nExec={exec}\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n"),
                )?;
                m.daemon_start()?;
            }
        } else {
            let unit = unit_path();
            if unit.exists() {
                let _ = systemctl(&["disable", "--now", UNIT]);
                std::fs::remove_file(&unit)?;
                let _ = systemctl(&["daemon-reload"]);
            }
            let _ = std::fs::remove_file(xdg_path());
            m.daemon_start()?;
        }
        Ok(status(Some(m)))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = m.daemon_stop();
        let verb = if enable { "register" } else { "unregister" };
        let res = m.run_ok(&["daemon", verb], false);
        m.daemon_start()?;
        res?;
        Ok(status(Some(m)))
    }
}

/// Start the daemon, through systemd when the service owns it.
pub fn start_daemon(m: &Mutagen) -> Result<()> {
    #[cfg(target_os = "linux")]
    if status(Some(m)).systemd_managed {
        let out = systemctl(&["start", UNIT])?;
        if !out.status.success() {
            bail!("systemctl start failed: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        return Ok(());
    }
    m.daemon_start().map(|_| ())
}

/// Stop the daemon, through systemd when the service owns it (else systemd would restart it).
pub fn stop_daemon(m: &Mutagen) -> Result<()> {
    #[cfg(target_os = "linux")]
    if status(Some(m)).systemd_managed {
        let out = systemctl(&["stop", UNIT])?;
        if !out.status.success() {
            bail!("systemctl stop failed: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
        return Ok(());
    }
    m.daemon_stop().map(|_| ())
}
