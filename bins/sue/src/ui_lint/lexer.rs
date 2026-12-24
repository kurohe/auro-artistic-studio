use super::*;

fn counted(source: &str) -> Counts {
    let mut lexed = lex(source);
    drop_unseen(&mut lexed.code, &["checkerboard"]);
    count(&lexed.code)
}

#[test]
fn numbers_are_told_from_names() {
    for yes in [
        "4",
        "4.0",
        "0.5_f32",
        "12u8",
        "-1.0",
        "1e3",
        "0.45 * appear",
    ] {
        assert!(has_number(yes), "{yes}");
    }
    for no in [
        "theme.radius",
        "x.0",
        "size",
        "f32::MAX",
        "a.max(4.0)",
        "rect.width()",
    ] {
        assert!(!has_number(no), "{no}");
    }
    assert!(has_number("rect.width() - 8.0"));
}

#[test]
fn each_kind_of_literal_lands_in_its_column() {
    let source = r#"
            fn ui(ui: &mut Ui, painter: &Painter, theme: &Theme) {
                let a = Color32::from_rgb(200, 40, 40);
                let b = Color32::WHITE;
                let c = Color32::TRANSPARENT;
                let d = Color32::from_gray(theme.level);
                let e = RichText::new("x").size(13.0);
                let f = theme.font(12.0);
                painter.rect_filled(rect, 4.0, theme.panel);
                painter.rect_filled(rect, theme.control_radius, theme.panel);
                painter.circle_filled(center, 3.0, theme.text);
                ui.add_space(8.0);
                ui.add_space(theme.padding);
                let g = egui::vec2(20.0, theme.row);
                let h = Vec2::splat(theme.icon);
                let i = Stroke::new(1.5, theme.border);
                let j = theme.text.gamma_multiply(0.45 * appear);
                ui.spacing_mut().item_spacing.x = 2.0;
            }
        "#;
    assert_eq!(counted(source), Counts::new([2, 2, 2, 2, 1, 1, 1]));
}

#[test]
fn comments_strings_tests_and_pictures_are_not_counted() {
    let source = r#"
            // painter.rect_filled(rect, 4.0, theme.panel);
            /* ui.add_space(8.0); /* nested */ vec2(1.0, 2.0) */
            fn label() -> &'static str { "ui.add_space(8.0)" }
            fn checkerboard(painter: &Painter) { painter.rect_filled(r, 0.0, Color32::WHITE); }
            #[cfg(test)]
            mod tests { fn t() { let v = vec2(3.0, 4.0); } }
            fn kept<'a>(x: &'a str) { let c = 'x'; ui.add_space(2.0); }
        "#;
    assert_eq!(counted(source), Counts::new([0, 0, 0, 1, 0, 0, 0]));
}

#[test]
fn an_overlay_leaves_out_its_colors_only() {
    let source = r"
            fn overlays(painter: &Painter) {
                let violet = Color32::from_rgb(170, 120, 255);
                painter.circle_stroke(at, 4.0, Stroke::new(1.5, violet.gamma_multiply(0.4)));
            }
            fn panel(ui: &mut Ui) { let red = Color32::from_rgb(220, 40, 40); }
        ";
    let lexed = lex(source);
    assert_eq!(
        count_file(&lexed.code, &["overlays"]),
        Counts::new([1, 0, 1, 0, 0, 1, 0]),
        "the overlay's sizes and strokes count, its colors do not"
    );
    assert_eq!(
        count_file(&lexed.code, &[]),
        Counts::new([2, 0, 1, 0, 0, 1, 1])
    );
}

#[test]
fn an_area_is_its_file_and_its_folder() {
    let folder = "crates/sue-paint/src/panels";
    assert!(in_area("crates/sue-paint/src/panels.rs", folder));
    assert!(in_area("crates/sue-paint/src/panels/layers.rs", folder));
    assert!(in_area("crates/sue-paint/src/panels/tool/brush.rs", folder));
    assert!(!in_area("crates/sue-paint/src/panels_old.rs", folder));
    assert!(!in_area("crates/sue-paint/src/panel.rs", folder));
}

#[test]
fn a_character_literal_may_hold_a_quote() {
    let lexed = lex(r"let q = '\''; let b = '\\'; ui.add_space(4.0);");
    let texts: Vec<&str> = lexed.literals.iter().map(|(_, s)| s.as_str()).collect();
    assert_eq!(texts, ["'", "\\"]);
    assert_eq!(count(&lexed.code).space, 1);
}

#[test]
fn literals_are_decoded_for_the_glyph_guard() {
    let lexed = lex(r##"let a = "\u{2699} Settings"; let b = '\u{25B6}'; let r = r#"→"#;"##);
    let text: String = lexed.literals.iter().map(|(_, s)| s.as_str()).collect();
    let glyphs: Vec<char> = text.chars().filter(|c| is_icon_glyph(*c)).collect();
    assert_eq!(glyphs, ['\u{2699}', '\u{25B6}', '\u{2192}']);
    assert!(!is_icon_glyph('A') && !is_icon_glyph('\u{2026}') && !is_icon_glyph('\u{00B0}'));
}
