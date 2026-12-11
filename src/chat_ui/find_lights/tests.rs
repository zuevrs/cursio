//! How the places that the find lights are shared out among the views of an answer, and how they are laid over the runs of a line of code (`merge_runs`, `lit_lines`): the logic that no frame shows.
use super::*;
use crate::theme::Appearance;

fn red() -> HighlightStyle {
    HighlightStyle { color: Some(Hsla { h: 0.0, s: 1.0, l: 0.5, a: 1.0 }), ..Default::default() }
}

fn blue() -> HighlightStyle {
    HighlightStyle { color: Some(Hsla { h: 0.6, s: 1.0, l: 0.5, a: 1.0 }), ..Default::default() }
}

fn ground(h: f32) -> Hsla {
    Hsla { h, s: 0.5, l: 0.5, a: 0.5 }
}

fn lit(style: HighlightStyle, ground: Hsla) -> HighlightStyle {
    HighlightStyle { background_color: Some(ground), ..style }
}

/// The lights of a find that is open over one row and asks for `words`, with the place `strong` looked at.
fn lights(words: &str, strong: Option<usize>) -> Lights {
    let items = vec![Item::Said("needle".into())];
    let mut find = Find::default();
    find.open(&items);
    find.ask(&items, words);
    Lights::new(&find, Theme::new(Appearance::Dark), strong)
}

fn line(text: &str, runs: Vec<(Range<usize>, HighlightStyle)>) -> CodeLine {
    CodeLine { text: text.to_string().into(), runs: runs.into(), tint: None }
}

#[test]
fn a_mark_inside_a_run_cuts_it_in_three_and_the_pieces_keep_its_colour() {
    let (g, runs) = (ground(0.3), [(0..10, red())]);
    assert_eq!(merge_runs(&runs, &[(3..6, g)]), vec![(0..3, red()), (3..6, lit(red(), g)), (6..10, red())]);
}

#[test]
fn a_mark_over_text_that_has_no_run_is_lit_alone_and_a_run_with_no_mark_is_left_as_it_is() {
    let g = ground(0.3);
    let alone = HighlightStyle { background_color: Some(g), ..Default::default() };
    assert_eq!(merge_runs(&[(0..2, red())], &[(4..7, g)]), vec![(0..2, red()), (4..7, alone)]);
    assert_eq!(merge_runs(&[(0..2, red()), (5..8, blue())], &[]), vec![(0..2, red()), (5..8, blue())]);
    assert!(merge_runs(&[], &[]).is_empty());
}

#[test]
fn a_mark_across_two_runs_is_cut_at_the_edge_between_them() {
    let g = ground(0.3);
    assert_eq!(
        merge_runs(&[(0..4, red()), (4..8, blue())], &[(2..6, g)]),
        vec![(0..2, red()), (2..4, lit(red(), g)), (4..6, lit(blue(), g)), (6..8, blue())]
    );
}

#[test]
fn two_marks_in_one_run_leave_the_text_between_them_as_the_run_has_it() {
    let (a, b) = (ground(0.3), ground(0.8));
    assert_eq!(
        merge_runs(&[(0..10, red())], &[(1..2, a), (4..5, b)]),
        vec![(0..1, red()), (1..2, lit(red(), a)), (2..4, red()), (4..5, lit(red(), b)), (5..10, red())]
    );
}

#[test]
fn what_comes_out_is_in_order_none_is_inside_another_and_every_byte_of_a_mark_is_lit() {
    let g = ground(0.3);
    let runs: Vec<(Range<usize>, HighlightStyle)> = (0..20).step_by(3).map(|at| (at..(at + 3).min(20), if at % 2 == 0 { red() } else { blue() })).collect();
    let marks = [(1..5, g), (7..8, g), (12..19, g)];
    let out = merge_runs(&runs, &marks);
    assert!(out.windows(2).all(|pair| pair[0].0.end <= pair[1].0.start), "in order and apart: {out:?}");
    for byte in 0..20 {
        let lit_here = out.iter().any(|(range, style)| range.contains(&byte) && style.background_color == Some(g));
        assert_eq!(lit_here, marks.iter().any(|(mark, _)| mark.contains(&byte)), "byte {byte}: {out:?}");
        let coloured = out.iter().any(|(range, style)| range.contains(&byte) && style.color.is_some());
        assert!(coloured, "the colour of the word stays under the light at byte {byte}: {out:?}");
    }
}

#[test]
fn the_place_that_is_looked_at_goes_to_the_view_that_has_it_and_the_others_are_left_with_none() {
    // The sixth place of an answer, with three places in the view that comes first.
    let (first, rest) = lights("needle", Some(5)).split(3);
    assert_eq!((first.strong, rest.strong), (None, Some(2)), "it is further on than the three places of the first view");
    let (second, rest) = rest.split(4);
    assert_eq!((second.strong, rest.strong), (Some(2), None), "and it is the third place of the second view");
    let (none, rest) = lights("needle", None).split(4);
    assert_eq!((none.strong, rest.strong), (None, None));
}

#[test]
fn views_in_one_answer_take_the_places_in_order_and_the_count_is_asked_only_where_it_decides() {
    let rest = RefCell::new(Some(lights("needle", Some(3))));
    assert_eq!(share(&rest, |_| 2).map(|mine| mine.strong), Some(None), "the first view has two places: the one looked at is not among them");
    assert_eq!(share(&rest, |_| 4).map(|mine| mine.strong), Some(Some(1)), "it is the second place of the second view");
    assert_eq!(share(&rest, |_| unreachable!("no place is left to look at")).map(|mine| mine.strong), Some(None));
    let nothing = RefCell::new(None);
    assert!(share(&nothing, |_| 1).is_none(), "an answer that is not lit has no lights to share");
}

#[test]
fn the_part_of_an_answer_that_has_a_place_is_found_by_counting_the_places_of_the_parts_before_it() {
    assert_eq!(part_of_place(&[2, 0, 3], 0), Some(0));
    assert_eq!(part_of_place(&[2, 0, 3], 1), Some(0));
    assert_eq!(part_of_place(&[2, 0, 3], 2), Some(2), "a part with no place is passed");
    assert_eq!(part_of_place(&[2, 0, 3], 4), Some(2));
    assert_eq!(part_of_place(&[2, 0, 3], 5), None, "there is no sixth place");
    assert_eq!(part_of_place(&[], 0), None);
}

#[test]
fn the_places_in_the_lines_of_a_block_of_code_are_lit_across_its_lines_and_the_one_looked_at_is_stronger() {
    let lights = lights("needle", Some(2));
    let mut lines = vec![line("a needle, a needle", vec![]), line("none here", vec![]), line("needle", vec![(0..6, red())])];
    lit_lines(&mut lines, &lights);
    let grounds = |at: usize| lines[at].runs.iter().map(|(range, style)| (range.clone(), style.background_color)).collect::<Vec<_>>();
    assert_eq!(grounds(0), vec![(2..8, Some(lights.faint)), (12..18, Some(lights.faint))], "two places in the first line, none the one looked at");
    assert!(lines[1].runs.is_empty(), "a line that does not say the words is left as it was");
    assert_eq!(grounds(2), vec![(0..6, Some(lights.bright))], "the third place of the block is the one looked at, and it keeps the colour of its word");
    assert_eq!(lines[2].runs[0].1.color, red().color);
}

#[test]
fn the_lines_that_are_counted_are_the_lines_that_are_shown_first_and_a_tab_is_four_spaces() {
    let matcher = lights("needle", None).matcher;
    assert_eq!(count_lines("a needle\n\tneedle needle\nnone", &matcher), 3);
    let long: String = (0..CODE_FIRST + 50).map(|_| "needle\n").collect();
    assert_eq!(count_lines(&long, &matcher), CODE_FIRST, "what is behind the way to more is not lit, so it is not counted");
}
