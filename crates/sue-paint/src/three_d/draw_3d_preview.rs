//! While a pose or the camera is dragged on the canvas, the model is
//! drawn by the GPU as flat triangles over the picture: no pixels are
//! rasterized or composited until it is let go.

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use egui::{Color32, Pos2};
use sue_wm::AppletContext;

use crate::doc;
use crate::studio::{Gesture, SuePaint};

impl SuePaint {
    fn dragging_3d(&self) -> bool {
        matches!(
            self.gesture,
            Some(Gesture::Pose { .. } | Gesture::Orbit { .. })
        )
    }

    /// Clears 3D layer `layer` for the length of a canvas drag. `false`
    /// when no drag is under way, so the layer is to be rendered.
    pub(super) fn go_live(&mut self, cx: &mut AppletContext<'_>, layer: sue_core::EntityId) -> bool {
        if !self.dragging_3d() {
            return false;
        }
        if self.live_3d != Some(layer)
            && let Some(raster) = doc::raster(cx.world.current(), layer)
        {
            let (w, h) = (raster.width(), raster.height());
            let clear = vec![0; w as usize * h as usize * 4];
            if let Ok(clear) =
                sue_core::RasterTile2D::from_bytes(w, h, sue_core::PixelFormat::Rgba8, clear)
            {
                self.show_drawn(cx, layer, &clear);
                self.live_3d = Some(layer);
            }
        }
        true
    }

    /// Renders the cleared layer again once its drag has ended, however
    /// it ended.
    pub(crate) fn end_live_3d(&mut self, cx: &mut AppletContext<'_>) {
        if self.dragging_3d() {
            return;
        }
        let Some(layer) = self.live_3d.take() else {
            return;
        };
        let Some(view) = cx.world.current()
            .find_layer(layer)
            .ok()
            .map(crate::three::View3D::of)
        else {
            return;
        };
        let Some(raster) = doc::raster(cx.world.current(), layer) else {
            return;
        };
        let size = [raster.width(), raster.height()];
        if let Some(drawn) = crate::three::buffers_of(cx.world.current(), layer, &view, size)
            .and_then(|buffers| crate::three::draw(&buffers, &view))
        {
            self.show_drawn(cx, layer, &drawn);
        }
    }

    /// Paints the dragged model, far faces first.
    pub(crate) fn paint_live_3d(
        &self,
        painter: &egui::Painter,
        arena: &sue_core::Document,
        screen: &dyn Fn([f32; 2]) -> Pos2,
    ) {
        let Some(layer) = self.live_3d.filter(|_| self.dragging_3d()) else {
            return;
        };
        let (Some(raster), Ok(entity), Some(model), Some(doc)) = (
            doc::raster(arena, layer),
            arena.find_layer(layer),
            crate::three::model_of(arena, layer),
            self.doc(),
        ) else {
            return;
        };
        let Ok(model) = arena.find_layer(model) else {
            return;
        };
        let place = crate::three::Placement::of(model);
        let Some((surface, frame, _)) = crate::three::surface_for(model, &place) else {
            return;
        };
        let offset = doc::layers(arena)
            .into_iter()
            .find(|info| info.id == layer)
            .map_or([0.0; 2], |info| info.style.offset.map(|v| v as f32));
        let view = crate::three::View3D::of(entity);
        let size = [raster.width(), raster.height()];
        let (mut faces, _, _) = crate::three::faces(&surface, &view, size, frame);
        let far = |face: &crate::three::Face| face.p.iter().map(|p| p[2]).sum::<f32>();
        faces.sort_by(|a, b| far(b).total_cmp(&far(a)));
        let mut mesh = egui::Mesh::default();
        for face in &faces {
            let [r, g, b] = face.color.map(|c| {
                let lit = c * face.light;
                ((lit + (1.0 - lit) * face.fog) * 255.0).round() as u8
            });
            for p in face.p {
                let at = screen([p[0] + offset[0], p[1] + offset[1]]);
                mesh.indices.push(mesh.vertices.len() as u32);
                mesh.colored_vertex(at, Color32::from_rgb(r, g, b));
            }
        }
        painter.add(mesh);
    }
}
