//! Which Computer the end of a `Reconnect now` is of. The window tells how a connection ended with the name of the Computer and where the connection went (`computer_reconnected`), and a press of
//! `Reconnect now` keeps the host that it asked, so that what a Computer that had the name before says (one that a hand took out of the file and gave to another host while the window still held
//! it) ends nothing of the press on the one that has the name now. These tests tell each end as the shell does and press without the shell: nothing is dialled and no connection is made, and the window
//! is only listened to. The first two are of the host that a press keeps and of the matching alone, and need no window. The last five are of what the sheet that sends and fetches does while the press is
//! made: the file that is asked about or on its way (`Moving`) is the sheet's, with a number of its own, and the press, its end and the minute that it is given leave it as it was, start no other and
//! ask for nothing again, whatever the far end or the job says of the file after it, and whatever the file says of the Computer meanwhile. What is typed under the row stays too.

use super::check_tests::{answers, kept_of, reload, window};
use super::job_tests::{given_to_another_host, updating_of};
use super::move_tests::{asked_of, fetch_of, machine, underway, with_view};
use super::*;
use crate::settings_ui::computers_check::{Heard, Ledger, ends_the_press};
use crate::settings_ui::window_tests::drawn;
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

// ---- a file that is asked about or moves on the sheet while `Reconnect now` is pressed --------------------------------------------------------------

/// How the sheet stands, in a line: nothing, the far end being asked about a file, a question for it to say yes to, the file on its way with the bytes that have gone, or the words of how it ended.
fn sheet(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| match &view.read(cx).computers.moving {
        None => "nothing".to_string(),
        Some(Moving::Preparing { op, .. }) => format!("asking about file {op}"),
        Some(Moving::Confirming { op, .. }) => format!("question for file {op}"),
        Some(Moving::Underway { op, done, .. }) => format!("file {op} on its way, {done} bytes"),
        Some(Moving::Finished { words, failed, .. }) => format!("ended, failed {failed}: {words}"),
    })
}

/// The sheet holds `moving` for `box`, and `moves` files have been asked about so far.
fn hold(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, moving: Moving, moves: u64) {
    with_view(cx, handle, view, |view, _, _| {
        view.computers.moves = moves;
        view.computers.moving = Some(moving);
    });
}

/// How many files the sheet has asked about.
fn asked_about(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> u64 {
    cx.update(|cx| view.read(cx).computers.moves)
}

/// What the window keeps of `box` but how its update stands (that is the press's own): how it stands, the build and the agents that it said, when it answered, and its line pressed open.
fn known(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<&'static str> {
    kept_of(cx, view, "box").into_iter().filter(|what| *what != "how its update stands").collect()
}

#[gpui_kit::test]
fn a_press_of_reconnect_now_leaves_the_file_that_the_sheet_asks_about_or_moves_as_it_was_and_starts_no_other(cx: &mut TestAppContext) {
    let host = machine("box", "me@box");
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&host));
    let asks = listen(cx, &view);
    let (sending, stop_sending) = underway(&host, 1);
    let stop_fetching = Arc::new(AtomicBool::new(false));
    let fetching = Moving::Underway { machine: "box".into(), plan: fetch_of(&host), done: 3, cancel: stop_fetching.clone(), op: 1 };
    let cases = [
        ("the far end is asked", Moving::Preparing { machine: "box".into(), op: 1 }, Arc::new(AtomicBool::new(false)), "asking about file 1"),
        ("a question waits for a yes", Moving::Confirming { machine: "box".into(), plan: asked_of(&host), op: 1 }, Arc::new(AtomicBool::new(false)), "question for file 1"),
        ("a file goes there", sending, stop_sending, "file 1 on its way, 3 bytes"),
        ("a file comes from there", fetching, stop_fetching, "file 1 on its way, 3 bytes"),
    ];
    for (n, (case, standing, stop, says)) in cases.into_iter().enumerate() {
        hold(cx, handle, &view, standing, 1);
        press(cx, handle, &view);
        assert!(waiting(cx, &view).is_some(), "{case}: the row waits for the window");
        assert_eq!(sheet(cx, &view), says, "{case}: the press takes nothing from the sheet");
        assert!(!stop.load(Ordering::SeqCst), "{case}: the file is not told to stop");
        assert_eq!(asked_about(cx, &view), 1, "{case}: no other file is asked about");
        // The window says that the connection was made again, and then the minute that the press was given runs out: neither is a word about the file.
        tell(cx, handle, &view, Some(&host), Reconnect::Connected);
        assert_eq!(waiting(cx, &view), None, "{case}: the end of the press ends it");
        cx.executor().advance_clock(RECONNECT_WITHIN);
        cx.run_until_parked();
        assert_eq!(sheet(cx, &view), says, "{case}: the end of the press leaves the sheet as it was");
        assert!(!stop.load(Ordering::SeqCst), "{case}: and the file is still not told to stop");
        assert_eq!(asked_about(cx, &view), 1, "{case}: and still no other file is asked about");
        assert_eq!(*asks.borrow(), vec!["box".to_string(); n + 1], "{case}: the window was asked once for each press, and nothing asked it again");
    }
}

#[gpui_kit::test]
fn what_the_far_end_and_the_job_say_after_a_press_of_reconnect_now_is_taken_once_and_only_for_the_file_it_is_about(cx: &mut TestAppContext) {
    let host = machine("box", "me@box");
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&host));
    let asks = listen(cx, &view);
    let (plan, fetch) = (asked_of(&host), fetch_of(&host));
    // The far end is asked about file 1 when the press is made: its answer comes after the window said how the press went, and it is the question for that file, which waits for a yes.
    hold(cx, handle, &view, Moving::Preparing { machine: "box".into(), op: 1 }, 1);
    press(cx, handle, &view);
    tell(cx, handle, &view, Some(&host), Reconnect::Connected);
    with_view(cx, handle, &view, |view, _, cx| view.planned(1, "box", Ok(plan.clone()), cx));
    assert_eq!(sheet(cx, &view), "question for file 1", "the answer is taken, and nothing is started without the yes");
    assert_eq!(asked_about(cx, &view), 1);
    // File 2 goes there when the press is made, and the minute of the press runs out before the window says anything: the row says that nothing came, and the file goes on.
    hold(cx, handle, &view, underway(&host, 2).0, 2);
    press(cx, handle, &view);
    cx.executor().advance_clock(RECONNECT_WITHIN);
    cx.run_until_parked();
    assert_eq!(waiting(cx, &view), None, "the minute ran out");
    assert!(matches!(updating_of(cx, &view, "box"), Some(Updating::Done { reconnect: false, .. })));
    assert_eq!(sheet(cx, &view), "file 2 on its way, 3 bytes", "and the file goes on");
    // The end of the window comes late and changes neither the row nor the file. What file 1 said when it ended comes late too, and is no word about file 2.
    let ended = updating_of(cx, &view, "box");
    tell(cx, handle, &view, Some(&host), Reconnect::Connected);
    assert_eq!(updating_of(cx, &view, "box"), ended);
    with_view(cx, handle, &view, |view, _, cx| {
        view.moved(1, "box", "me@box", &plan, Ok(99), cx);
        view.moved(1, "box", "me@box", &plan, Err(Ok(())), cx);
    });
    assert_eq!(sheet(cx, &view), "file 2 on its way, 3 bytes", "what file 1 said is not told of file 2");
    // Its own count is taken and its own end is told once: the same end again, and a failure that comes after it, change nothing.
    with_view(cx, handle, &view, |view, _, cx| view.moved(2, "box", "me@box", &plan, Ok(9), cx));
    assert_eq!(sheet(cx, &view), "file 2 on its way, 9 bytes");
    with_view(cx, handle, &view, |view, _, cx| view.moved(2, "box", "me@box", &plan, Err(Ok(())), cx));
    let said = sheet(cx, &view);
    assert!(said.starts_with("ended, failed false: ") && said.contains("box:/home/me/inbox/notes.txt") && !said.contains("me@box"), "{said}");
    with_view(cx, handle, &view, |view, _, cx| {
        view.moved(2, "box", "me@box", &plan, Err(Ok(())), cx);
        view.moved(2, "box", "me@box", &plan, Err(Err(transfer::Failure::Said("late".into()))), cx);
    });
    assert_eq!(sheet(cx, &view), said, "it is told once");
    // File 3 comes from there and the connection breaks under it after the press: the sheet says so once, as a failure, and asks about no file again. Sending it again is the person's.
    hold(cx, handle, &view, Moving::Underway { machine: "box".into(), plan: fetch.clone(), done: 3, cancel: Arc::new(AtomicBool::new(false)), op: 3 }, 3);
    press(cx, handle, &view);
    tell(cx, handle, &view, Some(&host), Reconnect::Connected);
    with_view(cx, handle, &view, |view, _, cx| view.moved(3, "box", "me@box", &fetch, Err(Err(transfer::Failure::Said("the connection broke".into()))), cx));
    assert_eq!(sheet(cx, &view), "ended, failed true: the connection broke");
    assert_eq!(asked_about(cx, &view), 3, "no file was asked about again");
    assert_eq!(*asks.borrow(), vec!["box".to_string(); 3], "the window was asked once for each press, and nothing that came after asked it again");
}

#[gpui_kit::test]
fn a_file_that_moves_when_the_name_is_given_to_another_host_after_a_press_is_told_to_stop_and_ends_as_a_file_of_the_host_that_was_asked(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    let asks = listen(cx, &view);
    let (moving, stop) = underway(&old, 1);
    hold(cx, handle, &view, moving, 1);
    press(cx, handle, &view);
    assert!(waiting(cx, &view).is_some(), "the row waits for the window");
    // The sheet says the Computer of the file that goes by its name while the name is reached as it was asked.
    let said_as = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).named_as_asked("box", &asked_of(&old)));
    assert_eq!(said_as(cx), "box");
    // A hand points the name at another host while the file goes and the press waits.
    reload(cx, handle, &view, std::slice::from_ref(&new));
    assert!(stop.load(Ordering::SeqCst), "the file is told to stop: the host that the name means now is not the one that it was asked of");
    assert_eq!(sheet(cx, &view), "file 1 on its way, 3 bytes", "it stays on the sheet until its job says how it ended");
    assert_eq!(said_as(cx), "me@old", "and while it stops it is said by the host that it was asked of, and not by a name that means another host now");
    assert_eq!(updating_of(cx, &view, "box"), None, "the press was of the old host, and the new one was not pressed");
    // What the old host says of its connection is the end of nothing here.
    tell(cx, handle, &view, Some(&old), Reconnect::Connected);
    assert_eq!(updating_of(cx, &view, "box"), None);
    // All of the file had gone when the job was told: it is at the host that was asked, and the sheet says that host and not the name.
    with_view(cx, handle, &view, |view, _, cx| view.moved(1, "box", "me@old", &asked_of(&old), Err(Ok(())), cx));
    let said = sheet(cx, &view);
    assert!(said.starts_with("ended, failed false: ") && said.contains("me@old:/home/me/inbox/notes.txt") && !said.contains("me@new"), "{said}");
    // The host that has the name is pressed: the late end of the old one is no end of that press, and the sheet says what it said.
    press(cx, handle, &view);
    let second = waiting(cx, &view).expect("the press on the new host waits for the window");
    tell(cx, handle, &view, Some(&old), Reconnect::Failed("late".into()));
    assert_eq!(waiting(cx, &view), Some(second), "the late end of the old host is no end of the press on the new one");
    assert_eq!(sheet(cx, &view), said);
    // The file is sent again, as the second one: what the first one's far end says late is no word about it.
    with_view(cx, handle, &view, |view, _, cx| {
        let op = view.computers.next_move();
        assert_eq!(op, 2, "the presses asked about no file");
        view.computers.moving = Some(Moving::Preparing { machine: "box".into(), op });
        view.planned(1, "box", Err("late".into()), cx);
        assert!(matches!(&view.computers.moving, Some(Moving::Preparing { op: 2, .. })), "the answer for the first file is not the answer for the second");
        view.planned(2, "box", Ok(asked_of(&new)), cx);
    });
    assert_eq!(sheet(cx, &view), "question for file 2", "the answer for the second file is taken, and it waits for a yes");
    assert_eq!(*asks.borrow(), vec!["box".to_string(); 2], "the window was asked once for each press, and nothing asked it again");
}

#[gpui_kit::test]
fn a_question_that_waits_is_refused_when_the_name_is_given_to_another_host_after_a_press_and_a_yes_starts_nothing(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    let asks = listen(cx, &view);
    let cases = [
        ("the far end is asked", Moving::Preparing { machine: "box".into(), op: 1 }),
        ("a question waits for a yes", Moving::Confirming { machine: "box".into(), plan: asked_of(&old), op: 1 }),
    ];
    for (case, standing) in cases {
        reload(cx, handle, &view, std::slice::from_ref(&old));
        hold(cx, handle, &view, standing, 1);
        press(cx, handle, &view);
        assert!(waiting(cx, &view).is_some(), "{case}: the row waits for the window");
        // A hand points the name at another host while the press waits: what was asked is refused, and the sheet says that nothing was moved.
        reload(cx, handle, &view, std::slice::from_ref(&new));
        let refused = sheet(cx, &view);
        assert!(refused.starts_with("ended, failed true: "), "{case}: {refused}");
        // A yes that is pressed after that, and what the far end of the old host answers late, start nothing and change nothing.
        with_view(cx, handle, &view, |view, _, cx| {
            view.confirm_moving(cx);
            view.planned(1, "box", Ok(asked_of(&old)), cx);
        });
        assert_eq!(sheet(cx, &view), refused, "{case}: no file is started for the host that has the name now");
        assert_eq!(asked_about(cx, &view), 1, "{case}: and none is asked about");
        // The host that has the name is pressed itself, and what the old host says of its connection is no end of that press.
        press(cx, handle, &view);
        let second = waiting(cx, &view).expect("the press on the new host waits for the window");
        tell(cx, handle, &view, Some(&old), Reconnect::Closed);
        assert_eq!(waiting(cx, &view), Some(second), "{case}: the late end of the old host is no end of the press on the new one");
        tell(cx, handle, &view, Some(&new), Reconnect::Connected);
        assert_eq!(waiting(cx, &view), None, "{case}: its own end ends it");
        assert_eq!(sheet(cx, &view), refused, "{case}: and leaves the sheet as it was");
        // The file is asked about again, as the second one: what the old host answers late is no word about it, and its own answer is a question that waits for a yes.
        with_view(cx, handle, &view, |view, _, cx| {
            let op = view.computers.next_move();
            assert_eq!(op, 2, "the presses asked about no file");
            view.computers.moving = Some(Moving::Preparing { machine: "box".into(), op });
            view.planned(1, "box", Ok(asked_of(&old)), cx);
            assert!(matches!(&view.computers.moving, Some(Moving::Preparing { op: 2, .. })), "the answer for the first file is not the answer for the second");
            view.planned(2, "box", Ok(asked_of(&new)), cx);
        });
        assert_eq!(sheet(cx, &view), "question for file 2", "{case}: the answer for the second file is taken, and it waits for a yes");
    }
    assert_eq!(*asks.borrow(), vec!["box".to_string(); 4], "the window was asked once for each press, and nothing asked it again");
}

#[gpui_kit::test]
fn what_is_typed_under_the_row_and_what_the_row_shows_stay_through_a_press_of_reconnect_now_while_a_file_moves(cx: &mut TestAppContext) {
    let host = machine("box", "me@box");
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&host));
    // The Computer answered and its row says what it knows of it; the sheet under the row is half typed.
    with_view(cx, handle, &view, |view, _, cx| view.try_machine("box", cx));
    answers(cx, handle, &view, 1, Heard { answer: Ok(()), build: Some(remote::Build::Older), kept: None });
    with_view(cx, handle, &view, |view, window, cx| {
        view.there.insert("box".into(), There::Mute { older: false });
        view.show_computer("box", Computing::Send, window, cx);
        view.type_field("path-here", "/Users/me/draft.txt", window, cx);
        view.type_field("path-there", "~/inbox/dra", window, cx);
    });
    let typed = ("/Users/me/draft.txt".to_string(), "~/inbox/dra".to_string());
    let before = known(cx, &view);
    assert!(before.len() >= 4, "the row knows how it stands, its build, its agents and when it answered: {before:?}");
    let (moving, stop) = underway(&host, 1);
    hold(cx, handle, &view, moving, 1);
    press(cx, handle, &view);
    tell(cx, handle, &view, Some(&host), Reconnect::Connected);
    with_view(cx, handle, &view, |view, _, cx| view.moved(1, "box", "me@box", &asked_of(&host), Ok(9), cx));
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| view.read(cx).transfer_fields(cx)), typed, "what was typed in the boxes is still there");
    assert_eq!(cx.update(|cx| view.read(cx).computers.open.clone()), Some(("box".to_string(), Block::Files)), "the sheet stays open under the row");
    assert_eq!(known(cx, &view), before, "the row keeps what it knew of the Computer");
    assert!(!stop.load(Ordering::SeqCst), "the file is not told to stop");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("files-here") && boxes.has("files-there") && boxes.has("transfer-cancel-0"), "the sheet is drawn with the file that is on its way");
    // The ports of the same row are opened and half typed, and the press and the end of the file go over them.
    with_view(cx, handle, &view, |view, window, cx| {
        view.show_computer("box", Computing::Forward, window, cx);
        view.type_field("port-here", "8080", window, cx);
        view.type_field("port-label", "web", window, cx);
    });
    press(cx, handle, &view);
    tell(cx, handle, &view, Some(&host), Reconnect::Connected);
    with_view(cx, handle, &view, |view, _, cx| view.moved(1, "box", "me@box", &asked_of(&host), Err(Ok(())), cx));
    cx.run_until_parked();
    let ports = cx.update(|cx| {
        let extras = &view.read(cx).computers;
        (extras.port_here.read(cx).text().to_string(), extras.port_label.read(cx).text().to_string())
    });
    assert_eq!(ports, ("8080".to_string(), "web".to_string()), "the ports that were typed are still in their boxes");
    assert_eq!(cx.update(|cx| view.read(cx).computers.open.clone()), Some(("box".to_string(), Block::Ports)), "the ports stay open under the row");
    assert_eq!(cx.update(|cx| view.read(cx).transfer_fields(cx)), typed, "and the boxes of the sheet keep what was typed in them");
    assert_eq!(known(cx, &view), before);
    assert!(drawn(cx, handle).has("forward-local"), "the ports are drawn");
}
