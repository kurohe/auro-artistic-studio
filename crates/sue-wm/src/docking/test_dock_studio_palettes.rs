#[test]
fn a_crowded_column_gives_each_group_its_least_from_the_others() {
    // Navigator, Layer Property and Layer, by weight 0.3, 0.2, 0.5,
    // the Layer palette needing 250 points for its tools and a few
    // layers, in a column 400 tall (1366 by 768 at 150 percent).
    let sizes = super::share(400.0, &[(0.3, 114.0), (0.2, 114.0), (0.5, 250.0)]);
    assert!(
        (sizes.iter().sum::<f32>() - 400.0).abs() < 0.01,
        "{sizes:?}"
    );
    // The leasts do not fit: each gets the same share of its own.
    assert!(
        (sizes[2] / 250.0 - sizes[0] / 114.0).abs() < 0.01,
        "{sizes:?}"
    );
    // Room enough: the Layer palette has its least, made up from the
    // largest of the others' room (the Navigator's), never below
    // theirs.
    let sizes = super::share(660.0, &[(0.3, 114.0), (0.2, 114.0), (0.5, 400.0)]);
    assert!((sizes[2] - 400.0).abs() < 0.01, "{sizes:?}");
    assert!((sizes[1] - 132.0).abs() < 0.01, "{sizes:?}");
    assert!((sizes[0] - 128.0).abs() < 0.01, "{sizes:?}");
    // Plenty: by weight.
    let sizes = super::share(1000.0, &[(0.3, 114.0), (0.2, 114.0), (0.5, 250.0)]);
    assert!((sizes[2] - 500.0).abs() < 0.01, "{sizes:?}");
}

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pane {
    Tools,
    Brush,
    Color,
    Layers,
    Nav,
    History,
    Timeline,
    Bar,
    Slider,
}

impl DockPanel for Pane {
    fn all() -> &'static [Self] {
        &[
            Pane::Tools,
            Pane::Brush,
            Pane::Color,
            Pane::Layers,
            Pane::Nav,
            Pane::History,
            Pane::Timeline,
            Pane::Bar,
            Pane::Slider,
        ]
    }

    fn key(self) -> &'static str {
        match self {
            Pane::Tools => "tools",
            Pane::Brush => "brush",
            Pane::Color => "color",
            Pane::Layers => "layers",
            Pane::Nav => "nav",
            Pane::History => "history",
            Pane::Timeline => "timeline",
            Pane::Bar => "bar",
            Pane::Slider => "slider",
        }
    }

    fn named(text: &str) -> Option<Self> {
        Self::all()
            .iter()
            .copied()
            .find(|pane| pane.key() == text || format!("Old {}", pane.key()) == text)
    }

    fn fixed_width(self) -> Option<f32> {
        (self == Pane::Tools).then_some(46.0)
    }

    fn anchored(self) -> bool {
        self == Pane::Tools
    }

    fn optional(self) -> bool {
        self == Pane::Slider
    }

    fn min_height(self) -> f32 {
        if self == Pane::Bar { 34.0 } else { 90.0 }
    }

    fn styles() -> &'static [LayoutStyle<Self>] {
        &STYLES
    }
}

/// The test panel's styles: the default, a second one and one that is
/// not built yet.
static STYLES: [LayoutStyle<Pane>; 3] = [
    LayoutStyle {
        id: "classic",
        label: "style-classic",
        available: true,
        layout: classic,
    },
    LayoutStyle {
        id: "wide",
        label: "style-wide",
        available: true,
        layout: wide,
    },
    LayoutStyle {
        id: "later",
        label: "style-later",
        available: false,
        layout: wide,
    },
];

fn classic() -> DockLayout<Pane> {
    let mut dock = DockLayout::empty();
    dock.top = vec![Group::one(Pane::Bar, 1.0)];
    dock.left = vec![
        Column::of(&[(Pane::Tools, 1.0)], 46.0),
        Column::of(&[(Pane::Brush, 0.5), (Pane::Color, 0.5)], 240.0),
    ];
    dock.right = vec![Column::of(&[(Pane::Nav, 0.4), (Pane::Layers, 0.6)], 300.0)];
    dock.bottom = vec![Group::one(Pane::Timeline, 1.0)];
    dock.iconized = vec![Pane::History];
    dock
}

/// Everything at the right, the timeline folded under the work area
/// and no history at all.
fn wide() -> DockLayout<Pane> {
    let mut dock = DockLayout::empty();
    dock.top = vec![Group::one(Pane::Bar, 1.0)];
    dock.right = vec![
        Column::of(&[(Pane::Tools, 1.0)], 46.0),
        Column::of(
            &[(Pane::Brush, 0.3), (Pane::Color, 0.3), (Pane::Nav, 0.4)],
            280.0,
        ),
        Column::of(&[(Pane::Layers, 1.0)], 260.0),
    ];
    dock.bottom = vec![Group::one(Pane::Timeline, 1.0)];
    dock.row_folded[Row::Bottom.index()] = true;
    dock.closed = vec![Pane::History];
    dock
}

fn all(_: Pane) -> bool {
    true
}

fn body() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 900.0))
}

#[test]
fn the_default_layout_places_columns_bottom_and_strip() {
    let dock = DockLayout::<Pane>::default();
    let laid = dock.layout(body(), &all, 0.0);
    assert_eq!(laid.groups.len(), 7);
    assert_eq!(laid.icons, [Pane::History]);
    assert_eq!(laid.center.left(), 46.0 + 240.0);
    assert_eq!(laid.center.right(), 1600.0 - 300.0 - STRIP);
    let timeline = laid.bottom.unwrap();
    assert_eq!(timeline.height(), 160.0);
    assert_eq!(laid.center.bottom(), timeline.top());
    // The top row spans the window over the columns.
    let top = laid.top.unwrap();
    assert_eq!((top.width(), top.height()), (1600.0, 38.0));
    assert_eq!(laid.center.top(), 38.0);
    assert!(laid.columns.iter().all(|(_, _, rect)| rect.top() == 38.0));
    assert_eq!(laid.edges.len(), 3, "every column resizes, the tools too");
    assert_eq!(laid.splits.len(), 2);
    // Without its palette, no bottom row.
    let laid = dock.layout(body(), &|pane| pane != Pane::Timeline, 0.0);
    assert!(laid.bottom.is_none());
    assert_eq!(laid.center.bottom(), 900.0);
}

#[test]
fn vertical_strip_reverses_right_columns_and_drop_edges() {
    let mut dock = DockLayout::<Pane>::empty();
    dock.right = vec![
        Column::of(&[(Pane::History, 1.0)], 120.0),
        Column::of(&[(Pane::Layers, 1.0)], 160.0),
    ];
    let laid = dock.layout_vertical_strip(body(), &all, 0.0);
    let layers = laid.groups.iter().find(|group| group.active == Pane::Layers).unwrap();
    let history = laid.groups.iter().find(|group| group.active == Pane::History).unwrap();
    assert!(layers.rect.top() < history.rect.top(), "the innermost right row follows the canvas");

    let (top, _) = dock.drop_at(
        &laid,
        pos2(layers.rect.center().x, layers.rect.top() + 1.0),
        Pane::Color,
    );
    assert_eq!(
        top,
        Target::Column {
            side: Side::Right,
            beside: Some((Pane::Layers, true)),
        },
        "the upper lip inserts inward in the stored right-side order",
    );
    let (bottom, _) = dock.drop_at(
        &laid,
        pos2(layers.rect.center().x, layers.rect.bottom() - 1.0),
        Pane::Color,
    );
    assert_eq!(
        bottom,
        Target::Column {
            side: Side::Right,
            beside: Some((Pane::Layers, false)),
        },
        "the lower lip inserts outward in the stored right-side order",
    );
}

#[test]
fn palettes_dock_as_tabs_and_tabs_reorder() {
    let mut dock = DockLayout::<Pane>::default();
    dock.put(
        Pane::Color,
        Target::Join {
            anchor: Pane::Layers,
            before: false,
        },
    );
    let (holder, index) = dock.find(Pane::Color).unwrap();
    assert_eq!(holder, Holder::Column(Side::Right, 0));
    assert_eq!(
        dock.right[0].groups[index].tabs,
        [Pane::Layers, Pane::Color]
    );
    assert_eq!(dock.right[0].groups[index].active, 1, "the new tab shows");
    assert_eq!(dock.left[1].groups.len(), 1, "it left its old group");
    // The tab strip shows, and the palette is drawn below it.
    let laid = dock.layout(body(), &all, 0.0);
    let group = laid
        .groups
        .iter()
        .find(|group| group.tabs.contains(&Pane::Color))
        .unwrap();
    assert_eq!(group.tab_rects.len(), 2);
    assert_eq!(group.body.top(), group.rect.top() + TAB_STRIP);
    assert_eq!(group.active, Pane::Color);
    // Dropped before the first tab, it comes first.
    dock.put(
        Pane::Color,
        Target::Join {
            anchor: Pane::Layers,
            before: true,
        },
    );
    assert_eq!(
        dock.right[0].groups[index].tabs,
        [Pane::Color, Pane::Layers]
    );
    dock.choose(Pane::Layers);
    assert_eq!(dock.right[0].groups[index].active, 1);
    // A hidden tab gives way to the next.
    let laid = dock.layout(body(), &|pane| pane != Pane::Layers, 0.0);
    let group = laid
        .groups
        .iter()
        .find(|group| group.tabs.contains(&Pane::Color))
        .unwrap();
    assert_eq!(group.active, Pane::Color);
    assert!(group.tab_rects.is_empty(), "one tab left: no strip");
}

#[test]
fn palettes_undock_float_go_beside_into_columns_and_the_bottom() {
    let mut dock = DockLayout::<Pane>::default();
    dock.put(Pane::Layers, Target::Float(pos2(100.0, 120.0)));
    assert_eq!(dock.find(Pane::Layers), None);
    assert_eq!(dock.floating[0].0, Pane::Layers);
    dock.put(
        Pane::Layers,
        Target::Beside {
            anchor: Pane::Brush,
            after: false,
        },
    );
    assert_eq!(
        dock.find(Pane::Layers),
        Some((Holder::Column(Side::Left, 1), 0))
    );
    assert!(dock.floating.is_empty());
    dock.put(
        Pane::Nav,
        Target::Column {
            side: Side::Left,
            beside: Some((Pane::Tools, true)),
        },
    );
    assert_eq!(
        dock.find(Pane::Nav),
        Some((Holder::Column(Side::Left, 1), 0))
    );
    assert!(dock.right.is_empty(), "the emptied column goes");
    dock.put(Pane::Color, Target::Bottom);
    assert_eq!(dock.find(Pane::Color), Some((Holder::Bottom, 1)));
    dock.put(Pane::Color, Target::Icon);
    assert!(dock.iconized.contains(&Pane::Color));
    // Dropped onto itself, nothing moves.
    let before = dock.clone();
    dock.put(
        Pane::Nav,
        Target::Join {
            anchor: Pane::Nav,
            before: false,
        },
    );
    assert_eq!(dock, before);
    assert!(
        dock.left
            .iter()
            .chain(&dock.right)
            .all(|column| column.groups.iter().all(|group| !group.tabs.is_empty()))
    );
}

#[test]
fn drops_follow_the_pointer() {
    let dock = DockLayout::<Pane>::default();
    let laid = dock.layout(body(), &all, 0.0);
    let layers = laid
        .groups
        .iter()
        .find(|group| group.active == Pane::Layers)
        .unwrap()
        .rect;
    let (drop, _) = dock.drop_at(&laid, layers.center(), Pane::Color);
    assert_eq!(
        drop,
        Target::Join {
            anchor: Pane::Layers,
            before: false
        }
    );
    let (drop, _) = dock.drop_at(&laid, layers.center_top() + vec2(0.0, 5.0), Pane::Color);
    assert_eq!(
        drop,
        Target::Beside {
            anchor: Pane::Layers,
            after: false
        }
    );
    let (drop, _) = dock.drop_at(&laid, layers.left_center() + vec2(3.0, 0.0), Pane::Color);
    assert!(matches!(
        drop,
        Target::Column {
            side: Side::Right,
            beside: Some((_, true))
        }
    ));
    let (drop, _) = dock.drop_at(&laid, laid.strip.unwrap().center(), Pane::Color);
    assert_eq!(drop, Target::Icon);
    let center = laid.center;
    let (drop, _) = dock.drop_at(&laid, center.center(), Pane::Color);
    assert!(matches!(drop, Target::Float(_)));
    let (drop, _) = dock.drop_at(&laid, center.left_center() + vec2(5.0, 0.0), Pane::Color);
    assert_eq!(
        drop,
        Target::Column {
            side: Side::Left,
            beside: None
        }
    );
    // A palette of fixed width never becomes a tab.
    let (drop, _) = dock.drop_at(&laid, layers.center(), Pane::Tools);
    assert!(matches!(drop, Target::Beside { .. }));
}

#[test]
fn a_layout_round_trips_as_lines_and_reads_older_lines() {
    let mut dock = DockLayout::<Pane>::default();
    dock.put(
        Pane::Color,
        Target::Join {
            anchor: Pane::Layers,
            before: false,
        },
    );
    dock.choose(Pane::Layers);
    dock.float(Pane::Nav, pos2(40.0, 60.0));
    dock.bottom_height = 210.0;
    dock.folded = [true, false];
    let back = DockLayout::<Pane>::from_lines(&dock.to_lines()).unwrap();
    assert_eq!(back, dock);
    assert!(DockLayout::<Pane>::from_lines(&["nonsense".to_owned()]).is_none());
    // The lines before tabs, with palettes named by title.
    let old: Vec<String> = [
        "left 46 Old tools=1",
        "left 240 Old brush=0.5,Old color=0.5",
        "right 300 Old nav=0.4,Old layers=0.6",
        "icon Old history",
        "timeline 200",
    ]
    .map(String::from)
    .to_vec();
    let read = DockLayout::<Pane>::from_lines(&old).unwrap();
    let expected = DockLayout::<Pane> {
        bottom_height: 200.0,
        ..DockLayout::default()
    };
    assert_eq!(read, expected, "the timeline comes back to the bottom");
}

#[test]
fn a_narrow_window_collapses_the_widest_columns_but_never_the_anchored() {
    let dock = DockLayout::<Pane>::default();
    let narrow = Rect::from_min_size(Pos2::ZERO, vec2(700.0, 700.0));
    let laid = dock.layout(narrow, &all, 0.0);
    assert!(laid.icons.contains(&Pane::Layers));
    assert!(laid.center.width() >= least_width() - 0.5);
    assert!(laid.docked().any(|(pane, _)| pane == Pane::Tools));
}

#[test]
fn palettes_dock_at_the_top_and_its_edge_drops_there() {
    let mut dock = DockLayout::<Pane>::default();
    let laid = dock.layout(body(), &all, 0.0);
    // The band along the work area's top drops into the top row.
    let (drop, _) = dock.drop_at(
        &laid,
        laid.center.center_top() + vec2(0.0, 10.0),
        Pane::Layers,
    );
    assert_eq!(drop, Target::Top);
    dock.put(Pane::Layers, drop);
    assert_eq!(dock.find(Pane::Layers), Some((Holder::Top, 1)));
    assert_eq!(dock.top_height, 90.0, "the row grows to what it holds");
    let laid = dock.layout(body(), &all, 0.0);
    let row = laid.top.unwrap();
    let layers = laid
        .groups
        .iter()
        .find(|group| group.active == Pane::Layers)
        .unwrap();
    assert_eq!(layers.holder, Holder::Top);
    assert_eq!(layers.rect.top(), row.top());
    assert!(
        laid.splits.iter().any(|split| split.holder == Holder::Top),
        "the line between the bar and the layers drags"
    );
    // Dropped on the bar's right end: a group of its own after it.
    let bar = laid
        .groups
        .iter()
        .find(|group| group.active == Pane::Bar)
        .unwrap()
        .rect;
    let (drop, _) = dock.drop_at(&laid, bar.right_center() - vec2(4.0, 0.0), Pane::Nav);
    assert_eq!(
        drop,
        Target::Beside {
            anchor: Pane::Bar,
            after: true
        }
    );
    // Hidden, the bar leaves no row; sliding out lifts the row away.
    let laid = dock.layout(
        body(),
        &|pane| !matches!(pane, Pane::Bar | Pane::Layers),
        0.0,
    );
    assert!(laid.top.is_none());
    assert_eq!(laid.center.top(), 0.0);
    let laid = dock.layout(body(), &all, 1.0);
    assert_eq!(laid.top.unwrap().bottom(), 0.0);
}

#[test]
fn layouts_kept_before_the_top_row_open_with_the_bar_on_top() {
    // Lines as the dock wrote them before it had a top row.
    let old: Vec<String> = [
        "column left 46 1:tools",
        "column left 240 0.5:brush 0.5:color",
        "column right 300 0.4:nav 0.6:layers",
        "bottom 180 1:timeline",
        "float 40 60 260 320 history",
    ]
    .map(String::from)
    .to_vec();
    let read = DockLayout::<Pane>::from_lines(&old).unwrap();
    assert_eq!(read.top, [Group::one(Pane::Bar, 1.0)]);
    assert_eq!(read.top_height, 38.0);
    assert_eq!(read.bottom_height, 180.0);
    assert_eq!(read.floating[0].0, Pane::History);
    assert!(read.windows.is_empty());
}

#[test]
fn reset_goes_to_the_saved_default_then_the_studios_own() {
    let mut dock = DockLayout::<Pane>::default();
    dock.put(Pane::Layers, Target::Top);
    let saved = dock.clone();
    dock.float(Pane::Brush, pos2(300.0, 300.0));
    let model = Pane::default_layout();
    assert!(
        dock.reset(Some(&saved), &model),
        "back to the saved default"
    );
    assert_eq!(dock, saved);
    assert!(
        !dock.reset(Some(&saved), &model),
        "already there: the studio's own"
    );
    assert_eq!(dock, Pane::default_layout());
    assert!(!dock.reset(None, &model));
    assert_eq!(dock, Pane::default_layout());
}

#[test]
fn styles_are_a_registry_and_an_unbuilt_one_is_never_chosen() {
    assert_eq!(Pane::default_layout(), classic(), "the first style's");
    assert_eq!(DockLayout::<Pane>::default(), classic());
    assert_eq!(Pane::style("wide").map(|style| style.id), Some("wide"));
    // Grayed out, unknown or missing: the default.
    for id in ["later", "nonsense", ""] {
        assert_eq!(Pane::style(id).map(|style| style.id), Some("classic"));
        assert_eq!(Pane::style_layout(id), classic());
    }
    assert_eq!(Pane::style_layout("wide"), wide());
    assert!(STYLES.iter().all(|style| !style.label.is_empty()));
}

#[test]
fn the_top_and_bottom_rows_fold_and_close_like_the_sides() {
    let mut dock = DockLayout::<Pane>::default();
    dock.row_folded[Row::Bottom.index()] = true;
    dock.put(
        Pane::Brush,
        Target::Join {
            anchor: Pane::Timeline,
            before: false,
        },
    );
    dock.put(
        Pane::Color,
        Target::Beside {
            anchor: Pane::Timeline,
            after: true,
        },
    );
    let laid = dock.layout(body(), &all, 0.0);
    assert!(laid.bottom.is_none(), "no row, only its icons");
    let strip = laid.bottom_strip.clone().unwrap();
    assert_eq!(
        strip.groups,
        [vec![Pane::Timeline, Pane::Brush], vec![Pane::Color]],
        "a group of tabs is one icon group"
    );
    assert_eq!(
        (strip.rect.left(), strip.rect.right()),
        (laid.center.left(), laid.center.right()),
        "under the work area, between the columns"
    );
    assert_eq!(laid.center.bottom(), 900.0 - STRIP);
    assert!(
        laid.splits
            .iter()
            .all(|split| split.holder != Holder::Bottom),
        "nothing to drag in a folded row"
    );
    // Dropped on the strip, a palette joins the row.
    let (drop, _) = dock.drop_at(&laid, strip.rect.center(), Pane::Nav);
    assert_eq!(drop, Target::Bottom);
    // Hidden palettes leave no icon; a row with none shows nothing.
    let laid = dock.layout(
        body(),
        &|pane| !matches!(pane, Pane::Timeline | Pane::Brush | Pane::Color),
        0.0,
    );
    assert!(laid.bottom_strip.is_none());
    assert_eq!(laid.center.bottom(), 900.0);
    // Closed: a thin bar that takes drops and opens the row again.
    dock.row_hidden[Row::Bottom.index()] = true;
    let laid = dock.layout(body(), &all, 0.0);
    assert!(laid.bottom_strip.is_none() && laid.bottom.is_none());
    let (row, bar) = laid.row_handles[0];
    assert_eq!((row, bar.height()), (Row::Bottom, HANDLE));
    assert_eq!(laid.center.bottom(), bar.top());
    let (drop, _) = dock.drop_at(&laid, bar.center(), Pane::Nav);
    assert_eq!(drop, Target::Bottom);
    dock.put(Pane::Nav, drop);
    assert!(!dock.row_hidden[Row::Bottom.index()], "a drop opens it");
    // The top row: folded across the window, closed to a bar.
    dock.row_folded[Row::Top.index()] = true;
    let laid = dock.layout(body(), &all, 0.0);
    assert!(laid.top.is_none());
    let top = laid.top_strip.clone().unwrap();
    assert_eq!(
        top.rect,
        Rect::from_min_size(Pos2::ZERO, vec2(1600.0, STRIP))
    );
    assert_eq!(top.groups, [vec![Pane::Bar]]);
    assert!(laid.columns.iter().all(|(_, _, rect)| rect.top() == STRIP));
    dock.row_hidden[Row::Top.index()] = true;
    let laid = dock.layout(body(), &all, 0.0);
    assert!(laid.top_strip.is_none());
    assert!(laid.row_handles.contains(&(
        Row::Top,
        Rect::from_min_size(Pos2::ZERO, vec2(1600.0, HANDLE))
    )));
    // Sliding out (Tab) moves the bar away with the rest.
    let laid = dock.layout(body(), &all, 1.0);
    assert!(
        laid.row_handles
            .iter()
            .all(|(_, rect)| rect.bottom() <= 0.0 || rect.top() >= 900.0)
    );
    // The states are kept, and older readers skip their lines.
    dock.row_hidden[Row::Bottom.index()] = true;
    let lines = dock.to_lines();
    for line in ["fold top", "hide top", "fold bottom", "hide bottom"] {
        assert!(lines.contains(&line.to_owned()), "{line}");
    }
    let back = DockLayout::<Pane>::from_lines(&lines).unwrap();
    assert_eq!(back, dock);
}
