//! Which Computer the answer of a check is of. What the window keeps of a Computer by asking it is kept by its name: how it stands, the build that it said, when it last answered, the check that is on its way and the
//! time that check was given. A name does not always mean the same Computer: a hand may take it out of the file and put another in its place, the rail or the palette may `Remove` it and `Add` give it to another host.
//! What the old one said, and what it is still going to say when its check ends, is no word about the one that stands under the name now. These tests put a way of asking in place of ssh, bring each answer by the
//! number of its check as the background does, and take a name out of the file as a hand does: nothing is dialled and no ssh is run.

use super::move_tests::{file_of, machine, with_view};
use super::*;
use crate::settings_ui::computers_check::{Heard, Transport};
use crate::settings_ui::window_tests::settings_window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The hosts that were asked, in the order that the questions came.
pub(super) type Asked = Arc<Mutex<Vec<String>>>;

pub(super) fn hosts(asked: &Asked) -> Vec<String> {
    asked.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

/// The names of the Computers in these tests: a Computer that has answered is asked for its load next, which is a connection of its own, and no test makes one.
pub(super) const NAMES: [&str; 5] = ["box", "one", "two", "other", "crate"];

/// The settings on the Computers page with these Computers, and a way of asking in place of ssh that answers no one: a test brings the answer of each check by its number. The hosts that were asked are written down.
pub(super) fn window(cx: &mut TestAppContext, machines: &[MachineConfig]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<SettingsView>, Asked) {
    let (guard, handle, view) = settings_window(cx, Page::Computers, &file_of(machines));
    let asked = Asked::default();
    let written = asked.clone();
    let transport: Transport = Rc::new(move |machine, _executor| {
        written.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(machine.host);
        Box::pin(std::future::pending())
    });
    with_view(cx, handle, &view, |view, _, _| {
        view.computers.meters_polling = None;
        view.computers.transport = transport;
        view.computers.meters_not_asked(&NAMES);
    });
    (guard, handle, view, asked)
}

/// `Check` on the line of the Computer.
fn check(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    with_view(cx, handle, view, |view, _, cx| view.try_machine(name, cx));
}

/// The answer of the check of this number comes, as the background brings it.
pub(super) fn answers(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, ticket: u64, heard: Heard) {
    with_view(cx, handle, view, |view, _, cx| view.checked(ticket, heard, None, cx));
}

fn refusal() -> Heard {
    Heard::refused("Permission denied (publickey).")
}

/// The file says this now, as it does after a hand edited it or another door of the app changed it.
pub(super) fn reload(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, machines: &[MachineConfig]) {
    with_view(cx, handle, view, |view, _, cx| {
        view.show(&file_of(machines), ThemeChoice::Auto, cx);
        view.computers.meters_not_asked(&NAMES);
    });
}

pub(super) fn standing_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, name: &str) -> Option<Standing> {
    cx.update(|cx| view.read(cx).standing.get(name).cloned())
}

fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, computer: &MachineConfig) -> Option<String> {
    cx.update(|cx| view.read(cx).computer_told(computer).map(|told| told.sentence))
}

/// Which of the things that the window keeps of a Computer by its name are there for `name`.
pub(super) fn kept_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, name: &str) -> Vec<&'static str> {
    cx.update(|cx| {
        let view = view.read(cx);
        [
            ("how it stands", view.standing.contains_key(name)),
            ("a build that it said", view.builds.contains_key(name)),
            ("what it said of the agents there", view.there.contains_key(name)),
            ("what it said of an agent set up there", view.there_said.contains_key(name)),
            ("an agent that is being set up there", view.there_busy.as_ref().is_some_and(|(busy, _)| busy == name)),
            ("how its update stands", view.computers.updates.contains_key(name)),
            ("when it last answered", view.computers.heard.contains_key(name)),
            ("the build that going back would run", view.computers.previous.contains_key(name)),
            ("why a wake did not leave", view.computers.wake_failed.contains_key(name)),
            ("its line pressed open", view.computers.unfolded.contains(name)),
        ]
        .into_iter()
        .filter(|(_, kept)| *kept)
        .map(|(what, _)| what)
        .collect()
    })
}

pub(super) fn on_its_way(cx: &mut TestAppContext, view: &Entity<SettingsView>, ticket: u64) -> bool {
    cx.update(|cx| view.read(cx).computers.checks.find(ticket).is_some())
}

#[gpui_kit::test]
fn a_name_that_a_hand_took_out_and_gave_to_another_host_shows_nothing_of_the_host_that_answered_before(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&old));
    check(cx, handle, &view, "box");
    // The old host answers, and has an older Cursio: the window keeps how it stands, the build, when it answered and what going back would run.
    answers(cx, handle, &view, 1, Heard { answer: Ok(()), build: Some(remote::Build::Older), kept: None });
    with_view(cx, handle, &view, |view, _, _| {
        view.computers.previous.insert("box".into(), "0.1.0".into());
        view.computers.unfolded.insert("box".into());
        view.there.insert("box".into(), There::Mute { older: false });
    });
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Reached(None)));
    assert!(told(cx, &view, &old).is_some_and(|said| said.contains("older Cursio")), "while the old host stands under the name, what it said is told");
    // A hand takes the name out of the file, and later gives it to another host.
    reload(cx, handle, &view, &[]);
    reload(cx, handle, &view, std::slice::from_ref(&new));
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new(), "the host that has the name now shows nothing that the old one said");
    assert_eq!(told(cx, &view, &new), None, "and its line has nothing to say until it is asked");
    assert_eq!(cx.update(|cx| view.read(cx).last_answered("box")), None, "it did not answer anything");
    let lines = cx.update(|cx| view.read(cx).describe_computer_lines()).unwrap_or_default();
    assert!(lines.contains("box: not asked"), "{lines}");
    // It is asked for itself.
    check(cx, handle, &view, "box");
    assert_eq!(hosts(&asked), ["me@old", "me@new"]);
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying));
}

#[gpui_kit::test]
fn a_name_that_a_hand_took_out_and_gave_to_another_host_does_not_keep_the_refusal_of_the_host_that_had_it(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    check(cx, handle, &view, "box");
    answers(cx, handle, &view, 1, refusal());
    with_view(cx, handle, &view, |view, _, _| {
        // A press of `Wake` that could not leave this Mac.
        view.computers.wake_failed.insert("box".into(), "No network".into());
    });
    assert!(matches!(standing_of(cx, &view, "box"), Some(Standing::Failed(_))));
    assert!(told(cx, &view, &old).is_some_and(|said| said.contains("No network")), "while the old host has the name, why its wake did not go is told");
    reload(cx, handle, &view, &[]);
    reload(cx, handle, &view, std::slice::from_ref(&new));
    assert_eq!(standing_of(cx, &view, "box"), None, "the login that the old host refused is not refused by the new one");
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new());
    assert_eq!(told(cx, &view, &new), None);
}

#[gpui_kit::test]
fn a_check_that_is_on_its_way_when_a_name_is_given_to_another_host_is_not_taken_for_that_host(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&old));
    check(cx, handle, &view, "box");
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying));
    // A hand takes the name out of the file before the old host has answered, and gives it to another host.
    reload(cx, handle, &view, &[]);
    assert_eq!(standing_of(cx, &view, "box"), None, "nothing is waited for under a name that is not listed");
    assert!(!on_its_way(cx, &view, 1), "and the check of the host that had it ends with its Computer");
    reload(cx, handle, &view, std::slice::from_ref(&new));
    assert_eq!(standing_of(cx, &view, "box"), None, "the host that has the name now was never asked");
    check(cx, handle, &view, "box");
    assert_eq!(hosts(&asked), ["me@old", "me@new"], "each host was asked once, and each for itself");
    // The old host says no, then yes, late: neither is a word about the new one, which is still waited for.
    answers(cx, handle, &view, 1, refusal());
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying), "a late refusal is no word about the host that is asked now");
    answers(cx, handle, &view, 1, Heard::answered());
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying), "and a late yes is none");
    assert_eq!(cx.update(|cx| view.read(cx).last_answered("box")), None, "nothing is said to have answered");
    // Its own answer is taken, and only once.
    answers(cx, handle, &view, 2, Heard::answered());
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Reached(None)));
    answers(cx, handle, &view, 2, refusal());
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Reached(None)), "the same number comes no more");
}

#[gpui_kit::test]
fn a_check_that_the_old_host_did_not_answer_in_time_says_nothing_of_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    with_view(cx, handle, &view, |view, _, _| view.computers.within = Duration::from_secs(20));
    check(cx, handle, &view, "box");
    reload(cx, handle, &view, &[]);
    reload(cx, handle, &view, std::slice::from_ref(&new));
    cx.executor().advance_clock(Duration::from_secs(21));
    cx.run_until_parked();
    assert_eq!(standing_of(cx, &view, "box"), None, "the time that the old host was given is up, and that is no word about the new one: {:?}", standing_of(cx, &view, "box"));
    // The new host has a time of its own, from when it is asked.
    check(cx, handle, &view, "box");
    cx.executor().advance_clock(Duration::from_secs(21));
    cx.run_until_parked();
    let Some(Standing::Failed(why)) = standing_of(cx, &view, "box") else { panic!("{:?}", standing_of(cx, &view, "box")) };
    assert!(why.contains("20s"), "{why:?}");
}

#[gpui_kit::test]
fn the_time_that_the_old_host_was_given_does_not_cut_short_the_check_of_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    with_view(cx, handle, &view, |view, _, _| view.computers.within = Duration::from_secs(20));
    check(cx, handle, &view, "box");
    reload(cx, handle, &view, &[]);
    reload(cx, handle, &view, std::slice::from_ref(&new));
    cx.executor().advance_clock(Duration::from_secs(10));
    cx.run_until_parked();
    check(cx, handle, &view, "box");
    // The time of the old host is up while the new one is still waited for: it is waited for, for its own 20 seconds.
    cx.executor().advance_clock(Duration::from_secs(11));
    cx.run_until_parked();
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying), "{:?}", standing_of(cx, &view, "box"));
    cx.executor().advance_clock(Duration::from_secs(10));
    cx.run_until_parked();
    assert!(matches!(standing_of(cx, &view, "box"), Some(Standing::Failed(_))), "its own time is up now: {:?}", standing_of(cx, &view, "box"));
}

/// Two Computers are asked. The name of the first is taken out of the file and given to a third host, and the old answer of the first and the answer of the second come in the order that is asked for.
fn two_peers(cx: &mut TestAppContext, old_first: bool) {
    let (one, two, third) = (machine("one", "me@one"), machine("two", "me@two"), machine("one", "me@third"));
    let (_guard, handle, view, asked) = window(cx, &[one, two.clone()]);
    check(cx, handle, &view, "one");
    check(cx, handle, &view, "two");
    reload(cx, handle, &view, std::slice::from_ref(&two));
    reload(cx, handle, &view, &[third, two]);
    assert_eq!(standing_of(cx, &view, "two"), Some(Standing::Trying), "the Computer that stayed is still waited for");
    assert_eq!(standing_of(cx, &view, "one"), None, "and the name that was given to another host is not");
    if old_first {
        answers(cx, handle, &view, 1, refusal());
        answers(cx, handle, &view, 2, Heard::answered());
    } else {
        answers(cx, handle, &view, 2, Heard::answered());
        answers(cx, handle, &view, 1, refusal());
    }
    assert_eq!(standing_of(cx, &view, "two"), Some(Standing::Reached(None)), "the Computer that stayed takes its answer, whenever it comes");
    assert_eq!(standing_of(cx, &view, "one"), None, "the answer of the host that had the name is nobody's");
    check(cx, handle, &view, "one");
    assert_eq!(hosts(&asked), ["me@one", "me@two", "me@third"], "the host that has the name now is asked for itself");
    answers(cx, handle, &view, 3, Heard::answered());
    assert_eq!(standing_of(cx, &view, "one"), Some(Standing::Reached(None)));
    // What the old host says once more does not undo it, and does not reach the other Computer.
    answers(cx, handle, &view, 1, refusal());
    assert_eq!(standing_of(cx, &view, "one"), Some(Standing::Reached(None)));
    assert_eq!(standing_of(cx, &view, "two"), Some(Standing::Reached(None)));
}

#[gpui_kit::test]
fn two_computers_answer_out_of_order_and_the_old_host_of_a_given_name_answers_first(cx: &mut TestAppContext) {
    two_peers(cx, true);
}

#[gpui_kit::test]
fn two_computers_answer_out_of_order_and_the_old_host_of_a_given_name_answers_last(cx: &mut TestAppContext) {
    two_peers(cx, false);
}

#[gpui_kit::test]
fn a_computer_that_is_only_renamed_or_watched_keeps_its_check_and_what_it_said(cx: &mut TestAppContext) {
    let (first, second) = (machine("box", "me@box"), machine("other", "me@other"));
    let (_guard, handle, view, _asked) = window(cx, &[first.clone(), second.clone()]);
    check(cx, handle, &view, "box");
    check(cx, handle, &view, "other");
    answers(cx, handle, &view, 1, Heard::answered());
    // `Watch` is switched on for both while the second is asked: no host changed, and the answer that comes is taken.
    let watched = |one: &MachineConfig| MachineConfig { watch: true, ..one.clone() };
    reload(cx, handle, &view, &[watched(&first), watched(&second)]);
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Reached(None)), "what it said stands");
    assert_eq!(standing_of(cx, &view, "other"), Some(Standing::Trying), "and the check that is on its way goes on");
    answers(cx, handle, &view, 2, Heard::answered());
    assert_eq!(standing_of(cx, &view, "other"), Some(Standing::Reached(None)));
    // The first is renamed, as `Rename` on its line does: the same host under another name, which keeps what it said.
    let renamed = MachineConfig { name: "crate".into(), ..watched(&first) };
    with_view(cx, handle, &view, |view, _, cx| {
        view.machine_renamed("box", "crate");
        view.show(&file_of(&[renamed.clone(), watched(&second)]), ThemeChoice::Auto, cx);
        view.computers.meters_not_asked(&NAMES);
    });
    assert_eq!(standing_of(cx, &view, "crate"), Some(Standing::Reached(None)));
    assert!(cx.update(|cx| view.read(cx).last_answered("crate")).is_some(), "it is the same computer: when it answered goes with it");
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new(), "and nothing stays under the name that is free");
    assert_eq!(standing_of(cx, &view, "other"), Some(Standing::Reached(None)), "a Computer that was not changed keeps what it said");
}

#[gpui_kit::test]
fn computers_that_the_file_lost_are_let_go_as_the_pages_own_remove_lets_them_go(cx: &mut TestAppContext) {
    let (one, two, other) = (machine("one", "me@one"), machine("two", "me@two"), machine("other", "me@other"));
    let (_guard, handle, view, _asked) = window(cx, &[one, two, other]);
    // All three are asked. The first two have answered, and the third is still waited for.
    for name in ["one", "two", "other"] {
        check(cx, handle, &view, name);
    }
    answers(cx, handle, &view, 1, Heard::answered());
    answers(cx, handle, &view, 2, Heard::answered());
    with_view(cx, handle, &view, |view, _, _| {
        for name in ["one", "two"] {
            view.computers.unfolded.insert(name.into());
            view.there.insert(name.into(), There::Mute { older: false });
        }
        view.agents_there = Some("two".into());
        view.connecting = Some("other".into());
    });
    // `Remove` on the page takes the first; the rail, the palette or a hand take the others, and the window is told only what the file says.
    with_view(cx, handle, &view, |view, _, cx| view.forget_machine("one".into(), cx));
    reload(cx, handle, &view, &[]);
    for name in ["one", "two", "other"] {
        assert_eq!(kept_of(cx, &view, name), Vec::<&str>::new(), "{name}");
        assert_eq!(standing_of(cx, &view, name), None, "{name}");
    }
    assert!(!on_its_way(cx, &view, 3), "what was on its way to the third is let go with it");
    let (agents, connecting) = cx.update(|cx| (view.read(cx).agents_there.clone(), view.read(cx).connecting.clone()));
    assert_eq!((agents, connecting), (None, None), "the block of agents and the steps of reaching a Computer go with it");
    // The answer that comes later is put on nothing.
    answers(cx, handle, &view, 3, Heard::answered());
    assert_eq!(standing_of(cx, &view, "other"), None);
}

#[gpui_kit::test]
fn a_computer_that_is_given_to_another_host_does_not_say_that_a_wake_was_sent_to_it(cx: &mut TestAppContext) {
    // The mark of a wake that was sent is one for the whole process, by name: this test names a Computer of its own.
    let name = "wake-mark-stand-in";
    let (old, new, third) = (machine(name, "me@old"), machine(name, "me@new"), machine(name, "me@third"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    check(cx, handle, &view, name);
    answers(cx, handle, &view, 1, Heard::refused("ssh: connect to host old port 22: Operation timed out"));
    crate::wake::mark_sent(name);
    assert!(told(cx, &view, &old).is_some_and(|said| said.contains(crate::wake::WAKE_SENT_MESSAGE)), "a wake was sent to the old host, and its line says so");
    reload(cx, handle, &view, &[]);
    assert!(!crate::wake::wake_sent(name), "a Computer that is not listed has no wake that waits");
    reload(cx, handle, &view, std::slice::from_ref(&new));
    check(cx, handle, &view, name);
    answers(cx, handle, &view, 2, Heard::refused("ssh: connect to host new port 22: Operation timed out"));
    assert!(told(cx, &view, &new).is_some_and(|said| !said.contains(crate::wake::WAKE_SENT_MESSAGE)), "no wake was sent to the host that has the name now: {:?}", told(cx, &view, &new));
    // A wake sent to it, and the file points the name at a third host: that one has had none either.
    crate::wake::mark_sent(name);
    reload(cx, handle, &view, std::slice::from_ref(&third));
    assert!(!crate::wake::wake_sent(name), "a Computer that is pointed elsewhere is not the one that was woken");
    crate::wake::clear_sent(name);
}
