//! Light tables: the layers a cel, or the whole picture, shows to trace
//! from. Each table is a list kept in the properties of its owner (a cel's
//! layer, or the document for the general table), in the order the layers
//! were registered. Delete this folder to remove it.

use std::collections::BTreeMap;

use sue_core::txn::{Batch, SetProperty};
use sue_core::{
    Document, EntityId, Layer, Properties, ReversibleTransaction, TxnError, Value,
};

/// An edit of a light table, undone as one step.
pub type Edit = Batch<Document>;

/// The property of a cel's layer that holds its light table.
pub const LIGHT_TABLE: &str = "sue.paint.light_table";
/// The property of the document that holds the general light table, shown
/// on every cel.
pub const GENERAL_LIGHT_TABLE: &str = "sue.paint.light_table.general";
/// The key of an entry that names its layer.
const ENTRY_LAYER: &str = "layer";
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
pub fn place_of(layer: &Layer) -> [f32; 3] {
    let place = Place::of(layer);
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
    /// The place `layer` has on light tables.
    #[must_use]
    pub fn of(layer: &Layer) -> Self {
        Self::parse(
            layer
                .properties
                .get(PLACE)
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

/// The color a light table tints its layers in Color mode.
pub const LIGHT_TABLE_TINT: [f32; 3] = [0.25, 0.45, 1.0];

/// Whether an entry of a light table shows (`Bool`, in its entry).
pub const ENTRY_SHOWN: &str = "light_table.shown";
/// How strongly an entry shows, 0 to 1, times the table's own opacity
/// (`Float`, in its entry).
pub const ENTRY_OPACITY: &str = "light_table.opacity";
/// An entry's color mode by its stable name ([`EntryMode::name`],
/// `Text`, in its entry).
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

/// A layer's own settings on one light table, kept in its entry so the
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

/// The properties holding `from`'s table (`None` is the general table),
/// and the key it is under.
fn owner(document: &Document, from: Option<EntityId>) -> Option<(&Properties, &'static str)> {
    match from {
        Some(cel) => Some((&document.layer(cel)?.properties, LIGHT_TABLE)),
        None => Some((&document.properties, GENERAL_LIGHT_TABLE)),
    }
}

fn entries(document: &Document, from: Option<EntityId>) -> &[Value] {
    match owner(document, from).and_then(|(properties, key)| properties.get(key)) {
        Some(Value::List(list)) => list,
        _ => &[],
    }
}

fn layer_of(value: &Value) -> Option<EntityId> {
    match value {
        Value::Map(map) => match map.get(ENTRY_LAYER) {
            Some(Value::Entity(id)) => Some(*id),
            _ => None,
        },
        _ => None,
    }
}

fn settings_of(value: &Value) -> LightEntry {
    let Value::Map(map) = value else {
        return LightEntry::default();
    };
    LightEntry {
        shown: map
            .get(ENTRY_SHOWN)
            .and_then(Value::as_bool)
            .unwrap_or(true),
        opacity: map
            .get(ENTRY_OPACITY)
            .and_then(Value::as_f64)
            .map_or(1.0, |opacity| opacity.clamp(0.0, 1.0) as f32),
        mode: map
            .get(ENTRY_MODE)
            .and_then(Value::as_str)
            .map(EntryMode::from_name)
            .unwrap_or_default(),
    }
}

fn record(layer: EntityId, entry: LightEntry) -> Value {
    Value::Map(BTreeMap::from([
        (ENTRY_LAYER.to_owned(), Value::Entity(layer)),
        (ENTRY_SHOWN.to_owned(), Value::Bool(entry.shown)),
        (
            ENTRY_OPACITY.to_owned(),
            Value::Float(f64::from(entry.opacity.clamp(0.0, 1.0))),
        ),
        (
            ENTRY_MODE.to_owned(),
            Value::Text(entry.mode.name().to_owned()),
        ),
    ]))
}

/// One change of a table.
#[derive(Debug)]
enum Change {
    Add(EntityId),
    Remove(Vec<EntityId>),
    Reverse,
    Set(EntityId, LightEntry),
}

/// A change of `from`'s table, keeping the list it replaced for undo.
#[derive(Debug)]
struct ChangeTable {
    from: Option<EntityId>,
    change: Change,
    before: Option<Value>,
}

impl ChangeTable {
    fn write(&self, document: &mut Document, value: Option<Value>) -> Result<(), TxnError> {
        let (properties, key) = match self.from {
            Some(cel) => (
                &mut document
                    .layer_mut(cel)
                    .ok_or_else(|| TxnError::new("no such cel"))?
                    .properties,
                LIGHT_TABLE,
            ),
            None => (&mut document.properties, GENERAL_LIGHT_TABLE),
        };
        match value {
            Some(value) => properties.set(key, value),
            None => properties.remove(key),
        };
        Ok(())
    }
}

impl ReversibleTransaction<Document> for ChangeTable {
    fn label(&self) -> String {
        "Change light table".to_owned()
    }

    fn apply(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.before = owner(document, self.from)
            .and_then(|(properties, key)| properties.get(key))
            .cloned();
        let mut list = entries(document, self.from).to_vec();
        match &self.change {
            Change::Add(layer) => {
                if !list.iter().any(|value| layer_of(value) == Some(*layer)) {
                    list.push(record(*layer, LightEntry::default()));
                }
            }
            Change::Remove(layers) => {
                list.retain(|value| layer_of(value).is_none_or(|id| !layers.contains(&id)));
            }
            Change::Reverse => list.reverse(),
            Change::Set(layer, entry) => {
                for value in &mut list {
                    if layer_of(value) == Some(*layer) {
                        *value = record(*layer, *entry);
                    }
                }
            }
        }
        let value = (!list.is_empty()).then_some(Value::List(list));
        self.write(document, value)
    }

    fn revert(&mut self, document: &mut Document) -> Result<(), TxnError> {
        self.write(document, self.before.clone())
    }
}

fn edit(label: String, from: Option<EntityId>, change: Change) -> Edit {
    Edit::new(label).then(ChangeTable {
        from,
        change,
        before: None,
    })
}

/// The layers on `from`'s table (`None` is the general table), in the
/// order they were registered.
#[must_use]
pub fn light_table(document: &Document, from: Option<EntityId>) -> Vec<EntityId> {
    entries(document, from).iter().filter_map(layer_of).collect()
}

/// The settings of `layer` on `from`'s table; a new entry's when it is
/// not on it.
#[must_use]
pub fn entry(document: &Document, from: Option<EntityId>, layer: EntityId) -> LightEntry {
    entries(document, from)
        .iter()
        .find(|value| layer_of(value) == Some(layer))
        .map(settings_of)
        .unwrap_or_default()
}

/// The edit that puts `layer` on `from`'s table.
#[must_use]
pub fn register(from: Option<EntityId>, layer: EntityId) -> Edit {
    edit(tr!("register-to-light-table"), from, Change::Add(layer))
}

/// The edit that takes `layers` off `from`'s table.
#[must_use]
pub fn deregister(from: Option<EntityId>, layers: &[EntityId]) -> Edit {
    edit(
        tr!("deregister-from-light-table"),
        from,
        Change::Remove(layers.to_vec()),
    )
}

/// The edit that turns `from`'s table upside down.
#[must_use]
pub fn reversed(from: Option<EntityId>) -> Edit {
    edit(
        tr!("reverse-layers-vertically-light-table"),
        from,
        Change::Reverse,
    )
}

/// The edit that gives `layer` the settings `entry` on `from`'s table;
/// `None` when it is not on that table or already has them.
#[must_use]
pub fn set_entry(
    document: &Document,
    from: Option<EntityId>,
    layer: EntityId,
    entry: LightEntry,
) -> Option<Edit> {
    if !light_table(document, from).contains(&layer) {
        return None;
    }
    let before = self::entry(document, from, layer);
    if before == entry {
        return None;
    }
    let name = if before.shown == entry.shown {
        tr!("light-table-entry-settings")
    } else {
        tr!("show-or-hide-on-light-table")
    };
    Some(edit(name, from, Change::Set(layer, entry)))
}

/// The edit that puts `layers` back where they are on their own (Reset
/// position of layers on light table).
#[must_use]
pub fn reset_places(document: &Document, layers: &[EntityId]) -> Edit {
    layers
        .iter()
        .filter(|id| {
            document
                .layer(**id)
                .is_some_and(|layer| !Place::of(layer).is_still())
        })
        .fold(
            Edit::new(tr!("reset-position-layers-light-table")),
            |edit, id| edit.then(SetProperty::new(*id, PLACE, place_text([0.0; 3]))),
        )
}

/// `layers` as a light table on a `size` canvas shows them, each with
/// the settings of a new entry (shown whole, in the table's color mode).
#[must_use]
pub fn traced(document: &Document, layers: &[EntityId], size: [u32; 2]) -> Vec<Traced> {
    layers
        .iter()
        .filter_map(|id| traced_one(document, *id, LightEntry::default(), size))
        .collect()
}

/// The layers on `from`'s table as it shows them on a `size` canvas: an
/// entry whose eye is off is left out.
#[must_use]
pub fn traced_on(document: &Document, from: Option<EntityId>, size: [u32; 2]) -> Vec<Traced> {
    entries(document, from)
        .iter()
        .filter_map(|value| {
            let settings = settings_of(value);
            settings
                .shown
                .then(|| traced_one(document, layer_of(value)?, settings, size))
                .flatten()
        })
        .collect()
}

fn traced_one(
    document: &Document,
    id: EntityId,
    entry: LightEntry,
    size: [u32; 2],
) -> Option<Traced> {
    let layer = document.layer(id)?;
    Some(Traced {
        layer: id,
        place: Place::of(layer).map(size),
        only: layer.properties.get(ONLY).and_then(Value::as_bool) == Some(true),
        opacity: entry.opacity,
        mode: entry.mode,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sue_core::{LayerContent, UndoStack};

    #[test]
    fn a_table_is_registered_reordered_and_undone() {
        let layers: Vec<Layer> = ["cel", "a", "b"]
            .map(|name| Layer::new(name, LayerContent::Paper))
            .into();
        let [cel, a, b] = [layers[0].id, layers[1].id, layers[2].id];
        let mut document = Document {
            layers,
            ..Document::default()
        };
        let mut undo = UndoStack::new();
        for from in [Some(cel), None] {
            undo.apply(&mut document, register(from, a)).unwrap();
            undo.apply(&mut document, register(from, b)).unwrap();
            undo.apply(&mut document, reversed(from)).unwrap();
            assert_eq!(light_table(&document, from), [b, a]);
            undo.apply(&mut document, deregister(from, &[a, b])).unwrap();
            assert!(light_table(&document, from).is_empty());
            undo.undo(&mut document).unwrap();
            assert_eq!(light_table(&document, from), [b, a]);
        }
    }
}
