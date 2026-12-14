//! What a sight of the tab of an update means, what the second reading of the version came to, the words that go with each, and which lines are
//! plain enough to run with Return (`follow.rs`). Pure: no window, no tab, no program.

use super::follow::{self, Ending, Front, Seen, Stage, Status};

const SHELL: Seen = Seen::Front(Front::Shell);
const PROGRAM: Seen = Seen::Front(Front::Program);

/// The stage after each sight in turn, from a line that was just typed.
fn walk(sights: &[Seen]) -> Vec<Stage> {
    let mut stage = Stage::Typed;
    sights
        .iter()
        .map(|seen| {
            stage = stage.clone().after(*seen);
            stage.clone()
        })
        .collect()
}

#[test]
fn a_shell_at_its_prompt_is_not_an_end_until_a_program_of_the_line_was_seen_and_then_it_is() {
    // The tab's shell is still starting (the first sight is only the shell), the program is in front, and the shell is back: the version is read.
    assert_eq!(walk(&[SHELL, SHELL, PROGRAM, PROGRAM, SHELL]), [Stage::Typed, Stage::Typed, Stage::Running, Stage::Running, Stage::Reading]);
    // The line that waits for Return is a shell at its prompt for as long as the person takes: it is not an end.
    assert_eq!(walk(&[SHELL; 5]), vec![Stage::Typed; 5]);
}

#[test]
fn the_shells_own_word_that_its_command_is_over_ends_a_line_that_failed_before_any_program_was_seen() {
    // A line that fails at once (no network, no such program) is over before the server's look at the front could see it.
    assert_eq!(walk(&[SHELL, Seen::Command]), [Stage::Typed, Stage::Reading]);
    assert_eq!(walk(&[PROGRAM, Seen::Command]), [Stage::Running, Stage::Reading]);
}

#[test]
fn the_end_of_the_pane_is_an_end_after_the_line_ran_and_a_closed_tab_before() {
    assert_eq!(walk(&[PROGRAM, Seen::Ended]), [Stage::Running, Stage::Reading]);
    // The shell ended before the line was run: nothing ran, and the tab is gone.
    assert_eq!(walk(&[Seen::Ended]), [Stage::Over(Ending::Closed)]);
}

#[test]
fn a_stage_that_is_being_read_or_is_over_stays_whatever_is_seen_after() {
    let endings = [
        Ending::Took { now: "2.1.9".into() },
        Ending::DidNotTake { still: "2.1.2".into() },
        Ending::Unread { why: "it did not answer".into() },
        Ending::NotEnded,
        Ending::Closed,
    ];
    for seen in [SHELL, PROGRAM, Seen::Command, Seen::Ended] {
        assert_eq!(Stage::Reading.after(seen), Stage::Reading, "the version is being read, then {seen:?}");
        for ending in &endings {
            assert_eq!(Stage::Over(ending.clone()).after(seen), Stage::Over(ending.clone()), "{ending:?} then {seen:?}");
        }
    }
}

#[test]
fn what_runs_in_front_is_a_shell_by_the_name_the_tab_uses_and_anything_else_is_a_program() {
    for name in ["zsh", "-zsh", "bash", "fish", "sh"] {
        assert_eq!(Front::of(name), Front::Shell, "{name}");
    }
    for name in ["claude", "node", "npm", "codex", "curl", "brew"] {
        assert_eq!(Front::of(name), Front::Program, "{name}");
    }
}

/// The second reading of the version against the version the row showed: the whole table.
#[test]
fn a_version_that_is_another_one_took_the_same_one_did_not_take_and_a_failed_reading_is_told_with_its_reason() {
    let read = |text: &str| Ok::<String, String>(text.to_string());
    assert_eq!(follow::ending(Some("2.1.3"), read("2.1.9")), Ending::Took { now: "2.1.9".into() });
    assert_eq!(follow::ending(Some("2.1.3"), read("2.1.3")), Ending::DidNotTake { still: "2.1.3".into() });
    // Whichever way it moved, it is another version: the row says what the agent is on now.
    assert_eq!(follow::ending(Some("2.1.9"), read("2.1.3")), Ending::Took { now: "2.1.3".into() });
    assert_eq!(follow::ending(Some("0.1.0-alpha.2"), read("0.1.0-alpha.3")), Ending::Took { now: "0.1.0-alpha.3".into() });
    // A row that did not know its version never claims that the line did not take.
    assert_eq!(follow::ending(None, read("2.1.3")), Ending::Took { now: "2.1.3".into() });
    assert_eq!(follow::ending(Some("2.1.3"), Err("it did not answer".into())), Ending::Unread { why: "it did not answer".into() });
    assert_eq!(follow::ending(None, Err("no such file or directory".into())), Ending::Unread { why: "no such file or directory".into() });
}

#[test]
fn the_row_says_what_goes_on_in_the_words_of_the_window_and_has_its_button_back_when_nothing_runs() {
    let rows: [(Stage, Option<&str>, bool); 9] = [
        (Stage::Typed, None, true),
        (Stage::Running, Some("Updating\u{2026}"), false),
        (Stage::Reading, Some("Updating\u{2026}"), false),
        (Stage::Over(Ending::Took { now: "2.1.9".into() }), Some("Now on 2.1.9"), false),
        (Stage::Over(Ending::DidNotTake { still: "2.1.3".into() }), Some("Still on 2.1.3: it did not take"), true),
        (Stage::Over(Ending::Unread { why: "it did not answer".into() }), Some("The version could not be read: it did not answer"), true),
        (Stage::Over(Ending::Unread { why: "no such file or directory".into() }), Some("The version could not be read: no such file or directory"), true),
        (Stage::Over(Ending::NotEnded), Some("Update did not end: look at the tab"), true),
        (Stage::Over(Ending::Closed), Some("The tab was closed"), true),
    ];
    for (stage, sentence, button) in rows {
        assert_eq!(stage.sentence().as_deref(), sentence, "{stage:?}");
        assert_eq!(stage.has_button(), button, "{stage:?}: a line that runs is not run a second time by a second press");
        assert_eq!(stage.status() == Some(Status::Going), matches!(stage, Stage::Running | Stage::Reading), "{stage:?}");
        assert_eq!(stage.is_over(), matches!(stage, Stage::Over(_)), "{stage:?}");
    }
}

#[test]
fn the_sentences_are_plain_words_with_no_exclamation_no_emoji_and_no_full_stop() {
    let said = [
        follow::UPDATING.to_string(),
        follow::NOT_ENDED.to_string(),
        follow::CLOSED.to_string(),
        follow::NOT_RUN.to_string(),
        follow::now_on("2.1.9"),
        follow::still_on("2.1.3"),
        follow::could_not_read("it did not answer"),
    ];
    for sentence in &said {
        assert!(!sentence.contains('!') && !sentence.contains("..."), "{sentence}");
        assert!(sentence.chars().all(|sign| sign.is_ascii() || sign == '\u{2026}'), "{sentence}: nothing but letters and the ellipsis");
        assert!(!sentence.ends_with('.') && !sentence.ends_with(' '), "{sentence}");
        assert!(sentence.chars().next().is_some_and(char::is_uppercase), "{sentence}: a sentence begins with a capital");
    }
    // The three that carry a version or a reason carry it whole.
    assert_eq!(follow::now_on("0.1.0-alpha.3"), "Now on 0.1.0-alpha.3");
    assert_eq!(follow::still_on("0.164.0"), "Still on 0.164.0: it did not take");
    assert_eq!(follow::could_not_read("it printed no version"), "The version could not be read: it printed no version");
}

#[test]
fn a_tab_is_waited_in_for_ten_minutes_at_the_most_each_time() {
    assert_eq!(follow::BOUND.as_secs(), 600);
}

/// The lines that Return may follow: plain words, as the cards that have a line say them. Mended to the new fact (2026-11-21): the sentence said "the six agents", and Grok, Droid, Hermes Agent,
/// Devin CLI and Antigravity have a line each since; Gemini CLI and dsh have the line of their npm package since 2026-12-02 (`npm install -g @scope/name`, plain words as well).
#[test]
fn the_update_line_of_each_card_that_has_one_is_plain_enough_to_run_with_return() {
    for vendor in crate::vendors::VendorId::ALL {
        let spec = vendor.spec();
        if let Some(line) = spec.update_line {
            assert!(follow::is_plain(line), "{}: {line:?} is a card's update line and is plain words", spec.key);
        }
    }
    for line in ["claude update", "codex update", "omp update", "pi update --self", "cursor-agent update", "opencode upgrade", "npm i -g @openai/codex@latest", "brew upgrade --cask claude-code"] {
        assert!(follow::is_plain(line), "{line}");
    }
}

/// What a shell takes for more than a word makes a line no line to run unseen: each of these is typed and Return stays the person's.
#[test]
fn a_line_with_a_sign_that_a_shell_takes_for_more_than_a_word_is_never_run_for_the_person() {
    let hostile = [
        "claude update; rm -rf ~",
        "claude update;rm x",
        "claude update && echo done",
        "claude update || true",
        "claude update | sh",
        "claude update & disown",
        "claude update > /tmp/out",
        "claude update < /dev/null",
        "claude update $(whoami)",
        "claude update $HOME",
        "claude update ${HOME}",
        "claude update `id`",
        "claude update 'x'",
        "claude update \"x\"",
        "claude update \\ x",
        "claude update (x)",
        "claude update {a,b}",
        "claude update [a]",
        "claude update *",
        "claude update ?",
        "claude update !!",
        "claude update #x",
        "claude update ~",
        "~/bin/claude update",
        "claude update =ls",
        "claude update\nrm x",
        "claude update\rrm x",
        "claude\tupdate",
        "claude  update",
        " claude update",
        "claude update ",
        "claude update\u{0}",
        "claude update \u{202e}x",
        "cl\u{e4}ude update",
        "FOO=1 claude update",
        "=claude update",
        "-claude update",
        ".claude update",
        "/usr/bin/claude update",
        "./claude update",
        "%1",
        ":",
        "",
        " ",
    ];
    for line in hostile {
        assert!(!follow::is_plain(line), "{line:?} is run with Return");
    }
    let long = format!("claude {}", "a".repeat(300));
    assert!(!follow::is_plain(&long), "a line of 300 signs is not a plain one");
}
