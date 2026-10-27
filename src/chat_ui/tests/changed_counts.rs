//! What a count of changed lines says and in which colours: the row of a tool, the head of the card of a turn's changes and the rows of its
//! list all draw it with `rows::counts_line`, so a count with no deleted lines has no red `−0` in any of them.

use super::*;

/// What a count says as plain words, the pieces in the order they are drawn.
fn said(counts: (usize, usize), theme: Theme) -> String {
    rows::count_pieces(counts, theme).into_iter().map(|(words, _)| words).collect::<Vec<_>>().join(" ")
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
