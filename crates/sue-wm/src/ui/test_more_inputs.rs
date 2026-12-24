//! More tests of the inputs.

use super::*;

#[test]
fn a_dropdown_keeps_its_state_by_its_salt_wherever_it_is_drawn() {
    let mut harness = Harness::new();
    let mut chosen = 0;
    harness.click(place().center(), |ui, theme| blends(ui, theme, &mut chosen));
    // Drawn somewhere else, after another control, it is still open.
    let elsewhere = place().translate(vec2(150.0, 200.0));
    let (other, response) = harness.frame(vec![], |ui, theme| {
        let mut other = 0;
        let other = dropdown("other", &mut other, &BLENDS).show_at(ui, place(), theme);
        (other.id, blends_at(ui, theme, &mut chosen, elsewhere))
    });
    assert!(list_state(&harness.ctx, response.id).open);
    assert!(!list_state(&harness.ctx, other).open);
}

#[test]
fn a_dropdown_tells_assistive_technology_its_name_and_answer() {
    let mut harness = Harness::new();
    let mut chosen = 2;
    let (_, output) = harness.frame_output(vec![press(Key::Tab, Modifiers::NONE)], |ui, theme| {
        blends(ui, theme, &mut chosen)
    });
    let (_, later) = harness.frame_output(vec![], |ui, theme| blends(ui, theme, &mut chosen));
    let events: Vec<&WidgetInfo> = widget_events(&output)
        .into_iter()
        .chain(widget_events(&later))
        .collect();
    let info = events
        .iter()
        .find(|info| info.role == Role::ComboBox)
        .expect("focus reached the dropdown");
    assert_eq!(info.label.as_deref(), Some("Blend mode"));
    assert_eq!(info.current_text_value.as_deref(), Some("Multiply"));
    assert_eq!(info.selected, Some(false), "closed");
}

#[test]
fn a_dropdown_that_got_focus_by_keyboard_shows_its_ring_and_a_click_does_not() {
    let mut harness = Harness::new();
    let mut chosen = 0;
    let look = |ui: &mut Ui, theme: &Theme, chosen: &mut usize| {
        let response = blends(ui, theme, chosen);
        Look::of(ui, &response, true, false).focus
    };
    harness.key(Key::Tab, |ui, theme| look(ui, theme, &mut chosen));
    let ring = harness.frame(vec![], |ui, theme| look(ui, theme, &mut chosen));
    assert_eq!(ring, 1.0);
    // A click ends the showing of keyboard focus; one that opens the list
    // and one that picks a row give focus without a ring.
    harness.click(pos2(700.0, 500.0), |ui, theme| look(ui, theme, &mut chosen));
    harness.click(place().center(), |ui, theme| look(ui, theme, &mut chosen));
    harness.frame(vec![], |ui, theme| look(ui, theme, &mut chosen));
    let row = row_center(&harness.theme, 2);
    harness.click(row, |ui, theme| look(ui, theme, &mut chosen));
    assert_eq!(chosen, 2);
    let ring = harness.frame(vec![], |ui, theme| look(ui, theme, &mut chosen));
    assert_eq!(ring, 0.0);
}

// ----- The combo ---------------------------------------------------------------

const SIZES: [&str; 5] = ["8", "10", "12", "14", "18"];

fn sizes(ui: &mut Ui, theme: &Theme, text: &mut String) -> Response {
    combo("size", text, &SIZES).show_at(ui, place(), theme)
}

#[test]
fn a_combo_takes_any_text_and_offers_its_list_on_down() {
    let mut harness = Harness::new();
    let mut text = String::new();
    harness.click(place().left_center() + vec2(20.0, 0.0), |ui, theme| {
        sizes(ui, theme, &mut text)
    });
    let response = harness.frame(vec![typed("13")], |ui, theme| sizes(ui, theme, &mut text));
    assert_eq!(text, "13", "a value outside the list is fine");
    assert!(response.changed());
    // Down opens the list; what is typed picks the row it starts on.
    harness.frame(vec![], |ui, theme| sizes(ui, theme, &mut text));
    for _ in 0..2 {
        harness.key(Key::Backspace, |ui, theme| sizes(ui, theme, &mut text));
    }
    harness.frame(vec![typed("1")], |ui, theme| sizes(ui, theme, &mut text));
    let response = harness.key(Key::ArrowDown, |ui, theme| sizes(ui, theme, &mut text));
    let state = list_state(&harness.ctx, response.id);
    assert!(state.open);
    assert_eq!(state.highlight, 1, "the first answer starting with 1");
    harness.key(Key::ArrowDown, |ui, theme| sizes(ui, theme, &mut text));
    let response = harness.key(Key::Enter, |ui, theme| sizes(ui, theme, &mut text));
    assert_eq!(text, "12");
    assert!(response.changed());
    assert!(!list_state(&harness.ctx, response.id).open);
    assert!(response.has_focus(), "typing goes on after a pick");
}

#[test]
fn the_button_of_a_combo_opens_its_list_and_a_row_click_fills_it() {
    let mut harness = Harness::new();
    let mut text = "9".to_owned();
    let button = trailing_square(place()).center();
    let response = harness.click(button, |ui, theme| sizes(ui, theme, &mut text));
    assert!(list_state(&harness.ctx, response.id).open);
    harness.frame(vec![], |ui, theme| sizes(ui, theme, &mut text));
    let at = row_center(&harness.theme, 3);
    let response = harness.click(at, |ui, theme| sizes(ui, theme, &mut text));
    assert_eq!(text, "14");
    assert!(response.changed());
    assert!(!list_state(&harness.ctx, response.id).open);
    // Escape closes an open list and keeps what is typed.
    harness.click(button, |ui, theme| sizes(ui, theme, &mut text));
    let response = harness.key(Key::Escape, |ui, theme| sizes(ui, theme, &mut text));
    assert!(!list_state(&harness.ctx, response.id).open);
    assert_eq!(text, "14");
    let response = harness.frame(vec![], |ui, theme| sizes(ui, theme, &mut text));
    assert!(response.has_focus(), "typing goes on after Escape");
}

// ----- Every component, laid out ------------------------------------------------

#[test]
fn every_input_fits_its_density_and_the_review_sheets_draw() {
    let mut harness = Harness::new();
    for density in Density::ALL {
        let heights = harness.frame(vec![], |ui, theme| {
            density.scope(ui, |ui| {
                let mut text = "Text".to_owned();
                let mut number = 3.0;
                let mut chosen = 0;
                [
                    text_field("text", &mut text).show(ui, theme).rect.height(),
                    search_field("search", &mut text)
                        .show(ui, theme)
                        .rect
                        .height(),
                    number_field("number", &mut number)
                        .show(ui, theme)
                        .rect
                        .height(),
                    dropdown("drop", &mut chosen, &BLENDS)
                        .show(ui, theme)
                        .rect
                        .height(),
                    combo("combo", &mut text, &SIZES)
                        .show(ui, theme)
                        .rect
                        .height(),
                ]
            })
        });
        for height in heights {
            assert_eq!(height, density.control_height(), "{density:?}");
        }
    }
    for page in Sheet::ALL {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 1200.0));
        harness.frame(vec![], |ui, theme| sheet(ui.painter(), rect, theme, page));
        assert!(!page.name().is_empty());
    }
}

// ----- The picker box -----------------------------------------------------------

/// Draws a picker box showing "Georgia", open while `open`.
fn font_box(ui: &mut Ui, theme: &Theme, open: bool) -> Response {
    picker_box(ui, "font", "Georgia", "Font", open, 160.0, theme)
}

#[test]
fn a_picker_box_is_clicked_named_and_says_what_it_shows() {
    let mut harness = Harness::new();
    let response = harness.frame(vec![], |ui, theme| font_box(ui, theme, false));
    assert_eq!(response.rect.width(), 160.0);
    let at = response.rect.center();
    let response = harness.click(at, |ui, theme| font_box(ui, theme, false));
    assert!(response.clicked(), "a click reaches the caller");
    let response = harness.frame(vec![], |ui, theme| font_box(ui, theme, true));
    assert!(response.has_focus(), "a click gives it the keys");
    let response = harness.key(Key::Enter, |ui, theme| font_box(ui, theme, false));
    assert!(
        response.clicked(),
        "Enter while it holds focus opens it too"
    );
    harness.ctx.enable_accesskit();
    let (_, output) = harness.frame_output(vec![], |ui, theme| font_box(ui, theme, true));
    let node = output
        .platform_output
        .accesskit_update
        .iter()
        .flat_map(|update| update.nodes.iter())
        .map(|(_, node)| node)
        .find(|node| node.label() == Some("Font"))
        .expect("the box is named");
    assert_eq!(node.role(), egui::accesskit::Role::ComboBox);
    assert_eq!(node.value(), Some("Georgia"));
}
