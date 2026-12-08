//! Turning the GUI's "new session" form into `mutagen sync create` / `mutagen forward create` arguments.
//! Only known flags are passed on, so the form can't smuggle in anything else.

use std::collections::BTreeMap;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Sync,
    Forward,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Sync => "sync",
            Kind::Forward => "forward",
        }
    }
}

/// What the "new session" form sends.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateSpec {
    pub kind: Kind,
    pub name: String,
    /// "key=value" each.
    pub labels: Vec<String>,
    pub paused: bool,
    pub no_global_config: bool,
    pub config_files: Vec<String>,
    /// Alpha (sync) or source (forward) URL.
    pub first: String,
    /// Beta (sync) or destination (forward) URL.
    pub second: String,
    /// Sync only: ignore patterns.
    pub ignores: Vec<String>,
    /// Flag name without the dashes → value. Empty values are skipped; switches use "true".
    pub options: BTreeMap<String, String>,
}

const SYNC_VALUE_FLAGS: &[&str] = &[
    "mode",
    "hash",
    "max-entry-count",
    "max-staging-file-size",
    "probe-mode",
    "probe-mode-alpha",
    "probe-mode-beta",
    "scan-mode",
    "scan-mode-alpha",
    "scan-mode-beta",
    "stage-mode",
    "stage-mode-alpha",
    "stage-mode-beta",
    "symlink-mode",
    "watch-mode",
    "watch-mode-alpha",
    "watch-mode-beta",
    "watch-polling-interval",
    "watch-polling-interval-alpha",
    "watch-polling-interval-beta",
    "ignore-syntax",
    "permissions-mode",
    "default-file-mode",
    "default-file-mode-alpha",
    "default-file-mode-beta",
    "default-directory-mode",
    "default-directory-mode-alpha",
    "default-directory-mode-beta",
    "default-owner",
    "default-owner-alpha",
    "default-owner-beta",
    "default-group",
    "default-group-alpha",
    "default-group-beta",
    "compression",
    "compression-alpha",
    "compression-beta",
];

const SYNC_SWITCHES: &[&str] = &["ignore-vcs", "no-ignore-vcs"];

const FORWARD_VALUE_FLAGS: &[&str] = &[
    "socket-overwrite-mode",
    "socket-overwrite-mode-source",
    "socket-overwrite-mode-destination",
    "socket-owner",
    "socket-owner-source",
    "socket-owner-destination",
    "socket-group",
    "socket-group-source",
    "socket-group-destination",
    "socket-permission-mode",
    "socket-permission-mode-source",
    "socket-permission-mode-destination",
];

/// Mutagen's own name rule: starts with a letter, then letters, digits and hyphens; not "defaults".
pub fn check_name(name: &str) -> Result<()> {
    let mut chars = name.chars();
    match chars.next() {
        None => return Ok(()),
        Some(c) if !c.is_alphabetic() => bail!("the name must start with a letter"),
        _ => {}
    }
    if let Some(c) = chars.find(|c| !(c.is_alphanumeric() || *c == '-')) {
        bail!("the name may only hold letters, digits and hyphens (found '{c}')");
    }
    if name == "defaults" {
        bail!("\"defaults\" can't be used as a name");
    }
    Ok(())
}

/// Kubernetes-style label rules, as Mutagen uses: key = [prefix/]name, name ≤ 63 chars of [A-Za-z0-9-_.] starting
/// and ending alphanumeric; value the same (may be empty).
pub fn check_label(label: &str) -> Result<()> {
    let (key, value) = label.split_once('=').unwrap_or((label, ""));
    let name = match key.split_once('/') {
        Some((prefix, name)) => {
            if prefix.is_empty() || prefix.len() > 253 || !prefix.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') {
                bail!("label key prefix \"{prefix}\" must be a DNS name");
            }
            name
        }
        None => key,
    };
    if name.is_empty() {
        bail!("label \"{label}\" has no key");
    }
    if !label_part_ok(name) {
        bail!("label key \"{key}\": up to 63 letters, digits, '-', '_' or '.', starting and ending with a letter or digit");
    }
    if !value.is_empty() && !label_part_ok(value) {
        bail!("label value \"{value}\": up to 63 letters, digits, '-', '_' or '.', starting and ending with a letter or digit");
    }
    Ok(())
}

fn label_part_ok(s: &str) -> bool {
    s.len() <= 63
        && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        && s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && s.chars().last().is_some_and(|c| c.is_ascii_alphanumeric())
}

/// The arguments after `mutagen`, e.g. ["sync", "create", "--name", "web", ..., "--", alpha, beta].
pub fn create_args(spec: &CreateSpec) -> Result<Vec<String>> {
    let name = spec.name.trim();
    check_name(name)?;
    let first = spec.first.trim();
    let second = spec.second.trim();
    let (a, b) = match spec.kind {
        Kind::Sync => ("alpha", "beta"),
        Kind::Forward => ("source", "destination"),
    };
    if first.is_empty() {
        bail!("the {a} is missing");
    }
    if second.is_empty() {
        bail!("the {b} is missing");
    }

    let mut args = vec![spec.kind.word().to_string(), "create".to_string()];
    if !name.is_empty() {
        args.extend(["--name".into(), name.into()]);
    }
    for l in spec.labels.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        check_label(l)?;
        args.extend(["--label".into(), l.into()]);
    }
    if spec.paused {
        args.push("--paused".into());
    }
    if spec.no_global_config {
        args.push("--no-global-configuration".into());
    }
    for f in spec.config_files.iter().map(|f| f.trim()).filter(|f| !f.is_empty()) {
        args.extend(["--configuration-file".into(), f.into()]);
    }
    let (values, switches): (&[&str], &[&str]) = match spec.kind {
        Kind::Sync => (SYNC_VALUE_FLAGS, SYNC_SWITCHES),
        Kind::Forward => (FORWARD_VALUE_FLAGS, &[]),
    };
    for (k, v) in &spec.options {
        let v = v.trim();
        if v.is_empty() {
            continue;
        }
        if values.contains(&k.as_str()) {
            args.extend([format!("--{k}"), v.to_string()]);
        } else if switches.contains(&k.as_str()) {
            if v == "true" {
                args.push(format!("--{k}"));
            }
        } else {
            bail!("unknown option --{k}");
        }
    }
    if spec.kind == Kind::Sync {
        for i in spec.ignores.iter().map(|i| i.trim()).filter(|i| !i.is_empty()) {
            // `--ignore=` keeps a pattern such as "-foo" from being read as a flag
            args.push(format!("--ignore={i}"));
        }
    }
    args.push("--".into());
    args.push(first.to_string());
    args.push(second.to_string());
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_args() {
        let mut spec = CreateSpec {
            kind: Kind::Sync,
            name: "web-app".into(),
            labels: vec!["env=dev".into(), " ".into()],
            first: "/home/me/web".into(),
            second: "me@box:~/web".into(),
            ignores: vec!["node_modules".into(), "-weird".into()],
            ..Default::default()
        };
        spec.options.insert("mode".into(), "two-way-resolved".into());
        spec.options.insert("ignore-vcs".into(), "true".into());
        spec.options.insert("scan-mode".into(), "".into());
        let a = create_args(&spec).unwrap();
        assert_eq!(
            a,
            [
                "sync", "create", "--name", "web-app", "--label", "env=dev", "--ignore-vcs", "--mode",
                "two-way-resolved", "--ignore=node_modules", "--ignore=-weird", "--", "/home/me/web", "me@box:~/web"
            ]
        );
    }

    #[test]
    fn rejects_unknown_and_bad_input() {
        let mut spec = CreateSpec { kind: Kind::Forward, first: "tcp::1".into(), second: "tcp::2".into(), ..Default::default() };
        assert!(create_args(&spec).is_ok());
        spec.options.insert("mode".into(), "x".into());
        assert!(create_args(&spec).is_err(), "sync-only flag on a forward");
        spec.options.clear();
        spec.name = "1abc".into();
        assert!(create_args(&spec).is_err());
        spec.name = "ok-name".into();
        spec.labels = vec!["bad key=x".into()];
        assert!(create_args(&spec).is_err());
        spec.labels = vec!["example.com/team=core".into(), "flag".into()];
        assert!(create_args(&spec).is_ok());
        spec.second = " ".into();
        assert!(create_args(&spec).is_err());
    }
}
