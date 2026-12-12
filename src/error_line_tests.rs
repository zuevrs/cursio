//! The line that an agent's failure is told as (`error_line`, b781): whatever the agent wrote, ONE plain line. One test for each class of what an
//! agent may write, as `src/error_words_tests.rs` has one for each place that tells of a failure of the disk. The places that take the line (the
//! engine's footer and the message of a pane, omp's own mode) are `acp::tests::failure_line`.

use crate::error_line::{MOST, SAYS_NOTHING, plain, without_table_tail};
use crate::testkit::hostile;
use crate::wire::{AgentState, is_turning, is_unseen, tidy_said};

/// The marks that the agent's words may carry and that an eye does not read: the nine that turn a line round, the five that show nothing, and the
/// byte order mark that is no longer at the start of a file.
fn marks() -> Vec<char> {
    let mut all: Vec<char> = ('\u{202a}'..='\u{202e}').chain('\u{2066}'..='\u{2069}').chain('\u{200b}'..='\u{200f}').collect();
    all.push('\u{feff}');
    all
}

#[test]
fn a_line_break_or_a_tab_inside_the_words_is_one_space() {
    for (said, line) in [
        ("Request failed\nthe model is overloaded", "Request failed the model is overloaded"),
        ("Request failed\r\nthe model is overloaded", "Request failed the model is overloaded"),
        ("Request failed:\tthe model is overloaded", "Request failed: the model is overloaded"),
        ("Request failed\n\n\n\tthe model is overloaded\n", "Request failed the model is overloaded"),
        ("one\u{2028}two\u{2029}three\u{85}four", "one two three four"),
        ("  padded \n", "padded"),
    ] {
        assert_eq!(plain(said), line, "{said:?}");
    }
}

#[test]
fn an_escape_sequence_in_the_words_is_gone_whole_and_leaves_none_of_its_letters() {
    // A command that fails in colour, a word that a terminal makes a link of and a title that is set: what stays is the words, and not the `[31m` of a colour.
    for (said, line) in [
        ("\u{1b}[31mRequest failed\u{1b}[0m", "Request failed"),
        ("\u{1b}[1;38;5;196mRate limit\u{1b}[39m: retry in 20s", "Rate limit: retry in 20s"),
        ("failed \u{1b}]8;;https://example.com/x\u{7}the link\u{1b}]8;;\u{7} twice", "failed the link twice"),
        ("\u{1b}]0;title\u{1b}\\Request failed", "Request failed"),
        ("\u{9b}31mRequest failed\u{9b}0m", "Request failed"),
        ("Request \u{1b}[Kfailed\u{1b}(B", "Request failed"),
        ("Request failed\u{1b}", "Request failed"),
    ] {
        assert_eq!(plain(said), line, "{said:?}");
    }
    assert_eq!(plain("\u{1b}[31m\u{1b}[0m"), SAYS_NOTHING, "an error that is only a colour says what an error with no words says");
}

#[test]
fn a_mark_that_turns_the_line_round_is_gone_at_the_start_and_at_the_end() {
    assert_eq!(plain("\u{200f}Request failed"), "Request failed");
    assert_eq!(plain("Request failed\u{202e}"), "Request failed");
    assert_eq!(plain("\u{202e}\u{200f}Request\u{2066} failed\u{2069}\u{200e}"), "Request failed");
}

#[test]
fn every_mark_of_the_list_is_gone_wherever_it_stands_and_leaves_no_space_in_its_place() {
    for mark in marks() {
        assert_eq!(plain(&format!("{mark}Re{mark}quest{mark} failed{mark}")), "Request failed", "U+{:04X}", u32::from(mark));
    }
}

#[test]
fn an_error_that_is_only_marks_or_only_space_says_what_an_error_with_no_words_says() {
    assert_eq!(SAYS_NOTHING, "it failed");
    let all: String = marks().into_iter().collect();
    for said in ["".to_string(), " ".into(), "\n".into(), "\t \n".into(), "\u{200f}".into(), all.clone(), format!(" {all}\n{all}\t")] {
        assert_eq!(plain(&said), SAYS_NOTHING, "{said:?}");
    }
}

#[test]
fn a_line_of_five_thousand_characters_is_cut_between_whole_clusters_and_ends_with_an_ellipsis() {
    let said = plain(&"x".repeat(5_000));
    assert_eq!(said, format!("{}\u{2026}", "x".repeat(MOST - 1)), "{} characters", said.chars().count());
    // A flag, a family of emoji, a letter with its accent and a key cap that stand over the cut: none is torn. What the line holds is what is left
    // when the marks that show nothing are taken out (the family's joiners are among them), and the cut is at a whole cluster of that.
    hostile::each_cluster_at_the_cut(MOST - 1, "tail", |what, line, kept| {
        let said = plain(line);
        let seen: String = line.chars().filter(|ch| !marks().contains(ch)).collect();
        hostile::assert_cut_whole(&seen, MOST, &said);
        assert_eq!(said.ends_with('\u{2026}'), seen.chars().count() > MOST, "{what}: the ellipsis stands where the line was cut");
        if seen == line {
            assert_eq!(said, format!("{kept}\u{2026}"), "{what} at the cut");
        }
    });
}

#[test]
fn a_sentence_of_the_owner_s_own_language_stays_whole() {
    // A Cyrillic sentence, one with a letter and its accent in two parts, and one that ends in a combining mark.
    for said in ["Не удалось получить ответ: превышен лимит запросов", "Ошибка: нет доступа к ве\u{301}рсии модели", "Сбой запроса\u{301}"] {
        assert_eq!(plain(said), said);
    }
}

#[test]
fn words_that_have_nothing_to_mend_are_the_same_words_and_a_second_pass_changes_nothing() {
    for said in ["Connection reset by peer (ECONNRESET)", "429 Too Many Requests: retry after 20s", "claude: \"quoted\" and 'single' <tag> & more"] {
        assert_eq!(plain(said), said);
        assert_eq!(plain(&plain(said)), plain(said));
    }
}

#[test]
fn the_hostile_texts_come_out_as_one_line_without_marks_within_the_bound_and_a_second_pass_changes_nothing() {
    for (name, text) in hostile::texts() {
        let said = plain(&text);
        assert!(!said.is_empty(), "{name}");
        assert!(!said.chars().any(|ch| ch.is_control() || (ch.is_whitespace() && ch != ' ') || is_turning(ch) || is_unseen(ch)), "{name}: {said:?}");
        assert!(said.chars().count() <= MOST, "{name}");
        assert_eq!(plain(&said), said, "{name}: a second pass");
    }
}

#[test]
fn the_status_of_a_pane_that_failed_is_kept_without_the_marks_that_show_nothing_and_what_is_not_a_failure_is_left_as_it_was() {
    assert_eq!(tidy_said(Some(AgentState::Error), "\u{200f}Request failed\u{200b}\n"), Some("Request failed".to_string()));
    assert_eq!(tidy_said(Some(AgentState::Error), "\u{200f}\u{200b}\n"), None, "a failure that says only marks says no message");
    // A question and a step are not an error's words: a joiner that holds two emoji together stays.
    let joined = "\u{1F469}\u{200d}\u{1F4BB} asks which file";
    assert_eq!(tidy_said(Some(AgentState::Waiting), joined), Some(joined.to_string()));
    assert_eq!(tidy_said(Some(AgentState::Working), joined), Some(joined.to_string()));
}

#[test]
fn the_status_of_a_pane_that_failed_is_kept_without_an_escape_sequence_whole_as_the_footer_of_a_thread_is() {
    // A hook in a terminal says its error as the engine of a Thread does, and the same words come out of both: a colour, a link and a code of the
    // eight-bit kind leave none of their letters in the line.
    for said in ["\u{1b}[31mRequest failed\u{1b}[0m", "failed \u{1b}]8;;https://example.com/x\u{7}the link\u{1b}]8;;\u{7} twice", "\u{9b}31mRequest failed\u{9b}0m"] {
        assert_eq!(tidy_said(Some(AgentState::Error), said), Some(plain(said)), "{said:?}");
    }
    assert_eq!(tidy_said(Some(AgentState::Error), "\u{1b}[31mRequest failed\u{1b}[0m"), Some("Request failed".to_string()));
    assert_eq!(tidy_said(Some(AgentState::Error), "\u{1b}[31m\u{1b}[0m"), None, "a failure that says only a colour says no message");
}

#[test]
fn a_table_that_an_agent_ran_into_the_end_of_its_sentence_is_taken_off_and_a_sentence_with_a_label_or_two_is_left_whole() {
    // Grok says what it asked for as a table under its sentence, and the lines of it became one line with the sentence.
    let said = "Internal error (API error (status 404 Not Found): invalid_request_error: The model x does not exist or you do not have access to it.\nModel: x\nAuth: ApiKey\nVersion: 1.0.106\nAvailable: x)";
    let line = "Internal error (API error (status 404 Not Found): invalid_request_error: The model x does not exist or you do not have access to it.)";
    assert_eq!(plain(said), line);
    assert_eq!(plain(line), line, "a second pass");
    assert_eq!(without_table_tail("It broke. Code: 12 Kind: bad Where: here"), "It broke.");
    // Two pairs are a sentence with its facts, and a text that is nothing but pairs has no sentence to keep.
    for kept in ["Failed. Path: /a Mode: rw", "Model: x Auth: ApiKey Version: 1.0", "Request failed: Reason: the file is gone", "{\"error\":{\"code\":404,\"message\":\"gone\"}}"] {
        assert_eq!(plain(kept), kept, "{kept:?}");
    }
}
