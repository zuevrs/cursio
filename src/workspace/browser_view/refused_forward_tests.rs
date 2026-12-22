//! A page of a Computer's port that does not open because the forward under it was refused a login (`forward::State::Failed` with a login in its words, which waits for a person). The page says so
//! in the place of the page and offers `Set up in a Terminal tab` for that forward, with `Try again` beside it and no `Ask agent` (no agent can sign a person in to their Computer); the strip of
//! the Computer's ports of the agent's browser has the same sign-in beside the chip of that forward alone. The press asks the sidebar's model for the line of the Computer for THAT forward
//! (`MachinesEvent::SetUpForward`) and types and sends nothing itself. A page that did not load for any other reason, and a forward that is up, being made, asking again by itself or refused for
//! something that a sign-in does not mend, keep what they had. The forwards are stand-ins put into the list by hand: no ssh runs and no port is taken.
use super::head_like_thread_tests::{Scene, frames, native_browser, native_browser_with, with_a_shell};
use super::unreachable_tests::Noting;
use super::*;
use crate::browser::native::Go;
use crate::browser::native::model::Change;
use crate::forward::{StandIn, State as ForwardState, was_asked_to_try_again};
use crate::machines::{MachinesEvent, Status};
use crate::palette::Command;
use crate::workspace::popover_kit as kit;
use crate::workspace::sidebar::computers_tests::add;
use gpui_kit::TestAppContext;
use std::cell::RefCell;

/// What ssh says when it is refused the login: a forward that heard it gave up, and waits for a person.
const REFUSED: &str = "me@one.example.org: Permission denied (publickey).";

/// What the file lists for a Computer: its host and nothing else.
fn a_computer(name: &str, host: &str) -> crate::config::MachineConfig {
    crate::config::MachineConfig { name: name.to_string(), host: host.to_string(), command: None, ssh_args: Vec::new(), watch: false }
}

/// The window is the window of the Computer `held`: the file lists it, and its Browser is the one that forwards its ports.
fn this_is_the_window_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, held: &crate::config::MachineConfig) {
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            ws.machine = Some(held.name.clone());
            ws.config.machines = vec![held.clone()];
        })
    });
}

/// The sign-ins that the sidebar's model is asked for while a test goes on, and where the chip of the Computer stands in it.
struct Heard {
    asked: Rc<RefCell<Vec<String>>>,
    ix: usize,
    _listening: gpui_kit::Subscription,
}

/// The Computer `name` has its chip in the sidebar, and what the model is asked for is noted.
fn listen(cx: &mut TestAppContext, ws: &Entity<Workspace>, name: &str) -> Heard {
    add(cx, ws, name, Status::Ready, Vec::new());
    let machines = cx.update(|cx| ws.read(cx).machines.clone());
    let ix = machines.read_with(cx, |machines, _| machines.position(name)).expect("the chip of the Computer");
    let asked: Rc<RefCell<Vec<String>>> = Rc::default();
    let seen = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(&machines, move |_, event: &MachinesEvent, _| {
            seen.borrow_mut().push(match event {
                MachinesEvent::SetUpForward { ix, local, remote } => format!("set up {ix} for {local}:{remote}"),
                MachinesEvent::SetUp(ix) => format!("set up {ix}"),
                _ => "something else".to_string(),
            });
        })
    });
    Heard { asked, ix, _listening: listening }
}

/// What the delegate of the Mac's web view tells after a load of the port `local` here, which nothing answers because the forward under it does not listen: the address that failed, and why.
fn the_page_refuses(cx: &mut TestAppContext, ws: &Entity<Workspace>, local: u16) -> String {
    let address = format!("http://127.0.0.1:{local}/");
    let tab = cx.update(|cx| ws.read(cx).native_tab().expect("a tab").id);
    for change in [Change::Loading(true), Change::Url(address.clone()), Change::Failed("the connection was refused".to_string()), Change::Url(String::new()), Change::Loading(false)] {
        cx.update(|cx| ws.update(cx, |ws, cx| ws.native_page_said(tab, change, cx)));
    }
    address
}

/// The window is drawn again: what a forward does is read at every frame, and nothing tells the window that it did.
fn drawn_again(cx: &mut TestAppContext, ws: &Entity<Workspace>, handle: gpui_kit::AnyWindowHandle) {
    cx.update(|cx| ws.update(cx, |_, cx| cx.notify()));
    frames(cx, handle);
}

#[gpui_kit::test]
fn a_page_that_did_not_load_because_its_forward_was_refused_a_login_offers_the_sign_in_with_try_again_beside_it(cx: &mut TestAppContext) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let ((_guard, handle, ws), _pane) = native_browser_with(cx, Rc::new(Noting(sent.clone())));
    let name = "refused-page-box";
    let held = a_computer(name, "me@one.example.org");
    this_is_the_window_of(cx, &ws, &held);
    let refused = StandIn::made_for(&held, 44_501, 3000, true, ForwardState::Failed(REFUSED.to_string()));
    let _sibling = StandIn::made_for(&held, 44_502, 8080, true, ForwardState::Failed(REFUSED.to_string()));
    let heard = listen(cx, &ws, name);
    let address = the_page_refuses(cx, &ws, 44_501);
    frames(cx, handle);

    assert!(kit::spots(cx, handle, "state-native-failed").contains_key("state-native-failed"), "the page's place says that the page did not load");
    let ways = kit::spots(cx, handle, "native-");
    assert!(ways.contains_key("native-set-up") && ways.contains_key("native-try-again"), "the sign-in, and `Try again` for after it: {:?}", ways.keys().collect::<Vec<_>>());
    assert!(!ways.contains_key("native-ask-agent"), "no agent can sign a person in to their Computer");

    // The press asks for the line of the Computer for this forward alone, and sends nothing to the page and asks nothing of the forwards: the line is typed, and the Return is the person's.
    let before = sent.borrow().len();
    kit::click(cx, handle, "native-", "native-set-up");
    assert_eq!(*heard.asked.borrow(), [format!("set up {} for 44501:3000", heard.ix)], "the sign-in of that forward, not the Computer's");
    assert_eq!(sent.borrow().len(), before, "the page was not asked for again by the press");
    assert!(!was_asked_to_try_again(name, 44_501) && !was_asked_to_try_again(name, 44_502), "no forward is asked by the press: the end of the command asks");

    // `Try again` asks for the same address, as it does for any page that did not load.
    kit::click(cx, handle, "native-", "native-try-again");
    assert_eq!(sent.borrow().last(), Some(&Go::Url(address)));
    assert_eq!(heard.asked.borrow().len(), 1, "and asks the sidebar for nothing");

    // The person signed in and the forward is up: the same page that did not load has the usual block, which offers no sign-in that has been made.
    drop(refused);
    let _up = StandIn::made_for(&held, 44_501, 3000, true, ForwardState::Listening);
    drawn_again(cx, &ws, handle);
    let ways = kit::spots(cx, handle, "native-");
    assert!(!ways.contains_key("native-set-up") && ways.contains_key("native-try-again") && ways.contains_key("native-ask-agent"), "{:?}", ways.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_page_that_did_not_load_for_any_other_reason_keeps_the_usual_failure_with_ask_agent(cx: &mut TestAppContext) {
    let ((_guard, handle, ws), _pane) = native_browser(cx);
    let name = "refused-page-other-box";
    let held = a_computer(name, "me@one.example.org");
    this_is_the_window_of(cx, &ws, &held);
    the_page_refuses(cx, &ws, 44_511);
    let usual = |cx: &mut TestAppContext, what: &str| {
        let ways = kit::spots(cx, handle, "native-");
        assert!(ways.contains_key("native-try-again") && ways.contains_key("native-ask-agent") && !ways.contains_key("native-set-up"), "{what}: {:?}", ways.keys().collect::<Vec<_>>());
    };

    // What a sign-in does not mend, and what tries by itself, is not a login that a person has to make; a page of a port that no forward holds is a server of this Mac's.
    for (what, state) in [
        ("being made", Some(ForwardState::Starting)),
        ("up", Some(ForwardState::Listening)),
        ("cut and asking again by itself", Some(ForwardState::Lost(REFUSED.to_string()))),
        ("a port here that is taken", Some(ForwardState::Failed("Port 44511 could not be listened on.".to_string()))),
        ("a key that changed", Some(ForwardState::Failed("WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!".to_string()))),
        ("no forward at all", None),
    ] {
        let _forward = state.map(|state| StandIn::made_for(&held, 44_511, 3000, true, state));
        drawn_again(cx, &ws, handle);
        usual(cx, what);
    }

    // The forward waits for a login, and the window is no Computer's: the first window's page is a server of this Mac, whatever a Computer's forward has at that port.
    let _refused = StandIn::made_for(&held, 44_511, 3000, true, ForwardState::Failed(REFUSED.to_string()));
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = None));
    drawn_again(cx, &ws, handle);
    usual(cx, "the first window");
}

/// A Browser pane in front of the window of the Computer `held`, stopped: the strip of that Computer's ports is drawn over the words that say so.
fn stopped_browser_of(cx: &mut TestAppContext, held: &crate::config::MachineConfig) -> Scene {
    let (guard, handle, ws) = with_a_shell(cx);
    this_is_the_window_of(cx, &ws, held);
    cx.update(|cx| ws.update(cx, |ws, _| ws.browser_being_reached()));
    handle
        .update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.run_command(Command::NewBrowserTab, window, cx)))
        .expect("the window is open");
    cx.run_until_parked();
    crate::workspace::float_window_tests::settle(cx, handle);
    cx.update(|cx| {
        ws.update(cx, |ws, cx| {
            ws.browser.conn = Conn::Disconnected;
            cx.notify();
        })
    });
    frames(cx, handle);
    (guard, handle, ws)
}

#[gpui_kit::test]
fn the_ports_of_a_computer_have_the_sign_in_beside_the_forward_that_waits_for_a_login_and_beside_no_other(cx: &mut TestAppContext) {
    let name = "refused-strip-box";
    let held = a_computer(name, "me@one.example.org");
    // One forward refused the login, one gave up for a port here that is taken, one was cut and asks again by itself, one is up.
    let refused = StandIn::made_for(&held, 44_601, 3000, true, ForwardState::Failed(REFUSED.to_string()));
    let _taken = StandIn::made_for(&held, 44_602, 8080, true, ForwardState::Failed("Port 44602 could not be listened on.".to_string()));
    let _cut = StandIn::made_for(&held, 44_603, 5173, true, ForwardState::Lost(REFUSED.to_string()));
    let _up = StandIn::made_for(&held, 44_604, 9000, true, ForwardState::Listening);
    let (_guard, handle, ws) = stopped_browser_of(cx, &held);

    let drawn = kit::spots(cx, handle, "browser-");
    for remote in [3000, 8080, 5173, 9000] {
        assert!(drawn.contains_key(&format!("browser-open-port-{remote}")), "the chip of :{remote} is kept: {:?}", drawn.keys().collect::<Vec<_>>());
    }
    assert!(drawn.contains_key("browser-set-up-port-3000"), "the forward that was refused the login has the sign-in: {:?}", drawn.keys().collect::<Vec<_>>());
    for remote in [8080, 5173, 9000] {
        assert!(!drawn.contains_key(&format!("browser-set-up-port-{remote}")), ":{remote} is not waiting for a login");
    }

    // No line to type, no sign-in offered: a place that ssh would read as an option is not one to type.
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.machines = vec![a_computer(name, "-oProxyCommand=x")]));
    drawn_again(cx, &ws, handle);
    assert!(!kit::spots(cx, handle, "browser-").contains_key("browser-set-up-port-3000"), "no line to type, so nothing to offer");
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.machines = vec![held.clone()]));
    drawn_again(cx, &ws, handle);

    // The press asks the sidebar's model for the line of the Computer for that forward alone.
    let heard = listen(cx, &ws, name);
    kit::click(cx, handle, "browser-", "browser-set-up-port-3000");
    assert_eq!(*heard.asked.borrow(), [format!("set up {} for 44601:3000", heard.ix)], "the sign-in of that forward, not the Computer's");
    for local in [44_601, 44_602, 44_603, 44_604] {
        assert!(!was_asked_to_try_again(name, local), "the press only types the line: no forward is asked until the command ends ({local})");
    }

    // The person signed in and the forward is up: the chip of its port stays, and the sign-in with it goes.
    drop(refused);
    let _back = StandIn::made_for(&held, 44_601, 3000, true, ForwardState::Listening);
    drawn_again(cx, &ws, handle);
    let drawn = kit::spots(cx, handle, "browser-");
    assert!(drawn.contains_key("browser-open-port-3000") && !drawn.contains_key("browser-set-up-port-3000"), "{:?}", drawn.keys().collect::<Vec<_>>());
}
