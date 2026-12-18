//! A single, left-to-right sequence of tiles with one vertical scroll area.
use egui::{Id, Rect, Ui, Vec2, pos2, vec2};

/// Place items in strict reading order: left-to-right, then the next row.
/// A spanning item starts on a fresh row, uses the entire width, and forces
/// the next item to start on the row below it.
#[must_use]
pub(crate) fn rows(area: Rect, sizes: &[Vec2], spans: &[bool], gap: f32) -> (Vec<Rect>, f32) {
    let gap = gap.max(0.0);
    let mut rects = Vec::with_capacity(sizes.len());
    let (mut x, mut y, mut row_height) = (area.left(), area.top(), 0.0_f32);

    for (index, size) in sizes.iter().enumerate() {
        let span = spans.get(index).copied().unwrap_or(false);
        if span {
            if x > area.left() {
                y += row_height + gap;
                x = area.left();
                row_height = 0.0;
            }
            let height = size.y.max(1.0);
            rects.push(Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), height)));
            y += height + gap;
            continue;
        }

        let width = size.x.max(1.0).min(area.width());
        let height = size.y.max(1.0);
        if x > area.left() && x + width > area.right() {
            y += row_height + gap;
            x = area.left();
            row_height = 0.0;
        }
        rects.push(Rect::from_min_size(pos2(x, y), vec2(width, height)));
        x += width + gap;
        row_height = row_height.max(height);
    }

    let bottom = if x > area.left() { y + row_height } else { y - gap };
    (rects, (bottom - area.top()).max(0.0))
}

/// Run the whole tile sequence inside one vertically scrolling viewport.
/// Keep all tile painting and interaction inside `add_contents`; egui then
/// clips it to the viewport and provides one shared, always-visible bar.
pub(crate) fn scroll<R>(ui: &mut Ui, id: Id, add_contents: impl FnOnce(&mut Ui) -> R)
    -> egui::scroll_area::ScrollAreaOutput<R>
{
    egui::ScrollArea::vertical()
        .id_salt(id)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, add_contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_in_sequence_and_span_starts_a_new_row() {
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
        let (r, height) = rows(area, &[
            vec2(100.0, 30.0), vec2(100.0, 50.0), vec2(100.0, 20.0),
            vec2(80.0, 25.0), vec2(70.0, 40.0),
        ], &[false, false, true, false, false], 10.0);
        assert_eq!(r[0].min, pos2(0.0, 0.0));
        assert_eq!(r[1].min, pos2(110.0, 0.0));
        assert_eq!(r[2], Rect::from_min_size(pos2(0.0, 60.0), vec2(300.0, 20.0)));
        assert_eq!(r[3].min, pos2(0.0, 90.0));
        assert_eq!(r[4].min, pos2(90.0, 90.0));
        assert_eq!(height, 130.0);
    }
}
