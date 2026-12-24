//! Layer comps (Clip Studio Paint EX): named ways a picture's layers can
//! show, each layer's visibility, opacity and blend mode, kept on the
//! picture so one picture holds several versions (with and without the
//! background, day and night) and each can be shown again or exported.
//!
//! A picture keeps its comps as text in [`COMPS`]: one comp a line, its
//! name, a tab, then each layer as `id,visible,opacity,blend` apart by `;`.
//! Layers are named by their `EntityId`, so a comp still knows them after
//! they move; a layer deleted since is passed over, and a layer added
//! since stays as it is.
//!
//! Since 0.0.8 the text starts with the line [`VERSION_LINE`] (it holds no
//! tab, so older Sue passes over it). Comps kept without it were written
//! when a folder with no mode stored was listed as `normal` although it
//! lays its layers on Through; [`read`] takes such a folder's `normal` for
//! `through`, in memory only, so the file and the undo history stay as
//! they are.

use sue_core::txn::{Batch, SetProperty};
use sue_core::{Arena, EntityId, Value};
use sue_model::picture;

/// A picture's layer comps (`Text`).
pub const COMPS: &str = "picture.layer_comps";

/// The first line of comps kept by 0.0.8 and later.
pub const VERSION_LINE: &str = "sue.layer_comps 2";

type Edit = Batch<Arena>;

/// How one layer shows in a comp.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerState {
    /// The layer.
    pub layer: EntityId,
    /// It shows.
    pub visible: bool,
    /// 0 to 1.
    pub opacity: f32,
    /// Its blend mode's name.
    pub blend: String,
}

/// A layer comp: a name and how each layer shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Comp {
    /// What people call it.
    pub name: String,
    /// Every layer as it was when the comp was made or updated.
    pub states: Vec<LayerState>,
}

/// `picture`'s comps, in the order they were made. Comps kept before
/// [`VERSION_LINE`] existed read a folder with no mode stored as Through
/// (see the module docs).
#[must_use]
pub fn read(arena: &Arena, picture: EntityId) -> Vec<Comp> {
    let Some(text) = arena
        .get_by_id(picture)
        .ok()
        .and_then(|entity| entity.property(COMPS))
        .and_then(Value::as_str)
    else {
        return Vec::new();
    };
    let mut comps = decode(text);
    if text.lines().next() != Some(VERSION_LINE) {
        for state in comps.iter_mut().flat_map(|comp| comp.states.iter_mut()) {
            let unset = arena
                .get_by_id(state.layer)
                .is_ok_and(|entity| entity.property(picture::BLEND).is_none());
            if state.blend == "normal" && unset && crate::doc::is_folder(arena, state.layer) {
                "through".clone_into(&mut state.blend);
            }
        }
    }
    comps
}

/// The comps as text (see the module docs).
#[must_use]
pub fn encode(comps: &[Comp]) -> String {
    comps
        .iter()
        .map(|comp| {
            let name: String = comp
                .name
                .chars()
                .map(|ch| {
                    if matches!(ch, '\t' | '\n' | '\r') {
                        ' '
                    } else {
                        ch
                    }
                })
                .collect();
            let states: Vec<String> = comp
                .states
                .iter()
                .map(|state| {
                    format!(
                        "{},{},{},{}",
                        state.layer,
                        u8::from(state.visible),
                        state.opacity,
                        state.blend
                    )
                })
                .collect();
            format!("{name}\t{}", states.join(";"))
        })
        .fold(VERSION_LINE.to_owned(), |text, line| text + "\n" + &line)
}

/// The comps read back from [`encode`]; parts it cannot read are passed
/// over.
#[must_use]
pub fn decode(text: &str) -> Vec<Comp> {
    text.lines()
        .filter_map(|line| {
            let (name, states) = line.split_once('\t')?;
            let states = states
                .split(';')
                .filter_map(|state| {
                    let mut parts = state.split(',');
                    let layer = parts.next()?.trim().parse().ok()?;
                    let visible = parts.next()?.trim() == "1";
                    let opacity = parts.next()?.trim().parse().ok()?;
                    let blend = parts.next()?.trim().to_owned();
                    Some(LayerState {
                        layer,
                        visible,
                        opacity,
                        blend,
                    })
                })
                .collect();
            Some(Comp {
                name: name.to_owned(),
                states,
            })
        })
        .collect()
}

/// A comp named `name` of how `picture`'s layers show now.
#[must_use]
pub fn capture(arena: &Arena, picture: EntityId, name: &str) -> Comp {
    Comp {
        name: name.to_owned(),
        states: crate::doc::layers(arena, picture)
            .into_iter()
            .map(|info| LayerState {
                layer: info.id,
                visible: info.style.visible,
                opacity: info.style.opacity,
                blend: info.style.blend.name().to_owned(),
            })
            .collect(),
    }
}

/// The edit that shows `comp`: every layer it knows that still exists set
/// as it was, each property only where it differs.
#[must_use]
pub fn apply(arena: &Arena, picture: EntityId, comp: &Comp, label: &str) -> Edit {
    let now = crate::doc::layers(arena, picture);
    let mut edit = Edit::new(label);
    for state in &comp.states {
        let Some(info) = now.iter().find(|info| info.id == state.layer) else {
            continue;
        };
        if info.style.visible != state.visible {
            edit = edit.then(SetProperty::new(
                state.layer,
                picture::VISIBLE,
                state.visible,
            ));
        }
        if (info.style.opacity - state.opacity).abs() > 1e-4 {
            edit = edit.then(SetProperty::new(
                state.layer,
                picture::OPACITY,
                f64::from(state.opacity),
            ));
        }
        if info.style.blend.name() != state.blend {
            edit = edit.then(SetProperty::new(
                state.layer,
                picture::BLEND,
                state.blend.as_str(),
            ));
        }
    }
    edit
}

/// The edit that keeps `comps` on `picture`.
#[must_use]
pub fn store(picture: EntityId, comps: &[Comp], label: &str) -> Edit {
    Edit::new(label).then(SetProperty::new(picture, COMPS, encode(comps)))
}

#[cfg(test)]
#[path = "save_layer_comps_check_behavior.rs"]
mod tests;
