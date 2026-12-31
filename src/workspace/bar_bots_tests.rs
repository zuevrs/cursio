//! Exercise the horizontal entry point without launching a provider.
use super::*;
use crate::testkit::assistants::of_project;
use crate::workspace::assistants_tests::{changed, found_agents, project_folder, scene, with};
use crate::workspace::popover_kit::{arrived, click, click_at, spots};
use crate::workspace::profile_tab::NoProgramsOnPath;
use gpui_kit::TestAppContext;

#[test]
fn questions_take_priority_over_work_and_finished_turns_do_not_signal_work() {
    use Pulse::*;
    assert_eq!(strip_pulse([]), Quiet);
    assert_eq!(strip_pulse([Failed, Done, Quiet]), Quiet);
    assert_eq!(strip_pulse([Working, Done]), Working);
    assert_eq!(strip_pulse([Working, Waiting]), Waiting);
    assert_eq!(strip_pulse([Waiting, Working]), Waiting);
}

#[gpui_kit::test]
fn settings_open_for_the_selected_bot_without_entering_a_thread(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "bar-bot-settings", &[(78965, "outside")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("bar-bot-settings");
    let id = store.create(of_project("River", &root.to_string_lossy())).unwrap();
    with(cx, handle, &ws, |ws, _, _| ws.config.tabs = crate::config::TabsLayout::Horizontal);
    changed(cx, &ws);
    click(cx, handle, "", "bar-bots");
    arrived(cx, handle, "bar-");
    click(cx, handle, "bar-", &format!("bar-bot-{}-settings", id.as_str()));
    arrived(cx, handle, "assistant-sheet");
    with(cx, handle, &ws, |ws, _, _| {
        assert!(ws.sidebar.menu.is_none());
        assert!(ws.assistants.sheet.is_some());
        assert_eq!(ws.tabs.len(), 1);
    });
    click_at(cx, handle, 4.0, 300.0);
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_none()));
}

#[gpui_kit::test]
fn the_empty_menu_offers_both_creation_paths_and_dismisses(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, _store) = scene(cx, "bar-bot-create", &[(78966, "outside")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    with(cx, handle, &ws, |ws, _, _| ws.config.tabs = crate::config::TabsLayout::Horizontal);
    changed(cx, &ws);
    click(cx, handle, "", "bar-bots");
    arrived(cx, handle, "bar-");
    let rows = spots(cx, handle, "bar-");
    assert!(rows.contains_key("bar-new-bot") && rows.contains_key("bar-new-room"));
    click_at(cx, handle, 4.0, 300.0);
    assert!(ws.read_with(cx, |ws, _| ws.sidebar.menu.is_none()));
    click(cx, handle, "", "bar-bots");
    arrived(cx, handle, "bar-");
    click(cx, handle, "bar-", "bar-new-bot");
    arrived(cx, handle, "assistant-sheet");
    assert!(ws.read_with(cx, |ws, _| ws.assistants.sheet.is_some()));
    click_at(cx, handle, 4.0, 300.0);
    click(cx, handle, "", "bar-bots");
    arrived(cx, handle, "bar-");
    click(cx, handle, "bar-", "bar-new-room");
    assert!(spots(cx, handle, "room-").contains_key("room-name"));
}
