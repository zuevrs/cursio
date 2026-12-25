//! The words of a draft read as what they say (`draft_styles`): which characters are not drawn, which offsets are one place of the screen, what a selection and the keys that take
//! letters away make of them, and that a text that is not drawn as it is written is read back from the same text again. The commands that write the marks are `prompt_marks_*`.

use crate::chat_ui::draft_styles::{Ink, Look, MOST, Shape, Styled};

fn styled(text: &str) -> Styled {
    Styled::of(text, Look::Formatted, &[])
}

/// The text with its hidden characters left out: what a person reads.
fn seen(text: &str) -> String {
    let drawn = styled(text);
    text.char_indices().filter(|(at, _)| !drawn.hidden.iter().any(|range| range.start <= *at && *at < range.end)).map(|(_, c)| c).collect()
}

/// What `cut` takes, written as the text with the cut taken out.
fn after_cut(text: &str, at: usize, back: bool) -> String {
    let range = styled(text).cut(text, at, back);
    format!("{}{}", &text[..range.start], &text[range.end..])
}

#[test]
fn a_mark_that_pairs_up_hides_its_characters_and_draws_its_words() {
    let text = "a **b** c";
    let drawn = styled(text);
    assert_eq!(drawn.hidden, vec![2..4, 5..7]);
    assert_eq!(drawn.runs.len(), 1);
    assert_eq!((drawn.runs[0].range.clone(), drawn.runs[0].ink), (4..5, Ink::BOLD));
    assert_eq!(seen(text), "a b c");
}

#[test]
fn a_mark_that_does_not_pair_up_is_the_characters_it_is() {
    for text in ["**bold", "bold**", "a * b * c", "`open", "~~x", "[label](", "[label] (x)", "<u>no end", "** **"] {
        let drawn = styled(text);
        assert!(drawn.hidden.is_empty(), "{text:?} hides {:?}", drawn.hidden);
        assert!(drawn.runs.is_empty(), "{text:?} draws {:?}", drawn.runs);
    }
}

#[test]
fn nothing_inside_a_fenced_block_is_a_mark() {
    let text = "```rust\nlet a = **b**;\n- not a list\n```\n**real**";
    let drawn = styled(text);
    let real = text.find("**real**").unwrap();
    // Paired fences are part of the selection. The language and the whole body stay editable.
    assert_eq!(drawn.hidden, vec![0..3, real - 4..real - 1, real..real + 2, real + 6..real + 8]);
    assert_eq!(seen(text), "rust\nlet a = **b**;\n- not a list\n\nreal");
    assert_eq!(drawn.bands.iter().map(|band| band.shape).collect::<Vec<_>>(), vec![Shape::Block]);
    let block = &drawn.bands[0].range;
    assert_eq!(&text[block.clone()], "```rust\nlet a = **b**;\n- not a list\n```");
    assert_eq!(drawn.settled(3..real - 4), *block);
    assert_eq!(&text[drawn.settled(8..21)], "let a = **b**");
}

#[test]
fn a_block_of_code_that_is_never_closed_runs_to_the_end_and_stays_literal() {
    let text = "```\nstill *writing*";
    let drawn = styled(text);
    assert!(drawn.hidden.is_empty());
    assert_eq!(drawn.bands.len(), 1);
    assert_eq!(drawn.bands[0].range, 0..text.len());
}

#[test]
fn a_quote_and_list_keep_their_source_cells_and_number_when_the_marker_is_replaced() {
    // The marker is now drawn by the field in its original cell. The source remains available to keyboard edits and Copy.
    let text = "> a **b**\n- item *i*\n12) one";
    let drawn = styled(text);
    let marks: Vec<&str> = drawn.runs.iter().filter(|run| run.ink.has(Ink::MARKER)).map(|run| &text[run.range.clone()]).collect();
    assert_eq!(marks, vec![">", "-", ")"]);
    assert_eq!(seen(text), "> a b\n- item i\n12) one");
    assert_eq!(drawn.bands.iter().map(|band| band.shape).collect::<Vec<_>>(), vec![Shape::Quote, Shape::Bullet, Shape::Stop]);
    assert_eq!(&text[drawn.bands[0].range.clone()], "> a **b**");
    for run in drawn.runs.iter().filter(|run| run.ink.has(Ink::MARKER)) {
        assert_eq!(drawn.cut(text, run.range.end, true), run.range);
        assert_eq!(drawn.cut(text, run.range.start, false), run.range);
    }
    assert_eq!(drawn.settled(0..text.len()), 0..text.len());
    assert_eq!(Styled::of(text, Look::Markdown, &[]), Styled::default());
}

#[test]
fn markers_in_a_chip_or_in_code_under_a_list_or_quote_are_left_alone() {
    for (s, content) in [("- a\n\n      - code", "- code"), ("> ```\n> >literal\n> ```", ">literal"), (">     > literal", "> literal")] {
        let literal = s.find(content).unwrap();
        assert!(!styled(s).runs.iter().any(|run| run.ink.has(Ink::MARKER) && run.range.contains(&literal)), "{s:?}");
    }
    for text in ["- item", "> quote", "1. item", "```\ncode\n```"] {
        let drawn = Styled::of(text, Look::Formatted, &[0..1]);
        assert!(drawn.hidden.is_empty() && drawn.runs.is_empty(), "{text:?}");
    }
}

#[test]
fn closed_fences_keep_the_language_line_breaks_and_markdown_when_copied() {
    for newline in ["\n", "\r\n"] {
        let text = ["~~~rust", "  println!(*args);", "~~~~"].join(newline);
        let drawn = styled(&text);
        let close = text.len() - 4;
        assert_eq!(drawn.hidden, [0..3, close..text.len()]);
        assert_eq!(drawn.settled(3..close), 0..text.len());
        assert_eq!(drawn.cut(&text, 3, false), 3..4);
        assert_eq!(drawn.cut(&text, close, true), close - newline.len()..close);
        assert_eq!(Styled::of(&text, Look::Markdown, &[]), Styled::default());
    }
}

#[test]
fn a_link_draws_its_label_and_hides_the_brackets_and_the_address() {
    let text = "see [the docs](https://example.com/a_b_c) now";
    let drawn = styled(text);
    assert_eq!(seen(text), "see the docs now");
    let link: Vec<&str> = drawn.runs.iter().filter(|run| run.ink.has(Ink::LINK)).map(|run| &text[run.range.clone()]).collect();
    assert_eq!(link, vec!["the docs"]);
}

#[test]
fn marks_that_hold_each_other_give_one_run_with_every_ink() {
    let text = "***both*** and ~~**x**~~";
    let drawn = styled(text);
    let run = drawn.runs.iter().find(|run| &text[run.range.clone()] == "both").unwrap();
    assert!(run.ink.has(Ink::BOLD) && run.ink.has(Ink::ITALIC));
    let run = drawn.runs.iter().find(|run| &text[run.range.clone()] == "x").unwrap();
    assert!(run.ink.has(Ink::BOLD) && run.ink.has(Ink::STRIKE));
    assert_eq!(seen(text), "both and x");
}

#[test]
fn a_command_that_was_typed_keeps_every_star_it_has_and_words_that_only_begin_like_one_are_read() {
    for command in ["!grep -rn *todo* src/*.rs", "/review src/*.rs and *that*", "!echo **x** __y__ ~~z~~"] {
        assert_eq!(styled(command), Styled::default(), "{command:?} runs as it stands: nothing of it is left out of the drawing");
    }
    for words in ["! see *this*", "!! *this*", "/usr/lib is missing *this*", "!ls\nand *this*", "wow! *this*"] {
        assert!(!styled(words).hidden.is_empty(), "{words:?} is words: its mark is read");
    }
}

#[test]
fn the_markdown_look_the_empty_text_and_a_long_one_are_drawn_as_written() {
    assert_eq!(Styled::of("**b**", Look::Markdown, &[]), Styled::default());
    assert_eq!(styled(""), Styled::default());
    let long = format!("**b** {}", "x".repeat(MOST));
    assert_eq!(styled(&long), Styled::default());
}

#[test]
fn what_is_read_always_stands_on_the_edges_of_characters_and_never_holds_a_break() {
    let texts = [
        "**жирный** и *курсив*, `код` и ~~зачёркнутый~~ <u>подчёркнутый</u>",
        "👨‍👩‍👧 **👨‍👩‍👧** `🇷🇺` [🇷🇺](http://x)",
        "- a **b\n- c** d\n> *e\n> f*",
        "```\n**\n```\n**ok**\n\n\n`a`\n",
        "**a\nb**",
        "tabs\t**x**\t`y`",
        "\r\n**a**\r\n",
    ];
    for text in texts {
        let drawn = styled(text);
        for range in &drawn.hidden {
            assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end), "{text:?} {range:?}");
            assert!(!text[range.clone()].contains('\n'), "{text:?} hides a line break");
        }
        for pair in drawn.hidden.windows(2) {
            assert!(pair[0].end < pair[1].start, "{text:?} {pair:?}");
        }
        for pair in drawn.runs.windows(2) {
            assert!(pair[0].range.end <= pair[1].range.start, "{text:?} runs overlap");
            assert!(pair[0].range.end != pair[1].range.start || pair[0].ink != pair[1].ink, "{text:?} runs that could be one");
        }
        for run in &drawn.runs {
            assert!(text.is_char_boundary(run.range.start) && text.is_char_boundary(run.range.end) && run.range.end <= text.len());
        }
    }
}

#[test]
fn a_mark_across_two_lines_is_not_a_mark() {
    let drawn = styled("**a\nb**");
    assert!(drawn.hidden.is_empty() && drawn.runs.is_empty());
}

#[test]
fn offsets_that_stand_at_one_place_are_a_class_that_runs_from_the_first_to_the_last() {
    let text = "a **b** c";
    let drawn = styled(text);
    assert_eq!(drawn.class(0), 0..0);
    assert_eq!(drawn.class(2), 2..4);
    assert_eq!(drawn.class(3), 2..4);
    assert_eq!(drawn.class(4), 2..4);
    assert_eq!(drawn.class(5), 5..7);
    assert_eq!(drawn.class(7), 5..7);
    assert_eq!(drawn.class(8), 8..8);
    assert_eq!(drawn.inside(3), Some(2..4));
    assert_eq!(drawn.inside(2), None);
    assert_eq!(drawn.inside(4), None);
    assert_eq!(drawn.out_of(3), 2);
    assert_eq!(drawn.out_of(6), 5);
    // Where both edges are as near the caret goes to the first.
    assert_eq!(styled("**a**").out_of(1), 0);
    assert_eq!(styled("**a**").out_of(4), 3);
}

/// How many bytes that are drawn stand before `at`: the place of the screen that `at` is at.
fn seen_before(drawn: &Styled, at: usize) -> usize {
    let hidden: usize = drawn.hidden.iter().map(|range| range.end.min(at).saturating_sub(range.start.min(at))).sum();
    at - hidden
}

/// The offset of the text where `seen` bytes that are drawn have gone by: the first of the offsets that are at that place (`after` false) or the last of them.
fn offset_after(drawn: &Styled, seen: usize, after: bool) -> usize {
    let mut at = seen;
    for range in &drawn.hidden {
        if range.start < at || (after && range.start == at) {
            at += range.len();
        } else {
            break;
        }
    }
    at
}

#[test]
fn what_is_seen_and_what_is_written_map_both_ways_by_the_edge_that_is_asked_for() {
    let text = "**ab** `cd`";
    let drawn = styled(text);
    for at in (0..=text.len()).filter(|at| text.is_char_boundary(*at) && drawn.inside(*at).is_none()) {
        let seen = seen_before(&drawn, at);
        assert!(offset_after(&drawn, seen, false) <= at && at <= offset_after(&drawn, seen, true), "{at}");
        assert_eq!(drawn.class(at), offset_after(&drawn, seen, false)..offset_after(&drawn, seen, true), "{at}");
    }
    assert_eq!(seen_before(&drawn, text.len()), "ab cd".len());
}

#[test]
fn a_selection_of_all_the_words_of_a_mark_takes_the_mark_whole() {
    let text = "a **bold** b";
    let drawn = styled(text);
    // The words, from either side of the stars, and from the stars out.
    for selection in [4..8, 2..8, 4..10, 2..10, 3..10] {
        let taken = drawn.settled(selection.clone());
        assert_eq!(&text[taken], "**bold**", "{selection:?}");
    }
    // Part of the words is part of the words.
    assert_eq!(&text[drawn.settled(5..7)], "ol");
    assert_eq!(&text[drawn.settled(4..7)], "bol");
    assert_eq!(&text[drawn.settled(0..6)], "a **bo");
    // A selection of the stars alone has no word in it.
    assert_eq!(drawn.settled(2..4), 2..2);
    assert_eq!(drawn.settled(8..10), 8..8);
    // A caret stays where it was put.
    assert_eq!(drawn.settled(3..3), 3..3);
}

#[test]
fn marks_that_hold_each_other_are_taken_from_the_inside_out() {
    let text = "**a *x* y**";
    let drawn = styled(text);
    assert_eq!(&text[drawn.settled(5..6)], "*x*");
    assert_eq!(&text[drawn.settled(2..7)], "a *x*");
    assert_eq!(&text[drawn.settled(0..text.len())], text);
    let text = "a ***x*** c";
    let drawn = styled(text);
    assert_eq!(&text[drawn.settled(5..6)], "***x***");
}

#[test]
fn a_selection_with_text_beside_a_link_takes_the_link_whole_only_when_it_has_all_its_words() {
    let text = "go [home](http://h) now";
    let drawn = styled(text);
    assert_eq!(&text[drawn.settled(4..8)], "[home](http://h)");
    assert_eq!(&text[drawn.settled(5..8)], "ome");
}

#[test]
fn backspace_takes_the_letter_that_is_seen_and_never_a_star() {
    // The caret after the closing stars is next to the stars, and the letter before them is the one that goes.
    assert_eq!(after_cut("a **bc**", "a **bc**".len(), true), "a **b**");
    assert_eq!(after_cut("a **bc**", 6, true), "a **b**");
    // The caret before the opening stars takes the space, not a star.
    assert_eq!(after_cut("a **bc**", 2, true), "a**bc**");
    assert_eq!(after_cut("a **bc**", 4, true), "a**bc**");
    // The start of the text takes nothing.
    assert_eq!(styled("**a**").cut("**a**", 0, true), 0..0);
    assert_eq!(styled("**a**").cut("**a**", 2, true), 0..0);
}

#[test]
fn delete_takes_the_letter_that_is_seen_and_never_a_star() {
    assert_eq!(after_cut("**ab** c", 4, false), "**ab**c");
    assert_eq!(after_cut("**ab** c", 3, false), "**a** c");
    assert_eq!(after_cut("**ab** c", 0, false), "**b** c");
    assert_eq!(after_cut("**ab** c", 2, false), "**b** c");
    let end = "**ab**".len();
    assert_eq!(styled("**ab**").cut("**ab**", end, false), end..end);
}

#[test]
fn the_last_letter_of_a_mark_takes_the_mark_with_it_so_no_stars_are_left_to_show() {
    assert_eq!(after_cut("a **b** c", 5, true), "a  c");
    assert_eq!(after_cut("a **b** c", 7, true), "a  c");
    assert_eq!(after_cut("a **b** c", 2, false), "a  c");
    assert_eq!(after_cut("a `x` c", 4, true), "a  c");
    // Marks inside marks go together with it.
    assert_eq!(after_cut("a ***x*** c", 9, true), "a  c");
    assert_eq!(after_cut("see [h](u) now", 6, true), "see  now");
}

#[test]
fn a_letter_made_of_several_characters_goes_whole_and_with_it_the_mark_it_filled() {
    let family = "👨‍👩‍👧";
    // Stars that close right after a sign (the family is one) and are followed by a letter do not close a mark for the reader of the Thread, so the draft draws them as written: the
    // test is of the letter that goes whole with its mark, and the mark stands apart from what follows it (it was `**{family}**x`, which the draft read as a mark and the Thread does not).
    let text = format!("**{family}** x");
    let end = text.len() - 2;
    assert_eq!(after_cut(&text, end, true), " x");
    let text = format!("**a{family}**");
    assert_eq!(after_cut(&text, text.len(), true), "**a**");
    let text = format!("é**e\u{301}**");
    assert_eq!(after_cut(&text, text.len(), true), "é");
}

#[test]
fn a_line_break_is_a_letter_and_the_marks_next_to_it_are_not_touched() {
    let text = "**a**\n**b**";
    // Backspace at the start of the second line takes the break.
    assert_eq!(after_cut(text, 6, true), "**a****b**");
    // Delete at the end of the first line takes it too.
    assert_eq!(after_cut(text, 5, false), "**a****b**");
}

#[test]
fn a_text_with_no_marks_is_plain_and_every_offset_is_a_place_of_its_own() {
    let text = "plain *text";
    let drawn = styled(text);
    assert!(drawn.is_plain());
    for at in 0..=text.len() {
        assert_eq!(drawn.class(at), at..at);
        assert_eq!(drawn.settled(at..text.len()), at..text.len());
    }
    assert_eq!(drawn.cut(text, 4, true), 3..4);
    assert_eq!(drawn.cut(text, 4, false), 4..5);
}

#[test]
fn the_same_text_is_read_the_same_whatever_came_before_it() {
    // A draft that is put back (restored, undone, quoted into) is read from its text alone: the read of an edited text is the read of the text that the edit makes.
    let a = "x **y** z";
    let b = "x **y z";
    let c = "x **y** z";
    assert_eq!(styled(a), styled(c));
    assert_ne!(styled(a), styled(b));
    assert!(styled(b).hidden.is_empty());
}

#[test]
fn a_mark_whose_characters_stand_in_a_chip_is_not_a_mark() {
    let text = "**bold** @na**me** tail";
    let at = text.find("@na").unwrap();
    let chip = at..at + "@na**me**".len();
    let drawn = Styled::of(text, Look::Formatted, &[chip]);
    assert_eq!(drawn.hidden, vec![0..2, 6..8]);
    // A chip that stands between the stars of a mark and takes none of them is the words of the mark.
    let text = "**@file** x";
    let drawn = Styled::of(text, Look::Formatted, &[2..7]);
    assert_eq!(drawn.hidden, vec![0..2, 7..9]);
    assert_eq!(drawn.settled(2..7), 0..9);
}

#[test]
fn words_that_are_quoted_into_a_draft_leave_the_caret_where_it_is_wanted_and_never_in_a_mark() {
    use crate::chat_ui::prompt_marks::quote_in;
    let cases = [
        ("", 0, "some **bold** words and `code`"),
        ("first **line** here", 8, "a [link](http://x) too\n\nand **more**"),
        ("**all bold**", 12, "a\nb **c**"),
        ("**bold** and more", 3, "x**2 + y**2"),
        ("text\n```\ncode **x**\n```", usize::MAX, "**q**"),
    ];
    for (draft, at, words) in cases {
        let at = at.min(draft.len());
        let Some(edit) = quote_in(draft, at, words) else { panic!("{words:?} is quoted") };
        let mut text = draft.to_string();
        text.replace_range(edit.range.clone(), &edit.insert);
        let drawn = styled(&text);
        assert_eq!(drawn.inside(edit.select.start), None, "{draft:?} + {words:?}: the caret of the quote");
        assert_eq!(drawn.inside(edit.select.end), None, "{draft:?} + {words:?}: the end of what is selected");
        // The words are in the draft byte for byte, as the Markdown that is sent, and the reading changes none of it.
        let quoted: Vec<String> = words.split('\n').map(|line| if line.is_empty() { ">".to_string() } else { format!("> {line}") }).collect();
        assert!(text.contains(&quoted.join("\n")), "{draft:?} + {words:?}");
        for range in &drawn.hidden {
            assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
        }
    }
}

/// One press of Right or Left by the field's own step of one char, and the key sent again while `hop_on` says so: where the caret stands after it, out of what is not drawn.
pub(super) fn press(text: &str, drawn: &Styled, caret: usize, right: bool) -> usize {
    let step = |at: usize| if right { text[at..].chars().next().map_or(at, |c| at + c.len_utf8()) } else { text[..at].chars().next_back().map_or(at, |c| at - c.len_utf8()) };
    let (mut before, mut now) = (caret, step(caret));
    while drawn.hop_on(before, now) {
        (before, now) = (now, step(now));
    }
    drawn.out_of(now)
}

#[test]
fn right_and_left_cross_a_mark_by_one_press_for_each_letter_that_is_seen() {
    let text = "a **b** c";
    let drawn = styled(text);
    let (mut at, mut there) = (0, Vec::new());
    for _ in 0..5 {
        at = press(text, &drawn, at, true);
        there.push(at);
    }
    // After a, after the space (before the stars), after b (before the closing stars), after the space, after c.
    assert_eq!(there, vec![1, 2, 5, 8, 9]);
    let mut back = Vec::new();
    for _ in 0..5 {
        at = press(text, &drawn, at, false);
        back.push(at);
    }
    assert_eq!(back, vec![8, 7, 4, 1, 0]);
}
