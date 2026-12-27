//! Whether the Thread that a line starts has Cursio's tool that reads an earlier Thread, `thread_read` (`fix179_switch_followups`, t8, b627). The brief that a
//! switch or a hand-off writes names the tool in its foot only where the new Thread has it, and the window asks it of the line as the pane will be given it
//! (`with_chat_tools` has put the level of the settings in). A chat is begun with no tools unless its line says so, so this reads what the line says, the way
//! `cursio acp` reads it, and never what a person might expect of the agent.

use super::*;
use crate::config::ChatTools;

/// The line that the catalogue gives a chat of an agent, before the window adds the level of tools.
const CHAT: &str = "\"$CURSIO_BIN\" acp --name \"Codex\" -- codex-acp";

#[test]
fn a_chat_that_is_begun_with_no_tools_has_no_tool_that_reads_a_thread() {
    // The level none leaves the line as it was, and a line with no `--tools` is a chat with none.
    assert_eq!(with_chat_tools(CHAT, ChatTools::None), CHAT);
    assert!(!chat_line_reads_threads(&with_chat_tools(CHAT, ChatTools::None)));
    assert!(!chat_line_reads_threads(CHAT));
    assert!(!chat_line_reads_threads("\"$CURSIO_BIN\" acp --name \"Codex\" --tools none -- codex-acp"));
    assert!(!chat_line_reads_threads("\"$CURSIO_BIN\" acp --name \"Codex\" --tools off -- codex-acp"));
}

#[test]
fn every_level_of_the_settings_that_gives_tools_gives_the_one_that_reads_a_thread() {
    for level in [ChatTools::Read, ChatTools::Panes, ChatTools::All] {
        let line = with_chat_tools(CHAT, level);
        assert!(line.contains(&format!("--tools {}", level.word())), "{line}");
        assert!(chat_line_reads_threads(&line), "{level:?}: {line}");
    }
}

#[test]
fn a_scope_by_groups_gives_the_tool_where_it_has_the_project_group_and_not_where_it_has_not() {
    for (scope, reads) in [
        ("git", true),
        ("project", true),
        ("read,git", true),
        ("browser,git", true),
        ("panes", true),
        ("read", true),
        ("all", true),
        ("browser", false),
        ("screen", false),
        ("publish", false),
        ("browser,screen", false),
        ("none", false),
        ("off", false),
        // A word that `cursio acp` would refuse: the Thread is not begun with it, and gives no tool.
        ("everything", false),
        ("none,git", false),
    ] {
        let line = format!("\"$CURSIO_BIN\" acp --name \"Codex\" --tools {scope} -- codex-acp");
        assert_eq!(chat_line_reads_threads(&line), reads, "{scope}");
    }
}

#[test]
fn only_the_words_of_cursio_before_the_double_dash_are_the_chats_own() {
    // What follows `--` is the agent's own command line: its `--tools` is not Cursio's.
    assert!(!chat_line_reads_threads("cursio acp -- agent --tools all"));
    assert!(chat_line_reads_threads("cursio acp --tools all -- agent --tools none"));
    // A line that is no chat has no such tool, whatever it says.
    assert!(!chat_line_reads_threads("claude --tools all"));
    assert!(!chat_line_reads_threads("codex"));
    assert!(!chat_line_reads_threads(""));
    // A word set in front of the program, and the program named by its whole path, are still a chat of Cursio's.
    assert!(chat_line_reads_threads("FOO=1 cursio acp --tools panes -- gemini --acp"));
}

#[test]
fn restoring_a_thread_can_narrow_its_tools_but_cannot_grant_new_ones() {
    fn again(options: &str, current: ChatTools) -> String {
        let adapter = " -- /usr/bin/python3 fixture --tools all";
        let saved = format!(r#""$CURSIO_BIN" acp --name "Test --tools all" {options}{adapter}"#);
        let mut line = format!(r#""$CURSIO_BIN" acp --name "Test" --resume previous{adapter}"#);
        cap_restored_tools(&saved, &mut line, current);
        let restored = with_chat_tools(&line, current);
        assert!(restored.ends_with(adapter));
        tools_scope_of(&restored).unwrap_or("none").to_string()
    }
    use ChatTools::{All, None as Off, Panes, Read};
    assert_eq!(again("--tools none", Panes), "none");
    assert_eq!(again("--tools all --tools read", Panes), "read");
    assert_eq!(again("--tools all", Read), "read");
    assert_eq!(again("--tools 'panes'", All), "panes");
    assert_eq!(again("--tools git,publish", Panes), "git");
    assert_eq!(again("--tools browser", Read), "read,browser");
    assert_eq!(again("--tools plugins", Panes), "none");
    assert_eq!(again("--tools unknown", All), "none");
    assert_eq!(again("--tools all", Off), "none");
    assert_eq!(again("", Read), "read");
    assert_eq!(again("--tools attended", Read), "none");
    #[cfg(target_os = "macos")]
    assert_eq!(again("--tools attended", Panes), "attended");
}

#[test]
fn labels_and_adapter_options_never_supply_a_saved_grant() {
    for name in [r#""two --tools all words""#, "--tools", "'--tools'"] {
        let line = format!("cursio acp --name {name} -- driver --tools all");
        assert_eq!(saved_tools_scope(&line), None);
        let line = format!("cursio acp --name {name} --tools all --tools 'read,git' -- driver --tools all");
        assert_eq!(saved_tools_scope(&line), Some("read,git"));
    }
    for line in [
        "cursio acp --name 'a -- b' --tools all -- different",
        "cursio acp --name -- --tools all -- driver",
        "cursio acp --tools -- driver",
        "cursio acp --tools 'missing -- driver",
        "cursio acp bare --tools all -- driver",
    ] {
        assert!(verified_chat_options(line).is_none());
        assert_eq!(saved_tools_scope(line), Some("none"));
    }
}
