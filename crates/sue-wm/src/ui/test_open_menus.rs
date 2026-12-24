use egui::{MouseWheelUnit, PointerButton, RawInput, Vec2};

use super::*;

fn theme() -> Theme {
    Theme::from_rice(&sue_rice::RiceSchema::new())
}

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn text(text: &str) -> Event {
    Event::Text(text.to_owned())
}

fn click(at: Pos2, button: PointerButton) -> Vec<Vec<Event>> {
    let press = |pressed| Event::PointerButton {
        pos: at,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    vec![
        vec![Event::PointerMoved(at)],
        vec![press(true)],
        vec![press(false)],
    ]
}

/// Every piece of text a frame drew where it can be seen, with the
/// part of its rect that its clip leaves.
fn texts(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    fn walk(shape: &egui::Shape, clip: Rect, found: &mut Vec<(String, Rect)>) {
        match shape {
            egui::Shape::Text(text) => {
                let rect = Rect::from_min_size(text.pos, text.galley.size()).intersect(clip);
                if rect.is_positive() {
                    found.push((text.galley.text().to_owned(), rect));
                }
            }
            egui::Shape::Vec(shapes) => {
                shapes.iter().for_each(|shape| walk(shape, clip, found));
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, clipped.clip_rect, &mut found);
    }
    found
}

fn find(drawn: &[(String, Rect)], text: &str) -> Option<Rect> {
    drawn
        .iter()
        .find(|(found, _)| found == text)
        .map(|(_, rect)| *rect)
}

/// Commands whose name starts with `off` cannot be used now.
fn state(command: &str) -> ItemState {
    if command.starts_with("off") {
        ItemState::off()
    } else {
        ItemState::on()
    }
}

/// A menu shown in frames of its own: a window of `size`, a clock
/// that moves 50 ms a frame, and what the last frame drew.
struct Rig {
    ctx: Context,
    menu: MenuState,
    size: Vec2,
    anchor: Pos2,
    time: f64,
    drawn: Vec<(String, Rect)>,
    theme: Theme,
}

impl Rig {
    fn new(size: Vec2, anchor: Pos2) -> Self {
        let mut menu = MenuState::new();
        menu.open_at_once();
        Self {
            ctx: Context::default(),
            menu,
            size,
            anchor,
            time: 0.0,
            drawn: Vec::new(),
            theme: theme(),
        }
    }

    /// One frame with `events`: what the menu did.
    fn frame(&mut self, items: &[MenuItem], events: Vec<Event>) -> MenuEvent {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut event = MenuEvent::Closed;
        let (menu, theme, anchor) = (&mut self.menu, &self.theme, self.anchor);
        let mut output = self.ctx.run_ui(input, |ui| {
            event = menu.show(
                ui.ctx(),
                &MenuRequest {
                    id: Id::unique("test-menu"),
                    anchor,
                    owner: Rect::NOTHING,
                    items,
                    state: &state,
                    density: Density::Compact,
                },
                theme,
            );
        });
        output.textures_delta.clear();
        self.drawn = texts(&output);
        event
    }

    /// Frames with `events` one after the other; what the last did.
    fn frames(&mut self, items: &[MenuItem], events: Vec<Vec<Event>>) -> MenuEvent {
        let mut last = MenuEvent::Open;
        for events in events {
            last = self.frame(items, events);
        }
        last
    }

    fn rect_of(&self, text: &str) -> Option<Rect> {
        find(&self.drawn, text)
    }

    fn shows(&self, text: &str) -> bool {
        self.rect_of(text).is_some()
    }
}

fn rows(labels: &[&str]) -> Vec<MenuItem> {
    labels
        .iter()
        .map(|label| match *label {
            "-" => MenuItem::Separator,
            label => MenuItem::action(label, label.to_lowercase()),
        })
        .collect()
}

#[test]
fn steps_skip_lines_and_wrap() {
    let items = rows(&["-", "A", "-", "B", "-"]);
    assert_eq!(step(&items, None, true), Some(1));
    assert_eq!(step(&items, None, false), Some(3));
    assert_eq!(step(&items, Some(1), true), Some(3));
    assert_eq!(step(&items, Some(3), true), Some(1), "it wraps");
    assert_eq!(step(&items, Some(1), false), Some(3), "both ways");
    assert_eq!(step(&rows(&["-", "-"]), None, true), None);
    assert_eq!(step(&[], None, true), None);
}

#[test]
fn typing_finds_rows_by_the_start_of_their_label() {
    let items = rows(&["Copy", "Cut", "-", "Paste", "Clear", "Paste Special"]);
    // One letter again and again goes from row to row.
    assert_eq!(type_ahead(&items, None, "c"), Some(0));
    assert_eq!(type_ahead(&items, Some(0), "c"), Some(1));
    assert_eq!(type_ahead(&items, Some(1), "cc"), Some(4));
    assert_eq!(type_ahead(&items, Some(4), "ccc"), Some(0), "it wraps");
    // A word stays on the row while it still fits.
    assert_eq!(type_ahead(&items, Some(3), "paste"), Some(3));
    assert_eq!(type_ahead(&items, Some(3), "paste s"), Some(5));
    assert_eq!(type_ahead(&items, Some(0), "cu"), Some(1));
    assert_eq!(type_ahead(&items, Some(0), "z"), None);
    assert_eq!(type_ahead(&items, None, ""), None);
}

#[test]
fn the_keyboard_walks_picks_and_types_ahead() {
    let items = rows(&["Copy", "Cut", "-", "Paste", "off Crop"]);
    let mut rig = Rig::new(vec2(800.0, 600.0), pos2(20.0, 20.0));
    assert_eq!(rig.frame(&items, Vec::new()), MenuEvent::Open);
    // The first frame is egui's sizing pass of a new area.
    rig.frame(&items, Vec::new());
    assert!(rig.shows("Copy") && rig.shows("off Crop"));
    assert_eq!(rig.menu.cursor(), None, "no row is chosen yet");
    rig.frame(&items, vec![key(Key::ArrowDown)]);
    assert_eq!(rig.menu.cursor(), Some((0, 0)));
    rig.frame(&items, vec![key(Key::End)]);
    assert_eq!(
        rig.menu.cursor(),
        Some((0, 4)),
        "the keyboard rests on a row that cannot be used"
    );
    // Enter on it does nothing.
    assert_eq!(rig.frame(&items, vec![key(Key::Enter)]), MenuEvent::Open);
    rig.frame(&items, vec![key(Key::ArrowDown)]);
    assert_eq!(rig.menu.cursor(), Some((0, 0)), "Down wraps");
    rig.frame(&items, vec![key(Key::ArrowUp)]);
    assert_eq!(rig.menu.cursor(), Some((0, 4)), "Up wraps");
    rig.frame(&items, vec![key(Key::Home)]);
    assert_eq!(rig.menu.cursor(), Some((0, 0)));
    // Typing goes to the row whose label starts so.
    rig.frame(&items, vec![text("p")]);
    assert_eq!(rig.menu.cursor(), Some((0, 3)));
    rig.frame(&items, vec![text("c")]);
    assert_eq!(rig.menu.cursor(), Some((0, 3)), "no row starts with pc");
    // A second later the word starts again.
    rig.time += 1.5;
    rig.frame(&items, vec![text("c")]);
    assert_eq!(
        rig.menu.cursor(),
        Some((0, 0)),
        "Crop has an off at the start"
    );
    rig.frame(&items, vec![text("c")]);
    assert_eq!(rig.menu.cursor(), Some((0, 1)));
    // Space picks, as Enter does.
    rig.time += 1.5;
    assert_eq!(
        rig.frame(&items, vec![key(Key::Space)]),
        MenuEvent::Picked("cut".to_owned())
    );
    assert!(!rig.menu.is_open());
    assert_eq!(rig.frame(&items, Vec::new()), MenuEvent::Closed);
    assert!(!rig.shows("Copy"), "a closed menu draws nothing");
}

#[test]
fn right_and_left_go_into_nested_menus_and_out() {
    let items = vec![
        MenuItem::action("New", "new"),
        MenuItem::sub("Export", rows(&["PNG", "PSD"])),
        MenuItem::sub("Nothing Yet", rows(&["off One"])),
    ];
    let mut rig = Rig::new(vec2(800.0, 600.0), pos2(20.0, 20.0));
    rig.frame(&items, Vec::new());
    // Right on a row with nothing nested asks for the next menu, Left
    // on the first level for the one before.
    rig.frame(&items, vec![key(Key::ArrowDown)]);
    assert_eq!(
        rig.frame(&items, vec![key(Key::ArrowRight)]),
        MenuEvent::Next
    );
    assert_eq!(
        rig.frame(&items, vec![key(Key::ArrowLeft)]),
        MenuEvent::Previous
    );
    assert!(rig.menu.is_open());
    rig.frame(&items, vec![key(Key::ArrowDown)]);
    rig.frame(&items, vec![key(Key::ArrowRight)]);
    assert_eq!(rig.menu.path(), [1]);
    assert_eq!(rig.menu.cursor(), Some((1, 0)));
    rig.frame(&items, Vec::new());
    let png = rig.rect_of("PNG").expect("the nested menu shows");
    let export = rig.rect_of("Export").unwrap();
    assert!(png.left() > export.right(), "{png:?} right of {export:?}");
    // Escape leaves the nested menu only.
    rig.frame(&items, vec![key(Key::Escape)]);
    assert_eq!(rig.menu.path(), [] as [usize; 0]);
    assert_eq!(rig.menu.cursor(), Some((0, 1)));
    assert!(rig.menu.is_open());
    rig.frame(&items, Vec::new());
    assert!(!rig.shows("PNG"));
    // Enter opens it too, and picks in it.
    rig.frame(&items, vec![key(Key::Enter)]);
    rig.frame(&items, vec![key(Key::ArrowDown)]);
    assert_eq!(
        rig.frame(&items, vec![key(Key::Enter)]),
        MenuEvent::Picked("psd".to_owned())
    );
    // A nested menu with nothing usable in it does not open.
    let mut rig = Rig::new(vec2(800.0, 600.0), pos2(20.0, 20.0));
    rig.frame(&items, vec![key(Key::End)]);
    assert_eq!(
        rig.frame(&items, vec![key(Key::ArrowRight)]),
        MenuEvent::Next
    );
    assert_eq!(rig.menu.path(), [] as [usize; 0]);
    // Escape on the first level closes.
    assert_eq!(rig.frame(&items, vec![key(Key::Escape)]), MenuEvent::Closed);
    assert!(!rig.menu.is_open());
}

#[test]
fn the_pointer_on_a_row_opens_its_nested_menu() {
    let items = vec![
        MenuItem::action("Copy", "copy"),
        MenuItem::sub("Export", rows(&["PNG"])),
    ];
    let mut rig = Rig::new(vec2(800.0, 600.0), pos2(20.0, 20.0));
    rig.frames(&items, vec![Vec::new(); 2]);
    let export = rig.rect_of("Export").unwrap().center();
    rig.frame(&items, vec![Event::PointerMoved(export)]);
    rig.frames(&items, vec![Vec::new(); 2]);
    assert_eq!(rig.menu.path(), [1]);
    assert!(rig.shows("PNG"), "the nested menu shows");
    // A click on the row keeps it open.
    rig.frames(&items, click(export, PointerButton::Primary));
    assert_eq!(rig.menu.path(), [1]);
    assert!(rig.shows("PNG"));
}

#[test]
fn a_nested_menu_opens_to_the_left_when_there_is_no_room_at_the_right() {
    let items = vec![MenuItem::sub("Export", rows(&["PNG"]))];
    let mut rig = Rig::new(vec2(400.0, 300.0), pos2(250.0, 20.0));
    rig.frame(&items, vec![key(Key::ArrowDown)]);
    rig.frame(&items, vec![key(Key::ArrowRight)]);
    rig.frame(&items, Vec::new());
    let png = rig.rect_of("PNG").expect("the nested menu shows");
    let export = rig.rect_of("Export").unwrap();
    assert!(png.right() < export.left(), "{png:?} left of {export:?}");
    assert!(png.left() >= 0.0);
    // The first menu itself moved left to fit.
    assert!(export.left() < 250.0);
}

#[test]
fn the_pointer_lights_picks_and_a_click_elsewhere_closes() {
    let items = rows(&["Copy", "off Crop", "Paste"]);
    let mut rig = Rig::new(vec2(800.0, 600.0), pos2(20.0, 20.0));
    rig.frames(&items, vec![Vec::new(); 2]);
    let crop = rig.rect_of("off Crop").unwrap().center();
    rig.frame(&items, vec![Event::PointerMoved(crop)]);
    assert_eq!(rig.menu.cursor(), Some((0, 1)));
    // A click on a row that cannot be used does nothing.
    assert_eq!(
        rig.frames(&items, click(crop, PointerButton::Primary)),
        MenuEvent::Open
    );
    let paste = rig.rect_of("Paste").unwrap().center();
    assert_eq!(
        rig.frames(&items, click(paste, PointerButton::Primary)),
        MenuEvent::Picked("paste".to_owned())
    );
    let mut rig = Rig::new(vec2(800.0, 600.0), pos2(20.0, 20.0));
    rig.frame(&items, Vec::new());
    assert_eq!(
        rig.frames(&items, click(pos2(700.0, 500.0), PointerButton::Primary)),
        MenuEvent::Closed
    );
    assert!(!rig.menu.is_open());
}

#[test]
fn a_menu_that_fits_the_window_but_not_below_moves_up_whole() {
    // Opened low (a palette's menu button near the bottom), twelve
    // rows do not fit under it but fit the window: they show whole,
    // none behind a scroll.
    let labels: Vec<String> = (0..12).map(|row| format!("Row {row:02}")).collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let items = rows(&labels);
    let size = vec2(600.0, 500.0);
    let mut rig = Rig::new(size, pos2(20.0, 260.0));
    rig.frames(&items, vec![Vec::new(), Vec::new()]);
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    for label in &labels {
        let rect = rig
            .rect_of(label)
            .unwrap_or_else(|| panic!("{label} shows"));
        assert!(screen.contains_rect(rect), "{label} at {rect:?}");
    }
    assert!(rig.rect_of("Row 00").unwrap().top() < 260.0, "it moved up");
}

#[test]
fn a_menu_taller_than_the_window_scrolls() {
    let labels: Vec<String> = (0..40).map(|row| format!("Row {row:02}")).collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    let items = rows(&labels);
    let size = vec2(600.0, 300.0);
    let mut rig = Rig::new(size, pos2(20.0, 30.0));
    rig.frames(&items, vec![Vec::new(), Vec::new()]);
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    let on_screen = |rig: &Rig| {
        rig.drawn
            .iter()
            .filter(|(text, _)| text.starts_with("Row"))
            .all(|(_, rect)| screen.contains_rect(*rect))
    };
    assert!(rig.shows("Row 00") && !rig.shows("Row 39"));
    assert!(on_screen(&rig), "nothing is cut off");
    // It keeps its place under what opened it.
    assert!(rig.rect_of("Row 00").unwrap().top() > 30.0);
    // End scrolls to the last row; Home back to the first.
    rig.frame(&items, vec![key(Key::End)]);
    rig.frame(&items, Vec::new());
    assert!(rig.shows("Row 39") && !rig.shows("Row 00"));
    assert!(on_screen(&rig));
    rig.frame(&items, vec![key(Key::Home)]);
    rig.frame(&items, Vec::new());
    assert!(rig.shows("Row 00") && !rig.shows("Row 39"));
    // Down past the bottom row keeps the keyboard's row in view.
    for _ in 0..14 {
        rig.frame(&items, vec![key(Key::ArrowDown)]);
    }
    rig.frame(&items, Vec::new());
    assert_eq!(rig.menu.cursor(), Some((0, 14)));
    assert!(rig.shows("Row 14") && !rig.shows("Row 00"));
    assert!(on_screen(&rig));
    // The wheel rolls the rows.
    rig.frame(&items, vec![key(Key::Home)]);
    let middle = rig.rect_of("Row 03").unwrap().center();
    rig.frame(&items, vec![Event::PointerMoved(middle)]);
    rig.frame(
        &items,
        vec![Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, -400.0),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        }],
    );
    rig.frames(&items, vec![Vec::new(); 20]);
    assert!(!rig.shows("Row 00"), "the wheel scrolled");
    // Resting the pointer on the top strip scrolls back up.
    let top = rig
        .drawn
        .iter()
        .filter(|(text, _)| text.starts_with("Row"))
        .map(|(_, rect)| rect.top())
        .fold(f32::MAX, f32::min);
    let strip = pos2(middle.x, top - 10.0);
    rig.frame(&items, vec![Event::PointerMoved(strip)]);
    rig.frames(&items, vec![Vec::new(); 60]);
    assert!(rig.shows("Row 00"), "the strip scrolled back to the top");
}

#[test]
fn the_note_of_the_row_the_keyboard_rests_on_shows_after_a_moment() {
    let items = vec![
        MenuItem::action("Copy", "copy"),
        MenuItem::action("Crop", "off.crop").note("Needs a selection"),
    ];
    let mut rig = Rig::new(vec2(800.0, 600.0), pos2(20.0, 20.0));
    rig.frame(&items, vec![key(Key::End)]);
    assert!(!rig.shows("Needs a selection"), "not at once");
    rig.frames(&items, vec![Vec::new(); 14]);
    let note = rig.rect_of("Needs a selection").expect("the note shows");
    let crop = rig.rect_of("Crop").unwrap();
    assert!(note.left() > crop.right(), "beside the menu");
    // Away from the row, it goes.
    rig.frame(&items, vec![key(Key::Home)]);
    rig.frames(&items, vec![Vec::new(); 2]);
    assert!(!rig.shows("Needs a selection"));
}

#[test]
fn the_keyboard_goes_back_where_it_was_when_the_menu_closes() {
    let ctx = Context::default();
    let theme = theme();
    let items = rows(&["Copy"]);
    let field = Id::unique("field");
    let mut menu = MenuState::new();
    let mut typed = String::new();
    let mut run = |menu: &mut MenuState, events: Vec<Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            ui.add(egui::TextEdit::singleline(&mut typed).id(field));
            menu.show(
                ui.ctx(),
                &MenuRequest {
                    id: Id::unique("menu"),
                    anchor: pos2(20.0, 200.0),
                    owner: Rect::NOTHING,
                    items: &items,
                    state: &state,
                    density: Density::Compact,
                },
                &theme,
            );
        });
        output.textures_delta.clear();
    };
    run(&mut menu, Vec::new());
    ctx.memory_mut(|memory| memory.request_focus(field));
    run(&mut menu, Vec::new());
    assert!(ctx.memory(|memory| memory.has_focus(field)));
    menu.open();
    run(&mut menu, Vec::new());
    assert_eq!(ctx.memory(egui::Memory::focused), None, "the menu holds it");
    // Typing goes to the menu, not to the field.
    run(&mut menu, vec![text("c")]);
    assert_eq!(menu.cursor(), Some((0, 0)));
    run(&mut menu, vec![key(Key::Escape)]);
    assert!(!menu.is_open());
    run(&mut menu, Vec::new());
    assert!(ctx.memory(|memory| memory.has_focus(field)), "it is back");
    // A menu closed from outside hands it back on its next frame.
    menu.open();
    run(&mut menu, Vec::new());
    assert_eq!(ctx.memory(egui::Memory::focused), None);
    menu.close();
    run(&mut menu, Vec::new());
    assert!(ctx.memory(|memory| memory.has_focus(field)));
    drop(run);
    assert!(typed.is_empty(), "the field got no letter");
}

/// One frame of a control with a right-click menu; what was picked.
fn context_frame(
    ctx: &Context,
    events: Vec<Event>,
    items: &[MenuItem],
    drawn: &mut Vec<(String, Rect)>,
) -> Option<String> {
    let theme = theme();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
        events,
        ..Default::default()
    };
    let mut picked = None;
    let mut output = ctx.run_ui(input, |ui| {
        let rect = Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 100.0));
        let response = ui.interact(rect, Id::unique("control"), Sense::click());
        picked = context_menu(ui, &response, items, &state, &theme);
    });
    output.textures_delta.clear();
    *drawn = texts(&output);
    picked
}

#[test]
fn a_right_click_opens_a_menu_where_it_was_clicked() {
    let ctx = Context::default();
    let items = rows(&["Copy", "Paste"]);
    let mut drawn = Vec::new();
    context_frame(&ctx, Vec::new(), &items, &mut drawn);
    assert!(find(&drawn, "Copy").is_none(), "closed at first");
    let at = pos2(150.0, 140.0);
    for events in click(at, PointerButton::Secondary) {
        context_frame(&ctx, events, &items, &mut drawn);
    }
    for _ in 0..2 {
        context_frame(&ctx, Vec::new(), &items, &mut drawn);
    }
    let copy = find(&drawn, "Copy").expect("the menu is open");
    assert!(
        copy.top() > at.y && (copy.left() - at.x).abs() < 40.0,
        "{copy:?} at {at:?}"
    );
    context_frame(&ctx, vec![key(Key::ArrowDown)], &items, &mut drawn);
    context_frame(&ctx, vec![key(Key::ArrowDown)], &items, &mut drawn);
    let picked = context_frame(&ctx, vec![key(Key::Enter)], &items, &mut drawn);
    assert_eq!(picked.as_deref(), Some("paste"));
    context_frame(&ctx, Vec::new(), &items, &mut drawn);
    assert!(find(&drawn, "Copy").is_none(), "it closed");
    // The control is known to have a menu, so a long press on it is
    // not taken for its tooltip.
    assert!(has_context_menu(&ctx, Id::unique("control")));
    assert!(!has_context_menu(&ctx, Id::unique("other")));
}

#[test]
fn a_popover_shows_until_escape() {
    let ctx = Context::default();
    let theme = theme();
    let mut open = true;
    let run = |open: &mut bool, events: Vec<Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            events,
            ..Default::default()
        };
        let mut shown = None;
        let mut output = ctx.run_ui(input, |ui| {
            let anchor = Rect::from_min_size(pos2(100.0, 100.0), vec2(80.0, 24.0));
            shown = popover(ui.ctx(), Id::unique("pop"), anchor, open, &theme, |ui| {
                ui.label("Inside");
                7
            });
        });
        let drawn = texts(&output);
        output.textures_delta.clear();
        (shown, drawn)
    };
    let (shown, _) = run(&mut open, Vec::new());
    assert_eq!(shown, Some(7));
    let (_, drawn) = run(&mut open, Vec::new());
    let inside = find(&drawn, "Inside").expect("it shows");
    assert!(inside.top() > 124.0, "under its anchor: {inside:?}");
    run(&mut open, vec![key(Key::Escape)]);
    assert!(!open);
    let (shown, _) = run(&mut open, Vec::new());
    assert_eq!(shown, None);
}
