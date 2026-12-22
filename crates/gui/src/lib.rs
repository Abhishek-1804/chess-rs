//! chess-rs GUI: an egui front-end for `chess_engine`.

pub mod app;
pub mod board;
pub mod clock;
pub mod library;
pub mod online;
pub mod online_cli;
pub mod pieces;
pub mod review_worker;
pub mod selfplay;
pub mod settings;
pub mod sound;
pub mod theme;
pub mod uninstall;
pub mod update;
pub mod worker;

pub use app::{AppConfig, ChessApp, HomeLink, Mode, SidePick, Tab};

use std::path::PathBuf;

/// Most search threads, and most memory for the engine's table (MiB), that can be asked for.
pub const MAX_THREADS: usize = 256;
pub const MAX_HASH_MB: usize = 65_536;

/// Environment variable that puts the `games/` folder under a folder of your choice.
/// The project's `mise.toml` sets it to the project folder, so development runs keep
/// their games next to the code.
pub const DATA_DIR_ENV: &str = "CHESS_RS_DATA_DIR";

/// The folder chess-rs keeps its files in (`games/` and `settings.json`):
/// `$CHESS_RS_DATA_DIR` if set, otherwise the operating system's per-user data folder:
/// Linux `~/.local/share/chess-rs`, macOS `~/Library/Application Support/chess-rs`,
/// Windows `%APPDATA%\chess-rs\data`.
pub fn default_data_dir() -> PathBuf {
    if let Some(root) = std::env::var_os(DATA_DIR_ENV).filter(|v| !v.is_empty()) {
        return PathBuf::from(root);
    }
    match directories::ProjectDirs::from("", "", "chess-rs") {
        Some(d) => d.data_dir().to_path_buf(),
        // No home directory at all (rare: some sandboxes); use the working directory.
        None => PathBuf::from("."),
    }
}

/// Default folder for saved games: `games/` in [`default_data_dir`].
pub fn default_games_dir() -> PathBuf {
    default_data_dir().join("games")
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
