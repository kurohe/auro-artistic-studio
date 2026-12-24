use super::super::{MIX_RATE, assign, cel_at, with_folder};
use super::*;

/// A timeline of `length` frames with one folder showing `keys`.
fn timeline_of(keys: &[(u32, Option<EntityId>)], length: u32) -> Sequence {
    let mut sequence = with_folder(&Sequence::new(Rate::new(12, 1), MIX_RATE), "A");
    for (frame, cel) in keys {
        sequence = assign(&sequence, 0, *frame, *cel, EntityId::NIL, length);
    }
    sequence
}

fn shown(sequence: &Sequence, track: usize, length: u32) -> Vec<Option<EntityId>> {
    (0..length)
        .map(|frame| cel_at(&sequence.tracks[track], sequence.rate, frame))
        .collect()
}

#[test]
fn copy_and_paste_show_the_same_cels_again_and_keep_what_follows() {
    let (a, b, c) = (EntityId::new(), EntityId::new(), EntityId::new());
    let sequence = timeline_of(&[(0, Some(a)), (2, Some(b)), (5, Some(c))], 8);
    // Frames 1 to 3: a held, then b.
    let picked = Selection::dragged(vec![0], 3, 1);
    assert_eq!((picked.start, picked.end, picked.span()), (1, 4, 3));
    let clipboard = copy(&sequence, &picked);
    assert_eq!(clipboard.rows, vec![vec![(0, Some(a)), (1, Some(b))]]);
    // Pasted at 5: a b b, then c comes back at 8 (the timeline grows).
    let (pasted, length) = paste(&sequence, &clipboard, &[0], 5, 8, EntityId::NIL, |_, _| {
        true
    });
    assert_eq!(length, 8);
    assert_eq!(
        shown(&pasted, 0, 8),
        vec![
            Some(a),
            Some(a),
            Some(b),
            Some(b),
            Some(b),
            Some(a),
            Some(b),
            Some(b)
        ]
    );
    // Pasted at 3: frames 3 to 5 change; c still starts at 6? No: c
    // started at 5, inside the paste, so what showed at 6 (c) stays.
    let (over, _) = paste(&sequence, &clipboard, &[0], 3, 8, EntityId::NIL, |_, _| {
        true
    });
    assert_eq!(
        shown(&over, 0, 8),
        vec![
            Some(a),
            Some(a),
            Some(b),
            Some(a),
            Some(b),
            Some(b),
            Some(c),
            Some(c)
        ]
    );
    // A track that may not show them pastes blanks.
    let (refused, _) = paste(&sequence, &clipboard, &[0], 5, 8, EntityId::NIL, |_, _| {
        false
    });
    assert_eq!(shown(&refused, 0, 8)[5..], [None, None, None]);
}

#[test]
fn cut_leaves_empty_frames_and_move_carries_cels() {
    let (a, b) = (EntityId::new(), EntityId::new());
    let sequence = timeline_of(&[(0, Some(a)), (4, Some(b))], 8);
    let picked = Selection::dragged(vec![0], 1, 2);
    let (cut_out, clipboard) = cut(&sequence, &picked, 8, EntityId::NIL);
    assert_eq!(clipboard.rows, vec![vec![(0, Some(a))]]);
    assert_eq!(
        shown(&cut_out, 0, 8),
        vec![
            Some(a),
            None,
            None,
            Some(a),
            Some(b),
            Some(b),
            Some(b),
            Some(b)
        ]
    );
    // b (frames 2 and 3) dragged on to frame 4, over c.
    let (a, b, c) = (EntityId::new(), EntityId::new(), EntityId::new());
    let sequence = timeline_of(&[(0, Some(a)), (2, Some(b)), (4, Some(c))], 6);
    let (moved, length) = move_range(
        &sequence,
        &Selection::dragged(vec![0], 2, 3),
        4,
        6,
        EntityId::NIL,
    );
    assert_eq!(length, 6);
    assert_eq!(
        shown(&moved, 0, 6),
        vec![Some(a), Some(a), None, None, Some(b), Some(b)]
    );
}

#[test]
fn a_dragged_key_changes_the_holds_and_stays_between_its_neighbours() {
    let (a, b, c) = (EntityId::new(), EntityId::new(), EntityId::new());
    let sequence = timeline_of(&[(0, Some(a)), (2, Some(b)), (5, Some(c))], 8);
    assert_eq!(key_moves(&sequence, 0, 2, 8), Some(1..=4));
    assert_eq!(key_moves(&sequence, 0, 5, 8), Some(3..=7));
    assert_eq!(key_moves(&sequence, 0, 3, 8), None, "no key starts there");
    // b's start dragged to 4: a holds two frames longer, b is shorter.
    let later = move_key(&sequence, 0, 2, 4, 8).unwrap();
    assert_eq!(
        shown(&later, 0, 8),
        vec![
            Some(a),
            Some(a),
            Some(a),
            Some(a),
            Some(b),
            Some(c),
            Some(c),
            Some(c)
        ]
    );
    // Dragged back to 1: a holds one frame only.
    let earlier = move_key(&later, 0, 4, 1, 8).unwrap();
    assert_eq!(
        shown(&earlier, 0, 8)[..5],
        [Some(a), Some(b), Some(b), Some(b), Some(b)]
    );
    // Dragged past c, it stops on the frame before c; onto itself it
    // does not move.
    let stopped = move_key(&sequence, 0, 2, 7, 8).unwrap();
    assert_eq!(shown(&stopped, 0, 8)[3..6], [Some(a), Some(b), Some(c)]);
    assert!(move_key(&sequence, 0, 2, 2, 8).is_none());
    // The first key dragged right leaves nothing shown before it.
    let first = move_key(&sequence, 0, 0, 1, 8).unwrap();
    assert_eq!(shown(&first, 0, 8)[..2], [None, Some(a)]);
}

#[test]
fn clips_split_merge_and_start_or_end_at_a_frame() {
    let (a, b) = (EntityId::new(), EntityId::new());
    let sequence = timeline_of(&[(0, Some(a)), (3, Some(b))], 8);
    let split = split_clip(&sequence, 0, 1, 8).unwrap();
    assert_eq!(keys(&split.tracks[0], split.rate).len(), 3);
    assert_eq!(
        shown(&split, 0, 8),
        shown(&sequence, 0, 8),
        "nothing shows differently"
    );
    assert!(split_clip(&split, 0, 1, 8).is_none(), "a clip starts there");
    let merged = merge_clips(&split, 0, 0, 3, 8, EntityId::NIL).unwrap();
    assert_eq!(
        keys(&merged.tracks[0], merged.rate),
        keys(&sequence.tracks[0], sequence.rate)
    );
    // a and b made one: a shows through, nothing after changes.
    let one = merge_clips(&sequence, 0, 0, 5, 8, EntityId::NIL).unwrap();
    assert_eq!(
        shown(&one, 0, 8),
        vec![
            Some(a),
            Some(a),
            Some(a),
            Some(a),
            Some(a),
            Some(b),
            Some(b),
            Some(b)
        ]
    );
    let late = set_first_displayed(&sequence, 0, 1, 8, EntityId::NIL).unwrap();
    assert_eq!(shown(&late, 0, 4), vec![None, Some(a), Some(a), Some(b)]);
    let early = set_last_displayed(&sequence, 0, 1, 8, EntityId::NIL).unwrap();
    assert_eq!(shown(&early, 0, 4), vec![Some(a), Some(a), None, Some(b)]);
    assert!(
        set_last_displayed(&sequence, 0, 2, 8, EntityId::NIL).is_none(),
        "it ends there"
    );
}

#[test]
fn insert_and_delete_frame_move_the_picked_tracks_only() {
    let (a, b, c, d) = (
        EntityId::new(),
        EntityId::new(),
        EntityId::new(),
        EntityId::new(),
    );
    let mut sequence = timeline_of(&[(0, Some(a)), (2, Some(b))], 6);
    sequence = with_folder(&sequence, "B");
    sequence = assign(&sequence, 1, 0, Some(c), EntityId::NIL, 6);
    sequence = assign(&sequence, 1, 2, Some(d), EntityId::NIL, 6);
    let only = shift_tracks(&sequence, 0, 2, 6, Some(&[1]));
    assert_eq!(
        keys(&only.tracks[0], only.rate),
        keys(&sequence.tracks[0], sequence.rate),
        "track A stays"
    );
    assert_eq!(
        keys(&only.tracks[1], only.rate),
        vec![(0, Some(c)), (4, Some(d))]
    );
    let every = shift_tracks(&sequence, 0, 2, 8, None);
    assert_eq!(
        keys(&every.tracks[0], every.rate),
        vec![(0, Some(a)), (4, Some(b))]
    );
    let back = shift_tracks(&every, 0, -2, 6, None);
    assert_eq!(
        keys(&back.tracks[0], back.rate),
        keys(&sequence.tracks[0], sequence.rate)
    );
}

#[test]
fn insert_and_delete_frame_cut_layer_clips_without_overlap() {
    use super::super::setup::{LAYER, layer_track};
    let rate = Rate::new(12, 1);
    let layer = EntityId::new();
    let mut track = Track::new("Layer", LAYER);
    for (start, frames) in [(0, 5), (6, 4)] {
        track.insert(Clip::new(
            layer,
            Time::from_frames(start, rate),
            Time::from_frames(frames, rate),
        ));
    }
    let mut sequence = Sequence::new(rate, super::super::MIX_RATE);
    sequence.tracks.push(track);
    sequence.tracks.push(layer_track("Whole", layer, rate, 10));
    let spans = |sequence: &Sequence, index: usize| {
        sequence.tracks[index]
            .clips()
            .iter()
            .map(|clip| (clip.start.frame(rate), clip.end().frame(rate)))
            .collect::<Vec<_>>()
    };
    // Frames 5 to 7 deleted after frame 4: the first clip (0 to 4)
    // keeps its frames, the second loses 6 and 7 and follows on.
    let deleted = shift_tracks(&sequence, 4, -3, 7, None);
    assert_eq!(spans(&deleted, 0), vec![(0, 5), (5, 7)]);
    assert_eq!(spans(&deleted, 1), vec![(0, 7)], "the timeline's length");
    // A clip wholly inside the deleted frames goes.
    let gone = shift_tracks(&sequence, 5, -4, 6, None);
    assert_eq!(spans(&gone, 0), vec![(0, 5)]);
    // Inserting lengthens the clip showing at the frame and pushes
    // the next one on.
    let inserted = shift_tracks(&sequence, 2, 2, 12, None);
    assert_eq!(spans(&inserted, 0), vec![(0, 7), (8, 12)]);
    assert_eq!(spans(&inserted, 1), vec![(0, 12)]);
    let back = shift_tracks(&inserted, 2, -2, 10, None);
    assert_eq!(back, sequence, "deleting what was inserted restores it");
}

#[test]
fn track_labels_set_read_and_go() {
    let sequence = timeline_of(&[], 8);
    let labelled = with_track_label(&sequence, 0, 7, Some(TrackLabel::InBetween));
    let labelled = with_track_label(&labelled, 0, 3, Some(TrackLabel::InBetweenDone));
    assert_eq!(
        track_labels(&labelled.tracks[0]),
        vec![(3, TrackLabel::InBetweenDone), (7, TrackLabel::InBetween)]
    );
    let gone = with_track_label(&labelled, 0, 3, None);
    let gone = with_track_label(&gone, 0, 7, None);
    assert_eq!(gone, sequence, "no labels leaves no property");
    for kind in TrackLabel::ALL {
        assert_eq!(TrackLabel::from_name(kind.name()), Some(kind));
    }
}

#[test]
fn named_track_labels_keep_their_range_and_go_with_an_empty_name() {
    let sequence = timeline_of(&[(0, None)], 24);
    let one = with_track_note(&sequence, 0, 9, Some(("start\tmoving", 3)));
    let two = with_track_note(&one, 0, 2, Some(("hold", 0)));
    assert_eq!(
        track_notes(&two.tracks[0]),
        vec![
            TrackNote {
                frame: 2,
                range: 1,
                name: "hold".to_owned()
            },
            TrackNote {
                frame: 9,
                range: 3,
                name: "start moving".to_owned()
            },
        ]
    );
    // The in-between marks are kept apart and stay.
    let marked = with_track_label(&two, 0, 4, Some(TrackLabel::InBetween));
    assert_eq!(track_notes(&marked.tracks[0]).len(), 2);
    let gone = with_track_note(&marked, 0, 9, Some(("  ", 1)));
    let gone = with_track_note(&gone, 0, 2, None);
    assert!(track_notes(&gone.tracks[0]).is_empty());
    assert!(gone.tracks[0].properties.get(TRACK_NOTES).is_none());
    assert_eq!(track_labels(&gone.tracks[0]).len(), 1);
}
