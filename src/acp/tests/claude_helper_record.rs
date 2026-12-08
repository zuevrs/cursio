//! The chip `Transcript` on the card of a finished helper of Claude Code reads what the helper said from the file that Claude Code keeps of it (b2854).
//!
//! The adapter's own reader of a session (`subagent-history`) takes a helper's history from `<session>/subagents/agent-<id>.jsonl`, next to the session's file, with
//! `agent-<id>.meta.json` beside it naming the call that began the helper (`toolUseId`), and the lines of the file are records of the same shape as the session's own
//! (`src/vendors/traces/claude/session.jsonl`: `assistant` lines whose `content` holds `thinking`, `tool_use` and `text` blocks, one message written again as a snapshot that
//! has grown). No recorded file of a helper is in hand, so what is written here is that reader's word for the shape and not a recorded line; a layout that differs ends in
//! the plain words of a file that is not there, never in a guess.

use super::*;
use crate::acp::omp_helper::Words;
use crate::chat::{Detail, Event};
use crate::sessions::{Homes, homes_for_test};
use crate::vendors::claude::claude_helper_record;

const CALL: &str = "toolu_task";

fn claude() -> Options {
    Options { command: "npx -y @agentclientprotocol/claude-agent-acp".split_whitespace().map(str::to_string).collect(), ..chatty() }
}

/// A line of the helper's file where the helper said or thought `parts`, as message `message`.
fn assistant(message: &str, parts: Value) -> String {
    json!({
        "parentUuid": null, "isSidechain": true, "agentId": "a1", "sessionId": "s1", "version": "2.1.114", "type": "assistant",
        "message": {"id": message, "type": "message", "role": "assistant", "content": parts}, "uuid": format!("u-{message}-{}", parts.to_string().len()),
    })
    .to_string()
}

/// A line of the helper's file where something was said to it: its brief, or the answer of a tool.
fn user(content: Value) -> String {
    json!({"parentUuid": null, "isSidechain": true, "agentId": "a1", "sessionId": "s1", "version": "2.1.114", "type": "user", "message": {"role": "user", "content": content}}).to_string()
}

fn said(text: &str) -> Value {
    json!({"type": "text", "text": text})
}

fn thought(text: &str) -> Value {
    json!({"type": "thinking", "thinking": text, "signature": "sig"})
}

fn call(id: &str) -> Value {
    json!({"type": "tool_use", "id": id, "name": "Read", "input": {"file_path": "/work/project/src/lib.rs"}})
}

/// What a helper of this file says, in the order that it says it: the kind of each block and its text.
fn words_of(lines: &[String]) -> Vec<(bool, String)> {
    let dir = crate::testkit::scratch::fresh("claude-helper-reader");
    let file = dir.join("agent-a1.jsonl");
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    super::super::claude_helper::words_in(&file)
        .expect("a file that is there")
        .iter()
        .map(|entry| {
            let part = &entry["message"]["content"][0];
            match part["type"].as_str() {
                Some("thinking") => (true, part["thinking"].as_str().unwrap().to_string()),
                _ => (false, part["text"].as_str().unwrap().to_string()),
            }
        })
        .collect()
}

#[test]
fn a_file_of_a_helper_gives_what_it_said_and_thought_once_and_nothing_it_was_sent_or_did() {
    let lines = [
        user(json!("Read the tests and say what they check")),
        assistant("msg_1", json!([thought("Let me look at the tests folder.")])),
        // The same message written again with more in it: its thinking is not said twice.
        assistant("msg_1", json!([thought("Let me look at the tests folder."), call("toolu_r1"), said("I will read the loader tests first.")])),
        user(json!([{"type": "tool_result", "tool_use_id": "toolu_r1", "content": "fn load() {}"}])),
        // A message that was written part way and then whole stands once, as the whole, where the part was; thinking that is only its signature says nothing.
        assistant("msg_2", json!([thought(""), said("Three loa")])),
        assistant("msg_2", json!([thought(""), said("Three loaders are tested.")])),
        assistant("msg_3", json!([call("toolu_r2")])),
        "not json at all".to_string(),
    ];
    assert_eq!(
        words_of(&lines),
        [
            (true, "Let me look at the tests folder.".to_string()),
            (false, "I will read the loader tests first.".to_string()),
            (false, "Three loaders are tested.".to_string()),
        ],
        "its words in the order that it said them: not its brief, not its calls or what they gave back, nothing twice"
    );
}

#[test]
fn a_helper_that_handed_its_report_back_by_its_hand_back_call_has_the_report_as_what_it_said_last() {
    let hand_back = |message: &str| json!({"type": "tool_use", "id": "toolu_hand", "name": "SubagentHandback", "input": {"message": message}});
    let lines = [
        assistant("msg_1", json!([thought("Count them."), call("toolu_r1")])),
        assistant("msg_2", json!([hand_back("Four files: a.py, b.py, c.py and d.py.")])),
        // A hand-back with no words in it says nothing, and no other call is read.
        assistant("msg_3", json!([hand_back("  ")])),
    ];
    assert_eq!(words_of(&lines), [(true, "Count them.".to_string()), (false, "Four files: a.py, b.py, c.py and d.py.".to_string())], "the report is what the helper said, in its place");
}

#[test]
fn a_forked_helper_has_what_it_said_after_its_directive_and_none_of_the_conversation_that_was_copied_in() {
    let lines = [
        assistant("msg_parent", json!([said("The parent said this before it forked."), call(CALL)])),
        user(json!([{"type": "tool_result", "tool_use_id": CALL, "content": "Fork started"}, {"type": "text", "text": "<fork-boilerplate>\nYou are a fork.\n</fork-boilerplate>\nYour directive: check the callers"}])),
        assistant("msg_fork", json!([said("Two callers, both in src/load.rs.")])),
        // A message of the helper's own that quotes the word is not a second beginning.
        user(json!([{"type": "text", "text": "<fork-boilerplate> pasted by a tool"}])),
        assistant("msg_fork2", json!([said("Done.")])),
    ];
    assert_eq!(words_of(&lines), [(false, "Two callers, both in src/load.rs.".to_string()), (false, "Done.".to_string())]);
}

#[test]
fn what_a_helper_said_stands_as_often_as_it_said_it_and_a_message_that_is_written_again_stands_once_whatever_it_grew_or_shrank_to() {
    let lines = [
        // Two messages that say the same words are two things said.
        assistant("msg_a", json!([said("Done.")])),
        assistant("msg_b", json!([said("Done.")])),
        // Thinking and words that begin alike, in one message, are two blocks and not one that grew.
        assistant("msg_c", json!([thought("Check the loader"), said("Check the loader tests.")])),
        // A snapshot that has less of the message than an earlier one leaves the earlier one.
        assistant("msg_d", json!([said("It is whole.")])),
        assistant("msg_d", json!([said("It is")])),
        // Words that are only blanks are nothing said.
        assistant("msg_e", json!([said(" \n"), thought("  ")])),
        // A message that names no id cannot be told from another that says the same: each of them stands.
        assistant("", json!([said("No id.")])),
        assistant("", json!([said("No id.")])),
    ];
    assert_eq!(
        words_of(&lines),
        [
            (false, "Done.".to_string()),
            (false, "Done.".to_string()),
            (true, "Check the loader".to_string()),
            (false, "Check the loader tests.".to_string()),
            (false, "It is whole.".to_string()),
            (false, "No id.".to_string()),
            (false, "No id.".to_string()),
        ]
    );
}

#[test]
fn only_a_text_that_opens_with_the_tag_begins_a_fork_and_what_the_helper_says_after_its_directive_is_all_of_what_it_may_say() {
    // A text that has the tag in the middle of it is the parent's own, and so is what the parent said after it.
    let directive = json!([{"type": "text", "text": "<fork-boilerplate>\nYou are a fork.\n</fork-boilerplate>\nYour directive: check the callers"}]);
    let lines = [
        assistant("msg_parent", json!([said("The parent said this before it forked.")])),
        user(json!([{"type": "text", "text": "Please keep the tag <fork-boilerplate> out of the files"}])),
        assistant("msg_parent_2", json!([said("The parent said this too.")])),
        user(directive.clone()),
        assistant("msg_fork", json!([said("Two callers.")])),
    ];
    assert_eq!(words_of(&lines), [(false, "Two callers.".to_string())]);
    // What a helper may say is 4 MiB (`MOST_WORDS`), counted from its directive: the copy of the parent's conversation that fills it to the byte (four messages of a mebibyte) does not use it up.
    let copy = "p".repeat(1 << 20);
    let mut lines: Vec<String> = (1..=4).map(|n| assistant(&format!("msg_copy_{n}"), json!([said(&copy)]))).collect();
    lines.push(user(directive));
    lines.push(assistant("msg_fork", json!([said("Two callers.")])));
    assert_eq!(words_of(&lines), [(false, "Two callers.".to_string())]);
}

/// A home of Claude Code with one session, `s1`, whose folder holds the files of these helpers (`(agent id, the call that began it, lines)`), as the adapter reads
/// them; the guard that puts the home where the program looks for it.
struct Home {
    dir: std::path::PathBuf,
    _pin: Box<dyn std::any::Any>,
}

impl Home {
    fn new(name: &str, helpers: &[(&str, &str, Vec<String>)]) -> Home {
        let dir = crate::testkit::scratch::fresh(name);
        let home = dir.join("claude");
        let folder = home.join("projects").join("-work-project").join("s1").join("subagents");
        std::fs::create_dir_all(&folder).unwrap();
        for (agent, launched_by, lines) in helpers {
            std::fs::write(folder.join(format!("agent-{agent}.meta.json")), json!({"agentType": "Explore", "description": "Read the tests", "toolUseId": launched_by}).to_string()).unwrap();
            std::fs::write(folder.join(format!("agent-{agent}.jsonl")), lines.join("\n") + "\n").unwrap();
        }
        let homes = Homes::of(&dir, Some(home), Some(dir.join("codex")), Some(dir.join("omp")), Some(dir.join("pi")));
        Home { dir, _pin: Box::new(homes_for_test(homes)) }
    }

    fn folder(&self) -> std::path::PathBuf {
        self.dir.join("claude").join("projects").join("-work-project").join("s1").join("subagents")
    }
}

#[test]
fn the_card_finds_the_file_of_the_helper_that_a_call_began_and_never_one_it_did_not() {
    let home = Home::new("claude-helper-lookup", &[("a1", "toolu_other", vec![user(json!("one"))]), ("a2", CALL, vec![user(json!("two"))])]);
    let claude_home = home.dir.join("claude");
    assert_eq!(claude_helper_record(&claude_home, "s1", CALL).unwrap(), home.folder().join("agent-a2.jsonl"), "by the call named in the file beside it, whatever its id");
    for (session, launch) in [("s1", "toolu_nobody"), ("s2", CALL), ("../s1", CALL), ("", CALL), ("s1", "")] {
        let error = claude_helper_record(&claude_home, session, launch).expect_err("no file for this one");
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{session:?} {launch:?}");
    }
    // A file that names no call, or is not JSON, is not a helper of anyone's; a name that is not an agent's is no file of one. Each has the file of its words beside it, so that
    // one that was taken for a helper's is found: with no such file the lookup would end in the words of a file that is not there, as it does for one that was passed over.
    for (agent, meta) in [("agent-a3", "{\"agentType\": \"Explore\"}"), ("agent-a4", "{ not json"), ("notes", "{\"toolUseId\": \"toolu_notes\"}")] {
        std::fs::write(home.folder().join(format!("{agent}.meta.json")), meta).unwrap();
        std::fs::write(home.folder().join(format!("{agent}.jsonl")), user(json!("brief")) + "\n").unwrap();
    }
    for launch in ["toolu_notes", "toolu_nobody"] {
        let error = claude_helper_record(&claude_home, "s1", launch).expect_err("no file is the helper of a call that none of them names");
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{launch}");
    }
    assert_eq!(claude_helper_record(&claude_home, "s1", CALL).unwrap(), home.folder().join("agent-a2.jsonl"));
}

/// The Thread of Claude Code after a turn in which a `Task` call began a helper and ended: the engine, and what the window was told since it started.
fn finished_helper() -> (Talk, Vec<Event>) {
    let mut talk = Talk::new(claude());
    talk.up();
    talk.says(crate::chat::Input::Say { text: "look at the tests".into(), files: Vec::new() });
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": CALL, "title": "Task", "kind": "other", "status": "in_progress",
        "rawInput": {"description": "Read the tests", "prompt": "Read the tests and say what they check", "subagent_type": "general-purpose"},
        "_meta": {"claudeCode": {"toolName": "Task"}},
    }));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": CALL, "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "Three loaders are tested."}}]}));
    let prompt = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").map(|sent| sent["id"].clone()).expect("the prompt that began the turn");
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "end_turn"}}));
    let told = talk.heard();
    (talk, told)
}

/// The rows of words and of the read that the card was given: the kind of each and what it says, by line, for the ones that belong to the card of `CALL`.
fn rows_of(told: &[Event]) -> Vec<(String, bool, Vec<String>)> {
    let began: Vec<(&str, &str)> = told
        .iter()
        .filter_map(|event| match event {
            Event::ToolBegan { id, kind, parent: Some(parent), .. } if parent == CALL => Some((id.as_str(), kind.as_str())),
            _ => None,
        })
        .collect();
    told.iter()
        .filter_map(|event| match event {
            Event::ToolEnded { id, ok, details, .. } => began.iter().find(|(row, _)| row == id).map(|(_, kind)| {
                let lines = details.iter().filter_map(|detail| if let Detail::Output(line) = detail { Some(line.clone()) } else { None }).collect();
                (kind.to_string(), *ok, lines)
            }),
            _ => None,
        })
        .collect()
}

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_string).collect()
}

#[test]
fn the_agent_that_keeps_a_file_of_its_helpers_says_so_and_no_other_does() {
    let (_, told) = finished_helper();
    assert!(told.contains(&Event::ReadsHelpers { can: true }), "{told:?}");
    for command in ["codex-acp", "cursor-agent acp", "opencode acp", "pi-acp", "/opt/fake/agent --acp"] {
        let mut talk = Talk::new(Options { command: command.split_whitespace().map(str::to_string).collect(), ..chatty() });
        talk.up();
        assert!(!talk.heard().contains(&Event::ReadsHelpers { can: true }), "{command}");
    }
}

#[test]
fn a_press_on_the_chip_puts_the_words_of_the_finished_helper_in_its_card_cut_as_omps_are() {
    let long = "word ".repeat(70);
    let file = vec![
        user(json!("Read the tests and say what they check")),
        assistant("msg_1", json!([thought("Let me look at the tests folder."), said(&long)])),
        assistant("msg_2", json!([call("toolu_r1")])),
        assistant("msg_3", json!([said("Three loaders are tested.")])),
    ];
    let _home = Home::new("claude-helper-words", &[("a1", CALL, file)]);
    let (mut talk, before) = finished_helper();
    assert!(rows_of(&before).is_empty(), "nothing of its words is in the card before the chip is pressed: {before:?}");
    talk.says(crate::chat::Input::ReadHelper { id: CALL.into(), card: CALL.into() });
    let told = talk.heard();
    let rows = rows_of(&told);
    // What omp's reading of the same words makes of them: the same rows, whatever the agent.
    let mut omp = Words::default();
    let (reading, _) = omp.reading(CALL, CALL);
    let entry = |part: Value| json!({"type": "message", "message": {"role": "assistant", "content": [part]}});
    let omp_rows = omp.read(&reading, &[entry(thought("Let me look at the tests folder.")), entry(said(&long)), entry(said("Three loaders are tested."))]);
    let omp_lines: Vec<Vec<String>> = omp_rows
        .iter()
        .filter(|update| update["sessionUpdate"] == "tool_call_update" && update["toolCallId"].as_str().is_some_and(|id| id.contains(":words-")))
        .map(|update| lines(update["content"][0]["content"]["text"].as_str().unwrap()))
        .collect();
    assert_eq!(rows.len(), 4, "the row that read, and one row for each block of words: {told:?}");
    assert_eq!(rows[0], ("helper_read".to_string(), true, Vec::new()), "the read ends with nothing in it where the words came");
    assert_eq!((rows[1].0.as_str(), rows[2].0.as_str(), rows[3].0.as_str()), ("helper_thought", "helper_text", "helper_text"));
    assert_eq!(rows[1..].iter().map(|row| row.2.clone()).collect::<Vec<_>>(), omp_lines, "the same lines in the same rows as omp's, with the marks that string a long line to the next");
    assert!(rows[2].2.len() > 1 && rows[2].2.iter().all(|line| line.chars().count() <= 151), "a long paragraph is lines of at most 150 letters: {:?}", rows[2].2);
    // A line that goes on is full, to within a word: a cut at fewer letters than omp's is no more omp's.
    let (_, full) = rows[2].2.split_last().expect("lines");
    assert!(full.iter().all(|line| line.chars().count() >= 145), "{:?}", rows[2].2);
    assert!(rows.iter().all(|row| row.1), "none of it failed: {rows:?}");
}

#[test]
fn a_helper_that_has_no_file_here_ends_the_read_as_one_that_found_nothing_in_plain_words() {
    let _home = Home::new("claude-helper-none", &[("a1", "toolu_other", vec![assistant("msg_1", json!([said("Not yours.")]))])]);
    let (mut talk, _) = finished_helper();
    talk.says(crate::chat::Input::ReadHelper { id: CALL.into(), card: CALL.into() });
    let rows = rows_of(&talk.heard());
    assert_eq!(rows.len(), 1, "{rows:?}");
    let (kind, ok, said) = &rows[0];
    assert_eq!((kind.as_str(), *ok), ("helper_read", true), "it did not fail: the chip is gone, for a second press would find the same");
    assert!(said.len() == 1 && said[0].starts_with("No words of this subagent to show: ") && said[0].ends_with(". Ask the agent what the subagent found"), "{said:?}");
    assert!(!said[0].contains("os error") && !said[0].contains("No such file"), "plain words: {said:?}");
}

#[test]
fn a_file_that_is_there_and_cannot_be_read_fails_the_read_and_says_how_to_go_on() {
    let home = Home::new("claude-helper-unreadable", &[("a1", CALL, Vec::new())]);
    // A folder where the file should be: it is there, and it is no file.
    std::fs::remove_file(home.folder().join("agent-a1.jsonl")).unwrap();
    std::fs::create_dir(home.folder().join("agent-a1.jsonl")).unwrap();
    let (mut talk, _) = finished_helper();
    talk.says(crate::chat::Input::ReadHelper { id: CALL.into(), card: CALL.into() });
    let rows = rows_of(&talk.heard());
    assert_eq!(rows.len(), 1, "{rows:?}");
    let (kind, ok, said) = &rows[0];
    assert_eq!((kind.as_str(), *ok), ("helper_read", false), "a read that failed leaves the chip, to ask again");
    assert_eq!(said, &["Could not read this subagent here: it is a folder, not a file. Press Transcript to try again".to_string()]);
}

#[test]
fn a_file_with_no_words_in_it_says_so_as_omps_does_and_a_press_that_names_no_helper_reads_nothing() {
    let _home = Home::new("claude-helper-empty", &[("a1", CALL, vec![user(json!("brief")), assistant("msg_1", json!([call("toolu_r1")]))])]);
    let (mut talk, _) = finished_helper();
    talk.says(crate::chat::Input::ReadHelper { id: CALL.into(), card: CALL.into() });
    assert_eq!(rows_of(&talk.heard()), [("helper_read".to_string(), true, vec!["No words of this subagent to show.".to_string()])]);
    // Nobody named the helper: nothing is read, and nothing is said. What is said is looked at whole, for the rows of a card that has no name are not the rows of `CALL`.
    talk.says(crate::chat::Input::ReadHelper { id: " ".into(), card: CALL.into() });
    talk.says(crate::chat::Input::ReadHelper { id: CALL.into(), card: String::new() });
    let told = talk.heard();
    assert!(told.is_empty(), "{told:?}");
}
