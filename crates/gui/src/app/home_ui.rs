//! Home tab: the first screen, with a big link to everything the app does.

use chess_engine::{Color, Piece, PieceType};
use egui::{Align2, FontId, Rect, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use super::{ChessApp, Mode, Tab, strength_label};
use crate::theme::{ACCENT, INK, LINE, MUTED, RAISED, SURFACE};

/// Where a Home card leads.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HomeLink {
    /// Back to the game in progress.
    Continue,
    /// The last game played, when it was left unfinished.
    Resume,
    PlayBot,
    PlayOnline,
    TwoPlayers,
    WatchBot,
    Review,
    Games,
}

/// One card: what it opens, its picture, title and a line under it.
struct Card {
    link: HomeLink,
    piece: Piece,
    title: &'static str,
    detail: String,
}

impl ChessApp {
    /// Is there a game to go back to: started, not finished (or an online game)?
    pub fn game_in_progress(&self) -> bool {
        if self.mode == Mode::Online {
            return self.online_active();
        }
        self.game.ply_count() > 0 && self.game.result().is_none()
    }

    /// Open what a Home card links to.
    pub fn open_link(&mut self, link: HomeLink) {
        match link {
            HomeLink::Continue => self.tab = Tab::Play,
            HomeLink::Resume => self.resume_saved(0),
            HomeLink::PlayBot => self.play_mode(Mode::HumanVsBot),
            HomeLink::PlayOnline => self.play_mode(Mode::Online),
            HomeLink::TwoPlayers => self.play_mode(Mode::HumanVsHuman),
            HomeLink::WatchBot => self.play_mode(Mode::BotVsBot),
            HomeLink::Review => {
                // The review already open, else the newest saved game, else the empty tab.
                if self.review.is_none() {
                    if self.games_dirty {
                        self.refresh_games();
                    }
                    if !self.games.is_empty() {
                        self.review_saved(0);
                    }
                }
                self.tab = Tab::Review;
            }
            HomeLink::Games => {
                self.refresh_games();
                self.tab = Tab::Games;
            }
        }
    }

    /// The Play tab in mode `m`: the game in progress if it's already that kind, else a new one.
    fn play_mode(&mut self, m: Mode) {
        let keep = self.mode == m && self.game_in_progress();
        self.set_mode(m);
        if !keep && m != Mode::Online {
            self.new_game();
        }
        self.tab = Tab::Play;
    }

    /// What the Continue card says about the game in progress.
    fn continue_detail(&self) -> String {
        let moves = self.game.ply_count().div_ceil(2);
        let at = if moves == 0 { "Not started yet".to_string() } else { format!("Move {moves}") };
        let what = match self.mode {
            Mode::HumanVsBot => format!("against the bot ({})", strength_label(self.depth)),
            Mode::BotVsBot => "the bot playing itself".to_string(),
            Mode::HumanVsHuman => "two players on this computer".to_string(),
            Mode::Online => "online".to_string(),
        };
        format!("{at} · {what}")
    }

    pub(super) fn home_tab(&mut self, ui: &mut Ui) {
        if self.games_dirty {
            self.refresh_games();
        }
        let piece = |c, t| Piece::new(c, t);
        let games = self.games.len();
        let cards = [
            Card {
                link: HomeLink::PlayBot,
                piece: piece(Color::Black, PieceType::Knight),
                title: "Play the bot",
                detail: format!("{}; pick any strength", strength_label(self.depth)),
            },
            Card {
                link: HomeLink::PlayOnline,
                piece: piece(Color::White, PieceType::King),
                title: "Play a friend online",
                detail: "Share a short code. No account needed".into(),
            },
            Card {
                link: HomeLink::TwoPlayers,
                piece: piece(Color::White, PieceType::Pawn),
                title: "Two players",
                detail: "Take turns on this computer".into(),
            },
            Card {
                link: HomeLink::WatchBot,
                piece: piece(Color::Black, PieceType::Rook),
                title: "Watch the bot",
                detail: "It plays itself from a random opening".into(),
            },
            Card {
                link: HomeLink::Review,
                piece: piece(Color::White, PieceType::Queen),
                title: "Review a game",
                detail: match self.games.first() {
                    Some(g) if self.review.is_none() => format!("Your last game: {} vs {}", g.white, g.black),
                    _ => "Find the mistakes and the best moves".into(),
                },
            },
            Card {
                link: HomeLink::Games,
                piece: piece(Color::Black, PieceType::Bishop),
                title: "Saved games",
                detail: match games {
                    0 => "Every game you play is kept here".into(),
                    1 => "1 game".into(),
                    n => format!("{n} games"),
                },
            },
        ];
        let banner = |link, colour, detail| Card {
            link,
            piece: piece(colour, PieceType::Knight),
            title: "Continue your game",
            detail,
        };
        let resume = if self.game_in_progress() {
            Some(banner(HomeLink::Continue, self.human, self.continue_detail()))
        } else {
            // Left unfinished when the app was closed.
            self.games.first().filter(|g| g.unfinished).map(|g| {
                let colour = if g.seen_from_black() { Color::Black } else { Color::White };
                banner(HomeLink::Resume, colour, format!("Move {} · {} vs {}", g.moves(), g.white, g.black))
            })
        };

        let mut clicked = None;
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let full = ui.available_width();
            let width = full.min(940.0);
            ui.add_space(28.0);
            ui.horizontal(|ui| {
                ui.add_space(((full - width) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.label(egui::RichText::new("What would you like to do?").size(30.0).strong().color(INK));
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(
                            "Everything runs on this computer. The tabs at the top take you anywhere later.",
                        )
                        .size(15.0)
                        .color(MUTED),
                    );
                    ui.add_space(20.0);
                    let gap = 14.0;
                    if let Some(card) = &resume
                        && self.card(ui, card, vec2(width, 84.0), true)
                    {
                        clicked = Some(card.link);
                    }
                    if resume.is_some() {
                        ui.add_space(gap);
                    }
                    let cols = if width >= 700.0 { 3 } else { 2 };
                    let w = (width - gap * (cols - 1) as f32) / cols as f32;
                    for row in cards.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for card in row {
                                if self.card(ui, card, vec2(w, 136.0), false) {
                                    clicked = Some(card.link);
                                }
                            }
                        });
                        ui.add_space(gap);
                    }
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(
                            "Board options, clocks and About chess-rs are in the Play tab's side panel.",
                        )
                        .size(13.5)
                        .color(MUTED),
                    );
                    ui.add_space(24.0);
                });
            });
        });
        if let Some(link) = clicked {
            self.open_link(link);
        }
    }

    /// Draw one card; true when clicked. `wide` is the Continue banner (copper edge).
    fn card(&self, ui: &mut Ui, card: &Card, size: egui::Vec2, wide: bool) -> bool {
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, card.title));
        let hot = resp.hovered() || resp.has_focus();
        let p = ui.painter();
        p.rect(
            rect,
            14.0,
            if hot { RAISED } else { SURFACE },
            Stroke::new(if wide || hot { 1.5 } else { 1.0 }, if wide || hot { ACCENT } else { LINE }),
            egui::StrokeKind::Inside,
        );
        let icon = if wide { 54.0 } else { 50.0 };
        let (icon_rect, text_left, title_y) = if wide {
            let r = Rect::from_center_size(pos2(rect.min.x + 18.0 + icon / 2.0, rect.center().y), vec2(icon, icon));
            (r, r.max.x + 16.0, rect.min.y + 20.0)
        } else {
            let r = Rect::from_min_size(rect.min + vec2(16.0, 14.0), vec2(icon, icon));
            (r, rect.min.x + 18.0, r.max.y + 10.0)
        };
        // The piece on a board square: dark pieces on a light square, light on dark.
        let (light, dark) = self.board.theme.colors();
        let square = if card.piece.color() == Color::Black { light } else { dark };
        ui.painter().rect_filled(icon_rect, 10.0, square);
        self.images.get(card.piece).clone().paint_at(ui, icon_rect.shrink(5.0));
        let p = ui.painter();
        p.text(pos2(text_left, title_y), Align2::LEFT_TOP, card.title, FontId::proportional(18.0), INK);
        let wrap = rect.max.x - text_left - if wide { 120.0 } else { 16.0 };
        let detail = p.layout(card.detail.clone(), FontId::proportional(14.0), MUTED, wrap);
        p.galley(pos2(text_left, title_y + 25.0), detail, MUTED);
        if wide {
            p.text(
                pos2(rect.max.x - 22.0, rect.center().y),
                Align2::RIGHT_CENTER,
                "Continue",
                FontId::proportional(16.0),
                ACCENT,
            );
        }
        resp.clicked()
    }
}
