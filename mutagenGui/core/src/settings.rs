//! The app's own settings, in settings.json in its config folder.

use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// A Mutagen binary chosen by hand; otherwise the best one found is used.
    pub mutagen_path: Option<PathBuf>,
    /// MUTAGEN_DATA_DIRECTORY for every Mutagen run (a separate data folder and daemon).
    pub data_dir: Option<PathBuf>,
    /// Project files (mutagen.yml) the user added.
    pub projects: Vec<PathBuf>,
    /// How often session state is read, in milliseconds.
    pub poll_ms: u64,
    /// Desktop notifications for new conflicts, problems and errors.
    pub notify: bool,
    /// Closing the window keeps the app in the tray.
    pub close_to_tray: bool,
    /// "system", "light" or "dark".
    pub theme: String,
    /// Saved "new session" forms.
    pub templates: Vec<Value>,
    /// Endpoints used before, newest first, offered as suggestions.
    pub recent_endpoints: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            mutagen_path: None,
            data_dir: None,
            projects: vec![],
            poll_ms: 1500,
            notify: true,
            close_to_tray: true,
            theme: "system".into(),
            templates: vec![],
            recent_endpoints: vec![],
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("MUTAGEN_GUI_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("MutagenGUI")
}

fn path() -> PathBuf {
    config_dir().join("settings.json")
}

impl Settings {
    pub fn load() -> Settings {
        std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        let p = path();
        std::fs::create_dir_all(p.parent().unwrap())?;
        let tmp = p.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, p)?;
        Ok(())
    }

    pub fn remember_endpoint(&mut self, e: &str) {
        let e = e.trim();
        if e.is_empty() {
            return;
        }
        self.recent_endpoints.retain(|x| x != e);
        self.recent_endpoints.insert(0, e.to_string());
        self.recent_endpoints.truncate(30);
    }
}
