//! No flash in the scenes that a Thread lives through (`pack_thread_no_flicker_measured_1203`, the owner's A1223c: «баг с миганием сообщений в треде никуда не пропал», the fifth
//! ask after A794, A817, A979k, A1143 and A1201g, each of which mended what one recording showed and had nothing that SAW the next). Each scene tells a window what an agent tells it,
//! the way an agent's stream comes (a piece of one to three words in about two frames of three, the line of the work beating once a second), draws a frame every 16.7 ms, and
//! writes down after each frame where every row of the Thread, the field, the way back to the latest, the thumb and the line of the work stood and how clear it was
//! (`flash_frames`). The detector then says what vanished and came back (FLASH), what moved against its neighbour (JUMP), what stood for fewer than three frames (BLINK) and what
//! made the list taller and shorter again within five frames (REFLOW).
//!
//! The rule of the zone is `ALLOWED_FLASHES`: what a scene may still show, with one reason on each line. A scene must show EXACTLY what the table says of it, no more and no less, so
//! that the table only shrinks (a mend that takes a line's cause away makes the test say that the line is to go). The table is EMPTY and `MEASURING` is true for now: the scenes
//! only measure, they say what they show and fail on nothing (writing the table was left out on purpose, so a scene that passes here proves no absence of a flash).
//! `CURSIO_FLASH_DIR=DIR` makes a run write, for each scene, its findings (`SCENE.jsonl`) and every frame it drew (`SCENE.frames.jsonl`) into DIR: that is how the file of the
//! measure is made. The frames are counted, not timed, so the run may be measured on any machine.

use super::effort_card_frames::bring_to_front;
use super::follow_and_line::began;
use super::scroll_scan::{FRAME, Wheel, done, finished, user};
use super::*;
use crate::chat::{AskKind, Detail};
use crate::chat_ui::code_blocks::SaidStore;
use crate::chat_ui::flash_frames::{Found, Recorder, events, family, frames_jsonl, jsonl, kinds, ranked_events, row_key};
use std::collections::{BTreeMap, VecDeque};

/// The pane of every scene: wide enough for the Thread to be at its full measure, tall enough for several rows.
pub(super) const PANE: (f32, f32) = (860.0, 640.0);

/// What a scene may still show: the scene, the kind (`flash`, `jump`, `blink`, `reflow`), the element (`row:answer` is a row of an answer, `row:tool` a row of a call, a probe name
/// without its numbers for the rest), how many times in the scene and why it is not mended. It only shrinks.
const ALLOWED_FLASHES: &[(&str, &str, &str, usize, &str)] = &[];

/// True while `ALLOWED_FLASHES` is empty: a scene says what it shows and is not judged. The table is written from a run of the scenes with `CURSIO_FLASH_DIR` set, and this goes
/// false in the commit that writes it.
const MEASURING: bool = true;

// ---- the stage ---------------------------------------------------------------------------------------------------------------------------

/// The rows are named for the scene (`flash_frames::want`), and not any more when it ends, also when it fails.
struct Wanting;

impl Wanting {
    fn on() -> Self {
        crate::chat_ui::flash_frames::want(true);
        Self
    }
}

impl Drop for Wanting {
    fn drop(&mut self) {
        crate::chat_ui::flash_frames::want(false);
    }
}

/// A small counter that is the same in every run: the pace of a stream is a fact of a scene and not a roll of dice.
pub(super) struct Rng(pub(super) u64);

impl Rng {
    pub(super) fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// The pieces in which a model's stream comes: a word with the white space after it, one to three words to a piece. Put together they are the text.
pub(super) fn pieces_of(text: &str, rng: &mut Rng) -> VecDeque<String> {
    let mut words: Vec<String> = Vec::new();
    let (mut word, mut spaced) = (String::new(), false);
    for ch in text.chars() {
        if !ch.is_whitespace() && spaced {
            words.push(std::mem::take(&mut word));
            spaced = false;
        }
        spaced |= ch.is_whitespace();
        word.push(ch);
    }
    if !word.is_empty() {
        words.push(word);
    }
    let mut pieces = VecDeque::new();
    let mut at = 0;
    while at < words.len() {
        let end = (at + 1 + rng.below(3) as usize).min(words.len());
        pieces.push_back(words[at..end].concat());
        at = end;
    }
    pieces
}

/// `text` cut at the first space at or after `at` bytes: the head ends where a word does, and the tail goes on from there.
pub(super) fn cut(text: &str, at: usize) -> (&str, &str) {
    let end = text[at..].find(' ').map_or(text.len(), |rel| at + rel);
    text.split_at(end)
}

/// A window of a Thread that is told by hand what an agent tells it, and that writes down what each frame drew.
pub(super) struct Stage {
    pub(super) handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    pub(super) view: Entity<ChatView>,
    pub(super) rec: Recorder,
    _wanting: Wanting,
    _clock: crate::widgets::TestStepClockGuard,
    _guard: WindowGuard,
}

/// How a window of a Thread is made for a `Stage`: the function opens it with the history it is given.
type OpensWindow = fn(&mut TestAppContext, bool, Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>);

impl Stage {
    /// The Thread has what was said before, is `size` points big and is in front. Nothing is drawn.
    pub(super) fn open(cx: &mut TestAppContext, history: Vec<Event>, size: (f32, f32)) -> Stage {
        Stage::open_in(cx, history, size, chat_window)
    }

    /// The same, in the look that a person has by default: a run of calls is one closed line (`Calls::Grouped`), where a window of a test has a row for each call.
    pub(super) fn open_grouped(cx: &mut TestAppContext, history: Vec<Event>, size: (f32, f32)) -> Stage {
        Stage::open_in(cx, history, size, grouped_window)
    }

    fn open_in(
        cx: &mut TestAppContext,
        history: Vec<Event>,
        (width, height): (f32, f32),
        make: OpensWindow,
    ) -> Stage {
        let wanting = Wanting::on();
        let clock = crate::widgets::step_clock_in_test();
        let (guard, handle, terminal, view) = make(cx, true, history);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(height)));
            window.bounds_changed(cx);
        })
        .expect("the window is open");
        bring_to_front(cx, handle);
        Stage { handle, terminal, view, rec: Recorder::default(), _wanting: wanting, _clock: clock, _guard: guard }
    }

    /// What the agent tells, heard by the window. No frame is drawn.
    pub(super) fn tell(&self, cx: &mut TestAppContext, events: &[Event]) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
            self.view.update(cx, |view, cx| view.sync(cx));
        });
    }

    /// One frame of a screen of 60 Hz: the clocks go on by a frame, what waited for it runs, the window draws, and what it drew is written down.
    pub(super) fn frame(&mut self, cx: &mut TestAppContext) {
        crate::widgets::advance_clock(FRAME);
        cx.executor().advance_clock(FRAME);
        cx.run_until_parked();
        // No frame is open in a window test: the names of the frame before go, and what is drawn now is named again.
        crate::probe::forget();
        cx.update_window(self.handle, |_, window, cx| {
            self.view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
        let ms = crate::widgets::clock_ms();
        let note = self.in_view(cx);
        let rec = &mut self.rec;
        cx.update(|cx| rec.look(ms, cx));
        if let Some(frame) = rec.frames.last_mut() {
            frame.note = note;
        }
    }

    /// How much of the answer that is paced is in view, and the last words of it: the item, the bytes and the end of the text, for the frames file, where a flash is read against what the
    /// answer was saying in that frame.
    fn in_view(&self, cx: &mut TestAppContext) -> Option<String> {
        cx.update(|cx| {
            let view = self.view.read(cx);
            // What the page of the sent message and the room under the last row were in the frame: the row it is held on, whether its rows fill the box, how much of the last row is room,
            // and the room that the rows were laid out with (the frames file reads a move of the end against them).
            let page = &view.rest.top.shared;
            let card = view.spans.borrow().pinned().map_or("-".to_string(), |item| item.to_string());
            let state = format!("page={:?}/{}/{:.1} laid={:.1} card={card}", page.row(), page.full(), page.room(), view.rest.marks.room_laid());
            let said = (|| {
                let (ix, bytes) = view.said_blocks.cut()?;
                let Some(crate::chat::Item::Said(text)) = self.terminal.read(cx).chat()?.items.get(ix) else { return None };
                let shown = text.get(..bytes).unwrap_or(text);
                let tail: String = shown.chars().rev().take(56).collect::<Vec<_>>().into_iter().rev().collect();
                Some(format!("{ix}:{bytes}:{}", tail.replace('\n', "\\n")))
            })();
            Some(match said {
                Some(said) => format!("{said} {state}"),
                None => state,
            })
        })
    }

    pub(super) fn frames(&mut self, cx: &mut TestAppContext, n: usize) {
        for _ in 0..n {
            self.frame(cx);
        }
    }

    /// The pane is made `width` by `height`, and a frame is drawn.
    pub(super) fn sized(&mut self, cx: &mut TestAppContext, width: f32, height: f32) {
        cx.update_window(self.handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(width), px(height)));
            window.bounds_changed(cx);
        })
        .expect("the window is open");
        self.frame(cx);
    }

    /// The reader writes `words` in the field and sends them, as in a window; the agent takes the message in (or, with `queued`, keeps it for after the turn).
    pub(super) fn send(&mut self, cx: &mut TestAppContext, words: &str, queued: bool) {
        cx.update_window(self.handle, |_, window, cx| {
            self.view.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
                view.empty = false;
                view.send(window, cx);
            });
        })
        .expect("the window is open");
        if queued {
            self.tell(cx, &[Event::User { text: words.into(), queued: true, files: Vec::new() }]);
        } else {
            self.tell(cx, &[user(words), Event::Started]);
        }
        self.frames(cx, 2);
    }

    /// The reader writes `words` in the field and does not send them.
    fn types(&mut self, cx: &mut TestAppContext, words: &str) {
        cx.update_window(self.handle, |_, window, cx| {
            self.view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(words, window, cx)));
        })
        .expect("the window is open");
        self.frames(cx, 2);
    }

    /// The hand turns the wheel once over the middle of the list.
    pub(super) fn wheel(&mut self, cx: &mut TestAppContext, by: f32) {
        let (x, y, w, h, ..) = crate::probe::drawn_of("chat-transcript").expect("the list was drawn");
        let at = (x + w / 2.0, y + h / 2.0);
        cx.update_window(self.handle, |_, window, cx| window.dispatch_event(Wheel::Pixels(by).event(at), cx)).expect("the window is open");
        self.frame(cx);
    }

    /// The pointer moves to a point of the window (in points) and rests there: a frame is drawn.
    pub(super) fn point(&mut self, cx: &mut TestAppContext, at: (f32, f32)) {
        cx.update_window(self.handle, |_, window, cx| {
            let moved = gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(at.0), px(at.1)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() };
            window.dispatch_event(gpui_kit::PlatformInput::MouseMove(moved), cx);
        })
        .expect("the window is open");
        self.frame(cx);
    }

    /// The agent says `text` in pieces as a stream comes, with the line of the work beating each second; `fresh` for the first piece of a new message.
    pub(super) fn stream(&mut self, cx: &mut TestAppContext, text: &str, seed: u64, mut fresh: bool) {
        let mut rng = Rng(seed);
        let mut pieces = pieces_of(text, &mut rng);
        let mut frame = 0u64;
        while !pieces.is_empty() {
            if rng.below(3) != 0
                && let Some(piece) = pieces.pop_front()
            {
                self.tell(cx, &[Event::Said { text: piece, fresh }]);
                fresh = false;
            }
            self.frame(cx);
            frame += 1;
            if frame.is_multiple_of(60) {
                self.tell(cx, &[Event::Working { doing: None, secs: frame / 60 }]);
            }
        }
    }

    /// The model thinks `text` in pieces as a stream comes, at the pace of `stream`: a thought grows in its own row, and the next one after a call is a row of its own.
    fn think(&mut self, cx: &mut TestAppContext, text: &str, seed: u64) {
        let mut rng = Rng(seed);
        let mut pieces = pieces_of(text, &mut rng);
        while !pieces.is_empty() {
            if rng.below(3) != 0
                && let Some(piece) = pieces.pop_front()
            {
                self.tell(cx, &[Event::Thought { text: piece }]);
            }
            self.frame(cx);
        }
    }

    /// The turn is over: the footer comes, and what eases in has the time to.
    pub(super) fn end(&mut self, cx: &mut TestAppContext) {
        self.tell(cx, &[done()]);
        self.frames(cx, 50);
    }
}

// ---- what is judged --------------------------------------------------------------------------------------------------------------------

/// What an element is called in the table: a row by what it is, anything else by its probe name without the numbers.
fn label(name: &str, kinds: &BTreeMap<String, &'static str>) -> String {
    match row_key(name) {
        Some(_) => format!("row:{}", kinds.get(name).copied().unwrap_or("?")),
        None => family(name),
    }
}

/// How many events of each kind there were in the scene, for each lead element (`ranked_events`).
fn counted(found: &[Found]) -> BTreeMap<(String, String), usize> {
    let kinds = kinds();
    let mut counts = BTreeMap::new();
    for (kind, lead, n) in ranked_events(&events(found), |name| label(name, &kinds)) {
        counts.insert((kind.word().to_string(), lead), n);
    }
    counts
}

/// What the table allows of the scene.
fn allowed(scene: &str) -> BTreeMap<(String, String), usize> {
    ALLOWED_FLASHES.iter().filter(|row| row.0 == scene).map(|row| ((row.1.to_string(), row.2.to_string()), row.3)).collect()
}

/// The scene is written out where `CURSIO_FLASH_DIR` says, and its findings are what the table says of it.
fn judge(scene: &str, stage: &Stage) {
    let found = stage.rec.found();
    if let Ok(dir) = std::env::var("CURSIO_FLASH_DIR") {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(format!("{dir}/{scene}.jsonl"), jsonl(&found, &kinds()));
        let _ = std::fs::write(format!("{dir}/{scene}.frames.jsonl"), frames_jsonl(&stage.rec.frames));
    }
    let seen = counted(&found);
    eprintln!("flashes in {scene}: {} frames, {} findings, {} events", stage.rec.frames.len(), found.len(), events(&found).len());
    for ((kind, element), n) in &seen {
        eprintln!("  {kind:<7} {element}: {n}");
    }
    let table = allowed(scene);
    let mut wrong = Vec::new();
    for (key, n) in &seen {
        if table.get(key) != Some(n) {
            wrong.push(format!("{} of {} {n} times, the table says {}", key.0, key.1, table.get(key).copied().unwrap_or(0)));
        }
    }
    for (key, n) in &table {
        if !seen.contains_key(key) {
            wrong.push(format!("{} of {} is allowed {n} times and is not seen any more: the line is to go out of ALLOWED_FLASHES", key.0, key.1));
        }
    }
    let first: Vec<String> =
        events(&found).iter().take(14).map(|one| format!("frame {} ({} ms) {} of {}: {}", one.frame, one.ms, one.kind.word(), one.elements.join(" "), one.why)).collect();
    if MEASURING {
        eprintln!("{scene}: measured, not judged yet ({} lines of the table differ)\n{}", wrong.len(), first.join("\n"));
        return;
    }
    assert!(wrong.is_empty(), "{scene}: {}\n{}", wrong.join("; "), first.join("\n"));
}

// ---- the scenes ----------------------------------------------------------------------------------------------------------------------------

/// An answer of the length and the parts that a model gives to a question about code: a heading, a sentence with bold words, code and a link, a numbered list, a block of code that
/// opens and closes, a table, a bulleted list, and a last paragraph. More than 1,200 bytes, so it is the rows of its blocks.
pub(super) fn long_answer() -> String {
    let mut text = String::new();
    text.push_str("## What the list does\n\n");
    text.push_str("The list keeps **every row** where it was and only grows at the end of the row that is written. It builds a row when it comes near the box, with an overdraw of `400` points, ");
    text.push_str("and the notes on it are in [the notes of the list](https://example.com/notes), which a person reads once.\n\n");
    text.push_str("1. The rows are built when they come near the box.\n2. A row that is built keeps its place until its text changes.\n3. The room under the last row is held while the turn is at work.\n\n");
    text.push_str("```rust\nfn row_at(ix: usize) -> Row {\n    let item = items.get(ix);\n    if item.is_said() {\n        return said_row(item);\n    }\n    plain_row(item)\n}\n```\n\n");
    text.push_str("| Row | Kind | Parts |\n|-----|------|-------|\n| 0 | user | 1 |\n| 1 | answer | 3 |\n| 2 | call | 1 |\n| 3 | footer | 1 |\n\n");
    text.push_str("The table is read by the list as one block, and the code above is one block too. After them comes a paragraph that is long enough to wrap onto a second and a third line in a pane ");
    text.push_str("as wide as this one, so that the row that is written grows at its end while the reader looks at the words that came before it.\n\n");
    text.push_str("- one bullet with `inline code` in it\n- one bullet with **bold words** and a second sentence that is long enough to wrap onto another line\n- a last bullet\n\n");
    text.push_str("And the last words of the answer, which end the message.");
    text
}

/// A long answer streams under a question, in a Thread that has turns before it, and the turn ends: the row that is written, its blocks, the line of the work and the footer.
fn long_answer_streams(cx: &mut TestAppContext) -> Stage {
    let mut stage = Stage::open(cx, finished(4), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Explain how the list keeps its rows", false);
    stage.frames(cx, 6);
    stage.tell(cx, &[Event::Working { doing: None, secs: 0 }]);
    stage.frames(cx, 10);
    let answer = long_answer();
    stage.stream(cx, &answer, 11, true);
    stage.end(cx);
    stage
}

/// A turn of calls: one that runs and prints, a read, an edit, and words between them.
fn tool_rows_come_grow_and_end(cx: &mut TestAppContext) -> Stage {
    let mut stage = Stage::open(cx, finished(4), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Run the tests and fix what fails", false);
    stage.frames(cx, 8);
    stage.stream(cx, "I will run the tests first and read what they say.", 3, true);
    stage.tell(cx, &[began("t1", "Run cargo", "execute")]);
    stage.frames(cx, 5);
    // The call is told again with more of it known, as an agent does.
    stage.tell(cx, &[began("t1", "Run cargo test --release rows", "execute")]);
    stage.frames(cx, 24);
    let output = (1..=14).map(|n| format!("test rows::case_{n} ... ok")).collect::<Vec<_>>().join("\n");
    stage.tell(cx, &[Event::ToolEnded { id: "t1".into(), title: "Run cargo test --release rows".into(), ok: true, details: vec![Detail::Output(output)], stopped: false }]);
    stage.frames(cx, 8);
    stage.stream(cx, "All fourteen cases pass, so the fault is in how the list reads the rows. I will look at the file.", 5, true);
    stage.tell(cx, &[began("t2", "Read src/rows.rs", "read")]);
    stage.frames(cx, 4);
    stage.tell(cx, &[Event::ToolEnded { id: "t2".into(), title: "Read src/rows.rs".into(), ok: true, details: Vec::new(), stopped: false }]);
    stage.frames(cx, 6);
    stage.tell(cx, &[began("t3", "Edit src/rows.rs", "edit")]);
    stage.frames(cx, 6);
    stage.tell(cx, &[Event::ToolEnded { id: "t3".into(), title: "Edit src/rows.rs".into(), ok: true, details: Vec::new(), stopped: false }]);
    stage.frames(cx, 8);
    stage.stream(cx, "The row is kept where it was now and only grows at its end.", 8, true);
    stage.end(cx);
    stage
}

/// Commands that ask to be let and are answered, one after the other (A817: a card of a command comes, and goes, and the size of what is left for the list changes for a few frames).
fn permission_cards_come_and_go(cx: &mut TestAppContext) -> Stage {
    let mut stage = Stage::open(cx, finished(4), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Clean the build and run it again", false);
    stage.frames(cx, 8);
    stage.stream(cx, "I will clear the old build first.", 4, true);
    for (n, command) in ["cargo clean", "cargo build --release", "cargo test --release"].into_iter().enumerate() {
        let (call, ask) = (format!("p{n}"), 20 + n as u64);
        stage.tell(cx, &[began(&call, &format!("Run {command}"), "execute")]);
        stage.frames(cx, 3);
        stage.tell(
            cx,
            &[Event::Ask {
                id: ask,
                what: AskKind::Permission,
                title: format!("Run {command}"),
                details: vec![Detail::Output(format!("$ {command}"))],
                offers: vec!["Allow once".into(), "Reject".into()],
                shape: Default::default(),
            }],
        );
        stage.frames(cx, 30);
        stage.tell(cx, &[Event::Answered { id: ask, label: Some("Allow once".into()), ok: true }]);
        stage.frames(cx, 12);
        stage.tell(cx, &[Event::ToolEnded { id: call, title: command.into(), ok: true, details: vec![Detail::Output("done".into())], stopped: false }]);
        stage.frames(cx, 10);
    }
    stage.stream(cx, "The build is clean and the tests pass.", 6, true);
    stage.end(cx);
    stage
}

/// A model that thinks before it acts: a thought that comes in pieces and grows in its own row, a read, more thought in a new row, a second read, and the answer (most of the agents that
/// stream their thoughts begin so).
fn thoughts_come_and_the_answer_follows(cx: &mut TestAppContext) -> Stage {
    let mut stage = Stage::open(cx, finished(4), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Find why the list jumps", false);
    stage.frames(cx, 8);
    stage.think(cx, "I should look at how the list measures its rows when a new part of an answer comes in, and at where the room under the last row is given back. ", 31);
    stage.tell(cx, &[began("r1", "Read src/list.rs", "read")]);
    stage.frames(cx, 10);
    stage.tell(cx, &[Event::ToolEnded { id: "r1".into(), title: "Read src/list.rs".into(), ok: true, details: Vec::new(), stopped: false }]);
    stage.frames(cx, 8);
    stage.think(cx, "The room is worked out from the frame before, so I will look at where the page asks for it. ", 32);
    stage.tell(cx, &[began("r2", "Read src/page.rs", "read")]);
    stage.frames(cx, 10);
    stage.tell(cx, &[Event::ToolEnded { id: "r2".into(), title: "Read src/page.rs".into(), ok: true, details: Vec::new(), stopped: false }]);
    stage.frames(cx, 8);
    stage.stream(cx, "The room is given back one frame late. That is the whole of it, and the fix is to hold the rows where they stand.", 33, true);
    stage.end(cx);
    stage
}

/// The reader sends a second message while the first answer streams: it waits, and when the turn is over the agent takes it up and answers it.
fn a_second_message_waits_and_is_answered(cx: &mut TestAppContext) -> Stage {
    let mut stage = Stage::open(cx, finished(3), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Say what the list does", false);
    stage.frames(cx, 8);
    let first = long_answer();
    let (head, tail) = cut(&first, first.len() / 2);
    stage.stream(cx, head, 21, true);
    stage.send(cx, "And what does the pill do?", true);
    stage.frames(cx, 10);
    stage.stream(cx, tail, 22, false);
    stage.end(cx);
    // The agent takes up what waited, and answers it.
    stage.tell(cx, &[Event::Started, Event::Working { doing: None, secs: 0 }]);
    stage.frames(cx, 12);
    stage.stream(cx, "The pill takes the reader back to the end of the Thread, and it is there only while the end is out of sight.", 23, true);
    stage.end(cx);
    stage
}

/// The field grows to three lines and back while an answer streams.
fn the_field_grows_to_three_lines_and_back(cx: &mut TestAppContext) -> Stage {
    let mut stage = Stage::open(cx, finished(4), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Explain how the list keeps its rows", false);
    stage.frames(cx, 8);
    let answer = long_answer();
    let (head, tail) = cut(&answer, answer.len() / 3);
    stage.stream(cx, head, 31, true);
    for words in ["And then", "And then\nwhat the pill does", "And then\nwhat the pill does\nwhen the end is out of sight"] {
        stage.types(cx, words);
        stage.frames(cx, 25);
    }
    stage.stream(cx, tail, 32, false);
    stage.types(cx, "");
    stage.frames(cx, 25);
    stage.end(cx);
    stage
}

/// A Thread of 200 rows that was kept by the agent comes back: the window is open before it is told, as it is when a session is gone back to.
fn a_thread_of_200_rows_comes_back(cx: &mut TestAppContext) -> Stage {
    let mut stage = Stage::open(cx, Vec::new(), PANE);
    stage.frames(cx, 4);
    stage.tell(cx, &[Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: false, session: Some("s1".into()) }]);
    stage.frames(cx, 8);
    let mut told = finished(67);
    told.push(Event::Resumed { loaded: true, told: 201 });
    told.push(Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
    stage.tell(cx, &told);
    stage.frames(cx, 90);
    stage
}

/// The second message of a Thread that is shorter than its pane: the list goes to it as it does for every message (A979k: the message went away and came back).
fn the_second_message_of_a_short_thread(cx: &mut TestAppContext) -> Stage {
    let mut stage = Stage::open(cx, Vec::new(), PANE);
    stage.frames(cx, 4);
    stage.send(cx, "Is the build green?", false);
    stage.frames(cx, 6);
    stage.stream(cx, "Yes. The build is green now.\n\nNothing else needed a change.", 41, true);
    stage.end(cx);
    stage.send(cx, "And the tests?", false);
    stage.frames(cx, 24);
    stage.stream(cx, "They pass too, all of them, in under a minute.", 42, true);
    stage.end(cx);
    stage
}

/// The sidebar opens beside the Thread and shuts again while an answer streams: the pane is 280 points narrower for a while and wraps every row again (A1201g).
fn the_sidebar_opens_and_shuts(cx: &mut TestAppContext) -> Stage {
    let mut stage = Stage::open(cx, finished(6), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Explain how the list keeps its rows", false);
    stage.frames(cx, 8);
    let answer = long_answer();
    let (head, tail) = cut(&answer, answer.len() / 2);
    stage.stream(cx, head, 51, true);
    // The sidebar comes in over 160 ms by an ease out, and goes the same way.
    for step in 1..=10 {
        let t = step as f32 / 10.0;
        let width = PANE.0 - 280.0 * (1.0 - (1.0 - t) * (1.0 - t));
        stage.sized(cx, width, PANE.1);
    }
    stage.frames(cx, 20);
    for step in 1..=10 {
        let t = step as f32 / 10.0;
        let width = PANE.0 - 280.0 * (1.0 - t * t);
        stage.sized(cx, width, PANE.1);
    }
    stage.stream(cx, tail, 52, false);
    stage.end(cx);
    stage
}

/// The reader goes up in the Thread while an answer streams, reads, and comes back to the end by the wheel.
fn the_reader_is_away_while_it_streams(cx: &mut TestAppContext) -> Stage {
    let mut stage = Stage::open(cx, finished(8), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Explain how the list keeps its rows", false);
    stage.frames(cx, 8);
    let answer = long_answer();
    let (head, tail) = cut(&answer, answer.len() / 3);
    stage.stream(cx, head, 61, true);
    for _ in 0..8 {
        stage.wheel(cx, 40.0);
    }
    stage.frames(cx, 30);
    stage.stream(cx, tail, 62, false);
    for _ in 0..16 {
        stage.wheel(cx, -60.0);
    }
    stage.end(cx);
    stage
}

// ---- the tests -------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_pieces_of_a_stream_put_together_are_its_text() {
    let text = long_answer();
    for seed in [1, 2, 3] {
        let pieces = pieces_of(&text, &mut Rng(seed));
        assert_eq!(pieces.iter().map(String::as_str).collect::<String>(), text, "seed {seed}");
        assert!(pieces.iter().all(|piece| !piece.is_empty()));
        assert!(pieces.len() > text.split_whitespace().count() / 3, "one to three words to a piece: {}", pieces.len());
    }
    assert!(long_answer().len() > 1_200, "an answer of this length is the rows of its blocks, as it is in a window");
}

#[test]
fn the_table_of_allowed_flashes_has_a_reason_on_every_line_and_no_line_twice() {
    let mut seen = std::collections::BTreeSet::new();
    for (scene, kind, element, count, why) in ALLOWED_FLASHES {
        assert!(["flash", "jump", "blink", "reflow"].contains(kind), "{scene}: {kind} is no kind");
        assert!(*count > 0 && why.len() > 20, "{scene} {kind} {element}: a count and a reason of a sentence");
        assert!(seen.insert((scene, kind, element)), "{scene} {kind} {element} stands twice");
    }
}

#[gpui_kit::test]
fn no_flash_while_a_long_answer_streams(cx: &mut TestAppContext) {
    judge("long_answer", &long_answer_streams(cx));
}

#[gpui_kit::test]
fn no_flash_while_the_rows_of_calls_come_grow_and_end(cx: &mut TestAppContext) {
    judge("tool_rows", &tool_rows_come_grow_and_end(cx));
}

#[gpui_kit::test]
fn no_flash_while_the_cards_of_commands_come_and_go(cx: &mut TestAppContext) {
    judge("permission_cards", &permission_cards_come_and_go(cx));
}

#[gpui_kit::test]
fn no_flash_while_the_model_thinks_and_calls_and_answers(cx: &mut TestAppContext) {
    judge("thoughts", &thoughts_come_and_the_answer_follows(cx));
}

/// How many things the Thread has now.
pub(super) fn items_of(stage: &Stage, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| stage.terminal.read(cx).chat().map_or(0, |log| log.items.len()))
}

/// For each frame from `from` on: the height of what the Thread drew for the item `item` (all its rows, a part each).
fn height_of(stage: &Stage, item: usize, from: usize) -> Vec<f32> {
    stage.rec.frames[from..]
        .iter()
        .map(|frame| frame.places.iter().filter(|(name, place)| row_key(name).is_some_and(|(at, _)| at == item) && place.opacity > 0.02).map(|(_, place)| place.h).sum())
        .collect()
}

#[gpui_kit::test]
fn the_line_over_the_first_call_of_a_run_grows_in_when_a_second_call_joins_it(cx: &mut TestAppContext) {
    let mut stage = Stage::open(cx, finished(4), PANE);
    stage.frames(cx, 6);
    stage.send(cx, "Read the rows and the list", false);
    stage.frames(cx, 8);
    let first = items_of(&stage, cx);
    stage.tell(cx, &[began("c1", "Read src/rows.rs", "read")]);
    stage.frames(cx, 14);
    stage.tell(cx, &[Event::ToolEnded { id: "c1".into(), title: "Read src/rows.rs".into(), ok: true, details: Vec::new(), stopped: false }]);
    stage.frames(cx, 10);
    let from = stage.rec.frames.len();
    stage.tell(cx, &[began("c2", "Read src/list.rs", "read")]);
    stage.frames(cx, 30);
    let height = height_of(&stage, first, from - 1);
    let (before, after) = (height[0], height[height.len() - 1]);
    assert!(after > before + 1.0, "the line of the run did not come over its first row: {height:?}");
    assert!(height[1] < after - 1.0, "the line of the run stood over its first row, whole, in the frame that the second call came in: {height:?}");
    assert!(height.windows(2).all(|pair| pair[1] >= pair[0] - 0.01), "the first row and its line were shorter in a frame than in the one before it, while the line came: {height:?}");
}

#[gpui_kit::test]
fn the_round_button_of_a_message_that_is_sent_is_never_the_microphone_between_the_press_and_the_turn(cx: &mut TestAppContext) {
    let mut stage = Stage::open(cx, finished(4), PANE);
    stage.frames(cx, 6);
    // Send is pressed and the agent has told nothing back yet: the frames between are the ones in which the field was empty, nothing was at work and the button was the microphone.
    cx.update_window(stage.handle, |_, window, cx| {
        stage.view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("Read the rows and the list", window, cx));
            view.empty = false;
            view.send(window, cx);
        });
    })
    .expect("the window is open");
    let from = stage.rec.frames.len();
    stage.frames(cx, 3);
    stage.tell(cx, &[user("Read the rows and the list"), Event::Started]);
    stage.frames(cx, 3);
    let drawn = |name: &str| -> Vec<bool> { stage.rec.frames[from..].iter().map(|frame| frame.places.contains_key(name)).collect() };
    assert_eq!(drawn("chat-voice-circle"), [false; 6], "the microphone was the round button in some frame between the press and the Stop");
    assert_eq!(drawn("chat-send-circle"), [true, true, true, false, false, false], "the arrow stays while the message is on its way, and the Stop takes its place when the turn begins");
    assert_eq!(drawn("chat-stop-circle"), [false, false, false, true, true, true]);
}

#[gpui_kit::test]
fn no_flash_while_a_second_message_waits_and_is_answered(cx: &mut TestAppContext) {
    judge("second_message_waits", &a_second_message_waits_and_is_answered(cx));
}

#[gpui_kit::test]
fn no_flash_while_the_field_grows_to_three_lines_and_back(cx: &mut TestAppContext) {
    judge("field_grows", &the_field_grows_to_three_lines_and_back(cx));
}

#[gpui_kit::test]
fn no_flash_when_a_thread_of_200_rows_comes_back(cx: &mut TestAppContext) {
    judge("resumed_200_rows", &a_thread_of_200_rows_comes_back(cx));
}

#[gpui_kit::test]
fn no_flash_when_the_second_message_of_a_short_thread_is_sent(cx: &mut TestAppContext) {
    judge("short_thread_second_message", &the_second_message_of_a_short_thread(cx));
}

#[gpui_kit::test]
fn no_flash_while_the_sidebar_opens_and_shuts(cx: &mut TestAppContext) {
    judge("sidebar_opens", &the_sidebar_opens_and_shuts(cx));
}

#[gpui_kit::test]
fn no_flash_while_the_reader_is_away_and_comes_back(cx: &mut TestAppContext) {
    judge("reader_away", &the_reader_is_away_while_it_streams(cx));
}
