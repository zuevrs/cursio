//! Which Computer the end of a `Reconnect now` is of. The window tells how a connection ended with the name of the Computer and where the connection went (`computer_reconnected`), and a press of
//! `Reconnect now` keeps the host that it asked, so that what a Computer that had the name before says (one that a hand took out of the file and gave to another host while the window still held
//! it) ends nothing of the press on the one that has the name now. These tests tell each end as the shell does and press without the shell: nothing is dialled and no connection is made, and the window
//! is only listened to. The first two are of the host that a press keeps and of the matching alone, and need no window.

use super::check_tests::{kept_of, reload, window};
use super::job_tests::{given_to_another_host, updating_of};
use super::move_tests::{machine, with_view};
use super::*;
use crate::settings_ui::computers_check::{Ledger, ends_the_press};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;

// ---- the host that a press keeps, and the matching of an end with it: no window ------------------------------------------------------------------

#[test]
fn an_end_that_names_its_host_is_the_end_of_the_press_only_when_that_is_the_host_that_the_press_asked() {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let asked = Target::of(&old);
    assert!(ends_the_press(Some(&asked), Some(&Target::of(&old))), "the host that was asked ended it");
    assert!(!ends_the_press(Some(&asked), Some(&Target::of(&new))), "another host that has the name is not the host that was asked");
    // The host as the file writes it: spaces round the address, another name and `Watch` switched on are no other host.
    let spaced = MachineConfig { name: "crate".into(), host: " me@old ".into(), watch: true, ..old.clone() };
    assert!(ends_the_press(Some(&asked), Some(&Target::of(&spaced))));
    // The same address reached another way is another host.
    let by_options = MachineConfig { ssh_args: vec!["-p".into(), "2222".into()], ..old.clone() };
    let by_command = MachineConfig { command: Some("/opt/cursio".into()), ..old.clone() };
    assert!(!ends_the_press(Some(&asked), Some(&Target::of(&by_options))));
    assert!(!ends_the_press(Some(&asked), Some(&Target::of(&by_command))));
    // No host named, or none kept: the end is taken by the name, as every end always was.
    assert!(ends_the_press(Some(&asked), None));
    assert!(ends_the_press(None, Some(&Target::of(&new))));
    assert!(ends_the_press(None, None));
}

#[test]
fn the_host_that_a_press_asked_stays_with_the_press_and_goes_with_its_computer() {
    let (mut ledger, old, new) = (Ledger::default(), machine("box", "me@old"), machine("box", "me@new"));
    assert_eq!(ledger.asked(Errand::Reconnect, "box"), None, "nothing was pressed");
    let first = ledger.begin(Errand::Reconnect, "box", Target::of(&old), None);
    assert_eq!(ledger.asked(Errand::Reconnect, "box"), Some(&Target::of(&old)));
    assert_eq!(ledger.asked(Errand::Update, "box"), None, "a press is not an update of the Computer");
    assert_eq!(ledger.asked(Errand::Reconnect, "other"), None, "nor a press on another Computer");
    // Pressed again, with the file pointing the name elsewhere: the newer press stands, and the number of the older finds nothing.
    let second = ledger.begin(Errand::Reconnect, "box", Target::of(&new), None);
    assert_ne!(first, second);
    assert_eq!(ledger.find(first), None);
    assert_eq!(ledger.asked(Errand::Reconnect, "box"), Some(&Target::of(&new)));
    // An errand of another kind that comes and goes does not take it away.
    let update = ledger.begin(Errand::Update, "box", Target::of(&new), None);
    ledger.end(update);
    assert_eq!(ledger.asked(Errand::Reconnect, "box"), Some(&Target::of(&new)));
    // It ends with its number.
    ledger.end(second);
    assert_eq!(ledger.asked(Errand::Reconnect, "box"), None);
    // A Computer that is renamed takes the press with it, and one that is taken off the list lets it go.
    ledger.begin(Errand::Reconnect, "box", Target::of(&old), None);
    ledger.renamed("box", "crate");
    assert_eq!(ledger.asked(Errand::Reconnect, "box"), None);
    assert_eq!(ledger.asked(Errand::Reconnect, "crate"), Some(&Target::of(&old)));
    ledger.forget("crate");
    assert_eq!(ledger.asked(Errand::Reconnect, "crate"), None);
}

// ---- the window ----------------------------------------------------------------------------------------------------------------------------------

/// Every way that the window can end a connection that was asked for again, but the time that runs out: that has no host to name, it is the press's own, with its number.
fn every_end() -> Vec<Reconnect> {
    vec![Reconnect::Connected, Reconnect::NotOpen, Reconnect::Closed, Reconnect::Failed("ssh: connect to host box port 22: Connection refused".into())]
}

/// The window tells an end of its connection to `box`, naming the host that the connection went to (none: it names nobody).
fn tell(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, of: Option<&MachineConfig>, end: Reconnect) {
    with_view(cx, handle, view, |view, _, cx| view.computer_reconnected("box", of, end, cx));
}

/// `Reconnect now` is pressed on `box`: the row waits, and the window is asked. The time that is given to the press starts when its task is first run.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    with_view(cx, handle, view, |view, _, cx| view.reconnect_now("box", cx));
    cx.run_until_parked();
}

/// The number of the press that the row of `box` waits for, while it waits.
fn waiting(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<u64> {
    match updating_of(cx, view, "box") {
        Some(Updating::Reconnecting(press)) => Some(press),
        _ => None,
    }
}

/// The Computers that the window was asked for (`ReconnectMachine`) from now on, in the order of the asks.
fn listen(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Rc<RefCell<Vec<String>>> {
    let asked = Rc::new(RefCell::new(Vec::<String>::new()));
    let heard = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::ReconnectMachine(name) = event {
                heard.borrow_mut().push(name.clone());
            }
        })
        .detach();
    });
    asked
}

#[gpui_kit::test]
fn what_the_old_host_of_a_name_says_of_its_connection_ends_nothing_of_the_press_on_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    let asks = listen(cx, &view);
    // `Reconnect now` is pressed on the old host, and a hand gives the name to another host before the window says how it went.
    press(cx, handle, &view);
    given_to_another_host(cx, handle, &view, &new);
    assert_eq!(waiting(cx, &view), None, "the host that has the name now was not pressed");
    press(cx, handle, &view);
    let press = waiting(cx, &view).expect("the press on the new host waits for the window");
    for end in every_end() {
        tell(cx, handle, &view, Some(&old), end.clone());
        assert_eq!(waiting(cx, &view), Some(press), "{end:?} of the old host is no end of the press on the new one");
    }
    // Its own end ends the press.
    tell(cx, handle, &view, Some(&new), Reconnect::Connected);
    let done = updating_of(cx, &view, "box");
    assert!(matches!(done, Some(Updating::Done { reconnect: false, .. })), "{done:?}");
    // A second end of its own, and an end of the old host that comes later still, change nothing and ask for nothing again.
    tell(cx, handle, &view, Some(&new), Reconnect::Connected);
    tell(cx, handle, &view, Some(&old), Reconnect::Failed("late".into()));
    assert_eq!(updating_of(cx, &view, "box"), done);
    assert_eq!(*asks.borrow(), vec!["box".to_string(); 2], "the window was asked once for each press, and no end asked it again");
}

#[gpui_kit::test]
fn the_host_that_was_pressed_ends_its_own_press_with_every_end_and_may_be_pressed_again(cx: &mut TestAppContext) {
    let (first, other) = (machine("box", "me@box"), machine("other", "me@other"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&first));
    let asks = listen(cx, &view);
    press(cx, handle, &view);
    // `Watch` is switched on and another Computer is added meanwhile: no host that was pressed is another, so the press goes on.
    reload(cx, handle, &view, &[MachineConfig { watch: true, ..first.clone() }, other]);
    assert!(waiting(cx, &view).is_some(), "it is the same host: its press stands");
    let mut presses = 1;
    for of in [Some(&first), None] {
        let which = if of.is_some() { "an end that names its host" } else { "an end that names none" };
        for end in every_end() {
            if waiting(cx, &view).is_none() {
                press(cx, handle, &view);
                presses += 1;
            }
            tell(cx, handle, &view, of, end.clone());
            assert_eq!(waiting(cx, &view), None, "{which}: {end:?} ends the press");
            match (&end, updating_of(cx, &view, "box")) {
                (Reconnect::Failed(_), Some(Updating::Failed(_))) => {}
                (Reconnect::Failed(_), after) => panic!("{which}: a connection that failed is a failure: {after:?}"),
                (_, Some(Updating::Done { reconnect: false, .. })) => {}
                (_, after) => panic!("{which}: {end:?} is no failure, so it is done: {after:?}"),
            }
        }
    }
    assert_eq!(*asks.borrow(), vec!["box".to_string(); presses], "one ask of the window for each press, and none for an end");
}

#[gpui_kit::test]
fn the_time_that_ran_out_for_the_press_on_the_old_host_ends_nothing_of_the_press_on_the_new_one(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    press(cx, handle, &view);
    cx.executor().advance_clock(RECONNECT_WITHIN / 2);
    given_to_another_host(cx, handle, &view, &new);
    press(cx, handle, &view);
    let press = waiting(cx, &view).expect("the press on the new host waits for the window");
    // The minute of the old press runs out here, and the new press has half of its minute to go.
    cx.executor().advance_clock(RECONNECT_WITHIN / 2);
    cx.run_until_parked();
    assert_eq!(waiting(cx, &view), Some(press), "the time of the old press is no end of the new one");
    // Its own time runs out, and the row says that nothing came.
    cx.executor().advance_clock(RECONNECT_WITHIN / 2);
    cx.run_until_parked();
    assert_eq!(waiting(cx, &view), None);
    assert!(matches!(updating_of(cx, &view, "box"), Some(Updating::Done { reconnect: false, .. })), "{:?}", updating_of(cx, &view, "box"));
}

#[gpui_kit::test]
fn a_press_on_a_computer_that_was_taken_off_the_list_has_no_end_to_put_on_the_host_that_has_the_name_later(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    let asks = listen(cx, &view);
    press(cx, handle, &view);
    // `Remove` on the page, then the file loses the name, and later has it for another host.
    with_view(cx, handle, &view, |view, _, cx| view.forget_machine("box".into(), cx));
    reload(cx, handle, &view, &[]);
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new(), "the press goes with its Computer");
    tell(cx, handle, &view, Some(&old), Reconnect::Connected);
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new(), "an end that comes for a name that is not listed is told to nobody");
    reload(cx, handle, &view, std::slice::from_ref(&new));
    for end in every_end() {
        tell(cx, handle, &view, Some(&old), end);
    }
    tell(cx, handle, &view, None, Reconnect::Closed);
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new(), "nothing was pressed on the host that has the name now, so nothing ended");
    assert!(!cx.update(|cx| view.read(cx).computers.is_busy("box")), "and nothing keeps it busy");
    assert_eq!(*asks.borrow(), vec!["box".to_string()], "the one press asked the window, and nothing asked it again");
}

#[gpui_kit::test]
fn a_name_that_the_file_points_elsewhere_lets_go_of_the_press_on_the_old_address_and_takes_only_the_end_of_the_new_one(cx: &mut TestAppContext) {
    let (old, elsewhere) = (machine("box", "me@old"), machine("box", "me@elsewhere"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    press(cx, handle, &view);
    // The same name, pointed at another address in the file, with no `Remove` between: it is another host, and it was not pressed.
    reload(cx, handle, &view, std::slice::from_ref(&elsewhere));
    assert_eq!(updating_of(cx, &view, "box"), None);
    tell(cx, handle, &view, Some(&old), Reconnect::Connected);
    assert_eq!(updating_of(cx, &view, "box"), None, "what the old address says is told of nobody");
    // It is pressed itself: the old address says its end first, then the new one's own.
    press(cx, handle, &view);
    let press = waiting(cx, &view).expect("the press on the new address waits for the window");
    tell(cx, handle, &view, Some(&old), Reconnect::Closed);
    assert_eq!(waiting(cx, &view), Some(press));
    tell(cx, handle, &view, Some(&elsewhere), Reconnect::Closed);
    assert_eq!(waiting(cx, &view), None, "its own end ends the press");
}
