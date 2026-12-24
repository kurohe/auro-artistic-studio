//! Animation, as Clip Studio Paint's timeline and animation folders work.
//! A picture's timeline is the shared [`Sequence`] on the picture (the same
//! model a video editor or a DAW edits): its rate is the frame rate, each
//! track of kind [`CELS`] is an animation folder, and each clip is a key
//! that shows one cel (a layer of the picture, by id) from its frame until
//! the next key. A blank key shows nothing. The timeline's length in
//! frames is the picture's [`LENGTH`]. Each animation folder is also a
//! layer folder in the picture's stack holding its cels ([`ANIMATION`],
//! [`TRACK_FOLDER`]).
//!
//! At any frame, the cels no folder shows are hidden; onion skin shows the
//! cels before (blue) and after (green) faintly, as its settings say
//! ([`Onion`]), and the light table shows the layers registered to the cel
//! being drawn ([`LIGHT_TABLE`]).
//!
//! The parts: [`cels`] (folder cels, new cels, names in order),
//! [`motion`] (layer keyframes), [`editing`] (selection, clipboard,
//! clips, insert and delete frames, track labels) and [`setup`] (a track
//! for every layer, named timelines, settings, labels, playback and the
//! output frame). `docs/animation-data.md` describes the data.

#[path = "keep_cels_in_folders.rs"]
pub mod cels;
#[path = "edit_timeline_frames.rs"]
pub mod editing;
#[path = "move_layers_with_keyframes.rs"]
pub mod motion;
#[path = "set_up_timelines.rs"]
pub mod setup;

#[cfg(test)]
#[path = "animation_edits_check_undo_and_redo.rs"]
mod model_tests;

pub use cels::{new_cel, rename_in_layer_order, rename_in_timeline_order};
pub use setup::frame_view;

use std::collections::HashSet;

use sue_core::txn::{Batch, Relate, SetExtension, SetProperty, SpawnEntity};
use sue_core::{Arena, CHILD, Entity, EntityId, OrderKey, Rate, Relation, Time, Value};
use sue_model::{Clip, Sequence, Track};

use crate::composite::{FrameView, Skin};
use crate::doc::MEMBER;

/// The kind of track that is an animation folder.
pub const CELS: &str = "sue.paint.cels";
/// A picture's timeline length in frames (`Int`).
pub const LENGTH: &str = "anim.length";
/// A key that shows nothing (a clip property).
const BLANK: &str = "anim.blank";
/// The kind of track that holds sound: each clip plays an audio entity
/// from its start.
pub const AUDIO: &str = "sue.paint.audio";
/// The rate the timeline's sound is mixed at.
pub const MIX_RATE: u32 = 48_000;
/// A picture's onion skin settings ([`Onion::to_text`]).
pub const ONION: &str = "anim.onion";
/// The relation from a cel to a layer on its light table, shown to trace
/// from while the cel is drawn.
pub const LIGHT_TABLE: &str = "sue.paint.light_table";

/// How onion skin shows the cels around the current one: Clip Studio
/// Paint's Onion Skin Settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Onion {
    /// How many cels before the current one show.
    pub before: u32,
    /// How many cels after it show.
    pub after: u32,
    /// Color mode: 0 Color (the cels' own), 1 Half color, 2 Monochrome.
    pub mode: u8,
    /// The color of the cels before.
    pub before_color: [u8; 3],
    /// The color of the cels after.
    pub after_color: [u8; 3],
    /// Specify opacity level: the nearest cel's opacity and how much less
    /// each one further shows (0 to 1); `None` shows them fully.
    pub opacity: Option<(f32, f32)>,
}

impl Default for Onion {
    fn default() -> Self {
        Self {
            before: 1,
            after: 1,
            mode: 2,
            before_color: [0, 0, 255],
            after_color: [0, 255, 0],
            opacity: Some((0.8, 0.1)),
        }
    }
}

impl Onion {
    /// The color modes, in order.
    pub const MODES: [&str; 3] = ["Color", "Half color", "Monochrome"];

    /// The settings as text, for the picture.
    #[must_use]
    pub fn to_text(&self) -> String {
        let hex = |[r, g, b]: [u8; 3]| format!("{r:02x}{g:02x}{b:02x}");
        let (on, start, step) = self
            .opacity
            .map_or((0, 0.8, 0.1), |(start, step)| (1, start, step));
        format!(
            "{},{},{},{},{},{on},{start},{step}",
            self.before,
            self.after,
            self.mode,
            hex(self.before_color),
            hex(self.after_color),
        )
    }

    /// Settings read back from [`Self::to_text`].
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.split(',').map(str::trim).collect();
        let [
            before,
            after,
            mode,
            before_color,
            after_color,
            on,
            start,
            step,
        ] = parts.as_slice()
        else {
            return None;
        };
        let hex = |value: &str| -> Option<[u8; 3]> {
            let byte = |at: usize| u8::from_str_radix(value.get(at..at + 2)?, 16).ok();
            Some([byte(0)?, byte(2)?, byte(4)?])
        };
        Some(Self {
            before: before.parse().ok()?,
            after: after.parse().ok()?,
            mode: mode.parse::<u8>().ok()?.min(2),
            before_color: hex(before_color)?,
            after_color: hex(after_color)?,
            opacity: (*on == "1")
                .then(|| Some((start.parse().ok()?, step.parse().ok()?)))
                .flatten(),
        })
    }

    /// The settings on `picture` (the default when it has none).
    #[must_use]
    pub fn of(arena: &Arena, picture: EntityId) -> Self {
        arena
            .get_by_id(picture)
            .ok()
            .and_then(|entity| entity.property(ONION))
            .and_then(Value::as_str)
            .and_then(Self::from_text)
            .unwrap_or_default()
    }

    /// How much the cel `away` cels from the current one shows (1 is the
    /// nearest).
    #[must_use]
    pub fn opacity_at(&self, away: u32) -> f32 {
        self.opacity.map_or(1.0, |(start, step)| {
            (start - step * away.saturating_sub(1) as f32).clamp(0.0, 1.0)
        })
    }

    /// How much of a cel's color gives way to the skin color.
    #[must_use]
    pub fn tint(&self) -> f32 {
        match self.mode {
            0 => 0.0,
            1 => 0.5,
            _ => 1.0,
        }
    }
}

/// The relation from a picture to a layer on its general light table,
/// shown on every cel.
pub const GENERAL_LIGHT_TABLE: &str = "sue.paint.light_table.general";
/// Where a layer sits on a light table, moved and turned by the Light
/// table tool without changing it: `dx,dy,degrees` (`Text`).
pub const PLACE: &str = "light_table.place";
/// A layer that shows only on light tables (a file registered with Select
/// and register file), never in the picture itself (`Bool`).
pub const ONLY: &str = "light_table.only";

/// A layer's place on light tables: across, down and turned (degrees).
/// A place that is also scaled or flipped ([`Place`]) gives its move and
/// turn here.
#[must_use]
pub fn place_of(entity: &sue_core::Entity) -> [f32; 3] {
    let place = Place::of(entity);
    [place.dx, place.dy, place.degrees]
}

/// The text of a place ([`PLACE`]).
#[must_use]
pub fn place_text([dx, dy, degrees]: [f32; 3]) -> String {
    Place {
        dx,
        dy,
        degrees,
        ..Place::default()
    }
    .text()
}

/// Where a layer sits on light tables, as the Light table tool leaves it
/// without changing the layer: turned (degrees, clockwise on the screen),
/// scaled and flipped left to right about the canvas's middle, then moved
/// by `dx`, `dy`. Kept in [`PLACE`] as `dx,dy,degrees`, with
/// `,scale,flip` after them only when it is scaled or flipped, so a place
/// that is neither reads and writes as 0.0.75 did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// How far it is moved across, in canvas pixels.
    pub dx: f32,
    /// How far it is moved down, in canvas pixels.
    pub dy: f32,
    /// How far it is turned, in degrees.
    pub degrees: f32,
    /// How much it is scaled (1 as it is).
    pub scale: f32,
    /// It is flipped left to right.
    pub flip: bool,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            dx: 0.0,
            dy: 0.0,
            degrees: 0.0,
            scale: 1.0,
            flip: false,
        }
    }
}

impl Place {
    /// The place `entity` has on light tables.
    #[must_use]
    pub fn of(entity: &sue_core::Entity) -> Self {
        Self::parse(
            entity
                .property(PLACE)
                .and_then(Value::as_str)
                .unwrap_or_default(),
        )
    }

    /// The place `text` says ([`PLACE`]'s form); where it is for text it
    /// cannot read.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let values: Vec<f32> = text
            .split(',')
            .filter_map(|value| value.trim().parse().ok())
            .collect();
        match *values.as_slice() {
            [dx, dy, degrees] => Self {
                dx,
                dy,
                degrees,
                ..Self::default()
            },
            [dx, dy, degrees, scale, flip] if scale.is_finite() && scale > 0.0 => Self {
                dx,
                dy,
                degrees,
                scale,
                flip: flip != 0.0,
            },
            _ => Self::default(),
        }
    }

    /// Its text ([`PLACE`]'s form).
    #[must_use]
    pub fn text(self) -> String {
        let Self {
            dx,
            dy,
            degrees,
            scale,
            flip,
        } = self;
        if (scale - 1.0).abs() < f32::EPSILON && !flip {
            format!("{dx},{dy},{degrees}")
        } else {
            format!("{dx},{dy},{degrees},{scale},{}", u8::from(flip))
        }
    }

    /// `true` for a layer where it is.
    #[must_use]
    pub fn is_still(self) -> bool {
        self == Self::default()
    }

    /// The linear part of where it puts a layer: `[a, b, c, d]`, a layer
    /// vector `(x, y)` going to `(a x + b y, c x + d y)`.
    fn linear(self) -> [f32; 4] {
        let (sin, cos) = self.degrees.to_radians().sin_cos();
        let s = self.scale.max(0.001);
        let f = if self.flip { -1.0 } else { 1.0 };
        [cos * s * f, -sin * s, sin * s * f, cos * s]
    }

    /// Where the layer's point `at` shows on a `size` canvas.
    #[must_use]
    pub fn forward(self, at: [f32; 2], size: [u32; 2]) -> [f32; 2] {
        let [a, b, c, d] = self.linear();
        let (cx, cy) = (size[0] as f32 / 2.0, size[1] as f32 / 2.0);
        let (x, y) = (at[0] - cx, at[1] - cy);
        [cx + self.dx + a * x + b * y, cy + self.dy + c * x + d * y]
    }

    /// What each canvas point sees on the layer, as an affine map (see
    /// [`place_map`]); `None` for a layer where it is.
    #[must_use]
    pub fn map(self, size: [u32; 2]) -> Option<[f32; 6]> {
        if self.is_still() {
            return None;
        }
        let [a, b, c, d] = self.linear();
        let det = a * d - b * c;
        if det.abs() < 1e-9 {
            return None;
        }
        let [ia, ib, ic, id] = [d / det, -b / det, -c / det, a / det];
        let (cx, cy) = (size[0] as f32 / 2.0, size[1] as f32 / 2.0);
        // Undo the move, then the turn, scale and flip about the middle.
        let (ox, oy) = (-self.dx - cx, -self.dy - cy);
        Some([
            ia,
            ib,
            ic,
            id,
            ia * ox + ib * oy + cx,
            ic * ox + id * oy + cy,
        ])
    }

    /// The same place, then turned `degrees`, scaled by `scale` and (with
    /// `flip`) flipped left to right, all about the canvas point `about`.
    #[must_use]
    pub fn then(
        self,
        about: [f32; 2],
        degrees: f32,
        scale: f32,
        flip: bool,
        size: [u32; 2],
    ) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let f = if flip { -1.0 } else { 1.0 };
        let outer = |v: [f32; 2]| {
            let x = v[0] * f;
            [
                scale * (cos * x - sin * v[1]),
                scale * (sin * x + cos * v[1]),
            ]
        };
        let (cx, cy) = (size[0] as f32 / 2.0, size[1] as f32 / 2.0);
        let middle = outer([cx + self.dx - about[0], cy + self.dy - about[1]]);
        Self {
            dx: about[0] + middle[0] - cx,
            dy: about[1] + middle[1] - cy,
            degrees: degrees + if flip { -self.degrees } else { self.degrees },
            scale: (self.scale * scale).clamp(0.01, 100.0),
            flip: self.flip != flip,
        }
    }
}

/// The layers on `picture`'s general light table, shown on every cel.
#[must_use]
pub fn general_light_table(arena: &Arena, picture: EntityId) -> Vec<EntityId> {
    arena.relations().targets(picture, GENERAL_LIGHT_TABLE)
}

/// The edit that puts `layer` on `picture`'s general light table.
#[must_use]
pub fn register_general(picture: EntityId, layer: EntityId) -> Edit {
    Edit::new(tr!("register-to-light-table")).then(sue_core::txn::Relate::new(
        sue_core::Relation::new(picture, GENERAL_LIGHT_TABLE, layer),
    ))
}

/// The edit that takes `layers` off `picture`'s general light table.
#[must_use]
pub fn deregister_general(picture: EntityId, layers: &[EntityId]) -> Edit {
    layers.iter().fold(
        Edit::new(tr!("deregister-from-light-table")),
        |edit, layer| {
            edit.then(sue_core::txn::Unrelate::new(
                picture,
                GENERAL_LIGHT_TABLE,
                *layer,
            ))
        },
    )
}

/// The edit that puts `layers` back where they are on their own (Reset
/// position of layers on light table).
#[must_use]
pub fn reset_places(arena: &Arena, layers: &[EntityId]) -> Edit {
    layers
        .iter()
        .filter(|layer| {
            arena
                .get_by_id(**layer)
                .is_ok_and(|entity| !Place::of(entity).is_still())
        })
        .fold(
            Edit::new(tr!("reset-position-layers-light-table")),
            |edit, layer| edit.then(SetProperty::new(*layer, PLACE, place_text([0.0; 3]))),
        )
}

/// A layer as a light table shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Traced {
    /// The layer.
    pub layer: EntityId,
    /// What each canvas point sees on it, when it is moved.
    pub place: Option<[f32; 6]>,
    /// It shows only on light tables.
    pub only: bool,
    /// Its entry's own opacity, times the table's.
    pub opacity: f32,
    /// Its entry's color mode.
    pub mode: EntryMode,
}

/// `layers` as a light table on a `size` canvas shows them, each with
/// the settings of a new entry (shown whole, in the table's color mode).
#[must_use]
pub fn traced(arena: &Arena, layers: &[EntityId], size: [u32; 2]) -> Vec<Traced> {
    layers
        .iter()
        .filter_map(|layer| traced_one(arena, *layer, LightEntry::default(), size))
        .collect()
}

/// The layers on one light table (`from`'s links of `kind`: a cel's
/// [`LIGHT_TABLE`] or a picture's [`GENERAL_LIGHT_TABLE`]) as it shows
/// them on a `size` canvas: an entry whose eye is off is left out, and
/// each keeps its own opacity and color mode ([`LightEntry`]).
#[must_use]
pub fn traced_on(arena: &Arena, from: EntityId, kind: &str, size: [u32; 2]) -> Vec<Traced> {
    arena
        .relations()
        .targets(from, kind)
        .into_iter()
        .filter_map(|layer| {
            let entry = entry(arena, from, kind, layer);
            entry
                .shown
                .then(|| traced_one(arena, layer, entry, size))
                .flatten()
        })
        .collect()
}

fn traced_one(arena: &Arena, layer: EntityId, entry: LightEntry, size: [u32; 2]) -> Option<Traced> {
    let entity = arena.get_by_id(layer).ok()?;
    Some(Traced {
        layer,
        place: Place::of(entity).map(size),
        only: entity.property(ONLY).and_then(Value::as_bool) == Some(true),
        opacity: entry.opacity,
        mode: entry.mode,
    })
}

/// The color a light table tints its layers in Color mode.
pub const LIGHT_TABLE_TINT: [f32; 3] = [0.25, 0.45, 1.0];

/// Whether an entry of a light table shows (`Bool`, on its link).
pub const ENTRY_SHOWN: &str = "light_table.shown";
/// How strongly an entry shows, 0 to 1, times the table's own opacity
/// (`Float`, on its link).
pub const ENTRY_OPACITY: &str = "light_table.opacity";
/// An entry's color mode by its stable name ([`EntryMode::name`],
/// `Text`, on its link).
pub const ENTRY_MODE: &str = "light_table.mode";

/// How an entry of a light table is colored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EntryMode {
    /// As the whole table: tinted while its Color button is on.
    #[default]
    Table,
    /// Always in the layer's own colors.
    Own,
    /// Always tinted in the light table's color.
    Tinted,
}

impl EntryMode {
    /// Every mode, in the order a menu lists them.
    pub const ALL: [Self; 3] = [Self::Table, Self::Own, Self::Tinted];

    /// The stable name kept in the file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::Own => "own",
            Self::Tinted => "tinted",
        }
    }

    /// The mode of a stable name; an unknown one is [`Self::Table`].
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|mode| mode.name() == name)
            .unwrap_or_default()
    }

    /// The tint this mode gives, when the table's own is `table`.
    #[must_use]
    pub fn tint(self, table: Option<[f32; 3]>) -> Option<[f32; 3]> {
        match self {
            Self::Table => table,
            Self::Own => None,
            Self::Tinted => Some(table.unwrap_or(LIGHT_TABLE_TINT)),
        }
    }
}

/// A layer's own settings on one light table, kept on its link so the
/// same layer can show differently on two tables: Clip Studio Paint's
/// eye, opacity and mode of an entry in the Animation Cels palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightEntry {
    /// It shows (its eye).
    pub shown: bool,
    /// How strongly, 0 to 1.
    pub opacity: f32,
    /// How it is colored.
    pub mode: EntryMode,
}

impl Default for LightEntry {
    fn default() -> Self {
        Self {
            shown: true,
            opacity: 1.0,
            mode: EntryMode::Table,
        }
    }
}

/// The settings of `layer` on `from`'s light table of `kind`; a new
/// entry's when it has none (or is not on it).
#[must_use]
pub fn entry(arena: &Arena, from: EntityId, kind: &str, layer: EntityId) -> LightEntry {
    let Some(link) = arena.relations().get(from, kind, layer) else {
        return LightEntry::default();
    };
    let properties = &link.properties;
    LightEntry {
        shown: properties
            .get(ENTRY_SHOWN)
            .and_then(Value::as_bool)
            .unwrap_or(true),
        opacity: properties
            .get(ENTRY_OPACITY)
            .and_then(Value::as_f64)
            .map_or(1.0, |opacity| opacity.clamp(0.0, 1.0) as f32),
        mode: properties
            .get(ENTRY_MODE)
            .and_then(Value::as_str)
            .map(EntryMode::from_name)
            .unwrap_or_default(),
    }
}

/// The edit that gives `layer` the settings `entry` on `from`'s light
/// table of `kind`, in its place there; `None` when it is not on that
/// table or already has them.
#[must_use]
pub fn set_entry(
    arena: &Arena,
    from: EntityId,
    kind: &str,
    layer: EntityId,
    entry: LightEntry,
) -> Option<Edit> {
    let mut link = arena.relations().get(from, kind, layer)?;
    let before = self::entry(arena, from, kind, layer);
    if before == entry {
        return None;
    }
    link.properties.set(ENTRY_SHOWN, entry.shown);
    link.properties
        .set(ENTRY_OPACITY, f64::from(entry.opacity.clamp(0.0, 1.0)));
    link.properties.set(ENTRY_MODE, entry.mode.name());
    let name = if before.shown == entry.shown {
        tr!("light-table-entry-settings")
    } else {
        tr!("show-or-hide-on-light-table")
    };
    Some(Edit::new(name).then(Relate::new(link)))
}

/// The layers on `cel`'s light table, in the order they were registered.
#[must_use]
pub fn light_table(arena: &Arena, cel: EntityId) -> Vec<EntityId> {
    arena.relations().targets(cel, LIGHT_TABLE)
}

/// The edit that puts `layer` on `cel`'s light table.
#[must_use]
pub fn register(cel: EntityId, layer: EntityId) -> Edit {
    Edit::new(tr!("register-to-light-table")).then(sue_core::txn::Relate::new(
        sue_core::Relation::new(cel, LIGHT_TABLE, layer),
    ))
}

/// The edit that turns `cel`'s light table upside down: its layers in
/// the reverse order. Each link gets an order key of its own (the table
/// is sorted by its keys, and links that share one, as each registered
/// with the default key does, sort by their ids, which no relinking
/// turns round) and keeps its entry's eye, opacity and color mode
/// ([`LightEntry`]): only its place on the table changes.
#[must_use]
pub fn reversed(arena: &Arena, cel: EntityId) -> Edit {
    let relations = arena.relations();
    let layers = light_table(arena, cel);
    let keys = sue_core::OrderKey::sequence(None, layers.len());
    layers.iter().rev().zip(keys).fold(
        Edit::new(tr!("reverse-layers-vertically-light-table")),
        |edit, (layer, order)| {
            let link = relations
                .get(cel, LIGHT_TABLE, *layer)
                .unwrap_or_else(|| sue_core::Relation::new(cel, LIGHT_TABLE, *layer));
            edit.then(sue_core::txn::Relate::new(sue_core::Relation {
                order,
                ..link
            }))
        },
    )
}

/// The edit that takes `layers` off `cel`'s light table.
#[must_use]
pub fn deregister(cel: EntityId, layers: &[EntityId]) -> Edit {
    layers.iter().fold(
        Edit::new(tr!("deregister-from-light-table")),
        |edit, layer| edit.then(sue_core::txn::Unrelate::new(cel, LIGHT_TABLE, *layer)),
    )
}

impl FrameView {
    /// The same with `layers` (a light table) shown at `opacity` when the
    /// frame hides them: in their own colors, or tinted `color` (the light
    /// table's Color mode).
    #[must_use]
    pub fn with_light_table(
        mut self,
        layers: &[Traced],
        opacity: f32,
        color: Option<[f32; 3]>,
    ) -> Self {
        for traced in layers {
            // A file on the light table shows only here; a moved layer
            // shows moved.
            if traced.only || traced.place.is_some() {
                self.hidden.insert(traced.layer);
            }
            if !self.onion.iter().any(|skin| skin.cel == traced.layer) {
                let color = traced.mode.tint(color);
                self.onion.push(Skin {
                    cel: traced.layer,
                    color: color.unwrap_or([0.0; 3]),
                    tint: if color.is_some() { 1.0 } else { 0.0 },
                    opacity: opacity * traced.opacity,
                    place: traced.place,
                    force: traced.only,
                });
            }
        }
        self
    }
}

type Edit = Batch<Arena>;

/// The picture's timeline, if it has one.
#[must_use]
pub fn timeline(arena: &Arena, picture: EntityId) -> Option<&Sequence> {
    arena.get_by_id(picture).ok()?.ext::<Sequence>()
}

/// The picture's timeline length in frames.
#[must_use]
pub fn length(arena: &Arena, picture: EntityId) -> u32 {
    arena
        .get_by_id(picture)
        .ok()
        .and_then(|entity| entity.property(LENGTH))
        .and_then(Value::as_i64)
        .map_or(24, |frames| frames.clamp(1, 100_000) as u32)
}

/// Frames a second.
#[must_use]
pub fn fps(sequence: &Sequence) -> f64 {
    f64::from(sequence.rate.numerator()) / f64::from(sequence.rate.denominator().max(1))
}

/// The tracks that are animation folders, by index.
#[must_use]
pub fn folders(sequence: &Sequence) -> Vec<usize> {
    (0..sequence.tracks.len())
        .filter(|&index| sequence.tracks[index].kind == CELS)
        .collect()
}

/// A track's keys: their frames and cels (`None` for a blank key).
#[must_use]
pub fn keys(track: &Track, rate: Rate) -> Vec<(u32, Option<EntityId>)> {
    let mut keys: Vec<(u32, Option<EntityId>)> = track
        .clips()
        .iter()
        .map(|clip| {
            let frame = clip.start.frame(rate).max(0) as u32;
            let blank = clip.properties.get(BLANK).and_then(Value::as_bool) == Some(true);
            (frame, (!blank).then_some(clip.source))
        })
        .collect();
    keys.sort_by_key(|(frame, _)| *frame);
    keys
}

/// The cel a track shows at `frame`: its last key at or before it.
#[must_use]
pub fn cel_at(track: &Track, rate: Rate, frame: u32) -> Option<EntityId> {
    keys(track, rate)
        .into_iter()
        .rev()
        .find(|(at, _)| *at <= frame)
        .and_then(|(_, cel)| cel)
}

/// How the layers look at `frame`: every cel no folder shows is hidden;
/// with `onion` skin, each folder's cels before and after show faintly.
#[must_use]
pub fn view(sequence: &Sequence, frame: u32, onion: Option<&Onion>) -> FrameView {
    let mut cels = HashSet::new();
    let mut shown = HashSet::new();
    let mut faint = Vec::new();
    for index in folders(sequence) {
        let track = &sequence.tracks[index];
        let keys = keys(track, sequence.rate);
        cels.extend(keys.iter().filter_map(|(_, cel)| *cel));
        let now = cel_at(track, sequence.rate, frame);
        shown.extend(now);
        if let Some(onion) = onion {
            let current = keys.iter().rposition(|(at, _)| *at <= frame);
            let before = keys[..current.unwrap_or(0)]
                .iter()
                .rev()
                .filter_map(|(_, cel)| *cel)
                .take(onion.before as usize);
            let after = keys
                .iter()
                .filter(|(at, _)| *at > frame)
                .filter_map(|(_, cel)| *cel)
                .take(onion.after as usize);
            let unit = |[r, g, b]: [u8; 3]| [r, g, b].map(|value| f32::from(value) / 255.0);
            for (cels, color) in [
                (before.collect::<Vec<_>>(), onion.before_color),
                (after.collect::<Vec<_>>(), onion.after_color),
            ] {
                for (away, cel) in cels.into_iter().enumerate() {
                    if Some(cel) == now || faint.iter().any(|skin: &Skin| skin.cel == cel) {
                        continue;
                    }
                    faint.push(Skin {
                        cel,
                        color: unit(color),
                        tint: onion.tint(),
                        opacity: onion.opacity_at(away as u32 + 1),
                        place: None,
                        force: false,
                    });
                }
            }
        }
    }
    FrameView {
        hidden: cels.difference(&shown).copied().collect(),
        onion: faint,
        ..FrameView::default()
    }
}

/// A track with its keys' lengths running to the next key (the last to
/// the timeline's end), as the shared model expects of clips.
fn tidy(track: &Track, rate: Rate, length: u32) -> Track {
    let mut clips: Vec<Clip> = track.clips().to_vec();
    clips.sort_by_key(|clip| clip.start);
    let mut out = Track::new(track.name.clone(), track.kind.clone());
    out.muted = track.muted;
    out.locked = track.locked;
    out.properties = track.properties.clone();
    for index in 0..clips.len() {
        let mut clip = clips[index].clone();
        let end = clips
            .get(index + 1)
            .map_or(Time::from_frames(i64::from(length), rate), |next| {
                next.start
            });
        clip.duration = Time(
            end.flicks()
                .saturating_sub(clip.start.flicks())
                .max(Time::from_frames(1, rate).flicks()),
        );
        out.insert(clip);
    }
    out
}

/// A key on `track` at `frame` showing `cel` (`None`: blank), replacing
/// one there.
#[must_use]
pub fn assign(
    sequence: &Sequence,
    track: usize,
    frame: u32,
    cel: Option<EntityId>,
    blank_source: EntityId,
    length: u32,
) -> Sequence {
    let mut out = sequence.clone();
    let Some(old) = out.tracks.get(track) else {
        return out;
    };
    let rate = out.rate;
    let start = Time::from_frames(i64::from(frame), rate);
    let mut kept = Track::new(old.name.clone(), old.kind.clone());
    kept.properties = old.properties.clone();
    for clip in old.clips().iter().filter(|clip| clip.start != start) {
        kept.insert(clip.clone());
    }
    let mut clip = Clip::new(
        cel.unwrap_or(blank_source),
        start,
        Time::from_frames(1, rate),
    );
    if cel.is_none() {
        clip.properties.set(BLANK, true);
    }
    kept.insert(clip);
    out.tracks[track] = tidy(&kept, rate, length);
    out
}

/// `track` without its key at `frame`.
#[must_use]
pub fn unassign(sequence: &Sequence, track: usize, frame: u32, length: u32) -> Sequence {
    let mut out = sequence.clone();
    let Some(old) = out.tracks.get(track) else {
        return out;
    };
    let rate = out.rate;
    let start = Time::from_frames(i64::from(frame), rate);
    let mut kept = Track::new(old.name.clone(), old.kind.clone());
    kept.properties = old.properties.clone();
    for clip in old.clips().iter().filter(|clip| clip.start != start) {
        kept.insert(clip.clone());
    }
    out.tracks[track] = tidy(&kept, rate, length);
    out
}

/// Every track's keys after `frame` moved `by` frames (Insert Frame and
/// Delete Frame); a key moved onto or before `frame` by a deletion goes.
/// [`editing::shift_tracks`] moves the picked tracks only.
#[must_use]
pub fn shift(sequence: &Sequence, frame: u32, by: i64, length: u32) -> Sequence {
    editing::shift_tracks(sequence, frame, by, length, None)
}

/// `sequence` at `rate` instead, every key on the frame it was on and
/// `length` frames long (Edit Timeline).
#[must_use]
pub fn retimed(sequence: &Sequence, rate: Rate, length: u32) -> Sequence {
    let old = sequence.rate;
    let mut out = sequence.clone();
    out.rate = rate;
    for index in folders(sequence) {
        let track = &sequence.tracks[index];
        let mut moved = Track::new(track.name.clone(), track.kind.clone());
        moved.properties = track.properties.clone();
        moved.muted = track.muted;
        moved.locked = track.locked;
        for clip in track.clips() {
            let frame = clip.start.frame(old);
            if frame >= i64::from(length) {
                continue;
            }
            let mut clip = clip.clone();
            clip.start = Time::from_frames(frame, rate);
            moved.insert(clip);
        }
        out.tracks[index] = tidy(&moved, rate, length);
    }
    out
}

/// The edit that sets `picture`'s timeline to `fps` and `length` frames.
#[must_use]
pub fn edit_timeline(arena: &Arena, picture: EntityId, fps: u32, length: u32) -> Option<Edit> {
    let sequence = timeline(arena, picture)?;
    let length = length.max(1);
    let retimed = retimed(sequence, Rate::new(fps.max(1), 1), length);
    Some(
        Edit::new(tr!("edit-timeline"))
            .then(SetExtension::set(picture, retimed))
            .then(SetProperty::new(picture, LENGTH, i64::from(length))),
    )
}

/// The audio tracks of `sequence`, by index.
#[must_use]
pub fn audio_tracks(sequence: &Sequence) -> Vec<usize> {
    sequence
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, track)| track.kind == AUDIO)
        .map(|(index, _)| index)
        .collect()
}

/// The edit that puts the sound `pcm` named `name` on a new audio track
/// of `picture`'s timeline `sequence`, starting at `frame` (File, Import,
/// Audio). The sound is an audio entity of its own; its id is returned too.
#[must_use]
pub fn add_audio(
    picture: EntityId,
    sequence: &Sequence,
    name: &str,
    pcm: sue_core::PCMFloat1D,
    frame: u32,
) -> (Edit, EntityId) {
    let duration = Time::from_samples(pcm.frames() as i64, pcm.sample_rate());
    let sound = sue_core::Entity::new(name, pcm).with_class(sue_model::class::AUDIO);
    let id = sound.id();
    let mut out = sequence.clone();
    let mut track = Track::new(name, AUDIO);
    track.insert(Clip::new(
        id,
        Time::from_frames(i64::from(frame), sequence.rate),
        duration,
    ));
    out.tracks.push(track);
    let edit = Edit::new(tr!("import-audio", name = name))
        .then(sue_core::txn::SpawnEntity::new(sound))
        .then(SetExtension::set(picture, out));
    (edit, id)
}

/// `sequence` with the sound of audio track `track` starting at `frame`.
#[must_use]
pub fn audio_moved(sequence: &Sequence, track: usize, frame: i64) -> Sequence {
    let mut out = sequence.clone();
    if let Some(old) = sequence.tracks.get(track) {
        let mut moved = Track::new(old.name.clone(), old.kind.clone());
        moved.properties = old.properties.clone();
        moved.muted = old.muted;
        moved.locked = old.locked;
        for clip in old.clips() {
            let mut clip = clip.clone();
            clip.start = Time::from_frames(frame.max(0), sequence.rate);
            moved.insert(clip);
        }
        out.tracks[track] = moved;
    }
    out
}

/// `sequence` without track `track`.
#[must_use]
pub fn without_track(sequence: &Sequence, track: usize) -> Sequence {
    let mut out = sequence.clone();
    if track < out.tracks.len() {
        out.tracks.remove(track);
    }
    out
}

/// Every unmuted audio track of `sequence` mixed into one stereo sound at
/// [`MIX_RATE`] from the timeline's start, each clip from its start, or
/// `None` when there is nothing to hear.
#[must_use]
pub fn mix(arena: &Arena, sequence: &Sequence) -> Option<sue_core::PCMFloat1D> {
    let out = mixed(arena, sequence, 0, None)?;
    sue_core::PCMFloat1D::new(MIX_RATE, 2, out).ok()
}

/// The stereo samples of [`mix`] from sample frame `from` on, `count` of
/// them (`None`: to the end), mixed for that stretch only; `None` when
/// the timeline has no sound.
fn mixed(
    arena: &Arena,
    sequence: &Sequence,
    from: usize,
    count: Option<usize>,
) -> Option<Vec<f32>> {
    let mut placed = Vec::new();
    for index in audio_tracks(sequence) {
        let track = &sequence.tracks[index];
        if track.muted {
            continue;
        }
        for clip in track.clips() {
            let Some(pcm) = arena
                .get_by_id(clip.source)
                .ok()
                .and_then(|entity| entity.component(sue_core::ComponentKind::PCMFloat1D))
                .and_then(|component| component.as_pcm())
            else {
                continue;
            };
            let start = clip.start.seconds().max(0.0);
            placed.push((pcm, start, volume_of(clip)));
        }
    }
    let frames = placed
        .iter()
        .map(|(pcm, start, _)| {
            (start * f64::from(MIX_RATE)) as usize
                + (pcm.frames() as f64 * f64::from(MIX_RATE) / f64::from(pcm.sample_rate().max(1)))
                    as usize
        })
        .max()?;
    let end = count.map_or(frames, |count| from.saturating_add(count).min(frames));
    let mut out = vec![0.0_f32; end.saturating_sub(from) * 2];
    for (pcm, start, volume) in placed {
        let ratio = f64::from(pcm.sample_rate().max(1)) / f64::from(MIX_RATE);
        let offset = (start * f64::from(MIX_RATE)) as usize;
        let channels = usize::from(pcm.channels().max(1));
        let samples = pcm.samples();
        let last = pcm.frames().saturating_sub(1);
        for at_frame in offset.max(from)..end {
            let t = (at_frame - offset) as f64 * ratio;
            if t >= last as f64 {
                break;
            }
            let (i0, mixing) = (t.floor() as usize, (t - t.floor()) as f32);
            let at = |i: usize, channel: usize| samples[i * channels + channel.min(channels - 1)];
            for channel in 0..2 {
                let value = at(i0, channel) + (at(i0 + 1, channel) - at(i0, channel)) * mixing;
                out[(at_frame - from) * 2 + channel] += value * volume;
            }
        }
    }
    for value in &mut out {
        *value = value.clamp(-1.0, 1.0);
    }
    Some(out)
}

/// How loud an audio clip plays (a clip property, 0 to 2, 1 as it is).
pub const VOLUME: &str = "audio.volume";

/// How loud `clip` plays.
#[must_use]
pub fn volume_of(clip: &Clip) -> f32 {
    clip.properties
        .get(VOLUME)
        .and_then(Value::as_f64)
        .map_or(1.0, |volume| volume.clamp(0.0, 2.0) as f32)
}

/// `sequence` with the clips of audio track `track` playing at `volume`
/// (Audio clip settings, Volume).
#[must_use]
pub fn with_volume(sequence: &Sequence, track: usize, volume: f32) -> Sequence {
    let mut out = sequence.clone();
    if let Some(old) = sequence
        .tracks
        .get(track)
        .filter(|track| track.kind == AUDIO)
    {
        let mut changed = old.clone();
        while changed.remove(0).is_some() {}
        for clip in old.clips() {
            let mut clip = clip.clone();
            if (volume - 1.0).abs() < 1e-6 {
                clip.properties.remove(VOLUME);
            } else {
                clip.properties
                    .set(VOLUME, f64::from(volume.clamp(0.0, 2.0)));
            }
            changed.insert(clip);
        }
        out.tracks[track] = changed;
    }
    out
}

/// One frame of the timeline's sound from `frame` on (stereo at
/// [`MIX_RATE`]), heard while the playhead is dragged (Audio scrubbing);
/// `None` when nothing sounds there.
#[must_use]
pub fn scrub(arena: &Arena, sequence: &Sequence, frame: u32) -> Option<sue_core::PCMFloat1D> {
    let per_frame = (f64::from(MIX_RATE) / fps(sequence).max(1.0)).round() as usize;
    let from = (Time::from_frames(i64::from(frame), sequence.rate)
        .seconds()
        .max(0.0)
        * f64::from(MIX_RATE)) as usize;
    // Only this frame's stretch is mixed: a drag asks for many.
    let slice = mixed(arena, sequence, from, Some(per_frame))?;
    if slice.iter().all(|sample| *sample == 0.0) {
        return None;
    }
    sue_core::PCMFloat1D::new(MIX_RATE, 2, slice).ok()
}

/// The name a new animation folder of `picture` takes: `Folder` and the
/// next number, counting every layer folder, as Clip Studio Paint names
/// it.
#[must_use]
pub fn folder_name(arena: &Arena, picture: EntityId) -> String {
    let count = crate::doc::layers(arena, picture)
        .iter()
        .filter(|info| crate::doc::is_folder(arena, info.id))
        .count();
    tr!("folder", value = count + 1)
}

/// `sequence` with a new animation folder named `name`.
#[must_use]
pub fn with_folder(sequence: &Sequence, name: &str) -> Sequence {
    let mut out = sequence.clone();
    out.tracks.push(Track::new(name, CELS));
    out
}

/// The edit that gives `picture` a timeline of `length` frames at `fps`
/// with one animation folder, a layer folder on top of its layers.
#[must_use]
pub fn new_timeline(arena: &Arena, picture: EntityId, fps: u32, length: u32) -> Edit {
    let name = folder_name(arena, picture);
    let (spawn, folder) = spawn_folder(&name, crate::doc::key_above(arena, picture, None), picture);
    let sequence = with_linked_folder(
        &Sequence::new(Rate::new(fps.max(1), 1), MIX_RATE),
        &name,
        folder,
    );
    Edit::new(tr!("new-timeline"))
        .then(spawn)
        .then(SetExtension::set(picture, sequence))
        .then(SetProperty::new(picture, LENGTH, i64::from(length.max(1))))
}

/// The edit that brings `frames` (a movie's) into `picture` as cels of a
/// new animation folder named `name`, one frame each from the start, at
/// `fps` when the picture has no timeline yet (File, Import, Movie). Each
/// frame is made to fit the canvas. Returns the folder's track too.
///
/// # Errors
/// If there are no frames or the picture has no size.
pub fn import_frames(
    arena: &Arena,
    picture: EntityId,
    below: Option<EntityId>,
    name: &str,
    frames: &[sue_core::RasterTile2D],
    fps: f64,
) -> Result<(Edit, usize), String> {
    let cels = frames
        .iter()
        .enumerate()
        .map(|(index, frame)| (format!("{name} {}", index + 1), frame.clone()))
        .collect();
    import_cels(
        arena,
        picture,
        below,
        name,
        cels,
        fps,
        &tr!("import-movie", name = name),
    )
}

/// The edit, called `label`, that brings `pictures` (each with the name
/// its cel gets) into `picture` as cels of a new animation folder named
/// `name`, one frame each from the start, at `fps` when the picture has
/// no timeline yet. Each picture is made to fit the canvas. Returns the
/// folder's track too.
///
/// # Errors
/// If there are no pictures or the picture has no size.
pub fn import_cels(
    arena: &Arena,
    picture: EntityId,
    below: Option<EntityId>,
    name: &str,
    pictures: Vec<(String, sue_core::RasterTile2D)>,
    fps: f64,
    label: &str,
) -> Result<(Edit, usize), String> {
    if pictures.is_empty() {
        return Err(tr!("the-movie-has-no-frames"));
    }
    let size = arena
        .get_by_id(picture)
        .ok()
        .and_then(sue_model::picture::size)
        .ok_or(tr!("the-picture-has-no-size"))?;
    let cels: Vec<(String, sue_core::RasterTile2D)> = pictures
        .into_iter()
        .filter_map(|(cel, frame)| {
            let tile = if [frame.width(), frame.height()] == size {
                frame
            } else {
                crate::doc::fitted(&frame, size)?
            };
            Some((cel, tile))
        })
        .collect();
    let count = cels.len() as u32;
    // The frames, then their animation folder right above them.
    let below = outside_animation(arena, below);
    let folder_key = crate::doc::keys_above(arena, picture, below, cels.len() + 1).pop();
    let (spawns, ids) = crate::doc::add_layers_pixels(arena, picture, below, cels)?;
    let (sequence, length) = match timeline(arena, picture) {
        Some(sequence) => (sequence.clone(), length(arena, picture).max(count)),
        None => (
            Sequence::new(Rate::new(fps.round().clamp(1.0, 120.0) as u32, 1), MIX_RATE),
            count,
        ),
    };
    let (folder_spawn, folder) = spawn_folder(name, folder_key.unwrap_or_default(), picture);
    let mut sequence = with_linked_folder(&sequence, name, folder);
    let track = sequence.tracks.len() - 1;
    for (frame, cel) in ids.iter().enumerate() {
        sequence = assign(&sequence, track, frame as u32, Some(*cel), picture, length);
    }
    let mut edit = Edit::new(label);
    for spawn in spawns {
        edit = edit.then(spawn);
    }
    edit = edit.then(folder_spawn);
    for cel in &ids {
        edit = edit.then(Relate::new(Relation::new(folder, MEMBER, *cel)));
    }
    let edit = edit
        .then(SetExtension::set(picture, sequence))
        .then(SetProperty::new(picture, LENGTH, i64::from(length)));
    Ok((edit, track))
}

/// What a folder shows at each frame, as an exposure sheet writes it:
/// the cel a key starts (`Some(Some(cel))`), a blank key (`Some(None)`),
/// or `None` where the frame holds what came before.
#[must_use]
pub fn sheet(track: &Track, rate: Rate, length: u32) -> Vec<Option<Option<EntityId>>> {
    let mut out = vec![None; length as usize];
    for (frame, cel) in keys(track, rate) {
        if let Some(slot) = out.get_mut(frame as usize) {
            *slot = Some(cel);
        }
    }
    out
}

/// The exposure sheet as CSV: a header of `Frame` and the folders' names,
/// then a row a frame with each folder's cel name where a key starts, `x`
/// for a blank key and nothing where the frame holds.
#[must_use]
pub fn sheet_csv(sequence: &Sequence, length: u32, name: impl Fn(EntityId) -> String) -> String {
    let quote = |text: &str| {
        if text.contains([',', '"', '\n']) {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text.to_owned()
        }
    };
    let folders = folders(sequence);
    let columns: Vec<Vec<Option<Option<EntityId>>>> = folders
        .iter()
        .map(|track| sheet(&sequence.tracks[*track], sequence.rate, length))
        .collect();
    let mut out = String::from("Frame");
    for track in &folders {
        out.push(',');
        out.push_str(&quote(&sequence.tracks[*track].name));
    }
    out.push('\n');
    for frame in 0..length as usize {
        out.push_str(&(frame + 1).to_string());
        for column in &columns {
            out.push(',');
            match column[frame] {
                Some(Some(cel)) => out.push_str(&quote(&name(cel))),
                Some(None) => out.push('x'),
                None => {}
            }
        }
        out.push('\n');
    }
    out
}

/// `sequence` with its folders' keys read from an exposure sheet's CSV
/// (as [`sheet_csv`] writes it): each folder named in the header takes the
/// keys of its column, a cel found by its track and name through `cel`,
/// `x` a blank;
/// folders the sheet does not name keep theirs. Answers the timeline and
/// its length (the sheet's rows, if more).
#[must_use]
pub fn from_sheet_csv(
    sequence: &Sequence,
    length: u32,
    text: &str,
    blank_source: EntityId,
    cel: impl Fn(usize, &str) -> Option<EntityId>,
) -> (Sequence, u32) {
    let rows: Vec<Vec<String>> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(csv_fields)
        .collect();
    let Some((header, rows)) = rows.split_first() else {
        return (sequence.clone(), length);
    };
    let length = length.max(rows.len() as u32);
    let mut out = sequence.clone();
    for (column, name) in header.iter().enumerate().skip(1) {
        let Some(track) = folders(&out)
            .into_iter()
            .find(|track| out.tracks[*track].name == *name)
        else {
            continue;
        };
        // The folder's keys, all from the sheet.
        for (frame, _) in keys(&out.tracks[track], out.rate) {
            out = unassign(&out, track, frame, length);
        }
        for (frame, row) in rows.iter().enumerate() {
            let value = row.get(column).map_or("", |value| value.trim());
            if value.is_empty() {
                continue;
            }
            let shown = if value.eq_ignore_ascii_case("x") {
                None
            } else {
                match cel(track, value) {
                    Some(found) => Some(found),
                    None => continue,
                }
            };
            out = assign(&out, track, frame as u32, shown, blank_source, length);
        }
    }
    (out, length)
}

/// One CSV line's fields, quotes taken off.
fn csv_fields(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                if let Some(field) = fields.last_mut() {
                    field.push('"');
                }
            }
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(String::new()),
            _ => {
                if let Some(field) = fields.last_mut() {
                    field.push(ch);
                }
            }
        }
    }
    fields
}

/// The edit that sets `picture`'s timeline to `sequence`.
#[must_use]
pub fn set(picture: EntityId, sequence: Sequence, label: &str) -> Edit {
    Edit::new(label).then(SetExtension::set(picture, sequence))
}

// ----- Animation folders in the layer stack --------------------------------------
//
// As in Clip Studio Paint, an animation folder is a layer folder of the
// picture (a `sue.folder` flagged [`ANIMATION`]) and its cels are the
// layers in it, by the same membership every layer folder uses
// ([`crate::doc::MEMBER`]). Its timeline track names the folder by id
// ([`TRACK_FOLDER`]). Projects saved before this (Sue 0.0.74) have tracks
// without a folder and cels loose in the stack.

/// A layer folder that is an animation folder (`Bool`).
pub const ANIMATION: &str = "folder.animation";
/// The animation folder a timeline track stands for (a track property
/// linking the folder entity).
pub const TRACK_FOLDER: &str = "anim.folder";

/// `true` if `id` is an animation folder.
#[must_use]
pub fn is_animation_folder(arena: &Arena, id: EntityId) -> bool {
    crate::doc::is_folder(arena, id)
        && arena
            .get_by_id(id)
            .ok()
            .and_then(|entity| entity.property(ANIMATION))
            .and_then(Value::as_bool)
            .unwrap_or(false)
}

/// The animation folder `track` stands for, if it names one.
#[must_use]
pub fn track_folder(track: &Track) -> Option<EntityId> {
    track
        .properties
        .get(TRACK_FOLDER)
        .and_then(Value::as_entity)
}

/// The track of `sequence` that stands for the animation folder `folder`.
#[must_use]
pub fn track_of(sequence: &Sequence, folder: EntityId) -> Option<usize> {
    folders(sequence)
        .into_iter()
        .find(|index| track_folder(&sequence.tracks[*index]) == Some(folder))
}

/// The animation folder `layer` is a cel of: the folder it is right in.
#[must_use]
pub fn cel_folder(arena: &Arena, layer: EntityId) -> Option<EntityId> {
    crate::doc::folder_of(arena, layer).filter(|folder| is_animation_folder(arena, *folder))
}

/// The cels of the animation folder `folder`: the layers right in it,
/// folders too (a folder cel), bottom first.
#[must_use]
pub fn cels(arena: &Arena, picture: EntityId, folder: EntityId) -> Vec<EntityId> {
    crate::doc::layers(arena, picture)
        .into_iter()
        .map(|info| info.id)
        .filter(|id| crate::doc::folder_of(arena, *id) == Some(folder))
        .collect()
}

/// The track that follows `layer`: the one of the animation folder it is
/// or it is a cel of.
#[must_use]
pub fn track_for_layer(arena: &Arena, sequence: &Sequence, layer: EntityId) -> Option<usize> {
    let folder = if is_animation_folder(arena, layer) {
        layer
    } else {
        cel_folder(arena, layer)?
    };
    track_of(sequence, folder)
}

/// `true` if track `track` may show `layer`: a track of an animation
/// folder shows only that folder's cels; a track without one (an older
/// project's) shows any layer.
#[must_use]
pub fn may_show(arena: &Arena, sequence: &Sequence, track: usize, layer: EntityId) -> bool {
    match sequence.tracks.get(track).and_then(track_folder) {
        Some(folder) => cel_folder(arena, layer) == Some(folder),
        None => true,
    }
}

/// The name a track shows: its folder's name, or its own.
#[must_use]
pub fn track_name(arena: &Arena, track: &Track) -> String {
    track_folder(track)
        .and_then(|folder| arena.get_by_id(folder).ok())
        .map_or_else(|| track.name.clone(), |entity| entity.name().to_owned())
}

/// `sequence` with each folder track named as its folder is now (the
/// exposure sheet's columns).
#[must_use]
pub fn named(arena: &Arena, sequence: &Sequence) -> Sequence {
    let mut out = sequence.clone();
    for index in folders(sequence) {
        out.tracks[index].name = track_name(arena, &sequence.tracks[index]);
    }
    out
}

/// `sequence` with a new animation folder track named `name` standing for
/// the folder `folder`.
#[must_use]
pub fn with_linked_folder(sequence: &Sequence, name: &str, folder: EntityId) -> Sequence {
    let mut out = with_folder(sequence, name);
    if let Some(track) = out.tracks.last_mut() {
        track.properties.set(TRACK_FOLDER, Value::Entity(folder));
    }
    out
}

/// A new animation folder entity named `name` at `order` in `picture`'s
/// stack, open, and its id.
fn spawn_folder(name: &str, order: OrderKey, picture: EntityId) -> (SpawnEntity, EntityId) {
    let folder = Entity::empty(name, sue_model::class::FOLDER)
        .with_property(crate::doc::OPEN, true)
        .with_property(ANIMATION, true);
    let id = folder.id();
    (
        SpawnEntity::new(folder).with_relation(Relation::new(picture, CHILD, id).ordered(order)),
        id,
    )
}

/// `layer`, or the outermost animation folder around it when it is in
/// one: where a new folder or layer goes above, so it never lands among a
/// folder's cels.
#[must_use]
pub fn outside_animation(arena: &Arena, layer: Option<EntityId>) -> Option<EntityId> {
    let layer = layer?;
    Some(
        crate::doc::folders_around(arena, layer)
            .into_iter()
            .rev()
            .find(|folder| is_animation_folder(arena, *folder))
            .unwrap_or(layer),
    )
}

/// The edit that makes a new animation folder in `picture` right above
/// `near` (above the animation folder `near` is in, if any; on top when
/// `None`) with its timeline track, giving the picture a timeline first if
/// it has none. Returns the folder and its track.
#[must_use]
pub fn add_folder(
    arena: &Arena,
    picture: EntityId,
    near: Option<EntityId>,
) -> (Edit, EntityId, usize) {
    let (sequence, new) = match timeline(arena, picture) {
        Some(sequence) => (sequence.clone(), false),
        None => (Sequence::new(Rate::new(24, 1), MIX_RATE), true),
    };
    let name = folder_name(arena, picture);
    let order = crate::doc::key_above(arena, picture, outside_animation(arena, near));
    let (spawn, folder) = spawn_folder(&name, order, picture);
    let sequence = with_linked_folder(&sequence, &name, folder);
    let track = sequence.tracks.len() - 1;
    let mut edit = Edit::new(tr!("new-animation-folder"))
        .then(spawn)
        .then(SetExtension::set(picture, sequence));
    if new {
        edit = edit.then(SetProperty::new(picture, LENGTH, 24_i64));
    }
    (edit, folder, track)
}

/// The edit that puts `layer` in `folder` (`None`: in no folder), as
/// [`crate::doc::set_folder`] does; a cel leaving its animation folder
/// leaves that folder's timeline too (its keys there go blank).
#[must_use]
pub fn set_folder(arena: &Arena, layer: EntityId, folder: Option<EntityId>) -> Option<Edit> {
    let mut edit = crate::doc::set_folder(arena, layer, folder)?;
    let leaving = cel_folder(arena, layer).filter(|from| Some(*from) != folder);
    if let Some(from) = leaving
        && let Some(picture) = arena.relations().parent(layer, CHILD)
        && let Some(sequence) = timeline(arena, picture)
        && let Some(track) = track_of(sequence, from)
    {
        let length = length(arena, picture);
        let mut out = sequence.clone();
        for (frame, cel) in keys(&sequence.tracks[track], sequence.rate) {
            if cel == Some(layer) {
                out = assign(&out, track, frame, None, picture, length);
            }
        }
        if out != *sequence {
            edit = edit.then(SetExtension::set(picture, out));
        }
    }
    Some(edit)
}

/// Where a layer dropped on a row of the Layer palette goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPlace {
    /// Right above the row's layer (or folder), in the folder it is in.
    Above,
    /// Right below the row's layer, in the folder it is in.
    Below,
    /// Into the row's folder, as its top layer.
    Into,
}

/// The edit that drops `layer` (a folder with everything in it) onto the
/// Layer palette's row of `onto`: into a folder as its top layer, or
/// right above a layer, in that layer's folder. A cel dropped out of its
/// animation folder leaves its timeline ([`set_folder`]). `None` when it
/// would not move, or a folder would go inside itself.
#[must_use]
pub fn drop_layer(
    arena: &Arena,
    picture: EntityId,
    layer: EntityId,
    onto: EntityId,
) -> Option<Edit> {
    let place = if crate::doc::is_folder(arena, onto) {
        DropPlace::Into
    } else {
        DropPlace::Above
    };
    drop_layer_at(arena, picture, layer, onto, place)
}

/// [`drop_layer`] with the place said: right above or right below the
/// row of `onto` (in the folder `onto` is in), or into it when it is a
/// folder (`Into` a layer is `Above` it, and `Below` a folder `Into`
/// it: under a folder's row come its layers).
#[must_use]
pub fn drop_layer_at(
    arena: &Arena,
    picture: EntityId,
    layer: EntityId,
    onto: EntityId,
    place: DropPlace,
) -> Option<Edit> {
    if layer == onto || crate::doc::folders_around(arena, onto).contains(&layer) {
        return None;
    }
    let stack: Vec<EntityId> = crate::doc::layers(arena, picture)
        .into_iter()
        .map(|info| info.id)
        .collect();
    let block: Vec<EntityId> = if crate::doc::is_folder(arena, layer) {
        let members = crate::doc::members(arena, picture, layer);
        stack
            .iter()
            .copied()
            .filter(|id| *id == layer || members.contains(id))
            .collect()
    } else {
        vec![layer]
    };
    // What is right under the row now, the moved layers aside.
    let under = || {
        let rest: Vec<EntityId> = stack
            .iter()
            .copied()
            .filter(|id| !block.contains(id))
            .collect();
        let at = rest.iter().position(|id| *id == onto)?;
        Some(at.checked_sub(1).map(|below| rest[below]))
    };
    let (low, folder) = match (place, crate::doc::is_folder(arena, onto)) {
        // Right under the folder, above whatever is under it now.
        (DropPlace::Into | DropPlace::Below, true) => (under()?, Some(onto)),
        (DropPlace::Below, false) => (under()?, crate::doc::folder_of(arena, onto)),
        (DropPlace::Above, _) | (DropPlace::Into, false) => {
            (Some(onto), crate::doc::folder_of(arena, onto))
        }
    };
    // Already there: nothing to undo.
    let top = block.last().copied();
    let at = stack
        .iter()
        .position(|id| Some(*id) == block.first().copied());
    let stays = match low {
        Some(low) => {
            at.and_then(|at| at.checked_sub(1))
                .map(|below| stack[below])
                == Some(low)
        }
        None => at == Some(0),
    } && top == Some(layer);
    let moved = if stays {
        None
    } else {
        crate::doc::move_block(arena, picture, &block, low)
    };
    let joined = set_folder(arena, layer, folder);
    if moved.is_none() && joined.is_none() {
        return None;
    }
    let mut edit = Edit::new(tr!("move-layer"));
    for step in [moved, joined].into_iter().flatten() {
        edit = edit.then(step);
    }
    Some(edit)
}

/// The edit that removes the layer folder `folder` and every layer in it
/// and, for an animation folder, its timeline track.
#[must_use]
pub fn delete_folder(arena: &Arena, picture: EntityId, folder: EntityId) -> Edit {
    let mut edit = crate::doc::delete_folder(arena, picture, folder);
    if let Some(sequence) = timeline(arena, picture) {
        // Every track standing for the folder or a layer in it goes too
        // (a cel track, a camera track, a layer track).
        let mut gone = crate::doc::members(arena, picture, folder);
        gone.push(folder);
        let mut out = sequence.clone();
        out.tracks.retain(|track| {
            let stands_for = setup::track_layer(track).or_else(|| {
                (track.kind == CELS || track.kind == setup::CAMERA)
                    .then(|| track_folder(track))
                    .flatten()
            });
            stands_for.is_none_or(|id| !gone.contains(&id))
        });
        if out != *sequence {
            edit = edit.then(SetExtension::set(picture, out));
        }
    }
    edit
}

/// How the layers look at `frame`, as [`view`] has it, with every cel of
/// an animation folder that its track does not show at `frame` hidden too
/// (a cel put in a folder but never shown on the timeline).
#[must_use]
pub fn view_in(
    arena: &Arena,
    picture: EntityId,
    sequence: &Sequence,
    frame: u32,
    onion: Option<&Onion>,
) -> FrameView {
    let mut out = view(sequence, frame, onion);
    for index in folders(sequence) {
        let track = &sequence.tracks[index];
        let Some(folder) = track_folder(track) else {
            continue;
        };
        let now = cel_at(track, sequence.rate, frame);
        out.hidden.extend(
            cels(arena, picture, folder)
                .into_iter()
                .filter(|cel| Some(*cel) != now),
        );
    }
    cels::whole_folders(arena, picture, out)
}

#[cfg(test)]
#[path = "run_animation_timeline_check_behavior.rs"]
mod tests;
