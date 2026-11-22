//! The name that a row of Claude Code wears (`build243_claude_session_names`): the name a person gave the session with `/rename`, else the short title that Claude Code wrote for it, else the
//! first words of the first message, which is what every row said before. A project's list, the list of every folder and the lookup of one session by its id read one file the same way, and a
//! file that holds a name and no message is still no row. A name that Claude Code wrote late in a file that is longer than the head stands in the last 64 KiB of it, which is read for names as well.
//!
//! `ai-title` is a line as Claude Code writes it into its files (`{"type":"ai-title","aiTitle":...,"sessionId":...}`), and the first message is a `user` line as it writes that. The two lines that
//! carry a person's own name, `customTitle` and `agentName`, are the shapes that Claude Code's own readers of a session file take. No recorded file is in hand that holds one, so they are
//! the readers' word for it set down here, and not a recorded line.

use super::claude::{claude_head, claude_head_to, claude_sessions, project_folder};
// The list of every folder is the window's: a build with no window has none (`sessions::everywhere`).
#[cfg(feature = "gui")]
use crate::sessions::earlier_everywhere;
use crate::sessions::{HEAD, Homes, Past, Product, Reach, TAIL, head_lines, homes_for_test, one_off, past_here, tail_lines};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
#[cfg(feature = "gui")]
use std::time::SystemTime;

const ID: &str = "5f2c0a10-1111-4222-8333-444455556666";

/// The folder that the sessions of these tests were begun in, as a whole path of the system that runs them.
fn work() -> PathBuf {
    PathBuf::from(crate::testkit::whole("/work/app"))
}

/// The person's first message, as Claude Code writes it.
fn user(said: &str) -> String {
    json!({ "type": "user", "cwd": work().to_string_lossy(), "message": { "role": "user", "content": said } }).to_string()
}

/// A line of the agent's: not a name, not a first message.
fn assistant(said: &str) -> String {
    json!({ "type": "assistant", "cwd": work().to_string_lossy(), "message": { "role": "assistant", "content": [{ "type": "text", "text": said }] } }).to_string()
}

/// The short title that Claude Code writes for a session, as it writes it.
fn ai_title(title: &str) -> String {
    json!({ "type": "ai-title", "aiTitle": title, "sessionId": ID }).to_string()
}

/// The name a person gave with `/rename`, in the shape that Claude Code's readers take for it (see the top of this file).
fn custom_title(title: &str) -> String {
    json!({ "type": "custom-title", "customTitle": title, "sessionId": ID }).to_string()
}

/// The name a session was given at its start, in the shape that Claude Code's readers take for it (see the top of this file).
fn agent_name(name: &str) -> String {
    json!({ "type": "agent-name", "agentName": name, "sessionId": ID }).to_string()
}

/// A name, as `ClaudeHead::shown` says it.
fn named(words: &str) -> Option<(String, bool)> {
    Some((words.to_string(), true))
}

/// The first words, as `ClaudeHead::shown` says them where there is no name.
fn plain(words: &str) -> Option<(String, bool)> {
    Some((words.to_string(), false))
}

/// What a row says of a session that has this title and this flag.
fn said_by(past: Option<Past>) -> Option<(String, bool)> {
    past.map(|past| (past.title, past.named))
}

/// A session file with these lines, in the folder of the project that `work()` is under a home of Claude Code that is this test's own.
struct Lab {
    home: PathBuf,
    root: PathBuf,
    file: PathBuf,
}

impl Lab {
    fn new(name: &str, lines: &[String]) -> Lab {
        let dir = crate::testkit::scratch::fresh(name);
        let home = dir.join("claude");
        let root = work();
        let folder = home.join("projects").join(project_folder(&root));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join(format!("{ID}.jsonl"));
        std::fs::write(&file, lines.join("\n") + "\n").unwrap();
        Lab { home, root, file }
    }

    /// Where the agents of this test keep what they remember: Claude Code's is the home above, the others' are not there.
    fn homes(&self) -> Homes {
        let dir = self.home.parent().unwrap();
        Homes::of(dir, Some(self.home.clone()), Some(dir.join("codex")), Some(dir.join("omp")), Some(dir.join("pi")))
    }

    /// The row of the list of the project that the session was begun in.
    fn in_the_project_list(&self) -> Option<(String, bool)> {
        said_by(claude_sessions(std::slice::from_ref(&self.root), &self.home, true, Reach::ALL).into_iter().find(|past| past.id == ID))
    }

    /// The row of the list of every folder.
    #[cfg(feature = "gui")]
    fn in_the_list_of_every_folder(&self) -> Option<(String, bool)> {
        said_by(earlier_everywhere(&self.homes(), 20, SystemTime::now()).into_iter().find(|past| past.id == ID))
    }

    /// The session looked up by its id, by a Thread that was begun in `begun_in`: found among the folders of that project when it is in one, else by the name of its file in every folder of the agent.
    fn by_its_id(&self, begun_in: &Path) -> Option<(String, bool)> {
        let _homes = homes_for_test(self.homes());
        said_by(past_here(Product::Claude, begun_in, ID))
    }

    /// A folder that the session was not begun in and that has no folder of its own among the agent's: the lookup by id goes on to every folder.
    fn elsewhere() -> PathBuf {
        PathBuf::from(crate::testkit::whole("/not/where/it/was/begun"))
    }

    /// What a row would say of the file as the lists read its head.
    fn shown(&self) -> Option<(String, bool)> {
        claude_head(&self.file).expect("a head").shown()
    }
}

/// What a row says of a file that has these lines.
fn shown(lines: &[String]) -> Option<(String, bool)> {
    Lab::new("claude-names", lines).shown()
}

#[test]
fn a_title_that_claude_wrote_after_the_first_message_is_the_name_of_the_row() {
    let lab = Lab::new("claude-names-ai", &[user("fix the footer that overflows"), assistant("Looking at it."), ai_title("Fix footer overflow")]);
    let head = claude_head(&lab.file).expect("a head");
    // What was asked first is still read: it is what a session with no name is called.
    assert_eq!(head.title.as_deref(), Some("fix the footer that overflows"));
    assert_eq!(head.name.as_deref(), Some("Fix footer overflow"));
    assert_eq!(head.shown(), named("Fix footer overflow"));
    assert_eq!(lab.in_the_project_list(), named("Fix footer overflow"));
}

#[test]
fn the_name_a_person_gave_comes_before_the_title_claude_wrote_whichever_was_written_last() {
    // `customTitle` and `agentName` are the reader's shapes and not lines of a recorded file (the top of this file).
    let first = user("fix the footer");
    assert_eq!(shown(&[first.clone(), ai_title("Fix footer overflow"), custom_title("The footer work")]), named("The footer work"));
    // Claude Code writes its own lines again near the end of a file: a title written after the rename does not take the rename back.
    assert_eq!(shown(&[first.clone(), custom_title("The footer work"), ai_title("Fix footer overflow")]), named("The footer work"));
    // Of each kind the last is the one: a second rename, a second title.
    assert_eq!(shown(&[first.clone(), custom_title("One"), custom_title("Two")]), named("Two"));
    assert_eq!(shown(&[first.clone(), ai_title("One"), ai_title("Two")]), named("Two"));
    // The name a session was given at its start is the person's own as well, and the later of the two is the one.
    assert_eq!(shown(&[first.clone(), agent_name("Named at the start")]), named("Named at the start"));
    assert_eq!(shown(&[first.clone(), agent_name("Early"), custom_title("Later")]), named("Later"));
    assert_eq!(shown(&[first.clone(), custom_title("Early"), agent_name("Later")]), named("Later"));
    assert_eq!(shown(&[first, ai_title("Claude's own"), agent_name("Hers")]), named("Hers"));
}

#[test]
fn a_file_with_no_name_is_called_by_its_first_words_and_is_not_named() {
    let others = [assistant("Done."), json!({ "type": "summary", "summary": "Not a name", "leafUuid": "x" }).to_string(), json!({ "type": "last-prompt", "lastPrompt": "x" }).to_string()];
    let mut lines = vec![user("fix the footer that overflows")];
    lines.extend(others);
    assert_eq!(shown(&lines), plain("fix the footer that overflows"));
    assert_eq!(Lab::new("claude-names-none", &lines).in_the_project_list(), plain("fix the footer that overflows"));
}

#[test]
fn a_name_with_no_words_in_it_is_no_name() {
    let first = user("fix the footer");
    for blank in ["", "   ", "\n\t \u{200e}"] {
        assert_eq!(shown(&[first.clone(), ai_title(blank)]), plain("fix the footer"), "{blank:?}");
        assert_eq!(shown(&[first.clone(), custom_title(blank)]), plain("fix the footer"), "{blank:?}");
        assert_eq!(shown(&[first.clone(), agent_name(blank)]), plain("fix the footer"), "{blank:?}");
    }
    // A blank line that comes after a name does not take it away, and a blank name of one kind leaves the other kind's.
    assert_eq!(shown(&[first.clone(), ai_title("Good"), ai_title("")]), named("Good"));
    assert_eq!(shown(&[first.clone(), ai_title("Good"), custom_title("  ")]), named("Good"));
    // What is not text at all is no name.
    for odd in [json!(5), json!(null), json!(true), json!(["a"]), json!({ "a": 1 })] {
        let line = json!({ "type": "ai-title", "aiTitle": odd, "sessionId": ID }).to_string();
        assert_eq!(shown(&[first.clone(), line]), plain("fix the footer"), "{odd}");
    }
}

#[test]
fn the_two_lists_and_the_lookup_by_its_id_say_the_same_of_one_file() {
    let said = |name: Option<&str>| {
        let mut lines = vec![user("fix the footer that overflows"), assistant("Looking at it.")];
        lines.extend(name.map(ai_title));
        Lab::new("claude-names-same", &lines)
    };
    for (lab, want) in [(said(Some("Fix footer overflow")), named("Fix footer overflow")), (said(None), plain("fix the footer that overflows"))] {
        assert_eq!(lab.in_the_project_list(), want, "the list of the project");
        #[cfg(feature = "gui")]
        assert_eq!(lab.in_the_list_of_every_folder(), want, "the list of every folder");
        assert_eq!(lab.by_its_id(&lab.root), want, "the lookup by its id, in the folders of the project it was begun in");
        assert_eq!(lab.by_its_id(&Lab::elsewhere()), want, "the lookup by its id that goes on to every folder");
    }
}

#[test]
fn a_name_and_no_plain_first_message_is_no_row_in_any_of_them() {
    let in_folder = |said: Value| json!({ "type": "user", "cwd": work().to_string_lossy(), "message": { "role": "user", "content": said } }).to_string();
    let meta = json!({ "type": "user", "isMeta": true, "cwd": work().to_string_lossy(), "message": { "role": "user", "content": "Caveat: the messages below were generated by the user" } }).to_string();
    let cases = [
        vec![ai_title("A name and nothing asked")],
        vec![custom_title("A name given and nothing asked")],
        vec![ai_title("A name"), meta],
        vec![in_folder(json!("<command-name>/clear</command-name>")), ai_title("A name")],
    ];
    for (at, lines) in cases.iter().enumerate() {
        let lab = Lab::new("claude-names-header", lines);
        assert_eq!(lab.shown(), None, "case {at}");
        assert_eq!(lab.in_the_project_list(), None, "case {at}: the list of the project");
        #[cfg(feature = "gui")]
        assert_eq!(lab.in_the_list_of_every_folder(), None, "case {at}: the list of every folder");
        assert_eq!(lab.by_its_id(&lab.root), None, "case {at}: the lookup by its id");
        assert_eq!(lab.by_its_id(&Lab::elsewhere()), None, "case {at}: the lookup by its id in every folder");
    }
}

#[test]
fn a_name_is_one_line_of_words_cut_whole_at_the_length_of_a_title() {
    // What a file says is shown in cards and menus, so no control character or turning mark of it reaches them.
    // MENDED to the new fact (`sessions::name_of` takes a whole escape sequence out, `escapes::without_escapes`): the colour code goes with its letters, so no `[31m` is left in a card.
    assert_eq!(shown(&[user("x"), ai_title("Fix\u{1b}[31m the\nfooter\t\u{202e}now")]), named("Fix the footer now"));
    // Every mark that turns text round is taken out, and not the one of the sample alone.
    for mark in ['\u{61c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'] {
        assert_eq!(shown(&[user("x"), ai_title(&format!("read{mark}this"))]), named("read this"), "U+{:04X}", u32::from(mark));
    }
    // Longer than a title: the cut leaves a family that it falls in out whole and says that it is a cut, as the first words do.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let long = format!("{}{family} and then some more words after it", "a".repeat(88));
    assert_eq!(shown(&[user("x"), ai_title(&long)]), named(&format!("{}\u{2026}", "a".repeat(88))));
    let plain_long = "word ".repeat(60);
    let (cut, is_name) = shown(&[user("x"), custom_title(&plain_long)]).expect("a row");
    assert!(is_name);
    assert_eq!(cut.chars().count(), 90, "{cut:?}");
    assert!(cut.ends_with("word\u{2026}"), "{cut:?}");
}

#[test]
fn a_one_off_keeps_its_first_words_so_that_the_lists_that_leave_it_out_still_know_it() {
    // The question of "Write for me" begins with a mark, and `one_off::hidden` tells such a session by it as well as by its folder: a name that Claude Code gave it must not hide it.
    let lab = Lab::new("claude-names-one-off", &[user(&format!("{} Write a release note for build 12", one_off::MARK)), ai_title("Release note for build 12")]);
    let row = claude_sessions(std::slice::from_ref(&lab.root), &lab.home, true, Reach::ALL).into_iter().next().expect("a row");
    assert!(row.title.starts_with(one_off::MARK), "{:?}", row.title);
    assert!(!row.named);
    assert!(one_off::hidden(&row), "it is not in the throwaway folder of a question here, so the first words are all that tell it");
    // Any other session with the same title is what it was given.
    let plain = Lab::new("claude-names-not-one-off", &[user("Write a release note for build 12"), ai_title("Release note for build 12")]);
    let row = claude_sessions(std::slice::from_ref(&plain.root), &plain.home, true, Reach::ALL).into_iter().next().expect("a row");
    assert_eq!((row.title.as_str(), row.named), ("Release note for build 12", true));
    assert!(!one_off::hidden(&row));
}

#[test]
fn a_name_is_found_wherever_it_stands_among_the_lines() {
    assert_eq!(shown(&[ai_title("Early name"), user("fix the footer")]), named("Early name"));
    assert_eq!(shown(&[user("fix the footer"), ai_title("Early name"), assistant("a"), assistant("b"), assistant("c")]), named("Early name"));
}

#[test]
fn a_line_that_only_looks_like_a_name_is_none() {
    let at = work();
    let at = at.to_string_lossy();
    // A message that quotes a line of the kind is a message: the first words are what it says.
    let quoted = r#"{"type":"ai-title","aiTitle":"Not a name"}"#;
    assert_eq!(shown(&[user(quoted)]), plain(quoted));
    assert_eq!(shown(&[user("customTitle and agentName and ai-title in a message"), assistant("customTitle")]), plain("customTitle and agentName and ai-title in a message"));
    // A message of a helper that carries its own `agentName` is no name for the session.
    let helper = json!({ "type": "user", "agentName": "researcher", "cwd": at, "message": { "role": "user", "content": "look into the cache" } }).to_string();
    assert_eq!(shown(&[helper]), plain("look into the cache"));
    // A title that is on a line of another kind is not Claude Code's title line.
    let other = json!({ "type": "summary", "aiTitle": "On the wrong line", "summary": "x" }).to_string();
    assert_eq!(shown(&[user("fix the footer"), other]), plain("fix the footer"));
    // A line that is not JSON, or is JSON of another shape, says nothing.
    for line in ["customTitle \"ai-title\" agentName", "[\"ai-title\"]", "\"ai-title\"", "{\"customTitle\": }"] {
        assert_eq!(shown(&[user("fix the footer"), line.to_string()]), plain("fix the footer"), "{line}");
    }
    // The line that has the key and no type is the reader's shape for the person's own name.
    let typeless = json!({ "agentName": "Typeless", "sessionId": ID }).to_string();
    assert_eq!(shown(&[user("fix the footer"), typeless]), named("Typeless"));
}

#[test]
fn a_line_longer_than_a_name_can_be_is_let_go_of() {
    // A message or the output of a tool is far longer than a name, and is not looked into for one.
    let huge = "x".repeat(64 * 1024);
    assert_eq!(shown(&[user("fix the footer"), ai_title(&huge)]), plain("fix the footer"));
    // A long name of a size that a person could have typed is a name, cut as every title is.
    let typed = "w".repeat(2_000);
    let (cut, is_name) = shown(&[user("fix the footer"), custom_title(&typed)]).expect("a row");
    assert!(is_name);
    assert_eq!(cut.chars().count(), 90);
}

// What stands at the end of a file that is longer than the head (row 1.2).

/// Lines of the agent's that are `size` bytes together at least: what stands between the first message and the end of a long session. Each is a line of about 2 KiB, short enough for the look
/// for a name to let it go, and a file of them is big at once.
fn filler(size: usize) -> Vec<String> {
    let line = assistant(&"x".repeat(2_000));
    vec![line.clone(); size / line.len() + 1]
}

#[test]
fn a_name_written_at_the_end_of_a_big_file_is_found_there() {
    for last in [custom_title("Named at the end"), ai_title("Named at the end")] {
        let mut lines = vec![user("fix the footer that overflows")];
        lines.extend(filler(500 * 1024));
        lines.push(last);
        let lab = Lab::new("claude-names-end", &lines);
        let size = std::fs::metadata(&lab.file).unwrap().len();
        // The head of a list is 384 KiB and the name stands past it.
        assert!(size > 500 * 1024, "{size}");
        assert_eq!(lab.shown(), named("Named at the end"));
        assert_eq!(lab.in_the_project_list(), named("Named at the end"));
        #[cfg(feature = "gui")]
        assert_eq!(lab.in_the_list_of_every_folder(), named("Named at the end"));
        // The lookup by its id has a head of 16 MiB that reads all of this file, so it finds the name where it stands: the lists and the lookup say the same.
        assert_eq!(lab.by_its_id(&lab.root), named("Named at the end"));
        assert_eq!(lab.by_its_id(&Lab::elsewhere()), named("Named at the end"));
    }
}

#[test]
fn a_name_that_stands_in_neither_end_of_a_big_file_is_not_looked_for_and_the_first_words_stay() {
    // It stands past a small head and a long way from the end: only the head and the last 64 KiB are read.
    let mut lines = vec![user("fix the footer that overflows")];
    lines.extend(filler(100 * 1024));
    lines.push(custom_title("Named in the middle"));
    lines.extend(filler(400 * 1024));
    let lab = Lab::new("claude-names-middle", &lines);
    let small = claude_head_to(&lab.file, 32 * 1024).expect("a head");
    assert_eq!((small.title.as_deref(), small.name.as_deref()), (Some("fix the footer that overflows"), None));
    assert_eq!(small.shown(), plain("fix the footer that overflows"));
    // The head of a list reaches it.
    assert_eq!(claude_head_to(&lab.file, HEAD).expect("a head").shown(), named("Named in the middle"));
}

#[test]
fn a_line_that_the_start_of_the_tail_cuts_in_two_is_no_name() {
    // A line of text and then, on the same line, the whole of a name line: the tail begins exactly on the `{` of the name line, and what stands from there is JSON that a reader of whole lines
    // would take for a name. It is the end of a longer line that is not whole, so it is not read.
    let ghost = custom_title("Ghost");
    let lines = [user("fix the footer that overflows"), format!("{}{ghost}", "g".repeat(3_000)), "x".repeat(TAIL as usize - ghost.len() - 2)];
    let lab = Lab::new("claude-names-cut", &lines);
    let bytes = std::fs::read(&lab.file).unwrap();
    assert!(bytes[bytes.len() - TAIL as usize..].starts_with(ghost.as_bytes()), "the tail must begin on the name line that the line above ends with");
    let head = claude_head_to(&lab.file, 1024).expect("a head");
    assert_eq!(head.name, None);
    assert_eq!(head.shown(), plain("fix the footer that overflows"));
}

#[test]
fn a_name_line_that_the_end_of_the_head_cuts_in_two_is_read_whole_from_the_tail() {
    // The head stops 20 bytes into the name line and lets that line go; the file is not longer than the tail, which begins where the file does and has the line whole.
    let mut lines = vec![user("fix the footer that overflows")];
    lines.extend(filler(6 * 1024));
    let before: usize = lines.iter().map(|line| line.len() + 1).sum();
    lines.push(custom_title("Cut by the head"));
    lines.extend(filler(2 * 1024));
    let lab = Lab::new("claude-names-straddle", &lines);
    let limit = (before + 20) as u64;
    assert!(!head_lines(&lab.file, limit).unwrap().iter().any(|line| line.contains("Cut by the head")), "the head must cut the name line");
    assert!(std::fs::metadata(&lab.file).unwrap().len() <= TAIL);
    let head = claude_head_to(&lab.file, limit).expect("a head");
    assert_eq!(head.title.as_deref(), Some("fix the footer that overflows"));
    assert_eq!(head.name.as_deref(), Some("Cut by the head"));
}

#[test]
fn the_tail_is_the_whole_lines_of_the_last_window_and_none_for_a_file_within_the_head() {
    let dir = crate::testkit::scratch::fresh("claude-names-tail-lines");
    let path = dir.join("lines.txt");
    // 6, 6, 8 and 6 bytes.
    std::fs::write(&path, "alpha\nbravo\ncharlie\ndelta\n").unwrap();
    let tail = |after: u64, window: u64| tail_lines(&path, after, window);
    let lines = |said: &[&str]| Some(said.iter().map(|line| line.to_string()).collect::<Vec<_>>());
    // A file that ends within what the head read has all its lines there.
    assert_eq!(tail(26, 10), None);
    assert_eq!(tail(27, 10), None);
    assert_eq!(tail(1 << 20, 10), None);
    // The window begins inside `charlie`: what is left of that line is no line.
    assert_eq!(tail(25, 10), lines(&["delta\n"]));
    // It begins on the first byte of a line, and that line is let go of all the same: it cannot be told from the end of a longer one.
    assert_eq!(tail(25, 6), lines(&[]));
    // A window as long as the file, or longer, begins where the file does, and every line of it is whole.
    assert_eq!(tail(25, 26), lines(&["alpha\n", "bravo\n", "charlie\n", "delta\n"]));
    assert_eq!(tail(0, 1 << 20), lines(&["alpha\n", "bravo\n", "charlie\n", "delta\n"]));
    // A window of nothing holds nothing, and a file that is not there is none.
    assert_eq!(tail(0, 0), lines(&[]));
    assert_eq!(tail_lines(&dir.join("not-there"), 0, 10), None);
    // A last line that has no end is kept: whether it is whole is for the reader of the line to tell.
    std::fs::write(&path, "alpha\nbravo\ncharlie").unwrap();
    assert_eq!(tail(10, 10), lines(&["charlie"]));
}

#[test]
fn a_last_line_with_no_end_is_a_name_when_it_is_whole_json_and_none_when_it_is_cut_short() {
    use std::io::Write;
    let name = custom_title("Named last");
    // An agent that is writing has not yet put the end of its line, and one that was ended while it wrote has left a part of it.
    for (end, want) in [(name.clone(), named("Named last")), (name[..name.len() - 12].to_string(), plain("fix the footer that overflows"))] {
        let mut lines = vec![user("fix the footer that overflows")];
        lines.extend(filler(HEAD as usize));
        let lab = Lab::new("claude-names-no-end", &lines);
        std::fs::OpenOptions::new().append(true).open(&lab.file).unwrap().write_all(end.as_bytes()).unwrap();
        assert_eq!(lab.shown(), want, "{end}");
    }
}

#[test]
fn the_end_of_a_file_is_read_for_its_names_and_not_for_what_was_asked_first() {
    // The first message is longer than the small head, so the head has neither the folder nor what was asked; the end has a later message of the person's and a name.
    let lines = [user(&"a".repeat(3_000)), user("a later question"), custom_title("Named at the end")];
    let lab = Lab::new("claude-names-names-only", &lines);
    let head = claude_head_to(&lab.file, 1024).expect("a head");
    assert_eq!(head.cwd, None);
    assert_eq!(head.title, None);
    assert_eq!(head.name.as_deref(), Some("Named at the end"));
    // A name and nothing asked is a header and no more.
    assert_eq!(head.shown(), None);
}

#[test]
fn a_head_longer_than_a_lists_reads_no_tail() {
    // The one session that is looked up by its id has a head of 16 MiB (`Reach::one`), far beyond `HEAD`: where that head does not reach a name, the end is not looked at either.
    let mut lines = vec![user("fix the footer that overflows")];
    lines.extend(filler(600 * 1024));
    lines.push(custom_title("Named at the end"));
    let lab = Lab::new("claude-names-long-head", &lines);
    assert_eq!(claude_head_to(&lab.file, HEAD).expect("a head").shown(), named("Named at the end"));
    assert_eq!(claude_head_to(&lab.file, HEAD + 1).expect("a head").shown(), plain("fix the footer that overflows"));
}

#[test]
fn the_letters_of_a_cyrillic_name_are_a_dash_each_in_the_folder_that_claude_keeps_a_project_in() {
    // Claude Code keeps a letter and a digit of the alphabet and makes a dash of every other character, one for each: a Windows path with a name like Иван is the folder
    // `C--Users------proj` (the colon, the slash, `Users`, then the slash, the four letters and the slash: six dashes), and the folder of a Unix path with a Cyrillic name is
    // as long as the name is.
    assert_eq!(project_folder(Path::new("C:\\Users\\Иван\\proj")), "C--Users------proj");
    assert_eq!(project_folder(Path::new("/home/anna/Проект")), "-home-anna-------");
    assert_eq!(project_folder(Path::new("D:\\work\\app")), "D--work-app");
}
