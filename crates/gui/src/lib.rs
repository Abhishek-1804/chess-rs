//! chess-rs GUI: an egui front-end for `chess_engine`.

pub mod app;
pub mod board;
pub mod library;
pub mod online;
pub mod online_cli;
pub mod pieces;
pub mod review_worker;
pub mod selfplay;
pub mod sound;
pub mod theme;
pub mod update;
pub mod worker;

pub use app::{AppConfig, ChessApp, Mode, SidePick, Tab};

use std::path::PathBuf;

/// Environment variable that puts the `games/` folder under a folder of your choice.
/// The project's `mise.toml` sets it to the project folder, so development runs keep
/// their games next to the code.
pub const DATA_DIR_ENV: &str = "CHESS_RS_DATA_DIR";

/// Default folder for saved games: `$CHESS_RS_DATA_DIR/games` if set, otherwise the
/// operating system's per-user data folder:
/// Linux `~/.local/share/chess-rs/games`, macOS `~/Library/Application Support/chess-rs/games`,
/// Windows `%APPDATA%\chess-rs\data\games`.
pub fn default_games_dir() -> PathBuf {
    if let Some(root) = std::env::var_os(DATA_DIR_ENV).filter(|v| !v.is_empty()) {
        return PathBuf::from(root).join("games");
    }
    match directories::ProjectDirs::from("", "", "chess-rs") {
        Some(d) => d.data_dir().join("games"),
        // No home directory at all (rare: some sandboxes); use the working directory.
        None => PathBuf::from("games"),
    }
}

/// A small fast random number generator (splitmix64), for picking openings.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    /// Seeded from the clock.
    pub fn from_time() -> Self {
        Rng(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}
