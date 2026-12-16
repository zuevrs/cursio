//! The detector of a flash: what a Thread shows in one frame and is still there to show in the next must not vanish, move or change its size between the two
//! unless the words or the person changed it, and a row that is being written grows at its end only (`pack_thread_no_flicker_measured_1203`, the owner's A1223c,
//! «баг с миганием сообщений в треде никуда не пропал», after A794, A817, A979k, A1083a, A1143 and A1201g, each of which mended one cause and had nothing that SAW the next).
//!
//! The window of the tests asks of a frame what it holds, and nothing asks what it held a frame ago. Here every frame that is drawn is written down as a table of places
//! (`Frame`: where each row of the Thread, the field, its chips, the way back to the latest, the line of the work, a card and the scroll thumb stood, how clear it was) and
//! the list's own numbers (`ListFacts`), and one pure function (`find`) reads three or four frames at a time and says which of these happened:
//! - `Flash`: an element that stood in frame N-1 stands again, alike, in frame N+1 (or N+2), and in the frame between it was gone, or somewhere else, or another size, or
//!   another clearness. Nothing that moves by its own ease can look like this, for a move that goes on is not a move that comes back;
//! - `Jump`: a row moved against the row over it that is its neighbour in both frames in one frame or two (a gap that goes by its own ease over more frames is a move that is
//!   made, not a jump), or an element that was going one way went the other by `TURN_LEAST` points or more in the next frame, so that the gap between two messages changed
//!   at once or the lines of an answer bounced (all of it inside `JUMP_WITHIN_MS`: frames that came far apart are a window that stalled, not a row that was put somewhere);
//! - `Blink`: an element was shown for less than `BLINK_BELOW_MS` and was not shown before and after (a pill, a card, a row that came and went), where it stood still in
//!   the box of the list, so that a row that is only scrolled through is not one;
//! - `Reflow`: the height of the list as a whole, or of one element, went down and up (or up and down) by `REFLOW_LEAST` points or more and was back where it began within
//!   `REFLOW_WITHIN` frames.
//!
//! The kinds are about presence and place, which is what the probe names tell, so the table is made of them: the rows carry a name of their own (`row_mark`, for a
//! window that is drawn for scripts and tests: the shipped window has no such element), and everything else that is looked at is a probe name that the window already
//! has (`watched`). The list's numbers come from the scroller of the Thread that drew last (`this_list`).
//!
//! What the detector cannot see: the shapes of the glyphs (a word set again in another weight or a late font, in the same box, is no change here: the scripted scenes with
//! pictures see it); the fade of the words of an answer as they come in (`reveal::fade`), which is the library's and runs on its own clock, so that a run that steps motion by
//! hand shows the words at once and only a run in real time (`CURSIO_MOTION=1`) has it, and then in the pictures only; the compositor (what the system does between the
//! window's last frame and the glass is told by a real window only); and the clearness of what no wrapper tells (`probe::with_opacity`: a row that comes by `motion::arrive`
//! is whole here).
//!
//! The recording is switched on by a script step (`flashes start [png DIR]`, `flashes stop OUT [frames FILE]`: every frame that `draw_now` draws is one frame of the table,
//! and with `png` a picture of the two frames of each finding is put into the folder) and by a window test, which asks for the frame itself (`Recorder::look`).
//! Nothing here is read by the window: a build for people has no `row_mark` and no recorder.

use gpui_kit::{AnyElement, App, Bounds, Element, ElementId, Entity, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, WeakEntity, Window};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

use super::scroller::MessageScrollerState;

/// How far, in points, two places may differ and still be the same place: layout rounds to a fraction of a point, and a change that small is no change that an eye sees.
pub(crate) const MOVED: f32 = 0.75;

/// How much clearness may differ and still be the same: the fades of the window move by far more than this in each frame, and a rounding of the clearness does not.
pub(crate) const FADED: f32 = 0.04;

/// An element this clear or less cannot be seen: what it does is no flash (the strip under an answer is there for the pointer and has none of itself while the pointer is away).
pub(crate) const UNSEEN: f32 = 0.02;

/// How many frames an element may be away or changed and come back alike, and be a flash: what is gone for three frames (50 ms) is something that was taken away.
pub(crate) const GAP_MAX: usize = 2;

/// An element that was shown for less than this many milliseconds, and was not shown in the frame before and the frame after, was a blink: what Cursor holds back before it
/// shows what may go again at once is a beat of 100 ms with no fade, and nothing shorter is a thing that a person can read.
pub(crate) const BLINK_BELOW_MS: u64 = 100;

/// How many frames an element may be away and be back where it was, and be a flash: what is away for less than the beat of 100 ms (six frames) was taken and given back.
pub(crate) const ABSENT_MAX: usize = 6;

/// How long, in milliseconds, a flash or a reflow may last from the frame that left to the frame that was back: the counts of frames above are those of a window that draws every 16 ms,
/// and a frame that takes longer (a script on a busy machine) makes the same count a longer time. What is out for longer than this is a change and a change back, as the eye reads it.
pub(crate) const WITHIN_MS: u64 = 125;

/// How long, in milliseconds, the frames of a jump may take from the frame before the move to the last frame of it: a window that is short of the processor draws a frame every 150 ms, and a
/// row that goes by an ease of 300 ms goes by half of its way between two of them. A person sees that as a window that stalls, not as a row that was put somewhere and taken back, so it is
/// not told here (the frames of the scripts of a test are 16 ms apart, and a window with the processor of its own draws one every 8 to 17).
pub(crate) const JUMP_WITHIN_MS: u64 = 100;

/// How far, in points, an element must go the other way in the frame after it went one way, to be a jump that turned: the same two points as a reflow, the least that a line of
/// text shows as a start when it comes in two frames running.
pub(crate) const TURN_LEAST: f32 = 2.0;

/// A row that is this high or low, or this narrow, is no row that can be seen (the footer of a turn that has nothing to show is a row of no height, for the list's own sake).
const NO_SIZE: f32 = 1.0;

/// A height that goes away from where it was and comes back to it within this many frames is a reflow.
pub(crate) const REFLOW_WITHIN: usize = 5;

/// How far, in points, a height must go away from where it was to be a reflow: a line of the text is about twenty, a change of two points is a thing that the eye sees as a start.
pub(crate) const REFLOW_LEAST: f32 = 2.0;

/// How near the edge of the box of the list an element may stand and still be taken for one that is scrolled through and not one that stands where it is.
const EDGE: f32 = 0.5;

/// What a row of the Thread is called here: `thread-row-ITEM.PART`, the number of the item in the Thread and of the part of it (an answer that is cut into the rows of its
/// blocks has more than one; every other has the part 0). One name for every kind of row, so that a row is followed from frame to frame whatever it is.
pub(crate) const ROW_PREFIX: &str = "thread-row-";

/// The name of the pseudo element that stands for the scroll thumb of the list, where the list's own numbers say that the library draws one.
pub(crate) const THUMB: &str = "thread-thumb";

/// The width that the pseudo element of the thumb is given: the thumb is a line at the edge of the list, and what is put down is where it stands along the list and how long it is.
pub(crate) const THUMB_WIDTH: f32 = 6.0;

/// The probe names, by their beginning, that are looked at besides the rows: the Thread's own furniture, and the head of the pane that holds it (the head of a pane at rest is hidden,
/// and a window that opens the sidebar showed it for a moment: A1201g). A name that is on the screen to come and go by design (a menu that is opened by a press, a tooltip) is no part
/// of a scene that does not press, and is not named here.
const WATCHED: [&str; 7] = ["chat-", "thread-", "turn-", "plan-", "queue-", "msg-", "pane-head-"];

/// The names, by their beginning, that begin as a watched name does and are left out: each is a place that moves by design in every frame or is no part of what a person reads
/// of the Thread, and says nothing of a flash. `chat-undrawn` is the card of a row that could not be drawn, `chat-ring` is the ring of a focused control (it is the keyboard's and
/// follows it from frame to frame), `chat-tray-state-` is the card of the state of a tray (it comes and goes with the tray by its own ease), `chat-prompt-` is the pair of boxes
/// that tell a script where the two keys that walk the messages would go (`prompt_walk`): they are the row of a message and are drawn by no one, `chat-live-mark-` is the mark of the line
/// of the work, whose name is the state of its own animation (it changes every few hundred milliseconds by design: the mark is drawn all the time and only its name is not the same),
/// `chat-said-fade-` is the one name that every part of a paced answer is given while it fades in (`reveal::fade::mark`): the place a probe keeps for a name is the last that was drawn, so
/// it stands for a different part from one frame to the next and its place jumps by the height of an answer without any row having moved.
const LEFT_OUT: [&str; 6] = ["chat-undrawn", "chat-ring", "chat-tray-state-", "chat-prompt-", "chat-live-mark-", "chat-said-fade-"];

/// The names that are blank space and no row (`chat-send-room`, the room that a page holds under its last row after a message was sent: it is the whole box in the one frame in which the
/// message is not measured yet, and what the message leaves in the next, by design, `Page::frame`). Nothing that is drawn moves with it, so it is no element that flashes, jumps or
/// reflows, and its height is no part of the list's own (`blank_in`): the numbers of a run that counted it said 138 points of motion in every send with nothing on the screen moving (his A1223).
/// It stays in the table of places, so a frames file still tells where it stood.
const BLANK: [&str; 1] = ["chat-send-room"];

/// Whether this name is blank space.
fn blank(name: &str) -> bool {
    BLANK.contains(&name)
}

/// How much of the list's content is blank space in this frame: the height of the room under the last row, where the page holds one.
fn blank_in(frame: &Frame) -> f32 {
    BLANK.iter().filter_map(|name| frame.places.get(*name)).map(|place| place.h).sum()
}

/// Where one element stood in one frame, and how clear it was (1 is whole): the places in points from the top left of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub opacity: f32,
}

impl Place {
    pub(crate) fn at(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h, opacity: 1.0 }
    }

    fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// Whether nothing of this place can be seen: it is clear of itself, or it has no size.
    fn unseen(&self) -> bool {
        self.opacity <= UNSEEN || self.h < NO_SIZE || self.w < NO_SIZE
    }

    /// Whether `other` is the same place, within what layout rounds and the eye does not see.
    fn alike(&self, other: &Place) -> bool {
        (self.x - other.x).abs() <= MOVED
            && (self.y - other.y).abs() <= MOVED
            && (self.w - other.w).abs() <= MOVED
            && (self.h - other.h).abs() <= MOVED
            && (self.opacity - other.opacity).abs() <= FADED
    }

    /// What is different in `other` against this place, in words.
    fn differs(&self, other: &Place) -> String {
        let mut said = Vec::new();
        if (self.x - other.x).abs() > MOVED || (self.y - other.y).abs() > MOVED {
            said.push(log(format!("moved by ({:+.1}, {:+.1})", other.x - self.x, other.y - self.y)));
        }
        if (self.w - other.w).abs() > MOVED || (self.h - other.h).abs() > MOVED {
            said.push(log(format!("resized by ({:+.1}, {:+.1})", other.w - self.w, other.h - self.h)));
        }
        if (self.opacity - other.opacity).abs() > FADED {
            said.push(log(format!("clearness {:.2} to {:.2}", self.opacity, other.opacity)));
        }
        said.join(", ")
    }
}

/// What the list itself said in one frame: whether it follows its end, how many times a hand has moved it, where its box begins, how tall its box is and how tall its rows
/// are (the box's own height where they fit in it), in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ListFacts {
    pub follows: bool,
    pub hands: u32,
    pub viewport_top: f32,
    pub viewport: f32,
    pub content: f32,
}

impl ListFacts {
    /// Whether `place` is wholly inside the box of the list, clear of its edges: an element that stands there did not come in from an edge by a scroll.
    fn holds(&self, place: &Place) -> bool {
        place.y >= self.viewport_top + EDGE && place.bottom() <= self.viewport_top + self.viewport - EDGE
    }

    /// Whether any of `place` is in the box of the list.
    fn sees(&self, place: &Place) -> bool {
        place.bottom() > self.viewport_top && place.y < self.viewport_top + self.viewport
    }
}

/// One frame that was drawn: its number, the time (milliseconds, on the clock of the run), the places of what is looked at and the list's numbers where there was a list.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Frame {
    pub n: u64,
    pub ms: u64,
    pub places: BTreeMap<String, Place>,
    pub list: Option<ListFacts>,
    /// What the run knows of this frame that the places do not say (a window test writes down how much of the answer was in view); it goes to the frames file and nowhere else.
    pub note: Option<String>,
}

/// What `find` says: which of the four things happened (`Kind::word` is how a file and a table say it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Kind {
    Flash,
    Jump,
    Blink,
    Reflow,
}

impl Kind {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Kind::Flash => "flash",
            Kind::Jump => "jump",
            Kind::Blink => "blink",
            Kind::Reflow => "reflow",
        }
    }

    pub(crate) const ALL: [Kind; 4] = [Kind::Flash, Kind::Jump, Kind::Blink, Kind::Reflow];
}

/// One thing that `find` found: the frame in which it shows (the one that differs from the frame before it), the time of that frame, the element, the kind, and what is different.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    pub frame: u64,
    pub ms: u64,
    pub element: String,
    pub kind: Kind,
    pub why: String,
    /// Where the element stood, as the union of its places in the frame before and in this one, for the picture: left, top, width, height in points; empty when the thing is the list's.
    pub rect: [f32; 4],
    /// How many frames after `frame` the thing goes on, where it has an end that is told (a flash is away for `k` frames and is back in the frame after them): what says that another
    /// finding of the same element in these frames is the same thing seen from its other side (`told`).
    pub span: usize,
}

/// The family of a name: the name without the numbers that tell one of many apart (`thread-row-12.1` and `thread-row-3.0` are `thread-row`, `chat-latest-2` is `chat-latest`), so
/// that a table can say how many of one kind of element there were.
pub(crate) fn family(name: &str) -> String {
    let mut name = name;
    if let Some((head, tail)) = name.rsplit_once('.')
        && !tail.is_empty()
        && tail.chars().all(|c| c.is_ascii_digit())
    {
        name = head;
    }
    while let Some((head, tail)) = name.rsplit_once('-') {
        if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) {
            name = head;
        } else {
            break;
        }
    }
    name.to_string()
}

/// The item and the part that a row's name says, or none for a name that is no row's.
pub(crate) fn row_key(name: &str) -> Option<(usize, usize)> {
    let rest = name.strip_prefix(ROW_PREFIX)?;
    let (item, part) = rest.split_once('.')?;
    Some((item.parse().ok()?, part.parse().ok()?))
}

/// Every flash, jump, blink and reflow in `frames` (consecutive frames of one run, oldest first), ordered by frame, then kind, then element.
pub(crate) fn find(frames: &[Frame]) -> Vec<Found> {
    let mut out = Vec::new();
    let names: BTreeSet<&str> = frames.iter().flat_map(|frame| frame.places.keys().map(String::as_str)).filter(|name| !blank(name)).collect();
    for name in names {
        let series: Vec<Option<Place>> = frames.iter().map(|frame| frame.places.get(name).copied()).collect();
        flashes(name, frames, &series, &mut out);
        blinks(name, frames, &series, &mut out);
        let heights: Vec<Option<f32>> = series.iter().map(|place| place.map(|place| place.h)).collect();
        reflows(name, frames, &heights, &mut out);
    }
    jumps(frames, &mut out);
    turns(frames, &mut out);
    // The rows' own height: what the list holds less the blank room under the last row, for the room goes up and down by design and the rows do not.
    let content: Vec<Option<f32>> = frames.iter().map(|frame| frame.list.map(|list| list.content - blank_in(frame))).collect();
    reflows("list", frames, &content, &mut out);
    // The box of the list itself: a card or a line that comes and goes takes room from it for a few frames, and the way back to the latest comes out with it (A817).
    let viewport: Vec<Option<f32>> = frames.iter().map(|frame| frame.list.map(|list| list.viewport)).collect();
    reflows("list-box", frames, &viewport, &mut out);
    out.sort_by(|a, b| (a.frame, a.kind, &a.element).cmp(&(b.frame, b.kind, &b.element)));
    out
}

/// The union of the places that an element stood at in the frame before a finding and in the finding's own frame, for its picture.
fn union_of(places: &[Option<Place>]) -> [f32; 4] {
    let mut seen = places.iter().flatten();
    let Some(first) = seen.next() else { return [0.0; 4] };
    let (mut left, mut top, mut right, mut bottom) = (first.x, first.y, first.x + first.w, first.bottom());
    for place in seen {
        left = left.min(place.x);
        top = top.min(place.y);
        right = right.max(place.x + place.w);
        bottom = bottom.max(place.bottom());
    }
    [left, top, right - left, bottom - top]
}

/// Whether the person's hand turned the list (the wheel, the bar, a key) between the frames `from` and `to`: what comes and goes with the place of the list (the card of the prompt that
/// sticks to the top, the way back to the latest) is the person's then, and so is what a row does at the edge of the box.
fn hands_between(frames: &[Frame], from: usize, to: usize) -> bool {
    match (frames[from].list, frames[to].list) {
        (Some(first), Some(last)) => first.hands != last.hands,
        _ => false,
    }
}

/// A place that was there before, was not alike in the next frame or the next two, and was alike again after: it flashed.
fn flashes(name: &str, frames: &[Frame], series: &[Option<Place>], out: &mut Vec<Found>) {
    let mut i = 1;
    while i < series.len() {
        let Some(before) = series[i - 1] else {
            i += 1;
            continue;
        };
        if series[i].is_some_and(|at| before.alike(&at)) {
            i += 1;
            continue;
        }
        let limit = if series[i].is_none() { ABSENT_MAX } else { GAP_MAX };
        let back = (1..=limit).find(|&k| i + k < series.len() && series[i + k].is_some_and(|after| before.alike(&after)) && frames[i + k].ms.saturating_sub(frames[i].ms) <= WITHIN_MS);
        let Some(k) = back else {
            i += 1;
            continue;
        };
        // What cannot be seen before, in the frame and after does nothing that is seen, and what the person's hand on the list takes away and brings back is the person's.
        if (before.unseen() && series[i].as_ref().is_none_or(Place::unseen) && series[i + k].as_ref().is_none_or(Place::unseen)) || hands_between(frames, i - 1, i + k) {
            i += k + 1;
            continue;
        }
        // A row that is gone and stood at the edge of the box of the list is no flash that the eye can see: a scroll may take it out and bring it back.
        let at_edge = series[i].is_none()
            && row_key(name).is_some()
            && frames[i].list.or(frames[i - 1].list).is_some_and(|list| !list.holds(&before) || series[i + k].is_some_and(|after| !list.holds(&after)));
        if !at_edge {
            let frames_word = plural(k);
            let why = match series[i] {
                None => log(format!("gone for {k} frame{frames_word} and back at the same place")),
                Some(at) => log(format!("{} for {k} frame{frames_word} and back", before.differs(&at))),
            };
            out.push(Found { frame: frames[i].n, ms: frames[i].ms, element: name.to_string(), kind: Kind::Flash, why, rect: union_of(&[Some(before), series[i]]), span: k });
        }
        // The frame that was back is the end of this one: what is next is judged against it, and not against the frame that was away (whose way back would be told as a second flash).
        i += k + 1;
    }
}

/// An element that was shown for a frame or two, with nothing before and nothing after, and that stood in the box of the list where it came and went: a blink.
fn blinks(name: &str, frames: &[Frame], series: &[Option<Place>], out: &mut Vec<Found>) {
    let mut i = 0;
    while i < series.len() {
        if series[i].is_none() {
            i += 1;
            continue;
        }
        let start = i;
        while i < series.len() && series[i].is_some() {
            i += 1;
        }
        let end = i;
        if start == 0 || end >= series.len() || frames[end].ms.saturating_sub(frames[start].ms) >= BLINK_BELOW_MS {
            continue;
        }
        // Every place from `start` to `end` is a found one, so the two ends are there; the run is passed over if they were not.
        let (Some(first), Some(last)) = (series[start], series[end - 1]) else {
            continue;
        };
        if series[start..end].iter().flatten().all(Place::unseen) || hands_between(frames, start - 1, end) {
            continue;
        }
        // A row that came in from an edge of the box and went out of it by the same edge is a row that a scroll took through: it stood nowhere.
        let stood = match (frames[start].list, frames[end - 1].list) {
            (Some(came), Some(went)) if row_key(name).is_some() => came.holds(&first) || went.holds(&last),
            _ => true,
        };
        if stood {
            let shown = end - start;
            out.push(Found {
                frame: frames[start].n,
                ms: frames[start].ms,
                element: name.to_string(),
                kind: Kind::Blink,
                why: log(format!("shown for {} ms ({shown} frame{}) with nothing before or after", frames[end].ms.saturating_sub(frames[start].ms), plural(shown))),
                rect: union_of(&series[start..end]),
                span: shown,
            });
        }
    }
}

/// Whether a flash or a reflow of `element` is already told for any frame from `from` to `to` (the frames' numbers): a move that comes back is one thing that a person sees, and the
/// frames that it goes out in and comes back in are told once, by what says it best (the flash), and not again by the turns at its two ends.
fn told(out: &[Found], element: &str, from: u64, to: u64) -> bool {
    out.iter().any(|one| one.element == element && matches!(one.kind, Kind::Flash | Kind::Reflow) && one.frame <= to && one.frame + one.span as u64 >= from)
}

/// Whether the turn of `element` at frame `at`, which looks at the frames from `from` to `at`, is told already: by a flash or a reflow that stands in any of them, or by a jump of the gap
/// over the row that stands at `at`. A turn says no more than that does; the turns before it, which are told for their own frame, are no reason to leave it out.
fn told_at_all(out: &[Found], element: &str, from: u64, at: u64) -> bool {
    out.iter().any(|one| {
        one.element == element
            && one.frame <= at
            && one.frame + one.span as u64 >= if matches!(one.kind, Kind::Flash | Kind::Reflow) { from } else { at }
    })
}

/// A row that moved against the row over it, which is its neighbour in both frames, in one frame or two, or that went back the way it came: the gap between two messages was
/// changed at once. A gap that closes or opens over three frames or more, and goes on the one way, is a move that is made (the rows of the end of a Thread rise by an ease).
fn jumps(frames: &[Frame], out: &mut Vec<Found>) {
    type Pair = ((usize, usize), (usize, usize));
    // For each frame, the rows that stand one under another with no row between and can be seen: the gap between them and their places.
    let neighbours: Vec<BTreeMap<Pair, (f32, Place, Place)>> = frames
        .iter()
        .map(|frame| {
            let mut rows: Vec<((usize, usize), Place)> = frame.places.iter().filter_map(|(name, place)| row_key(name).map(|key| (key, *place))).collect();
            rows.sort_by_key(|(key, _)| *key);
            rows.windows(2)
                .filter(|window| !window[0].1.unseen() && !window[1].1.unseen())
                .map(|window| ((window[0].0, window[1].0), (window[1].1.y - window[0].1.bottom(), window[0].1, window[1].1)))
                .collect()
        })
        .collect();
    let pairs: BTreeSet<Pair> = neighbours.iter().flat_map(|frame| frame.keys().copied()).collect();
    for pair in pairs {
        // The frames in which the gap changed, and by how much: both rows are in both frames and neighbours.
        let mut changes: Vec<(usize, f32)> = Vec::new();
        for t in 1..frames.len() {
            if let (Some(was), Some(now)) = (neighbours[t - 1].get(&pair), neighbours[t].get(&pair)) {
                let change = now.0 - was.0;
                if change.abs() > MOVED {
                    changes.push((t, change));
                }
            }
        }
        // A run is the frames that changed it one way, one after the other.
        let mut at = 0;
        let mut before: Option<(usize, f32)> = None;
        while at < changes.len() {
            let (first, change) = changes[at];
            let mut stop = at + 1;
            while stop < changes.len() && changes[stop].0 == changes[stop - 1].0 + 1 && changes[stop].1.signum() == change.signum() {
                stop += 1;
            }
            let (last, length) = (changes[stop - 1].0, stop - at);
            let total: f32 = changes[at..stop].iter().map(|one| one.1).sum();
            let turned = before.is_some_and(|(ended, sign)| ended + 1 == first && sign != change.signum());
            before = Some((last, change.signum()));
            at = stop;
            if (!turned && length > 2) || frames[last].ms.saturating_sub(frames[first - 1].ms) > JUMP_WITHIN_MS {
                continue;
            }
            let (above, below) = (format!("{ROW_PREFIX}{}.{}", pair.0.0, pair.0.1), format!("{ROW_PREFIX}{}.{}", pair.1.0, pair.1.1));
            let (from, to) = (frames[first].n, frames[last].n);
            if told(out, &above, from, to) || told(out, &below, from, to) {
                continue;
            }
            let (was, now) = (neighbours[first - 1][&pair], neighbours[first][&pair]);
            let gap_was = was.0;
            let gap_now = gap_was + total;
            let went = if turned { log("went back, from".to_string()) } else { log("went from".to_string()) };
            out.push(Found {
                frame: frames[first].n,
                ms: frames[first].ms,
                element: below,
                kind: Kind::Jump,
                why: log(format!("the gap to the row over it {went} {gap_was:.1} to {gap_now:.1} points in {length} frame{}", plural(length))),
                rect: union_of(&[Some(was.1), Some(was.2), Some(now.1), Some(now.2)]),
                span: last - first,
            });
        }
    }
}

/// An element that was going one way and goes the other by `TURN_LEAST` points or more in the next frame: the lines of an answer that rise as it is written, and one of them (the
/// strip under a table, the last line) comes down for a frame and goes on rising. The person's own hand turning the list is no turn, and neither is a frame in which the box of the list
/// itself changed its height: what stands at the end of the list goes up and down with the edge of the box then.
fn turns(frames: &[Frame], out: &mut Vec<Found>) {
    let names: BTreeSet<&str> = frames.iter().flat_map(|frame| frame.places.keys().map(String::as_str)).filter(|name| !blank(name)).collect();
    for name in names {
        for t in 1..frames.len().saturating_sub(1) {
            let (Some(a), Some(b), Some(c)) = (frames[t - 1].places.get(name), frames[t].places.get(name), frames[t + 1].places.get(name)) else { continue };
            if a.unseen() || b.unseen() || c.unseen() {
                continue;
            }
            let (one, two) = (b.y - a.y, c.y - b.y);
            if one * two >= 0.0 || one.abs() < TURN_LEAST || two.abs() < TURN_LEAST || frames[t + 1].ms.saturating_sub(frames[t - 1].ms) > JUMP_WITHIN_MS {
                continue;
            }
            // The person's hand on the list, in these frames, moves what is in it by its own way.
            let handled = hands_between(frames, t - 1, t + 1);
            // The box of the list was made taller or shorter in these frames (the field under it came down a line, a card came or went): what rides on the end of the list goes up and down
            // with the edge of the box, and the turn that a row shows then is the box's own (`reflows` tells the box's height that comes back).
            let boxed = frames[t - 1..=t + 1].windows(2).any(|pair| match (pair[0].list, pair[1].list) {
                (Some(was), Some(now)) => (now.viewport - was.viewport).abs() > MOVED,
                _ => false,
            });
            if handled || boxed || told_at_all(out, name, frames[t - 1].n, frames[t + 1].n) {
                continue;
            }
            out.push(Found {
                frame: frames[t + 1].n,
                ms: frames[t + 1].ms,
                element: name.to_string(),
                kind: Kind::Jump,
                why: log(format!("turned by {two:+.1} points after {one:+.1} in the frame before")),
                rect: union_of(&[Some(*a), Some(*b), Some(*c)]),
                span: 0,
            });
        }
    }
}

/// A height that went away from where it was by `REFLOW_LEAST` or more and came back to it within `REFLOW_WITHIN` frames.
fn reflows(name: &str, frames: &[Frame], heights: &[Option<f32>], out: &mut Vec<Found>) {
    let mut i = 1;
    while i < heights.len() {
        let (Some(base), Some(now)) = (heights[i - 1], heights[i]) else {
            i += 1;
            continue;
        };
        if (now - base).abs() <= MOVED {
            i += 1;
            continue;
        }
        let mut worst = (now - base).abs();
        let mut back = None;
        for j in i + 1..heights.len().min(i + REFLOW_WITHIN + 1) {
            let Some(height) = heights[j] else { break };
            if frames[j].ms.saturating_sub(frames[i].ms) > WITHIN_MS {
                break;
            }
            if (height - base).abs() <= MOVED {
                back = Some(j);
                break;
            }
            worst = worst.max((height - base).abs());
        }
        match back {
            Some(j) if worst >= REFLOW_LEAST => {
                let far = heights[i..j].iter().flatten().map(|height| height - base).fold(0.0_f32, |far, d| if d.abs() > far.abs() { d } else { far });
                out.push(Found {
                    frame: frames[i].n,
                    ms: frames[i].ms,
                    element: name.to_string(),
                    kind: Kind::Reflow,
                    why: log(format!("height {base:.1} to {now:.1}, as far as {far:+.1} from where it began, and back after {} frame{}", j - i, plural(j - i))),
                    rect: [0.0; 4],
                    span: j - i,
                });
                // The frame that was back ends it: the next is judged against that one.
                i = j + 1;
            }
            _ => i += 1,
        }
    }
}

/// How many findings there are of each kind and family, the most first: what a table of a scene says.
pub(crate) fn ranked(found: &[Found]) -> Vec<(Kind, String, usize)> {
    let mut counts: BTreeMap<(Kind, String), usize> = BTreeMap::new();
    for one in found {
        *counts.entry((one.kind, family(&one.element))).or_default() += 1;
    }
    let mut ranked: Vec<_> = counts.into_iter().map(|((kind, family), count)| (kind, family, count)).collect();
    ranked.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)).then_with(|| a.1.cmp(&b.1)));
    ranked
}

/// What a person sees as ONE thing that went wrong: the findings of one frame and one kind that say the same words are one (the six elements of the strip under a table that all moved by
/// five points and a half are one row that moved). The table of a scene and the numbers of a report count these.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Event {
    pub frame: u64,
    pub ms: u64,
    pub kind: Kind,
    pub why: String,
    /// The names of the elements that did it, in the order of their names.
    pub elements: Vec<String>,
}

/// The findings put together as the events they are, in the order of frame, kind and words.
#[cfg(test)]
pub(crate) fn events(found: &[Found]) -> Vec<Event> {
    let mut by: BTreeMap<(u64, Kind, String), Event> = BTreeMap::new();
    for one in found {
        let event = by.entry((one.frame, one.kind, one.why.clone())).or_insert_with(|| Event { frame: one.frame, ms: one.ms, kind: one.kind, why: one.why.clone(), elements: Vec::new() });
        event.elements.push(one.element.clone());
    }
    let mut events: Vec<Event> = by.into_values().collect();
    for event in &mut events {
        event.elements.sort();
    }
    events
}

/// The events of each kind and lead, most first: the lead is the element whose family (or, for a row, its kind) comes first of the event's, so that the same event has the same name in
/// every run. `label` says how an element is called.
#[cfg(test)]
pub(crate) fn ranked_events(events: &[Event], label: impl Fn(&str) -> String) -> Vec<(Kind, String, usize)> {
    let mut counts: BTreeMap<(Kind, String), usize> = BTreeMap::new();
    for event in events {
        let Some(lead) = event.elements.iter().map(|name| label(name)).min() else { continue };
        *counts.entry((event.kind, lead)).or_default() += 1;
    }
    let mut ranked: Vec<_> = counts.into_iter().map(|((kind, lead), count)| (kind, lead, count)).collect();
    ranked.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)).then_with(|| a.1.cmp(&b.1)));
    ranked
}

/// The findings as the lines of `flashes.jsonl`: one JSON object each, with the frame, the time, the element, its family, the kind of row where it is a row, the kind of finding and
/// what is different. Never a word of the Thread: names and numbers only.
pub(crate) fn jsonl(found: &[Found], kinds: &BTreeMap<String, &'static str>) -> String {
    let mut text = String::new();
    for one in found {
        let line = serde_json::json!({
            "frame": one.frame,
            "ms": one.ms,
            "element": one.element,
            "family": family(&one.element),
            "row": kinds.get(&one.element).copied(),
            "kind": one.kind.word(),
            "why": one.why,
        });
        text.push_str(&line.to_string());
        text.push('\n');
    }
    text
}

/// The frames as lines of a file, for a look at what the detector was given: the number, the time, the list's numbers and each place, to a tenth of a point.
pub(crate) fn frames_jsonl(frames: &[Frame]) -> String {
    let mut text = String::new();
    for frame in frames {
        let places: serde_json::Map<String, serde_json::Value> = frame
            .places
            .iter()
            .map(|(name, p)| (name.clone(), serde_json::json!([round1(p.x), round1(p.y), round1(p.w), round1(p.h), round2(p.opacity)])))
            .collect();
        let list = frame.list.map(|list| {
            serde_json::json!({"follows": list.follows, "hands": list.hands, "top": round1(list.viewport_top), "viewport": round1(list.viewport), "content": round1(list.content)})
        });
        text.push_str(&serde_json::json!({"n": frame.n, "ms": frame.ms, "list": list, "places": places, "note": frame.note}).to_string());
        text.push('\n');
    }
    text
}

fn round1(v: f32) -> f64 {
    (f64::from(v) * 10.0).round() / 10.0
}

fn round2(v: f32) -> f64 {
    (f64::from(v) * 100.0).round() / 100.0
}

/// A line of the file of findings: what a script reads and a person never sees in the window (the lint of the window's words counts a call named `log` as a line of a log, not as a text).
fn log(line: String) -> String {
    line
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

/// Whether a probe name is one of the Thread's own, and not one of the names that are left out (`LEFT_OUT`).
pub(crate) fn watched(name: &str) -> bool {
    WATCHED.iter().any(|prefix| name.starts_with(prefix)) && !LEFT_OUT.iter().any(|prefix| name.starts_with(prefix))
}

std::thread_local! {
    /// Whether a recorder is about to read the rows: a window test or a script says so (`want`). Nothing is named for a window that nobody records (the lint of the controls reads every name).
    static WANTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The list of the Thread that was drawn last: a Thread says so in each frame (`this_list`), the recorder reads its numbers.
    static LIST: RefCell<Option<WeakEntity<MessageScrollerState>>> = const { RefCell::new(None) };
    /// What kind of row a name was last drawn as (`row_mark`), so that a finding can say whether it was an answer, a tool, a thought.
    static KINDS: RefCell<BTreeMap<String, &'static str>> = const { RefCell::new(BTreeMap::new()) };
    /// How much of the answer that is paced was in view at the last look of the pace, and how much of it had come: its item, the bytes in view, the bytes that came (`note_cut`).
    static CUT: std::cell::Cell<Option<(usize, usize, usize)>> = const { std::cell::Cell::new(None) };
    /// How tall the row in the glide box at the end of the list is when it is laid out whole (`note_natural`): its item and part, and its own height; the box is as tall as the glide has got to.
    static NATURAL: std::cell::Cell<Option<(usize, usize, f32)>> = const { std::cell::Cell::new(None) };
}

/// The box at the end of the list says how tall its row is, for the frame that is drawn next to write down (a recording only).
pub(super) fn note_natural(item: usize, part: usize, height: f32) {
    if wanted() {
        NATURAL.with(|slot| slot.set(Some((item, part, height))));
    }
}

/// The pace of the answer that is being written says how much of it is in view and how much has come, for the frame that is drawn next to write down (a recording only).
pub(super) fn note_cut(cut: Option<(usize, usize, usize)>) {
    if wanted() {
        CUT.with(|slot| slot.set(cut));
    }
}

/// What a recording knows of a frame that the places do not say: the cut of the paced answer (`ITEM:IN_VIEW:CAME`, bytes; `-` where no answer is paced), the height of the row in the
/// glide box at the end (`ITEM.PART:POINTS`) and the kind of each row that is in the table (`ITEM.PART=kind`). A window test writes its own note over this.
fn frame_note(places: &BTreeMap<String, Place>) -> Option<String> {
    if !wanted() {
        return None;
    }
    let cut = CUT.with(std::cell::Cell::take).map_or_else(|| "-".to_string(), |(item, shown, came)| format!("{item}:{shown}:{came}"));
    let kinds = KINDS.with(|kinds| {
        let kinds = kinds.borrow();
        places.keys().filter_map(|name| Some(format!("{}={}", name.strip_prefix(ROW_PREFIX)?, kinds.get(name)?))).collect::<Vec<_>>().join(",")
    });
    let natural = NATURAL.with(std::cell::Cell::take).map_or_else(|| "-".to_string(), |(item, part, height)| format!("{item}.{part}:{height:.1}"));
    // Three pieces with no blank in them, as a key and its value are, and not one text with words in it (the lint of the English outside `tr!` reads a recording's note as a sentence).
    Some([format!("cut={cut}"), format!("nat={natural}"), format!("kinds={kinds}")].join(" "))
}

/// A window test or a script begins (or ends) to record: only then does a Thread name its rows (`row_mark`).
pub(crate) fn want(on: bool) {
    WANTED.with(|wanted| wanted.set(on));
}

/// Whether the rows are to be named now.
fn wanted() -> bool {
    WANTED.with(std::cell::Cell::get)
}

/// The Thread that draws now has this list: its numbers are what the next `Recorder::look` reads.
pub(super) fn this_list(list: &Entity<MessageScrollerState>) {
    // The rows that the Thread draws now are named again as it paints them: one that is not drawn in this frame must not be found where an earlier frame drew it (a window
    // test draws with no open frame that would drop the name).
    crate::probe::forget_named(ROW_PREFIX);
    LIST.with(|slot| *slot.borrow_mut() = Some(list.downgrade()));
}

/// The list's numbers now, where a Thread has drawn its list.
fn list_facts(cx: &App) -> Option<ListFacts> {
    let weak = LIST.with(|slot| slot.borrow().clone())?;
    weak.read_with(cx, |state, _| {
        let (viewport, content) = state.extent();
        ListFacts { follows: state.is_following_tail(), hands: state.hand().0, viewport_top: state.viewport_top(), viewport, content }
    })
    .ok()
}

/// Where the scroll thumb would stand, where the library draws one: the list's numbers say whether its rows are taller than its box, and where in them the box stands.
fn thumb_of(cx: &App) -> Option<Place> {
    let weak = LIST.with(|slot| slot.borrow().clone())?;
    weak.read_with(cx, |state, _| {
        let (viewport, content) = state.thumb();
        if content <= viewport + 0.5 {
            return None;
        }
        let top = state.viewport_top() + state.thumb_offset() / content * viewport;
        Some(Place::at(0.0, top, THUMB_WIDTH, viewport * viewport / content))
    })
    .ok()
    .flatten()
}

/// `row` marked as the row `ITEM.PART` of the Thread, of this kind, for the table of the frame. It is no box of its own: the layout, the hits and the paint are the row's.
pub(super) fn row_mark(row: AnyElement, item: usize, part: usize, kind: &'static str) -> AnyElement {
    if !wanted() {
        return row;
    }
    let name = format!("{ROW_PREFIX}{item}.{part}");
    KINDS.with(|kinds| kinds.borrow_mut().insert(name.clone(), kind));
    RowMark { inner: row, name }.into_any_element()
}

struct RowMark {
    inner: AnyElement,
    name: String,
}

impl IntoElement for RowMark {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

impl Element for RowMark {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        (self.inner.request_layout(window, cx), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        crate::probe::note(&self.name, bounds);
        self.inner.prepaint(window, cx);
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        self.inner.paint(window, cx);
    }
}

/// Every frame that was drawn since it was made, as the detector reads them.
#[derive(Default)]
pub(crate) struct Recorder {
    pub frames: Vec<Frame>,
}

/// The most frames that a recorder keeps: a scene is seconds long, and a run that forgot to stop is not to fill the memory.
const MOST_FRAMES: usize = 20_000;

impl Recorder {
    /// Writes down the frame that was drawn last, as the registry of the probe holds it: the places of the rows in the box of the list and of everything else that is watched. A
    /// window test forgets the registry before it draws (`probe::forget`) and a scripted run's frame drops the names that it did not paint, so what is here is what the frame drew.
    pub(crate) fn look(&mut self, ms: u64, cx: &App) {
        let list = list_facts(cx);
        let mut places = BTreeMap::new();
        for line in crate::probe::all().lines() {
            let Some((name, _)) = line.rsplit_once(": ") else { continue };
            if !(watched(name) || row_key(name).is_some()) {
                continue;
            }
            let Some((x, y, w, h, opacity, ..)) = crate::probe::drawn_of(name) else { continue };
            let place = Place { x, y, w, h, opacity };
            // The rows that the list lays out beyond its box (`LIST_OVERDRAW`) are not on the screen, and what they do is not seen.
            if row_key(name).is_some() && list.is_some_and(|list| !list.sees(&place)) {
                continue;
            }
            places.insert(name.to_string(), place);
        }
        if let Some(thumb) = thumb_of(cx) {
            places.insert(THUMB.to_string(), thumb);
        }
        let n = self.frames.last().map_or(1, |frame| frame.n + 1);
        if self.frames.len() >= MOST_FRAMES {
            self.frames.remove(0);
        }
        let note = frame_note(&places);
        self.frames.push(Frame { n, ms, places, list, note });
    }

    /// Everything that the frames so far hold.
    pub(crate) fn found(&self) -> Vec<Found> {
        find(&self.frames)
    }
}

/// What kind of row a name was drawn as (`row_mark`), for the findings of a run.
pub(crate) fn kinds() -> BTreeMap<String, &'static str> {
    KINDS.with(|kinds| kinds.borrow().clone())
}

// ---- What the pictures say ----------------------------------------------------------------------------------------------------------------------------------

/// A channel of a pixel that differs by more than this (of 255) between two pictures is a pixel that changed.
const PIXEL_STEP: u8 = 24;

/// How much of a row's picture must change, as a share of its pixels, to be a change that is looked at: a caret or a pulse is less than this.
const PIXEL_LEAST: f32 = 0.004;

/// The last lines of the row that is being written, in points: the words come there, and what is compared is what stands over them.
const TAIL: f32 = 60.0;

/// The share of the pixels of `rect` (left, top, width, height in pixels) whose colour differs between the two pictures by more than `PIXEL_STEP`.
pub(crate) fn changed_share(a: &image::RgbaImage, b: &image::RgbaImage, rect: [u32; 4]) -> f32 {
    let [x, y, w, h] = rect;
    let right = (x + w).min(a.width()).min(b.width());
    let bottom = (y + h).min(a.height()).min(b.height());
    if right <= x || bottom <= y {
        return 0.0;
    }
    let mut changed = 0u64;
    for py in y..bottom {
        for px in x..right {
            let (p, q) = (a.get_pixel(px, py), b.get_pixel(px, py));
            if (0..3).any(|channel| p[channel].abs_diff(q[channel]) > PIXEL_STEP) {
                changed += 1;
            }
        }
    }
    changed as f32 / (u64::from(right - x) * u64::from(bottom - y)) as f32
}

/// The part of each row, in points (left, top, width, height), whose picture is compared across three frames: a row that stood in the same place and was as wide in all three, from its top
/// to its bottom as far as the shortest of the three had it, cut to the box of the list, and with the last lines of the row that is written left out (and the line of the work under it:
/// it pulses by design).
fn row_regions(frames: [&Frame; 3]) -> Vec<(String, [f32; 4])> {
    let [a, b, c] = frames;
    let written = c.places.keys().filter_map(|name| row_key(name).map(|key| (key, name))).max().map(|(_, name)| name.clone());
    let line_top = frames.iter().filter_map(|frame| frame.places.get("chat-live-line").map(|place| place.y)).fold(f32::MAX, f32::min);
    let same = |p: &Place, q: &Place| (p.x - q.x).abs() <= MOVED && (p.y - q.y).abs() <= MOVED && (p.w - q.w).abs() <= MOVED;
    let mut regions = Vec::new();
    for (name, now) in &c.places {
        if row_key(name).is_none() {
            continue;
        }
        let (Some(first), Some(second)) = (a.places.get(name), b.places.get(name)) else { continue };
        if !(same(first, second) && same(second, now)) {
            continue;
        }
        let mut bottom = first.bottom().min(second.bottom()).min(now.bottom());
        if written.as_deref() == Some(name.as_str()) {
            bottom = (bottom - TAIL).min(line_top);
        }
        let (top, bottom) = match c.list {
            Some(list) => (now.y.max(list.viewport_top), bottom.min(list.viewport_top + list.viewport)),
            None => (now.y, bottom),
        };
        if bottom - top >= 16.0 {
            regions.push((name.clone(), [now.x, top, now.w, bottom - top]));
        }
    }
    regions
}

/// The rows whose picture changed between `frames[0]` and `frames[1]` and was back as it was in `frames[2]`: the words of a row that stands where it stood went and came back
/// (a fade that begins again, a block that is drawn again), which no box or name says. `scale` is the pixels to a point.
pub(crate) fn pixel_flashes(frames: [&Frame; 3], images: [&image::RgbaImage; 3], scale: f32) -> Vec<Found> {
    let mut found = Vec::new();
    for (name, rect) in row_regions(frames) {
        let px = [(rect[0] * scale) as u32, (rect[1] * scale) as u32, (rect[2] * scale) as u32, (rect[3] * scale) as u32];
        let (out, back, over) = (changed_share(images[0], images[1], px), changed_share(images[1], images[2], px), changed_share(images[0], images[2], px));
        if out >= PIXEL_LEAST && back >= PIXEL_LEAST && over <= out * 0.25 {
            found.push(Found {
                frame: frames[1].n,
                ms: frames[1].ms,
                element: name,
                kind: Kind::Flash,
                why: log(format!("its picture changed in {:.1}% of its pixels and was back in the frame after ({:.1}% still differ from before)", out * 100.0, over * 100.0)),
                rect,
                span: 1,
            });
        }
    }
    found
}

// ---- The script step -------------------------------------------------------------------------------------------------------------------------------------

/// How many pictures of frames are kept to put beside each other when a finding comes (it comes a frame or two after the frame that it is about).
const RING: usize = 8;

/// The most pairs of pictures that one run writes: a flash that repeats in every frame is shown by the first of them.
const MOST_PAIRS: usize = 60;

/// What a recording that a script began holds.
struct Active {
    recorder: Recorder,
    began: std::time::Instant,
    /// Where the pairs of pictures go, when the script asked for them.
    pictures: Option<PathBuf>,
    ring: VecDeque<(u64, image::RgbaImage, f32)>,
    written: BTreeSet<(u64, String, Kind)>,
    pairs: usize,
    /// What the pictures of the rows said (`pixel_flashes`), which the boxes of the frames do not.
    pixel: Vec<Found>,
}

std::thread_local! {
    static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) };
}

/// Whether a script's recording is on: a frame that is drawn then asks `after_frame` to write it down.
pub(crate) fn recording() -> bool {
    ACTIVE.with(|active| active.borrow().is_some())
}

/// The step `flashes ARGS` of a script: `start [png DIR]` begins to write down every frame that is drawn (and, with `png`, to put a picture of the two frames of each finding
/// into DIR), `stop OUT [frames FILE]` ends it, writes the findings as lines to OUT (and the frames to FILE) and says on the error stream how many there were of each kind.
pub(crate) fn step(args: &str) {
    let mut words = args.split_whitespace();
    match words.next() {
        Some("start") => {
            let pictures = match (words.next(), words.next()) {
                (Some("png"), Some(dir)) => {
                    let dir = PathBuf::from(dir);
                    if let Err(error) = std::fs::create_dir_all(&dir) {
                        eprintln!("cursio: flashes: cannot make {}: {}", dir.display(), crate::io_words::why(&error));
                    }
                    Some(dir)
                }
                _ => None,
            };
            KINDS.with(|kinds| kinds.borrow_mut().clear());
            want(true);
            ACTIVE.with(|active| {
                *active.borrow_mut() = Some(Active { recorder: Recorder::default(), began: std::time::Instant::now(), pictures, ring: VecDeque::new(), written: BTreeSet::new(), pairs: 0, pixel: Vec::new() });
            });
        }
        Some("stop") => {
            let Some(out) = words.next() else {
                eprintln!("cursio: flashes: stop needs the file for the findings");
                return;
            };
            let frames_file = match (words.next(), words.next()) {
                (Some("frames"), Some(file)) => Some(file.to_string()),
                _ => None,
            };
            let Some(active) = ACTIVE.with(|active| active.borrow_mut().take()) else {
                eprintln!("cursio: flashes: stop without start");
                return;
            };
            want(false);
            let mut found = active.recorder.found();
            found.extend(active.pixel.iter().cloned());
            found.sort_by(|a, b| (a.frame, a.kind, &a.element).cmp(&(b.frame, b.kind, &b.element)));
            write_file(out, &jsonl(&found, &kinds()));
            if let Some(file) = frames_file {
                write_file(&file, &frames_jsonl(&active.recorder.frames));
            }
            let counts: Vec<String> = Kind::ALL.iter().map(|kind| format!("{}={}", kind.word(), found.iter().filter(|one| one.kind == *kind).count())).collect();
            let worst: Vec<String> = ranked(&found).into_iter().take(6).map(|(kind, family, count)| log(format!("{} {family} x{count}", kind.word()))).collect();
            eprintln!(
                "cursio: flashes: {} frames, {} findings ({}), {} pairs of pictures; most: {}",
                active.recorder.frames.len(),
                found.len(),
                counts.join(" "),
                active.pairs,
                if worst.is_empty() { "none".to_string() } else { worst.join(", ") }
            );
        }
        other => eprintln!("cursio: flashes: expected start or stop, got {other:?}"),
    }
}

fn write_file(path: &str, text: &str) {
    if let Err(error) = std::fs::write(path, text) {
        eprintln!("cursio: cannot write {path}: {}", crate::io_words::why_at(Path::new(path), &error));
    }
}

/// A frame was drawn: writes it down, and with pictures asked for, keeps its picture and puts the pair of pictures of every finding that is new into the folder.
pub(crate) fn after_frame(window: &gpui_kit::AnyWindowHandle, cx: &mut gpui_kit::AsyncApp) {
    if !recording() {
        return;
    }
    let wants_pictures = ACTIVE.with(|active| active.borrow().as_ref().is_some_and(|active| active.pictures.is_some()));
    #[cfg(feature = "native-browser")]
    let engine = engine_piece(window, cx);
    let spans = spans_piece();
    cx.update(|app| {
        ACTIVE.with(|active| {
            if let Some(active) = active.borrow_mut().as_mut() {
                // The clock that the run keeps: the stepped one where `tick` steps it, the wall's where the frames are drawn in real time.
                let ms = if crate::widgets::step_mode() { crate::widgets::clock_ms() } else { active.began.elapsed().as_millis() as u64 };
                active.recorder.look(ms, app);
                if let Some(frame) = active.recorder.frames.last_mut() {
                    frame.note = Some(frame.note.take().map_or(spans.clone(), |note| format!("{note} {spans}")));
                }
                #[cfg(feature = "native-browser")]
                if let (Some(piece), Some(frame)) = (engine, active.recorder.frames.last_mut()) {
                    frame.note = Some(frame.note.take().map_or(piece.clone(), |note| format!("{note} {piece}")));
                }
            }
        });
    });
    if !wants_pictures {
        return;
    }
    let Ok((Ok(mut image), scale)) = window.update(cx, |_, window, _| (window.render_to_image(), window.scale_factor())) else { return };
    over_backdrop(&mut image, 0xd7dae0);
    ACTIVE.with(|active| {
        let mut active = active.borrow_mut();
        let Some(active) = active.as_mut() else { return };
        let n = active.recorder.frames.last().map_or(0, |frame| frame.n);
        active.ring.push_back((n, image, scale));
        while active.ring.len() > RING {
            active.ring.pop_front();
        }
        // What the last frames say by their boxes and names, and what their pictures say: a finding is written once, and a picture of the pair of frames goes with it.
        let frames = &active.recorder.frames;
        let len = frames.len();
        let mut fresh: Vec<(Found, bool)> = find(&frames[len.saturating_sub(RING)..]).into_iter().map(|one| (one, false)).collect();
        for gap in 1..=GAP_MAX {
            if len < gap + 2 {
                continue;
            }
            let triple = [&frames[len - gap - 2], &frames[len - gap - 1], &frames[len - 1]];
            let pictures: Vec<&(u64, image::RgbaImage, f32)> = triple.iter().filter_map(|frame| active.ring.iter().find(|(number, ..)| *number == frame.n)).collect();
            if let [first, second, third] = pictures.as_slice() {
                fresh.extend(pixel_flashes(triple, [&first.1, &second.1, &third.1], first.2).into_iter().map(|one| (one, true)));
            }
        }
        for (one, from_pictures) in fresh {
            let key = (one.frame, one.element.clone(), one.kind);
            if active.written.contains(&key) {
                continue;
            }
            active.written.insert(key);
            if from_pictures {
                active.pixel.push(one.clone());
            }
            if active.pairs < MOST_PAIRS
                && let Some(dir) = active.pictures.clone()
                && write_pair(&dir, active.pairs + 1, &one, &active.ring)
            {
                active.pairs += 1;
            }
        }
    });
}

std::thread_local! {
    /// The items that the list said and the items that the table has, as `item@top`.
    static SPANS_ITEMS: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

std::thread_local! {
    /// What the rows of the Thread did in the frame that is being drawn: the table was begun (1), how many rows the list said, how many of them no row had said, how many rows the table has,
    /// and how far the list's box was from the box that the rows were told of (the top and the height, in tenths of a point).
    static SPANS: std::cell::Cell<Option<[i64; 6]>> = const { std::cell::Cell::new(None) };
}

/// The table of the rows was begun in this frame.
pub(super) fn spans_began() {
    SPANS.with(|seen| seen.set(Some([1, 0, 0, 0, 0, 0])));
}

/// What the list said of its rows in this frame (`Spans::complete`), and how its box stood against the rows' (`ChatView::told`). `over` are the rows that were told over the list's first
/// row, by the heights that were kept of them: they are in `rows` as well, and a note of them (`over=`) is made only where there are some.
pub(super) fn spans_completed(listed: &[(usize, f32, f32)], added: usize, over: &[(usize, f32, f32)], rows: &[(usize, f32, f32)]) {
    SPANS.with(|seen| {
        let mut now = seen.get().unwrap_or_default();
        now[1] = listed.len() as i64;
        now[2] = added as i64;
        now[3] = rows.len() as i64;
        seen.set(Some(now));
    });
    let say = |rows: &[(usize, f32, f32)]| rows.iter().map(|(item, top, _)| format!("{item}@{top:.0}")).collect::<Vec<_>>().join(",");
    let mut pieces = vec![format!("list={}", say(listed)), format!("rows={}", say(rows))];
    if !over.is_empty() {
        pieces.push(format!("over={}", say(over)));
    }
    SPANS_ITEMS.with(|items| *items.borrow_mut() = pieces.join(" "));
}

/// How far the list's box was from the box of the rows, in tenths of a point: its top and its height.
pub(super) fn spans_box(top: f32, height: f32) {
    SPANS.with(|seen| {
        let mut now = seen.get().unwrap_or_default();
        now[4] = (top * 10.0).round() as i64;
        now[5] = (height * 10.0).round() as i64;
        seen.set(Some(now));
    });
}

/// The piece of the note of a frame that says what the table of rows did in it: `spans=B.L.A.R.dT.dH`, or `spans=-` where it was not begun.
fn spans_piece() -> String {
    let items = SPANS_ITEMS.with(|items| std::mem::take(&mut *items.borrow_mut()));
    SPANS.with(|seen| seen.take()).map_or("spans=-".to_string(), |now| [format!("spans={}", now.iter().map(i64::to_string).collect::<Vec<_>>().join(".")), items].join(" "))
}

#[cfg(feature = "native-browser")]
std::thread_local! {
    /// What the engine had counted when the frame before was written down.
    static ENGINE: std::cell::Cell<[u64; 5]> = const { std::cell::Cell::new([0; 5]) };
}

/// On the renderer that ships (GPUI Fast) what the engine did with the frame that was drawn last, as a piece of its note: `engine=C.R.B.U.D`, how many scroll layers it composited from
/// their tiles, how many it painted again, how many views it built, how many it drew again from the frame before, and how many layers it dropped, since the frame before. A frame that
/// composited a layer did not prepaint the rows that the layer held, and the table of that frame has none of them.
#[cfg(feature = "native-browser")]
fn engine_piece(window: &gpui_kit::AnyWindowHandle, cx: &mut gpui_kit::AsyncApp) -> Option<String> {
    let now = window
        .update(cx, |_, window, _| {
            let stats = window.layout_stats();
            [stats.layer_frames_composited, stats.layer_frames_repainted, stats.views_built, stats.views_reused, stats.layers_demoted]
        })
        .ok()?;
    let before = ENGINE.with(|seen| seen.replace(now));
    let change: Vec<String> = now.iter().zip(before).map(|(now, before)| now.saturating_sub(before).to_string()).collect();
    Some(format!("engine={}", change.join(".")))
}

/// The window is see-through where the glass would be; for a picture it is put over a plain colour, as the other pictures of a run are.
fn over_backdrop(image: &mut image::RgbaImage, backdrop: u32) {
    let back = [(backdrop >> 16) as u8, (backdrop >> 8) as u8, backdrop as u8];
    for pixel in image.pixels_mut() {
        let alpha = u32::from(pixel[3]);
        if alpha == 255 {
            continue;
        }
        for channel in 0..3 {
            pixel[channel] = ((u32::from(pixel[channel]) * alpha + u32::from(back[channel]) * (255 - alpha)) / 255) as u8;
        }
        pixel[3] = 255;
    }
}

/// Puts the frame before the finding and the frame of it side by side in one picture, cropped round the element (the whole box of the list where the finding is the list's), and
/// says whether it could: the two frames must both be among the pictures that are kept.
fn write_pair(dir: &Path, seq: usize, found: &Found, ring: &VecDeque<(u64, image::RgbaImage, f32)>) -> bool {
    let find_frame = |n: u64| ring.iter().find(|(frame, ..)| *frame == n);
    let (Some((_, before, scale)), Some((_, at, _))) = (find_frame(found.frame.wrapping_sub(1)), find_frame(found.frame)) else { return false };
    let (width, height) = (before.width(), before.height());
    let crop = |rect: [f32; 4]| -> (u32, u32, u32, u32) {
        if rect[2] <= 0.0 || rect[3] <= 0.0 {
            return (0, 0, width, height);
        }
        let margin = 24.0;
        let left = ((rect[0] - margin).max(0.0) * scale) as u32;
        let top = ((rect[1] - margin).max(0.0) * scale) as u32;
        let right = (((rect[0] + rect[2] + margin) * scale) as u32).min(width);
        let bottom = (((rect[1] + rect[3] + margin) * scale) as u32).min(height);
        if right <= left || bottom <= top { (0, 0, width, height) } else { (left, top, right - left, bottom - top) }
    };
    let (x, y, w, h) = crop(found.rect);
    let a = image::imageops::crop_imm(before, x, y, w, h).to_image();
    let b = image::imageops::crop_imm(at, x, y, w, h).to_image();
    let gap = 8;
    let mut both = image::RgbaImage::from_pixel(w * 2 + gap, h, image::Rgba([214, 40, 140, 255]));
    image::imageops::replace(&mut both, &a, 0, 0);
    image::imageops::replace(&mut both, &b, i64::from(w + gap), 0);
    let name = format!("flash-{seq:03}-{}-{}-f{}.png", found.kind.word(), found.element.replace(['/', ' '], "_"), found.frame);
    match both.save(dir.join(&name)) {
        Ok(()) => true,
        Err(error) => {
            eprintln!("cursio: flashes: cannot write {name}: {error}");
            false
        }
    }
}
