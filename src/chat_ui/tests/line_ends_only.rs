//! A file that changed in its line ends alone has no figures to give (`Detail::ends_only`: no line differs), and its row and its place in the card of the turn still say that it changed,
//! so that it is not taken for a file that did not.

use super::*;

fn file(path: &str) -> Detail {
    Detail::File(path.into())
}

#[test]
fn the_row_of_a_change_has_figures_or_words_at_its_end_and_nothing_where_there_is_nothing_to_say() {
    let theme = Theme::new(Appearance::Dark);
    let chips = |lines: &[Detail]| rich::change_chips(lines, theme).len();
    assert_eq!(chips(&[file("a.rs"), Detail::Added("x".into())]), 1, "the figures of the lines that were put in");
    assert_eq!(chips(&[file("a.rs"), Detail::ends_only()]), 1, "the words of a file whose line ends alone changed");
    assert_eq!(chips(&[file("a.rs")]), 0, "a file with nothing at all to say has nothing at the end of its row, as before");
    assert_eq!(chips(&[file("a.rs"), Detail::Added("x".into()), file("b.rs"), Detail::ends_only()]), 1, "one chip: the figures of the call, which the words do not repeat");
}

#[test]
fn the_entry_stands_for_no_line_where_counts_and_places_are_kept_and_has_words_where_a_gap_has() {
    let lines = [file("a.rs"), Detail::ends_only()];
    assert_eq!(rows::change_counts(&lines), None, "no line was put in or taken away");
    assert_eq!(Detail::ends_only().place_after(Some((3, 4))), Some((3, 4)));
    assert!(rows::gap_words(&Detail::ends_only()).is_some_and(|words| !words.is_empty()), "the opened card has a line for it");
}

#[test]
fn the_card_of_a_turn_lists_a_file_whose_line_ends_alone_changed_with_no_figures() {
    let tool = Tool {
        id: "t".into(),
        title: "Edit a.rs".into(),
        kind: "edit".into(),
        state: ToolState::Done,
        details: vec![file("a.rs"), Detail::ends_only()],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    };
    let items = vec![Item::User { text: "tidy it".into(), queued: false, files: Vec::new() }, Item::Tool(tool), Item::Footer { how: How::Fine, words: String::new(), secs: 1 }];
    let files = turn_edits(&items, 2, "");
    assert_eq!(files.len(), 1, "the file is listed");
    assert_eq!((files[0].path.as_str(), files[0].added, files[0].removed), ("a.rs", 0, 0));
    assert!(files[0].lines.iter().any(Detail::is_ends_only), "and the card can tell why it has no figures");
}
