//! What Droid's card reads of the result of a command (`command_result`). The words are the real ones (Droid 1.25.0: `echo done` and the listing of a folder, frames of `droid-2026-12-10-history` and
//! `droid-2026-12-11-edit`, and a `sleep` that printed nothing, a frame of `droid-1.25.0-command-permission-second-prompt`): the last line is `[Process exited with code N]`, after what the command printed and two blank
//! lines, and a command that printed nothing says `Command completed successfully` before it. The rest are the words that only look like those.

use super::{CommandResult, VendorId};

fn made(words: &str) -> Option<CommandResult> {
    VendorId::Droid.spec().acp_quirks.command_result(words)
}

fn of(printed: &str, exit: i32) -> Option<CommandResult> {
    Some(CommandResult { printed: printed.to_string(), exit: Some(exit) })
}

#[test]
fn the_real_result_of_a_command_is_what_it_printed_and_its_code() {
    assert_eq!(made("done\n\n\n[Process exited with code 0]"), of("done", 0));
    assert_eq!(made("hello.txt\n\n\n[Process exited with code 0]"), of("hello.txt", 0));
    assert_eq!(made("one\ntwo\nthree\n\n\n[Process exited with code 0]"), of("one\ntwo\nthree", 0));
}

#[test]
fn a_command_that_printed_nothing_has_no_output_and_the_filler_is_not_one() {
    assert_eq!(made("Command completed successfully\n\n[Process exited with code 0]"), of("", 0));
    assert_eq!(made("[Process exited with code 0]"), of("", 0));
    // The same words printed by a command are its own: they are output where something else stands with them.
    assert_eq!(made("Command completed successfully\nand more\n\n\n[Process exited with code 0]"), of("Command completed successfully\nand more", 0));
}

#[test]
fn the_code_is_whatever_number_the_line_says() {
    assert_eq!(made("ls: nope: No such file or directory\n\n\n[Process exited with code 1]"), of("ls: nope: No such file or directory", 1));
    assert_eq!(made("\n\n[Process exited with code 127]"), of("", 127));
    assert_eq!(made("killed\n\n\n[Process exited with code -9]"), of("killed", -9));
}

#[test]
fn what_the_command_printed_keeps_its_own_blank_lines_and_spaces() {
    assert_eq!(made("a\n\n  b\n\n\n[Process exited with code 0]"), of("a\n\n  b", 0));
    assert_eq!(made("  indented\n\n\n[Process exited with code 0]"), of("  indented", 0));
}

#[test]
fn only_the_last_line_is_the_agents_and_a_line_like_it_in_the_output_is_the_commands() {
    assert_eq!(made("[Process exited with code 7]\n\n\n[Process exited with code 0]"), of("[Process exited with code 7]", 0));
    assert_eq!(made("start\n[Process exited with code 7]\nend\n\n\n[Process exited with code 0]"), of("start\n[Process exited with code 7]\nend", 0));
}

#[test]
fn words_that_do_not_end_in_that_line_are_left_as_they_came() {
    for words in [
        "",
        "done",
        "done\n",
        "[Process exited with code 0]\nmore",
        "done\n[Process exited with code 0] later",
        "done\n[Process exited with code]",
        "done\n[Process exited with code x]",
        "done\n[Process exited with code 0",
        "done\n [Process exited with code 0]",
        "done\n[process exited with code 0]",
        "done\n[Process exited with signal 9]",
        "done\n[Process exited with code 0.5]",
        "done\n[Process exited with code 0][Process exited with code 0]",
        "Command completed successfully",
    ] {
        assert_eq!(made(words), None, "{words:?}");
    }
}

#[test]
fn no_other_card_reads_a_command_result_this_way() {
    for card in [VendorId::Claude, VendorId::Codex, VendorId::Cursor, VendorId::Gemini, VendorId::Grok, VendorId::OpenCode] {
        assert_eq!(card.spec().acp_quirks.command_result("done\n\n\n[Process exited with code 0]"), None, "{card:?}");
    }
}
