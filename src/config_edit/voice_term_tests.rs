//! The corrected words of dictation in the settings file (`Change::VoiceTerm`, `config_edit::voice_terms`): what is added is read back as it was saved, after a restart; what a person wrote
//! around it stays; the words that the reader would not keep are refused before the file is touched; and an entry is told apart from another one by its words and its place (one project, all of
//! them, the same folder on another computer). Logic only: no look and no word of the window.

use super::voice_terms::TermEdit;
use super::*;
use crate::config::VoiceTerm;

const FILE: &str = r#"# my settings
[voice]
enabled = true
send_words = ["send it", "отправь"] # said last they press Return

[[machine]]
name = "box"
host = "me@box.example"

[[voice_term]]
heard = "курсио"
text = "Cursio" # the product

[[voice_term]]
heard = "курсио"
text = "Cursio Dev"
project = "/work/app"
"#;

fn everywhere(heard: &str, text: &str) -> VoiceTerm {
    VoiceTerm { heard: heard.to_string(), text: text.to_string(), project: None, machine: None }
}

fn in_project(heard: &str, text: &str, folder: &str) -> VoiceTerm {
    VoiceTerm { project: Some(folder.to_string()), ..everywhere(heard, text) }
}

fn on_computer(heard: &str, text: &str, machine: &str, folder: &str) -> VoiceTerm {
    VoiceTerm { machine: Some(machine.to_string()), ..in_project(heard, text, folder) }
}

fn changed(text: &str, edit: TermEdit) -> Result<String, String> {
    apply(text, &[Change::VoiceTerm(edit)])
}

fn kept(text: &str) -> Vec<VoiceTerm> {
    Config::parse(text).expect("what is written reads back").voice_terms
}

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn an_added_entry_is_the_last_of_the_list_and_what_a_person_wrote_around_it_stays() {
    let text = changed(FILE, TermEdit::Add(everywhere("курсор", "Cursor"))).expect("an entry is added");
    let list = kept(&text);
    assert_eq!(list.len(), 3);
    assert_eq!(list[2], everywhere("курсор", "Cursor"));
    for stays in ["# my settings", "# said last they press Return", "# the product", "name = \"box\""] {
        assert!(text.contains(stays), "{stays}: {text}");
    }
    assert!(text.starts_with("# my settings\n"), "{text}");
}

#[test]
fn an_entry_saved_by_the_window_is_the_same_entry_after_a_restart() {
    let dir = folder("voice-term-restart");
    let path = dir.join("config.toml");
    std::fs::write(&path, FILE).unwrap();
    let box_term = on_computer("кур сио", "Cursio  Box", "box", "/srv/app/");
    save_in(&path, &[Change::VoiceTerm(TermEdit::Add(box_term.clone())), Change::VoiceTerm(TermEdit::Add(in_project("check in", "check-in", "/work/other")))]).unwrap();
    // A restart reads the file again, from the disk, as nothing else carries over.
    let list = kept(&std::fs::read_to_string(&path).unwrap());
    assert_eq!(list.len(), 4);
    assert_eq!((list[2].heard.as_str(), list[2].text.as_str()), ("кур сио", "Cursio Box"), "blanks are made one");
    assert_eq!((list[2].project.as_deref(), list[2].machine.as_deref()), (Some("/srv/app/"), Some("box")));
    assert_eq!(list[3], in_project("check in", "check-in", "/work/other"));
    // The file as it was is kept beside it, and a second save of the same entry changes nothing.
    assert_eq!(std::fs::read_to_string(install::backup_path(&path)).unwrap(), FILE);
    assert_eq!(save_in(&path, &[Change::VoiceTerm(TermEdit::Add(box_term))]).unwrap(), Wrote::Nothing);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_has_no_entry_gets_the_list_and_the_template_keeps_its_words() {
    let text = changed("", TermEdit::Add(everywhere("курсио", "Cursio"))).unwrap();
    assert!(text.contains("[[voice_term]]"), "{text}");
    assert_eq!(kept(&text), [everywhere("курсио", "Cursio")]);
    let from_template = changed(crate::config::TEMPLATE, TermEdit::Add(everywhere("курсио", "Cursio"))).unwrap();
    assert!(from_template.starts_with(crate::config::TEMPLATE.trim_end()), "the words of the template are where they were");
    assert_eq!(kept(&from_template), [everywhere("курсио", "Cursio")]);
}

#[test]
fn the_same_words_for_the_same_place_are_no_change_and_other_words_for_them_are_refused_before_the_file_is_touched() {
    assert_eq!(changed(FILE, TermEdit::Add(everywhere("Курсио!", "Cursio"))).unwrap(), FILE);
    assert_eq!(changed(FILE, TermEdit::Add(in_project("курсио", "Cursio Dev", "/work/app/"))).unwrap(), FILE);
    for conflicting in [everywhere("курсио", "Cursor"), in_project("Курсио", "Cursor", "/work/app")] {
        let refused = changed(FILE, TermEdit::Add(conflicting)).expect_err("other words for the same words in the same place");
        assert!(!refused.is_empty());
    }
    // The same words in another project, or on another computer's folder of the same name, are another entry.
    assert_eq!(kept(&changed(FILE, TermEdit::Add(in_project("курсио", "Cursor", "/work/other"))).unwrap()).len(), 3);
    assert_eq!(kept(&changed(FILE, TermEdit::Add(on_computer("курсио", "Cursor", "box", "/work/app"))).unwrap()).len(), 3);
}

#[test]
fn an_entry_that_the_reader_would_not_keep_is_refused_and_nothing_is_written() {
    let long = "я".repeat(200);
    for bad in [
        everywhere("", "Cursio"),
        everywhere("курсио ", ""),
        everywhere("... ?!", "Cursio"),
        everywhere("курсио", "курсио"),
        everywhere("clear", "/clear"),
        everywhere("tag", "!ls"),
        everywhere("hidden", "a\u{200b}b"),
        everywhere("a\u{202e}b", "ab"),
        everywhere(&long, "x"),
        everywhere("do it send it", "Do it"),
        in_project("a b", "A B", "/work\n/app"),
    ] {
        assert!(changed(FILE, TermEdit::Add(bad.clone())).is_err(), "{bad:?}");
    }
    // Every refusal leaves the file as it was.
    let dir = folder("voice-term-refused");
    let path = dir.join("config.toml");
    std::fs::write(&path, FILE).unwrap();
    assert!(save_in(&path, &[Change::VoiceTerm(TermEdit::Add(everywhere("", "Cursio")))]).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), FILE);
    assert!(!install::backup_path(&path).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_entry_is_changed_where_it_stands_with_what_is_said_around_it() {
    let was = everywhere("курсио", "Cursio");
    let text = changed(FILE, TermEdit::Replace { was: was.clone(), now: everywhere("Курсио", "Cursio IDE") }).unwrap();
    let list = kept(&text);
    assert_eq!((list[0].heard.as_str(), list[0].text.as_str()), ("Курсио", "Cursio IDE"));
    assert_eq!(list[1], in_project("курсио", "Cursio Dev", "/work/app"), "the entry of the project is as it was");
    assert!(text.contains("# the product"), "what is said beside the value stays: {text}");
    // Words to type that are the same words are still a change of an entry that is there: nothing else moves.
    assert_eq!(changed(FILE, TermEdit::Replace { was: was.clone(), now: was }).unwrap(), FILE);
}

#[test]
fn an_entry_moves_between_one_project_and_all_of_them_and_between_computers() {
    let text = changed(FILE, TermEdit::Add(everywhere("курсор", "Cursor"))).unwrap();
    // All of the projects to one project, then to the folder of a computer, then back to all.
    let one = in_project("курсор", "Cursor", "/work/app");
    let text = changed(&text, TermEdit::Replace { was: everywhere("курсор", "Cursor"), now: one.clone() }).unwrap();
    assert_eq!(kept(&text)[2], one);
    let far = on_computer("курсор", "Cursor", "box", "/srv/app");
    let text = changed(&text, TermEdit::Replace { was: one, now: far.clone() }).unwrap();
    assert_eq!(kept(&text)[2], far);
    assert!(text.contains("machine = \"box\"") && text.contains("project = \"/srv/app\""), "{text}");
    let text = changed(&text, TermEdit::Replace { was: far, now: everywhere("курсор", "Cursor") }).unwrap();
    assert_eq!(kept(&text)[2], everywhere("курсор", "Cursor"));
    assert!(!text.contains("/srv/app") && text.matches("machine").count() == 1, "the place is taken out of the entry with it: {text}");
}

#[test]
fn a_change_that_makes_two_entries_of_one_is_refused_unless_they_are_the_same() {
    // The words of the entry for all projects, to be typed otherwise than the entry of the project says it: a conflict at the place they would meet.
    let refused = changed(FILE, TermEdit::Replace { was: in_project("курсио", "Cursio Dev", "/work/app"), now: everywhere("курсио", "Cursio Dev") });
    assert!(refused.is_err(), "the entry for all projects says another thing for these words");
    // The entry that becomes one that is there already goes, and the one that is there stays.
    let refused = changed(FILE, TermEdit::Add(in_project("курсио", "Cursio", "/work/app"))).unwrap_err();
    assert!(!refused.is_empty(), "the project already says another thing for the words");
    let both = "[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\n\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\nproject = \"/work/app\"\n";
    let text = changed(both, TermEdit::Replace { was: in_project("курсио", "Cursio", "/work/app"), now: everywhere("курсио", "Cursio") }).unwrap();
    assert_eq!(kept(&text), [everywhere("курсио", "Cursio")]);
    // An entry that is not there is told, not made.
    assert!(changed(FILE, TermEdit::Replace { was: everywhere("нет", "No"), now: everywhere("нет", "Not") }).is_err());
}

#[test]
fn an_entry_is_taken_away_alone_and_the_last_takes_the_list_with_it() {
    let text = changed(FILE, TermEdit::Remove(everywhere("Курсио", "Cursio"))).unwrap();
    assert_eq!(kept(&text), [in_project("курсио", "Cursio Dev", "/work/app")]);
    assert!(text.contains("name = \"box\"") && text.contains("# said last they press Return"), "{text}");
    let text = changed(&text, TermEdit::Remove(in_project("курсио", "x", "/work/app/"))).unwrap();
    assert!(kept(&text).is_empty() && !text.contains("voice_term"), "no list is left, as if none had been: {text}");
    // One that is not there is no change.
    assert_eq!(changed(FILE, TermEdit::Remove(everywhere("нет", "No"))).unwrap(), FILE);
    assert_eq!(changed("", TermEdit::Remove(everywhere("нет", "No"))).unwrap(), "");
}

#[test]
fn one_folder_name_on_two_computers_is_two_projects_and_each_is_changed_alone() {
    let here = in_project("курсио", "Cursio Dev", "/work/app");
    let there = on_computer("курсио", "Cursio Far", "box", "/work/app");
    let text = changed(FILE, TermEdit::Add(there.clone())).unwrap();
    assert_eq!(kept(&text).len(), 3);
    let after = changed(&text, TermEdit::Remove(there.clone())).unwrap();
    assert_eq!(kept(&after), [everywhere("курсио", "Cursio"), here.clone()]);
    let after = changed(&text, TermEdit::Remove(here.clone())).unwrap();
    assert_eq!(kept(&after), [everywhere("курсио", "Cursio"), there]);
}

#[test]
fn forgetting_a_computer_takes_the_words_of_its_projects_with_it_and_leaves_the_others() {
    let text = changed(FILE, TermEdit::Add(on_computer("курсио", "Cursio Far", "box", "/work/app"))).unwrap();
    let text = changed(&text, TermEdit::Add(on_computer("курсор", "Cursor", "studio", "/work/app"))).unwrap();
    let after = apply(&text, &Pick::ForgetMachine("box".into()).changes()).unwrap();
    let list = kept(&after);
    assert_eq!(list.len(), 3, "{after}");
    assert!(list.iter().all(|term| term.machine.as_deref() != Some("box")));
    assert!(list.iter().any(|term| term.machine.as_deref() == Some("studio")), "the words of another computer stay");
    assert!(list.iter().any(|term| term.machine.is_none() && term.project.as_deref() == Some("/work/app")), "the words of this computer's project stay");
}

#[test]
fn calling_a_computer_by_another_name_moves_the_words_of_its_projects_with_it() {
    let text = changed(FILE, TermEdit::Add(on_computer("курсио", "Cursio Far", "box", "/work/app"))).unwrap();
    let renamed = apply(&text, &Pick::RenameMachine { from: "box".into(), to: "build box".into() }.changes()).unwrap();
    let list = kept(&renamed);
    assert_eq!(list[2], on_computer("курсио", "Cursio Far", "build box", "/work/app"));
    // They are still the entry of that computer's folder: the same words for it are no new entry.
    assert_eq!(changed(&renamed, TermEdit::Add(on_computer("курсио", "Cursio Far", "Build-Box", "/work/app"))).unwrap(), renamed);
}
