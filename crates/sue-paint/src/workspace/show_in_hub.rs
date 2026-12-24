//! Sue Paint in the Hub: its Materials place, and the pictures of its
//! files on the Hub's cards.
//!
//! The Materials place is the material [`Library`] (whose kinds register
//! in a [`crate::materials::MaterialKinds`] registry) as a place of the
//! Hub's rail, beside Home and Files, drawn by `SueApplet::hub_ui`: the
//! kinds on the left (a row of chips on a narrow screen), search, the
//! origin chips, the toolbar and the cards, a popup with what a material
//! is, and the place's menu (find the materials again, draw their
//! pictures again, and where they are kept). A click on a material while
//! a canvas is open puts it on the canvas and goes there.
//!
//! It replaced the Manage Materials page of Sue Paint's own launcher,
//! which Sue 0.0.8 removed (owner note 11): Sue Paint opens on its canvas,
//! its files are in the Hub's Files place, and File, Back to the Hub goes
//! there. Everything here is on this device; nothing goes online.

use std::path::{Path, PathBuf};

use sue_core::{EntityId, Properties};
use sue_wm::files::thumbs::shrink;
use sue_wm::files::{Thumb, Thumbnailer};

use sue_wm::{AppletContext, AppletId, FilePick, MenuBar, ShellRequest, TransferKind, unix_now};

use crate::materials::Library;
use crate::studio::SuePaint;

/// The Materials place's id, as [`ShellRequest::HubPlace`] names it.

/// Under this width the place is laid out for a phone: the kinds become
/// a row of chips and popups fill the screen (the Hub's own breakpoint).

/// The place's menu: its commands.

/// How Sue Paint makes a card's picture of one of its files in the
/// background, for the Hub.
pub(crate) fn thumbnailer() -> Thumbnailer {
    Thumbnailer::new(thumbnail)
}

/// A picture file or a Sue project (whose bytes are `bytes`) made at most
/// `side` pixels on its long edge: the project's first picture flattened
/// (a `.sue` or `.clip` file), a `.psd`'s composite, or the picture.
fn thumbnail(path: &Path, bytes: &[u8], side: u32, job: &sue_core::JobContext) -> Option<Thumb> {
    job.set_progress(0.3);
    let raster = if sue_core::SueFile::sniff(bytes) {
        let arena = sue_core::SueFile::from_bytes(bytes)
            .ok()?
            .arena(&sue_model::registry())
            .ok()?;
        let picture = arena
            .iter()
            .find(|(_, entity)| sue_model::picture::is_picture(entity))
            .map(|(_, entity)| entity.id())?;
        crate::composite::flatten(
            &arena,
            picture,
            crate::composite::RenderOptions {
                paper: true,
                drafts: false,
            },
        )?
    } else if sue_io::clip::sniff(bytes) {
        let (arena, picture) = crate::clip_io::picture_arena(bytes)?;
        crate::composite::flatten(
            &arena,
            picture,
            crate::composite::RenderOptions {
                paper: true,
                drafts: false,
            },
        )?
    } else if bytes.starts_with(b"8BPS") {
        let psd = sue_io::psd::decode_psd(bytes).ok()?;
        sue_core::RasterTile2D::from_bytes(
            psd.width,
            psd.height,
            sue_core::PixelFormat::Rgba8,
            psd.merged,
        )
        .ok()?
    } else if let Ok(tile) = sue_io::picture_ops::read_picture(path, bytes) {
        // The picture formats Sue reads by itself, as the Hub does without
        // a studio's help: no registry, no copy into an arena.
        tile
    } else {
        let file = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let bundle = sue_io::formats(sue_model::registry())
            .import(bytes, &file, &Properties::new())
            .ok()?;
        bundle
            .entities
            .iter()
            .find_map(|entity| {
                entity
                    .component(sue_core::ComponentKind::RasterTile2D)?
                    .as_raster()
            })?
            .clone()
    };
    job.set_progress(0.7);
    let rgba = crate::studio::to_rgba(&raster);
    Some(shrink(&rgba, side))
}

/// A branch of the materials tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Node {
    /// Every material.
    #[default]
    All,
    /// One kind, by id.
    Kind(String),
    /// The favorites.
    Favorite,
    /// The ones used, newest first.
    Recent,
}

/// Everything the Materials place keeps between frames.
#[derive(Debug, Default)]
pub(crate) struct MaterialsPlace {
    /// The material library, found when first shown, with the folder it
    /// was found in.
    library: Option<(Option<PathBuf>, Library)>,
    /// Material files being copied in, by transfer id.
    copies: Vec<u64>,
    /// The material whose popup shows.
    details: Option<EntityId>,
    /// Delete was clicked once in the popup.
    armed: bool,
    /// The place's menu.
    menu: MenuBar,
    /// A material clicked while a canvas is open: Sue Paint puts it on
    /// the canvas once it shows, with the canvas's own history.
    pub(crate) paste: Option<EntityId>,
}

impl MaterialsPlace {
    /// The materials changed on disk; find them again.
    /// Reads the library again once the files copied into it are done.
    /// `true` when it did.
    pub(crate) fn settle_copies(&mut self, cx: &AppletContext<'_>) -> bool {
        let before = self.copies.len();
        self.copies.retain(|id| {
            cx.transfers.get(*id).is_some_and(|transfer| {
                matches!(transfer.state, sue_wm::TransferState::Running(_))
            })
        });
        if self.copies.len() == before {
            return false;
        }
        self.materials_changed();
        true
    }

    pub(crate) fn materials_changed(&mut self) {
        self.library = None;
    }

    /// Opens what scripts and snapshots name: `materials/menu` (the
    /// place's menu), `materials/close` (the menu and the popup closed).
    pub(crate) fn navigate(&mut self, target: &str) -> bool {
        match target {
            "materials/menu" => self.menu.open_dropdown(),
            "materials/close" => {
                self.menu.close();
                self.details = None;
                self.armed = false;
            }
            _ => return false,
        }
        true
    }

    /// The library in `folder`, found again when the folder changed or
    /// the files did.
    pub(crate) fn library(
        &mut self,
        kinds: &crate::materials::MaterialKinds,
        folder: Option<PathBuf>,
    ) -> &mut Library {
        if self
            .library
            .as_ref()
            .is_none_or(|(scanned, _)| *scanned != folder)
        {
            let library = Library::scan(kinds, folder.as_deref());
            self.library = Some((folder, library));
        }
        let (_, library) = self.library.as_mut().expect("found above");
        library
    }
}

impl SuePaint {
    /// The studio, run by the Hub. Sue Paint's palettes and canvases are
    /// panels of the Hub's Home, so no page of its own is showing and
    /// `page_ui` never runs: everything the page's frame did besides laying
    /// out the dock (keys, dialogs, file pickers, canvas upkeep, exports,
    /// animation) is done here instead, once per egui frame, by whichever of
    /// Sue Paint's panels the Hub draws first.
    pub(crate) fn hub_frame(&mut self, ui: &mut egui::Ui, cx: &mut AppletContext<'_>) {
        let frame = ui.ctx().cumulative_frame_nr();
        if self.hub_frame_nr == Some(frame) {
            return;
        }
        self.hub_frame_nr = Some(frame);
        self.load_recent(cx);
        self.load_extras(cx);
        self.upkeep(ui, cx, true);
        self.texture_box_upkeep(cx);
        // What the studio's page set up each frame besides laying out the
        // dock, which the palettes and the canvas read: the interface, the
        // layout for the device and whether Simple Mode shows.
        self.interface = cx
            .rice()
            .get_str("display.interface")
            .unwrap_or("auto")
            .to_owned();
        let form = cx.view.form_factor;
        if self.laid_for != Some(form) {
            self.lay_out_for(form);
        }
        self.bare = false;
        if form == sue_platform::FormFactor::Desktop {
            self.new_canvas.category = None;
        }
        // A canvas open (a project, New, a restored one) shows the studio.
        if !self.docs.is_empty() {
            self.studio_shown = true;
        }
        // A canvas about to get its window (New, a project opened) brings
        // the default arrangement with it.
        let opening = form == sue_platform::FormFactor::Desktop
            && self
                .docs
                .iter()
                .any(|doc| doc.window.is_none() && !self.hub_floated.contains(&doc.picture));
        if opening {
            self.use_default_palettes();
        }
        // BISECT 2: SUE_NO_HUB_PALETTES=1 opens no palette panels in the Hub.
        if std::env::var_os("SUE_NO_HUB_PALETTES").is_none() {
            self.sync_hub_palettes(cx);
        }
        // A canvas that came to be while the Hub hosts the studio (File,
        // New; an Open) gets its panel; one the person docked back stays
        // where it went.
        // BISECT 1: SUE_NO_CANVAS_VIEW=1 keeps new canvases out of the Hub.
        let no_canvas_view = std::env::var_os("SUE_NO_CANVAS_VIEW").is_some();
        let fresh: Vec<usize> = (0..self.docs.len())
            .filter(|&index| {
                !no_canvas_view
                    && self.docs[index].window.is_none()
                    && !self.hub_floated.contains(&self.docs[index].picture)
            })
            .collect();
        for index in fresh {
            self.hub_floated.push(self.docs[index].picture);
            self.float_canvas(index, cx);
        }
        if opening {
            let canvases: Vec<String> = self
                .docs
                .iter()
                .filter_map(|doc| doc.window)
                .map(crate::canvas::window::view_name)
                .collect();
            let active = self.docs.get(self.active).and_then(|doc| doc.window);
            let active = active
                .map(crate::canvas::window::view_name)
                .and_then(|name| canvases.iter().position(|view| *view == name))
                .unwrap_or(0);
            self.arrange_default(&canvases, active, cx);
        }
        let ctx = ui.ctx().clone();
        let theme = cx.theme.clone();
        self.dialog_ui(&ctx, cx, &theme);
        self.files_ui(&ctx, cx, &theme);
        self.screen_pick_frame(&ctx, cx);
        // The tool palettes' naming dialog, the saved tools and the brush
        // rows (the layout file is left alone: the Hub keeps its own).
        self.tool_palettes_frame(&ctx, cx, &theme);
    }
}

impl SuePaint {
    /// Puts the material the Materials place asked for on the canvas, once
    /// Sue Paint shows.
    pub(crate) fn paste_from_hub(&mut self, cx: &mut AppletContext<'_>) {
        let Some(id) = self.hub.paste.take() else {
            return;
        };
        let folder = crate::materials::location(cx);
        let kinds = self.material_kinds.clone();
        let library = self.hub.library(&kinds, folder);
        let Some(material) = library.material(id).cloned() else {
            return;
        };
        let _ = library.used(id, unix_now());
        self.paste_material(cx, &material);
    }

    /// What the system's dialog picked for the Materials place. Returns
    /// `true` if it was the place's.
    /// The Materials panel's Add: a picker for pictures (and brush tips)
    /// and for 3D models (glTF or GLB). What it picked is kept by
    /// [`Self::place_picked`].
    pub(crate) fn pick_material(&mut self, cx: &mut AppletContext<'_>) {
        let pick = FilePick::open(Some(me()), "material-add", &tr!("start-add-material"))
            .extensions(&["png", "glb", "gltf"]);
        cx.request(ShellRequest::PickFile(pick));
    }

    pub(crate) fn place_picked(
        &mut self,
        purpose: &str,
        path: &Path,
        cx: &mut AppletContext<'_>,
    ) -> bool {
        match purpose {
            "material-add" => {
                if crate::materials::is_model_file(path) && self.picture().is_some() {
                    self.import_3d(cx, path);
                    return true;
                }
                let Some(folder) = crate::materials::location(cx) else {
                    return true;
                };
                // The file says what it is: a glTF or GLB is a 3D model
                // (kept in `models/`), a PNG is a brush tip or a picture.
                let kind = if crate::materials::is_model_file(path) {
                    crate::materials::MODEL
                } else {
                    match &self.extras.material.folder {
                        Node::Kind(kind) if kind == crate::materials::TIP => crate::materials::TIP,
                        _ => crate::materials::IMAGE,
                    }
                };
                let from = path.to_path_buf();
                let name = path
                    .file_name()
                    .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                let id = cx.transfers.spawn(
                    TransferKind::Copy,
                    &name,
                    Some(folder.clone()),
                    move |job| {
                        job.set_progress(0.2);
                        if kind == crate::materials::MODEL {
                            crate::materials::register_model(&folder, &from).map(|_| ())
                        } else {
                            crate::materials::add_file(&folder, kind, &from).map(|_| ())
                        }
                    },
                );
                self.hub.copies.push(id);
                true
            }
            "materials-location" => {
                let text = path.display().to_string();
                if let Err(error) = cx.edit_rice(sue_rice::SetRiceValue::new(
                    crate::materials::LOCATION_KEY,
                    sue_rice::RiceValue::Text(text),
                )) {
                    cx.fail(error.to_string());
                }
                self.hub.materials_changed();
                self.material_thumbs.clear();
                true
            }
            _ => false,
        }
    }

}

/// Sue Paint's applet id.
fn me() -> AppletId {
    AppletId::new(crate::ID).expect("a valid id")
}

#[cfg(test)]
mod tests {
    use super::*;
    use sue_core::ReversibleTransaction;
    use sue_wm::files::Thumbs;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sue-paint-hub-{tag}-{}", std::process::id()));
        let _ = sue_platform::fs::remove_dir_all(&dir);
        sue_platform::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_hub_draws_a_project_without_a_preview_of_its_own() {
        // A Sue Paint project holds no THMB preview yet, so its card's
        // picture comes from Sue Paint's thumbnailer.
        let root = temp("thumb");
        let mut arena = sue_core::Arena::new();
        let (mut edit, picture) = crate::doc::create(&crate::doc::NewPicture {
            name: "Card".to_owned(),
            width: 40,
            height: 20,
            ..crate::doc::NewPicture::default()
        })
        .unwrap();
        edit.apply(&mut arena).unwrap();
        assert!(arena.get_by_id(picture).is_ok());
        let mut file = sue_core::SueFile::new();
        file.set_arena(&arena);
        let project = root.join("Card.sue");
        sue_platform::fs::write(&project, file.to_bytes()).unwrap();

        let mut thumbs = Thumbs::new(Some(thumbnailer()));
        assert!(thumbs.get(&project).is_none());
        let begun = std::time::Instant::now();
        while thumbs.poll() {
            assert!(begun.elapsed().as_secs() < 20);
            std::thread::yield_now();
        }
        let (_, thumb) = thumbs.get(&project).expect("Auro Artistic Studio Paint's picture");
        assert_eq!(thumb.size, [40, 20]);
        assert_eq!(&thumb.pixels[..4], &[255, 255, 255, 255], "white paper");
        // Without Sue Paint's thumbnailer the shared browser has none.
        let mut plain = Thumbs::default();
        assert!(plain.get(&project).is_none());
        while plain.poll() {
            std::thread::yield_now();
        }
        assert!(plain.get(&project).is_none());
        let _ = sue_platform::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_new_canvas_page_opens_by_its_own_names() {
        let mut page = crate::mobile::NewCanvas::default();
        assert!(page.navigate("new-canvas"));
        assert_eq!(page.category, Some(0));
        assert!(page.navigate("new-canvas/2"));
        assert_eq!(page.category, Some(2));
        assert!(page.navigate("new-canvas/close"));
        assert_eq!(page.category, None);
        assert!(!page.navigate("new-canvas/x"));
        assert!(!page.navigate("start/new"));
    }
}
