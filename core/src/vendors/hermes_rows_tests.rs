//! What Hermes Agent's card makes of the titles of its shell calls (`terminal_call`, read in `helper_frame`) and of its search for tools (`reword_call`). The titles are the real ones of
//! 0.23.2 (`traces/hermes/hermes_question.jsonl` frames 52 and 156, `hermes_question_stop.jsonl` frames 140 and 144, and a capture of the same agent); the lines that stand in the content of a shell
//! call after `$ ` are the real ones for the first, second and last case below and a made one for the third. The rest are the shapes that only look like those, which must be left as they came.

use super::reword::HelperFrame;
use super::{CallWords, Reworded, VendorId};
use serde_json::{Value, json};

/// The first frame of a shell call as the agent sends it: kind `execute`, the title, and the line that is run in its content after the prompt, where it has one.
fn shell_frame(title: &str, line: Option<&str>) -> Value {
    let mut frame = json!({"sessionUpdate": "tool_call", "toolCallId": "call_ceca3b4a05984d3da815b938", "title": title, "kind": "execute", "locations": []});
    if let Some(line) = line {
        frame["content"] = json!([{"type": "content", "content": {"type": "text", "text": line}}]);
    }
    frame
}

/// What the card says of a frame: the frame it wants read in its place, or none.
fn read_as(frame: &Value) -> Option<Value> {
    match VendorId::Hermes.spec().acp_quirks.helper_frame(frame, None)? {
        HelperFrame::Said { update, fact: None } => Some(update),
        other => panic!("a shell call is no helper's frame: {other:?}"),
    }
}

/// The title that the card gives a shell call, where it gives one.
fn title_of(title: &str, line: Option<&str>) -> Option<String> {
    read_as(&shell_frame(title, line))?["title"].as_str().map(str::to_string)
}

const REAL: [(&str, &str, &str); 5] = [
    (
        "terminal: cursio --help | grep -iA2 -E 'answer|question|ask' + 1 command",
        "$ cursio --help 2>&1 | grep -iA2 -E 'answer|question|ask' ; echo ---; cursio answer --help 2>&1",
        "cursio --help | grep -iA2 -E 'answer|question|ask'",
    ),
    (
        "terminal: which cursio + 2 commands",
        "$ which cursio; ls /usr/local/bin/cursio /opt/homebrew/bin/cursio 2>/dev/null; find /Applications -maxdepth 1 -iname '*cursio*' 2>/dev/null",
        "which cursio",
    ),
    ("terminal: ls /usr/local/bin /opt/homebrew/bin 2>/dev/null | grep -i cursio + 3 commands", "$ ls /usr/local/bin /opt/homebrew/bin 2>/dev/null | grep -i cursio; which cursio; echo $PATH; ls ~", "ls /usr/local/bin /opt/homebrew/bin 2>/dev/null | grep -i cursio"),
    ("terminal: cursio answer --help", "$ cursio answer --help 2>&1", "cursio answer --help"),
    (
        "terminal: ls /Applications/Cursio.app/Contents/MacOS /Applications/Cursio.app/Contents/...",
        "$ ls /Applications/Cursio.app/Contents/MacOS /Applications/Cursio.app/Contents/Resources/bin 2>/dev/null; find /Applications/Cursio.app -name 'cursio*' -type f 2>/dev/null | head",
        "ls /Applications/Cursio.app/Contents/MacOS /Applications/Cursio.app/Contents/...",
    ),
];

#[test]
fn a_shell_call_is_titled_by_its_command_alone_without_the_agents_name_for_the_tool_and_its_count_of_the_rest() {
    for (title, line, command) in REAL {
        assert_eq!(title_of(title, Some(line)).as_deref(), Some(command), "{title}");
    }
}

#[test]
fn nothing_but_the_title_of_the_frame_is_changed() {
    for (title, line, command) in REAL {
        let frame = shell_frame(title, Some(line));
        let mut want = frame.clone();
        want["title"] = json!(command);
        assert_eq!(read_as(&frame), Some(want), "{title}");
    }
}

#[test]
fn a_command_that_a_person_typed_to_end_in_the_agents_own_words_keeps_them() {
    // One command and no count of the agent's: the title ends in the words because the line does.
    assert_eq!(title_of("terminal: echo a + 1 command", Some("$ echo a + 1 command")).as_deref(), Some("echo a + 1 command"));
    // The agent's count after a command that ends in the words, the line ending in something else: the last words are the count, and only they are cut.
    assert_eq!(title_of("terminal: echo a + 1 command + 1 command", Some("$ echo a + 1 command; echo b")).as_deref(), Some("echo a + 1 command"));
    // The line ends in the words, so the count of the agent cannot be told from them: nothing is cut, and the name of the tool is.
    assert_eq!(title_of("terminal: echo a + 1 command + 1 command", Some("$ echo a; echo b + 1 command")).as_deref(), Some("echo a + 1 command + 1 command"));
    // Trailing spaces and a break after the last words are the end of the line as well.
    assert_eq!(title_of("terminal: echo a + 2 commands", Some("$ echo a + 2 commands \n")).as_deref(), Some("echo a + 2 commands"));
}

#[test]
fn a_count_that_the_frame_cannot_be_checked_against_is_not_cut() {
    // No line in the frame, an empty one, one with no prompt before it, and the prompt alone: there is nothing to say that the end is the agent's, so the title keeps it.
    for line in [None, Some(""), Some("echo a"), Some("$"), Some("# echo a")] {
        assert_eq!(title_of("terminal: echo a + 2 commands", line).as_deref(), Some("echo a + 2 commands"), "{line:?}");
    }
    // A frame whose content is not text.
    let mut frame = shell_frame("terminal: echo a + 2 commands", None);
    frame["content"] = json!([{"type": "diff", "path": "a", "oldText": "", "newText": "b"}]);
    assert_eq!(read_as(&frame).unwrap()["title"], "echo a + 2 commands");
}

#[test]
fn an_end_that_is_not_exactly_the_agents_count_is_left_where_it_stands() {
    for title in [
        "x + 0 commands",
        "x + 1 commands",
        "x + 2 command",
        "x + +2 commands",
        "x + 02 commands",
        "x + two commands",
        "x + 1 command extra",
        "x +1 command",
        "x + 1 Command",
        "x + -1 command",
        "x + 18446744073709551616 commands",
        "+ 1 command",
        "x +  2 commands",
    ] {
        assert_eq!(title_of(&format!("terminal: {title}"), Some("$ y")).as_deref(), Some(title), "{title}");
    }
    // Nothing before the plus is no command that the count follows.
    assert_eq!(title_of("terminal:  + 1 command", Some("$ y")).as_deref(), Some("+ 1 command"));
    // A number of any size that is the right words is the count.
    assert_eq!(title_of("terminal: x + 12 commands", Some("$ y")).as_deref(), Some("x"));
}

#[test]
fn the_name_of_the_tool_is_cut_at_the_front_only() {
    assert_eq!(title_of("terminal: echo terminal: hi", Some("$ echo terminal: hi")).as_deref(), Some("echo terminal: hi"));
    assert_eq!(title_of("terminal:   ls   ", Some("$ ls")).as_deref(), Some("ls"));
    assert_eq!(title_of("terminal: terminal: ls + 1 command", Some("$ terminal: ls; pwd")).as_deref(), Some("terminal: ls"));
}

#[test]
fn a_frame_that_is_no_first_frame_of_a_shell_call_with_the_agents_title_is_left_alone() {
    let frame = |title: &str, kind: &str, update: &str| json!({"sessionUpdate": update, "toolCallId": "c", "title": title, "kind": kind});
    for (title, kind, update) in [
        ("terminal: ls + 1 command", "execute", "tool_call_update"),
        ("terminal: ls + 1 command", "other", "tool_call"),
        ("terminal: ls + 1 command", "read", "tool_call"),
        ("run terminal: ls + 1 command", "execute", "tool_call"),
        ("Terminal: ls + 1 command", "execute", "tool_call"),
        ("terminal:ls + 1 command", "execute", "tool_call"),
        ("terminal: ", "execute", "tool_call"),
        ("terminal:", "execute", "tool_call"),
        ("terminal: a\nb", "execute", "tool_call"),
        ("ls -la + 1 command", "execute", "tool_call"),
        ("read_file: notes.txt", "read", "tool_call"),
    ] {
        assert_eq!(read_as(&frame(title, kind, update)), None, "{title} {kind} {update}");
    }
    // A frame with no title, no kind or no session update is none of them either.
    assert_eq!(read_as(&json!({"sessionUpdate": "tool_call", "kind": "execute"})), None);
    assert_eq!(read_as(&json!({"sessionUpdate": "tool_call", "title": "terminal: ls"})), None);
    assert_eq!(read_as(&json!({"title": "terminal: ls", "kind": "execute"})), None);
    // A title that is not text.
    assert_eq!(read_as(&json!({"sessionUpdate": "tool_call", "title": 7, "kind": "execute"})), None);
}

/// What the card says of a call that it was given a title for: kind `other`, as the real calls were.
fn said(title: &str) -> Option<Reworded> {
    VendorId::Hermes.spec().acp_quirks.reword_call(&CallWords { title, kind: "other", meta: None, input: None, places: None })
}

#[test]
fn the_search_for_tools_is_said_as_a_search_of_tools_with_the_first_query() {
    for (title, words) in [
        ("tool_search: Searching tools \u{b7} ask user multiple choice question", "Search tools: ask user multiple choice question"),
        ("tool_search: Searching tools \u{b7} cursio send message to user notify", "Search tools: cursio send message to user notify"),
        ("tool_search: Searching tools \u{b7} question", "Search tools: question"),
        ("  tool_search: Searching tools \u{b7}   question  ", "Search tools: question"),
    ] {
        assert_eq!(said(title), Some(Reworded::titled(words)), "{title:?}");
    }
}

#[test]
fn a_title_that_only_looks_like_the_search_for_tools_is_left_as_it_came() {
    for title in [
        "tool_search: Searching tools",
        "tool_search: Searching tools \u{b7}",
        "tool_search: Searching tools \u{b7} ",
        "tool_search: Searching tools \u{b7} a\nb",
        "tool_search: Looking up tools \u{b7} question",
        "tool_search: Searching tools - question",
        "tool_search Searching tools \u{b7} question",
        "do tool_search: Searching tools \u{b7} question",
        "Searching tools \u{b7} question",
        "tool_describe: Searching tools \u{b7} question x",
        "",
    ] {
        let said = said(title);
        // The call that looks a tool up (`tool_describe`) is said as its own words; the titles above are none of the two real ones.
        assert!(said.is_none() || title.starts_with("tool_describe: "), "{title:?} {said:?}");
    }
}
