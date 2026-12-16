use super::*;
use crate::chat::parts::{Category, Known, Measure, Snapshot};

fn study() -> Shape {
    let rows = [
        (Known::SYSTEM_PROMPT, 2_000),
        (Known::TOOLS, 7_200),
        (Known::RULES, 5_700),
        (Known::SKILLS, 5_900),
        (Known::MCP, 6_500),
        (Known::SUBAGENTS, 2_000),
        (Known::SUMMARIZED, 11_600),
        (Known::CONVERSATION, 212_300),
    ];
    let categories = rows.iter().map(|(id, tokens)| Category { id: id.to_string(), name: id.to_string(), tokens: Some(*tokens), measure: Measure::Estimated, items: Vec::new() }).collect();
    Shape::of(&Snapshot { window: Some(300_000), total: Some(253_200), categories, ..Snapshot::default() }, None)
}

/// The point on a ring at `turn` (from twelve o'clock, clockwise) at `radius` about `centre`.
fn on_ring(centre: (f32, f32), radius: f32, turn: f32) -> (f32, f32) {
    let angle = -FRAC_PI_2 + TAU * turn;
    (centre.0 + radius * angle.cos(), centre.1 + radius * angle.sin())
}

#[test]
fn the_pieces_of_the_study_fill_the_ring_as_far_as_the_window_is_used_and_the_rest_is_free() {
    let shape = study();
    let (spans, rest) = pieces_of(&shape);
    assert_eq!(spans.len(), 8);
    let last = spans.last().expect("a piece");
    // 84.4% of the window is used: the last piece ends there, give or take the gaps and the specks that are held at the width of a finger.
    assert!((last.x + last.w - 0.844).abs() < 0.03, "{last:?}");
    assert!(rest.reserve.is_none(), "no reserve was said");
    assert!((rest.free.0 + rest.free.1 - 1.0).abs() < 1e-4, "the free room goes to the end of the ring: {rest:?}");
    assert!(rest.free.0 > last.x + last.w, "and begins after the last piece, with a gap");
    assert!(spans.windows(2).all(|pair| pair[0].x + pair[0].w <= pair[1].x + 1e-4), "no piece overlaps the next");
    assert!(spans.iter().all(|span| span.w >= MIN_TURN - 1e-4), "no piece is narrower than a person can aim at: {spans:?}");
}

#[test]
fn the_reserve_of_the_agent_is_the_end_of_the_window_and_the_free_room_stops_before_it() {
    let mut snapshot = Snapshot { window: Some(300_000), total: Some(100_000), buffer: Some(30_000), ..Snapshot::default() };
    snapshot.categories.push(Category { id: Known::CONVERSATION.to_string(), name: "Messages".into(), tokens: Some(100_000), measure: Measure::Estimated, items: Vec::new() });
    let (spans, rest) = pieces_of(&Shape::of(&snapshot, None));
    let (from, length) = rest.reserve.expect("a reserve");
    assert!((length - 0.1).abs() < 1e-4 && (from + length - 1.0).abs() < 1e-4, "a tenth of the window at its end: {rest:?}");
    assert!(rest.free.0 + rest.free.1 < from, "the free room ends before the reserve, with a gap: {rest:?}");
    assert_eq!(spans.len(), 1);
}

#[test]
fn a_window_that_is_full_or_passed_has_a_whole_ring_and_no_free_room_and_nothing_leaves_the_ring() {
    let mut snapshot = Snapshot { window: Some(100_000), total: Some(100_000), buffer: Some(30_000), ..Snapshot::default() };
    snapshot.categories.push(Category { id: Known::CONVERSATION.to_string(), name: "Messages".into(), tokens: Some(100_000), measure: Measure::Estimated, items: Vec::new() });
    let (spans, rest) = pieces_of(&Shape::of(&snapshot, None));
    assert_eq!(rest.free.1, 0.0);
    assert_eq!(rest.reserve, None, "no room is left for a reserve");
    assert!(spans.iter().all(|span| span.x >= 0.0 && span.x + span.w <= 1.0 + 1e-4));
    snapshot.total = Some(u64::MAX);
    let (spans, rest) = pieces_of(&Shape::of(&snapshot, None));
    assert!(spans.iter().all(|span| span.x.is_finite() && span.w.is_finite() && span.x + span.w <= 1.0 + 1e-4), "{spans:?}");
    assert!(rest.free.0.is_finite() && rest.free.1 >= 0.0);
}

#[test]
fn the_pointer_finds_the_piece_it_is_on_and_none_in_the_hole_outside_or_in_the_free_room() {
    let shape = study();
    let (spans, rest) = pieces_of(&shape);
    let (centre, inner, outer) = ((100.0, 100.0), 50.0, 80.0);
    for span in &spans {
        let middle = on_ring(centre, 65.0, span.x + span.w / 2.0);
        assert_eq!(part_at(middle, centre, inner, outer, &spans).as_deref(), Some(span.id.as_str()), "{span:?}");
    }
    let free = on_ring(centre, 65.0, rest.free.0 + rest.free.1 / 2.0);
    assert_eq!(part_at(free, centre, inner, outer, &spans), None, "the free room is no piece");
    assert_eq!(part_at(centre, centre, inner, outer, &spans), None, "the hole");
    assert_eq!(part_at(on_ring(centre, 95.0, 0.5), centre, inner, outer, &spans), None, "outside");
    assert_eq!(part_at((f32::NAN, 1.0), centre, inner, outer, &spans), None, "a point that is no point");
    assert_eq!(part_at(on_ring(centre, 65.0, 0.1), centre, inner, outer, &[]), None);
    // Twelve o'clock is where the first begins, three o'clock is a quarter turn on.
    assert_eq!(part_at(on_ring(centre, 65.0, 0.002), centre, inner, outer, &spans).as_deref(), Some("system_prompt"));
    let quarter = on_ring(centre, 65.0, 0.25);
    assert_eq!(part_at(quarter, centre, inner, outer, &spans).as_deref(), Some("conversation"), "the conversation is the most of the ring");
}

#[test]
fn an_arc_begins_at_the_top_and_goes_clockwise_and_has_no_points_when_it_has_no_length() {
    let (centre, radius) = ((20.0, 30.0), 5.0);
    let quarter = arc_between(centre, radius, 0.0, 0.25);
    assert!((quarter[0].0 - 20.0).abs() < 1e-4 && (quarter[0].1 - 25.0).abs() < 1e-4, "twelve o'clock: {:?}", quarter[0]);
    let end = quarter.last().expect("a point");
    assert!((end.0 - 25.0).abs() < 1e-4 && (end.1 - 30.0).abs() < 1e-4, "three o'clock: {end:?}");
    for (from, to) in [(0.5, 0.5), (0.6, 0.4), (f32::NAN, 0.3)] {
        assert!(arc_between(centre, radius, from, to).is_empty(), "{from} to {to}");
    }
    assert!(arc_between(centre, 0.0, 0.0, 1.0).is_empty(), "no radius, no line");
}
