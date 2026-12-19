//! Which Computer what comes back later is of. Cursio put on a Computer, a look at its agents, an agent set up there and an update each go out with a number, and what they bring back is taken for the Computer
//! that they were sent to as the list holds it now (`computers_check::still_there`), never for another host that has its name: a hand may take a name out of the file and give it to another host while they
//! are on their way, and the rail or the palette may `Remove` it. These tests bring each answer by its number, as the background does, put a way of asking in place of ssh, and never start the errand itself:
//! nothing is dialled and no program is run. The first ones are of the numbers and of the matching alone, and need no window.

use super::check_tests::{Asked, NAMES, answers, hosts, kept_of, on_its_way, reload, standing_of, window};
use super::move_tests::{file_of, machine, with_view};
use super::*;
use crate::settings_ui::computers_check::{Heard, Ledger};
use gpui_kit::{AnyWindowHandle, TestAppContext};

// ---- the numbers, and the matching of an answer with the host that was asked: no window ---------------------------------------------------------------

#[test]
fn an_answer_is_matched_with_the_host_that_was_asked_and_with_no_other_that_has_the_name() {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let asked = Target::of(&old);
    assert_eq!(still_there("box", &asked, std::slice::from_ref(&old)).map(|one| one.host), Some("me@old".to_string()));
    assert!(still_there("box", &asked, std::slice::from_ref(&new)).is_none(), "another host has the name");
    assert!(still_there("box", &asked, &[]).is_none(), "nothing is listed");
    assert!(still_there("other", &asked, std::slice::from_ref(&old)).is_none(), "the name is not the one that was asked");
    // The same host, as the file writes it: spaces round the name and the address, and `watch` switched on, are not another host.
    let spaced = MachineConfig { name: " box ".into(), host: " me@old ".into(), watch: true, ..old.clone() };
    assert!(still_there("box", &asked, std::slice::from_ref(&spaced)).is_some());
    // The same name and address reached another way is not the host that was asked.
    let by_command = MachineConfig { command: Some("/opt/cursio".into()), ..old.clone() };
    let by_options = MachineConfig { ssh_args: vec!["-p".into(), "2222".into()], ..old.clone() };
    assert!(still_there("box", &asked, &[by_command]).is_none());
    assert!(still_there("box", &asked, &[by_options]).is_none());
    // It is found among the others.
    let list = [machine("one", "me@one"), old.clone(), machine("two", "me@two")];
    assert_eq!(still_there("box", &asked, &list).map(|one| one.name), Some("box".to_string()));
}

#[test]
fn every_errand_has_a_number_of_its_own_and_one_that_has_a_single_answer_is_taken_once() {
    let (mut ledger, old) = (Ledger::default(), machine("box", "me@old"));
    let kinds = [Errand::Check, Errand::Install, Errand::Look, Errand::Change, Errand::Update];
    let numbers: Vec<u64> = kinds.into_iter().map(|errand| ledger.begin(errand, "box", Target::of(&old), None)).collect();
    assert_eq!(numbers, [1, 2, 3, 4, 5], "one count for every kind");
    for number in &numbers {
        assert_eq!(ledger.find(*number), Some(("box".to_string(), Target::of(&old))), "each is found with the Computer and the host that it was sent to");
    }
    assert_eq!(ledger.take(numbers[1]), Some(("box".to_string(), Target::of(&old))));
    assert_eq!(ledger.take(numbers[1]), None, "the answer of an errand comes once");
    assert_eq!(ledger.find(numbers[1]), None);
    assert!(ledger.find(numbers[0]).is_some() && ledger.find(numbers[2]).is_some(), "the others were not touched");
    assert_eq!(ledger.find(99), None, "a number that was never given is of nobody");
}

#[test]
fn an_errand_takes_the_place_of_the_older_one_of_its_kind_for_that_computer_only() {
    let (mut ledger, old) = (Ledger::default(), machine("box", "me@old"));
    let first_look = ledger.begin(Errand::Look, "box", Target::of(&old), None);
    let install = ledger.begin(Errand::Install, "box", Target::of(&old), None);
    let second_look = ledger.begin(Errand::Look, "box", Target::of(&old), None);
    assert_eq!(ledger.find(first_look), None, "what the older look says is not taken once there is a newer one");
    assert!(ledger.find(second_look).is_some());
    assert!(ledger.find(install).is_some(), "an errand of another kind is not touched");
    let other = ledger.begin(Errand::Look, "two", Target::of(&machine("two", "me@two")), None);
    assert!(ledger.find(second_look).is_some() && ledger.find(other).is_some(), "nor is the look at another Computer");
}

#[test]
fn a_name_that_is_let_go_takes_every_errand_that_was_on_its_way_to_it_and_no_other() {
    let (mut ledger, old) = (Ledger::default(), machine("box", "me@old"));
    let box_numbers: Vec<u64> =
        [Errand::Check, Errand::Install, Errand::Look, Errand::Change, Errand::Update].into_iter().map(|errand| ledger.begin(errand, "box", Target::of(&old), None)).collect();
    let two = ledger.begin(Errand::Install, "two", Target::of(&machine("two", "me@two")), None);
    ledger.forget("box");
    for number in box_numbers {
        assert_eq!(ledger.find(number), None);
    }
    assert!(ledger.find(two).is_some(), "the Computer that stays keeps what is on its way to it");
}

#[test]
fn the_number_of_the_host_that_had_a_name_finds_nothing_once_another_host_is_given_the_name() {
    let (mut ledger, old, new) = (Ledger::default(), machine("box", "me@old"), machine("box", "me@new"));
    let first = ledger.begin(Errand::Install, "box", Target::of(&old), None);
    ledger.forget("box");
    let second = ledger.begin(Errand::Install, "box", Target::of(&new), None);
    assert_eq!(ledger.take(first), None, "the old host's answer is of nobody");
    assert_eq!(ledger.take(second), Some(("box".to_string(), Target::of(&new))), "and the new host's own answer is taken");
}

#[test]
fn an_answer_that_the_list_did_not_let_go_of_is_still_not_taken_for_another_host() {
    // The second line of defence: the window was never told that the file changed, and the number is still the current one.
    let (mut ledger, old, new) = (Ledger::default(), machine("box", "me@old"), machine("box", "me@new"));
    let number = ledger.begin(Errand::Look, "box", Target::of(&old), None);
    let (name, asked) = ledger.take(number).expect("it is the current one");
    assert!(still_there(&name, &asked, std::slice::from_ref(&new)).is_none(), "the list has another host under the name");
    assert!(still_there(&name, &asked, std::slice::from_ref(&old)).is_some(), "and the host that was asked, where it stood");
}

#[test]
fn a_computer_that_is_renamed_takes_every_errand_with_it_and_leaves_none_under_the_old_name() {
    let (mut ledger, old) = (Ledger::default(), machine("box", "me@old"));
    let numbers: Vec<u64> = [Errand::Check, Errand::Install, Errand::Look, Errand::Change, Errand::Update].into_iter().map(|errand| ledger.begin(errand, "box", Target::of(&old), None)).collect();
    ledger.renamed("box", "crate");
    for number in &numbers {
        assert_eq!(ledger.find(*number), Some(("crate".to_string(), Target::of(&old))));
    }
    // The host is the same, so what comes back is taken under the new name, and the free name has nothing.
    let renamed = MachineConfig { name: "crate".into(), ..old.clone() };
    assert!(still_there("crate", &Target::of(&old), std::slice::from_ref(&renamed)).is_some());
    assert!(still_there("box", &Target::of(&old), std::slice::from_ref(&renamed)).is_none());
    // A host that is given the old name later is asked for itself.
    let next = ledger.begin(Errand::Install, "box", Target::of(&machine("box", "me@new")), None);
    assert_eq!(ledger.find(next), Some(("box".to_string(), Target::of(&machine("box", "me@new")))));
    assert_eq!(ledger.find(numbers[1]).map(|(name, _)| name), Some("crate".to_string()));
}

#[test]
fn the_give_up_of_a_check_leaves_the_other_errands_of_the_computer_on_their_way() {
    let (mut ledger, old) = (Ledger::default(), machine("box", "me@old"));
    let check = ledger.begin(Errand::Check, "box", Target::of(&old), None);
    let install = ledger.begin(Errand::Install, "box", Target::of(&old), None);
    assert!(ledger.give_up("box").is_some());
    assert_eq!(ledger.find(check), None);
    assert!(ledger.find(install).is_some(), "Cursio that is being put on it goes on");
    assert_eq!(ledger.give_up("box"), None, "there is no check to give up now");
}

#[test]
fn answers_that_come_out_of_order_each_find_the_computer_that_they_were_sent_to() {
    let (mut ledger, one, two, third) = (Ledger::default(), machine("one", "me@one"), machine("two", "me@two"), machine("one", "me@third"));
    let from_one = ledger.begin(Errand::Install, "one", Target::of(&one), None);
    let from_two = ledger.begin(Errand::Install, "two", Target::of(&two), None);
    ledger.forget("one");
    let from_third = ledger.begin(Errand::Look, "one", Target::of(&third), None);
    // Newest first, oldest last, and then the other way: the answers do not change hands.
    assert_eq!(ledger.take(from_third), Some(("one".to_string(), Target::of(&third))));
    assert_eq!(ledger.take(from_one), None);
    assert_eq!(ledger.take(from_two), Some(("two".to_string(), Target::of(&two))));
}

// ---- the window --------------------------------------------------------------------------------------------------------------------------------

fn begun(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, begin: impl FnOnce(&mut SettingsView) -> u64) -> u64 {
    with_view(cx, handle, view, |view, _, _| begin(view))
}

/// The number of the last errand that the window gave: the check that `reach` began on its own is the one after `begin_*`.
fn newest(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> u64 {
    cx.update(|cx| view.read(cx).computers.checks.newest())
}

fn installed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, ticket: u64, done: Result<String, String>) {
    with_view(cx, handle, view, |view, _, cx| view.installed(ticket, done, cx));
}

fn looked(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, ticket: u64, now: There) {
    with_view(cx, handle, view, |view, _, cx| view.looked(ticket, now, cx));
}

/// What Cursio on a Computer said of setting an agent up there; the Computer that is to be looked at again, when there is one.
fn changed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, ticket: u64, lines: &[&str], bad: bool) -> Option<String> {
    let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    with_view(cx, handle, view, |view, _, _| view.changed(ticket, agent(), false, lines, bad))
}

fn updated(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, ticket: u64, progress: Progress) {
    with_view(cx, handle, view, |view, _, cx| view.updated(ticket, progress, cx));
}

fn agent() -> welcome::Agent {
    welcome::Agent::all()[0]
}

fn there_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, name: &str) -> Option<There> {
    cx.update(|cx| view.read(cx).there.get(name).cloned())
}

fn said_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, name: &str) -> Option<(Vec<String>, bool)> {
    cx.update(|cx| view.read(cx).there_said.get(name).map(|(_, lines, bad)| (lines.clone(), *bad)))
}

/// The Computer that an agent is being set up on, or taken out of.
fn busy_on(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    cx.update(|cx| view.read(cx).there_busy.as_ref().map(|(name, _)| name.clone()))
}

pub(super) fn updating_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, name: &str) -> Option<Updating> {
    cx.update(|cx| view.read(cx).computers.updates.get(name).cloned())
}

fn is_busy(cx: &mut TestAppContext, view: &Entity<SettingsView>, name: &str) -> bool {
    cx.update(|cx| view.read(cx).computers.is_busy(name))
}

fn outcome() -> remote_update::Outcome {
    remote_update::Outcome { build: "0.9.0-test".into(), previous: Some("0.8.0-test".into()), sent: true, nothing: false, rolled_back: false, pruned: 0 }
}

/// The name was given to another host by a hand: the file loses it, and later has it again for the new host.
pub(super) fn given_to_another_host(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, new: &MachineConfig) {
    reload(cx, handle, view, &[]);
    reload(cx, handle, view, std::slice::from_ref(new));
}

/// The Computer is renamed as `Rename` on its line does it: what the window keeps goes under the new name, and the file follows.
fn renamed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, from: &str, to: &MachineConfig) {
    with_view(cx, handle, view, |view, _, cx| {
        view.machine_renamed(from, to.name.trim());
        view.show(&file_of(std::slice::from_ref(to)), ThemeChoice::Auto, cx);
        view.computers.meters_not_asked(&NAMES);
    });
}

// ---- Cursio put on a Computer ------------------------------------------------------------------------------------------------------------------

/// Cursio is being put on the old host of `box`, and a hand gives the name to another host before it is done.
fn installing_then_given_away(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<SettingsView>, Asked, u64) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (guard, handle, view, asked) = window(cx, std::slice::from_ref(&old));
    let ticket = begun(cx, handle, &view, |view| view.begin_install(&old));
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Installing));
    given_to_another_host(cx, handle, &view, &new);
    assert_eq!(standing_of(cx, &view, "box"), None, "the host that has the name now is not being put anything on");
    assert!(!on_its_way(cx, &view, ticket), "and what was on its way to the old host ends with its Computer");
    (guard, handle, view, asked, ticket)
}

#[gpui_kit::test]
fn cursio_put_on_the_old_host_is_not_taken_for_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let (_guard, handle, view, asked, ticket) = installing_then_given_away(cx);
    installed(cx, handle, &view, ticket, Ok("Put build 0.9.0 on box.".into()));
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new(), "the host that has the name now shows nothing of what was done to the old one");
    assert!(hosts(&asked).is_empty(), "and nobody is asked again because of it: {:?}", hosts(&asked));
}

#[gpui_kit::test]
fn a_failure_of_putting_cursio_on_the_old_host_is_not_told_of_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let (_guard, handle, view, asked, ticket) = installing_then_given_away(cx);
    installed(cx, handle, &view, ticket, Err("no room on the disk".into()));
    assert_eq!(standing_of(cx, &view, "box"), None, "no failure is put on a host that Cursio was never put on");
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new());
    assert!(hosts(&asked).is_empty());
}

#[gpui_kit::test]
fn the_host_that_has_the_name_now_keeps_its_own_install_when_the_old_one_comes_back_late(cx: &mut TestAppContext) {
    let (_guard, handle, view, asked, old_ticket) = installing_then_given_away(cx);
    let new = machine("box", "me@new");
    let own = begun(cx, handle, &view, |view| view.begin_install(&new));
    assert_ne!(own, old_ticket);
    installed(cx, handle, &view, old_ticket, Err("no room on the disk".into()));
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Installing), "a late failure of the old host does not end what is being put on the new one");
    installed(cx, handle, &view, old_ticket, Ok("Put build 0.9.0 on box.".into()));
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Installing), "and a late success does not make it reached");
    assert!(hosts(&asked).is_empty(), "nobody was asked");
    // Its own answer is taken: it is asked again, and only it.
    installed(cx, handle, &view, own, Ok("Put build 0.9.0 on box.".into()));
    assert_eq!(hosts(&asked), ["me@new"]);
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying));
    let check = newest(cx, &view);
    answers(cx, handle, &view, check, Heard::answered());
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Reached(None)));
}

#[gpui_kit::test]
fn cursio_put_on_the_same_host_is_asked_for_again_whatever_else_changed_in_the_file(cx: &mut TestAppContext) {
    let (first, other) = (machine("box", "me@box"), machine("other", "me@other"));
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&first));
    let ticket = begun(cx, handle, &view, |view| view.begin_install(&first));
    // `Watch` is switched on and another Computer is added: no host that was asked is another.
    reload(cx, handle, &view, &[MachineConfig { watch: true, ..first.clone() }, other]);
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Installing), "what is being done goes on");
    installed(cx, handle, &view, ticket, Ok("Put build 0.9.0 on box.".into()));
    assert_eq!(hosts(&asked), ["me@box"], "it is asked again, and no other");
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying));
    // Its answer is taken once: the same number comes no more.
    installed(cx, handle, &view, ticket, Err("again".into()));
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying));
    assert_eq!(hosts(&asked), ["me@box"]);
}

#[gpui_kit::test]
fn a_failure_of_putting_cursio_on_the_same_host_is_told_of_it(cx: &mut TestAppContext) {
    let first = machine("box", "me@box");
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&first));
    let ticket = begun(cx, handle, &view, |view| view.begin_install(&first));
    installed(cx, handle, &view, ticket, Err("no room on the disk".into()));
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Failed("no room on the disk".into())));
    assert!(hosts(&asked).is_empty(), "a host that Cursio could not be put on is not asked again");
}

#[gpui_kit::test]
fn cursio_that_was_being_put_on_a_computer_that_is_removed_or_pointed_elsewhere_is_told_of_nobody(cx: &mut TestAppContext) {
    let first = machine("box", "me@box");
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&first));
    // `Remove` on the page.
    let ticket = begun(cx, handle, &view, |view| view.begin_install(&first));
    with_view(cx, handle, &view, |view, _, cx| view.forget_machine("box".into(), cx));
    reload(cx, handle, &view, &[]);
    installed(cx, handle, &view, ticket, Ok("Put build 0.9.0 on box.".into()));
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new());
    // The same name, pointed at another address in the file, with no `Remove` between.
    reload(cx, handle, &view, std::slice::from_ref(&first));
    let ticket = begun(cx, handle, &view, |view| view.begin_install(&first));
    reload(cx, handle, &view, &[machine("box", "me@elsewhere")]);
    assert_eq!(standing_of(cx, &view, "box"), None, "it is not being put anything on now");
    installed(cx, handle, &view, ticket, Err("no room on the disk".into()));
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new());
    assert!(hosts(&asked).is_empty(), "{:?}", hosts(&asked));
}

#[gpui_kit::test]
fn cursio_put_on_a_computer_that_is_renamed_meanwhile_is_taken_under_the_new_name(cx: &mut TestAppContext) {
    let first = machine("box", "me@box");
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&first));
    let ticket = begun(cx, handle, &view, |view| view.begin_install(&first));
    let crate_ = MachineConfig { name: "crate".into(), ..first.clone() };
    renamed(cx, handle, &view, "box", &crate_);
    assert_eq!(standing_of(cx, &view, "crate"), Some(Standing::Installing), "it is the same computer, and is still being put Cursio on");
    assert_eq!(standing_of(cx, &view, "box"), None);
    installed(cx, handle, &view, ticket, Ok("Put build 0.9.0 on crate.".into()));
    assert_eq!(hosts(&asked), ["me@box"], "the same host is asked again, under its new name");
    assert_eq!(standing_of(cx, &view, "crate"), Some(Standing::Trying));
    assert_eq!(standing_of(cx, &view, "box"), None, "and the free name has nothing");
}

fn two_installs(cx: &mut TestAppContext, old_first: bool) {
    let (one, two, third) = (machine("one", "me@one"), machine("two", "me@two"), machine("one", "me@third"));
    let (_guard, handle, view, asked) = window(cx, &[one.clone(), two.clone()]);
    let from_one = begun(cx, handle, &view, |view| view.begin_install(&one));
    let from_two = begun(cx, handle, &view, |view| view.begin_install(&two));
    reload(cx, handle, &view, std::slice::from_ref(&two));
    reload(cx, handle, &view, &[third, two]);
    assert_eq!(standing_of(cx, &view, "two"), Some(Standing::Installing), "the Computer that stayed is still being put Cursio on");
    assert_eq!(standing_of(cx, &view, "one"), None);
    let (old, own) = ((from_one, Err("no room on the disk".to_string())), (from_two, Ok("Put build 0.9.0 on two.".to_string())));
    let order = if old_first { [old, own] } else { [own, old] };
    for (ticket, done) in order {
        installed(cx, handle, &view, ticket, done);
    }
    assert_eq!(standing_of(cx, &view, "two"), Some(Standing::Trying), "the Computer that stayed takes its answer, whenever it comes");
    assert_eq!(standing_of(cx, &view, "one"), None, "the answer of the host that had the name is nobody's");
    assert_eq!(hosts(&asked), ["me@two"], "only the Computer that stayed was asked again");
}

#[gpui_kit::test]
fn two_computers_are_put_cursio_on_and_the_old_host_of_a_given_name_answers_first(cx: &mut TestAppContext) {
    two_installs(cx, true);
}

#[gpui_kit::test]
fn two_computers_are_put_cursio_on_and_the_old_host_of_a_given_name_answers_last(cx: &mut TestAppContext) {
    two_installs(cx, false);
}

// ---- how the agents on a Computer stand --------------------------------------------------------------------------------------------------------

fn seen_by_the_old_host() -> There {
    There::Seen(vec![welcome::Entry { agent: agent(), standing: welcome::Standing::Done, place: "~/.old-host/settings.json".into() }])
}

#[gpui_kit::test]
fn the_agents_that_the_old_host_listed_are_not_listed_under_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&old));
    let ticket = begun(cx, handle, &view, |view| view.begin_look(&old));
    assert_eq!(there_of(cx, &view, "box"), Some(There::Looking));
    given_to_another_host(cx, handle, &view, &new);
    assert_eq!(there_of(cx, &view, "box"), None);
    looked(cx, handle, &view, ticket, seen_by_the_old_host());
    assert_eq!(there_of(cx, &view, "box"), None, "what the old host said of its agents is not said of the new one");
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new());
    assert!(hosts(&asked).is_empty());
}

#[gpui_kit::test]
fn the_host_that_has_the_name_now_keeps_its_own_look_when_the_old_one_comes_back_late(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    let first = begun(cx, handle, &view, |view| view.begin_look(&old));
    given_to_another_host(cx, handle, &view, &new);
    let own = begun(cx, handle, &view, |view| view.begin_look(&new));
    looked(cx, handle, &view, first, There::Mute { older: true });
    assert_eq!(there_of(cx, &view, "box"), Some(There::Looking), "the old host's word is not the answer that the new one is waited for");
    looked(cx, handle, &view, own, There::Unsaid("Permission denied (publickey).".into()));
    assert_eq!(there_of(cx, &view, "box"), Some(There::Unsaid("Permission denied (publickey).".into())), "its own is taken");
    looked(cx, handle, &view, first, seen_by_the_old_host());
    assert_eq!(there_of(cx, &view, "box"), Some(There::Unsaid("Permission denied (publickey).".into())), "and the old one's, once more, undoes nothing");
}

#[gpui_kit::test]
fn what_the_same_host_says_of_its_agents_is_kept_once_and_under_its_new_name_when_it_is_renamed(cx: &mut TestAppContext) {
    let first = machine("box", "me@box");
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&first));
    let ticket = begun(cx, handle, &view, |view| view.begin_look(&first));
    looked(cx, handle, &view, ticket, seen_by_the_old_host());
    assert_eq!(there_of(cx, &view, "box"), Some(seen_by_the_old_host()), "the host that was asked, where it stands, is told");
    looked(cx, handle, &view, ticket, There::Mute { older: false });
    assert_eq!(there_of(cx, &view, "box"), Some(seen_by_the_old_host()), "the same number comes no more");
    // A look that is on its way when the Computer is renamed lands under the new name.
    let again = begun(cx, handle, &view, |view| view.begin_look(&first));
    let crate_ = MachineConfig { name: "crate".into(), ..first.clone() };
    renamed(cx, handle, &view, "box", &crate_);
    looked(cx, handle, &view, again, There::Unsaid("Connection closed".into()));
    assert_eq!(there_of(cx, &view, "crate"), Some(There::Unsaid("Connection closed".into())));
    assert_eq!(there_of(cx, &view, "box"), None);
}

fn two_looks(cx: &mut TestAppContext, newer_first: bool) {
    let first = machine("box", "me@box");
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&first));
    // A look is on its way when an agent that was set up there ends and the Computer is looked at again.
    let older = begun(cx, handle, &view, |view| view.begin_look(&first));
    let newer = begun(cx, handle, &view, |view| view.begin_look(&first));
    if newer_first {
        looked(cx, handle, &view, newer, seen_by_the_old_host());
        looked(cx, handle, &view, older, There::Mute { older: true });
    } else {
        looked(cx, handle, &view, older, There::Mute { older: true });
        assert_eq!(there_of(cx, &view, "box"), Some(There::Looking), "the look that was asked for since is still waited for");
        looked(cx, handle, &view, newer, seen_by_the_old_host());
    }
    assert_eq!(there_of(cx, &view, "box"), Some(seen_by_the_old_host()), "the newest look is the one that stands, in whatever order they come");
}

#[gpui_kit::test]
fn of_two_looks_at_one_computer_the_newest_stands_when_it_comes_first(cx: &mut TestAppContext) {
    two_looks(cx, true);
}

#[gpui_kit::test]
fn of_two_looks_at_one_computer_the_newest_stands_when_it_comes_last(cx: &mut TestAppContext) {
    two_looks(cx, false);
}

#[gpui_kit::test]
fn a_look_at_a_computer_that_is_removed_is_told_of_nobody(cx: &mut TestAppContext) {
    let first = machine("box", "me@box");
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&first));
    let ticket = begun(cx, handle, &view, |view| view.begin_look(&first));
    with_view(cx, handle, &view, |view, _, cx| view.forget_machine("box".into(), cx));
    reload(cx, handle, &view, &[]);
    looked(cx, handle, &view, ticket, seen_by_the_old_host());
    assert_eq!(there_of(cx, &view, "box"), None);
}

// ---- an agent set up on a Computer, or taken out -----------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn what_cursio_on_the_old_host_said_of_an_agent_is_not_said_of_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&old));
    let first = begun(cx, handle, &view, |view| view.begin_change(&old, agent()));
    assert_eq!(busy_on(cx, &view), Some("box".to_string()));
    given_to_another_host(cx, handle, &view, &new);
    assert_eq!(busy_on(cx, &view), None, "no agent is being set up on the Computer that has the name now, and the page is free for the others");
    // The new host's agent is being set up when the old one's words come in.
    let own = begun(cx, handle, &view, |view| view.begin_change(&new, agent()));
    assert_eq!(busy_on(cx, &view), Some("box".to_string()));
    let again = changed(cx, handle, &view, first, &["Cursio is set up for the old host."], false);
    assert_eq!(again, None, "the new host is not looked at again because of it");
    assert_eq!(said_of(cx, &view, "box"), None, "nothing of the old host's words is shown under it");
    assert_eq!(busy_on(cx, &view), Some("box".to_string()), "and the agent that is being set up there still is");
    let again = changed(cx, handle, &view, own, &["Cursio is set up for the new host."], false);
    assert_eq!(again, Some("box".to_string()), "its own words are taken, and it is looked at again");
    assert_eq!(said_of(cx, &view, "box"), Some((vec!["Cursio is set up for the new host.".to_string()], false)));
    assert_eq!(busy_on(cx, &view), None);
    assert!(hosts(&asked).is_empty(), "no check was made: only the agents are looked at");
}

#[gpui_kit::test]
fn a_failure_of_setting_an_agent_up_on_the_old_host_does_not_fail_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&old));
    let first = begun(cx, handle, &view, |view| view.begin_change(&old, agent()));
    given_to_another_host(cx, handle, &view, &new);
    let again = changed(cx, handle, &view, first, &["permission denied"], true);
    assert_eq!(again, None);
    assert_eq!(said_of(cx, &view, "box"), None);
    assert_eq!(there_of(cx, &view, "box"), None, "and it is not asked what it says of its agents");
}

#[gpui_kit::test]
fn what_cursio_on_the_same_host_says_of_an_agent_is_kept_and_the_computer_is_looked_at_again(cx: &mut TestAppContext) {
    let first = machine("box", "me@box");
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&first));
    // Done: the words are kept, the agent is free again, and what was known of the agents there is let go to be asked for.
    with_view(cx, handle, &view, |view, _, _| {
        view.there.insert("box".into(), There::Mute { older: false });
    });
    let ticket = begun(cx, handle, &view, |view| view.begin_change(&first, agent()));
    let again = changed(cx, handle, &view, ticket, &["Cursio is set up for it."], false);
    assert_eq!(again, Some("box".to_string()));
    assert_eq!(said_of(cx, &view, "box"), Some((vec!["Cursio is set up for it.".to_string()], false)));
    assert_eq!(busy_on(cx, &view), None);
    assert_eq!(there_of(cx, &view, "box"), None, "how they stand now is what the computer says, not what was hoped");
    assert_eq!(changed(cx, handle, &view, ticket, &["again"], true), None, "the same number comes no more");
    assert_eq!(said_of(cx, &view, "box"), Some((vec!["Cursio is set up for it.".to_string()], false)));
    // Failed: what could not be done comes first, over the lines that say why.
    let ticket = begun(cx, handle, &view, |view| view.begin_change(&first, agent()));
    let again = changed(cx, handle, &view, ticket, &["permission denied"], true);
    assert_eq!(again, Some("box".to_string()), "a computer where it went wrong is looked at again too");
    let (lines, bad) = said_of(cx, &view, "box").expect("what was said");
    assert!(bad);
    let first_line = crate::settings_ui::agents_page::setup_failed(agent(), false, Some("box"));
    assert_eq!(lines.first().map(String::as_str), Some(first_line.as_str()));
    assert_eq!(lines.last().map(String::as_str), Some("permission denied"));
    assert_eq!(busy_on(cx, &view), None);
}

#[gpui_kit::test]
fn an_agent_that_is_being_set_up_on_a_computer_that_is_renamed_meanwhile_is_told_under_the_new_name(cx: &mut TestAppContext) {
    let first = machine("box", "me@box");
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&first));
    let ticket = begun(cx, handle, &view, |view| view.begin_change(&first, agent()));
    let crate_ = MachineConfig { name: "crate".into(), ..first.clone() };
    renamed(cx, handle, &view, "box", &crate_);
    assert_eq!(busy_on(cx, &view), Some("crate".to_string()), "the agent is busy on the same computer, whatever it is called");
    let again = changed(cx, handle, &view, ticket, &["Cursio is set up for it."], false);
    assert_eq!(again, Some("crate".to_string()));
    assert_eq!(said_of(cx, &view, "crate"), Some((vec!["Cursio is set up for it.".to_string()], false)));
    assert_eq!(said_of(cx, &view, "box"), None);
    assert_eq!(busy_on(cx, &view), None);
}

#[gpui_kit::test]
fn an_agent_that_was_being_set_up_on_a_computer_that_is_removed_frees_the_page_for_the_others(cx: &mut TestAppContext) {
    let (one, two) = (machine("one", "me@one"), machine("two", "me@two"));
    let (_guard, handle, view, _asked) = window(cx, &[one.clone(), two.clone()]);
    let first = begun(cx, handle, &view, |view| view.begin_change(&one, agent()));
    with_view(cx, handle, &view, |view, _, cx| view.forget_machine("one".into(), cx));
    reload(cx, handle, &view, std::slice::from_ref(&two));
    assert_eq!(busy_on(cx, &view), None);
    // The other Computer's agent is set up meanwhile; the words of the one that went are put on nothing, and the other's mark is left.
    let own = begun(cx, handle, &view, |view| view.begin_change(&two, agent()));
    assert_eq!(changed(cx, handle, &view, first, &["Cursio is set up for it."], false), None);
    assert_eq!(busy_on(cx, &view), Some("two".to_string()));
    assert_eq!(said_of(cx, &view, "one"), None);
    assert_eq!(changed(cx, handle, &view, own, &["Cursio is set up for it."], false), Some("two".to_string()));
    assert_eq!(busy_on(cx, &view), None);
}

fn two_changes(cx: &mut TestAppContext, old_first: bool) {
    let (one, two, third) = (machine("one", "me@one"), machine("two", "me@two"), machine("one", "me@third"));
    let (_guard, handle, view, _asked) = window(cx, &[one.clone(), two.clone()]);
    let from_one = begun(cx, handle, &view, |view| view.begin_change(&one, agent()));
    reload(cx, handle, &view, std::slice::from_ref(&two));
    reload(cx, handle, &view, &[third, two.clone()]);
    let from_two = begun(cx, handle, &view, |view| view.begin_change(&two, agent()));
    let old = (from_one, "Cursio is set up for the host that had the name.", "one");
    let own = (from_two, "Cursio is set up for two.", "two");
    let order = if old_first { [old, own] } else { [own, old] };
    for (ticket, words, whose) in order {
        let again = changed(cx, handle, &view, ticket, &[words], false);
        assert_eq!(again.is_some(), whose == "two", "only the Computer that stayed is looked at again");
    }
    assert_eq!(said_of(cx, &view, "two"), Some((vec!["Cursio is set up for two.".to_string()], false)));
    assert_eq!(said_of(cx, &view, "one"), None, "the words of the host that had the name are put on nothing");
    assert_eq!(busy_on(cx, &view), None);
}

#[gpui_kit::test]
fn two_computers_are_set_an_agent_up_on_and_the_old_host_of_a_given_name_answers_first(cx: &mut TestAppContext) {
    two_changes(cx, true);
}

#[gpui_kit::test]
fn two_computers_are_set_an_agent_up_on_and_the_old_host_of_a_given_name_answers_last(cx: &mut TestAppContext) {
    two_changes(cx, false);
}

// ---- Cursio on a Computer brought up to date, or taken back a build ----------------------------------------------------------------------------

#[gpui_kit::test]
fn an_update_of_the_old_host_is_not_told_under_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&old));
    let ticket = begun(cx, handle, &view, |view| view.begin_update(&old, "Asking what is there".into()));
    assert!(matches!(updating_of(cx, &view, "box"), Some(Updating::Busy(_))));
    assert!(is_busy(cx, &view, "box"), "while it runs the Computer keeps its name: a rename waits for it");
    given_to_another_host(cx, handle, &view, &new);
    assert_eq!(updating_of(cx, &view, "box"), None, "the host that has the name now is not being updated");
    updated(cx, handle, &view, ticket, Progress::Step(remote_update::Step::Switching));
    assert_eq!(updating_of(cx, &view, "box"), None, "a step of the old host's update is no step of the new one's");
    updated(cx, handle, &view, ticket, Progress::Done(Ok(outcome())));
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new(), "it shows no offer to reconnect, and has no build that going back would run");
    assert!(hosts(&asked).is_empty(), "and nobody is asked again because of it: {:?}", hosts(&asked));
}

#[gpui_kit::test]
fn a_failed_update_of_the_old_host_does_not_fail_the_update_of_the_host_that_has_the_name_now(cx: &mut TestAppContext) {
    let (old, new) = (machine("box", "me@old"), machine("box", "me@new"));
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&old));
    let first = begun(cx, handle, &view, |view| view.begin_update(&old, "Asking what is there".into()));
    given_to_another_host(cx, handle, &view, &new);
    let own = begun(cx, handle, &view, |view| view.begin_update(&new, "Asking what is there".into()));
    updated(cx, handle, &view, first, Progress::Done(Err("the connection dropped".into())));
    assert!(matches!(updating_of(cx, &view, "box"), Some(Updating::Busy(_))), "the update of the new host goes on: {:?}", updating_of(cx, &view, "box"));
    updated(cx, handle, &view, first, Progress::Done(Ok(outcome())));
    assert!(matches!(updating_of(cx, &view, "box"), Some(Updating::Busy(_))));
    assert!(hosts(&asked).is_empty());
    // Its own end is taken.
    updated(cx, handle, &view, own, Progress::Done(Err("the connection dropped".into())));
    assert_eq!(updating_of(cx, &view, "box"), Some(Updating::Failed("the connection dropped".into())));
}

#[gpui_kit::test]
fn an_update_that_is_on_its_way_when_the_file_points_the_name_elsewhere_is_told_of_nobody(cx: &mut TestAppContext) {
    let first = machine("box", "me@box");
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&first));
    let ticket = begun(cx, handle, &view, |view| view.begin_update(&first, "Asking what is there".into()));
    // The same name, pointed at another address in the file, with no `Remove` between: it is another host, and it is not being updated.
    reload(cx, handle, &view, &[machine("box", "me@elsewhere")]);
    assert_eq!(updating_of(cx, &view, "box"), None);
    assert!(!is_busy(cx, &view, "box"), "and nothing keeps its name or says that it is busy");
    updated(cx, handle, &view, ticket, Progress::Done(Ok(outcome())));
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new());
    assert!(hosts(&asked).is_empty());
}

#[gpui_kit::test]
fn an_update_that_is_on_its_way_when_the_computer_is_removed_is_told_of_nobody(cx: &mut TestAppContext) {
    let first = machine("box", "me@box");
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&first));
    let ticket = begun(cx, handle, &view, |view| view.begin_update(&first, "Asking what is there".into()));
    with_view(cx, handle, &view, |view, _, cx| view.forget_machine("box".into(), cx));
    reload(cx, handle, &view, &[]);
    updated(cx, handle, &view, ticket, Progress::Done(Ok(outcome())));
    assert_eq!(kept_of(cx, &view, "box"), Vec::<&str>::new());
    assert!(hosts(&asked).is_empty());
}

#[gpui_kit::test]
fn the_update_of_the_same_host_is_told_step_by_step_and_asks_it_again_when_it_is_done(cx: &mut TestAppContext) {
    let (first, other) = (machine("box", "me@box"), machine("other", "me@other"));
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&first));
    let ticket = begun(cx, handle, &view, |view| view.begin_update(&first, "Asking what is there".into()));
    // `Watch` is switched on and another Computer is added meanwhile: no host that is updated is another.
    reload(cx, handle, &view, &[MachineConfig { watch: true, ..first.clone() }, other]);
    assert!(matches!(updating_of(cx, &view, "box"), Some(Updating::Busy(_))), "the update goes on");
    updated(cx, handle, &view, ticket, Progress::Step(remote_update::Step::Switching));
    assert_eq!(updating_of(cx, &view, "box"), Some(Updating::Busy(remote_update::Step::Switching.words())));
    updated(cx, handle, &view, ticket, Progress::Done(Ok(outcome())));
    assert!(matches!(updating_of(cx, &view, "box"), Some(Updating::Done { reconnect: true, .. })), "{:?}", updating_of(cx, &view, "box"));
    assert_eq!(cx.update(|cx| view.read(cx).computers.previous.get("box").cloned()), Some("0.8.0-test".to_string()), "going back runs the build before");
    assert_eq!(hosts(&asked), ["me@box"], "it is asked again which build is there, and no other");
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying));
    // How it ended is told once: the same number comes no more.
    updated(cx, handle, &view, ticket, Progress::Done(Err("late".into())));
    assert!(matches!(updating_of(cx, &view, "box"), Some(Updating::Done { reconnect: true, .. })));
    assert_eq!(hosts(&asked), ["me@box"]);
    assert!(!is_busy(cx, &view, "box"));
}

#[gpui_kit::test]
fn a_failed_update_of_the_same_host_is_told_and_asks_nothing(cx: &mut TestAppContext) {
    let first = machine("box", "me@box");
    let (_guard, handle, view, asked) = window(cx, std::slice::from_ref(&first));
    let ticket = begun(cx, handle, &view, |view| view.begin_update(&first, "Asking what is there".into()));
    updated(cx, handle, &view, ticket, Progress::Done(Err("the connection dropped".into())));
    assert_eq!(updating_of(cx, &view, "box"), Some(Updating::Failed("the connection dropped".into())));
    assert!(hosts(&asked).is_empty());
    assert!(!is_busy(cx, &view, "box"), "it may be pressed again");
    // A build that was current already says so, and offers no reconnect.
    let ticket = begun(cx, handle, &view, |view| view.begin_update(&first, "Asking what is there".into()));
    updated(cx, handle, &view, ticket, Progress::Done(Ok(remote_update::Outcome { nothing: true, previous: None, ..outcome() })));
    assert!(matches!(updating_of(cx, &view, "box"), Some(Updating::Done { reconnect: false, .. })));
}

fn two_updates(cx: &mut TestAppContext, old_first: bool) {
    let (one, two, third) = (machine("one", "me@one"), machine("two", "me@two"), machine("one", "me@third"));
    let (_guard, handle, view, asked) = window(cx, &[one.clone(), two.clone()]);
    let from_one = begun(cx, handle, &view, |view| view.begin_update(&one, "Asking what is there".into()));
    let from_two = begun(cx, handle, &view, |view| view.begin_update(&two, "Asking what is there".into()));
    reload(cx, handle, &view, std::slice::from_ref(&two));
    reload(cx, handle, &view, &[third, two]);
    assert!(matches!(updating_of(cx, &view, "two"), Some(Updating::Busy(_))), "the Computer that stayed is still being updated");
    assert_eq!(updating_of(cx, &view, "one"), None);
    let order = if old_first { [from_one, from_two] } else { [from_two, from_one] };
    for ticket in order {
        updated(cx, handle, &view, ticket, Progress::Done(Ok(outcome())));
    }
    assert!(matches!(updating_of(cx, &view, "two"), Some(Updating::Done { reconnect: true, .. })), "the Computer that stayed takes its end, whenever it comes");
    assert_eq!(kept_of(cx, &view, "one"), Vec::<&str>::new(), "the end of the host that had the name is put on nothing");
    assert_eq!(hosts(&asked), ["me@two"], "only the Computer that stayed was asked again");
}

#[gpui_kit::test]
fn two_computers_are_updated_and_the_old_host_of_a_given_name_ends_first(cx: &mut TestAppContext) {
    two_updates(cx, true);
}

#[gpui_kit::test]
fn two_computers_are_updated_and_the_old_host_of_a_given_name_ends_last(cx: &mut TestAppContext) {
    two_updates(cx, false);
}

// ---- a wake that was sent ----------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_computer_that_is_renamed_takes_the_wake_that_was_sent_to_it_and_leaves_none_under_the_old_name(cx: &mut TestAppContext) {
    // The mark of a wake that was sent is one for the whole process, by name: this test names its Computers for itself.
    let (from, to) = ("wake-rename-from-stand-in", "wake-rename-to-stand-in");
    let first = machine(from, "me@box");
    let (_guard, handle, view, _asked) = window(cx, std::slice::from_ref(&first));
    crate::wake::mark_sent(from);
    with_view(cx, handle, &view, |view, _, _| {
        view.computers.wake_failed.insert(from.into(), "No network".into());
    });
    let renamed_to = MachineConfig { name: to.into(), ..first.clone() };
    renamed(cx, handle, &view, from, &renamed_to);
    assert!(crate::wake::wake_sent(to), "the Computer is the same: its row goes on waiting for it to wake");
    assert!(!crate::wake::wake_sent(from), "and the name that is free has no wake that waits");
    let failed = cx.update(|cx| (view.read(cx).computers.wake_failed.contains_key(from), view.read(cx).computers.wake_failed.contains_key(to)));
    assert_eq!(failed, (false, true), "why a wake did not leave goes with it");
    // Another host is given the old name later: nothing of the wake is said of it.
    reload(cx, handle, &view, &[renamed_to, machine(from, "me@other")]);
    assert!(!crate::wake::wake_sent(from));
    assert_eq!(kept_of(cx, &view, from), Vec::<&str>::new());
    crate::wake::clear_sent(to);
}
