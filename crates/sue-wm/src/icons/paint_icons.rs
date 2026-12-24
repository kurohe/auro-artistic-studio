//! Finding, sizing and painting icons.

use super::*;

/// The width of the pen, in points, for an icon `points` wide: 1.5 from
/// 20 to 24 points, 1.25 at 16 so that small icons do not clog, in
/// proportion above 24 (2 at 32, 3 at 48), and never under 1.
#[must_use]
pub fn weight(points: f32) -> f32 {
    let small = 1.25;
    if points <= 16.0 {
        (small * points / 16.0).max(1.0)
    } else if points < 20.0 {
        small + (WEIGHT - small) * (points - 16.0) / 4.0
    } else if points <= 24.0 {
        WEIGHT
    } else {
        WEIGHT * points / 24.0
    }
}

/// Draws `icon` in `tint`, as large as the shorter side of `rect` and in
/// its middle.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, tint: Color32) {
    paint_styled(painter, rect, icon, IconStyle::Line, tint);
}

/// Draws `icon` in `style` and `tint`, as large as the shorter side of
/// `rect` and in its middle. The picture is a tile made for exactly the
/// pixels it covers, with its corners on whole pixels.
pub fn paint_styled(painter: &Painter, rect: Rect, icon: Icon, style: IconStyle, tint: Color32) {
    paint_with(painter, rect, icon, style, tint, None);
}

/// Draws as [`paint_styled`] does, from `set` when it is given and from
/// the set the context shows ([`pack::show`]) otherwise.
pub(super) fn paint_with(
    painter: &Painter,
    rect: Rect,
    icon: Icon,
    style: IconStyle,
    tint: Color32,
    set: Option<&pack::IconSet>,
) {
    let side = rect.width().min(rect.height());
    if !(side > 0.0 && side.is_finite()) || tint == Color32::TRANSPARENT {
        return;
    }
    let scale = painter.pixels_per_point();
    let pixels = (side * scale).round().max(1.0);
    let made = pixels.min(LARGEST);
    let stroke = weight(side) * scale * made / pixels;
    let texture = cache::texture(painter.ctx(), set, icon, style, made as usize, stroke);
    let middle = rect.center();
    let corner = |at: f32| ((at * scale) - pixels / 2.0).round() / scale;
    let place = Rect::from_min_size(
        pos2(corner(middle.x), corner(middle.y)),
        vec2(pixels / scale, pixels / scale),
    );
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.image(texture, place, whole, tint);
}

/// The twelve icons the set was first judged on: one for each keyline
/// shape as a plain line, as a line with a solid accent, and with a
/// solid twin. They are icons like any other; the contact sheet shows
/// them large ([`sheet::Sheet::Cards`]).
pub const REFERENCE: [Icon; 12] = [
    Icon::Settings,
    Icon::Search,
    Icon::Folder,
    Icon::Delete,
    Icon::Info,
    Icon::ToolBrush,
    Icon::Picture,
    Icon::Document,
    Icon::Star,
    Icon::Heart,
    Icon::Eye,
    Icon::Lock,
];

impl Icon {
    /// The icon called `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|icon| icon.name() == name)
    }

    /// Whether it has a solid twin.
    #[must_use]
    pub const fn has_solid(self) -> bool {
        !self.art().solid.is_empty()
    }

    /// The icon as a tile `pixels` wide, drawn with a pen `stroke`
    /// pixels wide.
    ///
    /// # Panics
    /// When the icon's path data cannot be read, which the tests of this
    /// module rule out for every icon in the table.
    #[must_use]
    pub fn tile(self, style: IconStyle, pixels: usize, stroke: f32) -> raster::Tile {
        match raster::render(self.art().parts(style), pixels, stroke) {
            Ok(tile) => tile,
            Err(error) => panic!(
                "the icon {} has path data that cannot be read: {error:?}",
                self.name()
            ),
        }
    }
}
