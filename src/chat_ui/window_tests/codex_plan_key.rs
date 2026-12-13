//! Shift-Tab in the field of a Codex Thread (`key_steps`): Codex's own screen walks its collaboration mode, Default and Plan, with that key and leaves the permission presets to its permissions
//! page, so the key asks the agent for the other collaboration mode and asks for nothing else. An adapter that lists no collaboration mode has no plan to switch, and the key steps the preset
//! as it did. No agent runs: its settings are the real payload that the fixtures keep, and what the window asks of it is read with `said_so`.

use super::key_steps::{agent_says, in_the_field, key, set};
use super::*;
use crate::testkit::chat_options::fixtures;

fn hello() -> Event {
    Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// The real payload of Codex with the collaboration mode that is given, as the agent says it.
fn settings(collaboration: &str) -> Event {
    let mut said = fixtures::codex_new();
    said["configOptions"][1]["currentValue"] = serde_json::json!(collaboration);
    Event::Settings { items: fixtures::learned(&said) }
}

#[gpui_kit::test]
fn shift_tab_in_a_codex_thread_asks_for_the_other_collaboration_mode_and_for_no_other_setting(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_the_field(cx, vec![hello(), settings("default")]);
    for (now, next) in [("default", "plan"), ("plan", "default"), ("default", "plan")] {
        agent_says(cx, &terminal, &view, settings(now));
        forget_told();
        key(cx, handle, "shift-tab");
        assert_eq!(said_so(), vec![set("collaboration_mode", next)], "Shift-Tab with `{now}` on asks for `{next}` and leaves the preset where it is");
    }
}

#[gpui_kit::test]
fn shift_tab_in_a_codex_thread_that_lists_no_collaboration_mode_steps_the_preset_as_it_did(cx: &mut TestAppContext) {
    let mut said = fixtures::codex_new();
    said["configOptions"].as_array_mut().expect("the options are a list").retain(|option| option["id"] != "collaboration_mode");
    let (_guard, handle, _terminal, _view) = in_the_field(cx, vec![hello(), Event::Settings { items: fixtures::learned(&said) }]);
    key(cx, handle, "shift-tab");
    // `agent` is on; the preset after it asks about nothing and is passed over, so the walk goes round to the first.
    assert_eq!(said_so(), vec![set("mode", "read-only")]);
}
