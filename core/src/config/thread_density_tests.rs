//! The two ways of setting the calls of a Thread that Cursor has and `grouped` and `every` do not (b3269): `diff-focus`, a row for each call with an edit open to its diff, and `detailed`, the same with a command
//! open to what it printed. The file says them as `thread_calls = "diff-focus"` and `thread_calls = "detailed"`, and the settings row writes the same words.

use super::*;

#[test]
fn the_file_says_diff_focus_and_detailed_and_they_are_read_back_as_the_words_that_wrote_them() {
    for word in ["grouped", "every", "diff-focus", "detailed"] {
        let config = Config::parse(&format!("thread_calls = {word:?}")).unwrap_or_else(|why| panic!("{word} is read: {why}"));
        assert_eq!(config.thread_calls().word(), word, "{word}");
    }
    for word in ["diff_focus", "diff focus", "Diff-Focus", "diff-focus ", "detail", "Detailed", "compact", "balanced"] {
        assert!(Config::parse(&format!("thread_calls = {word:?}")).is_err(), "{word:?} is no way to set the calls");
    }
}

#[test]
fn the_ways_say_what_they_open_and_whether_they_fold_the_work_when_the_turn_ends() {
    use ThreadCalls::*;
    let said = [Grouped, Every, DiffFocus, Detailed].map(|calls| (calls.opens_diffs(), calls.opens_output(), calls.keeps_work_open()));
    assert_eq!(said, [(false, false, false), (false, false, false), (true, false, true), (true, true, true)]);
}
