//! A path of Windows, which an agent reports and which is the folder of a program, is cut between its folders as a path with slashes is: the name of the
//! file stays whole, and the cut puts back the letter that the path has between its names.

use super::*;

#[test]
fn a_path_with_backslashes_is_cut_between_its_folders_and_keeps_them_where_a_windows_reads_them() {
    let path = r"C:\proj\src\parser\expression\lexer.rs";
    let cut = cut_path(path, 24);
    assert!(cut.chars().count() <= 24, "{cut}");
    let deep = cut_path(r"D:\a\b\c\d\e\f\lexer.rs", 10);
    assert!(deep.chars().count() <= 10, "{deep}");
    // A Unix has nothing between the names of a path but a slash: a backslash is a letter of a name there, and the path is cut as a word is.
    if cfg!(windows) {
        assert_eq!(cut, "C:\\proj\\src\\\u{2026}\\lexer.rs");
        assert_eq!(deep, "\u{2026}\\lexer.rs");
    }
}

#[test]
fn a_path_that_fits_is_as_it_is_and_one_that_ends_in_a_separator_is_cut_as_a_word_is() {
    assert_eq!(cut_path(r"C:\proj\lexer.rs", 40), r"C:\proj\lexer.rs");
    for path in [r"C:\proj\src\parser\expression\", "C:/proj/src/parser/expression/"] {
        let cut = cut_path(path, 20);
        assert!(cut.chars().count() <= 20 && cut.contains('\u{2026}'), "{cut}");
    }
}

#[test]
fn a_path_with_slashes_is_cut_with_slashes_on_every_system() {
    assert_eq!(cut_path("C:/proj/src/parser/expression/lexer.rs", 24), "C:/proj/src/\u{2026}/lexer.rs");
}

// ---- the places that cut a path with it ------------------------------------------------------------------------------------------------------

/// A file of Windows whose name fits every size that is kept for it and whose folders fit none.
const DEEP_FILE: &str = r"C:\work\project\crates\very_long_name\src\parser\expression\lexer.rs";

/// What the rail, a list and a card say of an agent that is at work on `what`: the chip, the line and the head of the card.
fn at_work_on(verb: Verb, what: &str) -> (String, String, String) {
    let doing = Doing { now: Some(Now::At { act: Act::new(verb, what), same: 1 }), ..Doing::default() };
    let view = View { state: Some(AgentState::Working), doing: Some(&doing), message: None, quiet: Duration::ZERO };
    (view.chip(), view.line(), view.card().head)
}

#[test]
fn what_an_agent_is_at_keeps_the_name_of_the_file_whole_in_the_chip_the_line_and_the_card_where_its_path_is_cut() {
    for verb in [Verb::Read, Verb::Edit] {
        let (chip, line, card) = at_work_on(verb, DEEP_FILE);
        assert!(chip.chars().count() <= CHIP, "{chip}");
        assert!(line.chars().count() <= LINE, "{line}");
        assert!(card.chars().count() <= CARD_HEAD, "{card}");
        // A Unix cuts such a text as a word is cut: a `\` is a letter of a name there.
        if cfg!(windows) {
            let going = verb.going();
            assert_eq!(chip, format!("{going} lexer.rs"));
            for said in [&line, &card] {
                assert!(said.starts_with(&format!("{going} C:\\work\\")) && said.ends_with("\\\u{2026}\\lexer.rs"), "{said}");
            }
        }
    }
}

#[test]
fn the_folder_of_a_program_in_the_list_of_a_card_is_cut_with_the_name_it_ends_in_whole() {
    let deep = r"C:\work\projects\some\very\deeply\nested\place\worktree-name";
    let shell = |pane: u32, folder: &str| crate::facts::PaneLine {
        pane,
        mark: pane,
        program: Some("pwsh".to_string()),
        agent: None,
        folder: Some(folder.to_string()),
        exited: None,
        parent: None,
        called: None,
    };
    let rows = crate::facts::pane_rows_at(&[shell(1, deep), shell(2, r"C:\tmp")], &[1, 2], Some(std::path::Path::new(r"C:\Users\me")));
    let folder = rows[0].folder.as_deref().expect("a folder");
    assert!(folder.chars().count() < deep.chars().count(), "{folder} is cut");
    if cfg!(windows) {
        assert!(folder.ends_with("\\\u{2026}\\worktree-name"), "{folder} keeps the name of the folder it ends in");
    }
    assert_eq!(rows[1].folder.as_deref(), Some(r"C:\tmp"), "a folder that fits is as it is");
}
