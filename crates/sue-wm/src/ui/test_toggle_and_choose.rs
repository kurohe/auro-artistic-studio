use egui::accesskit::{Role as NodeRole, Toggled};
use egui::{Event, FullOutput, Ui};

use super::super::button::testkit::{
    Bench, default_theme, key, moving, node, over,
};
use super::*;
use crate::ui::contrast;

#[test]
fn every_mark_and_chip_reads_in_every_state() {
    for (id, theme) in [("default", default_theme())] {
        for (state, visual) in Visual::STATES {
            let colors = mark_colors(&theme, visual);
            // An empty box, ring or track stands out from what it lies
            // on (3 to 1, the rule for edges), and so does a solid
            // one; the mark on a solid one stands out from it.
            let least = if visual.enabled { 3.0 } else { 2.0 };
            for level in 0..=2 {
                let surface = theme.surface(level);
                let edge = contrast(colors.edge, over(surface, colors.under));
                assert!(edge >= least, "{id}: {state} edge on {level}: {edge:.2}");
                let solid = contrast(colors.solid, surface);
                assert!(solid >= least, "{id}: {state} solid on {level}: {solid:.2}");
            }
            let mark = contrast(colors.inverse, colors.solid);
            assert!(mark >= least, "{id}: {state} mark: {mark:.2}");
        }
        // A chip's label reads in every state, lit or not.
        for on in [false, true] {
            for (state, visual) in Visual::STATES {
                let (fill, ink) = chip(0, "Sketches", on).colors(&theme, visual);
                let least = if visual.enabled { 4.5 } else { 2.5 };
                for level in 0..=2 {
                    let ratio = contrast(ink, over(theme.surface(level), fill));
                    assert!(
                        ratio >= least,
                        "{id}: chip on={on} {state} on {level}: {ratio:.2}"
                    );
                }
            }
        }
    }
}

#[test]
fn on_and_off_differ_by_shape_and_every_state_differs() {
    let theme = default_theme();
    for (state, visual) in Visual::STATES {
        let colors = mark_colors(&theme, visual);
        // On is solid where off is open: never a shade alone.
        assert_ne!(colors.solid, colors.under, "{state}");
    }
    let [rest, hover, pressed, ..] = Visual::STATES.map(|(_, visual)| visual);
    for (a, b, what) in [(rest, hover, "hover"), (hover, pressed, "press")] {
        let (one, two) = (mark_colors(&theme, a), mark_colors(&theme, b));
        assert!(
            one.edge != two.edge || one.under != two.under,
            "an empty mark changes on {what}"
        );
        assert_ne!(one.solid, two.solid, "a solid mark changes on {what}");
        for on in [false, true] {
            let chip = chip(0, "Tag", on);
            assert_ne!(
                chip.colors(&theme, a),
                chip.colors(&theme, b),
                "a chip on={on} changes on {what}"
            );
        }
    }
    assert_ne!(
        chip(0, "Tag", true).colors(&theme, rest),
        chip(0, "Tag", false).colors(&theme, rest),
        "a lit chip is told from an unlit one"
    );
}

#[test]
fn choices_tell_assistive_technology_what_they_are() {
    let mut bench = Bench::new(true);
    let (_, output) = bench.frame(Density::Regular, Vec::new(), |ui, theme| {
        let _ = checkbox("grid", "Grid", true).show(ui, theme);
        let _ = checkbox("rulers", "Rulers", false).show(ui, theme);
        let _ = checkbox("layers", "All layers", Check::Mixed).show(ui, theme);
        let _ = radio("portrait", "Portrait", false).show(ui, theme);
        let _ = radio("landscape", "Landscape", true).show(ui, theme);
        let _ = switch("autosave", "Autosave", true).show(ui, theme);
        let _ = switch("sync", "Sync", false)
            .enabled(false)
            .bare()
            .show(ui, theme);
        let _ = segmented("views", &["Pages", "Outline"], Some(1)).show(ui, theme);
        let _ = segmented("marks", &["Favorites"], Some(0))
            .icons(&[Icon::Star])
            .icons_only()
            .show(ui, theme);
        let _ = chip("ink", "ink", true)
            .removable("Remove the tag")
            .show(ui, theme);
    });
    assert_eq!(
        node(&output, "Grid"),
        (
            NodeRole::CheckBox,
            "Grid".to_owned(),
            Some(Toggled::True),
            false
        )
    );
    assert_eq!(node(&output, "Rulers").2, Some(Toggled::False));
    assert_eq!(node(&output, "All layers").0, NodeRole::CheckBox);
    assert_ne!(node(&output, "All layers").2, Some(Toggled::True));
    assert_ne!(node(&output, "All layers").2, Some(Toggled::False));
    assert_eq!(node(&output, "Portrait").0, NodeRole::RadioButton);
    assert_eq!(node(&output, "Landscape").2, Some(Toggled::True));
    assert_eq!(node(&output, "Autosave").0, NodeRole::Switch);
    assert_eq!(node(&output, "Autosave").2, Some(Toggled::True));
    // A bare switch is still named, and says it is disabled.
    assert_eq!(node(&output, "Sync").0, NodeRole::Switch);
    assert!(node(&output, "Sync").3);
    assert_eq!(node(&output, "Outline").0, NodeRole::RadioButton);
    assert_eq!(node(&output, "Outline").2, Some(Toggled::True));
    assert_eq!(node(&output, "Pages").2, Some(Toggled::False));
    // An answer shown by its icon alone still has its name.
    assert_eq!(node(&output, "Favorites").0, NodeRole::RadioButton);
    assert_eq!(node(&output, "ink").2, Some(Toggled::True));
    assert_eq!(node(&output, "Remove the tag").0, NodeRole::Button);
}

#[test]
fn choices_take_the_sizes_of_their_density() {
    let mut bench = Bench::new(true);
    for density in Density::ALL {
        let ((marks, strip, wide, room), _) = bench.frame(density, Vec::new(), |ui, theme| {
            let room = ui.available_width();
            // Kept off the top edge, where the window would clip
            // the grown hit area of a chip lower than it.
            ui.add_space(theme.space(Space::S4));
            let removable = chip("ink", "ink", false)
                .removable("Remove the tag")
                .show(ui, theme);
            let cross = ui
                .ctx()
                .read_response(removable.response.id.with("sue-chip-remove"));
            let marks = [
                checkbox("grid", "Grid", true).show(ui, theme),
                radio("one", "One", true).show(ui, theme),
                switch("auto", "Auto", true).show(ui, theme),
                chip("tag", "Tag", false).show(ui, theme).response,
                cross.expect("the cross was sensed"),
            ]
            .map(|response| (response.rect, response.interact_rect));
            let strip = segmented("views", &["A", "B"], Some(0))
                .show(ui, theme)
                .response
                .rect;
            let wide = segmented("wide", &["A", "B"], Some(0))
                .full_width()
                .show(ui, theme)
                .response
                .rect;
            (marks, strip, wide, room)
        });
        for (drawn, _) in &marks[..3] {
            assert_eq!(drawn.height(), density.row(), "{density:?}");
        }
        assert_eq!(strip.height(), density.control_height(), "{density:?}");
        assert_eq!(wide.width(), room, "{density:?}");
        // Nothing is harder to hit than the density allows.
        for (drawn, hit) in marks {
            assert!(hit.contains_rect(drawn), "{density:?}");
            assert!(
                hit.width() >= density.min_hit() && hit.height() >= density.min_hit(),
                "{density:?}: {hit:?}"
            );
        }
    }
    // The marks grow with the density.
    let sizes = Density::ALL.map(|density| (box_size(density), track_size(density)));
    assert!(sizes.windows(2).all(|pair| pair[0].0.x < pair[1].0.x));
    assert!(sizes.windows(2).all(|pair| pair[0].1.y < pair[1].1.y));
}

/// The controls the click test clicks, top to bottom.
fn column(ui: &mut Ui, theme: &Theme) -> Vec<Response> {
    vec![
        checkbox("grid", "Grid", false).show(ui, theme),
        radio("one", "One", false).show(ui, theme),
        switch("auto", "Auto", false).show(ui, theme),
        switch("off", "Off", false).enabled(false).show(ui, theme),
        chip("tag", "A tag", false).show(ui, theme).response,
    ]
}

#[test]
fn a_click_on_the_label_asks_to_change_the_choice() {
    let mut bench = Bench::new(true);
    let (shown, _) = bench.frame(Density::Regular, Vec::new(), column);
    let places: Vec<Rect> = shown.iter().map(|response| response.rect).collect();
    for (index, place) in places.iter().enumerate() {
        // Near the end of the label, far from the mark: the whole row
        // is what a click aims at.
        let at = pos2(place.right() - 4.0, place.center().y);
        let clicked = bench.click(at, Density::Regular, |ui, theme| {
            column(ui, theme)
                .iter()
                .map(Response::clicked)
                .collect::<Vec<_>>()
        });
        let expected: Vec<bool> = (0..places.len())
            .map(|at| at == index && index != 3)
            .collect();
        assert_eq!(clicked, expected, "a click on control {index}");
    }
}

#[test]
fn a_chip_goes_by_its_cross_or_by_delete_and_flips_by_its_body() {
    let mut bench = Bench::new(true);
    let show = |ui: &mut Ui, theme: &Theme| {
        chip("tag", "A tag", false)
            .removable("Remove")
            .show(ui, theme)
    };
    let (shown, _) = bench.frame(Density::Regular, Vec::new(), show);
    let rect = shown.response.rect;
    let cross = bench.click(
        pos2(rect.right() - rect.height() / 2.0, rect.center().y),
        Density::Regular,
        show,
    );
    assert!(cross.removed, "the cross removes");
    assert!(!cross.response.clicked(), "and does not flip");
    let body = bench.click(
        pos2(rect.left() + 6.0, rect.center().y),
        Density::Regular,
        show,
    );
    assert!(!body.removed && body.response.clicked(), "the body flips");
    // From the keyboard: Tab to it, then Delete.
    bench.click(pos2(700.0, 500.0), Density::Regular, show);
    let _ = bench.frame(Density::Regular, vec![key(Key::Tab)], show);
    let (focused, _) = bench.frame(Density::Regular, Vec::new(), show);
    assert!(focused.response.has_focus(), "Tab reaches the chip");
    let (gone, _) = bench.frame(Density::Regular, vec![key(Key::Delete)], show);
    assert!(gone.removed, "Delete removes the focused chip");
    // A chip with no cross keeps itself.
    let plain = |ui: &mut Ui, theme: &Theme| chip("plain", "Plain", false).show(ui, theme);
    let _ = bench.frame(Density::Regular, vec![key(Key::Tab)], plain);
    let (kept, _) = bench.frame(Density::Regular, vec![key(Key::Delete)], plain);
    assert!(!kept.removed);
}

/// One frame of a radio group of three of which the second is
/// disabled, answering with where the arrows moved focus and which
/// member holds it.
fn group(bench: &mut Bench, events: Vec<Event>, chosen: usize) -> (Option<usize>, [bool; 3]) {
    bench
        .frame(Density::Regular, events, |ui, theme| {
            let answers = [
                radio("a", "A", chosen == 0).show(ui, theme),
                radio("b", "B", chosen == 1).enabled(false).show(ui, theme),
                radio("c", "C", chosen == 2).show(ui, theme),
            ];
            let moved = rove(ui, &answers, Roving::Vertical);
            (moved, answers.map(|answer| answer.has_focus()))
        })
        .0
}

#[test]
fn the_arrow_keys_walk_a_radio_group_and_skip_what_is_disabled() {
    let mut bench = Bench::new(true);
    let _ = group(&mut bench, vec![key(Key::Tab)], 0);
    assert_eq!(group(&mut bench, Vec::new(), 0).1, [true, false, false]);
    // Down skips the disabled B and lands on C.
    assert_eq!(group(&mut bench, vec![key(Key::ArrowDown)], 0).0, Some(2));
    assert_eq!(
        group(&mut bench, Vec::new(), 2).1,
        [false, false, true],
        "focus followed the arrow"
    );
    // Down again wraps to A, and Up wraps back.
    assert_eq!(group(&mut bench, vec![key(Key::ArrowDown)], 2).0, Some(0));
    let _ = group(&mut bench, Vec::new(), 0);
    assert_eq!(group(&mut bench, vec![key(Key::ArrowUp)], 0).0, Some(2));
    let _ = group(&mut bench, Vec::new(), 2);
    assert_eq!(group(&mut bench, vec![key(Key::Home)], 2).0, Some(0));
    let _ = group(&mut bench, Vec::new(), 0);
    assert_eq!(group(&mut bench, vec![key(Key::End)], 0).0, Some(2));
    // Left and Right are not a vertical group's.
    let _ = group(&mut bench, Vec::new(), 2);
    assert_eq!(group(&mut bench, vec![key(Key::ArrowRight)], 2).0, None);
    assert_eq!(group(&mut bench, Vec::new(), 2).1, [false, false, true]);
}

/// One frame of a strip of three views with `chosen` holding.
fn views(bench: &mut Bench, events: Vec<Event>, chosen: usize) -> SegmentedResponse {
    bench
        .frame(Density::Regular, events, |ui, theme| {
            segmented("views", &VIEWS, Some(chosen)).show(ui, theme)
        })
        .0
}

#[test]
fn a_segmented_strip_answers_clicks_and_arrows() {
    let mut bench = Bench::new(true);
    let rect = views(&mut bench, Vec::new(), 0).response.rect;
    // A click on the last cell picks the last answer.
    let clicked = bench.click(
        pos2(rect.right() - 10.0, rect.center().y),
        Density::Regular,
        |ui, theme| segmented("views", &VIEWS, Some(0)).show(ui, theme),
    );
    assert_eq!(clicked.picked, Some(2));
    // A click does not move focus; Tab brings it to the first cell,
    // and the arrows pick from the cell that holds it, wrapping.
    let _ = views(&mut bench, vec![key(Key::Tab)], 2);
    let _ = views(&mut bench, Vec::new(), 2);
    assert_eq!(
        views(&mut bench, vec![key(Key::ArrowRight)], 2).picked,
        Some(1)
    );
    let _ = views(&mut bench, Vec::new(), 1);
    assert_eq!(
        views(&mut bench, vec![key(Key::ArrowLeft)], 1).picked,
        Some(0)
    );
    let _ = views(&mut bench, Vec::new(), 0);
    assert_eq!(
        views(&mut bench, vec![key(Key::ArrowLeft)], 0).picked,
        Some(2)
    );
    // Up and Down are not a strip's.
    let _ = views(&mut bench, Vec::new(), 2);
    assert_eq!(views(&mut bench, vec![key(Key::ArrowDown)], 2).picked, None);
    // A disabled strip answers nothing.
    let off = bench.click(
        pos2(rect.left() + 10.0, rect.center().y),
        Density::Regular,
        |ui, theme| {
            segmented("views", &VIEWS, Some(2))
                .enabled(false)
                .show(ui, theme)
        },
    );
    assert_eq!(off.picked, None);
}

#[test]
fn a_choice_is_named_by_its_salt_not_by_its_place() {
    let mut bench = Bench::new(true);
    let ids = |bench: &mut Bench, before: usize| {
        bench
            .frame(Density::Regular, Vec::new(), |ui, theme| {
                for line in 0..before {
                    ui.label(format!("line {line}"));
                }
                [
                    checkbox("a", "Same", true).show(ui, theme).id,
                    checkbox("b", "Same", true).show(ui, theme).id,
                    switch("c", "Switch", true).show(ui, theme).id,
                    chip("d", "Chip", true).show(ui, theme).response.id,
                    segmented("e", &["A"], Some(0)).show(ui, theme).response.id,
                ]
            })
            .0
    };
    let first = ids(&mut bench, 0);
    assert_eq!(first, ids(&mut bench, 4), "moving down keeps every id");
    assert_ne!(first[0], first[1], "two salts, two controls");
}

/// One frame of a switch, a checkbox and a strip, all showing `on`.
fn flips(bench: &mut Bench, on: bool) -> FullOutput {
    bench
        .frame(Density::Regular, Vec::new(), |ui, theme| {
            let _ = switch("auto", "Auto", on).show(ui, theme);
            let _ = checkbox("grid", "Grid", on).show(ui, theme);
            let _ = segmented("views", &VIEWS, Some(usize::from(on))).show(ui, theme);
        })
        .1
}

#[test]
fn a_flip_moves_then_rests_and_lands_at_once_when_motion_is_off() {
    let mut bench = Bench::new(false);
    let settles = |bench: &mut Bench, on: bool| (0..120).any(|_| !moving(&flips(bench, on)));
    assert!(settles(&mut bench, false), "at rest while nothing changes");
    assert!(moving(&flips(&mut bench, true)), "a flip moves");
    assert!(settles(&mut bench, true), "and comes to rest");
    // With instant transitions a flip lands in the frame it happens.
    let mut instant = Bench::new(true);
    assert!(settles(&mut instant, false));
    assert!(
        !moving(&flips(&mut instant, true)),
        "instant: no frames asked"
    );
}
