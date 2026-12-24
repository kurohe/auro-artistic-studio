use super::*;

fn shapes(drawing: &Drawing) -> Vec<&Shape> {
    drawing
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Shape(shape) => Some(shape),
            Item::Masked { .. } => None,
        })
        .collect()
}

#[test]
fn the_view_box_is_scaled_into_the_canvas_and_centered() {
    let (drawing, problems) = read(
        r##"<svg viewBox="0 0 48 24" xmlns="http://www.w3.org/2000/svg"><path d="M0 0 L48 24" stroke="#000" fill="none" stroke-width="4"/></svg>"##,
    );
    assert!(problems.is_empty(), "{problems:?}");
    let found = shapes(&drawing);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].paint, Paint::Stroke(2.0));
    assert_eq!(found[0].paths[0].start, [0.0, 6.0]);
    assert_eq!(
        found[0].paths[0].segments,
        vec![Segment::Line([24.0, 18.0])]
    );
}

#[test]
fn shapes_become_outlines() {
    let (drawing, problems) = read(
        r##"<svg viewBox="0 0 24 24">
                <line x1="2" y1="2" x2="22" y2="2" stroke="black"/>
                <polyline points="2,4 6,8 10,4" fill="none" stroke="black"/>
                <polygon points="2 10 6 14 10 10"/>
                <rect x="2" y="16" width="6" height="4"/>
                <rect x="12" y="16" width="8" height="6" rx="2"/>
                <circle cx="17" cy="7" r="3"/>
                <ellipse cx="17" cy="12" rx="3" ry="1"/>
            </svg>"##,
    );
    assert!(problems.is_empty(), "{problems:?}");
    let found = shapes(&drawing);
    assert_eq!(found.len(), 7);
    assert_eq!(found[1].paths[0].segments.len(), 2);
    assert!(found[2].paths[0].closed);
    assert_eq!(found[3].paths[0].segments.len(), 3);
    assert_eq!(found[4].paths[0].segments.len(), 8);
    assert!(matches!(found[5].paths[0].segments[0], Segment::Arc { .. }));
}

#[test]
fn styles_inherit_and_the_style_attribute_wins() {
    let (drawing, problems) = read(
        r##"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <g stroke-width="3"><path d="M2 2 H20" style="stroke-width: 1px; fill: #fff"/></g>
                <path d="M2 6 H20" stroke="none"/>
                <path d="M2 8 H20" display="none"/>
            </svg>"##,
    );
    assert!(!problems.contains(&Problem::Empty), "{problems:?}");
    let found = shapes(&drawing);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].paint, Paint::Fill { even_odd: false });
    assert_eq!(found[1].paint, Paint::Stroke(1.0));
}

#[test]
fn transforms_map_points_and_arcs() {
    let (drawing, _) = read(
        r##"<svg viewBox="0 0 24 24"><g transform="translate(2 3) scale(2)"><circle cx="2" cy="2" r="1"/></g>
               <ellipse transform="scale(2 1)" cx="4" cy="10" rx="1" ry="1"/>
               <path transform="rotate(90 12 12)" d="M12 2 V6" stroke="#000"/></svg>"##,
    );
    let found = shapes(&drawing);
    assert_eq!(found[0].paths[0].start, [8.0, 7.0]);
    match found[0].paths[0].segments[0] {
        Segment::Arc { radii, to, .. } => {
            assert_eq!(radii, [2.0, 2.0]);
            assert_eq!(to, [4.0, 7.0]);
        }
        other => panic!("{other:?}"),
    }
    // Scaled unevenly, the circle is an ellipse of cubic curves.
    assert!(
        found[1].paths[0]
            .segments
            .iter()
            .all(|segment| matches!(segment, Segment::Cubic(..)))
    );
    let end = found[1].paths[0].segments.last().unwrap().end();
    assert!((end[0] - 10.0).abs() < 1e-4 && (end[1] - 10.0).abs() < 1e-4);
    let line = &found[3].paths[0];
    assert!((line.start[0] - 22.0).abs() < 1e-4 && (line.start[1] - 12.0).abs() < 1e-4);
}

#[test]
fn what_cannot_be_read_is_named_and_the_rest_is_drawn() {
    let (drawing, problems) = read(
        r##"<svg viewBox="0 0 24 24"><style>.a{fill:red}</style>
                <text x="2" y="2">A</text><image href="a.png"/>
                <path d="M2 2 L10 10 Q" stroke="#000" clip-path="url(#c)"/>
                <rect width="abc" height="4"/>
                <circle r="4" cx="12" cy="12" fill="url(#gradient)" mask="url(#missing)"/>
            </svg>"##,
    );
    assert!(problems.contains(&Problem::StyleSheet));
    assert!(problems.contains(&Problem::NotDrawn {
        element: "text".to_owned()
    }));
    assert!(problems.contains(&Problem::NotDrawn {
        element: "image".to_owned()
    }));
    assert!(problems.contains(&Problem::PathData {
        element: "path".to_owned(),
        fault: PathFault::MissingNumber,
        at: 13,
    }));
    assert!(problems.contains(&Problem::Ignored {
        attribute: "clip-path".to_owned()
    }));
    assert!(problems.contains(&Problem::BadValue {
        element: "rect".to_owned(),
        attribute: "width".to_owned()
    }));
    assert!(problems.contains(&Problem::PlainInk));
    assert!(problems.contains(&Problem::NoMask {
        id: "missing".to_owned()
    }));
    // The path up to its fault and the circle are drawn.
    assert_eq!(shapes(&drawing).len(), 3);
}

#[test]
fn nothing_readable_is_said_plainly() {
    assert_eq!(read("not svg at all").1, vec![Problem::NoSvg]);
    assert_eq!(read("<svg/>").1, vec![Problem::Empty]);
    assert_eq!(read("").1, vec![Problem::NoSvg]);
    let (_, problems) =
        read(r##"<svg viewBox="0 0 0 5"><path d="M1 1 H4" stroke="#000"/></svg>"##);
    assert_eq!(
        problems,
        vec![Problem::BadValue {
            element: "svg".to_owned(),
            attribute: "viewBox".to_owned()
        }]
    );
}

#[test]
fn masks_keep_light_and_cut_dark() {
    let (drawing, problems) = read(
        r##"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor">
                <mask id="m"><rect width="24" height="24" fill="#fff" stroke="none"/><path d="M12 2 V22" stroke="#000" stroke-width="4.5"/></mask>
                <g mask="url(#m)"><path d="M2 12 H22"/></g>
            </svg>"##,
    );
    assert!(problems.is_empty(), "{problems:?}");
    let [Item::Masked { items, mask }] = drawing.items.as_slice() else {
        panic!("{:?}", drawing.items);
    };
    assert_eq!(items.len(), 1);
    assert_eq!(mask.len(), 2);
    assert!(mask[0].keep && !mask[1].keep);
    assert_eq!(mask[1].shape.paint, Paint::Stroke(4.5));
}

#[test]
fn transform_lists_read() {
    assert_eq!(
        transform("translate(1,2)"),
        Some(Matrix([1.0, 0.0, 0.0, 1.0, 1.0, 2.0]))
    );
    assert_eq!(
        transform("scale(2) translate(1 1)").map(|m| m.map([0.0, 0.0])),
        Some([2.0, 2.0])
    );
    assert!(transform("wobble(3)").is_none());
    assert!(transform("matrix(1 2 3)").is_none());
    assert_eq!(numbers("1-2 3e1,4"), Some(vec![1.0, -2.0, 30.0, 4.0]));
}
