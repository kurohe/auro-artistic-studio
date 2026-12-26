//! Internal glTF and GLB decoding.

use std::collections::HashMap;
use std::sync::Arc;

use crate::render::Texture;

type Mat4 = [[f32; 4]; 4];

const ONE: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

fn times(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0; 4]; 4];
    for (row, line) in out.iter_mut().enumerate() {
        for (column, value) in line.iter_mut().enumerate() {
            *value = (0..4).map(|k| a[row][k] * b[k][column]).sum();
        }
    }
    out
}

fn moved(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|row| m[row][0] * p[0] + m[row][1] * p[1] + m[row][2] * p[2] + m[row][3])
}

/// A glTF file read: its JSON, its buffers and the pictures that were
/// kept in files beside it (by their number among its images).
pub(super) struct Gltf {
    pub(super) json: serde_json::Value,
    pub(super) buffers: Vec<Vec<u8>>,
    pub(super) beside: Vec<Option<Vec<u8>>>,
}

/// Decodes base64 text (padding and line breaks skipped).
fn base64(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut held) = (0_u32, 0_u32);
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        };
        held = held << 6 | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    out
}

impl Gltf {
    /// Reads a `.glb` or `.gltf` file; `beside` fetches a buffer kept in
    /// a file next to it, by its name.
    pub(super) fn read(bytes: &[u8], beside: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Self, String> {
        let (json, mut inside) = if bytes.starts_with(b"glTF") {
            let mut at = 12;
            let (mut json, mut bin) = (None, None);
            while at + 8 <= bytes.len() {
                let length =
                    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
                        as usize;
                let kind = &bytes[at + 4..at + 8];
                let end = (at + 8 + length).min(bytes.len());
                let chunk = &bytes[at + 8..end];
                if kind == b"JSON" {
                    json = Some(chunk);
                } else if kind == b"BIN\0" {
                    bin = Some(chunk.to_vec());
                }
                at = end;
            }
            (json.ok_or("the file has no scene")?, bin)
        } else {
            (bytes, None)
        };
        let json: serde_json::Value =
            serde_json::from_slice(json).map_err(|error| error.to_string())?;
        let mut buffers = Vec::new();
        for buffer in json["buffers"].as_array().into_iter().flatten() {
            let data = match buffer["uri"].as_str() {
                None => inside.take().unwrap_or_default(),
                Some(uri) => match uri.strip_prefix("data:") {
                    Some(data) => base64(data.split_once(',').map_or("", |(_, text)| text)),
                    None => beside(uri).ok_or_else(|| format!("{uri} is missing"))?,
                },
            };
            buffers.push(data);
        }
        // Pictures kept in files of their own, taken along.
        let beside = json["images"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|image| {
                image["uri"]
                    .as_str()
                    .filter(|uri| !uri.starts_with("data:"))
                    .and_then(beside)
            })
            .collect();
        Ok(Self {
            json,
            buffers,
            beside,
        })
    }

    /// The bytes of image `index`: a picture file's, whether it lies in
    /// a buffer, in the text itself or was beside the file.
    fn image(&self, index: usize) -> Option<Vec<u8>> {
        if let Some(Some(found)) = self.beside.get(index) {
            return Some(found.clone());
        }
        let image = &self.json["images"][index];
        if let Some(data) = image["uri"]
            .as_str()
            .and_then(|uri| uri.strip_prefix("data:"))
        {
            return Some(base64(data.split_once(',').map_or("", |(_, text)| text)));
        }
        let view = &self.json["bufferViews"][image["bufferView"].as_u64()? as usize];
        let buffer = self.buffers.get(view["buffer"].as_u64()? as usize)?;
        let start = view["byteOffset"].as_u64().unwrap_or(0) as usize;
        let length = view["byteLength"].as_u64()? as usize;
        buffer.get(start..start + length).map(<[u8]>::to_vec)
    }

    /// The same file as one self-contained `.glb`, its buffers inside.
    pub(super) fn to_glb(&self) -> Vec<u8> {
        let mut json = self.json.clone();
        let mut bin: Vec<u8> = Vec::new();
        let mut starts = Vec::new();
        for buffer in &self.buffers {
            while !bin.len().is_multiple_of(4) {
                bin.push(0);
            }
            starts.push(bin.len());
            bin.extend_from_slice(buffer);
        }
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        if let Some(views) = json["bufferViews"].as_array_mut() {
            for view in views {
                let buffer = view["buffer"].as_u64().unwrap_or(0) as usize;
                let offset = view["byteOffset"].as_u64().unwrap_or(0) as usize;
                view["buffer"] = 0.into();
                view["byteOffset"] = (offset + starts.get(buffer).copied().unwrap_or(0)).into();
            }
        }
        // The pictures that were beside the file go inside too.
        for (index, picture) in self.beside.iter().enumerate() {
            let Some(picture) = picture else {
                continue;
            };
            let at = bin.len();
            bin.extend_from_slice(picture);
            while !bin.len().is_multiple_of(4) {
                bin.push(0);
            }
            let kind = if picture.starts_with(b"\x89PNG") {
                "image/png"
            } else {
                "image/jpeg"
            };
            let view = serde_json::json!({
                "buffer": 0, "byteOffset": at, "byteLength": picture.len()
            });
            let views = match json["bufferViews"].as_array_mut() {
                Some(views) => views,
                None => {
                    json["bufferViews"] = serde_json::json!([]);
                    json["bufferViews"]
                        .as_array_mut()
                        .expect("an array was just put there")
                }
            };
            views.push(view);
            let number = views.len() - 1;
            if let Some(image) = json["images"][index].as_object_mut() {
                image.remove("uri");
                image.insert("bufferView".into(), number.into());
                image.insert("mimeType".into(), kind.into());
            }
        }
        json["buffers"] = serde_json::json!([{ "byteLength": bin.len() }]);
        let mut text = serde_json::to_vec(&json).unwrap_or_default();
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let total = 12 + 8 + text.len() + 8 + bin.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2_u32.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
        out
    }

    /// Accessor `index` as numbers: how many values each element has,
    /// and the elements one after another.
    fn numbers(&self, index: &serde_json::Value) -> Option<(usize, Vec<f32>)> {
        let accessor = &self.json["accessors"][index.as_u64()? as usize];
        let count = accessor["count"].as_u64()? as usize;
        let parts = match accessor["type"].as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            _ => return None,
        };
        let kind = accessor["componentType"].as_u64()?;
        let wide = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return None,
        };
        let normalized = accessor["normalized"].as_bool().unwrap_or(false);
        let view = &self.json["bufferViews"][accessor["bufferView"].as_u64()? as usize];
        let buffer = self.buffers.get(view["buffer"].as_u64()? as usize)?;
        let start = view["byteOffset"].as_u64().unwrap_or(0) as usize
            + accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
        let stride = view["byteStride"]
            .as_u64()
            .map_or(parts * wide, |stride| stride as usize);
        let mut out = Vec::with_capacity(count * parts);
        for element in 0..count {
            for part in 0..parts {
                let at = start + element * stride + part * wide;
                let raw = buffer.get(at..at + wide)?;
                out.push(match kind {
                    5120 => {
                        let value = f32::from(raw[0] as i8);
                        if normalized {
                            (value / 127.0).max(-1.0)
                        } else {
                            value
                        }
                    }
                    5121 => {
                        let value = f32::from(raw[0]);
                        if normalized { value / 255.0 } else { value }
                    }
                    5122 => {
                        let value = f32::from(i16::from_le_bytes([raw[0], raw[1]]));
                        if normalized {
                            (value / 32767.0).max(-1.0)
                        } else {
                            value
                        }
                    }
                    5123 => {
                        let value = f32::from(u16::from_le_bytes([raw[0], raw[1]]));
                        if normalized { value / 65535.0 } else { value }
                    }
                    5125 => u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) as f32,
                    _ => f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]),
                });
            }
        }
        Some((parts, out))
    }

    /// Each node's own transform.
    fn local(node: &serde_json::Value) -> Mat4 {
        let list = |key: &str, count: usize| -> Option<Vec<f32>> {
            let values: Vec<f32> = node[key]
                .as_array()?
                .iter()
                .filter_map(|value| value.as_f64().map(|value| value as f32))
                .collect();
            (values.len() == count).then_some(values)
        };
        if let Some(m) = list("matrix", 16) {
            // Column after column in the file.
            return [0, 1, 2, 3].map(|row| [0, 1, 2, 3].map(|column| m[column * 4 + row]));
        }
        let t = list("translation", 3).unwrap_or_else(|| vec![0.0; 3]);
        let [x, y, z, w]: [f32; 4] = list("rotation", 4)
            .and_then(|q| q.try_into().ok())
            .unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let s = list("scale", 3).unwrap_or_else(|| vec![1.0; 3]);
        let turn = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - z * w),
                2.0 * (x * z + y * w),
            ],
            [
                2.0 * (x * y + z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - x * w),
            ],
            [
                2.0 * (x * z - y * w),
                2.0 * (y * z + x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        let mut out = ONE;
        for row in 0..3 {
            for column in 0..3 {
                out[row][column] = turn[row][column] * s[column];
            }
            out[row][3] = t[row];
        }
        out
    }
}

/// One morph target of a model: its name, its weight as the file has
/// it, and how far it moves each point at weight 1.
pub(super) struct Morph {
    pub(super) name: String,
    pub(super) rest: f32,
    pub(super) moves: Vec<[f32; 3]>,
}

/// A model read from a file: its points and triangles as modeled, its
/// source file, its colors and its morph targets.
pub(super) struct Parsed {
    pub(super) points: Vec<[f32; 3]>,
    pub(super) tris: Vec<u32>,
    /// Up to four skin influences per point, retained from the source file.
    pub(super) skin: Vec<[(u16, f32); 4]>,
    /// Each bone: its name, its parent and where it is.
    pub(super) bones: Vec<(String, Option<usize>, [f32; 3])>,
    /// Each point's own color, as shown (empty for a model with no
    /// colors of its own).
    pub(super) colors: Vec<[f32; 3]>,
    /// Each point's place on its picture (empty without pictures).
    pub(super) uvs: Vec<[f32; 2]>,
    /// For each triangle, which picture lies over it (`u32::MAX` for
    /// none; empty without pictures).
    pub(super) skins: Vec<u32>,
    pub(super) textures: Vec<Arc<Texture>>,
    pub(super) morphs: Vec<Morph>,
}

/// A linear color value as it is shown.
fn shown(linear: f32) -> f32 {
    linear.clamp(0.0, 1.0).powf(1.0 / 2.2)
}

/// A direction carried by `m` (its turn and scale, not its shift).
fn carried(m: &Mat4, d: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|row| m[row][0] * d[0] + m[row][1] * d[1] + m[row][2] * d[2])
}

/// A picture file's bytes as a texture.
fn texture_of(bytes: &[u8]) -> Option<Texture> {
    let decoded = if bytes.starts_with(b"\x89PNG") {
        sue_io::decode_png(bytes)
    } else {
        sue_io::decode_jpeg(bytes)
    }
    .ok()?;
    Some(Texture {
        size: [decoded.tile.width(), decoded.tile.height()],
        rgba: decoded.tile.bytes()?.to_vec(),
    })
}

pub(super) fn parse(gltf: &Gltf) -> Result<Parsed, String> {
    let nodes = gltf.json["nodes"].as_array().cloned().unwrap_or_default();
    let mut parent: Vec<Option<usize>> = vec![None; nodes.len()];
    for (index, node) in nodes.iter().enumerate() {
        for child in node["children"].as_array().into_iter().flatten() {
            if let Some(child) = child.as_u64().map(|child| child as usize)
                && child < nodes.len()
            {
                parent[child] = Some(index);
            }
        }
    }
    // Every node's place in the world: its parents' transforms, then its
    // own.
    let mut world: Vec<Option<Mat4>> = vec![None; nodes.len()];
    fn place(
        index: usize,
        nodes: &[serde_json::Value],
        parent: &[Option<usize>],
        world: &mut Vec<Option<Mat4>>,
        depth: usize,
    ) -> Mat4 {
        if let Some(found) = world[index] {
            return found;
        }
        let own = Gltf::local(&nodes[index]);
        let found = match parent[index] {
            Some(above) if depth < 256 => {
                times(&place(above, nodes, parent, world, depth + 1), &own)
            }
            _ => own,
        };
        world[index] = Some(found);
        found
    }
    for index in 0..nodes.len() {
        place(index, &nodes, &parent, &mut world, 0);
    }
    let world: Vec<Mat4> = world.into_iter().map(|m| m.unwrap_or(ONE)).collect();
    let mut out = Parsed {
        points: Vec::new(),
        tris: Vec::new(),
        skin: Vec::new(),
        bones: Vec::new(),
        colors: Vec::new(),
        uvs: Vec::new(),
        skins: Vec::new(),
        textures: Vec::new(),
        morphs: Vec::new(),
    };
    // The pictures read so far, by their number among the file's images.
    let mut pictures: HashMap<usize, Option<u32>> = HashMap::new();
    let mut tinted = false;
    // The bones of every skin, each node once.
    let mut bone_of: HashMap<usize, usize> = HashMap::new();
    let skins = gltf.json["skins"].as_array().cloned().unwrap_or_default();
    for skin in &skins {
        for joint in skin["joints"].as_array().into_iter().flatten() {
            let Some(node) = joint.as_u64().map(|node| node as usize) else {
                continue;
            };
            if node < nodes.len() && !bone_of.contains_key(&node) {
                bone_of.insert(node, out.bones.len());
                let name = nodes[node]["name"]
                    .as_str()
                    .map_or_else(|| format!("Bone {}", out.bones.len() + 1), str::to_owned);
                out.bones.push((name, None, moved(&world[node], [0.0; 3])));
            }
        }
    }
    for (&node, &bone) in &bone_of {
        let mut above = parent[node];
        while let Some(at) = above {
            if let Some(found) = bone_of.get(&at) {
                out.bones[bone].1 = Some(*found);
                break;
            }
            above = parent[at];
        }
    }
    let mut any_skin = false;
    for (index, node) in nodes.iter().enumerate() {
        let Some(mesh) = node["mesh"].as_u64() else {
            continue;
        };
        let skin = node["skin"]
            .as_u64()
            .and_then(|skin| skins.get(skin as usize));
        // How each of the skin's joints carries a point as modeled.
        let carried_by: Vec<(usize, Mat4)> = skin
            .map(|skin| {
                let inverse = gltf.numbers(&skin["inverseBindMatrices"]);
                skin["joints"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .filter_map(|(at, joint)| {
                        let node = joint.as_u64()? as usize;
                        let bind = inverse
                            .as_ref()
                            .filter(|(parts, values)| *parts == 16 && values.len() >= (at + 1) * 16)
                            .map_or(ONE, |(_, values)| {
                                let m = &values[at * 16..at * 16 + 16];
                                [0, 1, 2, 3]
                                    .map(|row| [0, 1, 2, 3].map(|column| m[column * 4 + row]))
                            });
                        Some((*bone_of.get(&node)?, times(world.get(node)?, &bind)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        for prim in gltf.json["meshes"][mesh as usize]["primitives"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if prim["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let Some((3, positions)) = gltf.numbers(&prim["attributes"]["POSITION"]) else {
                continue;
            };
            let count = positions.len() / 3;
            // Its base color: a factor, a picture, colors at the points.
            let pbr = prim["material"]
                .as_u64()
                .map(|material| &gltf.json["materials"][material as usize]["pbrMetallicRoughness"]);
            let factor = pbr
                .and_then(|pbr| pbr["baseColorFactor"].as_array())
                .map_or([1.0_f32; 3], |factor| {
                    [0, 1, 2].map(|k| {
                        factor
                            .get(k)
                            .and_then(serde_json::Value::as_f64)
                            .unwrap_or(1.0) as f32
                    })
                });
            let laid = pbr.map(|pbr| &pbr["baseColorTexture"]);
            let picture = laid
                .and_then(|laid| laid["index"].as_u64())
                .and_then(|texture| gltf.json["textures"][texture as usize]["source"].as_u64())
                .and_then(|image| {
                    *pictures.entry(image as usize).or_insert_with(|| {
                        let texture = texture_of(&gltf.image(image as usize)?)?;
                        out.textures.push(Arc::new(texture));
                        Some(out.textures.len() as u32 - 1)
                    })
                });
            let set = laid.and_then(|laid| laid["texCoord"].as_u64()).unwrap_or(0);
            let places = gltf
                .numbers(&prim["attributes"][format!("TEXCOORD_{set}").as_str()])
                .filter(|(parts, values)| *parts == 2 && values.len() == count * 2);
            let tints = gltf
                .numbers(&prim["attributes"]["COLOR_0"])
                .filter(|(parts, values)| (3..=4).contains(parts) && values.len() == count * parts);
            if factor != [1.0; 3] || tints.is_some() {
                tinted = true;
            }
            let mut blends: Vec<Mat4> = Vec::with_capacity(count);
            let joints = gltf
                .numbers(&prim["attributes"]["JOINTS_0"])
                .filter(|(parts, values)| *parts == 4 && values.len() == count * 4);
            let weights = gltf
                .numbers(&prim["attributes"]["WEIGHTS_0"])
                .filter(|(parts, values)| *parts == 4 && values.len() == count * 4);
            let first = out.points.len() as u32;
            for at in 0..count {
                let p = [
                    positions[at * 3],
                    positions[at * 3 + 1],
                    positions[at * 3 + 2],
                ];
                let mut mine = [(0_u16, 0.0_f32); 4];
                let mut placed = [0.0_f32; 3];
                let mut total = 0.0;
                if let (Some((_, joints)), Some((_, weights)), false) =
                    (&joints, &weights, carried_by.is_empty())
                {
                    for k in 0..4 {
                        let weight = weights[at * 4 + k];
                        let Some((bone, carry)) = carried_by.get(joints[at * 4 + k] as usize)
                        else {
                            continue;
                        };
                        if weight <= 0.0 {
                            continue;
                        }
                        mine[k] = (*bone as u16, weight);
                        let q = moved(carry, p);
                        for axis in 0..3 {
                            placed[axis] += q[axis] * weight;
                        }
                        total += weight;
                    }
                }
                if total > 1e-6 {
                    any_skin = true;
                    for slot in &mut mine {
                        slot.1 /= total;
                    }
                    out.points.push(placed.map(|value| value / total));
                    // How the point's bones carry it together.
                    let mut blend = [[0.0_f32; 4]; 4];
                    if let (Some((_, joints)), Some((_, weights))) = (&joints, &weights) {
                        for k in 0..4 {
                            let weight = weights[at * 4 + k];
                            if weight <= 0.0 {
                                continue;
                            }
                            if let Some((_, carry)) = carried_by.get(joints[at * 4 + k] as usize) {
                                for row in 0..4 {
                                    for column in 0..4 {
                                        blend[row][column] += carry[row][column] * weight / total;
                                    }
                                }
                            }
                        }
                    }
                    blends.push(blend);
                } else {
                    mine = [(0, 0.0); 4];
                    out.points.push(moved(&world[index], p));
                    blends.push(world[index]);
                }
                out.skin.push(mine);
                let tint = tints.as_ref().map_or([1.0; 3], |(parts, values)| {
                    [0, 1, 2].map(|k| values[at * parts + k])
                });
                out.colors
                    .push([0, 1, 2].map(|k| shown(factor[k] * tint[k])));
                out.uvs.push(
                    places
                        .as_ref()
                        .map_or([0.0; 2], |(_, values)| [values[at * 2], values[at * 2 + 1]]),
                );
            }
            // Its morph targets, each named by the mesh or numbered.
            for (number, target) in prim["targets"].as_array().into_iter().flatten().enumerate() {
                let Some((3, moves)) = gltf.numbers(&target["POSITION"]) else {
                    continue;
                };
                if moves.len() != count * 3 {
                    continue;
                }
                let whole = &gltf.json["meshes"][mesh as usize];
                let name = whole["extras"]["targetNames"][number].as_str().map_or_else(
                    || format!("Shape {}", number + 1),
                    |name| name.replace([';', '='], " "),
                );
                let rest = whole["weights"][number].as_f64().unwrap_or(0.0) as f32;
                let found = match out.morphs.iter().position(|morph| morph.name == name) {
                    Some(found) => found,
                    None => {
                        out.morphs.push(Morph {
                            name,
                            rest,
                            moves: Vec::new(),
                        });
                        out.morphs.len() - 1
                    }
                };
                let into = &mut out.morphs[found].moves;
                into.resize(first as usize + count, [0.0; 3]);
                for at in 0..count {
                    let by = [moves[at * 3], moves[at * 3 + 1], moves[at * 3 + 2]];
                    into[first as usize + at] = carried(&blends[at], by);
                }
            }
            let before = out.tris.len();
            match gltf.numbers(&prim["indices"]) {
                Some((1, indices)) => {
                    for t in indices.as_chunks::<3>().0 {
                        if t.iter().all(|i| (*i as usize) < count) {
                            out.tris.extend(t.map(|i| first + i as u32));
                        }
                    }
                }
                _ => {
                    for t in 0..count / 3 {
                        let at = first + (t * 3) as u32;
                        out.tris.extend([at, at + 1, at + 2]);
                    }
                }
            }
            let added = (out.tris.len() - before) / 3;
            out.skins
                .extend(std::iter::repeat_n(picture.unwrap_or(u32::MAX), added));
        }
    }
    if out.tris.is_empty() {
        return Err("The file contains no model.".into());
    }
    if !any_skin {
        out.skin.clear();
        out.bones.clear();
    }
    for morph in &mut out.morphs {
        morph.moves.resize(out.points.len(), [0.0; 3]);
    }
    // A model with no colors or pictures of its own is plain clay.
    if out.textures.is_empty() {
        out.uvs.clear();
        out.skins.clear();
        if !tinted {
            out.colors.clear();
        }
    }
    Ok(out)
}

