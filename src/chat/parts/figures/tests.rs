use super::*;
use crate::chat::parts::{Category, Item, Kind};

/// A category of `tokens`, counted by the agent's own estimate.
fn category(id: &str, name: &str, tokens: Option<u64>) -> Category {
    Category { id: id.to_string(), name: name.to_string(), tokens, measure: Measure::Estimated, items: Vec::new() }
}

/// The eight categories of the owner's study, in thousands: 2.0, 7.2, 5.7, 5.9, 6.5, 2.0, 11.6 and 212.3.
fn study() -> Snapshot {
    let rows = [
        (Known::SYSTEM_PROMPT, "System prompt", 2_000),
        (Known::TOOLS, "Tool definitions", 7_200),
        (Known::RULES, "Rules", 5_700),
        (Known::SKILLS, "Skills", 5_900),
        (Known::MCP, "MCP & dynamic tools", 6_500),
        (Known::SUBAGENTS, "Subagent definitions", 2_000),
        (Known::SUMMARIZED, "Summarized conversation", 11_600),
        (Known::CONVERSATION, "Conversation", 212_300),
    ];
    Snapshot {
        window: Some(300_000),
        total: Some(253_200),
        categories: rows.iter().map(|(id, name, tokens)| category(id, name, Some(*tokens))).collect(),
        ..Snapshot::default()
    }
}

#[test]
fn the_eight_categories_of_the_study_come_to_the_total_the_window_and_the_room_that_it_says() {
    let shape = Shape::of(&study(), None);
    assert_eq!((shape.total, shape.window), (253_200, Some(300_000)));
    assert_eq!(shape.tenths(), Some(844), "84.4% of the window");
    assert_eq!(shape.percent(), Some(84), "and 84% when it is written whole and cut down");
    assert_eq!(shape.free, Some(46_800));
    assert_eq!(shape.slices.len(), 8, "nothing is made up beside what was said: {:?}", shape.slices);
    assert!(shape.slices.iter().all(|slice| !slice.residual), "the categories cover the total");
    assert!(!shape.conflict && !shape.over);
    assert!(shape.estimated, "the agent said estimates");
    let ids: Vec<&str> = shape.slices.iter().map(|slice| slice.id.as_str()).collect();
    assert_eq!(ids, Known::ORDER[..8], "in the order of a legend");
}

#[test]
fn a_category_that_was_named_with_no_count_is_unknown_and_one_that_was_nothing_has_no_width() {
    let mut snapshot = study();
    snapshot.categories.push(category("x-memory", "Memory", None));
    snapshot.categories.push(category("x-plugins", "Plugins", Some(0)));
    let shape = Shape::of(&snapshot, None);
    assert_eq!(shape.unnamed, ["x-memory"], "named and not counted is not zero");
    assert!(shape.slices.iter().all(|slice| slice.id != "x-memory" && slice.id != "x-plugins"), "neither is drawn");
    assert_eq!(shape.total, 253_200, "and neither adds to the total");
}

#[test]
fn the_total_is_the_greater_of_what_was_said_and_what_the_categories_add_up_to() {
    let mut snapshot = study();
    snapshot.total = Some(300_000);
    let shape = Shape::of(&snapshot, None);
    assert_eq!(shape.total, 300_000);
    let other = shape.slices.last().expect("a slice");
    assert_eq!((other.id.as_str(), other.tokens, other.residual), ("other", 46_800, true), "what no category covers is Other, and is marked as made here");
    assert_eq!(shape.slices.len(), 9);

    // Categories that add up to more than the total: the greater is drawn. A little more is rounding; much more is two counts that disagree.
    snapshot.total = Some(253_000);
    let rounding = Shape::of(&snapshot, None);
    assert_eq!((rounding.total, rounding.conflict), (253_200, false), "two hundred tokens over is the rounding of eight figures");
    snapshot.total = Some(200_000);
    let conflicting = Shape::of(&snapshot, None);
    assert_eq!((conflicting.total, conflicting.conflict), (253_200, true), "fifty thousand over is a conflict, and it is said");
}

#[test]
fn a_part_that_the_source_calls_other_takes_the_residual_in_and_stays_the_sources() {
    let mut snapshot = study();
    snapshot.categories.push(category(Known::OTHER, "Other", Some(1_000)));
    snapshot.total = Some(260_000);
    let shape = Shape::of(&snapshot, None);
    let other = shape.slices.last().expect("a slice");
    assert_eq!((other.tokens, other.residual), (1_000 + 5_800, false), "the source's own Other and what is left, in one slice");
}

#[test]
fn a_window_that_the_snapshot_does_not_say_is_the_rings_and_where_neither_does_there_is_no_share_and_no_room() {
    let mut snapshot = study();
    snapshot.window = None;
    let with_ring = Shape::of(&snapshot, Some(300_000));
    assert_eq!((with_ring.window, with_ring.tenths()), (Some(300_000), Some(844)));
    let alone = Shape::of(&snapshot, None);
    assert_eq!((alone.window, alone.tenths(), alone.percent(), alone.free), (None, None, None, None), "no size is no share and no free room");
    assert_eq!(alone.denominator(), 253_200, "the bar is of the total");
    assert_eq!(alone.share_tenths(212_300), 838, "and a share is of the total, the denominator that the report names");
    assert_eq!(Shape::of(&snapshot, Some(0)).window, None, "a window of nothing is no window");
}

#[test]
fn a_small_total_in_a_big_window_is_a_speck_that_still_has_a_width() {
    let snapshot = Snapshot { window: Some(1_000_000), total: Some(7_500), categories: vec![category("x-messages", "Messages", Some(7_500))], ..Snapshot::default() };
    let shape = Shape::of(&snapshot, None);
    assert_eq!((shape.tenths(), shape.percent(), shape.free), (Some(7), Some(0), Some(992_500)), "0.7% of a million");
    let spans = shape.spans(276.0, 3.0, 1.5);
    assert_eq!(spans.len(), 1);
    assert!(spans[0].w >= 2.0, "a slice is always something to see: {spans:?}");
    assert!(spans[0].x + spans[0].w <= 276.0 * 0.02, "and stays at the left, where the room that is left is the track");
}

#[test]
fn a_window_that_is_passed_is_over_with_no_room_and_a_bar_that_stays_in_its_track() {
    let mut snapshot = study();
    snapshot.window = Some(200_000);
    let shape = Shape::of(&snapshot, None);
    assert!(shape.over);
    assert_eq!(shape.free, Some(0));
    assert_eq!(shape.percent(), Some(126));
    let spans = shape.spans(300.0, 3.0, 1.5);
    let end = spans.last().map(|span| span.x + span.w).unwrap_or(0.0);
    assert!(end <= 300.0 + 0.01, "nothing is drawn past the track: {end}");
    assert_eq!(shape.share_tenths(shape.total), 1000, "and a share is never more than the whole");
}

#[test]
fn counts_that_are_wrong_by_the_size_of_a_word_of_memory_do_not_overflow_or_break_the_bar() {
    let snapshot = Snapshot {
        window: Some(200_000),
        total: Some(u64::MAX),
        categories: vec![category("x-a", "A", Some(u64::MAX)), category("x-b", "B", Some(u64::MAX)), category("x-c", "C", Some(10))],
        ..Snapshot::default()
    };
    let shape = Shape::of(&snapshot, None);
    assert_eq!(shape.total, u64::MAX);
    assert!(shape.over);
    assert!(shape.tenths().is_some());
    for span in shape.spans(280.0, 3.0, 1.5) {
        assert!(span.x.is_finite() && span.w.is_finite() && span.x >= 0.0 && span.w >= 0.0 && span.x + span.w <= 280.01, "{span:?}");
    }
}

#[test]
fn the_slices_begin_at_the_left_in_order_with_the_gap_between_and_the_rest_of_the_track_is_the_free_room() {
    let shape = Shape::of(&study(), None);
    let spans = shape.spans(276.0, 3.0, 1.5);
    assert_eq!(spans.len(), 8);
    assert_eq!(spans[0].x, 0.0);
    for pair in spans.windows(2) {
        assert!(pair[1].x >= pair[0].x + pair[0].w, "in order and not over each other: {pair:?}");
        assert!((pair[1].x - (pair[0].x + pair[0].w) - 1.5).abs() < 0.01, "a gap of one and a half points: {pair:?}");
    }
    let end = spans.last().map(|span| span.x + span.w).expect("a span");
    assert!((end - 276.0 * 0.844).abs() < 0.5, "the used part is 84.4% of the track: {end}");
    assert!(spans.iter().all(|span| span.w >= 3.0 - 0.01), "no slice is narrower than the least: {spans:?}");
    let conversation = spans.last().expect("a span");
    assert!(conversation.w > 276.0 / 2.0, "and the one that is most of it is most of the bar: {conversation:?}");
}

#[test]
fn a_bar_with_no_width_or_nothing_in_it_has_no_slice() {
    assert!(Shape::of(&Snapshot::default(), None).spans(280.0, 3.0, 1.5).is_empty());
    assert!(Shape::of(&study(), None).spans(0.0, 3.0, 1.5).is_empty());
    assert!(Shape::of(&study(), None).spans(f32::NAN, 3.0, 1.5).is_empty());
}

#[test]
fn the_largest_slice_is_one_that_the_source_counted() {
    let mut snapshot = study();
    snapshot.total = Some(600_000);
    let shape = Shape::of(&snapshot, None);
    assert_eq!(shape.slices.last().map(|slice| slice.tokens), Some(346_800), "the part nobody counted is the biggest");
    assert_eq!(shape.largest().map(|slice| slice.id.as_str()), Some(Known::CONVERSATION), "and it is never said to be what the context is mostly made of");
}

#[test]
fn what_the_source_says_of_the_room_is_held_against_the_window() {
    let mut snapshot = study();
    snapshot.free = Some(46_800);
    assert!(!Shape::of(&snapshot, None).conflict, "used and free make the window");
    snapshot.free = Some(10_000);
    assert!(Shape::of(&snapshot, None).conflict, "a free room that leaves part of the window unaccounted for says two counts");
    snapshot.free = Some(16_800);
    snapshot.buffer = Some(30_000);
    assert!(!Shape::of(&snapshot, None).conflict, "with the reserve that the source keeps for its compaction in it they make the window again");
}

#[test]
fn the_free_room_beside_the_reserve_does_not_hold_the_reserve_so_that_used_free_and_reserve_make_the_window_once() {
    let mut snapshot = study();
    let plain = Shape::of(&snapshot, None);
    assert_eq!((plain.free, plain.free_apart()), (Some(46_800), Some(46_800)), "where no reserve is kept all that is left is free");
    snapshot.free = Some(16_800);
    snapshot.buffer = Some(30_000);
    let kept = Shape::of(&snapshot, None);
    assert_eq!((kept.free, kept.buffer), (Some(46_800), Some(30_000)), "what is left of the window still holds the reserve");
    assert_eq!(kept.free_apart(), Some(16_800), "and the free room beside it is what the source calls its free space");
    assert_eq!(kept.total + kept.free_apart().unwrap_or(0) + kept.buffer.unwrap_or(0), 300_000, "what is used, what is free and the reserve are the window, each counted once");
    // A reserve that is more than the room left (the window passed, or a count that moved after the table was made) leaves no free room, and never a count under nothing.
    snapshot.total = Some(290_000);
    let tight = Shape::of(&snapshot, None);
    assert_eq!((tight.free, tight.free_apart()), (Some(10_000), Some(0)));
    snapshot.window = None;
    assert_eq!(Shape::of(&snapshot, None).free_apart(), None, "a window that is not known has no room to say");
}

#[test]
fn a_category_listed_twice_is_one_slice_and_the_weaker_measure_stands() {
    let mut snapshot = study();
    let mut again = category(Known::TOOLS, "System tools", Some(800));
    again.measure = Measure::Reported;
    again.items = vec![Item { id: "tools/1".into(), name: "Read".into(), kind: Kind::Tool, tokens: Some(10), measure: Measure::Reported, detail: None, turn: None }];
    snapshot.categories.push(again);
    snapshot.total = Some(254_000);
    let shape = Shape::of(&snapshot, None);
    let tools = shape.slices.iter().find(|slice| slice.id == Known::TOOLS).expect("tools");
    assert_eq!((tools.tokens, tools.items, tools.measure), (8_000, 1, Measure::Estimated));
}
