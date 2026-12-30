//! The grid of the "Captures" tab, for both of its places (#261, #266), and
//! of the store (#292).

use egui::{Align2, Sense, vec2};

use crate::{
    price_tag::{self, Badge, PriceTag},
    row_list::rows_to_draw,
    text, theme,
};

const TILE_GAP: f32 = 20.0;
/// The height of the two lines beneath a tile's picture.
const TILE_TEXT: f32 = 56.0;
/// The space left at the right for the scroll bar.
const SCROLL_BAR: f32 = 14.0;

/// The shape of the tiles' pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    /// As a screen, for captures.
    Wide,
    /// As the art of a game.
    Square,
}

impl Shape {
    /// The least width of a tile, in points: a row's tiles grow to fill it.
    fn least_width(self) -> f32 {
        match self {
            Self::Wide => 230.0,
            Self::Square => 190.0,
        }
    }

    /// The height of a picture `width` wide.
    fn height(self, width: f32) -> f32 {
        match self {
            Self::Wide => (width * 9.0 / 16.0).floor(),
            Self::Square => width,
        }
    }
}

/// The picture of a tile.
pub(crate) enum Look {
    Picture(egui::TextureHandle),
    /// It is still to come.
    Wanted,
    /// There is none.
    Missing,
}

/// One tile.
pub(crate) struct Tile {
    pub(crate) id: egui::Id,
    pub(crate) title: String,
    /// The quiet line beneath the title.
    pub(crate) about: String,
    /// What a game of the store costs: drawn in place of `about`, which then
    /// is only read out.
    pub(crate) price: Option<PriceTag>,
    /// A badge at the top left of the picture.
    pub(crate) badge: Option<&'static str>,
    pub(crate) look: Look,
    /// Whether it is a video, which has a sign.
    pub(crate) video: bool,
}

/// Which tile the keyboard or the controller is on.
#[derive(Default)]
pub(crate) struct Focus {
    /// The tile that the grid last scrolled to, as it took the focus.
    scrolled_to: Option<usize>,
    /// The tile chosen last.
    chosen: Option<usize>,
    /// The tile to give the focus back to.
    back_to: Option<usize>,
}

impl Focus {
    /// The panel of the tile chosen has closed, so its tile has the focus
    /// again.
    pub(crate) fn panel_closed(&mut self) {
        self.back_to = self.chosen.take();
    }

    /// The first tile is to have the focus.
    pub(crate) fn on_first(&mut self) {
        self.back_to = Some(0);
    }
}

/// Draws the grid `name` of `count` tiles of `shape`; `tile` gives the one
/// of an index, for those near the screen. Gives the index of the one chosen.
pub(crate) fn show(
    ui: &mut egui::Ui,
    name: &str,
    shape: Shape,
    count: usize,
    focus: &mut Focus,
    mut tile: impl FnMut(usize) -> Tile,
) -> Option<usize> {
    let mut chosen = None;
    egui::ScrollArea::vertical()
        .id_salt(name)
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            let width = ui.available_width() - SCROLL_BAR;
            let columns = ((width + TILE_GAP) / (shape.least_width() + TILE_GAP))
                .floor()
                .max(1.0);
            let size = ((width + TILE_GAP) / columns - TILE_GAP).floor().max(1.0);
            let columns = columns as usize;
            let picture = vec2(size, shape.height(size));
            let step = picture.y + TILE_TEXT + TILE_GAP;
            let rows = count.div_ceil(columns);
            ui.set_height((step * rows as f32 - TILE_GAP).max(0.0));
            let area = ui.max_rect();
            for row in rows_to_draw(viewport.y_range(), step, rows) {
                let from = row * columns;
                for (column, index) in (from..count.min(from + columns)).enumerate() {
                    let at = vec2((size + TILE_GAP) * column as f32, step * row as f32);
                    let rect = egui::Rect::from_min_size(area.min + at, picture);
                    if draw(ui, rect, index, focus, &tile(index)) {
                        focus.chosen = Some(index);
                        chosen = Some(index);
                    }
                }
            }
        });
    chosen
}

/// Draws `tile` with its picture in `rect`. True when it is chosen.
fn draw(ui: &mut egui::Ui, rect: egui::Rect, index: usize, focus: &mut Focus, tile: &Tile) -> bool {
    let control = ui.interact(rect, tile.id, Sense::click());
    control.widget_info(|| {
        let mut label = format!("{}, {}", tile.title, tile.about);
        if let Some(badge) = tile.badge {
            label = format!("{label}, {badge}");
        }
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label)
    });
    if focus.back_to == Some(index) {
        focus.back_to = None;
        control.request_focus();
    }
    if control.has_focus() && focus.scrolled_to != Some(index) {
        focus.scrolled_to = Some(index);
        let whole = rect.with_max_y(rect.bottom() + TILE_TEXT);
        ui.scroll_to_rect(whole.expand(TILE_GAP), None);
    }
    paint(ui, rect, tile);
    if let Some(text) = tile.badge {
        price_tag::badge(ui, rect, Align2::LEFT_TOP, text, Badge::Dark);
    }
    let sale = tile.price.as_ref().and_then(|price| price.sale.as_ref());
    if let Some(less) = sale.and_then(price_tag::less) {
        price_tag::badge(ui, rect, Align2::RIGHT_TOP, &less, Badge::Light);
    }
    if control.hovered() {
        ui.painter().rect_stroke(
            rect,
            theme::TILE_CORNER,
            egui::Stroke::new(2.0, theme::QUIET),
            egui::StrokeKind::Inside,
        );
    }
    let beneath = egui::Rect::from_min_size(
        rect.left_bottom() + vec2(0.0, 6.0),
        vec2(rect.width(), TILE_TEXT - 6.0),
    );
    theme::inside(ui, beneath, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.add(egui::Label::new(theme::semibold(&tile.title, theme::SMALL)).truncate());
        match &tile.price {
            Some(price) => {
                // A line of text is not as high as a button.
                ui.spacing_mut().interact_size.y = 0.0;
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.horizontal(|ui| price_tag::show(ui, price, theme::SMALL));
            }
            None => {
                ui.add(egui::Label::new(theme::quiet(&tile.about)).truncate());
            }
        }
    });
    control.clicked()
}

/// Paints the picture in `rect`, whole, and a video's sign.
fn paint(ui: &egui::Ui, rect: egui::Rect, tile: &Tile) {
    let painter = ui.painter();
    painter.rect_filled(rect, theme::TILE_CORNER, theme::RAISED);
    match &tile.look {
        Look::Picture(texture) => {
            let size = texture.resolution_vec2();
            let fit = (rect.width() / size.x).min(rect.height() / size.y);
            let place = Align2::CENTER_CENTER.align_size_within_rect(size * fit, rect);
            egui::Image::new(texture)
                .corner_radius(theme::TILE_CORNER)
                .paint_at(ui, place);
        }
        Look::Missing if !tile.video => {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                text::captures_no_picture(),
                egui::FontId::proportional(theme::SMALL),
                theme::QUIET,
            );
        }
        Look::Missing | Look::Wanted => {}
    }
    if tile.video {
        let (at, side) = (rect.center(), rect.height() * 0.16);
        let mut colour = theme::QUIET;
        if matches!(tile.look, Look::Picture(_)) {
            // Seen on any picture.
            painter.circle_filled(at, side * 2.0, egui::Color32::from_black_alpha(150));
            colour = theme::TEXT;
        }
        let corners = [vec2(-0.8, -1.0), vec2(-0.8, 1.0), vec2(1.0, 0.0)];
        painter.add(egui::Shape::convex_polygon(
            corners.map(|corner| at + corner * side).into(),
            colour,
            egui::Stroke::NONE,
        ));
    }
}
