use egui::{Key, Modifiers, PointerButton};

use super::super::list::harness::{Run, at};
use super::*;

fn widths(full: f32, icon: Option<f32>) -> Widths {
    Widths {
        full,
        icon,
        least: 40.0,
    }
}

fn sizes(fitted: &[Fitted]) -> Vec<(f32, bool)> {
    fitted.iter().map(|tab| (tab.width, tab.named)).collect()
}

#[test]
fn tabs_that_fit_keep_their_names_whole() {
    let tabs = [widths(100.0, Some(40.0)), widths(80.0, None)];
    let fitted = fit(&tabs, Some(0), 180.0);
    assert_eq!(sizes(&fitted), [(100.0, true), (80.0, true)]);
}

#[test]
fn short_of_room_tabs_with_icons_give_up_their_names_the_chosen_last() {
    let tabs = [
        widths(100.0, Some(40.0)),
        widths(100.0, Some(40.0)),
        widths(100.0, Some(40.0)),
    ];
    // One folded is enough.
    let fitted = fit(&tabs, Some(0), 240.0);
    assert_eq!(
        sizes(&fitted),
        [(100.0, true), (40.0, false), (100.0, true)]
    );
    // Every one but the chosen.
    let fitted = fit(&tabs, Some(1), 180.0);
    assert_eq!(
        sizes(&fitted),
        [(40.0, false), (100.0, true), (40.0, false)]
    );
    // The chosen one too.
    let fitted = fit(&tabs, Some(1), 130.0);
    assert_eq!(sizes(&fitted), [(40.0, false); 3]);
}

#[test]
fn names_without_icons_share_what_is_left_and_narrow_ones_keep_theirs() {
    let tabs = [
        widths(60.0, None),
        widths(200.0, None),
        widths(300.0, None),
        widths(100.0, Some(40.0)),
    ];
    // 40 for the icon, 60 for the narrow name, 100 each for the two
    // wide ones.
    let fitted = fit(&tabs, Some(0), 300.0);
    assert_eq!(
        sizes(&fitted),
        [(60.0, true), (100.0, true), (100.0, true), (40.0, false)]
    );
    // Never under the least: the strip runs over instead.
    let fitted = fit(&tabs, None, 50.0);
    assert!(fitted[..3].iter().all(|tab| tab.width == 40.0 && tab.named));
}

/// Four tabs; the strip as drawn, where each tab is and its id.
fn strip(
    ui: &mut Ui,
    theme: &Theme,
    order: &[u32],
    chosen: usize,
    drag: bool,
) -> (TabsOutput, Vec<Rect>, Vec<Id>) {
    let names = ["Layer", "Color", "Brush", "History"];
    let tabs: Vec<Tab<'_>> = order
        .iter()
        .map(|&key| Tab::new(key, names[key as usize]).closable(true))
        .collect();
    let strip = TabStrip::new("test", &tabs, chosen)
        .reorder(drag)
        .tear(drag);
    let ids: Vec<Id> = tabs
        .iter()
        .map(|tab| scoped(ui, strip.id).with(tab.key))
        .collect();
    let widths = strip.widths(ui, theme, Density::of(ui));
    let output = strip.show(ui, theme);
    let gap = theme.space(Space::S1);
    let mut left = output.response.rect.left();
    let rects = widths
        .iter()
        .map(|width| {
            let rect = Rect::from_min_size(
                pos2(left, output.response.rect.top()),
                vec2(width.full, output.response.rect.height()),
            );
            left += width.full + gap;
            rect
        })
        .collect();
    (output, rects, ids)
}

fn chosen(seen: &[TabsOutput]) -> Vec<usize> {
    seen.iter().filter_map(|output| output.chosen).collect()
}

fn closed(seen: &[TabsOutput]) -> Vec<usize> {
    seen.iter().filter_map(|output| output.closed).collect()
}

#[test]
fn the_strip_says_where_it_laid_each_tab() {
    let mut run = Run::new();
    let order = [0, 1, 2, 3];
    let (output, rects, _) = run
        .frame(Vec::new(), |ui, theme| strip(ui, theme, &order, 0, false))
        .0;
    assert_eq!(output.places, rects);
}

#[test]
fn a_click_chooses_a_tab_and_a_click_on_the_chosen_one_says_nothing() {
    let mut run = Run::new();
    let order = [0, 1, 2, 3];
    let draw = |ui: &mut Ui, theme: &Theme| strip(ui, theme, &order, 0, false);
    let (_, rects, _) = run.frame(Vec::new(), draw).0;
    let seen = run.click(at(rects[2], 0.2, 0.5), |ui, theme| draw(ui, theme).0);
    assert_eq!(chosen(&seen), [2]);
    let seen = run.click(at(rects[0], 0.2, 0.5), |ui, theme| draw(ui, theme).0);
    assert!(chosen(&seen).is_empty());
}

#[test]
fn the_close_button_and_the_middle_button_close_and_do_not_choose() {
    let mut run = Run::new();
    let order = [0, 1, 2, 3];
    let draw = |ui: &mut Ui, theme: &Theme| strip(ui, theme, &order, 0, false);
    let (_, rects, _) = run.frame(Vec::new(), draw).0;
    let pad = TabStrip::padding(&run.theme, Density::Regular);
    let side = TabStrip::close_side(Density::Regular);
    let cross = pos2(rects[1].right() - pad - side / 2.0, rects[1].center().y);
    let seen = run.click(cross, |ui, theme| draw(ui, theme).0);
    assert_eq!(closed(&seen), [1]);
    assert!(chosen(&seen).is_empty());
    let seen = run.click_with(
        at(rects[3], 0.2, 0.5),
        PointerButton::Middle,
        |ui, theme| draw(ui, theme).0,
    );
    assert_eq!(closed(&seen), [3]);
    assert!(chosen(&seen).is_empty());
}

#[test]
fn the_arrow_keys_walk_the_tabs_and_show_the_one_they_reach() {
    let mut run = Run::new();
    let order = [0, 1, 2, 3];
    let (_, _, ids) = run
        .frame(Vec::new(), |ui, theme| strip(ui, theme, &order, 1, false))
        .0;
    run.focus(ids[1]);
    let _ = run.frame(Vec::new(), |ui, theme| strip(ui, theme, &order, 1, false));
    let output = run.key(Key::ArrowRight, Modifiers::NONE, |ui, theme| {
        strip(ui, theme, &order, 1, false).0
    });
    assert_eq!(output.chosen, Some(2));
    assert_eq!(run.focused(), Some(ids[2]));
    let output = run.key(Key::Home, Modifiers::NONE, |ui, theme| {
        strip(ui, theme, &order, 2, false).0
    });
    assert_eq!(output.chosen, Some(0));
}

#[test]
fn tabs_that_appear_leave_keyboard_focus_where_it_was() {
    let mut run = Run::new();
    let order = [0, 1, 2, 3];
    let tabs = [Tab::new("a", "General"), Tab::new("b", "Files")];
    for _ in 0..3 {
        let _ = run.frame(Vec::new(), |ui, theme| {
            let _ = strip(ui, theme, &order, 2, false);
            SidebarTabs::new("side", &tabs, 1).show(ui, theme)
        });
    }
    assert_eq!(run.focused(), None, "a page with tabs on it takes no focus");
}

#[test]
fn a_tab_is_known_by_its_salt_wherever_it_stands() {
    let mut run = Run::new();
    let (_, _, ids) = run
        .frame(Vec::new(), |ui, theme| {
            strip(ui, theme, &[0, 1, 2, 3], 0, false)
        })
        .0;
    run.focus(ids[1]);
    // The same tabs in another order: the focused one is now third.
    let order = [2, 0, 1, 3];
    let (_, _, moved) = run
        .frame(Vec::new(), |ui, theme| strip(ui, theme, &order, 0, false))
        .0;
    assert_eq!(moved[2], ids[1]);
    assert_eq!(run.focused(), Some(ids[1]));
    let output = run.key(Key::ArrowRight, Modifiers::NONE, |ui, theme| {
        strip(ui, theme, &order, 0, false).0
    });
    assert_eq!(output.chosen, Some(3), "the one after it in the new order");
}

#[test]
fn a_dragged_tab_trades_places_and_tears_off_once_out_of_the_strip() {
    let mut run = Run::new();
    let order = [0, 1, 2, 3];
    let draw = |ui: &mut Ui, theme: &Theme| strip(ui, theme, &order, 0, true);
    let (_, rects, _) = run.frame(Vec::new(), draw).0;
    let from = at(rects[0], 0.3, 0.5);
    let past = pos2(rects[1].center().x + rects[0].width() * 0.5, from.y);
    let seen = run.drag(from, past, 6, |ui, theme| draw(ui, theme).0);
    assert!(seen.iter().any(|output| output.moved == Some((0, 1))));
    assert!(seen.iter().all(|output| output.torn.is_none()));
    // Down and out of the strip.
    let out = pos2(past.x, rects[0].bottom() + 200.0);
    let seen: Vec<TabsOutput> = (1..=4)
        .map(|step| {
            let at = past + (out - past) * (step as f32 / 4.0);
            run.frame(vec![egui::Event::PointerMoved(at)], |ui, theme| {
                draw(ui, theme).0
            })
            .0
        })
        .collect();
    let torn: Vec<_> = seen.iter().filter_map(|output| output.torn).collect();
    assert_eq!(torn.len(), 1, "said once");
    assert_eq!(torn[0].0, 0);
    let after: Vec<_> = seen
        .iter()
        .skip_while(|output| output.torn.is_none())
        .collect();
    assert!(
        after.iter().all(|output| output.moved.is_none()),
        "a torn tab moves no more"
    );
}

#[test]
fn a_strip_that_does_not_drag_takes_no_drag() {
    let mut run = Run::new();
    let order = [0, 1, 2, 3];
    let draw = |ui: &mut Ui, theme: &Theme| strip(ui, theme, &order, 0, false);
    let (_, rects, _) = run.frame(Vec::new(), draw).0;
    let seen = run.drag(
        at(rects[0], 0.3, 0.5),
        pos2(400.0, 400.0),
        6,
        |ui, theme| draw(ui, theme).0,
    );
    assert!(
        seen.iter()
            .all(|output| output.moved.is_none() && output.torn.is_none())
    );
}

#[test]
fn side_tabs_choose_by_click_and_by_arrow() {
    let mut run = Run::new();
    let tabs = [
        Tab::new("a", "General").icon(Icon::Settings),
        Tab::new("b", "Files").icon(Icon::Folder),
        Tab::new("c", "Keys"),
    ];
    let show = |ui: &mut Ui, theme: &Theme, chosen: usize| {
        let side = SidebarTabs::new("side", &tabs, chosen);
        let ids: Vec<Id> = tabs
            .iter()
            .map(|tab| scoped(ui, side.id).with(tab.key))
            .collect();
        (side.show(ui, theme), ids)
    };
    let (output, ids) = run.frame(Vec::new(), |ui, theme| show(ui, theme, 0)).0;
    let rect = output.response.rect;
    let row = Density::Regular.row();
    let seen = run.click(
        pos2(rect.center().x, rect.top() + row * 2.5),
        |ui, theme| show(ui, theme, 0).0,
    );
    let picked: Vec<_> = seen.iter().filter_map(|output| output.chosen).collect();
    assert_eq!(picked, [2]);
    run.focus(ids[0]);
    let _ = run.frame(Vec::new(), |ui, theme| show(ui, theme, 0));
    let output = run.key(Key::ArrowDown, Modifiers::NONE, |ui, theme| {
        show(ui, theme, 0).0
    });
    assert_eq!(output.chosen, Some(1));
}

#[test]
fn a_disabled_strip_answers_nothing() {
    let mut run = Run::new();
    let order = [0, 1, 2, 3];
    let draw = |ui: &mut Ui, theme: &Theme| {
        ui.add_enabled_ui(false, |ui| strip(ui, theme, &order, 0, true))
            .inner
    };
    let (_, rects, _) = run.frame(Vec::new(), draw).0;
    let seen = run.click(at(rects[2], 0.2, 0.5), |ui, theme| draw(ui, theme).0);
    assert!(chosen(&seen).is_empty() && closed(&seen).is_empty());
}

#[test]
fn a_strip_that_moves_takes_its_line_along_at_once() {
    let mut run = Run::new();
    let order = [0, 1, 2, 3];
    let draw = |ui: &mut Ui, theme: &Theme, x: f32| {
        let room = Rect::from_min_size(pos2(x, 10.0), vec2(500.0, 60.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room));
        strip(&mut child, theme, &order, 2, false).0
    };
    let _ = run.settle(|ui, theme| draw(ui, theme, 0.0));
    // A panel being resized moves the strip a little every frame:
    // nothing glides, so nothing asks for frames.
    for x in [30.0, 60.0, 90.0] {
        let (_, again) = run.frame(Vec::new(), |ui, theme| draw(ui, theme, x));
        assert!(!again, "the line moved with the strip at {x}");
    }
}

#[test]
fn a_tab_past_the_end_of_the_strip_takes_no_click() {
    let mut run = Run::new();
    let order = [0, 1, 2, 3];
    let draw = |ui: &mut Ui, theme: &Theme| {
        ui.set_max_width(120.0);
        strip(ui, theme, &order, 0, false)
    };
    let (output, _, _) = run.frame(Vec::new(), draw).0;
    let edge = output.response.rect.right();
    let past = pos2(edge + 40.0, output.response.rect.center().y);
    let seen = run.click(past, |ui, theme| draw(ui, theme).0);
    assert!(chosen(&seen).is_empty() && closed(&seen).is_empty());
    // Inside the strip the cut tabs still answer.
    let inside = pos2(edge - 10.0, past.y);
    let seen = run.click(inside, |ui, theme| draw(ui, theme).0);
    assert_eq!(chosen(&seen).len(), 1);
}

#[test]
fn the_line_glides_to_its_place_and_then_stands_still() {
    let mut run = Run::new();
    let id = Id::unique("glide");
    let (first, _) = run.frame(Vec::new(), |ui, _| glide(ui.ctx(), id, 10.0, Pace::Base));
    assert_eq!(first, 10.0, "it starts in place");
    let (start, again) = run.frame(Vec::new(), |ui, _| glide(ui.ctx(), id, 110.0, Pace::Base));
    assert_eq!(start, 10.0, "the clock starts with the change");
    assert!(again);
    // 0.1 s into 0.16, eased: past the middle.
    let (moving, again) = run.frame(Vec::new(), |ui, _| glide(ui.ctx(), id, 110.0, Pace::Base));
    assert!(moving > 60.0 && moving < 110.0, "{moving}");
    assert!(again);
    let landed = run.settle(|ui, _| glide(ui.ctx(), id, 110.0, Pace::Base));
    assert_eq!(landed, 110.0);
    let (_, again) = run.frame(Vec::new(), |ui, _| glide(ui.ctx(), id, 110.0, Pace::Base));
    assert!(!again, "a line in place asks for nothing");
    // With transitions off it jumps.
    Motion {
        instant: true,
        ..run.theme.motion
    }
    .store(&run.ctx);
    let (jumped, _) = run.frame(Vec::new(), |ui, _| glide(ui.ctx(), id, -40.0, Pace::Base));
    assert_eq!(jumped, -40.0);
}
