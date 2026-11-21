//! What a count of changed lines says and in which colours: the row of a tool, the head of the card of a turn's changes and the rows of its
//! list all draw it with `rows::counts_line`, so a count with no deleted lines has no red `−0` in any of them. The way to all of the lines of
//! a card says its own count beside the head's (`rich::counted`): what a change was cut short of is not what the card holds.

use super::*;

/// What a count says as plain words, the pieces in the order they are drawn.
fn said(counts: (usize, usize), theme: Theme) -> String {
    rows::count_pieces(counts, theme).into_iter().map(|(words, _)| words).collect::<Vec<_>>().join(" ")
}

/// What the way to all of the lines of the card of a call says, for a call that has `details` (and `whole`, where it told the whole of what it
/// printed after its end): the words that the card of a command, a read and a change set in front of the lines it keeps.
fn way_to_all(details: Vec<Detail>, whole: Vec<Detail>) -> String {
    let tool = Tool { id: "t".into(), title: "Edit".into(), kind: "edit".into(), state: ToolState::Done, details, whole, parent: None, agent: None, args: None, purpose: None };
    let (kept, left) = rich::counted(&tool, rows::lines_of(&tool.details));
    rows::all_words(kept, left)
}

#[test]
fn a_count_with_no_deleted_lines_has_no_minus_and_one_with_no_added_lines_has_no_plus() {
    let theme = Theme::new(Appearance::Dark);
    for (counts, wanted) in [
        ((4, 0), "+4"),
        ((0, 3), "\u{2212}3"),
        ((2, 5), "+2 \u{2212}5"),
        // A file that was only renamed, or had its mode changed: nothing was added and nothing was taken away, and nothing is said.
        ((0, 0), ""),
        ((1, 1), "+1 \u{2212}1"),
        // Mended for fix95 p4 (b215): a count of a thousand or more is written with its comma, as every count of the window is.
        ((1200, 0), "+1,200"),
    ] {
        assert_eq!(said(counts, theme), wanted, "the count {counts:?}");
    }
}

#[test]
fn the_plus_is_drawn_in_the_green_of_added_lines_and_the_minus_in_the_red_of_deleted_ones_in_every_scheme() {
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let pieces = rows::count_pieces((2, 5), theme);
        assert_eq!(pieces.iter().map(|(_, ink)| *ink).collect::<Vec<_>>(), [green(theme), red(theme)], "{}: plus is green, minus is red, in that order", scheme.id);
        // The red that is not there is not drawn: a count of added lines has the green piece alone.
        let only_plus = rows::count_pieces((4, 0), theme);
        assert_eq!(only_plus.len(), 1, "{}: one piece for a count with no deleted lines", scheme.id);
        assert_eq!(only_plus[0].1, green(theme), "{}: and it is the green one", scheme.id);
        let only_minus = rows::count_pieces((0, 3), theme);
        assert_eq!((only_minus.len(), only_minus[0].1), (1, red(theme)), "{}: one red piece for a count with no added lines", scheme.id);
    }
}

#[test]
fn only_the_one_function_draws_a_count_of_changed_lines_so_the_card_and_the_row_say_it_alike() {
    // Every file of the chat's window but `rows.rs` formats no `+{added}` and no `−{removed}`: the rows of a tool, the head of the card and
    // the rows of its list call `rows::counts_line`, which is the only place that leaves out a part that is 0.
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/chat_ui");
    let mut strays = Vec::new();
    for entry in std::fs::read_dir(&folder).expect("the folder of the chat's window") {
        let path = entry.expect("a file").path();
        if path.extension().is_none_or(|extension| extension != "rs") || path.file_name().is_some_and(|name| name == "rows.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source file");
        for (at, line) in text.lines().enumerate() {
            let formats_a_count = line.contains("format!(\"+{added}\")") || line.contains("format!(\"\\u{2212}{removed}\")");
            if formats_a_count {
                strays.push(format!("{}:{}", path.file_name().and_then(|name| name.to_str()).unwrap_or("?"), at + 1));
            }
        }
    }
    assert!(strays.is_empty(), "these lines draw a count of changed lines in a way of their own: {strays:?}");
}

#[test]
fn the_way_to_all_of_a_change_that_was_cut_counts_the_lines_it_was_cut_short_of_and_a_card_that_was_not_cut_still_says_all() {
    let printed = |count: usize| (0..count).map(|at| Detail::Output(format!("line {at}"))).collect::<Vec<_>>();
    let put_in = |count: usize| (0..count).map(|at| Detail::Added(format!("new {at}"))).collect::<Vec<_>>();
    let taken = |count: usize| (0..count).map(|at| Detail::Removed(format!("old {at}"))).collect::<Vec<_>>();
    let file = || Detail::File("src/a.rs".into());

    // A hunk of 37 rows and the words of a cut that stand for 2,981 lines: the card holds 37 of 3,018, and it is not all of them.
    let mut cut = vec![file()];
    cut.extend(put_in(36));
    cut.push(Detail::Cut { added: 2_981, removed: 0, files: 0 });
    assert_eq!(way_to_all(cut, Vec::new()), "Show 37 of 3,018 lines");

    // A rewrite of 3,000 lines is kept as the engine keeps it: the first lines of each side and the words of a cut after each. The head says
    // +2,998 −2,998, and the card holds 37 rows (the file's name is one, as it always was) and is cut short of the 5,960 lines of the two cuts,
    // which with its 36 lines are the 5,996 of the head.
    let mut rewrite = vec![file()];
    rewrite.extend(taken(18));
    rewrite.push(Detail::Cut { added: 0, removed: 2_980, files: 0 });
    rewrite.extend(put_in(18));
    rewrite.push(Detail::Cut { added: 2_980, removed: 0, files: 0 });
    assert_eq!(rows::change_counts(&rewrite), Some((2_998, 2_998)));
    assert_eq!(way_to_all(rewrite, Vec::new()), "Show 37 of 5,997 lines");

    // The entries that a change leaves out at its end are lines that the card does not hold either.
    let mut more = put_in(36);
    more.push(Detail::More(500));
    assert_eq!(way_to_all(more, Vec::new()), "Show 36 of 536 lines");

    // A card with nothing cut still says all, whatever it is of; what a print left out of its middle is counted once, and the unchanged lines
    // that a diff folds are not lines that it holds back.
    assert_eq!(way_to_all(printed(12), Vec::new()), "Show all 12 lines");
    assert_eq!(way_to_all(vec![file(), Detail::Added("a".into()), Detail::Skip(300), Detail::Added("b".into())], Vec::new()), "Show all 3 lines");
    let mut middle = printed(6);
    middle.push(Detail::Left(40));
    middle.extend(printed(6));
    assert_eq!(way_to_all(middle, Vec::new()), "Show 12 of 52 lines");

    // What the way opens to is the whole where the call told it, and it is that which is counted: the words of a cut in the lines of the card
    // at rest are not added to it.
    let mut whole = printed(30);
    whole.push(Detail::Left(20));
    whole.extend(printed(10));
    assert_eq!(way_to_all(vec![file(), Detail::Cut { added: 900, removed: 0, files: 0 }], whole), "Show 40 of 60 lines");
}
