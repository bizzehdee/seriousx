//! How a price of the store looks (#292): what the game costs now, the usual
//! price struck through during a sale, and small badges.

use std::sync::Arc;

use egui::{Align2, Color32, Galley, Rect, Sense, Vec2, vec2};

use crate::{game_catalog::Sale, theme};

/// The height of a badge, the room beside its text, and its distance from
/// the corner of the art, in points.
const BADGE: f32 = 28.0;
const BESIDE: f32 = 10.0;
const INSET: f32 = 8.0;

/// A price as the store writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PriceTag {
    pub(crate) now: String,
    pub(crate) sale: Option<Sale>,
}

/// Draws `contents` in one line, as high as a badge.
pub(crate) fn line(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = BADGE;
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.horizontal(contents);
    });
}

/// Draws `tag` in a line, with what it costs now at `size`.
pub(crate) fn show(ui: &mut egui::Ui, tag: &PriceTag, size: f32) {
    ui.add(egui::Label::new(theme::semibold(&tag.now, size)).truncate());
    if let Some(sale) = &tag.sale {
        let before = theme::quiet(&sale.before).strikethrough();
        ui.add(egui::Label::new(before).truncate());
    }
}

/// How much less a game costs in `sale`; none for less than half a percent.
pub(crate) fn less(sale: &Sale) -> Option<String> {
    (sale.off > 0).then(|| format!("-{}%", sale.off))
}

/// How a badge looks.
#[derive(Clone, Copy)]
pub(crate) enum Badge {
    /// What a tile says of its game, as the cloud's.
    Dark,
    /// The same on a panel, whose ground is dark itself.
    Raised,
    /// A lower price, which is to be seen first.
    Light,
}

impl Badge {
    /// Its ground and its text.
    fn colours(self) -> (Color32, Color32) {
        match self {
            Self::Dark => (theme::GROUND, theme::TEXT),
            Self::Raised => (theme::RAISED, theme::TEXT),
            Self::Light => (theme::TEXT, theme::GROUND),
        }
    }
}

/// Paints `text` as a badge on the art at `art`, in the corner `corner`.
pub(crate) fn badge(ui: &egui::Ui, art: Rect, corner: Align2, text: &str, look: Badge) {
    let (text, size) = lay_out(ui, text, look);
    let place = corner.align_size_within_rect(size, art.shrink(INSET));
    paint(ui, place, text, look);
}

/// Draws `text` as a badge in a line of a panel.
pub(crate) fn badge_in_line(ui: &mut egui::Ui, text: &str, look: Badge) {
    let (galley, size) = lay_out(ui, text, look);
    let (place, badge) = ui.allocate_exact_size(size, Sense::hover());
    badge.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    paint(ui, place, galley, look);
}

/// The text of a badge, and the badge's size.
fn lay_out(ui: &egui::Ui, text: &str, look: Badge) -> (Arc<Galley>, Vec2) {
    let font = theme::semibold_font(theme::SMALL);
    let text = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, look.colours().1);
    let size = vec2(text.size().x + 2.0 * BESIDE, BADGE);
    (text, size)
}

fn paint(ui: &egui::Ui, place: Rect, text: Arc<Galley>, look: Badge) {
    let (ground, colour) = look.colours();
    let painter = ui.painter();
    painter.rect_filled(place, theme::BUTTON_CORNER, ground);
    let at = Align2::CENTER_CENTER.align_size_within_rect(text.size(), place);
    painter.galley(at.min, text, colour);
}
