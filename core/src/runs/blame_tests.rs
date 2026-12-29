//! Whose failure a failed run was (`Blame`), and what the guard counts of runs whose notes say. The sentences are the ones that real agents and providers say, walked row by row
//! (`chat_states/error_shapes/`, the files that the Thread's words are pinned with); each word of the tables is proved by a row that says it; the guard is asked of histories whose notes
//! come from them. No test here pins a word of the window.

use super::blame::{has, NETWORK, OWN, PROVIDER, READ};
use super::*;
use crate::testkit::hostile;

/// The files of what providers say, one for each topic.
const TOPICS: [(&str, &str); 15] = [
    ("anthropic", include_str!("../../../src/chat_states/error_shapes/anthropic.tsv")),
    ("openai", include_str!("../../../src/chat_states/error_shapes/openai.tsv")),
    ("deepseek", include_str!("../../../src/chat_states/error_shapes/deepseek.tsv")),
    ("google", include_str!("../../../src/chat_states/error_shapes/google.tsv")),
    ("xai", include_str!("../../../src/chat_states/error_shapes/xai.tsv")),
    ("moonshot", include_str!("../../../src/chat_states/error_shapes/moonshot.tsv")),
    ("zai", include_str!("../../../src/chat_states/error_shapes/zai.tsv")),
    ("openrouter", include_str!("../../../src/chat_states/error_shapes/openrouter.tsv")),
    ("cursor", include_str!("../../../src/chat_states/error_shapes/cursor.tsv")),
    ("codex", include_str!("../../../src/chat_states/error_shapes/codex.tsv")),
    ("local_router", include_str!("../../../src/chat_states/error_shapes/local_router.tsv")),
    ("socket", include_str!("../../../src/chat_states/error_shapes/socket.tsv")),
    ("ssh", include_str!("../../../src/chat_states/error_shapes/ssh.tsv")),
    ("engine", include_str!("../../../src/chat_states/error_shapes/engine.tsv")),
    ("opencode", include_str!("../../../src/chat_states/error_shapes/opencode.tsv")),
];

/// What is said that the files do not have: the sentences of Windows for a connection (a Rust client writes the sentence and the number of the error, and in the language of the PC when it is
/// not English), and the two statuses of a server that failed by itself, as the tests of the engine's retry and of the Thread's words already have them.
const ALSO: [&str; 5] = [
    "An existing connection was forcibly closed by the remote host. (os error 10054)",
    "A connection attempt failed because the connected party did not properly respond after a period of time. (os error 10060)",
    "No connection could be made because the target machine actively refused it. (os error 10061)",
    "HTTP 502 Bad Gateway: upstream server error",
    "503 Service Unavailable",
];

/// A row of a file: the topic, the cause that the Thread tells it as, and what was said.
fn shapes() -> Vec<(&'static str, &'static str, String)> {
    let mut out = Vec::new();
    for (topic, rows) in TOPICS {
        for (at, line) in rows.lines().enumerate() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (cause, said) = line.split_once('\t').unwrap_or_else(|| panic!("{topic}:{}: a row is a cause, a tab and what was said", at + 1));
            out.push((topic, cause, said.replace("<NL>", "\n")));
        }
    }
    out
}

/// What each cause of the files is, for the guard: the three that are not the run's own, by the name that the files give them. Every other cause (a sign-in, a model, a refusal, a request
/// that is too long) is the run's own, and the same message would fail the same way the next time.
fn blame_named(cause: &str) -> Blame {
    match cause {
        "busy" => Blame::Provider,
        "rate_limit" | "plan_limit" => Blame::Limit,
        "lost" | "timed_out" | "no_address" => Blame::Network,
        _ => Blame::Itself,
    }
}

fn failed_with(id: u64, note: &str) -> Run {
    Run {
        id,
        schedule: "nightly".into(),
        started: id as i64 * 100,
        finished: Some(id as i64 * 100 + 5),
        status: Status::Failed,
        why: "schedule".into(),
        seats: Vec::new(),
        note: Some(note.into()),
        read: true,
        finding: None,
        spent: None,
    }
}

#[test]
fn every_sentence_that_real_agents_say_is_told_as_the_thread_tells_it() {
    let mut wrong = Vec::new();
    for (topic, cause, said) in shapes() {
        let (want, got) = (blame_named(cause), Blame::of(&said));
        if got != want {
            wrong.push(format!("{topic}/{cause}: {got:?} and not {want:?}: {said}"));
        }
    }
    assert!(wrong.is_empty(), "{} rows are told another way than the Thread tells them:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn each_word_of_the_tables_is_said_by_a_real_sentence_and_by_none_of_the_other_kind() {
    let said: Vec<String> = shapes().into_iter().map(|(_, _, said)| said.to_lowercase()).chain(ALSO.map(str::to_lowercase)).collect();
    for (rows, blame) in [(PROVIDER, Blame::Provider), (NETWORK, Blame::Network)] {
        for row in rows {
            let by = said.iter().filter(|said| has(said, row)).collect::<Vec<_>>();
            assert!(!by.is_empty(), "no sentence of the files says {row:?}: a word is a row where an agent was seen to say it");
            // A word that is said where the run's own failure is told, or where the other kind is, would turn a failure that counts into one that does not.
            for said in by {
                assert!(Blame::of(said) != Blame::Itself, "{row:?} is a row of {blame:?} and {said:?} is told as the run's own");
            }
        }
    }
}

#[test]
fn a_program_that_ended_with_a_code_a_check_that_failed_and_a_server_that_stopped_are_the_runs_own_whatever_words_are_in_them() {
    for own in OWN {
        // The program's name and what the check printed can say anything: a name of a pane that is called `overloaded`, a check that could not resolve a host.
        for said in [format!("overloaded/run {own} 3"), format!("{own}: curl: (6) Could not resolve hostname example.invalid (ENOTFOUND)"), format!("{own}: 429 rate limit")] {
            assert_eq!(Blame::of(&said), Blame::Itself, "{said}");
        }
    }
    assert_eq!(Blame::of("Cursio's background server stopped while it ran"), Blame::Itself);
    // Both sentences that a start of the server writes are Cursio's own, so a run that it ended keeps counting as it did, whichever of them its line says.
    for said in [crate::runs::STOPPED_WHILE_RAN, crate::runs::STOPPED_BEFORE_SEAT] {
        assert_eq!(Blame::of(said), Blame::Itself, "{said}");
    }
    assert_eq!(Blame::of("oops-3/run ended with code 3"), Blame::Itself);
    assert_eq!(Blame::of(""), Blame::Itself, "no words are no cause");
    assert_eq!(Blame::of("   \n"), Blame::Itself);
}

#[test]
fn a_word_that_is_only_part_of_another_is_not_the_word() {
    assert_eq!(Blame::of("handler econnreset_handler failed"), Blame::Itself);
    assert_eq!(Blame::of("the overloaded_handler panicked"), Blame::Itself);
    assert_eq!(Blame::of("it ran with 5290 files"), Blame::Itself);
    // The same words as words of their own.
    assert_eq!(Blame::of("read ECONNRESET"), Blame::Network);
    assert_eq!(Blame::of("The model is overloaded."), Blame::Provider);
}

#[test]
fn a_note_is_read_only_as_far_as_the_cut_and_never_panics_on_what_a_stranger_wrote() {
    // The words past the cut are not read, whether the cut falls between two bytes of a letter or not.
    for letter in ["a", "я", "日", "𝒳"] {
        let long = format!("{} overloaded", letter.repeat(READ));
        assert_eq!(Blame::of(&long), Blame::Itself, "{letter}");
    }
    assert_eq!(Blame::of(&format!("overloaded {}", "я".repeat(READ))), Blame::Provider, "the words before the cut are");
    for (name, text) in hostile::texts() {
        assert_eq!(Blame::of(&text), Blame::Itself, "{name}");
        assert_eq!(Blame::of(&format!("{text} fetch failed {text}")), Blame::Network, "{name}");
    }
}

#[test]
fn only_a_run_that_failed_has_a_cause_and_a_run_that_timed_out_is_its_own() {
    let said = "API Error: 529 overloaded_error";
    assert_eq!(failed_with(1, said).blame(), Blame::Provider);
    for status in [Status::TimedOut, Status::Done, Status::Quiet, Status::Skipped, Status::Running, Status::NeedsYou] {
        assert_eq!(Run { status, ..failed_with(1, said) }.blame(), Blame::Itself, "{status:?}");
    }
    assert_eq!(Run { note: None, ..failed_with(1, said) }.blame(), Blame::Itself, "a run that said nothing");
    assert!(Blame::Itself.counts() && ![Blame::Provider, Blame::Limit, Blame::Network].iter().any(|blame| blame.counts()));
}

#[test]
fn a_failure_of_the_provider_a_limit_or_the_network_is_neither_counted_nor_the_end_of_the_count() {
    let own = "oops/run ended with code 3";
    let overloaded = "API Error: 529 {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}";
    let limit = "You've hit your usage limit. Upgrade to Pro or try again in 4 days.";
    let network = "Error: getaddrinfo ENOTFOUND api.anthropic.com";
    let table: [(&[&str], usize); 9] = [
        (&[overloaded], 0),
        (&[overloaded, limit, network, overloaded, limit, network], 0),
        (&[own, own], 2),
        (&[own, own, overloaded], 2),
        (&[own, overloaded, own, limit, own], 3),
        (&[own, network, network, network, network], 1),
        (&[overloaded, own, own, own], 3),
        // A note that says the words of the Thread's other causes (a sign-in that was lost, a model that is gone) is the run's own, and counts.
        (&["You are not signed in. Run /login", "The model: claude-fable-9 does not exist"], 2),
        (&["no words at all in the first", own, overloaded], 2),
    ];
    for (notes, want) in table {
        let history: Vec<Run> = notes.iter().enumerate().map(|(at, note)| failed_with(at as u64 + 1, note)).collect();
        assert_eq!(failures_in_a_row(&history, "nightly"), want, "{notes:?}");
    }
    // A run that went well still ends the count, and a failure of the provider beside it does not matter.
    let mut history = vec![failed_with(1, own), failed_with(2, own)];
    history.push(Run { status: Status::Done, note: None, ..failed_with(3, own) });
    history.push(failed_with(4, overloaded));
    assert_eq!(failures_in_a_row(&history, "nightly"), 0);
    // A run that timed out counts whatever its note says: it ran past its time by itself.
    history.push(Run { status: Status::TimedOut, ..failed_with(5, "still going after 60 minutes, and waiting: overloaded") });
    assert_eq!(failures_in_a_row(&history, "nightly"), 1);
}
