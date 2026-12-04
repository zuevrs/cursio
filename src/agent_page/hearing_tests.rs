//! How Cursio hears an agent, said once (`hearing`): through the person's own settings, through the settings file of the project, through its local file, or not at all. The head of the page and the line
//! of hooks read that one fact, which two readings of the person's own file alone did not give them: the head said `Cursio cannot hear it yet` of an agent whose hooks stood in the project's file.

use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::testkit::vendors::claude::claude_add;
use crate::welcome::Standing;

/// The settings of Claude Code with all of Cursio's hooks in them, as `Set up` writes them.
fn cursio_hooks() -> String {
    claude_add(None).unwrap().unwrap().0
}

/// A settings file with a hook of the person's own, which is no hook of Cursio's.
const THEIRS: &str = r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]}}"#;

fn heard(user: Standing, project: bool, local: bool) -> Hearing {
    hearing::hearing(&user, hearing::Beside { project, local })
}

#[test]
fn an_agent_is_heard_through_the_persons_settings_or_the_project_or_its_local_file_or_not_at_all() {
    assert_eq!(heard(Standing::Done, false, false), Hearing::User, "the person's own settings have the hooks");
    assert_eq!(heard(Standing::Open, true, false), Hearing::Project, "the person's own have none and the file of the project has them");
    assert_eq!(heard(Standing::Open, false, true), Hearing::Local, "the local file of the project has them and no other does");
    assert_eq!(heard(Standing::Open, false, false), Hearing::Not, "no file has them");
}

#[test]
fn the_persons_own_file_is_asked_first_and_the_project_before_its_local_file() {
    assert_eq!(heard(Standing::Done, true, true), Hearing::User, "the person's own file has them, wherever else they are");
    assert_eq!(heard(Standing::Open, true, true), Hearing::Project, "the project's file before its local one");
    for in_part in [Standing::Some(2, 7), Standing::Old, Standing::Itself] {
        assert_eq!(heard(in_part.clone(), false, false), Hearing::User, "{in_part:?}: some of the hooks, an older extension and an agent that tells Cursio itself are heard");
    }
}

#[test]
fn hooks_that_are_not_trusted_a_file_that_cannot_be_read_and_an_agent_that_is_not_here_are_not_heard() {
    for silent in [Standing::Untrusted, Standing::Trouble("settings.json is not valid JSON".into()), Standing::Absent] {
        assert_eq!(heard(silent.clone(), false, false), Hearing::Not, "{silent:?}");
    }
}

#[test]
fn a_standing_is_changed_only_where_the_hooks_are_in_a_file_of_the_project_and_none_in_the_persons_own() {
    assert_eq!(hearing::standing(Standing::Open, Hearing::Project), Standing::Done);
    assert_eq!(hearing::standing(Standing::Open, Hearing::Local), Standing::Done);
    assert_eq!(hearing::standing(Standing::Open, Hearing::Not), Standing::Open, "heard through no file: the hooks are not in");
    assert_eq!(hearing::standing(Standing::Some(2, 7), Hearing::User), Standing::Some(2, 7), "the person's own file says how many");
    assert_eq!(hearing::standing(Standing::Untrusted, Hearing::Not), Standing::Untrusted);
    assert_eq!(hearing::standing(Standing::Trouble("not JSON".into()), Hearing::Project), Standing::Trouble("not JSON".into()), "a file that cannot be read stays the fault of that file");
}

#[test]
fn only_a_hook_of_cursios_own_in_a_file_of_the_project_is_heard() {
    let home = TestHome::new("hearing-files");
    let (card, project) = (VendorId::Claude.spec(), home.project());
    assert_eq!(hearing::beside(card, &project), hearing::Beside::default(), "a project with no settings file");
    home.write("project/.claude/settings.json", THEIRS);
    assert_eq!(hearing::beside(card, &project), hearing::Beside::default(), "a hook of the person's own is no hook of Cursio's");
    home.write("project/.claude/settings.json", "{ not json");
    assert_eq!(hearing::beside(card, &project), hearing::Beside::default(), "a file that is no JSON has none");
    home.write("project/.claude/settings.json", &cursio_hooks());
    assert_eq!(hearing::beside(card, &project), hearing::Beside { project: true, local: false }, "the settings file of the project");
    home.write("project/.claude/settings.json", THEIRS);
    home.write("project/.claude/settings.local.json", &cursio_hooks());
    assert_eq!(hearing::beside(card, &project), hearing::Beside { project: false, local: true }, "its local file");
    home.write("project/.claude/settings.json", &cursio_hooks());
    assert_eq!(hearing::beside(card, &project), hearing::Beside { project: true, local: true }, "both");
}

#[test]
fn the_files_of_another_agent_are_read_as_its_card_names_them() {
    let home = TestHome::new("hearing-cursor");
    let hook = r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook cursor"#;
    home.write("project/.cursor/hooks.json", &serde_json::json!({"version": 1, "hooks": {"stop": [{"command": hook}]}}).to_string());
    assert_eq!(hearing::beside(VendorId::Cursor.spec(), &home.project()), hearing::Beside { project: true, local: false }, "a flat file of Cursor Agent's");
    assert_eq!(hearing::beside(VendorId::Claude.spec(), &home.project()), hearing::Beside::default(), "Claude Code does not read it");
    assert_eq!(hearing::beside(VendorId::Codex.spec(), &home.project()), hearing::Beside::default(), "an agent whose card names no file in a project has none");
}

#[test]
fn nothing_is_read_where_the_persons_own_settings_have_the_hooks_or_there_is_no_project() {
    let home = TestHome::new("hearing-asked-once");
    home.write("project/.claude/settings.json", &cursio_hooks());
    let card = VendorId::Claude.spec();
    assert_eq!(hearing::through(card, &Standing::Open, Some(&home.project())), Hearing::Project);
    assert_eq!(hearing::through(card, &Standing::Open, None), Hearing::Not, "no project: only the person's own file can say it");
    assert_eq!(hearing::through(card, &Standing::Done, Some(&home.project())), Hearing::User, "the person's own file decides while it has the hooks");
    assert_eq!(hearing::through(card, &Standing::Untrusted, Some(&home.project())), Hearing::Not, "a fault or a silence of the person's own file is not covered by another file");
}

/// What the page of Claude Code says of how it is heard, read from a home that has the hooks nowhere but where the test puts them.
fn page_of(home: &TestHome, user: Standing) -> Data {
    let source = Source::under(home.home(), &home.project());
    let found = Found { here: true, version: Some("2.1.310".into()), signed_in: Some(true), hooks: Some(user), ..Found::default() };
    Data::read(VendorId::Claude, &Known { state: State::Found, step_left: false, known_bad: false }, &found, &source)
}

#[test]
fn the_head_and_the_status_say_what_the_one_fact_says_for_each_of_the_four_ways() {
    let home = TestHome::new("hearing-page");
    // Heard through no file: the head says that Cursio cannot hear the agent yet, and the status is a fault.
    let nowhere = page_of(&home, Standing::Open);
    assert_eq!((nowhere.hearing, nowhere.status.hears, nowhere.status.fault), (Hearing::Not, Hears::Not, true), "{:?}", nowhere.status);
    // Through the project's file: nothing is wrong, and the head has nothing to say of it.
    home.write("project/.claude/settings.json", &cursio_hooks());
    let project = page_of(&home, Standing::Open);
    assert_eq!((project.hearing, project.status.hears, project.status.fault), (Hearing::Project, Hears::Other, false), "{:?}", project.status);
    // Through the local file alone.
    home.write("project/.claude/settings.json", THEIRS);
    home.write("project/.claude/settings.local.json", &cursio_hooks());
    let local = page_of(&home, Standing::Open);
    assert_eq!((local.hearing, local.status.hears, local.status.fault), (Hearing::Local, Hears::Other, false), "{:?}", local.status);
    // Through the person's own settings, which decide while they have the hooks.
    let own = page_of(&home, Standing::Done);
    assert_eq!((own.hearing, own.status.hears, own.status.fault), (Hearing::User, Hears::Other, false), "{:?}", own.status);
    // The words of the status are the same for the three that hear it: they are one fact.
    assert_eq!(project.status.words, local.status.words);
    assert_eq!(project.status.words, own.status.words);
    assert_ne!(project.status.words, nowhere.status.words);
}
