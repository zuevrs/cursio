//! The Computers that a Manager may put new work on, as Settings writes them (`Pick::ComputerForWork`, and `Pick::ForgetMachine` and `Pick::RenameMachine` over `[[orchestration.computer]]`): what is listed
//! reads back as it was written and is what `dispatch::real::allowances` reads; what a person wrote around it stays; and a Computer that is not listed is never allowed by something that was left out.

use super::*;
use crate::dispatch::real::allowances;

const FILE: &str = r#"# my settings
remote_control = true
future_setting = "kept"

[orchestration]
enabled = true
max_children = 3 # at most three

[[orchestration.computer]]
name = "studio"
workers = 2
folders = ["/srv/app", "/srv/tools"]
note = "for the build"

[[orchestration.computer]]
name = "box" # the big one
workers = 0
folders = ["~/work"]

[[machine]]
name = "box"
host = "me@box.example"

[[machine]]
name = "studio"
host = "me@studio.local"

[[machine]]
name = "mini"
host = "me@mini.local"
"#;

fn allow(name: &str, workers: Option<u32>, folders: Option<&[&str]>) -> Pick {
    Pick::ComputerForWork { name: name.to_string(), workers, folders: folders.map(|list| list.iter().map(|folder| folder.to_string()).collect()) }
}

fn entry(name: &str, workers: u32, folders: &[&str]) -> (String, u32, Vec<String>) {
    (name.to_string(), workers, folders.iter().map(|folder| folder.to_string()).collect())
}

/// What the config makes of the file: the Computers that are listed, in the order of the file.
fn listed(text: &str) -> Vec<(String, u32, Vec<String>)> {
    let config = Config::parse(text).unwrap_or_else(|error| panic!("what is written reads back: {error}\n{text}"));
    config.orchestration.computers.into_iter().map(|one| (one.name, one.workers, one.folders)).collect()
}

/// The names of the Computers that the dispatch reads from the file and that may have at least one worker, in its order (an entry of 0 workers is read, and allows none).
fn allowed_names(text: &str) -> Vec<String> {
    allowances(&Config::parse(text).expect("the file reads")).into_iter().filter(|one| one.workers > 0).map(|one| one.name).collect()
}

#[test]
fn a_computer_that_is_allowed_is_listed_after_the_others_and_nothing_that_a_person_wrote_moves() {
    let after = apply(FILE, &allow("mini", Some(1), Some(&["/srv/mini"])).changes()).expect("a Computer is allowed");
    assert_eq!(
        listed(&after),
        [entry("studio", 2, &["/srv/app", "/srv/tools"]), entry("box", 0, &["~/work"]), entry("mini", 1, &["/srv/mini"])],
        "the new one is the last, and the order, the limits and the folders of the others are as they were: {after}"
    );
    for line in FILE.lines().filter(|line| !line.trim().is_empty()) {
        assert!(after.contains(line), "a line of the file is gone ({line}): {after}");
    }
    assert_eq!(allowed_names(&after), ["studio", "mini"], "a Computer that was taken back (0 workers) is listed and is not allowed");
}

#[test]
fn a_change_of_one_entry_writes_the_keys_it_is_given_and_finds_the_entry_as_the_reader_does() {
    // The name is found in whatever case and with blanks round it, so no second entry is made for it.
    let taken_back = apply(FILE, &allow(" STUDIO ", Some(0), None).changes()).expect("the entry is found");
    assert_eq!(listed(&taken_back), [entry("studio", 0, &["/srv/app", "/srv/tools"]), entry("box", 0, &["~/work"])], "{taken_back}");
    assert_eq!(taken_back.matches("[[orchestration.computer]]").count(), 2, "{taken_back}");
    assert!(taken_back.contains("note = \"for the build\""), "a key of the entry that is not given stays: {taken_back}");
    // Only the folders are given: the limit and the words after the name are not touched.
    let more = apply(FILE, &allow("box", None, Some(&["~/work", "/srv/box"])).changes()).expect("the folders are written");
    assert_eq!(listed(&more)[1], entry("box", 0, &["~/work", "/srv/box"]), "{more}");
    assert!(more.contains("name = \"box\" # the big one"), "{more}");
    // Taken back and allowed again, it has what it had.
    let back_on = apply(&taken_back, &allow("studio", Some(2), None).changes()).expect("it is allowed again");
    assert_eq!(listed(&back_on), listed(FILE), "{back_on}");
    assert!(back_on.contains("workers = 2"), "{back_on}");
}

#[test]
fn a_computer_is_never_allowed_by_a_pick_that_leaves_the_workers_out() {
    // An entry that does not say how many reads as one, so a new entry is always written with a number.
    let after = apply(FILE, &allow("mini", None, Some(&["/srv/mini"])).changes()).expect("the folder is written");
    assert_eq!(listed(&after)[2], entry("mini", 0, &["/srv/mini"]), "{after}");
    assert_eq!(allowed_names(&after), ["studio"], "{after}");
    let bare = apply("remote_control = true\n", &allow("box", None, None).changes()).expect("an entry is made");
    assert_eq!(listed(&bare), [entry("box", 0, &[])], "{bare}");
    assert!(allowed_names(&bare).is_empty(), "{bare}");
    // Nothing is listed by a file that does not list anything: the empty list is none.
    assert!(listed("remote_control = true\n").is_empty());
    assert!(allowed_names(FILE).contains(&"studio".to_string()), "the file that lists one allows it");
}

#[test]
fn the_first_entry_needs_no_table_of_its_own_and_the_words_at_the_top_stay_there() {
    let first = apply("", &allow("box", Some(1), Some(&["~/app"])).changes()).expect("the first entry is written");
    assert!(first.starts_with("[[orchestration.computer]]\n"), "{first}");
    assert!(!first.contains("[orchestration]"), "no table is written for a list that stands under it: {first}");
    assert_eq!(listed(&first), [entry("box", 1, &["~/app"])]);
    let template = apply("# my settings\n\n# more words\n", &allow("box", Some(1), Some(&["~/app"])).changes()).expect("the template keeps its words");
    assert!(template.starts_with("# my settings\n"), "{template}");
    assert_eq!(listed(&template), [entry("box", 1, &["~/app"])], "{template}");
    // The master switch that is written after it stands in the table of its own, and the list is still read. It is written OFF, because on is what a file that says nothing reads as.
    let both = apply(&first, &Pick::AgentsMayStartAgents(false).changes()).expect("the switch is written");
    let config = Config::parse(&both).expect("the file reads");
    assert!(!config.orchestration.enabled && config.orchestration.computers.len() == 1, "{both}");
}

#[test]
fn forgetting_a_computer_takes_its_entry_with_it_and_one_that_is_added_under_its_name_is_not_allowed() {
    let gone = apply(FILE, &Pick::ForgetMachine("box".into()).changes()).expect("the computer is forgotten");
    assert_eq!(listed(&gone), [entry("studio", 2, &["/srv/app", "/srv/tools"])], "{gone}");
    let again = apply(&gone, &Pick::AddMachine { name: "box".into(), host: "me@other.example".into() }.changes()).expect("a computer is added");
    assert_eq!(allowed_names(&again), ["studio"], "a computer that is given the name of one that was removed is not allowed by what that one was: {again}");
    // The table that the person wrote with keys of its own stays when its last entry goes; a table that held only the list goes with it.
    let last = apply(&gone, &Pick::ForgetMachine("studio".into()).changes()).expect("the computer is forgotten");
    let config = Config::parse(&last).expect("the file reads");
    assert!(config.orchestration.computers.is_empty() && config.orchestration.enabled && config.orchestration.max_children == 3, "{last}");
    assert!(last.contains("[orchestration]") && !last.contains("[[orchestration.computer]]"), "{last}");
    let lone = apply("", &allow("box", Some(1), Some(&["~/app"])).changes()).expect("an entry is written");
    let none = apply(&lone, &Pick::ForgetMachine("box".into()).changes()).expect("the computer is forgotten");
    assert!(none.trim().is_empty(), "nothing is left of a list that held only it: {none:?}");
}

#[test]
fn a_rename_takes_the_entry_to_the_new_name_and_keeps_what_it_says() {
    let after = apply(FILE, &Pick::RenameMachine { from: "box".into(), to: "build box".into() }.changes()).expect("the computer is renamed");
    assert_eq!(listed(&after), [entry("studio", 2, &["/srv/app", "/srv/tools"]), entry("build box", 0, &["~/work"])], "{after}");
    assert!(after.contains("# the big one"), "{after}");
    assert_eq!(allowed_names(&after), ["studio"], "a Computer that was taken back is still taken back under its new name");
    // The name that is written in other letters, and with blanks, is the same Computer to the reader, and follows it.
    let loud = FILE.replace("name = \"box\" # the big one", "name = \" BOX \" # the big one");
    let moved = apply(&loud, &Pick::RenameMachine { from: "box".into(), to: "crate".into() }.changes()).expect("the computer is renamed");
    assert_eq!(listed(&moved)[1], entry("crate", 0, &["~/work"]), "{moved}");
}

#[test]
fn the_first_entry_of_a_name_is_the_one_that_is_written_as_it_is_the_one_that_is_read() {
    let twice = "[[orchestration.computer]]\nname = \"box\"\nworkers = 0\n\n[[orchestration.computer]]\nname = \"Box\"\nworkers = 5\n";
    let after = apply(twice, &allow("box", Some(1), None).changes()).expect("the first entry is written");
    assert_eq!(listed(&after), [entry("box", 1, &[]), entry("Box", 5, &[])], "{after}");
    assert_eq!(allowances(&Config::parse(&after).expect("the file reads")).iter().map(|one| one.workers).collect::<Vec<_>>(), [1]);
    let gone = apply(&after, &[Change::DropComputerForWork("BOX".into())]).expect("the entries are taken out");
    assert!(listed(&gone).is_empty(), "{gone}");
}

#[test]
fn a_file_that_writes_the_list_in_a_way_that_cannot_hold_an_entry_is_refused() {
    for (shape, text) in [
        ("an inline table", "orchestration = { enabled = true }\n"),
        ("dotted keys", "orchestration.enabled = true\n"),
        ("a list in a line", "[orchestration]\ncomputer = [{ name = \"box\", workers = 1 }]\n"),
        ("one table", "[orchestration.computer]\nname = \"box\"\n"),
    ] {
        let refused = apply(text, &allow("mini", Some(1), None).changes()).expect_err(shape);
        assert!(refused.contains("orchestration"), "{shape}: {refused}");
    }
    assert!(apply("", &allow("  ", Some(1), None).changes()).is_err(), "a Computer with no name is not listed");
}
