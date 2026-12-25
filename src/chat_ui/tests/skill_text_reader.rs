//! What «Insert text» reads of a skill's file (`skill_text`): the words after the header and nothing else, as they are written; and the files it refuses, each for its own reason, with the
//! file on the disk left as it was. No size, colour, gap or word of the window is pinned: the causes are read as the values they are.

use super::*;
use crate::chat_ui::skill_text::{self, Refusal};

fn scratch(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(name)
}

/// A skill file with the text `text` under the name `name`, in a folder of its own as an agent keeps a skill.
fn skill_file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let folder = dir.join("skills").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("SKILL.md");
    std::fs::write(&path, text).unwrap();
    path
}

const SHIP: &str = "---\nname: ship\ndescription: Ship a release\nallowed-tools: Bash(git:*)\n---\n\n# Ship\n\n1. Run the tests.\n2. Tag the release.\n3. Publish it.\n";

#[test]
fn the_instructions_are_what_stands_after_the_header_and_the_header_is_not_in_them() {
    let words = skill_text::instructions(SHIP, "ship").unwrap();
    assert_eq!(words, "# Ship\n\n1. Run the tests.\n2. Tag the release.\n3. Publish it.");
    for fact in ["name:", "description:", "allowed-tools", "---"] {
        assert!(!words.contains(fact), "{fact} is the skill's fact and not its words");
    }
}

#[test]
fn a_file_with_no_header_is_all_instructions_and_a_header_with_no_name_is_the_files_own() {
    assert_eq!(skill_text::instructions("Review the change.\nThen say what you found.\n", "review").unwrap(), "Review the change.\nThen say what you found.");
    assert_eq!(skill_text::instructions("---\ndescription: Review\n---\nLook closely.", "review").unwrap(), "Look closely.");
}

#[test]
fn the_words_are_kept_as_written_inside_blank_lines_indents_unicode_and_what_would_be_filled_in_elsewhere() {
    let body = "Привет, мир — «как есть»: 🚀 e\u{301}\n\n    indented\n\t- tabbed\n$ARGUMENTS and {{name}} and @src/lib.rs and !`git status` stay\n\n\nlast";
    let text = format!("---\nname: odd\n---\n\n\n{body}\n\n");
    assert_eq!(skill_text::instructions(&text, "odd").unwrap(), body, "nothing is filled in, opened or run, and the words inside are not touched");
}

#[test]
fn the_line_breaks_of_a_windows_file_are_the_breaks_of_the_field_and_a_leading_mark_of_order_is_not_a_word() {
    let text = "\u{feff}---\r\nname: win\r\n---\r\nfirst\r\nsecond\rthird\r\n";
    assert_eq!(skill_text::instructions(text, "win").unwrap(), "first\nsecond\nthird");
}

#[test]
fn a_header_that_names_another_skill_is_refused_with_the_name_it_now_has_and_one_that_names_this_is_not() {
    assert_eq!(skill_text::instructions(SHIP, "release"), Err(Refusal::Another("ship".into())));
    assert!(skill_text::instructions("---\nname: \"Ship It!\"\n---\nGo.", "ship-it").is_ok(), "the name is read as the list reads it");
}

#[test]
fn a_header_that_is_never_closed_and_a_body_with_nothing_in_it_are_refused() {
    assert_eq!(skill_text::instructions("---\nname: ship\nGo.", "ship"), Err(Refusal::OpenHeader));
    assert_eq!(skill_text::instructions("---\nname: ship\n---\n", "ship"), Err(Refusal::Empty));
    assert_eq!(skill_text::instructions("---\nname: ship\n---\n \n\t\n", "ship"), Err(Refusal::Empty));
    assert_eq!(skill_text::instructions("\n\n", "ship"), Err(Refusal::Empty));
}

#[test]
fn a_text_with_a_nul_or_with_characters_that_draw_nothing_is_refused_and_a_flag_is_not_one_of_them() {
    assert_eq!(skill_text::instructions("Go.\0Stop.", "ship"), Err(Refusal::NotText));
    let hidden = format!("Go.{}", '\u{e0041}');
    assert_eq!(skill_text::instructions(&hidden, "ship"), Err(Refusal::Hidden));
    assert!(skill_text::instructions("Go to \u{1f3f4}\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f} please.", "ship").is_ok(), "a flag of a region is drawn: it is no hidden text");
}

#[test]
fn a_file_is_read_whole_and_the_file_on_the_disk_is_the_same_bytes_after() {
    let dir = scratch("skill-text-read");
    let path = skill_file(&dir, "ship", SHIP);
    let before = std::fs::read(&path).unwrap();
    let words = skill_text::read(&path, "ship").unwrap();
    assert!(words.starts_with("# Ship") && words.ends_with("Publish it."));
    assert_eq!(std::fs::read(&path).unwrap(), before, "the source is byte for byte what it was");
}

#[test]
fn a_file_that_is_not_there_a_folder_and_a_file_that_is_not_text_are_refused_in_their_own_words() {
    let dir = scratch("skill-text-gone");
    let missing = dir.join("skills/none/SKILL.md");
    assert!(matches!(skill_text::read(&missing, "none"), Err(Refusal::Unreadable(_))));
    assert_eq!(skill_text::read(&dir, "none"), Err(Refusal::NotPlain), "a folder is no skill's file");
    let binary = dir.join("binary.md");
    std::fs::write(&binary, [0x66u8, 0x6f, 0xff, 0xfe, 0x6f]).unwrap();
    assert_eq!(skill_text::read(&binary, "binary"), Err(Refusal::NotText));
}

#[test]
fn a_file_over_the_most_is_refused_and_a_file_at_the_most_is_not_and_none_is_cut() {
    let dir = scratch("skill-text-big");
    let most = crate::library::MAX_NATIVE_FILE as usize;
    let head = "---\nname: big\n---\n";
    let fits = skill_file(&dir, "big", &format!("{head}{}", "x".repeat(most - head.len())));
    assert_eq!(std::fs::metadata(&fits).unwrap().len() as usize, most);
    assert_eq!(skill_text::read(&fits, "big").unwrap().len(), most - head.len(), "all of it, none cut");
    let over = skill_file(&dir, "bigger", &format!("---\nname: bigger\n---\n{}", "x".repeat(most)));
    assert_eq!(skill_text::read(&over, "bigger"), Err(Refusal::TooBig));
}

#[test]
fn a_file_that_changes_while_it_is_read_is_refused_whether_it_is_written_in_place_or_replaced() {
    let dir = scratch("skill-text-changed");
    let path = skill_file(&dir, "ship", SHIP);
    let rewritten = skill_text::read_with(&path, "ship", || std::fs::write(&path, format!("{SHIP}4. Celebrate.\n")).unwrap());
    assert_eq!(rewritten, Err(Refusal::Changed), "a write in place");
    let path = skill_file(&dir, "ship2", &SHIP.replace("name: ship", "name: ship2"));
    let replaced = skill_text::read_with(&path, "ship2", || {
        let other = path.with_file_name("SKILL.new");
        std::fs::write(&other, "---\nname: ship2\n---\nSomething else entirely, and longer.").unwrap();
        std::fs::rename(&other, &path).unwrap();
    });
    assert_eq!(replaced, Err(Refusal::Changed), "another file came to its place");
    let same_size = skill_file(&dir, "same", "old");
    let modified = std::fs::metadata(&same_size).unwrap().modified().unwrap();
    let replaced = skill_text::read_with(&same_size, "same", || {
        let other = same_size.with_file_name("SKILL.new");
        std::fs::write(&other, "new").unwrap();
        std::fs::File::options().write(true).open(&other).unwrap().set_modified(modified).unwrap();
        std::fs::rename(&other, &same_size).unwrap();
        assert_eq!(std::fs::metadata(&same_size).unwrap().modified().unwrap(), modified);
    });
    assert_eq!(replaced, Err(Refusal::Changed), "the file changed without changing the length or time");
    assert_eq!(skill_text::read(&same_size, "same").as_deref(), Ok("new"));
    let grown = skill_file(&dir, "grow", "---\nname: grow\n---\nsmall");
    let outgrown = skill_text::read_with(&grown, "grow", || {
        std::fs::write(&grown, "x".repeat(crate::library::MAX_NATIVE_FILE as usize + 10)).unwrap();
    });
    assert_eq!(outgrown, Err(Refusal::Changed), "a file that was small when it was opened and is big when it is judged is one that changed");
}

#[test]
fn every_refusal_says_its_cause_in_words_that_go_after_a_colon() {
    let all = [
        Refusal::Unreadable("it is not there".into()),
        Refusal::NotPlain,
        Refusal::TooBig,
        Refusal::NotText,
        Refusal::Hidden,
        Refusal::Changed,
        Refusal::Another("ship".into()),
        Refusal::OpenHeader,
        Refusal::Empty,
        Refusal::TooLong,
        Refusal::Gone,
        Refusal::Moved,
    ];
    let mut told = std::collections::BTreeSet::new();
    for refusal in all {
        let why = refusal.why();
        assert!(!why.is_empty() && !why.ends_with('.') && why.chars().next().is_some_and(char::is_lowercase), "{refusal:?}: {why}");
        assert!(told.insert(why), "no two refusals say the same");
    }
}
