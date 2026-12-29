//! What a person typed is what the agent is sent: the text of a message goes into the first `session/prompt` and into every one after it as the same bytes, whatever it holds (a script of
//! any language, an emoji and a joined family, tabs, doubled spaces, spaces at the end of a line, the indentation of the first line, Markdown that was typed or written by a button, a
//! shell line, a slash command with stars in it). The line that the window sends is read as JSON and written again as JSON, so no step may trim, fold or escape the words. The agent is
//! a list of messages here, never a real one.

use super::hostile::ends_turn;
use super::*;

/// Messages that are hard to carry: each is told to the agent as it stands.
const TEXTS: [&str; 7] = [
    "Привет, «мир» 🦀 👨\u{200d}👩\u{200d}👧\u{200d}👦 e\u{301} 日本語 café",
    "    indented first line\nsecond\tline with a tab\n\tthird,  with  doubled  spaces   \nlast",
    "- **bold** and *italic* and ~~gone~~ and `code` and <u>under</u>\n> quoted *words*\n1. one\n2. two",
    "run:\n```sh\nfind . -name '*.rs'   \n    echo \"привет 🦀\"\n```\nthen [a link](https://example.com/a?b=1&c=2)",
    "a backslash \\ and \\n and \"quotes\" and 'single' and a path C:\\Users\\me and a brace {\"k\": [1, 2]}",
    "!ls -la *.md | wc -l",
    "/review src/*.rs and **this**",
];

#[test]
fn a_message_goes_to_the_agent_as_the_same_bytes_that_were_typed_the_first_time_and_the_next() {
    for text in TEXTS {
        let mut talk = Talk::new(chatty());
        talk.up();
        talk.heard();
        talk.says(chat::Input::Say { text: text.to_string(), files: Vec::new() });
        assert_eq!(prompts_sent(&talk), [text], "{text:?}: the first message");
        let id = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").and_then(|sent| sent["id"].as_u64()).expect("a prompt went");
        ends_turn(&mut talk, id);
        talk.says(chat::Input::Say { text: text.to_string(), files: Vec::new() });
        assert_eq!(prompts_sent(&talk), [text, text], "{text:?}: the next one");
    }
}
