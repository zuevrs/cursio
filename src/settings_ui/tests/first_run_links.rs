//! Set up where the account may not make a symbolic link, and a Set up that fails half-way (`x1` of build202): the first run of a Windows
//! account without Developer Mode wrote `hooks.json` and an empty `skills` folder and then said it could not link the skill, and left the
//! agent set up by half. The skill is now linked by what the account may make (`os_fs::link_folder`, a junction or a copy of the folder), the
//! hooks are put in only when it is in, and a Set up that fails takes back what it wrote and says one plain line. Every test is in a home of
//! its own (`Places::under`); none reads or writes a profile.

use super::*;
use crate::library::Agent as Who;
use crate::testkit::scratch::Scratch;
use agents_page::{Before, Places, can_of};
use welcome::Standing;

/// The agents that read a skill, that are set up by `change`.
fn with_skills() -> Vec<welcome::Agent> {
    welcome::Agent::all().iter().copied().filter(|agent| can_of(*agent).skill).collect()
}

/// A home of a test's own, with the library's skill made in it.
fn world(name: &str) -> (Scratch, Places) {
    let root = Scratch::new(name);
    root.create();
    let places = Places::under(root.path());
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    (root, places)
}

fn skill_dir(places: &Places, agent: welcome::Agent) -> std::path::PathBuf {
    places.folders.skills_dir(Who::try_from(crate::vendors::VendorId::from(agent)).unwrap()).unwrap()
}

fn agent_folder(places: &Places, agent: welcome::Agent) -> std::path::PathBuf {
    places.folders.folder(Who::try_from(crate::vendors::VendorId::from(agent)).unwrap()).to_path_buf()
}

fn no_hooks(places: &Places, agent: welcome::Agent) -> bool {
    matches!(places.look(agent).hooks, None | Some(Standing::Open | Standing::Absent))
}

#[test]
fn set_up_leaves_the_skill_in_every_agent_by_whatever_link_the_account_may_make_and_take_out_takes_it_away() {
    for agent in with_skills() {
        let (_root, places) = world(&format!("first-run-{}", agent.word()));
        assert!(agents_page::change(&places, agent, false).is_empty(), "{}: set up with no right to make a symbolic link", agent.title());
        assert_eq!(places.look(agent).skill, Some(crate::library::State::Installed), "{}", agent.title());
        let skill = skill_dir(&places, agent).join("cursio");
        assert!(skill.join("SKILL.md").is_file(), "{}: the agent reads the skill at {}", agent.title(), skill.display());

        assert!(agents_page::change(&places, agent, true).is_empty(), "{}: taken out again", agent.title());
        assert!(std::fs::symlink_metadata(&skill).is_err(), "{}: the link, the junction or the copy is gone", agent.title());
        assert!(places.library.skill_dir("cursio").join("SKILL.md").is_file(), "{}: and the library's skill is as it was", agent.title());
    }
}

#[test]
fn a_set_up_that_fails_on_the_skill_writes_no_hooks_for_any_agent_and_says_one_plain_line_last() {
    for agent in with_skills() {
        let (_root, places) = world(&format!("first-run-fails-{}", agent.word()));
        // A file where the folder of skills must be: nothing can be linked or copied into it, on any system.
        let folder = agent_folder(&places, agent);
        std::fs::create_dir_all(&folder).unwrap();
        let blocker = skill_dir(&places, agent);
        std::fs::create_dir_all(blocker.parent().unwrap()).unwrap();
        std::fs::write(&blocker, "the person's own file").unwrap();

        let trouble = agents_page::change(&places, agent, false);
        let title = agent.title();
        assert!(trouble.len() >= 2, "{title}: {trouble:?}");
        assert!(trouble[0].starts_with(&format!("{title}: ")) && trouble[0].contains("cursio"), "{title}: the cause comes first: {trouble:?}");
        assert_eq!(trouble.last().unwrap(), &format!("{title} was left as it was before this try"), "{title}: one plain line, last");
        assert!(no_hooks(&places, agent), "{title}: no hooks were written beside a skill that could not be put in: {:?}", places.look(agent));
        assert_eq!(std::fs::read_to_string(&blocker).unwrap(), "the person's own file", "{title}: the person's file is as it was");
    }
}

#[test]
fn what_the_first_run_shows_of_a_failed_set_up_is_the_cause_and_not_the_plain_line() {
    let (_root, places) = world("first-run-why");
    let folder = agent_folder(&places, welcome::Agent::Cursor);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(skill_dir(&places, welcome::Agent::Cursor), "x").unwrap();
    let lines = agents_page::change(&places, welcome::Agent::Cursor, false);
    assert!(!lines.is_empty());
    assert!(!lines[0].contains("left as it was"), "the line that the first run reads for the cause is the cause: {lines:?}");
    let said = agents_page::failed_lines(welcome::Agent::Cursor, false, lines);
    assert_eq!(said.first().map(String::as_str), Some("Cursio could not be set up for Cursor Agent"));
    assert_eq!(said.last().map(String::as_str), Some("Cursor Agent was left as it was before this try"));
}

#[test]
fn a_set_up_that_fails_on_the_hooks_takes_the_skill_that_it_put_in_back_and_leaves_the_persons_settings() {
    for (agent, file) in [(welcome::Agent::Cursor, "hooks.json"), (welcome::Agent::Claude, "settings.json")] {
        let (_root, places) = world(&format!("first-run-hooks-{}", agent.word()));
        let folder = agent_folder(&places, agent);
        std::fs::create_dir_all(&folder).unwrap();
        // Settings that are not JSON: the hooks are not written into what cannot be read, and the person's words stay.
        std::fs::write(folder.join(file), "{ not json, but the person's own").unwrap();

        let trouble = agents_page::change(&places, agent, false);
        let title = agent.title();
        assert!(trouble.len() >= 2, "{title}: {trouble:?}");
        assert_eq!(trouble.last().unwrap(), &format!("{title} was left as it was before this try"), "{title}: {trouble:?}");
        assert_eq!(std::fs::read_to_string(folder.join(file)).unwrap(), "{ not json, but the person's own", "{title}: the settings are as they were");
        assert!(std::fs::symlink_metadata(skill_dir(&places, agent).join("cursio")).is_err(), "{title}: the skill that this run put in is taken away");
        assert!(!skill_dir(&places, agent).exists(), "{title}: and the folder of skills that this run made, as it is empty");
        assert!(folder.is_dir(), "{title}: the folder that the person's settings are in stays");
    }
}

#[test]
fn a_folder_that_a_failed_set_up_made_is_taken_away_and_one_that_was_there_is_not() {
    let (root, places) = world("first-run-folders");
    // The library's skill cannot be made: a file stands where its folder would be.
    std::fs::remove_dir_all(places.library.skill_dir("cursio")).unwrap();
    let skills = places.library.skill_dir("cursio").parent().unwrap().to_path_buf();
    std::fs::remove_dir_all(&skills).unwrap();
    std::fs::write(&skills, "a file").unwrap();
    let folder = agent_folder(&places, welcome::Agent::Cursor);
    assert!(!folder.exists());
    let trouble = agents_page::change(&places, welcome::Agent::Cursor, false);
    assert!(trouble.len() >= 2, "{trouble:?}");
    assert!(!folder.exists(), "Set up made the folder of the agent, and a Set up that failed takes it away again");

    // Where the agent's folder was there before, it is the person's and stays, with what is in it.
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("mine.txt"), "mine").unwrap();
    let trouble = agents_page::change(&places, welcome::Agent::Cursor, false);
    assert!(trouble.len() >= 2, "{trouble:?}");
    assert_eq!(std::fs::read_to_string(folder.join("mine.txt")).unwrap(), "mine");
    assert!(!folder.join("skills").exists() && !folder.join("hooks.json").exists());
    drop(root);
}

#[test]
fn what_a_run_wrote_is_taken_back_and_the_hooks_file_only_when_the_run_made_it() {
    // The run made the file of the hooks, the skill and both folders: all of it goes.
    let (_root, places) = world("first-run-back-made");
    let agent = welcome::Agent::Cursor;
    let folder = agent_folder(&places, agent);
    let before = Before::of(&places, agent);
    std::fs::create_dir_all(&folder).unwrap();
    let lines = teach_page::teach_apply(&places.library, &places.folders, false, &[Who::Cursor]);
    assert!(lines.iter().all(|(_, bad)| !*bad), "{lines:?}");
    assert!(folder.join("hooks.json").is_file() && skill_dir(&places, agent).join("cursio").join("SKILL.md").is_file());
    assert_eq!(before.take_back(&places), "Cursor Agent was left as it was before this try");
    assert!(!folder.exists(), "the file of the hooks that the run made, the skill and the folders are gone");
    assert!(places.library.skill_dir("cursio").join("SKILL.md").is_file(), "and the library's skill is as it was");

    // The file of the hooks was there with the person's own hook in it: Cursio's entries go, the file and the person's hook stay.
    let (_root, places) = world("first-run-back-theirs");
    let folder = agent_folder(&places, agent);
    std::fs::create_dir_all(&folder).unwrap();
    let mine = r#"{"version":1,"hooks":{"stop":[{"command":"echo mine"}]}}"#;
    std::fs::write(folder.join("hooks.json"), mine).unwrap();
    let before = Before::of(&places, agent);
    let lines = teach_page::teach_apply(&places.library, &places.folders, false, &[Who::Cursor]);
    assert!(lines.iter().all(|(_, bad)| !*bad), "{lines:?}");
    assert!(std::fs::read_to_string(folder.join("hooks.json")).unwrap().contains("CURSIO_BIN"));
    before.take_back(&places);
    let kept = std::fs::read_to_string(folder.join("hooks.json")).unwrap();
    assert!(kept.contains("echo mine") && !kept.contains("CURSIO_BIN"), "{kept}");
    assert!(no_hooks(&places, agent) && !skill_dir(&places, agent).exists());
}
