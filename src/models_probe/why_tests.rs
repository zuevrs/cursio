//! The reason a read failed (`Why`): each line that the places that fail say, taken apart as the reason it is; the words a person is told; and the ONE line that the window's log gets, which
//! holds no token, no path and no more of an answer than one short line. The reads run through scripts that stand in (`sh -c`), never an agent.

use super::*;

const LIMIT: Duration = Duration::from_secs(30);

fn why(raw: &str) -> Why {
    Why::of(raw, "Codex", LIMIT)
}

/// A card of the test's own: omp's, with a key that no other test has and the way to read that the test names.
fn card_of(key: &'static str, how: ModelList) -> &'static VendorSpec {
    let mut spec = *crate::vendors::by_key("omp").expect("omp is a card").spec();
    spec.key = key;
    spec.model_list = how;
    Box::leak(Box::new(spec))
}

#[test]
fn each_line_that_a_place_says_is_the_reason_it_is() {
    // The lines are the ones that `read_in`, `run_command` and `acp::read_models_within` say (their own tests pin them).
    let table: Vec<(String, Why)> = vec![
        (not_here_yet("Codex"), Why::NotFetched),
        ("the agent did not answer in 30s".to_string(), Why::TimedOut { secs: 30 }),
        ("it did not answer in 30s".to_string(), Why::TimedOut { secs: 30 }),
        ("opencode was not found where programs are looked for".to_string(), Why::NotFound),
        ("cannot run /opt/bin/codex-acp: it is not an executable file".to_string(), Why::CouldNotRun { said: "it is not an executable file".to_string() }),
        ("the agent wants you signed in before it lists its models".to_string(), Why::SignIn),
        ("it would not make a session: Authentication required".to_string(), Why::Refused { said: "Authentication required".to_string() }),
        ("it would not start: unknown method".to_string(), Why::Refused { said: "unknown method".to_string() }),
        ("the agent ended (exit code 1) before it listed its models: npm ERR! 404".to_string(), Why::Ended { said: Some("npm ERR! 404".to_string()) }),
        ("the agent ended before it listed its models".to_string(), Why::Ended { said: None }),
        ("it ended with code 3: second line".to_string(), Why::Ended { said: Some("second line".to_string()) }),
        ("it ended with code 7".to_string(), Why::Ended { said: None }),
        ("it was ended before it printed the models".to_string(), Why::Ended { said: None }),
        ("it listed no model that could be read".to_string(), Why::NoModels),
        ("the agent listed no model".to_string(), Why::NoModels),
        ("the agent's first answer lists no model".to_string(), Why::NoModels),
        ("it printed more than 4 MiB".to_string(), Why::Other { said: "it printed more than 4 MiB".to_string() }),
        ("the read was stopped".to_string(), Why::Other { said: "the read was stopped".to_string() }),
    ];
    for (raw, expected) in table {
        assert_eq!(why(&raw), expected, "{raw}");
    }
    // An adapter that is not here yet is told by the name it has in the window: the line of another agent's is no word of this read.
    assert_eq!(Why::of(&not_here_yet("Claude Code"), "Codex", LIMIT), Why::Other { said: not_here_yet("Claude Code") });
    // The limit of the read is the one it was given, not the number that a line says in the units of `elapsed::span`.
    assert_eq!(Why::of("it did not answer in 1m", "omp", Duration::from_secs(60)), Why::TimedOut { secs: 60 });
}

#[test]
fn a_reason_is_told_in_one_plain_line_with_the_name_of_the_agent_and_never_the_old_vague_one() {
    let reasons = [
        Why::TimedOut { secs: 30 },
        Why::NotFetched,
        Why::NotFound,
        Why::CouldNotRun { said: "it is not an executable file".to_string() },
        Why::SignIn,
        Why::Refused { said: "Authentication required".to_string() },
        Why::Ended { said: None },
        Why::Ended { said: Some("npm ERR! 404".to_string()) },
        Why::NoModels,
        Why::Other { said: "it printed more than 4 MiB".to_string() },
    ];
    for reason in &reasons {
        let words = reason.words("Codex");
        assert!(words.contains("Codex"), "the line is about the agent: {words}");
        assert!(!words.contains('\n') && words.chars().count() < 160, "one short line: {words}");
        // MENDED (the owner's A1196: the sentence of a tab with no way to ask changed): the guard keeps its meaning, a read that failed says why and is never the sentence of a tab that has no way to ask, but
        // it no longer writes the sentence out, a word being a pin of LOOK.
        #[cfg(feature = "gui")]
        assert_ne!(words, crate::chat_ui::agent_tabs::no_list_words(), "a read that failed says why, not that there is no list");
    }
    // What the line carries, and not how it is worded (a word is a pin of look): the limit that was given, and what the agent itself said.
    assert!(Why::TimedOut { secs: 30 }.words("Codex").contains("30"));
    assert!(Why::Refused { said: "Authentication required".to_string() }.words("Codex").contains("Authentication required"));
    assert!(Why::Ended { said: Some("npm ERR! 404".to_string()) }.words("Codex").contains("npm ERR! 404"));
    assert!(!Why::Ended { said: None }.words("Codex").contains(':'), "no empty tail after a colon");
}

#[test]
fn what_the_agent_said_is_cut_to_one_line_and_never_turns_the_text_round() {
    let long = "x ".repeat(300);
    let raw = format!("it would not make a session: first line {long}\nsecond line\nthird line");
    let Why::Refused { said } = why(&raw) else { panic!("a refusal") };
    assert!(said.starts_with("first line"), "{said}");
    assert!(!said.contains("second line") && !said.contains('\n'), "the first line only: {said}");
    assert!(said.chars().count() <= 120, "cut: {}", said.chars().count());
    // A letter that turns the text round (a right-to-left override) is not kept: the line of a window is never made to read backwards.
    let Why::Refused { said } = why("it would not make a session: safe \u{202e}evil") else { panic!("a refusal") };
    assert!(!said.contains('\u{202e}'), "{said:?}");
}

#[test]
fn the_line_of_the_log_has_the_key_the_seconds_and_the_kind_and_no_secret() {
    let line = log_line("codex", 31, 1, &Why::TimedOut { secs: 30 });
    assert_eq!(line, "models of codex: read failed after 31 s (try 1): timed out");
    assert_eq!(log_line("claude", 0, 2, &Why::NotFetched), "models of claude: read failed after 0 s (try 2): adapter not fetched yet");
    // What the agent said goes in as one cut line, and what looks like a path, an address, a key or a quotation does not go in at all.
    let said = "token sk-abcdefghijklmnopqrstuvwxyz0123456789 in /Users/someone/.codex/auth.json or \"secret words\" at user@example.com";
    let line = log_line("codex", 2, 1, &Why::Refused { said: said.to_string() });
    assert!(line.starts_with("models of codex: read failed after 2 s (try 1): refused: token"), "{line}");
    for private in ["sk-abcdef", "/Users", "auth.json", "secret words", "example.com"] {
        assert!(!line.contains(private), "{private} is not for the log: {line}");
    }
    assert!(!line.contains('\n'), "one line: {line}");
}

#[test]
fn a_read_that_gave_no_list_keeps_why_and_says_it_once_in_the_log() {
    let _ = logged();
    // The card's own program is not in the places that are looked for.
    let spec = card_of("probe-why-missing", ModelList::Command { argv: &["models"], parse: Parse::Slugs });
    let job = ask(spec, "Missing", "", None, Vec::new()).expect("a job");
    job.run();
    let kept = failure("probe-why-missing").expect("a read that failed has its reason");
    assert_eq!(kept.why, Why::NotFound);
    assert_eq!((kept.tries, kept.raw.contains("not found")), (1, true));
    assert_eq!(failed("probe-why-missing"), Some(kept.raw.clone()), "the line that the place said stays what it was");
    let lines = logged();
    assert_eq!(lines.len(), 1, "one line for one failed read: {lines:?}");
    assert!(lines[0].starts_with("models of probe-why-missing: read failed after ") && lines[0].ends_with("(try 1): program not found"), "{}", lines[0]);
    assert!(failure("probe-why-nothing-asked").is_none() && logged().is_empty());
}

#[cfg(unix)]
mod running {
    use super::*;
    use crate::testkit::scratch::Scratch;

    fn script(dir: &Path, name: &str, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn a_program_that_ends_with_an_error_and_one_that_is_too_slow_are_told_apart() {
        let _ = logged();
        let scratch = Scratch::new("probe-why-run");
        let dir = scratch.create();
        // The card of the test is omp's with another key, so the program that its command runs is omp's.
        script(dir, "omp", "echo 'the account is not signed in' >&2\nexit 3");
        let spec = card_of("probe-why-ended", ModelList::Command { argv: &["models"], parse: Parse::Slugs });
        ask(spec, "OpenCode", "", None, vec![dir.to_path_buf()]).expect("a job").run();
        let kept = failure("probe-why-ended").expect("it failed");
        assert_eq!(kept.why, Why::Ended { said: Some("the account is not signed in".to_string()) });
        assert!(kept.why.words("OpenCode").contains("the account is not signed in"), "the last line the program wrote is in the words");

        // A program that is slower than the limit is a time out and says the limit it was given.
        let plan = Plan::Command { program: "opencode", argv: &["models"], parse: Parse::Slugs, within: Duration::from_secs(1) };
        script(dir, "opencode", "sleep 30");
        let raw = read_in(&plan, "OpenCode", &[dir.to_path_buf()], None).expect_err("too slow");
        assert_eq!(Why::of(&raw, "OpenCode", plan.within()), Why::TimedOut { secs: 1 });
        assert!(Why::of(&raw, "OpenCode", plan.within()).words("OpenCode").contains('1'), "the limit that it was given is in the words");
    }
}
