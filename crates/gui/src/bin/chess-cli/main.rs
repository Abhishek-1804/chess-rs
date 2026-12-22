//! `chess-cli`: everything the chess-rs app does, from the terminal.
//!
//! The window is for people; this is for scripts and AI agents. Every rule,
//! the bot, hints, Game Review, analysis and the saved games can be driven and
//! checked from here, and every command can answer in JSON (`--json`).

mod json;
mod uci;

use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use chess_engine::analysis::{GameReview, MoveClass, analyze, annotate};
use chess_engine::movegen::{perft_divide, perft_parallel};
use chess_engine::notation::{line_to_san, to_san};
use chess_engine::pgn::{PgnGame, decode, parse_pgn};
use chess_engine::search::{Pruning, mate_in};
use chess_engine::strength::estimated_elo;
use chess_engine::types::sq_name;
use chess_engine::{
    Color, Engine, Game, GameResult, Limits, Move, PieceType, Position, SearchInfo, SearchResult, default_threads,
    openings, parse_move,
};
use chess_rs::clock::{self, TimeControl};
use chess_rs::library::GameLibrary;
use chess_rs::uninstall::{self, DataFiles};
use chess_rs::{MAX_HASH_MB, MAX_THREADS, default_games_dir};
use json::Json;

const USAGE: &str = "\
chess-cli - everything the chess-rs app does, from the terminal

USAGE:
  chess-cli <COMMAND> [OPTIONS]
  chess-cli help                  show this help (also: <COMMAND> --help)

Add --json to any command for machine-readable output (one JSON document on
stdout; on failure {\"error\": \"...\"} and exit status 1).

PLAYING A GAME
  A game is a starting position plus the moves played. Every command below
  takes the same three options:
      --fen <FEN>         starting position                               [default: start]
      --pgn <FILE | ->    start from a PGN game instead (its last position)
      --game <N>          which game of a multi-game PGN file             [default: 1]
      --moves <MOVES>     moves to play first, e.g. \"e4 e5 Nf3\" or \"e2e4,e7e5\"
                          (SAN or coordinates; move numbers are ignored)

  state                   The game after those moves: position (FEN), whose turn,
                          check, result (checkmate, stalemate, the draw rules),
                          opening name, legal moves, and the game as PGN.
  moves                   Just the legal moves, with details (capture, check, ...).
  bot                     The move the bot plays here, as in the app: a search
                          to --depth, or the depth for --elo. Shows the game after it.
      --depth <N>         bot strength in plies, 1-40                     [default: 12]
      --elo <ELO>         pick the depth that plays at about this Elo instead
      --clock <TC>        play with a clock, as the app does: the bot keeps to a share
                          of its time (TC is minutes+seconds per move, e.g. 3+2)
      --time-left <S>     the bot's time left, in seconds        [default: all of TC]
  hint                    The move the app's Hint button suggests (same search as bot,
                          but the game is shown as it is, not after the move).

ANALYSIS
  review <FILE.pgn | -> [MORE FILES...]
                          Game Review: accuracy per player, a rating for every move
                          (Brilliant to Blunder), and the better move for each mistake.
      --depth <N>         analysis depth in plies                        [default: 14]
      --game <N>          only review game N of a multi-game file         [default: all]
      --format <F>        'text' (readable report) or 'pgn' (annotated PGN)  [default: text]
      --out <FILE>        also write the annotated PGN to FILE
  search                  Analyse a position: each depth's score and best line.
      --depth <N>         search depth                                    [default: 12]
      --no-pruning        plain alpha-beta (also --no-nmp --no-rfp --no-futility
                          --no-lmp --no-lmr), for comparison and debugging
  mate <N>                Exhaustive forced-mate solver: is there a mate in at most
                          N moves, and what is the first move?
  opening                 The opening's name and ECO code (also shown by state).

  time-controls           The clock settings the app offers (Blitz and Rapid), and
                          how to give a custom one.

SAVED GAMES (the app's Games tab)
  games list              Every saved game, newest first.
  games show <N | FILE>   One game as PGN (N = number from 'games list').
  games delete <N | FILE> --yes
                          Delete a saved game. --yes is required.
      --games-dir <DIR>   where games are kept   [default: the app's games folder]

THE APP
  uninstall               Remove chess-rs from this computer, as the app's Uninstall
                          button does: chess-rs and chess-cli, the app-menu entry and
                          icon (Linux), saved games and settings. Without --yes it
                          only lists what would be deleted.
      --keep-games        leave the saved games
      --yes               really delete

ENGINE
  version                 This version of chess-rs.
      --check             also ask GitHub whether a newer version is out
  elo                     The estimated playing strength (Elo) of every bot depth.
  uci                     Talk the Universal Chess Interface on stdin/stdout, so chess
                          GUIs and tools can use the engine.
  perft <DEPTH>           Count the legal move tree (move-generator check).
      --divide            the count for each first move
  bench                   Search-speed benchmark on 8 fixed positions.

ENGINE OPTIONS (bot, hint, review, search, bench, uci)
      --threads <N>       search threads; use 1 for repeatable results    [default: all cores]
      --hash <MB>         transposition table size                       [default: 256]

EXAMPLES:
  chess-cli state --moves \"e4 e5 Nf3 Nc6 Bb5\" --json
  chess-cli moves --fen \"8/8/8/8/8/5k2/4p3/4K3 b - - 0 1\"
  chess-cli bot --moves \"e4\" --elo 1600 --threads 1
  chess-cli review my_game.pgn
  chess-cli review game.pgn --format pgn > game_annotated.pgn
  chess-cli search --fen \"r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3\" --depth 20
  chess-cli mate 2 --fen \"r2qkb1r/pp2nppp/3p4/2pNN1B1/2BnP3/3P4/PPP2PPP/R2bK2R w KQkq - 1 1\"
  chess-cli games list --json
  chess-cli perft 6

EXIT STATUS: 0 on success, 1 on bad arguments, illegal moves or unreadable input.
";

/// Mixed middlegame/endgame positions for the speed benchmark.
const BENCH_FENS: &[&str] = &[
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P3/2NP1N2/PPP1QPPP/R4RK1 w - - 0 10",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4",
    "2r3k1/pp3ppp/4p3/3pP3/1P1P4/P4N2/5PPP/2R3K1 w - - 0 25",
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "6k1/5ppp/8/8/8/8/1r3PPP/3R2K1 b - - 0 1",
];

#[derive(Copy, Clone, PartialEq, Eq)]
enum Format {
    Text,
    Pgn,
}

struct Opts {
    fen: Option<String>,
    pgn: Option<String>,
    moves: Option<String>,
    depth: Option<u32>,
    elo: Option<i32>,
    threads: usize,
    hash: usize,
    divide: bool,
    check: bool,
    pruning: Pruning,
    game: Option<usize>,
    format: Format,
    out: Option<String>,
    games_dir: Option<PathBuf>,
    yes: bool,
    keep_games: bool,
    clock: Option<TimeControl>,
    time_left: Option<f64>,
    json: bool,
    help: bool,
    positional: Vec<String>,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        fen: None,
        pgn: None,
        moves: None,
        depth: None,
        elo: None,
        threads: default_threads(),
        hash: 256,
        divide: false,
        check: false,
        pruning: Pruning::default(),
        game: None,
        format: Format::Text,
        out: None,
        games_dir: None,
        yes: false,
        keep_games: false,
        clock: None,
        time_left: None,
        json: false,
        help: false,
        positional: vec![],
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "-h" | "--help" => o.help = true,
            "--json" => o.json = true,
            "--yes" | "-y" => o.yes = true,
            "--keep-games" => o.keep_games = true,
            "--clock" => o.clock = Some(TimeControl::parse(&val("--clock")?).map_err(|e| format!("--clock: {e}"))?),
            "--time-left" => {
                let t: f64 = val("--time-left")?.parse().map_err(|_| "--time-left must be a number of seconds")?;
                if !(t > 0.0 && t <= 86_400.0) {
                    return Err("--time-left must be more than 0 and at most 86400 seconds".into());
                }
                o.time_left = Some(t);
            }
            "--fen" => o.fen = Some(val("--fen")?),
            "--pgn" => o.pgn = Some(val("--pgn")?),
            "--moves" | "-m" => o.moves = Some(val("--moves")?),
            "--depth" | "-d" => {
                let d: u32 = val("--depth")?.parse().map_err(|_| "--depth must be a number")?;
                if !(1..=chess_engine::search::MAX_DEPTH).contains(&d) {
                    return Err(format!("--depth must be between 1 and {}", chess_engine::search::MAX_DEPTH));
                }
                o.depth = Some(d);
            }
            "--elo" => o.elo = Some(val("--elo")?.parse().map_err(|_| "--elo must be a number")?),
            "--threads" | "-t" => {
                o.threads = val("--threads")?.parse::<usize>().map_err(|_| "--threads must be a number")?.max(1);
                if o.threads > MAX_THREADS {
                    return Err(format!("--threads can be at most {MAX_THREADS}"));
                }
            }
            "--hash" => {
                o.hash = val("--hash")?.parse().map_err(|_| "--hash must be a number (MB)")?;
                if o.hash > MAX_HASH_MB {
                    return Err(format!("--hash can be at most {MAX_HASH_MB} (MB)"));
                }
            }
            "--game" => {
                let n: usize = val("--game")?.parse().map_err(|_| "--game must be a number")?;
                if n == 0 {
                    return Err("--game counts from 1".into());
                }
                o.game = Some(n);
            }
            "--format" => {
                o.format = match val("--format")?.as_str() {
                    "text" => Format::Text,
                    "pgn" => Format::Pgn,
                    f => return Err(format!("--format must be 'text' or 'pgn', not '{f}'")),
                }
            }
            "--out" | "-o" => o.out = Some(val("--out")?),
            "--games-dir" => o.games_dir = Some(PathBuf::from(val("--games-dir")?)),
            "--divide" => o.divide = true,
            "--check" => o.check = true,
            "--no-nmp" => o.pruning.null_move = false,
            "--no-rfp" => o.pruning.reverse_futility = false,
            "--no-futility" => o.pruning.futility = false,
            "--no-lmp" => o.pruning.late_move_pruning = false,
            "--no-lmr" => o.pruning.late_move_reductions = false,
            "--no-pruning" => o.pruning = Pruning::NONE,
            "-" => o.positional.push("-".into()),
            s if s.starts_with('-') && s.parse::<i64>().is_err() => return Err(format!("unknown option {s}")),
            s => o.positional.push(s.to_string()),
        }
    }
    if o.fen.is_some() && o.pgn.is_some() {
        return Err("use --fen or --pgn, not both".into());
    }
    if o.time_left.is_some() && o.clock.is_none() {
        return Err("--time-left goes with --clock".into());
    }
    Ok(o)
}

// ------------------------------------------------------------------ helpers

fn read_input(path: &str) -> Result<String, String> {
    if path == "-" {
        let mut bytes = Vec::new();
        std::io::stdin().read_to_end(&mut bytes).map_err(|e| format!("reading stdin: {e}"))?;
        Ok(decode(bytes))
    } else {
        std::fs::read(path).map(decode).map_err(|e| format!("{path}: {e}"))
    }
}

/// The game given by --fen/--pgn/--game and then --moves.
fn load_game(opts: &Opts) -> Result<Game, String> {
    let mut game = if let Some(path) = &opts.pgn {
        let text = read_input(path)?;
        let games = parse_pgn(&text).map_err(|e| format!("{path}: {e}"))?;
        let n = opts.game.unwrap_or(1);
        games.get(n - 1).ok_or(format!("{path}: no game {n}"))?.to_game()
    } else {
        match &opts.fen {
            Some(fen) => Game::from_fen(fen).map_err(|e| format!("invalid FEN: {e}"))?,
            None => Game::new(),
        }
    };
    if let Some(moves) = &opts.moves {
        let tokens = moves
            .split(|c: char| c.is_whitespace() || c == ',')
            .map(|t| t.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.'))
            .filter(|t| !t.is_empty() && !matches!(*t, "*" | "1-0" | "0-1" | "1/2-1/2"));
        for (i, tok) in tokens.enumerate() {
            let m = parse_move(game.position(), tok).map_err(|e| format!("move {} ({tok}): {e}", i + 1))?;
            game.play(m).map_err(|e| format!("move {} ({tok}): {e}", i + 1))?;
        }
    }
    Ok(game)
}

fn piece_name(pt: PieceType) -> &'static str {
    match pt {
        PieceType::Pawn => "pawn",
        PieceType::Knight => "knight",
        PieceType::Bishop => "bishop",
        PieceType::Rook => "rook",
        PieceType::Queen => "queen",
        PieceType::King => "king",
    }
}

fn color_name(c: Color) -> &'static str {
    match c {
        Color::White => "white",
        Color::Black => "black",
    }
}

fn result_reason(r: &GameResult) -> &'static str {
    match r {
        GameResult::Checkmate { .. } => "checkmate",
        GameResult::Resignation { .. } => "resignation",
        GameResult::Stalemate => "stalemate",
        GameResult::FiftyMoveRule => "fifty_move_rule",
        GameResult::ThreefoldRepetition => "threefold_repetition",
        GameResult::InsufficientMaterial => "insufficient_material",
        GameResult::Agreement => "agreement",
        GameResult::Timeout { .. } => "timeout",
        GameResult::TimeoutVsInsufficientMaterial => "timeout_vs_insufficient_material",
    }
}

/// White-relative evaluation for people: +0.35, -1.20, #3, #-2.
fn fmt_eval(white_score: i32) -> String {
    match mate_in(white_score) {
        Some(0) => "mate".into(), // the game ended in checkmate
        Some(n) => format!("#{n}"),
        None => format!("{:+.2}", white_score as f64 / 100.0),
    }
}

fn fmt_score(score: i32) -> String {
    match mate_in(score) {
        Some(n) => format!("mate {n}"),
        None => format!("cp {score}"),
    }
}

/// A score from the side to move's view: centipawns or mate in N, plus the
/// White-relative evaluation people see in the app.
fn score_json(score: i32, side: Color) -> Json {
    let white = if side == Color::White { score } else { -score };
    let mate = mate_in(score);
    Json::obj(vec![
        ("cp", if mate.is_some() { Json::Null } else { score.into() }),
        ("mate", Json::opt(mate, Json::from)),
        ("eval", fmt_eval(white).into()),
    ])
}

fn move_json(pos: &Position, m: Move) -> Json {
    let after = pos.make_move(m);
    let mate = after.in_check() && chess_engine::legal_moves(&after).is_empty();
    Json::obj(vec![
        ("uci", m.to_uci().into()),
        ("san", to_san(pos, m).into()),
        ("from", sq_name(m.from()).into()),
        ("to", sq_name(m.to()).into()),
        ("piece", Json::opt(pos.piece_on(m.from()), |p| piece_name(p.kind()).into())),
        ("capture", m.is_capture().into()),
        ("en_passant", m.is_ep().into()),
        ("castle", m.is_castle().into()),
        ("promotion", Json::opt(m.promotion(), |p| piece_name(p).into())),
        ("check", after.in_check().into()),
        ("mate", mate.into()),
    ])
}

fn opening_json(game: &Game) -> Json {
    Json::opt(openings::of_game(game), |o| Json::obj(vec![("eco", o.eco.into()), ("name", o.name.into())]))
}

fn state_json(game: &Game) -> Json {
    let pos = game.position();
    let result = game.result();
    Json::obj(vec![
        ("fen", pos.to_fen().into()),
        ("start_fen", game.start_position().to_fen().into()),
        ("side_to_move", color_name(pos.side_to_move()).into()),
        ("fullmove", (pos.fullmove_number() as u32).into()),
        ("ply", game.ply_count().into()),
        ("in_check", pos.in_check().into()),
        ("game_over", result.is_some().into()),
        (
            "result",
            Json::opt(result, |r| {
                Json::obj(vec![
                    ("score", r.pgn().into()),
                    ("reason", result_reason(&r).into()),
                    ("winner", Json::opt(r.winner(), |c| color_name(c).into())),
                    ("text", r.describe().into()),
                ])
            }),
        ),
        ("opening", opening_json(game)),
        ("repetitions", game.repetition_count().into()),
        ("halfmove_clock", (pos.halfmove_clock() as u32).into()),
        ("insufficient_material", pos.insufficient_material().into()),
        ("legal_moves", Json::arr(game.legal_moves().iter(), |&m| move_json(pos, m))),
        (
            "moves",
            Json::arr(game.moves().iter().zip(game.san_moves()), |(m, san)| {
                Json::obj(vec![("uci", m.to_uci().into()), ("san", san.as_str().into())])
            }),
        ),
        ("pgn", game.to_pgn("White", "Black").into()),
    ])
}

fn state_text(game: &Game) -> String {
    let pos = game.position();
    let mut s = String::new();
    s += &format!("fen          {}\n", pos.to_fen());
    s += &format!("to move      {}\n", color_name(pos.side_to_move()));
    s += &format!("move         {} (ply {})\n", pos.fullmove_number(), game.ply_count());
    s += &format!("check        {}\n", if pos.in_check() { "yes" } else { "no" });
    s += &format!(
        "result       {}\n",
        game.result().map_or("game in progress".into(), |r| format!("{} {}", r.pgn(), r.describe()))
    );
    s += &format!("opening      {}\n", openings::of_game(game).map_or("-".into(), |o| format!("{} {}", o.eco, o.name)));
    s += &format!("repetitions  {}   halfmove clock {}\n", game.repetition_count(), pos.halfmove_clock());
    let legal: Vec<String> = game.legal_moves().iter().map(|&m| to_san(pos, m)).collect();
    s += &format!("legal moves  ({}) {}\n", legal.len(), legal.join(" "));
    s += &format!("\n{}", game.to_pgn("White", "Black"));
    s
}

/// The depth the bot searches: --depth, or the shallowest depth rated at --elo or more.
fn bot_depth(opts: &Opts) -> u32 {
    if let Some(elo) = opts.elo {
        return (1..=chess_rs::app::MAX_DEPTH)
            .find(|&d| estimated_elo(d).elo >= elo)
            .unwrap_or(chess_rs::app::MAX_DEPTH);
    }
    opts.depth.unwrap_or(12)
}

fn search_json(pos: &Position, r: &SearchResult, lines: &[Json]) -> Json {
    Json::obj(vec![
        ("bestmove", Json::opt(r.best_move, |m| move_json(pos, m))),
        ("score", score_json(r.score, pos.side_to_move())),
        ("depth", r.depth.into()),
        ("seldepth", r.seldepth.into()),
        ("nodes", r.nodes.into()),
        ("time_ms", (r.time.as_millis() as u64).into()),
        ("pv", Json::arr(line_to_san(pos, &r.pv), Json::from)),
        ("pv_uci", Json::arr(r.pv.iter(), |m| m.to_uci().into())),
        ("lines", Json::Arr(lines.to_vec())),
    ])
}

fn info_json(pos: &Position, i: &SearchInfo) -> Json {
    Json::obj(vec![
        ("depth", i.depth.into()),
        ("seldepth", i.seldepth.into()),
        ("score", score_json(i.score, pos.side_to_move())),
        ("nodes", i.nodes.into()),
        ("time_ms", (i.time.as_millis() as u64).into()),
        ("pv", Json::arr(line_to_san(pos, &i.pv), Json::from)),
    ])
}

fn print_info(pos: &Position, i: &SearchInfo) {
    println!(
        "depth {:>2} seldepth {:>2} score {:>9} nodes {:>11} nps {:>10} time {:>7}ms hashfull {:>4} pv {}",
        i.depth,
        i.seldepth,
        fmt_score(i.score),
        i.nodes,
        i.nps(),
        i.time.as_millis(),
        i.hashfull,
        line_to_san(pos, &i.pv).join(" ")
    );
}

/// Exhaustive search: a first move forcing mate within `n` moves, if any.
fn mate_move(pos: &Position, n: u32) -> Option<Move> {
    fn forced(pos: &Position, n: u32) -> bool {
        chess_engine::legal_moves(pos).iter().any(|&m| mates_after(pos, m, n))
    }
    fn mates_after(pos: &Position, m: Move, n: u32) -> bool {
        let child = pos.make_move(m);
        let replies = chess_engine::legal_moves(&child);
        if replies.is_empty() {
            return child.in_check();
        }
        n > 1 && replies.iter().all(|&r| forced(&child.make_move(r), n - 1))
    }
    chess_engine::legal_moves(pos).iter().copied().find(|&m| mates_after(pos, m, n))
}

/// Print to stdout, ignoring a closed pipe (`| head`).
fn emit(s: &str) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(s.as_bytes());
    if !s.ends_with('\n') {
        let _ = out.write_all(b"\n");
    }
}

// ------------------------------------------------------------------ review

/// The text report for one reviewed game.
fn review_report(pgn: &PgnGame, game: &Game, r: &GameReview, index: usize, total: usize) -> String {
    let tag = |k: &str| pgn.tag(k).unwrap_or("?").to_string();
    let mut s = String::new();
    s.push_str(&format!(
        "Game {index}/{total}: {} vs {} ({})  {} {}\n",
        tag("White"),
        tag("Black"),
        pgn.result,
        tag("Site"),
        tag("Date")
    ));
    if let Some(o) = openings::of_game(game) {
        s.push_str(&format!("Opening: {} {}\n", o.eco, o.name));
    }
    s.push_str(&format!("Reviewed at depth {}, {} plies\n\n", r.depth, game.ply_count()));
    s.push_str(&format!("{:<18}{:>8}{:>8}\n", "", "White", "Black"));
    s.push_str(&format!(
        "{:<18}{:>8.1}{:>8.1}\n",
        "Accuracy",
        r.accuracy[Color::White.idx()],
        r.accuracy[Color::Black.idx()]
    ));
    for class in MoveClass::ALL {
        let label = format!("{} ({})", class.label(), class.symbol());
        s.push_str(&format!("{:<18}{:>8}{:>8}\n", label, r.count(Color::White, class), r.count(Color::Black, class)));
    }
    s.push_str("\nMoves (evaluation after the move, from White's side):\n");
    for (i, m) in r.moves.iter().enumerate() {
        let before = game.position_at(i);
        let number = if before.side_to_move() == Color::White {
            format!("{}.", before.fullmove_number())
        } else {
            format!("{}...", before.fullmove_number())
        };
        let mut line = format!(
            "{:>6} {:<8} {:<14} {:>7}",
            number,
            game.san_moves()[i],
            format!("{} {}", m.class.label(), m.class.symbol()),
            fmt_eval(r.evals[i + 1].score)
        );
        if m.class.is_error()
            && let Some(best) = m.best
        {
            let sans = better_line(r, i, before, best);
            line.push_str(&format!("   better: {}", sans.first().cloned().unwrap_or_default()));
            if sans.len() > 1 {
                line.push_str(&format!("  ({})", sans.iter().take(6).cloned().collect::<Vec<_>>().join(" ")));
            }
        }
        s.push_str(line.trim_end());
        s.push('\n');
    }
    s
}

/// The engine's line starting with `best`, in SAN.
fn better_line(r: &GameReview, i: usize, before: &Position, best: Move) -> Vec<String> {
    let pv = &r.evals[i].pv;
    let shown = if pv.first() == Some(&best) { pv.as_slice() } else { std::slice::from_ref(&best) };
    line_to_san(before, shown)
}

fn review_json(pgn: &PgnGame, game: &Game, r: &GameReview, file: &str, index: usize) -> Json {
    let tag = |k: &str| Json::opt(pgn.tag(k), Json::from);
    let side = |c: Color| {
        Json::obj(vec![
            ("accuracy", r.accuracy[c.idx()].into()),
            (
                "counts",
                Json::Obj(
                    MoveClass::ALL.iter().map(|&k| (class_key(k), Json::from(r.count(c, k)))).collect::<Vec<_>>(),
                ),
            ),
        ])
    };
    Json::obj(vec![
        ("file", file.into()),
        ("game", index.into()),
        ("white", tag("White")),
        ("black", tag("Black")),
        ("result", pgn.result.as_str().into()),
        ("opening", opening_json(game)),
        ("depth", r.depth.into()),
        ("players", Json::obj(vec![("white", side(Color::White)), ("black", side(Color::Black))])),
        (
            "moves",
            Json::arr(r.moves.iter().enumerate(), |(i, m)| {
                let before = game.position_at(i);
                Json::obj(vec![
                    ("ply", (i + 1).into()),
                    ("side", color_name(m.mover).into()),
                    ("san", game.san_moves()[i].as_str().into()),
                    ("uci", m.mv.to_uci().into()),
                    ("class", class_key(m.class).into()),
                    ("accuracy", m.accuracy.into()),
                    ("eval", fmt_eval(r.evals[i + 1].score).into()),
                    ("white_win_percent", r.white_win_curve()[i + 1].into()),
                    (
                        "better",
                        match m.best {
                            Some(b) if m.class.is_error() => Json::obj(vec![
                                ("san", to_san(before, b).into()),
                                ("uci", b.to_uci().into()),
                                ("line", Json::arr(better_line(r, i, before, b), Json::from)),
                            ]),
                            _ => Json::Null,
                        },
                    ),
                ])
            }),
        ),
    ])
}

fn class_key(c: MoveClass) -> &'static str {
    match c {
        MoveClass::Brilliant => "brilliant",
        MoveClass::Great => "great",
        MoveClass::Best => "best",
        MoveClass::Excellent => "excellent",
        MoveClass::Good => "good",
        MoveClass::Inaccuracy => "inaccuracy",
        MoveClass::Mistake => "mistake",
        MoveClass::Miss => "miss",
        MoveClass::Blunder => "blunder",
        MoveClass::Forced => "forced",
    }
}

fn cmd_review(opts: &Opts) -> Result<String, String> {
    if opts.positional.is_empty() {
        return Err("review needs a PGN file (or '-' for stdin)".into());
    }
    let depth = opts.depth.unwrap_or(14);
    let engine = Engine::new(opts.hash, opts.threads);
    let stop = AtomicBool::new(false);
    let show_progress = std::io::stderr().is_terminal();
    let mut texts = Vec::new();
    let mut jsons = Vec::new();
    let mut annotated = Vec::new();
    for path in &opts.positional {
        let text = read_input(path)?;
        let mut games = parse_pgn(&text).map_err(|e| format!("{path}: {e}"))?;
        if games.is_empty() {
            return Err(format!("{path}: no games found"));
        }
        let total = games.len();
        let selected: Vec<usize> = match opts.game {
            Some(n) if n > total => return Err(format!("--game {n}: the file has only {total} game(s)")),
            Some(n) => vec![n - 1],
            None => (0..total).collect(),
        };
        for (k, &i) in selected.iter().enumerate() {
            let pgn = &mut games[i];
            let game = pgn.to_game();
            if game.ply_count() == 0 {
                eprintln!("game {}: no moves, skipped", i + 1);
                continue;
            }
            let review = analyze(&engine, &game, depth, &stop, |(done, n), _, _| {
                if show_progress {
                    eprint!("\r{path}: reviewing game {}/{} ... {done}/{n} positions", k + 1, selected.len());
                }
            })
            .ok_or("analysis was interrupted")?;
            if show_progress {
                eprintln!();
            }
            annotate(pgn, &review);
            if opts.json {
                jsons.push(review_json(pgn, &game, &review, path, i + 1));
            } else {
                let mut t = String::new();
                if opts.positional.len() > 1 && opts.format == Format::Text {
                    t += &format!("== {path}\n");
                }
                t += &match opts.format {
                    Format::Text => review_report(pgn, &game, &review, i + 1, total),
                    Format::Pgn => pgn.to_pgn(),
                };
                texts.push(t);
            }
            annotated.push(pgn.to_pgn());
        }
    }
    if let Some(out) = &opts.out {
        std::fs::write(out, annotated.join("\n")).map_err(|e| format!("{out}: {e}"))?;
        eprintln!("annotated PGN written to {out}");
    }
    Ok(if opts.json { Json::Arr(jsons).to_string() } else { texts.join("\n") })
}

// ------------------------------------------------------------------ saved games

fn library(opts: &Opts) -> GameLibrary {
    GameLibrary::new(opts.games_dir.clone().unwrap_or_else(default_games_dir))
}

fn cmd_games(opts: &Opts) -> Result<String, String> {
    let lib = library(opts);
    let list = lib.list();
    let pick = |arg: Option<&String>| -> Result<PathBuf, String> {
        let arg = arg.ok_or("which game? give its number from 'games list' or its file")?;
        if let Ok(n) = arg.parse::<usize>() {
            return list
                .get(n.wrapping_sub(1))
                .map(|g| g.path.clone())
                .ok_or(format!("no saved game {n} (there are {})", list.len()));
        }
        let p = PathBuf::from(arg);
        if p.exists() { Ok(p) } else { Err(format!("{arg}: no such file")) }
    };
    match opts.positional.first().map(String::as_str) {
        Some("list") | None => {
            if opts.json {
                return Ok(Json::obj(vec![
                    ("dir", lib.dir().display().to_string().into()),
                    (
                        "games",
                        Json::arr(list.iter().enumerate(), |(i, g)| {
                            Json::obj(vec![
                                ("number", (i + 1).into()),
                                ("file", g.path.display().to_string().into()),
                                ("date", g.date.as_str().into()),
                                ("time", g.time.as_str().into()),
                                ("white", g.white.as_str().into()),
                                ("black", g.black.as_str().into()),
                                ("result", g.result.as_str().into()),
                                ("termination", g.termination.as_str().into()),
                                ("moves", g.moves().into()),
                                ("unfinished", g.unfinished.into()),
                                (
                                    "accuracy",
                                    Json::opt(g.accuracy.as_ref(), |(w, b)| {
                                        Json::obj(vec![("white", w.as_str().into()), ("black", b.as_str().into())])
                                    }),
                                ),
                            ])
                        }),
                    ),
                ])
                .to_string());
            }
            let mut s = format!("{} saved game(s) in {}\n", list.len(), lib.dir().display());
            for (i, g) in list.iter().enumerate() {
                let acc = g.accuracy.as_ref().map_or(String::new(), |(w, b)| format!("  accuracy {w}/{b}"));
                s += &format!(
                    "{:>3}. {} {}  {} vs {}  {}  {} moves{acc}\n",
                    i + 1,
                    g.date,
                    g.time,
                    g.white,
                    g.black,
                    g.result,
                    g.moves()
                );
            }
            Ok(s)
        }
        Some("show") => {
            let path = pick(opts.positional.get(1))?;
            let pgn = lib.load(&path)?;
            if opts.json {
                let game = pgn.to_game();
                return Ok(Json::obj(vec![
                    ("file", path.display().to_string().into()),
                    ("tags", tags_json(&pgn)),
                    ("result", pgn.result.as_str().into()),
                    ("state", state_json(&game)),
                    ("pgn", pgn.to_pgn().into()),
                ])
                .to_string());
            }
            Ok(pgn.to_pgn())
        }
        Some("delete") => {
            let path = pick(opts.positional.get(1))?;
            if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pgn")) {
                return Err(format!("{} is not a saved game (a .pgn file)", path.display()));
            }
            if !opts.yes {
                return Err(format!("this deletes {}; add --yes to confirm", path.display()));
            }
            lib.delete(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(if opts.json {
                Json::obj(vec![("deleted", path.display().to_string().into())]).to_string()
            } else {
                format!("deleted {}", path.display())
            })
        }
        Some(other) => Err(format!("unknown games command '{other}' (list, show or delete)")),
    }
}

fn time_control_json(tc: &TimeControl) -> Json {
    Json::obj(vec![
        ("code", tc.code().into()),
        ("label", tc.label().into()),
        ("category", tc.category().into()),
        ("base_seconds", tc.base.as_secs().into()),
        ("increment_seconds", tc.increment.as_secs().into()),
    ])
}

fn cmd_uninstall(opts: &Opts) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("can't find this program: {e}"))?;
    let mut data = DataFiles::this_computer();
    if let Some(dir) = &opts.games_dir {
        data.games_dir = Some(dir.clone());
    }
    let plan = uninstall::plan(&exe, &data, opts.keep_games);
    let report = opts.yes.then(|| uninstall::run(&plan));
    let paths = |v: &[PathBuf]| Json::arr(v.iter(), |p| p.display().to_string().into());
    if opts.json {
        let mut fields = vec![
            ("dry_run", (!opts.yes).into()),
            ("files", paths(&plan.items())),
            ("folders_if_empty", paths(&plan.dirs)),
            ("saved_games", plan.games.into()),
            ("note", Json::opt(plan.note.as_ref(), |n| n.as_str().into())),
        ];
        if let Some(r) = &report {
            fields.push(("removed", paths(&r.removed)));
            fields.push(("removed_after_exit", paths(&r.after_exit)));
            fields.push((
                "failed",
                Json::arr(r.failed.iter(), |(p, e)| {
                    Json::obj(vec![("path", p.display().to_string().into()), ("error", e.as_str().into())])
                }),
            ));
        }
        return Ok(Json::obj(fields).to_string());
    }
    let mut s = String::new();
    let items = plan.items();
    match &report {
        None if items.is_empty() => s += "Nothing of chess-rs to remove here.\n",
        None => s += "Uninstalling would delete:\n",
        Some(_) => s += "Deleted:\n",
    }
    for p in &items {
        s += &format!("  {}\n", p.display());
    }
    if plan.games > 0 {
        s += &format!("({} of these are saved games)\n", plan.games);
    }
    if let Some(n) = &plan.note {
        s += &format!("{n}\n");
    }
    match report {
        None => s += "Nothing was deleted: add --yes to uninstall (--keep-games keeps your games).",
        Some(r) => {
            for (p, e) in &r.failed {
                s += &format!("could not delete {}: {e}\n", p.display());
            }
            if !r.after_exit.is_empty() {
                s += "The program itself is deleted a moment after this command ends.\n";
            }
            s += if r.failed.is_empty() {
                "chess-rs is uninstalled."
            } else {
                "Some files are still there (see above)."
            };
        }
    }
    Ok(s)
}

fn tags_json(pgn: &PgnGame) -> Json {
    let keys = [
        "Event",
        "Site",
        "Date",
        "Time",
        "White",
        "Black",
        "Result",
        "Termination",
        "TimeControl",
        "WhiteClock",
        "BlackClock",
        "WhiteAccuracy",
        "BlackAccuracy",
        "FEN",
    ];
    Json::Obj(keys.iter().filter_map(|&k| pgn.tag(k).map(|v| (k, Json::from(v)))).collect())
}

// ------------------------------------------------------------------ commands

fn run(cmd: &str, opts: &Opts) -> Result<String, String> {
    let json = opts.json;
    match cmd {
        "state" => {
            let game = load_game(opts)?;
            Ok(if json { state_json(&game).to_string() } else { state_text(&game) })
        }
        "moves" => {
            let game = load_game(opts)?;
            let pos = game.position();
            let moves = game.legal_moves();
            if json {
                return Ok(Json::arr(moves.iter(), |&m| move_json(pos, m)).to_string());
            }
            Ok(moves.iter().map(|&m| format!("{} {}\n", to_san(pos, m), m.to_uci())).collect())
        }
        "opening" => {
            let game = load_game(opts)?;
            if json {
                return Ok(opening_json(&game).to_string());
            }
            Ok(openings::of_game(&game).map_or("no named opening".into(), |o| format!("{} {}", o.eco, o.name)))
        }
        "bot" | "hint" => {
            let mut game = load_game(opts)?;
            if let Some(r) = game.result() {
                return Err(format!("the game is over: {}", r.describe()));
            }
            let depth = bot_depth(opts);
            let engine = Engine::new(opts.hash, opts.threads);
            let stop = AtomicBool::new(false);
            let pos = *game.position();
            let budget = opts.clock.map(|tc| {
                let left = opts.time_left.map_or(tc.base, std::time::Duration::from_secs_f64);
                tc.bot_budget(left)
            });
            let limits = Limits { movetime: budget, ..Limits::depth(depth) };
            let r = engine.search(&pos, &game.history_hashes(), &limits, &stop, |_| {});
            let m = r.best_move.ok_or("no legal move")?;
            let san = to_san(&pos, m);
            if cmd == "bot" {
                game.play(m)?;
            }
            if json {
                return Ok(Json::obj(vec![
                    ("move", move_json(&pos, m)),
                    ("score", score_json(r.score, pos.side_to_move())),
                    ("depth", depth.into()),
                    ("elo", estimated_elo(depth).elo.into()),
                    ("pv", Json::arr(line_to_san(&pos, &r.pv), Json::from)),
                    ("nodes", r.nodes.into()),
                    ("reached_depth", r.depth.into()),
                    ("time_budget_ms", Json::opt(budget, |b| (b.as_millis() as u64).into())),
                    ("time_ms", (r.time.as_millis() as u64).into()),
                    ("state", state_json(&game)),
                ])
                .to_string());
            }
            let white = if pos.side_to_move() == Color::White { r.score } else { -r.score };
            let mut s = format!(
                "{cmd} {san} ({})  eval {}  depth {depth} (≈{} Elo)\nline {}\n",
                m.to_uci(),
                fmt_eval(white),
                estimated_elo(depth).elo,
                line_to_san(&pos, &r.pv).join(" ")
            );
            if let Some(b) = budget {
                s += &format!(
                    "clock: {:.2}s to think, used {:.2}s, reached depth {}\n",
                    b.as_secs_f64(),
                    r.time.as_secs_f64(),
                    r.depth
                );
            }
            if cmd == "bot" {
                s += &format!("\nafter {san}:\n{}", state_text(&game));
            }
            Ok(s)
        }
        "time-controls" => {
            if json {
                return Ok(Json::obj(vec![
                    ("presets", Json::arr(clock::PRESETS.iter(), time_control_json)),
                    ("custom_max_minutes", clock::MAX_MINUTES.into()),
                    ("custom_max_increment_seconds", clock::MAX_INCREMENT.into()),
                ])
                .to_string());
            }
            let mut s = String::from("The app's time controls (minutes each + seconds added per move):\n");
            for tc in clock::PRESETS {
                s += &format!("  {:<6} {:<7} {}\n", tc.code(), tc.label(), tc.category());
            }
            s += &format!(
                "Custom: up to {} minutes and {} seconds per move. No clock is the default.\n\
                 Use one with: chess-rs --clock 3+2, or chess-cli bot --clock 3+2 --time-left 95",
                clock::MAX_MINUTES,
                clock::MAX_INCREMENT
            );
            Ok(s)
        }
        "uninstall" => cmd_uninstall(opts),
        "review" => cmd_review(opts),
        "games" => cmd_games(opts),
        "elo" => {
            let rows: Vec<(u32, chess_engine::strength::Strength)> =
                (1..=chess_rs::app::MAX_DEPTH).map(|d| (d, estimated_elo(d))).collect();
            if json {
                return Ok(Json::arr(rows, |(d, s)| {
                    Json::obj(vec![("depth", d.into()), ("elo", s.elo.into()), ("measured", s.measured.into())])
                })
                .to_string());
            }
            let mut s = String::from("depth  estimated Elo\n");
            for (d, st) in rows {
                s += &format!("{d:>5}  {}{}\n", st.elo, if st.measured { "" } else { " (extrapolated)" });
            }
            Ok(s)
        }
        "version" => {
            use chess_rs::update::{CURRENT, newer_release};
            let latest = if opts.check { Some(newer_release()?) } else { None };
            if json {
                let newer = latest.clone().flatten();
                return Ok(Json::obj(vec![
                    ("version", CURRENT.into()),
                    ("checked", opts.check.into()),
                    ("update_available", newer.is_some().into()),
                    ("latest", Json::opt(newer.as_ref(), |r| r.version.as_str().into())),
                    ("url", Json::opt(newer.as_ref(), |r| r.url.as_str().into())),
                ])
                .to_string());
            }
            Ok(match latest {
                None => format!("chess-rs {CURRENT}"),
                Some(None) => format!("chess-rs {CURRENT} (up to date)"),
                Some(Some(r)) => format!("chess-rs {CURRENT}\nchess-rs {} is out: {}", r.version, r.url),
            })
        }
        "uci" => {
            uci::run(opts.hash, opts.threads);
            Ok(String::new())
        }
        "perft" => {
            let depth: u32 =
                opts.positional.first().and_then(|d| d.parse().ok()).ok_or("perft needs a depth, e.g. perft 5")?;
            let game = load_game(opts)?;
            let pos = game.position();
            let t = Instant::now();
            let (nodes, split) = if opts.divide {
                let mut split = perft_divide(pos, depth);
                split.sort_by_key(|(m, _)| m.to_uci());
                (split.iter().map(|(_, n)| n).sum(), split)
            } else {
                (perft_parallel(pos, depth), Vec::new())
            };
            let secs = t.elapsed().as_secs_f64();
            if json {
                return Ok(Json::obj(vec![
                    ("depth", depth.into()),
                    ("nodes", nodes.into()),
                    ("time_ms", ((secs * 1000.0) as u64).into()),
                    (
                        "divide",
                        Json::arr(split, |(m, n)| Json::obj(vec![("uci", m.to_uci().into()), ("nodes", n.into())])),
                    ),
                ])
                .to_string());
            }
            let mut s: String = split.iter().map(|(m, n)| format!("{m}: {n}\n")).collect();
            s += &format!("nodes {nodes} time {:.3}s nps {:.0}", secs, nodes as f64 / secs.max(1e-9));
            Ok(s)
        }
        "bench" => {
            let depth = opts.depth.unwrap_or(12);
            let engine = Engine::new(opts.hash, opts.threads);
            if !json {
                println!("bench: depth {depth}, {} thread(s), {} MB hash", engine.threads(), engine.tt().size_mb());
            }
            let stop = AtomicBool::new(false);
            let t = Instant::now();
            let mut total = 0;
            let mut rows = Vec::new();
            for fen in BENCH_FENS {
                engine.clear();
                let p = Position::from_fen(fen).unwrap();
                let r = engine.search(&p, &[], &Limits::depth(depth), &stop, |_| {});
                total += r.nodes;
                if json {
                    rows.push(Json::obj(vec![
                        ("fen", (*fen).into()),
                        ("nodes", r.nodes.into()),
                        ("time_ms", (r.time.as_millis() as u64).into()),
                        ("bestmove", Json::opt(r.best_move, |m| to_san(&p, m).into())),
                    ]));
                } else {
                    println!(
                        "{:>12} nodes {:>8.0} knps {:>6}ms  {:>8} {:>10}  {}",
                        r.nodes,
                        r.nps() as f64 / 1e3,
                        r.time.as_millis(),
                        r.best_move.map_or("-".into(), |m| to_san(&p, m)),
                        fmt_score(r.score),
                        fen
                    );
                }
            }
            let secs = t.elapsed().as_secs_f64();
            if json {
                return Ok(Json::obj(vec![
                    ("depth", depth.into()),
                    ("threads", engine.threads().into()),
                    ("nodes", total.into()),
                    ("nps", ((total as f64 / secs) as u64).into()),
                    ("positions", Json::Arr(rows)),
                ])
                .to_string());
            }
            Ok(format!("total: {total} nodes in {secs:.2}s = {:.0} nps", total as f64 / secs))
        }
        "search" => {
            let game = load_game(opts)?;
            let pos = *game.position();
            let engine = Engine::new(opts.hash, opts.threads);
            let stop = AtomicBool::new(false);
            let limits = Limits { pruning: opts.pruning, ..Limits::depth(opts.depth.unwrap_or(12)) };
            let mut lines = Vec::new();
            let r = engine.search(&pos, &game.history_hashes(), &limits, &stop, |i| {
                if json {
                    lines.push(info_json(&pos, i));
                } else {
                    print_info(&pos, i);
                }
            });
            if json {
                return Ok(search_json(&pos, &r, &lines).to_string());
            }
            Ok(format!("bestmove {}", r.best_move.map_or("(none)".into(), |m| to_san(&pos, m))))
        }
        "mate" => {
            let n: u32 = opts
                .positional
                .first()
                .and_then(|d| d.parse().ok())
                .ok_or("mate needs a move count, e.g. mate 3 --fen \"...\"")?;
            let game = load_game(opts)?;
            let pos = game.position();
            let t = Instant::now();
            let found = (1..=n).find_map(|k| mate_move(pos, k).map(|m| (k, m)));
            let secs = t.elapsed().as_secs_f64();
            if json {
                return Ok(Json::obj(vec![
                    ("mate_in", Json::opt(found, |(k, _)| k.into())),
                    ("move", Json::opt(found, |(_, m)| move_json(pos, m))),
                    ("searched_up_to", n.into()),
                ])
                .to_string());
            }
            Ok(match found {
                Some((k, m)) => format!("mate in {k}: {} ({secs:.2}s)", to_san(pos, m)),
                None => format!("no forced mate in {n} ({secs:.2}s)"),
            })
        }
        other => Err(format!("unknown command '{other}'")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else {
        eprint!("{USAGE}");
        return ExitCode::FAILURE;
    };
    if matches!(cmd.as_str(), "help" | "-h" | "--help") {
        emit(USAGE);
        return ExitCode::SUCCESS;
    }
    let json = args.iter().any(|a| a == "--json");
    let fail = |e: String| {
        if json {
            emit(&Json::obj(vec![("error", e.into())]).to_string());
        } else {
            eprintln!("error: {e}\n\nRun 'chess-cli help' for usage.");
        }
        ExitCode::FAILURE
    };
    let opts = match parse(&args[1..]) {
        Ok(o) => o,
        Err(e) => return fail(e),
    };
    if opts.help {
        emit(USAGE);
        return ExitCode::SUCCESS;
    }
    let cmd = if matches!(cmd.as_str(), "--version" | "-V") { "version" } else { cmd.as_str() };
    match run(cmd, &opts) {
        Ok(out) if out.is_empty() => ExitCode::SUCCESS,
        Ok(out) => {
            emit(&out);
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}
