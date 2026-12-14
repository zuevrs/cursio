//! The way on of a Thread whose Node.js is missing, on a computer that has no Homebrew to type the line of: the official page of Node.js, opened in the browser by one press (`Way::OpenNodePage`).
//! It is on the card of a Thread that did not open and on the band of one whose program ended after its launcher found no Node.js. Where Homebrew is, the line is the way on (`bad_days_tests`)
//! and the page is not offered beside it; a Thread of another computer is offered neither, for it is that computer's Node.js that is missing and not this one's.

use super::window_tests::{Room, click, room_of, spots};
use super::{States, Way};
use crate::chat::Event;
use crate::testkit::welcome::plan::homebrew_in_test;
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// What a restart starts a Thread of Claude Code with, as the pane keeps it.
const CLAUDE: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-1 -- npx -y @agentclientprotocol/claude-agent-acp";

/// What a restart starts a Thread of Codex with, as the pane keeps it.
const CODEX: &str = "\"$CURSIO_BIN\" acp --name \"Codex\" --resume sess-2 -- npx -y @agentclientprotocol/codex-acp";

/// One computer: a folder that holds the programs it is given and is the only folder a program is looked for in.
#[cfg(unix)]
fn computer(name: &str, programs: &[&str]) -> (crate::testkit::scratch::Scratch, Vec<std::path::PathBuf>) {
    let root = crate::testkit::scratch::Scratch::new(name);
    root.create();
    for program in programs {
        crate::testkit::stage::executable(&root.join(program), "#!/bin/sh\nexit 0\n");
    }
    let dirs = vec![root.path().to_path_buf()];
    (root, dirs)
}

#[cfg(unix)]
#[test]
fn the_band_of_a_program_that_found_no_node_has_the_page_only_where_homebrew_is_not_and_for_that_end_alone() {
    use super::ended::{Ended, Why};
    use crate::testkit::thread_states::ended::{node_page_way_in, node_way_in};
    let (_with, with_brew) = computer("node_page_band_brew", &["brew"]);
    let (_none, nothing) = computer("node_page_band_nothing", &[]);
    let env = vec!["env: node: No such file or directory".to_string()];
    let ended = Ended { code: Some(127), why: Why::Stopped };
    assert!(node_page_way_in(&ended, &env, true, &nothing), "no Homebrew: the page is the one step");
    assert!(!node_page_way_in(&ended, &env, true, &with_brew), "Homebrew: its line is the step, and the page is not offered beside it");
    for dirs in [&with_brew, &nothing] {
        assert_ne!(node_way_in(&ended, &env, true, dirs).is_some(), node_page_way_in(&ended, &env, true, dirs), "the line and the page are never both offered, and never neither");
    }
    // A Thread of another computer is not sent to the browser of this one.
    assert!(!node_page_way_in(&ended, &env, false, &nothing));
    // Another code, another kind of end, a program that printed nothing of the kind and one that printed a missing file are none of it.
    assert!(!node_page_way_in(&Ended { code: Some(1), why: Why::Stopped }, &env, true, &nothing));
    assert!(!node_page_way_in(&Ended { code: Some(127), why: Why::NotInstalled }, &env, true, &nothing));
    assert!(!node_page_way_in(&ended, &[], true, &nothing));
    let missing_file = vec!["Error: ENOENT: no such file or directory, open '/home/me/node_modules/x/index.js'".to_string()];
    assert!(!node_page_way_in(&ended, &missing_file, true, &nothing));
}

/// The room of a Thread that was asked for a session with `command`, whose `npx` is not there: the pane's shell says 127.
fn room_without_npx(cx: &mut TestAppContext, command: &str) -> Room {
    let room = room_of(cx, true, Vec::new());
    cx.update(|cx| {
        room.terminal.update(cx, |terminal, cx| {
            terminal.started_as(command);
            terminal.command_over(Some(127), cx);
        });
    });
    room
}

/// What the Thread of `room` is asked to do by the presses that follow, as the window hears it.
fn asked_by(cx: &mut TestAppContext, room: &Room) -> Rc<RefCell<Vec<Way>>> {
    let asked: Rc<RefCell<Vec<Way>>> = Rc::default();
    cx.update(|cx| {
        let asked = asked.clone();
        cx.subscribe(&room.states, move |_, way: &Way, _| asked.borrow_mut().push(way.clone())).detach();
    });
    asked
}

#[gpui_kit::test]
fn the_card_of_a_thread_whose_node_is_missing_has_the_page_of_node_where_homebrew_is_not_and_the_press_asks_for_it(cx: &mut TestAppContext) {
    let _no_brew = homebrew_in_test(false);
    for command in [CLAUDE, CODEX] {
        let room = room_without_npx(cx, command);
        let seen = spots(cx, room.handle);
        assert!(seen.contains_key("chat-state-card"), "{command}: the card stands: {seen:?}");
        assert!(seen.contains_key("chat-state-open-node"), "{command}: the page is offered: {seen:?}");
        assert!(!seen.contains_key("chat-state-install-node"), "{command}: there is no line to type: {seen:?}");
        // Neither the agent's own line nor the page of Agents is a way on for a Node.js that is missing, and the ways that were there stay.
        assert!(!seen.contains_key("chat-state-open-agents"), "{command}: {seen:?}");
        for wanted in ["chat-state-retry", "chat-state-close"] {
            assert!(seen.contains_key(wanted), "{command}: {wanted} stays: {seen:?}");
        }
        let asked = asked_by(cx, &room);
        click(cx, room.handle, "chat-state-open-node");
        assert_eq!(*asked.borrow(), vec![Way::OpenNodePage], "{command}: the page, with no address of a Thread's to name it, and nothing else is asked");
        drop(room);
    }
}

#[gpui_kit::test]
fn the_card_of_a_thread_whose_node_is_missing_has_the_line_and_not_the_page_where_homebrew_is(cx: &mut TestAppContext) {
    let _brew = homebrew_in_test(true);
    let room = room_without_npx(cx, CLAUDE);
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-state-install-node"), "the line is the way on: {seen:?}");
    assert!(!seen.contains_key("chat-state-open-node"), "and the page is not offered beside it: {seen:?}");
}

#[gpui_kit::test]
fn the_card_of_a_thread_of_another_computer_whose_node_is_missing_is_not_sent_to_the_page_of_this_ones_browser(cx: &mut TestAppContext) {
    for brew in [false, true] {
        let _brew = homebrew_in_test(brew);
        let room = room_of(cx, true, Vec::new());
        cx.update(|cx| room.states.update(cx, |states: &mut States, _| states.local = false));
        cx.update(|cx| {
            room.terminal.update(cx, |terminal, cx| {
                terminal.started_as(CLAUDE);
                terminal.command_over(Some(127), cx);
            });
        });
        let seen = spots(cx, room.handle);
        assert!(seen.contains_key("chat-state-card"), "the card stands: {seen:?}");
        assert!(!seen.contains_key("chat-state-open-node"), "homebrew {brew}: Node.js is missing there, and this computer's browser is not where to get it: {seen:?}");
        drop(room);
    }
}

/// What a Thread that came up holds when its program ended after its launcher found no Node.js: the engine's note of the code, and what the program printed.
fn ended_for_want_of_node() -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Gemini CLI".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
        Event::Note { text: "the agent ended (exit code 127)".into(), bad: true },
        Event::Note { text: "env: node: No such file or directory".into(), bad: false },
        Event::Over,
    ]
}

#[gpui_kit::test]
fn the_band_of_a_program_that_found_no_node_has_the_page_where_homebrew_is_not_and_the_line_where_it_is(cx: &mut TestAppContext) {
    {
        let _no_brew = homebrew_in_test(false);
        let room = room_of(cx, true, ended_for_want_of_node());
        let seen = spots(cx, room.handle);
        assert!(seen.contains_key("chat-ended-line"), "the band stands: {seen:?}");
        assert!(seen.contains_key("chat-ended-open-node"), "the page is the one step: {seen:?}");
        assert!(!seen.contains_key("chat-ended-install-node"), "{seen:?}");
        let asked = asked_by(cx, &room);
        click(cx, room.handle, "chat-ended-open-node");
        assert_eq!(*asked.borrow(), vec![Way::OpenNodePage], "the page, and nothing else, is asked");
        drop(room);
    }
    let _brew = homebrew_in_test(true);
    let room = room_of(cx, true, ended_for_want_of_node());
    let seen = spots(cx, room.handle);
    assert!(seen.contains_key("chat-ended-install-node"), "the line is the way on: {seen:?}");
    assert!(!seen.contains_key("chat-ended-open-node"), "and the page is not offered beside it: {seen:?}");
}
