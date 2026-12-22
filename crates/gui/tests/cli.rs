//! End-to-end tests of the `chess-cli` binary: real processes, real files,
//! stdin/stdout, exit codes.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use chess_engine::analysis::{MoveClass, review_from_pgn};
use chess_engine::pgn::{parse_one, parse_pgn};

const FOOLS_MATE: &str = "[White \"Foolish\"]\n[Black \"Fortunate\"]\n\n1. f3 e5 2. g4 Qh4# 0-1\n";

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_chess-cli")).args(args).output().expect("run chess-cli")
}

fn cli_stdin(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_chess-cli"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn chess-cli");
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn famous() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../engine/tests/data/famous_games.pgn").to_string()
}

fn tmp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("chess-cli-test-{}-{name}", std::process::id()))
}

#[test]
fn help_lists_every_command() {
    for args in [&["help"][..], &["--help"], &["review", "--help"]] {
        let o = cli(args);
        assert!(o.status.success(), "{args:?}");
        let out = stdout(&o);
        for cmd in [
            "state",
            "moves",
            "bot",
            "hint",
            "review",
            "search",
            "mate",
            "opening",
            "games list",
            "games show",
            "games delete",
            "elo",
            "uci",
            "perft",
            "bench",
            "time-controls",
            "uninstall",
            "--clock",
            "--json",
            "EXAMPLES",
        ] {
            assert!(out.contains(cmd), "help is missing {cmd}");
        }
    }
    let o = cli(&[]);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("USAGE"));
}

#[test]
fn review_text_report() {
    let o = cli(&["review", &famous(), "--game", "2", "--depth", "8", "--threads", "1"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("Game 2/2: Paul Morphy vs Duke Karl / Count Isouard (1-0)"), "{out}");
    assert!(out.contains("Accuracy"));
    assert!(out.contains("Forced"), "16...Nxb8 is forced");
    assert!(out.contains("Qb8+") && out.contains("Rd8#"));
    // One line per move after the summary.
    assert_eq!(out.lines().filter(|l| l.contains("Nxb8")).count(), 1);
}

#[test]
fn review_stdin_to_annotated_pgn() {
    let o = cli_stdin(&["review", "-", "--format", "pgn", "--depth", "6", "--threads", "1"], FOOLS_MATE);
    assert!(o.status.success(), "{}", stderr(&o));
    let pgn = parse_one(&stdout(&o)).expect("stdout is valid PGN");
    assert_eq!(pgn.tag("White"), Some("Foolish"));
    let review = review_from_pgn(&pgn).expect("PGN carries the review");
    assert_eq!(review.moves[2].class, MoveClass::Blunder, "2.g4??");
    assert!(stdout(&o).contains("g4 $4"), "blunder NAG");
}

#[test]
fn review_all_games_with_out_file() {
    let out = tmp("annotated.pgn");
    let o = cli(&["review", &famous(), "--depth", "5", "--threads", "1", "--out", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", stderr(&o));
    assert!(stdout(&o).contains("Game 1/2") && stdout(&o).contains("Game 2/2"));
    assert!(stderr(&o).contains("annotated PGN written"));
    let games = parse_pgn(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(games.len(), 2);
    for g in &games {
        assert!(review_from_pgn(g).is_some(), "{:?} lacks a review", g.tag("White"));
        assert!(g.tag("WhiteAccuracy").is_some());
    }
    let _ = std::fs::remove_file(out);
}

#[test]
fn review_several_files() {
    let a = tmp("a.pgn");
    let b = tmp("b.pgn");
    std::fs::write(&a, FOOLS_MATE).unwrap();
    std::fs::write(&b, "1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0\n").unwrap();
    let o = cli(&["review", a.to_str().unwrap(), b.to_str().unwrap(), "--depth", "5", "--threads", "1"]);
    assert!(o.status.success(), "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains(&format!("== {}", a.display())) && out.contains(&format!("== {}", b.display())), "{out}");
    assert_eq!(out.matches("Accuracy").count(), 2);
    // A bad file among good ones fails the run with a clear message.
    let o = cli(&["review", a.to_str().unwrap(), "/no/such.pgn"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("/no/such.pgn"));
    let _ = (std::fs::remove_file(a), std::fs::remove_file(b));
}

#[test]
fn review_errors_are_reported_with_exit_code_1() {
    let cases: [(&[&str], &str); 5] = [
        (&["review"], "needs a PGN file"),
        (&["review", "/definitely/not/here.pgn"], "not/here.pgn"),
        (&["review", &famous(), "--game", "9"], "only 2 game"),
        (&["review", &famous(), "--format", "xml"], "--format"),
        (&["review", &famous(), "--depth", "0"], "--depth"),
    ];
    for (args, msg) in cases {
        let o = cli(args);
        assert_eq!(o.status.code(), Some(1), "{args:?}");
        assert!(stderr(&o).contains(msg), "{args:?}: {}", stderr(&o));
    }
    let o = cli_stdin(&["review", "-"], "1. e4 e5 2. Ke3 *");
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("Ke3"), "points at the illegal move: {}", stderr(&o));
    let o = cli(&["frobnicate"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stderr(&o).contains("unknown command"));
}

#[test]
fn search_mate_and_perft_commands() {
    let o = cli(&["perft", "4"]);
    assert!(o.status.success());
    assert!(stdout(&o).contains("nodes 197281"), "{}", stdout(&o));
    let o = cli(&["perft", "1", "--divide"]);
    assert_eq!(stdout(&o).lines().filter(|l| l.contains(": 1")).count(), 20);

    let o = cli(&["mate", "2", "--fen", "r2qkb1r/pp2nppp/3p4/2pNN1B1/2BnP3/3P4/PPP2PPP/R2bK2R w KQkq - 1 1"]);
    assert!(stdout(&o).contains("mate in 2: Nf6+"), "{}", stdout(&o));
    let o = cli(&["mate", "1"]);
    assert!(stdout(&o).contains("no forced mate in 1"));

    let o = cli(&["search", "--depth", "6", "--threads", "1", "--fen", "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1"]);
    assert!(stdout(&o).contains("bestmove Rd8#"), "{}", stdout(&o));
    // --pgn analyses the final position of a game: here Black is checkmated.
    let o = cli(&["search", "--depth", "3", "--threads", "1", "--pgn", &famous(), "--game", "2"]);
    assert!(stdout(&o).contains("bestmove (none)"), "{}", stdout(&o));
    let o = cli(&["search", "--fen", "not a fen"]);
    assert_eq!(o.status.code(), Some(1));
}

// ------------------------------------------------------------ agent commands (JSON)

fn json(args: &[&str]) -> serde_json::Value {
    let mut all = args.to_vec();
    all.push("--json");
    let o = cli(&all);
    let text = stdout(&o);
    let v: serde_json::Value =
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("{args:?}: not JSON ({e}): {text}{}", stderr(&o)));
    assert_eq!(o.status.success(), v.get("error").is_none(), "{args:?}: exit status and error disagree: {v}");
    v
}

fn state(fen: Option<&str>, moves: &str) -> serde_json::Value {
    match fen {
        Some(f) => json(&["state", "--fen", f, "--moves", moves]),
        None => json(&["state", "--moves", moves]),
    }
}

fn reason(v: &serde_json::Value) -> &str {
    v["result"]["reason"].as_str().unwrap_or("none")
}

#[test]
fn state_reports_every_way_a_game_ends() {
    let v = state(None, "");
    assert_eq!(v["fen"], chess_engine::START_FEN);
    assert_eq!(v["side_to_move"], "white");
    assert_eq!(v["legal_moves"].as_array().unwrap().len(), 20);
    assert_eq!(v["game_over"], false);
    assert!(v["result"].is_null());

    let v = state(None, "f3 e5 g4 Qh4#");
    assert_eq!(
        (reason(&v), v["result"]["winner"].as_str(), v["result"]["score"].as_str()),
        ("checkmate", Some("black"), Some("0-1"))
    );
    assert_eq!(v["in_check"], true);
    assert!(v["legal_moves"].as_array().unwrap().is_empty());

    let v = state(None, "e4 Zz9");
    assert!(v["error"].as_str().unwrap().contains("move 2 (Zz9)"), "{v}");
    let v = state(Some("7k/8/6K1/8/8/8/8/5Q2 w - - 0 1"), "Qf7");
    assert_eq!((reason(&v), v["result"]["winner"].is_null()), ("stalemate", true));

    let v = state(None, "Nf3 Nf6 Ng1 Ng8 Nf3 Nf6 Ng1 Ng8");
    assert_eq!((reason(&v), v["repetitions"].as_u64()), ("threefold_repetition", Some(3)));
    let v = state(None, "Nf3 Nf6 Ng1 Ng8");
    assert_eq!((v["game_over"].as_bool(), v["repetitions"].as_u64()), (Some(false), Some(2)));

    let v = state(Some("8/8/4k3/8/8/4K3/8/4R3 w - - 99 80"), "Rd1");
    assert_eq!(reason(&v), "fifty_move_rule");
    let v = state(Some("8/8/4k3/8/3r4/4K3/8/8 w - - 0 1"), "Kxd4");
    assert_eq!((reason(&v), v["insufficient_material"].as_bool()), ("insufficient_material", Some(true)));

    // Moves after the end are refused, naming the move.
    let v = state(None, "f3 e5 g4 Qh4# a3");
    assert!(v["error"].as_str().unwrap().contains("move 5 (a3)"), "{v}");
}

#[test]
fn state_handles_special_moves_and_input_styles() {
    // En passant, with coordinates and move numbers mixed in.
    let v = state(None, "1. e2e4 a6 2. e5 d5 3. exd6");
    assert_eq!(v["fen"], "rnbqkbnr/1pp1pppp/p2P4/8/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 3");
    // The en passant capture shows up as one, and its details are right.
    let v = json(&["moves", "--moves", "e4 a6 e5 d5"]);
    let ep = v.as_array().unwrap().iter().find(|m| m["san"] == "exd6").expect("exd6 is legal");
    assert_eq!(
        (ep["en_passant"].as_bool(), ep["capture"].as_bool(), ep["piece"].as_str()),
        (Some(true), Some(true), Some("pawn"))
    );
    // Castling both ways, and losing the right after a king move.
    let v = state(Some("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"), "O-O O-O-O");
    assert_eq!(v["fen"], "2kr3r/8/8/8/8/8/8/R4RK1 w - - 2 2");
    let v = json(&["moves", "--fen", "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1"]);
    let castles: Vec<&str> =
        v.as_array().unwrap().iter().filter(|m| m["castle"] == true).map(|m| m["san"].as_str().unwrap()).collect();
    assert_eq!(castles.len(), 2, "{castles:?}");
    // Promotion: four choices, check and mate flags.
    let v = json(&["moves", "--fen", "6k1/P7/8/8/8/8/8/K7 w - - 0 1"]);
    let promos: Vec<&str> = v.as_array().unwrap().iter().filter_map(|m| m["promotion"].as_str()).collect();
    assert_eq!(promos.len(), 4);
    let q = v.as_array().unwrap().iter().find(|m| m["uci"] == "a7a8q").unwrap();
    assert_eq!((q["san"].as_str(), q["check"].as_bool()), (Some("a8=Q+"), Some(true)));
    let v = json(&["moves", "--fen", "6k1/5ppp/8/8/8/8/8/3R2K1 w - - 0 1"]);
    let rd8 = v.as_array().unwrap().iter().find(|m| m["san"] == "Rd8#").unwrap();
    assert_eq!(rd8["mate"], true);
    // A game from a PGN file, continued with --moves.
    let v = json(&["state", "--pgn", &famous(), "--game", "2"]);
    assert_eq!(reason(&v), "checkmate");
    assert_eq!(v["opening"]["name"], "Philidor Defense");
    // Text output too.
    let o = cli(&["state", "--moves", "e4 c5"]);
    assert!(stdout(&o).contains("opening      B20 Sicilian Defense"), "{}", stdout(&o));
}

#[test]
fn bot_and_hint_answer_like_the_app() {
    // Mate in one: the bot finds it at every strength and the game ends.
    for depth in ["1", "6"] {
        let v = json(&["bot", "--fen", "6k1/5ppp/8/8/8/8/8/3R2K1 w - - 0 1", "--depth", depth, "--threads", "1"]);
        assert_eq!(v["move"]["san"], "Rd8#", "depth {depth}");
        assert_eq!(v["state"]["result"]["reason"], "checkmate");
        assert_eq!(v["score"]["mate"], 1);
    }
    // Hint gives the same move but leaves the game as it was.
    let v = json(&["hint", "--fen", "6k1/5ppp/8/8/8/8/8/3R2K1 w - - 0 1", "--depth", "3", "--threads", "1"]);
    assert_eq!((v["move"]["san"].as_str(), v["state"]["game_over"].as_bool()), (Some("Rd8#"), Some(false)));
    // --elo picks the matching depth; one thread gives the same answer twice.
    let a = json(&["bot", "--moves", "e4 e5", "--elo", "1650", "--threads", "1"]);
    assert_eq!((a["depth"].as_u64(), a["elo"].as_i64()), (Some(4), Some(1660)));
    let b = json(&["bot", "--moves", "e4 e5", "--elo", "1650", "--threads", "1"]);
    assert_eq!(a["move"], b["move"]);
    assert_eq!(a["state"]["ply"], 3);
    // No move when the game is over.
    let v = json(&["bot", "--moves", "f3 e5 g4 Qh4#"]);
    assert!(v["error"].as_str().unwrap().contains("over"));
}

#[test]
fn analysis_commands_answer_in_json() {
    let v = json(&["search", "--fen", "6k1/5ppp/8/8/8/8/8/3R2K1 w - - 0 1", "--depth", "4", "--threads", "1"]);
    assert_eq!((v["bestmove"]["san"].as_str(), v["score"]["mate"].as_i64()), (Some("Rd8#"), Some(1)));
    assert!(!v["lines"].as_array().unwrap().is_empty());
    let v = json(&["mate", "2", "--fen", "r2qkb1r/pp2nppp/3p4/2pNN1B1/2BnP3/3P4/PPP2PPP/R2bK2R w KQkq - 1 1"]);
    assert_eq!((v["mate_in"].as_u64(), v["move"]["san"].as_str()), (Some(2), Some("Nf6+")));
    assert!(json(&["mate", "1"])["mate_in"].is_null());
    let v = json(&["perft", "3", "--divide"]);
    assert_eq!((v["nodes"].as_u64(), v["divide"].as_array().unwrap().len()), (Some(8902), 20));
    let v = json(&["opening", "--moves", "e4 e5 Nf3 Nc6 Bb5 a6 h3"]);
    assert_eq!(v["eco"], "C70");
    assert!(json(&["opening"]).is_null());
    let v = json(&["elo"]);
    assert_eq!(v.as_array().unwrap().len(), 40);
    assert_eq!(
        (v[0]["depth"].as_u64(), v[0]["elo"].as_i64(), v[0]["measured"].as_bool()),
        (Some(1), Some(1301), Some(true))
    );

    let v = json(&["review", &famous(), "--game", "2", "--depth", "6", "--threads", "1"]);
    let g = &v[0];
    assert_eq!(
        (g["white"].as_str(), g["result"].as_str(), g["opening"]["name"].as_str()),
        (Some("Paul Morphy"), Some("1-0"), Some("Philidor Defense"))
    );
    let moves = g["moves"].as_array().unwrap();
    assert_eq!(moves.len(), 33);
    assert_eq!(moves.last().unwrap()["san"], "Rd8#");
    let w = g["players"]["white"]["accuracy"].as_f64().unwrap();
    let b = g["players"]["black"]["accuracy"].as_f64().unwrap();
    assert!(w > b, "Morphy plays better: {w} vs {b}");
    assert!(moves.iter().any(|m| m["class"] == "forced"));
    assert!(
        moves
            .iter()
            .filter(|m| m["better"].is_object())
            .all(|m| ["inaccuracy", "mistake", "miss", "blunder"].contains(&m["class"].as_str().unwrap()))
    );
}

#[test]
fn saved_games_can_be_listed_shown_and_deleted() {
    let dir = tmp("games");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_str().unwrap();
    std::fs::write(
        dir.join("2026-01-01_100000_A-vs-B.pgn"),
        "[Date \"2026.01.01\"]\n[Time \"10:00:00\"]\n[White \"A\"]\n[Black \"B\"]\n\n1. e4 e5 *\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("2026-02-01_100000_C-vs-D.pgn"),
        FOOLS_MATE.replace("[White", "[Date \"2026.02.01\"]\n[White"),
    )
    .unwrap();

    let v = json(&["games", "list", "--games-dir", d]);
    let list = v["games"].as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(
        (list[0]["white"].as_str(), list[0]["result"].as_str(), list[0]["moves"].as_u64()),
        (Some("Foolish"), Some("0-1"), Some(2))
    );
    let v = json(&["games", "show", "2", "--games-dir", d]);
    assert_eq!((v["tags"]["White"].as_str(), v["state"]["ply"].as_u64()), (Some("A"), Some(2)));

    // Deleting needs --yes.
    let v = json(&["games", "delete", "1", "--games-dir", d]);
    assert!(v["error"].as_str().unwrap().contains("--yes"));
    assert_eq!(json(&["games", "list", "--games-dir", d])["games"].as_array().unwrap().len(), 2);
    json(&["games", "delete", "1", "--yes", "--games-dir", d]);
    let v = json(&["games", "list", "--games-dir", d]);
    assert_eq!(v["games"].as_array().unwrap().len(), 1);
    assert_eq!(v["games"][0]["white"], "A");
    assert!(json(&["games", "show", "5", "--games-dir", d])["error"].as_str().unwrap().contains("no saved game 5"));
    let o = cli(&["games", "list", "--games-dir", d]);
    assert!(stdout(&o).contains("1 saved game(s)"), "{}", stdout(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn uci_session() {
    let script = "uci\nisready\nsetoption name Threads value 1\nposition startpos moves e2e4 e7e5\ngo depth 5\nposition fen 6k1/5ppp/8/8/8/8/8/3R2K1 w - - 0 1\ngo movetime 200\nquit\n";
    let mut child = Command::new(env!("CARGO_BIN_EXE_chess-cli"))
        .arg("uci")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // Send the commands one at a time so each search can finish before the next.
    let mut stdin = child.stdin.take().unwrap();
    for line in script.lines() {
        stdin.write_all(format!("{line}\n").as_bytes()).unwrap();
        if line.starts_with("go") {
            std::thread::sleep(std::time::Duration::from_millis(1500));
        }
    }
    drop(stdin);
    let out = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap();
    assert!(out.contains("id name chess-rs") && out.contains("uciok") && out.contains("readyok"), "{out}");
    let best: Vec<&str> = out.lines().filter(|l| l.starts_with("bestmove ")).collect();
    assert_eq!(best.len(), 2, "{out}");
    assert_ne!(best[0], "bestmove 0000");
    assert_eq!(best[1], "bestmove d1d8");
    assert!(out.contains("info depth 5 "), "{out}");
}

#[test]
fn version_is_reported_without_touching_the_network() {
    let v = json(&["version"]);
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!((v["checked"].as_bool(), v["update_available"].as_bool()), (Some(false), Some(false)));
    let o = cli(&["--version"]);
    assert_eq!(stdout(&o).trim(), concat!("chess-rs ", env!("CARGO_PKG_VERSION")));
}

#[test]
fn time_controls_and_the_bot_on_a_clock() {
    let v = json(&["time-controls"]);
    let codes: Vec<&str> = v["presets"].as_array().unwrap().iter().map(|p| p["code"].as_str().unwrap()).collect();
    assert_eq!(codes, ["3+0", "3+2", "5+0", "5+3", "10+0", "10+5", "15+10", "30+0"]);
    assert_eq!(v["presets"][1]["category"], "Blitz");
    assert_eq!(v["presets"][7]["category"], "Rapid");
    assert_eq!(v["presets"][1]["increment_seconds"], 2);

    // With 3 seconds left the bot moves fast, however deep it may search.
    let v = json(&["bot", "--moves", "e4 e5", "--depth", "40", "--clock", "3+2", "--time-left", "3", "--threads", "1"]);
    let budget = v["time_budget_ms"].as_u64().unwrap();
    assert!(budget <= 1000, "{budget}");
    assert!(v["time_ms"].as_u64().unwrap() < budget + 500, "{v}");
    assert!(v["reached_depth"].as_u64().unwrap() < 40);
    let v = json(&["bot", "--moves", "e4", "--depth", "2", "--threads", "1"]);
    assert!(v["time_budget_ms"].is_null());

    for (args, msg) in [
        (&["bot", "--time-left", "5"][..], "--time-left goes with --clock"),
        (&["bot", "--clock", "3+x"], "--clock"),
        (&["bot", "--clock", "3+2", "--time-left", "0"], "more than 0"),
    ] {
        let v = json(args);
        assert!(v["error"].as_str().unwrap().contains(msg), "{args:?}: {v}");
    }
}

#[test]
fn uninstall_lists_first_and_deletes_with_yes() {
    let dir = tmp("uninstall");
    let data = dir.join("data");
    std::fs::create_dir_all(data.join("games")).unwrap();
    std::fs::write(data.join("games/a.pgn"), FOOLS_MATE).unwrap();
    std::fs::write(data.join("games/notes.txt"), "mine").unwrap();
    std::fs::write(data.join("settings.json"), "{}").unwrap();
    let run = |args: &[&str]| {
        let mut all = vec!["uninstall", "--json"];
        all.extend(args);
        let o = Command::new(env!("CARGO_BIN_EXE_chess-cli"))
            .args(&all)
            .env("CHESS_RS_DATA_DIR", &data)
            .env("XDG_DATA_HOME", dir.join("share"))
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", stderr(&o));
        serde_json::from_str::<serde_json::Value>(&stdout(&o)).unwrap()
    };
    let v = run(&[]);
    assert_eq!(v["dry_run"], true);
    assert_eq!(v["saved_games"], 1);
    // The test binary is a development build: the program stays.
    assert!(v["note"].as_str().unwrap().contains("development build"), "{v}");
    let files: Vec<&str> = v["files"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert_eq!(files.len(), 2, "{files:?}");
    assert!(data.join("games/a.pgn").exists(), "a dry run deletes nothing");
    assert_eq!(run(&["--keep-games"])["saved_games"], 0);

    let v = run(&["--yes"]);
    assert_eq!(v["dry_run"], false);
    assert!(v["failed"].as_array().unwrap().is_empty(), "{v}");
    assert!(!data.join("games/a.pgn").exists() && !data.join("settings.json").exists());
    assert!(data.join("games/notes.txt").exists(), "only chess-rs files go");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unreasonable_options_are_refused_not_crashes() {
    for (args, msg) in [
        (&["bot", "--hash", "99999999999999"][..], "--hash can be at most"),
        (&["bot", "--threads", "200000"], "--threads can be at most"),
        (&["bot", "--clock", "3+2", "--time-left", "1e300"], "at most 86400"),
        (&["state", "--fen", "QQQQQQnk/Q4Q1n/Q5QQ/Q6Q/Q6Q/Q6Q/Q6Q/KQQQQQQQ w - - 0 1"], "more than 16 pieces"),
    ] {
        let v = json(args);
        assert!(v["error"].as_str().unwrap().contains(msg), "{args:?}: {v}");
    }
    let o = cli_stdin(&["uci"], "setoption\nposition\ngo\nstop\nisready\nquit\n");
    assert!(o.status.success() && stdout(&o).contains("readyok"), "{}", stderr(&o));
}

#[test]
fn only_saved_games_can_be_deleted_and_old_files_open() {
    let dir = tmp("not-a-game");
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_str().unwrap();
    let notes = dir.join("notes.txt");
    std::fs::write(&notes, "mine").unwrap();
    let v = json(&["games", "delete", notes.to_str().unwrap(), "--yes", "--games-dir", d]);
    assert!(v["error"].as_str().unwrap().contains("not a saved game"), "{v}");
    assert!(notes.exists());
    // A byte-order mark and Latin-1 letters, as older chess programs write them.
    let old = dir.join("old.pgn");
    std::fs::write(&old, b"\xef\xbb\xbf[Mode \"Human vs Human\"]\n\n1. e4 e5 *\n").unwrap();
    assert_eq!(json(&["state", "--pgn", old.to_str().unwrap()])["ply"], 2);
    assert_eq!(json(&["games", "list", "--games-dir", d])["games"][0]["unfinished"], true);
    std::fs::write(&old, b"[White \"Andr\xe9\"]\n\n1. e4 *\n").unwrap();
    assert_eq!(json(&["games", "list", "--games-dir", d])["games"][0]["white"], "Andr\u{e9}");
    let _ = std::fs::remove_dir_all(&dir);
}
