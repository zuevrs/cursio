//! A failed Set up takes back what IT made and looks at what is there now before it does (b4624). The file of the hooks that the run made is the run's only while
//! it holds nothing that anybody else put in it, and the copy that an edit keeps of it goes with it only then. A file that the agent or the person wrote into
//! since, or that was never the run's, stays, without Cursio's hooks, and the line `take_back` returns says that it was kept. Every test is in a home of its own
//! (`Places::under`); none reads or writes a profile.

use super::*;
use crate::testkit::scratch::Scratch;
use agents_page::{Before, Places, can_of};
use welcome::Standing;

/// A home of a test's own, with the library's skill made in it.
fn world(name: &str) -> (Scratch, Places) {
    let root = Scratch::new(name);
    root.create();
    let places = Places::under(root.path());
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    (root, places)
}

/// The agents whose hooks are a file of the agent's folder, that a Set up writes. An agent whose hooks this computer does not offer (Hermes Agent on Windows: its standing is a trouble, not none) has no
/// Set up that can fail here, so no run of it is taken back: the list is read from the computer, and a Mac, where every agent is offered, lists the same agents as before.
fn with_hooks_file() -> Vec<welcome::Agent> {
    let (_root, places) = world("take-back-others-list");
    welcome::Agent::all().iter().copied().filter(|agent| can_of(*agent).hooks && places.hooks_file(*agent).is_some() && no_hooks(&places, *agent)).collect()
}

fn no_hooks(places: &Places, agent: welcome::Agent) -> bool {
    matches!(places.look(agent).hooks, None | Some(Standing::Open | Standing::Absent))
}

/// What the line is when a run is taken back and nothing is left of it: the one that every test says it is not.
fn all_clear(agent: welcome::Agent) -> String {
    let (_root, places) = world("take-back-others-clear");
    Before::of(&places, agent).take_back(&places)
}

/// The text of a file of JSON with a key of somebody's own added to it, the way an agent that writes its settings would.
fn with_a_key_of_their_own(text: &str) -> Option<String> {
    let mut json: serde_json::Value = serde_json::from_str(text).ok()?;
    json.as_object_mut()?.insert("mine".into(), serde_json::Value::String("kept".into()));
    serde_json::to_string_pretty(&json).ok()
}

#[test]
fn only_the_empty_shell_that_the_edit_leaves_is_called_the_runs_own() {
    // What the edit that takes Cursio's hooks out leaves of a file that was all Cursio's, as each agent's own file shows it, and what is somebody's.
    for shell in ["", "\n", "{}", "{}\n", "{\n  \"version\": 1\n}\n", "{\"hooks\": {}}", "{\"hooks\": {\"Stop\": []}, \"version\": 1}"] {
        assert!(agents_page::left_by_the_edit(shell), "nothing of anybody's in {shell:?}");
    }
    for theirs in [
        "{\"mine\": \"kept\"}",
        "{\"version\": 1, \"model\": \"x\"}",
        "{\"hooks\": {\"Stop\": [{\"command\": \"mine\"}]}}",
        "{\"hooks\": {}, \"autoUpdates\": false}",
        "{\"flag\": true}",
        "{\"count\": 0}",
        "[]",
        "# a note of mine\n",
        "{\"half\": ",
    ] {
        assert!(!agents_page::left_by_the_edit(theirs), "something of somebody's in {theirs:?}");
    }
}

#[test]
fn a_hooks_file_that_the_run_made_and_nobody_touched_goes_for_every_agent_and_so_does_the_copy_that_the_edit_kept() {
    let mut tried = 0;
    for agent in with_hooks_file() {
        let (_root, places) = world(&format!("take-back-made-{}", agent.word()));
        let file = places.hooks_file(agent).unwrap();
        let before = Before::of(&places, agent);
        assert!(!file.exists(), "{}: no file at the start", agent.title());
        // An agent that has to make its own file first (Hermes, Devin) or keeps its hooks elsewhere than `hooks_file` says (Grok) makes none here: there is nothing of the run's to take back.
        if !agents_page::change_hooks_only(&places, agent).is_empty() || !file.is_file() {
            continue;
        }
        tried += 1;
        assert!(!no_hooks(&places, agent), "{}: the run's hooks are in", agent.title());
        let said = before.take_back(&places);
        assert!(!file.exists(), "{}: the file that the run made and nobody touched goes: {said}", agent.title());
        assert!(!crate::install::backup_path(&file).exists(), "{}: and the copy that the edit kept of it", agent.title());
        assert_eq!(said, all_clear(agent), "{}: and the line says that all of it is as it was", agent.title());
    }
    assert!(tried >= 4, "the agents whose Set up makes a file of hooks: {tried}");
}

#[test]
fn a_hooks_file_that_the_run_made_and_somebody_wrote_in_since_stays_without_cursios_hooks_and_the_line_says_so() {
    let mut tried = 0;
    for agent in with_hooks_file() {
        let (_root, places) = world(&format!("take-back-edited-{}", agent.word()));
        let file = places.hooks_file(agent).unwrap();
        let before = Before::of(&places, agent);
        if !agents_page::change_hooks_only(&places, agent).is_empty() || !file.is_file() {
            continue;
        }
        // The agent, or the person, writes a key of their own into the file after the run put its hooks there (a file that is not JSON is not one to add a key to).
        let Some(edited) = with_a_key_of_their_own(&std::fs::read_to_string(&file).unwrap()) else { continue };
        tried += 1;
        std::fs::write(&file, &edited).unwrap();
        let said = before.take_back(&places);
        let kept = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(kept.contains("\"mine\""), "{}: what was written since is still there: {kept:?}\n{said}", agent.title());
        assert!(no_hooks(&places, agent), "{}: and Cursio's hooks are out of the file: {kept:?}", agent.title());
        assert_ne!(said, all_clear(agent), "{}: the line does not say that all is as it was", agent.title());
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        assert!(said.contains(&name), "{}: it says which file was kept: {said}", agent.title());
    }
    assert!(tried >= 4, "the agents whose file of hooks takes a key of its own: {tried}");
}

#[test]
fn a_hooks_file_that_somebody_else_made_while_the_run_went_stays_and_nothing_is_said_of_it() {
    for agent in with_hooks_file() {
        let (_root, places) = world(&format!("take-back-theirs-{}", agent.word()));
        let file = places.hooks_file(agent).unwrap();
        let before = Before::of(&places, agent);
        // The agent makes its own file in its own folder after the start, and the run never writes its hooks into it.
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "{\"mine\": \"kept\"}").unwrap();
        let said = before.take_back(&places);
        assert_eq!(std::fs::read_to_string(&file).unwrap_or_default(), "{\"mine\": \"kept\"}", "{}: the file is as it was written", agent.title());
        assert_eq!(said, all_clear(agent), "{}: the run put nothing there, so there is nothing to say: {said}", agent.title());
    }
}
