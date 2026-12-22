//! Games tab: every saved game, newest first, to continue, review or delete.

use std::time::Duration;

use chess_engine::Color;
use chess_engine::pgn::parse_one;
use egui::{Align, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use super::{ChessApp, MAX_DEPTH, Mode, Tab};
use crate::board;
use crate::clock::{self, Clock, TimeControl};
use crate::theme::{self, ACCENT, INK, LINE, MUTED, SURFACE};

impl ChessApp {
    /// Re-read the games folder.
    pub fn refresh_games(&mut self) {
        self.games = self.library.as_ref().map(|l| l.list()).unwrap_or_default();
        self.games_dirty = false;
    }

    /// Open a saved game in the Game Review tab (analysing it if needed).
    pub fn review_saved(&mut self, index: usize) {
        let Some(saved) = self.games.get(index).cloned() else { return };
        let Some(lib) = &self.library else { return };
        match lib.load(&saved.path) {
            Ok(pgn) => self.open_review(pgn, Some(saved.path), true),
            Err(e) => self.message = Some(format!("Could not open game: {e}")),
        }
    }

    pub fn delete_saved(&mut self, index: usize) {
        let Some(saved) = self.games.get(index).cloned() else { return };
        if let Some(lib) = &self.library
            && let Err(e) = lib.delete(&saved.path)
        {
            self.message = Some(format!("Could not delete: {e}"));
        }
        if self.record.as_ref() == Some(&saved.path) {
            self.record = None;
        }
        self.confirm_delete = None;
        self.refresh_games();
    }

    /// Carry on with a saved game that was left unfinished, in the same file.
    pub fn resume_saved(&mut self, index: usize) {
        let Some(saved) = self.games.get(index).cloned() else { return };
        if self.record.as_ref() == Some(&saved.path) && self.game_in_progress() {
            self.tab = Tab::Play; // it's the game on the board
            return;
        }
        let Some(lib) = &self.library else { return };
        let pgn = match lib.load(&saved.path) {
            Ok(pgn) => pgn,
            Err(e) => {
                self.message = Some(format!("Could not open game: {e}"));
                return;
            }
        };
        let mode = pgn.tag("Mode").and_then(Mode::from_label).filter(|&m| m != Mode::Online);
        let (Some(mode), "*") = (mode, pgn.result.as_str()) else { return };
        self.leave_online();
        self.mode = mode;
        if let Some(depth) = pgn.tag("BotDepth").and_then(|d| d.parse::<u32>().ok()) {
            self.depth = depth.clamp(1, MAX_DEPTH);
        }
        self.begin_game(pgn.to_game(), if saved.seen_from_black() { Color::Black } else { Color::White });
        self.clock = pgn.tag("TimeControl").and_then(TimeControl::from_pgn).map(|tc| {
            let left =
                |k: &str| pgn.tag(k).and_then(clock::parse_pgn_clock).unwrap_or(tc.base).max(Duration::from_secs(1));
            Clock::resumed(tc, [left("WhiteClock"), left("BlackClock")])
        });
        self.paused = mode == Mode::BotVsBot;
        // The date and players stay as they were; the rest is worked out on every save.
        for (key, value) in &mut self.record_tags {
            if let Some(old) = pgn.tag(key) {
                *value = old.to_string();
            }
        }
        self.record = Some(saved.path);
        self.message = Some("Carrying on where you left off".into());
        self.tab = Tab::Play;
    }

    pub(super) fn games_tab(&mut self, ui: &mut Ui) {
        if self.games_dirty {
            self.refresh_games();
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Saved games ({})", self.games.len())).size(24.0).strong().color(INK));
            if ui.button("Refresh").clicked() {
                self.refresh_games();
            }
        });
        let saved_to = match &self.library {
            Some(lib) => format!("Every game is saved automatically to {}", lib.dir().display()),
            None => "Game saving is off (--no-games).".to_string(),
        };
        ui.label(RichText::new(saved_to).size(13.5).color(MUTED));
        ui.add_space(6.0);

        let mut action = None;
        if self.games.is_empty() {
            theme::card(ui, |ui| {
                ui.label(RichText::new("No games yet").size(18.0).strong().color(INK));
                ui.label(RichText::new("Play one in the Play tab and it will appear here.").color(MUTED));
            });
        } else {
            let height = (ui.available_height() - 200.0).max(ROW_HEIGHT);
            // Only the rows in view are drawn, so a long list stays quick.
            egui::ScrollArea::vertical().id_salt("games_list").auto_shrink([false, true]).max_height(height).show_rows(
                ui,
                ROW_HEIGHT,
                self.games.len(),
                |ui, rows| {
                    for i in rows {
                        if let Some(a) = self.game_row(ui, i) {
                            action = Some((i, a));
                        }
                    }
                },
            );
        }
        match action {
            Some((i, RowAction::Resume)) => self.resume_saved(i),
            Some((i, RowAction::Review)) => self.review_saved(i),
            Some((i, RowAction::AskDelete)) => self.confirm_delete = self.games.get(i).map(|g| g.path.clone()),
            Some((i, RowAction::Delete)) => self.delete_saved(i),
            Some((_, RowAction::Keep)) => self.confirm_delete = None,
            None => {}
        }

        ui.add_space(6.0);
        theme::card(ui, |ui| {
            theme::title(ui, "Review any game: paste PGN");
            ui.add(
                egui::TextEdit::multiline(&mut self.pgn_input)
                    .hint_text("[Event \"...\"]\n1. e4 e5 2. Nf3 ...")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal(|ui| {
                if ui.button("Review pasted PGN").clicked() {
                    match parse_one(&self.pgn_input) {
                        Ok(pgn) if !pgn.moves.is_empty() => self.open_review(pgn, None, true),
                        Ok(_) => self.message = Some("That PGN has no moves".into()),
                        Err(e) => self.message = Some(format!("Invalid PGN: {e}")),
                    }
                }
                if let Some(m) = &self.message {
                    ui.label(RichText::new(m).color(MUTED));
                }
            });
        });
    }

    /// One saved game: its last position, who played, how it ended, and what to do with it.
    fn game_row(&self, ui: &mut Ui, index: usize) -> Option<RowAction> {
        let g = &self.games[index];
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
        ui.painter().rect(rect, 12.0, SURFACE, Stroke::new(1.0, LINE), StrokeKind::Inside);
        let side = ROW_HEIGHT - 20.0;
        let picture = Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(side, side));
        board::mini_board(ui, picture, &g.position, &self.images, self.board.theme, g.seen_from_black());

        let mut action = None;
        let inner = Rect::from_min_max(pos2(picture.max.x + 16.0, rect.min.y), rect.max - vec2(14.0, 0.0));
        let layout = Layout::right_to_left(Align::Center);
        let mut row = ui.new_child(UiBuilder::new().id_salt(("game", index)).max_rect(inner).layout(layout));
        let mut button = |ui: &mut Ui, text: &str, tip: &str, a: RowAction| {
            if ui.add(egui::Button::new(text).min_size(vec2(0.0, 32.0))).on_hover_text(tip).clicked() {
                action = Some(a);
            }
        };
        if self.confirm_delete.as_ref() == Some(&g.path) {
            button(&mut row, "Keep", "Don't delete it", RowAction::Keep);
            button(&mut row, "Confirm delete", "This can't be undone", RowAction::Delete);
        } else {
            button(&mut row, "Delete", "Delete this game", RowAction::AskDelete);
            button(&mut row, "Review", "Open in Game Review", RowAction::Review);
            if g.unfinished {
                button(&mut row, "Continue", "Carry on playing this game", RowAction::Resume);
            }
        }
        row.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add_space(32.0);
            let line = |ui: &mut Ui, text: RichText| ui.add(egui::Label::new(text).truncate());
            line(ui, RichText::new(format!("{} vs {}", g.white, g.black)).size(16.5).strong().color(INK));
            let (how, colour) = if g.result == "*" {
                ("Unfinished".to_string(), ACCENT)
            } else {
                (format!("{}  {}", g.result, g.termination), INK)
            };
            line(ui, RichText::new(how).size(14.0).color(colour));
            let accuracy = match &g.accuracy {
                Some((w, b)) => format!("accuracy {w} / {b}"),
                None => "not reviewed".to_string(),
            };
            let facts = format!("{} moves · {} · {accuracy}", g.moves(), nice_date(&g.date, &g.time));
            line(ui, RichText::new(facts).size(13.0).color(MUTED));
        });
        action
    }
}

const ROW_HEIGHT: f32 = 136.0;

/// What was clicked in a saved game's row.
#[derive(Copy, Clone)]
enum RowAction {
    Resume,
    Review,
    AskDelete,
    Delete,
    Keep,
}

/// PGN date and time ("2026.12.06", "17:11:43") as "6 Dec 2026, 17:11 UTC".
fn nice_date(date: &str, time: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut parts = date.split('.');
    let (y, m, d) = (parts.next(), parts.next(), parts.next());
    let month = m.and_then(|m| m.parse::<usize>().ok()).and_then(|m| MONTHS.get(m.wrapping_sub(1)));
    let (Some(y), Some(month), Some(Ok(d))) = (y, month, d.map(str::parse::<u8>)) else { return date.to_string() };
    match time.rsplit_once(':') {
        Some((hhmm, _)) => format!("{d} {month} {y}, {hhmm} UTC"),
        None => format!("{d} {month} {y}"),
    }
}

#[cfg(test)]
mod tests {
    use super::nice_date;

    #[test]
    fn dates_read_naturally() {
        assert_eq!(nice_date("2026.12.06", "17:11:43"), "6 Dec 2026, 17:11 UTC");
        assert_eq!(nice_date("1858.11.02", "?"), "2 Nov 1858");
        assert_eq!(nice_date("????.??.??", "?"), "????.??.??");
        assert_eq!(nice_date("2026.00.01", "?"), "2026.00.01");
    }
}
