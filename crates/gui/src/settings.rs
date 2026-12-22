//! Preferences that last between runs (board options, the clock), kept in a
//! small `settings.json` next to the `games/` folder.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::board::BoardTheme;
use crate::clock::TimeControl;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub show_eval_bar: bool,
    pub auto_queen: bool,
    pub premoves: bool,
    pub show_legal: bool,
    pub animate: bool,
    pub sounds: bool,
    pub board_theme: BoardTheme,
    /// `None`: no clock.
    pub time_control: Option<TimeControl>,
    /// The last custom time control, so the custom setting remembers it.
    pub custom_time: TimeControl,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            show_eval_bar: true,
            auto_queen: false,
            premoves: true,
            show_legal: true,
            animate: true,
            sounds: true,
            board_theme: BoardTheme::Wood,
            time_control: None,
            custom_time: TimeControl::minutes(20, 0),
        }
    }
}

/// `settings.json` in the data folder (the folder that holds `games/`).
pub fn default_settings_path() -> PathBuf {
    crate::default_data_dir().join("settings.json")
}

impl Settings {
    /// Read the settings; anything missing or unreadable keeps its default.
    pub fn load(path: &Path) -> Settings {
        let mut s = Settings::default();
        let Ok(text) = std::fs::read_to_string(path) else { return s };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { return s };
        let flag = |key: &str, into: &mut bool| {
            if let Some(b) = v[key].as_bool() {
                *into = b;
            }
        };
        flag("show_eval_bar", &mut s.show_eval_bar);
        flag("auto_queen", &mut s.auto_queen);
        flag("premoves", &mut s.premoves);
        flag("show_legal_moves", &mut s.show_legal);
        flag("animate_moves", &mut s.animate);
        flag("sounds", &mut s.sounds);
        if let Some(t) = v["board_theme"].as_str().and_then(BoardTheme::from_key) {
            s.board_theme = t;
        }
        s.time_control = v["time_control"].as_str().and_then(|t| TimeControl::parse(t).ok());
        if let Some(t) = v["custom_time_control"].as_str().and_then(|t| TimeControl::parse(t).ok()) {
            s.custom_time = t;
        }
        s
    }

    pub fn to_json(&self) -> Value {
        json!({
            "show_eval_bar": self.show_eval_bar,
            "auto_queen": self.auto_queen,
            "premoves": self.premoves,
            "show_legal_moves": self.show_legal,
            "animate_moves": self.animate,
            "sounds": self.sounds,
            "board_theme": self.board_theme.key(),
            "time_control": self.time_control.map(|t| t.code()),
            "custom_time_control": self.custom_time.code(),
        })
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(&self.to_json()).unwrap_or_default();
        // Through a temporary file, so a crash never leaves half a settings file.
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text + "\n")?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_defaults() {
        let dir = std::env::temp_dir().join(format!("chess-rs-settings-{}", std::process::id()));
        let path = dir.join("settings.json");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Settings::load(&path), Settings::default(), "no file: defaults");
        let s = Settings {
            show_eval_bar: false,
            auto_queen: true,
            board_theme: BoardTheme::Blue,
            time_control: Some(TimeControl::minutes(3, 2)),
            custom_time: TimeControl::minutes(7, 1),
            ..Settings::default()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        std::fs::write(&path, r#"{"auto_queen": true, "time_control": "nonsense"}"#).unwrap();
        assert_eq!(Settings::load(&path), Settings { auto_queen: true, ..Settings::default() });
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
