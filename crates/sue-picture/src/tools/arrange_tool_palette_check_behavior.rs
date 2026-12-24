use super::super::{SubTool, Toolbox};
use super::*;

#[test]
fn the_builtin_layout_reads_cleanly_and_places_every_sub_tool_once() {
    let (layout, problems) = ToolLayout::parse(BUILTIN);
    assert!(problems.is_empty(), "{problems:?}");
    let mut placed: Vec<(Tool, String)> = layout
        .tools
        .iter()
        .flat_map(|tool| tool.groups.iter())
        .flat_map(|group| group.subs.iter().cloned())
        .collect();
    let count = placed.len();
    placed.sort();
    placed.dedup();
    assert_eq!(placed.len(), count, "no sub tool is placed twice");
    let mut all: Vec<(Tool, String)> = Tool::ALL
        .iter()
        .filter(|tool| !tool.retired())
        .flat_map(|tool| tool.sub_tools())
        .map(|sub| (sub.tool, sub.name))
        .collect();
    all.sort();
    assert_eq!(placed, all, "every built-in sub tool has its place");
    let mut catalogue = Toolbox::catalogue();
    assert!(catalogue.arrange(&layout).is_empty());
    assert_eq!(catalogue, Toolbox::default());
}

#[test]
fn a_layout_round_trips_through_its_text() {
    let layout = Toolbox::default().layout();
    let text = layout.to_text();
    assert!(text.starts_with(HEADER));
    let (read, problems) = ToolLayout::parse(&text);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(read, layout);
    assert_eq!(read, ToolLayout::builtin());
    // Names keep what the format can hold.
    let mut odd = layout;
    odd.tools[0].name = "Mine\twith a tab".to_owned();
    let (read, _) = ToolLayout::parse(&odd.to_text());
    assert_eq!(read.tools[0].name, "Mine with a tab");
}

#[test]
fn a_hand_written_layout_is_followed_and_what_it_misses_is_kept() {
    let text = "# My layout\nsue-tool-layout 1\n\
            tool\tInk\tpen\tP\n\
            group\tFavourites\n\
            sub\tpen\tTurnip pen\n\
            sub\tbrush\tGouache\n\
            sub\tpen\tNo such pen\n\
            tool\tNothing here\tbrush\t-\n\
            sub\tbrush\tAlso missing\n\
            bogus line\n\
            tool\tX\tno_such_tool\t-\n";
    let (layout, problems) = ToolLayout::parse(text);
    assert_eq!(problems.len(), 2, "{problems:?}");
    let mut toolbox = Toolbox::default();
    let before: usize = toolbox.slots().iter().map(|slot| slot.subs().len()).sum();
    let problems = toolbox.arrange(&layout);
    assert_eq!(
        problems,
        vec![
            "pen: No such pen".to_owned(),
            "brush: Also missing".to_owned(),
            "brush: Nothing here".to_owned()
        ]
    );
    let first = &toolbox.slots()[0];
    assert_eq!(first.name, "Ink");
    assert_eq!(first.key, Some('P'));
    assert_eq!(first.groups()[0].name, "Favourites");
    assert_eq!(first.subs()[0].name, "Turnip pen");
    assert_eq!(first.subs()[1].name, "Gouache");
    // Every sub tool the layout leaves out is still there, at the end
    // of its own tool's entry.
    let after: usize = toolbox.slots().iter().map(|slot| slot.subs().len()).sum();
    assert_eq!(after, before);
    assert!(toolbox.slots().iter().any(|slot| slot.kind == Tool::Eraser));
}

#[test]
fn a_layout_finds_sub_tools_by_their_former_names() {
    let text = "sue-tool-layout 1\ntool\tPens\tpen\tP\nsub\tpen\tReal G-Pen\n";
    let (layout, problems) = ToolLayout::parse(text);
    assert!(problems.is_empty());
    let mut toolbox = Toolbox::default();
    assert!(toolbox.arrange(&layout).is_empty());
    assert_eq!(
        toolbox.slots()[0].subs()[0].name,
        SubTool::renamed("Real G-Pen")
    );
}

#[test]
fn a_newer_or_foreign_file_says_so() {
    let (_, problems) = ToolLayout::parse("sue-tool-layout 9\ntool\tA\tpen\tP\n");
    assert_eq!(problems.len(), 1);
    let (layout, problems) = ToolLayout::parse("hello\n");
    assert_eq!(problems.len(), 2);
    assert!(layout.tools.is_empty());
}
