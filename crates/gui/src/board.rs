//! The chess board widget: painting, click-to-move, drag-and-drop, and
//! right-click arrows and circles for marking up the board.

use chess_engine::types::{file_of, make_sq, rank_of};
use chess_engine::{Move, Piece, PieceType, Position, Square};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Modifiers, PointerButton, Pos2, Rect, Sense, Stroke, Ui, Vec2,
    pos2, vec2,
};

use crate::pieces::PieceImages;

/// The board's colours.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum BoardTheme {
    #[default]
    Wood,
    Green,
    Blue,
    Grey,
}

impl BoardTheme {
    pub const ALL: [BoardTheme; 4] = [BoardTheme::Wood, BoardTheme::Green, BoardTheme::Blue, BoardTheme::Grey];

    pub fn label(self) -> &'static str {
        match self {
            BoardTheme::Wood => "Wood",
            BoardTheme::Green => "Green",
            BoardTheme::Blue => "Blue",
            BoardTheme::Grey => "Grey",
        }
    }

    /// The name in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            BoardTheme::Wood => "wood",
            BoardTheme::Green => "green",
            BoardTheme::Blue => "blue",
            BoardTheme::Grey => "grey",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == key)
    }

    /// The light and dark squares.
    pub fn colors(self) -> (Color32, Color32) {
        let c = Color32::from_rgb;
        match self {
            BoardTheme::Wood => (c(238, 216, 182), c(178, 132, 98)),
            BoardTheme::Green => (c(236, 237, 212), c(116, 148, 88)),
            BoardTheme::Blue => (c(222, 229, 236), c(112, 142, 172)),
            BoardTheme::Grey => (c(222, 220, 216), c(140, 136, 131)),
        }
    }
}

const LAST_MOVE: Color32 = Color32::from_rgba_unmultiplied_const(255, 204, 64, 100);
const SELECTED: Color32 = Color32::from_rgba_unmultiplied_const(255, 170, 40, 150);
const HOVER: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 50);
const MARKER: Color32 = Color32::from_rgba_unmultiplied_const(15, 35, 15, 70);
const HINT: Color32 = Color32::from_rgba_unmultiplied_const(30, 110, 200, 200);
const PREMOVE: Color32 = Color32::from_rgba_unmultiplied_const(200, 60, 40, 120);
/// Rounding of the board's outer corners.
const BOARD_RADIUS: u8 = 7;
/// How long a piece takes to slide to its new square.
pub const ANIMATION_SECS: f64 = 0.18;

/// Pieces sliding from one square to another (a move; castling moves two).
#[derive(Clone, Debug)]
struct Slide {
    pieces: Vec<(Piece, Square, Square)>,
    start: f64,
}

/// Colour of a drawn arrow or circle, chosen by the keys held while drawing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MarkColor {
    /// No key.
    Green,
    /// Shift or Ctrl.
    Red,
    /// Alt.
    Blue,
    /// Shift+Alt or Ctrl+Alt.
    Yellow,
}

impl MarkColor {
    pub fn from_modifiers(m: Modifiers) -> Self {
        match (m.shift || m.ctrl || m.command, m.alt) {
            (false, false) => MarkColor::Green,
            (true, false) => MarkColor::Red,
            (false, true) => MarkColor::Blue,
            (true, true) => MarkColor::Yellow,
        }
    }

    fn color32(self) -> Color32 {
        match self {
            MarkColor::Green => Color32::from_rgba_unmultiplied_const(21, 120, 27, 190),
            MarkColor::Red => Color32::from_rgba_unmultiplied_const(190, 30, 30, 190),
            MarkColor::Blue => Color32::from_rgba_unmultiplied_const(0, 60, 150, 190),
            MarkColor::Yellow => Color32::from_rgba_unmultiplied_const(225, 160, 0, 200),
        }
    }
}

/// An arrow the user drew with the right mouse button, or a circle when
/// `from == to`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub from: Square,
    pub to: Square,
    pub color: MarkColor,
}

/// Interaction state that persists between frames.
#[derive(Debug)]
pub struct BoardState {
    pub selected: Option<Square>,
    pub dragging: Option<Square>,
    /// Last pointer position seen while dragging (robust drop target).
    pub drag_pos: Option<Pos2>,
    pub flipped: bool,
    /// Screen rect of the board in the last frame (used by tests and overlays).
    pub rect: Rect,
    pub theme: BoardTheme,
    /// Slide pieces to their new squares when a move is played.
    pub animate: bool,
    /// The position drawn last frame, to notice when a move was played.
    shown: Option<Position>,
    slide: Option<Slide>,
    /// The user just dropped this move: the piece is already in place.
    dropped: Option<(Square, Square)>,
    /// Arrows and circles drawn with the right mouse button. Cleared by a
    /// left click on the board or when a move is played.
    pub marks: Vec<Mark>,
    /// Right button held down on this square: an arrow is being drawn.
    drawing: Option<(Square, MarkColor)>,
}

impl Default for BoardState {
    fn default() -> Self {
        BoardState {
            selected: None,
            dragging: None,
            drag_pos: None,
            flipped: false,
            rect: Rect::NOTHING,
            theme: BoardTheme::Wood,
            animate: true,
            shown: None,
            slide: None,
            dropped: None,
            marks: Vec::new(),
            drawing: None,
        }
    }
}

impl BoardState {
    pub fn square_size(&self) -> f32 {
        self.rect.width() / 8.0
    }

    /// Screen rect of a square.
    pub fn square_rect(&self, sq: Square) -> Rect {
        let s = self.square_size();
        let (f, r) = (file_of(sq) as f32, rank_of(sq) as f32);
        let (col, row) = if self.flipped { (7.0 - f, r) } else { (f, 7.0 - r) };
        Rect::from_min_size(self.rect.min + vec2(col * s, row * s), Vec2::splat(s))
    }

    /// Rounding for a square: only the board's four outer corners are rounded.
    fn corner(&self, r: Rect) -> CornerRadius {
        let near = |a: f32, b: f32| (a - b).abs() < 0.5;
        let (top, bottom) = (near(r.min.y, self.rect.min.y), near(r.max.y, self.rect.max.y));
        let (left, right) = (near(r.min.x, self.rect.min.x), near(r.max.x, self.rect.max.x));
        let c = |on: bool| if on { BOARD_RADIUS } else { 0 };
        CornerRadius { nw: c(top && left), ne: c(top && right), sw: c(bottom && left), se: c(bottom && right) }
    }

    pub fn square_at(&self, p: Pos2) -> Option<Square> {
        if !self.rect.contains(p) {
            return None;
        }
        let s = self.square_size();
        let col = (((p.x - self.rect.min.x) / s) as u8).min(7);
        let row = (((p.y - self.rect.min.y) / s) as u8).min(7);
        Some(if self.flipped { make_sq(7 - col, row) } else { make_sq(col, 7 - row) })
    }

    /// A piece is mid-slide.
    pub fn is_animating(&self) -> bool {
        self.slide.is_some()
    }

    /// How many pieces are sliding right now.
    pub fn sliding_pieces(&self) -> usize {
        self.slide.as_ref().map_or(0, |s| s.pieces.len())
    }

    /// Start a slide if `pos` is the last-drawn position plus `last_move`.
    fn notice_move(&mut self, pos: &Position, last_move: Option<Move>, now: f64) {
        let prev = self.shown.replace(*pos);
        let dropped = self.dropped.take();
        if prev.is_none_or(|p| p.hash() == pos.hash()) {
            return;
        }
        self.slide = None;
        self.marks.clear();
        self.drawing = None;
        let (Some(prev), Some(m)) = (prev, last_move) else { return };
        let follows = chess_engine::legal_moves(&prev).contains(&m) && prev.make_move(m).hash() == pos.hash();
        if !self.animate || !follows || dropped == Some((m.from(), m.to())) {
            return;
        }
        let Some(piece) = pos.piece_on(m.to()) else { return };
        let mut pieces = vec![(piece, m.from(), m.to())];
        if m.is_castle() {
            let rank = rank_of(m.from());
            let (from, to) = if file_of(m.to()) > file_of(m.from()) { (7, 5) } else { (0, 3) };
            if let Some(rook) = pos.piece_on(make_sq(to, rank)) {
                pieces.push((rook, make_sq(from, rank), make_sq(to, rank)));
            }
        }
        self.slide = Some(Slide { pieces, start: now });
    }

    /// Add a mark, or remove it if the same one is already there. Drawing over
    /// a mark in another colour recolours it.
    pub fn toggle_mark(&mut self, mark: Mark) {
        match self.marks.iter().position(|m| m.from == mark.from && m.to == mark.to) {
            Some(i) if self.marks[i].color == mark.color => {
                self.marks.remove(i);
            }
            Some(i) => self.marks[i].color = mark.color,
            None => self.marks.push(mark),
        }
    }

    /// Right-button drawing and left-click clearing. Works whether or not the
    /// user may move: marking up the board is always allowed.
    fn mark_input(&mut self, ui: &Ui, resp: &egui::Response) {
        let (sec_down, sec_up, prim_down, mods, latest) = ui.input(|i| {
            (
                i.pointer.button_pressed(PointerButton::Secondary),
                i.pointer.button_released(PointerButton::Secondary),
                i.pointer.button_pressed(PointerButton::Primary),
                i.modifiers,
                i.pointer.latest_pos(),
            )
        });
        let over_board = resp.contains_pointer();
        if prim_down && over_board {
            self.marks.clear();
            self.drawing = None;
        }
        if sec_down
            && over_board
            && let Some(sq) = latest.and_then(|p| self.square_at(p))
        {
            self.drawing = Some((sq, MarkColor::from_modifiers(mods)));
        }
        // Releasing off the board cancels the drawing (take() runs either way).
        if sec_up
            && let Some((from, color)) = self.drawing.take()
            && let Some(to) = latest.and_then(|p| self.square_at(p))
        {
            self.toggle_mark(Mark { from, to, color });
        }
    }
}

pub struct BoardView<'a> {
    pub pos: &'a Position,
    pub last_move: Option<Move>,
    /// Moves the user may make right now (empty = board is read-only).
    pub legal: &'a [Move],
    pub hint: Option<Move>,
    pub show_legal: bool,
    pub images: &'a PieceImages,
    /// Extra arrows, e.g. the engine's best move in game review.
    pub arrows: &'a [(Move, Color32)],
    /// A rating badge (square, colour, symbol) on a square's corner.
    pub badge: Option<(Square, Color32, &'a str)>,
    /// A pre-move waiting for the opponent's move (from, to).
    pub premove: Option<(Square, Square)>,
}

/// Draw the board; returns a (from, to) pair when the user completes a move.
pub fn board_ui(ui: &mut Ui, state: &mut BoardState, view: &BoardView, size: f32) -> Option<(Square, Square)> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    state.rect = rect;
    let now = ui.input(|i| i.time);
    state.notice_move(view.pos, view.last_move, now);
    // Fraction of the slide done (None = nothing moving).
    let slide = state.slide.clone().and_then(|sl| {
        let t = ((now - sl.start) / ANIMATION_SECS) as f32;
        if t >= 1.0 { None } else { Some((sl, egui::emath::easing::cubic_out(t.max(0.0)))) }
    });
    if slide.is_none() {
        state.slide = None;
    }
    let s = state.square_size();
    let painter = ui.painter_at(rect.expand(2.0));
    let pos = view.pos;
    let interactive = !view.legal.is_empty();
    let has_moves = |sq: Square| view.legal.iter().any(|m| m.from() == sq);
    let is_target = |from: Square, to: Square| view.legal.iter().any(|m| m.from() == from && m.to() == to);
    let pointer = resp.interact_pointer_pos().or(ui.ctx().pointer_latest_pos());
    if state.dragging.is_some()
        && let Some(p) = pointer
    {
        state.drag_pos = Some(p);
    }

    if !interactive {
        state.selected = None;
        state.dragging = None;
    }
    state.mark_input(ui, &resp);

    // ---- interaction ----
    let mut result = None;
    if interactive {
        // Use where the button went down, not where the pointer is now: a fast
        // flick can leave the origin square before egui decides it's a drag.
        let press_origin = ui.input(|i| i.pointer.press_origin());
        if resp.drag_started_by(PointerButton::Primary)
            && let Some(sq) = press_origin.or(resp.interact_pointer_pos()).and_then(|p| state.square_at(p))
            && has_moves(sq)
        {
            state.dragging = Some(sq);
            state.drag_pos = resp.interact_pointer_pos();
            state.selected = Some(sq);
        }
        if resp.drag_stopped_by(PointerButton::Primary)
            && let Some(from) = state.dragging.take()
        {
            let drop_at = pointer.or(state.drag_pos.take());
            if let Some(to) = drop_at.and_then(|p| state.square_at(p))
                && to != from
            {
                if is_target(from, to) {
                    result = Some((from, to));
                    state.dropped = Some((from, to));
                    state.selected = None;
                } else if has_moves(to) {
                    state.selected = Some(to);
                }
            }
        }
        if resp.clicked()
            && let Some(sq) = resp.interact_pointer_pos().and_then(|p| state.square_at(p))
        {
            match state.selected {
                Some(sel) if is_target(sel, sq) => {
                    result = Some((sel, sq));
                    state.selected = None;
                }
                Some(sel) if sel == sq => state.selected = None,
                _ => state.selected = has_moves(sq).then_some(sq),
            }
        }
        if let Some(p) = resp.hover_pos()
            && let Some(sq) = state.square_at(p)
            && (has_moves(sq) || state.dragging.is_some())
        {
            ui.ctx().set_cursor_icon(if state.dragging.is_some() { CursorIcon::Grabbing } else { CursorIcon::Grab });
        }
    }

    // ---- shadow, squares and highlights ----
    let shadow = egui::epaint::Shadow { offset: [0, 8], blur: 26, spread: 0, color: Color32::from_black_alpha(140) };
    ui.painter().add(shadow.as_shape(rect, BOARD_RADIUS));
    let fill = |sq: Square, color: Color32| {
        let r = state.square_rect(sq);
        painter.rect_filled(r, state.corner(r), color);
    };
    let (light_square, dark_square) = state.theme.colors();
    for sq in 0..64u8 {
        let light = (file_of(sq) + rank_of(sq)) % 2 == 1;
        fill(sq, if light { light_square } else { dark_square });
    }
    if let Some(m) = view.last_move {
        fill(m.from(), LAST_MOVE);
        fill(m.to(), LAST_MOVE);
    }
    if let Some((from, to)) = view.premove {
        fill(from, PREMOVE);
        fill(to, PREMOVE);
    }
    if let Some(sel) = state.selected {
        fill(sel, SELECTED);
    }
    if state.dragging.is_some()
        && let Some(sq) = pointer.and_then(|p| state.square_at(p))
    {
        fill(sq, HOVER);
    }
    if pos.in_check() {
        let k = state.square_rect(pos.king_sq(pos.side_to_move()));
        for (i, alpha) in [(0.50, 60u8), (0.40, 90), (0.30, 140)] {
            let c = Color32::from_rgba_unmultiplied(200, 30, 20, alpha);
            painter.circle_filled(k.center(), s * i, c);
        }
    }

    // ---- coordinates ----
    let font = FontId::proportional((s * 0.17).max(9.0));
    for i in 0..8u8 {
        let file_sq = if state.flipped { make_sq(7 - i, 7) } else { make_sq(i, 0) };
        let r = state.square_rect(file_sq);
        let light = (file_of(file_sq) + rank_of(file_sq)) % 2 == 1;
        let c = if light { dark_square } else { light_square };
        painter.text(
            r.max - vec2(s * 0.06, s * 0.03),
            Align2::RIGHT_BOTTOM,
            (b'a' + file_of(file_sq)) as char,
            font.clone(),
            c,
        );
        let rank_sq = if state.flipped { make_sq(7, i) } else { make_sq(0, i) };
        let r = state.square_rect(rank_sq);
        let light = (file_of(rank_sq) + rank_of(rank_sq)) % 2 == 1;
        let c = if light { dark_square } else { light_square };
        painter.text(
            r.min + vec2(s * 0.06, s * 0.03),
            Align2::LEFT_TOP,
            (b'1' + rank_of(rank_sq)) as char,
            font.clone(),
            c,
        );
    }

    // ---- legal-move markers ----
    if view.show_legal
        && let Some(sel) = state.selected
    {
        for m in view.legal.iter().filter(|m| m.from() == sel) {
            let r = state.square_rect(m.to());
            if m.is_capture() {
                painter.circle_stroke(r.center(), s * 0.44, Stroke::new(s * 0.08, MARKER));
            } else {
                painter.circle_filled(r.center(), s * 0.15, MARKER);
            }
        }
    }

    // ---- pieces ----
    let sliding_to = |sq: Square| slide.as_ref().is_some_and(|(sl, _)| sl.pieces.iter().any(|&(_, _, to)| to == sq));
    for sq in 0..64u8 {
        let Some(p) = pos.piece_on(sq) else { continue };
        if Some(sq) == state.dragging || sliding_to(sq) {
            continue;
        }
        view.images.get(p).paint_at(ui, state.square_rect(sq));
    }
    if let Some((sl, t)) = &slide {
        for &(piece, from, to) in &sl.pieces {
            let (a, b) = (state.square_rect(from), state.square_rect(to));
            view.images.get(piece).paint_at(ui, a.translate((b.min - a.min) * *t));
        }
        ui.ctx().request_repaint();
    }

    // ---- hint and review arrows ----
    if let Some(h) = view.hint {
        arrow(&painter, state.square_rect(h.from()).center(), state.square_rect(h.to()).center(), s, s * 0.14, HINT);
    }
    for &(m, c) in view.arrows {
        arrow(&painter, state.square_rect(m.from()).center(), state.square_rect(m.to()).center(), s, s * 0.14, c);
    }

    // ---- the user's arrows and circles, and the one being drawn ----
    let drawing = state.drawing.and_then(|(from, color)| {
        let to = ui.input(|i| i.pointer.latest_pos()).and_then(|p| state.square_at(p))?;
        Some(Mark { from, to, color })
    });
    for m in state.marks.iter().chain(drawing.iter()) {
        let c = m.color.color32();
        if m.from == m.to {
            let r = state.square_rect(m.from);
            painter.circle_stroke(r.center(), s * 0.46, Stroke::new(s * 0.07, c));
        } else {
            arrow(&painter, state.square_rect(m.from).center(), state.square_rect(m.to).center(), s, s * 0.15, c);
        }
    }
    if drawing.is_some() {
        ui.ctx().request_repaint();
    }

    // ---- rating badge (top-right corner of the square) ----
    if let Some((sq, color, symbol)) = view.badge {
        let r = state.square_rect(sq);
        let center = r.right_top() + vec2(-s * 0.12, s * 0.12);
        painter.circle_filled(center, s * 0.17, color);
        painter.circle_stroke(center, s * 0.17, Stroke::new(1.5, Color32::WHITE));
        painter.text(center, Align2::CENTER_CENTER, symbol, FontId::proportional(s * 0.2), Color32::WHITE);
    }

    // ---- dragged piece follows the pointer ----
    if let Some(from) = state.dragging
        && let (Some(p), Some(ptr)) = (pos.piece_on(from), pointer)
    {
        let r = Rect::from_center_size(ptr, Vec2::splat(s * 1.12));
        view.images.get(p).paint_at(ui, r);
        ui.ctx().request_repaint();
    }

    result
}

/// A small picture of a position, to look at only.
pub fn mini_board(ui: &Ui, rect: Rect, pos: &Position, images: &PieceImages, theme: BoardTheme, flipped: bool) {
    let (light, dark) = theme.colors();
    let s = rect.width() / 8.0;
    for sq in 0..64u8 {
        let (f, r) = (file_of(sq), rank_of(sq));
        let (col, row) = if flipped { (7 - f, r) } else { (f, 7 - r) };
        let at = Rect::from_min_size(rect.min + vec2(col as f32 * s, row as f32 * s), Vec2::splat(s));
        ui.painter().rect_filled(at, 0.0, if (f + r) % 2 == 1 { light } else { dark });
        if let Some(p) = pos.piece_on(sq) {
            images.get(p).paint_at(ui, at);
        }
    }
}

fn arrow(painter: &egui::Painter, a: Pos2, b: Pos2, s: f32, width: f32, color: Color32) {
    let dir = (b - a).normalized();
    let tip = b - dir * s * 0.18;
    let head = width / 0.14;
    // The shaft stops where the head starts, so see-through colours don't overlap.
    painter.line_segment([a + dir * s * 0.2, tip - dir * head * 0.29], Stroke::new(width, color));
    let perp = vec2(-dir.y, dir.x);
    painter.add(egui::Shape::convex_polygon(
        vec![
            tip + dir * head * 0.12,
            tip - dir * head * 0.3 + perp * head * 0.24,
            tip - dir * head * 0.3 - perp * head * 0.24,
        ],
        color,
        Stroke::NONE,
    ));
}

/// Width of [`eval_bar`].
pub const EVAL_BAR_WIDTH: f32 = 26.0;

/// Vertical evaluation bar; `white_frac` in [0,1] is White's share.
pub fn eval_bar(ui: &mut Ui, height: f32, white_frac: f32, label: &str, flipped: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(EVAL_BAR_WIDTH, height), Sense::hover());
    let p = ui.painter_at(rect);
    let r = CornerRadius::same(6);
    p.rect_filled(rect, r, Color32::from_rgb(0x3a, 0x37, 0x33));
    let h = rect.height() * white_frac.clamp(0.0, 1.0);
    let (white_rect, wr) = if flipped {
        (Rect::from_min_size(rect.min, vec2(rect.width(), h)), CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 })
    } else {
        (Rect::from_min_max(pos2(rect.min.x, rect.max.y - h), rect.max), CornerRadius { nw: 0, ne: 0, sw: 6, se: 6 })
    };
    p.rect_filled(white_rect, wr, Color32::from_rgb(0xef, 0xe9, 0xdf));
    // A tick at the middle shows "equal".
    p.line_segment(
        [pos2(rect.min.x, rect.center().y), pos2(rect.min.x + 5.0, rect.center().y)],
        Stroke::new(1.0, Color32::from_rgb(0xc8, 0x80, 0x3f)),
    );
    // Label sits at the far edge of whichever side is ahead, in contrast colour.
    let white_ahead = white_frac >= 0.5;
    let at_bottom = white_ahead != flipped;
    let color = if white_ahead { Color32::from_rgb(0x26, 0x24, 0x21) } else { Color32::from_rgb(0xec, 0xe6, 0xdc) };
    let (anchor, at) = if at_bottom {
        (Align2::CENTER_BOTTOM, rect.center_bottom() - vec2(0.0, 5.0))
    } else {
        (Align2::CENTER_TOP, rect.center_top() + vec2(0.0, 5.0))
    };
    let label = label.trim_start_matches('+');
    p.text(at, anchor, label, FontId::proportional(10.5), color);
}

/// Squares `color`'s pieces could move to on some later turn, for pre-moves:
/// each piece's moves on an empty board (pawns also capture diagonally, kings
/// also castle from their home square). Whether the move is really legal is
/// checked when it's played. Squares with a piece on them count as captures.
pub fn premove_targets(pos: &Position, color: chess_engine::Color) -> Vec<Move> {
    use chess_engine::types::flag;
    let mut out = Vec::new();
    let mut add = |from: Square, f: i8, r: i8| {
        if (0..8).contains(&f) && (0..8).contains(&r) {
            let to = make_sq(f as u8, r as u8);
            let capture = pos.piece_on(to).is_some();
            out.push(Move::new(from, to, if capture { flag::CAPTURE } else { flag::QUIET }));
        }
    };
    let white = color == chess_engine::Color::White;
    for from in 0..64u8 {
        let Some(p) = pos.piece_on(from).filter(|p| p.color() == color) else { continue };
        let (f, r) = (file_of(from) as i8, rank_of(from) as i8);
        let rays: &[(i8, i8)] = match p.kind() {
            PieceType::Pawn => {
                let dir = if white { 1 } else { -1 };
                add(from, f, r + dir);
                if r == if white { 1 } else { 6 } {
                    add(from, f, r + 2 * dir);
                }
                add(from, f - 1, r + dir);
                add(from, f + 1, r + dir);
                continue;
            }
            PieceType::Knight => {
                for (df, dr) in [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)] {
                    add(from, f + df, r + dr);
                }
                continue;
            }
            PieceType::King => {
                for (df, dr) in [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)] {
                    add(from, f + df, r + dr);
                }
                if f == 4 && r == if white { 0 } else { 7 } {
                    add(from, 6, r);
                    add(from, 2, r);
                }
                continue;
            }
            PieceType::Bishop => &[(1, 1), (1, -1), (-1, 1), (-1, -1)],
            PieceType::Rook => &[(1, 0), (-1, 0), (0, 1), (0, -1)],
            PieceType::Queen => &[(1, 1), (1, -1), (-1, 1), (-1, -1), (1, 0), (-1, 0), (0, 1), (0, -1)],
        };
        for &(df, dr) in rays {
            for k in 1..8 {
                add(from, f + df * k, r + dr * k);
            }
        }
    }
    out.sort_by_key(|m| m.0);
    out.dedup_by_key(|m| (m.from(), m.to()));
    out
}

/// Promotion pieces in the order offered to the user.
pub const PROMOTION_CHOICES: [PieceType; 4] = [PieceType::Queen, PieceType::Rook, PieceType::Bishop, PieceType::Knight];

/// Does any legal move from `from` to `to` promote?
pub fn is_promotion(legal: &[Move], from: Square, to: Square) -> bool {
    legal.iter().any(|m| m.from() == from && m.to() == to && m.is_promotion())
}

pub fn find_move(legal: &[Move], from: Square, to: Square, promo: Option<PieceType>) -> Option<Move> {
    legal.iter().copied().find(|m| m.from() == from && m.to() == to && m.promotion() == promo)
}
