//! What a Tab keeps of the panel at the right (`PanelState`, `build100_g3` t1 and t2) is written as little as can be, and is read as
//! leniently as the rest of a layout: a `panel` that this build cannot read costs the panel, never the tab, and a part that cannot be read
//! costs that part.

use super::*;
use serde_json::{Value, json};

/// `text` as the layout file of a folder of its own, loaded the way the window loads it.
fn load(name: &str, text: &str) -> State {
    let dir = std::env::temp_dir().join(format!("cursio-panel-state-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("state.json");
    std::fs::write(&path, text).unwrap();
    let state = State::load_from(&path);
    let _ = std::fs::remove_dir_all(&dir);
    state
}

/// A layout of two tabs, the first with `panel` (a JSON value of any shape) and the second with none.
fn layout(panel: Option<Value>) -> String {
    let mut first = json!({ "root": { "leaf": { "pane": 1 } }, "focused": 1, "name": "first" });
    if let Some(panel) = panel {
        first["panel"] = panel;
    }
    let second = json!({ "root": { "leaf": { "pane": 2 } }, "focused": 2, "name": "second" });
    json!({ "server_id": 7, "active": 1, "tabs": [first, second], "files": true, "files_width": 300.0 }).to_string()
}

fn names(state: &State) -> Vec<Option<&str>> {
    state.tabs.iter().map(|tab| tab.name.as_deref()).collect()
}

#[test]
fn a_panel_is_written_with_what_is_not_the_beginning_and_a_tab_that_has_none_says_nothing() {
    let text = layout(Some(json!({ "width": 380.0, "page": "branch" })));
    let state = load("written", &text);
    assert_eq!(state.tabs[0].panel, Some(PanelState { width: Some(380.0), ratio: None, page: Some("branch".into()) }));
    assert_eq!(state.tabs[1].panel, None, "a tab that says nothing has none");
    let again = serde_json::to_value(&state).unwrap();
    assert_eq!(again["tabs"][0]["panel"], json!({ "width": 380.0, "page": "branch" }));
    assert!(again["tabs"][1].get("panel").is_none(), "a tab with none writes no key: {}", again["tabs"][1]);
    // A panel with nothing in it is a panel that says only that it is there.
    let empty = serde_json::to_value(PanelState::default()).unwrap();
    assert_eq!(empty, json!({}));
    // The window's own width and page are still written (an older build reads them): the panel of a tab does not take them away.
    assert_eq!(again["files_width"], json!(300.0));
}

#[test]
fn a_layout_from_before_has_no_panel_in_any_tab() {
    let state = load("before", &layout(None));
    assert_eq!(names(&state), [Some("first"), Some("second")]);
    assert!(state.tabs.iter().all(|tab| tab.panel.is_none()));
    assert_eq!(state.files_width, Some(300.0), "the window's width is where it was");
}

#[test]
fn a_panel_that_this_build_cannot_read_costs_the_panel_and_not_the_tab() {
    let spoiled = [
        json!("wide"),
        json!(5),
        json!(true),
        // Mended to the new fact (his A1089a, rule 8): a list of three reads as the three keys of the panel one after the other (width, share, page) since the share became the second, so the list that
        // cannot be read is one of four.
        json!([1, 2, 3, 4]),
        json!(null),
        json!({ "width": "wide" }),
        json!({ "width": [1], "page": {} }),
        json!({ "width": null, "page": 5 }),
        json!({ "page": ["branch"] }),
        json!({ "width": {"a": 1}, "page": "changes" }),
        json!({ "unknown": true }),
    ];
    for panel in spoiled {
        let state = load("spoiled", &layout(Some(panel.clone())));
        assert_eq!(names(&state), [Some("first"), Some("second")], "{panel}: both tabs are there");
        assert_eq!(state.active, 1, "{panel}: the tab in front is the same");
        let kept = state.tabs[0].panel.clone().unwrap_or_default();
        // What can be read of it is read, and the rest is nothing: no width that is not a number, no page that is not a word.
        assert!(kept.width.is_none() || panel.get("width").is_some_and(Value::is_number), "{panel}: {kept:?}");
        assert!(kept.page.is_none() || panel.get("page").is_some_and(Value::is_string), "{panel}: {kept:?}");
    }
}

#[test]
fn a_part_of_a_panel_that_cannot_be_read_costs_that_part() {
    let state = load("parts", &layout(Some(json!({ "width": "wide", "page": "changes" }))));
    assert_eq!(state.tabs[0].panel, Some(PanelState { width: None, ratio: None, page: Some("changes".into()) }), "the page stays when the width is no number");
    let state = load("parts", &layout(Some(json!({ "width": 410.0, "page": 7 }))));
    assert_eq!(state.tabs[0].panel, Some(PanelState { width: Some(410.0), ratio: None, page: None }), "the width stays when the page is no word");
}

#[test]
fn a_width_that_is_far_out_of_range_is_kept_as_a_number_and_cut_where_it_is_drawn() {
    // 1e99 does not fit in a number of four bytes: it reads as one that is not finite, which the window does not believe (`TabPanel`).
    let state = load("huge", &layout(Some(json!({ "width": 1e99, "page": "changes" }))));
    assert_eq!(names(&state), [Some("first"), Some("second")]);
    let panel = state.tabs[0].panel.clone().expect("the page is read");
    assert_eq!(panel.page.as_deref(), Some("changes"));
    assert!(panel.width.is_none_or(|width| width > 0.0), "{panel:?}");
    let state = load("huge", &layout(Some(json!({ "width": 5_000_000.0 }))));
    assert_eq!(state.tabs[0].panel.clone().and_then(|panel| panel.width), Some(5_000_000.0), "a width that is large is a number: it is cut when it is drawn");
}

#[test]
fn a_hundred_tabs_with_a_panel_each_come_back_each_with_its_own() {
    let tabs: Vec<Value> = (1..=100u32)
        .map(|n| {
            json!({ "root": { "leaf": { "pane": n } }, "focused": n, "name": format!("tab {n}"),
                    "panel": { "width": 200.0 + n as f64, "page": if n % 2 == 0 { "changes" } else { "branch" } } })
        })
        .collect();
    let state = load("hundred", &json!({ "server_id": 7, "active": 0, "tabs": tabs }).to_string());
    assert_eq!(state.tabs.len(), 100);
    for (ix, tab) in state.tabs.iter().enumerate() {
        let n = ix as f32 + 1.0;
        let panel = tab.panel.clone().unwrap();
        assert_eq!(panel.width, Some(200.0 + n), "tab {n}");
        assert_eq!(panel.page.as_deref(), Some(if ix % 2 == 1 { "changes" } else { "branch" }), "tab {n}");
    }
}

/// His A1089a: the panel's width is a share of the room (`ratio`), and the key of points is what a layout from before has. A tab's panel and the window's own are written with the share only, a layout
/// that has both is read with both (the window decides which it takes), and a share or a tree width that is no number costs that key and nothing else. The shares here are ones that a number of four
/// bytes holds exactly (a quarter, three eighths): 0.42 is another number once it has been through one.
#[test]
fn the_share_of_the_room_is_written_without_the_width_in_points_and_a_bad_one_costs_only_itself() {
    let text = layout(Some(json!({ "ratio": 0.375, "page": "branch" })));
    let state = load("ratio", &text);
    assert_eq!(state.tabs[0].panel, Some(PanelState { width: None, ratio: Some(0.375), page: Some("branch".into()) }));
    let again = serde_json::to_value(&state).unwrap();
    assert_eq!(again["tabs"][0]["panel"], json!({ "ratio": 0.375, "page": "branch" }), "the share is written and no width in points beside it");
    // The window's share and its tree: written when they were made, and read back.
    let text = json!({ "server_id": 7, "active": 0, "tabs": [], "files": true, "files_ratio": 0.25, "files_tree_width": 260.0 }).to_string();
    let state = load("window", &text);
    assert_eq!((state.files_ratio, state.files_tree_width, state.files_width), (Some(0.25), Some(260.0), None));
    let again = serde_json::to_value(&state).unwrap();
    assert_eq!((&again["files_ratio"], &again["files_tree_width"]), (&json!(0.25), &json!(260.0)));
    assert!(again.get("files_width").is_none(), "no width in points is written once there is a share: {again}");
    // A layout that says nothing of either writes neither.
    let state = load("none", &json!({ "server_id": 7, "active": 0, "tabs": [], "files": true }).to_string());
    let again = serde_json::to_value(&state).unwrap();
    assert!(again.get("files_ratio").is_none() && again.get("files_tree_width").is_none(), "{again}");
    // What cannot be read costs that key: the layout, the page and the other key are as they were.
    for bad in [json!("half"), json!([0.4]), json!({ "a": 1 }), json!(null), json!(true)] {
        let text = json!({ "server_id": 7, "active": 0, "tabs": [], "files": true, "files_ratio": bad, "files_tree_width": bad, "files_width": 310.0 }).to_string();
        let state = load("bad", &text);
        assert_eq!((state.files, state.files_width), (true, Some(310.0)), "{bad}: the rest of the layout is read");
        assert_eq!((state.files_ratio, state.files_tree_width), (None, None), "{bad}: and the keys that are no number are none");
        let panel = layout(Some(json!({ "ratio": bad, "page": "changes" })));
        let state = load("bad-panel", &panel);
        assert_eq!(state.tabs[0].panel, Some(PanelState { width: None, ratio: None, page: Some("changes".into()) }), "{bad}: the page stays when the share is no number");
    }
}
