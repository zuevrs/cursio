//! The fourth pass of `night_restore_old_state`, for `state.json`: the layouts of the builds since `restore_state3_tests::HISTORY` ended
//! (`2f05185f`, 2026-11-18), and what a layout of a newer build costs when one of the words it added cannot be read.
//!
//! `HISTORY` is one file for each commit that added a word to the layout since then, made by hand from the structs of that commit
//! (`git show COMMIT:src/config.rs`) and named by it: each is the one before it with what that commit added, which is what a build of that
//! commit writes for the same small session. A fixture is never edited to make a test pass: one that today's code cannot read is a defect
//! of the code.

use super::*;
use serde_json::{Value, json};

/// The files, oldest first, by the commit that added the word. The first is the newest of the third pass, which the later ones are made from.
const HISTORY: &[(&str, &str)] = &[
    ("2f05185f", include_str!("fixtures/state_2f05185f.json")),
    ("02fc9892", include_str!("fixtures/state_02fc9892.json")),
    ("f3cca5b6", include_str!("fixtures/state_f3cca5b6.json")),
    ("9b0458ab", include_str!("fixtures/state_9b0458ab.json")),
    ("2e581bd1", include_str!("fixtures/state_2e581bd1.json")),
    ("f20abfbb", include_str!("fixtures/state_f20abfbb.json")),
];

const DOCS: &str = "/Users/me/work/docs";
const APP: &str = "/Users/me/work/app";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-restore4-{name}-{}", std::process::id()));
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

/// Whether the layout of `commit` has the word that `added` brought: the one that added it and every one after it.
fn has(commit: &str, added: &str) -> bool {
    let place = |name: &str| HISTORY.iter().position(|(commit, _)| *commit == name).unwrap();
    place(commit) >= place(added)
}

/// What the word that a commit added says, as today's code must read it back.
fn expected(commit: &str, state: &State) {
    match commit {
        "2f05185f" => assert_eq!(state.strip_scope, Some(PathBuf::from(APP))),
        "02fc9892" => {
            assert_eq!(state.list_tabs.iter().map(|tab| tab.panes.clone()).collect::<Vec<_>>(), [vec![1], vec![3, 4], vec![10]]);
            assert_eq!(state.list_tabs.iter().map(|tab| tab.section.as_deref()).collect::<Vec<_>>(), [Some("Reviews"), None, None]);
            assert_eq!(state.list_tabs.iter().map(|tab| tab.opened).collect::<Vec<_>>(), [Some(1_761_900_000), Some(1_761_900_100), None]);
            assert_eq!(state.list_sections, ["Reviews", "Later"]);
        }
        "f3cca5b6" => {
            let groups = &state.session_groups;
            assert_eq!((groups.by.as_str(), groups.by_hand), ("project", true));
            assert_eq!(groups.order.keys().collect::<Vec<_>>(), ["project"]);
            assert_eq!(groups.order["project"], [DOCS, APP]);
            assert_eq!(groups.collapsed, [DOCS]);
        }
        "9b0458ab" => assert_eq!(state.session_groups.show, Some(vec!["folder".to_string(), "branch".to_string()])),
        "2e581bd1" => assert_eq!(state.pane_names.iter().map(|(pane, name)| (*pane, name.as_str())).collect::<Vec<_>>(), [(1, "main"), (4, "notes")]),
        "f20abfbb" => assert_eq!(state.closed_tabs[0].section.as_deref(), Some("Reviews")),
        other => panic!("the fixture of {other} has no word of what it must give back: add it"),
    }
}

#[test]
fn the_layout_of_every_build_since_the_third_pass_gives_its_tabs_back() {
    for (commit, text) in HISTORY {
        let (state, path) = load(&format!("history-{commit}"), text);
        let dir = path.parent().unwrap().to_path_buf();
        assert_eq!((state.tabs.len(), state.active, state.server_id), (3, 1, 1_761_900_000), "{commit}: the tabs did not come back");
        assert!(!dir.join("state.json.bad").exists(), "{commit}: the file was kept as one that cannot be read");
        assert_eq!((state.version, state.restoring), (0, 0), "{commit}: a mark of the file stayed in what was read");
        let names: Vec<_> = state.tabs.iter().take(2).map(|tab| (tab.name.as_deref(), tab.pinned, tab.kept_with.as_deref())).collect();
        assert_eq!(names, [(Some("thread"), true, Some(APP)), (None, false, Some(APP))], "{commit}");
        // What the layouts before it said is said still.
        assert_eq!((state.parked.len(), state.locked.len(), state.viewed.len(), state.limit_waits.len(), state.muted.len()), (2, 1, 1, 1, 1), "{commit}");
        assert_eq!((state.project_agents.len(), state.project_colours.len(), state.closed_tabs.len(), state.browsers.clone()), (2, 2, 1, vec![10]), "{commit}");
        assert_eq!(state.strip_scope, Some(PathBuf::from(APP)), "{commit}");
        let second = &state.tabs[1];
        assert_eq!((second.floats.len(), second.panel.is_some(), second.agents[&3].picks.len(), second.managers.clone()), (1, true, 1, vec![3]), "{commit}");
        assert!(state.tabs[0].agents[&1].page && !state.tabs[0].agents[&1].spoken && second.agents[&4].in_turn, "{commit}: the words of the panes");
        // What each of the layouts up to it added, and the words that it was written before are the ones that it does not have.
        let at = HISTORY.iter().position(|(name, _)| name == commit).unwrap();
        for (added, _) in &HISTORY[..=at] {
            expected(added, &state);
        }
        assert_eq!(!state.list_tabs.is_empty() && !state.list_sections.is_empty(), has(commit, "02fc9892"), "{commit}: the list of tabs");
        assert_eq!(!state.session_groups.is_default(), has(commit, "f3cca5b6"), "{commit}: the groups");
        assert_eq!(state.session_groups.show.is_some(), has(commit, "9b0458ab"), "{commit}: what the rows show");
        assert_eq!(!state.pane_names.is_empty(), has(commit, "2e581bd1"), "{commit}: the names of panes");
        assert_eq!(state.closed_tabs[0].section.is_some(), has(commit, "f20abfbb"), "{commit}: the section of a closed tab");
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
    // What the words say, and not only that they are there: the same JSON, but for the keys that a build writes differently (a number that was written as `1.0`).
    for key in ["list_tabs", "list_sections", "session_groups", "pane_names"] {
        assert_eq!(written[key], said[key], "{key}: a save wrote it another way");
    }
    assert_eq!(written["closed_tabs"][0]["section"], json!("Reviews"), "the section of the closed tab is not written again");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

// ---- the other way: a newer build changed what one of the new words holds ----

/// What one word that a newer build changed costs: the edit of the JSON, and what is left of the newest fixture without it.
type Case = (&'static str, fn(&mut Value), fn(&mut State));

#[test]
fn a_new_word_that_this_build_cannot_read_costs_that_word_and_nothing_else_and_the_file_is_kept() {
    let cases: [Case; 11] = [
        // What is at the key and is no list is judged as a whole, and the lists of the tabs and the sections of the list at the side are read entry by entry (`read_what_can_be_read`).
        ("list_tabs", |value| value["list_tabs"] = json!("none"), |state| state.list_tabs.clear()),
        ("list_tabs.panes", |value| value["list_tabs"][0]["panes"] = json!("one"), |state| {
            state.list_tabs.remove(0);
        }),
        ("list_tabs.opened", |value| value["list_tabs"][1]["opened"] = json!("yesterday"), |state| {
            state.list_tabs.remove(1);
        }),
        ("list_sections", |value| value["list_sections"] = json!({ "Reviews": 1 }), |state| state.list_sections.clear()),
        ("list_sections.entry", |value| value["list_sections"] = json!(["Reviews", 5, "Later"]), |_| {}),
        ("session_groups", |value| value["session_groups"] = json!("by project"), |state| state.session_groups = SessionGroups::default()),
        ("session_groups.order", |value| value["session_groups"]["order"]["project"] = json!("docs"), |state| state.session_groups = SessionGroups::default()),
        ("session_groups.show", |value| value["session_groups"]["show"] = json!([1, 2]), |state| state.session_groups = SessionGroups::default()),
        ("pane_names", |value| value["pane_names"] = json!(["main"]), |state| state.pane_names.clear()),
        ("pane_names.number", |value| value["pane_names"] = json!({ "main": "x" }), |state| state.pane_names.clear()),
        // A closed tab is read entry by entry: the one whose `section` is not read goes, and the others of the list stay.
        ("closed_tabs.section", |value| value["closed_tabs"][0]["section"] = json!(5), |state| state.closed_tabs.clear()),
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
        assert_eq!(state.tabs.len(), 3, "{what}: the tabs did not come back");
        // What this build could not read is beside the layout it writes next, not lost with it.
        assert_eq!(std::fs::read_to_string(path.with_file_name("state.json.bad")).unwrap_or_default(), text, "{what}: the file as it was is not kept");
        state.save_to(&path).unwrap();
        assert_eq!(State::load_from(&path), left, "{what}: the next save changed what was read");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}

#[test]
fn a_way_of_grouping_that_only_a_newer_build_knows_is_read_and_the_next_save_writes_it_again() {
    let mut value: Value = serde_json::from_str(newest()).unwrap();
    value["session_groups"]["by"] = json!("weekday");
    value["session_groups"]["show"] = json!(["folder", "tokens"]);
    value["session_groups"]["order"]["weekday"] = json!(["monday", "friday"]);
    let (state, path) = load("newer-grouping", &value.to_string());
    assert_eq!(state.tabs.len(), 3, "the tabs did not come back");
    assert!(!path.with_file_name("state.json.bad").exists(), "a way of grouping that is not known is no reason to set the file aside");
    assert_eq!(state.session_groups.by, "weekday");
    assert_eq!(state.session_groups.show, Some(vec!["folder".to_string(), "tokens".to_string()]));
    state.save_to(&path).unwrap();
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(written["session_groups"], value["session_groups"], "the groups of a newer build were changed by a save that changed nothing of them");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn the_names_of_panes_and_the_list_of_tabs_that_name_a_pane_that_is_not_there_are_read_as_they_are() {
    // A layout that was cut by hand, or one of which a pane was taken away, still has the numbers: the window drops what names nothing (`restore_pane_names`), and the
    // file's reading has no say in it, so it keeps what it was told and the tabs come back.
    let mut value: Value = serde_json::from_str(newest()).unwrap();
    value["pane_names"]["99"] = json!("gone");
    value["list_tabs"].as_array_mut().unwrap().push(json!({ "panes": [98, 99], "section": "Later" }));
    value["list_tabs"].as_array_mut().unwrap().push(json!({}));
    let (state, path) = load("not-there", &value.to_string());
    assert_eq!((state.tabs.len(), state.pane_names.len(), state.list_tabs.len()), (3, 3, 5));
    assert_eq!(state.list_tabs[4], ListTab::default(), "an entry that says nothing is an entry of no panes and no section");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

// ---- one wrong word anywhere ----

/// The path of every word of a layout that is a number, a flag or a text.
fn words_of(value: &Value, path: &mut Vec<String>, found: &mut Vec<Vec<String>>) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                path.push(key.clone());
                words_of(inner, path, found);
                path.pop();
            }
        }
        Value::Array(items) => {
            for (at, inner) in items.iter().enumerate() {
                path.push(at.to_string());
                words_of(inner, path, found);
                path.pop();
            }
        }
        Value::Null => {}
        _ => found.push(path.clone()),
    }
}

/// The word of a layout at `path`, as `words_of` gave it.
fn word_at<'a>(layout: &'a mut Value, path: &[String]) -> &'a mut Value {
    let mut at = layout;
    for key in path {
        let next = match at {
            Value::Array(items) => items.get_mut(key.parse::<usize>().unwrap()),
            Value::Object(map) => map.get_mut(key.as_str()),
            _ => None,
        };
        at = next.expect("a path that words_of gave");
    }
    at
}

#[test]
fn one_word_of_the_wrong_kind_anywhere_in_the_newest_layout_costs_at_most_one_tab_and_no_tab_when_it_is_in_none() {
    let said: Value = serde_json::from_str(newest()).unwrap();
    let mut words = Vec::new();
    words_of(&said, &mut Vec::new(), &mut words);
    assert!(words.len() > 100, "the layout says {} words: they were not all found", words.len());
    let mut costs_a_tab: Vec<String> = Vec::new();
    let mut costs_more: Vec<String> = Vec::new();
    for path in &words {
        let mut value = said.clone();
        let word = word_at(&mut value, path);
        *word = if word.is_string() { json!(7) } else { json!("zzz") };
        let name = path.join(".");
        let (state, file) = load("one-word", &value.to_string());
        let inside = path.first().map(String::as_str) == Some("tabs");
        if state.tabs.len() < 2 || (!inside && state.tabs.len() != 3) {
            costs_more.push(name);
        } else if state.tabs.len() < 3 {
            costs_a_tab.push(name);
        }
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
    eprintln!("WRONG-WORD {} words, {} of them cost their tab: {}", words.len(), costs_a_tab.len(), costs_a_tab.join(" "));
    assert!(costs_more.is_empty(), "words that cost more than their tab: {costs_more:?}");
}
