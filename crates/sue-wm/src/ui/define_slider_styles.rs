//! How every slider in Sue looks, as data. Change a value here and every
//! slider that uses the preset changes with it.
//!
//! - [`TRACK`]: the level slider and the range.
//! - [`TALL`]: the upright slider with a round knob.
//! - [`WEDGE`]: the triangle.
//! - [`BLUR_EDGE`]: the three markers of a brush's Blur edge.
//! - [`BUILT_IN`]: egui's own slider.
//! - [`ROW`] and [`FADE`]: what several of them share.
//!
//! [`TRACK`] also says that a level slider stands upright by default.
//!
//! Only looks and layout live here. Ranges, steps and units belong to the caller.

use egui::{Color32, Vec2, vec2};

use super::input::{disabled_ink, mix};
use super::{Density, Radius, Space};
use crate::Theme;

// ----- The words the presets are written in -------------------------------------

/// A color, named so that it follows the theme.
#[derive(Clone, Copy, Debug)]
pub enum Shade {
    /// The text color.
    Text,
    /// Quiet text.
    TextMuted,
    /// The theme's border.
    Border,
    /// The border that stands out.
    BorderStrong,
    /// The surface at a level, 0 being the page.
    Surface(u8),
    /// The ink of a disabled control.
    DisabledInk,
    /// The same gray in every theme.
    Gray(u8),
    /// White in every theme.
    White,
    /// Black in every theme.
    Black,
    /// The first color moved a share of the way to the second.
    Blend(&'static Shade, &'static Shade, f32),
}

impl Shade {
    /// The color in `theme`.
    #[must_use]
    pub fn color(self, theme: &Theme) -> Color32 {
        match self {
            Self::Text => theme.text,
            Self::TextMuted => theme.text_muted(),
            Self::Border => theme.border,
            Self::BorderStrong => theme.border_strong(),
            Self::Surface(level) => theme.surface(level),
            Self::DisabledInk => disabled_ink(theme),
            Self::Gray(level) => Color32::from_gray(level),
            Self::White => Color32::WHITE,
            Self::Black => Color32::BLACK,
            Self::Blend(from, to, share) => mix(from.color(theme), to.color(theme), share),
        }
    }
}

/// One value for each [`Density`].
#[derive(Clone, Copy, Debug)]
pub struct ByDensity<T> {
    /// In palettes and tool strips.
    pub compact: T,
    /// In dialogs.
    pub regular: T,
    /// On touch.
    pub touch: T,
}

impl<T: Copy> ByDensity<T> {
    /// The value at `density`.
    #[must_use]
    pub fn at(self, density: Density) -> T {
        match density {
            Density::Compact => self.compact,
            Density::Regular => self.regular,
            Density::Touch => self.touch,
        }
    }
}

/// The shape a person takes hold of.
#[derive(Clone, Copy, Debug)]
pub enum GripShape {
    /// A rectangle: its size on a level track. It lies on its side on an
    /// upright one.
    Bar(ByDensity<Vec2>),
    /// A round knob, its radius a share of the icon size.
    Knob(f32),
}

/// How a handle or a knob is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Grip {
    /// Its shape.
    pub shape: GripShape,
    /// Its fill.
    pub fill: Shade,
    /// Its fill when disabled.
    pub disabled_fill: Shade,
    /// The ring that sets it off the track.
    pub outline: Shade,
    /// How thick that ring is.
    pub outline_width: f32,
    /// How much it grows under the pointer.
    pub grow_hover: f32,
    /// How much it grows while pressed.
    pub grow_pressed: f32,
}

impl Grip {
    /// Its width and height at rest, on a level track.
    #[must_use]
    pub fn size(self, density: Density) -> Vec2 {
        match self.shape {
            GripShape::Bar(size) => size.at(density),
            GripShape::Knob(share) => Vec2::splat(density.icon() * share * 2.0),
        }
    }
}

/// The colors of a straight track.
#[derive(Clone, Copy, Debug)]
pub struct RailShades {
    /// Beyond the value.
    pub rest: Shade,
    /// Up to the value.
    pub lit: Shade,
    /// Up to the value, under the pointer.
    pub lit_hover: Shade,
    /// Beyond the value, disabled.
    pub disabled_rest: Shade,
    /// Up to the value, disabled.
    pub disabled_lit: Shade,
}

// ----- What several sliders share -----------------------------------------------

/// The colors of the level, range and upright tracks.
const RAIL_SHADES: RailShades = RailShades {
    rest: Shade::BorderStrong,
    lit: Shade::Blend(&Shade::Text, &Shade::TextMuted, 0.25),
    lit_hover: Shade::Text,
    disabled_rest: Shade::Blend(&Shade::Border, &Shade::DisabledInk, 0.4),
    disabled_lit: Shade::DisabledInk,
};

/// The grip of the level and range sliders.
const BAR_GRIP: Grip = Grip {
    shape: GripShape::Bar(ByDensity {
        compact: vec2(6.0, 14.0),
        regular: vec2(6.0, 18.0),
        touch: vec2(10.0, 28.0),
    }),
    fill: Shade::Text,
    disabled_fill: Shade::DisabledInk,
    outline: Shade::Surface(1),
    outline_width: 1.5,
    grow_hover: 0.15,
    grow_pressed: 0.25,
};

/// How a slider shares its row with its label and number field.
#[derive(Clone, Copy, Debug)]
pub struct RowStyle {
    /// The label's width, in this step of the spacing scale...
    pub label_space: Space,
    /// ...this many times.
    pub label_spaces: f32,
    /// The number field's width, in control heights.
    pub field_heights: f32,
    /// The room between label, track and field.
    pub gap: Space,
}

/// The row of a slider.
pub const ROW: RowStyle = RowStyle {
    label_space: Space::S9,
    label_spaces: 2.0,
    field_heights: 2.4,
    gap: Space::S3,
};

/// The black fading to clear that shows opacity.
#[derive(Clone, Copy, Debug)]
pub struct FadeStyle {
    /// How many bands draw it.
    pub steps: u16,
    /// Its strength when disabled.
    pub disabled_strength: f32,
}

/// The opacity fade.
pub const FADE: FadeStyle = FadeStyle {
    steps: 48,
    disabled_strength: 0.5,
};

// ----- The presets ---------------------------------------------------------------

/// The look of a level track.
#[derive(Clone, Copy, Debug)]
pub struct TrackStyle {
    /// How thick the track is.
    pub thickness: ByDensity<f32>,
    /// The rounding of the track and a bar grip.
    pub corner: Radius,
    /// Its colors.
    pub shades: RailShades,
    /// What is dragged.
    pub grip: Grip,
    /// A color slider's band, as a share of the grip's height.
    pub band_share: f32,
    /// How strong that band is when disabled.
    pub band_disabled: f32,
    /// Narrower than this, it stands upright as [`TALL`] does, without
    /// its number field. 0 keeps it level, infinity always stands it up.
    pub upright_below: f32,
    /// How tall it then is.
    pub upright_length: f32,
}

/// The level slider and the range.
pub const TRACK: TrackStyle = TrackStyle {
    thickness: ByDensity {
        compact: 4.0,
        regular: 4.0,
        touch: 6.0,
    },
    corner: Radius::Xs,
    shades: RAIL_SHADES,
    grip: BAR_GRIP,
    band_share: 0.5,
    band_disabled: 0.4,
    upright_below: f32::INFINITY,
    upright_length: 120.0,
};

/// The look of an upright slider.
#[derive(Clone, Copy, Debug)]
pub struct TallStyle {
    /// How wide the track is.
    pub thickness: ByDensity<f32>,
    /// The rounding of the track.
    pub corner: Radius,
    /// Its colors.
    pub shades: RailShades,
    /// What is dragged.
    pub grip: Grip,
    /// A square of the opacity checkerboard.
    pub checker: f32,
    /// How many of those squares wide the opacity track is.
    pub fade_cells: f32,
    /// Room kept past the grip at both ends.
    pub end_room: f32,
    /// What covers a disabled opacity track...
    pub veil: Shade,
    /// ...and how strongly.
    pub veil_strength: f32,
    /// The line around the opacity track.
    pub fade_outline: f32,
}

/// The upright slider.
pub const TALL: TallStyle = TallStyle {
    thickness: TRACK.thickness,
    corner: Radius::Xs,
    shades: RAIL_SHADES,
    grip: Grip {
        shape: GripShape::Knob(0.4),
        ..BAR_GRIP
    },
    checker: 3.0,
    fade_cells: 2.0,
    end_room: 2.0,
    veil: Shade::Surface(1),
    veil_strength: 0.6,
    fade_outline: 1.0,
};

/// The look of a triangle slider.
#[derive(Clone, Copy, Debug)]
pub struct WedgeStyle {
    /// Its height, in control heights.
    pub heights: f32,
    /// Room between its bounds and the triangle.
    pub inset: Vec2,
    /// The height of the thin end, as a share of the thick one.
    pub tip: f32,
    /// Up to the value.
    pub lit: Shade,
    /// Up to the value, hovered or pressed.
    pub lit_hot: Shade,
    /// Up to the value, disabled.
    pub disabled_lit: Shade,
    /// Beyond the value.
    pub unlit: Shade,
    /// The outline.
    pub edge: Shade,
    /// The outline, disabled.
    pub disabled_edge: Shade,
    /// How thick the outline is.
    pub edge_width: f32,
    /// The upright mark at the value.
    pub mark: Shade,
    /// The mark, disabled.
    pub disabled_mark: Shade,
    /// How thick the mark is.
    pub mark_width: f32,
    /// How thick the mark is while pressed.
    pub pressed_mark_width: f32,
    /// The rounding of the focus ring.
    pub corner: Radius,
}

/// The triangle slider.
pub const WEDGE: WedgeStyle = WedgeStyle {
    heights: 0.75,
    inset: vec2(1.0, 2.0),
    tip: 0.08,
    lit: Shade::Blend(&Shade::Text, &Shade::Surface(1), 0.22),
    lit_hot: Shade::Text,
    disabled_lit: Shade::DisabledInk,
    unlit: Shade::Surface(0),
    edge: Shade::BorderStrong,
    disabled_edge: Shade::Blend(&Shade::Border, &Shade::DisabledInk, 0.4),
    edge_width: 1.0,
    mark: Shade::Text,
    disabled_mark: Shade::DisabledInk,
    mark_width: 1.5,
    pressed_mark_width: 2.0,
    corner: Radius::Xs,
};

/// The look of the Blur edge rail.
#[derive(Clone, Copy, Debug)]
pub struct MarkerStyle {
    /// The row's height, in control heights.
    pub heights: f32,
    /// Where the rail starts, as a share of the row's height.
    pub rail_top: f32,
    /// Room under the rail, as a share of the row's height.
    pub rail_bottom: f32,
    /// The rounding of the rail.
    pub corner: f32,
    /// The rail under the fade.
    pub rail: Shade,
    /// The color that fades out along it.
    pub fade: Shade,
    /// How many columns draw the fade.
    pub columns: u32,
    /// Half a marker's width, as a share of the row's height.
    pub marker: f32,
    /// A marker's fill.
    pub fill: Shade,
    /// A marker's fill when disabled.
    pub disabled_fill: Shade,
    /// A marker's outline.
    pub outline: Shade,
    /// How thick that outline is.
    pub outline_width: f32,
}

/// The Blur edge rail and its markers.
pub const BLUR_EDGE: MarkerStyle = MarkerStyle {
    heights: 1.4,
    rail_top: 0.45,
    rail_bottom: 0.1,
    corner: 2.0,
    rail: Shade::Surface(0),
    fade: Shade::White,
    columns: 48,
    marker: 0.14,
    fill: Shade::White,
    disabled_fill: Shade::Gray(160),
    outline: Shade::Black,
    outline_width: 1.0,
};

/// The look of egui's own slider, where one is used.
#[derive(Clone, Copy, Debug)]
pub struct BuiltInStyle {
    /// How thick its rail is.
    pub rail_height: f32,
    /// How long it is.
    pub width: f32,
    /// The handle's height, as a share of the circle egui would draw.
    pub handle_height: f32,
    /// The handle's width, as a share of that circle.
    pub handle_width: f32,
    /// The narrowest the handle gets.
    pub min_handle_width: f32,
}

/// egui's own slider.
pub const BUILT_IN: BuiltInStyle = BuiltInStyle {
    rail_height: 4.0,
    width: 160.0,
    handle_height: 0.72,
    handle_width: 0.3,
    min_handle_width: 3.0,
};
