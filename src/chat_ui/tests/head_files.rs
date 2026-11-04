//! The file that the head of a diff and the block of a permission say (`fix193` t2, b818). The head of the diff of an opened edit row said the agent's whole
//! real path and cut it at its END (`/private/tmp/cursio-shot-fixed/allowed_edit_row/h…`), which lost the name of the file, while the row right above it said
//! `src/main.rs`; the permission card said the same whole path in the first line of its block under a title that said it already. Now both say the file as the
//! row does, from the Thread's folder, and the head cuts a path that is still too long from its FRONT. Pure: the words are made from a path and the texts that
//! name the folder, no window and no agent.

use crate::chat::Detail;
use crate::chat::folder_forms::Forms;
use crate::chat_ui::ask_card::files_from_folder;
use crate::chat_ui::rich::{head_file, head_words};
use std::path::{Path, PathBuf};

/// The folder of the scene `allowed_edit_row`: the engine says `~/projects/alpha`, and the agent says the folder with every link resolved.
const REAL: &str = "/private/tmp/cursio-shot-fixed/allowed_edit_row/home/projects/alpha";

fn alpha() -> Forms {
    Forms::build("~/projects/alpha", &[Path::new(REAL)], |_| None)
}

/// The letters a head has room for in all (`rich::HEAD_ROOM`), as the tests that count them say it.
const ROOM: usize = 48;

#[test]
fn the_head_of_a_diff_says_the_file_from_the_folder_as_the_row_above_it_does() {
    let forms = alpha();
    let path = format!("{REAL}/src/main.rs");
    // The head said `/private/tmp/cursio-shot-fixed/allowed_edit_row/h…` for this very path.
    assert_eq!(head_words(&forms, Some(path.as_str()), None, 0), "src/main.rs \u{b7} Hunk 1");
    assert_eq!(head_words(&forms, Some(path.as_str()), Some(1234), 1), "src/main.rs \u{b7} +1,234 lines");
    // The folder written as the engine writes it is cut too, and a path that says itself from the folder is as it was.
    assert_eq!(head_words(&forms, Some("~/projects/alpha/src/main.rs"), None, 0), "src/main.rs \u{b7} Hunk 1");
    assert_eq!(head_words(&forms, Some("src/main.rs"), None, 0), "src/main.rs \u{b7} Hunk 1");
    // A hunk of no known file says what it said before: its place, and the lines that were left out before it.
    assert_eq!(head_words(&forms, None, None, 2), "Hunk 3");
    assert_eq!(head_words(&forms, None, Some(7), 0), "Hunk 1 \u{b7} +7 lines");
}

#[test]
fn a_path_longer_than_the_head_has_room_for_loses_its_front_and_keeps_the_name_of_the_file() {
    let forms = alpha();
    let name = "binary_operators.rs";
    let path = format!("{REAL}/crates/engine/src/parser/statements/expressions/{name}");
    let said = head_words(&forms, Some(path.as_str()), None, 0);
    let (file, after) = said.split_once(" \u{b7} ").expect("the file and what follows it");
    assert_eq!(after, "Hunk 1");
    assert!(file.starts_with('\u{2026}') && file.ends_with(name), "the front goes and the name stays: {file}");
    assert!(said.chars().count() <= ROOM, "the file and the words after it are within the room of the head: {said} ({} letters)", said.chars().count());
    // What is left is the END of what the row above says, whole letters of it.
    let from_folder = format!("crates/engine/src/parser/statements/expressions/{name}");
    assert!(from_folder.ends_with(file.trim_start_matches('\u{2026}')), "{file} is not the end of {from_folder}");
    // A longer line count before the hunk takes more of the room, and the file gives way to it, never below the least that it keeps.
    let skipped = head_words(&forms, Some(path.as_str()), Some(1_234_567), 0);
    assert!(skipped.ends_with("+1,234,567 lines") && skipped.chars().count() <= ROOM, "{skipped}");
    let file = skipped.split(" \u{b7} ").next().expect("the file");
    assert!(file.chars().count() >= 20 && file.ends_with(name), "{file}");
}

#[test]
fn a_path_that_is_not_under_the_folder_is_told_whole_and_is_cut_from_its_front_only_where_it_is_too_long() {
    let forms = alpha();
    assert_eq!(head_file(&forms, "/etc/hosts", 39), "/etc/hosts", "outside the folder and short: as the agent said it");
    let outside = "/Users/somebody/other-projects/a-folder/with/a/deep/place/lib.rs";
    let cut = head_file(&forms, outside, 39);
    assert!(cut.starts_with('\u{2026}') && cut.ends_with("/place/lib.rs") && cut.chars().count() == 39, "{cut}");
    assert!(outside.ends_with(cut.trim_start_matches('\u{2026}')), "{cut}");
    // It is the room that decides and not the path: the same path has the room it is given.
    assert_eq!(head_file(&forms, outside, outside.chars().count()), outside);
    assert_eq!(head_file(&forms, outside, outside.chars().count() - 1).chars().count(), outside.chars().count() - 1);
}

#[test]
fn a_path_through_a_link_is_said_from_the_folder_in_either_text_of_it() {
    // The window says the folder through a link, and an agent that asks the system where it is says the real one.
    let forms = Forms::build("", &[Path::new("/tmp/link/proj")], |_| Some(PathBuf::from("/tmp/real/proj")));
    for path in ["/tmp/link/proj/src/a.rs", "/tmp/real/proj/src/a.rs"] {
        assert_eq!(head_words(&forms, Some(path), None, 0), "src/a.rs \u{b7} Hunk 1", "{path}");
    }
    // A third place that only looks like them is not the folder.
    assert_eq!(head_words(&forms, Some("/tmp/other/proj/src/a.rs"), None, 0), "/tmp/other/proj/src/a.rs \u{b7} Hunk 1");
}

#[test]
fn a_path_of_one_component_is_as_it_is_and_a_name_that_is_too_long_loses_its_front() {
    let forms = alpha();
    assert_eq!(head_file(&forms, "Cargo.toml", 39), "Cargo.toml");
    assert_eq!(head_file(&forms, "", 39), "", "no file says nothing");
    let long = format!("{}.rs", "n".repeat(80));
    let cut = head_file(&forms, &long, 39);
    assert!(cut.starts_with('\u{2026}') && cut.ends_with("nnn.rs") && cut.chars().count() == 39, "{cut}");
    // No room at all is the mark alone, and never a panic.
    assert_eq!(head_file(&forms, &long, 0), "\u{2026}");
    assert_eq!(head_file(&forms, &long, 1), "\u{2026}");
}

#[test]
fn a_folder_whose_name_begins_a_siblings_is_not_the_folder_of_the_sibling() {
    // `/work/alpha` and `/work/alpha2`: the path of the sibling is not `2/src/a.rs` of the folder.
    let forms = Forms::build("", &[Path::new("/work/alpha")], |_| None);
    assert_eq!(head_words(&forms, Some("/work/alpha/src/a.rs"), None, 0), "src/a.rs \u{b7} Hunk 1");
    assert_eq!(head_words(&forms, Some("/work/alpha2/src/a.rs"), None, 0), "/work/alpha2/src/a.rs \u{b7} Hunk 1");
    let beta = Forms::build("", &[Path::new("/work/alpha2")], |_| None);
    assert_eq!(head_words(&beta, Some("/work/alpha/src/a.rs"), None, 0), "/work/alpha/src/a.rs \u{b7} Hunk 1");
    // And in the block of a permission.
    let mut code = vec![Detail::File("/work/alpha2/src/a.rs".into()), Detail::File("/work/alpha/src/a.rs".into())];
    files_from_folder(&mut code, &forms);
    assert_eq!(code, [Detail::File("/work/alpha2/src/a.rs".into()), Detail::File("src/a.rs".into())]);
}

#[test]
fn the_cut_from_the_front_never_tears_a_family_of_emoji_or_a_letter_from_its_accents() {
    let forms = alpha();
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let path = format!("/other/{}", family.repeat(30));
    // A room of 39 letters holds the mark and 38 more: seven whole families are 35 of them and an eighth would be 40.
    assert_eq!(head_file(&forms, &path, 39), format!("\u{2026}{}", family.repeat(7)));
    // A letter with its two accents is one cluster: the cut is before the whole of it or after the whole of it.
    let accented = "e\u{301}\u{302}";
    let path = format!("/other/{}", accented.repeat(60));
    let cut = head_file(&forms, &path, 40);
    let rest = cut.strip_prefix('\u{2026}').expect("the mark");
    assert!(rest.starts_with('e') && rest.split(accented).all(str::is_empty), "only whole letters are left: {rest:?}");
}

#[test]
fn the_block_of_a_permission_says_its_file_from_the_folder_and_touches_nothing_else() {
    let forms = alpha();
    let whole = format!("{REAL}/src/lib.rs");
    let mut code = vec![
        Detail::File(whole.clone()),
        // A line of the change that holds the path is the code's own: it stays as it is.
        Detail::Removed(format!("let at = \"{whole}\";")),
        Detail::Added("let at = \"src/lib.rs\";".into()),
        Detail::Same(whole.clone()),
        Detail::Output(whole.clone()),
        // A file in another folder, one in a folder that shares the first letters of this, and the folder itself: as the agent said them.
        Detail::File("/etc/hosts".into()),
        Detail::File(format!("{REAL}2/src/lib.rs")),
        Detail::File(REAL.to_string()),
        // The quotes that an agent put round a path go with the folder.
        Detail::File(format!("`{whole}`")),
    ];
    let before = code.clone();
    files_from_folder(&mut code, &forms);
    assert_eq!(code[0], Detail::File("src/lib.rs".into()));
    assert_eq!(code[1..5], before[1..5], "a line that is not a file is not touched");
    assert_eq!(code[5..8], before[5..8], "a path under no text of the folder is said as it was");
    assert_eq!(code[8], Detail::File("src/lib.rs".into()));
    // A Thread with no folder known (nothing is under it) says every file as the agent did.
    let mut none = before.clone();
    files_from_folder(&mut none, &Forms::default());
    assert_eq!(none, before);
    // And a block with no lines is a block with no lines.
    files_from_folder(&mut [], &forms);
}
