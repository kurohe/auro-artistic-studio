//! The handles the canvas drags that are no tool's stroke: the layers of
//! the light table, the pins of the puppet warp, the camera frame and the
//! transform box.

use crate::find_layers::{FindLayer as _, LayerFacts as _};
use egui::{Modifiers, Pos2, Rect, pos2};
use sue_wm::AppletContext;

use super::Press;
use crate::studio::{Gesture, SuePaint};
use crate::view::View;

impl SuePaint {
    /// The layers the Light table tool moves (the light table of the cel
    /// being drawn, and the general one while it is on), each with its
    /// place, and the box around what they show: the frame its handles
    /// are on (canvas pixels). `None` with no layer on a light table.
    pub(crate) fn light_table_box(
        &self,
        arena: &sue_core::Document,
    ) -> Option<(
        Vec<(sue_core::EntityId, crate::light_table::Place)>,
        crate::transform_ui::Quad,
    )> {
        let mut layers = self
            .layer()
            .map(|cel| crate::light_table::light_table(arena, Some(cel)))
            .unwrap_or_default();
        if self.light_general {
            layers.extend(crate::light_table::light_table(arena, None));
        }
        let placed: Vec<(sue_core::EntityId, crate::light_table::Place)> = layers
            .into_iter()
            .filter_map(|layer| Some((layer, crate::light_table::Place::of(arena.find_layer(layer).ok()?))))
            .collect();
        let (_, first) = placed.first()?;
        let size = self
            .picture()
            .and_then(|_| sue_model::picture::size(arena))?;
        // What the layers show, where they are on their own.
        let mut bounds: Option<[f32; 4]> = None;
        for (layer, _) in &placed {
            let Some(raster) = crate::doc::raster(arena, *layer) else {
                continue;
            };
            let Some(bytes) = raster.bytes() else {
                continue;
            };
            let Some([x0, y0, x1, y1]) =
                crate::warp::bounds(bytes, raster.width(), raster.height())
            else {
                continue;
            };
            let offset = crate::doc::layers(arena)
                .into_iter()
                .find(|info| info.id == *layer)
                .map_or([0, 0], |info| info.style.offset)
                .map(|value| value as f32);
            let found = [
                x0 as f32 + offset[0],
                y0 as f32 + offset[1],
                x1 as f32 + offset[0],
                y1 as f32 + offset[1],
            ];
            bounds = Some(bounds.map_or(found, |b| {
                [
                    b[0].min(found[0]),
                    b[1].min(found[1]),
                    b[2].max(found[2]),
                    b[3].max(found[3]),
                ]
            }));
        }
        let [x0, y0, x1, y1] = bounds.unwrap_or([0.0, 0.0, size[0] as f32, size[1] as f32]);
        let quad = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(|at| first.forward(at, size));
        Some((placed, quad))
    }

    /// The Light table tool pressed at `p` (picture pixels): a corner or
    /// an edge of its box scales the light table's layers, the handle on
    /// the stalk turns them about the centre of rotation, Alt and a drag
    /// inside puts that centre where the drag goes, anywhere else moves
    /// them (Shift and a press turns them, as 0.0.75 did). The layers themselves stay as they are. `true` when
    /// there are layers to move.
    pub(in crate::canvas) fn light_table_press(
        &mut self,
        p: Pos2,
        modifiers: Modifiers,
        cx: &mut AppletContext<'_>,
    ) -> bool {
        use crate::transform_ui::{FrameGrip, frame_grip, stalk_of};
        let Some((layers, quad)) = self.light_table_box(cx.world.current()) else {
            return false;
        };
        let (Some(view), Some(size)) = (
            self.docs.get(self.active).map(|doc| doc.view),
            self.picture()
                .and_then(|_| sue_model::picture::size(cx.world.current())),
        ) else {
            return false;
        };
        let viewport = self.viewport;
        let shown = quad.map(|at| view.to_screen(viewport, size, pos2(at[0], at[1])));
        let (_, stalk) = stalk_of(&shown, crate::canvas::marks::STALK);
        let pos = view.to_screen(viewport, size, p);
        // A plain press inside moves the layers, as 0.0.75 did, even on
        // the centre's mark; Alt and a drag puts the centre where it goes.
        let grip = match frame_grip(&shown, stalk, pos, false) {
            FrameGrip::Inside if modifiers.alt => FrameGrip::Centre,
            FrameGrip::Inside if modifiers.shift => FrameGrip::Turn,
            grip => grip,
        };
        let layers = Self::with_kept(cx.world.current(), layers);
        self.gesture = Some(Gesture::LightTable {
            layers,
            start: p,
            grip,
            quad,
        });
        true
    }

    /// The light table's layers dragged to `pos`: shown as they move, one
    /// undo step when let go. Alt scales about the box's middle instead of
    /// its other side; Shift keeps a move along one axis and turns in
    /// steps of 15 degrees.
    pub(super) fn light_table_drag(
        &mut self,
        pos: Pos2,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) {
        use crate::transform_ui::{FrameGrip, constrained, grip_points, scale_ratio};
        let (alt, shift) = (self.modifiers.alt, self.modifiers.shift);
        let (
            Some(Gesture::LightTable {
                layers,
                start,
                grip,
                quad,
            }),
            Some(doc),
        ) = (self.gesture.as_ref(), self.docs.get_mut(self.active))
        else {
            return;
        };
        let p = doc.view.to_picture(viewport, size, pos);
        let size = doc.compositor.display().1;
        let middle = crate::transform_ui::middle(quad);
        if *grip == FrameGrip::Centre {
            // The centre goes where the pen is; the layers stay.
            self.light_centre = [p.x - middle[0], p.y - middle[1]];
            return;
        }
        let about = [
            middle[0] + self.light_centre[0],
            middle[1] + self.light_centre[1],
        ];
        let change = |place: crate::light_table::Place| -> crate::light_table::Place {
            match *grip {
                FrameGrip::Inside | FrameGrip::Centre => {
                    let by = constrained([p.x - start.x, p.y - start.y], shift);
                    crate::light_table::Place {
                        dx: place.dx + by[0],
                        dy: place.dy + by[1],
                        ..place
                    }
                }
                FrameGrip::Turn => {
                    let step = if shift { 15_f32.to_radians() } else { 0.0 };
                    let by = crate::transform_ui::drag_angle(
                        about,
                        [start.x, start.y],
                        [p.x, p.y],
                        step,
                    );
                    place.then(about, by.to_degrees(), 1.0, false, size)
                }
                FrameGrip::Corner(_) | FrameGrip::Edge(_) => {
                    let Some((held, anchor)) = grip_points(quad, *grip, alt) else {
                        return place;
                    };
                    let k = scale_ratio(anchor, held, [p.x, p.y]);
                    place.then(anchor, 0.0, k, false, size)
                }
            }
        };
        for (layer, was, _) in layers {
            let place = change(*was);
            if let Ok(entity) = cx.world.current_mut().find_layer_mut(*layer) {
                entity
                    .properties
                    .set(crate::light_table::PLACE, place.text());
            }
        }
        doc.compositor
            .refresh(cx.world.current(), [0, 0, u32::MAX, u32::MAX]);
    }

    /// The light table's layers let go.
    pub(super) fn light_table_release(&mut self, gesture: Gesture, cx: &mut AppletContext<'_>) {
        use crate::transform_ui::FrameGrip;
        let Gesture::LightTable {
            layers, grip, quad, ..
        } = gesture
        else {
            return;
        };
        // The centre of rotation: a turn keeps it where it is on the
        // canvas (the box turned about it), a scale keeps its place in the
        // box, a move takes it along.
        let was = crate::transform_ui::middle(&quad);
        let about = [was[0] + self.light_centre[0], was[1] + self.light_centre[1]];
        match grip {
            FrameGrip::Turn => {
                if let Some((_, now)) = self.light_table_box(cx.world.current()) {
                    let now = crate::transform_ui::middle(&now);
                    self.light_centre = [about[0] - now[0], about[1] - now[1]];
                }
            }
            FrameGrip::Corner(_) | FrameGrip::Edge(_) => {
                if let Some((layer, before, _)) = layers.first()
                    && let Ok(entity) = cx.world.current().find_layer(*layer)
                {
                    let ratio = crate::light_table::Place::of(entity).scale / before.scale.max(0.001);
                    self.light_centre = self.light_centre.map(|value| value * ratio);
                }
            }
            FrameGrip::Inside | FrameGrip::Centre => {}
        }
        Self::light_table_step(cx, &layers);
    }

    /// `layers` with the value each keeps its place in now.
    pub(crate) fn with_kept(
        arena: &sue_core::Document,
        layers: Vec<(sue_core::EntityId, crate::light_table::Place)>,
    ) -> Vec<(
        sue_core::EntityId,
        crate::light_table::Place,
        Option<sue_core::Value>,
    )> {
        layers
            .into_iter()
            .map(|(layer, place)| {
                let kept = arena
                    .find_layer(layer)
                    .ok()
                    .and_then(|entity| entity.property(crate::light_table::PLACE).cloned());
                (layer, place, kept)
            })
            .collect()
    }

    /// The light table's layers, placed in place already, as one undo
    /// step from where they were (`layers`: each one's place then and the
    /// value it was kept as).
    pub(crate) fn light_table_step(
        cx: &mut AppletContext<'_>,
        layers: &[(
            sue_core::EntityId,
            crate::light_table::Place,
            Option<sue_core::Value>,
        )],
    ) {
        // Back to where they began, exactly, then the move as one step.
        let mut edit = crate::doc::Edit::new(tr!("light-table-tool"));
        for (layer, was, kept) in layers {
            let Ok(entity) = cx.world.current_mut().find_layer_mut(*layer) else {
                continue;
            };
            let now = crate::light_table::Place::of(entity);
            match kept {
                Some(value) => {
                    entity
                        .properties
                        .set(crate::light_table::PLACE, value.clone());
                }
                None => {
                    entity.properties.remove(crate::light_table::PLACE);
                }
            }
            if now != *was {
                edit = edit.then(sue_core::txn::SetProperty::new(
                    *layer,
                    crate::light_table::PLACE,
                    now.text(),
                ));
            }
        }
        if !edit.is_empty() {
            Self::apply(cx, edit);
        }
    }

    /// Puppet warp pressed at `pos` (on screen): a pin under the pointer
    /// is picked (Shift adds it to the picked ones) and dragged with them,
    /// Alt takes it away; a picked pin's ring turns the picked pins;
    /// anywhere else a new pin goes in, or with Click to add pins off (or
    /// Shift) a box picks the pins in it.
    pub(super) fn warp_press(
        &mut self,
        pos: Pos2,
        view: View,
        modifiers: Modifiers,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) {
        use crate::canvas::puppet::{PinDrag, PinHow, RING, picked_middle};
        let settings = self.transform_prefs.puppet;
        let p = view.to_picture(viewport, size, pos);
        let Some(warp) = self.warp.as_mut() else {
            return;
        };
        let offset = warp.offset.map(|value| value as f32);
        let local = [p.x - offset[0], p.y - offset[1]];
        let on_screen = |at: [f32; 2]| {
            view.to_screen(viewport, size, pos2(at[0] + offset[0], at[1] + offset[1]))
        };
        let reach = crate::canvas::marks::GRAB_REACH;
        let hit = warp
            .pins
            .iter()
            .position(|pin| on_screen(pin.to).distance(pos) <= reach);
        let ring = warp
            .pins
            .iter()
            .any(|pin| pin.picked && (on_screen(pin.to).distance(pos) - RING).abs() <= reach / 2.0);
        let how = match hit {
            Some(index) if modifiers.alt => {
                warp.pins.remove(index);
                self.warp_preview(cx);
                return;
            }
            Some(index) => {
                if modifiers.shift && settings.select_pins {
                    crate::warp::pick(&mut warp.pins, index, true);
                } else if !warp.pins[index].picked || !settings.select_pins {
                    crate::warp::pick(&mut warp.pins, index, false);
                }
                PinHow::Move
            }
            None if ring => {
                let about = picked_middle(&warp.pins).unwrap_or(local);
                PinHow::Turn { about }
            }
            None if settings.click_adds_pins && !modifiers.shift => {
                for pin in &mut warp.pins {
                    pin.picked = false;
                }
                let mut pin = crate::warp::Pin::at(local);
                pin.picked = true;
                warp.pins.push(pin);
                PinHow::Move
            }
            None => PinHow::Pick {
                add: modifiers.shift && settings.select_pins,
            },
        };
        self.gesture = Some(Gesture::Pin {
            drag: PinDrag {
                start: local,
                now: local,
                before: warp.pins.clone(),
                how,
            },
        });
    }

    /// Puppet warp's pins dragged to `pos`.
    pub(super) fn pin_drag(
        &mut self,
        pos: Pos2,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) {
        let Some(view) = self.docs.get(self.active).map(|doc| doc.view) else {
            return;
        };
        let p = view.to_picture(viewport, size, pos);
        let step = if self.modifiers.shift {
            15_f32.to_radians()
        } else {
            0.0
        };
        let (Some(Gesture::Pin { drag }), Some(warp)) = (self.gesture.as_mut(), self.warp.as_mut())
        else {
            return;
        };
        let now = [p.x - warp.offset[0] as f32, p.y - warp.offset[1] as f32];
        drag.now = now;
        warp.pins = drag.applied(now, step);
        self.warp_preview(cx);
    }

    /// A handle of the transform box dragged to `pos`.
    pub(super) fn transform_box_drag(
        &mut self,
        pos: Pos2,
        viewport: Rect,
        size: [u32; 2],
        cx: &mut AppletContext<'_>,
    ) {
        let Some(view) = self.docs.get(self.active).map(|doc| doc.view) else {
            return;
        };
        let p = view.to_picture(viewport, size, pos);
        self.transform_drag([p.x, p.y], self.modifiers);
        self.transform_preview(cx);
    }
}
