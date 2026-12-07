//! The layout of an older build, and of a newer one after a step back, still gives the person their tabs (`night_restore_old_state`).
//!
//! `HISTORY` is every shape that `state.json` had since the first commit (2026-10-07): one file for each commit that changed what it
//! holds, made by hand from the structs of that commit (`git show COMMIT:src/config.rs`) and named by it. A fixture is never edited to
//! make a test pass: one that today's code cannot read is a defect of the code. The step back is tried with the newest of them, with
//! one thing in it that this build has never heard of.

use super::*;
use serde_json::{Value, json};

/// What a newer build did to a layout: one edit of its JSON.
type Spoil = fn(&mut Value);

/// The files, oldest first, by the commit that changed the shape.
pub(crate) const HISTORY: &[(&str, &str)] = &[
    ("6ef31307", include_str!("fixtures/state_6ef31307.json")),
    ("8ca2b245", include_str!("fixtures/state_8ca2b245.json")),
    ("84b0c40f", include_str!("fixtures/state_84b0c40f.json")),
    ("f67faee5", include_str!("fixtures/state_f67faee5.json")),
    ("c3e730be", include_str!("fixtures/state_c3e730be.json")),
    ("cb27c947", include_str!("fixtures/state_cb27c947.json")),
    ("9019b275", include_str!("fixtures/state_9019b275.json")),
    ("8b049152", include_str!("fixtures/state_8b049152.json")),
    ("2fbe84cb", include_str!("fixtures/state_2fbe84cb.json")),
    ("21e5b05d", include_str!("fixtures/state_21e5b05d.json")),
    ("c37dea7e", include_str!("fixtures/state_c37dea7e.json")),
    ("592f3120", include_str!("fixtures/state_592f3120.json")),
    ("183b4d4f", include_str!("fixtures/state_183b4d4f.json")),
    ("85c60ca7", include_str!("fixtures/state_85c60ca7.json")),
    ("db93963a", include_str!("fixtures/state_db93963a.json")),
    ("41f3ad33", include_str!("fixtures/state_41f3ad33.json")),
    ("ae3cb676", include_str!("fixtures/state_ae3cb676.json")),
];

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-restore-{name}-{}", std::process::id()));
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

fn leaf(pane: u32, cwd: Option<&str>) -> NodeState {
    NodeState::Leaf { pane, cwd: cwd.map(str::to_string) }
}

/// What a build of that commit's day said, as today's code must read it back.
fn expected(commit: &str, state: &State) {
    let at = |ix: usize| &state.tabs[ix];
    match commit {
        "6ef31307" => {
            assert_eq!((state.tabs.len(), state.active, state.server_id), (2, 1, 1_760_000_000));
            assert_eq!((at(0).name.as_deref(), at(0).focused), (Some("build"), 1));
            assert_eq!(at(0).root, leaf(1, Some("/Users/me/work/app")));
            let NodeState::Split { axis, ratio, first, second } = &at(1).root else { panic!("{:?}", at(1).root) };
            assert_eq!((*axis, *ratio, first.as_ref()), (AxisState::Columns, 0.6, &leaf(2, Some("/Users/me/work/app"))));
            let NodeState::Split { axis, second: deepest, .. } = second.as_ref() else { panic!("{second:?}") };
            assert_eq!((*axis, deepest.as_ref()), (AxisState::Rows, &leaf(4, Some("/Users/me/work/docs"))));
            assert_eq!(at(1).focused, 3);
            // The tab fields that came later are not said: a tab that is not pinned, not zoomed, with no marks and no agents.
            for tab in &state.tabs {
                assert_eq!((tab.kept_with.as_ref(), tab.pinned, tab.zoomed), (None, false, None));
                assert!(tab.marks.is_empty() && tab.managers.is_empty() && tab.agents.is_empty());
            }
            assert_eq!((state.appearance.as_deref(), state.font_size), (Some("dark"), Some(15.0)));
            // The file has no word `maximized` (it came after): a window that is not maximized, as it was then.
            assert_eq!(state.window, Some(WindowState { x: 120.0, y: 80.0, width: 1280.0, height: 800.0, maximized: false }));
            assert_eq!((state.machines.as_slice(), state.machine.as_deref()), (&["mini".to_string()][..], None));
            assert_eq!((state.style, state.fullscreen, state.rail_side), (Some(SummonStyle::Dropdown), Some(true), Some(RailSide::Left)));
        }
        "8ca2b245" => assert_eq!((state.rail_at, state.rail_side), (Some(0.35), Some(RailSide::Left))),
        "84b0c40f" => {
            let marks: Vec<(u32, &str)> = at(0).marks.iter().map(|(pane, mark)| (*pane, mark.as_str())).collect();
            assert_eq!(marks, [(7, "coral:rocket"), (8, "teal")]);
            assert_eq!((at(0).name.as_deref(), at(0).focused, state.appearance.as_deref()), (Some("agents"), 8, Some("light")));
        }
        "f67faee5" => {
            assert_eq!((state.files, state.files_width), (true, Some(340.0)));
            assert_eq!(state.projects, [PathBuf::from("/Users/me/work/app"), PathBuf::from("/Users/me/work/docs")]);
            assert_eq!((state.machines.len(), state.machine.as_deref()), (2, Some("devbox")));
        }
        "c3e730be" => {
            assert_eq!(state.files_view.as_deref(), Some("changes"));
            assert_eq!(state.session_names.len(), 1);
            assert_eq!(state.folded, [PathBuf::from("/Users/me/work/app")]);
            assert_eq!(state.tabs.len(), 2);
        }
        "cb27c947" => {
            // `pinned` was the project the tab was kept with; the word still says that, and the tab is not pinned to the row.
            assert_eq!(at(0).kept_with.as_deref(), Some("/Users/me/work/app"));
            assert!(!at(0).pinned && !at(1).pinned);
            assert_eq!((state.active, at(1).name.as_deref()), (1, Some("writing")));
        }
        "9019b275" => {
            assert_eq!((state.screen_first, state.sidebar_width, state.sidebar_activity), (true, Some(260.0), true));
            assert_eq!((state.files, state.files_view.as_deref(), state.files_width), (true, Some("sessions"), Some(320.0)));
            assert_eq!((state.font_size, state.rail_at, state.rail_side), (Some(14.0), Some(0.5), Some(RailSide::Right)));
        }
        "8b049152" => {
            assert_eq!((state.sessions, state.sessions_width, state.session_all), (true, Some(280.0), true));
            assert_eq!(state.session_chips, ["Claude Code", "Codex"]);
            assert_eq!(state.goto_recent.len(), 3);
        }
        "2fbe84cb" => {
            assert!(at(0).pinned && !at(1).pinned);
            assert_eq!(at(0).kept_with.as_deref(), Some("/Users/me/work/app"));
            assert_eq!(state.closed_tabs.len(), 2);
            let first = &state.closed_tabs[0];
            assert_eq!((first.title.as_str(), first.name.as_deref(), first.mark.as_deref()), ("cargo watch", Some("watch"), Some("coral:rocket")));
            assert_eq!((first.pinned, first.chat, first.agent.as_deref()), (true, true, Some("claude")));
            assert_eq!(first.chat_command, None);
            let second = &state.closed_tabs[1];
            assert_eq!((second.title.as_str(), second.cwd.as_deref(), second.pinned, second.agent.as_deref()), ("zsh", Some("/Users/me/work/gone-folder"), false, None));
        }
        "21e5b05d" => {
            assert_eq!((at(0).zoomed, at(0).focused), (Some(12), 12));
            assert_eq!((state.sessions, state.files), (true, true));
        }
        "c37dea7e" => {
            assert_eq!(state.rail_sort.as_deref(), Some("order"));
            assert!(at(0).pinned);
        }
        "592f3120" => {
            assert_eq!(at(0).managers, [21]);
            let claude = &at(0).agents[&21];
            assert_eq!((claude.product, claude.agent.as_str(), claude.chat), (Some(crate::sessions::Product::Claude), "Claude Code", false));
            assert_eq!(claude.session.as_deref(), Some("3f9a1c20-0000-4000-8000-000000000001"));
            let codex = &at(0).agents[&22];
            assert_eq!((codex.product, codex.chat, codex.session.as_deref()), (Some(crate::sessions::Product::Codex), true, None));
            assert!(codex.command.as_deref().is_some_and(|command| command.contains("codex-acp")));
            // The word that says which build wrote it is not kept: this build says nothing of it and a crash mark is not set.
            assert_eq!((state.version, state.restoring), (0, 0));
        }
        "85c60ca7" => {
            assert_eq!((state.usage_month, state.sidebar_split, state.sessions_folded), (true, Some(0.4), true));
            assert_eq!((state.sidebar_width, state.sidebar_activity), (Some(250.0), true));
        }
        "db93963a" => {
            let closed = &state.closed_tabs[0];
            assert_eq!((closed.agent.as_deref(), closed.chat), (Some("codex"), true));
            assert_eq!(closed.chat_command.as_deref(), Some("\"$CURSIO_BIN\" acp --name \"Codex\" -- /tmp/standin-codex-acp"));
        }
        "41f3ad33" => {
            assert_eq!(state.parents, std::collections::HashMap::from([(32, 31), (33, 31)]));
            assert_eq!((at(0).managers.as_slice(), state.tabs.len()), (&[31][..], 2));
        }
        "ae3cb676" => {
            // The fixture still carries the width that a file once had beside its Thread: it is read and let go (`a_layout_that_kept_a_width_for_the_viewer_still_loads_and_the_key_is_let_go`).
            assert_eq!((state.files_width, state.sessions_width), (Some(380.0), Some(300.0)));
            assert_eq!(state.window, Some(WindowState { x: 40.0, y: 60.0, width: 1500.0, height: 900.0, maximized: false }));
            assert_eq!(at(0).name.as_deref(), Some("thread"));
        }
        // The wake map is the one thing in the file that is not in `State`: it is kept by the path (`State::wake_from`).
        "183b4d4f" => {}
        other => panic!("the fixture of {other} has no word of what it must give back: add it"),
    }
}

// His A1089a (way B, the diff pack): a file or a change is looked at in the work panel and never beside its Thread, so the layout keeps no width for the viewer. The fixtures that carry the key stay as
// they are, and what a build of that day wrote is read whole: the key is one that this build does not know (`State::unknown` keeps it for a build that does), and the window does not write it back
// (`a_state_that_kept_a_width_for_the_viewer_still_loads_and_the_window_lets_the_width_go_and_lies_as_it_does_without_one`).
#[test]
fn a_layout_that_kept_a_width_for_the_viewer_still_loads_whole() {
    let with_key: Vec<&(&str, &str)> = HISTORY.iter().filter(|(_, text)| text.contains("\"viewer_width\"")).collect();
    assert!(!with_key.is_empty(), "the fixtures still carry the key that a file read beside its Thread once kept");
    for (commit, text) in with_key {
        let (state, path) = load(&format!("viewer-width-{commit}"), text);
        let dir = path.parent().unwrap().to_path_buf();
        assert!(!state.tabs.is_empty(), "the layout of {commit} gives its tabs back whatever key it has");
        assert!(!dir.join("state.json.bad").exists(), "{commit}: the file was kept as one that cannot be read");
        expected(commit, &state);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn the_layout_of_every_build_of_the_last_weeks_gives_its_tabs_back() {
    for (commit, text) in HISTORY {
        let (state, path) = load(&format!("history-{commit}"), text);
        let dir = path.parent().unwrap().to_path_buf();
        assert!(!state.tabs.is_empty(), "{commit}: no tab came back");
        assert!(!dir.join("state.json.bad").exists(), "{commit}: the file was kept as one that cannot be read");
        expected(commit, &state);
        // What the next save writes is read again as the very same layout, and is not kept as unreadable either.
        state.save_to(&path).unwrap();
        assert_eq!(State::load_from(&path), state, "{commit}: a save and a load changed the layout");
        assert!(!dir.join("state.json.bad").exists(), "{commit}: the file of the next save was kept as one that cannot be read");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn the_wake_of_a_computer_that_an_older_build_remembered_is_still_there_after_a_load_and_a_save() {
    let (state, path) = load("history-wake", HISTORY.iter().find(|(commit, _)| *commit == "183b4d4f").unwrap().1);
    let info = crate::wake::WakeInfo { mac: "aa:bb:cc:dd:ee:ff".into(), broadcast: "192.168.1.255".into() };
    assert_eq!(State::wake_from(&path, "mini"), Some(info.clone()));
    state.save_to(&path).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("aa:bb:cc:dd:ee:ff"), "the next save dropped the wake map");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

// ---- the other way: a step back to a build that is older than the file ----

/// Three tabs, the second with an agent in it, the third in front: what each variant below is made from. It has all that a layout of
/// the newest build has, so that what a variant breaks is the only thing that is lost.
fn three_tabs() -> Value {
    json!({
        "server_id": 7,
        "active": 2,
        "tabs": [
            { "root": { "leaf": { "pane": 1, "cwd": "/Users/me/a" } }, "focused": 1, "name": "one" },
            {
                "root": {
                    "split": {
                        "axis": "columns", "ratio": 0.5,
                        "first": { "leaf": { "pane": 2, "cwd": "/Users/me/b" } },
                        "second": { "leaf": { "pane": 5, "cwd": "/Users/me/b" } }
                    }
                },
                "focused": 2, "name": "two", "zoom": 2,
                "agents": { "2": { "product": "claude", "agent": "Claude Code", "session": "s-1", "chat": true, "seen_at": 5 } }
            },
            { "root": { "leaf": { "pane": 3, "cwd": "/Users/me/c" } }, "focused": 3, "name": "three" }
        ],
        "style": "dropdown", "rail_side": "left",
        "files": true, "files_width": 333.0, "sessions": true, "sessions_width": 290.0,
        "goto_recent": ["a", "b"], "projects": ["/Users/me/a"]
    })
}

/// What must still be there whatever one thing a newer build said that this one cannot read: the tabs by their names, and the panels.
fn the_rest_is_there(state: &State) {
    let names: Vec<_> = state.tabs.iter().map(|tab| tab.name.as_deref().unwrap_or("")).collect();
    assert!(names.contains(&"one") && names.contains(&"three"), "tabs that were readable are gone: {names:?}");
    assert!(state.files && state.sessions, "the panels are gone");
    assert_eq!((state.sessions_width, state.goto_recent.len()), (Some(290.0), 2));
}

#[test]
fn a_layout_with_more_in_it_than_this_build_knows_is_read_with_what_it_knows() {
    let mut value = three_tabs();
    value["tab_groups"] = json!([{ "name": "x", "tabs": [1, 2] }]);
    value["glass_tint"] = json!(0.4);
    value["tabs"][0]["icon"] = json!("star");
    value["tabs"][1]["root"]["split"]["first"]["leaf"]["shell"] = json!("fish");
    value["tabs"][1]["agents"]["2"]["model"] = json!("big");
    let (state, path) = load("future-more", &value.to_string());
    assert_eq!((state.tabs.len(), state.active), (3, 2));
    the_rest_is_there(&state);
    assert_eq!(state.tabs[1].agents[&2].session.as_deref(), Some("s-1"));
    assert!(!path.with_file_name("state.json.bad").exists());
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_word_that_a_newer_build_wrote_and_this_one_has_never_heard_of_costs_that_word_and_not_the_tabs() {
    let words: [(&str, Spoil); 4] = [
        ("a way for the window to come", |value| value["style"] = json!("ribbon")),
        ("an edge for the rail", |value| value["rail_side"] = json!("top")),
        ("an agent that is not one of the products", |value| value["tabs"][1]["agents"]["2"]["product"] = json!("zed")),
        ("a number that is a word now", |value| value["files_width"] = json!("wide")),
    ];
    for (what, spoil) in words {
        let mut value = three_tabs();
        spoil(&mut value);
        let (state, path) = load("future-word", &value.to_string());
        assert_eq!((state.tabs.len(), state.active), (3, 2), "{what}: the tabs are gone");
        the_rest_is_there(&state);
        let agent = &state.tabs[1].agents[&2];
        assert_eq!((agent.agent.as_str(), agent.session.as_deref(), agent.chat), ("Claude Code", Some("s-1"), true), "{what}");
        assert!(path.exists(), "{what}: the file was taken away");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}

#[test]
fn a_kind_of_pane_that_a_newer_build_made_leaves_out_that_tab_and_the_others_come_back_with_the_file_kept() {
    let spoils: [(&str, Spoil); 2] = [
        ("a kind of pane", |value| value["tabs"][1]["root"] = json!({ "browser": { "url": "https://example.invalid" } })),
        ("a way to split", |value| value["tabs"][1]["root"]["split"]["axis"] = json!("diagonal")),
    ];
    for (what, spoil) in spoils {
        let mut value = three_tabs();
        spoil(&mut value);
        let text = value.to_string();
        let (state, path) = load("future-kind", &text);
        let names: Vec<_> = state.tabs.iter().map(|tab| tab.name.as_deref().unwrap_or("")).collect();
        assert_eq!(names, ["one", "three"], "{what}");
        // The tab that was in front still is: a tab before it went, and the number moved with it.
        assert_eq!(state.tabs[state.active].name.as_deref(), Some("three"), "{what}");
        the_rest_is_there(&state);
        // What this build left out is not lost with the next save: the file as it was written is beside it.
        let bad = path.with_file_name("state.json.bad");
        assert_eq!(std::fs::read_to_string(&bad).unwrap_or_default(), text, "{what}: the layout as the newer build wrote it is not kept");
        state.save_to(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&bad).unwrap_or_default(), text, "{what}: the next save took the copy away");
        assert_eq!(State::load_from(&path).tabs.len(), 2, "{what}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}

#[test]
fn when_the_tab_in_front_is_the_one_that_cannot_be_read_the_one_after_it_is_in_front_and_the_last_when_none_is() {
    // Index of the tab that goes, the tab that was in front, and the name of the tab that is in front afterwards.
    for (goes, in_front, then) in [(2, 2, "two"), (1, 1, "three"), (0, 2, "three"), (0, 0, "two")] {
        let mut value = three_tabs();
        value["active"] = json!(in_front);
        value["tabs"][goes]["root"] = json!({ "browser": { "url": "https://example.invalid" } });
        let (state, path) = load("future-front", &value.to_string());
        assert_eq!(state.tabs.len(), 2, "tab {goes} goes");
        assert!(state.active < state.tabs.len(), "tab {goes} goes, {in_front} was in front: {} of {}", state.active, state.tabs.len());
        assert_eq!(state.tabs[state.active].name.as_deref(), Some(then), "tab {goes} goes, {in_front} was in front");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}

#[test]
fn a_layout_whose_every_tab_is_one_that_this_build_cannot_read_comes_back_empty_and_is_kept() {
    let mut value = three_tabs();
    for ix in 0..3 {
        value["tabs"][ix]["root"] = json!({ "browser": { "url": "https://example.invalid" } });
    }
    let text = value.to_string();
    let (state, path) = load("future-all", &text);
    // The window opens a tab of its own for a layout with none (`Workspace::restore`); the panels are kept all the same.
    assert!(state.tabs.is_empty() && state.files);
    assert_eq!(std::fs::read_to_string(path.with_file_name("state.json.bad")).unwrap_or_default(), text);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_layout_that_says_it_is_of_a_newer_version_is_still_set_aside_whole_and_once() {
    let mut value = three_tabs();
    value["version"] = json!(2);
    value["style"] = json!("ribbon");
    let text = value.to_string();
    let (state, path) = load("future-version", &text);
    assert_eq!(state, State::default());
    assert!(!path.exists(), "the file of a newer version stayed where this build writes");
    assert_eq!(std::fs::read_to_string(path.with_file_name("state.json.bad")).unwrap(), text);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn text_that_is_not_a_layout_at_all_is_set_aside_and_the_window_begins_clean() {
    for (what, text) in [("an array", "[1, 2, 3]"), ("a word", "\"layout\""), ("tabs that are not a list", r#"{"tabs": {"a": 1}}"#), ("nothing", ""), ("a cut file", r#"{"tabs": [{"root": {"leaf": {"pa"#)] {
        let (state, path) = load("future-nonsense", text);
        assert_eq!(state, State::default(), "{what}");
        assert_eq!(std::fs::read_to_string(path.with_file_name("state.json.bad")).unwrap_or_default(), text, "{what}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}

#[test]
fn the_wake_of_a_computer_does_not_replace_a_layout_that_this_build_cannot_read_without_keeping_it() {
    let dir = folder("future-wake");
    let path = dir.join("state.json");
    let mut value = three_tabs();
    value["tabs"][1]["root"] = json!({ "browser": { "url": "https://example.invalid" } });
    let text = value.to_string();
    std::fs::write(&path, &text).unwrap();
    State::remember_wake_in(&path, "mini", crate::wake::WakeInfo { mac: "aa:bb:cc:dd:ee:ff".into(), broadcast: "10.0.0.255".into() });
    // Whatever the file became, the layout as it was is beside it.
    assert_eq!(std::fs::read_to_string(dir.join("state.json.bad")).unwrap_or_default(), text);
    let _ = std::fs::remove_dir_all(dir);
}
