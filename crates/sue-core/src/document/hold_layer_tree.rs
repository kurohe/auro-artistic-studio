//! A document that owns its layers as a typed tree: folders own their
//! layers, and each layer owns its pixels and its mask.

use crate::{EntityId, Properties, RasterTile2D, StringBuffer, VectorSpline2D};

/// What a layer holds.
#[derive(Clone, Debug, PartialEq)]
pub enum LayerContent {
    /// Painted pixels.
    Raster(RasterTile2D),
    /// Vector lines.
    Vector(VectorSpline2D),
    /// Typed text.
    Text(StringBuffer),
    /// One color over the whole picture, held in the layer's properties.
    Paper,
    /// Layers inside a folder, bottom first.
    Folder(Vec<Layer>),
}

/// Pixels a selection layer took, kept so they can be given back.
#[derive(Clone, Debug, PartialEq)]
pub struct Absorbed {
    /// The layer they came from (the selection layer itself for its shape).
    pub from: EntityId,
    /// Left edge in that layer's raster.
    pub x: u32,
    /// Top edge in that layer's raster.
    pub y: u32,
    /// What was taken.
    pub pixels: RasterTile2D,
}

/// One layer of a document.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// Names the layer for selection and undo.
    pub id: EntityId,
    /// The name shown in the Layer palette.
    pub name: String,
    /// Opacity, blend mode and the other settings.
    pub properties: Properties,
    /// What the layer holds.
    pub content: LayerContent,
    /// The layer's mask, if it has one.
    pub mask: Option<RasterTile2D>,
    /// What the layer keeps of the layers it took from, as a selection
    /// layer.
    pub absorbed: Vec<Absorbed>,
}

impl Layer {
    /// A layer named `name` holding `content`, with a fresh id.
    #[must_use]
    pub fn new(name: impl Into<String>, content: LayerContent) -> Self {
        Self {
            id: EntityId::new(),
            name: name.into(),
            properties: Properties::default(),
            content,
            mask: None,
            absorbed: Vec::new(),
        }
    }
}

/// A picture's layers, bottom first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    /// The picture's settings, such as its size.
    pub properties: Properties,
    /// The layers not inside any folder.
    pub layers: Vec<Layer>,
}

impl Document {
    /// The layer `id`, at any depth.
    #[must_use]
    pub fn layer(&self, id: EntityId) -> Option<&Layer> {
        find(&self.layers, id)
    }

    /// The layer `id`, to change it.
    pub fn layer_mut(&mut self, id: EntityId) -> Option<&mut Layer> {
        find_mut(&mut self.layers, id)
    }

    /// The layers of the folder `parent`, or the top level with no parent.
    pub fn children_mut(&mut self, parent: Option<EntityId>) -> Option<&mut Vec<Layer>> {
        let Some(id) = parent else {
            return Some(&mut self.layers);
        };
        match &mut self.layer_mut(id)?.content {
            LayerContent::Folder(inside) => Some(inside),
            _ => None,
        }
    }

    /// The folder holding the layer `id` and its place in it.
    #[must_use]
    pub fn position(&self, id: EntityId) -> Option<(Option<EntityId>, usize)> {
        position_in(&self.layers, None, id)
    }

    /// Takes the layer `id` out of the tree, with everything inside it.
    pub fn remove(&mut self, id: EntityId) -> Option<Layer> {
        remove_from(&mut self.layers, id)
    }
}

fn find(layers: &[Layer], id: EntityId) -> Option<&Layer> {
    for layer in layers {
        if layer.id == id {
            return Some(layer);
        }
        if let LayerContent::Folder(inside) = &layer.content
            && let Some(found) = find(inside, id)
        {
            return Some(found);
        }
    }
    None
}

fn find_mut(layers: &mut [Layer], id: EntityId) -> Option<&mut Layer> {
    for layer in layers {
        if layer.id == id {
            return Some(layer);
        }
        if let LayerContent::Folder(inside) = &mut layer.content
            && let Some(found) = find_mut(inside, id)
        {
            return Some(found);
        }
    }
    None
}

fn position_in(
    layers: &[Layer],
    parent: Option<EntityId>,
    id: EntityId,
) -> Option<(Option<EntityId>, usize)> {
    for (index, layer) in layers.iter().enumerate() {
        if layer.id == id {
            return Some((parent, index));
        }
        if let LayerContent::Folder(inside) = &layer.content
            && let Some(found) = position_in(inside, Some(layer.id), id)
        {
            return Some(found);
        }
    }
    None
}

fn remove_from(layers: &mut Vec<Layer>, id: EntityId) -> Option<Layer> {
    if let Some(at) = layers.iter().position(|layer| layer.id == id) {
        return Some(layers.remove(at));
    }
    for layer in layers {
        if let LayerContent::Folder(inside) = &mut layer.content
            && let Some(removed) = remove_from(inside, id)
        {
            return Some(removed);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_inside_a_folder_is_found_changed_and_removed() {
        let inner = Layer::new("inner", LayerContent::Folder(Vec::new()));
        let id = inner.id;
        let mut document = Document {
            layers: vec![Layer::new("outer", LayerContent::Folder(vec![inner]))],
            ..Document::default()
        };
        document.layer_mut(id).unwrap().name = "renamed".to_owned();
        assert_eq!(document.layer(id).unwrap().name, "renamed");
        assert_eq!(document.remove(id).unwrap().id, id);
        assert!(document.layer(id).is_none());
    }
}
