//! End-to-end GUI tests: the real `ChessApp` driven headlessly through
//! egui_kittest with synthetic pointer events and AccessKit button lookups.
//! The bot runs on its real background thread.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use chess_engine::types::parse_sq;
use chess_engine::{Color, GameResult, PieceType, Position};
use chess_rs::app::OnlineState;
use chess_rs::online::Network;
use chess_rs::worker::Purpose;
use chess_rs::{AppConfig, ChessApp, HomeLink, Mode, SidePick, Tab};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, Option<ChessApp>>;

fn cfg() -> AppConfig {
    AppConfig {
        depth: 4,
        threads: 1,
        hash_mb: 16,
        mode: Mode::HumanVsBot,
        side: SidePick::White,
        fen: None,
        bot_delay: Duration::ZERO,
        games_dir: None,
        review_depth: 5,
        network: Network::local(),
        sounds: false,
        check_updates: false,
        settings: None,
        time_control: None,
        program: None,
        share_dir: None,
        installed: Vec::new(),
        start_tab: Tab::Play,
    }
}

fn temp_games_dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("games-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn play_san(h: &mut H, moves: &[&str]) {
    for s in moves {
        let m = chess_engine::parse_move(app(h).game.position(), s).unwrap();
        app_mut(h).play_move(m);
    }
    h.step();
}

fn harness_with(cfg: AppConfig, render: bool) -> H {
    let builder = Harness::<Option<ChessApp>>::builder().with_size(egui::vec2(1280.0, 880.0));
    let builder = if render { builder.wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        move |ui, app: &mut Option<ChessApp>| app.get_or_insert_with(|| ChessApp::new(ui.ctx(), cfg.clone())).draw(ui),
        None,
    );
    h.step();
    h.step();
    h
}

fn harness(cfg: AppConfig) -> H {
    harness_with(cfg, false)
}

fn app(h: &H) -> &ChessApp {
    h.state().as_ref().unwrap()
}

fn app_mut(h: &mut H) -> &mut ChessApp {
    h.state_mut().as_mut().unwrap()
}

/// Step the UI until `cond` holds (the engine thread works in real time).
fn wait(h: &mut H, what: &str, cond: impl Fn(&ChessApp) -> bool) {
    let t = Instant::now();
    while !cond(app(h)) {
        assert!(t.elapsed() < Duration::from_secs(30), "timed out waiting for: {what}");
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn center(h: &H, sq: &str) -> egui::Pos2 {
    app(h).board.square_rect(parse_sq(sq).unwrap()).center()
}

fn click_square(h: &mut H, sq: &str) {
    let p = center(h, sq);
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.drop_at(p);
    h.step();
}

fn drag_piece(h: &mut H, from: &str, to: &str) {
    let (a, b) = (center(h, from), center(h, to));
    h.hover_at(a);
    h.step();
    h.drag_at(a);
    h.step();
    for i in 1..=6 {
        h.hover_at(a + (b - a) * (i as f32 / 6.0));
        h.step();
    }
    h.drop_at(b);
    h.step();
}

fn click_button(h: &mut H, label: &str) {
    h.get_by_label(label).click();
    h.step();
    h.step();
}

fn shots_dir() -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ui-screenshots");
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn click_to_move_and_bot_replies() {
    let mut h = harness(cfg());
    assert!(app(&h).status_text().starts_with("Your move"));
    click_square(&mut h, "e2");
    assert_eq!(app(&h).board.selected, parse_sq("e2"));
    click_square(&mut h, "e4");
    assert_eq!(app(&h).game.san_moves(), ["e4"]);
    wait(&mut h, "bot reply", |a| a.game.ply_count() == 2);
    assert_eq!(app(&h).game.side_to_move(), Color::White);
    assert!(app(&h).last_search.as_ref().is_some_and(|l| l.result.depth == 4));
}

#[test]
fn drag_and_drop_move() {
    let mut h = harness(cfg());
    drag_piece(&mut h, "g1", "f3");
    assert_eq!(app(&h).game.san_moves(), ["Nf3"]);
}

#[test]
fn illegal_moves_and_opponent_pieces_are_ignored() {
    let mut h = harness(cfg());
    click_square(&mut h, "e7"); // black pawn: not selectable for White
    assert_eq!(app(&h).board.selected, None);
    click_square(&mut h, "e2");
    click_square(&mut h, "e5"); // three squares: illegal
    assert_eq!(app(&h).game.ply_count(), 0);
    drag_piece(&mut h, "d1", "d5"); // queen is blocked
    assert_eq!(app(&h).game.ply_count(), 0);
    click_square(&mut h, "b1");
    assert_eq!(app(&h).board.selected, parse_sq("b1"));
    click_square(&mut h, "b1"); // clicking again deselects
    assert_eq!(app(&h).board.selected, None);
}

#[test]
fn promotion_dialog_underpromotes() {
    let mut h = harness(AppConfig { fen: Some("8/1P5k/8/8/8/8/8/K7 w - - 0 1".into()), ..cfg() });
    click_square(&mut h, "b7");
    click_square(&mut h, "b8");
    assert!(app(&h).promotion.is_some(), "promotion picker should open");
    assert_eq!(app(&h).game.ply_count(), 0);
    click_button(&mut h, "Knight");
    let pos = app(&h).game.position_at(1);
    assert_eq!(pos.piece_on(parse_sq("b8").unwrap()).map(|p| p.kind()), Some(PieceType::Knight));
    assert_eq!(app(&h).game.san_moves()[0], "b8=N");
}

#[test]
fn promotion_can_be_cancelled() {
    let mut h = harness(AppConfig { fen: Some("8/1P5k/8/8/8/8/8/K7 w - - 0 1".into()), ..cfg() });
    drag_piece(&mut h, "b7", "b8");
    assert!(app(&h).promotion.is_some());
    click_button(&mut h, "Cancel");
    assert!(app(&h).promotion.is_none());
    assert_eq!(app(&h).game.ply_count(), 0);
}

#[test]
fn human_delivers_checkmate() {
    let mut h = harness(AppConfig { fen: Some("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1".into()), ..cfg() });
    drag_piece(&mut h, "d1", "d8");
    h.step();
    assert_eq!(app(&h).game.result(), Some(GameResult::Checkmate { winner: Color::White }));
    assert_eq!(app(&h).status_text(), "Checkmate — White wins");
    // Board is now read-only.
    click_square(&mut h, "g1");
    assert_eq!(app(&h).board.selected, None);
}

#[test]
fn bot_finds_mate_against_human() {
    // Human plays Black; the bot (White) has mate in 1.
    let mut h = harness(AppConfig {
        side: SidePick::Black,
        fen: Some("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1".into()),
        ..cfg()
    });
    assert!(app(&h).board.flipped, "board flips when playing Black");
    wait(&mut h, "bot mates", |a| a.game.result().is_some());
    assert_eq!(app(&h).game.result(), Some(GameResult::Checkmate { winner: Color::White }));
}

#[test]
fn undo_takes_back_human_and_bot_moves() {
    let mut h = harness(cfg());
    click_square(&mut h, "d2");
    click_square(&mut h, "d4");
    wait(&mut h, "bot reply", |a| a.game.ply_count() == 2);
    click_button(&mut h, "Undo");
    assert_eq!(app(&h).game.ply_count(), 0);
    assert_eq!(app(&h).game.position(), &Position::startpos());
    assert!(app(&h).status_text().starts_with("Your move"));
}

#[test]
fn hint_shows_a_legal_move() {
    let mut h = harness(cfg());
    click_button(&mut h, "Hint");
    wait(&mut h, "hint", |a| a.hint.is_some());
    let hint = app(&h).hint.unwrap();
    assert!(app(&h).game.legal_moves().contains(&hint));
    assert_eq!(app(&h).last_search.as_ref().unwrap().purpose, Purpose::Hint);
    assert_eq!(app(&h).game.ply_count(), 0, "a hint must not play a move");
}

#[test]
fn keyboard_shortcuts() {
    let mut h = harness(cfg());
    h.key_press(egui::Key::F);
    h.step();
    assert!(app(&h).board.flipped);
    click_square(&mut h, "e2");
    click_square(&mut h, "e4");
    wait(&mut h, "bot reply", |a| a.game.ply_count() == 2);
    h.key_press(egui::Key::ArrowLeft);
    h.step();
    assert_eq!(app(&h).view_ply, Some(1));
    assert!(app(&h).is_reviewing());
    h.key_press(egui::Key::End);
    h.step();
    assert_eq!(app(&h).view_ply, None);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.step();
    assert_eq!(app(&h).game.ply_count(), 0);
}

#[test]
fn reviewing_history_blocks_moves() {
    let mut h = harness(cfg());
    click_square(&mut h, "e2");
    click_square(&mut h, "e4");
    wait(&mut h, "bot reply", |a| a.game.ply_count() == 2);
    app_mut(&mut h).view_ply = Some(0);
    h.step();
    click_square(&mut h, "d2");
    click_square(&mut h, "d4");
    assert_eq!(app(&h).game.ply_count(), 2, "no moves while reviewing");
}

#[test]
fn bot_vs_bot_plays_on_its_own_and_pauses() {
    let mut h = harness(AppConfig { mode: Mode::BotVsBot, depth: 2, ..cfg() });
    wait(&mut h, "several bot moves", |a| a.game.ply_count() >= 6);
    click_button(&mut h, "Pause");
    let n = app(&h).game.ply_count();
    // An in-flight search may still land once; afterwards play must stop.
    for _ in 0..40 {
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    let after = app(&h).game.ply_count();
    assert!(after <= n + 1);
    for _ in 0..40 {
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(app(&h).game.ply_count(), after);
}

#[test]
fn new_game_as_black_lets_bot_open() {
    let mut h = harness(cfg());
    app_mut(&mut h).set_side(SidePick::Black);
    click_button(&mut h, "New game");
    assert_eq!(app(&h).human, Color::Black);
    wait(&mut h, "bot opening move", |a| a.game.ply_count() == 1);
    assert!(app(&h).status_text().starts_with("Your move (Black)"));
}

#[test]
fn resign_ends_the_game() {
    let mut h = harness(cfg());
    click_button(&mut h, "Resign");
    assert_eq!(app(&h).game.result(), Some(GameResult::Resignation { winner: Color::Black }));
}

/// Renders screenshots of key states (inspect them under target/tmp/ui-screenshots).
#[test]
fn render_screenshots() {
    let mut h = harness_with(cfg(), true);
    for _ in 0..4 {
        h.step();
    }
    h.render().unwrap().save(shots_dir().join("01-start.png")).unwrap();
    app_mut(&mut h).update =
        Some(chess_rs::update::Release { version: "0.2.0".into(), url: "https://example.com".into() });
    h.step();
    h.render().unwrap().save(shots_dir().join("10-update-notice.png")).unwrap();
    app_mut(&mut h).update = None;
    h.step();
    click_square(&mut h, "e2");
    h.step();
    h.render().unwrap().save(shots_dir().join("02-selected.png")).unwrap();
    click_square(&mut h, "e4");
    wait(&mut h, "bot reply", |a| a.game.ply_count() == 2);
    for _ in 0..4 {
        h.step();
    }
    h.render().unwrap().save(shots_dir().join("03-after-reply.png")).unwrap();

    let mut h = harness_with(AppConfig { fen: Some("8/1P5k/8/8/8/8/8/K7 w - - 0 1".into()), ..cfg() }, true);
    click_square(&mut h, "b7");
    click_square(&mut h, "b8");
    h.step();
    h.render().unwrap().save(shots_dir().join("04-promotion.png")).unwrap();

    let mut h = harness_with(AppConfig { fen: Some("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1".into()), ..cfg() }, true);
    drag_piece(&mut h, "d1", "d8");
    for _ in 0..4 {
        h.step();
    }
    h.render().unwrap().save(shots_dir().join("05-checkmate.png")).unwrap();

    // A clock, and a pre-move waiting for the bot.
    let tc = chess_rs::clock::TimeControl::minutes(3, 2);
    let mut h =
        harness_with(AppConfig { time_control: Some(Some(tc)), bot_delay: Duration::from_secs(3), ..cfg() }, true);
    play_san(&mut h, &["e4"]);
    wait(&mut h, "bot reply", |a| a.game.ply_count() == 2);
    play_san(&mut h, &["Nf3"]);
    drag_piece(&mut h, "f1", "c4");
    for _ in 0..4 {
        h.step();
    }
    h.render().unwrap().save(shots_dir().join("11-clock-and-premove.png")).unwrap();
}

#[test]
fn en_passant_by_clicking() {
    // After 1.e4 Nf6 2.e5 d5, White can take en passant on d6.
    let mut h = harness(AppConfig {
        fen: Some("rnbqkb1r/ppp1pppp/5n2/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3".into()),
        ..cfg()
    });
    click_square(&mut h, "e5");
    click_square(&mut h, "d6");
    let pos = app(&h).game.position_at(1);
    assert_eq!(app(&h).game.san_moves()[0], "exd6");
    assert!(pos.piece_on(parse_sq("d5").unwrap()).is_none(), "captured pawn removed from d5");
    assert_eq!(pos.piece_on(parse_sq("d6").unwrap()).map(|p| p.kind()), Some(PieceType::Pawn));
}

#[test]
fn castling_by_dragging_the_king() {
    let mut h = harness(AppConfig { fen: Some("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w KQkq - 0 1".into()), ..cfg() });
    drag_piece(&mut h, "e1", "g1");
    assert_eq!(app(&h).game.san_moves()[0], "O-O");
    let pos = app(&h).game.position_at(1);
    assert_eq!(pos.piece_on(parse_sq("f1").unwrap()).map(|p| p.kind()), Some(PieceType::Rook));
}

#[test]
fn live_position_counter_while_thinking() {
    // Deep search so the bot is still thinking while we watch the counter.
    let mut h = harness_with(AppConfig { side: SidePick::Black, depth: 40, threads: 2, ..cfg() }, true);
    wait(&mut h, "bot starts thinking", |a| a.is_thinking() && a.live_positions().is_some_and(|n| n > 0));
    let first = app(&h).live_positions().unwrap();
    wait(&mut h, "counter keeps rising", |a| a.live_positions().is_some_and(|n| n > first * 2 + 100_000));
    // The count is shown prominently in the side panel.
    let label = format!("Positions searched: {}", chess_rs::app::with_commas(app(&h).live_positions().unwrap()));
    assert!(label.contains(','));
    h.step();
    assert!(h.query_by_label_contains("Positions searched:").is_some(), "counter label visible");
    h.render().unwrap().save(shots_dir().join("06-positions-counter.png")).unwrap();
    click_button(&mut h, "Move now");
    wait(&mut h, "bot plays after Move now", |a| a.game.ply_count() == 1);
    assert!(app(&h).live_positions().is_none(), "counter hidden when not searching");
    assert!(h.query_by_label_contains("Positions searched:").is_none());
}

#[test]
fn thousands_separators() {
    use chess_rs::app::with_commas;
    assert_eq!(with_commas(0), "0");
    assert_eq!(with_commas(999), "999");
    assert_eq!(with_commas(1_000), "1,000");
    assert_eq!(with_commas(12_345_678), "12,345,678");
    assert_eq!(with_commas(u64::MAX), "18,446,744,073,709,551,615");
}

#[test]
fn games_are_autosaved_and_undo_updates_the_file() {
    let dir = temp_games_dir("autosave");
    let mut h = harness(AppConfig { games_dir: Some(dir.clone()), ..cfg() });
    click_square(&mut h, "e2");
    click_square(&mut h, "e4");
    wait(&mut h, "bot reply", |a| a.game.ply_count() == 2);
    let path = app(&h).record.clone().expect("game file created on first move");
    let saved = chess_engine::pgn::parse_one(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved.moves.len(), 2);
    assert_eq!(saved.tag("White"), Some("Human"));
    assert_eq!(saved.tag("Black"), Some("chess-rs"));
    assert_eq!(saved.result, "*");
    click_button(&mut h, "Undo");
    assert!(!path.exists(), "a game undone back to the start leaves no file");
    click_square(&mut h, "d2");
    click_square(&mut h, "d4");
    wait(&mut h, "bot reply", |a| a.game.ply_count() == 2);
    click_button(&mut h, "Resign");
    let path = app(&h).record.clone().unwrap();
    let saved = chess_engine::pgn::parse_one(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved.result, "0-1");
    assert!(saved.tag("Termination").unwrap().contains("resigns"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn review_current_game_rates_the_blunder() {
    let dir = temp_games_dir("review");
    let mut h = harness_with(AppConfig { games_dir: Some(dir.clone()), mode: Mode::HumanVsHuman, ..cfg() }, true);
    play_san(&mut h, &["f3", "e5", "g4", "Qh4#"]);
    assert!(app(&h).game.result().is_some());
    click_button(&mut h, "Game review");
    assert_eq!(app(&h).tab, chess_rs::Tab::Review);
    wait(&mut h, "analysis", |a| a.review.as_ref().is_some_and(|r| r.review.is_some()));
    let r = app(&h).review.as_ref().unwrap().review.clone().unwrap();
    use chess_engine::analysis::MoveClass;
    assert_eq!(r.moves[2].class, MoveClass::Blunder, "2.g4?? allows mate");
    assert!(matches!(r.moves[3].class, MoveClass::Best | MoveClass::Great | MoveClass::Brilliant));
    assert!(r.accuracy[1] > r.accuracy[0], "Black played better: {:?}", r.accuracy);
    // Summary UI shows accuracy cards and the rating table.
    h.step();
    assert!(h.query_by_label_contains("White accuracy").is_some());
    assert!(h.query_by_label("Blunder").is_some());
    // Navigate: keys, then clicking the evaluation graph.
    h.key_press(egui::Key::End);
    h.step();
    assert_eq!(app(&h).review.as_ref().unwrap().ply, 4);
    h.key_press(egui::Key::ArrowLeft);
    h.step();
    assert_eq!(app(&h).review.as_ref().unwrap().ply, 3);
    assert!(h.query_by_label_contains("is a blunder").is_some(), "explains the blunder");
    assert!(h.query_by_label_contains("Best was").is_some(), "names the better move");
    for _ in 0..3 {
        h.step();
    }
    h.render().unwrap().save(shots_dir().join("07-game-review.png")).unwrap();

    // The review was stored in the game's PGN file.
    let path = app(&h).record.clone().unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("[%eval") && text.contains("WhiteAccuracy"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn games_tab_lists_reviews_and_deletes() {
    let dir = temp_games_dir("tab");
    // Seed the folder with two self-play games.
    let lib = chess_rs::library::GameLibrary::new(&dir);
    let sp = chess_rs::selfplay::SelfPlay { games: 2, depth: 2, threads: 1, seed: 7 };
    chess_rs::selfplay::generate(&lib, &sp, |_, _, _| {}).unwrap();

    let mut h = harness_with(AppConfig { games_dir: Some(dir.clone()), review_depth: 3, ..cfg() }, true);
    click_button(&mut h, "Games");
    assert_eq!(app(&h).tab, chess_rs::Tab::Games);
    assert_eq!(app(&h).games.len(), 2);
    assert!(h.query_by_label_contains("Saved games (2)").is_some());
    for _ in 0..3 {
        h.step();
    }
    h.render().unwrap().save(shots_dir().join("08-games-tab.png")).unwrap();

    // Review the first game: it is analysed and the file gains accuracy tags.
    h.get_all_by_label("Review").next().unwrap().click();
    h.step();
    assert_eq!(app(&h).tab, chess_rs::Tab::Review);
    wait(&mut h, "analysis", |a| a.review.as_ref().is_some_and(|r| r.review.is_some()));
    click_button(&mut h, "Games");
    h.step();
    assert!(app(&h).games.iter().any(|g| g.accuracy.is_some()), "reviewed game shows its accuracy");

    // Clicking a graph point jumps there (reopen the review first).
    click_button(&mut h, "Game Review");
    let n = app(&h).review.as_ref().unwrap().game.ply_count();
    let rect = app(&h).board.rect;
    let graph_y = rect.bottom() + 34.0 + 6.0 + 8.0 + 40.0;
    let x = rect.left() - 28.0 + (rect.width() + 28.0) * 0.5;
    h.hover_at(egui::pos2(x, graph_y));
    h.step();
    h.drag_at(egui::pos2(x, graph_y));
    h.step();
    h.drop_at(egui::pos2(x, graph_y));
    h.step();
    let ply = app(&h).review.as_ref().unwrap().ply;
    assert!(ply.abs_diff(n / 2) <= 1, "graph click at the middle -> ply {ply} of {n}");

    // Delete needs confirmation.
    click_button(&mut h, "Games");
    h.get_all_by_label("Delete").next().unwrap().click();
    h.step();
    h.step();
    assert_eq!(app(&h).games.len(), 2, "first click only asks");
    click_button(&mut h, "Confirm delete");
    assert_eq!(app(&h).games.len(), 1);
    assert_eq!(lib.list().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn review_a_pasted_pgn() {
    let mut h = harness(AppConfig { review_depth: 3, ..cfg() });
    click_button(&mut h, "Games");
    app_mut(&mut h).open_review(
        chess_engine::pgn::parse_one("1. e4 e5 2. Qh5 Nc6 3. Bc4 Nf6 4. Qxf7# 1-0").unwrap(),
        None,
        true,
    );
    wait(&mut h, "analysis", |a| a.review.as_ref().is_some_and(|r| r.review.is_some()));
    let r = app(&h).review.as_ref().unwrap().review.clone().unwrap();
    assert_eq!(r.moves[5].class, chess_engine::analysis::MoveClass::Blunder, "3...Nf6??");
    // Stop / re-analyse controls exist (deep enough to still be running when stopped).
    app_mut(&mut h).review_depth = 30;
    click_button(&mut h, "Re-analyze");
    assert!(app(&h).review.as_ref().unwrap().is_running());
    click_button(&mut h, "Stop analysis");
    assert!(!app(&h).review.as_ref().unwrap().is_running());
}

// ---------------------------------------------------------------- marking up the board

fn right_drag(h: &mut H, from: &str, to: &str, mods: egui::Modifiers) {
    let (a, b) = (center(h, from), center(h, to));
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: mods,
    };
    h.hover_at(a);
    h.step();
    h.event(egui::Event::ModifiersChanged(mods));
    h.event(button(a, true));
    h.step();
    for i in 1..=4 {
        h.hover_at(a + (b - a) * (i as f32 / 4.0));
        h.step();
    }
    h.event(button(b, false));
    h.step();
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.step();
}

#[test]
fn right_click_draws_arrows_and_circles() {
    use chess_rs::board::{Mark, MarkColor};
    let mut h = harness_with(AppConfig { mode: Mode::HumanVsHuman, ..cfg() }, true);
    let sq = |s: &str| parse_sq(s).unwrap();
    let none = egui::Modifiers::NONE;

    right_drag(&mut h, "e2", "e4", none);
    assert_eq!(app(&h).board.marks, [Mark { from: sq("e2"), to: sq("e4"), color: MarkColor::Green }]);
    assert_eq!(app(&h).game.ply_count(), 0, "a right-drag never moves a piece");
    assert_eq!(app(&h).board.selected, None);

    right_drag(&mut h, "d5", "d5", none); // a right-click circles the square
    right_drag(&mut h, "g1", "f3", egui::Modifiers::SHIFT);
    right_drag(&mut h, "c4", "f7", egui::Modifiers::ALT);
    let marks = &app(&h).board.marks;
    assert_eq!(marks.len(), 4);
    assert!(marks.contains(&Mark { from: sq("d5"), to: sq("d5"), color: MarkColor::Green }));
    assert!(marks.contains(&Mark { from: sq("g1"), to: sq("f3"), color: MarkColor::Red }));
    assert!(marks.contains(&Mark { from: sq("c4"), to: sq("f7"), color: MarkColor::Blue }));
    h.render().unwrap().save(shots_dir().join("09-arrows-and-circles.png")).unwrap();

    // Drawing the same arrow again removes it; another colour recolours it.
    right_drag(&mut h, "e2", "e4", none);
    right_drag(&mut h, "d5", "d5", egui::Modifiers::SHIFT);
    let marks = &app(&h).board.marks;
    assert_eq!(marks.len(), 3);
    assert!(marks.contains(&Mark { from: sq("d5"), to: sq("d5"), color: MarkColor::Red }));

    // A left click clears them all.
    click_square(&mut h, "a5");
    assert!(app(&h).board.marks.is_empty());

    // So does playing a move.
    right_drag(&mut h, "e7", "e5", none);
    assert_eq!(app(&h).board.marks.len(), 1);
    click_square(&mut h, "e2");
    assert_eq!(app(&h).board.marks.len(), 0, "the click that picks up a piece clears them");
    right_drag(&mut h, "e7", "e5", none);
    click_square(&mut h, "e4");
    assert_eq!(app(&h).game.san_moves(), ["e4"]);
    assert!(app(&h).board.marks.is_empty());
}

#[test]
fn the_opening_is_named_as_you_play_and_review() {
    let mut h = harness(AppConfig { mode: Mode::HumanVsHuman, ..cfg() });
    assert!(app(&h).opening().is_none());
    click_square(&mut h, "e2");
    click_square(&mut h, "e4");
    click_square(&mut h, "c7");
    click_square(&mut h, "c5");
    assert_eq!(app(&h).opening().map(|o| o.name), Some("Sicilian Defense"));
    assert!(h.query_by_label("B20 · Sicilian Defense").is_some(), "shown in the side panel");
    // Stepping back through the moves names the earlier position.
    h.key_press(egui::Key::ArrowLeft);
    h.step();
    assert_eq!(app(&h).opening().map(|o| o.name), Some("King's Pawn Game"));

    app_mut(&mut h).open_review(
        chess_engine::pgn::parse_one("1. e4 e5 2. Nf3 d6 3. d4 Bg4 4. dxe5 Bxf3 *").unwrap(),
        None,
        false,
    );
    h.step();
    h.step();
    let st = app(&h).review.as_ref().unwrap();
    assert_eq!(st.opening().map(|o| o.name), Some("Philidor Defense"));
    assert!(h.query_by_label_contains("Philidor Defense").is_some(), "shown in Game Review");
}

#[test]
fn update_notice_links_to_the_download_and_can_be_hidden() {
    let mut h = harness(cfg());
    assert!(app(&h).update.is_none(), "tests never ask GitHub");
    let url = "https://github.com/example/chess-rs/releases/tag/v9.0.0";
    app_mut(&mut h).update = Some(chess_rs::update::Release { version: "9.0.0".into(), url: url.into() });
    h.step();
    let text = format!("chess-rs 9.0.0 is out (you have {})", chess_rs::update::CURRENT);
    assert!(h.query_by_label(&text).is_some(), "notice shown");
    h.get_by_label("Download").click();
    h.step();
    let opened = h
        .output()
        .platform_output
        .commands
        .iter()
        .any(|c| matches!(c, egui::OutputCommand::OpenUrl(o) if o.url == url));
    assert!(opened, "Download opens the release page");
    click_button(&mut h, "×");
    assert!(app(&h).update_dismissed);
    assert!(h.query_by_label(&text).is_none(), "notice hidden");
}

// ---------------------------------------------------------------- online

/// Step two apps until `cond` holds (their network threads run in real time).
fn wait_both(a: &mut H, b: &mut H, what: &str, cond: impl Fn(&ChessApp, &ChessApp) -> bool) {
    let t = Instant::now();
    while !cond(app(a), app(b)) {
        assert!(t.elapsed() < Duration::from_secs(30), "timed out waiting for: {what}");
        a.step();
        b.step();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Two apps on one in-process network: `host` hosts (playing `side`), and
/// `guest` joins by typing the code. Returns once both are playing.
fn online_pair(side: SidePick, render: bool) -> (H, H) {
    let network = Network::local();
    let online = AppConfig { mode: Mode::Online, network, ..cfg() };
    let mut host = harness_with(AppConfig { side, ..online.clone() }, render);
    let mut guest = harness_with(online, render);
    assert!(app(&host).status_text().contains("host a game"), "{}", app(&host).status_text());
    click_button(&mut host, "Host game");
    assert_eq!(app(&host).online_state, OnlineState::Hosting);
    assert_eq!(app(&host).status_text(), "Waiting for your opponent to join…");
    let code = app(&host).online_code().unwrap();
    if render {
        for _ in 0..4 {
            host.step();
        }
        host.render().unwrap().save(shots_dir().join("06-online-hosting.png")).unwrap();
    }
    // A typo is explained, not sent.
    app_mut(&mut guest).online_code_input = "K7QM-X2P0".into();
    click_button(&mut guest, "Join");
    assert!(app(&guest).online_error.as_ref().is_some_and(|e| e.contains("'0'")));
    assert_eq!(app(&guest).online_state, OnlineState::Idle);
    // Codes are case- and dash-insensitive.
    app_mut(&mut guest).online_code_input = code.to_lowercase().replace('-', "");
    click_button(&mut guest, "Join");
    wait_both(&mut host, &mut guest, "both connected", |h, g| {
        h.online_state == OnlineState::Playing && g.online_state == OnlineState::Playing
    });
    assert_eq!(app(&guest).online_code_input, code);
    assert_ne!(app(&host).human, app(&guest).human);
    (host, guest)
}

#[test]
fn online_game_between_two_apps() {
    let (mut white, mut black) = online_pair(SidePick::White, true);
    assert_eq!(app(&white).human, Color::White);
    assert!(app(&black).board.flipped, "Black sees the board from their side");
    assert!(app(&black).status_text().starts_with("Opponent's move"));

    // Black can't move on White's turn (it becomes a pre-move, cancelled here),
    // and nobody gets hints or take-backs.
    drag_piece(&mut black, "e7", "e5");
    assert_eq!(app(&black).game.ply_count(), 0);
    assert!(app(&black).premove.is_some());
    black.key_press(egui::Key::Escape);
    black.step();
    assert!(app(&black).premove.is_none());
    app_mut(&mut white).request_hint();
    assert!(app(&white).hint.is_none() && app(&white).last_search.is_none());

    let moves = [("e2", "e4"), ("e7", "e5"), ("f1", "c4"), ("b8", "c6"), ("d1", "h5"), ("g8", "f6")];
    for (i, (from, to)) in moves.iter().enumerate() {
        let (mover, other) = if i % 2 == 0 { (&mut white, &mut black) } else { (&mut black, &mut white) };
        drag_piece(mover, from, to);
        assert_eq!(app(mover).game.ply_count(), i + 1, "{from}-{to} was not played");
        wait_both(mover, other, "move to arrive", |_, o| o.game.ply_count() == i + 1);
    }
    app_mut(&mut white).undo(); // no take-backs online
    assert_eq!(app(&white).game.ply_count(), 6);
    click_square(&mut white, "h5");
    click_square(&mut white, "f7");
    wait_both(&mut white, &mut black, "mate to arrive", |_, b| b.game.result().is_some());
    let mate = Some(GameResult::Checkmate { winner: Color::White });
    assert_eq!(app(&white).game.result(), mate);
    assert_eq!(app(&black).game.result(), mate);
    assert_eq!(app(&black).game.san_moves(), ["e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6", "Qxf7#"]);
    for _ in 0..4 {
        black.step();
    }
    black.render().unwrap().save(shots_dir().join("07-online-mate-black.png")).unwrap();

    // Leaving tells the other player.
    click_button(&mut white, "Leave");
    assert_eq!(app(&white).online_state, OnlineState::Idle);
    wait_both(&mut white, &mut black, "leave to arrive", |_, b| matches!(b.online_state, OnlineState::Ended(_)));
    assert_eq!(app(&black).online_state, OnlineState::Ended("Your opponent left the game.".into()));
}

#[test]
fn online_draw_offers() {
    let (mut host, mut guest) = online_pair(SidePick::Black, false);
    assert_eq!(app(&guest).human, Color::White);
    drag_piece(&mut guest, "d2", "d4");
    wait_both(&mut host, &mut guest, "d4", |h, _| h.game.ply_count() == 1);

    // Declined offer.
    click_button(&mut guest, "Offer draw");
    assert!(app(&guest).i_offered_draw);
    wait_both(&mut host, &mut guest, "offer", |h, _| h.draw_offered_to_me);
    click_button(&mut host, "Decline");
    wait_both(&mut host, &mut guest, "decline", |_, g| !g.i_offered_draw);
    assert_eq!(app(&guest).game.result(), None);

    // Accepted offer ends both games as a draw.
    click_button(&mut host, "Offer draw");
    wait_both(&mut host, &mut guest, "offer", |_, g| g.draw_offered_to_me);
    click_button(&mut guest, "Accept draw");
    wait_both(&mut host, &mut guest, "accept", |h, _| h.game.result().is_some());
    assert_eq!(app(&host).game.result(), Some(GameResult::Agreement));
    assert_eq!(app(&guest).game.result(), Some(GameResult::Agreement));
}

#[test]
fn online_resignation_and_saved_pgn() {
    let dir = temp_games_dir("online");
    let network = Network::local();
    let online = AppConfig { mode: Mode::Online, network, games_dir: Some(dir.clone()), ..cfg() };
    let mut host = harness(AppConfig { side: SidePick::White, ..online.clone() });
    let mut guest = harness(AppConfig { games_dir: None, ..online });
    click_button(&mut host, "Host game");
    app_mut(&mut guest).online_code_input = app(&host).online_code().unwrap();
    click_button(&mut guest, "Join");
    wait_both(&mut host, &mut guest, "connected", |h, g| {
        h.online_state == OnlineState::Playing && g.online_state == OnlineState::Playing
    });
    drag_piece(&mut host, "g1", "f3");
    wait_both(&mut host, &mut guest, "Nf3", |_, g| g.game.ply_count() == 1);
    click_button(&mut guest, "Resign");
    let won = Some(GameResult::Resignation { winner: Color::White });
    assert_eq!(app(&guest).game.result(), won);
    wait_both(&mut host, &mut guest, "resignation", |h, _| h.game.result().is_some());
    assert_eq!(app(&host).game.result(), won);
    let pgn = std::fs::read_to_string(app(&host).record.clone().unwrap()).unwrap();
    for tag in ["[Event \"chess-rs online game\"]", "[White \"You\"]", "[Black \"Opponent\"]", "[Mode \"Online\"]"] {
        assert!(pgn.contains(tag), "missing {tag} in\n{pgn}");
    }
    assert!(!pgn.contains("BotDepth"));
    assert!(pgn.contains("1. Nf3 1-0"), "{pgn}");
}

#[test]
fn online_cancel_hosting_and_switching_modes() {
    let mut h = harness(AppConfig { mode: Mode::Online, ..cfg() });
    click_button(&mut h, "Host game");
    assert!(app(&h).online_active());
    click_button(&mut h, "Cancel");
    assert!(!app(&h).online_active());
    assert_eq!(app(&h).online_state, OnlineState::Idle);
    // Leaving Online mode while hosting stops hosting.
    click_button(&mut h, "Host game");
    app_mut(&mut h).set_mode(Mode::HumanVsBot);
    assert!(!app(&h).online_active());
    click_square(&mut h, "e2");
    click_square(&mut h, "e4");
    wait(&mut h, "bot reply", |a| a.game.ply_count() == 2);
}

#[test]
fn moves_slide_into_place_but_dropped_pieces_just_land() {
    let mut h = harness(AppConfig { mode: Mode::HumanVsHuman, ..cfg() });
    click_square(&mut h, "e2");
    click_square(&mut h, "e4");
    assert!(app(&h).board.is_animating(), "a clicked move slides");
    for _ in 0..60 {
        h.step();
    }
    assert!(!app(&h).board.is_animating(), "and stops");
    drag_piece(&mut h, "e7", "e5");
    assert!(!app(&h).board.is_animating(), "a dropped piece is already in place");
    // Castling slides both king and rook; turning animation off stops it.
    play_san(&mut h, &["Nf3", "Nc6", "Bc4", "Bc5"]);
    play_san(&mut h, &["O-O"]);
    assert!(app(&h).board.is_animating());
    assert_eq!(app(&h).board.sliding_pieces(), 2, "king and rook");
    app_mut(&mut h).board.animate = false;
    play_san(&mut h, &["Nf6"]);
    assert!(!app(&h).board.is_animating());
}

#[test]
fn bot_vs_bot_games_open_differently() {
    let mut h = harness(AppConfig { mode: Mode::BotVsBot, depth: 1, ..cfg() });
    let mut openings = std::collections::HashSet::new();
    for _ in 0..6 {
        wait(&mut h, "four book moves", |a| a.game.ply_count() >= 4);
        assert!(app(&h).last_from_book, "the opening comes from the book");
        openings.insert(app(&h).game.san_moves()[..4].to_vec());
        app_mut(&mut h).new_game();
    }
    assert!(openings.len() >= 2, "every game opened the same: {openings:?}");
}

#[test]
fn every_mode_is_a_visible_button() {
    let mut h = harness(cfg());
    for m in Mode::ALL {
        click_button(&mut h, m.label());
        assert_eq!(app(&h).mode, m);
    }
    assert!(app(&h).status_text().contains("host a game"));
}

#[test]
fn each_kind_of_move_gets_its_sound() {
    use chess_rs::sound::Sound;
    let at = |fen: &str| harness(AppConfig { mode: Mode::HumanVsHuman, fen: Some(fen.into()), ..cfg() });
    // A quiet move, then a capture.
    let mut h = at("4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1");
    click_square(&mut h, "e1");
    click_square(&mut h, "d1");
    assert_eq!(app(&h).last_sound, Some(Sound::Move));
    click_square(&mut h, "d5");
    click_square(&mut h, "e4");
    assert_eq!(app(&h).last_sound, Some(Sound::Capture));
    // Castling, then a check.
    let mut h = at("4k3/8/8/8/8/8/8/4K2R w K - 0 1");
    drag_piece(&mut h, "e1", "g1");
    assert_eq!(app(&h).last_sound, Some(Sound::Castle));
    click_square(&mut h, "e8");
    click_square(&mut h, "d8");
    click_square(&mut h, "f1");
    click_square(&mut h, "d1");
    assert_eq!(app(&h).last_sound, Some(Sound::Check));
    // Checkmate plays the end-of-game chime, not a move sound.
    let mut h = at("6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1");
    drag_piece(&mut h, "d1", "d8");
    h.step();
    assert_eq!(app(&h).last_sound, Some(Sound::GameEnd { lost: false }));
}

// ---------------------------------------------------------------- options, clocks, pre-moves, uninstall

#[test]
fn the_evaluation_bar_can_be_hidden() {
    let mut h = harness(cfg());
    let with_bar = app(&h).board.rect;
    app_mut(&mut h).show_eval_bar = false;
    h.step();
    h.step();
    let without = app(&h).board.rect;
    assert!(without.min.x < with_bar.min.x - 10.0, "the board moves into the bar's room: {with_bar:?} -> {without:?}");
    // Still playable.
    drag_piece(&mut h, "e2", "e4");
    assert_eq!(app(&h).game.ply_count().min(1), 1);
}

#[test]
fn auto_queen_skips_the_promotion_choice() {
    let fen = "8/4P3/8/8/8/8/k7/4K3 w - - 0 1";
    let mut h = harness(AppConfig { fen: Some(fen.into()), mode: Mode::HumanVsHuman, ..cfg() });
    app_mut(&mut h).auto_queen = true;
    drag_piece(&mut h, "e7", "e8");
    assert!(app(&h).promotion.is_none(), "no dialog");
    assert_eq!(app(&h).game.san_moves(), ["e8=Q"]);
}

#[test]
fn premoves_play_as_soon_as_it_is_your_turn() {
    let mut h = harness(AppConfig { bot_delay: Duration::from_millis(600), ..cfg() });
    drag_piece(&mut h, "e2", "e4");
    assert_eq!(app(&h).game.ply_count(), 1);
    // The bot is to move: line up Nf3.
    assert!(app(&h).premove_allowed());
    drag_piece(&mut h, "g1", "f3");
    let (g1, f3) = (parse_sq("g1").unwrap(), parse_sq("f3").unwrap());
    assert_eq!(app(&h).premove, Some((g1, f3)));
    assert_eq!(app(&h).game.ply_count(), 1, "not played yet");
    // Esc cancels it; make it again.
    h.key_press(egui::Key::Escape);
    h.step();
    assert_eq!(app(&h).premove, None);
    drag_piece(&mut h, "g1", "f3");
    assert_eq!(app(&h).premove, Some((g1, f3)));
    wait(&mut h, "bot reply and the pre-move", |a| a.game.ply_count() >= 3);
    assert_eq!(app(&h).game.san_moves()[2], "Nf3");
    assert_eq!(app(&h).premove, None);

    // Turned off: moving on the bot's turn does nothing.
    wait(&mut h, "bot's second move", |a| a.game.ply_count() == 4);
    app_mut(&mut h).premoves = false;
    play_san(&mut h, &["Nc3"]);
    assert!(!app(&h).premove_allowed());
    drag_piece(&mut h, "f1", "c4");
    assert_eq!(app(&h).premove, None);
}

#[test]
fn clocks_count_down_and_flag() {
    use chess_rs::clock::TimeControl;
    let mut h = harness(AppConfig { mode: Mode::HumanVsHuman, ..cfg() });
    assert!(app(&h).clock.is_none(), "no clock by default");
    // A preset button before the first move sets the clock of this game.
    click_button(&mut h, "3 | 2");
    assert_eq!(app(&h).time_control, Some(TimeControl::minutes(3, 2)));
    let clock = app(&h).clock.clone().unwrap();
    assert_eq!(clock.control, TimeControl::minutes(3, 2));
    assert_eq!(clock.running(), None, "not before the first moves");
    play_san(&mut h, &["e4", "e5"]);
    assert_eq!(app(&h).clock.as_ref().unwrap().running(), Some(Color::White));
    play_san(&mut h, &["Nf3"]);
    let c = app(&h).clock.clone().unwrap();
    assert_eq!(c.running(), Some(Color::Black));
    let white = c.left(Color::White, Instant::now());
    assert!(white > Duration::from_secs(181) && white <= Duration::from_secs(182), "increment added: {white:?}");
    assert!(app(&h).current_pgn().to_pgn().contains("[TimeControl \"180+2\"]"));

    // Custom: a tiny clock runs out.
    click_button(&mut h, "Custom");
    assert!(app(&h).status_text().contains("to move"));
    app_mut(&mut h).set_time_control(Some(TimeControl::parse("0.02+0").unwrap())); // 1.2 seconds
    app_mut(&mut h).new_game();
    play_san(&mut h, &["d4", "d5"]);
    wait(&mut h, "White's flag", |a| a.game.result().is_some());
    assert_eq!(app(&h).game.result(), Some(GameResult::Timeout { winner: Color::Black }));
    assert!(app(&h).current_pgn().to_pgn().contains("ran out of time"));

    // A lone king can't win on time.
    let fen = "4k3/8/8/8/8/8/4P3/4K3 b - - 0 1";
    app_mut(&mut h).load_fen(fen).unwrap();
    play_san(&mut h, &["Kd7", "e3"]);
    wait(&mut h, "Black's flag", |a| a.game.result().is_some());
    assert_eq!(app(&h).game.result(), Some(GameResult::Timeout { winner: Color::White }));
    app_mut(&mut h).load_fen("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1").unwrap();
    play_san(&mut h, &["Kd1", "Kd8"]);
    wait(&mut h, "White's flag", |a| a.game.result().is_some());
    assert_eq!(app(&h).game.result(), Some(GameResult::TimeoutVsInsufficientMaterial));
}

#[test]
fn the_bot_keeps_to_its_clock() {
    use chess_rs::clock::TimeControl;
    let cfg = AppConfig {
        depth: 40,
        mode: Mode::BotVsBot,
        threads: 2,
        time_control: Some(Some(TimeControl::parse("0.1+0").unwrap())), // 6 seconds each
        ..cfg()
    };
    let mut h = harness(cfg);
    // Depth 40 would take forever; with 6 seconds each the clock decides.
    wait(&mut h, "a few bot moves", |a| a.game.ply_count() >= 8 || a.game.result().is_some());
    let c = app(&h).clock.clone().unwrap();
    let now = Instant::now();
    assert!(c.left(Color::White, now) > Duration::ZERO && c.left(Color::Black, now) > Duration::ZERO);
}

#[test]
fn online_games_share_the_hosts_clock() {
    use chess_rs::clock::TimeControl;
    let network = Network::local();
    let online = AppConfig { mode: Mode::Online, network, ..cfg() };
    let tc = TimeControl::minutes(5, 3);
    let mut host = harness(AppConfig { side: SidePick::White, time_control: Some(Some(tc)), ..online.clone() });
    let mut guest = harness(online);
    click_button(&mut host, "Host game");
    app_mut(&mut guest).online_code_input = app(&host).online_code().unwrap();
    click_button(&mut guest, "Join");
    wait_both(&mut host, &mut guest, "connected with a clock", |h, g| {
        h.online_state == OnlineState::Playing && g.clock.is_some() && h.clock.is_some()
    });
    assert_eq!(app(&guest).clock.as_ref().unwrap().control, tc);
    for (i, (from, to)) in [("e2", "e4"), ("e7", "e5"), ("g1", "f3")].iter().enumerate() {
        let (mover, other) = if i % 2 == 0 { (&mut host, &mut guest) } else { (&mut guest, &mut host) };
        drag_piece(mover, from, to);
        wait_both(mover, other, "move to arrive", |_, o| o.game.ply_count() == i + 1);
    }
    // The guest knows White's time exactly: White's own report, with the increment.
    let white = app(&guest).clock.as_ref().unwrap().left(Color::White, Instant::now());
    assert!(white > Duration::from_secs(300) && white <= Duration::from_secs(303), "{white:?}");
    assert_eq!(app(&guest).clock.as_ref().unwrap().running(), Some(Color::Black));

    // The guest pre-moves; it goes out the moment White's move arrives.
    drag_piece(&mut guest, "b8", "c6");
    wait_both(&mut host, &mut guest, "Black's move", |h, _| h.game.ply_count() == 4);
    drag_piece(&mut guest, "g8", "f6");
    assert!(app(&guest).premove.is_some());
    drag_piece(&mut host, "f1", "c4");
    wait_both(&mut host, &mut guest, "the pre-move to arrive", |h, _| h.game.ply_count() == 6);
    assert_eq!(app(&host).game.san_moves()[5], "Nf6");

    // Running out of time online: the flagged player's app ends it for both.
    let short = TimeControl::parse("0.01+0").unwrap();
    app_mut(&mut host).clock = Some(chess_rs::clock::Clock::new(short));
    wait_both(&mut host, &mut guest, "flag", |h, g| h.game.result().is_some() && g.game.result().is_some());
    let lost = Some(GameResult::Timeout { winner: Color::Black });
    assert_eq!(app(&host).game.result(), lost);
    assert_eq!(app(&guest).game.result(), lost);
}

#[test]
fn settings_are_kept_between_runs() {
    let dir = temp_games_dir("settings");
    let path = dir.join("settings.json");
    let cfg = AppConfig { settings: Some(path.clone()), ..cfg() };
    let mut h = harness(cfg.clone());
    assert!(app(&h).show_eval_bar && !app(&h).auto_queen);
    assert!(!path.exists(), "nothing written until something changes");
    app_mut(&mut h).show_eval_bar = false;
    app_mut(&mut h).auto_queen = true;
    click_button(&mut h, "10 | 5");
    h.step();
    assert!(path.exists());
    let h2 = harness(cfg);
    assert!(!app(&h2).show_eval_bar && app(&h2).auto_queen);
    assert_eq!(app(&h2).time_control, Some(chess_rs::clock::TimeControl::minutes(10, 5)));
    assert!(app(&h2).clock.is_some(), "new games start with the saved clock");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn uninstall_removes_the_app_games_and_settings() {
    let root = temp_games_dir("uninstall");
    let pkg = root.join("chess-rs-0.1.0-linux-x86_64");
    std::fs::create_dir_all(&pkg).unwrap();
    for f in ["chess-rs", "chess-cli", "README.txt", "LICENSE"] {
        std::fs::write(pkg.join(f), "x").unwrap();
    }
    let data = root.join("chess-rs");
    let games = data.join("games");
    let cfg = AppConfig {
        games_dir: Some(games.clone()),
        settings: Some(data.join("settings.json")),
        program: Some(pkg.join("chess-rs")),
        ..cfg()
    };
    let mut h = harness(cfg);
    play_san(&mut h, &["e4"]);
    wait(&mut h, "bot reply", |a| a.game.ply_count() == 2);
    app_mut(&mut h).show_eval_bar = false; // writes settings.json
    h.step();
    assert!(games.read_dir().unwrap().count() == 1 && data.join("settings.json").exists());

    app_mut(&mut h).open_uninstall();
    h.step();
    h.step();
    assert_eq!(app(&h).uninstall.as_ref().unwrap().games, 1);
    // Keeping the games takes them off the list.
    app_mut(&mut h).set_uninstall_keep_games(true);
    assert_eq!(app(&h).uninstall.as_ref().unwrap().plan.games, 0);
    app_mut(&mut h).set_uninstall_keep_games(false);
    h.step();
    click_button(&mut h, "Uninstall");
    assert!(app(&h).uninstall.as_ref().unwrap().report.is_some());
    h.get_by_label("chess-rs has been removed");
    assert!(!pkg.exists(), "program folder gone");
    assert!(!data.exists(), "games and settings gone");
    // Nothing is written back afterwards.
    app_mut(&mut h).show_eval_bar = true;
    play_san(&mut h, &["Nf3"]);
    h.step();
    assert!(!data.exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn home_screen_links_to_everything() {
    let dir = temp_games_dir("home");
    let mut h = harness_with(AppConfig { start_tab: Tab::Home, games_dir: Some(dir.clone()), ..cfg() }, true);
    assert_eq!(app(&h).tab, Tab::Home, "the app opens on Home");
    for label in
        ["Play the bot", "Play a friend online", "Two players", "Watch the bot", "Review a game", "Saved games"]
    {
        h.get_by_label(label);
    }
    assert!(h.query_by_label("Continue your game").is_none(), "nothing to continue yet");
    h.render().unwrap().save(shots_dir().join("12-home.png")).unwrap();

    click_button(&mut h, "Two players");
    assert_eq!((app(&h).tab, app(&h).mode), (Tab::Play, Mode::HumanVsHuman));
    play_san(&mut h, &["e4"]);
    app_mut(&mut h).tab = Tab::Home;
    h.step();
    click_button(&mut h, "Continue your game");
    assert_eq!((app(&h).tab, app(&h).game.san_moves()), (Tab::Play, &["e4".to_string()][..]));

    // The same kind of game carries on; another kind starts a new one.
    app_mut(&mut h).tab = Tab::Home;
    h.step();
    click_button(&mut h, "Two players");
    assert_eq!(app(&h).game.ply_count(), 1);
    app_mut(&mut h).tab = Tab::Home;
    h.step();
    click_button(&mut h, "Play the bot");
    assert_eq!((app(&h).mode, app(&h).game.ply_count()), (Mode::HumanVsBot, 0));

    app_mut(&mut h).open_link(HomeLink::Games);
    assert_eq!(app(&h).tab, Tab::Games);
    app_mut(&mut h).open_link(HomeLink::Review);
    assert_eq!(app(&h).tab, Tab::Review);
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- continuing, reviewing and undoing safely

#[test]
fn an_unfinished_game_can_be_continued_after_restarting() {
    use chess_rs::clock::TimeControl;
    let dir = temp_games_dir("resume");
    let lib = chess_rs::library::GameLibrary::new(&dir);
    let base = AppConfig { games_dir: Some(dir.clone()), ..cfg() };
    let tc = TimeControl::minutes(3, 2);
    let mut h = harness(AppConfig { mode: Mode::HumanVsHuman, time_control: Some(Some(tc)), ..base.clone() });
    play_san(&mut h, &["e4", "e5", "Nf3"]);
    let date = lib.list()[0].date.clone();
    drop(h);

    // A new run offers it on Home.
    let mut h = harness_with(AppConfig { start_tab: Tab::Home, ..base.clone() }, true);
    h.render().unwrap().save(shots_dir().join("13-home-continue.png")).unwrap();
    click_button(&mut h, "Continue your game");
    assert_eq!((app(&h).tab, app(&h).mode), (Tab::Play, Mode::HumanVsHuman));
    assert_eq!(app(&h).game.san_moves(), ["e4", "e5", "Nf3"]);
    let c = app(&h).clock.clone().unwrap();
    assert_eq!(c.control, tc);
    let white = c.left(Color::White, Instant::now());
    assert!(white > Duration::from_secs(170) && white <= Duration::from_secs(184), "{white:?}");
    // It carries on in the same file.
    play_san(&mut h, &["Nc6"]);
    let games = lib.list();
    assert_eq!((games.len(), games[0].plies, &games[0].date), (1, 4, &date));
    assert!(games[0].unfinished);
    drop(h);

    // Playing Black against the bot, from the Games tab: same side and strength.
    let mut h = harness(AppConfig { side: SidePick::Black, depth: 2, ..base.clone() });
    wait(&mut h, "the bot's first move", |a| a.game.ply_count() == 1);
    play_san(&mut h, &["a6"]);
    wait(&mut h, "the bot's second move", |a| a.game.ply_count() == 3);
    let moves = app(&h).game.san_moves().to_vec();
    let path = app(&h).record.clone().unwrap();
    drop(h);
    let mut h = harness_with(base, true);
    click_button(&mut h, "Games");
    for _ in 0..3 {
        h.step();
    }
    h.render().unwrap().save(shots_dir().join("14-games-unfinished.png")).unwrap();
    assert_eq!(h.get_all_by_label("Continue").count(), 2);
    let i = app(&h).games.iter().position(|g| g.path == path).unwrap();
    app_mut(&mut h).resume_saved(i);
    h.step();
    assert_eq!((app(&h).human, app(&h).depth, app(&h).board.flipped), (Color::Black, 2, true));
    assert_eq!(app(&h).game.san_moves(), moves);
    // Finished games can't be continued.
    app_mut(&mut h).resign();
    assert!(!lib.list().iter().any(|g| g.path == path && g.unfinished));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_review_never_overwrites_moves_played_since() {
    let dir = temp_games_dir("review-race");
    let mut h = harness(AppConfig { mode: Mode::HumanVsHuman, games_dir: Some(dir.clone()), review_depth: 6, ..cfg() });
    play_san(&mut h, &["e4", "e5"]);
    app_mut(&mut h).review_current_game();
    play_san(&mut h, &["Nf3"]);
    wait(&mut h, "analysis", |a| a.review.as_ref().is_some_and(|r| r.review.is_some()));
    let lib = chess_rs::library::GameLibrary::new(&dir);
    assert_eq!(lib.list()[0].plies, 3, "the third move is still in the file");

    // A game deleted while it is analysed stays deleted.
    app_mut(&mut h).review_current_game();
    app_mut(&mut h).refresh_games();
    app_mut(&mut h).delete_saved(0);
    wait(&mut h, "analysis", |a| a.review.as_ref().is_some_and(|r| r.review.is_some()));
    assert!(lib.list().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn undo_after_losing_on_time_gives_the_time_back() {
    use chess_rs::clock::TimeControl;
    let tiny = TimeControl::parse("0.02+0").unwrap(); // 1.2 seconds
    let mut h = harness(AppConfig { mode: Mode::HumanVsHuman, time_control: Some(Some(tiny)), ..cfg() });
    play_san(&mut h, &["d4", "d5"]);
    wait(&mut h, "White's flag", |a| a.game.result().is_some());
    app_mut(&mut h).undo();
    h.step();
    assert_eq!((app(&h).game.result(), app(&h).game.ply_count()), (None, 1));
    assert_eq!(app(&h).clock.as_ref().unwrap().left(Color::White, Instant::now()), tiny.base);
}

#[test]
fn a_long_hint_can_be_cut_short() {
    let mut h = harness(AppConfig { depth: 40, ..cfg() });
    click_button(&mut h, "Hint");
    std::thread::sleep(Duration::from_millis(300));
    click_button(&mut h, "Show hint");
    wait(&mut h, "the hint", |a| a.hint.is_some());
    assert_eq!(app(&h).game.ply_count(), 0);
}

#[test]
fn board_colours_are_drawn_and_kept() {
    use chess_rs::board::BoardTheme;
    let dir = temp_games_dir("themes");
    // Online mode has the shortest side panel, so the options are in view.
    let cfg = AppConfig { settings: Some(dir.join("settings.json")), mode: Mode::Online, ..cfg() };
    let mut h = harness_with(cfg.clone(), true);
    click_button(&mut h, "Board options");
    for _ in 0..20 {
        h.step(); // the section slides open
    }
    click_button(&mut h, "Green");
    assert_eq!(app(&h).board.theme, BoardTheme::Green);
    h.render().unwrap().save(shots_dir().join("15-board-green.png")).unwrap();
    assert_eq!(app(&harness(cfg)).board.theme, BoardTheme::Green);
    let _ = std::fs::remove_dir_all(&dir);
}
