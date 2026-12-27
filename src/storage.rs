use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n::LanguagePreference;
use crate::plot::{DEFAULT_X_MAX, DEFAULT_X_MIN};

const MAX_HISTORY_ITEMS: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    /// Outer top-left window position in physical desktop pixels.
    pub x_px: i32,
    pub y_px: i32,
    /// Inner window size in logical points.
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemePreference,
    pub language: LanguagePreference,
    pub default_x_min: f64,
    pub default_x_max: f64,
    pub history: Vec<String>,
    pub window: Option<WindowState>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            language: LanguagePreference::System,
            default_x_min: DEFAULT_X_MIN,
            default_x_max: DEFAULT_X_MAX,
            history: Vec::new(),
            window: None,
        }
    }
}

impl AppSettings {
    pub fn record_history(&mut self, expr: &str) {
        let trimmed = expr.trim();
        if trimmed.is_empty() {
            return;
        }
        self.history.retain(|item| item != trimmed);
        self.history.insert(0, trimmed.to_owned());
        self.history.truncate(MAX_HISTORY_ITEMS);
    }
}

/// Resolve an MSIX-safe app-local settings path under `%LOCALAPPDATA%\Arithm\settings.json`.
/// Never writes next to the executable (MSIX installation directories are read-only).
pub fn default_settings_path() -> Option<PathBuf> {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA")
        && !local_app_data.trim().is_empty()
    {
        return Some(
            PathBuf::from(local_app_data)
                .join("Arithm")
                .join("settings.json"),
        );
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"))
        && !home.trim().is_empty()
    {
        return Some(PathBuf::from(home).join(".arithm").join("settings.json"));
    }
    None
}

pub fn load_settings_from(path: &Path) -> AppSettings {
    let Ok(raw) = fs::read_to_string(path) else {
        return AppSettings::default();
    };
    let mut settings: AppSettings =
        serde_json::from_str(raw.trim_start_matches('\u{feff}')).unwrap_or_default();
    if !settings.default_x_min.is_finite()
        || !settings.default_x_max.is_finite()
        || settings.default_x_max <= settings.default_x_min
    {
        settings.default_x_min = DEFAULT_X_MIN;
        settings.default_x_max = DEFAULT_X_MAX;
    }
    settings.history.truncate(MAX_HISTORY_ITEMS);
    settings
}

pub fn save_settings_to(path: &Path, settings: &AppSettings) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
    fs::write(path, json)
}

pub fn load_settings() -> AppSettings {
    default_settings_path()
        .map(|p| load_settings_from(&p))
        .unwrap_or_default()
}

pub fn save_settings(settings: &AppSettings) {
    if let Some(path) = default_settings_path() {
        let _ = save_settings_to(&path, settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_history_deduplication() {
        let mut settings = AppSettings {
            theme: ThemePreference::Dark,
            language: LanguagePreference::German,
            ..Default::default()
        };
        settings.record_history("1+1");
        settings.record_history("sin(x)");
        settings.record_history("1+1");
        assert_eq!(
            settings.history,
            vec!["1+1".to_owned(), "sin(x)".to_owned()]
        );

        let dir = std::env::temp_dir().join(format!("arithm_test_settings_{}", std::process::id()));
        let path = dir.join("settings.json");
        save_settings_to(&path, &settings).expect("save settings");
        let loaded = load_settings_from(&path);
        assert_eq!(loaded, settings);
        let _ = fs::remove_dir_all(&dir);
    }
}
