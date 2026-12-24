use egui::{Modifiers, Shape};

use super::harness::{Run, at};
use super::*;

const ACTIONS: [RowAction<'static>; 2] = [
    RowAction::new(Icon::Star, "Favorite"),
    RowAction::new(Icon::Delete, "Delete"),
];

fn row(ui: &mut Ui, theme: &Theme, enabled: bool) -> RowOutput {
    ListRow::new("row", "Illustration")
        .icon(Icon::Picture)
        .note("2 MB")
        .actions(&ACTIONS)
        .enabled(enabled)
        .show(ui, theme)
}

#[test]
fn rows_are_as_tall_as_their_density_and_grow_for_a_second_line() {
    let theme = Run::new().theme;
    for density in Density::ALL {
        assert_eq!(ListRow::height(&theme, density, false), density.row());
        assert!(ListRow::height(&theme, density, true) > density.row());
    }
    let mut run = Run::new();
    let heights = run
        .frame(Vec::new(), |ui, theme| {
            Density::ALL.map(|density| {
                density.scope(ui, |ui| {
                    ListRow::new(density, "Row")
                        .detail("Second line")
                        .show(ui, theme)
                        .response
                        .rect
                        .height()
                })
            })
        })
        .0;
    for (height, density) in heights.into_iter().zip(Density::ALL) {
        assert_eq!(height, ListRow::height(&theme, density, true));
    }
}

#[test]
fn a_click_on_an_action_is_the_action_and_not_the_row() {
    let mut run = Run::new();
    let rect = run
        .frame(Vec::new(), |ui, theme| row(ui, theme, true).response.rect)
        .0;
    let seen = run.click(at(rect, 0.2, 0.5), |ui, theme| row(ui, theme, true));
    assert!(seen.iter().any(|output| output.response.clicked()));
    assert!(seen.iter().all(|output| output.action.is_none()));
    // The last action sits at the end, a small gap in.
    let end = rect.right_center() - vec2(theme_gap(&run.theme) + 4.0, 0.0);
    let seen = run.click(end, |ui, theme| row(ui, theme, true));
    let actions: Vec<_> = seen.iter().filter_map(|output| output.action).collect();
    assert_eq!(actions, [1]);
    assert!(seen.iter().all(|output| !output.response.clicked()));
}

fn theme_gap(theme: &Theme) -> f32 {
    theme.space(Space::S2)
}

#[test]
fn a_disabled_row_and_its_actions_take_no_click() {
    let mut run = Run::new();
    let rect = run
        .frame(Vec::new(), |ui, theme| row(ui, theme, false).response.rect)
        .0;
    for x in [0.2, 0.99] {
        let seen = run.click(at(rect, x, 0.5), |ui, theme| row(ui, theme, false));
        assert!(
            seen.iter()
                .all(|output| !output.response.clicked() && output.action.is_none())
        );
    }
}

#[test]
fn the_rows_fill_lies_under_its_actions() {
    let mut run = Run::new();
    let draw = |ui: &mut Ui, theme: &Theme| {
        ListRow::new("chosen", "Chosen")
            .actions(&ACTIONS)
            .selected(true)
            .show(ui, theme)
    };
    let _ = run.frame(Vec::new(), draw);
    let input = egui::RawInput::default();
    let output = run.ctx.run_ui(input, |ui| {
        let theme = Run::new().theme;
        draw(ui, &theme);
    });
    let fill = Run::new().theme.fill_selected();
    let shapes: Vec<&Shape> = output.shapes.iter().map(|clipped| &clipped.shape).collect();
    let first_fill = shapes
        .iter()
        .position(|shape| matches!(shape, Shape::Rect(rect) if rect.fill == fill))
        .expect("the chosen row is filled");
    assert!(
        shapes[..first_fill]
            .iter()
            .all(|shape| matches!(shape, Shape::Noop)),
        "nothing of the row is drawn before its fill"
    );
}

#[test]
fn a_mark_sits_at_the_end_and_the_title_stops_before_it() {
    let mut run = Run::new();
    let color = Color32::from_rgb(200, 60, 60);
    let title = "A title long enough to run the whole width of a narrow row";
    let draw = |ui: &mut Ui, theme: &Theme| {
        ListRow::new("marked", title)
            .mark(color)
            .width(160.0)
            .show(ui, theme)
    };
    let rect = run.frame(Vec::new(), draw).0.response.rect;
    let output = run.ctx.run_ui(egui::RawInput::default(), |ui| {
        let theme = Run::new().theme;
        draw(ui, &theme);
    });
    let mut dot = None;
    let mut text_right = f32::NEG_INFINITY;
    let mut look = |shape: &Shape| match shape {
        Shape::Rect(square) if square.fill == color => dot = Some(square.rect.center()),
        Shape::Text(text) => {
            text_right = text_right.max(text.pos.x + text.galley.size().x);
        }
        _ => {}
    };
    for clipped in &output.shapes {
        match &clipped.shape {
            Shape::Vec(shapes) => shapes.iter().for_each(&mut look),
            shape => look(shape),
        }
    }
    let dot = dot.expect("the mark is drawn");
    assert!(rect.contains(dot) && dot.x > rect.center().x, "{dot:?}");
    assert!(text_right < dot.x, "{text_right} runs into the mark");
}

#[test]
fn a_tree_row_opens_by_its_chevron_and_by_the_arrows() {
    let mut run = Run::new();
    let draw = |ui: &mut Ui, theme: &Theme, open: bool| {
        TreeRow::new("folder", "Folder")
            .depth(1)
            .expanded(open)
            .icon(Icon::Folder)
            .show(ui, theme)
    };
    let output = run.frame(Vec::new(), |ui, theme| draw(ui, theme, false)).0;
    let rect = output.response.rect;
    let theme = run.theme.clone();
    let chevron = rect.left() + theme.space(Space::S4) + theme.space(Space::S6);
    let side = Density::Regular.icon();
    let seen = run.click(pos2(chevron + side / 2.0, rect.center().y), |ui, theme| {
        draw(ui, theme, false)
    });
    assert!(seen.iter().any(|output| output.toggled));
    assert!(seen.iter().all(|output| !output.response.clicked()));
    // A click on the name is the row's.
    let seen = run.click(at(rect, 0.6, 0.5), |ui, theme| draw(ui, theme, false));
    assert!(seen.iter().all(|output| !output.toggled));
    assert!(seen.iter().any(|output| output.response.clicked()));
    // Right opens a closed row, Left closes an open one, and the other
    // way round they say nothing.
    run.focus(output.response.id);
    let opened = run.key(egui::Key::ArrowRight, Modifiers::NONE, |ui, theme| {
        draw(ui, theme, false)
    });
    assert!(opened.toggled);
    let nothing = run.key(egui::Key::ArrowRight, Modifiers::NONE, |ui, theme| {
        draw(ui, theme, true)
    });
    assert!(!nothing.toggled);
    let closed = run.key(egui::Key::ArrowLeft, Modifiers::NONE, |ui, theme| {
        draw(ui, theme, true)
    });
    assert!(closed.toggled);
    assert_eq!(run.focused(), Some(output.response.id));
}

#[test]
fn a_leaf_has_no_chevron_to_click() {
    let mut run = Run::new();
    let draw = |ui: &mut Ui, theme: &Theme| TreeRow::new("leaf", "Leaf").show(ui, theme);
    let rect = run.frame(Vec::new(), draw).0.response.rect;
    let theme = run.theme.clone();
    let x = rect.left() + theme.space(Space::S4) + Density::Regular.icon() / 2.0;
    let seen = run.click(pos2(x, rect.center().y), draw);
    assert!(seen.iter().all(|output| !output.toggled));
    assert!(seen.iter().any(|output| output.response.clicked()));
}

#[test]
fn an_empty_state_measures_once_then_sits_in_the_middle_and_rests() {
    let mut run = Run::new();
    let draw = |ui: &mut Ui, theme: &Theme| {
        EmptyState::new("empty", "Nothing here")
            .icon(Icon::Folder)
            .detail("Make something.")
            .show_actions(ui, theme, |ui| {
                let _ = ui.button("New");
            })
    };
    let (_, again) = run.frame(Vec::new(), draw);
    assert!(again, "the first frame only measures");
    let room = run.settle(|ui, theme| {
        let response = draw(ui, theme);
        response.rect
    });
    assert_eq!(room, Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)));
    let (_, again) = run.frame(Vec::new(), draw);
    assert!(!again, "measured, it asks for nothing");
}

#[test]
fn what_a_drag_passes_over_does_not_light_up() {
    let mut run = Run::new();
    let left = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 30.0));
    let right = Rect::from_min_size(pos2(100.0, 0.0), vec2(100.0, 30.0));
    let draw = |ui: &mut Ui, _: &Theme| {
        let dragged = ui.interact(left, Id::unique("dragged"), Sense::click_and_drag());
        let under = ui.interact(right, Id::unique("under"), Sense::click());
        (dragged.dragged(), under_pointer(&under))
    };
    let seen = run.drag(left.center(), right.center(), 6, draw);
    let (dragging, lit) = *seen.last().expect("frames ran");
    assert!(dragging, "the drag goes on over the other");
    assert!(!lit, "the one under the drag stays unlit");
    // Without a drag the pointer lights it.
    let mut run = Run::new();
    let _ = run.frame(vec![egui::Event::PointerMoved(right.center())], draw);
    let (_, lit) = run.frame(Vec::new(), draw).0;
    assert!(lit);
}

#[test]
fn a_divider_runs_across_a_column_and_down_a_row() {
    let mut run = Run::new();
    let (across, down) = run
        .frame(Vec::new(), |ui, theme| {
            let across = divider(ui, theme).rect;
            let down = ui
                .horizontal(|ui| {
                    ui.set_height(40.0);
                    divider(ui, theme).rect
                })
                .inner;
            (across, down)
        })
        .0;
    assert_eq!(across.height(), 1.0);
    assert!(across.width() > 700.0);
    assert_eq!(down.width(), 1.0);
    assert!(down.height() >= 39.0);
}
