#[test]
fn sue_paint_audio_clip_settings_fade_out_ends_in_silence_and_undo_restores_it() {
    // The plan's test for Audio Clip Settings: a one second fade out ends
    // the clip in silence, as one undo step.
    let mut paint = PaintDriver::new("paint-audio-clip");
    walk(&mut paint);
    let picture = open_picture(&paint);
    let sound = |paint: &PaintDriver| {
        let sequence = timeline_of(paint);
        let track = sue_paint::anim::audio_tracks(&sequence)[0];
        let source = sequence.tracks[track].clips()[0].source;
        paint
            .runtime
            .engine
            .world
            .arena
            .get_by_id(source)
            .unwrap()
            .component(sue_core::ComponentKind::PCMFloat1D)
            .and_then(|component| component.as_pcm())
            .unwrap()
            .samples()
            .to_vec()
    };
    let loud = sound(&paint);
    let before = arena_bytes(&paint);
    paint.command("anim.audio.settings");
    paint.settle(3);
    fill(&mut paint, "Fade out", "1");
    press(&mut paint, egui::Key::Enter);
    let faded = sound(&paint);
    assert_eq!(faded.len(), loud.len(), "a fade keeps the length");
    let tail = &faded[faded.len() - 100..];
    assert!(
        tail.iter().all(|sample| sample.abs() < 0.01),
        "silence at the end"
    );
    let early = &faded[1000..2000];
    assert!(
        early.iter().any(|sample| sample.abs() > 0.3),
        "loud before the fade"
    );
    // The mix the timeline plays and exports ends in silence too.
    let mixed =
        sue_paint::anim::mix(&paint.runtime.engine.world.arena, &timeline_of(&paint)).unwrap();
    let samples = mixed.samples();
    assert!(
        samples[samples.len() - 200..]
            .iter()
            .all(|sample| sample.abs() < 0.01)
    );
    let after = arena_bytes(&paint);
    paint.step(vec![key(egui::Key::Z, egui::Modifiers::COMMAND)]);
    assert_eq!(sound(&paint), loud, "undo restores the sound");
    assert!(arena_bytes(&paint) == before, "and nothing else changed");
    paint
        .runtime
        .engine
        .history
        .redo(&mut paint.runtime.engine.world)
        .unwrap();
    assert!(arena_bytes(&paint) == after, "redo");
    // A cut shortens the clip with its sound; the volume stays on the
    // clip in decibels.
    paint.command("anim.audio.settings");
    paint.settle(3);
    fill(&mut paint, "Cut from the start", "0.5");
    fill(&mut paint, "Volume", "-6");
    press(&mut paint, egui::Key::Enter);
    let sequence = timeline_of(&paint);
    let track = sue_paint::anim::audio_tracks(&sequence)[0];
    let clip = &sequence.tracks[track].clips()[0];
    assert!(
        (clip.duration.seconds() - 1.5).abs() < 0.01,
        "{}",
        clip.duration.seconds()
    );
    assert!((sue_paint::anim::volume_of(clip) - 0.501).abs() < 0.01);
    let _ = picture;
}

#[test]
fn sue_paint_exports_sequences_cels_animated_pictures_and_sound_with_their_settings() {
    let mut paint = PaintDriver::new("paint-export-settings");
    walk(&mut paint);
    let root = paint.root.clone();
    // A25-11: Image Sequence: a prefix, a first number and a range.
    paint.command("file.export.sequence");
    paint.settle(3);
    let prefix = right_of(&paint, "File name prefix");
    type_into(&mut paint, prefix, "take_");
    fill(&mut paint, "First number", "10");
    fill(&mut paint, "Digits", "2");
    let range = right_of(&paint, "Frames");
    paint.step(vec![egui::Event::PointerMoved(range.center())]);
    paint.click_text("Every frame");
    paint.click_text("These frames");
    fill(&mut paint, "From frame", "3");
    fill(&mut paint, "To frame", "5");
    press(&mut paint, egui::Key::Enter);
    picked(&mut paint, "anim-sequence", &root.join("Walk.png"));
    for number in 10..13 {
        assert!(root.join(format!("take_{number}.png")).exists(), "{number}");
    }
    assert!(!root.join("take_13.png").exists(), "frames 3 to 5 only");
    // A25-10: the cels, a folder for each animation folder, so cel "1" of
    // two folders never overwrites the other.
    paint.command("anim.layer.folder");
    paint.command("anim.cel.new");
    paint.settle(2);
    paint.command("file.export.cels");
    paint.settle(3);
    press(&mut paint, egui::Key::Enter);
    picked(&mut paint, "anim-cels", &root.join("Cels.png"));
    let cel_files: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .filter(|entry| entry.path().join("1.png").exists())
        .collect();
    assert_eq!(cel_files.len(), 2, "two folders, each with its cel 1");
    // AB-12: an animated GIF that loops three times.
    paint.command("file.export.gif");
    paint.settle(3);
    fill(&mut paint, "Loop count", "3");
    // Tab left the keys on the next control, which Enter would press:
    // OK is clicked.
    paint.click_text("OK");
    picked(&mut paint, "anim-gif", &root.join("Walk.gif"));
    let gif = std::fs::read(root.join("Walk.gif")).unwrap();
    let at = gif
        .windows(11)
        .position(|window| window == b"NETSCAPE2.0")
        .unwrap();
    assert_eq!(u16::from_le_bytes([gif[at + 13], gif[at + 14]]), 3);
    // File, Export Animation, Audio: the timeline's sound through the
    // export dialog's sound page.
    paint.command("anim.export.audio");
    paint.settle(3);
    assert!(paint.rect_of("Export").is_some(), "{:?}", paint.texts);
    paint.click_text("Export");
    picked(&mut paint, "anim-sound", &root.join("Walk.wav"));
    let wav = std::fs::read(root.join("Walk.wav")).unwrap();
    assert_eq!(&wav[..4], b"RIFF");
    let read = sue_io::decode_audio(wav, Some("wav")).unwrap().0;
    assert!(read.pcm.frames() > 40_000, "the whole sound");
}

#[test]
fn sue_paint_timeline_picks_moves_copies_and_pastes_frames_by_drag() {
    // AB-3, TR-4, TR-5, A25-2, ABV-12, A25V-13.
    let mut paint = PaintDriver::new("paint-timeline-drag");
    paint.command("anim.layer.folder");
    paint.command("anim.cel.new");
    let texts = paint.settle(10);
    // Where frames sit: the ruler's numbers; where the track sits: its
    // name.
    let number = |name: &str| {
        texts
            .iter()
            // The Timeline under the canvas, not the Layer palette's cels.
            .filter(|(text, rect)| text == name && rect.top() > 700.0 && rect.left() < 1150.0)
            .map(|(_, rect)| *rect)
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .unwrap_or_else(|| panic!("frame {name} on the ruler: {texts:?}"))
    };
    let row = texts
        .iter()
        // The timeline's track, not the Layer palette's row (P4-5 names
        // the cel a folder shows there too).
        .find(|(text, rect)| {
            text.starts_with("Folder")
                && text.contains(':')
                && rect.top() > 700.0
                && rect.left() < 1100.0
        })
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| panic!("the track's name: {texts:?}"));
    // The ruler numbers every division line, six frames apart.
    let step = (number("7").left() - number("1").left()) / 6.0;
    let cell = |frame: u32| {
        Pos2::new(
            number("1").left() + step * (frame as f32 - 1.0) + step / 2.0,
            row.center().y + 4.0,
        )
    };
    // A drag across frames 1 to 3 picks them.
    paint.drag(cell(1), cell(3), egui::PointerButton::Primary);
    paint.command("anim.edit.copy");
    paint.settle(2);
    for _ in 0..9 {
        paint.command("anim.next");
    }
    paint.settle(2);
    // Paste lands at the frame shown: a click on the ruler goes there.
    paint.click_text("10");
    let before = arena_bytes(&paint);
    paint.command("anim.edit.paste");
    paint.settle(2);
    let sequence = timeline_of(&paint);
    let keys = sue_paint::anim::keys(&sequence.tracks[0], sequence.rate);
    let cel = keys[0].1.expect("cel 1");
    assert!(
        sue_paint::anim::cel_at(&sequence.tracks[0], sequence.rate, 9) == Some(cel),
        "pasted at frame 10: {keys:?}"
    );
    paint.step(vec![key(egui::Key::Z, egui::Modifiers::COMMAND)]);
    assert!(arena_bytes(&paint) == before, "paste undoes");
    // Pick frame 1 alone, then drag it to frame 6: it moves there.
    paint.command("anim.first");
    paint.settle(2);
    // A click on its cel picks it (nothing else is picked).
    let press = |pressed| egui::Event::PointerButton {
        pos: cell(1),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    paint.step(vec![egui::Event::PointerMoved(cell(1))]);
    paint.step(vec![press(true)]);
    paint.step(vec![press(false)]);
    paint.settle(2);
    paint.drag(cell(1), cell(6), egui::PointerButton::Primary);
    let sequence = timeline_of(&paint);
    assert!(
        sue_paint::anim::cel_at(&sequence.tracks[0], sequence.rate, 5) == Some(cel),
        "moved to frame 6: {:?}",
        sue_paint::anim::keys(&sequence.tracks[0], sequence.rate)
    );
    assert!(
        sue_paint::anim::cel_at(&sequence.tracks[0], sequence.rate, 0) != Some(cel),
        "frame 1 is left blank: {:?}",
        sue_paint::anim::keys(&sequence.tracks[0], sequence.rate)
    );
    // A right click names the folder's cels and offers the commands of
    // that frame (A25-23, TR-16, ABV-13).
    let at = cell(2);
    paint.step(vec![egui::Event::PointerMoved(at)]);
    paint.step(vec![egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }]);
    paint.step(vec![egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    let texts = paint.settle(3);
    for name in [
        "1",
        "New Animation Cel",
        "Split Clip",
        "Paste Frames",
        "Track Label",
    ] {
        assert!(
            texts.iter().any(|(text, _)| text == name),
            "{name}: {texts:?}"
        );
    }
}

/// A press and a release of the primary button at `at` with `modifiers`
/// held.
fn click_with(paint: &mut PaintDriver, at: Pos2, modifiers: egui::Modifiers) {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    paint.step(vec![
        egui::Event::ModifiersChanged(modifiers),
        egui::Event::PointerMoved(at),
    ]);
    paint.step(vec![egui::Event::ModifiersChanged(modifiers), button(true)]);
    paint.step(vec![
        egui::Event::ModifiersChanged(modifiers),
        button(false),
    ]);
    paint.step(vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
    paint.settle(2);
}

#[test]
fn sue_paint_timeline_holds_runs_double_clicks_and_thumbnails_by_hand() {
    // TR-5, A25V-13 (a picked cel's start dragged: the holds around it
    // change, with a line and the frame it lands on), ABV-12 (Shift and a
    // click picks a run), AB-25 (a double click on a cell shows the layer
    // picked there), A25-21 (Thumbnails: None makes the rows one line),
    // A25-23 (Delete at the top of the right-click menu).
    let mut paint = PaintDriver::new("paint-timeline-holds");
    paint.command("anim.timeline.new");
    paint.settle(2);
    press(&mut paint, egui::Key::Enter);
    paint.command("anim.layer.folder");
    paint.command("anim.cel.new");
    for _ in 0..3 {
        paint.command("anim.next");
    }
    paint.command("anim.cel.new");
    let texts = paint.settle(10);
    let header = timeline_header(&texts);
    // Inside the Timeline (the Layer palette beside it numbers its cels
    // too).
    let timeline = sue_wm::dock::bottom_row(&paint.ctx).expect("the Timeline is docked");
    let number = |texts: &[(String, egui::Rect)], name: &str| {
        texts
            .iter()
            .filter(|(text, rect)| {
                text == name
                    && rect.top() > header.bottom()
                    && rect.left() > 560.0
                    && timeline.contains(rect.center())
            })
            .map(|(_, rect)| *rect)
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .unwrap_or_else(|| panic!("frame {name} on the ruler: {texts:?}"))
    };
    let track_name = |texts: &[(String, egui::Rect)], start: &str| {
        texts
            .iter()
            .find(|(text, rect)| {
                text.starts_with(start) && rect.top() > header.bottom() && rect.left() < 560.0
            })
            .map(|(_, rect)| *rect)
            .unwrap_or_else(|| panic!("{start}'s track: {texts:?}"))
    };
    let row = track_name(&texts, "Folder 1");
    let (one, seven) = (number(&texts, "1"), number(&texts, "7"));
    let step = (seven.left() - one.left()) / 6.0;
    let cell = |frame: u32| {
        Pos2::new(
            one.left() + step * (frame as f32 - 1.0) + step / 2.0,
            row.center().y + 4.0,
        )
    };
    let shown = |paint: &PaintDriver| {
        let sequence = timeline_of(paint);
        let track = sue_paint::anim::folders(&sequence)[0];
        (0..10)
            .map(|frame| sue_paint::anim::cel_at(&sequence.tracks[track], sequence.rate, frame))
            .collect::<Vec<_>>()
    };
    let start = shown(&paint);
    let (first, second) = (start[0].expect("cel 1"), start[3].expect("cel 2"));
    assert_eq!(
        start[..4],
        [Some(first), Some(first), Some(first), Some(second)]
    );

    // TR-5: cel 2 picked by a click on its first frame (4), then its start
    // dragged to frame 7: cel 1 holds up to frame 6, as the line showed.
    click_at(&mut paint, cell(4));
    let before = arena_bytes(&paint);
    let depth = paint.runtime.engine.history.depth();
    let from = cell(4);
    let to = cell(7);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    paint.step(vec![egui::Event::PointerMoved(from)]);
    paint.step(vec![button(from, true)]);
    let mut label = false;
    for index in 1..=20 {
        let at = from + (to - from) * (index as f32 / 20.0);
        let texts = paint.step(vec![egui::Event::PointerMoved(at)]);
        // The frame it lands on, under the ruler while dragging.
        label |= index == 20
            && texts
                .iter()
                .any(|(text, rect)| text == "7" && rect.top() > one.bottom());
    }
    paint.step(vec![button(to, false)]);
    paint.settle(4);
    assert!(label, "the frame it lands on is named while dragging");
    let held = shown(&paint);
    assert_eq!(
        held[..8],
        [
            Some(first),
            Some(first),
            Some(first),
            Some(first),
            Some(first),
            Some(first),
            Some(second),
            Some(second)
        ],
        "cel 1 holds to frame 6, cel 2 starts at 7"
    );
    assert_eq!(paint.runtime.engine.history.depth(), depth + 1, "one step");
    // Dragged back past cel 1's start, it stops on frame 2.
    paint.drag(cell(7), cell(1), egui::PointerButton::Primary);
    let shorter = shown(&paint);
    assert_eq!(shorter[..3], [Some(first), Some(second), Some(second)]);
    paint.step(vec![key(egui::Key::Z, egui::Modifiers::COMMAND)]);
    paint.step(vec![key(egui::Key::Z, egui::Modifiers::COMMAND)]);
    paint.settle(2);
    assert!(arena_bytes(&paint) == before, "both drags undo");

    // ABV-12: from frame 1, Shift and a click on frame 3 picks frames 1
    // to 3; Delete Frames then empties those three.
    paint.command("anim.first");
    paint.settle(2);
    click_at(&mut paint, cell(1));
    click_with(&mut paint, cell(3), egui::Modifiers::SHIFT);
    let before = arena_bytes(&paint);
    paint.command("anim.edit.delete");
    paint.settle(2);
    let emptied = shown(&paint);
    assert_eq!(
        emptied[..4],
        [None, None, None, Some(second)],
        "{emptied:?}"
    );
    paint.step(vec![key(egui::Key::Z, egui::Modifiers::COMMAND)]);
    paint.settle(2);
    assert!(arena_bytes(&paint) == before, "Delete Frames undoes");

    // AB-25: cel 1 picked (a click on frame 1), a double click on frame 9
    // (cel 2 held there) shows cel 1 from there.
    click_at(&mut paint, cell(1));
    // Long enough apart that the next click is a click of its own.
    paint.settle(40);
    let at = cell(9);
    let press_at = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    paint.step(vec![egui::Event::PointerMoved(at)]);
    paint.step(vec![press_at(true)]);
    paint.step(vec![press_at(false)]);
    paint.step(vec![press_at(true)]);
    paint.step(vec![press_at(false)]);
    paint.settle(3);
    let sequence = timeline_of(&paint);
    let track = sue_paint::anim::folders(&sequence)[0];
    assert!(
        sue_paint::anim::keys(&sequence.tracks[track], sequence.rate).contains(&(8, Some(first))),
        "a key at frame 9: {:?}",
        sue_paint::anim::keys(&sequence.tracks[track], sequence.rate)
    );

    // A25-23: Delete Frames heads the right-click menu of a frame.
    let at = cell(2);
    let right = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    paint.step(vec![egui::Event::PointerMoved(at)]);
    paint.step(vec![right(true)]);
    paint.step(vec![right(false)]);
    let texts = paint.settle(3);
    assert!(
        texts.iter().any(|(text, _)| text == "Delete Frames"),
        "{texts:?}"
    );
    press(&mut paint, egui::Key::Escape);

    // A25-21: with no thumbnails the rows are one line, so the next
    // track's name comes up closer (with pictures it may be scrolled out of
    // sight altogether).
    let gap = |texts: &[(String, egui::Rect)]| {
        let folder = track_name(texts, "Folder 1").top();
        texts
            .iter()
            .find(|(text, rect)| {
                text.starts_with("Layer 1") && rect.top() > folder && rect.left() < 560.0
            })
            .map(|(_, rect)| rect.top() - folder)
    };
    let tall = gap(&paint.settle(3));
    paint.command("anim.thumbnails.none");
    let short = gap(&paint.settle(4)).expect("Layer 1's track in sight");
    assert!(
        tall.is_none_or(|tall| short < tall * 0.75),
        "rows shrink without thumbnails: {tall:?} then {short}"
    );
    assert!(short < 40.0, "one line a row: {short}");
}

#[test]
fn sue_paint_timeline_plays_its_range_reads_in_seconds_and_keeps_labels_and_keys() {
    // AB-13, A25-20, A25V-11, A25-21, TR-6, A25-16, TR-3, AB-1, AB-2.
    let mut paint = PaintDriver::new("paint-timeline-range");
    paint.command("anim.layer.folder");
    paint.command("anim.cel.new");
    paint.settle(4);
    let picture = open_picture(&paint);
    paint.command("anim.next");
    paint.command("anim.next");
    paint.command("anim.play_range.start");
    for _ in 0..3 {
        paint.command("anim.next");
    }
    paint.command("anim.play_range.end");
    let settings = sue_paint::anim::setup::Settings::of(&paint.runtime.engine.world.arena, picture);
    assert_eq!((settings.start, settings.end), (2, Some(5)));
    // Playback stays in the range: the bar reads the frame shown first.
    paint.command("anim.play");
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..60 {
        let texts = paint.step(Vec::new());
        if let Some((readout, _)) = texts.iter().find(|(text, _)| text.contains(" to ")) {
            let frame: u32 = readout
                .split_whitespace()
                .last()
                .map(|_| readout.split_whitespace().next().unwrap_or("0"))
                .and_then(|first| first.parse().ok())
                .unwrap_or(0);
            if frame > 0 {
                seen.insert(frame);
            }
        }
    }
    paint.command("anim.play");
    paint.settle(2);
    assert!(
        !seen.is_empty() && seen.iter().all(|frame| (3..=6).contains(frame)),
        "played frames 3 to 6 only: {seen:?}"
    );
    assert!(seen.len() >= 3, "and played them: {seen:?}");
    // Seconds and frames on the bar: frame 3 reads "0+03".
    paint.command("anim.time_unit.seconds");
    paint.command("anim.first");
    paint.command("anim.next");
    paint.command("anim.next");
    let texts_seconds = paint.settle(3);
    assert!(
        texts_seconds
            .iter()
            .any(|(text, _)| text.starts_with("0+03")),
        "{texts_seconds:?}"
    );
    // A label, named in its dialog, over its frame.
    paint.command("anim.label");
    paint.settle(3);
    fill(&mut paint, "Label at frame 3", "Contact");
    press(&mut paint, egui::Key::Enter);
    let texts = paint.settle(3);
    assert!(texts.iter().any(|(text, _)| text == "Contact"), "{texts:?}");
    // A track label for an in-between.
    paint.command("anim.track_label.inbetween");
    let sequence = timeline_of(&paint);
    assert_eq!(
        sue_paint::anim::editing::track_labels(&sequence.tracks[0]),
        vec![(2, sue_paint::anim::editing::TrackLabel::InBetween)]
    );
    // No thumbnails: the cels' rows shrink to one line.
    paint.command("anim.thumbnails.none");
    paint.settle(2);
    // A layer keyed at frame 3, Hold; undone with one step.
    paint.command("layer.new");
    // The new layer, wherever it went (inside the folder picked or not).
    let layer = paint
        .runtime
        .engine
        .world
        .arena
        .iter()
        .find(|(_, entity)| entity.name() == "Layer 2")
        .map(|(_, entity)| entity.id())
        .expect("Layer 2 was made");
    let before = arena_bytes(&paint);
    paint.command("anim.key.layer");
    paint.command("anim.key.ease.hold");
    let arena = &paint.runtime.engine.world.arena;
    let time = sue_core::Time::from_frames(2, timeline_of(&paint).rate);
    assert_eq!(
        sue_paint::anim::motion::ease_at(arena, layer, time),
        Some(sue_paint::anim::motion::Ease::Hold)
    );
    paint.step(vec![key(egui::Key::Z, egui::Modifiers::COMMAND)]);
    paint.step(vec![key(egui::Key::Z, egui::Modifiers::COMMAND)]);
    assert!(arena_bytes(&paint) == before, "keying undoes");
}

/// Hovers along the line `y` from `from` to `to` (in steps of 6 points)
/// and notes each tooltip that comes up with where it came up first: how
/// buttons drawn as icons alone are found by name, never by a fixed
/// place.
pub(super) fn tips_along(
    paint: &mut PaintDriver,
    y: f32,
    from: f32,
    to: f32,
) -> Vec<(String, Pos2)> {
    paint.step(vec![egui::Event::PointerMoved(Pos2::new(from, y - 300.0))]);
    let quiet: std::collections::HashSet<String> =
        paint.settle(3).into_iter().map(|(text, _)| text).collect();
    let mut found: Vec<(String, Pos2)> = Vec::new();
    let mut x = from;
    let mut first = true;
    while x < to {
        let at = Pos2::new(x, y);
        paint.step(vec![egui::Event::PointerMoved(at)]);
        let texts = paint.settle(if first { 45 } else { 8 });
        for (text, _) in texts {
            if !quiet.contains(&text) && !found.iter().any(|(known, _)| *known == text) {
                found.push((text, at));
                first = false;
            }
        }
        x += 6.0;
    }
    found
}

/// Where the tooltip holding `name` came up.
pub(super) fn tip(found: &[(String, Pos2)], name: &str) -> Pos2 {
    found
        .iter()
        .find(|(text, _)| text.contains(name))
        .map(|(_, at)| *at + vec2(3.0, 0.0))
        .unwrap_or_else(|| panic!("a button named {name:?}: {found:?}"))
}

/// A press and a release of the primary button at `at`.
pub(super) fn click_at(paint: &mut PaintDriver, at: Pos2) -> Vec<(String, egui::Rect)> {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    paint.step(vec![egui::Event::PointerMoved(at)]);
    paint.step(vec![button(true)]);
    paint.step(vec![button(false)]);
    paint.settle(4)
}

/// Every file under `dir`.
fn walk_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk_files(&path));
        } else {
            out.push(path);
        }
    }
    out
}

/// The Timeline palette's header tab, under the canvas.
fn timeline_header(texts: &[(String, egui::Rect)]) -> egui::Rect {
    texts
        .iter()
        .find(|(text, rect)| text == "Timeline" && rect.top() > 600.0)
        .map(|(_, rect)| *rect)
        .unwrap_or_else(|| panic!("the Timeline palette under the canvas: {texts:?}"))
}

#[test]
fn sue_paint_timeline_bar_ruler_and_names_read_as_they_should() {
    // X-5, AB-25, AB-14, TR-17, ABV-5, TRV-2, ABV-3, TRV-6, TRV-5,
    // A25V-19, ABV-23.
    let mut paint = PaintDriver::new("paint-timeline-bar");
    let texts = paint.settle(2);
    let header = timeline_header(&texts);
    // The bar's buttons, found by their tooltips: each has its name.
    let bar_y = header.bottom() + 24.0;
    let found = tips_along(&mut paint, bar_y, header.left() - 60.0, 1000.0);
    // X-5: New Animation Folder works before any timeline exists.
    let folder = tip(&found, "Animation Folder");
    click_at(&mut paint, folder);
    let made = paint
        .runtime
        .engine
        .world
        .arena
        .iter()
        .filter(|(_, entity)| {
            entity
                .property("folder.animation")
                .and_then(sue_core::Value::as_bool)
                == Some(true)
        })
        .count();
    assert_eq!(made, 1, "the button made an animation folder: {found:?}");
    let picture = open_picture(&paint);
    assert!(sue_paint::anim::timeline(&paint.runtime.engine.world.arena, picture).is_some());
    // AB-25: New Animation Cel is never grayed on a folder's track; it
    // makes cel 1, and a second cel at frame 4.
    let found = tips_along(&mut paint, bar_y, header.left() - 60.0, 1000.0);
    let new_cel = tip(&found, "New Animation Cel");
    click_at(&mut paint, new_cel);
    for _ in 0..3 {
        paint.command("anim.next");
    }
    click_at(&mut paint, new_cel);
    let sequence = timeline_of(&paint);
    assert_eq!(
        sue_paint::anim::keys(&sequence.tracks[0], sequence.rate).len(),
        2,
        "two cels keyed"
    );
    // The minus button deletes the key on the frame shown, and says so.
    assert!(
        found
            .iter()
            .any(|(text, _)| text.contains("Delete Keyframe")),
        "{found:?}"
    );
    // ABV-5, TRV-2: the track's header names the folder and the cel
    // showing: "Folder 1 : 2" at frame 4.
    let texts = paint.settle(3);
    assert!(
        texts.iter().any(|(text, _)| text == "Folder 1 : 2"),
        "{texts:?}"
    );
    // AB-14, TR-17: Specify Cels opens the list of the folder's cels.
    let specify = tip(&found, "Specify cels");
    let before_list = paint.settle(2);
    let texts = click_at(&mut paint, specify);
    assert!(
        texts.iter().any(|(text, _)| text == "Blank from here"),
        "the cel list: {texts:?}"
    );
    // Picking cel 1 there (the "1" the list drew) shows it from frame 4.
    let one = texts
        .iter()
        .filter(|(text, rect)| text == "1" && !before_list.iter().any(|(_, was)| was == rect))
        .map(|(_, rect)| rect.center())
        .next()
        .unwrap_or_else(|| panic!("cel 1 in the list: {texts:?}"));
    click_at(&mut paint, one);
    let sequence = timeline_of(&paint);
    let cel_one = sue_paint::anim::keys(&sequence.tracks[0], sequence.rate)[0].1;
    assert_eq!(
        sue_paint::anim::cel_at(&sequence.tracks[0], sequence.rate, 3),
        cel_one,
        "cel 1 shows from frame 4"
    );
    paint.step(vec![key(egui::Key::Z, egui::Modifiers::COMMAND)]);
    paint.settle(2);

    // ABV-3, TRV-6: seconds over the frames, numbers past the end in a
    // fainter ink, and the frame shown in the playhead (frame 4).
    let texts = paint.settle(3);
    let ruler: Vec<&String> = texts
        .iter()
        .filter(|(_, rect)| rect.top() > header.bottom() && rect.left() > 560.0)
        .map(|(text, _)| text)
        .collect();
    for name in ["0s", "1s", "25", "4"] {
        assert!(ruler.iter().any(|text| *text == name), "{name}: {ruler:?}");
    }
    // Zoomed in, every frame is numbered.
    for _ in 0..4 {
        paint.command("anim.zoom_in");
    }
    paint.command("anim.first");
    let texts = paint.settle(4);
    let numbered = |texts: &[(String, egui::Rect)], name: &str| {
        texts
            .iter()
            .find(|(text, rect)| {
                text == name && rect.top() > header.bottom() + 30.0 && rect.left() > 560.0
            })
            .map(|(_, rect)| *rect)
    };
    for name in ["2", "3", "5"] {
        assert!(
            numbered(&texts, name).is_some(),
            "frame {name} numbered when zoomed in: {texts:?}"
        );
    }
    // TRV-5: the frame under the pointer, over the ruler.
    let three = numbered(&texts, "3").unwrap().center();
    paint.step(vec![egui::Event::PointerMoved(three)]);
    let texts = paint.settle(45);
    assert!(texts.iter().any(|(text, _)| text == "Frame 3"), "{texts:?}");
    // A25V-19: while it plays, the bar reads the frames a second.
    paint.command("anim.play");
    let mut fps = false;
    for _ in 0..90 {
        let texts = paint.step(Vec::new());
        fps |= texts
            .iter()
            .any(|(text, _)| text.ends_with(" fps") && text.contains(" to "));
    }
    paint.command("anim.play");
    assert!(fps, "a frame rate on the bar while playing");
    // ABV-23: a sound's track and clip carry its file's name.
    std::fs::create_dir_all(&paint.root).unwrap();
    let tone: Vec<f32> = (0..48_000)
        .map(|index| (index as f32 * 0.05).sin() * 0.5)
        .collect();
    let tone = sue_core::PCMFloat1D::new(48_000, 1, tone).unwrap();
    let path = paint.root.join("Tone.wav");
    std::fs::write(&path, sue_io::encode_wav(&tone)).unwrap();
    let applet = AppletId::new(sue_paint::ID).unwrap();
    paint.runtime.request(
        ShellRequest::Picked {
            pick: FilePick::open(Some(applet), "anim-audio", "Import Audio"),
            path,
        },
        &mut NoTextures,
        paint.now,
    );
    // The rows one line tall, scrolled down (Alt and the wheel) to the
    // sound's, the last.
    paint.command("anim.thumbnails.none");
    paint.settle(2);
    let over = Pos2::new(header.left() + 300.0, header.bottom() + 100.0);
    paint.step(vec![egui::Event::PointerMoved(over)]);
    for _ in 0..4 {
        paint.step(vec![
            egui::Event::ModifiersChanged(egui::Modifiers::ALT),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -60.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::ALT,
            },
        ]);
    }
    paint.step(vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
    let texts = paint.settle(6);
    assert!(
        texts
            .iter()
            .filter(|(text, rect)| text.starts_with("Tone") && rect.top() > header.bottom())
            .count()
            >= 2,
        "the track and its clip: {texts:?}"
    );
}
