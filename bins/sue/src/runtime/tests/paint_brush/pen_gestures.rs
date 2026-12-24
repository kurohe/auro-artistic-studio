/// What a drag leaves when the button is let go somewhere the pointer was
/// never reported to have moved to: with `before` run first, the tool
/// picked by `tool`, the drag from `from` to `to` let go at `lift`, and
/// `after` run last.
fn gesture(
    tag: &str,
    before: bool,
    tool: &[&str],
    modifiers: egui::Modifiers,
    [to, lift]: [egui::Vec2; 2],
    after: &[&str],
) -> Vec<([i64; 2], usize, Vec<u8>)> {
    let mut paint = Paint::new(tag);
    let from = paint.middle() - vec2(100.0, 40.0);
    if before {
        // Something to move: a short line of the pen.
        paint.drag(
            from,
            from + vec2(60.0, 0.0),
            from + vec2(60.0, 0.0),
            egui::Modifiers::NONE,
        );
    }
    for command in tool {
        paint.command(command);
    }
    paint.drag(from, from + to, from + lift, modifiers);
    for command in after {
        paint.command(command);
    }
    paint.settle(3);
    paint.layers()
}

/// A gesture to try: its name, whether something is drawn first, the
/// commands that pick its tool, the keys held, and the commands run after.
type Case = (
    &'static str,
    bool,
    &'static [&'static str],
    egui::Modifiers,
    &'static [&'static str],
);

/// A release event is the gesture's last position even when no move to it
/// came first: a rectangle selection, a straight line (the Figure tool's,
/// and a pen's with Shift), a gradient and Move Layer end where the button
/// was let go.
#[test]
fn sue_paint_gestures_end_where_the_button_is_let_go() {
    let (near, far) = (vec2(120.0, 60.0), vec2(150.0, 84.0));
    let plain = egui::Modifiers::NONE;
    let cases: [Case; 5] = [
        ("select", false, &["tool.selection"], plain, &["edit.fill"]),
        ("figure-line", false, &["tool.figure"], plain, &[]),
        (
            "shift-line",
            false,
            &["tool.pen"],
            egui::Modifiers::SHIFT,
            &[],
        ),
        ("gradient", false, &["tool.fill", "tool.fill"], plain, &[]),
        ("move-layer", true, &["tool.move_layer"], plain, &[]),
    ];
    for (name, before, tool, modifiers, after) in cases {
        let run = |tag: &str, ends: [egui::Vec2; 2]| {
            gesture(
                &format!("paint-end-{name}-{tag}"),
                before,
                tool,
                modifiers,
                ends,
                after,
            )
        };
        let short = run("short", [near, near]);
        let long = run("long", [far, far]);
        let let_go = run("let-go", [near, far]);
        assert!(
            short != long,
            "{name}: the gesture's end shows in the picture"
        );
        assert!(
            let_go == long,
            "{name}: let go past the last move, it ends where it was let go"
        );
    }
}

/// A brush stroke too: its line reaches where the button was let go.
#[test]
fn sue_paint_a_stroke_reaches_where_the_button_is_let_go() {
    let last = |tag: &str, lift: f32| {
        let mut paint = Paint::new(tag);
        let from = paint.middle() - vec2(100.0, 0.0);
        let to = from + vec2(120.0, 0.0);
        paint.drag(from, to, to + vec2(lift, 0.0), egui::Modifiers::NONE);
        paint.profile().last().map_or(0, |(x, _)| *x)
    };
    let (at_move, past) = (
        last("paint-stroke-lift-0", 0.0),
        last("paint-stroke-lift-40", 40.0),
    );
    assert!(at_move > 0, "the stroke was painted");
    assert!(
        past >= at_move + 10,
        "let go 40 points on, the line ends at {past}, not at {at_move}"
    );
}

/// One frame of a sheet stroke: how far the pen moves in it (points) and
/// how hard it presses.
type Leg = (egui::Vec2, f32);

/// Sue Paint with a bigger G-pen, so a line's width can be read. The
/// brush engine draws it: it is what Sue Paint paints with.
fn new_engine(tag: &str) -> Paint {
    let mut paint = Paint::new(tag);
    for _ in 0..8 {
        paint.step(vec![key(egui::Key::CloseBracket, egui::Modifiers::NONE)]);
    }
    paint
}

/// A sample of the pen's stream at `pos` and `time`, pressing `pressure`.
fn packet(kind: stylus::PenKind, pos: Pos2, time: f64, pressure: Option<f32>) -> stylus::PenSample {
    let mut sample = stylus::PenSample::at(PenSource::WinTab, [pos.x, pos.y], time);
    sample.kind = kind;
    sample.pressure = pressure;
    sample
}

/// With no sample of the pen's stream (a script of pointer events), the
/// pointer's events are the new engine's samples; its end is no blob.
#[test]
fn sue_paint_the_new_engine_draws_from_pointer_events_too() {
    let mut paint = new_engine("paint-engine-pointer");
    let start = paint.middle() - vec2(120.0, 0.0);
    paint.step(vec![
        egui::Event::PointerMoved(start),
        button(start, true, egui::Modifiers::NONE),
    ]);
    let mut at = start;
    for _ in 0..30 {
        at += vec2(8.0, 0.0);
        paint.step(vec![egui::Event::PointerMoved(at)]);
    }
    let end = at + vec2(3.0, 0.0);
    paint.step(vec![
        egui::Event::PointerMoved(end),
        button(end, false, egui::Modifiers::NONE),
    ]);
    paint.settle(2);
    let profile = paint.profile();
    let (middle, end) = middle_and_end(&profile);
    assert!(
        end <= middle + 1,
        "the end ({end} px) is no blob over the middle ({middle} px)"
    );
    paint.command("edit.undo");
    assert!(paint.profile().is_empty(), "the stroke was one undo step");
}

// The brush engine is what Sue Paint paints with (P4-1a): the strokes
// the compositor cannot show live (a mask, a selection, locked
// transparent pixels) are laid straight into their rasters, Shift draws
// a straight line, a layer with keyframes on takes no stroke, and old
// masks become gray when their picture opens.

impl Paint {
    /// The top layer's id.
    fn top(&self) -> sue_core::EntityId {
        let arena = &self.runtime.engine.world.arena;
        let picture = arena
            .iter()
            .find(|(_, entity)| sue_model::picture::is_picture(entity))
            .map(|(_, entity)| entity.id())
            .unwrap();
        sue_paint::doc::layers(arena, picture).last().unwrap().id
    }

    /// The top layer's mask: its pixel format and bytes.
    fn mask(&self) -> Option<(sue_core::PixelFormat, Vec<u8>)> {
        let arena = &self.runtime.engine.world.arena;
        let mask = sue_paint::doc::mask_of(arena, self.top())?;
        let raster = sue_paint::doc::raster(arena, mask)?;
        Some((raster.format(), raster.bytes()?.to_vec()))
    }

    /// A slow stroke from `from` to `to`, 6 points a frame, lifted where
    /// it last moved: no flick.
    fn slow(&mut self, from: Pos2, to: Pos2, modifiers: egui::Modifiers) {
        self.step(vec![egui::Event::PointerMoved(from)]);
        self.step(vec![button(from, true, modifiers)]);
        let frames = (from.distance(to) / 6.0).ceil().max(1.0) as usize;
        for index in 1..=frames {
            let at = from + (to - from) * (index as f32 / frames as f32);
            self.step(vec![egui::Event::PointerMoved(at)]);
        }
        self.step(vec![button(to, false, modifiers)]);
        self.settle(3);
    }

    /// The text of Sue's notice, if one shows.
    fn notice(&self) -> String {
        self.runtime
            .shell
            .message()
            .map(|(text, _)| text.to_owned())
            .unwrap_or_default()
    }
}

/// The Eraser on a layer's mask hides the layer where it goes, in the
/// mask's own gray pixels, and leaves the layer's pixels alone; the Pen
/// shows it again; each stroke is one undo step.
#[test]
fn sue_paint_strokes_on_a_mask_paint_its_gray_pixels() {
    let mut paint = new_engine("paint-engine-mask");
    paint.command("select.all");
    paint.command("edit.fill");
    paint.command("layer.mask.outside");
    paint.command("select.none");
    let layer = paint.layers().last().unwrap().2.clone();
    let (format, shown) = paint.mask().expect("a mask");
    assert_eq!(format, sue_core::PixelFormat::Gray8, "a new mask is gray");
    assert!(shown.iter().all(|&v| v == 255), "it shows the whole layer");
    paint.command("tool.eraser");
    let from = paint.middle() - vec2(120.0, 0.0);
    let to = paint.middle() + vec2(120.0, 0.0);
    paint.slow(from, to, egui::Modifiers::NONE);
    let (format, hidden) = paint.mask().unwrap();
    assert_eq!(format, sue_core::PixelFormat::Gray8);
    let gone = hidden.iter().filter(|&&v| v < 128).count();
    assert!(gone > 500, "the eraser hid a line of it: {gone} px");
    assert_eq!(
        paint.layers().last().unwrap().2,
        layer,
        "the layer's own pixels are untouched"
    );
    paint.command("tool.pen");
    paint.slow(from, to, egui::Modifiers::NONE);
    let (_, again) = paint.mask().unwrap();
    let back = again.iter().filter(|&&v| v < 128).count();
    assert!(back < gone / 4, "the pen shows it again: {back} px hidden");
    paint.command("edit.undo");
    assert_eq!(paint.mask().unwrap().1, hidden, "undo takes the pen back");
    paint.command("edit.undo");
    assert_eq!(paint.mask().unwrap().1, shown, "and the eraser");
    paint.command("edit.redo");
    assert_eq!(paint.mask().unwrap().1, hidden, "redo lays it again");
}

/// A mask that sits apart from its layer (its own place, or unlinked) is
/// painted where it sits on the canvas, not where the layer does.
#[test]
fn sue_paint_a_mask_apart_from_its_layer_is_painted_where_it_sits() {
    let mut paint = new_engine("paint-engine-mask-apart");
    let from = paint.middle() - vec2(120.0, 0.0);
    let to = paint.middle() + vec2(120.0, 0.0);
    paint.command("select.all");
    paint.command("layer.mask.outside");
    paint.command("select.none");
    paint.command("tool.eraser");
    // The first column of the mask an eraser stroke hides.
    let first = |paint: &mut Paint| {
        paint.slow(from, to, egui::Modifiers::NONE);
        let (_, bytes) = paint.mask().unwrap();
        let width = paint.layers().last().unwrap().1;
        let first = (0..width)
            .find(|&x| bytes.iter().skip(x).step_by(width).any(|&v| v < 128))
            .expect("the eraser hid some of it");
        paint.command("edit.undo");
        first
    };
    let at_layer = first(&mut paint);
    // The mask moved 40 pixels right of its layer.
    let mask = {
        let arena = &paint.runtime.engine.world.arena;
        sue_paint::doc::mask_of(arena, paint.top()).unwrap()
    };
    let mut edit = sue_paint::doc::Edit::new("Move").then(sue_core::txn::SetProperty::new(
        mask,
        sue_model::picture::X,
        40_i64,
    ));
    sue_core::ReversibleTransaction::apply(&mut edit, &mut paint.runtime.engine.world.arena)
        .unwrap();
    let apart = first(&mut paint);
    assert!(
        apart.abs_diff(at_layer - 40) <= 1,
        "the stroke landed where the mask sits: column {apart}, with the layer {at_layer}"
    );
}

/// A stroke stays inside the selection: it is cut where the selection
/// ends, and its undo takes it all back.
#[test]
fn sue_paint_a_stroke_stays_inside_the_selection() {
    let mut paint = new_engine("paint-engine-selection");
    let middle = paint.middle();
    let (from, to) = (middle - vec2(120.0, 0.0), middle + vec2(120.0, 0.0));
    paint.slow(from, to, egui::Modifiers::NONE);
    let whole = paint.profile();
    assert!(whole.len() > 100, "the stroke was drawn");
    paint.command("edit.undo");
    // The selection: the stroke's left half.
    paint.command("tool.selection");
    paint.drag(
        middle - vec2(200.0, 80.0),
        middle + vec2(0.0, 80.0),
        middle + vec2(0.0, 80.0),
        egui::Modifiers::NONE,
    );
    paint.command("tool.pen");
    paint.slow(from, to, egui::Modifiers::NONE);
    let cut = paint.profile();
    assert!(!cut.is_empty(), "the selected part was drawn");
    let (first, last) = (cut[0].0, cut[cut.len() - 1].0);
    assert!(first.abs_diff(whole[0].0) <= 2, "it starts where it did");
    let middle_x = (whole[0].0 + whole[whole.len() - 1].0) / 2;
    assert!(
        last.abs_diff(middle_x) <= 4,
        "it ends where the selection does: {last}, the middle {middle_x}"
    );
    paint.command("edit.undo");
    assert!(paint.profile().is_empty(), "one undo step takes it back");
}

/// With the layer's transparent pixels locked, a stroke paints only where
/// the layer has paint already: crossing a line adds no pixel.
#[test]
fn sue_paint_locked_transparent_pixels_stay_transparent() {
    let mut paint = new_engine("paint-engine-lock");
    let middle = paint.middle();
    paint.slow(
        middle - vec2(120.0, 0.0),
        middle + vec2(120.0, 0.0),
        egui::Modifiers::NONE,
    );
    let inked = paint.ink();
    paint.command("layer.toggle.lock_alpha");
    paint.slow(
        middle - vec2(0.0, 100.0),
        middle + vec2(0.0, 100.0),
        egui::Modifiers::NONE,
    );
    assert_eq!(paint.ink(), inked, "no pixel was added off the line");
}

/// Shift and a drag draw one straight line from the press to the lift,
/// whatever way the pen went between.
#[test]
fn sue_paint_shift_draws_a_straight_line() {
    let mut paint = new_engine("paint-engine-shift");
    let from = paint.middle() - vec2(150.0, 0.0);
    let shift = egui::Modifiers::SHIFT;
    paint.step(vec![egui::Event::PointerMoved(from)]);
    paint.step(vec![button(from, true, shift)]);
    let legs = [
        vec2(0.0, 0.0),
        vec2(60.0, 60.0),
        vec2(120.0, -70.0),
        vec2(300.0, 0.0),
    ];
    for leg in legs.windows(2) {
        for step in 1..=10 {
            let at = from + leg[0] + (leg[1] - leg[0]) * (step as f32 / 10.0);
            paint.step(vec![egui::Event::PointerMoved(at)]);
        }
    }
    let to = from + vec2(300.0, 0.0);
    paint.step(vec![button(to, false, shift)]);
    paint.settle(3);
    let ink = paint.ink();
    assert!(!ink.is_empty(), "the line was drawn");
    let (top, bottom) = (
        ink.iter().map(|(_, y)| *y).min().unwrap(),
        ink.iter().map(|(_, y)| *y).max().unwrap(),
    );
    let thick = paint
        .profile()
        .iter()
        .map(|(_, thick)| *thick)
        .max()
        .unwrap();
    assert!(
        bottom - top <= thick + 4,
        "one straight line, not the way the pen went: rows {top} to {bottom}, {thick} px thick"
    );
    assert!(paint.profile().len() > 150, "from the press to the lift");
}

/// A layer whose keyframes are on takes no stroke: nothing is painted,
/// nothing goes on the undo stack, and a notice says why.
#[test]
fn sue_paint_a_layer_with_keyframes_on_refuses_strokes() {
    let mut paint = new_engine("paint-engine-keyframes");
    let layer = paint.top();
    let mut on = sue_paint::anim::motion::enable_keyframes(layer, true);
    sue_core::ReversibleTransaction::apply(&mut on, &mut paint.runtime.engine.world.arena).unwrap();
    let depth = paint.runtime.engine.history.depth();
    let middle = paint.middle();
    paint.slow(
        middle - vec2(100.0, 0.0),
        middle + vec2(100.0, 0.0),
        egui::Modifiers::NONE,
    );
    assert!(paint.profile().is_empty(), "nothing was painted");
    assert_eq!(
        paint.runtime.engine.history.depth(),
        depth,
        "nothing to undo"
    );
    assert!(
        paint.notice().to_lowercase().contains("keyframes"),
        "a notice says why: {:?}",
        paint.notice()
    );
}

/// One stroke of the strokes sheet: its frames (how far the pen moves in
/// each, in points, and how hard it presses) and how long it rests before
/// it lifts.
type SheetStroke = (&'static str, Vec<(egui::Vec2, f32)>);

/// The Blend tool on a layer's mask blends the mask: a hard edge the
/// eraser left goes soft, the layer's own pixels stay, and the drag is
/// one undo step (the Crash Course softens a mask so).
#[test]
fn sue_paint_the_blend_tool_softens_a_mask() {
    let mut paint = new_engine("paint-engine-blend-mask");
    paint.command("select.all");
    paint.command("edit.fill");
    paint.command("layer.mask.outside");
    paint.command("select.none");
    paint.command("tool.eraser");
    let middle = paint.middle();
    paint.slow(
        middle - vec2(150.0, 0.0),
        middle + vec2(150.0, 0.0),
        egui::Modifiers::NONE,
    );
    let layer = paint.layers().last().unwrap().2.clone();
    let (_, hard) = paint.mask().unwrap();
    let soft = |values: &[u8]| values.iter().filter(|&&v| v > 8 && v < 247).count();
    paint.command("tool.blend");
    for row in -2..=2 {
        let y = row as f32 * 6.0;
        paint.slow(
            middle - vec2(100.0, 40.0 - y),
            middle + vec2(100.0, 40.0 + y),
            egui::Modifiers::NONE,
        );
    }
    let (format, blended) = paint.mask().unwrap();
    assert_eq!(format, sue_core::PixelFormat::Gray8, "still a gray mask");
    assert!(
        soft(&blended) > soft(&hard) + 100,
        "the edge went soft: {} soft values, {} before",
        soft(&blended),
        soft(&hard)
    );
    assert_eq!(
        paint.layers().last().unwrap().2,
        layer,
        "the layer is untouched"
    );
    for _ in 0..5 {
        paint.command("edit.undo");
    }
    assert_eq!(paint.mask().unwrap().1, hard, "each drag was one undo step");
}

/// With the layer's transparent pixels locked, a stroke across a line
/// recolors the line where it crosses (and adds nothing off it).
#[test]
fn sue_paint_locked_transparent_pixels_still_take_paint() {
    let mut paint = new_engine("paint-engine-lock-paints");
    let middle = paint.middle();
    paint.slow(
        middle - vec2(120.0, 0.0),
        middle + vec2(120.0, 0.0),
        egui::Modifiers::NONE,
    );
    let before = paint.layers().last().unwrap().2.clone();
    paint.command("layer.toggle.lock_alpha");
    // The sub color (white), so the crossing shows.
    paint.command("color.swap");
    paint.slow(
        middle - vec2(0.0, 100.0),
        middle + vec2(0.0, 100.0),
        egui::Modifiers::NONE,
    );
    let after = paint.layers().last().unwrap().2.clone();
    let alphas = |bytes: &[u8]| bytes.iter().skip(3).step_by(4).copied().collect::<Vec<_>>();
    assert_eq!(alphas(&after), alphas(&before), "no alpha changed");
    let recolored = before
        .chunks(4)
        .zip(after.chunks(4))
        .filter(|(a, b)| a[3] > 0 && a[..3] != b[..3])
        .count();
    assert!(
        recolored > 50,
        "the crossing took the new color: {recolored} px"
    );
}

/// The Blend tool on a layer with keyframes on is refused like a brush:
/// nothing changes and nothing goes on the undo stack.
#[test]
fn sue_paint_a_layer_with_keyframes_on_refuses_the_blend_tool() {
    let mut paint = new_engine("paint-engine-keyframes-blend");
    let middle = paint.middle();
    paint.slow(
        middle - vec2(120.0, 0.0),
        middle + vec2(120.0, 0.0),
        egui::Modifiers::NONE,
    );
    let layer = paint.top();
    let mut on = sue_paint::anim::motion::enable_keyframes(layer, true);
    sue_core::ReversibleTransaction::apply(&mut on, &mut paint.runtime.engine.world.arena).unwrap();
    let before = paint.layers().last().unwrap().2.clone();
    let depth = paint.runtime.engine.history.depth();
    paint.command("tool.blend");
    paint.slow(
        middle - vec2(0.0, 60.0),
        middle + vec2(0.0, 60.0),
        egui::Modifiers::NONE,
    );
    assert_eq!(paint.layers().last().unwrap().2, before, "nothing blended");
    assert_eq!(
        paint.runtime.engine.history.depth(),
        depth,
        "nothing to undo"
    );
    assert!(
        paint.notice().to_lowercase().contains("keyframes"),
        "a notice says why: {:?}",
        paint.notice()
    );
}
