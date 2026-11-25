//! The line of a batch says the one file that it is about by its name, as Cursor's does (his YES of 2026-11-24, b3958): `Edited foo.rs` where the batch changed one file and `Explored foo.rs`
//! where the one file that was read leads the line. Where there are more the line counts them (`Edited 2 files`, `Explored 4 files`), and where the Thread has no room for a name it
//! counts the one too (`Edited 1 file`). What is said is a name and never a path, and never more than a name that fits a line.

use super::*;

/// What the line of a batch says where the Thread has room for names, and where it has none.
fn named(tally: &Tally) -> String {
    tally.phrase_as(false, Files::Named).plain()
}

fn counted(tally: &Tally) -> String {
    tally.phrase_as(false, Files::Counted).plain()
}

/// A batch that changed these files, one call each.
fn changed(paths: &[&str]) -> Tally {
    let mut tally = Tally::default();
    for path in paths {
        tally.edit(&[*path], None);
    }
    tally
}

/// `tally` with these files read, one call each.
fn and_read(mut tally: Tally, paths: &[&str]) -> Tally {
    for path in paths {
        tally.note_read(path);
    }
    tally
}

#[test]
fn a_line_names_the_one_file_that_leads_it_and_counts_where_there_are_more() {
    // One file that was changed is said by its name, not its path; the same file changed again is still one; two are counted.
    let one = changed(&["src/deep/foo.rs"]);
    assert_eq!(named(&one), "Edited foo.rs");
    assert_eq!(named(&changed(&["src/deep/foo.rs", "src/deep/foo.rs"])), "Edited foo.rs");
    assert_eq!(named(&changed(&["src/deep/foo.rs", "src/bar.rs"])), "Edited 2 files");
    assert_eq!(one.phrase_as(true, Files::Named).plain(), "Editing foo.rs", "the verb of an open batch is the present one, and the name is the same");
    // One file that was read and leads the line is named; two are counted.
    let lone = and_read(Tally::default(), &["src/deep/foo.rs"]);
    assert_eq!(named(&lone), "Explored foo.rs");
    assert_eq!(named(&and_read(Tally::default(), &["src/deep/foo.rs", "src/bar.rs"])), "Explored 2 files");
    // A batch that changed one file and read many keeps the name of the one and the count of the many.
    assert_eq!(named(&and_read(one.clone(), &["a.rs", "b.rs", "c.rs", "d.rs"])), "Edited foo.rs, explored 4 files");
    // What does not lead the line is counted: the one file that was read after edits has the word that says what it is, and no name.
    assert_eq!(named(&and_read(changed(&["a.rs", "b.rs"]), &["src/deep/foo.rs"])), "Edited 2 files, explored 1 file");
    assert_eq!(named(&and_read(one, &["src/bar.rs"])), "Edited foo.rs, explored 1 file");
    // A lone file that was read keeps its place at the head of what was looked at, and the rest of the line is as it was.
    let mut looked = lone;
    looked.note(Verb::Search);
    looked.note(Verb::Search);
    looked.note(Verb::Run);
    assert_eq!(named(&looked), "Explored foo.rs, 2 searches, ran 1 command");
    // A batch that read nothing and changed nothing has no file to name.
    let mut ran = Tally::default();
    ran.note(Verb::Run);
    assert_eq!(named(&ran), "Ran 1 command");
}

#[test]
fn where_the_thread_has_no_room_for_a_name_the_one_file_is_counted_as_it_always_was() {
    assert_eq!(counted(&changed(&["src/deep/foo.rs"])), "Edited 1 file");
    assert_eq!(counted(&and_read(Tally::default(), &["src/deep/foo.rs"])), "Explored 1 file");
    assert_eq!(counted(&and_read(changed(&["src/deep/foo.rs"]), &["a.rs", "b.rs", "c.rs", "d.rs"])), "Edited 1 file, explored 4 files");
    // The words that every other place says of a batch (`words`, the rail, the Board) are the counted ones.
    assert_eq!(changed(&["src/deep/foo.rs"]).words(), "Edited 1 file");
}

#[test]
fn a_name_that_is_longer_than_a_line_has_room_for_is_cut_between_letters_and_is_the_name_alone() {
    let long = format!("src/{}.rs", "\u{e9}".repeat(200));
    let said = named(&changed(&[long.as_str()]));
    let name = said.strip_prefix("Edited ").expect("the line says what was done and then the name");
    assert!(name.chars().count() <= NAME_MOST + 1, "a name is cut at the most that a line keeps for it, with the sign of the cut after it: {} letters", name.chars().count());
    assert!(name.ends_with('\u{2026}') && !name.contains('/'), "the cut is marked and it is the name that is cut, not the folders before it: {name:?}");
    // A letter that is two characters (a base and its accent) is kept whole or left out: the name begins with one other character, so that a cut made at `NAME_MOST` characters
    // falls between a base and its accent unless the cut is made between letters.
    let accented = format!("src/x{}.rs", "e\u{301}".repeat(100));
    let said = named(&changed(&[accented.as_str()]));
    let name = said.strip_prefix("Edited ").expect("the line says what was done and then the name");
    let kept = name.strip_suffix('\u{2026}').expect("the cut is marked");
    assert!(kept.ends_with('\u{301}'), "the cut leaves whole letters and not a base without its accent: {kept:?}");
    assert!(kept.chars().count() <= NAME_MOST, "{} characters are kept", kept.chars().count());
    // A name that fits is whole.
    assert_eq!(named(&changed(&["src/lexer.rs"])), "Edited lexer.rs");
}
