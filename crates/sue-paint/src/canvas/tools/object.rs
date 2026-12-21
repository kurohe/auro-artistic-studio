//! The Operation tool on the canvas. Object picks vector lines (Shift adds
//! or takes away) and drags what is picked, moves a raster layer, and
//! hands frame border and effect line layers, 3D layers and the camera
//! frame to their own handles, as its Selectable object says. Select layer
//! picks the layer painted where it is clicked, or every layer painted in
//! the box it drags out. Light table drags the light table's layers (a
//! click can put them back), and Edit timeline steps through the frames
//! by a click or a drag, as their Tool Property says.

use egui::{Modifiers, Pos2, Rect};
use sue_core::EntityId;
use sue_wm::{AppletContext, ArenaEdit};

use super::Press;
use crate::doc;
use crate::studio::{Gesture, SuePaint};
use crate::tools::{
    OPERATION_EDIT_TIMELINE, OPERATION_LIGHT_TABLE, PICKS_3D, PICKS_CAMERA, PICKS_COMIC,
    PICKS_RASTER, PICKS_VECTOR, SubTool, Tool,
};

/// How far a Select layer drag may wander, in screen points, and still be
/// a click.
const CLICK: f32 = 4.0;

/// Edit timeline's click: 0 steps to the next frame, 1 back (its Tool
/// Property).
pub(crate) const TIMELINE_BACK: u8 = 1;

/// The Light table sub tool's drag: 0 moves the light table's layers, 1
/// turns them (Shift the other one).
pub(crate) const LIGHT_TABLE_TURNS: u8 = 1;

impl SuePaint {
    /// The Operation tool pressed.
    pub(super) fn operation_press(
        &mut self,
        press: &Press,
        sub: &SubTool,
        cx: &mut AppletContext<'_>,
    ) {
        let Press {
            pos, p, modifiers, ..
        } = *press;
        let Some(doc) = self.docs.get(self.active) else {
            return;
        };
        let (zoom, frame) = (doc.view.zoom, doc.frame);
        match sub.mode {
            1 => {
                self.gesture = Some(Gesture::Shape {
                    tool: Tool::Operation,
                    sub: Box::new(sub.clone()),
                    from: p,
                    to: p,
                });
            }
            OPERATION_LIGHT_TABLE => {
                let turn = (sub.kind == LIGHT_TABLE_TURNS) != modifiers.shift;
                let held = Modifiers {
                    shift: turn,
                    ..Modifiers::NONE
                };
                if !self.light_table_press(p, held, cx) {
                    cx.notify(tr!("light-table-nothing-to-move"));
                }
            }
            OPERATION_EDIT_TIMELINE => {
                if self.timeline_here(&cx.world.arena).is_none() {
                    cx.notify(tr!("edit-timeline-needs-a-timeline"));
                    return;
                }
                self.gesture = Some(Gesture::Scrub {
                    tool: Tool::Operation,
                    sub: Box::new(sub.clone()),
                    start: pos,
                    base: frame as f32,
                    moved: false,
                });
            }
            _ => self.object_press(press, sub, zoom, cx),
        }
    }

    /// The Object sub tool pressed: on what the layer in hand is, as far
    /// as its Selectable object lets it.
    fn object_press(
        &mut self,
        press: &Press,
        sub: &SubTool,
        zoom: f32,
        cx: &mut AppletContext<'_>,
    ) {
        let Press { p, modifiers, .. } = *press;
        let picks = |bit: u8| sub.objects & bit != 0;
        if picks(PICKS_COMIC) && self.on_comic_layer(&cx.world.arena) {
            // Frame borders and effect lines: their panels, corners and
            // ends move.
            let reach = 10.0 / zoom.max(0.01);
            self.gesture = self.comic_object_at(p, reach, modifiers.shift, &cx.world.arena);
            return;
        }
        if picks(PICKS_3D)
            && self
                .layer()
                .is_some_and(|layer| crate::three::is_3d(&cx.world.arena, layer))
        {
            self.three_press(press, cx);
            return;
        }
        if picks(PICKS_CAMERA) && self.camera_folder(&cx.world.arena).is_some() {
            self.camera_press(press, cx);
            return;
        }
        if self.keyed_box(&cx.world.arena).is_some() {
            // A layer whose keyframes are on: its box's handles key it.
            self.keyed_press(press, cx);
            return;
        }
        let Some(info) = self.layer_info(&cx.world.arena) else {
            return;
        };
        if picks(PICKS_RASTER) && info.kind == sue_model::picture::LayerKind::Raster {
            self.object_raster_press(press, sub, info.id, cx);
        }
    }

    /// Object on raster layer `layer`: a drag moves it, as Move layer
    /// does (the selected pixels when there is a selection). Where the
    /// click lands on no paint of it, Operation of transparent part says
    /// what happens: it moves all the same, the layer painted there is
    /// picked and moved, or nothing.
    fn object_raster_press(
        &mut self,
        press: &Press,
        sub: &SubTool,
        layer: EntityId,
        cx: &mut AppletContext<'_>,
    ) {
        let painted = self
            .layers_painted_in(
                &cx.world.arena,
                [[press.p.x.floor() as i64, press.p.y.floor() as i64]; 2],
                crate::fill::Exclude {
                    drafts: false,
                    text: false,
                    paper: false,
                    locked: false,
                    editing: false,
                },
            )
            .contains(&layer);
        let mut moving = sub.clone();
        moving.move_clicked = false;
        if !painted {
            match sub.transparent {
                1 => {
                    moving.move_clicked = true;
                    moving.move_select = true;
                }
                2 => return,
                _ => {}
            }
        }
        self.move_press(press, &moving, cx);
    }

    /// Select layer's click or box let go, from `from` to `to` (picture
    /// pixels): a click picks the layer painted there; a box picks every
    /// layer painted in it, the topmost the current one.
    pub(super) fn select_layers_in(
        &mut self,
        from: Pos2,
        to: Pos2,
        sub: &SubTool,
        cx: &mut AppletContext<'_>,
    ) {
        let zoom = self.doc().map_or(1.0, |doc| doc.view.zoom);
        if from.distance(to) * zoom <= CLICK {
            self.pick_layer_at(&cx.world.arena, from, sub.exclude);
            return;
        }
        let corner = |p: Pos2| [p.x.floor() as i64, p.y.floor() as i64];
        let hits = self.layers_painted_in(&cx.world.arena, [corner(from), corner(to)], sub.exclude);
        if let Some((first, rest)) = hits.split_first()
            && let Some(doc) = self.doc_mut()
        {
            doc.layer = Some(*first);
            doc.picked = rest.to_vec();
        }
    }

    /// The light table's layers let go. A press that moved nothing is a
    /// click: with the Light table sub tool in hand and its Click set to
    /// reset, the layers go back where they were.
    pub(super) fn light_table_let_go(&mut self, gesture: Gesture, cx: &mut AppletContext<'_>) {
        let Gesture::LightTable { layers, .. } = &gesture else {
            return;
        };
        let still = layers.iter().all(|(layer, before, _)| {
            cx.world
                .arena
                .get_by_id(*layer)
                .is_ok_and(|entity| crate::anim::Place::of(entity) == *before)
        });
        let sub = self.toolbox.current();
        let resets = self.toolbox.tool() == Tool::Operation
            && sub.mode == OPERATION_LIGHT_TABLE
            && sub.click == crate::tools::LIGHT_TABLE_CLICK_RESETS;
        if still && resets {
            self.run("anim.light_table.reset", cx);
            return;
        }
        self.light_table_release(gesture, cx);
    }

    /// Edit timeline's click: one frame on, or back, as it says.
    pub(super) fn timeline_click(&mut self, sub: &SubTool, cx: &mut AppletContext<'_>) {
        let Some(frame) = self.doc().map(|doc| i64::from(doc.frame)) else {
            return;
        };
        let step = if sub.kind == TIMELINE_BACK { -1 } else { 1 };
        self.go_to_frame(&cx.world.arena, frame + step);
    }


}
