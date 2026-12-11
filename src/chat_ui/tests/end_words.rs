//! What an end of a turn says of how long the turn ran (b2035), as words. The drawing is in `window_tests/turn_end_lines.rs`.

use crate::chat_states;

#[test]
fn an_end_of_a_turn_says_after_how_long_the_turn_ran_and_says_nothing_where_the_time_is_not_known() {
    assert_eq!(chat_states::after_words(192).as_deref(), Some("after 3m 12s"));
    assert_eq!(chat_states::after_words(5).as_deref(), Some("after 5s"));
    assert_eq!(chat_states::after_words(0), None, "a turn told again from a history has no time of its own");
}

#[test]
fn the_stopped_line_puts_the_time_after_its_first_word_and_keeps_the_reason_and_the_words_of_a_command_that_goes_on() {
    use chat_states::stopped_line_words_after as stopped;
    // Mended to the new fact: the agent's `cancelled` is the person's own Stop, and its line says so; as a sentence it has the time at its end, where a state word has it after itself.
    assert_eq!(stopped("cancelled", 192), "You stopped this after 3m 12s");
    assert_eq!(stopped("stopped", 192), "Stopped after 3m 12s");
    assert_eq!(stopped("stopped: out of output tokens", 192), "Stopped after 3m 12s \u{b7} out of output tokens");
    assert_eq!(stopped(crate::chat::STOPPED_MAY_RUN, 192), "Stopped after 3m 12s, may still be running", "the agent's own words are kept whole, with the time after the first");
    assert_eq!(stopped("cancelled", 0), "You stopped this", "a turn with no known time says the words as it did");
    assert_eq!(stopped("cancelled", 0), chat_states::stopped_line_words("cancelled"));
    assert_eq!(chat_states::stopped_line_words("cancelled"), "You stopped this", "the words without a time are the same wherever they are read");
}

#[test]
fn a_stop_that_the_person_made_is_told_apart_from_a_stop_that_the_agent_made_for_its_own_reason() {
    use chat_states::{after_words, stopped_line_words as line, stopped_line_words_after as stopped};
    let yours = line("cancelled");
    let theirs = line("stopped: out of output tokens");
    assert_ne!(yours, theirs, "a turn that ran out of tokens was not stopped by the person");
    assert!(theirs.contains("out of output tokens"), "the reason that the agent gave is in its line: {theirs}");
    assert_eq!(stopped("cancelled", 192), format!("{yours} {}", after_words(192).unwrap()), "the time ends the sentence of the person's stop");
    assert!(stopped("stopped: out of output tokens", 192).ends_with("out of output tokens"), "and comes before the reason that the agent gave");
    // Where nothing says who stopped it, the line does not say that the person did.
    assert_ne!(line(""), yours);
    assert_ne!(line("stopped"), yours);
    assert_ne!(line(crate::chat::STOPPED_MAY_RUN), yours, "the words of a command that goes on are the agent's and are kept whole");
}
