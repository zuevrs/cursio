//! A press of the switch that cannot switch says why, in one quiet line (his A1132b: an Antigravity screen that he could not take back to its Thread, and no word of why).
//!
//! Two presses went nowhere with no word: one in a pane that has no agent in it that is both a Thread and a Terminal, and one whose agent had no line to start its other form with (the
//! id of its session is none that its card can type). The pane stayed as it was and a person was left to guess. What is pinned here is that a line is said, which agent it names and
//! that it is in the words of the window and none of the program's; the sentences themselves are the window's to change. The second click of a double click, and a press while a form
//! opens, stay as quiet as they were (`switch_back_tests`). The last two tests press the control on the head of Antigravity's screen, as a hand does, and see its Thread come back or a line that says why it cannot.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{self, window};
use super::switch_back_tests::focused;
use super::switch_unwritten_tests::{Scene, command_of, folder, goes_back_to, note_of, scene as thread_scene, screen_is_up, session_of, stand_in, with};
use super::*;
use crate::chat;
use crate::sessions::Product;
use gpui_kit::TestAppContext;
use std::path::Path;

/// The words of the program that a line of the window never says, as whole words (`switch`, `form`, `session`, and the rest of what a person is not told by).
fn code_words(line: &str) -> Vec<&'static str> {
    const CODE: [&str; 7] = ["switch", "form", "command", "session", "acp", "chat", "hook"];
    line.split(|letter: char| !letter.is_alphanumeric())
        .map(str::to_lowercase)
        .filter_map(|word| CODE.iter().find(|code| word == **code || word == format!("{code}s")).copied())
        .collect()
}

#[test]
fn every_line_of_a_pane_with_no_agent_says_its_cause_in_the_words_of_the_window() {
    let lines = [
        ("the program is over", no_agent_words(true, false, None)),
        ("the Computer is not answering", no_agent_words(false, true, None)),
        ("a Thread of an agent that has no Terminal", no_agent_words(false, false, Some("GitHub Copilot"))),
        ("no agent at all", no_agent_words(false, false, None)),
    ];
    for (cause, line) in &lines {
        assert!(!line.trim().is_empty() && code_words(line).is_empty(), "{cause}: {line:?} is empty or says a word of the program: {:?}", code_words(line));
    }
    assert!(lines[2].1.contains("GitHub Copilot"), "the agent of the Thread is named: {:?}", lines[2].1);
    for (ix, (cause, line)) in lines.iter().enumerate() {
        for (other, said) in &lines[ix + 1..] {
            assert_ne!(line, said, "{cause} and {other} say the same line, so one of them does not say its cause");
        }
    }
    // Where the program is over, what it said about the Thread is no matter.
    assert_eq!(no_agent_words(true, true, Some("GitHub Copilot")), lines[0].1);
}

#[test]
fn a_line_with_no_way_to_start_the_other_form_names_the_agent_and_the_form_it_cannot_open() {
    for product in [Product::Antigravity, Product::Claude, Product::Dsh] {
        for to in [Form::Chat, Form::Terminal] {
            let line = no_line_words(product, to);
            assert!(line.contains(product.name()), "{line:?} names {}", product.name());
            assert!(code_words(&line).is_empty(), "{line:?} says a word of the program: {:?}", code_words(&line));
        }
        assert_ne!(no_line_words(product, Form::Chat), no_line_words(product, Form::Terminal), "{product:?}: the two lines tell which form cannot be opened");
    }
}

#[gpui_kit::test]
fn a_press_in_a_pane_with_no_agent_in_it_says_so_and_the_second_click_of_a_double_click_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[80], "work", window, cx);
        ws.active = 0;
        ws
    });
    with(cx, handle, &workspace, |ws, window, cx| {
        assert!(ws.switch_of(80, cx).is_none(), "a pane that runs nothing is no agent's");
        // The second click of a double click is no ask: nothing is said.
        ws.switch_form_with(80, Some(Form::Chat), true, window, cx);
        assert_eq!(note_of(ws, 80), None, "the second click of a double click stays quiet");
        // A press that is one says why, and the pane stays as it was.
        ws.switch_form_with(80, Some(Form::Chat), false, window, cx);
        let said = note_of(ws, 80).expect("a press with no agent to switch says why");
        assert!(code_words(&said).is_empty(), "{said:?} says a word of the program: {:?}", code_words(&said));
        assert_eq!((ws.tabs[0].focused, ws.panes.len()), (80, 1), "no pane took the place of the pane");
        assert!(ws.flight_of(80, cx).is_none(), "and no form is on its way");
    });
}

#[gpui_kit::test]
fn a_press_on_the_thread_of_an_agent_that_has_no_terminal_names_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[81], "work", window, cx);
        ws.active = 0;
        ws.panes[&81].terminal.update(cx, |terminal, cx| {
            let told = [
                chat::Event::Reset,
                chat::Event::Hello { who: "GitHub Copilot".into(), cwd: "/tmp/project".into(), ready: true, session: Some("copilot-1".into()) },
            ];
            terminal.hears(&told, cx);
        });
        ws
    });
    with(cx, handle, &workspace, |ws, window, cx| {
        assert!(ws.switch_of(81, cx).is_none(), "an agent that is no product of the window has no other form");
        ws.switch_form_with(81, Some(Form::Terminal), false, window, cx);
        let said = note_of(ws, 81).expect("a press that has no Terminal to go to says why");
        assert!(said.contains("GitHub Copilot"), "the agent of the Thread is named: {said:?}");
        assert!(code_words(&said).is_empty(), "{said:?} says a word of the program: {:?}", code_words(&said));
        assert_eq!((ws.tabs[0].focused, ws.panes.len()), (81, 1));
    });
}

/// The Thread of Antigravity at a session whose id its card cannot type (`Product::resume` takes ids of letters, digits, `-` and `_` and none that begins with a dash), and a press of
/// `Show Terminal`: the line that the screen would be started with cannot be made.
#[gpui_kit::test]
fn a_thread_with_no_line_for_its_screen_stays_and_says_which_agent_cannot_open_it_there(cx: &mut TestAppContext) {
    let dir = folder("says-why-thread");
    let root = dir.join("project");
    let (_guard, handle, workspace) = thread_scene(cx, 82, Product::Antigravity, "not an id", &root);
    with(cx, handle, &workspace, |ws, window, cx| {
        let switch = ws.switch_of(82, cx).expect("Antigravity is an agent of two forms");
        assert_eq!((switch.product, switch.from, switch.session.as_deref()), (Product::Antigravity, Form::Chat, Some("not an id")));
        ws.switch_form_with(82, Some(Form::Terminal), false, window, cx);
        assert_eq!((ws.tabs[0].focused, ws.panes.len()), (82, 1), "no screen took the place of the Thread: there was no line to start it with");
        let said = note_of(ws, 82).expect("a press that has no line for the screen says so");
        assert!(said.contains(Product::Antigravity.name()), "it names the agent: {said:?}");
        assert!(code_words(&said).is_empty(), "{said:?} says a word of the program: {:?}", code_words(&said));
        assert!(ws.flight_of(82, cx).is_none(), "nothing is on its way");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// The screen of Antigravity in a conversation whose id its card cannot type, and a press of `Show Thread`: the Thread's line cannot be made either.
#[gpui_kit::test]
fn a_screen_with_no_line_for_its_thread_stays_and_says_which_agent_cannot_open_it_there(cx: &mut TestAppContext) {
    let dir = folder("says-why-screen");
    let root = dir.join("project");
    let (_guard, handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[83], "work", window, cx);
        ws.active = 0;
        ws
    });
    with(cx, handle, &workspace, |ws, window, cx| {
        screen_is_up(ws, 83, Product::Antigravity.key(), &root, cx);
        ws.panes[&83].terminal.update(cx, |terminal, _| terminal.agent_says_session("not an id"));
        let switch = ws.switch_of(83, cx).expect("Antigravity is an agent of two forms");
        assert_eq!((switch.product, switch.from, switch.session.as_deref()), (Product::Antigravity, Form::Terminal, Some("not an id")));
        ws.switch_form_with(83, Some(Form::Chat), false, window, cx);
        assert_eq!((ws.tabs[0].focused, ws.panes.len()), (83, 1), "no Thread took the place of the screen: there was no line to start it with");
        let said = note_of(ws, 83).expect("a press that has no line for the Thread says so");
        assert!(said.contains(Product::Antigravity.name()), "it names the agent: {said:?}");
        assert!(code_words(&said).is_empty(), "{said:?} says a word of the program: {:?}", code_words(&said));
        assert!(ws.flight_of(83, cx).is_none(), "nothing is on its way");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// A window with one tab and one pane in it, `pane`: the agent's own screen of Antigravity, up in `root`, in the conversation `session`. Nothing of it is run. The head of the pane draws the
/// control that goes to the Thread (`pane-chat-N`), which the tests below press as a hand does (his A1133b: he found it, pressed it, and nothing happened).
fn the_screen_of_antigravity(cx: &mut TestAppContext, pane: PaneId, session: &str, root: &Path) -> Scene {
    let (session, root) = (session.to_string(), root.to_path_buf());
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.config.agents.push(crate::config::AgentConfig { name: Product::Antigravity.name().to_string(), command: stand_in(Product::Antigravity) });
        tab_of(&mut ws, &[pane], "work", window, cx);
        ws.active = 0;
        screen_is_up(&ws, pane, Product::Antigravity.key(), &root, cx);
        ws.panes[&pane].terminal.update(cx, |terminal, _| {
            terminal.resumes(session.clone());
            terminal.agent_says_session(&session);
        });
        ws
    })
}

/// The control on the head of the screen of Antigravity, pressed once: its Thread takes the place of the screen, in the same conversation.
#[gpui_kit::test]
fn the_control_on_the_screen_of_antigravity_is_pressed_and_its_thread_comes_back(cx: &mut TestAppContext) {
    let dir = folder("says-why-control");
    let (root, session) = (dir.join("project"), session_of(Product::Antigravity));
    let (_guard, handle, workspace) = the_screen_of_antigravity(cx, 84, &session, &root);
    let drawn = popover_kit::spots(cx, handle, "pane-");
    assert!(drawn.contains_key("pane-chat-84"), "the head of the screen draws the control that goes to its Thread: {:?}", drawn.keys().collect::<Vec<_>>());
    popover_kit::click(cx, handle, "pane-", "pane-chat-84");
    let thread = focused(cx, &workspace);
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_ne!(thread, 84, "the press of the control took the place of the screen; the pane said {:?}", ws.panes.get(&84).and_then(|_| note_of(ws, 84)));
        assert!(goes_back_to(&command_of(ws, thread, cx), &session), "the Thread opens in the conversation of the screen: {:?}", command_of(ws, thread, cx));
        assert_eq!(ws.panes[&thread].terminal.read(cx).session(), Some(session.as_str()), "the Thread knows which conversation it is in");
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// The same control where the screen's conversation has no id that the card can type: the press does not go nowhere in silence, the pane says which agent cannot show it as a Thread.
#[gpui_kit::test]
fn the_control_on_a_screen_that_cannot_go_back_is_pressed_and_says_why(cx: &mut TestAppContext) {
    let dir = folder("says-why-control-no-line");
    let root = dir.join("project");
    let (_guard, handle, workspace) = the_screen_of_antigravity(cx, 85, "not an id", &root);
    popover_kit::click(cx, handle, "pane-", "pane-chat-85");
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert_eq!((ws.tabs[0].focused, ws.panes.len()), (85, 1), "no Thread took the place of the screen: there was no line to start it with");
        let said = note_of(ws, 85).expect("the control that is pressed and has no line for the Thread says so");
        assert!(said.contains(Product::Antigravity.name()), "it names the agent: {said:?}");
        assert!(code_words(&said).is_empty(), "{said:?} says a word of the program: {:?}", code_words(&said));
    });
    let _ = std::fs::remove_dir_all(&dir);
}
