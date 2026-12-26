//! Compositing while a stroke paints one layer: the stacks under and over
//! it kept per tile ([`Focus`]).

use sue_core::{Document, EntityId};

use super::gather::{Layer, Source, gather_view, prepare};
use super::rows::{Stack, composite_span, fold, fold_plain, rows, shown, to_byte, unit};
use super::{Compositor, RenderOptions, signature, workers};

/// Side of a [`Focus`] tile.
const FOCUS_TILE: u32 = 64;
/// The most tiles a [`Focus`] keeps (about 70 MB).
const FOCUS_TILES: usize = 2048;

/// While a stroke paints one layer, everything under it and over it stays
/// as it is: the stack under the layer is kept per tile, and so is the
/// stack over it, flattened, when its layers are plain Normal ones. A
/// pixel of the screen is then three layers' work, not every layer's, as
/// painting programs do with their layer caches.
#[derive(Debug)]
pub(super) struct Focus {
    layer: EntityId,
    /// The picture's signature apart from the layer (and its mask): the
    /// cache holds while it does.
    others: Vec<(EntityId, u64)>,
    /// Per tile, each pixel's [`Stack`] under the layer: color and base
    /// alpha as bytes, and whether the base shows.
    below: std::collections::HashMap<(u32, u32), Box<[[u8; 6]]>>,
    /// Per tile, the stack over the layer flattened (straight RGBA), when
    /// that stack is plain.
    above: std::collections::HashMap<(u32, u32), Box<[[u8; 4]]>>,
}

/// `true` when the layers over the focused one can be flattened ahead:
/// Normal blends only, no correction, no border, and the first of them
/// not clipped onto the focused layer.
fn plain_above(layers: &[Layer<'_>]) -> bool {
    layers.first().is_none_or(|layer| !layer.style.clip)
        && layers.iter().all(|layer| {
            !matches!(layer.source, Source::Correction(_))
                && layer.style.blend == sue_model::BlendMode::Normal
                && !layer.effects.needs_area()
        })
}

/// The [`Focus`] tiles `wanted`, made on every core: each pixel's stack
/// under layer `index`, and the layers over it flattened when `flat`.
#[allow(clippy::type_complexity)]
fn focus_tiles(
    layers: &[Layer<'_>],
    index: usize,
    flat: bool,
    wanted: &[(u32, u32)],
    size: [u32; 2],
) -> Vec<((u32, u32), Box<[[u8; 6]]>, Option<Box<[[u8; 4]]>>)> {
    let make = |&(tx, ty): &(u32, u32)| {
        let area = (FOCUS_TILE * FOCUS_TILE) as usize;
        let mut below = vec![[0_u8; 6]; area];
        let mut above = flat.then(|| vec![[0_u8; 4]; area]);
        for y in ty * FOCUS_TILE..((ty + 1) * FOCUS_TILE).min(size[1]) {
            for x in tx * FOCUS_TILE..((tx + 1) * FOCUS_TILE).min(size[0]) {
                let at = ((y % FOCUS_TILE) * FOCUS_TILE + x % FOCUS_TILE) as usize;
                let mut stack = Stack::EMPTY;
                fold(&layers[..index], x, y, &mut stack);
                let [r, g, b, a] = stack.color.map(to_byte);
                below[at] = [
                    r,
                    g,
                    b,
                    a,
                    to_byte(stack.base_alpha),
                    u8::from(stack.base_visible),
                ];
                if let Some(above) = &mut above {
                    let mut over = Stack::EMPTY;
                    fold(&layers[index + 1..], x, y, &mut over);
                    above[at] = over.color.map(to_byte);
                }
            }
        }
        (
            (tx, ty),
            below.into_boxed_slice(),
            above.map(Vec::into_boxed_slice),
        )
    };
    let threads = if wanted.len() < 4 {
        1
    } else {
        workers().min(wanted.len())
    };
    if threads <= 1 {
        return wanted.iter().map(make).collect();
    }
    let per = wanted.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let workers: Vec<_> = wanted
            .chunks(per)
            .map(|chunk| scope.spawn(move || chunk.iter().map(make).collect::<Vec<_>>()))
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_default())
            .collect()
    })
}

/// The color at `(x, y)` through a [`Focus`]: the kept stack under layer
/// `index` (`below`, the pixel's tile; its layers when not kept), the layer
/// itself, then the kept flattened stack over it (`above`; the layers over
/// it when that is not kept).
fn focused_color(
    layers: &[Layer<'_>],
    below: Option<&[[u8; 6]]>,
    above: Option<&[[u8; 4]]>,
    index: usize,
    x: u32,
    y: u32,
) -> [f32; 4] {
    let unit = |byte: u8| f32::from(byte) / 255.0;
    let at = ((y % FOCUS_TILE) * FOCUS_TILE + x % FOCUS_TILE) as usize;
    let mut stack = match below {
        Some(below) => {
            let [r, g, b, a, base, shows] = below[at];
            Stack {
                color: [unit(r), unit(g), unit(b), unit(a)],
                base_alpha: unit(base),
                base_visible: shows != 0,
            }
        }
        None => {
            let mut stack = Stack::EMPTY;
            fold(&layers[..index], x, y, &mut stack);
            stack
        }
    };
    fold(&layers[index..=index], x, y, &mut stack);
    match above {
        Some(above) => {
            let over = above[at].map(unit);
            sue_model::BlendMode::Normal.composite(stack.color, over)
        }
        None => {
            fold(&layers[index + 1..], x, y, &mut stack);
            stack.color
        }
    }
}

/// [`composite_span`] through a [`Focus`] (see [`focused_color`]).
#[allow(clippy::too_many_arguments)]
fn focused_span(
    layers: &[Layer<'_>],
    focus: &Focus,
    index: usize,
    flat: bool,
    y: u32,
    x0: u32,
    x1: u32,
    row: &mut [u8],
) {
    let ty = y / FOCUS_TILE;
    // A plain painted layer is read along its row, as the fast path does.
    let plain = layers[index].plain();
    let source = [layers[index].row(y)];
    let mut x = x0;
    while x < x1 {
        let tx = x / FOCUS_TILE;
        let end = x1.min((tx + 1) * FOCUS_TILE);
        let below = focus.below.get(&(tx, ty)).map(AsRef::as_ref);
        let above = flat
            .then(|| focus.above.get(&(tx, ty)))
            .flatten()
            .map(AsRef::as_ref);
        match below.filter(|_| plain) {
            Some(below) => {
                for x in x..end {
                    let at = ((y % FOCUS_TILE) * FOCUS_TILE + x % FOCUS_TILE) as usize;
                    let [r, g, b, a, base, shows] = below[at];
                    let mut stack = Stack {
                        color: [unit(r), unit(g), unit(b), unit(a)],
                        base_alpha: unit(base),
                        base_visible: shows != 0,
                    };
                    fold_plain(&layers[index..=index], &source, x, y, &mut stack);
                    let color = match above {
                        Some(above) => {
                            sue_model::BlendMode::Normal.composite(stack.color, above[at].map(unit))
                        }
                        None => {
                            fold(&layers[index + 1..], x, y, &mut stack);
                            stack.color
                        }
                    };
                    row[x as usize * 4..x as usize * 4 + 4].copy_from_slice(&shown(color, x, y));
                }
            }
            None => {
                for x in x..end {
                    let color = focused_color(layers, below, above, index, x, y);
                    row[x as usize * 4..x as usize * 4 + 4].copy_from_slice(&shown(color, x, y));
                }
            }
        }
        x = end;
    }
}

/// How many picture pixels a side one sample covers while painting at a
/// view of `scale` screen pixels per picture pixel: 1 from half size up,
/// else the largest power of two the screen cannot tell apart (8 at most).
#[must_use]
pub fn view_step(scale: f32) -> u32 {
    let mut step = 1;
    while step < 8 && (step * 2) as f32 * scale <= 1.0 {
        step *= 2;
    }
    step
}

impl Compositor {
    /// The [`Focus`] around `painted` in `layers` (with its index and
    /// whether the stack over it is flattened): the kept one while nothing
    /// else changed (`signature` is the picture's now), else a new one. The
    /// tiles in `wanted` it lacks are made.
    #[allow(clippy::type_complexity)]
    fn kept_focus(
        &mut self,
        layers: &[Layer<'_>],
        painted: Option<EntityId>,
        signature: &[(EntityId, u64)],
        wanted: &[(u32, u32)],
    ) -> Option<(Focus, usize, bool)> {
        let painted = painted?;
        let index = layers.iter().position(|layer| layer.id == Some(painted))?;
        // A border is drawn for a rectangle at a time: no cache.
        if layers.iter().any(|layer| layer.effects.needs_area()) {
            return None;
        }
        let others: Vec<(EntityId, u64)> = signature
            .iter()
            .filter(|(id, _)| *id != painted)
            .copied()
            .collect();
        let keep = self.focus.take().filter(|focus| {
            focus.layer == painted && focus.others == others && focus.below.len() <= FOCUS_TILES
        });
        let mut focus = keep.unwrap_or(Focus {
            layer: painted,
            others,
            below: std::collections::HashMap::new(),
            above: std::collections::HashMap::new(),
        });
        let flat = plain_above(&layers[index + 1..]);
        let missing: Vec<(u32, u32)> = wanted
            .iter()
            .copied()
            .filter(|tile| !focus.below.contains_key(tile))
            .collect();
        for (key, below, above) in focus_tiles(layers, index, flat, &missing, self.size) {
            focus.below.insert(key, below);
            if let Some(above) = above {
                focus.above.insert(key, above);
            }
        }
        Some((focus, index, flat))
    }

    /// `rects` of `painted`'s own pixels (in the picture where its offset
    /// puts them) where the canvas shows them: carried through the warp
    /// the frame view gives that layer (its keyframes, the keyed folders
    /// and 2D cameras round it), each the bounds of where it lands, a
    /// pixel wider for the filtering. As they are when nothing moves it.
    pub(super) fn shown_rects(
        &self,
        document: &Document,
        rects: &[[u32; 4]],
        painted: Option<EntityId>,
    ) -> Vec<[u32; 4]> {
        let warp = painted
            .zip(self.view.as_ref())
            .and_then(|(layer, view)| view.warp(document, layer));
        let Some([a, b, c, d, tx, ty]) = warp else {
            return rects.to_vec();
        };
        // The warp says what each canvas point sees on the layer; the
        // layer's pixels show where its inverse takes them.
        let det = a * d - b * c;
        if det.abs() < 1e-9 {
            return vec![[0, 0, self.size[0], self.size[1]]];
        }
        let shown = |x: f32, y: f32| {
            let (x, y) = (x - tx, y - ty);
            [(d * x - b * y) / det, (a * y - c * x) / det]
        };
        let clamp = |value: f32, side: u32| value.clamp(0.0, side as f32) as u32;
        rects
            .iter()
            .filter_map(|&[x0, y0, x1, y1]| {
                let corners = [
                    shown(x0 as f32, y0 as f32),
                    shown(x1 as f32, y0 as f32),
                    shown(x0 as f32, y1 as f32),
                    shown(x1 as f32, y1 as f32),
                ];
                let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
                for [x, y] in corners {
                    low = [low[0].min(x), low[1].min(y)];
                    high = [high[0].max(x), high[1].max(y)];
                }
                let rect = [
                    clamp(low[0].floor() - 1.0, self.size[0]),
                    clamp(low[1].floor() - 1.0, self.size[1]),
                    clamp(high[0].ceil() + 1.0, self.size[0]),
                    clamp(high[1].ceil() + 1.0, self.size[1]),
                ];
                (rect[0] < rect[2] && rect[1] < rect[3]).then_some(rect)
            })
            .collect()
    }

    /// Takes the picture as it is now as seen when the only change since
    /// the last look is to `painted` (a stroke's layer, written to
    /// although its pen moved too little to paint): no recomposite for
    /// that. Any other change is left for [`Self::sync`].
    pub fn accept(&mut self, document: &Document, painted: EntityId) {
        let signature = signature(document);
        let only = signature.len() == self.seen.len()
            && signature
                .iter()
                .zip(&self.seen)
                .all(|(now, seen)| now == seen || (now.0 == seen.0 && now.0 == painted));
        if only {
            self.seen = signature;
        }
    }

    /// Recomposites the rectangle `[x0, y0, x1, y1]` after an edit made in
    /// place, and takes the edit as seen.
    pub fn refresh(&mut self, document: &Document, rect: [u32; 4]) {
        if self.size == [0, 0] {
            self.sync(document);
            return;
        }
        let rect = [
            rect[0].min(self.size[0]),
            rect[1].min(self.size[1]),
            rect[2].min(self.size[0]),
            rect[3].min(self.size[1]),
        ];
        // The whole picture, while what every tile showed before the
        // edit is known: only the tiles that show something else now (a
        // layer moved or transformed redraws where it was and where it
        // is, not the picture).
        if rect == [0, 0, self.size[0], self.size[1]]
            && self
                .looks
                .as_ref()
                .is_some_and(|looks| looks.signature == self.seen)
            && signature(document) != self.seen
        {
            self.follow(document, None);
            return;
        }
        self.paint(document, rect);
        self.seen = signature(document);
    }

    /// Recomposites the rectangles `[x0, y0, x1, y1]` after an edit made in
    /// place (the tiles a stroke changed), gathering the layers once, and
    /// takes the edit as seen. `painted` is the layer the edit changed:
    /// the stacks under and over it are kept for the next refresh (see
    /// [`Focus`]).
    pub fn refresh_rects(
        &mut self,
        document: &Document,
        rects: &[[u32; 4]],
        painted: Option<EntityId>,
    ) {
        if self.size == [0, 0] {
            self.sync(document);
            return;
        }
        let [width, height] = self.size;
        let rects: Vec<[u32; 4]> = rects
            .iter()
            .map(|r| {
                [
                    r[0].min(width),
                    r[1].min(height),
                    r[2].min(width),
                    r[3].min(height),
                ]
            })
            .filter(|r| r[0] < r[2] && r[1] < r[3])
            .collect();
        if rects.is_empty() {
            return;
        }
        let bounds = rects
            .iter()
            .fold(rects[0], |[a, b, c, d], [x0, y0, x1, y1]| {
                [a.min(*x0), b.min(*y0), c.max(*x1), d.max(*y1)]
            });
        let mut layers = gather_view(document, RenderOptions::default(), self.view.as_ref());
        prepare(&mut layers, bounds);
        self.attach(&mut layers, false);
        let stride = width as usize * 4;
        let signature = signature(document);
        // The stacks of the tiles this refresh needs.
        let mut wanted = Vec::new();
        for [x0, y0, x1, y1] in &rects {
            for ty in y0 / FOCUS_TILE..=(y1 - 1) / FOCUS_TILE {
                for tx in x0 / FOCUS_TILE..=(x1 - 1) / FOCUS_TILE {
                    if !wanted.contains(&(tx, ty)) {
                        wanted.push((tx, ty));
                    }
                }
            }
        }
        let focus = self.kept_focus(&layers, painted, &signature, &wanted);
        // Each row's spans, then the rows painted on every core.
        let mut spans: Vec<Vec<(u32, u32)>> = vec![Vec::new(); (bounds[3] - bounds[1]) as usize];
        for [x0, y0, x1, y1] in &rects {
            for y in *y0..*y1 {
                spans[(y - bounds[1]) as usize].push((*x0, *x1));
            }
        }
        let area: usize = rects
            .iter()
            .map(|[x0, y0, x1, y1]| ((x1 - x0) * (y1 - y0)) as usize)
            .sum();
        let band = &mut self.display[bounds[1] as usize * stride..bounds[3] as usize * stride];
        rows(band, stride, bounds[1], area, |y, row| {
            for &(x0, x1) in &spans[(y - bounds[1]) as usize] {
                match &focus {
                    Some((focus, index, flat)) => {
                        focused_span(&layers, focus, *index, *flat, y, x0, x1, row);
                    }
                    None => composite_span(&layers, y, x0, x1, row),
                }
            }
        });
        if focus.is_some() {
            self.roughly(&rects);
        }
        self.focus = focus.map(|(focus, _, _)| focus);
        self.record(rects);
        self.seen = signature;
    }
}
