//! The window-level tests of a press of a pane's switch (Thread | Terminal) while the other form is still opening: it goes back to the
//! form the person came from, at its session, and is never taken for nothing (`forms::press_of_switch`, `Workspace::switch_back`). A
//! window of GPUI's test platform holds a workspace whose pane is a stand-in (a closed session, nothing is spawned): Claude Code in one
//! form or the other, a press, and what the pane is after each. The card has "come in" when the test says so (`let_card_in` moves the
//! press into the past), because the clock of the window is the wall's and a test does not wait for it.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{self, window};
use super::*;
use crate::chat;
use crate::sessions::Product;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};

/// What the Thread of Claude Code is configured to be in these tests: a stand-in, never `npx`, never the real agent.
const STAND_IN: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp";

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What a Thread of Claude Code at `session` is typed into a shell as, by the window (with the tools the settings say).
pub(super) fn thread_command(session: &str) -> String {
    format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume {session} --tools panes -- /tmp/standin-claude-acp\r")
}

/// What Claude Code at `session`, in its own screen, is typed into a shell as.
pub(super) fn terminal_command(session: &str) -> String {
    format!("{}\r", Product::Claude.terminal(Some(session)).expect("Claude Code can go back to a session"))
}

/// A screen agent that has said it is at work, as its hook does (`Incoming::Info`: a number of its own, 1 and up). The window's own word for a screen that is only starting up
/// again (`Terminal::mark_resuming`, serial 0) is not this, and the press of the switch does not ask about it (`resuming_is_not_a_turn`).
pub(super) fn at_work(terminal: &mut crate::terminal::Terminal, agent: &str, session: &str) {
    terminal.status = Some(crate::wire::PaneStatus {
        state: crate::wire::AgentState::Working,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: Some(agent.to_string()),
        subagents: Vec::new(),
        session: Some(session.to_string()),
        doing: None,
    });
}

/// A window with one tab and one pane in it, `pane`: Claude Code in `form`, at `session`, at work when `working`. Nothing of it is started.
pub(super) fn scene(cx: &mut TestAppContext, pane: PaneId, form: Form, session: &str, working: bool) -> Scene {
    let session = session.to_string();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: "Claude Code".to_string(), command: STAND_IN.to_string() });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        ws.panes[&pane].terminal.update(cx, |terminal, cx| match form {
            // The program in the pane tells a conversation: it is a Thread (what it has said is kept under its session and its folder).
            Form::Chat => {
                let mut told = vec![
                    chat::Event::Reset,
                    chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp/project".into(), ready: true, session: Some(session) },
                ];
                if working {
                    told.push(chat::Event::Started);
                }
                terminal.hears(&told, cx);
            }
            // The agent in front is `claude`, in the session it was started to go back to.
            Form::Terminal => {
                terminal.process = Some("claude".to_string());
                terminal.resumes(session.clone());
                if working {
                    at_work(terminal, "Claude Code", &session);
                }
            }
        });
        ws
    })
}

/// Runs `run` on the workspace of the scene, in its window.
pub(super) fn with<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    workspace: &Entity<Workspace>,
    run: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> R {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| run(ws, window, cx))).expect("the window is open")
}

pub(super) fn focused(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| workspace.read(cx).tabs[0].focused)
}

/// The card of the pane `pane` has been up for `by`: the press that began its switch moves into the past.
fn let_card_in(ws: &mut Workspace, pane: PaneId, by: Duration) {
    let held = ws.panes.get_mut(&pane).and_then(|pane| pane.switching.as_mut()).expect("the pane is switched");
    held.since = Instant::now().checked_sub(by).expect("the clock is older than that");
}

/// What was typed into the shell of the pane when it began.
pub(super) fn command_of(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> String {
    ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string()
}

/// What the foot line of the pane says.
fn note_of(ws: &Workspace, pane: PaneId) -> Option<String> {
    ws.panes[&pane].note.as_ref().map(|note| note.text.clone())
}

/// What a switched pane wears, as a script reads it: the name of its head and the tile of its tab (the first two things of the report).
fn worn(ws: &Workspace, pane: PaneId, cx: &gpui_kit::App) -> String {
    let report = ws.switching_report(pane, cx).expect("the pane is switched");
    let (_, rest) = report.split_once(": ").expect("the report says where it goes first");
    rest.split(", ").take(2).collect::<Vec<_>>().join(", ")
}

/// How many panes of the window are in `session`: it is never in two agents at once.
fn panes_in(ws: &Workspace, session: &str, cx: &gpui_kit::App) -> usize {
    ws.panes.values().filter(|pane| pane.terminal.read(cx).session() == Some(session)).count()
}

/// A click of the left button, as the mouse makes it, that is the `count`-th of a run of clicks (`ClickEvent::click_count`).
fn click_counted(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), count: usize) {
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: count, first_mouse: false }
                .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: count }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Where the control of this name is, after a frame has been drawn.
fn centre_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    for _ in 0..6 {
        popover_kit::spots(cx, handle, "pane-");
        if let Some(at) = crate::probe::centre(name) {
            return at;
        }
    }
    panic!("{name} is not drawn; what is: {:?}", popover_kit::drawn(cx, handle, "pane-"));
}

#[gpui_kit::test]
fn a_press_after_the_card_is_in_goes_back_to_the_thread_at_its_session(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 40, Form::Chat, "back-to-thread", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        let name = ws.head_name(40, cx);
        // The Thread is switched to the Terminal: the card is up, with the Terminal opening at the session.
        ws.switch_form_with(40, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 40);
        assert_eq!(command_of(ws, opening, cx), terminal_command("back-to-thread"));
        let flight = ws.flight_of(opening, cx).expect("the Terminal is on its way");
        assert!(flight.way_back && !flight.ended && flight.opening == Form::Terminal, "{flight:?}");
        let worn_then = worn(ws, opening, cx);

        // The press that began it is still going on while the card comes in: a press in that time is part of it.
        ws.switch_form_with(opening, Some(Form::Chat), false, window, cx);
        assert_eq!(ws.tabs[0].focused, opening, "a press inside the time the card takes to come in is not a way back");

        // The card is in: the press goes back to the Thread, at its session, in the place of the pane that was opening.
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.switch_form_with(opening, Some(Form::Chat), false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening, "the pane is replaced");
        assert!(!ws.panes.contains_key(&opening), "the form that was opening is let go of");
        assert_eq!(command_of(ws, back, cx), thread_command("back-to-thread"), "the Thread is asked to go back to its session");
        assert_eq!(ws.panes[&back].terminal.read(cx).session(), Some("back-to-thread"));
        assert_eq!(panes_in(ws, "back-to-thread", cx), 1, "the session is in one agent, never two");
        // It wears the name and the tile it had, while it opens, and the card now says that the Thread is opening.
        assert_eq!(ws.head_name(back, cx), name);
        assert_eq!(worn(ws, back, cx), worn_then);
        let again = ws.flight_of(back, cx).expect("the Thread is on its way");
        assert_eq!(again.opening, Form::Chat);
    });
}

#[gpui_kit::test]
fn a_press_after_the_card_is_in_goes_back_to_the_terminal_at_its_session(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 41, Form::Terminal, "back-to-terminal", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        let name = ws.head_name(41, cx);
        // The Terminal is switched to the Thread: the card is up, with the Thread opening at the session.
        ws.switch_form_with(41, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 41);
        assert_eq!(command_of(ws, opening, cx), thread_command("back-to-terminal"));
        let flight = ws.flight_of(opening, cx).expect("the Thread is on its way");
        assert!(flight.way_back && flight.opening == Form::Chat, "{flight:?}");
        let worn_then = worn(ws, opening, cx);

        let_card_in(ws, opening, Duration::from_millis(400));
        ws.switch_form_with(opening, Some(Form::Terminal), false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening);
        assert!(!ws.panes.contains_key(&opening), "the Thread that was opening is let go of");
        assert_eq!(command_of(ws, back, cx), terminal_command("back-to-terminal"), "the Terminal goes back to its session");
        assert_eq!(ws.panes[&back].terminal.read(cx).session(), Some("back-to-terminal"));
        assert_eq!(panes_in(ws, "back-to-terminal", cx), 1);
        assert_eq!(ws.head_name(back, cx), name);
        assert_eq!(worn(ws, back, cx), worn_then);
    });
}

#[gpui_kit::test]
fn a_double_click_on_the_switch_does_not_bounce_the_pane_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 42, Form::Terminal, "double", false);
    // The first click of the double click puts the Terminal in a Thread...
    popover_kit::click(cx, handle, "pane-", "pane-chat-42");
    let opening = focused(cx, &workspace);
    assert_ne!(opening, 42, "the first click switches");
    // ... and the second lands on the same place, 300 ms later, on the switch of the pane that took its place, with the card in: it says it
    // is the second of two clicks, and is not a way back.
    cx.update(|cx| workspace.update(cx, |ws, _| let_card_in(ws, opening, Duration::from_millis(300))));
    let at = centre_of(cx, handle, &format!("pane-term-{opening}"));
    click_counted(cx, handle, at, 2);
    assert_eq!(focused(cx, &workspace), opening, "the second click of a double click goes nowhere");
    cx.update(|cx| assert_eq!(workspace.read(cx).panes[&opening].note.as_ref().map(|note| note.text.clone()), None, "and says nothing"));
    // A single click on it later is the way back: the same press, were it not the second of two.
    click_counted(cx, handle, at, 1);
    let back = focused(cx, &workspace);
    assert_ne!(back, opening, "a single click goes back");
    cx.update(|cx| assert_eq!(command_of(workspace.read(cx), back, cx), terminal_command("double")));
}

#[gpui_kit::test]
fn the_switch_of_a_pane_that_is_opening_is_named_for_the_form_it_came_from_and_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 43, Form::Chat, "by-the-icon", false);
    // The Thread's switch goes to the Terminal.
    popover_kit::click(cx, handle, "pane-", "pane-term-43");
    let opening = focused(cx, &workspace);
    assert_ne!(opening, 43);
    // While the Terminal opens the switch is still there, still pressable, and says the Thread, which is where it goes: the other name.
    let spots = popover_kit::spots(cx, handle, "pane-");
    assert!(
        spots.contains_key(&format!("pane-chat-{opening}")) && !spots.contains_key(&format!("pane-term-{opening}")),
        "{:?}",
        spots.keys().collect::<Vec<_>>()
    );
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!(ws.switch_offer(opening, cx), Some(("Claude Code".to_string(), Form::Chat)), "what the palette lists, too");
        assert_eq!(ws.form_to_switch_to(opening, cx), Some(Form::Chat));
        assert!(!ws.flight_of(opening, cx).expect("it is on its way").dims_the_switch(), "it is lit: a press goes back");
    });
    cx.update(|cx| workspace.update(cx, |ws, _| let_card_in(ws, opening, Duration::from_millis(500))));
    popover_kit::click(cx, handle, "pane-", &format!("pane-chat-{opening}"));
    let back = focused(cx, &workspace);
    assert_ne!(back, opening, "a press on it goes back");
    cx.update(|cx| assert_eq!(command_of(workspace.read(cx), back, cx), thread_command("by-the-icon")));
}

#[gpui_kit::test]
fn a_press_where_there_is_no_way_back_says_that_the_form_is_still_opening(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 44, Form::Chat, "no-way-back", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        // A form that was opened to go back has no way back of its own: it would start one agent after another under a hand that goes on.
        ws.switch_form_with(44, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.switch_form_with(opening, None, false, window, cx);
        let again = ws.tabs[0].focused;
        assert_ne!(again, opening);
        let flight = ws.flight_of(again, cx).expect("the Thread is on its way again");
        assert!(!flight.way_back && flight.dims_the_switch() && flight.says_still_opening(), "{flight:?}");
        assert_eq!(ws.form_to_switch_to(again, cx), None, "the switch has nowhere to go to");

        // Inside the time the card takes to come in a press is part of the one that began it: nothing, and no word.
        ws.switch_form_with(again, None, false, window, cx);
        assert_eq!(note_of(ws, again), None);
        // The second click of a double click, later: nothing, and no word.
        let_card_in(ws, again, Duration::from_millis(400));
        ws.switch_form_with(again, None, true, window, cx);
        assert_eq!(note_of(ws, again), None);

        // A press: the pane is as it was, and says in the voice of its other notes that it is still on its way.
        ws.switch_form_with(again, None, false, window, cx);
        assert_eq!(ws.tabs[0].focused, again, "the pane is not replaced");
        assert_eq!(note_of(ws, again).as_deref(), Some("Still opening. Give it a moment."));
        let note = ws.panes[&again].note.as_ref().expect("the note");
        assert!(!note.bad, "it is no failure");
        assert_eq!(note.lasts, SETTLED);
        // And it goes on opening: the switch it was is still on its way.
        assert!(ws.flight_of(again, cx).is_some());
    });
}

#[gpui_kit::test]
fn a_pane_that_ended_before_the_form_was_up_goes_back_by_the_switch_as_by_the_button_of_its_card(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 45, Form::Terminal, "ended", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(45, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        ws.panes[&opening].terminal.update(cx, |terminal, _| terminal.exited = Some(1));
        let_card_in(ws, opening, Duration::from_millis(400));
        let flight = ws.flight_of(opening, cx).expect("the switch has not been let go of");
        assert!(flight.ended && flight.way_back);
        assert_eq!(ws.form_to_switch_to(opening, cx), Some(Form::Terminal));
        ws.switch_form_with(opening, Some(Form::Terminal), false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening, "the Terminal is opened again, as the button 'Back to Terminal' does");
        assert_eq!(command_of(ws, back, cx), terminal_command("ended"));

        // Where the pane that ended has no way back (a form that came back, and ended too) the card says it, and the press does not
        // say that it is still opening.
        ws.panes[&back].terminal.update(cx, |terminal, _| terminal.exited = Some(1));
        let_card_in(ws, back, Duration::from_millis(400));
        let flight = ws.flight_of(back, cx).expect("it is on its way, and over");
        assert!(flight.ended && !flight.way_back && flight.dims_the_switch() && !flight.says_still_opening(), "{flight:?}");
        ws.switch_form_with(back, None, false, window, cx);
        assert_eq!(note_of(ws, back), None);
        assert_eq!(ws.tabs[0].focused, back);
    });
}

#[gpui_kit::test]
fn going_back_from_an_opening_terminal_of_an_agent_that_was_at_work_asks_nothing_more(cx: &mut TestAppContext) {
    // The Thread is at work: the first press asks (it would break the turn off), and the second does it. What was broken off is over, and
    // the Terminal that opens has no turn of its own: the press that goes back has nothing to ask.
    let (_guard, handle, workspace) = scene(cx, 46, Form::Chat, "was-at-work", true);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(46, None, false, window, cx);
        assert_eq!(ws.tabs[0].focused, 46, "the first press only asks");
        assert!(note_of(ws, 46).is_some_and(|note| note.contains("is at work")), "{:?}", note_of(ws, 46));
        ws.switching.age_for_test(Duration::from_secs(1));
        ws.switch_form_with(46, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 46, "the second press, after the question could be read, switches");
        assert_eq!(command_of(ws, opening, cx), terminal_command("was-at-work"));

        let_card_in(ws, opening, Duration::from_millis(400));
        ws.switch_form_with(opening, None, false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening, "going back is one press");
        assert_eq!(command_of(ws, back, cx), thread_command("was-at-work"), "the Thread is back at its session");
        assert_eq!(note_of(ws, back), None, "and nothing was asked");
        assert_eq!(panes_in(ws, "was-at-work", cx), 1);
    });
}

#[gpui_kit::test]
fn going_back_from_an_opening_thread_of_an_agent_that_was_at_work_asks_nothing_more(cx: &mut TestAppContext) {
    // The same from the other side: the Terminal's agent is at work, the Thread opens, and the press that goes back asks nothing.
    let (_guard, handle, workspace) = scene(cx, 47, Form::Terminal, "also-at-work", true);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(47, None, false, window, cx);
        assert_eq!(ws.tabs[0].focused, 47, "the first press only asks");
        assert!(note_of(ws, 47).is_some_and(|note| note.contains("is at work")), "{:?}", note_of(ws, 47));
        ws.switching.age_for_test(Duration::from_secs(1));
        ws.switch_form_with(47, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 47);
        assert_eq!(command_of(ws, opening, cx), thread_command("also-at-work"));

        let_card_in(ws, opening, Duration::from_millis(400));
        ws.switch_form_with(opening, None, false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening);
        assert_eq!(command_of(ws, back, cx), terminal_command("also-at-work"));
        assert_eq!(note_of(ws, back), None);
        assert_eq!(panes_in(ws, "also-at-work", cx), 1);
    });
}

#[gpui_kit::test]
fn a_form_that_is_opening_and_already_at_work_is_asked_about_before_it_is_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 48, Form::Chat, "opening-at-work", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(48, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        // The Terminal that opens says that it is at work (a screen agent that began a turn of its own, before the card went).
        ws.panes[&opening].terminal.update(cx, |terminal, _| {
            terminal.process = Some("claude".to_string());
            terminal.resumes("opening-at-work".to_string());
            at_work(terminal, "Claude Code", "opening-at-work");
        });
        let_card_in(ws, opening, Duration::from_millis(400));
        assert!(ws.flight_of(opening, cx).is_some(), "it is still on its way");

        ws.switch_form_with(opening, None, false, window, cx);
        assert_eq!(ws.tabs[0].focused, opening, "going back would break its turn off: the press only asks");
        assert!(note_of(ws, opening).is_some_and(|note| note.contains("is at work")), "{:?}", note_of(ws, opening));
        // A second click of a double click is not the answer, and the answer is a press after a pause.
        ws.switching.age_for_test(Duration::from_secs(1));
        ws.switch_form_with(opening, None, true, window, cx);
        assert_eq!(ws.tabs[0].focused, opening, "the second of two clicks is not an answer");
        ws.switch_form_with(opening, None, false, window, cx);
        let back = ws.tabs[0].focused;
        assert_ne!(back, opening, "the answer goes back");
        assert_eq!(command_of(ws, back, cx), thread_command("opening-at-work"));
    });
}

#[gpui_kit::test]
fn a_press_on_an_agent_at_work_with_nothing_on_its_way_still_asks_first(cx: &mut TestAppContext) {
    // The confirm of an agent at work is as it was: nothing is on its way, so the press is the question and the one after it the answer.
    let (_guard, handle, workspace) = scene(cx, 49, Form::Chat, "asks-first", true);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(49, Some(Form::Terminal), false, window, cx);
        assert_eq!(ws.tabs[0].focused, 49);
        assert!(ws.flight_of(49, cx).is_none());
        // The second click of a double click is not the answer, whatever time has passed.
        ws.switching.age_for_test(Duration::from_secs(1));
        ws.switch_form_with(49, Some(Form::Terminal), true, window, cx);
        assert_eq!(ws.tabs[0].focused, 49);
        // The answer is a press after a quiet moment (a click that follows another within a few tens of ms is of the same gesture).
        ws.switching.age_for_test(Duration::from_secs(1));
        ws.switch_form_with(49, Some(Form::Terminal), false, window, cx);
        assert_ne!(ws.tabs[0].focused, 49);
    });
}

#[gpui_kit::test]
fn the_hand_off_door_stays_on_the_pane_head_while_a_switch_is_in_flight(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 50, Form::Chat, "steady-door", false);
    with(cx, handle, &workspace, |ws, window, cx| {
        ws.config.agents.push(crate::config::AgentConfig { name: "Codex".to_string(), command: "codex".to_string() });
        // A door is there where another agent can be started, and which programs the computer has is what the window found at its start: a
        // computer with no agent on it has none, so the test says which there are.
        ws.found.extend(["codex", "npx"].map(str::to_string));
        assert!(ws.has_door(50, cx), "before the switch the pane has a hand-off door");
        ws.switch_form_with(50, None, false, window, cx);
        let opening = ws.tabs[0].focused;
        assert_ne!(opening, 50);
        assert!(ws.panes[&opening].held().is_some(), "the new pane wears the old one's identity while opening");
        assert!(ws.switch_of(opening, cx).is_none(), "its shell has not started the agent yet");
        assert!(
            ws.has_door(opening, cx),
            "the hand-off door (and its chevron after the name) stays on the pane while the switch is in flight"
        );
    });
}

