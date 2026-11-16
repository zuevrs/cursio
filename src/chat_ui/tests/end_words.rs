//! What an end of a turn says of how long the turn ran (b2035, the study `research105a`, R04), as words. The drawing is in `window_tests/turn_end_lines.rs`.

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
    assert_eq!(stopped("cancelled", 192), "Stopped after 3m 12s");
    assert_eq!(stopped("stopped: out of output tokens", 192), "Stopped after 3m 12s \u{b7} out of output tokens");
    assert_eq!(stopped(crate::chat::STOPPED_MAY_RUN, 192), "Stopped after 3m 12s, may still be running", "the agent's own words are kept whole, with the time after the first");
    assert_eq!(stopped("cancelled", 0), "Stopped", "a turn with no known time says the words as it did");
    assert_eq!(stopped("cancelled", 0), chat_states::stopped_line_words("cancelled"));
    assert_eq!(chat_states::stopped_line_words("cancelled"), "Stopped", "the words that every other place reads are the same as ever");
}
