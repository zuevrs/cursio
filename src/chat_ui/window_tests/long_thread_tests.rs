//! Stand-in Threads of a hundred to six thousand four hundred turns, told the way a session that is loaded tells them: the history in batches, between the line that says how
//! much is coming and the word that says it is all there. The cost of a long Thread is to grow with what is in view and not with how long it is, and a test can say so only
//! with a Thread that is long: `long_thread_counts.rs` counts the work of each step of the window on these, at each size. Nothing here pins how anything looks.
//!
//! A turn is a question (with a picture in one of sixty-four), a thought, some work, an answer in one of five shapes and the line that ends it. Of the work: three short
//! commands, or two reads round an edit, or none; one turn in eight has a command that printed fifty kilobytes, one in sixteen has a helper with calls and words of its own,
//! and one in sixty-four has a call that printed a picture.

use super::follow_and_line::began;
use super::thought_line::ended;
use super::*;
use crate::chat::{ChatLog, HELPER_TEXT, How, Item, PreviewRow};
use std::path::{Path, PathBuf};

/// The sizes of the stand-in Threads, in turns.
pub(super) const SIZES: [usize; 4] = [100, 400, 1_600, 6_400];

/// What a call that printed a great deal gives: this many lines of this many bytes, together a little over fifty kilobytes.
const BIG_LINES: usize = 400;
const BIG_LINE: usize = 128;

/// The word that every question has.
pub(super) const COMMON: &str = "module";

/// The word that one answer only has, the answer of the turn `NEEDLE_TURN`: a search for it has one hit, far above the end of a long Thread.
pub(super) const NEEDLE: &str = "zeppelin";
pub(super) const NEEDLE_TURN: usize = 7;

/// How many turns are told together, as a replay tells what it has read in one go.
const TURNS_A_BATCH: usize = 8;

/// Where the pictures of the stand-in are written: a folder of this run's own.
fn pictures() -> PathBuf {
    crate::testkit::scratch::dir("long-thread")
}

/// A real picture, written once for every Thread that is built, and its path.
fn picture_file(name: &str, width: u32, height: u32) -> PathBuf {
    let path = pictures().join(name);
    if !path.exists() {
        let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
        std::fs::write(&path, crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).expect("a picture")).expect("the picture is written");
    }
    path
}

/// The two pictures a Thread has: the one the person sent and the one a call printed.
#[derive(Clone)]
pub(super) struct Shots {
    sent: PathBuf,
    printed: PathBuf,
}

pub(super) fn shots() -> Shots {
    Shots { sent: picture_file("sent.png", 300, 180), printed: picture_file("printed.png", 400, 250) }
}

fn question_of(n: usize) -> String {
    format!("Question {n}: why does {COMMON} {} fail its check on the second run, and what does the caller of step {} do with the rows it is given?", n % 97, n % 31)
}

fn thought_of(n: usize) -> String {
    format!("**Reading {COMMON} {}**\n\nI should look at how the rows are held before I change anything, and at what the caller does with them when they come back.", n % 97)
}

/// A paragraph of an answer, no two alike, of thirty-six to sixty-five words.
fn paragraph(turn: usize, n: usize) -> String {
    let words = 36 + (turn * 13 + n * 7) % 30;
    let said: Vec<String> = (0..words).map(|word| format!("word{}", (turn * 7 + n * 3 + word) % 97)).collect();
    let needle = if turn == NEEDLE_TURN && n == 0 { format!(" The {NEEDLE} is the one word that no other answer says.") } else { String::new() };
    format!("Paragraph {n} of answer {turn}: {}{needle}", said.join(" "))
}

const TABLE: &str = "| name | kind | size |\n|---|---|---|\n| alpha | list | 12 |\n| beta | map | 48 |\n| gamma | set | 7 |\n| delta | queue | 31 |";

const DIAGRAM: &str = "```mermaid\ngraph TD\n  A[Start] --> B{Done?}\n  B -->|yes| C[Ship]\n  B -->|no| A\n```";

fn code(lines: usize) -> String {
    let body: String = (0..lines).map(|n| format!("    let step_{n} = rows.iter().filter(|row| row.height > {n}.0).count();\n")).collect();
    format!("```rust\nfn walk(rows: &[Row]) -> usize {{\n{body}    rows.len()\n}}\n```")
}

/// The answer of a turn, of one of five shapes: prose, a table, code, a diagram, headings and lists. Each is more than 1,200 bytes.
fn answer_of(turn: usize) -> String {
    let p = |n: usize| paragraph(turn, n);
    match turn % 5 {
        0 => (0..9).map(p).collect::<Vec<_>>().join("\n\n"),
        1 => format!("{}\n\n{}\n\n{TABLE}\n\n{}\n\n{}\n\n- {}\n- {}\n- {}\n\n{}", p(0), p(1), p(2), p(3), p(4), p(5), p(6), p(7)),
        2 => format!("{}\n\n{}\n\n{}\n\n{}\n\n{}\n\n{}\n\n{}", p(0), p(1), code(9), p(2), code(40), p(3), p(4)),
        3 => format!("{}\n\n{}\n\n{}\n\n{DIAGRAM}\n\n{}\n\n{}\n\n{}", p(0), p(1), p(2), p(3), p(4), p(5)),
        _ => format!("## Plan {turn}\n\n- {}\n- {}\n- {}\n\n## Result\n\n{}\n\n{}\n\n{}\n\n{}", p(0), p(1), p(2), p(3), p(4), p(5), p(6)),
    }
}

/// A command that ran and printed `printed` lines.
fn command(id: &str, line: &str, printed: usize) -> Vec<Event> {
    let details = (0..printed).map(|n| Detail::Output(format!("line {n} of what {line} printed, with a few more words after it"))).collect();
    vec![began(id, line, "execute"), Event::ToolEnded { id: id.into(), title: line.into(), ok: true, details, stopped: false }]
}

fn reading(id: &str, path: &str) -> Vec<Event> {
    let title = format!("Read {path}");
    vec![began(id, &title, "read"), ended(id, &title)]
}

fn editing(id: &str, path: &str) -> Vec<Event> {
    let title = format!("Edit {path}");
    let details = vec![
        Detail::File(path.into()),
        Detail::Same("fn rows(&self) -> usize {".into()),
        Detail::Removed("    self.items.len()".into()),
        Detail::Added("    self.items.len() + self.blocks".into()),
        Detail::Same("}".into()),
    ];
    vec![began(id, &title, "edit"), Event::ToolEnded { id: id.into(), title, ok: true, details, stopped: false }]
}

/// A command that printed fifty kilobytes: the tail goes with the end of the call and the lines that were printed come after it, as an agent tells them.
fn flood(id: &str, n: usize) -> Vec<Event> {
    let title = format!("cargo test {COMMON}_{}", n % 97);
    let lines: Vec<Detail> = (0..BIG_LINES).map(|k| Detail::Output(format!("{:<BIG_LINE$}", format!("test {COMMON}_{k} of {title} ... ok, {}", "x".repeat(k % 17))))).collect();
    let tail = lines[lines.len() - 3..].to_vec();
    vec![began(id, &title, "execute"), Event::ToolEnded { id: id.into(), title, ok: true, details: tail, stopped: false }, Event::Output { id: id.into(), lines }]
}

/// A helper with an assignment, two calls and words of its own, that ends with what it found.
fn helper(id: &str, n: usize) -> Vec<Event> {
    let title = format!("Map the callers of step {}", n % 31);
    let call = |k: usize| {
        let (call_id, call_title) = (format!("{id}-{k}"), format!("Read src/step_{}.rs", (n + k) % 31));
        vec![
            Event::ToolBegan { id: call_id.clone(), title: call_title.clone(), kind: "read".into(), parent: Some(id.into()), agent: None, args: None },
            Event::ToolEnded { id: call_id, title: call_title, ok: true, details: Vec::new(), stopped: false },
        ]
    };
    let mut told = vec![
        Event::ToolBegan { id: id.into(), title: title.clone(), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None },
        Event::Assigned { id: id.into(), text: format!("Find every caller of step {} and say what each of them does with its rows.", n % 31) },
    ];
    told.extend(call(0));
    told.extend(call(1));
    let words_id = format!("{id}-words");
    let words = format!("Three callers of step {}: each of them copies the rows it is given before it reads them.", n % 31);
    told.push(Event::ToolBegan { id: words_id.clone(), title: String::new(), kind: HELPER_TEXT.into(), parent: Some(id.into()), agent: None, args: None });
    told.push(Event::ToolEnded { id: words_id, title: String::new(), ok: true, details: vec![Detail::Output(words)], stopped: false });
    told.push(Event::ToolEnded { id: id.into(), title, ok: true, details: vec![Detail::Output("Three callers, and each of them copies the rows.".into())], stopped: false });
    told
}

/// A call of a server's tool whose output is a picture.
fn shot(id: &str, picture: &Path) -> Vec<Event> {
    let title = "mcp__cursio__screen_screenshot";
    let line = Detail::Output(format!("![image]({})", crate::testkit::file_address(picture)));
    vec![
        Event::ToolBegan { id: id.into(), title: title.into(), kind: "other".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: vec![Detail::Output("window 12, 720x450".into()), line], stopped: false },
    ]
}

/// The events of turn `n`.
pub(super) fn turn_events(n: usize, shots: &Shots) -> Vec<Event> {
    let files = if n.is_multiple_of(64) { vec![shots.sent.to_string_lossy().into_owned()] } else { Vec::new() };
    let mut told = vec![Event::User { text: question_of(n), queued: false, files }, Event::Started, Event::Thought { text: thought_of(n) }];
    let id = |k: usize| format!("t{n}-{k}");
    match n % 3 {
        0 => (0..3).for_each(|k| told.extend(command(&id(k), &format!("cargo test case_{n}_{k}"), 4 + 8 * k))),
        1 => {
            told.extend(reading(&id(0), "src/list.rs"));
            told.extend(editing(&id(1), "src/list.rs"));
            told.extend(reading(&id(2), "src/rows.rs"));
        }
        _ => {}
    }
    if n % 8 == 3 {
        told.extend(flood(&id(4), n));
    }
    if n % 16 == 5 {
        told.extend(helper(&id(5), n));
    }
    if n % 64 == 9 {
        told.extend(shot(&id(6), &shots.printed));
    }
    told.push(Event::Said { text: answer_of(n), fresh: true });
    told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 7 });
    if n % 3 == 1 {
        told.push(Event::Checkpoint { turn: n as u32 + 1, scope: "chat".into(), root: "/nowhere/project".into(), files: 1 });
    }
    told
}

/// The events of call number `k` of a turn that goes on: a read, an edit or a command in turn, a thought before every twelfth and a word on what comes next after every twentieth.
pub(super) fn call_events(k: usize) -> Vec<Event> {
    let (id, path) = (format!("l{k}"), format!("src/step_{}.rs", k % 31));
    let mut told = Vec::new();
    if k.is_multiple_of(12) {
        told.push(Event::Thought { text: thought_of(k) });
    }
    match k % 3 {
        0 => told.extend(reading(&id, &path)),
        1 => told.extend(editing(&id, &path)),
        _ => told.extend(command(&id, &format!("cargo test case_{k}"), 6)),
    }
    if k % 20 == 19 {
        told.push(Event::Said { text: paragraph(k, 0), fresh: true });
    }
    told
}

/// A turn that goes on: the question, and `calls` calls that follow it, with no end to the turn.
pub(super) fn long_turn_events(calls: usize) -> Vec<Event> {
    let mut told = vec![Event::User { text: question_of(0), queued: false, files: Vec::new() }, Event::Started];
    told.extend((0..calls).flat_map(call_events));
    told
}

/// The whole history of `turns` turns, told in the batches that a replay gives: each batch is a few turns whole.
pub(super) fn history_batches(turns: usize) -> Vec<Vec<Event>> {
    let shots = shots();
    (0..turns).step_by(TURNS_A_BATCH).map(|first| (first..(first + TURNS_A_BATCH).min(turns)).flat_map(|n| turn_events(n, &shots)).collect()).collect()
}

/// How many of the last turns a preview of a session says: the window reads the end of the session's file while the agent is on its way, and no more than a few exchanges of it.
pub(super) const PREVIEW_TURNS: usize = 8;

/// What the window reads from the end of the session's file while the agent starts: the questions and the answers of the last turns, as words and nothing else.
pub(super) fn preview_rows(turns: usize) -> Vec<PreviewRow> {
    (turns.saturating_sub(PREVIEW_TURNS)..turns)
        .flat_map(|n| [PreviewRow { user: true, text: question_of(n), at: None }, PreviewRow { user: false, text: answer_of(n), at: None }])
        .collect()
}

/// What the agent says before the history comes: it is not ready, and it says how much is coming.
pub(super) fn before_the_history(events: usize) -> Vec<Event> {
    vec![Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: false, session: Some("s1".into()) }, Event::Loading { total: events as u64 }]
}

/// What it says when the history is all there: it is ready, and it went back to a session that it told.
pub(super) fn after_the_history(events: usize) -> Vec<Event> {
    vec![Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }, Event::Resumed { loaded: true, told: events as u64 }]
}

/// What a stand-in Thread holds, as `shape.tsv` says it for each size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Shape {
    pub turns: usize,
    pub events: usize,
    pub items: usize,
    pub users: usize,
    pub thoughts: usize,
    pub answers: usize,
    pub answer_bytes: usize,
    pub tools: usize,
    pub floods: usize,
    pub tool_bytes: usize,
    pub helpers: usize,
    pub pictures: usize,
}

impl Shape {
    pub(super) const HEAD: &'static str = "turns\tevents\titems\tusers\tthoughts\tanswers\tanswer_kb\ttools\tfloods\ttool_kb\thelpers\tpictures";

    pub(super) fn row(&self) -> String {
        let kb = |bytes: usize| bytes.div_ceil(1024);
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.turns,
            self.events,
            self.items,
            self.users,
            self.thoughts,
            self.answers,
            kb(self.answer_bytes),
            self.tools,
            self.floods,
            kb(self.tool_bytes),
            self.helpers,
            self.pictures
        )
    }
}

/// What the rows of `log` hold, counted by walking them once.
pub(super) fn shape_of(log: &ChatLog, turns: usize, events: usize) -> Shape {
    let mut shape = Shape { turns, events, items: log.items.len(), ..Shape::default() };
    let output_bytes = |details: &[Detail]| -> usize { details.iter().map(|detail| if let Detail::Output(line) = detail { line.len() } else { 0 }).sum() };
    for item in log.items.iter() {
        match item {
            Item::User { files, .. } => {
                shape.users += 1;
                shape.pictures += usize::from(!files.is_empty());
            }
            Item::Thought(_) => shape.thoughts += 1,
            Item::Said(text) => {
                shape.answers += 1;
                shape.answer_bytes += text.len();
            }
            Item::Tool(tool) => {
                shape.tools += 1;
                let bytes = output_bytes(&tool.details).max(output_bytes(&tool.whole));
                shape.tool_bytes += bytes;
                shape.floods += usize::from(output_bytes(&tool.whole) >= BIG_LINES * BIG_LINE);
                shape.helpers += usize::from(tool.agent.is_some());
                shape.pictures += usize::from(tool.details.iter().any(|detail| matches!(detail, Detail::Output(line) if crate::chat::picture_address(line).is_some())));
            }
            _ => {}
        }
    }
    shape
}

/// A log that was told the history of `turns` turns the way a session that is loaded tells it, and how many events that took.
pub(super) fn told_log(turns: usize) -> (ChatLog, usize) {
    let batches = history_batches(turns);
    let events: usize = batches.iter().map(Vec::len).sum();
    let mut log = ChatLog::default();
    for event in before_the_history(events).into_iter().chain(batches.into_iter().flatten()).chain(after_the_history(events)) {
        log.apply(event);
    }
    (log, events)
}

/// A Thread of `turns` turns that are alike from the first to the last (a question, a read, an answer, the end of the turn): what one more of them costs is the same in any of them, so
/// a cost that is more in a Thread of more turns is a cost of how long the Thread is.
pub(super) fn plain_log(turns: usize) -> ChatLog {
    let mut log = ChatLog::default();
    for n in 0..turns {
        log.apply(Event::User { text: format!("Question {n}: what does step {} do with its rows?", n % 7), queued: false, files: Vec::new() });
        log.apply(Event::Started);
        for event in reading(&format!("p{n}"), "src/list.rs") {
            log.apply(event);
        }
        log.apply(Event::Said { text: format!("Answer {n}: it reads the list and gives it back."), fresh: true });
        log.apply(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    }
    log
}

#[test]
fn a_stand_in_thread_holds_each_thing_that_a_long_thread_holds_and_a_long_one_holds_as_many_again() {
    let (small, small_events) = told_log(SIZES[0]);
    let (large, large_events) = told_log(SIZES[1]);
    let (small, large) = (shape_of(&small, SIZES[0], small_events), shape_of(&large, SIZES[1], large_events));
    assert_eq!((small.users, small.thoughts, small.answers), (SIZES[0], SIZES[0], SIZES[0]), "{small:?}");
    assert!(small.floods >= SIZES[0] / 8 - 1, "a turn in eight has a command that printed fifty kilobytes: {small:?}");
    assert!(small.tool_bytes >= small.floods * BIG_LINES * BIG_LINE, "{small:?}");
    assert!(small.helpers >= SIZES[0] / 16 - 1, "a turn in sixteen has a helper: {small:?}");
    assert!(small.pictures >= 2, "a picture that the person sent and one that a call printed: {small:?}");
    assert_eq!(small.row().split('\t').count(), Shape::HEAD.split('\t').count(), "a row of the table has a cell for each name of its head");
    // The Thread of four times the turns holds four times of each thing, give or take the turns that the pattern of the work has not come round to.
    for (name, one, other) in [
        ("items", small.items, large.items),
        ("answers", small.answers, large.answers),
        ("floods", small.floods, large.floods),
        ("helpers", small.helpers, large.helpers),
        ("events", small.events, large.events),
    ] {
        let (low, high) = (one * 4 * 9 / 10, one * 4 * 11 / 10);
        assert!((low..=high).contains(&other), "{name}: {one} in {} turns and {other} in {}", SIZES[0], SIZES[1]);
    }
}

#[test]
fn the_history_of_a_stand_in_thread_is_told_the_same_each_time_and_in_whole_turns() {
    let (first, second) = (history_batches(40), history_batches(40));
    assert_eq!(first, second, "the same turns each time, so that two runs count the same work");
    for batch in &first {
        assert!(matches!(batch.first(), Some(Event::User { .. })), "a batch begins at the question of a turn: {:?}", batch.first());
        assert!(matches!(batch.last(), Some(Event::Done { .. } | Event::Checkpoint { .. })), "and ends where a turn ends: {:?}", batch.last());
    }
    let words: Vec<usize> = first.iter().flatten().filter(|event| matches!(event, Event::Said { text, .. } if text.contains(NEEDLE))).map(|_| 1).collect();
    assert_eq!(words.len(), 1, "the needle is in one answer only");
}

#[test]
fn the_preview_of_a_stand_in_thread_says_the_words_of_its_last_turns_as_the_history_says_them() {
    let rows = preview_rows(40);
    assert_eq!(rows.len(), PREVIEW_TURNS * 2);
    assert_eq!(rows.iter().filter(|row| row.user).count(), PREVIEW_TURNS);
    let (log, _) = told_log(40);
    let said: Vec<&str> = log.items.iter().filter_map(|item| if let Item::Said(text) = item { Some(text.as_str()) } else { None }).collect();
    for row in rows.iter().filter(|row| !row.user) {
        assert!(said.contains(&row.text.as_str()), "an answer of the preview is an answer of the history, word for word, so that the swap finds the place it stood in");
    }
    assert!(preview_rows(3).len() == 6, "a Thread of fewer turns than a preview says is all of it said");
}
