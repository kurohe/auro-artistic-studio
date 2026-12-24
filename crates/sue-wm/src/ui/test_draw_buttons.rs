use egui::accesskit::{Role as NodeRole, Toggled};
use egui::{FullOutput, Ui, pos2};

use super::testkit::{Bench, default_theme, moving, node, over, rects};
use super::*;

/// The colors of a button whose fill lies over `surface`, settled in
/// `visual`: (what is behind its text, its text).
fn seen(
    kind: ButtonKind,
    on: bool,
    theme: &Theme,
    visual: Visual,
    surface: Color32,
) -> (Color32, Color32) {
    let skin = skin(kind, on, theme, visual);
    (over(surface, skin.fill), skin.ink)
}

#[test]
fn every_button_reads_in_every_state() {
    for (id, theme) in [("default", default_theme())] {
        for kind in ButtonKind::ALL {
            for on in [false, true] {
                for (state, visual) in Visual::STATES {
                    for level in 0..=2 {
                        let surface = theme.surface(level);
                        let (under, ink) = seen(kind, on, &theme, visual, surface);
                        let ratio = contrast(ink, under);
                        let least = if visual.enabled { 4.5 } else { 2.5 };
                        assert!(
                            ratio >= least,
                            "{id}: {kind:?} on={on} {state} on surface {level}: \
                                 {ratio:.2} to 1"
                        );
                    }
                }
            }
        }
        // The ring around what holds focus stands out from every
        // surface it can lie on.
        for level in 0..=2 {
            assert!(contrast(theme.focus(), theme.surface(level)) >= 3.0, "{id}");
        }
    }
}

#[test]
fn hover_and_press_each_look_different() {
    for (id, theme) in [("default", default_theme())] {
        for kind in ButtonKind::ALL {
            for on in [false, true] {
                let looks: Vec<(Color32, Color32)> = Visual::STATES[..3]
                    .iter()
                    .map(|(_, visual)| seen(kind, on, &theme, *visual, theme.surface(1)))
                    .collect();
                assert_ne!(looks[0], looks[1], "{id}: {kind:?} on={on}: hover");
                assert_ne!(looks[1], looks[2], "{id}: {kind:?} on={on}: press");
            }
            // A toggle that is on is told from one that is off at rest.
            assert_ne!(
                seen(kind, true, &theme, Visual::REST, theme.surface(1)),
                seen(kind, false, &theme, Visual::REST, theme.surface(1)),
                "{id}: {kind:?}"
            );
        }
    }
}

#[test]
fn a_label_never_fades_out_while_a_hover_comes_and_goes() {
    for (id, theme) in [("default", default_theme())] {
        for kind in ButtonKind::ALL {
            for on in [false, true] {
                for step in 0..=20 {
                    let visual = Visual {
                        hover: step as f32 / 20.0,
                        ..Visual::REST
                    };
                    for level in 0..=2 {
                        let (under, ink) = seen(kind, on, &theme, visual, theme.surface(level));
                        let ratio = contrast(ink, under);
                        assert!(
                            ratio >= 3.0,
                            "{id}: {kind:?} on={on} hover {:.2} on surface {level}:                                  {ratio:.2} to 1",
                            visual.hover
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn buttons_take_the_sizes_of_their_density() {
    let mut bench = Bench::new(true);
    for density in Density::ALL {
        let (shown, _) = bench.frame(density, Vec::new(), |ui, theme| {
            let room = ui.available_width();
            let shown = [
                button("save", "Save").primary().show(ui, theme),
                icon_button("settings", Icon::Settings, "Settings").show(ui, theme),
                split_button("export", "Export", "More ways to export")
                    .show(ui, theme)
                    .main,
                button("wide", "As wide as the room")
                    .full_width()
                    .show(ui, theme),
            ]
            .map(|response| (response.rect, response.interact_rect));
            (shown, room)
        });
        let ([plain, icon, split, wide], room) = shown;
        assert_eq!(plain.0.height(), density.control_height(), "{density:?}");
        assert_eq!(
            icon.0.size(),
            Vec2::splat(density.icon_button()),
            "{density:?}"
        );
        assert_eq!(split.0.height(), density.control_height(), "{density:?}");
        assert_eq!(wide.0.width(), room, "{density:?}: the room");
        // Nothing is harder to hit than the density allows.
        for (drawn, hit) in [plain, icon, split, wide] {
            assert!(hit.contains_rect(drawn), "{density:?}");
            assert!(
                hit.width() >= density.min_hit() && hit.height() >= density.min_hit(),
                "{density:?}: {hit:?}"
            );
        }
    }
}

#[test]
fn a_long_label_is_cut_short_and_never_spills() {
    let mut bench = Bench::new(true);
    let label = "A label far longer than the room the caller left for it";
    let (_, output) = bench.frame(Density::Regular, Vec::new(), |ui, theme| {
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(120.0, 30.0));
        button("long", label).show_at(ui, rect, theme)
    });
    let mut widest = 0.0_f32;
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            widest = widest.max(text.pos.x + text.galley.size().x);
        }
    }
    assert!(widest > 0.0 && widest <= 130.0, "the text ends at {widest}");
    // The whole label is still what is read out.
    assert_eq!(node(&output, label).0, NodeRole::Button);
}

/// The parts the click test clicks, top to bottom.
fn column(ui: &mut Ui, theme: &Theme) -> Vec<Response> {
    let mut shown = vec![
        button("save", "Save").primary().show(ui, theme),
        button("off", "Not now").enabled(false).show(ui, theme),
    ];
    let split = split_button("export", "Export", "More ways to export").show(ui, theme);
    shown.push(split.main);
    shown.push(split.menu);
    shown.push(icon_button("star", Icon::Star, "Favorite").show(ui, theme));
    shown.push(link("guide", "Read the guide").show(ui, theme));
    shown
}

#[test]
fn a_click_lands_on_the_part_under_the_pointer() {
    let mut bench = Bench::new(true);
    let (shown, _) = bench.frame(Density::Regular, Vec::new(), column);
    let places: Vec<Rect> = shown.iter().map(|response| response.rect).collect();
    for (index, place) in places.iter().enumerate() {
        let clicked = bench.click(place.center(), Density::Regular, |ui, theme| {
            column(ui, theme)
                .iter()
                .map(Response::clicked)
                .collect::<Vec<_>>()
        });
        // The disabled button takes no click; every other part takes
        // its own and no other's.
        let expected: Vec<bool> = (0..places.len())
            .map(|at| at == index && index != 1)
            .collect();
        assert_eq!(clicked, expected, "a click on part {index}");
    }
}

#[test]
fn a_control_is_named_by_its_salt_not_by_its_place() {
    let mut bench = Bench::new(true);
    let ids = |bench: &mut Bench, before: usize| {
        bench
            .frame(Density::Regular, Vec::new(), |ui, theme| {
                for line in 0..before {
                    ui.label(format!("line {line}"));
                }
                [
                    button("a", "Same").show(ui, theme).id,
                    button("b", "Same").show(ui, theme).id,
                    icon_button("c", Icon::Star, "Star").show(ui, theme).id,
                ]
            })
            .0
    };
    let first = ids(&mut bench, 0);
    let moved = ids(&mut bench, 3);
    assert_eq!(first, moved, "moving down keeps every id");
    assert_ne!(first[0], first[1], "two salts, two controls");
}

#[test]
fn buttons_tell_assistive_technology_what_they_are() {
    let mut bench = Bench::new(true);
    let (_, output) = bench.frame(Density::Regular, Vec::new(), |ui, theme| {
        let _ = button("save", "Save").primary().show(ui, theme);
        let _ = toggle_button("snap", "Snap", true).show(ui, theme);
        let _ = toggle_button("grid", "Grid", false).show(ui, theme);
        let _ = button("off", "Not now").enabled(false).show(ui, theme);
        let _ = icon_button("star", Icon::Star, "Favorite")
            .selected(true)
            .show(ui, theme);
        let _ = split_button("export", "Export", "More ways to export").show(ui, theme);
        let _ = link("guide", "Read the guide").show(ui, theme);
    });
    assert_eq!(
        node(&output, "Save"),
        (NodeRole::Button, "Save".to_owned(), None, false)
    );
    assert_eq!(node(&output, "Snap").2, Some(Toggled::True));
    assert_eq!(node(&output, "Grid").2, Some(Toggled::False));
    assert!(node(&output, "Not now").3, "it says it is disabled");
    assert_eq!(node(&output, "Favorite").2, Some(Toggled::True));
    assert_eq!(node(&output, "Export").0, NodeRole::Button);
    assert_eq!(node(&output, "More ways to export").0, NodeRole::Button);
    assert_eq!(node(&output, "Read the guide").0, NodeRole::Link);
}

#[test]
fn buttons_at_rest_ask_for_no_frames() {
    let mut bench = Bench::new(false);
    let all = |ui: &mut Ui, theme: &Theme| {
        [
            button("save", "Save").primary().show(ui, theme).rect,
            split_button("export", "Export", "More")
                .show(ui, theme)
                .rect,
            icon_button("star", Icon::Star, "Star").show(ui, theme).rect,
            link("guide", "Guide").show(ui, theme).rect,
        ]
    };
    let settle = |bench: &mut Bench| {
        (0..60).any(|_| !moving(&bench.frame(Density::Regular, Vec::new(), all).1))
    };
    assert!(settle(&mut bench), "the buttons come to rest");
    // Under the pointer a fill fades in, then rests again.
    let (places, _) = bench.frame(Density::Regular, Vec::new(), all);
    for place in places {
        let (_, output) = bench.frame(
            Density::Regular,
            vec![egui::Event::PointerMoved(place.center())],
            all,
        );
        assert!(moving(&output), "a hover fades in at {place:?}");
        assert!(settle(&mut bench), "and then rests");
    }
    bench.away();
    assert!(settle(&mut bench), "and fades out to rest");
}

#[test]
fn every_kind_changes_when_pressed_and_an_open_menu_half_stays_down() {
    let theme = super::testkit::default_theme();
    let pressed = Visual {
        hover: 1.0,
        pressed: true,
        ..Visual::REST
    };
    for kind in ButtonKind::ALL {
        let up = skin(kind, false, &theme, Visual::REST);
        let down = skin(kind, false, &theme, pressed);
        assert_ne!(up, down, "{kind:?}");
    }
    // The open menu half is drawn held down with the pointer elsewhere.
    let mut bench = Bench::new(true);
    let (halves, output): ((Rect, Rect), FullOutput) =
        bench.frame(Density::Regular, Vec::new(), |ui, theme| {
            let split = split_button("export", "Export", "More")
                .open(true)
                .show(ui, theme);
            (split.main.rect, split.menu.rect)
        });
    let drawn = rects(&output);
    let fill_of = |place: Rect| {
        drawn
            .iter()
            .find(|(rect, fill, _)| *rect == place && *fill != Color32::TRANSPARENT)
            .map(|(_, fill, _)| *fill)
    };
    assert_eq!(fill_of(halves.1), Some(bench.theme.fill_pressed()));
    assert_ne!(fill_of(halves.0), fill_of(halves.1));
}

#[test]
fn an_icon_button_with_keys_says_its_name_and_keys_when_the_pointer_rests() {
    fn texts(output: &FullOutput) -> Vec<String> {
        fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
                egui::Shape::Text(text) => out.push(text.galley.text().to_owned()),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }
    let mut bench = Bench::new(true);
    let at = std::cell::Cell::new(Rect::NOTHING);
    let add = |ui: &mut Ui, theme: &Theme| {
        at.set(
            icon_button("bold", Icon::Bold, "Bold")
                .shortcut("Ctrl+B")
                .show(ui, theme)
                .rect,
        );
    };
    let (_, output) = bench.frame(Density::Compact, Vec::new(), add);
    assert!(!texts(&output).iter().any(|text| text == "Ctrl+B"));
    let middle = at.get().center();
    let mut shown = Vec::new();
    for step in 0..60 {
        let events = if step == 0 {
            vec![egui::Event::PointerMoved(middle)]
        } else {
            Vec::new()
        };
        shown = texts(&bench.frame(Density::Compact, events, add).1);
        if shown.iter().any(|text| text == "Ctrl+B") {
            break;
        }
    }
    assert!(
        shown.iter().any(|text| text == "Bold") && shown.iter().any(|text| text == "Ctrl+B"),
        "the tip names the button and its keys: {shown:?}"
    );
    // What assistive technology hears stays the name alone.
    let (_, output) = bench.frame(Density::Compact, Vec::new(), add);
    assert_eq!(node(&output, "Bold").1, "Bold");
}
