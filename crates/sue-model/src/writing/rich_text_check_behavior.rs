use super::*;

#[test]
fn marks_follow_insertions_and_deletions() {
    // "Hello brave world": "brave" is bold, "world" is a link.
    let mut marks = TextMarks::new();
    marks.add(Mark::new(6..11, kind::BOLD, true));
    marks.add(Mark::new(12..17, kind::LINK, "https://example.com"));
    // Typing at the end of the bold word extends it; at a link's end it does not.
    marks.on_insert(11, 3);
    marks.on_insert(20, 1);
    assert_eq!(marks.marks()[0].range, 6..14);
    assert_eq!(marks.marks()[1].range, 15..20);
    // Typing before a mark shifts it.
    marks.on_insert(0, 2);
    assert_eq!(marks.marks()[0].range, 8..16);
    // Deleting across a mark's start trims it; deleting all of it drops it.
    marks.on_delete(5..10);
    assert_eq!(marks.marks()[0].range, 5..11);
    marks.on_delete(4..12);
    assert_eq!(marks.marks().len(), 1);
    assert_eq!(
        marks.value_at(5, kind::LINK).and_then(Value::as_str),
        Some("https://example.com")
    );
}

fn styles(text: &str, marks: &TextMarks) -> Vec<Option<String>> {
    (0..paragraphs(text).len())
        .map(|index| {
            marks
                .paragraph_value(text, index, kind::STYLE)
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect()
}

#[test]
fn paragraphs_keep_their_marks_through_edits() {
    let mut text = String::from("Title\nBody text\n");
    let mut marks = TextMarks::new();
    marks.set_paragraphs(&text, 0..1, kind::STYLE, Some("heading1".into()));
    assert_eq!(marks.marks()[0].range, 0..6, "the newline carries it");
    assert_eq!(styles(&text, &marks), [Some("heading1".to_owned()), None]);

    // Enter at the end of the heading: both halves are headings (the
    // editor picks the next style itself), and the body stays as it was.
    let before = text.clone();
    text.insert(5, '\n');
    marks.insert_text(&before, 5, "\n", None);
    assert_eq!(text, "Title\n\nBody text\n");
    assert_eq!(
        styles(&text, &marks),
        [
            Some("heading1".to_owned()),
            Some("heading1".to_owned()),
            None
        ]
    );
    // An empty paragraph keeps its own style.
    marks.set_paragraphs(&text, 6..6, kind::STYLE, Some("quote".into()));
    assert_eq!(styles(&text, &marks)[1].as_deref(), Some("quote"));

    // Typing at the start of a paragraph stays in that paragraph.
    let before = text.clone();
    text.insert_str(6, "Hi");
    marks.insert_text(&before, 6, "Hi", None);
    assert_eq!(styles(&text, &marks)[1].as_deref(), Some("quote"));
    assert_eq!(styles(&text, &marks)[0].as_deref(), Some("heading1"));

    // Backspace at the start of a paragraph joins it to the one above,
    // which keeps its marks.
    let before = text.clone();
    text.replace_range(5..6, "");
    marks.delete_text(&before, 5..6);
    assert_eq!(text, "TitleHi\nBody text\n");
    assert_eq!(styles(&text, &marks), [Some("heading1".to_owned()), None]);

    // Deleting a whole paragraph leaves the next one as it was.
    let mut text = String::from("A\nB\nC\n");
    let mut marks = TextMarks::new();
    marks.set_paragraphs(&text, 2..2, kind::STYLE, Some("b".into()));
    marks.set_paragraphs(&text, 4..4, kind::STYLE, Some("c".into()));
    let before = text.clone();
    text.replace_range(2..4, "");
    marks.delete_text(&before, 2..4);
    assert_eq!(text, "A\nC\n");
    assert_eq!(styles(&text, &marks), [None, Some("c".to_owned())]);
}

#[test]
fn pasting_brings_its_own_formatting() {
    let source_text = "Big\nsmall";
    let mut source = TextMarks::new();
    source.add(Mark::new(0..3, kind::BOLD, true));
    source.set_paragraphs(source_text, 0..1, kind::HEADING, Some(1_i64.into()));
    let mut text = String::from("ab\n");
    let mut marks = TextMarks::new();
    marks.add(Mark::new(0..2, kind::ITALIC, true));
    let before = text.clone();
    text.insert_str(1, source_text);
    marks.insert_text(&before, 1, source_text, Some(&source));
    assert_eq!(text, "aBig\nsmallb\n");
    assert!(marks.covers(1..4, kind::BOLD));
    assert!(
        !marks.covers(1..4, kind::ITALIC),
        "pasted text keeps its own look"
    );
    assert!(marks.covers(0..1, kind::ITALIC) && marks.covers(10..11, kind::ITALIC));
    assert_eq!(
        marks.paragraph_value(&text, 0, kind::HEADING),
        Some(&Value::Int(1))
    );
    assert_eq!(marks.paragraph_value(&text, 1, kind::HEADING), None);
    let copied = marks.slice(1..4);
    assert!(copied.covers(0..3, kind::BOLD));
}

#[test]
fn toggling_joins_marks_and_words_count() {
    let mut marks = TextMarks::new();
    marks.set(0..3, kind::BOLD, Some(true.into()));
    marks.set(3..6, kind::BOLD, Some(true.into()));
    assert_eq!(marks.marks().len(), 1);
    assert!(marks.covers(0..6, kind::BOLD));
    marks.set(2..4, kind::BOLD, None);
    assert!(!marks.covers(0..6, kind::BOLD));
    assert_eq!(marks.marks().len(), 2);
    assert_eq!(word_count("It's a well-known fact - 42 times."), 6);
    assert_eq!(word_count(""), 0);
    let mut text = String::from("x");
    assert!(ensure_final_newline(&mut text));
    assert!(!ensure_final_newline(&mut text));
    assert_eq!(paragraphs("a\n\nb"), vec![0..2, 2..3, 3..4]);
    assert_eq!(paragraph_at("a\n\nb", 4), 2);
    let mut stray = TextMarks::new();
    stray.add(Mark::new(0..1, kind::HEADING, 2_i64));
    stray.add(Mark::new(3..40, kind::BOLD, true));
    stray.fit("ab\ncd\n");
    assert_eq!(stray.marks()[0].range, 0..3);
    assert_eq!(stray.marks()[1].range, 3..6);
}

#[test]
fn clearing_splits_and_round_trips() {
    let mut marks = TextMarks::new();
    marks.add(Mark::new(0..10, kind::ITALIC, true));
    marks.add(Mark::new(2..4, kind::BOLD, true));
    let before = marks.clear(3..6, kind::ITALIC);
    let ranges: Vec<_> = marks
        .marks()
        .iter()
        .map(|mark| (mark.kind.as_str(), mark.range.clone()))
        .collect();
    assert_eq!(
        ranges,
        vec![("italic", 0..3), ("bold", 2..4), ("italic", 6..10)]
    );
    let mut out = Writer::new();
    ComponentType::encode(&marks, &mut out);
    let bytes = out.into_bytes();
    let back = TextMarks::decode(1, &mut Reader::new(&bytes)).unwrap();
    assert_eq!(back, marks);
    marks.restore(before);
    assert_eq!(marks.marks().len(), 2);
}
