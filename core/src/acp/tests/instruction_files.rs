//! The files that an agent reads when a session begins, as the engine watches them (`engine/instructions.rs`, `fix172` t5): what counts as changed
//! (another size, a newer time, gone, new), that a change is told once and told again when the file changes again, which files are looked at (the
//! Thread's folder and the folders above it up to the root of the project, the names that the agent's card gives or the common list), and the one
//! note that a Thread is told where the turn after a change begins. Nothing here reads what a file says. No agent runs.

use super::omp_standin::work_folder;
use super::*;
use crate::acp::engine::{Watch, instruction_words};
use crate::vendors::VendorId;
use std::time::{Duration, SystemTime};

const ONE_FILE: &str = "AGENTS.md changed after this session began; the agent reads it only when a session begins";

/// A folder of its own for one test, with `files` in it (names from the folder, `/` for a folder inside).
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = work_folder(name);
    for (path, text) in files {
        write(&folder, path, text);
    }
    folder
}

fn write(folder: &Path, path: &str, text: &str) {
    let file = folder.join(path);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).expect("a folder");
    }
    std::fs::write(file, text).expect("a file");
}

/// A file as it was at `secs` seconds after 1970, whatever the clock of the test says: two writes in one second are two times.
fn written_at(folder: &Path, path: &str, text: &str, secs: u64) {
    write(folder, path, text);
    let file = std::fs::OpenOptions::new().write(true).open(folder.join(path)).expect("the file opens");
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)).expect("a time");
}

fn watching(folder: &Path) -> Watch {
    let mut watch = Watch::default();
    watch.begin(folder, None);
    watch
}

#[test]
fn a_thread_that_has_no_session_looks_at_nothing_and_a_file_that_is_as_it_was_is_not_told() {
    let folder = project("instr-same", &[("AGENTS.md", "one\n")]);
    let mut watch = Watch::default();
    assert!(!watch.is_on(), "a Watch that was never begun is off");
    assert!(watch.changed().is_empty());
    watch.begin(&folder, None);
    assert!(watch.is_on());
    assert!(watch.changed().is_empty(), "nothing changed");
    assert!(watch.changed().is_empty(), "and nothing changed the second time either");
}

#[test]
fn a_file_of_another_size_is_told_once_and_not_again_while_it_stays_so_and_told_again_when_it_changes_again() {
    let folder = project("instr-size", &[("AGENTS.md", "one\n")]);
    let mut watch = watching(&folder);
    write(&folder, "AGENTS.md", "one\ntwo\nthree\n");
    assert_eq!(watch.changed(), ["AGENTS.md"]);
    assert!(watch.changed().is_empty(), "told once");
    assert!(watch.changed().is_empty(), "and not at the turn after");
    write(&folder, "AGENTS.md", "one\ntwo\nthree\nfour\n");
    assert_eq!(watch.changed(), ["AGENTS.md"], "a file that changes again is told again");
    assert!(watch.changed().is_empty());
}

#[test]
fn a_file_of_the_same_size_that_is_newer_is_told() {
    let folder = project("instr-time", &[]);
    written_at(&folder, "AGENTS.md", "abcd\n", 1_000_000_000);
    let mut watch = watching(&folder);
    assert!(watch.changed().is_empty());
    written_at(&folder, "AGENTS.md", "wxyz\n", 1_000_000_100);
    assert_eq!(watch.changed(), ["AGENTS.md"], "the same length and another time");
}

#[test]
fn a_file_that_is_back_as_the_agent_read_it_is_not_told_and_a_change_after_that_is_told_again() {
    let folder = project("instr-back", &[]);
    written_at(&folder, "AGENTS.md", "abcd\n", 1_000_000_000);
    let mut watch = watching(&folder);
    written_at(&folder, "AGENTS.md", "abcd\nmore\n", 1_000_000_100);
    assert_eq!(watch.changed(), ["AGENTS.md"]);
    written_at(&folder, "AGENTS.md", "abcd\n", 1_000_000_000);
    assert!(watch.changed().is_empty(), "as it was when the session began: the agent has it");
    written_at(&folder, "AGENTS.md", "abcd\nmore\n", 1_000_000_100);
    assert_eq!(watch.changed(), ["AGENTS.md"], "a change after that is a change again");
}

#[test]
fn a_file_that_was_not_there_and_is_and_a_file_that_was_there_and_is_not_are_told() {
    let folder = project("instr-new-gone", &[("AGENTS.md", "one\n")]);
    let mut watch = watching(&folder);
    write(&folder, "CLAUDE.md", "new\n");
    assert_eq!(watch.changed(), ["CLAUDE.md"], "a file that the agent could not have read");
    std::fs::remove_file(folder.join("AGENTS.md")).expect("removed");
    assert_eq!(watch.changed(), ["AGENTS.md"], "a file that the agent read and that is gone");
    assert!(watch.changed().is_empty());
}

#[test]
fn two_files_that_changed_are_told_together_in_the_order_of_their_paths() {
    let folder = project("instr-two", &[("AGENTS.md", "one\n"), ("CLAUDE.md", "two\n")]);
    let mut watch = watching(&folder);
    write(&folder, "CLAUDE.md", "two\nand more\n");
    write(&folder, "AGENTS.md", "one\nand more\n");
    assert_eq!(watch.changed(), ["AGENTS.md", "CLAUDE.md"]);
}

#[cfg(unix)]
#[test]
fn a_link_is_looked_through_and_a_link_that_leads_nowhere_is_no_file() {
    let folder = project("instr-link", &[]);
    let elsewhere = project("instr-link-target", &[("shared.md", "one\n")]);
    std::os::unix::fs::symlink(elsewhere.join("shared.md"), folder.join("AGENTS.md")).expect("a link");
    let mut watch = watching(&folder);
    assert!(watch.changed().is_empty());
    write(&elsewhere, "shared.md", "one\ntwo\n");
    assert_eq!(watch.changed(), ["AGENTS.md"], "a file that a link leads to is the file");
    std::fs::remove_file(elsewhere.join("shared.md")).expect("removed");
    assert_eq!(watch.changed(), ["AGENTS.md"], "a link that leads nowhere is a file that is gone");
    // A link that led nowhere when the session began was no file then.
    let mut watch = watching(&folder);
    assert!(watch.changed().is_empty(), "a link that leads nowhere is no file");
}

#[test]
fn a_folder_with_no_git_in_it_or_above_it_is_looked_at_alone() {
    let top = project("instr-nogit", &[("AGENTS.md", "above\n")]);
    let folder = top.join("work");
    write(&folder, "AGENTS.md", "here\n");
    let mut watch = watching(&folder);
    write(&top, "AGENTS.md", "above\nand more\n");
    assert!(watch.changed().is_empty(), "nothing says where the project ends: the file above it is not looked at");
    write(&folder, "AGENTS.md", "here\nand more\n");
    assert_eq!(watch.changed(), ["AGENTS.md"]);
}

#[test]
fn the_folders_above_are_looked_at_up_to_the_root_of_the_project_and_not_past_it() {
    let top = project("instr-root", &[("AGENTS.md", "past the root\n")]);
    let root = top.join("project");
    write(&root, "AGENTS.md", "the project's\n");
    write(&root, ".git/HEAD", "ref: refs/heads/main\n");
    let folder = root.join("crates").join("one");
    write(&folder, "notes.txt", "the Thread works here\n");
    let mut watch = watching(&folder);
    write(&top, "AGENTS.md", "past the root\nand more\n");
    assert!(watch.changed().is_empty(), "a file above the root of the project is not the project's");
    write(&root, "AGENTS.md", "the project's\nand more\n");
    assert_eq!(watch.changed(), ["../../AGENTS.md"], "named from the Thread's folder");
}

#[test]
fn a_worktree_whose_git_is_a_file_is_the_root_of_its_project_too() {
    let top = project("instr-worktree", &[("AGENTS.md", "past the root\n")]);
    let root = top.join("wt");
    write(&root, ".git", "gitdir: /elsewhere/.git/worktrees/wt\n");
    write(&root, "AGENTS.md", "the worktree's\n");
    let folder = root.join("src");
    write(&folder, "main.rs", "fn main() {}\n");
    let mut watch = watching(&folder);
    write(&top, "AGENTS.md", "past the root\nand more\n");
    assert!(watch.changed().is_empty());
    write(&root, "AGENTS.md", "the worktree's\nand more\n");
    assert_eq!(watch.changed(), ["../AGENTS.md"]);
}

#[test]
fn the_files_that_are_looked_at_are_the_ones_the_card_of_the_agent_names_and_the_common_list_when_it_names_none() {
    let folder = project("instr-cards", &[("AGENTS.md", "a\n"), ("CLAUDE.md", "c\n"), ("GEMINI.md", "g\n")]);
    let (mut gemini, mut common) = (Watch::default(), Watch::default());
    gemini.begin(&folder, Some(VendorId::Gemini.spec()));
    common.begin(&folder, None);
    write(&folder, "AGENTS.md", "a\nmore\n");
    assert!(gemini.changed().is_empty(), "Gemini reads GEMINI.md, not AGENTS.md");
    assert_eq!(common.changed(), ["AGENTS.md"], "an agent whose card names none has the common list");
    write(&folder, "GEMINI.md", "g\nmore\n");
    assert_eq!(gemini.changed(), ["GEMINI.md"]);
}

#[test]
fn a_file_that_the_agent_reads_only_where_another_is_not_there_is_not_looked_at_while_the_other_is() {
    // Claude Code reads AGENTS.md only when none of its own CLAUDE.md files is there.
    let folder = project("instr-skip", &[("AGENTS.md", "a\n"), ("CLAUDE.md", "c\n")]);
    let mut watch = Watch::default();
    watch.begin(&folder, Some(VendorId::Claude.spec()));
    write(&folder, "AGENTS.md", "a\nmore\n");
    assert!(watch.changed().is_empty(), "a CLAUDE.md is here: Claude Code does not read AGENTS.md");
    write(&folder, "CLAUDE.md", "c\nmore\n");
    assert_eq!(watch.changed(), ["CLAUDE.md"]);
}

#[test]
fn a_folder_of_rules_is_looked_at_file_by_file_where_the_card_names_one() {
    let folder = project("instr-rules", &[(".cursor/rules/style.mdc", "tabs\n")]);
    let mut watch = Watch::default();
    watch.begin(&folder, Some(VendorId::Cursor.spec()));
    assert!(watch.changed().is_empty());
    write(&folder, ".cursor/rules/style.mdc", "tabs\nand spaces\n");
    write(&folder, ".cursor/rules/naming.mdc", "snake_case\n");
    // Each name is told with a slash between its folders on every system (`name_of`, b3028): a name with the separator of Windows in it would mix with the `../` that stands before a folder above.
    assert_eq!(watch.changed(), [".cursor/rules/naming.mdc", ".cursor/rules/style.mdc"]);
}

#[test]
fn the_words_name_one_two_three_or_three_and_the_number_of_the_rest_and_say_them_or_it() {
    let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    assert_eq!(instruction_words(&names(&["AGENTS.md"])), ONE_FILE);
    assert_eq!(
        instruction_words(&names(&["AGENTS.md", "CLAUDE.md"])),
        "AGENTS.md and CLAUDE.md changed after this session began; the agent reads them only when a session begins"
    );
    assert_eq!(
        instruction_words(&names(&["AGENTS.md", "CLAUDE.md", "GEMINI.md"])),
        "AGENTS.md, CLAUDE.md and GEMINI.md changed after this session began; the agent reads them only when a session begins"
    );
    assert_eq!(
        instruction_words(&names(&["a.md", "b.md", "c.md", "d.md", "e.md"])),
        "a.md, b.md, c.md and 2 more changed after this session began; the agent reads them only when a session begins"
    );
}

#[test]
fn a_name_that_is_hostile_is_cut_at_a_whole_letter_and_has_no_control_character() {
    let long = format!(".cursor/rules/{}.mdc", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}".repeat(30));
    let said = instruction_words(&[long, "a\nb\u{7}.md".to_string()]);
    assert!(!said.chars().any(char::is_control), "{said:?}");
    assert!(said.contains("a?b?.md"), "a control character is a question mark: {said:?}");
    assert!(said.chars().count() < 260, "a name is cut: {said:?}");
    // The cut is between whole families, never inside one: a letter that joins is not the last letter of a name.
    let first = said.split(" and ").next().unwrap_or_default();
    assert!(!first.ends_with('\u{200d}'), "{first:?}");
}

// ---- what a Thread is told

/// A Thread of an agent in `folder` that is up, with nothing said yet.
fn thread_in(folder: &Path) -> Talk {
    let mut talk = Talk::new(Options { cwd: folder.to_path_buf(), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// A turn that is said and ended: what the Thread was told in it.
fn a_turn(talk: &mut Talk, words: &str) -> Vec<chat::Event> {
    talk.says(chat::Input::Say { text: words.to_string(), files: Vec::new() });
    talk.update(said("ok"));
    let turn = talk.sent.last().expect("the prompt")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": {"stopReason": "end_turn"}}));
    talk.heard()
}

/// The notes among what a Thread was told that say an instruction file changed.
fn instruction_notes(told: &[chat::Event]) -> Vec<String> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Note { text, bad: false } if chat::is_instruction_note(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_thread_is_told_once_where_the_turn_after_a_change_begins_and_not_before_nor_again() {
    let folder = project("instr-thread", &[("AGENTS.md", "one\n")]);
    let mut talk = thread_in(&folder);
    let first = a_turn(&mut talk, "hello");
    assert!(instruction_notes(&first).is_empty(), "nothing changed in the first turn: {first:?}");
    write(&folder, "AGENTS.md", "one\ntwo\nthree\n");
    let second = a_turn(&mut talk, "and now?");
    assert_eq!(instruction_notes(&second), [ONE_FILE], "{second:?}");
    let position = |wanted: &dyn Fn(&chat::Event) -> bool| second.iter().position(wanted).expect("it is told");
    let (user, note, began) = (
        position(&|event| matches!(event, chat::Event::User { .. })),
        position(&|event| matches!(event, chat::Event::Note { text, .. } if chat::is_instruction_note(text))),
        position(&|event| matches!(event, chat::Event::Started)),
    );
    assert!(user < note && note < began, "after the message that was sent and before the turn begins: {second:?}");
    let third = a_turn(&mut talk, "once more");
    assert!(instruction_notes(&third).is_empty(), "the same change is not told twice: {third:?}");
    write(&folder, "AGENTS.md", "one\ntwo\nthree\nfour\nfive\n");
    let fourth = a_turn(&mut talk, "and again");
    assert_eq!(instruction_notes(&fourth), [ONE_FILE], "a file that changes again is told again: {fourth:?}");
}

#[test]
fn a_thread_that_reads_no_file_of_this_kind_says_nothing_and_so_does_a_program_that_is_no_window() {
    let folder = project("instr-quiet", &[("notes.txt", "one\n")]);
    let mut talk = thread_in(&folder);
    write(&folder, "notes.txt", "one\ntwo\n");
    let told = a_turn(&mut talk, "hello");
    assert!(instruction_notes(&told).is_empty(), "{told:?}");
    // A program that was started by hand at a shell shows no note: no window reads it.
    let folder = project("instr-no-window", &[("AGENTS.md", "one\n")]);
    let mut talk = Talk::new(Options { cwd: folder.clone(), ..options(true) });
    talk.up();
    write(&folder, "AGENTS.md", "one\ntwo\n");
    talk.ev(Ev::Said("hello".to_string()));
    assert_eq!(prompts_sent(&talk), ["hello"], "the turn began");
    assert!(!talk.screen.contains("changed after this session began"), "{:?}", talk.screen);
}

#[test]
fn a_thread_whose_folder_is_not_on_the_disk_is_never_told_of_a_file() {
    let mut talk = Talk::new(Options { cwd: PathBuf::from("/nowhere/at/all/project"), ..chatty() });
    talk.up();
    talk.heard();
    let told = a_turn(&mut talk, "hello");
    assert!(instruction_notes(&told).is_empty(), "{told:?}");
}
