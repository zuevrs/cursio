//! Whether the Thread that a line starts is given any tool of Cursio's at all (`chat_line_has_tools`). A Thread has them through its session, and the agent's own screen
//! starts only the tools on the agent's own list, so a switch to the screen asks it of the line the Thread was begun with. It reads the line the way `chat_line_reads_threads`
//! does: the words of Cursio's before the `--`, the scope as `cursio acp` takes it.

use super::*;
use crate::config::ChatTools;

/// The line that the catalogue gives a chat of an agent, before the window adds the level of tools.
const CHAT: &str = "\"$CURSIO_BIN\" acp --name \"Droid\" -- droid exec --output-format acp";

#[test]
fn a_thread_begun_with_no_tools_has_none_and_one_begun_with_any_level_has_some() {
    assert!(!chat_line_has_tools(CHAT));
    assert!(!chat_line_has_tools(&with_chat_tools(CHAT, ChatTools::None)));
    for level in [ChatTools::Read, ChatTools::Panes, ChatTools::All] {
        let line = with_chat_tools(CHAT, level);
        assert!(chat_line_has_tools(&line), "{level:?}: {line}");
    }
}

#[test]
fn a_scope_of_none_or_one_that_cannot_be_read_gives_no_tool_and_a_scope_by_groups_gives_some() {
    for (scope, has) in [
        ("none", false),
        ("off", false),
        ("everything", false),
        ("none,git", false),
        ("read", true),
        ("panes", true),
        ("all", true),
        ("git", true),
        // A group that has no tool that reads a Thread is still a tool of Cursio's that the screen would lack.
        ("browser", true),
        ("screen", true),
        ("browser,screen", true),
    ] {
        let line = format!("\"$CURSIO_BIN\" acp --name \"Droid\" --tools {scope} -- droid");
        assert_eq!(chat_line_has_tools(&line), has, "{scope}");
    }
}

#[test]
fn only_the_words_of_cursio_before_the_double_dash_say_it_and_the_last_scope_is_the_one() {
    // What follows `--` is the agent's own command line: its `--tools` is not Cursio's.
    assert!(!chat_line_has_tools("cursio acp -- agent --tools all"));
    assert!(chat_line_has_tools("cursio acp --tools all -- agent --tools none"));
    assert!(chat_line_has_tools("cursio acp --tools none --tools panes -- agent"));
    assert!(!chat_line_has_tools("cursio acp --tools panes --tools none -- agent"));
    // A line that is no chat has none, whatever it says, and a flag with no scope after it names none.
    assert!(!chat_line_has_tools("droid --tools all"));
    assert!(!chat_line_has_tools("droid"));
    assert!(!chat_line_has_tools(""));
    assert!(!chat_line_has_tools("cursio acp --tools"));
    // A word set in front of the program is still a chat of Cursio's.
    assert!(chat_line_has_tools("FOO=1 cursio acp --tools panes -- droid"));
}
