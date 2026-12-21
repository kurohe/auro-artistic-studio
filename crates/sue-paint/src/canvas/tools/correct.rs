//! The Correct line tool on the canvas: control points moved, added,
//! deleted and made corners; lines pinched, simplified, connected,
//! widened and redrawn; and Remove dust. Each drag is one undo step.

use egui::{Pos2, Rect};
use sue_wm::{AppletContext, ArenaEdit};

use super::Press;
use crate::doc;
use crate::studio::{Gesture, SuePaint};
use crate::tools::{SubTool, Tool};

impl SuePaint {





    /// Remove dust, Fill leftover or Select garbage over the box from
    /// `from` to `to` (picture pixels), or the whole layer for a click.
    pub(super) fn remove_dust(
        &mut self,
        from: Pos2,
        to: Pos2,
        sub: &SubTool,
        cx: &mut AppletContext<'_>,
    ) {
        let Ok(info) = self.paintable(&cx.world.arena) else {
            return;
        };
        let offset = info.style.offset;
        let Some(raster) = doc::raster(&cx.world.arena, info.id) else {
            return;
        };
        let (width, height) = (raster.width(), raster.height());
        let rect = if (to - from).length() < 3.0 {
            [0, 0, width, height]
        } else {
            let local = |value: f32, by: i64, top: u32| {
                ((value - by as f32).round().max(0.0) as u32).min(top)
            };
            let (min, max) = (from.min(to), from.max(to));
            [
                local(min.x, offset[0], width),
                local(min.y, offset[1], height),
                local(max.x, offset[0], width),
                local(max.y, offset[1], height),
            ]
        };
        let Some(before) = raster.bytes().map(<[u8]>::to_vec) else {
            return;
        };
        let mut after = before.clone();
        let size = sub.amount.round().max(1.0) as u32;
        if sub.mode == crate::tools::SELECT_GARBAGE {
            // The specks become the selection; the layer is left alone.
            let (mask, found) = crate::correct::dust_mask(&before, width, height, rect, size, true);
            if found == 0 {
                cx.notify(tr!("no-dust-that-small-there"));
                return;
            }
            let Some(picture_size) = self
                .docs
                .get(self.active)
                .map(|doc| doc.compositor.display().1)
            else {
                return;
            };
            let [pw, ph] = picture_size;
            let mut shown = vec![0_u8; (pw * ph) as usize];
            for y in 0..height {
                for x in 0..width {
                    let (px, py) = (i64::from(x) + offset[0], i64::from(y) + offset[1]);
                    if px >= 0 && py >= 0 && px < i64::from(pw) && py < i64::from(ph) {
                        shown[(py as u32 * pw + px as u32) as usize] =
                            mask[(y * width + x) as usize];
                    }
                }
            }
            if let Some(shape) = crate::select::Selection::from_mask(pw, ph, shown) {
                self.select_shape(
                    &shape,
                    crate::select::Op::Replace,
                    crate::brush::AntiAlias::None,
                );
            }
            cx.notify(tr!("garbage-selected", count = found));
            return;
        }
        let done = if sub.mode == crate::tools::FILL_LEFTOVER {
            let [r, g, b] = self.drawing_color();
            crate::correct::fill_leftover(&mut after, width, height, rect, size, [r, g, b, 255])
        } else {
            crate::correct::remove_dust(&mut after, width, height, rect, size)
        };
        if done == 0 {
            cx.notify(if sub.mode == crate::tools::FILL_LEFTOVER {
                tr!("no-leftover-that-small-there")
            } else {
                tr!("no-dust-that-small-there")
            });
            return;
        }
        if let Some(raster) = doc::raster_mut(&mut cx.world.arena, info.id)
            && let Some(bytes) = raster.bytes_mut()
        {
            bytes.copy_from_slice(&after);
        }
        if let Some(patch) = doc::diff_patch(&before, &after, width, height) {
            cx.record(ArenaEdit(sue_core::txn::RasterEdit::new(
                info.id,
                crate::localize(&sub.name),
                vec![patch],
            )));
        }
        if let Some(doc) = self.docs.get_mut(self.active) {
            doc.compositor
                .refresh(&cx.world.arena, [0, 0, u32::MAX, u32::MAX]);
        }
    }
}

