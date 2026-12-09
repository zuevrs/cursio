//! `on github pr_opened`: what the language of a schedule says of an event on GitHub, and how it is refused when it is said wrong.

use super::*;
use crate::testkit::hostile;

#[test]
fn each_event_on_github_is_read_in_any_case_and_with_any_spacing_and_waits_for_it_and_for_no_time() {
    let utc = Zone::named("UTC").unwrap();
    let table: [(&str, PrEvent); 8] = [
        ("on github pr_opened", PrEvent::Opened),
        ("on github review_requested", PrEvent::ReviewRequested),
        ("on github checks_failed", PrEvent::ChecksFailed),
        ("ON GITHUB PR_OPENED", PrEvent::Opened),
        ("  on   github\tReview_Requested  ", PrEvent::ReviewRequested),
        (r#"on github "pr_opened""#, PrEvent::Opened),
        ("on github Checks_Failed", PrEvent::ChecksFailed),
        ("On GitHub pr_opened", PrEvent::Opened),
    ];
    for (said, event) in table {
        let spec = Spec::parse(said).unwrap_or_else(|error| panic!("{said:?}: {error}"));
        assert_eq!(spec, Spec::Github { event }, "{said:?}");
        assert!(spec.is_event(), "{said:?}: an event is no time");
        for now in [0, 1_700_000_000, 4_000_000_000] {
            assert_eq!(next_after(&spec, now, &utc), None, "{said:?}: nothing to arm a clock for");
        }
    }
}

#[test]
fn an_event_on_github_that_is_said_wrong_is_pointed_at_with_what_would_be_right() {
    // The column is where the mistake is (counted from 0), and the words say what to write instead.
    let table: [(&str, usize, &str); 12] = [
        ("on github", 9, "what happens on GitHub (pr_opened, review_requested, checks_failed) is missing"),
        ("on github   ", 12, "is missing"),
        ("on github opened", 10, "`opened` is not a GitHub event: pr_opened, review_requested or checks_failed"),
        ("on github pr_opened now", 20, "`now` is more than the schedule says"),
        ("on github pr_opened pr_opened", 20, "more than the schedule says"),
        ("on github pr_opened debounce 30s", 20, "more than the schedule says"),
        ("on github pr-opened", 10, "is not a GitHub event"),
        ("on github PR_OPENED;", 10, "is not a GitHub event"),
        ("on github \"\"", 10, "is not a GitHub event"),
        // Mended to the new fact: a failed agent is an event too (`agent_failed`), so the two lines that list the events list it.
        ("on gitlab pr_opened", 3, "`gitlab` is not an event: file_changed, agent_done, agent_failed or github"),
        ("on", 2, "what happens (file_changed, agent_done, agent_failed, github) is missing"),
        ("github pr_opened", 0, "`github` does not start a schedule"),
    ];
    for (said, at, words) in table {
        let error = Spec::parse(said).expect_err(said);
        assert_eq!(error.at, at, "{said:?}: {error}");
        assert!(error.message.contains(words), "{said:?}: {:?} should say {words:?}", error.message);
    }
}

#[test]
fn the_other_events_and_the_times_are_read_as_they_were() {
    assert_eq!(Spec::parse(r#"on file_changed "src/**/*.rs" debounce 30s"#).unwrap(), Spec::FileChanged { glob: "src/**/*.rs".into(), debounce: 30 });
    assert_eq!(Spec::parse(r#"on agent_done "review/builder""#).unwrap(), Spec::AgentDone { rig: "review".into(), seat: "builder".into() });
    assert_eq!(Spec::parse("every 30m").unwrap(), Spec::Every(30 * 60));
    // What is a GitHub event is only that: the word `github` in a glob or a seat is a name, and it is read as one.
    assert_eq!(Spec::parse(r#"on file_changed "github/**""#).unwrap(), Spec::FileChanged { glob: "github/**".into(), debounce: 30 });
    assert_eq!(Spec::parse(r#"on agent_done "github/pr_opened""#).unwrap(), Spec::AgentDone { rig: "github".into(), seat: "pr_opened".into() });
    assert!(!Spec::parse("every 30m").unwrap().is_event());
}

#[test]
fn a_github_event_in_any_script_is_an_event_or_an_error_that_points_into_the_line() {
    let said = |spec: &str| {
        if let Err(error) = Spec::parse(spec) {
            assert!(error.at <= spec.chars().count() + 1, "{spec:?}: column {}", error.at);
            let _ = (error.pointed(spec), error.to_string());
        }
    };
    for base in ["on github pr_opened", "on github review_requested", "on github checks_failed"] {
        hostile::each_splice(base, said);
    }
    hostile::each_cut(0, |text, _| {
        said(&format!("on github {text}"));
        said(&format!("on github pr_opened {text}"));
    });
}
