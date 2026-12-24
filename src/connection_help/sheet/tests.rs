//! The sheet as the person drives it, with no window: what a press makes, what a press refuses, and what the sheet says when what it showed is not what is true any more.
//!
//! Agents, accounts and computers are made up. A press that makes a Thread is only ever the answer `Make`: nothing here creates a pane.

use super::*;
use crate::connection_help::case::Account;
use crate::connection_help::trouble::{Phase, Quiet, Seen, Trouble};
use crate::thread_states::ended::Why as Ended;
use crate::vendors::power::Level;
use std::time::Duration;

fn env() -> Environment {
    Environment { cursio: "9.9.9".to_string(), system: "testos x86_64".to_string() }
}

fn ready(key: &str) -> Recipient {
    Recipient { key: key.to_string(), name: key.to_uppercase(), account: Account::InUse, line: Ok(format!("start {key} --tools none --approve ask -- {key}")) }
}

fn failing() -> Case {
    Case::new(Seen::Ended(Ended::NotInstalled), "a", "A")
}

fn trouble() -> Trouble {
    Trouble::MissingProgram
}

fn open(recipients: &[Recipient]) -> Sheet {
    Sheet::open(failing(), Decision::Trouble(trouble()), recipients, &Loops::default(), &env())
}

/// What is true now when nothing changed since the sheet was shown.
fn live_as_shown(sheet: &Sheet, recipients: &[Recipient]) -> Live {
    live_of(sheet.case().clone(), sheet, recipients)
}

fn live_of(case: Case, sheet: &Sheet, recipients: &[Recipient]) -> Live {
    let trouble = match sheet.decision() {
        Decision::Trouble(trouble) => trouble,
        other => panic!("not a trouble: {other:?}"),
    };
    Live { offer: Offer::new(&case, trouble, recipients, &Loops::default()), snapshot: Some(Snapshot::of(&case, trouble, &env())), machine: case.machine.clone() }
}

fn made(pressed: Pressed) -> Prepared {
    match pressed {
        Pressed::Make(prepared) => prepared,
        Pressed::Stay => panic!("nothing was made"),
    }
}

#[test]
fn a_sheet_with_an_agent_that_works_asks_it_and_holds_a_report() {
    let sheet = open(&[ready("b")]);
    assert_eq!(sheet.recipient().map(|who| who.key.as_str()), Some("b"));
    assert!(sheet.snapshot().is_some());
    assert!(!sheet.offer().expect("a trouble has an offer").steps.is_empty());
    assert!(!sheet.is_busy());
}

#[test]
fn a_sheet_with_no_agent_that_works_has_the_steps_alone_and_nothing_to_press() {
    let mut sheet = open(&[]);
    assert!(sheet.recipient().is_none());
    assert!(sheet.snapshot().is_none());
    assert!(!sheet.offer().expect("a trouble has an offer").steps.is_empty());
    let live = Live { offer: Offer::new(sheet.case(), trouble(), &[], &Loops::default()), snapshot: None, machine: Machine::ThisComputer };
    assert_eq!(sheet.press(&live), Pressed::Stay);
    assert!(!sheet.is_busy(), "a press that made nothing leaves the sheet as it was");
}

#[test]
fn a_press_on_what_was_shown_makes_the_thread_with_exactly_the_text_that_was_shown() {
    let recipients = [ready("b")];
    let mut sheet = open(&recipients);
    let shown = sheet.snapshot().expect("a report is shown").text();
    let prepared = made(sheet.press(&live_as_shown(&sheet, &recipients)));
    assert_eq!(prepared.recipient.key, "b");
    assert_eq!(prepared.text, shown);
    assert_eq!(prepared.about, Machine::ThisComputer);
    assert!(sheet.is_busy());
}

#[test]
fn repeated_presses_make_one_thread() {
    let recipients = [ready("b")];
    let mut sheet = open(&recipients);
    let live = live_as_shown(&sheet, &recipients);
    let first = sheet.press(&live);
    assert!(matches!(first, Pressed::Make(_)));
    for _ in 0..5 {
        assert_eq!(sheet.press(&live), Pressed::Stay, "a press while the Thread is being made waits for it");
    }
    sheet.made();
    for _ in 0..5 {
        assert_eq!(sheet.press(&live), Pressed::Stay, "and a press after it was made makes no other");
    }
}

#[test]
fn nothing_changes_in_a_sheet_whose_thread_was_made() {
    let recipients = [ready("b")];
    let mut sheet = open(&recipients);
    let live = live_as_shown(&sheet, &recipients);
    made(sheet.press(&live));
    sheet.made();
    let before = sheet.snapshot().cloned();
    sheet.toggle(Field::System);
    sheet.looked(Standing { program_here: Some(true), ..Standing::default() }, &env());
    assert_eq!(sheet.snapshot().cloned(), before);
    assert_eq!(sheet.outcome(), None);
}

#[test]
fn a_thread_that_could_not_be_made_private_is_not_made_and_the_sheet_offers_the_steps_alone() {
    let recipients = [ready("b")];
    let mut sheet = open(&recipients);
    let live = live_as_shown(&sheet, &recipients);
    made(sheet.press(&live));
    sheet.not_made(Unavailable::NoFolder);
    assert_eq!(sheet.notice(), Some(Notice::NotMade(Unavailable::NoFolder)));
    assert!(sheet.recipient().is_none(), "nobody is asked after the isolation failed");
    assert!(sheet.snapshot().is_none(), "and no report is held for it");
    assert!(!sheet.is_busy());
    assert!(!sheet.offer().expect("the steps are still there").steps.is_empty());
    // A press that follows makes nothing, however many times it is made.
    assert_eq!(sheet.press(&live), Pressed::Stay);
    assert_eq!(sheet.press(&live), Pressed::Stay);
}

#[test]
fn an_account_that_was_switched_since_the_sheet_came_up_is_not_carried_on_from() {
    let recipients = [ready("b")];
    let mut sheet = open(&recipients);
    let switched = [Recipient { account: Account::Named("work".to_string()), ..ready("b") }];
    let live = live_of(sheet.case().clone(), &sheet, &switched);
    assert_eq!(sheet.press(&live), Pressed::Stay, "nothing is made on an account that nobody looked at");
    assert_eq!(sheet.notice(), Some(Notice::Changed(Changed::Account)));
    assert_eq!(sheet.recipient().map(|who| who.account.clone()), Some(Account::Named("work".to_string())), "the sheet shows the account that would be used now");
    assert!(!sheet.is_busy());
    // The next press is the person's word on the account that is shown.
    let prepared = made(sheet.press(&live));
    assert_eq!(prepared.recipient.account, Account::Named("work".to_string()));
}

#[test]
fn another_agent_that_would_be_asked_now_is_shown_before_it_is_asked() {
    let mut sheet = open(&[ready("b")]);
    let live = live_of(sheet.case().clone(), &sheet, &[ready("c")]);
    assert_eq!(sheet.press(&live), Pressed::Stay);
    assert_eq!(sheet.notice(), Some(Notice::Changed(Changed::Recipient)));
    assert_eq!(sheet.recipient().map(|who| who.key.as_str()), Some("c"));
}

#[test]
fn a_start_that_was_raised_since_the_sheet_came_up_is_not_carried_on_from() {
    let mut sheet = open(&[ready("b")]);
    let raised = [Recipient { line: Ok("start b --tools all --approve all -- b".to_string()), ..ready("b") }];
    let live = live_of(sheet.case().clone(), &sheet, &raised);
    assert_eq!(sheet.press(&live), Pressed::Stay);
    assert_eq!(sheet.notice(), Some(Notice::Changed(Changed::Line)));
}

#[test]
fn an_agent_that_cannot_be_asked_privately_any_more_ends_the_offer_and_makes_nothing() {
    let mut sheet = open(&[ready("b")]);
    let edits = [Recipient { line: Err(Unavailable::Power(Level::Edits)), ..ready("b") }];
    let live = live_of(sheet.case().clone(), &sheet, &edits);
    assert_eq!(sheet.press(&live), Pressed::Stay);
    assert_eq!(sheet.notice(), Some(Notice::Gone(Why::NotPrivate(Unavailable::Power(Level::Edits)))));
    assert!(sheet.recipient().is_none());
    assert!(sheet.snapshot().is_none());
    assert_eq!(sheet.press(&live), Pressed::Stay, "and no later press makes one either");
}

#[test]
fn a_thread_that_is_on_another_computer_now_is_shown_again_before_anything_is_made() {
    let recipients = [ready("b")];
    let mut sheet = open(&recipients);
    let mut case = sheet.case().clone();
    case.machine = Machine::Computer("anywhere".to_string());
    let live = live_of(case, &sheet, &recipients);
    assert_eq!(sheet.press(&live), Pressed::Stay);
    assert_eq!(sheet.notice(), Some(Notice::Changed(Changed::Machine)));
    assert_eq!(sheet.case().machine, Machine::Computer("anywhere".to_string()));
}

#[test]
fn a_field_the_person_took_out_is_the_person_s_choice_and_is_never_put_back_by_a_press() {
    let recipients = [ready("b")];
    let mut sheet = open(&recipients);
    sheet.toggle(Field::System);
    assert!(!sheet.snapshot().expect("a report").is_included(Field::System));
    let shown = sheet.snapshot().expect("a report").text();
    let prepared = made(sheet.press(&live_as_shown(&sheet, &recipients)));
    assert_eq!(prepared.text, shown);
    assert!(!prepared.text.contains("testos"), "the system was taken out of the text:\n{}", prepared.text);
}

#[test]
fn putting_a_field_back_is_theirs_too() {
    let recipients = [ready("b")];
    let mut sheet = open(&recipients);
    let whole = sheet.snapshot().expect("a report").text();
    sheet.toggle(Field::System);
    sheet.toggle(Field::System);
    assert_eq!(sheet.snapshot().expect("a report").text(), whole);
    let prepared = made(sheet.press(&live_as_shown(&sheet, &recipients)));
    assert_eq!(prepared.text, whole);
}

#[test]
fn a_report_that_changed_under_the_sheet_is_shown_again_with_the_choices_kept_and_is_not_made_until_the_person_presses_again() {
    let recipients = [ready("b")];
    let mut sheet = open(&recipients);
    sheet.toggle(Field::System);
    let mut case = sheet.case().clone();
    case.exit_code = Some(77);
    case.standing.program_here = Some(false);
    let live = live_of(case, &sheet, &recipients);
    assert_eq!(sheet.press(&live), Pressed::Stay);
    assert_eq!(sheet.notice(), Some(Notice::Changed(Changed::Report)));
    let snapshot = sheet.snapshot().expect("a report");
    assert!(!snapshot.is_included(Field::System), "what the person took out stays out");
    assert!(snapshot.items().iter().any(|item| item.field == Field::ExitCode && item.value == "77"), "the new fact is in the list that is shown");
    let prepared = made(sheet.press(&live));
    assert!(prepared.text.contains("77"));
    assert!(!prepared.text.contains("testos"));
}

#[test]
fn a_look_at_the_agent_again_makes_the_steps_and_the_report_again_and_keeps_what_was_taken_out() {
    let recipients = [ready("b")];
    let mut sheet = open(&recipients);
    sheet.toggle(Field::System);
    let found = Standing { program_here: Some(true), signed_in: None, ready: Some(false), install_line: false };
    sheet.looked(found, &env());
    assert_eq!(sheet.outcome(), Some(Outcome::Mended));
    assert_eq!(sheet.case().standing, found);
    let snapshot = sheet.snapshot().expect("a report");
    assert!(!snapshot.is_included(Field::System));
    assert!(snapshot.items().iter().any(|item| item.field == Field::Program), "what the look found is in the report");
    assert_eq!(sheet.offer().expect("an offer").steps, steps_for(trouble(), &found));
    // The look was the person's own, so the next press is held to the sheet as it stands.
    let mut case = sheet.case().clone();
    case.standing = found;
    let live = live_of(case, &sheet, &recipients);
    assert!(matches!(sheet.press(&live), Pressed::Make(_)));
}

#[test]
fn checking_again_cannot_put_a_removed_sign_in_back_in_the_draft_after_a_gap() {
    let recipients = [ready("b")];
    let mut sheet = open(&recipients);
    let known = Standing { signed_in: Some(true), ..Standing::default() };
    sheet.looked(known, &env());
    assert!(sheet.snapshot().expect("a report").is_included(Field::SignedIn));
    sheet.toggle(Field::SignedIn);
    for _ in 0..2 {
        sheet.looked(Standing::default(), &env());
        assert!(!sheet.snapshot().expect("a report").items().iter().any(|item| item.field == Field::SignedIn));
    }
    let mut case = sheet.case().clone();
    case.standing.signed_in = Some(true);
    let live = live_of(case, &sheet, &recipients);
    assert_eq!(sheet.press(&live), Pressed::Stay);
    let shown = sheet.snapshot().expect("a report");
    assert!(shown.items().iter().any(|item| item.field == Field::SignedIn && !item.included));
    let mut expected = live.snapshot.clone().expect("a fresh report");
    expected.set_included(Field::SignedIn, false);
    let prepared = made(sheet.press(&live));
    assert_eq!(prepared.text, expected.text());
}

#[test]
fn an_explicit_choice_to_restore_a_field_survives_the_next_gap() {
    let mut sheet = open(&[ready("b")]);
    let known = Standing { signed_in: Some(true), ..Standing::default() };
    sheet.looked(known, &env());
    sheet.toggle(Field::SignedIn);
    sheet.looked(Standing::default(), &env());
    sheet.looked(known, &env());
    assert!(!sheet.snapshot().expect("a report").is_included(Field::SignedIn));
    sheet.toggle(Field::SignedIn);
    sheet.looked(Standing::default(), &env());
    sheet.looked(known, &env());
    assert!(sheet.snapshot().expect("a report").is_included(Field::SignedIn));
}

#[test]
fn a_look_changes_nothing_where_the_decision_is_not_a_trouble() {
    let waited = Decision::StillWorking { waited: Duration::from_secs(40), stalls_at: Duration::from_secs(120) };
    let case = Case::new(Seen::Quiet(Quiet::new(Phase::Turn, Duration::from_secs(40))), "a", "A");
    let mut sheet = Sheet::open(case, waited, &[ready("b")], &Loops::default(), &env());
    assert!(sheet.offer().is_none() && sheet.snapshot().is_none() && sheet.recipient().is_none());
    sheet.looked(Standing { program_here: Some(true), ..Standing::default() }, &env());
    assert_eq!(sheet.outcome(), None);
    let live = Live { offer: Offer::new(sheet.case(), trouble(), &[ready("b")], &Loops::default()), snapshot: None, machine: Machine::ThisComputer };
    assert_eq!(sheet.press(&live), Pressed::Stay);
}

#[test]
fn a_decision_that_is_no_trouble_has_no_offer_and_no_report() {
    for decision in [Decision::NotThis, Decision::Fine] {
        let sheet = Sheet::open(Case::new(Seen::Nothing, "a", "A"), decision, &[ready("b")], &Loops::default(), &env());
        assert!(sheet.offer().is_none() && sheet.snapshot().is_none(), "{decision:?}");
        assert!(sheet.describe().starts_with("connection help\n"));
    }
}

#[test]
fn what_a_script_reads_names_the_trouble_each_step_the_agent_asked_and_every_field_with_whether_it_is_in() {
    let mut sheet = open(&[ready("b")]);
    sheet.toggle(Field::System);
    let described = sheet.describe();
    assert!(described.contains("  ask: B\n"), "{described}");
    assert!(described.contains(&format!("  field {}: testos x86_64 [out]\n", Field::System.label())), "{described}");
    assert!(described.contains(&format!("  field {}: 9.9.9 [in]\n", Field::Cursio.label())), "{described}");
    assert_eq!(described.matches("  step: ").count(), sheet.offer().expect("an offer").steps.len());
}
