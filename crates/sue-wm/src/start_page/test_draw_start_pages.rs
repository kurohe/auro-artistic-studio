use super::*;

const EVERY: [Icon; 40] = [
    Icon::More,
    Icon::ArrowLeft,
    Icon::Film,
    Icon::Draw,
    Icon::Projects,
    Icon::Materials,
    Icon::Transfers,
    Icon::Help,
    Icon::Settings,
    Icon::Plus,
    Icon::Delete,
    Icon::Rename,
    Icon::Heart,
    Icon::Details,
    Icon::ChevronRight,
    Icon::ChevronDown,
    Icon::Search,
    Icon::ViewGrid,
    Icon::ViewGridSmall,
    Icon::ViewList,
    Icon::SortUp,
    Icon::SortDown,
    Icon::Close,
    Icon::External,
    Icon::Moon,
    Icon::Folder,
    Icon::Wrench,
    Icon::Check,
    Icon::Picture,
    Icon::ToolBrush,
    Icon::MaterialPattern,
    Icon::MaterialTone,
    Icon::Cube,
    Icon::Recent,
    Icon::Tag,
    Icon::MoveTo,
    Icon::Book,
    Icon::Feedback,
    Icon::Mail,
    Icon::All,
];

#[test]
fn every_widget_draws_and_a_popup_closes_on_escape() {
    let mut rice = sue_rice::RiceSchema::new();
    crate::register_rice(&mut rice).unwrap();
    let theme = Theme::from_rice(&rice);
    let ctx = egui::Context::default();
    let mut closed = false;
    for frame in 0..2 {
        let mut input = egui::RawInput::default();
        if frame == 1 {
            input.events.push(egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        let output = ctx.run_ui(input, |ui| {
            for (index, picture) in EVERY.iter().enumerate() {
                let rect =
                    Rect::from_min_size(pos2(index as f32 * 20.0, 0.0), Vec2::splat(18.0));
                square_icon(ui.painter(), rect, *picture, theme.text);
            }
            let mut text = "cat".to_owned();
            search_box(ui, &mut text, "Search", 200.0, &theme);
            chip(ui, "Tones", true, &theme);
            check(ui, "Select All", Chosen::Some, &theme);
            let mut current = 0;
            dropdown(
                ui,
                Id::unique("sort"),
                &mut current,
                &["Name".to_owned()],
                120.0,
                &theme,
            );
            let row = Category {
                glyph: Some(Icon::All),
                label: "All".into(),
                depth: 0,
                open: Some(true),
            };
            category(ui, 180.0, &row, true, &theme);
            let shown = Card {
                title: "Cat".into(),
                detail: "just now".into(),
                picture: None,
                placeholder: Icon::Picture,
                favorite: Some(true),
                chosen: true,
                hover: String::new(),
            };
            card(ui, vec2(144.0, 190.0), &shown, &theme);
            card(ui, vec2(96.0, 118.0), &shown, &theme);
            list_row(ui, 400.0, &shown, &theme);
            let outcome = popup(ui.ctx(), "test", "Help", vec2(420.0, 300.0), &theme, |ui| {
                group(
                    ui,
                    &[
                        Row::new(Some(Icon::Moon), "Dark mode", Trailing::Switch(true)),
                        Row::new(None, "Version", Trailing::Text("1.0".into())).detail("Auro Artistic Studio"),
                    ],
                    &theme,
                );
            });
            closed |= outcome == PopupOutcome::Closed;
        });
        assert!(!output.shapes.is_empty());
        output.drop_without_applying_deltas();
    }
    assert!(closed, "Escape closes a popup");
}
