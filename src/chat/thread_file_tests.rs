//! A Thread as a file (`chat::thread_file`): what a file of the layout is read into, who said each row, what is refused and why, and the hostile files (a name that is a
//! megabyte of emoji, a call that says it is still running, a title with line breaks, a file that is a folder or is too large). Pure: no window, no agent, a disk only where
//! the test is about reading one.

use super::thread_file::{read, read_file, Refused, MOST_BYTES};
use super::*;

/// A file as the layout writes it: two agents, a call that failed, a plan with each of its states, a turn that ended badly and a line that went wrong.
const THREAD: &str = r#"{
  "kind": "cursio-thread",
  "version": 1,
  "agent": "Claude Code",
  "title": "Fix the build",
  "folder": "/Users/me/app",
  "entries": [
    {"type": "you", "text": "how do I build it", "files": ["/tmp/a.png"]},
    {"type": "said", "text": "Run `cargo build`."},
    {"type": "did", "title": "cargo build", "kind": "execute", "state": "failed"},
    {"type": "plan", "steps": [{"what": "Build", "status": "done"}, {"what": "Test", "status": "doing"}, {"what": "Ship"}]},
    {"type": "end", "how": "failed", "words": "It broke", "secs": 12},
    {"by": "Codex", "type": "you", "text": "go on"},
    {"by": "Codex", "type": "said", "text": "Fixed."},
    {"by": "Codex", "type": "note", "text": "The model went away", "bad": true}
  ]
}"#;

fn call(at: usize, title: &str, kind: &str, state: ToolState) -> Item {
    Item::Tool(Tool { id: format!("imported-{at}"), title: title.into(), kind: kind.into(), state, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

fn with_entries(entries: &str) -> String {
    format!(r#"{{"kind":"cursio-thread","version":1,"agent":"Alpha","entries":[{entries}]}}"#)
}

#[test]
fn a_file_is_read_into_its_rows_and_each_row_has_the_agent_that_said_it() {
    let thread = read(THREAD).expect("a Thread");
    assert_eq!((thread.agent.as_str(), thread.title.as_str(), thread.folder.as_str()), ("Claude Code", "Fix the build", "/Users/me/app"));
    let rows: Vec<Item> = thread.rows.iter().map(|(item, _)| item.clone()).collect();
    let expected = vec![
        Item::User { text: "how do I build it".into(), queued: false, files: vec!["/tmp/a.png".into()] },
        Item::Said("Run `cargo build`.".into()),
        call(2, "cargo build", "execute", ToolState::Failed),
        Item::Plan(vec![
            Step { what: "Build".into(), status: StepStatus::Done },
            Step { what: "Test".into(), status: StepStatus::Doing },
            Step { what: "Ship".into(), status: StepStatus::Pending },
        ]),
        Item::Footer { how: How::Failed, words: "It broke".into(), secs: 12 },
        Item::User { text: "go on".into(), queued: false, files: Vec::new() },
        Item::Said("Fixed.".into()),
        Item::Note { text: "The model went away".into(), bad: true },
    ];
    assert_eq!(rows, expected, "a step with no status is one that was not begun; a message is never one that waits");
    let authors: Vec<&str> = thread.rows.iter().map(|(_, by)| by.as_str()).collect();
    assert_eq!(authors, ["Claude Code", "Claude Code", "Claude Code", "Claude Code", "Claude Code", "Codex", "Codex", "Codex"], "an entry that names none is the file's agent's");
}

#[test]
fn a_thread_that_was_written_by_this_layout_and_has_less_in_it_is_still_read() {
    let thread = read(&with_entries(r#"{"type":"said","text":"hi"}"#)).expect("one answer is a Thread");
    assert_eq!(thread.rows, vec![(Item::Said("hi".into()), "Alpha".to_string())]);
    assert_eq!((thread.title.as_str(), thread.folder.as_str()), ("", ""), "no title and no folder are none, not a fault");
    // A byte-order mark in front (an editor of Windows puts one) is not part of the JSON.
    assert!(read(&format!("\u{feff}{}", with_entries(r#"{"type":"said","text":"hi"}"#))).is_ok());
}

#[test]
fn what_is_not_a_thread_is_refused_and_says_why() {
    let refused = |text: &str| read(text).expect_err(text);
    assert!(matches!(refused(""), Refused::NotJson(_)), "nothing at all");
    assert!(matches!(refused("hello"), Refused::NotJson(_)), "text");
    assert!(matches!(refused(r#"{"kind":"cursio-thread","version":1,"entries":["#), Refused::NotJson(_)), "a file that was cut");
    assert_eq!(refused("[1,2]"), Refused::NotAThread, "JSON of another shape");
    assert_eq!(refused(r#"{"version":1,"conversationState":"abc","name":"x"}"#), Refused::NotAThread, "JSON that another program wrote, with a version of its own");
    assert_eq!(refused(r#"{"kind":"settings","version":1,"entries":[{"type":"said","text":"x"}]}"#), Refused::NotAThread, "another kind");
    assert_eq!(refused(r#"{"kind":"cursio-thread","entries":[{"type":"said","text":"x"}]}"#), Refused::NotAThread, "no layout");
    assert_eq!(refused(r#"{"kind":"cursio-thread","version":0,"entries":[{"type":"said","text":"x"}]}"#), Refused::NotAThread, "a layout that was never written");
    assert_eq!(refused(r#"{"kind":"cursio-thread","version":"1","entries":[{"type":"said","text":"x"}]}"#), Refused::NotAThread, "a layout that is a word");
    assert_eq!(refused(r#"{"kind":"cursio-thread","version":2,"entries":[{"type":"hologram"}]}"#), Refused::Newer(2), "a newer layout is said to be newer before its entries are looked at");
    assert_eq!(refused(r#"{"kind":"cursio-thread","version":1,"entries":[]}"#), Refused::Nothing, "no entries");
    assert_eq!(refused(&with_entries(r#"{"type":"said","text":"  \n"},{"type":"did","title":" "},{"type":"plan","steps":[]},{"type":"you","text":""}"#)), Refused::Nothing, "entries that say nothing");
    assert!(matches!(refused(&with_entries(r#"{"type":"hologram"}"#)), Refused::Damaged(_)), "an entry of a kind that the layout has not");
    assert!(matches!(refused(r#"{"kind":"cursio-thread","version":1}"#), Refused::Damaged(_)), "no entries at all");
    assert!(matches!(refused(&with_entries(r#"{"type":"said"}"#)), Refused::Damaged(_)), "an answer with no words");
    for why in [
        Refused::Unreadable("it is not there".into()),
        Refused::TooLarge,
        Refused::NotJson("line 1, column 1".into()),
        Refused::NotAThread,
        Refused::Newer(7),
        Refused::Damaged("line 3, column 9".into()),
        Refused::Nothing,
    ] {
        assert!(!why.words().trim().is_empty(), "{why:?} says nothing");
    }
    assert!(Refused::Newer(7).words().contains('7'), "the number of the layout is what a person can act on: update, or ask whoever wrote the file");
    assert!(Refused::NotJson("line 4, column 2".into()).words().contains("line 4, column 2"), "where the text stops making sense");
}

#[test]
fn a_call_that_was_still_running_is_stopped_and_every_call_has_an_id_of_its_own() {
    let thread = read(&with_entries(
        r#"{"type":"did","title":"npm run dev","state":"running"},{"type":"did","title":"ls"},{"type":"did","title":"cat x","kind":"read","state":"stopped"}"#,
    ))
    .expect("calls");
    let calls: Vec<(String, ToolState)> = thread
        .rows
        .iter()
        .filter_map(|(item, _)| match item {
            Item::Tool(tool) => Some((tool.id.clone(), tool.state)),
            _ => None,
        })
        .collect();
    assert_eq!(
        calls,
        [("imported-0".to_string(), ToolState::Stopped), ("imported-1".to_string(), ToolState::Done), ("imported-2".to_string(), ToolState::Stopped)],
        "nothing runs in an imported Thread, and a call without a state is one that finished"
    );
}

#[test]
fn a_name_a_title_and_a_call_are_cut_at_whole_letters_and_a_title_is_one_line() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let text = format!(
        r#"{{"kind":"cursio-thread","version":1,"agent":"{names}","title":"{names}","entries":[{{"by":"{names}","type":"did","title":"first\nsecond   third {names}"}},{{"type":"said","text":"x"}}]}}"#,
        names = family.repeat(10_000)
    );
    let thread = read(&text).expect("a Thread of long names");
    assert_eq!(thread.agent.chars().count(), 120, "a name is cut to its count of chars");
    assert_eq!(thread.agent.chars().count() % family.chars().count(), 0, "and the cut is between two families, never inside one");
    assert_eq!(thread.title, thread.agent, "a title is cut as a name is");
    let (call, by) = &thread.rows[0];
    assert_eq!(by, &thread.agent);
    let Item::Tool(call) = call else { panic!("a call, not {call:?}") };
    assert!(call.title.starts_with("first second third "), "a title that had line breaks in it is one line: {:?}", call.title);
    assert_eq!(call.title.chars().count() % family.chars().count(), "first second third ".chars().count() % family.chars().count(), "and it ends between two families");
    assert!(call.title.chars().count() <= 200);
}

#[test]
fn a_thread_with_no_title_is_named_by_the_first_thing_the_person_said() {
    let named = |entries: &str| read(&with_entries(entries)).expect("a Thread").title;
    assert_eq!(named(r#"{"type":"said","text":"hello"},{"type":"you","text":"\n\n  how do I build it  \nand then?"}"#), "how do I build it", "its first line, with no blanks around it");
    assert_eq!(named(r#"{"type":"you","text":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#).chars().count(), 60);
    assert_eq!(named(r#"{"type":"said","text":"only the agent spoke"}"#), "", "nobody said anything to give a name");
}

#[test]
fn a_file_is_read_from_a_disk_and_what_the_disk_refuses_is_said() {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir()).join(format!("cursio-thread-file-{}", std::process::id()));
    std::fs::create_dir_all(&base).expect("a folder");
    let good = base.join("good.json");
    std::fs::write(&good, THREAD).expect("a file");
    assert_eq!(read_file(&good).expect("a Thread").rows.len(), 8);
    assert!(matches!(read_file(&base.join("not-there.json")), Err(Refused::Unreadable(_))), "a file that is not there");
    assert!(matches!(read_file(&base), Err(Refused::Unreadable(_))), "a folder");
    let bytes = base.join("bytes.json");
    std::fs::write(&bytes, [0xff, 0xfe, 0x00, 0x80]).expect("a file");
    assert!(matches!(read_file(&bytes), Err(Refused::Unreadable(_))), "bytes that are no text");
    let big = base.join("big.json");
    let file = std::fs::File::create(&big).expect("a file");
    file.set_len(MOST_BYTES + 1).expect("a file of a length, with nothing written in it");
    drop(file);
    assert_eq!(read_file(&big), Err(Refused::TooLarge), "a file of more than the most is refused before it is read");
    let _ = std::fs::remove_dir_all(&base);
}
