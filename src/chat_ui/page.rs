//! The page: a message that you send from the end of the Thread rises to the top of the list like a new page, and the answer grows
//! under it into a clear room down to the field.
//!
//! HOW THE LIST CAN BE TOLD TO HOLD THE FOLLOW OF THE END OFF FOR THE LENGTH OF ONE TURN (item 1 of `build3_new_page`: what was read,
//! with the lines, and what it came to).
//!
//! * The lines cited in the next bullets are those of the versions the page was read in (kit 0.7.3, gpui-pre 0.3.9). On kit 0.8.1 and
//!   gpui-pre 0.3.10 (build110) every fact below still holds, and the lines are: in the kit's `message_scroller.rs` the field `list_state`
//!   (24, still private), `is_scrolled_up` (55), `is_following_tail` (62), `logical_scroll_top` (73, new), `scroll_to_item` (147) and
//!   `scroll_to_end` (161); in the list's `list.rs` `stop_following` (139), `set_follow_mode` (605), `pause_following_tail` (637), `scroll_to`
//!   (664) and, in `layout_items` (1036), the follow that comes back at 1234. 0.3.10 rebuilt the list's scroll anchor, so a number between
//!   these may not name what the old one did. What is new is how the wheel reaches the list: the kit's scroll area owns it and clamps with
//!   an extent that leaves out the list's padding (`window_tests/scroll_proof.rs` shows it on the kit's own list; the Thread's list is Cursio's
//!   copy, which is spared: build197, k3).
//! * `ChatView.list` is a `MessageScrollerState` that is the kit's (gpui-component-0.7.3, `src/message_scroller.rs`) when this was read, and
//!   since `fix162_thread_scroll_jumps` is Cursio's copy of it (`scroller.rs`, which differs from the kit's in the range of its wheel mask
//!   and nothing else: the copy could hand the list out, and nothing here asks it to). The line numbers below are the kit's. Its one field is the
//!   `ListState` and it is private (lines 26-27: `pub struct MessageScrollerState { list_state: ListState }`, no getter). What the
//!   state lets a caller do is `item_count`, `is_scrolled_up` (58), `is_following_tail` (65), `reset` (70), `splice`, `append` and
//!   `prepend` (80-117), `remeasure` and `remeasure_items` (120-135), `scroll_to_item` (139) and `scroll_to_end` (153). There is no pause.
//! * The list under it (gpui-pre-0.3.9, `src/elements/list.rs`) has one, `pause_following_tail` (646), and `set_follow_mode` (617), but
//!   both are on `ListState`, which `ChatView` cannot reach: the field is private and nothing hands it out (a transmute of the kit's
//!   struct would be the only way in, and that is not on). The kit is a crates.io dependency: it is not patched, not vendored, and
//!   there is no `[patch]`. So the pause itself is out, and the fallback that the study names is what this module is.
//! * What a caller can do is enough. `scroll_to_item(row)` (the kit's 139-150) is `ListState::scroll_to` (list.rs 660-672), which for
//!   a row before the end calls `stop_following` (153) and puts the row at the top: that is the page. The follow comes back by itself
//!   only in one way (`layout_items`, list.rs 1208-1217): after a layout, when the content from the top row on is no more than 1 pt
//!   taller than the box (`scroll_offset + available_height >= total_height - 1`); and while the list is following it puts the end at
//!   the bottom at every layout (1043-1049). And at a layout where the rows from the top row on do not fill the box, the list moves
//!   its top UP until they do (1132-1175): the page would slide down by what is missing.
//! * So the follow has nothing to follow, and the page nothing to slide into, when there is always blank room under the end of the last
//!   row that keeps the content from the message on taller than the box by `RESERVE` points: a room under the last row (the same space
//!   that `rest` puts there, `rest::under`) of `what is left of the box under the end of the last row + RESERVE`, worked out from where
//!   `Spans` says the last row was drawn. The room is blank space, so it is not seen; what it costs is that the list can be scrolled
//!   `RESERVE` points further than the text goes, and that the kit's own `is_scrolled_up` is true while the page holds (the pill, the
//!   count of what is new and the line that says `New` are told by `reads_end` instead: see `ChatView::sync` and `render`).
//!
//! * The end of a turn shuts the work of it into one line (`Ran 4 commands`), and the rows after the message give up their height at
//!   once or over `Tempo::OPEN`. A room worked out from where the end was before that is not enough: what is left is shorter than the box
//!   and the list slides its top up to fill it, the message with it (`fix4_page_fold`: 155 pt to 517 in 270 ms in the scene of
//!   `new_page_fold_gui.sh`, of which the room's own release was 96). The kit gives no way to anchor on a row or to stop that slide
//!   after the fact, so the room is the one thing the page controls: while the fold goes on it is the whole box (`Held::fold_room`),
//!   until the lowest row has stood still for `STILL` frames and the time of the move has gone by, and only then is it worked out from
//!   the end again, which is how a turn that has no fold to wait for was always done.
//!
//! THE MOVE (`fix208_thread_send_to_top`, A579): where motion is wanted and the reader sent from a list that follows the end, the message does not jump to its
//! line: the list goes on following the end while the room under it comes up from what it was to what the page needs (`Glide`, `Page::glide_frame`,
//! `Tempo::LEAVE`), so the message rises as the room grows, and in the frame in which the time is gone the list is put to stand on it (`take_settle`) with the room
//! that a page has; the pace of the answer that is being written ends in that frame too (`ChatView::reveal_ends_at_settle`, `fix222`): that room was worked out from
//! the answer as far as it was in view, and the next frame has it whole, to say whether it outgrows the room (`outgrown`). The reader who takes the list from the end
//! ends the move (`Frame::following`). A turn that is over before the time is gone has no answer left to
//! grow into a room: the page lets go (`Why::Over`) and the list goes on following the end (`fix219_send_to_top_regressions`: a script's clock does not go by while a
//! turn that answers at once is heard, and the move that was put to stand on the message at its very end, with a room worked out from rows that were still to change
//! (the work folding into one line, a long answer's rows measured as stubs), left a blank list, a message scrolled out of sight and a first block of one line). A message
//! that the first chunk of the answer pushes out of sight while the turn still works is let go of too, after `BLIND` frames in which its row is not drawn (`Why::OutOfSight`,
//! b952): the room that the move had would otherwise stand until the turn was over, with the end of the answer below the foot.
//!
//! The rule is written once, on `gives_a_page`. The rest of the window asks this module two things: whether a page holds (`holds`) and
//! how much room the end has (`ChatView::page_room`, which `rest::ChatView::room_now` asks first).

use super::pill_flips::{self, Flip, Watch};
use super::*;

/// How far under the bottom of the box the content from the message on is kept while a page holds, in points: the room under the end
/// is what is left of the box under it, and this much more. It is what a row that gets shorter may take away in one frame (the work of a turn
/// that folds when the answer begins) before the list slides under the page, and what keeps the follow from coming back (the list
/// follows again when the content is no more than 1 pt taller than its box). The reader sees it only as a little more to scroll.
pub(super) const RESERVE: f32 = 96.0;

/// How far from its line the message may stand before the list is taken to have been moved by the reader and not by the page, in points.
const TOLERANCE: f32 = 3.0;

/// How far under its line the message stands while it comes in (`motion::RISE`).
const ARRIVING: f32 = 8.0;

/// How many frames the page waits for the row of its message to be drawn before it takes it for gone.
const BLIND: u8 = 3;

/// The end of the last row is in sight when it is no further below the bottom of the box than this, in points.
const SIGHT: f32 = 0.5;

/// How long the end of the Thread has to be out of sight, where no page owns it, before the way back to the latest is offered to a reader who did not move the
/// list himself: a bar over the field, a dock or the line of the agent at work changes the box of the list for a few frames, and an end that is below the foot
/// for them is the window moving and not the reader going away (the owner's A817, the second time after A794: the blue pill came in for a moment).
pub(super) const SETTLE: Duration = Duration::from_millis(250);

/// How far the place of the list has to differ from the place it had in the frame before for a hand to have moved it, in points.
const MOVED: f32 = 0.01;

/// How long the work of a turn takes to fold when the fold is a move of the window: its time (`Tempo::OPEN`), the moment that the last frame
/// of a move is drawn in (`Disclosures::look`) and a frame more. Where motion is not wanted the fold is a step of one frame and there is
/// no time to wait for.
fn fold_time() -> Duration {
    widgets::Tempo::OPEN.time + widgets::Dur::INSTANT + Duration::from_millis(16)
}

/// How many frames in a row the lowest row that was drawn has to end where it ended for the rows of the list to stand still.
const STILL: u8 = 2;

/// How far the lowest row may move between two frames and still be where it was, in points.
const STAND: f32 = 0.5;

/// How long the page waits for the rows to stand still after the work of a turn folded, at the most.
const GIVE_UP: Duration = Duration::from_secs(2);

/// What the rule of the page is asked about a message that the reader is sending.
pub(super) struct Sent {
    /// The page is not turned off: the switch `New message at the top` of the settings is on (`Config::new_page`), as it is unless the file says
    /// not. Off, no message gets a page, whatever else is true, and the Thread stays at its end as the list of a low window does.
    pub(super) allowed: bool,
    /// The list followed the end when the message was sent, or the end of what was said last was in sight under a page that holds: the
    /// reader had not scrolled up (the pill `Latest` was not up).
    pub(super) from_bottom: bool,
}

/// THE RULE OF THE PAGE. A message that the reader sends (`Came::You`) from the end of the Thread (the list follows the end, or the end of
/// what was said last is in sight under a page that holds: not scrolled up) rises to the top of the list like a new page: when it comes
/// into the conversation the list is put to stand on it (`ChatView::reveal`), the room under the end is what is left of the pane under it
/// (`room_for`), and the follow of the end is held off while the answer grows into that room, so that nothing moves by itself. Where the
/// answer is longer than the room the page is let go of in the frame in which its end comes to the foot of the box, and the list follows the
/// end as it does for any turn (`Page::frame`, `outgrown`). It is so in every pane, in a Thread that is no taller than its box and for the
/// first message of an empty one (`fix208_thread_send_to_top`, the owner's A579: "everything shifts up, as in Cursor"; it was a page only in a
/// pane of 700 points or more and in a Thread that was taller than its box). Every other message does what it did before, with no room: one
/// that the reader sends after he scrolled up (the pill `Latest` was up), one that waits for the turn that is at work (it has no row yet:
/// `Page::sent` does not take it up), and every one while the reader has the switch `New message at the top` off: that is the plain list, with
/// the end resting where `rest` puts it. The page is let go of when the turn ends and there is no room to keep, and when the reader scrolls,
/// sends again, or switches the Thread (`Page::frame`, `Page::sent`, `Page::switched`); the switch is asked only here, when a message is
/// sent, so a page that holds when it is turned off holds until its turn is over and nothing moves.
pub(super) fn gives_a_page(sent: &Sent) -> bool {
    sent.allowed && sent.from_bottom
}

/// A pane that is this wide or narrower puts the message `S1` under the top of the list and not `S4`: the two narrowest windows of the pictures
/// (200 and 300 points) have no points to spare for a margin that a wide pane has room for. In design points, as everything of the chat is.
pub(super) const NARROW: f32 = 300.0;

/// How far under the top of the box the message that was sent stands while its page holds, for a pane `width` points wide: `S4`, which the
/// list pads its first row with and which is the gap between two blocks (`BLOCK_GAP`), or `S1` in a narrow pane.
pub(super) fn margin_for(width: f32) -> f32 {
    if width <= NARROW { S1 } else { S4 }
}

/// THE ARITHMETIC OF THE ROOM: the blank that stands under the last row of a Thread whose message was sent, so that the message stands
/// `margin` points under the top of a box `viewport` points tall, is what is left of the box after the margin, the rows from the message to the
/// end and the `S5` that the list keeps under its last row anyway, and it is never negative: an answer that has filled the box has no room to give,
/// and that is where the page hands the end to the follow (`outgrown`). In the window's own coordinates that is `bottom - S5 - end` for the box's
/// `bottom` and the `end` of the last row (the live line of an agent at work hangs inside it, `render` takes the larger of the two). This is that
/// room and `RESERVE` more: the points that the list needs under the content so that the message is held still; the reader sees them only as a
/// little more to scroll. `bottom` is where the box ends and `end` where the last row ends (both in the window); none of the blank when the
/// end is below the box already.
pub(super) fn room_for(bottom: f32, end: f32) -> f32 {
    (bottom - S5 - end + RESERVE).max(0.0)
}

/// Why the page was let go of: what a test reads of it (and no one else).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Why {
    /// Another message was sent.
    Sent,
    /// The Thread was cut, or began again: the message is gone, or is another one.
    Switched,
    /// The reader moved the list (a wheel, the scrollbar, the pill, a key of the strip): the page is theirs.
    Scrolled,
    /// The row of the message is not in sight and not drawn.
    OutOfSight,
    /// The turn ended and there was no room that the page needed to keep.
    Over,
    /// The answer outgrew the room, and the list follows its end from here (`outgrown`).
    Followed,
    /// A click selected words in the Thread.
    Selected,
}

/// The message that owns the page, and what is known of it between frames.
struct Held {
    /// The item that is the message, and what it says: a conversation that began again may have an item of that number, and it is not the message.
    owner: usize,
    text: String,
    /// How far under the top of the box the message stands (`margin_for`, chosen when the message came: a pane that is dragged narrower in the
    /// middle of a turn does not move it).
    margin: f32,
    /// Its row was drawn at its line: from then on a row that is not where it stands is the reader's doing.
    landed: bool,
    /// How many frames it has not been drawn in, before it was.
    blind: u8,
    /// The turn was seen at work.
    worked: bool,
    /// The turn was over when the page first saw it: it was heard whole between two frames (the agent answered at once), so no frame saw it at work and nothing handed the end of a
    /// tall answer to the follow while it ran (`frame`).
    whole: bool,
    /// The turn is over and the room that the answer did not use is kept (see `frame`): the flag that names the message is cleared, the
    /// room goes when the reader scrolls or sends.
    over: bool,
    /// Where the end of the last row was when the room was kept: the end can come down after that (what is left of the answer comes into view once its turn is over,
    /// `reveal`; the line that ends the turn may be drawn a frame after the turn is seen to be over), and the air that the list keeps under it is looked at again (`air_taken`).
    end_kept: f32,
    /// The room of the last frame, and how many items the conversation had in it: a row that comes is the last row, and its end is not
    /// drawn yet in the frame that lays it out (see `frame`).
    room: f32,
    items: usize,
    /// The last item that had a row in the last frame: a question that was answered has a row where it had none, and it is the last row, as a row that comes is (b981).
    last: Option<usize>,
    /// The turn is over and the work of it folds into one line: the room is the whole box until the rows stand still (`fold_room`).
    folding: Option<Folding>,
    /// The fold of the work of this turn is over, or there was none: it is not waited for again.
    folded: bool,
    /// The message is on its way to its line (`Glide`): none where it is there, or was put there at once.
    glide: Option<Glide>,
}

/// The move of a message to its line (`fix208_thread_send_to_top`, the owner's A579: "it goes up, as in Cursor"), where motion is wanted: the list goes on
/// following the end while the room under it comes up from what it was to what the page needs, over `Tempo::LEAVE` and in its ease-out, so the message, which
/// is the last row, rises to its line in one move with nothing under it that moves by itself; then the list is put to stand on the message (`take_settle`) and
/// the page holds as it does where there is no move. Where motion is not wanted (reduced motion, a script, a picture) the list is put there at once.
struct Glide {
    /// The clock of the first frame in which the message was drawn, and how far under the top of the box it stood then: where the move begins. A frame is told
    /// of the rows of the frame before it, so this is the clock of the frame BEFORE the first one that knows the row (`drawn`), not of that one: a frame that
    /// comes late (a script's `tick`, a stall) is a frame in which the move is already gone on (fix324; `Folding::drawn` counts the fold of the work the same way).
    began: Option<(Instant, f32)>,
    /// The clock of the frame before this one, which is the frame that drew the rows that this one is told of.
    drawn: Option<Instant>,
    /// The room that the last frame had: what a frame in which the rows are not drawn gives again, so that the room never falls back in the middle of the move.
    last: f32,
    /// How many items there were in the first frame of the move: a row that comes after them (the answer begins) ends it (`Page::glide_frame`).
    items: Option<usize>,
}

/// What the page waits for after the turn of a message whose work folds: the clock of the frame that saw the turn over, the clock of the frame that was asked
/// before this one (the rows that a frame is told of were drawn in it), where the lowest row ended in the frame before, and for how many frames in a row it has
/// ended there.
struct Folding {
    since: Instant,
    drawn: Instant,
    low: Option<(usize, f32)>,
    still: u8,
}

/// What `Held::fold_room` says of the fold of the work of a turn that is over.
enum Fold {
    /// There is none: the work of the turn stays in rows, or there was none.
    Never,
    /// It is on its way, or the rows have not stood still yet: the room is this.
    Waiting(f32),
    /// The rows stand still, in this very frame: what is left of the list is where the end is.
    Settled,
}

impl Held {
    /// Whether the answer is longer than the room: the end of the last row is below the foot of the box less the `S5` that the list keeps under
    /// it, or the last row is not drawn although it is not new, which is that it is below the box. That is the room used up, and the page hands
    /// the end to the follow.
    fn outgrown(&self, frame: &Frame) -> bool {
        match frame.end {
            Some(end) => frame.bottom - S5 - end < -SIGHT,
            None => !self.row_came(frame),
        }
    }

    /// Whether a row came that is the last, and has not been drawn: another item, or the item that has the last row is not the one that had it (the question that was
    /// answered has its row now, where it waited with none).
    fn row_came(&self, frame: &Frame) -> bool {
        frame.items != self.items || frame.last != self.last
    }

    /// The turn is over and its room is kept, and the end has come down since then (`end_kept`) into the air that the list keeps under its last row, yet is in plain
    /// view: the line of buttons of the last answer stands in that row, so it would be under the strip over the field. The end is then to go to the follow, as it
    /// does for an answer that outgrows the room while the turn works; an end that went out of sight is not (`outgrown` says it for it).
    fn air_taken(&self, frame: &Frame) -> bool {
        frame.end.is_some_and(|end| end > self.end_kept + SIGHT && end <= frame.bottom + SIGHT && self.outgrown(frame))
    }

    /// The turn is over: whether the work of it folds, and the room that the page leaves while it does. When the work of a turn folds into one
    /// line (`Frame::folds`) the rows after the message give up their height, at once where motion is not wanted and over `Tempo::OPEN` where
    /// it is, and what the answer is comes up under the message. A list whose content is shorter than its box moves its top up until the
    /// content fills it (list.rs 1132-1175), and a room that was worked out from where the end was before the fold (`room_for`) is what that
    /// takes away: the message would fall from the top of the box to the end of what is left. So while the work folds the room is the whole
    /// box, which keeps the content from the message on taller than the box whatever is left of the rows, and the fold is waited for until
    /// the lowest row that was drawn has ended in the same place for `STILL` frames and the time of the move (`fold_time`) has gone by on
    /// the clock that the move reads: only then is the room worked out again from where the end is (`frame`), or the page let go of when the
    /// answer is longer than the box. The clock is waited for as well as the rows because a clock that is stepped by hand does not move
    /// between the frames that a script draws, and the rows stand still at the very beginning of a move. The rows that a frame is told of were
    /// drawn in the frame before it, so the time of the move has gone by for them when it had gone by at the clock of THAT frame (`Folding::drawn`),
    /// not at the clock of the frame that asks: a frame that came late has a clock far past a move that its rows were drawn at the start of
    /// (b953), and the page waits one frame more, which is the first whose rows were drawn after the time.
    fn fold_room(&mut self, frame: &Frame) -> Fold {
        if self.folded {
            return Fold::Never;
        }
        if self.folding.is_none() {
            if !frame.folds {
                return Fold::Never;
            }
            self.folding = Some(Folding { since: frame.now, drawn: frame.now, low: None, still: 0 });
        }
        let Some(folding) = self.folding.as_mut() else {
            return Fold::Never;
        };
        let stands = folding.low.zip(frame.low).is_some_and(|(before, now)| before.0 == now.0 && (before.1 - now.1).abs() <= STAND);
        folding.still = if stands { folding.still.saturating_add(1) } else { 0 };
        folding.low = frame.low;
        let drawn = std::mem::replace(&mut folding.drawn, frame.now);
        let waited = frame.now.saturating_duration_since(folding.since);
        let time_gone = drawn.saturating_duration_since(folding.since) >= fold_time();
        let settled = folding.still >= STILL && (!frame.moves || time_gone);
        // A move that has not stood still by now (a row that grows on its own, a frame that is never drawn) is not waited for for ever.
        if !settled && waited < GIVE_UP {
            return Fold::Waiting(frame.bottom - frame.top);
        }
        (self.folding, self.folded) = (None, true);
        Fold::Settled
    }
}

/// What `Page::pill` says of the way back to the latest in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Pill {
    /// The end of what was said last is in plain view under the page: the reader is at the end, and there is nothing to go back to.
    Held,
    /// The end has been out of sight for `SETTLE` (under a page or where none owns it), or a hand moved the list: the pill may be drawn.
    Offered,
    /// The end is out of sight and it is too soon to say that the reader went away from it: not yet, and one more frame is asked for to see whether it stays so,
    /// in every frame until `SETTLE` has passed. Also the frame in which a hand moved the list while the end it knows is the one of the place before the move: it
    /// cannot say where the end stands now, and the frame that is asked for can (`Page::pill`, `late`).
    Waits,
}

/// What a frame knows of the list for the way back to the latest where no page owns the end (`Page::pill`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    /// The end of what was said last is in plain view: no more than `SIGHT` below the box.
    pub(super) in_sight: bool,
    /// The list follows its end. A turn of the wheel upward, a drag of the bar and a key that goes to an earlier row take the list from it.
    pub(super) following: bool,
    /// Where the list stands: its first row and how far into it. A list that does not follow stands where it was put, so a place that is not the one of the
    /// frame before is a hand's, and a box that got shorter or taller leaves it as it is.
    pub(super) top: (usize, f32),
}

/// Where the reader stands for the way back to the latest, as the frames of `Page::pill` saw it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stand {
    /// No frame has said yet: the first one tells whether a Thread opens at its end.
    #[default]
    Fresh,
    /// At the end: it is in plain view.
    At,
    /// The end went out of sight at this time, and no hand moved the list: a box that gives it back soon was a blink.
    Left(Instant),
    /// Away from the end: the way back is offered, and stays so until the reader is at the end again.
    Away,
}

/// What `Page::pill` saw of the frames in a row in which a page owned the end and the end of what was said last was not in plain view.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Unseen {
    /// No such frame in a row: the end is in plain view, or no page owns it.
    #[default]
    No,
    /// The first of them was at this time, and the way back is not offered yet: a box that gives the end back within `SETTLE` was a blink.
    Since(Instant),
    /// The way back was offered, because the end stayed out of sight for `SETTLE` or a hand moved the list; it stays up until the end is in plain view again.
    Up,
}

/// What the view keeps of the page between frames.
#[derive(Default)]
pub(super) struct Page {
    /// A message that gets a page was sent and has not come into the conversation yet: how many items the conversation had.
    armed: Option<usize>,
    held: Option<Held>,
    /// The page was let go of and the room that it gave stays as it was, because the reader is up in the Thread (`rest::room_now`): the end
    /// of what was said last may still be in plain view above that room, and then he is at the end as he was under the page.
    room_left: bool,
    /// The answer outgrew the room: the list follows the end, with no room under it, until the turn is over or another message is sent
    /// (`follows_the_end`). The rest has no room to give in that time either, or the end that has come to the foot of the box would go up again.
    followed: bool,
    /// The page let go for `followed` in this frame, and the list is to be put to the end before it is laid out (`take_hand_over`).
    hand_over: bool,
    /// The move of the message to its line ended in this frame: the item and its margin, for the list to be put to stand on it (`take_settle`).
    settle: Option<(usize, f32)>,
    /// How the frames in a row in which the page owned the end and the end of what was said last was not in plain view stand, as `pill` saw them (`Unseen`).
    unseen: std::cell::Cell<Unseen>,
    /// Where the reader stands for the way back where no page owns the end (`pill`), and where the list stood in the frame before.
    stand: std::cell::Cell<Stand>,
    stood: std::cell::Cell<Option<(usize, f32)>>,
    /// A hand moved the list in a frame that still read the end of the place that the list had left (`pill`): the frames after it are the first that know where the
    /// end stands, so the move is theirs to act on. 2 in the frame after the one that showed the move, 1 in the next, none when it was acted on or never was one.
    late: std::cell::Cell<u8>,
    /// The page itself put the list somewhere since the frame before (`begin`, `take_settle`): that move is the page's and no hand's.
    own: std::cell::Cell<bool>,
    /// What the record of the pill keeps of the frames between one flip of `pill_allowed` and the next (`pill_flips`).
    flips: Watch,
    #[cfg(test)]
    why: Option<Why>,
}

/// What a frame knows of the list, measured in the frame before it (as everything that is measured in a frame is).
pub(super) struct Frame {
    /// Where the box of the list begins and ends.
    pub(super) top: f32,
    pub(super) bottom: f32,
    /// Where the row of the message was drawn: from and to, when it was.
    pub(super) owner: Option<(f32, f32)>,
    /// Where the last row of the list ends, when it was drawn.
    pub(super) end: Option<f32>,
    /// How many items the conversation has, and which of them is the last that has a row (a question that waits has none).
    pub(super) items: usize,
    pub(super) last: Option<usize>,
    /// The turn is at work.
    pub(super) working: bool,
    /// The work of the turn folds into one line when the turn is over: a run of work after the message is shut (`Slot::shut`).
    pub(super) folds: bool,
    /// The lowest row that was drawn, and where it ends: it moves while rows above it give up height (a fold) and stands where it was when
    /// nothing does, which the end of the last row cannot say while that end is below the box and not drawn.
    pub(super) low: Option<(usize, f32)>,
    /// The clock that the moves of the window read, and whether motion is wanted (the fold of the work is a move of `fold_time` where it is, and a
    /// step where it is not).
    pub(super) now: Instant,
    pub(super) moves: bool,
    /// The list follows the end in this frame (a move of the message to its line is the reader's to take away: he does it by taking the list from the end),
    /// and the room that the rest had under the end in the frame before (where a move begins).
    pub(super) following: bool,
    pub(super) rest_room: f32,
}

impl Page {
    /// Whether a page holds: the follow of the end is held off, and the room under the end is the page's. It is so from the frame after
    /// the message came to the end of the turn, and past it for as long as the room is kept.
    pub(super) fn holds(&self) -> bool {
        self.held.is_some()
    }

    /// The item that owns the page while its turn is not over, and none after it.
    #[cfg(test)]
    pub(super) fn owner(&self) -> Option<usize> {
        self.held.as_ref().filter(|held| !held.over).map(|held| held.owner)
    }

    /// A click that selects words: the page lets go, and the room stays as it is (nothing moves by itself until the next message is sent).
    /// Whether there was a page that held, or the end was followed since the answer outgrew the room: the list is then to stop following.
    pub(super) fn selected(&mut self) -> bool {
        let was = self.holds() || self.followed;
        self.let_go(Why::Selected);
        was
    }

    /// Whether the room that the page keeps is still there after the turn: the reader may be at the end and see it empty.
    #[cfg(test)]
    pub(super) fn kept(&self) -> bool {
        self.held.as_ref().is_some_and(|held| held.over)
    }

    /// Why the page was let go of last, when it was.
    #[cfg(test)]
    pub(super) fn why(&self) -> Option<Why> {
        self.why
    }

    /// Whether the reader is at the end of the conversation for what the kit's `is_scrolled_up` does not know: while a page holds, the end
    /// of what was said last is in the box with room under it, so the list is not at its end for the kit and the reader is. `end` is how far
    /// the end is below the box, as `Spans::end_of` says. It is the same after a small turn of the wheel, which lets go of the page and
    /// leaves the room where it was (`leaves_room`): the end of the answer is still in plain view, so there is nothing to go back to the
    /// latest for, and the next message is sent from the end and rises to the top again. Once the end is out of sight he is up in the Thread.
    pub(super) fn reads_end(&self, end: Option<(f32, f32)>) -> bool {
        (self.holds() || self.room_left) && end.is_some_and(|(below, _)| below < SIGHT)
    }

    /// Whether the end of the list is the page's: a page holds, or the room that it gave is left as it was while the reader is up in the
    /// Thread. What the page decides about the end is not for a reader's press on a row to take back (`near_end`).
    pub(super) fn owns_the_end(&self) -> bool {
        self.holds() || self.room_left
    }

    /// What the way back to the latest does in this frame, `reads` being whether the end of what was said last is in plain view under the page (`reads_end`).
    /// While the page owns the end the list is never at its end for the kit (the room under the end is the page's), so the pill is held off by the page alone,
    /// and a frame in which the end is not known is no proof that the reader went away from it: a row that came has no end drawn yet (the frame is built before
    /// its rows are drawn), and an answer that grew past the foot is handed to the follow by the next frame (`take_hand_over`). That one frame offered the pill
    /// and the kit began to bring it in, which is what is taken for the blink at every new row of the agent's work (the owner's A794; `pill_flips` records what a
    /// real window does, for a test window does not draw the pill). It is offered when the end has been out of sight for `SETTLE` since the first frame of the
    /// stretch, so never for two frames only (fix413, the owner's A817, the third time: when the agent's ask is answered and its dock goes, the box of the list grows
    /// and the end is below the foot in exactly two frames, and the second of them offered the pill for the one frame that was left before the end was drawn again).
    /// Every frame of the wait asks for the next (`Pill::Waits`), and one that has the end in plain view puts the wait out (`Held`). A hand that moved the list has
    /// the way back at once under a page too, as below, so a reader who turns the wheel up does not wait SETTLE, and it stays up until the end is in plain view again.
    /// A wheel that is turned once is told by a frame that still reads the end of the place before (`late`), so its way back comes with the second frame after that one.
    ///
    /// Where no page owns the end the kit's word stood alone (fix399, the owner's A817, the second time: the blue pill came in for a moment when a row of commands
    /// came and went and the box of the list changed for a few frames, and the end was below the foot in them). The wait is the same `SETTLE` there, counted from the
    /// frame in which the end went out of sight, and `look` says what a frame knows: whether the end is in plain view, whether the list still follows it, and where it
    /// stands. A hand that moved the list (it does not follow, and it stands elsewhere than in the frame before) has the way back at once, as it always had, and it
    /// stays up until the reader is at the end again; a Thread whose first frame is already away from its end (it opened up in the conversation) has it at once too,
    /// for nothing took it from there. A frame that has the end in plain view, with the list following it or where no hand moved it, puts the wait out (`Held`).
    pub(super) fn pill(&self, reads: bool, look: Look, now: Instant) -> Pill {
        // Where the list stands is told in every frame, so that a place that is not the one of the frame before is seen in the frame that it is.
        let moved = self.stood.replace(Some(look.top)).is_some_and(|was| was.0 != look.top.0 || (was.1 - look.top.1).abs() > MOVED);
        let by_hand = moved && !look.following;
        // `reads` comes from the rows of the frame before this one (a frame is built before its rows are laid out), so in the frame in which a hand moves the list
        // it still says that the end is in plain view at the place that the list has just left, and the move would be used up there: the frames after it, which know
        // where the end stands now, find the list where it stood in the frame before and no hand to blame. That is why a reader who turned the wheel up from the end
        // under a page waited SETTLE for the way back, or never had it where no frame came (fix424). So the move is kept (`late`) for the two frames that follow:
        // the first that knows the end is out of sight waits as any frame does, and the second offers the way back, with a frame asked for in each. The page's own
        // moves (the message put on its line) are not a hand's.
        let own = self.own.take();
        let coming = self.late.get();
        if reads {
            self.unseen.set(Unseen::No);
            self.stand.set(Stand::At);
            self.late.set(if by_hand && !own { 2 } else { 0 });
            // The end that this frame reads is the one of the place before the move, and the frame that is asked for knows where the end stands.
            return if self.late.get() > 0 { Pill::Waits } else { Pill::Held };
        }
        self.late.set(coming.saturating_sub(1));
        let hand = by_hand || (coming == 1 && !look.following);
        if self.owns_the_end() {
            let since = match self.unseen.get() {
                Unseen::Up => return Pill::Offered,
                Unseen::Since(since) => since,
                Unseen::No => now,
            };
            // The first frame of the stretch has had no time yet, so two frames in a row are never enough: the second has to come SETTLE after it.
            if !hand && now.saturating_duration_since(since) < SETTLE {
                self.unseen.set(Unseen::Since(since));
                return Pill::Waits;
            }
            // A way back that a page offered stays up when the page lets go: nothing is waited for again.
            self.unseen.set(Unseen::Up);
            self.stand.set(Stand::Away);
            return Pill::Offered;
        }
        self.unseen.set(Unseen::No);
        if hand {
            self.stand.set(Stand::Away);
            return Pill::Offered;
        }
        match self.stand.get() {
            Stand::Away if !(look.in_sight && look.following) => Pill::Offered,
            Stand::Fresh if !look.in_sight => {
                self.stand.set(Stand::Away);
                Pill::Offered
            }
            _ if look.in_sight => {
                self.stand.set(Stand::At);
                Pill::Held
            }
            Stand::Left(since) if now.saturating_duration_since(since) >= SETTLE => {
                self.stand.set(Stand::Away);
                Pill::Offered
            }
            Stand::Left(_) => Pill::Waits,
            _ => {
                self.stand.set(Stand::Left(now));
                Pill::Waits
            }
        }
    }

    /// Whether the page that holds has put its message at its line (`Held::landed`). Until it has, the foot of the list is still moving (the field of a first message
    /// goes from the middle of the pane to the bottom of it), and a room that took that move would leave the answer stranded under the box (fix225).
    pub(super) fn landed(&self) -> bool {
        self.held.as_ref().is_some_and(|held| held.landed)
    }

    /// The room under the end is the one that a page gave, and stays as it was while the reader is up in the Thread, or it is not (see
    /// `reads_end`): said by `rest::room_now` in every frame that has no page.
    pub(super) fn leaves_room(&mut self, left: bool) {
        self.room_left = left;
    }

    /// The reader sent a message when the conversation had `items` items, and the rule says whether it gets a page (`page`): what held is
    /// let go of (it is another message now) and a message that gets a page is waited for. A message that waits for the turn that is at
    /// work (`queued`) changes nothing in the list, so a page that holds goes on holding.
    pub(super) fn sent(&mut self, page: bool, queued: bool, items: usize) {
        if queued {
            return;
        }
        self.let_go(Why::Sent);
        // A message of the reader's begins a turn of its own: the follow that the last one ended in is over.
        self.followed = false;
        self.hand_over = false;
        self.armed = page.then_some(items);
    }

    /// The conversation is told to the list (`sync`): the item that is the message that was sent, once it is among the items.
    pub(super) fn arrived(&mut self, items: &[Item]) -> Option<(usize, String)> {
        // The message that owns the page is still the item of its number: a conversation that began again, or is another, is not it, and
        // is told here even when it has more items than the one before (the list was not told to begin again then).
        if self.held.as_ref().is_some_and(|held| !matches!(items.get(held.owner), Some(Item::User { text, .. }) if *text == held.text)) {
            self.switched();
        }
        let before = self.armed?;
        if items.len() < before {
            self.armed = None;
            return None;
        }
        let (at, text) = items.iter().enumerate().skip(before).rev().find_map(|(at, item)| match item {
            Item::User { text, queued: false, .. } => Some((at, text.clone())),
            _ => None,
        })?;
        self.armed = None;
        Some((at, text))
    }

    /// The list was put to stand on the item `owner`, which says `text`, `margin` points under the top of the box: the page holds.
    pub(super) fn begin(&mut self, owner: usize, text: &str, margin: f32) {
        self.room_left = false;
        self.own.set(true);
        self.held = Some(Held {
            owner,
            text: text.to_string(),
            margin,
            landed: false,
            blind: 0,
            worked: false,
            whole: false,
            over: false,
            end_kept: 0.0,
            room: 0.0,
            items: 0,
            last: None,
            folding: None,
            folded: false,
            glide: None,
        });
    }

    /// The message `owner` came from the end of a list that follows it, and motion is wanted: the page holds, and the message goes up to its line as a move
    /// (`Glide`, `glide_frame`) and not at once.
    pub(super) fn begin_gliding(&mut self, owner: usize, text: &str, margin: f32) {
        self.begin(owner, text, margin);
        if let Some(held) = self.held.as_mut() {
            held.glide = Some(Glide { began: None, drawn: None, last: 0.0, items: None });
        }
    }

    /// Whether the message is on its way to its line: a frame is asked for until it is there (`ChatView::room_now`).
    pub(super) fn gliding(&self) -> bool {
        self.held.as_ref().is_some_and(|held| held.glide.is_some())
    }

    /// The move is over in this frame: the list is to be put to stand on the item `.0`, `.1` points under the top (`ChatView::reveal_inset`), before it is
    /// laid out. Asked by the frame once, after `room_now`.
    pub(super) fn take_settle(&mut self) -> Option<(usize, f32)> {
        let settle = self.settle.take();
        // The list is put on the message in this frame by the page, and a frame that sees it moved must not take that for a hand (`pill`).
        if settle.is_some() {
            self.own.set(true);
        }
        settle
    }

    /// Whether the page is waiting for the work of the turn to finish folding: a frame is asked for until it has (`ChatView::room_now`), so that
    /// the room is worked out again from where the end is when the rows stand still, and not at the next time that something else is drawn.
    pub(super) fn folding(&self) -> bool {
        self.held.as_ref().is_some_and(|held| held.folding.is_some())
    }

    /// The Thread was cut or began again, or is another one: nothing that was held or waited for is there.
    pub(super) fn switched(&mut self) {
        self.armed = None;
        self.room_left = false;
        // A Thread that began again has no turn that the list followed the end of.
        self.followed = false;
        self.hand_over = false;
        self.let_go(Why::Switched);
    }

    /// Whether the list follows the end for the rest of the turn because the answer outgrew the room (`outgrown`): the room under the end is none
    /// until the turn is over, whatever the rest would give a pane (`rest::room_now`). Said by the frame; the turn's end takes the flag away.
    pub(super) fn follows_the_end(&mut self, working: bool) -> bool {
        if !working {
            self.followed = false;
        }
        self.followed
    }

    /// The page let go in this frame because the answer outgrew the room: the list is to be put to the end, and to follow it, before it is
    /// laid out. Asked by the frame once, after `room_now`.
    pub(super) fn take_hand_over(&mut self) -> bool {
        std::mem::take(&mut self.hand_over)
    }

    fn let_go(&mut self, _why: Why) {
        self.settle = None;
        if self.held.take().is_some() {
            #[cfg(test)]
            {
                self.why = Some(_why);
            }
        }
    }

    /// A frame of the move of the message to its line: the list follows the end, and the MESSAGE is on a way of its own, from where it stood when it was first drawn
    /// to its line, over `Tempo::LEAVE` and in its ease-out; the room under the end is worked out in each frame as the one that puts it there with the rows as they are
    /// in this frame (the box under the line, less the rows from the message to the end and the `S5` that the list keeps under them), so what the rows under the
    /// message grow by (the answer that begins, the arrival of the message's own row) is taken from the room as it comes, and the message does not move by it. A
    /// reader who takes the list from the end (a wheel up, the bar, a key, a jump, a click that selects) ends the move: it is his from there and the room stays as it
    /// is. When the time of the move is gone the list is put to stand on the message in this very frame (`take_settle`) with the room that a page that holds has,
    /// which is where the move ended, so nothing is seen to move at that frame.
    fn glide_frame(&mut self, frame: &Frame) -> Option<f32> {
        let held = self.held.as_mut()?;
        // The turn is at work in this frame: the page knows that it was, as it does in the frames of a page that holds (`frame`), whatever comes of the move
        // (a turn that is over before the move is must be folded up and kept as one that ended after it).
        held.worked |= frame.working;
        let glide = held.glide.as_mut()?;
        // The rows that this frame is told of were drawn in the frame before it, at ITS clock (the first frame is its own): the move is counted from there.
        let drawn = glide.drawn.replace(frame.now).unwrap_or(frame.now);
        if !frame.following {
            self.let_go(Why::Scrolled);
            return None;
        }
        // The turn is over before the message has risen (the agent answered at once, or a script's clock does not go by while it is heard): nothing is left to grow under
        // the message, and a room is for an answer that grows. The page lets go and the list goes on following the end, as it does for a message that has no page. This is
        // asked before the rows are looked at: an answer that came in one breath with the message may have pushed the message out of sight under the room that the first
        // frame of the move worked out for it alone, and then the move waits for a row that is never drawn.
        if held.worked && !frame.working {
            self.let_go(Why::Over);
            return None;
        }
        // The row of the message is not drawn. The frame that lays it out is the one that measures it, so it may be a frame or two before it is, as it is for a page that
        // holds (`frame`), but a row that stays out of sight is not coming: the first chunk of the answer is longer than the box, the follow put its end at the foot and the
        // message is above the top (b952). The room of the frame before would stay for as long as the turn works and a frame would be asked for every 16 ms (in a window
        // test the end of the answer stood below the foot of the box all the while), so the page lets go as it does there, after the same `BLIND` frames: the list goes on
        // following the end, and the room goes the way the room of any page goes (`rest`).
        held.blind = if frame.owner.is_some() { 0 } else { held.blind.saturating_add(1) };
        if held.blind >= BLIND {
            self.let_go(Why::OutOfSight);
            return None;
        }
        // The rows of the message and of the end are not both drawn yet (the frame that lays out the message is the one that measures it): the room that the
        // rest had stays, and after that the room of the frame before.
        let (Some((top, _)), Some(end)) = (frame.owner, frame.end) else {
            if glide.began.is_none() {
                glide.last = frame.rest_room;
            }
            (held.room, held.items, held.last) = (glide.last, frame.items, frame.last);
            return Some(glide.last);
        };
        let (began, from) = *glide.began.get_or_insert((drawn, top - frame.top));
        let done = frame.now.saturating_duration_since(began).as_secs_f32() / widgets::Tempo::LEAVE.time.as_secs_f32();
        // A row that came after the message (the answer begins) ends the move at once: the list lays the last row out over a move of its own (`glide`), which the
        // room cannot follow, so the message is put at its line in this frame, as it is where motion is not wanted.
        let arrived = frame.items > *glide.items.get_or_insert(frame.items);
        let line = if done < 1.0 && !arrived { from + (held.margin - from) * widgets::Tempo::LEAVE.curve.at(done) } else { held.margin };
        let to = ((frame.bottom - S5) - (frame.top + line + (end - top))).max(0.0);
        if done < 1.0 && !arrived {
            (glide.last, held.room, held.items, held.last) = (to, to, frame.items, frame.last);
            return Some(to);
        }
        held.glide = None;
        (held.landed, held.blind) = (true, 0);
        self.settle = Some((held.owner, held.margin));
        let room = to + RESERVE;
        (held.room, held.items, held.last) = (room, frame.items, frame.last);
        Some(room)
    }

    /// The turn is over and the end of the list is in plain view without the air that the list keeps under its last row: the room is used up, and the end goes to
    /// the follow (`take_hand_over`), with no room under it in this very frame, or the list would be put to the end of the room that is about to go.
    fn end_to_the_follow(&mut self) -> Option<f32> {
        self.let_go(Why::Over);
        self.hand_over = true;
        Some(0.0)
    }

    /// The frame of the list that is being made: the room that the page wants under the end, or none when it holds no more (it let go in
    /// this frame, or did not hold). The message is where its line is until the reader moves the list; a turn that is over leaves the
    /// room that it did not use, if the end of it is in sight with the air that the list keeps under it, hands the end to the follow if the end is in sight
    /// and the air is not, or is taken later by the end coming down once the turn is over (`Held::air_taken`), and lets go if the end is not in
    /// sight (an answer that is longer than the box has no room under it to keep). Where the work of the turn folds, that is decided only after the fold
    /// (`Held::fold_room`).
    pub(super) fn frame(&mut self, frame: &Frame) -> Option<f32> {
        let held = self.held.as_mut()?;
        if held.owner >= frame.items {
            self.let_go(Why::Switched);
            return None;
        }
        if held.glide.is_some() {
            return self.glide_frame(frame);
        }
        match frame.owner {
            Some((top, _)) => {
                (held.landed, held.blind) = (true, 0);
                let at = top - frame.top;
                if !(held.margin - TOLERANCE..=held.margin + TODOS_ROOM + ARRIVING + TOLERANCE).contains(&at) {
                    self.let_go(Why::Scrolled);
                    return None;
                }
            }
            None if held.landed || held.blind >= BLIND => {
                self.let_go(Why::OutOfSight);
                return None;
            }
            None => held.blind += 1,
        }
        // The turn was heard whole between two frames (the agent answered at once, or no frame was drawn between the message and its answer): none saw it at work, and the rows
        // after the message say that it ran and is over. It is judged as a turn that ended after it was seen, but nothing handed the end of a tall answer to the follow while it
        // ran, so that is done below (`whole`): the reader who sent the message from the end is at the end of the answer, as he is for one that came a frame later.
        if !frame.working && !held.worked && held.landed && frame.items > held.owner + 1 {
            (held.worked, held.whole) = (true, true);
        }
        if frame.working {
            held.worked = true;
            // A turn that goes on (a message that waited has its turn) has a fold of its own to wait for.
            (held.folding, held.folded) = (None, false);
        } else if held.worked && !held.over {
            match held.fold_room(frame) {
                // The work of the turn is folding: the whole box is the room until it has, whatever the end was before.
                Fold::Waiting(room) => {
                    (held.room, held.items, held.last) = (room, frame.items, frame.last);
                    return Some(room);
                }
                // The rows stand still: the room is worked out from where the end is, and what the end is says in the next frame whether
                // the answer is in sight (the room that it did not use is kept) or the page is let go of.
                Fold::Settled => {}
                Fold::Never => match frame.end {
                    // The end is in plain view with the `S5` of air that the list keeps under its last row: the room that the answer did not use is kept.
                    Some(end) if !held.outgrown(frame) => (held.over, held.end_kept) = (true, end),
                    // The end is in plain view but the air under it is not: the answer left less than the list keeps under its last row, whose line of buttons would be under the strip
                    // over the field, with the end of the list short of where it is put to rest. That is the room used up, as it is for an answer that outgrows it while the turn works
                    // (below): the end goes to the follow.
                    Some(end) if end <= frame.bottom + SIGHT => return self.end_to_the_follow(),
                    // The row that ends the turn (its footer) is the last, and has not been drawn: it is looked at in the next frame.
                    None if held.row_came(frame) => {}
                    // The answer that came whole is taller than the box: nothing handed its end to the follow while the turn ran, and it is handed now.
                    _ if held.whole => return self.end_to_the_follow(),
                    _ => {
                        self.let_go(Why::Over);
                        return None;
                    }
                },
            }
        } else if held.over && held.air_taken(frame) {
            // The end came down after the room was kept (what is left of the answer came into view, or the line that ends the turn was drawn a frame after the turn was seen
            // to be over): the same as above, a frame later.
            return self.end_to_the_follow();
        }
        // The answer of a turn that goes on is longer than the room: the page is let go of and the list follows the end, as it does for any turn.
        if held.landed && frame.working && held.outgrown(frame) {
            self.let_go(Why::Followed);
            (self.followed, self.hand_over) = (true, true);
            return None;
        }
        let room = match frame.end {
            _ if !held.landed => frame.bottom - frame.top,
            Some(end) => room_for(frame.bottom, end),
            // A row came, and it is the last: its end is not drawn until the frame that lays it out is over, and the room that there was
            // under the row before it is more than the new row leaves of it (the room under the end of the row before it, less the row).
            None if held.row_came(frame) => held.room,
            // The last row is not drawn although it is not new: it is below the box, with the content already taller than the box.
            None => RESERVE,
        };
        (held.room, held.items, held.last) = (room, frame.items, frame.last);
        Some(room)
    }
}

/// Whether the work after the message folds when the turn ends: a run of it is shut (`Slot::shut`), which it is only when the turn is over and the agent said
/// something after the work. Where the calls are grouped (`Calls::Grouped`) a run is one shut line from its second row, nothing stands open to fold at
/// the end of the turn, and the page keeps no room for it.
pub(super) fn work_folds(calls: Calls, after: &[Slot]) -> bool {
    calls == Calls::Every && after.iter().any(|slot| slot.shut && matches!(slot.shown, Shown::Run(_) | Shown::Inside(_)))
}

/// Whether a message that is sent from the end goes up to its line as a move: where motion is wanted. A test of the window leaves it off, as a script does
/// (`widgets::moves` is true in a unit test, which cannot tell it from a window with motion, and every older pin of the page is of the list that is put there at
/// once); a test of the move turns it on with `glide_in_test` and gives it back when it ends.
///
/// It is also what pages a SHORT Thread (b1013, A579's rule, pinned by `note_first_message.rs`): without the move (a script, reduced motion) the list is put on the message
/// at once and a Thread that holds only a note and one message has nothing to scroll, so the note stays in sight at the list's top and the message under it (at 16 and 40
/// points); with the move the room comes up under the end over its time and the note goes out of sight. Giving the short list that room at once would move every picture that
/// sends a message into a short Thread, so the rule stays the move's.
fn glides() -> bool {
    #[cfg(test)]
    {
        GLIDE_IN_TEST.with(|on| on.get())
    }
    #[cfg(not(test))]
    {
        widgets::moves()
    }
}

#[cfg(test)]
thread_local! {
    static GLIDE_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Turn the move of the message to its line on (or off again) for the test that is running (see `glides`).
#[cfg(test)]
pub(super) fn glide_in_test(on: bool) {
    GLIDE_IN_TEST.with(|cell| cell.set(on));
}

impl ChatView {
    /// The room that a page that holds wants under the end of the list in this frame; none while there is no page (see `Page::frame`).
    pub(super) fn page_room(&mut self, working: bool, now: Instant, following: bool, rest_room: f32, window: &Window) -> Option<f32> {
        if !self.rest.page.holds() {
            return None;
        }
        let owner = self.rest.page.held.as_ref()?.owner;
        let frame = {
            let spans = self.spans.borrow();
            let last = last_drawn(&self.slots);
            let end = last
                .filter(|last| spans.end_of(*last).is_some())
                .and_then(|last| spans.rows().iter().rfind(|(ix, ..)| *ix == last).map(|(_, _, bottom)| *bottom));
            // The work after the message folds when a run of it is shut: the turn is over and the agent said something after the work.
            let folds = self.slots.get(owner + 1..).is_some_and(|after| work_folds(self.calls, after));
            Frame {
                top: spans.top(),
                bottom: self.rest.marks.list_bottom_now(window),
                owner: spans.rows().iter().find(|(ix, ..)| *ix == owner).map(|(_, top, bottom)| (*top, *bottom)),
                end,
                items: self.slots.len(),
                last,
                working,
                folds,
                low: spans.rows().last().map(|(ix, _, bottom)| (*ix, *bottom)),
                now,
                moves: widgets::moves(),
                following,
                rest_room,
            }
        };
        self.rest.page.frame(&frame)
    }

    /// The reader is sending a message: whether it gets a page (see `gives_a_page`). It is asked before the message is told to the agent
    /// and the list is left as it is until it comes into the conversation, so that a message that gets a page is not first taken to the end.
    pub(super) fn page_sends(&self, cx: &App) -> bool {
        let from_bottom = !self.list.read(cx).is_scrolled_up() || self.rest.page.reads_end(self.end_of_last());
        gives_a_page(&Sent { allowed: self.new_page, from_bottom })
    }

    /// A click selected words in the Thread: what a message that was sent does by itself ends (the page lets go and the list stops following),
    /// and the room stays as it is until the next message is sent.
    pub(super) fn page_selected(&mut self, cx: &mut Context<Self>) {
        if self.rest.page.selected() {
            self.list.update(cx, |list, cx| list.pause_following(cx));
        }
    }

    /// The switch `New message at the top` of the settings, as a Thread that is open takes it up: it is read when the next message is sent
    /// (`page_sends`), and nothing else is moved, so a page that holds now holds until its turn is over.
    pub fn set_new_page(&mut self, on: bool) {
        self.new_page = on;
    }

    /// Whether a message sent from the end of the Thread may get a page now, as the switch says: what the tests of the window around it read.
    #[cfg(test)]
    pub fn gives_pages(&self) -> bool {
        self.new_page
    }

    /// The list is put to stand on the message `at`, at the top, and the page holds: at once, or where motion is wanted and the list follows the end (the
    /// reader sent from it) as a move of the message up to its line (`Glide`).
    pub(super) fn page_begins(&mut self, at: usize, text: &str, cx: &mut Context<Self>) {
        let (left, right) = self.rest.marks.pane_span().unwrap_or((0.0, f32::MAX));
        let margin = margin_for(crate::scale::design(right - left));
        if glides() && self.list.read(cx).is_following_tail() {
            self.rest.page.begin_gliding(at, text, margin);
            return;
        }
        self.reveal_inset(at, S4 - margin, cx);
        self.rest.page.begin(at, text, margin);
        // The list stands on the message in this very frame, and the rows that were in view are out of sight: the message comes whole and not with the fade of a row that arrives (`arrival`), under which
        // the list showed nothing whole for the frames of the fade (b3088 (2), `07_A979k_4_second_sent_16ms.png`). A list with no row in view has none to lose, and the first message of a Thread fades in as it did.
        if !self.spans.borrow().rows().is_empty()
            && let Some(row) = at.checked_sub(self.from)
        {
            self.arrived.remove(&row);
        }
    }

    /// How far the end of what was said last is below the box and how tall it is, as the frame before drew it (`Spans::end_of`): none while that row was not drawn.
    fn end_of_last(&self) -> Option<(f32, f32)> {
        last_drawn(&self.slots).and_then(|last| self.spans.borrow().end_of(last))
    }

    /// Whether the way back to the latest may be offered: not while the end of what was said last is in sight under a page.
    pub(super) fn pill_allowed(&self) -> bool {
        !self.rest.page.reads_end(self.end_of_last())
    }

    /// What the frame tells the kit's pill: `pill_allowed`, and then only once the end has been out of sight for `SETTLE`, under a page or where none owns the end,
    /// or a hand moved the list (`Page::pill`), every frame of the wait asking for the next. `render` asks it once in every frame, for it keeps the first frame of
    /// the wait and where the list stood in the frame before. The word of `pill_allowed` itself is watched for a flip, and each flip is a line of the record of the pill
    /// (`pill_flips`), with what the kit was told in that frame and what the list looked like.
    pub(super) fn pill_in_this_frame(&self, window: &Window, cx: &App) -> bool {
        let raw = self.pill_allowed();
        let list = self.list.read(cx);
        let at = list.logical_scroll_top();
        let look = Look {
            in_sight: self.end_of_last().is_some_and(|(below, _)| below < SIGHT),
            following: list.is_following_tail(),
            top: (at.item_ix, f32::from(at.offset_in_item)),
        };
        let offered = match self.rest.page.pill(!raw, look, widgets::now()) {
            Pill::Offered => true,
            Pill::Held => false,
            Pill::Waits => {
                window.request_animation_frame();
                false
            }
        };
        if let Some(frames) = self.rest.page.flips.frame(raw) {
            let (owns_end, end_known) = (self.rest.page.owns_the_end(), self.end_of_last().is_some());
            let tenth = |points: f32| (points * 10.0).round() / 10.0;
            let (viewport, content) = list.extent();
            let (viewport, content) = (tenth(viewport), tenth(content));
            pill_flips::keep(&Flip { ms: crate::switch_timeline::unix_ms(), raw, frames, offered, owns_end, end_known, viewport, content, following: look.following });
        }
        offered
    }
}
