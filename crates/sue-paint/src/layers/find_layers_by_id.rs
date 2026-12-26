//! Finds a layer of a document by id and reads its name and settings.

use std::hash::{Hash, Hasher};

use sue_core::{CoreError, Document, EntityId, Layer, LayerContent, Value};

pub(crate) trait FindLayer {
    fn find_layer(&self, id: EntityId) -> Result<&Layer, CoreError>;
    fn find_layer_mut(&mut self, id: EntityId) -> Result<&mut Layer, CoreError>;
}

impl FindLayer for Document {
    fn find_layer(&self, id: EntityId) -> Result<&Layer, CoreError> {
        self.layer(id).ok_or(CoreError::UnknownId(id))
    }

    fn find_layer_mut(&mut self, id: EntityId) -> Result<&mut Layer, CoreError> {
        self.layer_mut(id).ok_or(CoreError::UnknownId(id))
    }
}

pub(crate) trait LayerFacts {
    fn name(&self) -> &str;
    fn property(&self, key: &str) -> Option<&Value>;
}

impl LayerFacts for Layer {
    fn name(&self) -> &str {
        &self.name
    }

    fn property(&self, key: &str) -> Option<&Value> {
        self.properties.get(key)
    }
}

/// A number that changes when the layer `id` looks different, for caches
/// of what was drawn from it. 0 for no such layer.
pub(crate) fn stamp_of(document: &Document, id: EntityId) -> u64 {
    document.layer(id).map_or(0, |layer| {
        let mut hasher = std::hash::DefaultHasher::new();
        hash_layer(layer, &mut hasher);
        hasher.finish()
    })
}

fn hash_layer(layer: &Layer, hasher: &mut std::hash::DefaultHasher) {
    layer.id.to_u128().hash(hasher);
    format!("{:?}", layer.properties).hash(hasher);
    match &layer.content {
        LayerContent::Raster(raster) => {
            (raster.width(), raster.height()).hash(hasher);
            raster.tile_revisions().hash(hasher);
        }
        LayerContent::Folder(inside) => {
            for layer in inside {
                hash_layer(layer, hasher);
            }
        }
        other => format!("{other:?}").hash(hasher),
    }
    if let Some(mask) = &layer.mask {
        mask.tile_revisions().hash(hasher);
    }
}

/// Where a dragged layer lands on the row it is let go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DropPlace {
    Above,
    Below,
    Into,
}
