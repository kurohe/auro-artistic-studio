//! PARTDOC

use super::*;

/// The tree of a document's records (bottom first in each folder).
pub(super) fn tree(layers: &[PsdLayer]) -> Vec<Node<'_>> {
    let mut stack: Vec<Vec<Node<'_>>> = vec![Vec::new()];
    for layer in layers {
        match layer.kind {
            PsdKind::FolderEnd => stack.push(Vec::new()),
            PsdKind::FolderOpen { .. } => {
                let children = if stack.len() > 1 {
                    stack.pop().unwrap_or_default()
                } else {
                    Vec::new()
                };
                if let Some(parent) = stack.last_mut() {
                    parent.push(Node::Folder(layer, children));
                }
            }
            PsdKind::Pixels => {
                if let Some(parent) = stack.last_mut() {
                    parent.push(Node::Pixels(layer));
                }
            }
        }
    }
    // Folders left open close at the top.
    while stack.len() > 1 {
        let children = stack.pop().unwrap_or_default();
        if let Some(parent) = stack.last_mut() {
            parent.extend(children);
        }
    }
    stack.pop().unwrap_or_default()
}

pub(super) fn styled(record: &PsdLayer, mut layer: ClipLayer) -> ClipLayer {
    layer.set_opacity_u8(record.opacity);
    layer.visibility = i64::from(record.visible);
    layer.clip = i64::from(record.clip);
    layer.composite = composite_of(record.blend);
    layer
}

/// `record`'s pixels where they sit on a `width` by `height` canvas.
pub(super) fn canvas_pixels(record: &PsdLayer, width: u32, height: u32) -> ClipBitmap {
    ClipBitmap::color_placed(
        width,
        height,
        [i64::from(record.left), i64::from(record.top)],
        [record.width, record.height],
        &record.pixels,
    )
}

pub(super) fn layers_of(nodes: &[Node<'_>], width: u32, height: u32) -> Vec<ClipLayer> {
    nodes
        .iter()
        .map(|node| match node {
            Node::Pixels(record) => styled(
                record,
                ClipLayer::raster(&record.name, 0, 0, canvas_pixels(record, width, height)),
            ),
            Node::Folder(record, children) => {
                let mut folder = styled(record, ClipLayer::folder(&record.name));
                folder.layer_type = FOLDER;
                folder.set_open(!matches!(record.kind, PsdKind::FolderOpen { open: false }));
                folder.pixels = Some(ClipBitmap::empty(width, height));
                folder.children = layers_of(children, width, height);
                folder
            }
        })
        .collect()
}

/// The document Sue Paint's records make: every layer a canvas sized
/// color bitmap, folders and the root with their empty ones.
#[must_use]
pub fn document_of(psd: &Psd, dpi: f64, sue: Option<&[u8]>) -> ClipDocument {
    let mut doc = ClipDocument::new(psd.width, psd.height, dpi);
    doc.root.children = layers_of(&tree(&psd.layers), psd.width, psd.height);
    doc.sue = sue.map(<[u8]>::to_vec);
    doc
}

/// Writes `psd` as a Clip Studio file at `dpi`, carrying `sue` (the
/// picture's `.auro` bytes) for Sue to open again with nothing lost.
///
/// # Errors
/// When the canvas is empty or too large.
pub fn encode_clip(psd: &Psd, dpi: f64, sue: Option<&[u8]>) -> Result<Vec<u8>, String> {
    if psd.width == 0 || psd.height == 0 || psd.width > 300_000 || psd.height > 300_000 {
        return Err(format!(
            "a canvas of {} by {} pixels cannot be saved",
            psd.width, psd.height
        ));
    }
    write(&document_of(psd, dpi, sue))
}
