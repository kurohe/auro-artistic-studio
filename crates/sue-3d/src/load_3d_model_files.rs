use std::sync::{Arc, Mutex};

use sue_core::{Properties, Value};
use sue_model::{Encoded, Geometry, PrimKind};

use crate::render::{Placement, Surface, frame_of_points};
use super::parse_gltf::{Gltf, Parsed, parse};

/// An imported model uses the surface renderer (`Bool`).
pub const SURFACE: &str = "model.surface";
/// Show the model's own colors and pictures.
pub const COLORS: &str = "model.colors";
/// Morph target weights as `name=value`, separated by semicolons.
pub const MORPHS: &str = "model.morphs";
/// Supported model file extensions.
pub const EXTENSIONS: [&str; 3] = ["glb", "gltf", "obj"];

/// An imported static model, independent of the document layer that displays it.
#[derive(Clone, Debug)]
pub struct Model {
    /// The name supplied at import.
    pub name: String,
    /// The editable geometric representation.
    pub geometry: Geometry,
    /// The original or self-contained source file.
    pub encoded: Encoded,
    /// Model-specific display properties.
    pub properties: Properties,
}

impl Model {
    /// The value of one model property.
    #[must_use]
    pub fn property(&self, key: &str) -> Option<&Value> {
        self.properties.get(key)
    }
}

#[allow(dead_code)]
fn kept_name(name: &str) -> &'static str {
    static NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap_or_else(|poison| poison.into_inner());
    if let Some(found) = names.iter().find(|kept| **kept == name) {
        return found;
    }
    let kept: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.push(kept);
    kept
}

/// How an imported model is shown: with its own colors and pictures or
/// as plain clay, and how far each of its morph targets is brought in.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// Its own colors and pictures show.
    pub colors: bool,
    /// Each morph target by name, with its weight (0 none, 1 whole).
    pub morphs: Vec<(String, f32)>,
}

impl Look {
    /// The look of imported model `entity`: its file's morph targets,
    /// each at the file's own weight unless [`MORPHS`] says another.
    #[must_use]
    pub fn of(entity: &Model) -> Self {
        let parsed = parsed_of(entity).map(|(_, parsed)| parsed);
        Self::with(entity, parsed.as_deref())
    }

    fn with(entity: &Model, parsed: Option<&Parsed>) -> Self {
        let set = entity
            .property(MORPHS)
            .and_then(Value::as_str)
            .map(morphs_from_text)
            .unwrap_or_default();
        let morphs = parsed
            .map(|parsed| {
                parsed
                    .morphs
                    .iter()
                    .map(|morph| {
                        let weight = set
                            .iter()
                            .find(|(name, _)| *name == morph.name)
                            .map_or(morph.rest, |(_, weight)| *weight);
                        (morph.name.clone(), weight)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            colors: entity
                .property(COLORS)
                .and_then(Value::as_bool)
                .unwrap_or(true),
            morphs,
        }
    }

    /// The same look with morph target `name` at `weight`.
    #[must_use]
    pub fn with_morph(mut self, name: &str, weight: f32) -> Self {
        if let Some(found) = self.morphs.iter_mut().find(|(known, _)| known == name)
            && weight.is_finite()
        {
            found.1 = weight.clamp(0.0, 1.0);
        }
        self
    }

    /// The morph weights as [`MORPHS`] keeps them.
    #[must_use]
    pub fn morphs_text(&self) -> String {
        self.morphs
            .iter()
            .map(|(name, weight)| format!("{name}={weight}"))
            .collect::<Vec<_>>()
            .join(";")
    }

    /// A number that tells this look from another.
    #[allow(dead_code)]
    fn key(&self) -> u64 {
        let mut text = self.morphs_text().into_bytes();
        text.push(u8::from(self.colors));
        hash(&text)
    }
}

/// The names and weights in a [`MORPHS`] text; what cannot be read is
/// left out.
fn morphs_from_text(text: &str) -> Vec<(String, f32)> {
    text.split(';')
        .filter_map(|pair| {
            let (name, weight) = pair.rsplit_once('=')?;
            let weight = weight.trim().parse::<f32>().ok()?;
            weight
                .is_finite()
                .then(|| (name.to_owned(), weight.clamp(0.0, 1.0)))
        })
        .collect()
}

/// The points of `parsed` with its morph targets brought in as `look`
/// says.
fn morphed(parsed: &Parsed, look: &Look) -> Vec<[f32; 3]> {
    let mut points = parsed.points.clone();
    for morph in &parsed.morphs {
        let weight = look
            .morphs
            .iter()
            .find(|(name, _)| *name == morph.name)
            .map_or(morph.rest, |(_, weight)| *weight);
        if weight == 0.0 {
            continue;
        }
        for (p, by) in points.iter_mut().zip(&morph.moves) {
            for axis in 0..3 {
                p[axis] += by[axis] * weight;
            }
        }
    }
    points
}

/// The files hashed so far: where their bytes are, how many, and their
/// number.
static SEEN: Mutex<Vec<(usize, usize, u64)>> = Mutex::new(Vec::new());

/// Read the geometry and optional per-vertex colors of a Wavefront OBJ.
pub(crate) fn parse_obj(bytes: &[u8]) -> Result<Parsed, String> {
    let source = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
    let (mut points, mut colors, mut tris) = (Vec::new(), Vec::new(), Vec::new());
    let mut every_vertex_colored = true;
    for line in source.lines() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("v") => {
                let values: Result<Vec<f32>, _> = words.map(str::parse).collect();
                let values = values.map_err(|error: std::num::ParseFloatError| error.to_string())?;
                if values.len() < 3 {
                    return Err("An OBJ vertex needs three coordinates.".into());
                }
                points.push([values[0], values[1], values[2]]);
                if values.len() >= 6 {
                    colors.push([values[3], values[4], values[5]]);
                } else {
                    every_vertex_colored = false;
                }
            }
            Some("f") => {
                let mut polygon = Vec::new();
                for word in words {
                    let raw: i64 = word
                        .split('/')
                        .next()
                        .unwrap_or("")
                        .parse()
                        .map_err(|error: std::num::ParseIntError| error.to_string())?;
                    let index = if raw < 0 {
                        points.len() as i64 + raw
                    } else {
                        raw - 1
                    };
                    if index < 0 || index >= points.len() as i64 {
                        return Err("An OBJ face refers to a missing vertex.".into());
                    }
                    polygon.push(index as u32);
                }
                if polygon.len() < 3 {
                    return Err("An OBJ face needs at least three vertices.".into());
                }
                for corner in 1..polygon.len() - 1 {
                    tris.extend_from_slice(&[polygon[0], polygon[corner], polygon[corner + 1]]);
                }
            }
            _ => {}
        }
    }
    if points.is_empty() || tris.is_empty() {
        return Err("The OBJ file contains no triangle mesh.".into());
    }
    if !every_vertex_colored || colors.len() != points.len() {
        colors.clear();
    }
    Ok(Parsed {
        points,
        tris,
        skin: Vec::new(),
        bones: Vec::new(),
        colors,
        uvs: Vec::new(),
        skins: Vec::new(),
        textures: Vec::new(),
        morphs: Vec::new(),
    })
}

fn hash(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for chunk in bytes.chunks(8) {
        let mut word = [0_u8; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        hash = (hash ^ u64::from_le_bytes(word)).wrapping_mul(0x0100_0000_01b3);
    }
    hash | 1
}

/// The files read so far, by the number their bytes hash to.
static PARSED: Mutex<Vec<(u64, Option<Arc<Parsed>>)>> = Mutex::new(Vec::new());

/// The kept file of imported model `entity` read: the number its bytes
/// hash to, and the model in it. Read once, then remembered.
fn parsed_of(entity: &Model) -> Option<(u64, Arc<Parsed>)> {
    let file = &entity.encoded;
    let bytes: &[u8] = &file.bytes;
    let key = (bytes.as_ptr() as usize, bytes.len());
    let known = SEEN
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .iter()
        .find(|(at, length, _)| (*at, *length) == key)
        .map(|found| found.2);
    let id = known.unwrap_or_else(|| {
        let id = hash(bytes);
        let mut seen = SEEN.lock().unwrap_or_else(|poison| poison.into_inner());
        if seen.len() >= 64 {
            seen.remove(0);
        }
        seen.push((key.0, key.1, id));
        id
    });
    let mut read = PARSED.lock().unwrap_or_else(|poison| poison.into_inner());
    if let Some((_, found)) = read.iter().find(|(known, _)| *known == id) {
        return found.clone().map(|parsed| (id, parsed));
    }
    let parsed = match file.format.as_str() {
        "glb" | "gltf" => Gltf::read(bytes, &|_| None).and_then(|gltf| parse(&gltf)),
        "obj" => parse_obj(bytes),
        _ => return None,
    }
    .ok()
    .map(Arc::new);
    if read.len() >= 8 {
        read.remove(0);
    }
    read.push((id, parsed.clone()));
    parsed.map(|parsed| (id, parsed))
}

/// An imported model as a surface to draw, placed,
/// with its own colors and pictures and its morph targets brought in,
/// and the middle and size it is framed by. `None` for a model whose
/// kept file is not a glTF (an OBJ with no material file).
#[must_use]
pub fn surface_of(entity: &Model, place: &Placement) -> Option<(Surface, ([f32; 3], f32))> {
    let (_, parsed) = parsed_of(entity)?;
    let look = Look::with(entity, Some(&parsed));
    let points: Vec<[f32; 3]> = if place.is_identity() {
        morphed(&parsed, &look)
    } else {
        morphed(&parsed, &look)
            .into_iter()
            .map(|p| place.apply(p))
            .collect()
    };
    let mut surface = Surface {
        positions: points,
        indices: parsed.tris.clone(),
        ..Surface::default()
    };
    if look.colors && !parsed.colors.is_empty() {
        surface.colors = parsed.colors.clone();
        if !parsed.textures.is_empty() {
            surface.uvs = parsed.uvs.clone();
            surface.skins = parsed.skins.clone();
            surface.textures = parsed.textures.clone();
        }
    }
    Some((surface, frame_of_points(&parsed.points)))
}

/// `true` if imported model `entity` has colors or pictures of its own
/// to show.
#[must_use]
pub fn has_colors(entity: &Model) -> bool {
    parsed_of(entity).is_some_and(|(_, parsed)| !parsed.colors.is_empty())
}

/// Import a glTF, GLB or OBJ file as a static model entity named `name`.
/// `beside` fetches buffers or images kept next to a `.gltf` file.
///
/// # Errors
/// If the file cannot be read as a model.
pub fn import(
    bytes: Vec<u8>,
    name: &str,
    extension: &str,
    beside: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Result<Model, String> {
    let extension = extension.trim_start_matches('.').to_ascii_lowercase();
    let (parsed, kept, format) = if extension == "obj" {
        (parse_obj(&bytes)?, bytes, "obj")
    } else {
        let gltf = Gltf::read(&bytes, beside)?;
        let parsed = parse(&gltf)?;
        let kept = if bytes.starts_with(b"glTF") && gltf.beside.iter().all(Option::is_none) {
            bytes
        } else {
            gltf.to_glb()
        };
        (parsed, kept, "glb")
    };
    Ok(plain_model(name, &parsed, kept, format))
}

/// A plain model entity named `name` of what `parsed` holds, with its
/// original or self-contained model file kept inside it.
fn plain_model(name: &str, parsed: &Parsed, kept: Vec<u8>, format: &str) -> Model {
    let mut geometry = Geometry::new();
    let ids: Vec<u32> = parsed
        .points
        .iter()
        .map(|p| geometry.add_point(p.map(f64::from)))
        .collect();
    for t in parsed.tris.as_chunks::<3>().0 {
        let _ = geometry.add_prim(PrimKind::Polygon, &t.map(|i| ids[i as usize]));
    }
    Model {
        name: name.to_owned(),
        geometry,
        encoded: Encoded::new(format, kept),
        properties: Properties::new().with(SURFACE, true),
    }
}

/// `true` if `entity` is a model that came from a file.
#[must_use]
pub fn is_imported(_entity: &Model) -> bool {
    true
}

/// The kept file of imported model `entity`: its bytes and the
/// extension they are saved with.
#[must_use]
pub fn file_of(entity: &Model) -> Option<(&[u8], &str)> {
    let file = &entity.encoded;
    Some((&file.bytes, file.format.as_str()))
}
