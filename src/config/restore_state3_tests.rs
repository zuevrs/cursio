//! The third pass of `night_restore_old_state`, for `state.json`: the layouts of the builds since `restore_state2_tests::HISTORY` ended
//! (`73d0e275`, 2026-11-13), and what a layout of a newer build costs when one of the words it added cannot be read.
//!
//! `HISTORY` is one file for each commit that added a word to the layout since then, made by hand from the structs of that commit
//! (`git show COMMIT:src/config.rs`) and named by it: each is the one before it with what that commit added, which is what a build of that
//! commit writes for the same small session. A fixture is never edited to make a test pass: one that today's code cannot read is a defect
//! of the code.

use super::*;
use serde_json::{Value, json};

/// The files, oldest first, by the commit that added the word.
const HISTORY: &[(&str, &str)] = &[
    ("ed614095", include_str!("fixtures/state_ed614095.json")),
    ("0ef3638d", include_str!("fixtures/state_0ef3638d.json")),
    ("b95a3b04", include_str!("fixtures/state_b95a3b04.json")),
    ("aba2e5cd", include_str!("fixtures/state_aba2e5cd.json")),
    ("2f05185f", include_str!("fixtures/state_2f05185f.json")),
];

const APP: &str = "/Users/me/work/app";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-restore3-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `text` as the layout file of a folder of its own, loaded the way the window loads it: what came back, and the file's place.
fn load(name: &str, text: &str) -> (State, PathBuf) {
    let path = folder(name).join("state.json");
    std::fs::write(&path, text).unwrap();
    (State::load_from(&path), path)
}

fn newest() -> &'static str {
    HISTORY.last().unwrap().1
}

/// How many tabs the session of that commit has: the Browser is a tab of its own from the commit that added it.
fn tabs_of(commit: &str) -> usize {
    if matches!(commit, "ed614095" | "0ef3638d") { 2 } else { 3 }
}

/// What the word that a commit added says, as today's code must read it back.
fn expected(commit: &str, state: &State) {
    match commit {
        "ed614095" => assert_eq!(state.side_card, Some(SideCardState { dx: -48.0, dy: 16.0, width: Some(380.0), height: None })),
        "0ef3638d" => {
            let in_turn: Vec<(u32, bool)> = state.tabs[1].agents.iter().map(|(pane, agent)| (*pane, agent.in_turn)).collect();
            assert_eq!(in_turn, [(3, false), (4, true)]);
            assert!(!state.tabs[0].agents[&1].in_turn);
        }
        "b95a3b04" => {
            assert_eq!(state.browsers, [10]);
            assert_eq!(state.tabs[2].root, NodeState::Leaf { pane: 10, cwd: Some(APP.to_string()) });
        }
        // A layout that does not say `spoken` is a Thread that was spoken to: the one that says it did not is the one that is not gone back to.
        "aba2e5cd" => {
            let spoken: Vec<(u32, bool)> = state.tabs.iter().flat_map(|tab| tab.agents.iter().map(|(pane, agent)| (*pane, agent.spoken))).collect();
            assert_eq!(spoken, [(1, false), (3, true), (4, true)]);
            assert!(state.closed_tabs[0].silent);
        }
        "2f05185f" => assert_eq!(state.strip_scope, Some(PathBuf::from(APP))),
        other => panic!("the fixture of {other} has no word of what it must give back: add it"),
    }
}

#[test]
fn the_layout_of_every_build_since_the_second_pass_gives_its_tabs_back() {
    for (commit, text) in HISTORY {
        let (state, path) = load(&format!("history-{commit}"), text);
        let dir = path.parent().unwrap().to_path_buf();
        assert_eq!((state.tabs.len(), state.active, state.server_id), (tabs_of(commit), 1, 1_761_900_000), "{commit}: the tabs did not come back");
        assert!(!dir.join("state.json.bad").exists(), "{commit}: the file was kept as one that cannot be read");
        assert_eq!((state.version, state.restoring), (0, 0), "{commit}: a mark of the file stayed in what was read");
        let names: Vec<_> = state.tabs.iter().take(2).map(|tab| (tab.name.as_deref(), tab.pinned, tab.kept_with.as_deref())).collect();
        assert_eq!(names, [(Some("thread"), true, Some(APP)), (None, false, Some(APP))], "{commit}");
        // What the layouts before it said is said still.
        assert_eq!((state.parked.len(), state.locked.len(), state.viewed.len(), state.limit_waits.len(), state.muted.len()), (2, 1, 1, 1, 1), "{commit}");
        assert_eq!((state.project_agents.len(), state.project_colours.len(), state.closed_tabs.len()), (2, 2, 1), "{commit}");
        let second = &state.tabs[1];
        assert_eq!((second.floats.len(), second.panel.is_some(), second.agents[&3].picks.len(), second.managers.clone()), (1, true, 1, vec![3]), "{commit}");
        assert!(state.tabs[0].agents[&1].page, "{commit}: the page of the new tab");
        // What it added, and what each of the layouts before it added.
        let at = HISTORY.iter().position(|(name, _)| name == commit).unwrap();
        for (added, _) in &HISTORY[..=at] {
            expected(added, &state);
        }
        // What the next save writes is read again as the very same layout, and is not kept as unreadable either.
        state.save_to(&path).unwrap();
        assert_eq!(State::load_from(&path), state, "{commit}: a save and a load changed the layout");
        assert!(!dir.join("state.json.bad").exists(), "{commit}: the file of the next save was kept as one that cannot be read");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn every_word_of_the_newest_layout_is_written_again_by_the_next_save() {
    let (state, path) = load("history-again", newest());
    state.save_to(&path).unwrap();
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let said: Value = serde_json::from_str(newest()).unwrap();
    let missing: Vec<&String> = said
        .as_object()
        .unwrap()
        .iter()
        // `null` is a word that every build wrote for a choice that was never made, and `version` is the mark of the writer.
        .filter(|(key, value)| !value.is_null() && key.as_str() != "version" && !written.as_object().unwrap().contains_key(key.as_str()))
        .map(|(key, _)| key)
        .collect();
    assert!(missing.is_empty(), "a save dropped what the layout said: {missing:?}");
    // The words of a pane and of a closed tab that a flag that is false everywhere else leaves out: they are written where they are true,
    // and where they are the other way (`spoken`, which is true unless said).
    assert_eq!(written["tabs"][1]["agents"]["4"]["in_turn"], json!(true), "the cut turn is not written again");
    assert_eq!(written["tabs"][0]["agents"]["1"]["spoken"], json!(false), "the Thread that nobody spoke in is not written again");
    assert_eq!(written["closed_tabs"][0]["silent"], json!(true), "the closed Thread that nobody spoke in is not written again");
    assert!(written["tabs"][1]["agents"]["3"].get("spoken").is_none(), "a Thread that was spoken to has no word of it, as a layout before it has none");
    assert!(written["tabs"][1]["agents"]["3"].get("in_turn").is_none(), "a Thread at rest has no word of a turn");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

// ---- the other way: a newer build changed what one of the new words holds ----

/// What one word that a newer build changed costs: the edit of the JSON, and what is left of the newest fixture without it.
type Case = (&'static str, fn(&mut Value), fn(&mut State));

#[test]
fn a_new_word_that_this_build_cannot_read_costs_that_word_and_nothing_else_and_the_file_is_kept() {
    let cases: [Case; 6] = [
        ("side_card", |value| value["side_card"] = json!("big"), |state| state.side_card = None),
        ("side_card.dx", |value| value["side_card"]["dx"] = json!("far"), |state| state.side_card = None),
        ("browsers", |value| value["browsers"] = json!("ten"), |state| state.browsers.clear()),
        ("strip_scope", |value| value["strip_scope"] = json!(5), |state| state.strip_scope = None),
        // A closed tab is read entry by entry: the one whose `silent` is not read goes, and the others of the list stay.
        ("closed_tabs.silent", |value| value["closed_tabs"][0]["silent"] = json!("yes"), |state| state.closed_tabs.clear()),
        // A pane's agent is read entry by entry too, and costs the pane its agent and not its tab (`read_what_can_be_read`).
        ("agents.in_turn", |value| value["tabs"][1]["agents"]["4"]["in_turn"] = json!("yes"), |state| {
            state.tabs[1].agents.remove(&4);
        }),
    ];
    let (good, good_path) = load("future-good", newest());
    let _ = std::fs::remove_dir_all(good_path.parent().unwrap());
    for (what, spoil, cost) in cases {
        let mut value: Value = serde_json::from_str(newest()).unwrap();
        spoil(&mut value);
        let text = value.to_string();
        let (state, path) = load(&format!("future-{what}"), &text);
        let mut left = good.clone();
        cost(&mut left);
        assert_eq!(state, left, "{what}: it cost more than itself");
        // What this build could not read is beside the layout it writes next, not lost with it.
        assert_eq!(std::fs::read_to_string(path.with_file_name("state.json.bad")).unwrap_or_default(), text, "{what}: the file as it was is not kept");
        state.save_to(&path).unwrap();
        assert_eq!(State::load_from(&path), left, "{what}: the next save changed what was read");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}

#[test]
fn a_thread_that_says_nothing_of_having_been_spoken_to_was_spoken_to() {
    // The word is false only when the layout says so: a layout with no word and one that says true are a Thread that was spoken to, which is
    // what every layout from before the word says of each of its Threads (a word that cannot be read costs the pane its agent, above).
    let mut value: Value = serde_json::from_str(newest()).unwrap();
    value["tabs"][1]["agents"]["3"].as_object_mut().unwrap().remove("spoken");
    value["tabs"][1]["agents"]["4"]["spoken"] = json!(true);
    let (state, path) = load("spoken", &value.to_string());
    assert_eq!((state.tabs[1].agents[&3].spoken, state.tabs[1].agents[&4].spoken, state.tabs[0].agents[&1].spoken), (true, true, false));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn the_keys_of_a_newer_layout_are_in_the_file_the_next_save_writes_also_when_one_word_of_it_had_to_be_left_out() {
    let future = json!({ "every": 3, "style": ["soft", { "tint": 0.5 }] });
    for (what, spoil) in [("whole", false), ("with a word left out", true)] {
        let mut value: Value = serde_json::from_str(newest()).unwrap();
        value["future_rail_pulse"] = future.clone();
        if spoil {
            value["strip_scope"] = json!(5);
            value["tabs"][1]["agents"]["4"]["in_turn"] = json!("yes");
        }
        let (state, path) = load(&format!("future-keys-{spoil}"), &value.to_string());
        assert_eq!(state.tabs.len(), 3, "{what}: the tabs did not come back");
        assert_eq!(state.strip_scope.is_some(), !spoil, "{what}");
        state.save_to(&path).unwrap();
        let written: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(written["future_rail_pulse"], future, "{what}: the key of the newer build was taken out by the next save");
        // A window that reads what that save wrote and saves it again writes the key as well.
        State::load_from(&path).save_to(&path).unwrap();
        let again: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(again["future_rail_pulse"], future, "{what}: the key of the newer build was taken out by the save after");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
