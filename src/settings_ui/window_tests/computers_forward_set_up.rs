//! `Set up in a Terminal tab` in the row of ONE forward of a Computer: a forward that gave up because its login was refused (ssh never asks: `BatchMode`) waits for a person, and its row on the
//! Computers page offers the same line as the Computer's own strip, with `Try again` beside it for after. It types the ssh line of the Computer into a new Terminal tab and does not run it, and
//! says which forward it was for (`SettingsEvent::SetUpForward`), so that the end of the command asks that forward and no other. A forward that gave up for another reason, one that tries again by
//! itself and one that is up have no such button, and a place that ssh would read as an option has no line to type. The forwards are stand-ins put into the list by hand: no ssh runs and no port is taken.

use super::*;
use crate::forward::{StandIn, State as ForwardState, was_asked_to_try_again};

/// What ssh says when it is refused the login: a forward that heard it gave up, and waits for a person.
const REFUSED: &str = "me@one.example.org: Permission denied (publickey).";

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// A forward of the file: the port here, the port there, on.
fn forward(name: &str, local: u16, remote: u16) -> config::ForwardConfig {
    config::ForwardConfig { name: format!("{name}:{local}"), machine: name.to_string(), local, remote, label: None, on: true }
}

/// The page, drawn after the card has risen (it rises for 120 ms when a page opens: a row measured in the middle of it is off by a point).
fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    drawn(cx, handle);
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    drawn(cx, handle)
}

/// What the page asks the window for as a sign-in: the Computer, the line, and for a forward the port here and the port there (none for the Computer's own, which this page does not ask for here).
type Asked = Rc<RefCell<Vec<(String, String, u16, u16)>>>;

fn sign_ins_asked(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Asked, gpui_kit::Subscription) {
    let asked = Asked::default();
    let heard = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::SetUpForward { name, line, local, remote } => heard.borrow_mut().push((name.clone(), line.clone(), *local, *remote)),
            SettingsEvent::SetUpComputer { name, line } => heard.borrow_mut().push((name.clone(), line.clone(), 0, 0)),
            _ => {}
        })
    });
    (asked, listening)
}

/// The ports of the Computer are shown, as the palette's `Forward a port` shows them.
fn show_the_ports(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_computer(name, Computing::Forward, window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_forward_that_waits_for_a_login_has_set_up_in_its_row_and_the_press_asks_for_that_forward_alone(cx: &mut TestAppContext) {
    let name = "forward-row-box";
    let held = machine(name, "me@one.example.org");
    let config = Config {
        machines: vec![held.clone()],
        forwards: vec![forward(name, 44_701, 3000), forward(name, 44_702, 8080), forward(name, 44_703, 5173), forward(name, 44_704, 9000)],
        ..Config::default()
    };
    // Two forwards were refused the login; one was cut and asks again by itself (with the same words); one is up.
    let _refused = StandIn::made_for(&held, 44_701, 3000, false, ForwardState::Failed(REFUSED.to_string()));
    let _sibling = StandIn::made_for(&held, 44_702, 8080, false, ForwardState::Failed(REFUSED.to_string()));
    let _cut = StandIn::made_for(&held, 44_703, 5173, false, ForwardState::Lost(REFUSED.to_string()));
    let _up = StandIn::made_for(&held, 44_704, 9000, false, ForwardState::Listening);
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let (asked, _listening) = sign_ins_asked(cx, &view);
    show_the_ports(cx, handle, &view, name);
    let boxes = settled(cx, handle);

    let drawn_names = || boxes.0.keys().cloned().collect::<Vec<_>>();
    assert!(boxes.has("forward-set-up-44701"), "the forward that was refused the login has the sign-in in its row: {:?}", drawn_names());
    assert!(boxes.has("forward-set-up-44702"), "and so has the other that was: each row has its own");
    assert!(boxes.has("forward-retry-44701") && boxes.has("forward-retry-44702"), "`Try again` stays beside it, for the person who signed in some other way");
    for local in [44_703, 44_704] {
        assert!(!boxes.has(&format!("forward-set-up-{local}")), "{local}: not waiting for a login that a person makes: {:?}", drawn_names());
    }

    // The press asks for the line of the Computer for this forward and no other, and asks nothing of any forward: the line is typed, and the Return is the person's.
    let line = remote::setup_line(&held).expect("a line to type for a plain host");
    click(cx, handle, "forward-set-up-44701");
    assert_eq!(*asked.borrow(), [(name.to_string(), line, 44_701, 3000)], "the sign-in of that forward, which says its two ports");
    for local in [44_701, 44_702, 44_703, 44_704] {
        assert!(!was_asked_to_try_again(name, local), "the press only types: a forward is asked when the command ends ({local})");
    }
}

#[gpui_kit::test]
fn a_forward_row_offers_the_sign_in_only_while_the_forward_waits_for_it_and_there_is_a_line_to_type(cx: &mut TestAppContext) {
    let name = "forward-row-odd-box";
    let held = machine(name, "me@one.example.org");
    let config = Config { machines: vec![held.clone()], forwards: vec![forward(name, 44_711, 3000)], ..Config::default() };
    let _refused = StandIn::made_for(&held, 44_711, 3000, false, ForwardState::Failed(REFUSED.to_string()));
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    show_the_ports(cx, handle, &view, name);
    assert!(settled(cx, handle).has("forward-set-up-44711"), "the forward is refused the login");

    // A host that ssh would read as an option has no line to type: the row has no sign-in, and keeps `Try again`.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.config.machines = vec![machine(name, "-oProxyCommand=x")];
            cx.notify();
        })
    })
    .expect("the window is open");
    let boxes = settled(cx, handle);
    assert!(!boxes.has("forward-set-up-44711") && boxes.has("forward-retry-44711"), "no line to type, so nothing to offer: {:?}", boxes.0.keys().collect::<Vec<_>>());

    // What a sign-in does not mend has none: a key that changed is looked into first (a yes typed in a terminal would trust the new one), and a port here that is taken is not a login.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.config.machines = vec![held.clone()];
            cx.notify();
        })
    })
    .expect("the window is open");
    drop(_refused);
    for said in ["WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!", "Port 44711 could not be listened on."] {
        let _failed = StandIn::made_for(&held, 44_711, 3000, false, ForwardState::Failed(said.to_string()));
        let boxes = settled(cx, handle);
        assert!(!boxes.has("forward-set-up-44711") && boxes.has("forward-retry-44711"), "{said}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    // And one that is being made, or is up, is not waiting for anything.
    for state in [ForwardState::Starting, ForwardState::Listening] {
        let _going = StandIn::made_for(&held, 44_711, 3000, false, state);
        assert!(!settled(cx, handle).has("forward-set-up-44711"));
    }
}
