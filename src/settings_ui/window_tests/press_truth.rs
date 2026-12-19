//! What a row says after a press that starts work, for the buttons of the settings: the press is taken at once (what was offered is not offered again as if nothing happened) and every way
//! that the work can end puts the row in a state that is its own, one of: it worked, it failed, it changed nothing, it is still going, it was let go of. One table for each button lists the end and the
//! state that the row must be in after it. No word is pinned: a state is what the page says of itself (`describe`) and the control that is drawn, never its sentence. The windows are GPUI's test
//! platform: nothing is reached and nothing is started.

use super::*;
use crate::settings_ui::computers::RECONNECT_WITHIN;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// How the row of an update under the computer `away` stands, as the page says of itself.
fn row_under_away(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> &'static str {
    let said = said(cx, view);
    let line = said.lines().map(str::trim).find_map(|line| line.strip_prefix("update away: ")).unwrap_or("");
    if line.is_empty() {
        "none"
    } else if line.starts_with("reconnecting") {
        "reconnecting"
    } else if line.starts_with("done, reconnect offered") {
        "offers reconnect"
    } else if line.starts_with("done") {
        "done"
    } else if line.starts_with("failed") {
        "failed"
    } else {
        "busy"
    }
}

/// `Reconnect now` after an update there: each end that the window can tell, then the time that runs out when it tells none, and the state that the row stands in after it. `TookLong` is the last,
/// so that the time given to each press before it runs out in the same turn as its own, and leaves the press that stands alone.
fn reconnect_ends() -> Vec<(Reconnect, &'static str)> {
    vec![
        (Reconnect::Connected, "done"),
        (Reconnect::NotOpen, "done"),
        (Reconnect::Closed, "done"),
        (Reconnect::Failed("ssh: connect to host away port 22: Connection refused".into()), "failed"),
        (Reconnect::TookLong, "done"),
    ]
}

/// The window tells an end of its connection to `away`, as the shell does: with the host that the connection went to, which is the one that the press asked (a press and an end of two hosts are
/// `computers/reconnect_tests.rs`).
fn tell_reconnect(cx: &mut TestAppContext, view: &Entity<SettingsView>, end: Reconnect) {
    let went_to = machine("away", "me@away");
    cx.update(|cx| view.update(cx, |view, cx| view.computer_reconnected("away", Some(&went_to), end, cx)));
}

#[gpui_kit::test]
fn reconnect_now_is_taken_at_once_and_each_end_of_it_leaves_the_row_in_a_state_of_its_own_with_no_second_chip(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("studio", "me@studio"), machine("away", "me@away")], ..Config::default() };
    let (_guard, handle, view) = computers_window(cx, &config);
    let asked = Rc::new(RefCell::new(Vec::<String>::new()));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::ReconnectMachine(name) = event {
                heard.borrow_mut().push(name.clone());
            }
        })
        .detach();
    });
    let offer = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.update_ended_offering_reconnect("away", cx))).expect("the window is open");
    };
    offer(cx);
    assert!(drawn(cx, handle).has("reconnect-machine-1"), "an update that left the build before running offers `Reconnect now`");
    assert_eq!(row_under_away(cx, &view), "offers reconnect");
    // A connection that was made for another reason is no end of a press that was never made: the row stands as it was.
    tell_reconnect(cx, &view, Reconnect::Connected);
    assert_eq!(row_under_away(cx, &view), "offers reconnect", "nothing was pressed, so nothing ended");
    for (presses, (end, after)) in reconnect_ends().into_iter().enumerate() {
        offer(cx);
        click(cx, handle, "reconnect-machine-1");
        // The time that is given to the press starts when its task is first run.
        cx.run_until_parked();
        assert_eq!(*asked.borrow(), vec!["away".to_string(); presses + 1], "a press asks the window once, for the computer it was pressed under");
        assert_eq!(row_under_away(cx, &view), "reconnecting", "the press is taken at once, before the window says anything");
        assert!(!drawn(cx, handle).has("reconnect-machine-1"), "the chip that was pressed is not there to press again while it is on its way");
        if end == Reconnect::TookLong {
            cx.executor().advance_clock(RECONNECT_WITHIN);
            cx.run_until_parked();
        } else {
            tell_reconnect(cx, &view, end.clone());
        }
        assert_eq!(row_under_away(cx, &view), after, "after {end:?}");
        assert!(!drawn(cx, handle).has("reconnect-machine-1"), "no end offers the same press again: {end:?}");
    }
}

/// What the page says of its computers, for a list of one.
fn computer_lines(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).describe_computer_lines().unwrap_or_default())
}

#[gpui_kit::test]
fn a_wake_that_could_not_leave_this_mac_says_why_once_claims_no_wake_and_asks_for_no_connection(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("sleeper", "me@sleeper")], ..Config::default() };
    let (_guard, handle, view) = computers_window(cx, &config);
    let asked = Rc::new(RefCell::new(Vec::<String>::new()));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::ReconnectMachine(name) = event {
                heard.borrow_mut().push(name.clone());
            }
        })
        .detach();
    });
    let silent = Standing::Failed("ssh: connect to host sleeper port 22: Operation timed out".into());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.standing.insert("sleeper".into(), silent.clone());
            cx.notify();
        })
    })
    .expect("the window is open");
    let before = computer_lines(cx, &view);
    // An address that is no hardware address fails before a packet is made: nothing is sent and no network is asked.
    let info = crate::wake::WakeInfo { mac: "not a hardware address".into(), broadcast: String::new() };
    let why = crate::io_words::why(&crate::wake::wake(&info.mac, &info.broadcast).expect_err("no packet can be made of it"));
    for press in 1..=2 {
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.wake_machine("sleeper", &info, cx))).expect("the window is open");
        let after = computer_lines(cx, &view);
        assert_ne!(after, before, "press {press}: the row says that the packet did not leave");
        assert_eq!(after.matches(&why).count(), 1, "press {press}: the row says why, once: {after}");
    }
    assert!(!crate::wake::wake_sent("sleeper"), "no wake is claimed for a packet that was not sent");
    assert!(asked.borrow().is_empty(), "no connection is asked for after a wake that went nowhere");
    cx.update(|cx| assert_eq!(view.read(cx).standing.get("sleeper"), Some(&silent), "the computer is not asked again: nothing came of the wake"));
}
