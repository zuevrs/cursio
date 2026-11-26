//! The boxes of a Thread as one list, the first of the lints of its gaps and edges (`thread_gaps_lint`, `thread_edges_lint`): a window opened over
//! a state of the Thread (`thread_scenes`), drawn at a width until it has settled, and every row that it draws read back with the boxes that stand
//! in it. What is measured is read from the drawing here and nowhere else, to the exact point: the places that `probe::all` prints are whole points,
//! and a gap read from two of them is a point out.

use super::strip_narrow::{Boxes, Square, boxes, settle, size_to};
use super::message_time::{pass, tell};
use super::review_run::{resized, review_with, reviewer_hears, thread as review_thread};
use super::side::hello;
use super::thought_line::message;
use super::thread_scenes::{Scene, Setup, scenes};
use crate::chat_ui::tests::thread_set::OVERHANG;
use super::*;
use std::collections::BTreeMap;
use std::time::Duration;

/// How tall the window is made: taller than the whole of the longest state, so that the list draws every row and none is left to its own
/// habit of drawing only what is in view.
pub(super) const HIGH: f32 = 6000.0;

/// The widths that the lints draw at: a narrow pane, two panes side by side and a wide window.
pub(super) const WIDTHS: [f32; 3] = [410.0, 700.0, 1100.0];

/// A window over the state `scene`, with the Thread told as the scene says, and a card open over the field where the scene has one.
pub(super) fn open(cx: &mut TestAppContext, scene: &Scene) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    match scene.setup {
        Setup::Review => return open_review(cx),
        Setup::NextDay => return open_next_day(cx, scene),
        Setup::Plain | Setup::Away => {}
    }
    let said = scene.said.clone();
    let (guard, handle, terminal, view) = if scene.grouped { grouped_window(cx, true, said) } else { chat_window(cx, true, said) };
    if scene.setup == Setup::Away {
        reader_above_the_end(cx, handle, &terminal, &view, &scene.later);
    } else if !scene.put.is_empty() || !scene.later.is_empty() {
        cx.update(|cx| {
            terminal.update(cx, |terminal, cx| {
                for item in &scene.put {
                    terminal.chat_put(item.clone(), cx);
                }
                if !scene.later.is_empty() {
                    terminal.hears(&scene.later, cx);
                }
            })
        });
    }
    if !scene.open.is_empty() {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            for &ix in &scene.open {
                view.update(cx, |view, cx| view.toggle(&format!("tool-{ix}"), ix, cx));
            }
            window.render_frame(cx);
        })
        .unwrap();
    }
    if scene.ask {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    }
    (guard, handle, terminal, view)
}

/// The reader is above the end of a long Thread while `later` comes, and then reads down to the end: the New line stays over the first thing that came
/// (`thread_look`, which draws the same, in a window that is 860 by 640).
fn reader_above_the_end(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, later: &[Event]) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.render_frame(cx);
        let list = view.read(cx).list.clone();
        list.update(cx, |list, cx| list.scroll_to_item(6, cx));
        window.render_frame(cx);
        window.render_frame(cx);
        terminal.update(cx, |terminal, cx| terminal.hears(later, cx));
        view.update(cx, |view, cx| view.sync(cx));
        window.render_frame(cx);
        list.update(cx, |list, cx| list.scroll_to_end(cx));
        window.render_frame(cx);
    })
    .unwrap();
}

/// A Thread whose messages are timed (a message that was there when the view began has no time, and no line of a day is drawn over the one after it): the
/// window is empty, its first moments go by, `said` is told, a night goes by with the window open (a day and an hour of its clock), and `later` is told after it.
/// The first message of it has the line of its day over it (`day_line`, which draws the same).
fn open_next_day(cx: &mut TestAppContext, scene: &Scene) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    size_to(cx, handle, 860.0, 760.0);
    pass(cx, handle, &view, 2_000);
    tell(cx, handle, &terminal, &view, scene.said.clone());
    pass(cx, handle, &view, 1_000);
    pass(cx, handle, &view, 25 * 3_600 * 1_000);
    tell(cx, handle, &terminal, &view, scene.later.clone());
    pass(cx, handle, &view, 1_000);
    (guard, handle, terminal, view)
}

/// A Thread whose turn changed a file, and a review of it that Codex has done: its card stands under the answer (`review_card`, which draws the same). The pane that
/// the stand-in way of starting one made is kept for as long as the window is read, and never given back.
fn open_review(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view, standing) = review_thread(cx);
    review_with(cx, handle, &view, "codex");
    reviewer_hears(cx, &standing, hello("rev-1"));
    reviewer_hears(
        cx,
        &standing,
        vec![
            message("What the person asked:\nfix the build"),
            Event::Started,
            Event::Said { text: "The change drops a check in src/app.rs.\n\nA second paragraph that only Open shows.".into(), fresh: true },
            Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 4 },
        ],
    );
    resized(cx, handle, &view);
    std::mem::forget(standing);
    (guard, handle, terminal, view)
}

/// One thing that stands in the Thread, as the window drew it: its name and its box, to the exact point.
#[derive(Clone, Debug)]
pub(super) struct Piece {
    pub name: String,
    /// The prefix or the name of the family that found it (`Dump::pieces`), and none for a box that was read by its name.
    pub family: &'static str,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Piece {
    fn of(name: &str, (x, y, w, h): Square) -> Piece {
        Piece { name: name.to_string(), family: "", left: x, top: y, right: x + w, bottom: y + h }
    }

    pub(super) fn width(&self) -> f32 {
        self.right - self.left
    }

    pub(super) fn height(&self) -> f32 {
        self.bottom - self.top
    }
}

/// A kind of box that the Thread names by a prefix and the number of the thing (`chat-tool-4`), or by one name that it has once (`chat-field`), and how
/// far the box that is drawn is from the thing that stands in the flow of the list: a row of a tool is drawn in a box that is a point over and a point
/// under its line, so that it is easy to hit, and a card of a plan is named by what is inside its border.
#[derive(Clone, Copy, Debug)]
pub(super) struct Family {
    pub prefix: &'static str,
    /// The name is the prefix and no number.
    pub once: bool,
    /// How far in from the top, the right, the bottom and the left of the drawn box the thing stands; a negative number is how far it stands out.
    pub inset: [f32; 4],
}

impl Family {
    pub(super) const fn plain(prefix: &'static str) -> Family {
        Family { prefix, once: false, inset: [0.0; 4] }
    }

    pub(super) const fn once(name: &'static str) -> Family {
        Family { prefix: name, once: true, inset: [0.0; 4] }
    }

    pub(super) const fn inset(prefix: &'static str, top: f32, right: f32, bottom: f32, left: f32) -> Family {
        Family { prefix, once: false, inset: [top, right, bottom, left] }
    }

    /// A thing that is named once and whose words stand `left` points inside the box that is drawn for it (the field's text: the kit leaves
    /// `field::KIT_SIDE` of its own at each side of the smallest textarea).
    pub(super) const fn once_inset(name: &'static str, left: f32) -> Family {
        Family { prefix: name, once: true, inset: [0.0, 0.0, 0.0, left] }
    }

    fn names(&self, name: &str) -> bool {
        if self.once { name == self.prefix } else { numbered(name, self.prefix) }
    }
}

/// The blocks of an answer: each is named by the id of its place (`part_id`: the answer in the top bits, the place in the block under them), on the
/// box that stands in the flow, so that a heading's own room above it is not in its box.
pub(super) const BLOCKS: &[Family] = &[
    Family::plain("chat-prose-"),
    Family::plain("chat-heading-"),
    Family::plain("chat-quote-"),
    Family::plain("chat-list-"),
    Family::plain("chat-rule-"),
    // A card is named by what is inside its border: the box that stands in the flow is a point more on each side.
    Family::inset("chat-code-", -1.0, -1.0, -1.0, -1.0),
    Family::plain("chat-call-"),
    Family::plain("chat-details-"),
    Family::plain("chat-visual-preview-"),
    Family::plain("chat-visual-source-"),
];

/// What stands in the flow of the list, a kind of row each: the line of a row of work is a point inside the box that is drawn for it (`OVERHANG`), and the
/// card of a plan is named by what is inside its border.
pub(super) const ROWS: &[Family] = &[
    Family::plain("msg-box-"),
    Family::plain("chat-carried-"),
    Family::plain("chat-said-"),
    Family::inset("chat-thought-", OVERHANG, 0.0, OVERHANG, 0.0),
    Family::inset("chat-fold-", OVERHANG, 0.0, OVERHANG, 0.0),
    Family::inset("chat-tool-", OVERHANG, 0.0, OVERHANG, 0.0),
    Family::inset("chat-plan-", -1.0, -1.0, -1.0, -1.0),
    Family::plain("chat-note-"),
    Family::plain("chat-footer-"),
];

/// The items of a list of an answer, each named by the id of its place in its list (`item_id`).
pub(super) const BULLETS: &[Family] = &[Family::plain("chat-bullet-")];

/// Whether `name` is `prefix` and then the number of one thing, and not another name that begins the same (`chat-tool-body-4` and `chat-ask-4-0` are not
/// `chat-tool-` and `chat-ask-`, `chat-code-copy-7` is not `chat-code-`).
pub(super) fn numbered(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix).is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// The number that `name` ends in, when it is `prefix` and that number.
pub(super) fn number_after(name: &str, prefix: &str) -> Option<usize> {
    numbered(name, prefix).then(|| name[prefix.len()..].parse().ok()).flatten()
}

/// The answer and the place in it of a block that is named by its id, and none for a block of a fold's body (its place is above those that an answer has,
/// `inner_at`).
pub(super) fn block_of(name: &str) -> Option<(usize, usize)> {
    let digits = BLOCKS.iter().find_map(|family| numbered(name, family.prefix).then(|| &name[family.prefix.len()..]))?;
    let id: u64 = digits.parse().ok()?;
    let (answer, at) = (((id >> 44) & 0xF_FFFF) as usize, ((id >> 20) & 0xFF_FFFF) as usize);
    (at < 1 << 23).then_some((answer, at))
}

/// The list that an item belongs to (its id, `part_id`'s) and the item's place in it, for an item that is named by its id.
pub(super) fn bullet_of(name: &str) -> Option<(u64, usize)> {
    let id: u64 = name.strip_prefix("chat-bullet-").filter(|_| numbered(name, "chat-bullet-"))?.parse().ok()?;
    Some((id >> 20, (id & 0xF_FFFF) as usize))
}

/// One row of the list as it was drawn: the item of the log it is, where the list put it, its slot (what is planned above it, how it is shown), and
/// every box that stands in it, from the top.
#[derive(Clone, Debug)]
pub(super) struct Row {
    pub item: usize,
    pub top: f32,
    pub bottom: f32,
    pub gap: f32,
    pub shown: String,
    pub children: Vec<Piece>,
}

/// A Thread drawn at one width.
pub(super) struct Dump {
    pub width: f32,
    /// How many messages of the person the strip of the history marks: the room it keeps at the column's left (`history_rail::gutter_for`) depends on it.
    pub marks: usize,
    /// Every box that was named in the frame, by name, exact.
    pub all: Boxes,
    /// The rows of the list, from the top; a long answer is one row here, as it is one item (its blocks are the rows of the list that the window draws).
    pub rows: Vec<Row>,
}

impl Dump {
    pub(super) fn square(&self, name: &str) -> Option<Square> {
        self.all.get(name).copied()
    }

    /// The boxes whose names are one of `families`, each as it stands in the flow, from the top (and from the left where two begin together).
    pub(super) fn pieces(&self, families: &[Family]) -> Vec<Piece> {
        let mut found: Vec<Piece> = self
            .all
            .iter()
            .filter_map(|(name, &square)| {
                let family = families.iter().find(|family| family.names(name))?;
                let drawn = Piece::of(name, square);
                let [top, right, bottom, left] = family.inset;
                Some(Piece { family: family.prefix, top: drawn.top + top, right: drawn.right - right, bottom: drawn.bottom - bottom, left: drawn.left + left, ..drawn })
            })
            .collect();
        found.sort_by(|a, b| a.top.total_cmp(&b.top).then(a.left.total_cmp(&b.left)).then(a.name.cmp(&b.name)));
        found
    }

    /// The items of every list of an answer, a list at a time, each in the order of its list.
    pub(super) fn lists(&self) -> Vec<Vec<Piece>> {
        let mut lists: BTreeMap<u64, Vec<(usize, Piece)>> = BTreeMap::new();
        for piece in self.pieces(BULLETS) {
            if let Some((list, at)) = bullet_of(&piece.name) {
                lists.entry(list).or_default().push((at, piece));
            }
        }
        lists
            .into_values()
            .map(|mut items| {
                items.sort_by_key(|&(at, _)| at);
                items.into_iter().map(|(_, piece)| piece).collect()
            })
            .collect()
    }

    /// The blocks of the answer that is the item `item`, in the order that the answer has them.
    pub(super) fn blocks_of(&self, item: usize) -> Vec<Piece> {
        let mut blocks: Vec<(usize, Piece)> = self.pieces(BLOCKS).into_iter().filter_map(|piece| block_of(&piece.name).filter(|&(answer, _)| answer == item).map(|(_, at)| (at, piece))).collect();
        blocks.sort_by_key(|&(at, _)| at);
        blocks.into_iter().map(|(_, piece)| piece).collect()
    }
}

/// The exact box of every name that the last frame drew (what `boxes` returns is the same names at whole points).
fn exact(drawn: &Boxes) -> Boxes {
    drawn.keys().filter_map(|name| crate::probe::drawn_of(name).map(|(x, y, w, h, ..)| (name.clone(), (x, y, w, h)))).collect()
}

/// The window drawn at `width` until what it measures has settled (the room of the live line, the copy lines, the rows that are measured again),
/// and read back.
pub(super) fn dump(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32) -> Dump {
    size_to(cx, handle, width, HIGH);
    crate::widgets::advance_clock(Duration::from_millis(600));
    settle(cx, handle);
    // A row that is laid for the first time here (the live line at the first width) comes in over 150 ms and a gap is a number of the Thread at rest:
    // let the arrivals end before the boxes are read, so every width is read the same way.
    crate::widgets::advance_clock(Duration::from_millis(200));
    settle(cx, handle);
    let all = exact(&boxes(cx, handle));
    let mut rows = cx
        .update_window(handle, |_, _, cx| {
            let this = view.read(cx);
            let spans = this.spans.borrow();
            spans
                .rows()
                .iter()
                .map(|&(item, top, bottom)| {
                    let slot = this.slots.get(item).copied();
                    Row {
                        item,
                        top,
                        bottom,
                        gap: slot.map_or(0.0, |slot| slot.gap),
                        shown: slot.map_or_else(|| "-".to_string(), |slot| format!("{:?}", slot.shown)),
                        children: Vec::new(),
                    }
                })
                .collect::<Vec<_>>()
        })
        .unwrap();
    // A box is in the row that holds its middle. What stands round the list (the window, the transcript, the field and what is docked on it) is not in a row.
    let (from, to) = (rows.first().map_or(0.0, |row| row.top), rows.last().map_or(0.0, |row| row.bottom));
    for (name, &square) in &all {
        let piece = Piece::of(name, square);
        // A box a point out of its row (the row of a tool is drawn a point over its line) is still the row's.
        if piece.top < from - 1.0 || piece.bottom > to + 1.0 {
            continue;
        }
        let middle = (piece.top + piece.bottom) / 2.0;
        if let Some(row) = rows.iter_mut().find(|row| middle >= row.top && middle < row.bottom) {
            row.children.push(piece);
        }
    }
    for row in &mut rows {
        row.children.sort_by(|a, b| a.top.total_cmp(&b.top).then(a.left.total_cmp(&b.left)).then(a.name.cmp(&b.name)));
    }
    let marks = cx.read(|cx| view.read(cx).rail.read(cx).lists().0.len());
    Dump { width, marks, all, rows }
}

/// Lists what every state draws, to be read by a person: `CURSIO_LIST_STATES=1 cargo test ... the_states_are_listed -- --nocapture`. It is no `#[ignore]`
/// test, because the third number of `.github/windows-errors.txt` counts the ignored tests and only goes down; without the variable (the gate drops every
/// `CURSIO_*` of its shell) it returns at once and costs the gate nothing.
#[gpui_kit::test]
fn the_states_are_listed(cx: &mut TestAppContext) {
    if std::env::var_os("CURSIO_LIST_STATES").is_none() {
        return;
    }
    let _clock = crate::widgets::step_clock_in_test();
    for scene in scenes() {
        let (_guard, handle, _terminal, view) = open(cx, &scene);
        for width in WIDTHS {
            let drawn = dump(cx, handle, &view, width);
            eprintln!("### {} @ {width}", scene.name);
            eprintln!(
                "rows: {}",
                drawn.rows.iter().map(|row| format!("{}:{:.2}-{:.2}(gap {} {})", row.item, row.top, row.bottom, row.gap, row.shown)).collect::<Vec<_>>().join(" ")
            );
            let mut names: Vec<(&String, &Square)> = drawn.all.iter().collect();
            names.sort_by(|a, b| a.1.1.total_cmp(&b.1.1).then(a.0.cmp(b.0)));
            for (name, at) in names {
                eprintln!("  {:9.2} {:8.2} {:8.2} {:8.2}  {name}", at.1, at.3, at.0, at.2);
            }
        }
    }
}

/// An answer of forty blocks is one row of the list, and the dump has the box of each of its blocks inside it, in the order that the answer has them,
/// a rule as a hairline and a heading and a paragraph as tall as their lines are, at every width: what the lints of the gaps read.
#[gpui_kit::test]
fn the_dump_of_a_long_answer_has_each_of_its_forty_blocks_in_its_row_in_order(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let scene = scenes().into_iter().find(|scene| scene.name == "long_answer_40_blocks").expect("the state is in the list");
    let (_guard, handle, _terminal, view) = open(cx, &scene);
    assert_eq!(block_of(&format!("chat-heading-{}", code_blocks::part_id(7, 9))), Some((7, 9)), "the id of a block says its answer and its place");
    assert_eq!(block_of(&format!("chat-heading-{}", code_blocks::part_id(7, 1 << 23))), None, "a block in a fold is not one of the answer's");
    assert_eq!(bullet_of(&format!("chat-bullet-{}", code_blocks::item_id(code_blocks::part_id(7, 9), 3))), Some((code_blocks::part_id(7, 9) as u64 >> 20, 3)), "the id of an item says its list and its place");
    assert!(numbered("chat-tool-4", "chat-tool-") && !numbered("chat-tool-body-4", "chat-tool-") && !numbered("chat-ask-4-0", "chat-ask-"), "a name is a prefix and one number");
    for width in WIDTHS {
        let drawn = dump(cx, handle, &view, width);
        for pair in drawn.rows.windows(2) {
            assert!((pair[0].bottom - pair[1].top).abs() < 0.01, "{width}: the rows meet, the room of a row is in the row: {:?}", drawn.rows);
        }
        let answer = drawn.rows.iter().find(|row| row.item == 1).unwrap_or_else(|| panic!("{width}: the answer is a row: {:?}", drawn.rows));
        let blocks = drawn.blocks_of(1);
        assert_eq!(blocks.len(), 40, "{width}: every block has its box: {:?}", blocks.iter().map(|piece| &piece.name).collect::<Vec<_>>());
        for (at, (piece, kind)) in blocks.iter().zip(["chat-heading-", "chat-prose-", "chat-list-", "chat-rule-"].iter().cycle()).enumerate() {
            assert!(numbered(&piece.name, kind), "{width}: block {at} is {kind}: {}", piece.name);
            assert_eq!(block_of(&piece.name).map(|(_, place)| place), Some(at), "{width}: in the order of the answer");
            assert!(piece.top >= answer.top && piece.bottom <= answer.bottom, "{width}: {} is in the answer's row {:?}", piece.name, (answer.top, answer.bottom));
            assert!(piece.width() > 0.0 && piece.left >= 0.0 && piece.right <= width, "{width}: {} is in the window", piece.name);
            if at > 0 {
                assert!(blocks[at - 1].bottom <= piece.top, "{width}: {} stands under the block before it", piece.name);
            }
        }
        for rule in blocks.iter().filter(|piece| numbered(&piece.name, "chat-rule-")) {
            assert!((rule.height() - 1.0).abs() < 0.01, "{width}: a rule is a hairline: {rule:?}");
        }
        let said = drawn.square("chat-said-1").expect("the first block of the answer is its `chat-said`");
        assert!((said.1 - blocks[0].top).abs() < 0.01, "{width}: the answer begins where its first block does");
    }
}

/// The four states that were added for what the lints had not read draw it: a state that stops doing so is a lint that reads nothing.
#[gpui_kit::test]
fn the_states_that_were_not_measured_draw_what_they_are_for(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    for (name, wanted) in [("new_line", "chat-new-line"), ("day_line", "chat-day-line-"), ("review_card", "chat-review-card-"), ("browser_card", "chat-tool-")] {
        let scene = scenes().into_iter().find(|scene| scene.name == name).expect("the state is in the list");
        let (_guard, handle, _terminal, view) = open(cx, &scene);
        for width in WIDTHS {
            let drawn = dump(cx, handle, &view, width);
            let found = drawn.all.keys().filter(|key| key.starts_with(wanted)).count();
            assert!(found >= 1, "{name} @ {width}: draws {wanted}: {:?}", drawn.all.keys().filter(|key| key.starts_with("chat-")).collect::<Vec<_>>());
            if name == "browser_card" {
                let rows = drawn.all.keys().filter(|key| numbered(key, "chat-tool-")).count();
                assert_eq!(rows, 2, "{name} @ {width}: the search and the page are a row each");
                let cards = drawn.all.keys().filter(|key| numbered(key, "chat-tool-body-")).count();
                assert_eq!(cards, 2, "{name} @ {width}: each of them is open to its card");
            }
        }
    }
}
