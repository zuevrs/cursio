//! What is offered for a trouble, and when what was shown no longer holds.
//!
//! The agents are made up by key; none is started and no account is read.

use super::*;
use crate::connection_help::draft::{Environment, Field};
use crate::connection_help::trouble::Seen;
use crate::thread_states::ended::Why as Ended;

fn env() -> Environment {
    Environment { cursio: "9.9.9".to_string(), system: "testos x86_64".to_string() }
}

fn ready(key: &str) -> Recipient {
    Recipient { key: key.to_string(), name: key.to_uppercase(), account: Account::InUse, line: Ok(format!("start {key} --tools none --approve ask -- {key}")) }
}

fn not_private(key: &str, why: Unavailable) -> Recipient {
    Recipient { line: Err(why), ..ready(key) }
}

fn failing(key: &str) -> Case {
    Case::new(Seen::Ended(Ended::NotInstalled), key, key)
}

fn offered(case: &Case, trouble: Trouble, recipients: &[Recipient]) -> Offer {
    Offer::new(case, trouble, recipients, &Loops::default())
}

#[test]
fn the_steps_stand_whether_or_not_anyone_can_be_asked() {
    let case = failing("a");
    for recipients in [Vec::new(), vec![ready("b")]] {
        let offer = offered(&case, Trouble::MissingProgram, &recipients);
        assert_eq!(offer.steps, steps_for(Trouble::MissingProgram, &case.standing));
        assert!(offer.look_again);
    }
    assert!(!offered(&case, Trouble::Network, &[]).look_again, "only what is mended on this computer can be looked at again");
}

#[test]
fn with_no_agent_that_works_the_help_is_the_steps_alone() {
    assert_eq!(offered(&failing("a"), Trouble::MissingProgram, &[]).help, Help::Local(Why::NoWorkingAgent));
    // The trouble of there being no agent has nobody to ask, whoever is listed.
    assert_eq!(offered(&failing("a"), Trouble::NoAgent, &[ready("b")]).help, Help::Local(Why::NoWorkingAgent));
}

#[test]
fn the_agent_that_failed_is_never_asked_about_itself() {
    assert_eq!(offered(&failing("a"), Trouble::SignIn, &[ready("a")]).help, Help::Local(Why::OnlyTheFailingOne));
    assert_eq!(offered(&failing("a"), Trouble::SignIn, &[ready("a"), ready("b")]).help, Help::Ask(ready("b")));
}

#[test]
fn an_agent_whose_help_thread_failed_is_not_asked_again() {
    let loops = Loops { failed_helpers: vec!["b".to_string()] };
    let only_b = Offer::new(&failing("a"), Trouble::SignIn, &[ready("b")], &loops);
    assert_eq!(only_b.help, Help::Local(Why::OnlyTheFailingOne));
    let with_c = Offer::new(&failing("a"), Trouble::SignIn, &[ready("b"), ready("c")], &loops);
    assert_eq!(with_c.help, Help::Ask(ready("c")));
}

#[test]
fn a_help_thread_does_not_ask_for_help_in_a_ring() {
    let mut case = failing("a");
    case.help_thread = true;
    let offer = offered(&case, Trouble::Timeout, &[ready("b"), ready("c")]);
    assert_eq!(offer.help, Help::Local(Why::ThisIsAHelpThread));
    assert_eq!(offer.steps, steps_for(Trouble::Timeout, &case.standing), "the steps are the same");
}

#[test]
fn the_first_agent_whose_thread_can_be_private_is_the_one_asked() {
    let recipients = [not_private("b", Unavailable::Terminal), not_private("c", Unavailable::Power(Level::Edits)), ready("d"), ready("e")];
    assert_eq!(offered(&failing("a"), Trouble::SignIn, &recipients).help, Help::Ask(ready("d")));
}

#[test]
fn where_no_agent_can_be_private_the_help_says_why_and_never_offers_a_wider_thread() {
    let recipients = [not_private("b", Unavailable::Power(Level::Edits)), not_private("c", Unavailable::Terminal)];
    assert_eq!(offered(&failing("a"), Trouble::SignIn, &recipients).help, Help::Local(Why::NotPrivate(Unavailable::Power(Level::Edits))));
    let none_readable = [not_private("b", Unavailable::NoFolder)];
    assert_eq!(offered(&failing("a"), Trouble::SignIn, &none_readable).help, Help::Local(Why::NotPrivate(Unavailable::NoFolder)));
}

#[test]
fn every_reason_that_nobody_is_asked_has_a_line_to_say() {
    for why in [Unavailable::NoFolder, Unavailable::Terminal, Unavailable::Power(Level::Full), Unavailable::Unreadable, Unavailable::NotHere] {
        assert!(!why.words().is_empty(), "{why:?}");
        assert_eq!(Why::NotPrivate(why).words(), why.words());
    }
    for why in [Why::NoWorkingAgent, Why::OnlyTheFailingOne, Why::ThisIsAHelpThread] {
        assert!(!why.words().is_empty(), "{why:?}");
    }
}

/// What a sheet that asks b showed, and what is true again at a press.
struct Shown {
    case: Case,
    recipient: Recipient,
    snapshot: Snapshot,
    basis: Basis,
}

fn shown() -> Shown {
    let case = failing("a");
    let recipient = ready("b");
    let snapshot = Snapshot::of(&case, Trouble::MissingProgram, &env());
    let basis = Basis::of(&recipient, &snapshot, &case.machine).expect("an agent with a private line has a basis");
    Shown { case, recipient, snapshot, basis }
}

fn asking(recipient: Recipient) -> Offer {
    Offer { trouble: Trouble::MissingProgram, steps: Vec::new(), look_again: true, help: Help::Ask(recipient) }
}

#[test]
fn an_agent_that_cannot_be_private_has_no_basis_to_press_on() {
    let shown = shown();
    assert_eq!(Basis::of(&not_private("b", Unavailable::Terminal), &shown.snapshot, &shown.case.machine), None);
}

#[test]
fn what_is_as_it_was_shown_is_made() {
    let shown = shown();
    assert_eq!(revalidate(&shown.basis, &asking(shown.recipient.clone()), &shown.snapshot, &shown.case.machine), Check::Same);
}

#[test]
fn another_agent_another_account_another_line_another_computer_or_another_report_is_never_carried_on_from() {
    let shown = shown();
    let check = |recipient: Recipient, snapshot: &Snapshot, machine: &Machine| revalidate(&shown.basis, &asking(recipient), snapshot, machine);

    assert_eq!(check(ready("c"), &shown.snapshot, &shown.case.machine), Check::Changed(Changed::Recipient));

    let switched = Recipient { account: Account::Named("work".to_string()), ..shown.recipient.clone() };
    assert_eq!(check(switched, &shown.snapshot, &shown.case.machine), Check::Changed(Changed::Account));

    let raised = Recipient { line: Ok("start b --tools all --approve all -- b".to_string()), ..shown.recipient.clone() };
    assert_eq!(check(raised, &shown.snapshot, &shown.case.machine), Check::Changed(Changed::Line));

    let no_line = Recipient { line: Err(Unavailable::Power(Level::Edits)), ..shown.recipient.clone() };
    assert_eq!(check(no_line, &shown.snapshot, &shown.case.machine), Check::Changed(Changed::Line));

    let elsewhere = Machine::Computer("anywhere".to_string());
    assert_eq!(check(shown.recipient.clone(), &shown.snapshot, &elsewhere), Check::Changed(Changed::Machine));

    let mut edited = shown.snapshot.clone();
    edited.set_included(Field::System, false);
    assert_eq!(check(shown.recipient.clone(), &edited, &shown.case.machine), Check::Changed(Changed::Report));
}

#[test]
fn when_nobody_can_be_asked_any_more_the_press_says_so_and_makes_nothing() {
    let shown = shown();
    let gone = Offer { help: Help::Local(Why::NoWorkingAgent), ..asking(shown.recipient.clone()) };
    assert_eq!(revalidate(&shown.basis, &gone, &shown.snapshot, &shown.case.machine), Check::Gone(Why::NoWorkingAgent));
}

#[test]
fn the_first_difference_found_is_the_one_told() {
    let shown = shown();
    let other = Recipient { account: Account::Named("work".to_string()), ..ready("c") };
    let elsewhere = Machine::Computer("anywhere".to_string());
    assert_eq!(revalidate(&shown.basis, &asking(other), &shown.snapshot, &elsewhere), Check::Changed(Changed::Recipient));
}
