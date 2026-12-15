//! The card that sticks to the top of the Thread and the end of the answer, drawn frame by frame while the list is walked, opened and shut and while an answer streams (the last message at the top and
//! the last thing of the answer were seen to blink all the time while the page is scrolled or a fold is opened). Each scene tells a window what an agent tells it, moves
//! the reader the way a hand does (a wheel of 1, 3, 12 or 40 points, with no frame of rest between the wheels or with two, and the keys that glide between messages), draws a frame every
//! 16.7 ms and writes down where each thing stood (`flash_frames`). What is counted is told by the element: the card of the message that sticks (`chat-sticky-`), the chips over the field
//! (`chat-above-`, `chat-foot-chip`), the card that ends the answer (`chat-turn-edits-`), the last rows, the way back to the latest and the thumb.
//!
//! Two numbers say what a person sees. The events of the detector that touch the element (a flash, a jump, a blink, a reflow) are what moved against its neighbours or vanished and came
//! back; and the PRESENCE of the card, of a chip, of the end card and of the way back, which is counted here and not by the detector, because the detector forgives a thing that comes or goes
//! across a wheel (`hands_between`) and the card of this ask came and went across a wheel: a presence that goes, and comes back, within four frames is a BLIP. A scene fails on a blip anywhere
//! and on an event that touches the card, a chip, the end card, the last rows or the thumb, beyond what `ALLOWED` lists (a fault that is known and told, and not mended here).
//! `CURSIO_FLASH_DIR=DIR` writes the findings of each part of a scene to DIR (`SCENE.PART.jsonl`).

use super::follow_and_line::began;
use super::no_flash_scenes::{PANE, Rng, Stage, items_of, long_answer, pieces_of};
use super::prompt_walk::messages;
use super::scroll_scan::{answer, done, finished, said, user};
use super::*;
use crate::chat::{Detail, Event};
use crate::chat_ui::Toward;
use crate::chat_ui::flash_frames::{Frame, Kind, events, family, find, jsonl, kinds, row_key};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// What a scene may still show: the scene, the start of the name of a part of it, what is asked, and the most events of it that the part may show. A line is a fault that is known and told
/// with its count where it stands, and is not mended; a part that shows more than its line, or any other fault that is asked, fails.
const ALLOWED: &[(&str, &str, Role, usize)] = &[
    // A pane that glides is laid out at the width that it has in each frame (so that the text re-wraps by whole lines while it goes), and the last rows of the Thread move with their text.
    ("sidebar_glide", "in the middle of the turn", Role::LastRow, 4),
    ("sidebar_glide", "while the last row streams", Role::LastRow, 2),
    // In a few frames of a glide, the width of that frame has no heights kept, and the thumb is drawn from the rows that the list holds and not from what is known of all of them.
    ("sidebar_glide", "at the end of a turn", Role::Thumb, 4),
    // The list of the end card shuts over a few frames: the thumb is as tall as the content less the blank under the end, and that blank goes in one step of 24.5 points in the frame in which the
    // content is still shrinking, so the thumb is five points too tall for a frame and back.
    ("end_card", "12 files: its list opened and shut", Role::Thumb, 3),
    // Where less motion is asked for the end of the page is a step and not a glide, and the thumb steps with it once.
    ("stream_end_calm", "1 files: the last answer streams", Role::Thumb, 1),
];

/// The most frames that a presence may be gone for and come back and still be a blip.
const BLIP: usize = 4;

// ---- the turns of a scene ----------------------------------------------------------------------------------------------------------------

/// A turn of about sixty rows: a thought, `runs` runs of four calls each followed by an answer of six blocks, and the answer that ends it. Its message is the item the scene finds with
/// `messages`.
fn long_turn(question: &str, tag: &str, runs: usize) -> Vec<Event> {
    let mut told = vec![
        user(question),
        Event::Started,
        Event::Thought { text: "Reading the rows that the list is made of before saying anything, then the room that a page holds under them.".into() },
    ];
    for run in 0..runs {
        for call in 0..4 {
            let (id, title) = (format!("{tag}-{run}-{call}"), format!("Read src/part_{run}_{call}.rs"));
            told.push(began(&id, &title, "read"));
            told.push(Event::ToolEnded { id, title, ok: true, details: Vec::new(), stopped: false });
        }
        told.push(said(answer(6, 40), true));
    }
    told.push(said(long_answer(), true));
    told.push(done());
    told
}

/// The calls that change `files` files, one call for each: what the card that ends the turn lists.
fn edits(tag: &str, files: usize) -> Vec<Event> {
    (0..files)
        .flat_map(|n| {
            let (id, title) = (format!("{tag}-e{n}"), format!("Edit src/part_{n}.rs"));
            let details = vec![Detail::File(format!("src/part_{n}.rs")), Detail::Removed("let old = 1;".into()), Detail::Added("let new = 2;".into())];
            [began(&id, &title, "edit"), Event::ToolEnded { id, title, ok: true, details, stopped: false }]
        })
        .collect()
}

/// A turn that changed `files` files and says a little: its footer carries the card that ends the answer.
fn turn_with_edits(tag: &str, files: usize) -> Vec<Event> {
    let mut told = vec![user("Change the files that hold the room"), Event::Started];
    told.extend(edits(tag, files));
    told.push(said(answer(3, 40), true));
    told.push(done());
    told
}

/// An answer that is told in pieces over as many frames as the scene lets it, and goes on while the reader does other things.
struct Streamer {
    pieces: VecDeque<String>,
    rng: Rng,
    fresh: bool,
    frame: u64,
}

impl Streamer {
    fn new(text: &str, seed: u64, fresh: bool) -> Self {
        let mut rng = Rng(seed);
        let pieces = pieces_of(text, &mut rng);
        Streamer { pieces, rng, fresh, frame: 0 }
    }

    /// `n` frames, in which the answer comes on (and the frames go on drawing where it has all come).
    fn go(&mut self, stage: &mut Stage, cx: &mut TestAppContext, n: usize) {
        for _ in 0..n {
            self.feed(stage, cx);
            stage.frame(cx);
        }
    }

    /// What the agent tells before a frame (a piece of the answer, in two frames of three, and the line of the work beating once a second); no frame is drawn.
    fn feed(&mut self, stage: &mut Stage, cx: &mut TestAppContext) {
        if self.rng.below(3) != 0
            && let Some(piece) = self.pieces.pop_front()
        {
            stage.tell(cx, &[Event::Said { text: piece, fresh: self.fresh }]);
            self.fresh = false;
        }
        self.frame += 1;
        if self.frame.is_multiple_of(60) {
            stage.tell(cx, &[Event::Working { doing: None, secs: self.frame / 60 }]);
        }
    }

    /// The rest of the answer, to its last piece.
    fn finish(&mut self, stage: &mut Stage, cx: &mut TestAppContext) {
        while !self.pieces.is_empty() {
            self.go(stage, cx, 1);
        }
    }
}

// ---- where things are, and the hand ------------------------------------------------------------------------------------------------------

/// A thing of the Thread whose place a scene moves to a point: a row (by its item) or the card that ends the answer (by the footer that holds it).
#[derive(Clone, Copy, Debug)]
enum Mark {
    Row(usize),
    EndCard(usize),
}

/// How far the top of `mark` is under the top of the list, as the last frame drew it; none where it was not drawn.
fn under_top(stage: &Stage, cx: &mut TestAppContext, mark: Mark) -> Option<f32> {
    cx.update(|cx| {
        let spans = stage.view.read(cx).spans.borrow();
        match mark {
            Mark::Row(item) => spans.span_of(item).map(|(top, _)| top - spans.top()),
            Mark::EndCard(footer) => crate::probe::drawn_of(&format!("chat-turn-edits-{footer}")).map(|(_, y, ..)| y - spans.top()),
        }
    })
}

/// How tall the list was drawn.
fn list_height(stage: &Stage, cx: &mut TestAppContext) -> f32 {
    cx.update(|cx| stage.view.read(cx).spans.borrow().height())
}

/// Which way the wheel goes to bring a thing that is not drawn: up (`1`) where its item is before the first row in sight, down (`-1`) where it is after.
fn side_of(stage: &Stage, cx: &mut TestAppContext, mark: Mark) -> f32 {
    let item = match mark {
        Mark::Row(item) | Mark::EndCard(item) => item,
    };
    cx.update(|cx| match stage.view.read(cx).spans.borrow().first_in_sight() {
        Some(first) if item < first => 1.0,
        _ => -1.0,
    })
}

/// The reader takes `mark` to `to` points under the top of the list in wheels of up to 160 points, and the frames after them settle. Whether it got there: a mark that the list cannot take
/// so far (the end of the Thread is nearer) or that is built only near the box stops the hand, which does not go round for ever.
fn bring(stage: &mut Stage, cx: &mut TestAppContext, mark: Mark, to: f32) -> bool {
    let (mut before, mut stuck) = (f32::NAN, 0);
    for _ in 0..300 {
        let Some(at) = under_top(stage, cx, mark) else {
            let side = side_of(stage, cx, mark);
            stage.wheel(cx, 160.0 * side);
            continue;
        };
        let off = at - to;
        if off.abs() < 0.5 {
            stage.frames(cx, 6);
            return true;
        }
        stuck = if (at - before).abs() < 0.01 { stuck + 1 } else { 0 };
        if stuck > 6 {
            break;
        }
        before = at;
        stage.wheel(cx, -off.clamp(-160.0, 160.0));
    }
    stage.frames(cx, 6);
    eprintln!("pin scene: {mark:?} did not come to {to}, it is at {:?}", under_top(stage, cx, mark));
    false
}

/// The hand takes `mark` from where it is to `to` points under the top of the list, `by` points a wheel, with `gap` frames of rest after each wheel. How many wheels it took.
fn walk(stage: &mut Stage, cx: &mut TestAppContext, mark: Mark, to: f32, by: f32, gap: usize) -> usize {
    let (mut wheels, mut stuck, mut before) = (0, 0, f32::NAN);
    while let Some(at) = under_top(stage, cx, mark) {
        let off = at - to;
        if off.abs() < 0.5 || wheels > 4000 || stuck > 12 {
            break;
        }
        stuck = if (at - before).abs() < 0.01 { stuck + 1 } else { 0 };
        before = at;
        stage.wheel(cx, -off.signum() * by.min(off.abs()));
        stage.frames(cx, gap);
        wheels += 1;
    }
    wheels
}

// ---- what is counted -----------------------------------------------------------------------------------------------------------------

/// What an element is, for what a scene counts. The order is the order of the report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    Card,
    Chip,
    EndCard,
    LastRow,
    Pill,
    Thumb,
    Row,
    Box,
}

impl Role {
    const ALL: [Role; 8] = [Role::Card, Role::Chip, Role::EndCard, Role::LastRow, Role::Pill, Role::Thumb, Role::Row, Role::Box];

    fn word(self) -> &'static str {
        match self {
            Role::Card => "card",
            Role::Chip => "chip",
            Role::EndCard => "end",
            Role::LastRow => "last",
            Role::Pill => "pill",
            Role::Thumb => "thumb",
            Role::Row => "rows",
            Role::Box => "box",
        }
    }

    /// Whether a person sees a fault of this one as the fault of this ask: it is what `judge` fails on, when it fails.
    fn asked(self) -> bool {
        matches!(self, Role::Card | Role::Chip | Role::EndCard | Role::LastRow | Role::Thumb)
    }
}

/// What an element is: the last two items of the Thread are `last`, where there are `items` of them.
fn role_of(name: &str, items: usize) -> Role {
    if name.starts_with("chat-sticky-") {
        Role::Card
    } else if name.starts_with("chat-above-") || name.starts_with("chat-foot-chip") || name.starts_with("chat-foot-card") {
        Role::Chip
    } else if name.starts_with("chat-turn-edits-") || name.starts_with("turn-edits-") || name.starts_with("turn-revert-") || name.starts_with("turn-keep-") {
        Role::EndCard
    } else if name.starts_with("chat-latest") {
        Role::Pill
    } else if name == "thread-thumb" {
        Role::Thumb
    } else if let Some((item, _)) = row_key(name) {
        if item + 2 >= items { Role::LastRow } else { Role::Row }
    } else {
        Role::Box
    }
}

/// The message whose card stood at the top of the list in a frame, as the note of the frame says it.
fn card_of(frame: &Frame) -> Option<usize> {
    frame.note.as_deref()?.rsplit_once("card=")?.1.split_whitespace().next()?.parse().ok()
}

/// The frames as the detector is to read them: the card of each message is an element of its own (`chat-sticky-prompt-12`), for the card that a list that is scrolled past a message hands
/// from that message to the next is two cards and not one that jumped; and the ground that the card stands on, which is the card and its air as far as the next message has not pushed them
/// away, is no element of its own.
fn by_message(frames: &[Frame]) -> Vec<Frame> {
    frames
        .iter()
        .map(|frame| {
            let item = card_of(frame).unwrap_or(0);
            let mut frame = frame.clone();
            frame.places = std::mem::take(&mut frame.places)
                .into_iter()
                .filter(|(name, _)| name != "chat-sticky-ground")
                .map(|(name, place)| if name == "chat-sticky-prompt" || name == "chat-sticky-revert" { (format!("{name}-{item}"), place) } else { (name, place) })
                .collect();
            frame
        })
        .collect()
}

/// Whether the presence of this name is looked at: the card that sticks, a chip over the field, the end card and the way back to the latest.
fn followed(name: &str) -> bool {
    name.starts_with("chat-sticky-prompt")
        || name.starts_with("chat-above-")
        || name.starts_with("chat-foot-chip")
        || name.strip_prefix("chat-turn-edits-").is_some_and(|rest| rest.parse::<usize>().is_ok())
        || name.starts_with("chat-latest")
}

/// What a presence is counted as: the card of each message is one of its own, so that the card that a list hands from one message to the next is not a card that went and came back, and
/// anything else is counted by the family of its name.
fn presence_of(name: &str) -> String {
    if name.starts_with("chat-sticky-prompt") { name.to_string() } else { family(name) }
}

/// For a presence over frames: how many times it changed, and how many of its runs between two others were no longer than `BLIP` frames: a thing that was gone and came back, and, where `flash`
/// is asked, a thing that came and went as well. The card of one message is not asked to stay once it came (`flash` is false for it): a hand that flicks passes its message in a frame or two
/// and the next card takes its place, and what it must never do is go and come back.
fn runs_of(seen: &[bool], flash: bool) -> (usize, usize) {
    let mut runs: Vec<(bool, usize)> = Vec::new();
    for &now in seen {
        match runs.last_mut() {
            Some((was, len)) if *was == now => *len += 1,
            _ => runs.push((now, 1)),
        }
    }
    let blips = if runs.len() < 3 { 0 } else { runs[1..runs.len() - 1].iter().filter(|(here, len)| *len <= BLIP && (flash || !*here)).count() };
    (runs.len().saturating_sub(1), blips)
}

/// The most frames that a part writes for the sheet.
const MOST_SHOWN: usize = 600;

/// The frames round the findings of a part (`hot`), as lines for a sheet: where each thing that is counted stood in the frame (left, top, width, height, clearness), and the box of
/// the list, and nothing else.
fn watched_frames(frames: &[Frame], items: usize, hot: &BTreeSet<u64>) -> String {
    let near = |n: u64| (n.saturating_sub(3)..=n + 3).any(|at| hot.contains(&at));
    let tenth = |value: f32| (f64::from(value) * 10.0).round() / 10.0;
    let mut text = String::new();
    for frame in frames.iter().filter(|frame| near(frame.n)).take(MOST_SHOWN) {
        let places: serde_json::Map<String, serde_json::Value> = frame
            .places
            .iter()
            .filter(|(name, _)| matches!(role_of(name, items), Role::Card | Role::Chip | Role::EndCard | Role::LastRow | Role::Pill | Role::Thumb))
            .map(|(name, place)| (name.clone(), serde_json::json!([tenth(place.x), tenth(place.y), tenth(place.w), tenth(place.h), tenth(place.opacity)])))
            .collect();
        let list = frame.list.map(|list| {
            serde_json::json!({"top": tenth(list.viewport_top), "viewport": tenth(list.viewport), "content": tenth(list.content), "hands": list.hands, "follows": list.follows})
        });
        text.push_str(&serde_json::json!({"n": frame.n, "ms": frame.ms, "list": list, "places": places, "note": frame.note}).to_string());
        text.push('\n');
    }
    text
}

/// What one part of a scene showed.
struct Part {
    name: String,
    frames: usize,
    /// The events of the detector that touch each role, by kind.
    events: BTreeMap<(Role, Kind), usize>,
    /// For each presence that is followed (the card of each message, and each other family): how many times it came or went, and how many blips.
    presence: BTreeMap<String, (usize, usize)>,
    found: String,
    /// The frames in which something that is counted was found, or a presence changed: the frames of the sheet are the ones round them (`watched_frames`).
    hot: BTreeSet<u64>,
    /// How many times a part of an answer that re-wrapped was as far into the part after it as its box was short (`lags`): told, and not asked.
    lag: usize,
}

/// The lag of a glide box behind the part that is in it. A part of an answer that re-wraps is as tall as its text at once, and the box that it stands in (`glide`) goes to that height over a
/// few frames and cuts off what is not yet in it, so for those frames the part is as far into the part after it as its box is short, or as far from it as its box is long. The gap that the
/// detector reads between the two is that lag, and nothing that is seen jumps. Only a part after the first of its answer is taken for it: the first has no part of the answer over it.
fn lags(why: &str, elements: &[String]) -> bool {
    why.starts_with("the gap to the row over it") && elements.iter().all(|name| row_key(name).is_some_and(|(_, part)| part > 0))
}

impl Part {
    fn of(name: &str, frames: &[Frame], items: usize) -> Part {
        let frames = &by_message(frames);
        let found = find(frames);
        let mut by_role: BTreeMap<(Role, Kind), usize> = BTreeMap::new();
        let mut lag = 0;
        for event in events(&found) {
            if lags(&event.why, &event.elements) {
                lag += 1;
                continue;
            }
            let roles: BTreeSet<Role> = event.elements.iter().map(|element| role_of(element, items)).collect();
            for role in roles {
                *by_role.entry((role, event.kind)).or_default() += 1;
            }
        }
        let families: BTreeSet<String> = frames.iter().flat_map(|frame| frame.places.keys()).filter(|name| followed(name)).map(|name| presence_of(name)).collect();
        let mut presence = BTreeMap::new();
        let mut hot: BTreeSet<u64> =
            found.iter().filter(|finding| role_of(&finding.element, items).asked() && !lags(&finding.why, std::slice::from_ref(&finding.element))).map(|finding| finding.frame).collect();
        for one in families {
            let seen: Vec<bool> = frames
                .iter()
                .map(|frame| frame.places.iter().any(|(name, place)| followed(name) && presence_of(name) == one && place.opacity > 0.02 && place.h > 1.0))
                .collect();
            hot.extend(seen.windows(2).enumerate().filter(|(_, pair)| pair[0] != pair[1]).map(|(at, _)| frames[at + 1].n));
            let flash = !one.starts_with("chat-sticky-prompt");
            presence.insert(one, runs_of(&seen, flash));
        }
        Part { name: name.to_string(), frames: frames.len(), events: by_role, presence, found: jsonl(&found, &kinds()), hot, lag }
    }

    fn count(&self, role: Role) -> usize {
        self.events.iter().filter(|((at, _), _)| *at == role).map(|(_, n)| n).sum()
    }

    fn blips(&self) -> usize {
        self.presence.values().map(|(_, blips)| blips).sum()
    }

    fn line(&self) -> String {
        let mut told: Vec<String> = Vec::new();
        for role in Role::ALL {
            let n = self.count(role);
            if n == 0 {
                continue;
            }
            let kind = |kind: Kind| self.events.get(&(role, kind)).copied().unwrap_or(0);
            told.push(format!("{} {n} [F{} J{} B{} R{}]", role.word(), kind(Kind::Flash), kind(Kind::Jump), kind(Kind::Blink), kind(Kind::Reflow)));
        }
        if self.lag > 0 {
            told.push(format!("lag {}", self.lag));
        }
        let events = if told.is_empty() { "no event".to_string() } else { told.join(", ") };
        let presence: Vec<String> = self.presence.iter().map(|(name, (flips, blips))| format!("{name} {flips}/{blips}")).collect();
        format!("{}: {} frames; {events}; presence flips/blips {}", self.name, self.frames, if presence.is_empty() { "none".to_string() } else { presence.join(", ") })
    }

    /// How many events of `role` the part `part` of `scene` may show (`ALLOWED`).
    fn allowed(scene: &str, part: &str, role: Role) -> usize {
        ALLOWED.iter().filter(|(at, start, what, _)| *at == scene && part.starts_with(start) && *what == role).map(|(.., most)| *most).max().unwrap_or(0)
    }

    /// Whether the part shows nothing of what was asked, beyond what is allowed.
    fn clean(&self, scene: &str) -> bool {
        self.blips() == 0 && Role::ALL.iter().filter(|role| role.asked()).all(|role| self.count(*role) <= Self::allowed(scene, &self.name, *role))
    }
}

/// What a scene showed, part by part.
struct Run {
    scene: &'static str,
    parts: Vec<Part>,
}

impl Run {
    fn new(scene: &'static str) -> Run {
        // The same scene where less motion is asked for is told and written apart.
        let scene = match scene {
            "stream_end" if !crate::widgets::moves() => "stream_end_calm",
            "fold_open" if !crate::widgets::moves() => "fold_open_calm",
            "pinned_scroll" if !crate::widgets::moves() => "pinned_scroll_calm",
            other => other,
        };
        Run { scene, parts: Vec::new() }
    }

    /// What was drawn since the last cut, as a part called `name`; the stage begins a new record.
    fn cut(&mut self, stage: &mut Stage, cx: &mut TestAppContext, name: &str) {
        let rec = std::mem::take(&mut stage.rec);
        let items = items_of(stage, cx);
        let part = Part::of(name, &rec.frames, items);
        if let Ok(dir) = std::env::var("CURSIO_FLASH_DIR") {
            let slug: String = name.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' }).collect();
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(format!("{dir}/{}.{slug}.jsonl", self.scene), &part.found);
            // `CURSIO_FLASH_FRAMES=8,17` adds frames to the ones that are written: a frame that shows nothing wrong, to put beside one that did.
            let mut hot = part.hot.clone();
            let more = std::env::var("CURSIO_FLASH_FRAMES").unwrap_or_default();
            hot.extend(more.split(',').filter_map(|n| n.trim().parse::<u64>().ok()));
            let _ = std::fs::write(format!("{dir}/{}.{slug}.frames.jsonl", self.scene), watched_frames(&rec.frames, items, &hot));
        }
        self.parts.push(part);
    }

    /// The hand walks `mark` from `from` to `to` under the top of the list and back, and the way is a part.
    #[allow(clippy::too_many_arguments)]
    fn sweep(&mut self, stage: &mut Stage, cx: &mut TestAppContext, name: &str, mark: Mark, from: f32, to: f32, by: f32, gap: usize) {
        bring(stage, cx, mark, from);
        stage.rec = Default::default();
        stage.frames(cx, 4);
        walk(stage, cx, mark, to, by, gap);
        stage.frames(cx, 6);
        walk(stage, cx, mark, from, by, gap);
        stage.frames(cx, 6);
        self.cut(stage, cx, &format!("{name}, {by} pt a wheel, {gap} frames between"));
    }

    /// The hand turns the wheel `wheels` times, `by` points each, with `gap` frames of rest after each, along the Thread and back, and the way is a part. Nothing is looked for on the way: rows that
    /// were never measured come into the box and go, and the card stays.
    fn along(&mut self, stage: &mut Stage, cx: &mut TestAppContext, name: &str, by: f32, gap: usize, wheels: usize) {
        stage.rec = Default::default();
        stage.frames(cx, 4);
        for _ in 0..wheels {
            stage.wheel(cx, -by);
            stage.frames(cx, gap);
        }
        stage.frames(cx, 6);
        for _ in 0..wheels {
            stage.wheel(cx, by);
            stage.frames(cx, gap);
        }
        stage.frames(cx, 6);
        self.cut(stage, cx, &format!("{name}, {by} pt a wheel, {gap} frames between"));
    }

    /// What it showed, as lines for a file that is read and a table that is pasted.
    fn print(&self) {
        eprintln!("pin scene {}:", self.scene);
        for part in &self.parts {
            eprintln!("  {}", part.line());
        }
        let total = |role: Role| self.parts.iter().map(|part| part.count(role)).sum::<usize>();
        let told: Vec<String> = Role::ALL.iter().map(|role| format!("{} {}", role.word(), total(*role))).collect();
        eprintln!("  TOTAL events touching: {}; blips {}; lag {}", told.join(", "), self.parts.iter().map(Part::blips).sum::<usize>(), self.parts.iter().map(|part| part.lag).sum::<usize>());
    }

    /// The scene is told, and it must be clean.
    fn judge(self) {
        self.print();
        let dirty: Vec<String> = self.parts.iter().filter(|part| !part.clean(self.scene)).map(Part::line).collect();
        assert!(dirty.is_empty(), "{} shows what was asked to go:\n{}", self.scene, dirty.join("\n"));
    }
}

// ---- the scenes --------------------------------------------------------------------------------------------------------------------------

/// The hands of a sweep: the size of a wheel and the frames of rest after each. The one hand that never rests is the one that sees the card late by a frame.
const HANDS: [(f32, usize); 5] = [(1.0, 0), (3.0, 2), (12.0, 0), (12.0, 2), (40.0, 2)];

/// A Thread of two long turns (the second shorter) with the card of each on: the reader walks over where the card of a turn begins, where the message of the next turn pushes it away, and
/// along a turn, down and back up.
fn pinned_scroll(cx: &mut TestAppContext) -> Run {
    let mut told = finished(2);
    told.extend(long_turn("Explain how the list keeps its rows", "a", 5));
    told.extend(long_turn("And how does the way back to the latest work?", "b", 2));
    let mut stage = Stage::open(cx, told, PANE);
    stage.frames(cx, 14);
    let ours = messages(cx, &stage.view);
    let (a, b) = (ours[ours.len() - 2], ours[ours.len() - 1]);
    let mut run = Run::new("pinned_scroll");
    for (by, gap) in HANDS {
        // The message of the second turn comes up from under the first turn's card (which it pushes away) and leaves the top: its own card begins.
        run.sweep(&mut stage, cx, "b: push and start", Mark::Row(b), 200.0, -160.0, by, gap);
        // The message of the first turn leaves the top: its card begins.
        run.sweep(&mut stage, cx, "a: start", Mark::Row(a), 100.0, -160.0, by, gap);
    }
    // Along the turn: rows that were never measured come in, and the card stays.
    bring(&mut stage, cx, Mark::Row(a), -100.0);
    for (by, gap, wheels) in [(12.0, 0, 200), (40.0, 0, 60)] {
        run.along(&mut stage, cx, "a: along", by, gap, wheels);
    }
    // The keys that go from message to message on a glide: back from the end to the first message, and forward again.
    stage.rec = Default::default();
    for _ in 0..ours.len() {
        stage.view.update(cx, |view, cx| view.walk_prompts(Toward::Previous, cx));
        stage.frames(cx, 40);
    }
    for _ in 0..=ours.len() {
        stage.view.update(cx, |view, cx| view.walk_prompts(Toward::Next, cx));
        stage.frames(cx, 40);
    }
    run.cut(&mut stage, cx, "keys between messages");
    run
}

/// The runs of calls that are one line in a Thread: each as the item of its line and how many rows it holds.
fn runs_in(stage: &Stage, cx: &mut TestAppContext) -> Vec<(usize, usize)> {
    cx.update(|cx| {
        stage
            .view
            .read(cx)
            .slots
            .iter()
            .enumerate()
            .filter_map(|(at, slot)| match slot.shown {
                super::super::list_slots::Shown::Run(count) => Some((at, count)),
                _ => None,
            })
            .collect()
    })
}

/// A fold of calls, a thought and the lines of the card that ends the answer are opened and shut above the top of the list, at it and under it, while the last row streams and the card of
/// the message is on.
fn fold_open(cx: &mut TestAppContext) -> Run {
    let mut told = finished(1);
    told.extend(long_turn("Explain how the list keeps its rows", "a", 4));
    let mut stage = Stage::open_grouped(cx, told, PANE);
    stage.frames(cx, 14);
    // The second turn: a thought, a long answer of blocks, a run of calls that is one line, and the last answer, which streams.
    stage.send(cx, "And how does the way back work?", false);
    stage.tell(cx, &[Event::Thought { text: "The room under the last row is held while the turn is at work, and let go when it is over.".into() }]);
    stage.frames(cx, 4);
    stage.tell(cx, &[said(answer(8, 40), true)]);
    stage.frames(cx, 4);
    for call in 0..4 {
        let (id, title) = (format!("b-{call}"), format!("Read src/room_{call}.rs"));
        stage.tell(cx, &[began(&id, &title, "read"), Event::ToolEnded { id, title, ok: true, details: Vec::new(), stopped: false }]);
        stage.frames(cx, 2);
    }
    let mut stream = Streamer::new(&long_answer(), 71, true);
    stream.go(&mut stage, cx, 8);
    let mut run = Run::new("fold_open");
    let runs = runs_in(&stage, cx);
    let (first_a, count_a) = runs.first().copied().expect("the first turn has a run of calls that is one line");
    let (first_b, count_b) = runs.last().copied().expect("the second turn has a run of calls that is one line");
    let thought_b = cx.update(|cx| stage.view.read(cx).terminal.read(cx).chat().and_then(|log| log.items.iter().rposition(|item| matches!(item, crate::chat::Item::Thought(_)))));
    let thought_b = thought_b.expect("the second turn has a thought");

    // Above the top: the reader follows the end, and the run of calls of the first turn and the thought of the second are over the card.
    stage.rec = Default::default();
    for _ in 0..2 {
        stage.view.update(cx, |view, cx| view.toggle_fold(first_a, count_a, cx));
        stream.go(&mut stage, cx, 30);
        stage.view.update(cx, |view, cx| view.toggle_fold(first_a, count_a, cx));
        stream.go(&mut stage, cx, 30);
    }
    run.cut(&mut stage, cx, "fold of the first turn above the top, at the end");
    let key = format!("thought-{thought_b}");
    for _ in 0..2 {
        stage.view.update(cx, |view, cx| view.toggle(&key, thought_b, cx));
        stream.go(&mut stage, cx, 30);
        stage.view.update(cx, |view, cx| view.toggle(&key, thought_b, cx));
        stream.go(&mut stage, cx, 30);
    }
    run.cut(&mut stage, cx, "thought of the second turn above the top, at the end");

    // Under the top and at it: the reader goes up to the run of calls of the second turn, and the last row streams away from sight.
    for (to, word) in [(220.0, "under the top"), (6.0, "at the top")] {
        bring(&mut stage, cx, Mark::Row(first_b), to);
        stage.rec = Default::default();
        for _ in 0..2 {
            stage.view.update(cx, |view, cx| view.toggle_fold(first_b, count_b, cx));
            stream.go(&mut stage, cx, 30);
            stage.view.update(cx, |view, cx| view.toggle_fold(first_b, count_b, cx));
            stream.go(&mut stage, cx, 30);
        }
        run.cut(&mut stage, cx, &format!("fold of the second turn {word}, streaming"));
    }

    // Back to the end, the answer comes to its last piece and the turn ends.
    for _ in 0..40 {
        stage.wheel(cx, -160.0);
    }
    stage.rec = Default::default();
    stream.finish(&mut stage, cx);
    stage.end(cx);
    run.cut(&mut stage, cx, "the answer ends at the end");
    run
}

/// A turn that changed `1` and `12` files ends the Thread: the card that ends the answer is walked out of sight and in again in steps of one to forty points, its list is opened and shut in
/// sight and half out of it.
fn end_card(cx: &mut TestAppContext) -> Run {
    let mut run = Run::new("end_card");
    for files in [1usize, 12] {
        let mut told = finished(3);
        told.extend(turn_with_edits("e", files));
        let mut stage = Stage::open(cx, told, PANE);
        stage.frames(cx, 14);
        let footer = items_of(&stage, cx) - 1;
        let home = under_top(&stage, cx, Mark::EndCard(footer)).expect("the card that ends the answer is drawn at the end");
        let height = list_height(&stage, cx);
        for (by, gap) in HANDS {
            bring(&mut stage, cx, Mark::EndCard(footer), home);
            stage.rec = Default::default();
            stage.frames(cx, 4);
            walk(&mut stage, cx, Mark::EndCard(footer), height + 60.0, by, gap);
            stage.frames(cx, 6);
            walk(&mut stage, cx, Mark::EndCard(footer), home, by, gap);
            stage.frames(cx, 6);
            run.cut(&mut stage, cx, &format!("{files} files: out of sight and in again, {by} pt a wheel, {gap} frames between"));
        }
        if files > 5 {
            let key = format!("edits-more-{footer}");
            for (to, word) in [(home, "in sight"), (height - 70.0, "half out of sight")] {
                bring(&mut stage, cx, Mark::EndCard(footer), to);
                stage.rec = Default::default();
                for _ in 0..2 {
                    stage.view.update(cx, |view, cx| view.toggle(&key, footer, cx));
                    stage.frames(cx, 30);
                    stage.view.update(cx, |view, cx| view.toggle(&key, footer, cx));
                    stage.frames(cx, 30);
                }
                run.cut(&mut stage, cx, &format!("{files} files: its list opened and shut {word}"));
            }
        }
    }
    run
}

/// The side panel comes in and goes out (the Thread is made narrower and wider by steps) with the card on, at the end of a long turn, with the last row streaming, and with the reader in
/// the middle of the turn.
fn sidebar_glide(cx: &mut TestAppContext) -> Run {
    let mut told = finished(2);
    told.extend(long_turn("Explain how the list keeps its rows", "a", 4));
    let mut stage = Stage::open(cx, told, PANE);
    stage.frames(cx, 14);
    let mut run = Run::new("sidebar_glide");
    stage.rec = Default::default();
    glide(&mut stage, cx, None);
    run.cut(&mut stage, cx, "at the end of a turn, the card on");
    for _ in 0..8 {
        stage.wheel(cx, 80.0);
    }
    stage.frames(cx, 6);
    stage.rec = Default::default();
    glide(&mut stage, cx, None);
    run.cut(&mut stage, cx, "in the middle of the turn, the card on");
    // The second turn streams, the reader follows it, and the panel comes in and goes out over it.
    for _ in 0..40 {
        stage.wheel(cx, -160.0);
    }
    stage.send(cx, "And how does the way back work?", false);
    stage.frames(cx, 6);
    let mut stream = Streamer::new(&long_answer(), 81, true);
    stream.go(&mut stage, cx, 120);
    stage.rec = Default::default();
    glide(&mut stage, cx, Some(&mut stream));
    stream.go(&mut stage, cx, 40);
    glide(&mut stage, cx, Some(&mut stream));
    stream.finish(&mut stage, cx);
    stage.end(cx);
    run.cut(&mut stage, cx, "while the last row streams, then the answer ends");
    run
}

/// The side panel comes in over ten frames by an ease out, rests, and goes the same way: the Thread is made narrower and wider by a step in each frame, and the answer that streams goes on.
fn glide(stage: &mut Stage, cx: &mut TestAppContext, mut stream: Option<&mut Streamer>) {
    for step in 1..=10 {
        let t = step as f32 / 10.0;
        if let Some(stream) = stream.as_deref_mut() {
            stream.feed(stage, cx);
        }
        stage.sized(cx, PANE.0 - 280.0 * (1.0 - (1.0 - t) * (1.0 - t)), PANE.1);
    }
    stage.frames(cx, 20);
    for step in 1..=10 {
        let t = step as f32 / 10.0;
        if let Some(stream) = stream.as_deref_mut() {
            stream.feed(stage, cx);
        }
        stage.sized(cx, PANE.0 - 280.0 * (1.0 - t * t), PANE.1);
    }
    stage.frames(cx, 12);
}

/// A long answer streams, the reader goes up out of it into the turn before while it does, reads, and comes back to the end by the wheel: the card of the message goes and comes.
fn stream_away(cx: &mut TestAppContext) -> Run {
    let mut told = finished(3);
    told.extend(long_turn("Explain how the list keeps its rows", "a", 3));
    let mut stage = Stage::open(cx, told, PANE);
    stage.frames(cx, 14);
    stage.send(cx, "And how does the way back work?", false);
    stage.frames(cx, 6);
    let mut run = Run::new("stream_away");
    stage.rec = Default::default();
    let mut stream = Streamer::new(&long_answer(), 91, true);
    stream.go(&mut stage, cx, 110);
    run.cut(&mut stage, cx, "the answer streams, the reader follows it");
    for _ in 0..14 {
        stage.wheel(cx, 40.0);
        stream.go(&mut stage, cx, 2);
    }
    stream.go(&mut stage, cx, 30);
    run.cut(&mut stage, cx, "the reader goes up while it streams");
    // Up into the turn before and no further: a hand that goes past the first row of the Thread is the rubber band's (`thread_rubber_band`), which moves everything by its own spring.
    for _ in 0..28 {
        stage.wheel(cx, 40.0);
        stream.go(&mut stage, cx, 1);
    }
    run.cut(&mut stage, cx, "the reader goes up into the turn before");
    stream.finish(&mut stage, cx);
    for _ in 0..60 {
        stage.wheel(cx, -60.0);
    }
    stage.end(cx);
    run.cut(&mut stage, cx, "the reader comes back to the end, the turn ends");
    run
}

/// A turn that changed files streams its last answer and ends while the list follows its end: the end card, the footer and the room under the last row come in the frames after the last
/// word.
fn stream_end(cx: &mut TestAppContext) -> Run {
    let mut run = Run::new("stream_end");
    for files in [1usize, 12] {
        let mut stage = Stage::open(cx, finished(4), PANE);
        stage.frames(cx, 10);
        stage.send(cx, "Change the files that hold the room", false);
        stage.tell(cx, &edits("s", files));
        stage.frames(cx, 10);
        stage.rec = Default::default();
        let mut stream = Streamer::new(&long_answer(), 97, true);
        stream.finish(&mut stage, cx);
        run.cut(&mut stage, cx, &format!("{files} files: the last answer streams"));
        stage.end(cx);
        run.cut(&mut stage, cx, &format!("{files} files: the turn ends"));
        // The reader goes up a little, and down again, over the card that ends the answer.
        for _ in 0..6 {
            stage.wheel(cx, 12.0);
        }
        stage.frames(cx, 10);
        for _ in 0..6 {
            stage.wheel(cx, -12.0);
        }
        stage.frames(cx, 10);
        run.cut(&mut stage, cx, &format!("{files} files: a few points up and down at the end"));
    }
    run
}

/// The card that ends the answer is walked to each of the edges of the list at which the chip over the field takes its place and gives it back, and the hand rests there and moves a point up and a
/// point down, forty times, as a hand does at the end of a flick: the end card and the chip are each on or off and stay so, and neither blinks.
fn edge_wobble(cx: &mut TestAppContext) -> Run {
    let mut run = Run::new("edge_wobble");
    let mut told = finished(3);
    told.extend(turn_with_edits("w", 4));
    let mut stage = Stage::open(cx, told, PANE);
    stage.frames(cx, 14);
    let footer = items_of(&stage, cx) - 1;
    let height = list_height(&stage, cx);
    // From the end of the Thread up: the card is out of sight at the foot of the list, comes in at forty points of it over the foot, and is in sight until a point of it is.
    for (edge, word) in [(height - 40.0, "where it comes into sight"), (height - 1.0, "where it goes out of sight"), (height - 20.0, "between the two edges")] {
        bring(&mut stage, cx, Mark::EndCard(footer), edge);
        stage.rec = Default::default();
        for _ in 0..40 {
            stage.wheel(cx, 1.0);
            stage.frames(cx, 1);
            stage.wheel(cx, -1.0);
            stage.frames(cx, 1);
        }
        run.cut(&mut stage, cx, &format!("a point up and a point down at the edge, {word}"));
    }
    run
}

/// A Thread of thirty turns, whose rows were never measured at this width, is walked from its end up to its first message in flicks of a hundred and sixty and of four hundred points a
/// frame, and back: the card of the message over each turn comes and goes where its turn does, and the rows that are measured on the way move nothing that is pinned.
fn long_thread(cx: &mut TestAppContext) -> Run {
    let mut run = Run::new("long_thread");
    let mut told = finished(30);
    told.extend(long_turn("Explain how the list keeps its rows", "a", 3));
    let mut stage = Stage::open(cx, told, PANE);
    stage.frames(cx, 14);
    for (by, wheels) in [(160.0, 90), (400.0, 40)] {
        stage.rec = Default::default();
        for _ in 0..wheels {
            stage.wheel(cx, by);
            stage.frames(cx, 1);
        }
        stage.frames(cx, 30);
        for _ in 0..wheels {
            stage.wheel(cx, -by);
            stage.frames(cx, 1);
        }
        stage.frames(cx, 30);
        run.cut(&mut stage, cx, &format!("up and down the long Thread, {by} pt a frame"));
    }
    run
}

/// Reduce motion asked for, and given back when the test ends, well or not (`widgets::ASKED_FOR_LESS` is the process's).
struct Calm;

impl Calm {
    fn on(cx: &mut TestAppContext) -> Calm {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            crate::widgets::follow_the_system(cx);
        });
        assert!(!crate::widgets::moves(), "the window asks for less motion");
        Calm
    }
}

impl Drop for Calm {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

// ---- the tests ---------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_run_of_presence_says_how_many_times_it_changed_and_what_came_back_within_four_frames() {
    assert_eq!(runs_of(&[true, true, false, false, true], false), (2, 1), "gone for two frames between two runs of being there is a blip");
    assert_eq!(runs_of(&[false, false, true, true, true, true, true, true], true), (1, 0), "a thing that comes and stays came once");
    assert_eq!(runs_of(&[true, false, false, false, false, false, false, true], true), (2, 0), "gone for six frames is gone");
    assert_eq!(runs_of(&[false, false, true, true, false, false], true), (2, 1), "a thing that came and went within four frames is a blip where that is asked");
    assert_eq!(runs_of(&[false, false, true, true, false, false], false), (2, 0), "and is not one for a card that a flick passes in two frames");
    assert_eq!(runs_of(&[], true), (0, 0));
}

#[gpui_kit::test]
fn the_card_that_sticks_stays_while_the_list_is_walked_over_where_a_card_begins_and_ends(cx: &mut TestAppContext) {
    pinned_scroll(cx).judge();
}

#[gpui_kit::test]
fn the_card_and_the_last_row_stay_while_a_fold_a_thought_and_the_list_of_the_end_card_open_and_shut(cx: &mut TestAppContext) {
    fold_open(cx).judge();
}

#[gpui_kit::test]
fn the_end_card_stays_while_it_is_walked_out_of_sight_and_in_and_its_list_opens_and_shuts(cx: &mut TestAppContext) {
    end_card(cx).judge();
}

#[gpui_kit::test]
fn the_card_and_the_last_row_stay_while_the_side_panel_comes_and_goes(cx: &mut TestAppContext) {
    sidebar_glide(cx).judge();
}

#[gpui_kit::test]
fn the_card_stays_while_the_reader_goes_away_from_an_answer_that_streams_and_comes_back(cx: &mut TestAppContext) {
    stream_away(cx).judge();
}

#[gpui_kit::test]
fn the_end_of_the_list_stays_while_a_turn_that_changed_files_ends(cx: &mut TestAppContext) {
    stream_end(cx).judge();
}

#[gpui_kit::test]
fn the_chip_and_the_end_card_stay_while_a_hand_rests_at_the_edge_where_they_change_places(cx: &mut TestAppContext) {
    edge_wobble(cx).judge();
}

#[gpui_kit::test]
fn the_card_stays_while_a_long_thread_of_rows_that_were_never_measured_is_walked_in_flicks(cx: &mut TestAppContext) {
    long_thread(cx).judge();
}

#[gpui_kit::test]
fn the_end_of_the_list_and_what_is_pinned_stay_where_less_motion_is_asked_for(cx: &mut TestAppContext) {
    let _calm = Calm::on(cx);
    stream_end(cx).judge();
    fold_open(cx).judge();
    pinned_scroll(cx).judge();
}
