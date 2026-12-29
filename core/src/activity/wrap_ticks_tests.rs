//! The backticks that an adapter puts round a command are taken off, and the backticks that are in it are not: a command that ends or begins in a substitution has one at that end that
//! nothing wraps. Pure text, so it holds in the headless build too.

use super::*;

#[test]
fn a_pair_or_a_fence_of_backticks_round_a_command_is_taken_off_and_nothing_else() {
    assert_eq!(without_wrapping_ticks("`ls -la`"), "ls -la");
    assert_eq!(without_wrapping_ticks("```ls -la```"), "ls -la");
    assert_eq!(without_wrapping_ticks("```\nls -la\n```").trim(), "ls -la");
    assert_eq!(without_wrapping_ticks("ls -la"), "ls -la");
    assert_eq!(without_wrapping_ticks(""), "");
    // Nothing but backticks says nothing, and never cuts the middle of a text that is not there.
    for only in ["`", "``", "```", "````"] {
        assert_eq!(without_wrapping_ticks(only), "", "{only}");
    }
}

#[test]
fn a_backtick_at_one_end_only_is_the_commands_own() {
    assert_eq!(without_wrapping_ticks("ls `pwd`"), "ls `pwd`");
    assert_eq!(without_wrapping_ticks("`pwd`/bin/ls"), "`pwd`/bin/ls");
    assert_eq!(without_wrapping_ticks("echo `date`"), "echo `date`");
}

#[test]
fn a_wrapped_command_that_ends_or_begins_in_a_substitution_loses_the_wrap_and_keeps_the_substitution() {
    assert_eq!(without_wrapping_ticks("`ls `pwd``"), "ls `pwd`");
    assert_eq!(without_wrapping_ticks("``pwd`/bin/ls`"), "`pwd`/bin/ls");
    assert_eq!(without_wrapping_ticks("```ls `pwd````"), "ls `pwd`");
}

#[test]
fn the_words_of_a_command_keep_a_substitution_at_either_end_and_lose_the_wrap() {
    assert_eq!(command_words("ls `pwd`"), "ls `pwd`");
    assert_eq!(command_words("`ls `pwd``"), "ls `pwd`");
    assert_eq!(command_words("`pwd`/bin/ls"), "`pwd`/bin/ls");
    assert_eq!(command_words("```\ncargo test\n```"), "cargo test");
    assert_eq!(command_words("`/bin/zsh -lc 'ls'`"), "ls", "the wrap goes, and so does the shell that was started only to run the command");
}
