//! How the window was left: size, panels, columns and filters. Kept apart from the settings, which matter more.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiState {
    /// x, y, width, height
    pub window: Option<[f32; 4]>,
    pub maximized: bool,
    pub sidebar: bool,
    pub inspector_below: bool,
    pub sidebar_width: f32,
    /// Beside the table.
    pub inspector_width: f32,
    pub hidden_columns: Vec<String>,
    pub saved_filters: Vec<String>,
    pub recent_filters: Vec<String>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            window: None,
            maximized: false,
            sidebar: true,
            inspector_below: false,
            sidebar_width: 232.,
            inspector_width: 440.,
            hidden_columns: vec!["time".into()],
            saved_filters: vec![],
            recent_filters: vec![],
        }
    }
}

fn path() -> std::path::PathBuf {
    wirecraft_core::paths::config_dir().join("window.json")
}

impl UiState {
    pub fn load() -> Self {
        std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(d) = path().parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path(), s);
        }
    }
}
