//! The folders that a person adds to the next Thread go on the line that starts it as Cursio's own words (`--add-dir`), before the `--` that begins the agent's own, and are no part of
//! a chat that is started again from the line (`with_extra_folders`, `fresh_chat_command`).

use super::*;
use std::path::PathBuf;

const CHAT: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code (chat)\" --tools panes -- npx -y @agentclientprotocol/claude-agent-acp\r";

fn folders(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn each_folder_is_a_word_of_cursios_own_before_the_agents_and_a_plain_path_is_not_quoted() {
    let line = with_extra_folders(CHAT, &folders(&["/work/shared", "/work/docs"]));
    assert_eq!(
        line,
        "\"$CURSIO_BIN\" acp --name \"Claude Code (chat)\" --tools panes --add-dir /work/shared --add-dir /work/docs -- npx -y @agentclientprotocol/claude-agent-acp\r"
    );
}

#[test]
fn a_path_with_a_space_or_a_quote_is_one_word_for_the_shell_that_the_line_is_typed_into() {
    let line = with_extra_folders(CHAT, &folders(&["/work/my docs", "/work/it's"]));
    assert!(line.contains(" --add-dir '/work/my docs' --add-dir '/work/it'\\''s' -- "), "{line}");
}

#[test]
fn no_folder_and_a_line_that_starts_no_chat_are_left_as_they_were() {
    assert_eq!(with_extra_folders(CHAT, &[]), CHAT);
    assert_eq!(with_extra_folders("codex\r", &folders(&["/work/shared"])), "codex\r");
    assert_eq!(with_extra_folders("", &folders(&["/work/shared"])), "");
}

#[test]
fn a_folder_that_is_named_twice_is_told_once() {
    let once = with_extra_folders(CHAT, &folders(&["/work/shared"]));
    assert_eq!(with_extra_folders(&once, &folders(&["/work/shared"])), once, "the line names it already");
    let twice = with_extra_folders(CHAT, &folders(&["/work/shared", "/work/shared"]));
    assert_eq!(twice.matches("--add-dir").count(), 1, "{twice}");
}

#[test]
fn a_chat_that_is_started_again_from_the_line_has_none_of_the_added_folders_and_keeps_the_rest() {
    let line = with_extra_folders(CHAT, &folders(&["/work/shared", "/work/my docs"]));
    assert_eq!(fresh_chat_command(&line).as_deref(), Some(CHAT.trim()), "the folders were of one Thread");
}

#[test]
fn a_folder_with_an_apostrophe_or_a_space_is_taken_out_whole_and_what_follows_it_stays() {
    // The shell word that `quoted` writes for a path with an apostrophe is `'a'\''b'`: still one word, so nothing of it is left behind on the line.
    let line = with_extra_folders(CHAT, &folders(&["/work/it's mine", "/work/plain"]));
    assert!(line.contains(" --add-dir '/work/it'\\''s mine' --add-dir /work/plain -- "), "{line}");
    assert_eq!(fresh_chat_command(&line).as_deref(), Some(CHAT.trim()));
    // And the other words that are taken out are taken out as they were: a session in quotes, one that is plain, and what stands after them.
    let line = "\"$CURSIO_BIN\" acp --name \"X\" --resume \"a b\" --tools read --fork 'c d' -- npx x\r";
    assert_eq!(fresh_chat_command(line).as_deref(), Some("\"$CURSIO_BIN\" acp --name \"X\" --tools read -- npx x"));
}
