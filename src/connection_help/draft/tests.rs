//! The report that a help Thread begins with: what may be in it, what may never be, and that what a person took out stays out.
//!
//! The markers below are made up. Nothing here reads a key, a file or a folder of the computer that runs the tests.

use super::*;
use crate::connection_help::trouble::Quiet;
use crate::report::GONE;
use std::time::Duration;

const KEY: &str = "sk-FAKEFAKEFAKEFAKEFAKE12345";
const TOKEN: &str = "ghp_FAKEFAKEFAKEFAKEFAKEFAKEFAKE";

fn env() -> Environment {
    Environment { cursio: "9.9.9".to_string(), system: "testos x86_64".to_string() }
}

fn case(seen: Seen) -> Case {
    Case::new(seen, "agent-key", "Claude")
}

/// A case that has something to say in every field of the allowlist.
fn full_case() -> Case {
    let mut case = case(Seen::Quiet(Quiet::new(Phase::Opening, Duration::from_secs(125))));
    case.standing = Standing { program_here: Some(true), signed_in: Some(false), ready: Some(false), install_line: false };
    case.exit_code = Some(2);
    case
}

fn value_of(snapshot: &Snapshot, field: Field) -> Option<String> {
    snapshot.items().iter().find(|item| item.field == field).map(|item| item.value.clone())
}

#[test]
fn a_report_holds_only_fields_of_the_allowlist_in_its_order_and_each_once() {
    let snapshot = Snapshot::of(&full_case(), Trouble::Timeout, &env());
    let fields: Vec<Field> = snapshot.items().iter().map(|item| item.field).collect();
    assert_eq!(fields, Field::ALL.to_vec(), "a case with something to say in every field has every field, in the order of the list");
    for item in snapshot.items() {
        assert!(item.included, "{:?} is in until the person takes it out", item.field);
        assert!(!item.value.is_empty(), "{:?}", item.field);
    }
}

#[test]
fn a_field_with_nothing_to_say_is_not_in_the_report() {
    let snapshot = Snapshot::of(&case(Seen::Nothing), Trouble::Timeout, &env());
    for field in [Field::Program, Field::SignedIn, Field::ExitCode, Field::Waited] {
        assert!(value_of(&snapshot, field).is_none(), "{field:?}");
    }
    let mut zero = case(Seen::Ended(Why::NotInstalled));
    zero.exit_code = Some(0);
    assert!(value_of(&Snapshot::of(&zero, Trouble::MissingProgram, &env()), Field::ExitCode).is_none(), "a program that ended well has no code to tell");
    zero.exit_code = Some(127);
    assert_eq!(value_of(&Snapshot::of(&zero, Trouble::MissingProgram, &env()), Field::ExitCode).as_deref(), Some("127"));
}

#[test]
fn a_wait_is_told_to_the_ten_seconds_and_no_nearer() {
    let snapshot = Snapshot::of(&full_case(), Trouble::Timeout, &env());
    let waited = value_of(&snapshot, Field::Waited).expect("a wait was seen");
    assert!(waited.contains("120"), "{waited}");
    assert!(!waited.contains("125"), "{waited}");
}

#[test]
fn no_marker_of_a_secret_or_a_private_place_reaches_the_text_whatever_the_case_holds() {
    let name = format!("Agent {KEY} {TOKEN} C:\\Users\\Zq9Home\\Zq9Project \\\\zq9server\\zq9share\\Zq9Home ~/zq9private /Users/zq9home/zq9x file:///home/zq9home");
    let mut case = Case::new(Seen::Ended(Why::NotInstalled), "zq9-key-name-marker", &name);
    case.machine = Machine::Computer("zq9-private-host".to_string());
    case.account = Account::Named("zq9-private-account".to_string());
    case.exit_code = Some(127);
    let snapshot = Snapshot::of(&case, Trouble::MissingProgram, &env());
    let mut seen_by_a_person = snapshot.text();
    for item in snapshot.items() {
        seen_by_a_person.push_str(&item.value);
    }
    for marker in ["FAKEFAKE", "sk-", "ghp_", "Zq9", "zq9", "Users", "/home/"] {
        assert!(!seen_by_a_person.contains(marker), "`{marker}` is in the report:\n{seen_by_a_person}");
    }
    assert!(seen_by_a_person.contains(GONE), "what was taken out leaves its mark");
}

#[test]
fn the_name_of_another_computer_and_of_an_account_are_never_in_the_report_only_that_one_is_named() {
    let mut case = case(Seen::Quiet(Quiet::new(Phase::Reconnecting, Duration::from_secs(60))));
    case.machine = Machine::Computer("zq9-private-host".to_string());
    case.account = Account::Named("zq9-private-account".to_string());
    let snapshot = Snapshot::of(&case, Trouble::ComputerOffline, &env());
    assert!(!snapshot.text().contains("zq9"));
    assert_eq!(value_of(&snapshot, Field::Computer), Some(machine_words(&case.machine).to_string()));
    assert_eq!(value_of(&snapshot, Field::Account), Some(account_words(&case.account).to_string()));
    // The key of the agent's card is what scripts and the config know it by, and is not part of any report either.
    let keyed = Case::new(Seen::Nothing, "zq9-card-key", "Claude");
    assert!(!Snapshot::of(&keyed, Trouble::Timeout, &env()).text().contains("zq9"));
}

#[test]
fn the_words_that_an_agent_said_are_never_repeated_only_the_help_s_own_for_the_cause() {
    for cause in [Cause::Told, Cause::ProviderRefused, Cause::SilentNote, Cause::Unknown, Cause::NoReason] {
        let said = seen_words(&Seen::TurnFailed(cause));
        assert!(said.contains(tr!("the cause is not known")), "{cause:?}: {said}");
        let opening = seen_words(&Seen::SessionFailed(Some(cause)));
        assert!(opening.contains(tr!("the cause is not known")), "{cause:?}: {opening}");
    }
    assert!(seen_words(&Seen::TurnFailed(Cause::NoAddress)).contains(tr!("the name of the service has no address")));
    assert!(seen_words(&Seen::Ended(Why::NotReady(Reason::Certificate))).contains(tr!("the certificate of the network was not accepted")));
}

#[test]
fn every_way_of_seeing_a_failure_has_words_of_the_helps_own() {
    let seen = [
        Seen::Ended(Why::Stopped),
        Seen::Ended(Why::NotInstalled),
        Seen::Ended(Why::TimedOut),
        Seen::Ended(Why::Refused),
        Seen::Ended(Why::NotStarted),
        Seen::SessionFailed(None),
        Seen::NoAgent,
        Seen::Nothing,
        Seen::Quiet(Quiet::new(Phase::Starting, Duration::from_secs(11))),
        Seen::Quiet(Quiet::new(Phase::Opening, Duration::from_secs(31))),
        Seen::Quiet(Quiet::new(Phase::Reconnecting, Duration::from_secs(31))),
        Seen::Quiet(Quiet::new(Phase::Turn, Duration::from_secs(121))),
    ];
    for seen in seen {
        assert!(!seen_words(&seen).is_empty(), "{seen:?}");
    }
}

#[test]
fn taking_a_field_out_takes_its_line_and_its_value_out_of_the_text_and_putting_it_back_restores_it() {
    let mut snapshot = Snapshot::of(&full_case(), Trouble::Timeout, &env());
    let whole = snapshot.text();
    let digest = snapshot.digest();
    assert!(whole.contains(&format!("{}: {}", Field::Agent.label(), "Claude")));

    snapshot.set_included(Field::Agent, false);
    let without = snapshot.text();
    assert!(!without.contains("Claude"), "the name of the agent is gone from the whole text, the sentence that asks included:\n{without}");
    assert!(without.starts_with(tr!("An agent does not work in Cursio. Please help me find out what is wrong and what to do next.")));
    assert_ne!(snapshot.digest(), digest, "a report with a field out is not the report that was looked at");
    assert!(!snapshot.is_included(Field::Agent));

    snapshot.set_included(Field::Agent, true);
    assert_eq!(snapshot.text(), whole);
    assert_eq!(snapshot.digest(), digest);
}

#[test]
fn a_report_with_every_field_out_is_the_sentence_that_asks_and_the_sentence_that_says_nothing_was_run() {
    let mut snapshot = Snapshot::of(&full_case(), Trouble::Timeout, &env());
    for field in Field::ALL {
        snapshot.set_included(field, false);
    }
    assert_eq!(snapshot.included().count(), 0);
    let text = snapshot.text();
    assert!(!text.contains("\n\n\n"), "no empty block is left where the fields were:\n{text}");
    for item in snapshot.items() {
        assert!(!text.contains(&item.value) || item.value.len() < 4, "{:?} is out and still in the text", item.field);
    }
    assert!(text.ends_with(tr!("Tell me what to try on my own computer, and what each step does. I have not run anything yet.")));
}

#[test]
fn a_field_that_is_not_in_the_report_cannot_be_put_in_by_a_choice() {
    let mut snapshot = Snapshot::of(&case(Seen::Nothing), Trouble::Timeout, &env());
    let before = snapshot.clone();
    snapshot.set_included(Field::ExitCode, true);
    snapshot.set_included(Field::Waited, true);
    assert_eq!(snapshot, before);
}

#[test]
fn a_report_made_again_keeps_what_the_person_took_out_of_the_one_they_looked_at() {
    let mut shown = Snapshot::of(&full_case(), Trouble::Timeout, &env());
    shown.set_included(Field::System, false);
    shown.set_included(Field::ExitCode, false);
    let mut now_case = full_case();
    now_case.exit_code = Some(3);
    now_case.standing.signed_in = Some(true);
    let mut now = Snapshot::of(&now_case, Trouble::Timeout, &env());
    assert!(now.is_included(Field::System), "a report made from scratch has every field in");
    now.carry_choices(&shown);
    assert!(!now.is_included(Field::System));
    assert!(!now.is_included(Field::ExitCode));
    assert!(now.is_included(Field::Program), "a field that was in stays in");
    assert_eq!(value_of(&now, Field::ExitCode).as_deref(), Some("3"), "the new fact is the one that is held, out of the text");
}

#[test]
fn the_name_of_an_agent_is_cut_to_what_a_card_names_it_by() {
    let long = "A".repeat(200);
    let snapshot = Snapshot::of(&Case::new(Seen::Nothing, "k", &long), Trouble::Timeout, &env());
    let value = value_of(&snapshot, Field::Agent).expect("the agent is named");
    assert!(value.chars().count() <= MOST_NAME, "{value}");
}

#[test]
fn paths_of_every_system_are_taken_out_of_a_word_and_ordinary_words_stay() {
    for path in [
        r"C:\Users\Zq9Home\x",
        r"C:/Users/Zq9Home/x",
        r"D:\work",
        r"\\server\share\Zq9Home",
        r"\\?\C:\Users\Zq9Home",
        r"My\folder\x",
        "/Users/zq9home/x",
        "/home/zq9home/x",
        "~/zq9",
        "file:///home/zq9home/x",
    ] {
        assert_eq!(scrub(&format!("Agent at {path} here")), format!("Agent at {GONE} here"), "{path}");
        assert_eq!(scrub(&format!("Agent at \"{path}\" here")), format!("Agent at \"{GONE}\" here"), "{path} in quotes");
    }
    for plain in ["and/or", "read/write", "Claude Code", "Gemini CLI 2.1", "Open Code (beta)"] {
        assert_eq!(scrub(plain), plain, "{plain}");
    }
}

#[test]
fn the_rest_of_a_windows_path_that_a_space_cut_in_two_goes_too() {
    let said = scrub(r"at C:\Users\Zq9Home\My Documents\Zq9Project\run.exe ok");
    assert!(!said.contains("Zq9"), "{said}");
    assert!(!said.contains("run.exe"), "{said}");
    assert!(said.starts_with("at ") && said.ends_with(" ok"), "{said}");
}

#[test]
fn the_shapes_of_keys_are_taken_out_wherever_they_stand() {
    for key in [KEY, TOKEN, "AKIAFAKEFAKEFAKEFAKE", "xoxb-FAKEFAKE-FAKEFAKE"] {
        let said = scrub(&format!("a {key} b"));
        assert!(!said.contains("FAKE"), "{key} -> {said}");
        assert!(said.contains(GONE), "{key} -> {said}");
    }
}
