//! The Thread's states, the Welcome, the controls that every page shares, the notifications, the updates and the words of an error in the language of
//! the window (the last slice of the language layer): a text is the words of the window and keeps its English as its key, and what the engine, a
//! script, the config and the shell know a text by does not follow the language. With Russian forced the tests read the real `i18n/ru.tsv`, so the
//! rows they name are the ones that are in it (the limits, the count of processes, the count of the working agents, the sentence of a start that
//! was given up on, and the note of a press that could not be carried out).

use super::*;
use crate::i18n::{self, Lang};
use crate::words_running::{AGENTS_WORKING, PROCESSES};
use crate::words_test::{Literal, is_test_file, literals, root, without_test_items};

#[test]
fn with_english_every_text_of_the_states_is_what_its_code_wrote() {
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(words::limit(LimitKind::Rate, Some("2h")), "Rate limit reached. Try again in 2h");
    assert_eq!(words::limit(LimitKind::Rate, None), "Rate limit reached. Try again later");
    assert_eq!(words::limit(LimitKind::Plan, None), "Plan limit reached. Check your plan");
    assert_eq!(words::failed_times(1), "Failed once");
    assert_eq!(words::failed_times(3), "Failed 3 times");
    assert_eq!(did_not_start_line("Codex"), "Codex did not start in time");
    assert_eq!(did_not_start_line("  "), "The agent did not start in time");
    assert_eq!((PROCESSES.count(1), PROCESSES.count(3)), ("1 process".to_string(), "3 processes".to_string()));
    assert_eq!(PROCESSES.did_not_stop("not allowed"), "It did not stop: not allowed");
    assert_eq!(PROCESSES.did_not_stop(""), "It did not stop");
    assert_eq!(AGENTS_WORKING.count(2), "2 working");
}

#[test]
fn a_counted_noun_of_the_states_has_the_three_forms_of_russian_and_the_two_that_english_always_had() {
    for (count, words) in [(0, "0 processes"), (1, "1 process"), (2, "2 processes"), (21, "21 processes")] {
        assert_eq!(PROCESSES.count(count), words);
    }

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (count, words) in [
        (1, "1 процесс"),
        (2, "2 процесса"),
        (4, "4 процесса"),
        (5, "5 процессов"),
        (11, "11 процессов"),
        (21, "21 процесс"),
        (22, "22 процесса"),
        (25, "25 процессов"),
    ] {
        assert_eq!(PROCESSES.count(count), words);
    }
    // Mended to the new fact: `Failed once` and the counted `Failed {n} time` have their rows now. Once has its own words, and the number stays in
    // the rest, in the form that it asks for (a count of 21 is the form of 1).
    for (times, said) in [
        (1, "Не удалось один раз"),
        (2, "Не удалось 2 раза"),
        (4, "Не удалось 4 раза"),
        (5, "Не удалось 5 раз"),
        (11, "Не удалось 11 раз"),
        (21, "Не удалось 21 раз"),
        (22, "Не удалось 22 раза"),
    ] {
        assert_eq!(words::failed_times(times), said);
    }
}

/// The word that ends a line of the loading count: what it counts.
fn counted_noun(line: &str) -> &str {
    line.rsplit(' ').next().unwrap_or(line)
}

#[test]
fn the_count_of_the_rows_that_arrive_names_what_it_counts_in_the_form_its_number_takes() {
    // English has two forms and the count stands by the total where there is one; a count that ends in a number is the bare one that named nothing.
    for (loaded, total) in [(1, None), (240, None), (1, Some(1)), (1, Some(2)), (1_250, Some(10_000))] {
        let line = loading_words(None, loaded, total);
        assert!(!line.ends_with(|ch: char| ch.is_ascii_digit()), "a count names what it counts: {line}");
    }
    assert_ne!(counted_noun(&loading_words(None, 1, None)), counted_noun(&loading_words(None, 2, None)));
    assert_eq!(counted_noun(&loading_words(None, 2, None)), counted_noun(&loading_words(None, 240, None)));
    assert_eq!(counted_noun(&loading_words(None, 1, Some(1))), counted_noun(&loading_words(None, 1, None)));
    assert_eq!(counted_noun(&loading_words(None, 1, Some(2))), counted_noun(&loading_words(None, 2, None)), "the total decides the form of what is counted");

    // Russian has three, by the last digits of the number it stands by (1 and 21; 2 to 4 and 22; 5 to 20 and 25), and writes the digits of a count its own way.
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let noun = |loaded: usize, total: Option<u64>| counted_noun(&loading_words(None, loaded, total)).to_string();
    assert_eq!(noun(1, None), noun(21, None));
    assert_eq!(noun(2, None), noun(22, None));
    assert_eq!(noun(5, None), noun(11, None));
    assert_eq!(noun(5, None), noun(25, None));
    assert!(noun(1, None) != noun(2, None) && noun(2, None) != noun(5, None) && noun(1, None) != noun(5, None), "three forms");
    assert_eq!(noun(1, Some(21)), noun(21, Some(21)), "the total decides, as the hole of the count is the total");
    assert_ne!(noun(1, Some(21)), noun(1, Some(25)));
    for (loaded, total) in [(1, None), (240, None), (1, Some(21)), (1_250, Some(10_000))] {
        let line = loading_words(None, loaded, total);
        assert!(!line.ends_with(|ch: char| ch.is_ascii_digit()), "a count names what it counts: {line}");
        assert!(line.contains(&crate::diff::thousands(loaded)), "the number is written as the language writes it: {line}");
    }
}

#[test]
fn a_sentence_with_a_hole_is_the_whole_sentence_of_the_table_with_the_name_put_in() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(PROCESSES.did_not_stop("нет прав"), "Процесс не остановился: нет прав");
    assert_eq!(PROCESSES.did_not_stop(""), "Процесс не остановился", "a reason of nothing leaves no colon hanging");
    assert_eq!(AGENTS_WORKING.count(3), "3 в работе");
    // Two whole sentences joined by a full stop, each with the words of its row: the one with a hole, and the ones that are a text kept in a const.
    assert_eq!(words::limit(LimitKind::Rate, Some("2h")), "Достигнут лимит запросов. Повторите через 2h");
    assert_eq!(words::limit(LimitKind::Rate, None), "Достигнут лимит запросов. Повторите позже");
    assert_eq!(words::limit(LimitKind::Plan, None), "Достигнут лимит тарифа. Проверьте тариф");
}

#[test]
fn the_name_of_the_agent_stands_in_the_place_of_the_words_for_the_agent_that_a_sentence_of_the_table_begins_with() {
    assert_eq!(with_agent("Codex", words::DID_NOT_START), "Codex did not start in time");
    assert_eq!(with_agent("Codex", "A sentence that is not about the agent"), "A sentence that is not about the agent", "left as it is, and not made up");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(did_not_start_line("  "), "Агент не запустился вовремя", "no name, the words of the table");
    assert_eq!(did_not_start_line("Codex"), "Codex не запустился вовремя", "the name takes the place of the words for the agent");
    assert_eq!(did_not_start_line(" Claude Code "), "Claude Code не запустился вовремя");
    // The line of a failure that the engine gave up on, as the card of a Thread that did not open reads it back: the words of the table, with the name put in. The
    // words are the engine's own and stay as it wrote them in every language.
    assert_eq!(reason_line("Codex", "`npx` did not start the agent in 2m"), "Codex не запустился вовремя");
    assert_eq!(reason_line("", "`npx` did not start the agent in 2m"), "Агент не запустился вовремя");
    assert_eq!(ended::ended_line("Codex", None, ended::Why::TimedOut), "Codex не запустился вовремя");
}

/// The title of the card of a Thread that did not open, whatever the window speaks: it begins with the agent's name where the name is known and with the table's words for the agent where it is not.
fn the_title_names_the_agent_as_far_as_it_is_known() {
    for who in ["Codex", "Claude Code", " omp "] {
        let title = did_not_open_line(who);
        assert!(title.starts_with(who.trim()) && !title.contains(tr!("The agent")), "the agent's name is in the place of the words for the agent: {title}");
    }
    assert_eq!(did_not_open_line("  "), tr!(words::DID_NOT_OPEN), "no name, the words of the table");
}

#[test]
fn the_title_of_a_thread_that_did_not_open_names_the_agent_in_either_language() {
    the_title_names_the_agent_as_far_as_it_is_known();
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    the_title_names_the_agent_as_far_as_it_is_known();
}

#[test]
fn a_note_of_a_press_that_could_not_be_carried_out_is_known_by_its_key_and_by_the_words_of_the_table() {
    for note in [NOT_SENT_NOT_OPEN, ended::NOT_RESUMED_BUSY, ended::NOT_RESUMED_RECONNECTING, ended::NOT_RESUMED_UNKNOWN] {
        assert!(is_refusal(note), "{note}");
    }
    assert!(!is_refusal("the agent ended (exit code 1)"), "a note of the engine is no note of the window");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let said = tr!(NOT_SENT_NOT_OPEN);
    // Mended to the new fact: the glossary of the Russian window says Тред for Thread.
    assert_eq!(said, "Тред не открыт: нажмите «Повторить» выше.");
    assert!(is_refusal(said), "what a Russian window says of the press");
    assert!(is_refusal(NOT_SENT_NOT_OPEN), "and the English text of a place that has not asked the table yet");
    assert!(!is_refusal("Тред не открыт"), "a note that is neither");
}

/// The sources of this slice, as a path from the root of the crate: the Thread's states and the words of an error that it has, the first screen, the
/// controls that the pages share, the notifications, the check for updates, and the words of what runs.
// MENDED to the new fact (the crate cut, item 2): `src/motion_flags.rs` is of the slice, since the flags of motion, and the names of the variables that they read, went there from `widgets.rs`;
// the words of the dead ends and of an error went from `src/chat_states/` to `src/thread_states/`, and the probe names of the band of a dead end to `chat_states/band.rs`.
// MENDED to the new fact (the first run is three steps): the foot of the steps, with the names of their buttons, is `src/welcome_ui/steps.rs`, which is of the slice now.
const AREA: [&str; 25] = [
    "src/chat_states.rs",
    "src/chat_states/band.rs",
    "core/src/thread_states.rs",
    "core/src/thread_states/ended.rs",
    "core/src/thread_states/errors_form.rs",
    "core/src/chrome_buttons.rs",
    "src/controls.rs",
    "src/controls/limits_card.rs",
    "core/src/io_words.rs",
    "core/src/motion_flags.rs",
    "src/notify.rs",
    "src/notify/tone.rs",
    "core/src/plugin_toast.rs",
    "src/reason.rs",
    "core/src/schedule_words.rs",
    "core/src/update_check/follow.rs",
    "core/src/welcome.rs",
    "core/src/welcome/folders.rs",
    "core/src/welcome/plan.rs",
    "core/src/welcome/stand.rs",
    "src/welcome_ui.rs",
    "src/welcome_ui/folders_page.rs",
    "src/welcome_ui/steps.rs",
    "src/widgets.rs",
    "src/words_running.rs",
];

/// A non-test source of the slice, with its name and its literals (the `#[cfg(test)]` items blanked).
fn sources() -> Vec<(String, Vec<Literal>)> {
    AREA.iter()
        .map(|name| {
            assert!(!is_test_file(name), "{name} is a test file");
            let source = std::fs::read_to_string(root().join(name)).unwrap_or_else(|why| panic!("{name}: {}", crate::io_words::why(&why)));
            (name.to_string(), literals(&without_test_items(&source)))
        })
        .collect()
}

/// A text that is a name for a machine and no word for a person: a probe's name, a variable of the environment, a word that a file or the engine
/// keeps, a word of a command line.
fn is_a_name_for_a_machine(text: &str) -> bool {
    let one_word = !text.contains(' ');
    let made_of = |ok: fn(char) -> bool| text.chars().all(ok);
    text.starts_with("CURSIO_")
        || text.starts_with("--")
        || (one_word && text.contains('-') && made_of(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-'))
        || (one_word && text.contains('_') && made_of(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_'))
        || (one_word && text.contains('_') && made_of(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_'))
}

#[test]
fn no_probe_name_variable_of_the_environment_or_word_of_the_engine_is_put_behind_the_language() {
    let sources = sources();
    assert_eq!(sources.len(), AREA.len());
    for (file, lits) in &sources {
        for lit in lits.iter().filter(|lit| lit.wrapped.is_some()) {
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }

    // What this guards is where the lint looks for it, and none of it is wrapped (a move of the code fails here and does not pass for nothing): the
    // probe names of the cards, the variables that the window reads, the words that a file or the engine keeps and the lines that a window on
    // another computer reads (`cursio hooks look`).
    for (file, name) in [
        ("src/chat_states.rs", "chat-state-retry"),
        ("src/chat_states.rs", "chat-state-fork"),
        ("src/chat_states.rs", "chat-state-details"),
        ("src/chat_states/band.rs", "chat-ended-resume"),
        ("src/chat_states/band.rs", "chat-ended-terminal"),
        ("core/src/chrome_buttons.rs", "CURSIO_SCRIPT"),
        ("core/src/chrome_buttons.rs", "CURSIO_CHROME"),
        ("core/src/chrome_buttons.rs", "side-eye"),
        ("core/src/chrome_buttons.rs", "pane-close"),
        ("src/notify.rs", "CURSIO_NOTIFY_LOG"),
        ("core/src/motion_flags.rs", "CURSIO_MOTION"),
        ("core/src/motion_flags.rs", "CURSIO_GOLDEN"),
        ("src/welcome_ui.rs", "welcome-switch"),
        ("src/welcome_ui/steps.rs", "welcome-folders-start"),
        ("src/welcome_ui/steps.rs", "welcome-review-open"),
        ("core/src/thread_states.rs", "Parse error"),
        ("core/src/thread_states.rs", "unknown session"),
        ("core/src/thread_states/ended.rs", "no session: session not found"),
        ("core/src/thread_states/errors_form.rs", "request id"),
        ("core/src/welcome.rs", "some {have} {all}"),
        ("core/src/io_words.rs", "stream did not contain valid UTF-8"),
    ] {
        let (_, lits) = sources.iter().find(|(source, _)| source == file).expect("a file of the slice");
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text == name).collect();
        assert!(!places.is_empty(), "{name:?} is no longer in {file}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} of {file} is behind the language");
    }
}
