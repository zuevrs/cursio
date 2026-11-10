//! `New Manager` of the palette: a new Thread of the agent that New Thread takes, marked as a Manager, with the brief on its line and nothing sent. The windows
//! are GPUI's test platform whose session is closed: nothing is spawned, and the agents of the catalogue are the config's own (`sh` is on every machine; a name
//! that is nowhere is not).

use super::first_thread_tests::opened;
use super::*;
use crate::config::NewTabOpens;
use gpui_kit::TestAppContext;

fn run_new_manager(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::NewManager, window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn new_manager_opens_a_thread_of_the_agent_a_new_thread_takes_marks_it_and_puts_the_brief_on_its_line_and_sends_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", crate::testkit::PROGRAM_HERE), ("Beta", crate::testkit::PROGRAM_HERE)]);
    let tabs_before = cx.update(|cx| workspace.read(cx).tabs.len());
    run_new_manager(cx, handle, &workspace);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(ws.tabs.len(), tabs_before + 1, "a tab of its own");
        let pane = ws.tabs[ws.active].focused;
        assert!(ws.session.is_manager(pane), "marked a Manager");
        let terminal = ws.panes[&pane].terminal.read(cx);
        assert!(terminal.initial_command().is_some_and(|line| line.contains("acp --name \"Alpha\"")), "the agent that New Thread takes: {:?}", terminal.initial_command());
        let chat = ws.panes[&pane].chat.clone().expect("a Thread");
        let draft = chat.read(cx).draft(cx);
        assert!(draft.starts_with(&crate::manager::brief_words()), "the brief is on its line: {draft}");
        assert!(draft.ends_with(' ') && !draft.contains('\n'), "one line, to be read and sent by the person: {draft:?}");
        let said = terminal.chat().map_or(0, |log| log.items.len());
        assert_eq!(said, 0, "nothing was sent: the Thread is as empty as a new one");
    });
}

#[gpui_kit::test]
fn with_no_agent_ready_nothing_opens_and_nothing_is_marked(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = opened(cx, Some(NewTabOpens::Thread), &[("Alpha", "no-such-agent-anywhere-214")]);
    let tabs_before = cx.update(|cx| workspace.read(cx).tabs.len());
    run_new_manager(cx, handle, &workspace);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(ws.tabs.len(), tabs_before, "no tab for an agent that is not here");
        assert!(ws.panes.keys().all(|pane| !ws.session.is_manager(*pane)), "no pane was marked");
    });
}

#[test]
fn the_row_reads_new_manager_has_no_key_and_is_found_by_the_words_a_person_asks_for_it_by() {
    assert_eq!(Command::NewManager.title(), "New Manager");
    assert_eq!(Command::NewManager.key_id(), None, "no key of its own");
    assert!(Command::ALL.contains(&Command::NewManager), "it is a row of the palette");
    for word in ["manager", "orchestrate", "team"] {
        assert!(Command::NewManager.keywords().contains(word), "a person who types {word} finds it");
    }
    assert!(!Command::NewManager.is_setting() && !Command::NewManager.opens_a_list());
}
