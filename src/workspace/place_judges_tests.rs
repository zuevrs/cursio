//! A window judges what it can start, and what it offers, by the programs of ITS OWN place: this Mac's in the window of this Mac, and in the window of a Computer what that Computer said
//! it has, whatever this Mac has. Each test is the table of one group of places that share a judgement: (the place of the window) x (the agent is on this Mac, on the Computer, on
//! both, on neither) -> what the window does. The programs of both are given and never read, nothing runs, and no word or look is pinned: what a window says is what
//! `controls::no_agent_found_line` says for its place.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::send::Taker;
use super::start_there_tests::{computer_that_has, said_in_front};
use super::*;
use crate::config::AcpAgentConfig;
use crate::controls::{no_agent_found_line, AgentKind, Host};
use crate::sessions::Product;
use crate::vendors::VendorId;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::HashSet;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

const SHELL: PaneId = 81;
/// The program of the one agent of the first table: on no machine that runs the test, so that only the programs the test gives are found.
const PROGRAM: &str = "judged-by-place-agent-3c9";
const COMPUTER: &str = "devbox";

/// Where the window stands, and what that place has told of its programs.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    /// A window of this Mac. A Computer that has said what it has is no one's word here.
    ThisMac,
    /// A window of a Computer that said which programs it has.
    Told,
    /// A window of a Computer that has not said (it is not asked yet, or its Cursio does not tell): this Mac's programs judge, as they did before the Computer said.
    Silent,
}

/// (the place of the window, the agent is on this Mac, the agent is on the Computer) -> the window can use the agent. The agent that only this Mac has is none for a window of
/// a Computer that said what it has, and the agent that only the Computer has is one.
const CAN_USE: [(Place, bool, bool, bool); 12] = [
    (Place::ThisMac, false, false, false),
    (Place::ThisMac, true, false, true),
    (Place::ThisMac, false, true, false),
    (Place::ThisMac, true, true, true),
    (Place::Told, false, false, false),
    (Place::Told, true, false, false),
    (Place::Told, false, true, true),
    (Place::Told, true, true, true),
    (Place::Silent, false, false, false),
    (Place::Silent, true, false, true),
    (Place::Silent, false, true, false),
    (Place::Silent, true, true, true),
];

/// A window with a shell in front, in the place and with the programs that a row of the table gives it (`put_in`).
fn scene(cx: &mut TestAppContext) -> Scene {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.projects.agents = Default::default();
        tab_of(&mut ws, &[SHELL], "work", window, cx);
        ws.active = 0;
        ws
    })
}

/// The window is in `place`, this Mac has the programs `mac`, and the Computer (said, or not) has `computer`.
fn put_in(cx: &mut TestAppContext, ws: &Entity<Workspace>, place: Place, mac: HashSet<String>, computer: HashSet<String>) {
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.machine = (place != Place::ThisMac).then(|| COMPUTER.to_string());
            ws.found = mac;
            ws.told_programs_there((place != Place::Silent).then(|| computer.into_iter().collect()));
            // What an earlier row of the table said in the pane's line is not what this row says.
            if let Some(pane) = ws.panes.get_mut(&SHELL) {
                pane.note = None;
            }
            cx.notify();
        })
    });
}

fn programs(has: bool) -> HashSet<String> {
    if has { HashSet::from([PROGRAM.to_string()]) } else { HashSet::new() }
}

/// The catalogue of the first tables is one agent of the person's own, whose program is on no machine.
fn own_agent(cx: &mut TestAppContext, ws: &Entity<Workspace>) {
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.config.builtin_agents = Some(false);
            ws.config.own_acp = vec![AcpAgentConfig { name: "Gamma".to_string(), command: PROGRAM.to_string(), ..Default::default() }];
        })
    });
}

fn tabs(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> usize {
    cx.update(|cx| ws.read(cx).tabs.len())
}

#[gpui_kit::test]
fn a_new_thread_takes_only_an_agent_that_the_place_of_the_window_has(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = scene(cx);
    own_agent(cx, &ws);
    for (place, on_mac, on_computer, can_use) in CAN_USE {
        put_in(cx, &ws, place, programs(on_mac), programs(on_computer));
        let row = format!("{place:?}, on this Mac {on_mac}, on the Computer {on_computer}");
        // The agent that the plus, New Thread and the adapter held ready for them take.
        let chosen = cx.update(|cx| ws.read(cx).agent_for_a_new_thread_in(None, cx).map(|entry| entry.name));
        assert_eq!(chosen.as_deref(), can_use.then_some("Gamma"), "{row}");
        // Whether `Ask agent` may start a Thread where none runs to take the words.
        let taker = cx.update(|cx| ws.read(cx).taker_for(SHELL, cx));
        assert_eq!(taker, if can_use { Taker::NewThread } else { Taker::Nobody }, "{row}");
    }
}

#[gpui_kit::test]
fn a_new_thread_that_the_place_cannot_start_opens_nothing_and_says_so_for_that_place(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = scene(cx);
    own_agent(cx, &ws);
    for (place, on_mac, on_computer, _) in CAN_USE.into_iter().filter(|row| !row.3) {
        put_in(cx, &ws, place, programs(on_mac), programs(on_computer));
        let row = format!("{place:?}, on this Mac {on_mac}, on the Computer {on_computer}");
        let before = tabs(cx, &ws);
        let opened = handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.open_thread_tab_in(None, false, window, cx))).expect("the window is open");
        assert_eq!(opened, None, "{row}");
        assert_eq!(tabs(cx, &ws), before, "{row}");
        let on = if place == Place::ThisMac { Host::ThisMac } else { Host::Computer(COMPUTER) };
        assert_eq!(said_in_front(cx, &ws), Some((no_agent_found_line(AgentKind::Thread, on), true)), "{row}");
    }
}

/// Every program that an agent of the list needs, but the ones of Gemini when the place has none of them.
fn programs_of_the_list(candidates: &[crate::agents::Agent], has_gemini: bool) -> HashSet<String> {
    let merged = crate::catalogue::merged(&crate::config::Config::default());
    let gemini: Vec<String> = merged
        .entries
        .iter()
        .filter(|entry| crate::vendors::by_name(&entry.name) == Some(VendorId::Gemini))
        .map(|entry| entry.needs.clone())
        .chain([VendorId::Gemini.spec().tui_binary.to_string()])
        .collect();
    let all = candidates.iter().flat_map(|agent| agent.programs()).map(str::to_string).chain(merged.entries.iter().map(|entry| entry.needs.clone()));
    all.filter(|program| has_gemini || !gemini.contains(program)).collect()
}

#[gpui_kit::test]
fn a_session_is_handed_only_to_an_agent_that_the_place_of_the_window_has(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = scene(cx);
    let candidates = cx.update(|cx| ws.read(cx).candidates.clone());
    for (place, on_mac, on_computer, can_use) in CAN_USE {
        put_in(cx, &ws, place, programs_of_the_list(&candidates, on_mac), programs_of_the_list(&candidates, on_computer));
        let row = format!("{place:?}, on this Mac {on_mac}, on the Computer {on_computer}");
        // What the door of a hand-off lists, from no agent in particular and from another one, and so what the menu of a pane carries a session on to.
        let to_gemini = |cx: &mut TestAppContext, from: Option<Product>| cx.update(|cx| ws.read(cx).hand_off_targets(from)).iter().any(|target| target.product == Product::Gemini);
        assert_eq!(to_gemini(cx, None), can_use, "{row}");
        assert_eq!(to_gemini(cx, Some(Product::Claude)), can_use, "{row}");
        // An agent is never offered the session it is with, wherever it is.
        assert!(!to_gemini(cx, Some(Product::Gemini)), "{row}");
    }
}

/// A window of a Computer asks it which programs it has (`card_know_askers`), and from the answer on judges by them: the Computer has the agent of the person's own and this Mac has not.
#[gpui_kit::test]
fn a_window_that_has_asked_its_computer_judges_by_what_the_computer_said(cx: &mut TestAppContext) {
    let (_guard, _handle, ws) = scene(cx);
    own_agent(cx, &ws);
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.machine = Some(COMPUTER.to_string());
            ws.found = HashSet::new();
            ws.far = Some(computer_that_has(COMPUTER, &[PROGRAM.to_string()]));
            ws.card_know_askers(cx);
        })
    });
    // The answer of the Computer comes on a thread of its own, so it is waited for in real time.
    for _ in 0..200 * crate::testkit::slack() {
        cx.run_until_parked();
        if cx.update(|cx| ws.read(cx).programs_there().is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let said = cx.update(|cx| ws.read(cx).programs_there().cloned());
    assert_eq!(said, Some(programs(true)), "the Computer said which programs it has");
    let chosen = cx.update(|cx| ws.read(cx).agent_for_a_new_thread_in(None, cx).map(|entry| entry.name));
    assert_eq!(chosen.as_deref(), Some("Gamma"), "and the window judges by them, this Mac having none");
}
