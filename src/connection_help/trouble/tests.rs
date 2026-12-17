//! What the window may call a connection that does not work, and what it may not: failures that arrive as plain facts, with no agent, no program and no account behind them.

use super::*;
use crate::thread_states::errors_form::Cause;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn a_cause_about_the_way_to_the_agent_is_a_trouble_with_a_name() {
    let table = [
        (Cause::SignedOut, Trouble::SignIn),
        (Cause::SigningInFailed, Trouble::SignIn),
        (Cause::NoAllowedModel, Trouble::SignIn),
        (Cause::NoAccess, Trouble::Permission),
        (Cause::AccountRefused, Trouble::Permission),
        (Cause::Region, Trouble::Permission),
        (Cause::NoAddress, Trouble::Network),
        (Cause::NotVerified, Trouble::Network),
        (Cause::Lost, Trouble::Network),
        (Cause::ProxyBlocked, Trouble::Network),
        (Cause::ProxySignIn, Trouble::Network),
        (Cause::TimedOut, Trouble::Timeout),
        (Cause::NoAnswer, Trouble::Timeout),
        (Cause::DidNotStart, Trouble::Timeout),
        (Cause::InUse, Trouble::SessionUnavailable),
        (Cause::SessionGone, Trouble::SessionUnavailable),
        (Cause::NotLoaded, Trouble::SessionUnavailable),
    ];
    for (cause, want) in table {
        assert_eq!(from_cause(cause, false), Some(want), "{cause:?} in a turn");
        assert_eq!(from_cause(cause, true), Some(want), "{cause:?} in an opening");
    }
}

#[test]
fn the_providers_own_words_are_never_this_helps_business() {
    // A limit, an empty balance, a message that is too long, a refusal, a model that is not there, a busy service and a full disk have their own lines and buttons in the Thread.
    for cause in [Cause::Limit, Cause::NoBalance, Cause::TooLong, Cause::ProviderRefused, Cause::Declined, Cause::NoModel, Cause::Busy, Cause::Refused, Cause::DiskFull] {
        assert_eq!(from_cause(cause, false), None, "{cause:?} in a turn");
        assert_eq!(from_cause(cause, true), None, "{cause:?} in an opening");
        assert_eq!(on_screen(&Seen::TurnFailed(cause)), None, "{cause:?} on the card of a turn");
        assert_eq!(on_screen(&Seen::SessionFailed(Some(cause))), None, "{cause:?} on the card of a session");
        assert_eq!(on_request(&Seen::TurnFailed(cause), false), Decision::NotThis, "{cause:?} asked for");
    }
}

#[test]
fn a_session_that_did_not_open_with_no_name_for_its_cause_is_a_session_that_cannot_be_opened() {
    for cause in [Cause::Unknown, Cause::Told, Cause::NoReason] {
        assert_eq!(from_cause(cause, true), Some(Trouble::SessionUnavailable), "{cause:?}");
        // The same words in a turn that failed say nothing that this help could use.
        assert_eq!(from_cause(cause, false), None, "{cause:?} in a turn");
    }
    assert_eq!(on_screen(&Seen::SessionFailed(None)), Some(Trouble::SessionUnavailable));
}

#[test]
fn the_way_a_program_ended_names_a_trouble_only_where_it_is_the_connection() {
    assert_eq!(from_ended(Why::NotInstalled), Some(Trouble::MissingProgram));
    assert_eq!(from_ended(Why::TimedOut), Some(Trouble::Timeout));
    assert_eq!(from_ended(Why::NotReady(Reason::NoProgram)), Some(Trouble::MissingProgram));
    for reason in [Reason::Certificate, Reason::Offline, Reason::ProxyLogin, Reason::Registry, Reason::TooSlow] {
        assert_eq!(from_ended(Why::NotReady(reason)), Some(Trouble::Network), "{reason:?}");
    }
    assert_eq!(from_ended(Why::NotReady(Reason::NoRight)), Some(Trouble::Permission));
    // A full disk, an install that another start was doing, one that was stopped and a program that is too old have lines of their own in the band; a crash and a refusal are not the way.
    for reason in [Reason::DiskFull, Reason::Busy, Reason::Stopped, Reason::OldProgram] {
        assert_eq!(from_ended(Why::NotReady(reason)), None, "{reason:?}");
    }
    for why in [Why::Stopped, Why::Refused, Why::NotStarted] {
        assert_eq!(from_ended(why), None, "{why:?}");
    }
}

#[test]
fn a_wait_and_a_thread_that_works_are_never_a_failure_on_the_screen() {
    let long_wait = Seen::Quiet(Quiet::new(Phase::Turn, secs(24 * 60 * 60)));
    assert_eq!(on_screen(&long_wait), None);
    assert_eq!(on_screen(&Seen::Nothing), None);
    assert_eq!(on_screen(&Seen::NoAgent), Some(Trouble::NoAgent));
    assert_eq!(on_screen(&Seen::Ended(Why::NotInstalled)), Some(Trouble::MissingProgram));
}

#[test]
fn a_slow_answer_is_work_until_the_thread_itself_offers_ways_out() {
    for phase in [Phase::Starting, Phase::Opening, Phase::Reconnecting, Phase::Turn] {
        let from = phase.stalled_from();
        let just_before = Seen::Quiet(Quiet::new(phase, from - Duration::from_secs(1)));
        match on_request(&just_before, false) {
            Decision::StillWorking { waited, stalls_at } => {
                assert_eq!(waited, from - Duration::from_secs(1), "{phase:?}");
                assert_eq!(stalls_at, from, "{phase:?}");
            }
            other => panic!("{phase:?} one second before its ladder is work, not {other:?}"),
        }
        let at = Seen::Quiet(Quiet::new(phase, from));
        assert_eq!(on_request(&at, false), Decision::Trouble(Trouble::Timeout), "{phase:?} at its ladder");
    }
}

#[test]
fn the_help_uses_the_threads_own_numbers_for_a_stall() {
    assert_eq!(Phase::Starting.stalled_from(), DOOR_AT);
    assert_eq!(Phase::Opening.stalled_from(), WAYS_AT);
    assert_eq!(Phase::Reconnecting.stalled_from(), WAYS_AT);
    assert_eq!(Phase::Turn.stalled_from(), SILENT_WITHIN);
}

#[test]
fn an_agent_whose_card_allows_a_long_silence_is_not_called_stalled_before_its_card_says_so() {
    let ten_minutes = Quiet::new(Phase::Turn, secs(5 * 60)).within(Some(10 * 60));
    assert_eq!(ten_minutes.stalls_at, secs(10 * 60));
    assert!(!ten_minutes.is_stalled());
    assert!(matches!(on_request(&Seen::Quiet(ten_minutes), false), Decision::StillWorking { .. }));
    let late = Quiet::new(Phase::Turn, secs(10 * 60)).within(Some(10 * 60));
    assert_eq!(on_request(&Seen::Quiet(late), false), Decision::Trouble(Trouble::Timeout));
}

#[test]
fn the_cards_number_is_kept_between_the_least_and_the_most_that_the_clock_allows() {
    assert_eq!(Quiet::new(Phase::Turn, secs(1)).within(Some(1)).stalls_at, SILENT_LEAST);
    assert_eq!(Quiet::new(Phase::Turn, secs(1)).within(Some(1_000_000)).stalls_at, SILENT_MOST);
    // No card number leaves the ladder's own; and only a turn at work has a card number.
    assert_eq!(Quiet::new(Phase::Turn, secs(1)).within(None).stalls_at, SILENT_WITHIN);
    assert_eq!(Quiet::new(Phase::Starting, secs(1)).within(Some(600)).stalls_at, DOOR_AT);
}

#[test]
fn a_link_to_another_computer_that_is_quiet_is_that_computer_not_answering() {
    let stalled = Seen::Quiet(Quiet::new(Phase::Reconnecting, WAYS_AT));
    assert_eq!(on_request(&stalled, true), Decision::Trouble(Trouble::ComputerOffline));
    assert_eq!(on_request(&stalled, false), Decision::Trouble(Trouble::Timeout));
    // Before the Thread offers ways out it is only slow, there as here.
    let early = Seen::Quiet(Quiet::new(Phase::Reconnecting, WAYS_AT - Duration::from_secs(1)));
    assert!(matches!(on_request(&early, true), Decision::StillWorking { .. }));
}

#[test]
fn nothing_wrong_is_said_to_be_nothing_wrong_and_other_failures_are_left_to_their_cards() {
    assert_eq!(on_request(&Seen::Nothing, false), Decision::Fine);
    assert_eq!(on_request(&Seen::Ended(Why::Stopped), false), Decision::NotThis);
    assert_eq!(on_request(&Seen::Ended(Why::Refused), false), Decision::NotThis);
    assert_eq!(on_request(&Seen::NoAgent, false), Decision::Trouble(Trouble::NoAgent));
    assert_eq!(on_request(&Seen::Ended(Why::NotInstalled), true), Decision::Trouble(Trouble::MissingProgram));
}

#[test]
fn every_trouble_has_a_name_and_only_the_one_with_nobody_to_ask_cannot_ask() {
    for trouble in Trouble::ALL {
        assert!(!trouble.name().is_empty(), "{trouble:?}");
        assert_eq!(trouble.may_ask_another(), trouble != Trouble::NoAgent, "{trouble:?}");
    }
    let mut names: Vec<_> = Trouble::ALL.iter().map(|trouble| trouble.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Trouble::ALL.len(), "two troubles with one name could not be told apart in a report");
}
