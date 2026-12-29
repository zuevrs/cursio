//! Cursio's own tool `request_secret` (`mcp::secret`, b2752) at the Thread's door: an agent asks for the values of variables BY NAME, the person types each into a hidden
//! line of a card, and the values are written to the dotenv file of the Thread's folder (private to its owner, the lines that were there kept) and go nowhere else: not to
//! the agent, not to a row, a note, a log, the screen, a hand-off, or any other file of the folder. The hostile test is two made-up values that nothing else looks like; after
//! the whole way every place that this side of the program can reach, and every file that the run wrote, is searched for each value and for every six letters that run
//! together in it. No real key is in a test, and no real agent is started: the door is the real one, and its client is a thread of the test.

use super::tool_ask::{Thread, thread_with};
use super::tools_door::{dsh, knock};
use super::*;
use crate::chat::{ChatLog, Event, Input, Item, KEPT_PRIVATE};
use crate::handoff::{Brief, Origin, View};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

/// Two values that nothing else in a Thread looks like. They are made up for this file: they open no door anywhere.
const FIRST: &str = "sk-test-Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5";
const SECOND: &str = "whsec_Hn4Vc8Bx2Mk7Qp9Ld3Fs6Ta1Ye5Rw0Gu";

/// Every six letters that run together in `value`: a copy that is cut short, or drawn in pieces, still holds one of them.
fn pieces(value: &str) -> Vec<&str> {
    (0..=value.len() - 6).map(|at| &value[at..at + 6]).collect()
}

/// Whether `text` holds a value, or six letters that run together in one.
fn holds_one(text: &str) -> bool {
    [FIRST, SECOND].iter().any(|value| text.contains(value) || pieces(value).iter().any(|piece| text.contains(piece)))
}

/// A Thread of dsh whose folder is `folder`: its door is open, and it is listened to.
fn thread_in(folder: &Path) -> Thread {
    thread_with(Options { cwd: folder.to_path_buf(), ..dsh() })
}

/// A call of `request_secret`, made on a thread of its own as the agent's client makes it, which waits for the answer.
fn calls(thread: &Thread, arguments: Value) -> JoinHandle<(u16, String)> {
    let (url, key) = (thread.url.clone(), thread.key.clone());
    let message = json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {"name": "request_secret", "arguments": arguments}});
    std::thread::spawn(move || knock(&url, Some(&key), &message))
}

/// What the window was told of the card that asks.
fn shape_of(told: &[Event]) -> chat::Shape {
    told.iter()
        .rev()
        .find_map(|event| match event {
            Event::Ask { shape, .. } => Some(shape.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a question in {told:?}"))
}

/// Every file under `folder`, with its path.
fn files_under(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, found);
        } else {
            found.push(path);
        }
    }
}

/// The names of the files that the run left in `folder`, relative to it.
fn names_in(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    files_under(folder, &mut found);
    let mut names: Vec<String> = found.iter().filter_map(|path| path.strip_prefix(folder).ok()).map(|path| path.to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// A request for two names, asked and answered with `FIRST` and `SECOND`: what the window was told on the way, and the result of the call.
fn the_whole_way(thread: &mut Thread, arguments: Value) -> (Vec<Event>, (bool, Value)) {
    let call = calls(thread, arguments);
    let mut told = thread.takes();
    let (first, ..) = ask_of(&told);
    thread.talk.says(Input::Reply { ask: first, text: FIRST.into() });
    let after_the_first = thread.talk.heard();
    told.extend(after_the_first.clone());
    let (second, ..) = ask_of(&after_the_first);
    thread.talk.says(Input::Reply { ask: second, text: SECOND.into() });
    told.extend(thread.talk.heard());
    (told, Thread::result_of(call))
}

#[test]
fn the_values_typed_in_the_hidden_lines_are_written_to_the_dotenv_file_and_are_in_nothing_else() {
    let folder = crate::testkit::scratch::fresh("secret-request");
    std::fs::write(folder.join(".env"), "# keys\nKEEP=1\n\nexport OTHER=\"two words\"\n").unwrap();
    let mut thread = thread_in(&folder);
    thread.at_work();
    let sent_before = thread.talk.sent.len();

    let call = calls(&thread, json!({"names": ["OPENAI_API_KEY", "STRIPE_KEY"], "reason": "to run the integration tests"}));
    let mut told = thread.takes();
    // The card asks for the first name, hidden, with the file said on it and the agent's reason in its head.
    let shape = shape_of(&told);
    assert!(shape.secret && shape.free.is_some(), "a hidden line to write: {shape:?}");
    assert_eq!((shape.step, shape.path.as_deref()), (Some((0, 2)), Some(".env")), "{shape:?}");
    assert_eq!(shape.head.as_deref(), Some("dsh asks for a secret: to run the integration tests"));
    let (first, ..) = ask_of(&told);
    thread.talk.says(Input::Reply { ask: first, text: FIRST.into() });
    let after_the_first = thread.talk.heard();
    told.extend(after_the_first.clone());
    let shape = shape_of(&after_the_first);
    assert!(shape.secret && shape.step == Some((1, 2)), "the second name is asked after the first: {shape:?}");
    let (second, ..) = ask_of(&after_the_first);
    thread.talk.says(Input::Reply { ask: second, text: SECOND.into() });
    told.extend(thread.talk.heard());

    // The call is answered with the names that were stored, and with no value.
    let (failed, said) = Thread::result_of(call);
    assert!(!failed, "{said}");
    assert_eq!(said["stored"], json!(["OPENAI_API_KEY", "STRIPE_KEY"]), "{said}");
    assert!(!holds_one(&said.to_string()), "the agent is not shown a value: {said}");

    // The file keeps the lines that were there, and has the two new ones after them; only its owner can read it.
    let text = std::fs::read_to_string(folder.join(".env")).unwrap();
    assert_eq!(text, format!("# keys\nKEEP=1\n\nexport OTHER=\"two words\"\nOPENAI_API_KEY={FIRST}\nSTRIPE_KEY={SECOND}\n"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(folder.join(".env")).unwrap().permissions().mode() & 0o777, 0o600);
    }
    assert_eq!(names_in(&folder), [".env"], "the folder holds the one file, and no scrap of a write");

    // What the person is told: that they were stored, which file, how many lines it has now.
    let notes: Vec<&str> = told.iter().filter_map(|event| if let Event::Note { text, bad: false } = event { Some(text.as_str()) } else { None }).collect();
    assert!(notes.contains(&"Stored OPENAI_API_KEY, STRIPE_KEY in .env, which has 6 lines now."), "the person is told what was stored and where: {notes:?}");
    assert!(told.iter().filter(|event| matches!(event, Event::Answered { label: Some(label), ok: true, .. } if label == KEPT_PRIVATE)).count() == 2, "{told:?}");

    // The agent was sent nothing of it: the call was the tool's, and its answer is the tool's result.
    for line in &thread.talk.sent[sent_before..] {
        assert!(!holds_one(&line.to_string()), "a line to the agent holds a value: {line}");
        assert!(!line.to_string().contains("cursio-ask"), "{line}");
    }
    assert!(!holds_one(&format!("{:?}", thread.talk.sent)), "nothing that went to the agent in this Thread");

    // Nothing that the window is told, now or later; nothing that it builds of it; no screen, no rail.
    thread.talk.says(Input::Resend);
    let late = thread.talk.heard();
    for (when, events) in [("told as it went", &told), ("told again to a window that comes later", &late)] {
        for event in events {
            assert!(!holds_one(&serde_json::to_string(event).unwrap()), "{when}: {event:?}");
        }
        let mut log = ChatLog::default();
        for event in events {
            log.apply(event.clone());
        }
        assert!(!holds_one(&format!("{:?}", log.items)), "{when}: the rows");
        assert!(!holds_one(&log.describe().join("\n")), "{when}: what the harness describes");
        let brief = Brief::from(&View { origin: Origin::default(), items: &log.items, changed: &[] });
        assert!(!holds_one(&brief.to_markdown(100_000)), "{when}: the hand-off to another agent");
        assert!(
            log.items.iter().any(|item| matches!(item, Item::Ask(ask) if ask.answer.as_ref().and_then(|answer| answer.label.as_deref()) == Some(KEPT_PRIVATE))),
            "{when}: the row that stays says that it was answered in private"
        );
    }
    assert!(!holds_one(&thread.talk.screen), "the screen of the pane: {}", thread.talk.plain());
    assert!(!holds_one(&format!("{:?}", thread.talk.told)), "what the rail is told");
}

#[test]
fn every_file_that_the_run_wrote_but_the_dotenv_file_holds_none_of_the_values() {
    let folder = crate::testkit::scratch::fresh("secret-request-files");
    let mut thread = thread_in(&folder);
    thread.at_work();
    let (_, (failed, said)) = the_whole_way(&mut thread, json!({"names": ["OPENAI_API_KEY", "STRIPE_KEY"]}));
    assert!(!failed, "{said}");
    // The file is made whole in a folder that had none: the lines are the two, and a line that ends the file.
    assert_eq!(std::fs::read_to_string(folder.join(".env")).unwrap(), format!("OPENAI_API_KEY={FIRST}\nSTRIPE_KEY={SECOND}\n"));
    // Every file under the folder and under the folder that the Thread keeps its own things in: none but the one holds a value.
    let mut found = Vec::new();
    files_under(&folder, &mut found);
    for path in found.iter().filter(|path| path.file_name().is_none_or(|name| name != ".env")) {
        let bytes = std::fs::read(path).unwrap();
        assert!(!holds_one(&String::from_utf8_lossy(&bytes)), "{} holds a value", path.display());
    }
    assert_eq!(names_in(&folder), [".env"]);
}

#[test]
fn a_card_that_is_given_up_at_the_second_name_stores_nothing_and_the_agent_is_told_so_in_words_only() {
    let folder = crate::testkit::scratch::fresh("secret-request-cancel");
    std::fs::write(folder.join(".env"), "KEEP=1\n").unwrap();
    let mut thread = thread_in(&folder);
    thread.at_work();
    let call = calls(&thread, json!({"names": ["OPENAI_API_KEY", "STRIPE_KEY"]}));
    let mut told = thread.takes();
    let (first, ..) = ask_of(&told);
    thread.talk.says(Input::Reply { ask: first, text: FIRST.into() });
    let after_the_first = thread.talk.heard();
    told.extend(after_the_first.clone());
    let (second, ..) = ask_of(&after_the_first);
    // The person goes by the second card: Escape.
    thread.talk.says(Input::Answer { ask: second, choice: None });
    told.extend(thread.talk.heard());
    let (failed, said) = Thread::result_of(call);
    assert!(failed, "{said}");
    let words = said.as_str().unwrap_or_default();
    assert!(words.starts_with("request_secret: cancelled") && words.contains("nothing was stored"), "{said}");
    assert!(!holds_one(&said.to_string()), "{said}");
    assert_eq!(std::fs::read_to_string(folder.join(".env")).unwrap(), "KEEP=1\n", "the file is as it was, to the byte: what the person gave to the first card is dropped");
    assert_eq!(names_in(&folder), [".env"]);
    assert!(!holds_one(&format!("{:?} {:?} {}", thread.talk.sent, told, thread.talk.screen)), "a value that was given and not stored is left nowhere");
}

#[test]
fn stopping_the_turn_takes_the_card_away_and_the_call_returns_cancelled_with_nothing_written() {
    let folder = crate::testkit::scratch::fresh("secret-request-stop");
    let mut thread = thread_in(&folder);
    thread.at_work();
    let call = calls(&thread, json!({"names": ["OPENAI_API_KEY"]}));
    let told = thread.takes();
    assert!(shape_of(&told).secret);
    thread.talk.says(Input::Cancel);
    let (failed, said) = Thread::result_of(call);
    assert!(failed, "{said}");
    assert!(said.as_str().is_some_and(|words| words.starts_with("request_secret: cancelled")), "{said}");
    assert!(names_in(&folder).is_empty(), "nothing was written: {:?}", names_in(&folder));
}

#[test]
fn a_file_that_cannot_be_written_ends_the_call_with_the_words_of_why_and_no_value_is_said() {
    let folder = crate::testkit::scratch::fresh("secret-request-blocked");
    // A folder where the file should be: it cannot be read as text or replaced by one.
    std::fs::create_dir(folder.join(".env")).unwrap();
    let mut thread = thread_in(&folder);
    thread.at_work();
    let (told, (failed, said)) = the_whole_way(&mut thread, json!({"names": ["OPENAI_API_KEY", "STRIPE_KEY"]}));
    assert!(failed, "{said}");
    assert!(said.as_str().is_some_and(|words| words.contains(".env")), "{said}");
    assert!(told.iter().any(|event| matches!(event, Event::Note { bad: true, .. })), "the person is told that it failed: {told:?}");
    for text in [said.to_string(), format!("{:?}", thread.talk.sent), format!("{told:?}"), thread.talk.screen.clone()] {
        assert!(!holds_one(&text), "{text}");
    }
    assert!(folder.join(".env").is_dir(), "what was there is as it was");
}

#[test]
fn a_call_that_names_a_file_outside_the_dotenv_files_or_a_value_is_refused_before_any_card() {
    let folder = crate::testkit::scratch::fresh("secret-request-refused");
    let mut thread = thread_in(&folder);
    thread.at_work();
    for arguments in [
        json!({"names": ["OPENAI_API_KEY"], "file": "../outside"}),
        json!({"names": ["OPENAI_API_KEY"], "file": "config.toml"}),
        json!({"names": ["OPENAI_API_KEY"], "file": "/etc/passwd"}),
        json!({"names": []}),
        json!({"names": ["not a name"]}),
        json!({"names": ["A", "A"]}),
        json!({}),
    ] {
        let call = calls(&thread, arguments.clone());
        let (failed, said) = Thread::result_of(call);
        assert!(failed, "{arguments}: {said}");
        assert!(thread.talk.asks_is_empty(), "{arguments}: no card was made");
    }
    assert!(names_in(&folder).is_empty());
}

#[test]
fn a_thread_with_nobody_at_it_refuses_the_call_and_writes_nothing() {
    let folder = crate::testkit::scratch::fresh("secret-request-nobody");
    let mut thread = thread_with(Options { cwd: folder.clone(), interactive: false, ..dsh() });
    thread.at_work();
    let call = calls(&thread, json!({"names": ["OPENAI_API_KEY"]}));
    thread.takes();
    let (failed, said) = Thread::result_of(call);
    assert!(failed && said.as_str().is_some_and(|words| words.contains("nobody is here to answer")), "{said}");
    assert!(names_in(&folder).is_empty());
}
