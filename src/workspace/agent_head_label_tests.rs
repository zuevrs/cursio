//! The name of the agent in the head of a Thread's pane (b632, `fix171`): a plain label where the foot of the Thread has the row `Agent` of the model's
//! menu (the same list, one way in), and the door that it always was where the foot has none: an agent whose chip opens one list, a Thread whose agent is
//! not up (not begun, ended, none found) and a Thread on another computer. The row over the field of an empty Thread keeps its door, and so does the
//! hand-off door of an agent's own screen. No agent runs: the panes are stand-ins whose session is closed.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::popover_kit::spots;
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::chat;
use crate::chat::Event as Said;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const THREAD: PaneId = 83;
const SHELL: PaneId = 84;

fn setting(id: &str, name: &str, category: &str, current: &str, choices: &[(&str, &str)]) -> chat::Setting {
    chat::Setting {
        id: id.into(),
        name: name.into(),
        category: category.into(),
        current: current.into(),
        choices: choices.iter().map(|(value, name)| chat::Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    }
}

fn models() -> chat::Setting {
    setting("model", "Model", "model", "sonnet", &[("sonnet", "Claude Sonnet 4.5"), ("opus", "Claude Opus 4.1"), ("haiku", "Claude Haiku 4.5")])
}

/// What a Claude Thread says it can change: the model, how much it thinks and the mode. The chip of such a Thread opens the first menu.
fn three_things() -> Said {
    Said::Settings {
        items: vec![
            models(),
            setting("effort", "Thinking", "thought_level", "high", &[("low", "Low"), ("medium", "Medium"), ("high", "High")]),
            setting("mode", "Mode", "mode", "default", &[("default", "Default"), ("acceptEdits", "Accept Edits"), ("plan", "Plan")]),
        ],
    }
}

/// What an agent says that has only its models to choose among: its chip opens that list at once, with no first menu.
fn only_models() -> Said {
    Said::Settings { items: vec![models()] }
}

fn tell(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId, said: &[Said]) {
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(said, cx));
    });
    cx.run_until_parked();
}

/// Whether the name in the head of the pane is a door, by the window's rule and by what is drawn (the caret `pane-head-door-N` is inside the name).
fn head_of(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, id: PaneId) -> (bool, bool) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let drawn = spots(cx, handle, "pane-head-");
    assert!(drawn.contains_key(&format!("pane-head-name-{id}")), "the head has its name whatever it is: {drawn:?}");
    let rule = cx.update(|cx| ws.read(cx).head_name_is_door(id, cx));
    (rule, drawn.contains_key(&format!("pane-head-door-{id}")))
}

#[gpui_kit::test]
fn the_name_in_the_head_is_a_plain_label_where_the_foot_has_the_row_agent_and_a_door_where_it_has_not(cx: &mut TestAppContext) {
    let home = TestHome::new("head-label");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "cursio"), (SHELL, "zsh")], false);
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    // A Thread that has said nothing of what it can change has no chip in its foot, so no row: the head is the door.
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "no settings, no foot to hold the row: the name is a door, with its caret");
    // Three things to choose among: the chip opens the first menu, which has the row, and the head is only the mark and the name.
    tell(cx, &ws, THREAD, &[three_things()]);
    cx.update(|cx| assert!(ws.read(cx).has_head_door(THREAD, cx), "the room over the field of an empty Thread still has its door"));
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false), "the foot has the row: no caret");
    // One list only: the chip opens it at once and has no row, so the head is the door.
    tell(cx, &ws, THREAD, &[only_models()]);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "a chip of one list has no row: the head is the way");
    tell(cx, &ws, THREAD, &[three_things()]);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false), "and the label is back when the foot has the row again");
    // A shell has no door of any kind.
    assert!(!cx.update(|cx| ws.read(cx).head_name_is_door(SHELL, cx)), "a shell's head is no door of the agents' list");
}

#[gpui_kit::test]
fn a_press_on_the_label_opens_nothing_and_the_foot_row_is_the_way(cx: &mut TestAppContext) {
    let home = TestHome::new("head-label-press");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "cursio")], false);
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    tell(cx, &ws, THREAD, &[three_things()]);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false));
    super::popover_kit::click(cx, handle, "pane-head-", &format!("pane-head-name-{THREAD}"));
    cx.update(|cx| assert!(ws.read(cx).pane_menu.is_none(), "the label opens no list: that is the foot's"));
    // The list that the foot's row opens is the window's own (`agent_list_for`), and a pick of it is the window's (`pick_agent`): the label took nothing of them.
    cx.update(|cx| assert!(ws.read(cx).agent_list_for(THREAD, cx).is_some()));
}

#[gpui_kit::test]
fn a_thread_that_has_ended_or_has_no_agent_keeps_the_door_in_its_head(cx: &mut TestAppContext) {
    let home = TestHome::new("head-label-ended");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "cursio")], false);
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    tell(cx, &ws, THREAD, &[three_things()]);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false));
    // The agent is gone: its foot has no chip, and the head is the way on to another agent.
    tell(cx, &ws, THREAD, &[Said::Over]);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "an ended Thread has no foot row: the door is in the head");
    // A Thread with no agent in it (none was found): its room says so, the list opens at once, and the head is its door too.
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&THREAD].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Said::Reset], cx);
            terminal.seed_agentless("/w".to_string(), cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "an agentless Thread has no foot to hold the row: its head is a door");
}

#[gpui_kit::test]
fn a_thread_on_another_computer_keeps_the_door_the_window_gave_it(cx: &mut TestAppContext) {
    let home = TestHome::new("head-label-far");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(THREAD, "cursio")], true);
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    tell(cx, &ws, THREAD, &[three_things()]);
    cx.update(|cx| {
        let ws = ws.read(cx);
        assert!(!ws.is_switchable_thread(THREAD, cx), "the agents of another computer are not looked into from here");
        // Its chip has no row (no list), and the head's door is what it was: the hand-off where there is one, and none where there is none.
        assert_eq!(ws.head_name_is_door(THREAD, cx), ws.has_head_door(THREAD, cx));
    });
}
