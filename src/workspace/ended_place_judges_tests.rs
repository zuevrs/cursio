//! An ended Thread is judged by the programs of the place its window is in, as what the window starts and offers is (`place_judges_tests`): a Thread of a Computer whose program is on that
//! Computer and not on this Mac is not "not installed", and the way into the agent's own screen is offered for it as for a Thread of this Mac whose program is there. The table is the place
//! of the window x (the program is on this Mac, is on the Computer) -> what the Thread is, and what its band offers. Two Threads of each row: one whose program never said a word before the
//! shell came back, and one that was up and stopped. The programs of both are given and never read, nothing runs, and no word or look is pinned.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{self, window};
use super::start_there_tests::computer_that_has;
use super::switch_back_tests::with;
use super::*;
use crate::chat;
use crate::chat_states::Why;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::HashSet;

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

const PANE: PaneId = 91;
/// The program of the agent of the table: on no machine that runs the test, so that only the programs the test gives are found.
const PROGRAM: &str = "ended-by-place-agent-5d2";
const COMPUTER: &str = "devbox";

/// Where the window stands, and what that place has told of its programs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Place {
    /// A window of this Mac. A Computer that has said what it has is no one's word here.
    ThisMac,
    /// A window of a Computer that said which programs it has.
    Told,
    /// A window of a Computer that has not said: this Mac's programs judge, as they did before the Computer said.
    Silent,
}

/// What became of the Thread's program.
#[derive(Clone, Copy, Debug)]
pub(super) enum How {
    /// It never said a word, and the shell of the pane came back with a code.
    NeverSpoke,
    /// It was up, and stopped.
    Stopped,
}

/// (the place of the window, the program is on this Mac, the program is on the Computer) -> the place has the program. A window of a Computer that said what it has asks only that Computer.
const HAS: [(Place, bool, bool, bool); 12] = [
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

/// What the pane of a Thread says it was started with: the agent has a screen of its own to go to, and the program is its own.
fn started_with() -> String {
    format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- {PROGRAM} acp")
}

fn programs(has: bool) -> HashSet<String> {
    if has { HashSet::from([PROGRAM.to_string()]) } else { HashSet::new() }
}

/// A window of the place, in front of one pane: made after the window is in its place, as a pane of a Computer's window is.
pub(super) fn scene(cx: &mut TestAppContext, place: Place, computer: HashSet<String>) -> Scene {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.machine = (place != Place::ThisMac).then(|| COMPUTER.to_string());
        if place != Place::Silent {
            ws.told_programs_there(Some(computer.into_iter().collect()));
        }
        tab_of(&mut ws, &[PANE], "work", window, cx);
        ws.active = 0;
        ws
    })
}

/// The program of the pane's Thread has `how`.
pub(super) fn happens(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, how: How) {
    with(cx, handle, ws, |ws, _, cx| {
        ws.panes[&PANE].terminal.update(cx, |terminal, cx| {
            terminal.started_as(&started_with());
            match how {
                How::NeverSpoke => terminal.command_over(Some(1), cx),
                How::Stopped => {
                    let told = [
                        chat::Event::Reset,
                        chat::Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: Some("s-1".into()) },
                        chat::Event::Over,
                    ];
                    terminal.hears(&told, cx);
                }
            }
        });
    });
}

/// What the Thread of the pane is.
pub(super) fn why_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<Why> {
    cx.update(|cx| ws.read(cx).panes[&PANE].terminal.read(cx).ended().map(|ended| ended.why))
}

/// What the Thread of the pane is, and the names that the window drew for it, once its program has `how`.
pub(super) fn seen(cx: &mut TestAppContext, place: Place, on_mac: bool, on_computer: bool, how: How) -> (Option<Why>, Vec<String>) {
    // This Mac has the program where the lookups of this test's thread find it first, and has it no more when the row is over.
    let _on_mac = on_mac.then(|| crate::testkit::programs_first::with(&[PROGRAM]));
    let (_guard, handle, ws) = scene(cx, place, programs(on_computer));
    happens(cx, handle, &ws, how);
    let why = why_of(cx, &ws);
    (why, popover_kit::drawn(cx, handle, "chat-"))
}

#[gpui_kit::test]
fn a_thread_whose_program_never_spoke_is_not_installed_only_where_its_place_lacks_the_program(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for (place, on_mac, on_computer, has) in HAS {
        let (why, drawn) = seen(cx, place, on_mac, on_computer, How::NeverSpoke);
        let row = format!("{place:?}, on this Mac {on_mac}, on the Computer {on_computer}");
        if (why == Some(Why::NotInstalled)) == has {
            wrong.push(format!("{row}: the Thread is {why:?}, and its place {} the program", if has { "has" } else { "has not" }));
        }
        // The way into the agent's own screen is offered where the program is, and never where it is not.
        if drawn.iter().any(|name| name == "chat-ended-terminal") != has {
            wrong.push(format!("{row}: the screen of the agent is {}offered: {drawn:?}", if has { "not " } else { "" }));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui_kit::test]
fn a_thread_that_was_up_and_stopped_offers_the_agents_screen_only_where_its_place_has_the_program(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for (place, on_mac, on_computer, has) in HAS {
        let (why, drawn) = seen(cx, place, on_mac, on_computer, How::Stopped);
        let row = format!("{place:?}, on this Mac {on_mac}, on the Computer {on_computer}");
        if why != Some(Why::Stopped) {
            wrong.push(format!("{row}: the Thread is {why:?} and not stopped"));
        }
        if !drawn.iter().any(|name| name == "chat-ended-resume") {
            wrong.push(format!("{row}: a Thread that stopped has no way to be resumed: {drawn:?}"));
        }
        if drawn.iter().any(|name| name == "chat-ended-terminal") != has {
            wrong.push(format!("{row}: the screen of the agent is {}offered: {drawn:?}", if has { "not " } else { "" }));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The Computer says which programs it has after the Thread of its window ended: the Thread was judged by this Mac's, which has none of it, and is judged again by what the Computer said.
#[gpui_kit::test]
fn a_thread_that_ended_before_its_computer_said_is_judged_again_by_what_it_said(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = scene(cx, Place::Silent, HashSet::new());
    happens(cx, handle, &ws, How::NeverSpoke);
    assert_eq!(why_of(cx, &ws), Some(Why::NotInstalled), "the Computer has not said, and this Mac does not have the program");
    let says = |cx: &mut TestAppContext, has: bool| {
        cx.update(|cx| {
            ws.update(cx, |ws, cx| {
                ws.told_programs_there(Some(programs(has).into_iter().collect()));
                ws.tell_panes_programs_there(cx);
            })
        })
    };
    says(cx, true);
    assert_eq!(why_of(cx, &ws), Some(Why::Stopped), "the Computer has it");
    assert!(popover_kit::drawn(cx, handle, "chat-ended-").contains(&"chat-ended-terminal".to_string()), "and the agent's own screen is offered");
    says(cx, false);
    assert_eq!(why_of(cx, &ws), Some(Why::NotInstalled), "the Computer told that it has not, later on");
}

/// The window asks its Computer (`card_know_askers`), and the panes hear the answer: no more is done than the ask.
#[gpui_kit::test]
fn the_answer_of_a_computer_reaches_the_threads_of_its_window(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = scene(cx, Place::Silent, HashSet::new());
    happens(cx, handle, &ws, How::NeverSpoke);
    assert_eq!(why_of(cx, &ws), Some(Why::NotInstalled), "before the Computer said");
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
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
    assert_eq!(cx.update(|cx| ws.read(cx).programs_there().cloned()), Some(programs(true)), "the Computer said which programs it has");
    assert_eq!(why_of(cx, &ws), Some(Why::Stopped), "and the Thread that ended before it said is judged by them");
    assert!(popover_kit::drawn(cx, handle, "chat-ended-").contains(&"chat-ended-terminal".to_string()));
}
