//! A session that cannot be carried on whole (`fix202_carry_shown_twice`, t5, b866): the class of T3 Code's fixes for sessions that cannot be resumed,
//! forked, imported or recovered, put to the brief that a Thread that goes on with another agent hands over. Each test says in its name what the next agent
//! is told, and so what the person finds in the Thread afterwards: the card of a hop is made from this brief. No test starts an agent or reads a real session.
//! (What the Thread shows when the agent says it no longer has the session, or that another program holds it, is pinned where those states are:
//! `chat_states/failed_load_tests.rs`, `chat_states/carry_tests.rs`, `workspace/carried_thread_tests.rs`.)

use super::*;
use crate::acp::Detail;
use crate::chat::Tool;
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

fn origin() -> Origin {
    Origin { product: "Claude Code".into(), session: Some("s-1".into()), folder: "/work/proj".into(), branch: Some("main".into()) }
}

fn user(text: &str) -> Item {
    Item::User { text: text.into(), queued: false, files: Vec::new() }
}

fn tool(kind: &str, path: &str, state: ToolState) -> Item {
    Item::Tool(Tool {
        id: "1".into(),
        title: format!("{kind} {path}"),
        kind: kind.into(),
        state,
        details: vec![Detail::File(path.into())],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    })
}

fn brief_of(items: &[Item]) -> Brief {
    Brief::from(&View { origin: origin(), items, changed: &[] })
}

fn scratch(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("cursio-unresumable-{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn an_earlier_thread_with_nothing_in_it_is_a_brief_that_says_nothing_was_asked() {
    let brief = brief_of(&[]);
    assert_eq!((brief.asks, brief.goal.as_str(), brief.touched.len(), brief.last.as_str()), (0, "", 0, ""));
    let text = brief.to_markdown(DEFAULT_LIMIT);
    for says in ["Nothing was asked in the session.", "None were seen.", "(it said nothing)", "- Folder: /work/proj"] {
        assert!(text.contains(says), "the brief of an empty Thread says {says:?}:\n{text}");
    }
    assert!(!text.contains("What was asked after that"), "and it lists no later asks:\n{text}");
}

#[test]
fn an_earlier_thread_of_one_turn_gives_that_turn_once_as_the_goal_and_lists_no_later_asks() {
    let brief = brief_of(&[user("rename the tabs"), Item::Said("Renamed them.".into())]);
    assert_eq!((brief.asks, brief.asked.as_slice()), (1, &["rename the tabs".to_string()][..]));
    let text = brief.to_markdown(DEFAULT_LIMIT);
    assert_eq!(text.matches("rename the tabs").count(), 1, "the one ask is said once:\n{text}");
    assert!(!text.contains("What was asked after that"), "{text}");
    assert!(text.contains("> Renamed them."), "and where it stopped is what the agent said:\n{text}");
}

#[test]
fn a_call_that_never_ended_is_listed_as_touched_and_one_that_failed_or_was_stopped_is_not() {
    // The agent went away in the middle of a call (its session was cut): the file may be half written, so the next agent is told to look at it. A call
    // that failed, or that the person stopped, changed nothing that the brief should say.
    let items = [
        user("fix the lexer"),
        tool("edit", "/work/proj/src/lex.rs", ToolState::Running),
        tool("edit", "/work/proj/src/parse.rs", ToolState::Failed),
        tool("write", "/work/proj/src/stopped.rs", ToolState::Stopped),
    ];
    let brief = brief_of(&items);
    assert_eq!(brief.touched, ["src/lex.rs"]);
    let text = brief.to_markdown(DEFAULT_LIMIT);
    assert!(text.contains("- src/lex.rs\n") && !text.contains("parse.rs") && !text.contains("stopped.rs"), "{text}");
}

#[test]
fn a_file_that_the_agent_deleted_or_moved_is_named_once_and_the_brief_never_opens_it() {
    let items = [user("remove the old lexer"), tool("delete", "/work/proj/src/old_lex.rs", ToolState::Done), tool("move", "/work/proj/src/lexer.rs", ToolState::Done)];
    assert!(!Path::new("/work/proj/src/old_lex.rs").exists(), "the file is not there, and the brief is made all the same");
    // What git says changed (a deleted file shows there too) is the same file: it is not listed twice.
    let changed = ["/work/proj/src/old_lex.rs".to_string()];
    let brief = Brief::from(&View { origin: origin(), items: &items, changed: &changed });
    assert_eq!(brief.touched, ["src/old_lex.rs", "src/lexer.rs"]);
}

#[test]
fn a_message_of_a_picture_alone_is_an_ask_and_the_brief_names_the_picture() {
    // The person sent a picture with no words, and the agent answered it: the next agent is not told that nothing was asked.
    let picture = Item::User { text: String::new(), queued: false, files: vec!["/home/p/pasted/shot-1.png".into()] };
    let brief = brief_of(&[picture, Item::Said("I see the layout bug.".into())]);
    assert_eq!(brief.asks, 1, "a message of a picture is a message");
    let text = brief.to_markdown(DEFAULT_LIMIT);
    assert!(!text.contains("Nothing was asked in the session."), "{text}");
    assert!(text.contains("shot-1.png"), "the picture is named, by its file and not by its path:\n{text}");
    assert!(!text.contains("/home/p/pasted"), "{text}");
}

#[test]
fn a_session_file_whose_last_line_was_cut_gives_the_turns_before_it_and_guesses_nothing_of_the_cut() {
    let dir = scratch("cut-last");
    let file = dir.join("s.jsonl");
    let first = r#"{"type":"user","message":{"role":"user","content":"Fix the build"}}"#;
    let reply = r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Build is green."}]}}"#;
    let cut = r#"{"type":"user","message":{"role":"user","content":"And run the te"#;
    std::fs::write(&file, format!("{first}\n{reply}\n{cut}")).unwrap();
    let brief = read_file(Product::Claude, &file, origin(), &[]).expect("a file that is cut is read as far as it goes");
    assert_eq!((brief.asks, brief.goal.as_str(), brief.last.as_str()), (1, "Fix the build", "Build is green."));
    assert!(!brief.to_markdown(DEFAULT_LIMIT).contains("And run the te"), "the words of a line that is cut are not made into an ask");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_session_file_that_has_nothing_in_it_is_a_brief_of_nothing_and_not_a_failure() {
    let dir = scratch("empty");
    let file = dir.join("s.jsonl");
    std::fs::write(&file, "").unwrap();
    let brief = read_file(Product::Claude, &file, origin(), &[]).expect("a file with no lines is a session with nothing in it");
    assert_eq!((brief.asks, brief.goal.as_str()), (0, ""));
    // Only a cut line, nothing else: the same.
    std::fs::write(&file, r#"{"type":"user","message":{"role":"user","content":"Fix th"#).unwrap();
    let brief = read_file(Product::Claude, &file, origin(), &[]).expect("a file that is only a cut line is read");
    assert_eq!(brief.asks, 0);
    std::fs::remove_dir_all(dir).ok();
}

#[cfg(unix)]
#[test]
fn a_folder_a_pipe_or_a_link_to_nowhere_in_the_place_of_a_session_file_is_no_session_and_is_not_waited_for() {
    let dir = scratch("not-a-file");
    let folder = dir.join("folder.jsonl");
    std::fs::create_dir(&folder).unwrap();
    assert!(read_file(Product::Claude, &folder, origin(), &[]).is_none(), "a folder is not a session");

    let pipe = dir.join("pipe.jsonl");
    let c_pipe = std::ffi::CString::new(pipe.as_os_str().as_bytes()).unwrap();
    // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
    assert_eq!(unsafe { libc::mkfifo(c_pipe.as_ptr(), 0o600) }, 0, "a pipe for the test");
    assert!(read_file(Product::Claude, &pipe, origin(), &[]).is_none(), "a pipe nobody writes to is not waited for");

    let link = dir.join("link.jsonl");
    std::os::unix::fs::symlink(dir.join("nowhere.jsonl"), &link).unwrap();
    assert!(read_file(Product::Claude, &link, origin(), &[]).is_none(), "a link whose file is gone is no session");
    assert!(read_file(Product::Claude, &dir.join("never-was.jsonl"), origin(), &[]).is_none(), "and neither is a file that never was");
    std::fs::remove_dir_all(dir).ok();
}

/// What the test above says of a folder and of a file that never was, on a system that has no pipe or link to make in a test's own folder.
#[test]
fn a_folder_or_a_file_that_never_was_in_the_place_of_a_session_file_is_no_session() {
    let dir = scratch("not-a-file-anywhere");
    let folder = dir.join("folder.jsonl");
    std::fs::create_dir(&folder).unwrap();
    assert!(read_file(Product::Claude, &folder, origin(), &[]).is_none(), "a folder is not a session");
    assert!(read_file(Product::Claude, &dir.join("never-was.jsonl"), origin(), &[]).is_none(), "and neither is a file that never was");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn the_files_of_a_turn_that_was_undone_are_not_listed_as_touched_in_the_brief_of_a_fork_after_the_undo() {
    // Turn 1 changed lex.rs and was kept. Turn 2 changed parse.rs and the person undid it (`Undo All`, the folder has parse.rs as it was). The person
    // then asked again, and a hand-off or a fork is made from this Thread: the next agent must not be told that parse.rs was changed.
    let items = [
        user("fix the lexer"),
        tool("edit", "/work/proj/src/lex.rs", ToolState::Done),
        Item::Checkpoint { turn: 1, scope: "all".into(), root: "/work/proj".into(), files: 1 },
        user("and the parser"),
        tool("edit", "/work/proj/src/parse.rs", ToolState::Done),
        Item::Checkpoint { turn: 2, scope: "all".into(), root: "/work/proj".into(), files: 1 },
        Item::Undone { turn: 2, scope: "all".into(), again: false, words: "Undid it".into(), root: "/work/proj".into(), around: None },
        user("try the parser again, and smaller"),
    ];
    let brief = brief_of(&items);
    assert_eq!(brief.touched, ["src/lex.rs"], "parse.rs was put back by the undo, so the brief names only the file that is still changed");
}
