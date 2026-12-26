//! Exporting the animation: an animated picture, a sequence of
//! pictures or the cels. Each export asks for its settings first (the
//! dialogs of `dialogs/anim.rs`), then where the file goes; what the
//! settings dialog kept waits on the studio until the file is picked.

use std::path::{Path, PathBuf};

use sue_core::{EntityId, PixelFormat, RasterTile2D};
use sue_wm::{AppletContext, FilePick, FileType, ShellRequest};

use super::forms::{Animated, AnimatedForm, CelsForm, Range, SequenceForm};
use crate::anim;
use crate::composite::{self, RenderOptions};
use crate::dialogs::{AnimDialog, Dialog};
use crate::studio::SuePaint;
use crate::studio::exports::{Done, Staged, Steps, What, write_whole};

/// What a picked file is exported with: the settings kept in the dialog
/// before it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pending {
    pub sequence: Option<SequenceForm>,
    pub animated: Option<AnimatedForm>,
    pub cels: Option<CelsForm>,
}

/// `tile` scaled to `size` (straight RGBA8), as it is when it is that size
/// already.
fn scaled(tile: RasterTile2D, size: [u32; 2]) -> RasterTile2D {
    let [width, height] = size.map(|side| side.max(1));
    if (tile.width(), tile.height()) == (width, height) {
        return tile;
    }
    let Some(pixels) = tile.bytes() else {
        return tile;
    };
    let resized = sue_io::picture_ops::resize(
        pixels,
        (tile.width(), tile.height()),
        (width, height),
        sue_io::picture_ops::Filter::Bicubic,
    );
    RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, resized).unwrap_or(tile)
}

/// The part `[x, y, width, height]` of `tile`, outside it transparent.
fn cropped(tile: &RasterTile2D, [x, y, width, height]: [i64; 4]) -> Option<RasterTile2D> {
    let (w, h) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
    if x == 0 && y == 0 && (w, h) == (tile.width(), tile.height()) {
        return Some(tile.clone());
    }
    let pixels = tile.bytes()?;
    let (tw, th) = (i64::from(tile.width()), i64::from(tile.height()));
    let mut out = vec![0_u8; (w as usize) * (h as usize) * 4];
    for row in 0..i64::from(h) {
        let sy = y + row;
        if !(0..th).contains(&sy) {
            continue;
        }
        for column in 0..i64::from(w) {
            let sx = x + column;
            if !(0..tw).contains(&sx) {
                continue;
            }
            let from = ((sy * tw + sx) * 4) as usize;
            let to = ((row * i64::from(w) + column) * 4) as usize;
            out[to..to + 4].copy_from_slice(&pixels[from..from + 4]);
        }
    }
    RasterTile2D::from_bytes(w, h, PixelFormat::Rgba8, out).ok()
}

/// The frames of an export: a snapshot of the document, and which of its
/// timeline's frames go out, rendered one at a time as the export needs
/// them ([`SuePaint::export_frames`]).
pub(crate) struct Frames {
    /// The document as it was when the export began.
    arena: sue_core::Arena,
    picture: EntityId,
    /// The timeline frames written (from 0).
    frames: std::ops::Range<u32>,
    /// Seen through the 2D camera folders.
    camera: bool,
    /// The output frame's rect, when there is one.
    output: Option<[i64; 4]>,
    /// The timeline's frames a second.
    pub fps: f64,
}

impl Frames {
    /// How many frames go out.
    pub(crate) fn len(&self) -> usize {
        self.frames.len()
    }

    /// The `index`th frame written, flattened as it plays; `None` when it
    /// will not render.
    pub(crate) fn render(&self, index: usize) -> Option<RasterTile2D> {
        let frame = self.frames.start.checked_add(u32::try_from(index).ok()?)?;
        if frame >= self.frames.end {
            return None;
        }
        let options = RenderOptions {
            paper: true,
            drafts: false,
        };
        let view = anim::frame_view(&self.arena, self.picture, frame, None, Some(self.camera))?;
        let tile = composite::flatten_view(&self.arena, self.picture, options, Some(&view))?;
        match self.output {
            Some(rect) => cropped(&tile, rect),
            None => Some(tile),
        }
    }
}

/// The animated picture of `frames` (`kind`), each frame scaled to `size`
/// when one is given, looping `loops` times (0 for ever) and dithered when
/// asked (GIF), and how many frames it holds (a frame that will not render
/// is left out).
///
/// # Errors
/// When a frame will not encode, or it was cancelled.
pub(crate) fn animated_bytes(
    frames: &Frames,
    kind: Animated,
    size: Option<[u32; 2]>,
    (loops, dither): (u32, bool),
    steps: Steps<'_>,
) -> Result<(Vec<u8>, usize), String> {
    let mut tiles = Vec::with_capacity(frames.len());
    for index in 0..frames.len() {
        steps.go_on()?;
        steps.part(index, frames.len(), 0.8);
        if let Some(frame) = frames.render(index) {
            tiles.push(match size {
                Some(size) => scaled(frame, size),
                None => frame,
            });
        }
    }
    steps.go_on()?;
    let delay = (1000.0 / frames.fps.max(1.0)).round() as u32;
    let bytes = match kind {
        Animated::WebP => sue_io::encode_webp_animation(&tiles, delay),
        Animated::Apng => sue_io::encode_apng(&tiles, delay),
        Animated::Gif => sue_io::encode_gif_animation_with(
            &tiles,
            delay,
            u16::try_from(loops).ok().filter(|loops| *loops > 0),
            dither,
        ),
    }?;
    Ok((bytes, tiles.len()))
}
impl SuePaint {
    /// The size an export starts from: the output frame's, else the
    /// canvas's.
    pub(crate) fn export_size(&self, arena: &sue_core::Arena) -> [u32; 2] {
        let Some(picture) = self.picture() else {
            return [1, 1];
        };
        anim::setup::OutputFrame::of(arena, picture).map_or_else(
            || {
                arena
                    .get_by_id(picture)
                    .ok()
                    .and_then(sue_model::picture::size)
                    .unwrap_or([1, 1])
            },
            |frame| frame.size,
        )
    }

    /// Asks for an animation export's settings: an animated GIF,
    /// PNG or WebP, the cels, or a picture sequence (any other command).
    pub(crate) fn ask_export_animation(&mut self, cx: &mut AppletContext<'_>, command: &str) {
        let Some((picture, sequence, length)) = self.timeline_here(&cx.world.arena) else {
            cx.fail(tr!("make-timeline-first-animation-timeline-new"));
            return;
        };
        let arena = &cx.world.arena;
        let size = self.export_size(arena);
        let fps = anim::fps(&sequence).round().max(1.0) as u32;
        let range = {
            let (start, end) = anim::setup::Settings::of(arena, picture).range(length);
            if (start, end) == (0, length.saturating_sub(1)) {
                Range::All
            } else {
                Range::Played
            }
        };
        let dialog = if let Some(kind) = Animated::of_command(command) {
            AnimDialog::Animated(AnimatedForm {
                kind,
                size,
                source: size,
                loops: 0,
                range,
                fps,
                camera: true,
                dither: false,
            })
        } else if command == "file.export.cels" {
            AnimDialog::Cels(self.anim_ui.pending.cels.clone().unwrap_or_default())
        } else {
            let mut form = self.anim_ui.pending.sequence.clone().unwrap_or_default();
            form.range = range;
            AnimDialog::Sequence(form)
        };
        self.dialog = Some(Dialog::Anim(Box::new(dialog)));
    }

    /// The file pick of an animation export, named for the picture.
    fn pick_export(
        &self,
        cx: &mut AppletContext<'_>,
        purpose: &str,
        types: Vec<FileType>,
        extension: &str,
    ) {
        let name = self
            .picture()
            .and_then(|picture| cx.world.arena.get_by_id(picture).ok())
            .map_or_else(|| tr!("animation"), |entity| entity.name().to_owned());
        cx.request(ShellRequest::PickFile(
            FilePick::save(
                Some(sue_wm::AppletId::new(crate::ID).expect("a valid id")),
                purpose,
                &tr!("export-animation"),
                &format!("{name}.{extension}"),
            )
            .types(types)
            .starting_in(self.last_dir.clone()),
        ));
    }

    /// The sequence's settings were kept: where do the pictures go?
    pub(crate) fn ask_sequence_file(&mut self, cx: &mut AppletContext<'_>, form: SequenceForm) {
        let extension = form.extension();
        let types = sue_io::PICTURE_SAVE_TYPES
            .get(form.format)
            .map(|(what, extensions)| vec![FileType::new(what, extensions)])
            .unwrap_or_default();
        self.anim_ui.pending.sequence = Some(form);
        self.pick_export(cx, "anim-sequence", types, extension);
    }

    /// The animated picture's settings were kept: where does it go?
    pub(crate) fn ask_animated_file(&mut self, cx: &mut AppletContext<'_>, form: AnimatedForm) {
        let (what, extensions): (String, &[&str]) = match form.kind {
            Animated::Gif => (tr!("animated-gif"), &["gif"]),
            Animated::Apng => (tr!("animated-png"), &["png", "apng"]),
            Animated::WebP => (tr!("animated-webp"), &["webp"]),
        };
        let extension = form.kind.extension();
        self.anim_ui.pending.animated = Some(form);
        self.pick_export(
            cx,
            "anim-gif",
            vec![FileType::new(&what, extensions)],
            extension,
        );
    }

    /// The cels' settings were kept: where do they go?
    pub(crate) fn ask_cels_file(&mut self, cx: &mut AppletContext<'_>, form: CelsForm) {
        let extension = sue_io::PICTURE_SAVE_TYPES
            .get(form.format)
            .and_then(|(_, extensions)| extensions.first())
            .copied()
            .unwrap_or("png");
        let types = sue_io::PICTURE_SAVE_TYPES
            .get(form.format)
            .map(|(what, extensions)| vec![FileType::new(what, extensions)])
            .unwrap_or_default();
        self.anim_ui.pending.cels = Some(form);
        self.pick_export(cx, "anim-cels", types, extension);
    }

    /// The frames `range` of the timeline covers, to be flattened as they
    /// play (layer keyframes, clips, folder cels), through the 2D cameras
    /// when `camera` says so, and cut to the output frame when there is
    /// one: read from a snapshot of the document taken now, so an export
    /// made from them never sees what is drawn meanwhile.
    pub(crate) fn export_frames(
        &self,
        arena: &sue_core::Arena,
        range: Range,
        camera: bool,
    ) -> Option<Frames> {
        let (picture, sequence, length) = self.timeline_here(arena)?;
        let played = anim::setup::Settings::of(arena, picture).range(length);
        Some(Frames {
            // Shares every raster (D21): a reference count, not a copy.
            arena: arena.clone(),
            picture,
            frames: range.frames(length, played),
            camera,
            output: anim::setup::OutputFrame::of(arena, picture).map(|frame| frame.rect()),
            fps: anim::fps(&sequence),
        })
    }

    /// Writes the animation to `path`: one GIF, animated PNG or animated
    /// WebP (`animated`, with the settings its dialog kept), or a sequence
    /// of pictures named as its dialog said, in the background.
    pub(crate) fn export_animation(
        &mut self,
        cx: &mut AppletContext<'_>,
        path: &Path,
        animated: bool,
    ) {
        if animated {
            self.export_animated(cx, path);
        } else {
            self.export_sequence(cx, path);
        }
    }

    /// An animated GIF, PNG or WebP.
    fn export_animated(&mut self, cx: &mut AppletContext<'_>, path: &Path) {
        let extension = path
            .extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let kind = match extension.as_str() {
            "png" | "apng" => Animated::Apng,
            "webp" => Animated::WebP,
            _ => Animated::Gif,
        };
        let form = self.anim_ui.pending.animated.take();
        let (range, camera) = form
            .as_ref()
            .map_or((Range::All, true), |form| (form.range, form.camera));
        let Some(frames) = self.export_frames(&cx.world.arena, range, camera) else {
            return;
        };
        let size = form.as_ref().map(|form| form.size);
        let loops = form.as_ref().map_or(0, |form| form.loops);
        let dither = form.as_ref().is_some_and(|form| form.dither);
        let target = path.to_path_buf();
        self.run_export(cx, What::Animation, path, move |steps| {
            let (bytes, count) = animated_bytes(&frames, kind, size, (loops, dither), steps)?;
            write_whole(&target, &bytes, steps)?;
            Ok(Done {
                frames: count,
                bytes: bytes.len(),
                files: 1,
            })
        });
    }

    /// Numbered pictures, one a frame. They appear together when the last
    /// is made, and none does when the export stops early.
    fn export_sequence(&mut self, cx: &mut AppletContext<'_>, path: &Path) {
        let form = self.anim_ui.pending.sequence.take().unwrap_or_default();
        let Some(frames) = self.export_frames(&cx.world.arena, form.range, form.camera) else {
            return;
        };
        let extension = path.extension().map_or_else(
            || form.extension().to_owned(),
            |ext| ext.to_string_lossy().to_ascii_lowercase(),
        );
        let stem = path
            .file_stem()
            .map_or_else(|| tr!("frame"), |stem| stem.to_string_lossy().into_owned());
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let targets: Vec<PathBuf> = (0..frames.len())
            .map(|index| {
                let number = form.first_number.saturating_add(index as u32);
                dir.join(form.file_name(&stem, number, &extension))
            })
            .collect();
        let Some(first) = targets.first().cloned() else {
            return;
        };
        let scale = form.scale.max(1);
        let held = first.clone();
        self.run_export(cx, What::Sequence, &first, move |steps| {
            let mut staged = Staged::default();
            for (index, target) in targets.iter().enumerate() {
                steps.go_on()?;
                steps.part(index, targets.len(), 0.95);
                let Some(frame) = frames.render(index) else {
                    continue;
                };
                let size = [
                    (u64::from(frame.width()) * u64::from(scale) / 100).max(1) as u32,
                    (u64::from(frame.height()) * u64::from(scale) / 100).max(1) as u32,
                ];
                let frame = scaled(frame, size);
                let bytes = sue_io::encode_as(&frame, &extension, 90, 7).map_err(|error| {
                    tr!("cannot-export-frame", value = index + 1, error = error)
                })?;
                staged.write(target, &bytes)?;
            }
            let files = staged.finish(&held, steps)?;
            Ok(Done {
                frames: files,
                bytes: 0,
                files,
            })
        });
    }

    /// The cels each animation folder of the timeline shows, by folder:
    /// the folder's name and its cels (folder cels included), in timeline
    /// order with no cel twice.
    pub(crate) fn cels_by_folder(&self, arena: &sue_core::Arena) -> Vec<(String, Vec<EntityId>)> {
        let Some((_, sequence, _)) = self.timeline_here(arena) else {
            return Vec::new();
        };
        anim::folders(&sequence)
            .into_iter()
            .map(|index| {
                let track = &sequence.tracks[index];
                let mut cels: Vec<EntityId> = Vec::new();
                for (_, cel) in anim::keys(track, sequence.rate) {
                    if let Some(cel) = cel
                        && !cels.contains(&cel)
                    {
                        cels.push(cel);
                    }
                }
                (anim::track_name(arena, track), cels)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{cropped, scaled};
    use sue_core::{PixelFormat, RasterTile2D};

    fn card(width: u32, height: u32) -> RasterTile2D {
        let pixels = (0..width * height)
            .flat_map(|index| [(index % 251) as u8, 90, 200, 255])
            .collect();
        RasterTile2D::from_bytes(width, height, PixelFormat::Rgba8, pixels).unwrap()
    }

    #[test]
    fn a_crop_takes_the_output_frame_and_leaves_outside_clear() {
        let tile = card(10, 8);
        let part = cropped(&tile, [2, 1, 4, 3]).unwrap();
        assert_eq!((part.width(), part.height()), (4, 3));
        assert_eq!(
            &part.bytes().unwrap()[..4],
            &tile.bytes().unwrap()[(10 + 2) * 4..(10 + 2) * 4 + 4]
        );
        // Over the edge: transparent.
        let over = cropped(&tile, [8, 0, 4, 1]).unwrap();
        assert_eq!(over.bytes().unwrap()[2 * 4 + 3], 0);
    }

    #[test]
    fn a_scale_reaches_the_size_asked() {
        let tile = scaled(card(10, 8), [5, 4]);
        assert_eq!((tile.width(), tile.height()), (5, 4));
    }
}
