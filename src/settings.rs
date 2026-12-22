use std::{fs, path::Path, time::Duration};

use serde::{Deserialize, Serialize};

/// Id, full label and length in minutes of each interval.
pub const INTERVALS: [(&str, &str, u64); 6] = [
    ("15m", "15 minutes", 15),
    ("30m", "30 minutes", 30),
    ("1h", "1 hour", 60),
    ("3h", "3 hours", 180),
    ("6h", "6 hours", 360),
    ("1d", "1 day", 1440),
];

/// The API's name and a label for each category.
pub const CATEGORIES: [(&str, &str); 4] = [
    ("architecture", "Architecture"),
    ("landscapes", "Landscapes"),
    ("plants", "Plants"),
    ("animals", "Animals"),
];

/// The API's name and a label for each quality.
pub const QUALITIES: [(&str, &str); 4] = [
    ("original", "Original"),
    ("high", "High"),
    ("normal", "Normal"),
    ("datasaver", "Data saver"),
];

/// Only for the popup, as the Linux menu always follows the desktop's theme.
pub const THEMES: [(&str, &str); 3] = [("auto", "Auto"), ("light", "Light"), ("dark", "Dark")];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub minutes: u64,
    /// Empty means all of them.
    pub categories: Vec<String>,
    pub quality: String,
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            minutes: 60,
            categories: Vec::new(),
            quality: "original".into(),
            theme: "auto".into(),
        }
    }
}

impl Settings {
    /// Unknown values, such as from a newer version, go back to their defaults.
    pub fn load(data_dir: &Path) -> Self {
        let default = Self::default();
        let mut settings: Self = fs::read(data_dir.join("settings.json"))
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default();
        if !INTERVALS.iter().any(|i| i.2 == settings.minutes) {
            settings.minutes = default.minutes;
        }
        settings
            .categories
            .retain(|name| CATEGORIES.iter().any(|c| c.0 == name));
        if !QUALITIES.iter().any(|q| q.0 == settings.quality) {
            settings.quality = default.quality;
        }
        if !THEMES.iter().any(|t| t.0 == settings.theme) {
            settings.theme = default.theme;
        }
        settings
    }

    pub fn save(&self, data_dir: &Path) {
        let json = serde_json::to_vec(self).expect("settings are valid JSON");
        let _ = fs::write(data_dir.join("settings.json"), json);
    }

    pub fn interval(&self) -> Duration {
        Duration::from_secs(self.minutes * 60)
    }

    pub fn toggle_category(&mut self, name: &str) {
        match self.categories.iter().position(|category| category == name) {
            Some(index) => {
                self.categories.remove(index);
            }
            None => self.categories.push(name.into()),
        }
        self.categories.sort();
    }

    /// The part of the API request that decides which photos to get.
    pub fn query(&self) -> String {
        let mut query = format!("quality={}", self.quality);
        if !self.categories.is_empty() {
            query += &format!("&categories={}", self.categories.join(","));
        }
        query
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_ignores_unknown_values() {
        let dir = std::env::temp_dir().join(format!("mue-settings-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(Settings::load(&dir), Settings::default());

        let mut settings = Settings {
            minutes: 180,
            ..Settings::default()
        };
        settings.toggle_category("plants");
        settings.toggle_category("animals");
        settings.save(&dir);
        assert_eq!(Settings::load(&dir), settings);

        let json = r#"{"minutes":0,"categories":["animals","x&y"],"quality":"x","new":1}"#;
        fs::write(dir.join("settings.json"), json).unwrap();
        let loaded = Settings::load(&dir);
        assert_eq!(loaded.query(), "quality=original&categories=animals");
        assert_eq!(loaded.minutes, 60);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn removing_the_last_category_means_all() {
        let mut settings = Settings::default();
        settings.toggle_category("plants");
        assert_eq!(settings.query(), "quality=original&categories=plants");
        settings.toggle_category("plants");
        assert_eq!(settings.query(), "quality=original");
    }
}
