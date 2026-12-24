use super::*;
use egui::Pos2;
use sue_wm::dock::GROUP_INSET;

fn all(_: Palette) -> bool {
    true
}

fn body() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0))
}

#[test]
fn the_default_is_a_vertical_strip_of_full_width_rows_and_canvas() {
    let dock = Dock::default();
    let laid = dock.layout_vertical_strip(body(), &all, 0.0);
    assert!(laid.workspace);
    assert!(laid.scroll_max > 0.0);
    assert_eq!(dock.left.len(), 3);
    assert_eq!(dock.right.len(), 2);
    assert_eq!(laid.columns.len(), 5);
    assert!(laid.center.width() > body().width() - 2.0 * GROUP_INSET - 1.0);

    let rect = |palette| {
        laid.docked()
            .find(|(found, _)| *found == palette)
            .unwrap()
            .1
    };
    // Windows in one rotated Niri column share a horizontal row.
    assert!((rect(Palette::Tools).center().y - rect(Palette::QuickAccess).center().y).abs() < 1.0);
    assert!(rect(Palette::Tools).right() < rect(Palette::QuickAccess).left());
    assert!((rect(Palette::SubTool).center().y - rect(Palette::Color).center().y).abs() < 1.0);
    assert!(rect(Palette::SubTool).right() < rect(Palette::ToolProperty).left());
    // Each row is vertically distinct; the canvas is a tile of the third.
    assert!(laid.columns[0].2.bottom() < laid.columns[1].2.top());
    assert!(laid.columns[1].2.bottom() < laid.columns[2].2.top());
    assert!(laid.columns[2].2.contains_rect(laid.center));
    assert!(laid.columns[2].2.bottom() < laid.columns[3].2.top());
    assert!(laid.columns[3].2.bottom() < laid.columns[4].2.top());
    // One scroll offset moves every row and the canvas by the same amount.
    let scrolled = dock.layout_vertical_strip(body(), &all, 100.0);
    assert!((scrolled.center.top() - laid.center.top() + 100.0).abs() < 1.0);
    assert!((scrolled.columns[0].2.top() - laid.columns[0].2.top() + 100.0).abs() < 1.0);
}

#[test]
fn sides_fold_into_icons_and_close_and_come_back() {
    let mut dock = Dock::default();
    let open = dock.layout(body(), &all, 0.0);
    dock.folded[1] = true;
    let laid = dock.layout(body(), &all, 0.0);
    assert!(laid.icons.contains(&Palette::Navigator));
    assert!(!laid.docked().any(|(p, _)| p == Palette::Layer));
    dock.folded[0] = true;
    let laid = dock.layout(body(), &all, 0.0);
    assert!(
        laid.docked().any(|(p, _)| p == Palette::Tools),
        "the tools stay"
    );
    assert!(laid.left_icons.contains(&Palette::SubTool));
    dock.hidden = [true; 2];
    let back = Dock::from_lines(&dock.to_lines()).unwrap();
    assert_eq!((back.folded, back.hidden), ([true; 2], [true; 2]));
    dock.hidden = [false; 2];
    dock.folded = [false; 2];
    assert_eq!(dock.layout(body(), &all, 0.0), open);
}
