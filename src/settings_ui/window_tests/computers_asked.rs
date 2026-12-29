//! The check of a computer and the form that adds one (`computers_check.rs`): a check is the current one of its computer until it ends, is stopped, is asked again or the computer points
//! somewhere else, and an answer of any other check is not taken however late it comes; a check that is not answered says so; a computer is saved only when it has answered, and what was
//! typed is never lost. Nothing is reached: how a computer is asked is a stand-in of the test's own, which answers at once, or never, or when the test delivers the answer.

use super::*;
use crate::settings_ui::computers::Mend;
use crate::settings_ui::computers_check::{Heard, Phase, Transport};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// A way of asking that answers each host as `answer` says (`None`: never), and keeps the machines that were asked.
fn stand_in(asked: &Rc<RefCell<Vec<config::MachineConfig>>>, answer: impl Fn(&config::MachineConfig) -> Option<Heard> + 'static) -> Transport {
    let asked = asked.clone();
    Rc::new(move |machine, _executor| {
        asked.borrow_mut().push(machine.clone());
        match answer(&machine) {
            Some(heard) => Box::pin(async move { heard }),
            None => Box::pin(std::future::pending()),
        }
    })
}

fn never_answers() -> (Rc<RefCell<Vec<config::MachineConfig>>>, Transport) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let transport = stand_in(&asked, |_| None);
    (asked, transport)
}

fn use_transport(cx: &mut TestAppContext, view: &Entity<SettingsView>, transport: Transport) {
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.computers.transport = transport;
            // A computer that answers is asked for its load next, which is a connection of its own: no test makes one.
            view.computers.meters_not_asked(&["box", "case", "other", "one", "two", "fresh"]);
        })
    });
}

fn standing_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, name: &str) -> Option<Standing> {
    cx.update(|cx| view.read(cx).standing.get(name).cloned())
}

fn check(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.try_machine(name, cx))).expect("the window is open");
}

/// An answer comes for the check of this number, as the background brings it.
fn answers(cx: &mut TestAppContext, view: &Entity<SettingsView>, ticket: u64, heard: Heard) {
    cx.update(|cx| view.update(cx, |view, cx| view.checked(ticket, heard, None, cx)));
}

fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, config: &Config, ix: usize) -> Option<String> {
    cx.update(|cx| view.read(cx).computer_told(&config.machines[ix]).map(|told| told.sentence))
}

#[gpui_kit::test]
fn an_answer_of_a_check_that_is_not_the_current_one_is_not_taken(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("box", "me@box")], ..Config::default() };
    let (_guard, handle, view) = computers_window(cx, &config);
    let (asked, transport) = never_answers();
    use_transport(cx, &view, transport);
    check(cx, handle, &view, "box");
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying));
    // Stopped, and asked again: the check of number 1 is old now, and the one of number 2 is the one that is waited for.
    cx.update(|cx| view.update(cx, |view, cx| view.stop_check("box", cx)));
    assert_eq!(standing_of(cx, &view, "box"), None, "a computer that was never asked is as it was once its check is stopped");
    check(cx, handle, &view, "box");
    assert_eq!(asked.borrow().len(), 2, "each press asked once");
    answers(cx, &view, 1, Heard::answered());
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying), "the answer of the first check, which was given up, says nothing of the computer");
    answers(cx, &view, 2, Heard::refused("ssh: connect to host box port 22: Connection refused"));
    assert!(matches!(standing_of(cx, &view, "box"), Some(Standing::Failed(_))), "the answer of the check that is waited for is the one that stands");
    answers(cx, &view, 2, Heard::answered());
    assert!(matches!(standing_of(cx, &view, "box"), Some(Standing::Failed(_))), "and it is taken once: the same number comes no more");
}

#[gpui_kit::test]
fn a_computer_that_is_asked_again_before_it_answered_takes_only_the_second_answer(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("box", "me@box")], ..Config::default() };
    let (_guard, _handle, view) = computers_window(cx, &config);
    let (_, transport) = never_answers();
    use_transport(cx, &view, transport);
    // Two checks that nobody waits between (a press, and the end of a set up that asks again): the second one takes the first one's place.
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            let one = view.machine_named("box").expect("listed");
            view.reach(one.clone(), None, cx);
            view.reach(one, None, cx);
        })
    });
    answers(cx, &view, 1, Heard::refused("Permission denied (publickey)."));
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying), "the first answer comes late and is not taken");
    answers(cx, &view, 2, Heard::answered());
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Reached(None)));
}

#[gpui_kit::test]
fn a_check_that_is_not_answered_in_time_says_so_and_what_comes_later_is_not_taken(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("box", "me@box")], ..Config::default() };
    let (_guard, handle, view) = computers_window(cx, &config);
    let (_, transport) = never_answers();
    use_transport(cx, &view, transport);
    cx.update(|cx| view.update(cx, |view, _| view.computers.within = Duration::from_secs(20)));
    check(cx, handle, &view, "box");
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying));
    cx.executor().advance_clock(Duration::from_secs(10));
    cx.run_until_parked();
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying), "the time is not up yet");
    cx.executor().advance_clock(Duration::from_secs(11));
    cx.run_until_parked();
    let Some(Standing::Failed(why)) = standing_of(cx, &view, "box") else { panic!("{:?}", standing_of(cx, &view, "box")) };
    assert!(why.contains("20s"), "the computer is said not to have answered, and how long it was waited for: {why:?}");
    // What the strip offers is a second try: the way back from a computer that said nothing.
    let strip = told(cx, &view, &config, 0).expect("the strip has a sentence");
    assert!(!strip.is_empty());
    assert!(matches!(cx.update(|cx| view.read(cx).computer_told(&config.machines[0]).and_then(|told| told.mend)), Some(Mend::TryAgain)));
    answers(cx, &view, 1, Heard::answered());
    assert!(matches!(standing_of(cx, &view, "box"), Some(Standing::Failed(_))), "an answer that comes after the time was up is not taken");
}

#[gpui_kit::test]
fn stopping_a_check_gives_back_what_was_known_of_the_computer(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("box", "me@box")], ..Config::default() };
    let (_guard, handle, view) = computers_window(cx, &config);
    let (_, transport) = never_answers();
    use_transport(cx, &view, transport);
    cx.update(|cx| view.update(cx, |view, _| view.standing.insert("box".into(), Standing::Reached(None))));
    check(cx, handle, &view, "box");
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Trying));
    let mend = cx.update(|cx| view.read(cx).computer_told(&config.machines[0]).and_then(|told| told.mend));
    assert!(matches!(mend, Some(Mend::Stop)), "a check that is on its way can be stopped from the strip");
    cx.update(|cx| view.update(cx, |view, cx| view.stop_check("box", cx)));
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Reached(None)), "the computer that answered before goes on being a computer that answered");
    // Stopped twice, or when nothing is asked, is nothing.
    cx.update(|cx| view.update(cx, |view, cx| view.stop_check("box", cx)));
    assert_eq!(standing_of(cx, &view, "box"), Some(Standing::Reached(None)));
}

#[gpui_kit::test]
fn a_computer_that_is_made_to_point_somewhere_else_loses_what_was_known_of_it_and_the_check_on_its_way(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("box", "me@box"), machine("other", "me@other")], ..Config::default() };
    let (_guard, handle, view) = computers_window(cx, &config);
    let (_, transport) = never_answers();
    use_transport(cx, &view, transport);
    cx.update(|cx| view.update(cx, |view, _| view.standing.insert("other".into(), Standing::Reached(None))));
    check(cx, handle, &view, "box");
    // The file now says another address for it, and the same for the other one.
    let moved = Config { machines: vec![machine("box", "me@elsewhere"), machine("other", "me@other")], ..Config::default() };
    show_config(cx, handle, &view, &moved);
    assert_eq!(standing_of(cx, &view, "box"), None, "what it said when it was at the old address is not said of the new one");
    assert_eq!(standing_of(cx, &view, "other"), Some(Standing::Reached(None)), "the computer that was not changed keeps what it said");
    answers(cx, &view, 1, Heard::answered());
    assert_eq!(standing_of(cx, &view, "box"), None, "the answer of the old address is nobody's answer now");
}

fn show_config(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_computer_that_is_renamed_while_it_is_asked_takes_its_answer_under_the_new_name(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("box", "me@box")], ..Config::default() };
    let (_guard, handle, view) = computers_window(cx, &config);
    let (_, transport) = never_answers();
    use_transport(cx, &view, transport);
    check(cx, handle, &view, "box");
    let renamed = Config { machines: vec![machine("case", "me@box")], ..Config::default() };
    cx.update(|cx| view.update(cx, |view, _| view.machine_renamed("box", "case")));
    show_config(cx, handle, &view, &renamed);
    assert_eq!(standing_of(cx, &view, "case"), Some(Standing::Trying), "the question goes on under the new name");
    answers(cx, &view, 1, Heard::answered());
    assert_eq!(standing_of(cx, &view, "case"), Some(Standing::Reached(None)));
    assert_eq!(standing_of(cx, &view, "box"), None);
}

#[gpui_kit::test]
fn when_a_computer_last_answered_is_told_only_after_one_did_and_only_in_this_run(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("box", "me@box"), machine("fresh", "me@fresh")], ..Config::default() };
    let (_guard, handle, view) = computers_window(cx, &config);
    let (_, transport) = never_answers();
    use_transport(cx, &view, transport);
    check(cx, handle, &view, "box");
    answers(cx, &view, 1, Heard::answered());
    check(cx, handle, &view, "box");
    answers(cx, &view, 2, Heard::refused("ssh: connect to host box port 22: Operation timed out"));
    let sentence = told(cx, &view, &config, 0).expect("it says why");
    let last = cx.update(|cx| view.read(cx).last_answered("box")).expect("it answered once in this run");
    assert!(sentence.contains(&last), "what the strip says of a computer that answered once and does not now includes when it did: {sentence:?} {last:?}");
    check(cx, handle, &view, "fresh");
    answers(cx, &view, 3, Heard::refused("ssh: connect to host fresh port 22: Operation timed out"));
    let sentence = told(cx, &view, &config, 1).expect("it says why");
    assert_eq!(cx.update(|cx| view.read(cx).last_answered("fresh")), None, "a computer that never answered has no last answer to tell: {sentence:?}");
}

/// What is typed in the form, and the way it is asked.
fn typed_form(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, host: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_machine(true, host, window, cx);
        })
    })
    .expect("the window is open");
}

fn press_add(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_machine(window, cx))).expect("the window is open");
}

fn host_box(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).machine_host.read(cx).text().to_string())
}

fn phase_of(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<Phase> {
    cx.update(|cx| view.read(cx).computers.candidate.as_ref().map(|one| one.phase.clone()))
}

#[gpui_kit::test]
fn a_computer_is_saved_only_when_it_has_answered_and_what_was_typed_waits_until_then(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let (asked, transport) = never_answers();
    use_transport(cx, &view, transport);
    typed_form(cx, handle, &view, "me@studio.lan");
    press_add(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(asked.borrow().len(), 1, "the computer was asked");
    assert_eq!(asked.borrow()[0].host, "me@studio.lan");
    assert!(asked.borrow()[0].ssh_args.is_empty(), "and asked as ssh asks by itself: no option that would trust a key that nobody trusted is added");
    assert!(picked.borrow().is_empty(), "nothing is saved while it is awaited");
    assert_eq!(host_box(cx, &view), "me@studio.lan", "and what was typed is where it was typed");
    assert_eq!(phase_of(cx, &view), Some(Phase::Asking));
    // A second press while it is asked is not a second question.
    press_add(cx, handle, &view);
    assert_eq!(asked.borrow().len(), 1);
    // The answer comes: it is saved, with the name that was made from the address, and the form is put away.
    let ticket = cx.update(|cx| view.read(cx).computers.candidate.as_ref().map(|one| one.ticket)).expect("it is asked");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.candidate_answered(ticket, Heard::answered(), window, cx))).expect("the window is open");
    assert_eq!(*picked.borrow(), vec![Pick::AddMachine { name: "studio".into(), host: "me@studio.lan".into() }]);
    assert_eq!(host_box(cx, &view), "", "the boxes are emptied once it is saved");
    assert_eq!(phase_of(cx, &view), None);
    assert_eq!(standing_of(cx, &view, "studio"), Some(Standing::Reached(None)), "and the line that is added says what the answer said, without a second question");
}

#[gpui_kit::test]
fn a_computer_that_did_not_answer_is_not_saved_keeps_what_was_typed_and_may_be_added_as_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let asked = Rc::new(RefCell::new(Vec::new()));
    use_transport(cx, &view, stand_in(&asked, |_| Some(Heard::refused("ssh: connect to host studio.lan port 22: Operation timed out"))));
    typed_form(cx, handle, &view, "me@studio.lan");
    press_add(cx, handle, &view);
    cx.run_until_parked();
    assert!(matches!(phase_of(cx, &view), Some(Phase::Refused(_))), "{:?}", phase_of(cx, &view));
    assert!(picked.borrow().is_empty(), "a computer that did not answer is not on the list");
    assert_eq!(host_box(cx, &view), "me@studio.lan", "and the address is where it was, to be changed or asked again");
    let page = drawn(cx, handle);
    assert!(page.has("machine-candidate") && page.has("add-machine-anyway") && page.has("add-machine"), "the sentence of what is wrong, and the two ways on: {:?}", page.0.keys().collect::<Vec<_>>());
    // Asked again, it is asked again (a second question is the person's own).
    press_add(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(asked.borrow().len(), 2);
    // Or it is added as it is, to be asked from its line when it is on.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_unchecked(window, cx))).expect("the window is open");
    assert_eq!(*picked.borrow(), vec![Pick::AddMachine { name: "studio".into(), host: "me@studio.lan".into() }]);
    assert_eq!(phase_of(cx, &view), None);
}

#[gpui_kit::test]
fn an_address_that_was_typed_over_while_it_was_asked_is_not_saved_by_the_old_answer(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let (_, transport) = never_answers();
    use_transport(cx, &view, transport);
    typed_form(cx, handle, &view, "me@first");
    press_add(cx, handle, &view);
    let ticket = cx.update(|cx| view.read(cx).computers.candidate.as_ref().map(|one| one.ticket)).expect("it is asked");
    // Another address is typed over the first while the first is asked.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.machine_host.update(cx, |field, cx| field.clear(window, cx)))).expect("the window is open");
    typed_form(cx, handle, &view, "me@second");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.candidate_answered(ticket, Heard::answered(), window, cx))).expect("the window is open");
    assert!(picked.borrow().is_empty(), "the answer of the first address does not add the second");
    assert_eq!(host_box(cx, &view), "me@second");
    assert_eq!(phase_of(cx, &view), None, "and the old question is let go of");
}

#[gpui_kit::test]
fn a_candidate_that_is_not_answered_in_time_says_so_and_stays_in_the_form(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let (_, transport) = never_answers();
    use_transport(cx, &view, transport);
    cx.update(|cx| view.update(cx, |view, _| view.computers.within = Duration::from_secs(8)));
    typed_form(cx, handle, &view, "me@silent");
    press_add(cx, handle, &view);
    cx.executor().advance_clock(Duration::from_secs(9));
    cx.run_until_parked();
    assert!(matches!(phase_of(cx, &view), Some(Phase::Refused(why)) if why.contains("8s")), "{:?}", phase_of(cx, &view));
    assert!(picked.borrow().is_empty());
    assert_eq!(host_box(cx, &view), "me@silent");
}

#[gpui_kit::test]
fn a_host_key_that_nobody_trusted_sends_the_person_to_a_terminal_and_is_never_accepted_here(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let asked = Rc::new(RefCell::new(Vec::new()));
    use_transport(cx, &view, stand_in(&asked, |_| Some(Heard::refused("Host key verification failed."))));
    typed_form(cx, handle, &view, "me@newhost");
    press_add(cx, handle, &view);
    cx.run_until_parked();
    let page = drawn(cx, handle);
    assert!(page.has("setup-candidate"), "a key that was never trusted is trusted by a person at a Terminal, which can ask: {:?}", page.0.keys().collect::<Vec<_>>());
    assert!(picked.borrow().is_empty());
    assert!(asked.borrow().iter().all(|one| one.ssh_args.is_empty() && one.command.is_none()), "no option that turns the check of the key off was handed to ssh");
}

#[gpui_kit::test]
fn computers_that_are_saved_stay_listed_and_can_be_dealt_with_while_every_check_fails(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("one", "me@one"), machine("two", "me@two")], ..Config::default() };
    let (_guard, handle, view) = computers_window(cx, &config);
    let (picked, _listening) = listen(cx, &view);
    let asked = Rc::new(RefCell::new(Vec::new()));
    use_transport(cx, &view, stand_in(&asked, |_| Some(Heard::refused("ssh: Could not resolve hostname one: nodename nor servname provided, or not known"))));
    check(cx, handle, &view, "one");
    check(cx, handle, &view, "two");
    cx.run_until_parked();
    let page = drawn(cx, handle);
    assert!(page.has("machine-row-0") && page.has("machine-row-1"), "both are still on the list: {:?}", page.0.keys().collect::<Vec<_>>());
    assert!(page.has("try-machine-0") && page.has("try-machine-1"), "and each has its way to be asked again");
    assert!(picked.borrow().is_empty(), "no check changes the file");
    // The window may add another while those are away: the one that answers is saved and the others are as they were.
    use_transport(cx, &view, stand_in(&asked, |machine| (machine.host == "me@three").then(Heard::answered)));
    typed_form(cx, handle, &view, "me@three");
    press_add(cx, handle, &view);
    cx.run_until_parked();
    assert_eq!(*picked.borrow(), vec![Pick::AddMachine { name: "three".into(), host: "me@three".into() }]);
    assert!(matches!(standing_of(cx, &view, "one"), Some(Standing::Failed(_))) && matches!(standing_of(cx, &view, "two"), Some(Standing::Failed(_))));
}

#[test]
fn nothing_in_the_check_turns_the_trust_of_a_host_key_off_or_runs_a_program_of_its_own() {
    let text = crate::testkit::tree::read("src/settings_ui/computers_check.rs");
    for line in text.lines().filter(|line| !line.trim_start().starts_with("//")) {
        assert!(!line.contains("StrictHostKeyChecking") && !line.contains("accept-new") && !line.contains("Command::new"), "{line}");
    }
}
