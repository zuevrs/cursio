//! A layout that was split many times over, and a pane whose agent is gone, are read back with every tab (`fix150`, b462; Tern 0.9.6: "tabs
//! split over 32 levels deep keep their sessions"). What a restart brings back was only ever tried by hand: these tests load the files that
//! a hostile or a runaway hand could have made (the split key held down, a script that splits in a loop) and say how many tabs and panes
//! come back and whether the file was kept.

use super::*;
use crate::atomic_file::kit;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A tree of `depth` splits, each holding a pane and the next split, the last holding two: `depth + 1` panes, numbered from 1.
fn deep(depth: u32) -> Value {
    let mut node = json!({"leaf": {"pane": depth + 1, "cwd": null}});
    for pane in (1..=depth).rev() {
        let axis = if pane % 2 == 0 { "columns" } else { "rows" };
        node = json!({"split": {"axis": axis, "ratio": 0.5, "first": {"leaf": {"pane": pane, "cwd": null}}, "second": node}});
    }
    node
}

/// A layout of two tabs: the first split `depth` times over, and the second a pane of its own.
fn layout(depth: u32) -> String {
    json!({
        "server_id": 7, "active": 0,
        "tabs": [
            {"root": deep(depth), "focused": 1, "name": "deep"},
            {"root": {"leaf": {"pane": 900, "cwd": null}}, "focused": 900, "name": "beside"}
        ]
    })
    .to_string()
}

/// `text` as the layout file of a folder of its own, loaded the way the window loads it: what came back, and the folder.
fn load(name: &str, text: &str) -> (State, PathBuf) {
    let dir = kit::folder(name);
    std::fs::write(dir.join("state.json"), text).unwrap();
    (State::load_from(&dir.join("state.json")), dir)
}

fn panes(node: &NodeState) -> Vec<u32> {
    match node {
        NodeState::Leaf { pane, .. } => vec![*pane],
        NodeState::Split { first, second, .. } => panes(first).into_iter().chain(panes(second)).collect(),
    }
}

#[test]
fn a_tab_split_forty_times_over_comes_back_with_every_pane_and_the_tab_beside_it() {
    for depth in [1, 10, 32, 33, 40, 60] {
        let (state, dir) = load(&format!("deep-{depth}"), &layout(depth));
        assert_eq!(state.tabs.len(), 2, "depth {depth}: the tabs are gone");
        assert_eq!(panes(&state.tabs[0].root), (1..=depth + 1).collect::<Vec<_>>(), "depth {depth}: panes are gone");
        assert_eq!(panes(&state.tabs[1].root), [900]);
        assert!(dir.join("state.json").exists(), "depth {depth}: the file was taken away");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_pane_whose_agent_is_gone_comes_back_with_its_tab_and_what_the_file_said_of_it() {
    // An agent that only a newer build knows (`product`), and one with no key at all: the tabs are there and the agent is what was said.
    let mut value: Value = serde_json::from_str(&layout(2)).unwrap();
    value["tabs"][0]["agents"] = json!({
        "1": {"product": "zed", "agent": "Zed Agent", "session": "s-1", "chat": true, "seen_at": 9},
        "2": {"agent": "Gone", "chat": false}
    });
    let (state, dir) = load("agent-gone", &value.to_string());
    assert_eq!(state.tabs.len(), 2);
    let agents = &state.tabs[0].agents;
    assert_eq!(agents[&1].product, None, "a word that no build of ours knows reads as no product");
    assert_eq!((agents[&1].agent.as_str(), agents[&1].session.as_deref(), agents[&1].chat), ("Zed Agent", Some("s-1"), true));
    assert_eq!((agents[&2].agent.as_str(), agents[&2].session.as_deref()), ("Gone", None));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A tree of `depth` splits as the window keeps it, the panes numbered from `first`, the same shape as `deep`.
fn deep_node(depth: u32, first: u32) -> NodeState {
    let mut node = NodeState::Leaf { pane: first + depth, cwd: Some(format!("/work/{}", first + depth)) };
    for pane in (first..first + depth).rev() {
        let axis = if pane % 2 == 0 { AxisState::Columns } else { AxisState::Rows };
        node = NodeState::Split { axis, ratio: 0.25, first: Box::new(NodeState::Leaf { pane, cwd: Some(format!("/work/{pane}")) }), second: Box::new(node) };
    }
    node
}

fn tab_of(root: NodeState, name: &str) -> TabState {
    let focused = panes(&root)[0];
    TabState {
        root,
        focused,
        name: Some(name.to_string()),
        kept_with: None,
        pinned: false,
        zoomed: None,
        marks: BTreeMap::new(),
        managers: Vec::new(),
        agents: BTreeMap::new(),
        floats: Vec::new(),
        panel: None,
    }
}

/// What the window keeps when a hand has split a tab a hundred times over (the key held down, a script in a loop): the file that the save
/// writes is the one that the next start reads, with the tab beside it, the card that was put away, and every pane in its place in the row.
#[test]
fn a_tab_split_a_hundred_and_fifty_times_over_is_written_so_that_the_next_start_reads_every_tab_and_pane() {
    let dir = kit::folder("deep-saved");
    let path = dir.join("state.json");
    let state = State {
        server_id: 7,
        active: 1,
        tabs: vec![tab_of(deep_node(150, 1), "deep"), tab_of(NodeState::Leaf { pane: 900, cwd: None }, "beside")],
        parked: vec![tab_of(deep_node(100, 300), "put away")],
        ..State::default()
    };
    state.save_to(&path).unwrap();
    let back = State::load_from(&path);
    assert_eq!(back.tabs.len(), 2, "the tabs are gone: {:?}", std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>());
    assert_eq!((back.active, back.tabs[1].name.as_deref()), (1, Some("beside")));
    assert_eq!(panes(&back.tabs[0].root), (1..=151).collect::<Vec<_>>(), "every pane, in the order it stood in");
    assert_eq!(back.parked.len(), 1, "the card that was put away is gone");
    assert_eq!(panes(&back.parked[0].root), (300..=400).collect::<Vec<_>>());
    // A pane keeps the folder it was in.
    fn folder_of(node: &NodeState, pane: u32) -> Option<String> {
        match node {
            NodeState::Leaf { pane: at, cwd } => (*at == pane).then(|| cwd.clone()).flatten(),
            NodeState::Split { first, second, .. } => folder_of(first, pane).or_else(|| folder_of(second, pane)),
        }
    }
    assert_eq!(folder_of(&back.tabs[0].root, 77).as_deref(), Some("/work/77"));
    assert!(!dir.join("state.json.bad").exists(), "the file was set aside");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A layout that is not deep is written as it stands: the shape and the shares of every split are what the person made.
#[test]
fn a_tab_that_is_not_deep_is_written_as_it_stands() {
    let dir = kit::folder("shallow-saved");
    let path = dir.join("state.json");
    let state = State { server_id: 7, tabs: vec![tab_of(deep_node(40, 1), "forty")], ..State::default() };
    state.save_to(&path).unwrap();
    assert_eq!(State::load_from(&path).tabs[0].root, deep_node(40, 1));
    let _ = std::fs::remove_dir_all(&dir);
}
