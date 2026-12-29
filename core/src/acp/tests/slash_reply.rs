//! What a slash command replied (b1813): omp's `command_output` is a call of the kind `slash`, titled with the command (`/context`), whose lines are the reply as it came, and
//! no message of the agent: a reader of markdown made a heading of a `#` and a bullet of a `*`, and the columns of a table lost their places. The same call is told on the
//! two paths that omp has into the window, the ACP bridge (`translate_event_to_acp`) and the terminal session path (`translate_event_to_chat`).

use super::*;
use crate::acp::Detail;
use crate::acp::omp_rpc::{RpcEvent, translate_event_to_acp, translate_event_to_chat};
use crate::activity::SLASH;

const TABLE: &str = "# Context\n* system   4,102\n* tools    11,630\n  total   15,732 of 200,000";

fn reply(command: Option<&str>, text: &str) -> RpcEvent {
    RpcEvent::CommandOutput { command: command.map(str::to_string), text: text.to_string() }
}

fn update_of(message: &Message) -> &Value {
    let Message::Notice { params, .. } = message else { panic!("a notice: {message:?}") };
    &params["update"]
}

fn lines_of_table() -> Vec<Detail> {
    TABLE.lines().map(|line| Detail::Output(line.to_string())).collect()
}

#[test]
fn on_the_acp_path_the_reply_is_a_finished_call_titled_with_the_command_and_no_message() {
    let told = translate_event_to_acp("s1", &reply(Some("context"), TABLE), 0);
    assert_eq!(told.len(), 1, "{told:?}");
    let update = update_of(&told[0]);
    assert_eq!(
        (update["sessionUpdate"].as_str(), update["title"].as_str(), update["kind"].as_str(), update["status"].as_str()),
        (Some("tool_call"), Some("/context"), Some(SLASH), Some("completed")),
        "{update}"
    );
    assert_eq!(update["content"][0]["content"]["text"], TABLE, "the reply as it came");
    // The same reply twice is two cards: a call that is told under an id that another has is that call again.
    let again = translate_event_to_acp("s1", &reply(Some("context"), TABLE), 0);
    assert_ne!(update["toolCallId"], update_of(&again[0])["toolCallId"]);
}

#[test]
fn the_engine_makes_a_row_of_the_call_and_keeps_the_lines_as_they_came() {
    let mut talk = thread();
    let told = translate_event_to_acp("s1", &reply(Some("context"), TABLE), 0);
    talk.update(update_of(&told[0]).clone());
    let heard = talk.heard();
    let began = heard.iter().find_map(|event| match event {
        chat::Event::ToolBegan { id, title, kind, .. } => Some((id.clone(), title.clone(), kind.clone())),
        _ => None,
    });
    let ended = heard.iter().find_map(|event| match event {
        chat::Event::ToolEnded { id, ok, details, .. } => Some((id.clone(), *ok, details.clone())),
        _ => None,
    });
    let (began, ended) = (began.unwrap_or_else(|| panic!("the call began: {heard:?}")), ended.unwrap_or_else(|| panic!("the call ended: {heard:?}")));
    assert_eq!((began.1.as_str(), began.2.as_str()), ("/context", SLASH));
    assert_eq!((ended.0.as_str(), ended.1), (began.0.as_str(), true));
    assert_eq!(ended.2, lines_of_table(), "the columns of a line keep their places");
    assert!(!heard.iter().any(|event| matches!(event, chat::Event::Said { .. })), "it is no message of the agent: {heard:?}");
}

#[test]
fn on_the_terminal_session_path_the_reply_is_the_same_call_with_the_same_title() {
    let events = translate_event_to_chat(&reply(Some("context"), TABLE), 0);
    match events.as_slice() {
        [chat::Event::ToolBegan { id, title, kind, .. }, chat::Event::ToolEnded { id: ended, title: said, ok, details, stopped }] => {
            assert_eq!((title.as_str(), kind.as_str(), said.as_str()), ("/context", SLASH, "/context"));
            assert_eq!((id, *ok, *stopped), (ended, true, false));
            assert_eq!(*details, lines_of_table());
        }
        other => panic!("a call that began and ended: {other:?}"),
    }
    let again = translate_event_to_chat(&reply(Some("context"), TABLE), 0);
    let ids = |events: &[chat::Event]| match events.first() {
        Some(chat::Event::ToolBegan { id, .. }) => id.clone(),
        other => panic!("a call began: {other:?}"),
    };
    assert_ne!(ids(&events), ids(&again), "two replies are two cards");
}

#[test]
fn the_title_is_the_commands_own_name_with_its_slash_and_a_plain_word_where_omp_does_not_say() {
    let title = |command: Option<&str>| match translate_event_to_chat(&reply(command, "ok"), 0).first() {
        Some(chat::Event::ToolBegan { title, .. }) => title.clone(),
        other => panic!("a call began: {other:?}"),
    };
    assert_eq!(title(Some("ext-hello")), "/ext-hello");
    assert_eq!(title(Some("/ext-hello")), "/ext-hello", "a name that has its slash is not given a second");
    assert_eq!(title(Some("  context  ")), "/context");
    assert_eq!(title(None), "Command reply");
    assert_eq!(title(Some("  ")), "Command reply");
}

/// The engine reads a call's title for the kind it names (`dialect::canonical_kind`: a bare `Command` is the name of the tool that runs commands), so whatever title the
/// reply is given, with a command named or not, it must come out of the engine as the kind `slash` and not as a command that ran. Found after b1813 was built: the title
/// that a reply without a command had was `Command`, and the ACP path made an `execute` of it (the terminal session path gives the kind itself and never met it).
#[test]
fn a_reply_comes_out_of_the_engine_as_a_slash_reply_whatever_its_title_is_and_a_nameless_one_is_no_command() {
    let mut talk = thread();
    for command in [None, Some("  "), Some("context"), Some("/context"), Some("bash"), Some("command"), Some("grep")] {
        let told = translate_event_to_acp("s1", &reply(command, TABLE), 0);
        talk.update(update_of(&told[0]).clone());
        let heard = talk.heard();
        let began = heard.iter().find_map(|event| match event {
            chat::Event::ToolBegan { title, kind, .. } => Some((title.clone(), kind.clone())),
            _ => None,
        });
        let (title, kind) = began.unwrap_or_else(|| panic!("{command:?}: the call began: {heard:?}"));
        assert_eq!(kind, SLASH, "{command:?}: titled {title:?}");
    }
}

#[test]
fn a_reply_of_nothing_is_no_card_on_either_path() {
    for text in ["", "  \n "] {
        assert!(translate_event_to_acp("s1", &reply(Some("clear"), text), 0).is_empty(), "{text:?}");
        assert!(translate_event_to_chat(&reply(Some("clear"), text), 0).is_empty(), "{text:?}");
    }
}

/// omp draws the bars of `/context` in colours (X10 of the parity study: the escapes are in the event). The terminal session path told those lines with the bytes of the escapes in them, and
/// the card showed `[38;5;75m` where a bar stood. The words are plain, as every call's are, and the colours are told beside them (`Event::Ink`), as `wire::parse` does for an agent that speaks ACP.
#[test]
fn on_the_terminal_session_path_the_bars_of_a_reply_are_plain_words_with_their_colours_told_beside_them() {
    let bar = "\u{2588}\u{2588}";
    let painted = format!("Context window: 200000 tokens (85% used)\n\u{1b}[38;5;75m{bar}\u{1b}[0m System prompt  1755 tokens\n\u{1b}[2m\u{2591}\u{1b}[0m Free  0 tokens\nhalf \u{1b}[38;5;7\nthe last line");
    let events = translate_event_to_chat(&reply(Some("context"), &painted), 0);
    let [chat::Event::ToolBegan { id, .. }, chat::Event::ToolEnded { id: ended, details, .. }, chat::Event::Ink { id: inked, lines }] = events.as_slice() else {
        panic!("a call that began, ended and was told its colours: {events:?}")
    };
    assert_eq!((ended, inked), (id, id), "the colours are the call's own");
    let said: Vec<Detail> = [
        "Context window: 200000 tokens (85% used)".to_string(),
        format!("{bar} System prompt  1755 tokens"),
        "\u{2591} Free  0 tokens".to_string(),
        "half ".to_string(),
        "the last line".to_string(),
    ]
    .into_iter()
    .map(Detail::Output)
    .collect();
    assert_eq!(*details, said, "no escape and no part of one is left in a line, and a cut-off one never takes the words after it");
    let words: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(words, [format!("{bar} System prompt  1755 tokens").as_str(), "\u{2591} Free  0 tokens"], "the lines that have a colour, as the card says them");
    assert_eq!(lines[0].runs.iter().map(|(from, to, _)| (*from, *to)).collect::<Vec<_>>(), [(0, bar.len())], "the colour stands on the bar and not on the words after it");
}

/// The way that omp's Threads really run is the bridge's (`translate_event_to_acp`), whose messages reach the engine as they are made and not through `wire::parse`: the escapes were in the
/// words of the call and the card showed `[38;5;75m` where a bar stood (the picture of the `/context` door). The words of the call reach the engine plain, and the colours as the table that
/// `wire::parse` makes for an agent that speaks ACP, so that the engine tells the window the same two things for either.
#[test]
fn on_the_acp_path_the_bars_of_a_reply_reach_the_engine_as_plain_words_and_a_table_of_colours() {
    let bar = "\u{2588}\u{2588}";
    let painted = format!("Context window: 200000 tokens (85% used)\n\u{1b}[38;5;75m{bar}\u{1b}[0m System prompt  1755 tokens\n\u{1b}[2m\u{2591}\u{1b}[0m Free  0 tokens");
    let told = translate_event_to_acp("s1", &reply(Some("context"), &painted), 0);
    let update = update_of(&told[0]).clone();
    let words = update["content"][0]["content"]["text"].as_str().expect("the words").to_string();
    assert!(!words.chars().any(|ch| ch.is_control() && ch != '\n') && !words.contains("38;5;75"), "{words:?}");
    // The engine is handed the message as the bridge made it, which is how it runs (`cli.rs` hosts the bridge in the engine's own process); `Talk::update` would send it through `wire::parse`, as an
    // agent's pipe does, and `parse` makes the table of colours from the words again.
    let mut talk = thread();
    talk.ev(Ev::Agent(told[0].clone()));
    let heard = talk.heard();
    let Some(chat::Event::ToolEnded { details, .. }) = heard.iter().find(|event| matches!(event, chat::Event::ToolEnded { .. })) else { panic!("the call ended: {heard:?}") };
    let said: Vec<&str> = details.iter().filter_map(|detail| if let Detail::Output(text) = detail { Some(text.as_str()) } else { None }).collect();
    assert_eq!(said, ["Context window: 200000 tokens (85% used)", format!("{bar} System prompt  1755 tokens").as_str(), "\u{2591} Free  0 tokens"]);
    let Some(chat::Event::Ink { lines, .. }) = heard.iter().find(|event| matches!(event, chat::Event::Ink { .. })) else { panic!("its colours were told: {heard:?}") };
    assert_eq!(lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), [format!("{bar} System prompt  1755 tokens").as_str(), "\u{2591} Free  0 tokens"]);
    // A reply with no colour tells no table.
    let plain = translate_event_to_acp("s1", &reply(Some("context"), TABLE), 0);
    assert!(update_of(&plain[0]).get(crate::acp::wire::INK).is_none());
}
