//! The second pass of `night_restore_old_state`: the layouts of the builds since the first pass (2026-10-24), and what a layout that
//! a Windows editor saved gives back.
//!
//! `HISTORY` is one file for each commit that changed what `state.json` holds since `restore_state_tests::HISTORY` ended, made by hand
//! from the structs of that commit (`git show COMMIT:src/config.rs`) and named by it. Each is what a build of that commit writes for the
//! same small session, with the keys it had by then. A fixture is never edited to make a test pass: one that today's code cannot read is
//! a defect of the code.

use super::*;
use serde_json::{Value, json};

/// The files, oldest first, by the commit that changed the shape.
const HISTORY: &[(&str, &str)] = &[
    ("e31c7e18", include_str!("fixtures/state_e31c7e18.json")),
    ("bc6d483e", include_str!("fixtures/state_bc6d483e.json")),
    ("61cb79bb", include_str!("fixtures/state_61cb79bb.json")),
    ("6f8f5261", include_str!("fixtures/state_6f8f5261.json")),
    ("22b4ee19", include_str!("fixtures/state_22b4ee19.json")),
    ("2da86380", include_str!("fixtures/state_2da86380.json")),
    ("b2bf9d42", include_str!("fixtures/state_b2bf9d42.json")),
    ("62e802c7", include_str!("fixtures/state_62e802c7.json")),
    ("1dbe68d4", include_str!("fixtures/state_1dbe68d4.json")),
    ("e2a0eb96", include_str!("fixtures/state_e2a0eb96.json")),
    ("6c9dc49e", include_str!("fixtures/state_6c9dc49e.json")),
    ("ed2ba068", include_str!("fixtures/state_ed2ba068.json")),
    ("9d83dcb1", include_str!("fixtures/state_9d83dcb1.json")),
    ("5cb340fc", include_str!("fixtures/state_5cb340fc.json")),
    ("f023e0f9", include_str!("fixtures/state_f023e0f9.json")),
    ("537d5aca", include_str!("fixtures/state_537d5aca.json")),
    ("c26cb650", include_str!("fixtures/state_c26cb650.json")),
    ("95fca51f", include_str!("fixtures/state_95fca51f.json")),
    ("0c822c60", include_str!("fixtures/state_0c822c60.json")),
    ("7ebe3f82", include_str!("fixtures/state_7ebe3f82.json")),
    ("2cf75f71", include_str!("fixtures/state_2cf75f71.json")),
    ("73d0e275", include_str!("fixtures/state_73d0e275.json")),
];

const APP: &str = "/Users/me/work/app";
const DOCS: &str = "/Users/me/work/docs";
const SEAM: &str = "Continued with Codex \u{b7} the brief is in the card above";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-restore2-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `bytes` as the layout file of a folder of its own, loaded the way the window loads it: what came back, and the file's place.
fn load_bytes(name: &str, bytes: &[u8]) -> (State, PathBuf) {
    let path = folder(name).join("state.json");
    std::fs::write(&path, bytes).unwrap();
    (State::load_from(&path), path)
}

fn load(name: &str, text: &str) -> (State, PathBuf) {
    load_bytes(name, text.as_bytes())
}

fn newest() -> &'static str {
    HISTORY.last().unwrap().1
}

fn leaf(pane: u32, cwd: &str) -> NodeState {
    NodeState::Leaf { pane, cwd: Some(cwd.to_string()) }
}

/// What a build of that commit's day said, as today's code must read it back.
fn expected(commit: &str, state: &State) {
    let at = |ix: usize| &state.tabs[ix];
    match commit {
        "e31c7e18" => {
            let cards: Vec<(&NodeState, u32)> = state.parked.iter().map(|card| (&card.root, card.focused)).collect();
            assert_eq!(cards, [(&leaf(8, APP), 8), (&leaf(9, DOCS), 9)]);
        }
        "bc6d483e" => assert_eq!(state.locked, [PathBuf::from(APP)]),
        "61cb79bb" => {
            let home = FloatHome { beside: 3, side: "right".into(), corner: "bottom-right".into() };
            let float = FloatState { pane: 6, cwd: Some(APP.into()), corner: "bottom-right".into(), size: Some((0.3, 0.25)), owner: Some(3), home: Some(home), minimized: false };
            assert_eq!(at(1).floats, [float]);
            assert!(at(0).floats.is_empty());
        }
        "6f8f5261" => assert_eq!(state.project_agents, [(APP.to_string(), "claude".to_string()), (DOCS.to_string(), "codex".to_string())]),
        "22b4ee19" => {
            let tick = ViewedTick { folder: APP.into(), path: "src/main.rs".into(), print: "00ff00ff00ff00ff".into() };
            assert_eq!(state.viewed, [tick]);
        }
        "2da86380" => {
            let wait = LimitWait { thread: "3f9a1c20-0000-4000-8000-000000000003".into(), name: "Fix the build".into(), resets_at: 1_761_999_999, row: None };
            assert_eq!(state.limit_waits, [wait]);
        }
        "b2bf9d42" => assert_eq!(at(1).agents[&3].seam.as_deref(), Some(SEAM)),
        "62e802c7" => {
            let colours: Vec<(&str, &str)> = state.project_colours.iter().map(|(folder, colour)| (folder.as_str(), colour.as_str())).collect();
            assert_eq!(colours, [(APP, "coral"), (DOCS, "teal")]);
        }
        "1dbe68d4" => {
            assert_eq!(at(1).panel, Some(PanelState { width: Some(420.0), ratio: None, page: Some("changes".into()) }));
            assert_eq!(at(0).panel, None);
        }
        "e2a0eb96" => assert_eq!(state.muted, [3]),
        // The Sessions section left the column: its two words are not said any more, and one that an older layout says is read and let go.
        "6c9dc49e" => assert_eq!((state.earlier_open, state.sessions_folded, state.sidebar_split), (true, false, None)),
        "ed2ba068" => assert_eq!(state.key_runs_allowed, ["make test", "cargo check"]),
        "9d83dcb1" => assert_eq!(state.trusted_link_schemes, ["vscode", "slack"]),
        "5cb340fc" => assert_eq!((state.sidebar_width_right, state.sidebar_width), (Some(310.0), None)),
        "f023e0f9" => assert!(at(1).floats[0].minimized),
        "537d5aca" => assert_eq!(state.window, Some(WindowState { x: 40.0, y: 60.0, width: 1500.0, height: 900.0, maximized: true })),
        "c26cb650" => {
            let agent = &at(1).agents[&3];
            assert_eq!(agent.began_at, Some(1_761_900_050));
            assert_eq!(agent.picks, [SavedPick { id: "model".into(), category: "model".into(), current: "opus".into(), first: "default".into() }]);
        }
        "95fca51f" => assert_eq!(at(1).agents[&3].worn.as_deref(), Some("Fix the build")),
        "0c822c60" => {
            let page = &at(0).agents[&1];
            assert_eq!((page.product, page.chat, page.page), (Some(crate::sessions::Product::Codex), true, true));
            assert!(page.command.as_deref().is_some_and(|command| command.contains("codex-acp")));
            assert!(!at(1).agents[&3].page);
        }
        "7ebe3f82" => {
            let closed = &state.closed_tabs[0];
            assert_eq!((closed.title.as_str(), closed.agent.as_deref(), closed.chat), ("docs", Some("codex"), true));
            assert_eq!((closed.seam.as_deref(), closed.worn.as_deref()), (Some("Continued with Claude Code \u{b7} the brief is in the card above"), Some("Docs pass")));
            assert!(closed.chat_command.as_deref().is_some_and(|command| command.contains("codex-acp")));
        }
        "2cf75f71" => assert_eq!(state.last_editor.as_deref(), Some("zed")),
        // The newest has every key of the ones before it: what the whole of a layout of today says.
        "73d0e275" => {
            assert!(state.task_worktree_told);
            assert_eq!((state.parked.len(), state.locked.len(), state.viewed.len(), state.limit_waits.len(), state.muted.len()), (2, 1, 1, 1, 1));
            assert_eq!((state.project_agents.len(), state.project_colours.len(), state.closed_tabs.len()), (2, 2, 1));
            assert_eq!((at(1).floats.len(), at(1).panel.is_some(), at(1).agents[&3].picks.len()), (1, true, 1));
        }
        other => panic!("the fixture of {other} has no word of what it must give back: add it"),
    }
}

#[test]
fn the_layout_of_every_build_since_the_first_pass_gives_its_tabs_back() {
    for (commit, text) in HISTORY {
        let (state, path) = load(&format!("history-{commit}"), text);
        let dir = path.parent().unwrap().to_path_buf();
        assert_eq!((state.tabs.len(), state.active, state.server_id), (2, 1, 1_761_900_000), "{commit}: the tabs did not come back");
        assert!(!dir.join("state.json.bad").exists(), "{commit}: the file was kept as one that cannot be read");
        assert_eq!((state.version, state.restoring), (0, 0), "{commit}: a mark of the file stayed in what was read");
        let names: Vec<_> = state.tabs.iter().map(|tab| (tab.name.as_deref(), tab.pinned, tab.kept_with.as_deref())).collect();
        assert_eq!(names, [(Some("thread"), true, Some(APP)), (None, false, Some(APP))], "{commit}");
        expected(commit, &state);
        // What the next save writes is read again as the very same layout, and is not kept as unreadable either.
        state.save_to(&path).unwrap();
        assert_eq!(State::load_from(&path), state, "{commit}: a save and a load changed the layout");
        assert!(!dir.join("state.json.bad").exists(), "{commit}: the file of the next save was kept as one that cannot be read");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn every_key_of_the_newest_layout_is_written_again_by_the_next_save() {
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
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

// ---- the other way: a newer build changed what one of the new words holds ----

/// What one word that a newer build changed costs: the edit of the JSON, and the layout that is left of the newest fixture without it.
type Case = (&'static str, fn(&mut Value), fn(&mut State));

/// What one word of a pane that a newer build changed costs: the edit of the JSON of the newest fixture.
type Spoil = (&'static str, fn(&mut Value));

#[test]
fn a_new_key_that_this_build_cannot_read_costs_that_key_and_nothing_else_and_the_file_is_kept() {
    let cases: [Case; 13] = [
        ("parked", |value| value["parked"] = json!("a pile"), |state| state.parked.clear()),
        ("locked", |value| value["locked"] = json!({ "app": true }), |state| state.locked.clear()),
        ("project_agents", |value| value["project_agents"] = json!([["/Users/me/work/app"]]), |state| state.project_agents.clear()),
        ("limit_waits", |value| value["limit_waits"] = json!([{ "thread": 7 }]), |state| state.limit_waits.clear()),
        ("project_colours", |value| value["project_colours"] = json!({ "/Users/me/work/app": 3 }), |state| state.project_colours.clear()),
        ("muted", |value| value["muted"] = json!(["three"]), |state| state.muted.clear()),
        ("key_runs_allowed", |value| value["key_runs_allowed"] = json!("make test"), |state| state.key_runs_allowed.clear()),
        ("trusted_link_schemes", |value| value["trusted_link_schemes"] = json!([1, 2]), |state| state.trusted_link_schemes.clear()),
        ("sidebar_width_right", |value| value["sidebar_width_right"] = json!("wide"), |state| state.sidebar_width_right = None),
        ("last_editor", |value| value["last_editor"] = json!(5), |state| state.last_editor = None),
        ("task_worktree_told", |value| value["task_worktree_told"] = json!("yes"), |state| state.task_worktree_told = false),
        ("earlier_open", |value| value["earlier_open"] = json!("open"), |state| state.earlier_open = false),
        ("closed_tabs", |value| value["closed_tabs"] = json!([{ "title": 5 }]), |state| state.closed_tabs.clear()),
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
fn a_float_or_an_agent_of_a_newer_shape_costs_that_pane_its_float_or_its_agent_and_not_its_tab() {
    let (good, good_path) = load("future-pane-good", newest());
    let _ = std::fs::remove_dir_all(good_path.parent().unwrap());
    let cases: [Spoil; 3] = [
        ("a float with a size that is a word", |value| value["tabs"][1]["floats"][0]["size"] = json!("big")),
        ("a float with a pane that is a name", |value| value["tabs"][1]["floats"][0]["pane"] = json!("six")),
        ("a pick that is a word", |value| value["tabs"][1]["agents"]["3"]["picks"] = json!("opus")),
    ];
    for (what, spoil) in cases {
        let mut value: Value = serde_json::from_str(newest()).unwrap();
        spoil(&mut value);
        let (state, path) = load("future-pane", &value.to_string());
        assert_eq!((state.tabs.len(), state.parked.len(), state.closed_tabs.len()), (2, 2, 1), "{what}");
        assert_eq!(state.tabs[1].root, good.tabs[1].root, "{what}: the panes of the tab changed");
        assert_eq!((state.tabs[1].panel.clone(), state.muted.clone()), (good.tabs[1].panel.clone(), vec![3]), "{what}");
        let floats = state.tabs[1].floats.len();
        let agent = state.tabs[1].agents.get(&3).map(|agent| agent.session.clone());
        // One of the two is gone and the other is still there.
        assert_eq!((floats, agent.is_some()), if what.contains("pick") { (1, false) } else { (0, true) }, "{what}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}

// ---- the file as a Windows editor saved it ----

/// What a person who opens the layout in an editor of Windows and saves it again has made: the line ends of that system, and a mark in front
/// of the text.
fn as_a_windows_editor_saves(text: &str, mark: bool) -> Vec<u8> {
    let mut bytes = if mark { vec![0xEF, 0xBB, 0xBF] } else { Vec::new() };
    bytes.extend_from_slice(text.replace('\n', "\r\n").as_bytes());
    bytes
}

#[test]
fn a_layout_whose_lines_end_the_way_windows_ends_them_gives_its_tabs_back() {
    let (state, path) = load_bytes("crlf", &as_a_windows_editor_saves(newest(), false));
    assert_eq!((state.tabs.len(), state.parked.len(), state.closed_tabs.len()), (2, 2, 1));
    assert!(!path.with_file_name("state.json.bad").exists());
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[cfg(windows)]
#[test]
fn a_layout_that_a_windows_editor_put_a_byte_order_mark_in_front_of_gives_its_tabs_back() {
    for (what, bytes) in [
        ("with the mark", [&[0xEF, 0xBB, 0xBF][..], newest().as_bytes()].concat()),
        ("with the mark and the line ends of Windows", as_a_windows_editor_saves(newest(), true)),
    ] {
        let (state, path) = load_bytes("mark", &bytes);
        assert_eq!((state.tabs.len(), state.parked.len(), state.closed_tabs.len()), (2, 2, 1), "{what}: the tabs are gone");
        assert!(!path.with_file_name("state.json.bad").exists(), "{what}: the file was set aside as one that is not a layout");
        // What it wrote is the layout without the mark, which every build reads.
        state.save_to(&path).unwrap();
        assert!(!std::fs::read(&path).unwrap().starts_with(&[0xEF, 0xBB, 0xBF]), "{what}");
        assert_eq!(State::load_from(&path).tabs.len(), 2, "{what}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}

/// A folder that exists, written the four ways a Windows person gets it written: as the system spells it, in capitals (the case of what
/// was typed at a prompt), with the other slash and one at the end, and with the `\\?\` that a path that was followed carries.
#[cfg(windows)]
fn four_spellings_of(name: &str) -> (PathBuf, [String; 4]) {
    let dir = folder(name);
    let app = dir.join("App");
    std::fs::create_dir_all(&app).unwrap();
    let plain = app.to_string_lossy().into_owned();
    let spellings = [plain.clone(), plain.to_uppercase(), format!("{}/", plain.replace('\\', "/")), format!("\\\\?\\{plain}")];
    (dir, spellings)
}

#[cfg(windows)]
#[test]
fn a_project_that_a_layout_names_in_four_spellings_of_a_windows_folder_is_one_project() {
    let (dir, [plain, shouted, slashed, verbatim]) = four_spellings_of("spelling-folders");
    let layout = json!({
        "server_id": 1, "active": 0,
        "tabs": [{ "root": { "leaf": { "pane": 1, "cwd": plain } }, "focused": 1, "pinned": verbatim }],
        "projects": [plain, shouted, slashed, verbatim],
        "folded": [slashed, plain],
        "locked": [shouted, slashed, verbatim],
        "project_colours": { plain.clone(): "coral", shouted.clone(): "teal", verbatim.clone(): "blue" }
    });
    let (state, path) = load("spelling", &layout.to_string());
    assert_eq!(state.tabs.len(), 1);
    assert_eq!((state.projects.len(), state.folded.len(), state.locked.len(), state.project_colours.len()), (1, 1, 1, 1), "{state:?}");
    // The tab is kept with that one project, and the pane is still in the folder as it was written.
    assert_eq!(state.tabs[0].kept_with.as_deref(), state.projects[0].to_str());
    assert_eq!(state.tabs[0].root, NodeState::Leaf { pane: 1, cwd: Some(plain) });
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_layout_that_powershell_saved_with_its_own_arrow_is_set_aside_and_kept_and_the_window_begins_clean() {
    // `>` and `Out-File` of Windows PowerShell 5.1 write UTF-16: two bytes for a letter, and a mark that is not UTF-8 at all.
    let mut bytes = vec![0xFF, 0xFE];
    for unit in newest().encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let (state, path) = load_bytes("utf16", &bytes);
    assert_eq!(state, State::default());
    assert_eq!(std::fs::read(path.with_file_name("state.json.bad")).unwrap_or_default(), bytes, "the file as the person saved it is not kept");
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
