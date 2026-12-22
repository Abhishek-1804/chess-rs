//! The app's look: a warm dark theme that matches the board's wood colours,
//! plus a few small building blocks (cards, primary buttons, segmented controls)
//! shared by every screen.

use egui::{Color32, CornerRadius, Frame, Margin, Response, RichText, Shadow, Stroke, Ui, Visuals, vec2};

/// Window background.
pub const BG: Color32 = Color32::from_rgb(0x1c, 0x1b, 0x19);
/// Cards and panels.
pub const SURFACE: Color32 = Color32::from_rgb(0x26, 0x25, 0x22);
/// Buttons, inputs and alternate rows, one step up from a card.
pub const RAISED: Color32 = Color32::from_rgb(0x31, 0x2f, 0x2b);
/// Deepest fill: slider tracks, segmented-control wells, text fields.
pub const WELL: Color32 = Color32::from_rgb(0x16, 0x15, 0x13);
/// Hairlines around cards.
pub const LINE: Color32 = Color32::from_rgb(0x3b, 0x38, 0x33);
pub const INK: Color32 = Color32::from_rgb(0xec, 0xe6, 0xdc);
pub const MUTED: Color32 = Color32::from_rgb(0xa3, 0x9b, 0x8f);
/// Copper, from the board's dark squares: primary buttons, the selected tab.
pub const ACCENT: Color32 = Color32::from_rgb(0xc8, 0x80, 0x3f);
/// Text on an accent fill.
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x1d, 0x14, 0x0b);
/// A quieter accent for the current move in lists.
pub const ACCENT_DIM: Color32 = Color32::from_rgb(0x5e, 0x40, 0x24);
pub const WIN: Color32 = Color32::from_rgb(0x8c, 0xbf, 0x63);
pub const LOSS: Color32 = Color32::from_rgb(0xe0, 0x6a, 0x55);

/// Install the theme and text sizes on every style (dark and light).
pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily, FontId, TextStyle};
        style.text_styles = [
            (TextStyle::Heading, FontId::new(24.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(15.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(15.5, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(14.5, FontFamily::Monospace)),
            (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
        ]
        .into();
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.slider_width = 140.0;

        let mut v = Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = SURFACE;
        v.extreme_bg_color = WELL;
        v.faint_bg_color = RAISED;
        v.code_bg_color = RAISED;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.window_corner_radius = CornerRadius::same(14);
        v.menu_corner_radius = CornerRadius::same(10);
        v.window_shadow = Shadow { offset: [0, 10], blur: 28, spread: 0, color: Color32::from_black_alpha(150) };
        v.popup_shadow = Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha(130) };
        v.selection.bg_fill = Color32::from_rgb(0x8a, 0x58, 0x2b);
        v.selection.stroke = Stroke::new(1.0, INK);
        v.hyperlink_color = ACCENT;
        v.slider_trailing_fill = true;
        v.striped = false;
        v.collapsing_header_frame = false;
        v.indent_has_left_vline = false;

        let radius = CornerRadius::same(8);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = SURFACE;
        w.noninteractive.weak_bg_fill = SURFACE;
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        w.noninteractive.fg_stroke = Stroke::new(1.0, INK);
        w.noninteractive.corner_radius = radius;
        w.inactive.bg_fill = RAISED;
        w.inactive.weak_bg_fill = RAISED;
        w.inactive.bg_stroke = Stroke::NONE;
        w.inactive.fg_stroke = Stroke::new(1.0, INK);
        w.inactive.corner_radius = radius;
        w.hovered.bg_fill = Color32::from_rgb(0x3e, 0x3a, 0x34);
        w.hovered.weak_bg_fill = Color32::from_rgb(0x3e, 0x3a, 0x34);
        w.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x5a, 0x54, 0x4b));
        w.hovered.fg_stroke = Stroke::new(1.5, INK);
        w.hovered.corner_radius = radius;
        w.hovered.expansion = 0.0;
        w.active.bg_fill = Color32::from_rgb(0x48, 0x43, 0x3c);
        w.active.weak_bg_fill = Color32::from_rgb(0x48, 0x43, 0x3c);
        w.active.bg_stroke = Stroke::new(1.0, ACCENT);
        w.active.fg_stroke = Stroke::new(1.5, INK);
        w.active.corner_radius = radius;
        w.active.expansion = 0.0;
        w.open = w.active;
        style.visuals = v;
    });
}

/// A rounded card: the panel sections sit in these.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(12)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A small section title inside a card.
pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(13.5).strong().color(MUTED));
}

/// The one main action of a card: copper, full width.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    let button =
        egui::Button::new(RichText::new(text).size(16.0).strong().color(ON_ACCENT)).fill(ACCENT).corner_radius(10);
    ui.add_sized([ui.available_width(), 40.0], button) // add_sized centres the text
}

/// A row (or rows) of mutually exclusive options in a dark well; the chosen one is copper.
/// Returns true when the choice changed.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)], per_row: usize) -> bool {
    let before = *value;
    Frame::new().fill(WELL).corner_radius(10).inner_margin(Margin::same(3)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        // The buttons share the width evenly; little side padding, so narrow
        // ones (five to a row) still fit their labels.
        ui.spacing_mut().button_padding.x = 2.0;
        let per_row = per_row.max(1);
        let w = (ui.available_width() - 3.0 * (per_row as f32 - 1.0)) / per_row as f32;
        for row in options.chunks(per_row) {
            ui.horizontal(|ui| {
                for &(opt, label) in row {
                    let on = *value == opt;
                    let text = RichText::new(label).color(if on { ON_ACCENT } else { MUTED });
                    let text = if on { text.strong() } else { text };
                    let b = egui::Button::new(text)
                        .fill(if on { ACCENT } else { Color32::TRANSPARENT })
                        .corner_radius(8)
                        .min_size(vec2(w, 32.0));
                    if ui.add(b).clicked() {
                        *value = opt;
                    }
                }
            });
        }
    });
    *value != before
}
