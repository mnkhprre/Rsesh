//! User preferences and recent files persistence for the JSesh Tauri desktop app.
//!
//! Stores preferences as JSON in the platform's Tauri app config directory
//! (e.g. `~/Library/Application Support/org.qenherkhopeshef.jsesh.tauri/preferences.json`).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const MAX_RECENT_FILES: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentFileEntry {
    /// Full filesystem path or corpus/template identifier.
    pub path: String,
    /// Display title (e.g. `Decree of Horemheb.gly`).
    pub title: String,
    /// `"file" | "corpus" | "template"`.
    pub source: String,
    /// Unix epoch timestamp in milliseconds when last opened.
    pub opened_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserPreferences {
    pub cadrat_height: u32,
    pub direction: String,
    pub orientation: String,
    pub wrap_lines: bool,
    pub show_marks: bool,
    pub palette_visible: bool,
    pub shading_style: String,
    pub recent_files: Vec<RecentFileEntry>,
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            cadrat_height: 48,
            direction: "ltr".to_string(),
            orientation: "horizontal".to_string(),
            wrap_lines: true,
            show_marks: false,
            palette_visible: true,
            shading_style: "GRAY_SHADING".to_string(),
            recent_files: Vec::new(),
        }
    }
}

impl UserPreferences {
    pub fn load_or_default(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create preferences directory: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize preferences: {e}"))?;
        fs::write(path, json)
            .map_err(|e| format!("Failed to write preferences to {}: {e}", path.display()))
    }

    pub fn record_recent(&mut self, entry: RecentFileEntry) {
        self.recent_files
            .retain(|existing| !(existing.path == entry.path && existing.source == entry.source));
        self.recent_files.insert(0, entry);
        if self.recent_files.len() > MAX_RECENT_FILES {
            self.recent_files.truncate(MAX_RECENT_FILES);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_deduplicates_recent_files() {
        let mut prefs = UserPreferences::default();
        for i in 0..15 {
            prefs.record_recent(RecentFileEntry {
                path: format!("doc_{i}.gly"),
                title: format!("doc_{i}.gly"),
                source: "corpus".into(),
                opened_at_ms: i as u64,
            });
        }
        assert_eq!(prefs.recent_files.len(), MAX_RECENT_FILES);
        assert_eq!(prefs.recent_files[0].path, "doc_14.gly");

        prefs.record_recent(RecentFileEntry {
            path: "doc_10.gly".into(),
            title: "doc_10.gly".into(),
            source: "corpus".into(),
            opened_at_ms: 999,
        });
        assert_eq!(prefs.recent_files[0].path, "doc_10.gly");
        assert_eq!(prefs.recent_files.len(), MAX_RECENT_FILES);
    }
}
