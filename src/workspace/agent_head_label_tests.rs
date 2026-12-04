//! The name of the agent in the head of a Thread's pane (b632, `fix171`): a plain label where the foot of the Thread has the row `Agent` of the model's
//! menu (the same list, one way in), and the door that it always was where the foot has none: an agent whose chip opens one list, a Thread whose agent is
//! not up and not on its way (ended, none found, waiting for a sign-in) and a Thread on another computer. A Thread whose agent IS on its way has the
//! head that its foot will have, from its first frame (`fix179` t7: it was the door until the chip came, and the plain label after). The row over the
//! field of an empty Thread keeps its door, and so does the hand-off door of an agent's own screen. No agent runs: the panes are stand-ins whose
//! session is closed.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::popover_kit::spots;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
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

/// What an agent says that has only its models to choose among: where more than one agent is ready its chip is the first menu with its row of tabs, as every agent's is
/// (his A994 on b2224, b2257 and b2320); where one agent alone is ready it opens that list at once, with no first menu (`chat_ui::window_tests::one_list_tabs` holds that half,
/// with the list of agents told by hand: a window that looks at the computer cannot make one agent ready on a computer that has several).
fn only_models() -> Said {
    Said::Settings { items: vec![models()] }
}

/// What an agent says that is up and has nothing to change: it has no chip in its foot, so no row of the first menu, on any computer and with any number of agents ready. This is the
/// foot whose head stays the door (before his A994 a chip of one list was one too).
fn nothing_to_change() -> Said {
    Said::Settings { items: Vec::new() }
}

/// Two agents besides the one in the Thread, which every computer then has ready (a program of the name is found first): the window's list of agents has its row of tabs, which is where
/// a chip of one list is the first menu (`model_menu::opens_in_thread`).
fn two_agents_are_ready() -> crate::testkit::programs_first::First {
    crate::testkit::programs_first::with(&["codex", "opencode"])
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
    let _ready = two_agents_are_ready();
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "cursio"), (SHELL, "zsh")], false);
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    // A Thread that has said nothing of what it can change has no chip in its foot, so no row: the head is the door.
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "no settings, no foot to hold the row: the name is a door, with its caret");
    // Three things to choose among: the chip opens the first menu, which has the row, and the head is only the mark and the name.
    tell(cx, &ws, THREAD, &[three_things()]);
    cx.update(|cx| assert!(ws.read(cx).has_head_door(THREAD, cx), "the room over the field of an empty Thread still has its door"));
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false), "the foot has the row: no caret");
    // One list only, in a window where more than one agent is ready: the chip is the first menu with its row of tabs as every agent's is, so the foot has the row and the head is only
    // the mark and the name. MENDED to his A994 (the landing of b2224, b2257 and b2320 did not run this test): it said "a chip of one list has no row: the head is the door".
    tell(cx, &ws, THREAD, &[only_models()]);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false), "a chip of one list has the row where two agents are ready: the head is only the name");
    // An agent that has nothing to change has no chip: no row, and the head is the way on.
    tell(cx, &ws, THREAD, &[nothing_to_change()]);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "no chip, no row: the head is the way");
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

/// A pane that shows a Thread of the agent `who` whose agent is on its way (`Hello { ready: false }`): it has said nothing yet of what it can change, so its
/// foot has no chip, and it is the start that a switch or a new tab shows for a moment.
fn starts_a_thread(ws: &Entity<Workspace>, id: PaneId, who: &str, home: &TestHome, cx: &mut TestAppContext) {
    let (who, cwd) = (who.to_string(), home.project().to_string_lossy().into_owned());
    tell(cx, ws, id, &[Said::Reset, Said::Hello { who, cwd, ready: false, session: None }]);
}

/// What an agent tells when it is up, in its engine's order: what it can change, then that it is ready.
fn is_up(settings: Said, who: &str, home: &TestHome) -> Vec<Said> {
    let (who, cwd) = (who.to_string(), home.project().to_string_lossy().into_owned());
    vec![settings, Said::Hello { who, cwd, ready: true, session: Some("agent-head-start".into()) }]
}

#[gpui_kit::test]
fn a_thread_that_starts_has_the_head_that_it_will_have_from_its_first_frame(cx: &mut TestAppContext) {
    // fix179 t7 (b693): the foot of a Thread that starts has no chip (nothing is known of what the agent can change), and a head that went by that was
    // a door in the first frames and a plain label from the moment the agent was up: `switch_cover_gui.sh` found a head that was not the same in
    // every picture of a switch. The head is the form of what the foot WILL have, and it keeps it all through the start.
    let home = TestHome::new("head-label-starts");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "cursio")], false);
    starts_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    cx.update(|cx| {
        let (ready, over) = ws.read(cx).panes[&THREAD].terminal.read(cx).chat().map(|log| (log.ready, log.over)).expect("the pane has its Thread");
        assert!(!ready && !over, "the agent is on its way: no chip in the foot yet");
    });
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false), "the first frame of the start has the plain label that the foot will have");
    tell(cx, &ws, THREAD, &is_up(three_things(), "Claude Code", &home));
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false), "and the same head once the agent is up: nothing moves at the moment it is");
}

#[gpui_kit::test]
fn the_head_of_a_start_is_the_shape_that_the_agents_foot_had_the_last_time_it_was_up(cx: &mut TestAppContext) {
    let home = TestHome::new("head-label-remembers");
    let _ready = two_agents_are_ready();
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "cursio")], false);
    // An agent seen for the first time: the foot that nearly every agent has, the one with the row.
    starts_a_thread(&ws, THREAD, "Gemini", &home, cx);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false), "an agent never seen has the foot that the others have");
    // It turns out to have nothing to change, so no chip and no row: the foot says so, and the head is the way on from then. MENDED to his A994: the agent of this part had one list only,
    // which is the first menu with its row where more than one agent is ready.
    tell(cx, &ws, THREAD, &is_up(nothing_to_change(), "Gemini", &home));
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "once up, the foot's own word is the head's");
    // Its next start, in this window, is a door from the first frame: it is what the foot of that agent was.
    starts_a_thread(&ws, THREAD, "Gemini", &home, cx);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "an agent whose foot has no chip starts with its door");
    // Another agent has its own foot, not this one's.
    starts_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false), "what one agent's foot was says nothing of another's");
    tell(cx, &ws, THREAD, &is_up(three_things(), "Claude Code", &home));
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false));
    starts_a_thread(&ws, THREAD, "Gemini", &home, cx);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "each agent keeps its own");
}

#[gpui_kit::test]
fn a_start_that_does_not_come_up_or_waits_for_a_sign_in_keeps_the_door_in_the_head(cx: &mut TestAppContext) {
    let home = TestHome::new("head-label-start-fails");
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "cursio")], false);
    starts_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false));
    // The agent asks to be signed in first: no foot, no row, and the person is not left with the one agent.
    tell(cx, &ws, THREAD, &[Said::Login { on: true }]);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "a Thread that waits for a sign-in has no foot: the head is its door");
    tell(cx, &ws, THREAD, &[Said::Login { on: false }]);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (false, false), "and the start goes on with the head it had");
    // The program ends before it was ever up: the start is not on its way any more, and the head is the way on to another agent.
    tell(cx, &ws, THREAD, &[Said::Over]);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "an agent that did not come up leaves the door in the head");
}

/// A pane in the Terminal form that a switch is opening as `to` for `agent`: the card is up, and the program of the pane has not said a word of a Thread.
fn is_being_switched(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId, to: Form, agent: &str) {
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            let held = switch_cover::Switching::new(to, agent, agent.to_string(), widgets::Face::Logo("omp"), widgets::Tint::from(0x5b8def), Instant::now());
            ws.panes.get_mut(&id).expect("the pane").switching = Some(held);
        })
    });
}

fn has_the_row(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId) -> bool {
    cx.update(|cx| ws.read(cx).foot_has_agent_row(id, cx))
}

#[gpui_kit::test]
fn a_pane_that_a_switch_is_opening_as_a_thread_has_the_foot_of_its_agent_before_the_thread_has_said_a_word(cx: &mut TestAppContext) {
    // fix179 t7, the first pictures of the cover: `switch_cover_gui.sh` still found a head that changed between the first picture of a switch to a Thread
    // and the later ones, for the pane has no conversation to ask until its program has said the first word (`Terminal::chat` is none), and a pane that
    // is no Thread has no foot and so no row. The pane that a switch is opening wears the head that the Thread it opens will have, as a Thread that starts does.
    const OPENING: PaneId = 85;
    let home = TestHome::new("head-label-opening");
    let _ready = two_agents_are_ready();
    let (_guard, handle, ws) = window_of(cx, &home, &[(THREAD, "cursio"), (OPENING, "zsh")], false);
    assert!(!has_the_row(cx, &ws, OPENING), "a pane that is no Thread and is opening nothing has no foot");
    // The agent was never seen: the foot that nearly every agent has.
    is_being_switched(cx, &ws, OPENING, Form::Chat, "omp");
    assert!(cx.update(|cx| ws.read(cx).panes[&OPENING].terminal.read(cx).chat().is_none()), "the Thread has not said a word");
    assert!(has_the_row(cx, &ws, OPENING), "opening a Thread of an agent never seen: the head is the one that its foot will have, the row");
    // The way to the agent's own screen opens no Thread, and its head is its screen's.
    is_being_switched(cx, &ws, OPENING, Form::Terminal, "omp");
    assert!(!has_the_row(cx, &ws, OPENING), "the agent's own screen has no foot");
    // The same agent, seen up in another pane with no chip: its foot had no row, and the pane that opens a Thread of it has its door. MENDED to his A994: the agent said one list here, which is
    // the first menu with its row where more than one agent is ready.
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    tell(cx, &ws, THREAD, &[nothing_to_change()]);
    assert_eq!(head_of(cx, handle, &ws, THREAD), (true, true), "the Thread of Claude Code is up with nothing to change: its head is a door, and it is remembered");
    is_being_switched(cx, &ws, OPENING, Form::Chat, "Claude Code");
    assert!(!has_the_row(cx, &ws, OPENING), "a pane that opens a Thread of that agent has the door that its foot had");
    // Another agent's foot is its own.
    is_being_switched(cx, &ws, OPENING, Form::Chat, "omp");
    assert!(has_the_row(cx, &ws, OPENING), "what one agent's foot was says nothing of another's");
    // The switch is over: the pane is what it is, and a pane with no Thread has no foot.
    cx.update(|cx| ws.update(cx, |ws, _| ws.panes.get_mut(&OPENING).expect("the pane").switching = None));
    assert!(!has_the_row(cx, &ws, OPENING), "a pane that is switched no more has no foot again");
}
