//! The `.auropaint` file: a Sue Paint document and its layer tree.

use sue_core::codec::{CodecError, Reader, Writer};
use sue_core::{
    Absorbed, ComponentData, ComponentKind, Document, EntityId, Layer, LayerContent, Properties,
};

/// The file extension of a Sue Paint document.
pub const EXTENSION: &str = "auropaint";

const MAGIC: &[u8] = b"SUEPAINT";
/// Version 2 added what selection layers keep.
const VERSION: u32 = 2;
/// Folders nested deeper than this are refused, so a bad file cannot
/// overflow the stack.
const MAX_DEPTH: usize = 64;

const RASTER: u8 = 0;
const VECTOR: u8 = 1;
const TEXT: u8 = 2;
const FOLDER: u8 = 3;
const PAPER: u8 = 4;

/// The bytes of `document` as a `.auropaint` file.
#[must_use]
pub fn write(document: &Document) -> Vec<u8> {
    let mut out = Writer::new();
    out.raw(MAGIC);
    out.u32(VERSION);
    document.properties.encode(&mut out);
    write_layers(&mut out, &document.layers);
    out.into_bytes()
}

/// The document in a `.auropaint` file.
///
/// # Errors
/// If the bytes are not a `.auropaint` file of this version, or are damaged.
pub fn read(bytes: &[u8]) -> Result<Document, CodecError> {
    let mut input = Reader::new(bytes);
    if input.raw(MAGIC.len())? != MAGIC {
        return Err(input.error("not a .auropaint file"));
    }
    let version = input.u32()?;
    if !(1..=VERSION).contains(&version) {
        return Err(input.error("unknown .auropaint version"));
    }
    let properties = Properties::decode(&mut input)?;
    let layers = read_layers(&mut input, version, 0)?;
    if !input.is_empty() {
        return Err(input.error("bytes after the last layer"));
    }
    Ok(Document { properties, layers })
}

fn write_layers(out: &mut Writer, layers: &[Layer]) {
    out.len(layers.len());
    for layer in layers {
        out.raw(&layer.id.to_bytes());
        out.str(&layer.name);
        layer.properties.encode(out);
        match &layer.content {
            LayerContent::Raster(tile) => {
                out.u8(RASTER);
                write_data(out, &ComponentData::RasterTile2D(tile.clone()));
            }
            LayerContent::Vector(spline) => {
                out.u8(VECTOR);
                write_data(out, &ComponentData::VectorSpline2D(spline.clone()));
            }
            LayerContent::Text(text) => {
                out.u8(TEXT);
                write_data(out, &ComponentData::StringBuffer(text.clone()));
            }
            LayerContent::Paper => out.u8(PAPER),
            LayerContent::Folder(inside) => {
                out.u8(FOLDER);
                write_layers(out, inside);
            }
        }
        out.bool(layer.mask.is_some());
        if let Some(mask) = &layer.mask {
            write_data(out, &ComponentData::RasterTile2D(mask.clone()));
        }
        out.len(layer.absorbed.len());
        for piece in &layer.absorbed {
            out.raw(&piece.from.to_bytes());
            out.u32(piece.x);
            out.u32(piece.y);
            write_data(out, &ComponentData::RasterTile2D(piece.pixels.clone()));
        }
    }
}

fn write_data(out: &mut Writer, data: &ComponentData) {
    out.nested(|out| data.encode(out));
}

fn read_data(input: &mut Reader<'_>, kind: ComponentKind) -> Result<ComponentData, CodecError> {
    ComponentData::decode(kind, &mut input.nested()?)
}

fn read_layers(
    input: &mut Reader<'_>,
    version: u32,
    depth: usize,
) -> Result<Vec<Layer>, CodecError> {
    if depth > MAX_DEPTH {
        return Err(input.error("folders nested too deeply"));
    }
    let count = input.len(16)?;
    let mut layers = Vec::new();
    for _ in 0..count {
        let mut id = [0; 16];
        id.copy_from_slice(input.raw(16)?);
        let name = input.str()?;
        let properties = Properties::decode(input)?;
        let content = match input.u8()? {
            RASTER => match read_data(input, ComponentKind::RasterTile2D)? {
                ComponentData::RasterTile2D(tile) => LayerContent::Raster(tile),
                _ => return Err(input.error("expected pixels")),
            },
            VECTOR => match read_data(input, ComponentKind::VectorSpline2D)? {
                ComponentData::VectorSpline2D(spline) => LayerContent::Vector(spline),
                _ => return Err(input.error("expected vector lines")),
            },
            TEXT => match read_data(input, ComponentKind::StringBuffer)? {
                ComponentData::StringBuffer(text) => LayerContent::Text(text),
                _ => return Err(input.error("expected text")),
            },
            PAPER => LayerContent::Paper,
            FOLDER => LayerContent::Folder(read_layers(input, version, depth + 1)?),
            _ => return Err(input.error("unknown layer content")),
        };
        let mask = if input.bool()? {
            match read_data(input, ComponentKind::RasterTile2D)? {
                ComponentData::RasterTile2D(tile) => Some(tile),
                _ => return Err(input.error("expected a mask")),
            }
        } else {
            None
        };
        let mut absorbed = Vec::new();
        if version >= 2 {
            for _ in 0..input.len(24)? {
                let mut from = [0; 16];
                from.copy_from_slice(input.raw(16)?);
                let x = input.u32()?;
                let y = input.u32()?;
                let ComponentData::RasterTile2D(pixels) =
                    read_data(input, ComponentKind::RasterTile2D)?
                else {
                    return Err(input.error("expected pixels"));
                };
                absorbed.push(Absorbed {
                    from: EntityId::from_bytes(from),
                    x,
                    y,
                    pixels,
                });
            }
        }
        layers.push(Layer {
            id: EntityId::from_bytes(id),
            name,
            properties,
            content,
            mask,
            absorbed,
        });
    }
    Ok(layers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_of_text_reads_back_as_written() {
        let text = Layer::new("words", LayerContent::Text("hello".into()));
        let document = Document {
            layers: vec![Layer::new("folder", LayerContent::Folder(vec![text]))],
            ..Document::default()
        };
        assert_eq!(read(&write(&document)).unwrap(), document);
        assert!(read(b"not a picture").is_err());
    }
}
