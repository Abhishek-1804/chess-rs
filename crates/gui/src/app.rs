//! Application state and UI.

mod games_ui;
mod home_ui;
mod online_ui;
mod review_ui;

pub use online_ui::OnlineState;
pub use review_ui::{ReviewState, class_color};

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use chess_engine::notation::line_to_san;
use chess_engine::pgn::{PgnGame, utc_now};
use chess_engine::search::mate_in;
use chess_engine::{
    Color, Game, GameResult, Move, Piece, PieceType, Position, SearchInfo, SearchResult, Square, default_threads,
};
use egui::{Align, Color32, Key, Layout, Margin, RichText, Sense, Ui, vec2};

pub use home_ui::HomeLink;

use crate::board::{self, BoardState, BoardTheme, BoardView, PROMOTION_CHOICES};
use crate::clock::{self, Clock, TimeControl};
use crate::library::{GameLibrary, SavedGame};
use crate::online::{NetCmd, Network, OnlineHandle};
use crate::pieces::PieceImages;
use crate::review_worker::ReviewHandle;
use crate::settings::Settings;
use crate::sound::{Sound, SoundPlayer};
use crate::theme::{self, ACCENT, ACCENT_DIM, INK, MUTED, RAISED};
use crate::uninstall::{self, DataFiles};
use crate::update::Release;
use crate::worker::{EngineConfig, EngineHandle, Purpose, Request, Response, SearchJob};

pub const MAX_DEPTH: u32 = 40;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    HumanVsBot,
    BotVsBot,
    HumanVsHuman,
    /// Against another chess-rs player over the internet.
    Online,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::HumanVsBot, Mode::BotVsBot, Mode::HumanVsHuman, Mode::Online];

    pub fn label(self) -> &'static str {
        match self {
            Mode::HumanVsBot => "Human vs Bot",
            Mode::BotVsBot => "Bot vs Bot",
            Mode::HumanVsHuman => "Human vs Human",
            Mode::Online => "Online",
        }
    }

    /// The mode a saved game's `Mode` tag names.
    pub fn from_label(label: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.label() == label)
    }

    /// Parse a `--mode` value.
    pub fn parse(s: &str) -> Result<Mode, String> {
        match s.to_lowercase().as_str() {
            "human-vs-bot" | "hvb" => Ok(Mode::HumanVsBot),
            "bot-vs-bot" | "bvb" | "selfplay" => Ok(Mode::BotVsBot),
            "human-vs-human" | "hvh" => Ok(Mode::HumanVsHuman),
            "online" => Ok(Mode::Online),
            m => Err(format!("unknown mode '{m}'")),
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Mode::HumanVsBot => "Play against the engine",
            Mode::BotVsBot => "Watch the engine play itself, from a random opening",
            Mode::HumanVsHuman => "Two players on this computer",
            Mode::Online => "Play a friend on another computer: host a game and share its code, or join with one",
        }
    }
}

impl SidePick {
    /// Parse a `--color` value.
    pub fn parse(s: &str) -> Result<SidePick, String> {
        match s.to_lowercase().as_str() {
            "w" | "white" => Ok(SidePick::White),
            "b" | "black" => Ok(SidePick::Black),
            "r" | "random" => Ok(SidePick::Random),
            c => Err(format!("unknown color '{c}'")),
        }
    }
}

/// The concrete colour for a side choice (random picks either).
pub fn resolve_side(pick: SidePick) -> Color {
    match pick {
        SidePick::White => Color::White,
        SidePick::Black => Color::Black,
        SidePick::Random if crate::Rng::from_time().next_u64() & 1 == 0 => Color::White,
        SidePick::Random => Color::Black,
    }
}

/// Top-level screens.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Tab {
    /// The first screen: big links to everything.
    Home,
    Play,
    Games,
    Review,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SidePick {
    White,
    Black,
    Random,
}

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub depth: u32,
    pub threads: usize,
    pub hash_mb: usize,
    pub mode: Mode,
    pub side: SidePick,
    pub fen: Option<String>,
    /// Minimum time before a bot move is shown (so instant replies don't feel abrupt).
    pub bot_delay: Duration,
    /// Folder where every game is saved as PGN (`None` = don't save).
    pub games_dir: Option<PathBuf>,
    /// Search depth for Game Review.
    pub review_depth: u32,
    /// Network for online games (tests use a local one).
    pub network: Network,
    /// Play move and game-end sounds.
    pub sounds: bool,
    /// Ask GitHub once, on start, whether a newer version is out.
    pub check_updates: bool,
    /// Where preferences are kept between runs (`None` = not kept).
    pub settings: Option<PathBuf>,
    /// Start with this clock (overrides the saved setting); `Some(None)` = no clock.
    pub time_control: Option<Option<TimeControl>>,
    /// The program Uninstall removes (`None` = the running one).
    pub program: Option<PathBuf>,
    /// Linux: the folder with the app-menu entry and icon, for Uninstall.
    pub share_dir: Option<PathBuf>,
    /// What the one-line installers added elsewhere, for Uninstall.
    pub installed: Vec<PathBuf>,
    /// The screen shown first.
    pub start_tab: Tab,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            depth: 12,
            threads: default_threads(),
            hash_mb: 1024,
            mode: Mode::HumanVsBot,
            side: SidePick::White,
            fen: None,
            bot_delay: Duration::from_millis(350),
            games_dir: None,
            review_depth: 14,
            network: Network::Public,
            sounds: true,
            check_updates: true,
            settings: None,
            time_control: None,
            program: None,
            share_dir: uninstall::linux_share_dir(),
            installed: uninstall::installer_files(),
            start_tab: Tab::Home,
        }
    }
}

struct ActiveJob {
    id: u64,
    purpose: Purpose,
    stop: Arc<AtomicBool>,
    started: Instant,
    ply: usize,
}

/// The Uninstall window: what will be deleted, then what was.
pub struct UninstallDialog {
    pub keep_games: bool,
    pub plan: uninstall::Plan,
    /// Saved games there are (shown even when they are kept).
    pub games: usize,
    pub report: Option<uninstall::Report>,
}

/// The time-control buttons.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ClockChoice {
    Preset(usize),
    Off,
    Custom,
}

/// Summary of the most recent finished search, for the info panel.
#[derive(Clone, Debug)]
pub struct LastSearch {
    pub result: SearchResult,
    pub ply: usize,
    pub purpose: Purpose,
}

pub struct ChessApp {
    pub game: Game,
    pub depth: u32,
    pub threads: usize,
    pub mode: Mode,
    pub human: Color,
    side_pick: SidePick,
    pub show_legal: bool,
    pub paused: bool,
    bot_delay: Duration,
    start_fen: Option<String>,

    engine: EngineHandle,
    job: Option<ActiveJob>,
    pub thinking: Option<SearchInfo>,
    pub last_search: Option<LastSearch>,
    pending_bot_move: Option<(Move, Instant)>,
    pub hint: Option<Move>,
    /// White-relative evaluation of the latest search, if any.
    pub eval_white: Option<i32>,

    pub board: BoardState,
    pub promotion: Option<(Square, Square)>,
    pub view_ply: Option<usize>,
    images: PieceImages,

    fen_input: String,
    pub message: Option<String>,
    /// The game-over card was closed to look at the final position.
    result_dismissed: bool,
    /// Play sounds for moves and the end of the game.
    pub sounds: bool,
    /// Started the first time a sound plays.
    sound: Option<SoundPlayer>,
    /// Answer of the background update check, until it arrives.
    update_rx: Option<std::sync::mpsc::Receiver<Option<Release>>>,
    /// A newer release than this one, if the check found one.
    pub update: Option<Release>,
    /// The user closed the update notice (for this session).
    pub update_dismissed: bool,
    /// The end-of-game sound has played for the current result.
    end_sounded: bool,
    /// The most recent sound asked for (recorded even when sounds are off; for tests).
    pub last_sound: Option<Sound>,
    bot_moves: u64,

    pub tab: Tab,
    pub review: Option<ReviewState>,
    pub review_depth: u32,
    reviewer: ReviewHandle,
    library: Option<GameLibrary>,
    /// File the current game is being saved to (created on its first move).
    pub record: Option<PathBuf>,
    record_tags: Vec<(String, String)>,
    pub games: Vec<SavedGame>,
    games_dirty: bool,
    confirm_delete: Option<PathBuf>,
    pgn_input: String,

    ctx: egui::Context,
    network: Network,
    online: Option<OnlineHandle>,
    pub online_state: OnlineState,
    /// The code typed into the Join box.
    pub online_code_input: String,
    pub online_error: Option<String>,
    pub draw_offered_to_me: bool,
    pub i_offered_draw: bool,
    rng: crate::Rng,
    /// The bot's last move came from the opening book (no search).
    pub last_from_book: bool,

    /// Show the evaluation bar next to the board while playing.
    pub show_eval_bar: bool,
    /// Promote to a queen without asking.
    pub auto_queen: bool,
    /// Allow pre-moves: a move made while the opponent is thinking, played
    /// as soon as it's your turn (if it's legal then).
    pub premoves: bool,
    /// The pre-move waiting to be played (from, to).
    pub premove: Option<(Square, Square)>,
    /// The time control for new games (`None` = no clock).
    pub time_control: Option<TimeControl>,
    /// The custom time control (remembered while a preset is chosen).
    pub custom_time: TimeControl,
    /// The Custom button is chosen (shows the custom controls).
    custom_open: bool,
    /// The clock of the current game.
    pub clock: Option<Clock>,
    /// The time control of the online game we're hosting.
    hosted_clock: Option<TimeControl>,
    settings_path: Option<PathBuf>,
    /// The settings as last saved, to notice changes.
    saved_settings: Settings,
    /// `--no-sounds` turned sounds off for this run only.
    sounds_for_run_only: bool,
    program: Option<PathBuf>,
    share_dir: Option<PathBuf>,
    installed: Vec<PathBuf>,
    pub uninstall: Option<UninstallDialog>,
}

fn white_relative(score: i32, side: Color) -> i32 {
    if side == Color::White { score } else { -score }
}

pub fn format_score(white_score: i32) -> String {
    match mate_in(white_score) {
        Some(0) => "mate".into(), // the game ended in checkmate
        Some(n) if n > 0 => format!("#{n}"),
        Some(n) => format!("#-{}", -n),
        None => format!("{:+.2}", white_score as f64 / 100.0),
    }
}

/// "≈ 2410 Elo" for a depth, marked when extrapolated rather than measured.
pub fn strength_label(depth: u32) -> String {
    let s = chess_engine::strength::estimated_elo(depth);
    if s.measured { format!("≈ {} Elo", s.elo) } else { format!("≈ {} Elo (estimated)", s.elo) }
}

/// 12345678 -> "12,345,678"
pub fn with_commas(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn format_count(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => format!("{:.1}k", n as f64 / 1e3),
        1_000_000..1_000_000_000 => format!("{:.2}M", n as f64 / 1e6),
        _ => format!("{:.2}G", n as f64 / 1e9),
    }
}

impl ChessApp {
    pub fn new(ctx: &egui::Context, cfg: AppConfig) -> Self {
        egui_extras::install_image_loaders(ctx);
        theme::apply(ctx);
        let wake_ctx = ctx.clone();
        let engine = EngineHandle::spawn(EngineConfig { hash_mb: cfg.hash_mb, threads: cfg.threads }, move || {
            wake_ctx.request_repaint()
        });
        let wake_ctx = ctx.clone();
        let reviewer = ReviewHandle::spawn(256.min(cfg.hash_mb.max(16)), move || wake_ctx.request_repaint());
        let saved = cfg.settings.as_deref().map(Settings::load).unwrap_or_default();
        let time_control = cfg.time_control.unwrap_or(saved.time_control);
        let mut app = ChessApp {
            game: Game::new(),
            depth: cfg.depth.clamp(1, MAX_DEPTH),
            threads: cfg.threads.max(1),
            mode: cfg.mode,
            human: Color::White,
            side_pick: cfg.side,
            show_legal: saved.show_legal,
            paused: false,
            bot_delay: cfg.bot_delay,
            start_fen: cfg.fen.clone(),
            engine,
            job: None,
            thinking: None,
            last_search: None,
            pending_bot_move: None,
            hint: None,
            eval_white: None,
            board: BoardState::default(),
            promotion: None,
            view_ply: None,
            images: PieceImages::new(),
            fen_input: String::new(),
            message: None,
            result_dismissed: false,
            sounds: cfg.sounds && saved.sounds,
            sound: None,
            update_rx: cfg.check_updates.then(crate::update::check_in_background),
            update: None,
            update_dismissed: false,
            end_sounded: false,
            last_sound: None,
            bot_moves: 0,
            tab: cfg.start_tab,
            review: None,
            review_depth: cfg.review_depth.clamp(1, MAX_DEPTH),
            reviewer,
            library: cfg.games_dir.map(GameLibrary::new),
            record: None,
            record_tags: Vec::new(),
            games: Vec::new(),
            games_dirty: true,
            confirm_delete: None,
            pgn_input: String::new(),
            ctx: ctx.clone(),
            network: cfg.network,
            online: None,
            online_state: OnlineState::Idle,
            online_code_input: String::new(),
            online_error: None,
            draw_offered_to_me: false,
            i_offered_draw: false,
            rng: crate::Rng::from_time(),
            last_from_book: false,
            show_eval_bar: saved.show_eval_bar,
            auto_queen: saved.auto_queen,
            premoves: saved.premoves,
            premove: None,
            time_control,
            custom_time: saved.custom_time,
            custom_open: time_control.is_some_and(|t| !clock::PRESETS.contains(&t)),
            clock: None,
            hosted_clock: None,
            settings_path: cfg.settings.clone(),
            saved_settings: saved,
            sounds_for_run_only: !cfg.sounds,
            program: cfg.program.clone(),
            share_dir: cfg.share_dir.clone(),
            installed: cfg.installed.clone(),
            uninstall: None,
        };
        app.board.animate = app.saved_settings.animate;
        app.board.theme = app.saved_settings.board_theme;
        app.new_game();
        if let Some(fen) = cfg.fen
            && let Err(e) = app.load_fen(&fen)
        {
            app.message = Some(format!("Invalid --fen: {e}"));
        }
        app
    }

    // ------------------------------------------------------------ queries

    pub fn is_bot(&self, c: Color) -> bool {
        match self.mode {
            Mode::HumanVsBot => c != self.human,
            Mode::BotVsBot => true,
            Mode::HumanVsHuman | Mode::Online => false,
        }
    }

    /// Live count of positions searched by the running search, if any.
    pub fn live_positions(&self) -> Option<u64> {
        self.job.as_ref().map(|_| self.engine.nodes_searched())
    }

    pub fn is_thinking(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.purpose == Purpose::BotMove)
    }

    /// The opening of the game as shown on the board (follows the move list).
    pub fn opening(&self) -> Option<chess_engine::openings::Opening> {
        let n = self.game.ply_count();
        chess_engine::openings::of_game_at(&self.game, self.view_ply.unwrap_or(n))
    }

    pub fn is_reviewing(&self) -> bool {
        self.view_ply.is_some_and(|p| p < self.game.ply_count())
    }

    fn human_to_move(&self) -> bool {
        if self.mode == Mode::Online {
            return self.online_state == OnlineState::Playing
                && self.game.side_to_move() == self.human
                && self.game.result().is_none();
        }
        !self.is_bot(self.game.side_to_move()) && self.game.result().is_none()
    }

    pub fn status_text(&self) -> String {
        if let Some(r) = self.game.result() {
            return r.describe();
        }
        if self.mode == Mode::Online {
            return self.online_status();
        }
        let side = self.game.side_to_move();
        if self.is_thinking() {
            let d = self.thinking.as_ref().map_or(0, |i| i.depth);
            return format!("{} (bot) is thinking… depth {d}/{}", side.name(), self.depth);
        }
        if self.pending_bot_move.is_some() {
            return format!("{} (bot) is moving…", side.name());
        }
        if self.mode == Mode::BotVsBot && self.paused {
            return "Paused".into();
        }
        let check = if self.game.position().in_check() { " — check!" } else { "" };
        match self.mode {
            Mode::HumanVsBot if !self.is_bot(side) => format!("Your move ({}){check}", side.name()),
            _ => format!("{} to move{check}", side.name()),
        }
    }

    // ------------------------------------------------------------ engine plumbing

    fn cancel_job(&mut self) {
        if let Some(j) = self.job.take() {
            j.stop.store(true, Ordering::Relaxed);
        }
        self.pending_bot_move = None;
        self.thinking = None;
    }

    fn start_search(&mut self, purpose: Purpose) {
        self.cancel_job();
        let side = self.game.side_to_move();
        // With a clock running, the bot keeps to a share of its time.
        let movetime = match (&self.clock, purpose) {
            (Some(c), Purpose::BotMove) if c.running() == Some(side) => {
                Some(c.control.bot_budget(c.left(side, Instant::now())))
            }
            _ => None,
        };
        let id = self.engine.next_id();
        let stop = Arc::new(AtomicBool::new(false));
        self.engine.send(Request::Search(Box::new(SearchJob {
            id,
            purpose,
            pos: *self.game.position(),
            history: self.game.history_hashes(),
            depth: self.depth,
            movetime,
            threads: self.threads,
            stop: stop.clone(),
        })));
        self.job = Some(ActiveJob { id, purpose, stop, started: Instant::now(), ply: self.game.ply_count() });
    }

    /// Stop the current bot search and play the best move found so far.
    pub fn move_now(&mut self) {
        if let Some(j) = &self.job {
            j.stop.store(true, Ordering::Relaxed);
        }
    }

    pub fn request_hint(&mut self) {
        if self.mode != Mode::Online && self.human_to_move() && !self.is_reviewing() {
            self.hint = None;
            self.start_search(Purpose::Hint);
        }
    }

    /// Drain engine responses. Called every frame.
    pub fn poll_engine(&mut self) {
        while let Some(resp) = self.engine.try_recv() {
            match resp {
                Response::Info { id, info } => {
                    if let Some(j) = &self.job
                        && j.id == id
                    {
                        let side = self.game.position().side_to_move();
                        self.eval_white = Some(white_relative(info.score, side));
                        self.thinking = Some(info);
                    }
                }
                Response::Done { id, purpose, result } => {
                    let Some(j) = self.job.take_if(|j| j.id == id) else { continue };
                    if j.ply != self.game.ply_count() {
                        continue; // position changed under us
                    }
                    let side = self.game.side_to_move();
                    self.thinking = None;
                    self.last_from_book = false;
                    self.eval_white = Some(white_relative(result.score, side));
                    self.last_search = Some(LastSearch { result: result.clone(), ply: j.ply, purpose });
                    match (purpose, result.best_move) {
                        (Purpose::BotMove, Some(m)) => {
                            let ready = j.started + self.bot_delay;
                            self.pending_bot_move = Some((m, ready));
                        }
                        (Purpose::Hint, Some(m)) => self.hint = Some(m),
                        _ => {}
                    }
                }
            }
        }
    }

    /// Advance the game state machine: start bot searches, play bot moves.
    pub fn tick(&mut self) {
        self.poll_engine();
        self.poll_review();
        self.poll_online();
        self.end_sound();
        if let Some((m, ready)) = self.pending_bot_move
            && Instant::now() >= ready
        {
            self.pending_bot_move = None;
            self.play_move(m);
            self.bot_moves += 1;
        }
        self.sync_clock();
        self.check_flag();
        self.try_premove();
        let side = self.game.side_to_move();
        let wants_bot = self.is_bot(side)
            && self.game.result().is_none()
            && self.job.is_none()
            && self.pending_bot_move.is_none()
            && self.promotion.is_none()
            && !(self.mode == Mode::BotVsBot && self.paused);
        if wants_bot {
            // Bots open from a random book line, so their games differ.
            match self.book_move() {
                Some(m) => {
                    self.pending_bot_move = Some((m, Instant::now() + self.bot_delay));
                    self.last_from_book = true;
                }
                None => self.start_search(Purpose::BotMove),
            }
        }
    }

    /// A random opening-book move for the bot, in Bot vs Bot games.
    fn book_move(&mut self) -> Option<Move> {
        if self.mode != Mode::BotVsBot {
            return None;
        }
        chess_engine::book::pick(&self.game, self.rng.next_u64())
    }

    // ------------------------------------------------------------ clocks

    /// Should a clock be running now? Only once each side has moved, while
    /// the game is on (and not paused, and online only while connected).
    fn clock_should_run(&self) -> bool {
        self.clock.is_some()
            && self.game.result().is_none()
            && self.game.ply_count() >= 2
            && !(self.mode == Mode::BotVsBot && self.paused)
            && (self.mode != Mode::Online || self.online_state == OnlineState::Playing)
    }

    /// Start or stop the clocks to match the game.
    fn sync_clock(&mut self) {
        let run = self.clock_should_run();
        let side = self.game.side_to_move();
        let Some(c) = &mut self.clock else { return };
        let now = Instant::now();
        if !run {
            c.stop(now);
        } else if c.running() != Some(side) {
            c.start(side, now);
        }
    }

    /// `mover` just moved: their clock stops and gets the increment. Their
    /// time left, in milliseconds (for the online opponent).
    fn clock_moved(&mut self, mover: Color) -> Option<u64> {
        let left = self.clock.as_mut()?.moved(mover, Instant::now());
        self.sync_clock();
        Some(left.as_millis() as u64)
    }

    /// End the game when a clock runs out. Online, each player's own app
    /// decides when their time is up, and tells the other.
    fn check_flag(&mut self) {
        let Some(side) = self.clock.as_ref().and_then(|c| c.flagged(Instant::now())) else { return };
        if self.game.result().is_some() {
            return;
        }
        if self.mode == Mode::Online {
            if side != self.human {
                return;
            }
            if let Some(net) = &self.online {
                net.send(NetCmd::Flag);
            }
        }
        self.cancel_job();
        self.premove = None;
        self.promotion = None;
        self.game.time_out(side);
        self.sync_clock();
        self.autosave();
    }

    /// Choose the time control for new games. Before the first move, the
    /// current game takes it too.
    pub fn set_time_control(&mut self, tc: Option<TimeControl>) {
        self.time_control = tc;
        if self.mode != Mode::Online && self.game.ply_count() == 0 {
            self.clock = tc.map(Clock::new);
        }
    }

    // ------------------------------------------------------------ pre-moves

    /// May the user queue a pre-move now (it's the opponent's turn)?
    pub fn premove_allowed(&self) -> bool {
        let theirs = self.game.side_to_move() != self.human;
        self.premoves
            && self.game.result().is_none()
            && match self.mode {
                Mode::HumanVsBot => theirs,
                Mode::Online => theirs && self.online_state == OnlineState::Playing,
                Mode::BotVsBot | Mode::HumanVsHuman => false,
            }
    }

    /// Play the waiting pre-move once it's our turn, if it's legal; drop it if not.
    fn try_premove(&mut self) {
        if self.game.result().is_some() {
            self.premove = None;
        }
        if self.premove.is_none() || !self.human_to_move() || self.promotion.is_some() {
            return;
        }
        let Some((from, to)) = self.premove.take() else { return };
        let legal = self.game.legal_moves();
        let m = board::find_move(&legal, from, to, None)
            .or_else(|| board::find_move(&legal, from, to, Some(PieceType::Queen)));
        if let Some(m) = m {
            self.cancel_job(); // a pending hint is now stale
            self.play_move(m);
        }
    }

    // ------------------------------------------------------------ game actions

    pub fn play_move(&mut self, m: Move) {
        let ply = self.game.ply_count();
        let mover = self.game.side_to_move();
        if self.game.play(m).is_ok() {
            let left = self.clock_moved(mover);
            if self.mode == Mode::Online && mover == self.human {
                self.send_online_move(ply, m.to_uci(), left);
            }
            self.after_move();
        }
    }

    /// Bookkeeping after any move lands on the board.
    fn after_move(&mut self) {
        self.move_sound();
        self.hint = None;
        self.board.selected = None;
        self.view_ply = None;
        self.message = None;
        self.autosave();
    }

    fn play_sound(&mut self, s: Sound) {
        self.last_sound = Some(s);
        if self.sounds {
            self.sound.get_or_insert_with(SoundPlayer::spawn).play(s);
        }
    }

    /// The sound for the move just played. A move that ends the game is left to
    /// the end-of-game sound.
    fn move_sound(&mut self) {
        let Some(&m) = self.game.moves().last() else { return };
        if self.game.result().is_some() {
            return;
        }
        let s = if self.game.position().in_check() {
            Sound::Check
        } else if m.is_capture() {
            Sound::Capture
        } else if m.is_castle() {
            Sound::Castle
        } else {
            Sound::Move
        };
        self.play_sound(s);
    }

    /// Once per finished game: a chime, falling if you lost.
    fn end_sound(&mut self) {
        let Some(r) = self.game.result() else {
            self.end_sounded = false; // e.g. undone
            return;
        };
        if self.end_sounded {
            return;
        }
        self.end_sounded = true;
        let lost = match r {
            GameResult::Checkmate { .. } | GameResult::Resignation { .. } | GameResult::Timeout { .. } => {
                matches!(self.mode, Mode::HumanVsBot | Mode::Online) && r.winner() != Some(self.human)
            }
            _ => false,
        };
        self.play_sound(Sound::GameEnd { lost });
    }

    /// The user dropped/clicked a piece from `from` to `to`.
    pub fn user_move(&mut self, from: Square, to: Square) {
        if !self.human_to_move() {
            if self.premove_allowed() {
                self.premove = Some((from, to));
            }
            return;
        }
        self.premove = None;
        let legal = self.game.legal_moves();
        if board::is_promotion(&legal, from, to) {
            if self.auto_queen {
                if let Some(m) = board::find_move(&legal, from, to, Some(PieceType::Queen)) {
                    self.cancel_job();
                    self.play_move(m);
                }
            } else {
                self.promotion = Some((from, to));
            }
        } else if let Some(m) = board::find_move(&legal, from, to, None) {
            self.cancel_job(); // a pending hint is now stale
            self.play_move(m);
        }
    }

    pub fn choose_promotion(&mut self, pt: PieceType) {
        if let Some((from, to)) = self.promotion.take()
            && let Some(m) = board::find_move(&self.game.legal_moves(), from, to, Some(pt))
        {
            self.cancel_job();
            self.play_move(m);
        }
    }

    /// Undo one move, giving the time it took back too.
    fn take_back(&mut self) -> bool {
        if self.game.undo().is_none() {
            return false;
        }
        if let Some(c) = &mut self.clock {
            c.undo();
        }
        true
    }

    pub fn undo(&mut self) {
        if self.mode == Mode::Online {
            return; // no take-backs against a real opponent
        }
        self.cancel_job();
        self.promotion = None;
        self.premove = None;
        self.hint = None;
        self.view_ply = None;
        match self.mode {
            Mode::HumanVsBot => {
                // Take back until it's the human's turn again (at least one ply).
                if self.take_back() {
                    while self.game.side_to_move() != self.human && self.game.ply_count() > 0 {
                        self.take_back();
                    }
                }
            }
            Mode::BotVsBot => {
                self.paused = true;
                self.take_back();
            }
            Mode::HumanVsHuman | Mode::Online => {
                self.take_back();
            }
        }
        self.sync_clock();
        self.autosave();
    }

    pub fn resign(&mut self) {
        if self.game.result().is_none() {
            if self.mode == Mode::Online {
                if self.online_state != OnlineState::Playing {
                    return;
                }
                if let Some(net) = &self.online {
                    net.send(crate::online::NetCmd::Resign);
                }
            }
            self.cancel_job();
            let side = if matches!(self.mode, Mode::HumanVsBot | Mode::Online) {
                self.human
            } else {
                self.game.side_to_move()
            };
            self.game.resign(side);
            self.autosave();
        }
    }

    pub fn new_game(&mut self) {
        self.leave_online();
        let game = match &self.start_fen {
            Some(f) => Game::from_fen(f).unwrap_or_default(),
            None => Game::new(),
        };
        self.begin_game(game, resolve_side(self.side_pick));
    }

    /// Start `game` with the human playing `human`.
    fn begin_game(&mut self, game: Game, human: Color) {
        self.cancel_job();
        self.game = game;
        self.human = human;
        self.last_from_book = false;
        self.board.flipped = matches!(self.mode, Mode::HumanVsBot | Mode::Online) && self.human == Color::Black;
        self.board.selected = None;
        self.promotion = None;
        self.premove = None;
        // Online, the host's choice arrives with the opponent.
        self.clock = if self.mode == Mode::Online { None } else { self.time_control.map(Clock::new) };
        self.view_ply = None;
        self.hint = None;
        self.eval_white = None;
        self.last_search = None;
        self.paused = false;
        self.result_dismissed = false;
        self.end_sounded = false;
        self.start_record();
    }

    // ------------------------------------------------------------ saved games

    /// Player names for the PGN tags of the current mode.
    fn player_names(&self) -> (String, String) {
        let bot = "chess-rs".to_string();
        let human = "Human".to_string();
        match self.mode {
            Mode::HumanVsBot if self.human == Color::White => (human, bot),
            Mode::HumanVsBot => (bot, human),
            Mode::BotVsBot => (bot.clone(), bot),
            Mode::HumanVsHuman => (human.clone(), human),
            Mode::Online => online_ui::online_names(self.human),
        }
    }

    /// Begin a new game record: timestamp and players are fixed at the start.
    fn start_record(&mut self) {
        self.record = None;
        let (date, time) = utc_now();
        let (white, black) = self.player_names();
        self.record_tags = vec![
            ("Event".into(), if self.mode == Mode::Online { "chess-rs online game" } else { "chess-rs game" }.into()),
            ("Site".into(), "chess-rs".into()),
            ("Date".into(), date),
            ("Round".into(), "-".into()),
            ("White".into(), white),
            ("Black".into(), black),
            ("Time".into(), time),
            ("Mode".into(), self.mode.label().into()),
        ];
    }

    /// The current game as PGN, with tags.
    pub fn current_pgn(&self) -> PgnGame {
        let mut pgn = PgnGame::from_game(&self.game);
        pgn.tags = self.record_tags.clone();
        if matches!(self.mode, Mode::HumanVsBot | Mode::BotVsBot) {
            pgn.set_tag("BotDepth", self.depth.to_string());
        }
        pgn.set_tag("TimeControl", self.clock.as_ref().map_or("-".into(), |c| c.control.pgn()));
        pgn.set_tag("PlyCount", self.game.ply_count().to_string());
        match self.game.result() {
            Some(r) => pgn.set_tag("Termination", r.describe()),
            None => {
                pgn.set_tag("Termination", "unfinished");
                // So the game can be continued with the time each side had.
                if let Some(c) = &self.clock {
                    let now = Instant::now();
                    pgn.set_tag("WhiteClock", clock::pgn_clock(c.left(Color::White, now)));
                    pgn.set_tag("BlackClock", clock::pgn_clock(c.left(Color::Black, now)));
                }
            }
        }
        pgn
    }

    /// Save the current game after every change (no file for empty games).
    pub fn autosave(&mut self) {
        let Some(lib) = &self.library else { return };
        if self.game.ply_count() == 0 {
            if let Some(path) = self.record.take() {
                let _ = lib.delete(&path);
                self.games_dirty = true;
            }
            return;
        }
        let pgn = self.current_pgn();
        let path = self.record.get_or_insert_with(|| lib.new_path(&pgn)).clone();
        if let Err(e) = lib.save(&path, &pgn) {
            self.message = Some(format!("Could not save game: {e}"));
        }
        self.games_dirty = true;
    }

    pub fn load_fen(&mut self, fen: &str) -> Result<(), String> {
        let g = Game::from_fen(fen.trim())?;
        self.start_fen = Some(fen.trim().to_string());
        self.new_game();
        self.game = g;
        Ok(())
    }

    pub fn set_side(&mut self, s: SidePick) {
        self.side_pick = s;
    }

    pub fn set_mode(&mut self, m: Mode) {
        if self.mode == Mode::Online && m != Mode::Online {
            self.leave_online();
        }
        if m == Mode::Online {
            self.cancel_job();
        }
        self.mode = m;
    }

    // ------------------------------------------------------------ UI

    fn handle_keys(&mut self, ui: &Ui) {
        if self.tab == Tab::Review {
            self.review_keys(ui);
            return;
        }
        if self.tab != Tab::Play || ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (undo, flip, hint, new, left, right, home, end, esc, now) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, Key::Z),
                i.consume_key(egui::Modifiers::NONE, Key::F),
                i.consume_key(egui::Modifiers::NONE, Key::H),
                i.consume_key(egui::Modifiers::COMMAND, Key::N),
                i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft),
                i.consume_key(egui::Modifiers::NONE, Key::ArrowRight),
                i.consume_key(egui::Modifiers::NONE, Key::Home),
                i.consume_key(egui::Modifiers::NONE, Key::End),
                i.consume_key(egui::Modifiers::NONE, Key::Escape),
                i.consume_key(egui::Modifiers::NONE, Key::Space),
            )
        });
        if undo {
            self.undo();
        }
        if flip {
            self.board.flipped = !self.board.flipped;
        }
        if hint {
            self.request_hint();
        }
        if new && !self.online_active() {
            self.new_game();
        }
        let n = self.game.ply_count();
        let cur = self.view_ply.unwrap_or(n);
        if left {
            self.view_ply = Some(cur.saturating_sub(1));
        }
        if right {
            self.view_ply = if cur + 1 >= n { None } else { Some(cur + 1) };
        }
        if home {
            self.view_ply = Some(0);
        }
        if end {
            self.view_ply = None;
        }
        if esc {
            self.board.selected = None;
            self.promotion = None;
            self.premove = None;
        }
        if now && self.job.is_some() {
            self.move_now();
        }
    }

    /// Entire UI. Used by the eframe app and by the headless test harness.
    pub fn draw(&mut self, ui: &mut Ui) {
        self.tick();
        self.handle_keys(ui);

        egui::Panel::top("tabs")
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin { left: 16, right: 16, top: 8, bottom: 0 }))
            .show(ui, |ui| self.top_bar(ui));
        match self.tab {
            Tab::Play => {
                egui::Panel::right("side_panel")
                    .resizable(false)
                    .exact_size(384.0)
                    .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin {
                        left: 4,
                        right: 14,
                        top: 12,
                        bottom: 8,
                    }))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.side_panel(ui));
                    });
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin::same(12)))
                    .show(ui, |ui| self.board_area(ui));
            }
            Tab::Home => {
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin::same(16)))
                    .show(ui, |ui| self.home_tab(ui));
            }
            Tab::Games => {
                egui::CentralPanel::default().show(ui, |ui| self.games_tab(ui));
            }
            Tab::Review => {
                egui::Panel::right("review_panel")
                    .resizable(false)
                    .exact_size(384.0)
                    .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin {
                        left: 8,
                        right: 14,
                        top: 12,
                        bottom: 8,
                    }))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("review_scroll")
                            .auto_shrink(false)
                            .show(ui, |ui| self.review_side_panel(ui));
                    });
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(theme::BG).inner_margin(Margin::same(12)))
                    .show(ui, |ui| self.review_board_area(ui));
            }
        }
        if self.review.as_ref().is_some_and(|r| r.is_running()) {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }

        // Live "positions searched" counter while the engine works.
        if self.job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if let Some((_, ready)) = self.pending_bot_move {
            ui.ctx().request_repaint_after(ready.saturating_duration_since(Instant::now()));
        }
        if self.clock.as_ref().is_some_and(|c| c.running().is_some()) {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if self.uninstall.is_some() {
            self.uninstall_dialog(ui);
        }
        self.save_settings();
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            let icon =
                egui::Image::from_bytes("bytes://chess-rs/icon.svg", include_bytes!("../assets/icon.svg").as_slice())
                    .fit_to_exact_size(vec2(26.0, 26.0));
            ui.add(icon);
            ui.add_space(-10.0);
            ui.label(RichText::new("chess-rs").size(19.0).strong().color(INK));
            ui.add_space(8.0);
            let before = self.tab;
            for (tab, name) in
                [(Tab::Home, "Home"), (Tab::Play, "Play"), (Tab::Games, "Games"), (Tab::Review, "Game Review")]
            {
                let on = self.tab == tab;
                let text = RichText::new(name).size(16.0).color(if on { INK } else { MUTED });
                let resp = ui.add(
                    egui::Button::new(if on { text.strong() } else { text }).frame(false).min_size(vec2(0.0, 38.0)),
                );
                if on {
                    let r = resp.rect;
                    ui.painter().line_segment(
                        [egui::pos2(r.min.x + 4.0, r.max.y - 1.0), egui::pos2(r.max.x - 4.0, r.max.y - 1.0)],
                        egui::Stroke::new(3.0, ACCENT),
                    );
                }
                if resp.clicked() {
                    self.tab = tab;
                }
            }
            if self.tab != before && self.tab == Tab::Games {
                self.refresh_games();
            }
            self.update_notice(ui);
        });
        ui.add_space(2.0);
    }

    /// "chess-rs 0.2.0 is out · Download · ×", at the right of the top bar.
    fn update_notice(&mut self, ui: &mut Ui) {
        if let Some(rx) = &self.update_rx
            && let Ok(answer) = rx.try_recv()
        {
            self.update = answer;
            self.update_rx = None;
        }
        if self.update_rx.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(500));
        }
        let Some(rel) = self.update.clone().filter(|_| !self.update_dismissed) else { return };
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if ui
                .add(egui::Button::new(RichText::new("×").size(16.0).color(MUTED)).frame(false))
                .on_hover_text("Hide until next time")
                .clicked()
            {
                self.update_dismissed = true;
            }
            let download = egui::Button::new(RichText::new("Download").strong().color(theme::ON_ACCENT))
                .fill(ACCENT)
                .corner_radius(6.0);
            if ui.add(download).on_hover_text(&rel.url).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(&rel.url));
            }
            ui.label(
                RichText::new(format!("chess-rs {} is out (you have {})", rel.version, crate::update::CURRENT))
                    .color(INK),
            );
        });
    }

    /// Name and subtitle shown in a player's bar.
    fn player_label(&self, c: Color) -> (String, String) {
        let bot = || ("chess-rs bot".to_string(), format!("{} · {}", c.name(), strength_label(self.depth)));
        match self.mode {
            Mode::HumanVsBot if c == self.human => ("You".into(), c.name().into()),
            Mode::HumanVsBot | Mode::BotVsBot => bot(),
            Mode::HumanVsHuman => (format!("{} player", c.name()), "On this computer".into()),
            Mode::Online if c == self.human => ("You".into(), c.name().into()),
            Mode::Online => ("Opponent".into(), format!("{} · online", c.name())),
        }
    }

    /// The bar above or below the board: who plays this colour, what they have
    /// captured, their material lead, and whether it's their turn.
    fn player_bar(&self, ui: &mut Ui, c: Color, pos: &Position, width: f32, live: bool) {
        const KINDS: [PieceType; 5] =
            [PieceType::Pawn, PieceType::Knight, PieceType::Bishop, PieceType::Rook, PieceType::Queen];
        const VALUE: [i32; 5] = [1, 3, 3, 5, 9];
        let count = |col: Color, i: usize| pos.pieces(col, KINDS[i]).count_ones();
        let lead: i32 = (0..5).map(|i| VALUE[i] * (count(c, i) as i32 - count(c.flip(), i) as i32)).sum();
        let (name, sub) = self.player_label(c);
        // Captured: what this game started with, less what is left.
        let start = |i: usize| self.game.start_position().pieces(c.flip(), KINDS[i]).count_ones();
        let to_move = live
            && pos.side_to_move() == c
            && self.game.result().is_none()
            && (self.mode != Mode::Online || self.online_state == OnlineState::Playing);
        ui.allocate_ui_with_layout(vec2(width, 46.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(width);
            // Avatar: a tile in the player's colour with their king on it.
            let (r, _) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::hover());
            let tile = if c == Color::White {
                egui::Color32::from_rgb(0xe9, 0xe2, 0xd6)
            } else {
                egui::Color32::from_rgb(0x3d, 0x3a, 0x35)
            };
            ui.painter().rect_filled(r, 8.0, tile);
            if to_move {
                ui.painter().rect_stroke(r, 8.0, egui::Stroke::new(2.0, ACCENT), egui::StrokeKind::Outside);
            }
            self.images.get(Piece::new(c, PieceType::King)).paint_at(ui, r.shrink(4.0));
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(3.0);
                ui.label(RichText::new(name).size(15.5).strong().color(INK));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(RichText::new(sub).size(12.5).color(MUTED));
                    // Captured enemy pieces, grouped by kind, slightly overlapping, on a pill
                    // that contrasts with their colour.
                    let groups: Vec<(usize, u32)> =
                        (0..5).map(|i| (i, start(i).saturating_sub(count(c.flip(), i)))).filter(|g| g.1 > 0).collect();
                    if !groups.is_empty() {
                        const SZ: f32 = 19.0;
                        const STEP: f32 = 8.0;
                        let width: f32 = groups.iter().map(|g| SZ + STEP * (g.1 - 1) as f32).sum::<f32>()
                            + 5.0 * (groups.len() - 1) as f32
                            + 12.0;
                        ui.add_space(10.0);
                        let (pill, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
                        let bg = if c.flip() == Color::Black {
                            Color32::from_rgb(0xd9, 0xd0, 0xc2)
                        } else {
                            Color32::from_rgb(0x45, 0x41, 0x3b)
                        };
                        ui.painter().rect_filled(pill, 11.0, bg);
                        let mut x = pill.min.x + 6.0;
                        for &(i, n) in &groups {
                            for k in 0..n {
                                let at = egui::Rect::from_min_size(
                                    egui::pos2(x + STEP * k as f32, pill.center().y - SZ / 2.0),
                                    vec2(SZ, SZ),
                                );
                                self.images.get(Piece::new(c.flip(), KINDS[i])).paint_at(ui, at);
                            }
                            x += SZ + STEP * (n - 1) as f32 + 5.0;
                        }
                    }
                    if lead > 0 {
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("+{lead}")).size(12.5).strong().color(MUTED));
                    }
                });
            });
            if let Some(clock) = &self.clock {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let left = clock.left(c, Instant::now());
                    let active = clock.running() == Some(c);
                    let low = left < Duration::from_secs(20);
                    let (bg, fg) = match (active, low) {
                        (true, true) => (theme::LOSS, Color32::WHITE),
                        (true, false) => (Color32::from_rgb(0xef, 0xe9, 0xdf), Color32::from_rgb(0x26, 0x24, 0x21)),
                        (false, _) => (RAISED, if low { theme::LOSS } else { MUTED }),
                    };
                    let galley =
                        ui.painter().layout_no_wrap(clock::format_clock(left), egui::FontId::monospace(21.0), fg);
                    let (r, _) = ui.allocate_exact_size(vec2(galley.size().x.max(76.0) + 24.0, 36.0), Sense::hover());
                    ui.painter().rect_filled(r, 8.0, bg);
                    ui.painter().galley(r.center() - galley.size() / 2.0, galley, fg);
                });
            } else if to_move {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let text = if self.is_thinking() {
                        "Thinking…"
                    } else if self.is_bot(c) {
                        "Moving"
                    } else {
                        "To move"
                    };
                    let galley = ui.painter().layout_no_wrap(text.into(), egui::FontId::proportional(12.5), INK);
                    let (r, _) = ui.allocate_exact_size(vec2(galley.size().x + 22.0, 24.0), Sense::hover());
                    ui.painter().rect_filled(r, 12.0, ACCENT_DIM);
                    ui.painter().galley(r.center() - galley.size() / 2.0, galley, INK);
                });
            }
        });
    }

    fn board_area(&mut self, ui: &mut Ui) {
        let avail = ui.available_size();
        let bar_h = 46.0 + 6.0;
        // Nothing is analysed during an online game, so the bar would say nothing.
        let show_eval_bar = self.show_eval_bar && self.mode != Mode::Online;
        let eval_w = if show_eval_bar { board::EVAL_BAR_WIDTH + 10.0 } else { 0.0 };
        let size = (avail.x - eval_w - 16.0).min(avail.y - 2.0 * bar_h - 8.0).max(160.0);
        let left = ((avail.x - size - eval_w) / 2.0).max(0.0);

        let n = self.game.ply_count();
        let shown_ply = self.view_ply.unwrap_or(n).min(n);
        let pos = *self.game.position_at(shown_ply);
        let last_move = shown_ply.checked_sub(1).map(|i| self.game.moves()[i]);
        let interactive = shown_ply == n && self.human_to_move() && self.promotion.is_none();
        // On the opponent's turn the user may line up a pre-move.
        let premoving = shown_ply == n && !interactive && self.premove_allowed();
        let legal = if interactive {
            self.game.legal_moves().to_vec()
        } else if premoving {
            board::premove_targets(&pos, self.human)
        } else {
            Vec::new()
        };
        // A right click on the board cancels the pre-move.
        if self.premove.is_some()
            && ui.input(|i| {
                i.pointer.button_pressed(egui::PointerButton::Secondary)
                    && i.pointer.latest_pos().is_some_and(|p| self.board.rect.contains(p))
            })
        {
            self.premove = None;
        }
        let bottom = if self.board.flipped { Color::Black } else { Color::White };
        let live = shown_ply == n;

        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| {
            ui.add_space(left + eval_w);
            self.player_bar(ui, bottom.flip(), &pos, size, live);
        });
        ui.horizontal(|ui| {
            ui.add_space(left);
            let (frac, label) = match self.eval_white {
                Some(s) => (
                    match mate_in(s) {
                        Some(m) if m > 0 => 1.0,
                        Some(_) => 0.0,
                        None => 1.0 / (1.0 + (-(s as f32) / 400.0).exp()),
                    },
                    format_score(s),
                ),
                None => (0.5, String::new()),
            };
            if show_eval_bar {
                board::eval_bar(ui, size, frac, &label, self.board.flipped);
                ui.add_space(10.0);
            }
            let view = BoardView {
                pos: &pos,
                last_move,
                legal: &legal,
                hint: if shown_ply == n { self.hint } else { None },
                show_legal: self.show_legal,
                images: &self.images,
                arrows: &[],
                badge: None,
                premove: if shown_ply == n { self.premove } else { None },
            };
            if let Some((from, to)) = board::board_ui(ui, &mut self.board, &view, size) {
                self.user_move(from, to);
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(left + eval_w);
            self.player_bar(ui, bottom, &pos, size, live);
        });

        self.overlays(ui);
    }

    /// Headline and detail for the game-over card, from the player's point of view.
    fn result_text(&self, r: GameResult) -> (String, &'static str, Color32) {
        let how = match r {
            GameResult::Checkmate { .. } => "by checkmate",
            GameResult::Resignation { .. } => "by resignation",
            GameResult::Stalemate => "by stalemate",
            GameResult::FiftyMoveRule => "by the fifty-move rule",
            GameResult::ThreefoldRepetition => "by threefold repetition",
            GameResult::InsufficientMaterial => "by insufficient material",
            GameResult::Agreement => "by agreement",
            GameResult::Timeout { .. } => "on time",
            GameResult::TimeoutVsInsufficientMaterial => "time ran out, but the winner couldn't checkmate",
        };
        let winner = r.winner();
        let personal = matches!(self.mode, Mode::HumanVsBot | Mode::Online);
        match winner {
            Some(w) if personal && w == self.human => ("You won".into(), how, theme::WIN),
            Some(_) if personal => ("You lost".into(), how, theme::LOSS),
            Some(w) => (format!("{} wins", w.name()), how, INK),
            None => ("Draw".into(), how, INK),
        }
    }

    fn overlays(&mut self, ui: &mut Ui) {
        let rect = self.board.rect;
        if let Some((_, to)) = self.promotion {
            let color = self.game.side_to_move();
            let sq = self.board.square_rect(to);
            let size = self.board.square_size();
            egui::Area::new(egui::Id::unique("chess-rs-promotion"))
                .order(egui::Order::Foreground)
                .fixed_pos(egui::pos2(
                    sq.min.x.clamp(rect.min.x, rect.max.x - size * 1.1),
                    rect.center().y - size * 2.2,
                ))
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).inner_margin(Margin::same(10)).show(ui, |ui| {
                        theme::title(ui, "Promote to");
                        for pt in PROMOTION_CHOICES {
                            let img = self
                                .images
                                .get(Piece::new(color, pt))
                                .clone()
                                .fit_to_exact_size(vec2(size * 0.8, size * 0.8));
                            let name = match pt {
                                PieceType::Queen => "Queen",
                                PieceType::Rook => "Rook",
                                PieceType::Bishop => "Bishop",
                                _ => "Knight",
                            };
                            if ui.add(egui::Button::image_and_text(img, name).min_size(vec2(size * 2.2, 0.0))).clicked()
                            {
                                self.choose_promotion(pt);
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.promotion = None;
                        }
                    });
                });
        }
        if let Some(r) = self.game.result()
            && !self.is_reviewing()
            && !self.result_dismissed
        {
            let (headline, how, color) = self.result_text(r);
            let online = self.mode == Mode::Online;
            egui::Area::new(egui::Id::unique("chess-rs-result"))
                .order(egui::Order::Foreground)
                .pivot(egui::Align2::CENTER_CENTER)
                .fixed_pos(rect.center())
                .show(ui.ctx(), |ui| {
                    egui::Frame::window(ui.style()).inner_margin(Margin::same(20)).show(ui, |ui| {
                        ui.set_width(260.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(headline).size(28.0).strong().color(color));
                            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                if ui
                                    .add(egui::Button::new(RichText::new("×").size(20.0).color(MUTED)).frame(false))
                                    .on_hover_text("Close, to look at the final position")
                                    .clicked()
                                {
                                    self.result_dismissed = true;
                                }
                            });
                        });
                        ui.label(RichText::new(how).size(15.0).color(MUTED));
                        ui.add_space(10.0);
                        if !online && theme::primary_button(ui, "Play again").clicked() {
                            self.new_game();
                        }
                        let review = egui::Button::new("Review game");
                        if ui
                            .add_sized([ui.available_width(), 36.0], review)
                            .on_hover_text("Accuracy, mistakes and better moves")
                            .clicked()
                        {
                            self.review_current_game();
                        }
                    });
                });
        }
    }

    fn side_panel(&mut self, ui: &mut Ui) {
        let mut mode = self.mode;
        let modes: Vec<(Mode, &str)> = Mode::ALL.iter().map(|&m| (m, m.label())).collect();
        if theme::segmented(ui, &mut mode, &modes, 2) {
            self.set_mode(mode);
        }
        ui.add_space(4.0);

        if self.mode == Mode::Online {
            theme::card(ui, |ui| self.online_panel(ui));
            theme::card(ui, |ui| {
                self.status_lines(ui);
                self.move_list(ui);
                self.move_nav(ui);
            });
            self.board_options(ui);
            self.position_section(ui);
            self.about_section(ui);
            return;
        }

        theme::card(ui, |ui| {
            self.status_lines(ui);
            self.move_list(ui);
            self.move_nav(ui);
            ui.add_space(2.0);
            self.actions(ui);
        });

        theme::card(ui, |ui| {
            theme::title(ui, "Set up a game");
            if self.mode == Mode::HumanVsBot {
                let mut side = self.side_pick;
                let options = [(SidePick::White, "White"), (SidePick::Black, "Black"), (SidePick::Random, "Random")];
                if theme::segmented(ui, &mut side, &options, 3) {
                    self.side_pick = side;
                }
            }
            if matches!(self.mode, Mode::HumanVsBot | Mode::BotVsBot) {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Bot strength").color(MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(strength_label(self.depth)).size(17.0).strong().color(INK))
                            .on_hover_text(
                                "Estimated rating at this depth, from games against Stockfish at calibrated strengths \
                             (CCRL scale; a rough guide to human ratings). Deeper depths are extrapolated.",
                            );
                    });
                });
                ui.add(egui::Slider::new(&mut self.depth, 1..=MAX_DEPTH).text("depth"))
                    .on_hover_text("How many moves ahead the bot looks (plies)");
                if self.depth >= 22 {
                    ui.label(
                        RichText::new("Deep search: moves may take a long time. Use Move now to cut it short.")
                            .small()
                            .color(MUTED),
                    );
                }
                ui.add_space(4.0);
            }
            self.time_control_picker(ui);
            ui.add_space(4.0);
            if theme::primary_button(ui, "Start game")
                .on_hover_text("A new game with these settings (Ctrl+N)")
                .clicked()
            {
                self.new_game();
            }
        });

        egui::CollapsingHeader::new(RichText::new("Engine details").color(MUTED)).default_open(false).show(ui, |ui| {
            let max_threads = default_threads().max(self.threads);
            ui.add(egui::Slider::new(&mut self.threads, 1..=max_threads).text("threads"))
                .on_hover_text("CPU cores the bot uses");
            self.engine_info(ui);
        });
        self.board_options(ui);
        self.position_section(ui);
        self.about_section(ui);
    }

    fn board_options(&mut self, ui: &mut Ui) {
        egui::CollapsingHeader::new(RichText::new("Board options").color(MUTED)).default_open(false).show(ui, |ui| {
            let themes = BoardTheme::ALL.map(|t| (t, t.label()));
            theme::segmented(ui, &mut self.board.theme, &themes, 4);
            ui.checkbox(&mut self.show_eval_bar, "Show evaluation bar")
                .on_hover_text("The bar beside the board showing who is better, from the bot's searches");
            ui.checkbox(&mut self.show_legal, "Show legal moves");
            ui.checkbox(&mut self.auto_queen, "Always promote to a queen")
                .on_hover_text("Skip the promotion choice: pawns become queens");
            ui.checkbox(&mut self.premoves, "Pre-moves").on_hover_text(
                "Make your next move while the opponent is thinking: it's played the moment it's your \
                 turn, if it's legal then. Right-click the board or press Esc to cancel it.",
            );
            ui.checkbox(&mut self.board.animate, "Animate moves");
            ui.checkbox(&mut self.sounds, "Move sounds");
        });
    }

    /// The time-control buttons and, for Custom, its sliders.
    pub(crate) fn time_control_picker(&mut self, ui: &mut Ui) {
        let current = match self.time_control {
            _ if self.custom_open => ClockChoice::Custom,
            None => ClockChoice::Off,
            Some(tc) => clock::PRESETS.iter().position(|p| *p == tc).map_or(ClockChoice::Custom, ClockChoice::Preset),
        };
        let labels: Vec<String> = clock::PRESETS.iter().map(TimeControl::label).collect();
        // Two rows: the Blitz presets and No clock, the Rapid presets and Custom.
        let preset = |i: usize| (ClockChoice::Preset(i), labels[i].as_str());
        let options: Vec<(ClockChoice, &str)> = (0..4)
            .map(preset)
            .chain([(ClockChoice::Off, "Off")])
            .chain((4..8).map(preset))
            .chain([(ClockChoice::Custom, "Custom")])
            .collect();
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Time control").color(MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let what = self.time_control.map_or("No clock".to_string(), |t| format!("{} · {}", t.category(), t.label()));
                ui.label(RichText::new(what).strong().color(INK))
                    .on_hover_text("Blitz: 3 to 9 minutes each. Rapid: 10 to 60. The second number is the seconds added after every move.");
            });
        });
        let mut choice = current;
        if theme::segmented(ui, &mut choice, &options, 5) && choice != current {
            self.custom_open = choice == ClockChoice::Custom;
            match choice {
                ClockChoice::Preset(i) => self.set_time_control(Some(clock::PRESETS[i])),
                ClockChoice::Off => self.set_time_control(None),
                ClockChoice::Custom => self.set_time_control(Some(self.custom_time)),
            }
        }
        if self.custom_open {
            let mut minutes = (self.custom_time.base.as_secs() / 60).max(1);
            let mut inc = self.custom_time.increment.as_secs();
            let a = ui.add(egui::Slider::new(&mut minutes, 1..=clock::MAX_MINUTES).text("minutes each"));
            let b = ui.add(egui::Slider::new(&mut inc, 0..=clock::MAX_INCREMENT).text("seconds per move"));
            if a.changed() || b.changed() {
                self.custom_time = TimeControl::minutes(minutes, inc);
                self.set_time_control(Some(self.custom_time));
            }
        }
        if self.mode != Mode::Online && self.clock.as_ref().map(|c| c.control) != self.time_control {
            ui.label(RichText::new("The new clock starts with your next game.").small().color(MUTED));
        }
    }

    // ------------------------------------------------------------ settings

    fn current_settings(&self) -> Settings {
        Settings {
            show_eval_bar: self.show_eval_bar,
            auto_queen: self.auto_queen,
            premoves: self.premoves,
            show_legal: self.show_legal,
            animate: self.board.animate,
            board_theme: self.board.theme,
            sounds: if self.sounds_for_run_only { self.saved_settings.sounds } else { self.sounds },
            time_control: self.time_control,
            custom_time: self.custom_time,
        }
    }

    /// Save the preferences when they change.
    fn save_settings(&mut self) {
        if self.sounds_for_run_only && self.sounds {
            self.sounds_for_run_only = false; // turned back on by hand: remember again
        }
        let now = self.current_settings();
        if now == self.saved_settings {
            return;
        }
        if let Some(path) = &self.settings_path
            && let Err(e) = now.save(path)
        {
            self.message = Some(format!("Could not save settings: {e}"));
        }
        self.saved_settings = now;
    }

    // ------------------------------------------------------------ uninstall

    fn about_section(&mut self, ui: &mut Ui) {
        egui::CollapsingHeader::new(RichText::new("About chess-rs").color(MUTED)).default_open(false).show(ui, |ui| {
            ui.label(format!("chess-rs {}", crate::update::CURRENT));
            if ui
                .button("Uninstall chess-rs…")
                .on_hover_text("Remove chess-rs from this computer: the app, chess-cli, your saved games and settings")
                .clicked()
            {
                self.open_uninstall();
            }
        });
    }

    fn uninstall_plan(&self, keep_games: bool) -> uninstall::Plan {
        let exe = self.program.clone().or_else(|| std::env::current_exe().ok()).unwrap_or_default();
        let data = DataFiles {
            games_dir: self.library.as_ref().map(|l| l.dir().to_path_buf()),
            settings: self.settings_path.clone(),
            share_dir: self.share_dir.clone(),
            installed: self.installed.clone(),
        };
        uninstall::plan(&exe, &data, keep_games)
    }

    /// Show the Uninstall window (nothing is deleted until it's confirmed).
    pub fn open_uninstall(&mut self) {
        let plan = self.uninstall_plan(false);
        let games = plan.games;
        self.uninstall = Some(UninstallDialog { keep_games: false, plan, games, report: None });
    }

    /// Keep or delete saved games when uninstalling.
    pub fn set_uninstall_keep_games(&mut self, keep: bool) {
        let plan = self.uninstall_plan(keep);
        if let Some(d) = &mut self.uninstall {
            d.keep_games = keep;
            d.plan = plan;
        }
    }

    /// Delete everything the Uninstall window lists.
    pub fn confirm_uninstall(&mut self) {
        let Some(d) = &mut self.uninstall else { return };
        if d.report.is_some() {
            return;
        }
        d.report = Some(uninstall::run(&d.plan));
        // Don't write anything back: no more saved games or settings.
        self.library = None;
        self.record = None;
        self.settings_path = None;
    }

    fn uninstall_dialog(&mut self, ui: &mut Ui) {
        let Some(d) = &self.uninstall else { return };
        let (keep, games, report) = (d.keep_games, d.games, d.report.clone());
        let items: Vec<PathBuf> = d
            .plan
            .items()
            .into_iter()
            .filter(|p| !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pgn")))
            .collect();
        let games_dir = self.library.as_ref().map(|l| l.dir().display().to_string());
        let note = d.plan.note.clone();
        let (mut close, mut uninstall, mut keep_now) = (false, false, keep);
        egui::Modal::new(egui::Id::unique("chess-rs-uninstall")).show(ui.ctx(), |ui| {
            ui.set_width(460.0);
            match &report {
                None => {
                    ui.label(RichText::new("Uninstall chess-rs?").size(22.0).strong().color(INK));
                    ui.add_space(6.0);
                    ui.label("This removes from this computer:");
                    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                        for p in &items {
                            ui.label(RichText::new(p.display().to_string()).monospace().small());
                        }
                        if games > 0 && !keep {
                            let dir = games_dir.clone().unwrap_or_default();
                            ui.label(RichText::new(format!("{games} saved games in {dir}")).monospace().small());
                        }
                    });
                    if let Some(n) = &note {
                        ui.label(RichText::new(n).small().color(MUTED));
                    }
                    if games > 0 {
                        ui.checkbox(&mut keep_now, format!("Keep my saved games ({games})"));
                    }
                    ui.label(RichText::new("This can't be undone.").color(theme::LOSS));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let button = egui::Button::new(RichText::new("Uninstall").strong().color(Color32::WHITE))
                            .fill(theme::LOSS)
                            .min_size(vec2(120.0, 34.0));
                        if ui.add(button).clicked() {
                            uninstall = true;
                        }
                        if ui.add(egui::Button::new("Cancel").min_size(vec2(100.0, 34.0))).clicked() {
                            close = true;
                        }
                    });
                }
                Some(r) => {
                    if r.failed.is_empty() {
                        ui.label(RichText::new("chess-rs has been removed").size(22.0).strong().color(INK));
                    } else {
                        ui.label(RichText::new("Some files could not be removed").size(22.0).strong().color(INK));
                        for (p, e) in &r.failed {
                            ui.label(RichText::new(format!("{}: {e}", p.display())).monospace().small());
                        }
                    }
                    if !r.after_exit.is_empty() {
                        ui.label("The program itself goes as soon as chess-rs closes.");
                    }
                    ui.add_space(8.0);
                    if theme::primary_button(ui, "Close chess-rs").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        });
        if keep_now != keep {
            self.set_uninstall_keep_games(keep_now);
        }
        if uninstall {
            self.confirm_uninstall();
        }
        if close {
            self.uninstall = None;
        }
    }

    /// Status line plus the search counter. Always the same height, so the
    /// panel doesn't jump as searches start and stop.
    fn status_lines(&self, ui: &mut Ui) {
        let (status_color, dot) = if self.game.result().is_some() {
            (Color32::from_rgb(0xe6, 0xb0, 0x4a), Color32::from_rgb(0xe6, 0xb0, 0x4a))
        } else if self.is_thinking() {
            (INK, ACCENT)
        } else {
            (INK, theme::WIN)
        };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.5, dot);
            // Wrapped: a long line would push the whole panel wider than its space.
            let text = RichText::new(self.status_text()).size(16.0).strong().color(status_color);
            ui.add(egui::Label::new(text).wrap());
        });
        if let Some(o) = self.opening() {
            ui.label(RichText::new(format!("{} · {}", o.eco, o.name)).size(13.0).color(INK))
                .on_hover_text("The opening, named from the position on the board");
        }
        if self.mode != Mode::Online {
            let (what, n, secs) = match (self.live_positions(), &self.job, &self.last_search) {
                (Some(n), Some(job), _) => {
                    let what =
                        if job.purpose == Purpose::Hint { "Hint: positions searched" } else { "Positions searched" };
                    (what, n, job.started.elapsed().as_secs_f64())
                }
                (_, _, Some(l)) => ("Last search", l.result.nodes, l.result.time.as_secs_f64()),
                _ => ("Positions searched", 0, 0.0),
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{what}: {}", with_commas(n))).size(13.0).color(MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{}/s · {:.1}s", format_count((n as f64 / secs.max(1e-3)) as u64), secs))
                            .size(13.0)
                            .color(MUTED),
                    );
                });
            });
        }
        if let Some(m) = &self.message {
            ui.label(RichText::new(m).size(13.0).color(MUTED));
        }
        ui.add_space(2.0);
    }

    /// First / previous / next / last buttons for stepping through the game.
    fn move_nav(&mut self, ui: &mut Ui) {
        let n = self.game.ply_count();
        let shown = self.view_ply.unwrap_or(n).min(n);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let w = (ui.available_width() - 18.0) / 4.0;
            let nav = |ui: &mut Ui, text: &str, tip: &str| {
                ui.add(egui::Button::new(RichText::new(text).size(17.0)).min_size(vec2(w, 32.0)))
                    .on_hover_text(tip)
                    .clicked()
            };
            if nav(ui, "«", "First position (Home)") {
                self.view_ply = Some(0);
            }
            if nav(ui, "‹", "Previous move (Left arrow)") {
                self.view_ply = Some(shown.saturating_sub(1));
            }
            if nav(ui, "›", "Next move (Right arrow)") {
                self.view_ply = if shown + 1 >= n { None } else { Some(shown + 1) };
            }
            if nav(ui, "»", "Current position (End)") {
                self.view_ply = None;
            }
        });
    }

    /// Game actions for the current mode.
    fn actions(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let b = |text: &str| egui::Button::new(text).min_size(vec2(0.0, 32.0));
            if matches!(self.mode, Mode::HumanVsBot | Mode::BotVsBot)
                && ui
                    .add_enabled(self.is_thinking(), b("Move now"))
                    .on_hover_text("Play the best move found so far (Space)")
                    .clicked()
            {
                self.move_now();
            }
            if self.mode == Mode::BotVsBot {
                let label = if self.paused { "Resume" } else { "Pause" };
                if ui.add(b(label)).clicked() {
                    self.paused = !self.paused;
                }
            }
            if ui.add_enabled(self.game.ply_count() > 0, b("Undo")).on_hover_text("Ctrl+Z").clicked() {
                self.undo();
            }
            if self.job.as_ref().is_some_and(|j| j.purpose == Purpose::Hint) {
                // A deep hint can take long: let the user have what it found so far.
                let tip = "Stop searching and show the best move found so far (Space)";
                if ui.add(b("Show hint")).on_hover_text(tip).clicked() {
                    self.move_now();
                }
            } else if self.mode != Mode::BotVsBot
                && ui.add_enabled(self.human_to_move(), b("Hint")).on_hover_text("H").clicked()
            {
                self.request_hint();
            }
            if ui.add(b("Flip")).on_hover_text("F").clicked() {
                self.board.flipped = !self.board.flipped;
            }
            if ui.add(b("New game")).on_hover_text("Start again with the settings below (Ctrl+N)").clicked() {
                self.new_game();
            }
            if self.mode != Mode::BotVsBot && ui.add_enabled(self.game.result().is_none(), b("Resign")).clicked() {
                self.resign();
            }
            if ui
                .add_enabled(self.game.ply_count() > 0, b("Game review"))
                .on_hover_text("Analyse this game: accuracy, mistakes, best moves")
                .clicked()
            {
                self.review_current_game();
            }
        });
    }

    fn position_section(&mut self, ui: &mut Ui) {
        egui::CollapsingHeader::new(RichText::new("Position (FEN / PGN)").color(MUTED)).default_open(false).show(
            ui,
            |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Copy FEN").clicked() {
                        ui.ctx().copy_text(self.game.position().to_fen());
                        self.message = Some("FEN copied to clipboard".into());
                    }
                    if ui.button("Copy PGN").clicked() {
                        ui.ctx().copy_text(self.current_pgn().to_pgn());
                        self.message = Some("PGN copied to clipboard".into());
                    }
                });
                ui.add(
                    egui::TextEdit::singleline(&mut self.fen_input)
                        .hint_text("Paste a FEN…")
                        .desired_width(f32::INFINITY),
                );
                // An online game's position is fixed once hosted or joined.
                if ui.add_enabled(!self.online_active(), egui::Button::new("Load FEN")).clicked() {
                    let fen = self.fen_input.clone();
                    match self.load_fen(&fen) {
                        Ok(()) => self.message = Some("Position loaded".into()),
                        Err(e) => self.message = Some(format!("Invalid FEN: {e}")),
                    }
                }
            },
        );
    }

    fn engine_info(&self, ui: &mut Ui) {
        if self.last_from_book && self.thinking.is_none() {
            ui.label(RichText::new("Opening book move (no search)").weak());
            return;
        }
        let base_ply = self.job.as_ref().map(|j| j.ply).or(self.last_search.as_ref().map(|l| l.ply));
        let base = base_ply.map(|p| *self.game.position_at(p));
        let (depth, seldepth, score, nodes, nps, time, pv, source, hashfull) = if let Some(i) = &self.thinking {
            let label =
                if self.job.as_ref().is_some_and(|j| j.purpose == Purpose::Hint) { "hint search" } else { "searching" };
            (i.depth, i.seldepth, i.score, i.nodes, i.nps(), i.time, i.pv.clone(), label, Some(i.hashfull))
        } else if let Some(l) = &self.last_search {
            let r = &l.result;
            (r.depth, r.seldepth, r.score, r.nodes, r.nps(), r.time, r.pv.clone(), "search", None)
        } else {
            ui.label(RichText::new("No search yet").weak());
            return;
        };
        let side = base.map_or(Color::White, |p| p.side_to_move());
        // While searching, show the live totals rather than the last finished depth's.
        let (nodes, nps, time) = match (self.live_positions(), &self.job) {
            (Some(n), Some(j)) => {
                let t = j.started.elapsed();
                (n, (n as f64 / t.as_secs_f64().max(1e-3)) as u64, t)
            }
            _ => (nodes, nps, time),
        };
        egui::Grid::new("engine_grid").num_columns(2).spacing([16.0, 2.0]).show(ui, |ui| {
            ui.label("Depth");
            ui.monospace(format!("{depth} / sel {seldepth}"));
            ui.end_row();
            ui.label("Score");
            ui.monospace(format_score(white_relative(score, side)));
            ui.end_row();
            ui.label("Nodes");
            ui.monospace(format_count(nodes));
            ui.end_row();
            ui.label("Speed");
            ui.monospace(format!("{}n/s", format_count(nps)));
            ui.end_row();
            ui.label("Time");
            ui.monospace(format!("{:.2}s", time.as_secs_f64()));
            ui.end_row();
            if let Some(h) = hashfull {
                ui.label("Hash");
                ui.monospace(format!("{:.1}%", h as f64 / 10.0));
                ui.end_row();
            }
            ui.label("Source");
            ui.monospace(source);
            ui.end_row();
        });
        if let Some(b) = base {
            let sans = line_to_san(&b, &pv);
            if !sans.is_empty() {
                ui.add(egui::Label::new(RichText::new(format!("PV: {}", sans.join(" "))).monospace().small()).wrap());
            }
        }
    }

    fn move_list(&mut self, ui: &mut Ui) {
        let start = *self.game.start_position();
        let sans = self.game.san_moves().to_vec();
        let shown = self.view_ply.unwrap_or(sans.len());
        // Rows of (move number, White's ply index, Black's ply index); plies count from 1.
        let mut rows: Vec<(u16, Option<usize>, Option<usize>)> = Vec::new();
        let mut number = start.fullmove_number();
        let mut i = 0;
        if start.side_to_move() == Color::Black && !sans.is_empty() {
            rows.push((number, None, Some(1)));
            number += 1;
            i = 1;
        }
        while i < sans.len() {
            rows.push((number, Some(i + 1), (i + 1 < sans.len()).then_some(i + 2)));
            number += 1;
            i += 2;
        }
        egui::Frame::new().fill(theme::WELL).corner_radius(10).inner_margin(Margin::same(4)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt("moves")
                .min_scrolled_height(168.0)
                .max_height(168.0)
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if rows.is_empty() {
                        ui.add_space(8.0);
                        ui.label(RichText::new("  No moves yet").color(MUTED));
                        return;
                    }
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    let col = ((ui.available_width() - 44.0) / 2.0).max(40.0);
                    for (k, &(num, w, b)) in rows.iter().enumerate() {
                        let fill = if k % 2 == 1 { RAISED.gamma_multiply(0.55) } else { Color32::TRANSPARENT };
                        egui::Frame::new().fill(fill).corner_radius(6).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_sized(
                                    [40.0, 28.0],
                                    egui::Label::new(RichText::new(format!("{num}.")).color(MUTED)),
                                );
                                for ply in [w, b] {
                                    let Some(ply) = ply else {
                                        ui.add_sized([col, 28.0], egui::Label::new(RichText::new("…").color(MUTED)));
                                        continue;
                                    };
                                    let on = shown == ply;
                                    let text = RichText::new(&sans[ply - 1]).size(15.5).color(INK);
                                    let cell = egui::Button::new(if on { text.strong() } else { text })
                                        .fill(if on { ACCENT_DIM } else { Color32::TRANSPARENT })
                                        .corner_radius(6)
                                        .min_size(vec2(col, 28.0));
                                    if ui.add(cell).clicked() {
                                        self.view_ply = if ply == sans.len() { None } else { Some(ply) };
                                    }
                                }
                            });
                        });
                    }
                });
        });
        if let Some(r) = self.game.result() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(r.pgn()).strong().color(INK));
                ui.label(RichText::new(r.describe()).color(MUTED));
            });
        }
    }

    /// Stop the engine and network threads.
    pub fn shutdown(&mut self) {
        if let Some(mut net) = self.online.take() {
            net.shutdown();
        }
        self.cancel_job();
        self.engine.shutdown();
    }
}

impl eframe::App for ChessApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    fn on_exit(&mut self) {
        self.shutdown();
    }
}
