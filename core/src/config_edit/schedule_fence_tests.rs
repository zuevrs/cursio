//! A Save of an Automation that was opened on an entry is held to that entry at the write (`Change::UpdateScheduleFrom`): the file is asked in the turn of the write, whatever a window knows of it. What
//! another hand did to the entry (another agent or program, another folder, words, a time, what to do on an overlap, a name that is gone) is not written over and is told as where the entry stands; what
//! the form does not know (a switch, a limit, a zone, a comment, the place of the entry in the file, the letters of its name) is no business of a Save. Nothing here starts an agent or runs a schedule.

use super::*;
use crate::testkit::scratch::fresh;

const FILE: &str = "# my automations\n\n[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\nagent = \"claude\"\nprompt = \"Check the build\"\nproject = \"~/app\"\n\n[[schedule]]\nname = \"weekly\"\nwhen = \"every 7d\"\ncommand = \"make\"\n";

/// The same two Automations, the other way round.
const REORDERED: &str = "# my automations\n\n[[schedule]]\nname = \"weekly\"\nwhen = \"every 7d\"\ncommand = \"make\"\n\n[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\nagent = \"claude\"\nprompt = \"Check the build\"\nproject = \"~/app\"\n";

/// The file as another hand leaves it: `from` of `FILE` said as `to`.
fn edited(from: &str, to: &str) -> String {
    assert!(FILE.contains(from), "{from:?} is in the file");
    FILE.replacen(from, to, 1)
}

/// The entry that the reader takes under `name` from `text`.
fn entry(text: &str, name: &str) -> config::ScheduleConfig {
    Config::parse(text).expect("the file reads").schedules.list.into_iter().find(|one| one.name == name).expect("the entry is there")
}

/// What the form of the entry `name` of `text` says once the person has made `change` in it.
fn typed(text: &str, name: &str, change: impl FnOnce(&mut ScheduleFields)) -> ScheduleFields {
    let mut fields = ScheduleFields::of_entry(&entry(text, name));
    change(&mut fields);
    fields
}

/// What a Save writes for `fields` from a form that was opened on the entry `name` of `opened`.
fn save_from(opened: &str, name: &str, fields: ScheduleFields) -> Vec<Change> {
    Pick::UpdateScheduleFrom { name: name.into(), was: ScheduleFields::of_entry(&entry(opened, name)), fields }.changes()
}

#[test]
fn a_save_of_an_entry_that_is_still_as_the_form_opened_on_it_writes_what_a_plain_change_writes() {
    let fields = typed(FILE, "nightly", |fields| fields.when = "daily 04:00".into());
    let held = apply(FILE, &save_from(FILE, "nightly", fields.clone())).expect("the entry is as it was, so the change is made");
    let plain = apply(FILE, &[Change::UpdateSchedule { name: "nightly".into(), fields }]).expect("a plain change is made");
    assert_eq!(held, plain, "a Save that is held to the entry writes the file that a plain change writes");
    assert!(held.contains("when = \"daily 04:00\"") && held.contains("# my automations"), "{held}");
    // The name is how the entry is found, not what it is held to: a Save that gives the entry another name is made.
    let renamed = typed(FILE, "nightly", |fields| fields.name = "nightly-ci".into());
    let after = apply(FILE, &save_from(FILE, "nightly", renamed)).expect("a new name is no change of the entry that was opened");
    assert!(after.contains("name = \"nightly-ci\"") && after.contains("name = \"weekly\""), "{after}");
}

#[test]
fn a_save_is_refused_where_the_file_now_asks_another_agent_or_starts_a_program_and_nothing_is_written() {
    let changes = save_from(FILE, "nightly", typed(FILE, "nightly", |fields| fields.when = "daily 04:00".into()));
    for (what, now) in [
        ("another agent", edited("agent = \"claude\"", "agent = \"codex\"")),
        ("a program in place of the agent", edited("agent = \"claude\"\nprompt = \"Check the build\"\n", "command = \"make test\"\n")),
    ] {
        let (made, told) = apply_telling(&now, &changes);
        assert!(made.is_err(), "{what}: nothing is written over an entry that was given to another: {made:?}");
        let told = told.unwrap_or_else(|| panic!("{what}: the refusal says where the entry stands"));
        let there = told.now.as_ref().unwrap_or_else(|| panic!("{what}: the entry is there"));
        assert_eq!(ScheduleFields::of_entry(there), ScheduleFields::of_entry(&entry(&now, "nightly")), "{what}: it stands as the reader takes it");
    }
}

#[test]
fn every_key_that_the_form_writes_holds_a_save_and_no_key_that_it_does_not_know_does() {
    let changes = save_from(FILE, "nightly", typed(FILE, "nightly", |fields| fields.about = Some("Builds the site".into())));
    let held = [
        ("the time", edited("when = \"daily 03:00\"", "when = \"daily 05:00\"")),
        ("the agent", edited("agent = \"claude\"", "agent = \"codex\"")),
        ("the words that the agent is asked", edited("prompt = \"Check the build\"", "prompt = \"Check the tests\"")),
        ("the folder", edited("project = \"~/app\"", "project = \"~/other\"")),
        ("what it is for", edited("project = \"~/app\"\n", "project = \"~/app\"\nabout = \"Says something else\"\n")),
        ("the check", edited("project = \"~/app\"\n", "project = \"~/app\"\nonly_if = \"git status --short\"\n")),
        ("what it does when a run is due while one goes on", edited("project = \"~/app\"\n", "project = \"~/app\"\non_overlap = \"queue\"\n")),
    ];
    for (what, now) in &held {
        let (made, told) = apply_telling(now, &changes);
        assert!(made.is_err() && told.is_some(), "{what} was changed, so a Save of the form that stood on the old entry writes nothing: {made:?}");
    }
    let free = [
        ("the switch, the limit and the zone", edited("project = \"~/app\"\n", "project = \"~/app\"\nenabled = false\nmax_minutes = 5\ntz = \"UTC\"\n")),
        ("a comment over it", edited("[[schedule]]\nname = \"nightly\"", "# the one that runs at night\n[[schedule]]\nname = \"nightly\"")),
        ("the place of the entry in the file", REORDERED.to_string()),
        ("the letters of its name", edited("name = \"nightly\"", "name = \"Nightly\"")),
        ("the spaces around a word", edited("agent = \"claude\"", "agent = \" claude \"")),
        ("a skip that is written out", edited("project = \"~/app\"\n", "project = \"~/app\"\non_overlap = \"skip\"\n")),
    ];
    for (what, now) in &free {
        let after = apply(now, &changes).unwrap_or_else(|said| panic!("{what} is no business of a Save, which was refused: {said}"));
        assert!(after.contains("Builds the site"), "{what}: the change was written: {after}");
    }
    // What was left to the file stays as the other hand left it, and so does the order.
    let kept = apply(&free[0].1, &changes).unwrap();
    assert!(kept.contains("enabled = false") && kept.contains("max_minutes = 5") && kept.contains("tz = \"UTC\""), "{kept}");
    let reordered = apply(REORDERED, &changes).unwrap();
    assert!(reordered.find("name = \"weekly\"") < reordered.find("name = \"nightly\""), "the entries are still in the order that the file had them: {reordered}");
}

#[test]
fn an_entry_that_is_gone_or_has_another_name_is_refused_and_told_as_gone() {
    let changes = save_from(FILE, "nightly", typed(FILE, "nightly", |fields| fields.when = "daily 04:00".into()));
    let nightly = "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\nagent = \"claude\"\nprompt = \"Check the build\"\nproject = \"~/app\"\n\n";
    for (what, now) in [
        ("taken out", FILE.replace(nightly, "")),
        ("called another name", edited("name = \"nightly\"", "name = \"nightly-2\"")),
        ("the last one taken out", "theme = \"light\"\n".to_string()),
    ] {
        let (made, told) = apply_telling(&now, &changes);
        assert!(made.is_err(), "{what}: nothing is written for an entry that is not there: {made:?}");
        assert_eq!(told, Some(Moved { now: None }), "{what}");
    }
}

#[test]
fn an_entry_that_nobody_changed_is_never_refused_however_its_keys_are_written() {
    let odd = [
        ("spaces around the words", "[[schedule]]\nname = \" nightly \"\nwhen = \"daily 03:00\"\nagent = \" claude \"\nprompt = \"  Check the build \"\nproject = \" ~/app\"\n".to_string()),
        ("keys that say nothing", "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nagent = \"  \"\nprompt = \"\"\nabout = \" \"\nonly_if = \"\"\n".to_string()),
        ("a name with a space", "[[schedule]]\nname = \"my job\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n".to_string()),
        ("an overlap that waits", "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\non_overlap = \"queue\"\n".to_string()),
        ("words over more than one line", "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\nagent = \"claude\"\nprompt = \"\"\"\nCheck the build.\nThen the tests.\n\"\"\"\n".to_string()),
        ("a file with CRLF line ends", FILE.replace('\n', "\r\n")),
    ];
    for (what, text) in &odd {
        let read = Config::parse(text).unwrap_or_else(|why| panic!("{what}: the file reads: {why:?}"));
        let one = read.schedules.list.first().unwrap_or_else(|| panic!("{what}: the reader keeps the entry")).clone();
        // What the table of the file says is what the reader takes from it, which is what a form opened on the entry stands on.
        let doc: DocumentMut = text.replace("\r\n", "\n").parse().unwrap_or_else(|why| panic!("{what}: the editor reads the file: {why:?}"));
        let table = doc.as_table().get("schedule").and_then(Item::as_array_of_tables).and_then(|tables| tables.iter().next()).expect("the table is there");
        assert_eq!(fields_in(table), ScheduleFields::of_entry(&one), "{what}: the two ways of reading the entry agree");
        // So a form that says what the entry says is not refused by it.
        let was = ScheduleFields::of_entry(&one);
        let changes = vec![Change::UpdateScheduleFrom { name: one.name.clone(), was: was.clone(), fields: was }];
        let (made, told) = apply_telling(text, &changes);
        assert!(made.is_ok() && told.is_none(), "{what}: an entry that nobody changed is written: {made:?}");
    }
}

#[test]
fn a_write_that_finds_the_entry_moved_leaves_the_file_as_the_other_hand_left_it_and_tells_where_it_stands() {
    let dir = fresh("schedule-fence-file");
    // The file of the test is not the one that a server reads, so no mark of a switch is made.
    let (file, server_reads) = (dir.join("config.toml"), dir.join("server.toml"));
    std::fs::write(&file, FILE).unwrap();
    // The form is opened on the entry as the file has it. Then another hand gives the entry to another agent, and Save comes before any window has read the file again.
    let changes = save_from(FILE, "nightly", typed(FILE, "nightly", |fields| fields.when = "daily 04:00".into()));
    let theirs = edited("agent = \"claude\"", "agent = \"codex\"");
    std::fs::write(&file, &theirs).unwrap();
    let refused = save_marking_telling(&file, &changes, &server_reads).expect_err("the entry is not what the form opened on");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), theirs, "the file is as the other hand left it");
    assert!(refused.words.contains("nightly"), "the words name the entry: {}", refused.words);
    let now = refused.moved.expect("it says where the entry stands").now.expect("the entry is there");
    assert_eq!(now.agent.as_deref(), Some("codex"));
    // The plain way to say it as a text does not tell more than the words.
    assert_eq!(save_marking(&file, &changes, &server_reads).unwrap_err(), refused.words);

    // The form that was brought up to date on it saves again, held to what it was told: the person's time is written, with the agent that the other hand chose.
    let mut again = ScheduleFields::of_entry(&now);
    again.when = "daily 04:00".into();
    let held = vec![Change::UpdateScheduleFrom { name: "nightly".into(), was: ScheduleFields::of_entry(&now), fields: again }];
    let wrote = save_marking_telling(&file, &held, &server_reads).expect("the entry is as it was told, so the change is written");
    assert!(matches!(wrote, Wrote::Changed { .. }), "{wrote:?}");
    let after = std::fs::read_to_string(&file).unwrap();
    assert!(after.contains("agent = \"codex\"") && after.contains("when = \"daily 04:00\"") && after.contains("# my automations"), "{after}");
}

#[test]
fn a_save_of_an_entry_that_is_not_in_the_file_makes_no_new_one_and_leaves_the_file_as_it_is() {
    let dir = fresh("schedule-fence-gone");
    let (file, server_reads) = (dir.join("config.toml"), dir.join("server.toml"));
    std::fs::write(&file, "theme = \"light\"\n").unwrap();
    let changes = save_from(FILE, "nightly", typed(FILE, "nightly", |fields| fields.when = "daily 04:00".into()));
    let refused = save_marking_telling(&file, &changes, &server_reads).expect_err("there is no such entry any more");
    assert_eq!(refused.moved, Some(Moved { now: None }));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "theme = \"light\"\n", "nothing was made of it");
}
