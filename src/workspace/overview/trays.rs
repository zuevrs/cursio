//! The Board drawn. The Board is three soft lanes on the ground of the window (Needs you, Working, Done) and a card in
//! the lane its tab belongs to, each lane scrolling by itself under its head (`lanes`). A card says what the agent is doing in a title,
//! one summary and a footer with one action. Hover and keyboard navigation reveal the secondary action.
//! Only pressing Answer opens inline choices. A lane with nothing in it is folded into its
//! head, which says `nothing`. A card never has a stroke: its lane is a well, the card is raised on it, and the place it stands in says
//! what it needs.
//!
//! What moves here moves only where motion is wanted (`widgets::moves`): a card that comes to a lane it was not in fades in where it stands
//! in 150 ms (`motion`), nothing else moves, and in a scripted run even that is done at once.

use super::board::{Act, Delta, Glance, Pressed};
use super::motion::{self, Arrivals};
use super::steps;
use super::*;
use crate::design::card as anatomy;
use crate::design::{self, Tone};
use crate::manager::Count;
use crate::theme::{contrast, luminance, over};
use gpui_kit::component::scroll::ScrollableElement as _;
use std::cell::RefCell;

/// What a card says beyond its sentence (what it asks, what it counts, what it is titled), and the open part of a card that asks.
#[path = "trays_says.rs"]
mod says;
#[path = "trays_ask.rs"]
mod ask;
/// The three lanes of the Board: which tabs are in which, how wide and how high each is, and how its scroll goes.
#[path = "trays_lanes.rs"]
mod lanes;
/// How high a card is, said in one place for the layout, the keys and the drawing.
#[path = "trays_height.rs"]
mod height;
// The sections that plugins add under the lanes (`plugin_board.rs` asks for them): the band's room, and its trays.
#[path = "trays_sections.rs"]
mod sections;
use ask::open_room;
use lanes::board_row;
pub(super) use lanes::{LANES, lane_cap, lane_column, lane_content_h, lane_count, lanes_of, most_sideways, seen_in_lane, seen_with_tray};
use says::{Asked, Counts, card_counts};
use crate::design::{Form, Shaped};
/// The helpers that a Manager began and that are over: a block under the last card of its family, with the way back (build62).
#[path = "trays_closed.rs"]
mod closed;
pub(in crate::workspace::overview) use closed::Backs;

// ---- the sizes ----------------------------------------------------------------------------------------------------------

/// The row over the trays: "New Thread" and, at the other end, the way out.
pub(super) const HEADER_H: f32 = 56.0;
/// How wide a lane is let be, and the room between lanes and between the cards in one: three lanes are wider than the four trays were,
/// and a lane is let be wide enough for an ask's buttons to stand side by side.
const TRAY_MIN: f32 = 220.0;
const TRAY_MAX: f32 = 460.0;
const TRAY_GAP: f32 = design::MD;
/// The air between the cards of a lane is the gap of the parts of any card (`anatomy::GAP`).
const CARD_GAP_Y: f32 = anatomy::GAP;
/// The room round what is in a tray, and the line with its heading: the padding of a card.
const TRAY_PAD: f32 = anatomy::PAD;
const HEAD_H: f32 = 28.0;
/// What the head of a lane that has no card says after its word.
const FOLDED_WORD: &str = tr_const!("nothing");
/// What the head of a lane says after its word when the Board's view took the lane's cards off: that none of them matches, which is not that the lane has nothing in it (`view_menu`).
const NONE_MATCH_WORD: &str = tr_const!("none match");

/// What a lane that holds no card says, as one line: its word and `nothing` after it (`Needs you \u{b7} nothing`), for a script that reads what the
/// head draws. For a lane that the Board's view emptied (`hidden_here` of its cards are taken off) it is `none match` where `nothing` would say that
/// the Board has no work there.
pub(super) fn folded_line_of(column: Column, hidden_here: usize) -> String {
    format!("{} \u{b7} {}", column.label(), if hidden_here > 0 { NONE_MATCH_WORD } else { FOLDED_WORD })
}
/// The pill beside a heading that says how many cards the tray has: this high, and no narrower than it is high, so that one digit is a
/// round dot and two are a short pill.
const CHIP_H: f32 = 18.0;
/// The room between the word of a head and its pill.
const HEAD_GAP: f32 = 6.0;
/// The head of a tray on the Board: the room over its heading and the line of the heading. It is the top of the tray and stays where it
/// is when the cards scroll (`board_heads`); the first card begins `CARD_GAP_Y` under it, as it always did.
const TRAY_HEAD_H: f32 = TRAY_PAD + HEAD_H - design::XS;

/// The line over the trays, holding `row`: in a container that is at most as wide as the row of lanes and centred as it is. In a very wide
/// window "New Thread" is then over the first lane, and not at the edge of the window, hundreds of points from what it belongs to.
pub(super) fn head_line(width: f32, row: Div) -> Div {
    div()
        .w_full()
        .h(px(HEADER_H))
        .flex_none()
        .px(px(PANEL_PAD))
        .flex()
        .justify_center()
        .child(row.w_full().max_w(px(board_row(width).1)).h_full().flex().items_center())
}
/// A card: the room round it (the padding of a card), a line of title (14 points), ONE line of what the agent said or asks (13 on 18) and a
/// foot as high as a button, and the air between. It is this high at rest, under the pointer and with the keys on it: what a card offers
/// stands in its foot, in the room a button has, so that nothing grows.
const CARD_PAD: f32 = anatomy::PAD;
/// The line of a card's title is as high as the mark that begins it (the square of `mark::stack::BOARD`), so that the mark stands in its own line and not over the padding.
const TITLE_H: f32 = mark::stack::BOARD.h;
/// What a card's title keeps at the least beside the word that says how it stands (`Same file as NAME`): the word is cut first, never the name.
const TITLE_LEAST: f32 = 48.0;
const SUMMARY_H: f32 = 18.0;
/// The foot of a card is a row of the height of every row of a list in a card (`anatomy::ROW`): the library's button is as high.
const BUTTONS_H: f32 = anatomy::ROW;
const FOOT_H: f32 = BUTTONS_H;
const REST_H: f32 = CARD_PAD + TITLE_H + design::XS + SUMMARY_H + design::SM + FOOT_H + CARD_PAD;
/// The width of a card's inside from which its foot has room for the project and the Computer after the state's words and a button: 12 for the picture, 6, the words of a card that has waited a few
/// minutes (about 82), 6, the `Answer` button (76), 6 and a short project name (about 40), and the air that the spacer keeps (6). Under it the foot says the state, the counts and the buttons and no more:
/// a project cut to `…` said nothing, and it was the words of the state that paid for it. The narrowest card the Board has (`TRAY_MIN`) is under it.
const FOOT_PROJECT_FROM: f32 = 232.0;
/// What a second button in the foot takes from that room: its width (`Stop`, about 58) and the gap before it. A card of work under the pointer has `Open` and `Stop` where it had none at rest, and the project, which
/// says where the thing is and is not the state, gives way to the second one, so that the words of the state are whole (`Working for 2s`, not `Working fo…`).
const FOOT_SECOND_BUTTON: f32 = 64.0;
/// The air between the foot of a card that asks with offers and the decision under it.
const ASK_TOP: f32 = design::SM;
/// A card under the card of the head that began it: in a step, and smaller. It has a line of title (where its state is said, at the end),
/// one line of words and no foot.
const KID_INDENT: f32 = design::MD;
const KID_PAD: f32 = design::SM + 2.0;
const KID_SUMMARY_H: f32 = 16.0;
const KID_REST_H: f32 = KID_PAD + TITLE_H + design::XS + KID_SUMMARY_H + KID_PAD;
/// How wide the words of a card are in a tray `tray_w` wide: the tray less its own room and the card's, and for a card under its head
/// less the step it stands in. The rows of an ask's buttons are counted in it.
fn card_inner_w(tray_w: f32, kid: bool) -> f32 {
    if kid { tray_w - 2.0 * TRAY_PAD - KID_INDENT - 2.0 * KID_PAD } else { tray_w - 2.0 * TRAY_PAD - 2.0 * CARD_PAD }
}

/// Whether the foot of a card whose inside is `inner_w` wide, with `buttons` buttons in it, has room for the project and the Computer after the words of the state. The room is `FOOT_PROJECT_FROM` for none or
/// one button and `FOOT_SECOND_BUTTON` more for each button after the first: what is quiet gives way to what can be pressed, and both to the words of the state.
fn foot_has_room_for_place(inner_w: f32, buttons: usize) -> bool {
    inner_w >= FOOT_PROJECT_FROM + FOOT_SECOND_BUTTON * buttons.saturating_sub(1) as f32
}

/// How much of the scroll area above and below the visible window is still built as cards: two cards each way, so a wheel
/// step shows a card at once.
const INBOX_OVERSCAN: f32 = 240.0;

/// The range of items `0..heights.len()` whose vertical spans (beginning at `start` and separated by `gap`) overlap
/// `[view_top - INBOX_OVERSCAN, view_top + view_height + INBOX_OVERSCAN]`, together with the spacer heights before and after that
/// range inside a container whose items are separated by `gap`.
pub(super) fn slice_spans(heights: &[f32], start: f32, gap: f32, view_top: f32, view_height: f32) -> (usize, usize, f32, f32) {
    if heights.is_empty() {
        return (0, 0, 0.0, 0.0);
    }
    let low = view_top - INBOX_OVERSCAN;
    let high = view_top + view_height + INBOX_OVERSCAN;
    let mut y = start;
    let mut first = heights.len();
    let mut last = 0;
    for (at, &h) in heights.iter().enumerate() {
        if y + h >= low && y <= high {
            if first == heights.len() {
                first = at;
            }
            last = at + 1;
        }
        y += h + gap;
    }
    spans_around(heights, gap, first, last)
}

fn spans_around(heights: &[f32], gap: f32, first: usize, last: usize) -> (usize, usize, f32, f32) {
    if heights.is_empty() {
        return (0, 0, 0.0, 0.0);
    }
    if first >= last {
        let total = heights.iter().sum::<f32>() + gap * (heights.len().saturating_sub(1) as f32);
        return (0, 0, total, 0.0);
    }
    let before = if first > 0 {
        heights[..first].iter().sum::<f32>() + gap * ((first - 1) as f32)
    } else {
        0.0
    };
    let after = if last < heights.len() {
        heights[last..].iter().sum::<f32>() + gap * ((heights.len() - last - 1) as f32)
    } else {
        0.0
    };
    (first, last, before, after)
}

/// How an act of the foot of a card is drawn, in the two recipes that a card has for an action (`design::card`): the act that is the thing to do
/// is the library's primary button, and every quiet act keeps the faint box that the Board's card has always had round it. That is the card
/// the owner SAW in way A of `design11_cards` (`compare_board_card_pointed_at`: `Open` in its box, the Board "A already"); the words with no
/// box are the family card's (`chat_ui::family_bar`), where his picture showed them. Stop is the main act of a card at work and is a quiet
/// button as well, in the red of what cannot be undone (the caller gives the ink): it ends the work and is not the next step of it.
fn foot_kind(act: Act, primary: bool) -> widgets::Kind {
    if primary && act != Act::Stop { widgets::Kind::Primary } else { widgets::Kind::Secondary }
}

/// Bound a rendered row without altering the underlying question or action.
fn short_row(text: &str, budget: usize) -> String {
    if budget == 0 {
        return String::new();
    }
    // Preserve spaces inside quoted shell arguments and never divide a word or grapheme.
    let mut left = budget;
    let mut line = String::new();
    for piece in text.trim().split_inclusive(char::is_whitespace) {
        if !piece.trim().is_empty() {
            if left == 0 {
                line.truncate(line.trim_end().len());
                line.push('…');
                break;
            }
            left -= 1;
        }
        line.push_str(piece);
    }
    line
}

/// What a card says at its foot when nothing is known of how long its agent has been so (a shell in a tab has none to ask). A card that
/// waits or works says so, an agent at work in the word of every list of agents; one that is idle or done has no sentence of its own for it, which would be the same under every shell.
fn quiet_foot(column: Column) -> Option<&'static str> {
    match column {
        Column::NeedsInput => Some(tr!("waiting")),
        Column::Working => Some(rail::Look::Working.word()),
        Column::ReviewReady | Column::IdleDone => None,
    }
}

/// What the foot of a card says when nothing is known of how long its agent has been so: the word of its lane (`quiet_foot`), except for the head of a
/// family that has cards under it. Such a head stands in the lane of the worst of its helpers, so the lane says nothing of how the head itself stands (a
/// manager that finished would say `waiting` among helpers that ask), and its helpers' cards say how each of them stands: the head says no word.
fn foot_when_unknown(column: Column, kin: &Kin, listed: usize) -> Option<&'static str> {
    if matches!(kin, Kin::Head(_)) && listed > 0 { None } else { quiet_foot(column) }
}

/// What a column is called in the names that a script knows the parts of its head by (`overview-word-needs-input`,
/// `overview-count-working`): the end of its tray's own name.
fn column_slug(column: Column) -> &'static str {
    column.probe_name().trim_start_matches("overview-col-")
}

/// How many cards a tray has, as a pill: raised on the tray's well, the number in the quiet text. A fill and no stroke or shadow, for a
/// count is not a surface that stands off its tray. A single digit is a round dot (the digit is centred in the height); a number of two
/// or more, and `2 of 4` (`head_count`: the tray holds more cards than the number says, the rest being there with their family), has air at
/// its sides and is longer.
fn count_chip(theme: &Theme, number: usize, cards: usize) -> Div {
    let words = head_count(number, cards);
    div()
        .h(px(CHIP_H))
        .min_w(px(CHIP_H))
        .flex_none()
        .px(px(if words.chars().count() < 2 { 0.0 } else { design::SM - 2.0 }))
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Press)
        .bg(design::fill(theme, Tone::Raised))
        .text_size(px(11.0))
        .text_color(theme.text_dim)
        .child(SharedString::from(words))
}

/// The least contrast that small words need to be read, as the web counts it.
const READABLE: f32 = 4.5;

/// What a card says in place of the state's word (b27, b28): the words of a helper that clashes with another's Worktree, or that has shown nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Remark {
    /// Its Worktree and another helper's (this name) changed one file.
    SameFile(String),
    /// It has shown nothing for this many whole minutes while it works.
    Quiet(u64),
}

impl Remark {
    fn words(&self) -> String {
        match self {
            Remark::SameFile(name) => steps::same_file_words(name),
            // The words are the roster's as well (`family::quiet_words`): a silence is told one way in both lists.
            Remark::Quiet(minutes) => crate::family::quiet_words(*minutes),
        }
    }
}

/// What the foot of a card is set in (its picture, its words, and the dot of a card that asks): the amber that tells what asks for the
/// person, the red of a run that failed on the Board's card (the owner's pictures of the three lanes have it so), and the quiet text for
/// everything else. The accent is not for this (calm rule 5: state is told by words and the status colours), and a card's foot is the one
/// place on the Board where a state is a colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FootInk {
    /// The card asks for the person (`Face::asks`): the amber the whole app has for "needs you", as the dots of the tabs have it.
    Asks,
    /// The card of a run that stopped with an error, on the Board: the red that the chip of a failed agent has, moved as little as the
    /// words need to be read.
    Failed,
    Done,
    /// Any other card: its words say it, and no colour does.
    Quiet,
    /// The card of a helper that has a remark to make (`Face::quiet`, `Remark`: `Quiet 15 min`, `Same file as NAME`): its words take `warn`, the colour
    /// that reads as TEXT for a state (`waiting` is for dots and fills), and its dot stays what its state says.
    Hush,
    /// The card of a run that stopped at a limit of its agent's plan (`Face::limit`, `limit_mark`): it ends by itself, or another agent goes on with it, so it is no broken thing and is not in the red of a
    /// failure: its words take `warn`, as the head of its pane, the second line of its tab and a line of the list of what goes on do for the same stop.
    Limit,
}

impl FootInk {
    fn of(asks: bool) -> FootInk {
        if asks { FootInk::Asks } else { FootInk::Quiet }
    }

    /// The ink of a card of the Board: what `of` says, and for a card that failed and asks nothing the red of a failure, or the amber of a stop at a limit (`limit`, which is only asked of a card that failed).
    fn of_card(asks: bool, failed: bool, limit: bool, quiet: bool) -> FootInk {
        if failed && !asks {
            if limit { FootInk::Limit } else { FootInk::Failed }
        } else if quiet && !asks {
            FootInk::Hush
        } else {
            FootInk::of(asks)
        }
    }

    fn with_result(self, state: Option<rail::Look>, asleep: bool) -> Self {
        if self == Self::Quiet && state == Some(rail::Look::Done) && !asleep { Self::Done } else { self }
    }

    /// The word of it for a script (`describe`).
    fn word(self) -> &'static str {
        match self {
            FootInk::Asks => "asks",
            FootInk::Done => "done",
            FootInk::Failed => "failed",
            FootInk::Quiet => "quiet",
            FootInk::Hush => "hush",
            FootInk::Limit => "limit",
        }
    }

    /// The colour, the same at rest, under the pointer and picked by the keys.
    fn colour(self, theme: &Theme) -> Hsla {
        match self {
            FootInk::Asks => readable_ink(theme, theme.warn),
            FootInk::Done => theme.ok,
            FootInk::Failed => readable_ink(theme, theme.danger),
            FootInk::Quiet => theme.text_dim,
            FootInk::Hush | FootInk::Limit => theme.warn,
        }
    }
}

/// Adjust state text only where the card's hover or selection fill reduces contrast.
fn readable_ink(theme: &Theme, base: Hsla) -> Hsla {
    // The ink is made to read on the tone of a card (Raised) and on the window's Ground, each lit a step under the pointer and by the keys,
    // so that it holds wherever a foot is set.
    let grounds: Vec<Hsla> = [Tone::Raised, Tone::Ground]
        .into_iter()
        .flat_map(|tone| [design::fill(theme, tone), design::hover(theme, tone), design::selected(theme, tone)])
        .collect();
    let dark = grounds.iter().map(|ground| luminance(*ground)).sum::<f32>() / (grounds.len() as f32) < 0.4;
    (0..=60)
        .map(|step| {
            let moved = step as f32 * 0.01;
            Hsla { l: (if dark { base.l + moved } else { base.l - moved }).clamp(0.0, 1.0), a: 1.0, ..base }
        })
        .find(|ink| grounds.iter().all(|ground| contrast(*ink, *ground) >= READABLE))
        .unwrap_or(theme.text)
}

/// A colour as a script reads it: `#rrggbb`.
fn hex_of(colour: Hsla) -> String {
    let rgb = colour.to_rgb();
    let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(rgb.r), byte(rgb.g), byte(rgb.b))
}

/// The picture at the foot of a card, which says where its agent stands; it is drawn in the ink of the card's foot (`FootInk`), so the
/// alert of a run that failed is as quiet as its words and only a card that asks has colour. The first column is also where an
/// agent that ended while nobody looked stands: it is not in trouble, so it has the check of what is done and not the alert. A run that
/// failed has the alert in every column, as it says `stopped` in every column (`steps::foot_words`): the check is for what went well. A
/// head of a family (a manager) whose foot counts the panes under it has the alert when any of them asks or failed, whatever it does itself,
/// for its foot says how they stand: the check is for a card of which nothing asks and nothing failed. `family` is how the panes under the
/// card stand where its foot says it (`counted_in_foot`: nothing for a card that began none, nor for a head whose cards stand under it and say
/// how each stands). A card at work has no picture of its own: it has the sign that every place tells work with (`Foot::Work`).
fn foot_glyph(column: Column, asks: bool, failed: bool, family: Count) -> Foot {
    if family.asking > 0 || family.failed > 0 || failed {
        return Foot::Glyph(assets::ALERT);
    }
    match column {
        Column::NeedsInput if asks => Foot::Glyph(assets::ALERT),
        Column::NeedsInput => Foot::Glyph(assets::CHECK),
        Column::Working => Foot::Work,
        Column::ReviewReady => Foot::Glyph(assets::EYE),
        Column::IdleDone => Foot::Glyph(assets::CHECK),
    }
}

/// What stands before the words of a card's foot: the sign of work for an agent at work (`mark::works`, the one function that says which states it is: its tile in the rail wears it at the corner and the head of
/// its card beside the tile draws it before the word), and for every other state the picture of where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Foot {
    Work,
    Glyph(&'static str),
}

/// The picture that a card is drawn with at its foot: `foot_glyph`, except that the check is for an agent that finished (S3-12: a card
/// with a check and nothing else was a plain shell). `state` is how the agent that the card tells of stands. One that has said nothing (no
/// turn behind it) has a dash, the picture of nothing yet, where it would have had the check, and one that is at work has the sign of work
/// of the tray of what is at work, also in the first tray where a pane that rang puts it with the others that want a look.
fn foot_picture(column: Column, asks: bool, failed: bool, state: Option<rail::Look>, family: Count) -> Foot {
    match (foot_glyph(column, asks, failed, family), state) {
        (Foot::Glyph(assets::CHECK), Some(rail::Look::Idle)) => Foot::Glyph(assets::MINUS),
        (Foot::Glyph(assets::CHECK), Some(look)) if crate::mark::works(look) => Foot::Work,
        (foot, _) => foot,
    }
}

/// Which pane a card tells of and how it stands: what asks, else what failed, else what is at work, as every list of agents puts them
/// (`activity::rank`); of two alike the first of `looks`, which is the pane in front. `looks` are the looks of the dots of the tab, and
/// a failure that was seen is over for a dot (`badges_as` takes it for idle) but not for a card: a card that has nothing that asks, fails
/// or works tells of `failed`, the pane whose agent's run failed, as `Failed`, until that agent runs again.
pub(super) fn card_looks(looks: &[(PaneId, rail::Look)], failed: Option<PaneId>) -> Option<(rail::Look, PaneId)> {
    looks
        .iter()
        .filter(|(_, look)| matches!(look, rail::Look::Waiting | rail::Look::Error | rail::Look::Working))
        .min_by_key(|(_, look)| look.urgency())
        .map(|&(pane, look)| (look, pane))
        .or(failed.map(|pane| (rail::Look::Error, pane)))
}

/// The name of what stands before the words of a card's foot, for a script (`describe`).
fn foot_glyph_name(foot: Foot) -> &'static str {
    match foot {
        Foot::Work => "work",
        Foot::Glyph(assets::ALERT) => "alert",
        Foot::Glyph(assets::CHECK) => "check",
        Foot::Glyph(assets::EYE) => "eye",
        Foot::Glyph(assets::MINUS) => "dash",
        Foot::Glyph(assets::MOON) => "moon",
        Foot::Glyph(_) => "other",
    }
}

// ---- how the trays stand -------------------------------------------------------------------------------------------------

/// What the trays remember between frames: which card the pointer is on, how far each lane is scrolled, and which cards have just come in.
/// All of it is in cells, since a frame is drawn from `&self`.
#[derive(Default)]
pub(super) struct Inbox {
    pointed: Cell<Option<u64>>,
    /// Opening a decision applies only to the exact question the person saw.
    expanded: HashMap<PaneId, Asked>,
    /// The keys have moved the cursor, which is what opens its card where the pointer is on none.
    pub(super) keyed: Cell<bool>,
    /// How far each lane of the Board is scrolled: each scrolls by itself, so each has its own handle.
    pub(super) lanes: [ScrollHandle; LANES],
    /// The cards that came in with the last frames: a card of a lane it was not in, and a tab that was not there.
    arrivals: RefCell<Arrivals>,
}

impl Inbox {
    fn expanded(&self, pane: Option<PaneId>, ask: &Asked) -> bool {
        pane.and_then(|id| self.expanded.get(&id)) == Some(ask)
    }

    /// The pointer came onto the card of tab `id`, or left it.
    fn point(&self, id: u64, on: bool) {
        if on {
            self.pointed.set(Some(id));
        } else if self.pointed.get() == Some(id) {
            self.pointed.set(None);
        }
    }

    /// The card that is open: the pointer's, else the one the keys are on once they have moved it.
    fn open_card(&self, cursor: Option<u64>) -> Option<u64> {
        motion::grown_card(None, self.pointed.get(), cursor.filter(|_| self.keyed.get()))
    }

    /// Takes the cards this frame has, each with the lane it is in: one that came to a lane it was not in
    /// or that was not there in the last frame comes in with one fade where it stands, unless this is the first frame or motion is not
    /// wanted (`on`). What is gone is forgotten.
    pub(super) fn arrive(&self, cards: &[(u64, usize)], on: bool, now: Instant) {
        self.arrivals.borrow_mut().settle(cards, on, now);
    }

    /// How whole the card of tab `id` is at `now`: 1 for every card that is not coming in.
    pub(super) fn way(&self, id: u64, now: Instant) -> f32 {
        self.arrivals.borrow().way(id, now)
    }

    /// Whether a card is still coming in, and so wants another frame: nothing else asks for one.
    pub(super) fn moving(&self, now: Instant) -> bool {
        self.arrivals.borrow().moving(now)
    }
}

/// A card that is coming in, `way` of the way to whole: it is clear in that share, where it stands, and the room it takes is its own (`room`
/// is the empty box that keeps it). A card that is whole is the card itself.
pub(super) fn fade_in(card: gpui_kit::AnyElement, way: f32, room: Div) -> gpui_kit::AnyElement {
    if way >= 1.0 {
        return card;
    }
    crate::probe::with_opacity(way, (0.0, 0.0), room.opacity(way).child(card))
}

// ---- what a card says ------------------------------------------------------------------------------------------------------

/// How a card stands in a family (`Laid`): by itself, as the head of the tabs it began, or under its head.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Kin {
    Alone,
    /// The head of a family, or a manager. Where a helper it began has no card under it, it says how those stand, as the feed of a
    /// manager counts them (`2 working, 1 needs you`), in the place of its foot, which says how long it has been in its own state, and its foot's
    /// picture is the alert when any of them asks or failed. Where each helper it counts has its card under it, or it counts none, the cards say
    /// how they stand and the head says how it stands itself, as any card does (`counts_in_foot`). The count leaves out the pane that the card speaks for
    /// (`Workspace::card_kin`).
    Head(Count),
    /// Under the card of the head that began it: smaller, and it says how it stands itself.
    Kid,
}

/// Whether the foot of a head says how its helpers stand, when `listed` cards stand under it. It does where a helper that it counts has no card
/// (a Manager whose helpers sit beside it in its own tab has none for them) and wherever the cards are not one for each helper it counts, so that
/// a helper that no card tells of is still told. Where each helper that it counts has its card under it, each card says how that helper stands
/// and a sum of them over the cards would say it twice. A count of no helper at all (a Manager that began no one, or whose helpers have said
/// nothing yet) has no news in it: `nothing running` at the foot of a card that is at work read as the opposite of that. The head's foot is then its own.
fn counts_in_foot(count: Count, listed: usize) -> bool {
    count.panes() > 0 && (listed == 0 || count.panes() != listed)
}

/// How the panes under a card stand, for the picture at its foot: the count of a head whose foot says it (`counts_in_foot`), nothing for any other card.
fn counted_in_foot(kin: &Kin, listed: usize) -> Count {
    match kin {
        Kin::Head(count) if counts_in_foot(*count, listed) => *count,
        Kin::Head(_) | Kin::Alone | Kin::Kid => Count::default(),
    }
}

/// What a card says, worked out once for a frame from what the window knows of the tab.
struct Face {
    ix: usize,
    id: u64,
    column: Column,
    kin: Kin,
    /// A pane of the tab is marked as a manager: a crown stands after its title.
    manager: bool,
    title: String,
    /// The project it is in, said only where the Board shows more than one.
    project: Option<String>,
    glance: Glance,
    tile: Option<Div>,
    /// The foot's words: how long it has been so.
    foot: String,
    /// How its own agent stands, in the one set of words of every list of agents, for a card that stands with its family (`card_word`): its
    /// tray is its family's most urgent member's, and only this tells the card's own state, since the foot of a card that has no foot (under its
    /// head) or whose foot counts the family says none. None for a card that is in the tray of its own, or whose foot says how it stands.
    word: Option<String>,
    /// The card says a remark in place of the state's word (`card_remark`: `Same file as NAME`, or `Quiet 15 min`): its foot and its word take the
    /// ink of a state word.
    quiet: bool,
    /// What its Thread runs on, in the agent's own words, where the Thread knows it: the row of an agent's panel says it (`Face::row`).
    how: Option<String>,
    asks: bool,
    /// It stopped with an error.
    failed: bool,
    /// The error is a limit of its agent's plan (`card_limit`): its foot says `Limit · back in 2h` in place of `stopped 5m ago`, and its words are not in the red of a failure.
    limit: bool,
    /// How the agent that the card tells of stands: what asks, failed or works, else its own look at rest (`Done`, or `Idle` when it has said
    /// nothing and there is no turn behind it). None for a card with no agent in it. The foot's words and picture say it.
    state: Option<rail::Look>,
    reading: Option<Act>,
    /// How the panes under the card stand, when it is the head of a family whose foot says it (`counts_in_foot`): the picture at its foot says it (`foot_glyph`).
    family: Count,
    /// What the family cost, when the card is the head of one: the sum at the right end of its foot (`card_cost`).
    cost: crate::family::Cost,
    /// The pane whose agent the card tells of, when it is one: what its offers are pressed in.
    pane: Option<PaneId>,
    /// What the agent asks, when it does: the command or the file, and the offers.
    asked: Option<Asked>,
    /// What its turn counted: the foot says it at its right.
    counts: Option<Counts>,
    /// The helpers of the Manager that are over, when this is the last card of its family: the block that stands under the card.
    closed: Option<closed::Block>,
    /// The Computer that the tab runs on, when it is not this Mac: its name, quiet, at the foot of a card (`t4`,
    /// `build97_p3_threads_browser_computers`; `card_host`). None for a tab of this Mac.
    host: Option<String>,
    /// The tab sleeps and nothing in it asks, failed or works (`card_sleep`): the foot has the crescent where a card that is done has its check, and says `Asleep`.
    sleep: Option<crate::mark::Sleep>,
}

impl Face {
    /// The facts of the card as the one row of an agent's panel states them (`agent_row`). The Board's cards keep their own shape (a card is not a row),
    /// but the words are the row's, so the Board, the family bar over a Thread's field and the card of a tab say the same for the same facts: the
    /// name, the state's word (a remark that the card says in its place wins), the sentence and what the agent runs on. The age is the foot's.
    pub(super) fn row(&self) -> crate::agent_row::Row {
        let mut row = match self.state {
            Some(look) => crate::agent_row::Row::standing(self.title.clone(), look, false),
            None => crate::agent_row::Row { name: self.title.clone(), ..crate::agent_row::Row::default() },
        };
        if self.word.is_some() {
            row.word = self.word.clone();
        }
        row.says = Some(self.glance.said.clone()).filter(|said| !said.trim().is_empty());
        row.how = self.how.clone();
        row
    }
}

impl Workspace {
    /// The Computer this window is of, for the quiet word on each card of a tab that is not on this Mac: none in a window of this Mac.
    pub(in crate::workspace) fn card_host(&self) -> Option<String> {
        self.machine.as_deref().map(str::trim).filter(|name| !name.is_empty()).map(str::to_string)
    }

    /// How the card of the tab at `ix` stands in its family: under the head that began it, as the head of the tabs it began or as a
    /// manager (with how the panes it began stand, which a script reads and which is that nothing runs for a manager that began none), or by
    /// itself. The card speaks for the pane of its tab that asks, failed or works (`card_stand`): where that is a helper that sits beside the
    /// Manager in the tab, the card's line and its buttons tell of it and the count is of the others, so that one pane is not told by the card
    /// and told again by its foot. A tab of one pane has no other to leave out.
    fn card_kin(&self, ix: usize, laid: &Laid, agents: &[rail::Agent]) -> Kin {
        if laid.under[ix].is_some() {
            return Kin::Kid;
        }
        let panes = self.float.panes(&self.tabs[ix]);
        if laid.kids[ix].is_empty() && !panes.iter().any(|&pane| self.session.is_manager(pane)) {
            return Kin::Alone;
        }
        let speaks_for = if panes.len() > 1 { self.card_stand(ix, agents).pane } else { None };
        Kin::Head(self.family_count_but(&panes, speaks_for, agents))
    }

    /// What the family under the card of the tab at `ix` cost so far, for the card that heads one (`Kin::Head`): the sum at the right end of its
    /// foot. A card that is alone or under another says none.
    fn card_cost(&self, ix: usize, kin: &Kin, agents: &[rail::Agent], cx: &gpui_kit::App) -> crate::family::Cost {
        match kin {
            Kin::Head(_) => self.family_cost(&self.float.panes(&self.tabs[ix]), agents, cx),
            Kin::Alone | Kin::Kid => crate::family::Cost::default(),
        }
    }

    /// How the card of the tab at `ix` stands in its family, in words for a script (`describe`): `alone`, `head, 2 working, 1 needs you`,
    /// or `kid of card 0`.
    pub(in crate::workspace) fn kin_words(&self, ix: usize, laid: &Laid, agents: &[rail::Agent]) -> String {
        match self.card_kin(ix, laid, agents) {
            Kin::Alone => "alone".to_string(),
            Kin::Head(count) => format!("head, {}", count.words()),
            Kin::Kid => format!("kid of card {}", laid.under[ix].map(|head| head.to_string()).unwrap_or_default()),
        }
    }

    /// The word that the card of the tab at `ix` says at the end of its title for how its own agent stands, when it stands with a family: a
    /// card under its head, which has no foot, and the head of a family that has cards under it when its foot counts them (`counts_in_foot`),
    /// since the tray of those is the family's and not their own. Any other card is in the tray of its own state, which says it, and a head
    /// whose cards say how the family stands says how it stands itself at its foot.
    fn card_word(&self, ix: usize, kin: &Kin, laid: &Laid, stand: &Stand, agents: &[rail::Agent]) -> Option<String> {
        let with_family = match kin {
            Kin::Kid => true,
            Kin::Head(count) => !laid.kids[ix].is_empty() && counts_in_foot(*count, laid.kids[ix].len()),
            Kin::Alone => false,
        };
        with_family.then(|| match self.card_remark(ix, stand, agents) {
            Some(remark) => remark.words(),
            None if self.card_limit(ix, stand, agents).is_some() => tr!("Limit").to_string(),
            // A card whose agent sleeps does not say `Done`, which is what an agent that is up and finished says (`Agent::rests`).
            None if stand.look.is_none() && self.card_agent(self.card_pane(ix, stand), agents).is_some_and(|agent| agent.rests().is_some()) => {
                self.card_agent(self.card_pane(ix, stand), agents).and_then(rail::Agent::rests).map(|sleep| sleep.word().to_string()).unwrap_or_default()
            }
            None => steps::state_word(stand.look, self.card_rest(ix, stand, agents)).to_string(),
        })
    }

    /// The pane that the card of the tab at `ix` speaks for: the one that asks, failed or works (`Stand::pane`), else the pane that names the tab (`naming_pane`), which is the card in
    /// front of its stack (`card_badges`, b1457). Not the pane that has the keyboard: where a page stands beside a Thread and has it, the page has no agent of its own to speak of, and
    /// a card that said its foot, its state and its Answer for it would say nothing of the Thread that the tab is called by (b1471).
    pub(super) fn card_pane(&self, ix: usize, stand: &Stand) -> PaneId {
        stand.pane.unwrap_or_else(|| self.naming_pane(&self.tabs[ix]))
    }

    /// What the card of the tab at `ix` says in place of the state's word, when there is something to say: a helper whose Worktree changed the
    /// same file as another helper's (`Same file as NAME`: a person can act on it) before one that has been quiet for a quarter of an hour. A card
    /// that asks for the person or that failed says its own, and neither.
    fn card_remark(&self, ix: usize, stand: &Stand, agents: &[rail::Agent]) -> Option<Remark> {
        let pane = self.card_pane(ix, stand);
        let failed = stand.look == Some(rail::Look::Error);
        if !stand.asks
            && !failed
            && let Some(same) = self.session.same_file(pane)
        {
            return Some(Remark::SameFile(same.name));
        }
        self.card_quiet(ix, stand, agents).map(Remark::Quiet)
    }

    /// The whole minutes that the helper of the card of the tab at `ix` has shown nothing, when it works and its server says it has shown none
    /// for 15 minutes or more (`server_quiet`): the card says it in place of the state's word, and says it nowhere else.
    fn card_quiet(&self, ix: usize, stand: &Stand, agents: &[rail::Agent]) -> Option<u64> {
        let pane = self.card_pane(ix, stand);
        (stand.look.or(self.card_rest(ix, stand, agents)) == Some(rail::Look::Working)).then(|| self.session.quiet_minutes(pane)).flatten()
    }

    /// How the agent of the pane that a card tells of stands, queue and all, whatever the card says of the tab: what the foot and the
    /// word of the card fall back to when no pane of the tab asks, failed or works (it finished, or has said nothing). None for a card with
    /// no agent in it.
    fn card_rest(&self, ix: usize, stand: &Stand, agents: &[rail::Agent]) -> Option<rail::Look> {
        let pane = self.card_pane(ix, stand);
        self.card_agent(pane, agents).map(|agent| rail::look_by_queue(agent.look, self.queue_view.get(&pane)))
    }

    /// What the card of the tab at `ix` says at the end of its title for how its agent stands, in words for a script (`describe`): the word,
    /// or `-` for a card in the tray of its own state, which says none.
    pub(in crate::workspace) fn word_words(&self, ix: usize, laid: &Laid, agents: &[rail::Agent]) -> String {
        let (kin, stand) = (self.card_kin(ix, laid, agents), self.card_stand(ix, agents));
        self.card_word(ix, &kin, laid, &stand, agents).unwrap_or_else(|| "-".to_string())
    }

    /// What the card of the tab at `ix` says, in the column and with the kin that the layout gave it. `titles` are what the tabs are called
    /// (`tab_titles`: the strip's words), the same for every card of a frame.
    #[allow(clippy::too_many_arguments)]
    fn inbox_face(&self, ix: usize, laid: &Laid, agents: &[rail::Agent], titles: &[String], overview: &Overview, many: bool, cx: &gpui_kit::App) -> Face {
        let (column, kin) = (laid.own[ix], self.card_kin(ix, laid, agents));
        let tab = &self.tabs[ix];
        let stand = self.card_stand(ix, agents);
        let glance = self.board_glance(ix, column, &stand, agents, overview, cx);
        let agent = self.card_agent(self.card_pane(ix, &stand), agents);
        let failed = stand.look == Some(rail::Look::Error);
        let limit = self.card_limit(ix, &stand, agents).is_some();
        let state = stand.look.or(self.card_rest(ix, &stand, agents));
        let sleep = self.card_sleep(ix, &stand, &kin, laid, agents, cx);
        let foot = match sleep {
            Some(sleep) => sleep.word().to_string(),
            None => self.card_foot(ix, column, &kin, laid, &stand, agents),
        };
        let word = self.card_word(ix, &kin, laid, &stand, agents);
        let quiet = self.card_remark(ix, &stand, agents).is_some();
        let family = counted_in_foot(&kin, laid.kids[ix].len());
        let manager = self.float.panes(tab).into_iter().any(|pane| self.session.is_manager(pane));
        let pane = Some(self.card_pane(ix, &stand));
        let strip = titles.get(ix).cloned().unwrap_or_else(|| self.tab_label(ix, cx).0);
        let title = self.card_title_for(ix, &stand, agents, strip, cx);
        let project = if many { self.card_project(ix, cx).filter(|name| *name != title) } else { None };
        let asked = if stand.asks { pane.and_then(|pane| self.card_ask_of(pane, agents, cx)) } else { None };
        let counts = agent.and_then(|agent| rail::doing_of(&agent.key)).and_then(|(doing, _)| Counts::of(&doing.tally));
        Face {
            ix,
            id: tab.id,
            column,
            cost: self.card_cost(ix, &kin, agents, cx),
            kin,
            manager,
            title,
            project,
            glance,
            tile: stand.disc,
            foot,
            word,
            quiet,
            how: agent.and_then(|agent| agent.how.clone()),
            asks: stand.asks,
            failed,
            limit,
            state,
            reading: overview.board.reading(tab.id),
            family,
            pane,
            asked,
            counts,
            closed: self.closed_block(ix, laid),
            host: self.card_host(),
            sleep,
        }
    }

    /// Whether the card of the tab at `ix` is told by the crescent and the word `Asleep` at its foot: the tab sleeps (`tab_sleep`, the one answer of every list of tabs) and nothing in it asks, failed or
    /// works, and its foot is not the count of a family nor a remark, which say more than that (`card_foot`).
    fn card_sleep(&self, ix: usize, stand: &Stand, kin: &Kin, laid: &Laid, agents: &[rail::Agent], cx: &gpui_kit::App) -> Option<crate::mark::Sleep> {
        let counted = matches!(kin, Kin::Head(count) if counts_in_foot(*count, laid.kids[ix].len()));
        if stand.asks || stand.look.is_some() || counted || self.card_remark(ix, stand, agents).is_some() {
            return None;
        }
        self.tab_sleep(self.tabs.get(ix)?, cx)
    }

    /// The pane of the tab at `ix` whose agent's last run failed, whether or not the person has seen it (the pane in front first): the
    /// agent says how it ended until it runs again, and the cards and the lanes say it as long.
    pub(super) fn failed_pane(&self, ix: usize, agents: &[rail::Agent]) -> Option<PaneId> {
        let tab = self.tabs.get(ix)?;
        let leaves = self.float.panes(tab);
        let front = self.naming_pane(tab);
        std::iter::once(front).chain(leaves.into_iter().filter(|pane| *pane != front)).find(|pane| {
            self.card_agent(*pane, agents)
                .is_some_and(|agent| rail::look_by_queue(agent.look, self.queue_view.get(pane)) == rail::Look::Error)
        })
    }

    /// What the card of the tab at `ix` says when its run stopped at a limit of its agent's plan (`rail::stopped_at_limit`: the failure is worded as one): `Limit · back in 2h`, or `Limit` where nothing
    /// certain is said of when it is over (`limit_mark`, the words of the head of the pane, the tab and the list of what goes on). It is still a failure to everything that counts and orders; only how it
    /// is worded and inked differs. None for a card that did not fail, or failed for another reason.
    fn card_limit(&self, ix: usize, stand: &Stand, agents: &[rail::Agent]) -> Option<String> {
        if stand.look? != rail::Look::Error {
            return None;
        }
        let agent = self.card_agent(self.card_pane(ix, stand), agents)?;
        crate::workspace::limit_mark::words_for(agent, crate::limits::now())
    }

    /// What the foot of the card of the tab at `ix` says beside its picture: how long its agent has been as it is, and after that how far its
    /// plan has come where it is a Thread with a plan at work (`Working for 4m · Plan 3/7`); except for the head of a family that no cards stand under
    /// to say it, which counts the panes it began where the others say how long they have been so (`counts_in_foot`).
    fn card_foot(&self, ix: usize, column: Column, kin: &Kin, laid: &Laid, stand: &Stand, agents: &[rail::Agent]) -> String {
        if let Kin::Head(count) = kin
            && counts_in_foot(*count, laid.kids[ix].len())
        {
            return count.words();
        }
        if let Some(remark) = self.card_remark(ix, stand, agents) {
            return remark.words();
        }
        // A run that stopped at a limit of its plan says so and when it is over, as the head of its pane does (`limit_mark`), where the others say that they stopped.
        if let Some(limit) = self.card_limit(ix, stand, agents) {
            return limit;
        }
        let agent = self.card_agent(self.card_pane(ix, stand), agents);
        // What the agent says when nothing in the tab asks, failed or works decides between `Done` and `Idle`: an agent that has said
        // nothing has finished nothing.
        let words = steps::foot_words(column, stand.look.or(self.card_rest(ix, stand, agents)), agent.map(|agent| agent.for_secs))
            .or_else(|| foot_when_unknown(column, kin, laid.kids[ix].len()).map(str::to_string))
            .unwrap_or_default();
        // A Thread that has a plan at work says how far it has come, after how long it has been so.
        steps::foot_with_plan(words, agent.and_then(|agent| agent.plan))
    }

    /// The foot of the card of the tab at `ix`, in words for a script (`describe`): the picture it has (`alert`, `check`, `work`, `eye`)
    /// and what it says beside it, and the sum of what its family cost after them when it has one (`| cost $1.20`).
    pub(in crate::workspace) fn foot_words(&self, ix: usize, laid: &Laid, agents: &[rail::Agent], cx: &gpui_kit::App) -> String {
        let (column, kin) = (laid.own[ix], self.card_kin(ix, laid, agents));
        let stand = self.card_stand(ix, agents);
        let family = counted_in_foot(&kin, laid.kids[ix].len());
        let state = stand.look.or(self.card_rest(ix, &stand, agents));
        let glyph = foot_picture(column, stand.asks, stand.look == Some(rail::Look::Error), state, family);
        let cost = self.card_cost(ix, &kin, agents, cx).words().map(|words| format!(" | cost {words}")).unwrap_or_default();
        if let Some(sleep) = self.card_sleep(ix, &stand, &kin, laid, agents, cx) {
            return format!("{} | {}{cost}", foot_glyph_name(Foot::Glyph(assets::MOON)), sleep.word());
        }
        format!("{} | {}{cost}", foot_glyph_name(glyph), self.card_foot(ix, column, &kin, laid, &stand, agents))
    }

    /// What the foot of the card of the tab at `ix` is set in, in words for a script (`describe`): `asks` and the colour that is drawn for
    /// a card that asks for the person, `failed` and its red for a card whose run stopped, `quiet` and its colour for any other, as they come
    /// out on the card (the dim text is a text colour with some of itself let through, so it is laid on the card's tone first).
    pub(in crate::workspace) fn foot_ink_words(&self, ix: usize, agents: &[rail::Agent]) -> String {
        let stand = self.card_stand(ix, agents);
        let failed = stand.look == Some(rail::Look::Error);
        let limit = self.card_limit(ix, &stand, agents).is_some();
        let pane = self.card_pane(ix, &stand);
        let asleep = self.card_agent(pane, agents).is_some_and(|agent| agent.rests().is_some());
        let ink = FootInk::of_card(stand.asks, failed, limit, self.card_remark(ix, &stand, agents).is_some())
            .with_result(stand.look.or(self.card_rest(ix, &stand, agents)), asleep);
        format!("{} {}", ink.word(), hex_of(over(ink.colour(&self.theme), design::fill(&self.theme, Tone::Raised))))
    }

    /// The project the tab at `ix` belongs to, by name: the folder it is grouped under (a task is in the project it was made from, not
    /// in the folder of its copy), else the folder its shell is in. A tab that is in no folder has none.
    pub(super) fn card_project(&self, ix: usize, cx: &gpui_kit::App) -> Option<String> {
        let tab = self.tabs.get(ix)?;
        self.tab_group(tab)
            .and_then(|root| root.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .or_else(|| self.tab_label(ix, cx).1)
    }

    /// Keep a permission decision inside the Board. A question with no inline
    /// choices still goes to its own Thread or Terminal through board_do.
    fn inbox_button(&self, face: &Face, act: Act, primary: bool, keyed: bool, compact: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ix = face.ix;
        let busy = face.reading == Some(act);
        let decision = face.pane.zip(face.asked.as_ref()).filter(|(_, ask)| act == Act::Answer && ask.decides());
        let expanded = decision.is_some_and(|(pane, ask)| self.overview.as_ref().is_some_and(|view| view.inbox.expanded(Some(pane), ask)));
        let kind = foot_kind(act, primary && !expanded);
        let label = if expanded { tr!("Hide").to_string() } else { face.glance.button_label(act, busy) };
        let decision = decision.map(|(pane, ask)| (pane, ask.clone()));
        let press = cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            if let Some((pane, ask)) = &decision {
                if let Some(view) = this.overview.as_mut() {
                    if expanded {
                        view.inbox.expanded.remove(pane);
                    } else {
                        view.inbox.expanded.insert(*pane, ask.clone());
                        let width = view.width;
                        let agents = this.agents(cx);
                        let laid = this.board_layout(&agents, cx);
                        if let Some((slot, top, bottom, height)) = this.lane_place(ix, &lanes_of(&laid.by_col), &laid, &agents, width, cx)
                            && let Some(view) = this.overview.as_ref()
                        {
                            view.reveal_in_lane(slot, top, bottom, height);
                        }
                    }
                    cx.notify();
                }
            } else if !busy {
                this.board_do(act, ix, window, cx);
            }
        });
        let name = move || format!("{}-{ix}", act.slug());
        if compact && !primary {
            let icon = match act {
                Act::Stop => assets::STOP,
                Act::Archive => assets::ARCHIVE,
                Act::Diff => assets::EYE,
                _ => assets::OPEN,
            };
            let button = controls::icon_button((act.slug(), ix), icon, theme)
                .tip(act.said(busy), None)
                .when(act == Act::Stop, |button| button.ink(theme.danger))
                .disabled(busy)
                .on_click(press);
            return probe::named(button, name).into_any_element();
        }
        let button = widgets::button((act.slug(), ix), label, kind, theme)
            .when(compact, |button| button.px(px(design::SM)))
            .when(keyed && kind == widgets::Kind::Secondary, |button| widgets::on_picked(button, theme, cx))
            .when(act == Act::Stop, |button| button.text_color(theme.danger))
            .when(busy, |button| button.opacity(0.5))
            .key_context(crate::controls::stop_context(name()))
            .on_click(press);
        probe::named(button, name).into_any_element()
    }

    /// The click on a card, the middle click, and the pointer coming and going: how a card is reached.
    fn inbox_reach(&self, element: Stateful<Div>, ix: usize, id: u64, cx: &mut Context<Self>) -> Stateful<Div> {
        element
            .cursor_pointer()
            // What is on a card is not "anywhere else".
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.pick_card(ix, window, cx)))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.close_card(ix, event.click_count > 1, window, cx);
                }),
            )
            .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                if let Some(overview) = this.overview.as_ref() {
                    overview.inbox.point(id, *on);
                }
                cx.notify();
            }))
    }

    // ---- the Board -------------------------------------------------------------------------------------------------------

    /// The secondary action enters on the left so the primary stays under the pointer.
    fn card_buttons(&self, face: &Face, pointed: bool, keyed: bool, inner_w: f32, cx: &mut Context<Self>) -> Option<Div> {
        let (other, primary) = face.glance.visible_offer(face.column).card_actions(pointed);
        let compact = inner_w < FOOT_PROJECT_FROM + FOOT_SECOND_BUTTON || face.kin == Kin::Kid;
        let primary = primary?;
        let other = other.map(|act| self.inbox_button(face, act, false, keyed, compact, cx));
        let button = self.inbox_button(face, primary, true, keyed, compact, cx);
        Some(anatomy::foot(other.into_iter().chain([button])).flex_none())
    }

    /// One card of a tray, with its buttons when the pointer or the keys are `pointed` at it, `way` of the way to whole when it has just come in.
    fn inbox_card(&self, face: Face, pointed: bool, way: f32, inner_w: f32, overview: &Overview, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Face { ix, id, column, .. } = face;
        let picked = overview.cursor == ix;
        // The keys are on it: it is lit as a picked thing is, and a quiet button on it goes a step further than that.
        let keyed = picked && overview.inbox.keyed.get();
        let kid = face.kin == Kin::Kid;
        let ink = FootInk::of_card(face.asks, face.failed, face.limit, face.quiet).with_result(face.state, face.sleep.is_some()).colour(&theme);
        // The picture beside the words keeps what the state says: only the WORDS of a quiet helper take the amber of text.
        let picture_ink = FootInk::of_card(face.asks, face.failed, face.limit, false).colour(&theme);
        // How high it is, from the one place that says it: the same at rest, under the pointer and with the keys on it, except that a card
        // that asks with something to press has its decision under its foot.
        let (height, decides) = {
            let build = face.build(inner_w, &overview.inbox);
            (build.rest(), build.decides())
        };
        let noted = face.glance.noted;
        // What the card says of its agent is the row's (`Face::row`): the sentence under the title comes from it, as the family bar's rows say theirs.
        let row = face.row();
        let buttons = self.card_buttons(&face, pointed, keyed, inner_w, cx);
        let (title_buttons, foot_buttons) = if kid { (buttons, None) } else { (None, buttons) };
        let counts = card_counts(face.counts, column, face.glance.delta);
        let offer = face.glance.visible_offer(column);
        let (other, primary) = offer.card_actions(pointed);
        let actions = [other, primary].into_iter().flatten()
            .map(|act| face.glance.button_label(act, face.reading == Some(act)).split_whitespace().count())
            .sum::<usize>();
        let pill = face.glance.pill.as_ref().map(|pill| {
            let ink = match pill.tone {
                board::Tone::Good => theme.ok,
                board::Tone::Bad => theme.danger,
                board::Tone::Wait => theme.warn,
                board::Tone::Quiet => theme.text_dim,
            };
            let label = match pill.checks {
                Some((passed, total)) => tr_f!("{passed}/{total} checks", passed = passed, total = total),
                None => pill.text(),
            };
            div().id(("board-checks", ix)).flex_none().px(px(design::SM)).shaped(Form::Chip)
                .tone(&theme, Tone::Sunken).text_size(px(11.0)).text_color(ink)
                .tooltip(widgets::tip_of(pill.text(), None, theme)).child(label)
        });
        // A card whose tab sleeps recedes: its title and its sentence are a step quieter than the cards of what is up, as the name of a sleeping tab is in every list (`mark::Sleep`).
        let asleep = face.sleep.is_some_and(crate::mark::Sleep::quiets_the_name);
        let title = div()
            .h(px(TITLE_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::SM))
            // A card under a head stands in from it and has a smaller title; it has no sign of a git branch: a helper is no branch.
            .children(face.tile)
            .child(
                div()
                    .flex_1()
                    .min_w(px(TITLE_LEAST))
                    .truncate()
                    .text_size(px(if kid { 12.0 } else { 14.0 }))
                    .font_weight(crate::theme::medium())
                    .text_color(if asleep { theme.text_dim } else { theme.text })
                    .id(("board-title", ix))
                    .tooltip(widgets::tip_of(face.title.clone(), None, theme))
                    .child(short_row(&face.title, if kid { 10usize.saturating_sub(actions) } else if face.word.is_some() { 6 } else { 10 })),
            )
            // The crown of a Manager is the one mark that says what the card is, so it has the ink and the words of the same crown in the head of its pane
            // (`manager_badge`): the quiet ink of the foot made it hard to see in Light.
            .when(face.manager, |row| {
                row.child(
                    div()
                        .id(("overview-manager", ix))
                        .flex_none()
                        .tooltip(widgets::tip(tr!("Manager"), Some(tr!("The workers it starts report to it")), None, theme))
                        .child(glyph(assets::CROWN, controls::ICON_SMALL, theme.text_dim)),
                )
            })
            // A card that stands with its family says how it stands itself at the end of its title, in the words of every list of agents: its
            // tray is the family's most urgent member's and not its own, and a kid has no foot to say it in. Under the pointer the buttons of a
            // kid stand in its place.
            .children(face.word.filter(|_| title_buttons.is_none()).map(|word| div().min_w_0().truncate().text_size(px(11.0)).text_color(ink).child(short_row(&word, 4))))
            .children(title_buttons);
        let said = row.says.unwrap_or_default();
        let summary = div()
            .h(px(if kid { KID_SUMMARY_H } else { SUMMARY_H }))
            .flex_none().flex().items_center().gap(px(design::SM))
            .text_size(px(if kid { 11.5 } else { 13.0 }))
            .line_height(px(if kid { 16.0 } else { 18.0 }))
            .text_color(if noted { theme.warn } else if asleep { theme.text_faint } else { theme.text_dim })
            .child(div().id(("board-summary", ix)).flex_1().min_w_0().truncate()
                .when(!said.is_empty() || counts.is_some(), |line| line.tooltip(widgets::tip_with(said.clone(), counts.unwrap_or_default(), theme)))
                .child(short_row(&said, if pill.is_some() { 8 } else { 10 })))
            .children(pill);
        // The tile already carries the agent's mark. Only sleep, an idle shell and
        // a separate family or review summary need another picture.
        let sign = match (face.sleep, foot_picture(column, face.asks, face.failed, face.state, face.family)) {
            (Some(_), _) => Some(assets::MOON),
            (None, Foot::Glyph(path)) if path == assets::MINUS || path == assets::EYE || face.family.asking + face.family.failed > 0 => Some(path),
            _ => None,
        }.map(|path| glyph(path, controls::ICON_SMALL, picture_ink));
        // A card at the least width, or one with two buttons under the pointer, has no room for what is quiet beside its state: the project and the Computer give way there, and the words take the room that is
        // left, so that it is the state that is read and not a name cut to `…` (`FOOT_PROJECT_FROM`, `FOOT_SECOND_BUTTON`).
        let buttons_in_foot = usize::from(primary.is_some()) + usize::from(other.is_some());
        let room_for_place = foot_has_room_for_place(inner_w, buttons_in_foot);
        let cost_words = face.cost.words().map_or(0, |cost| cost.split_whitespace().count());
        let budget = 10usize.saturating_sub(actions + cost_words);
        let extras = budget.saturating_sub(face.foot.split_whitespace().count());
        let host = face.host.filter(|_| room_for_place && extras > 0);
        let project = face.project.filter(|_| room_for_place && extras > usize::from(host.is_some()));
        let words = div().id(("board-state", ix)).min_w_0().truncate().text_color(ink)
            .when(!face.foot.is_empty(), |line| line.tooltip(widgets::tip_of(face.foot.clone(), None, theme)))
            .child(short_row(&face.foot, budget));
        let foot = div()
            .h(px(FOOT_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(12.0))
            // The project and the counts are quiet beside the picture and the words, which are the card's state and take its ink.
            .text_color(theme.text_faint)
            .children(sign)
            .child(if room_for_place { words } else { words.flex_1() })
            .when(room_for_place, |foot| foot.child(div().flex_1()))
            .children(project.map(|name| div().id(("board-project", ix)).max_w(px(96.0)).flex_shrink(2.0).truncate()
                .tooltip(widgets::tip_of(name.clone(), None, theme)).child(short_row(&name, 1))))
            // The Computer that the tab runs on, in the same quiet words as the project and after it (`card_host`): a tab of this Mac says none.
            .children(host.map(|name| {
                let host = div().id(("board-host", ix)).max_w(px(96.0)).flex_shrink(2.0).truncate()
                    .tooltip(widgets::tip_of(name.clone(), None, theme)).child(short_row(&name, 1));
                probe::named(host, move || format!("overview-host-{ix}"))
            }))
            .children(self.cost_chip(&face.cost, ix))
            .children(foot_buttons);

        // A card that asks with offers has its decision under the foot: the command in a well, and the offers as buttons.
        let more = decides.then(|| {
            let ask = face.asked.as_ref().filter(|asked| asked.decides()).map(|asked| self.ask_block(ix, face.pane, asked, inner_w, keyed, cx));
            // No line stands across it: the card's parts are told apart by the air between them, as in every card of the calm way.
            div().flex_none().flex().flex_col().child(div().h(px(ASK_TOP)).flex_none()).children(ask)
        });

        let card = div()
            .id(("overview-card", ix))
            .w_full()
            .h(px(height))
            .flex_none()
            .flex()
            .flex_col()
            .p(px(if kid { KID_PAD } else { CARD_PAD }))
            .overflow_hidden()
            .shaped(Form::Card)
            .tone(&theme, Tone::Raised)
            .edge(&theme, Tone::Raised);
        // A card that has a fill of its own is lit by that fill's tone, one solid colour in both ways of drawing: the see-through wash of `Lit::Card`
        // takes the place of a fill where motion is off, and the card then went darker than it was. A card that the keys are on is the picked one
        // and the pointer adds nothing to it.
        let card = if keyed { card.selected_tone(&theme, Tone::Raised) } else { card.eased_hover_tone(&theme, Tone::Raised) };
        let card = card
            .child(title)
            .child(div().h(px(design::XS)).flex_none())
            .child(summary)
            .when(!kid, |card| card.child(div().h(px(design::SM)).flex_none()).child(foot))
            .children(more);
        let card = self.inbox_reach(card, ix, id, cx);
        let card = probe::named(card, move || format!("overview-card-{ix}"));
        let card = probe::named(card, move || format!("overview-tab-{ix}")).into_any_element();
        // A card under a head stands in a step.
        let card = if kid { div().w_full().flex_none().pl(px(KID_INDENT)).child(card).into_any_element() } else { card };
        // The helpers of the Manager that are over stand under the last card of its family, and come in with it.
        let card = match face.closed.as_ref() {
            Some(block) => div().w_full().flex_none().flex().flex_col().child(card).child(self.closed_element(block, cx)).into_any_element(),
            None => card,
        };
        fade_in(card, way, div().w_full().flex_none())
    }

    /// The Board: what goes in the scroll area of the overview, and the three heads of its lanes, which are drawn over that area and do
    /// not scroll with it (`board_heads`).
    pub(super) fn render_inbox(
        &self,
        viewport: (f32, f32),
        overview: &Overview,
        agents: &[rail::Agent],
        cx: &mut Context<Self>,
    ) -> (Option<gpui_kit::AnyElement>, gpui_kit::AnyElement) {
        let laid = self.board_layout(agents, cx);
        let titles = self.tab_titles(agents, cx);
        let now = widgets::now();
        let many = {
            let mut names: Vec<String> = (0..self.tabs.len()).filter(|&ix| laid.shows(ix)).filter_map(|ix| self.card_project(ix, cx)).collect();
            names.sort();
            names.dedup();
            names.len() > 1
        };
        let open = overview.inbox.open_card(self.tabs.get(overview.cursor).map(|tab| tab.id));
        let (tray_w, row_w, _) = board_row(viewport.0);
        let lanes = lanes_of(&laid.by_col);
        // What a lane's well is high at most: what is under the heads in the room of the window, so that the page never scrolls up and
        // down and each lane scrolls by itself.
        let cap = lane_cap(viewport.1 - self.board_top());
        let heights = self.lane_heights(&lanes, &laid, agents, tray_w, cx);
        // The lane of every card there is, built or not: a card that scrolls into sight was in its lane all along and does not come in.
        let places: Vec<(u64, usize)> = lanes.iter().enumerate().flat_map(|(slot, members)| members.iter().map(move |&ix| (self.tabs[ix].id, slot))).collect();
        overview.inbox.arrive(&places, widgets::moves(), now);
        let mut drawn = 0;
        let wells: Vec<gpui_kit::AnyElement> = lanes
            .iter()
            .enumerate()
            .map(|(slot, members)| {
                let column = lane_column(slot);
                let heights = &heights[slot];
                let content_h = lane_content_h(heights);
                let handle = &overview.inbox.lanes[slot];
                // How far down the lane is, never past its end, which the handle knows from the last frame it laid out.
                let most = (content_h - cap).max(crate::scale::design(f32::from(handle.max_offset().y))).max(0.0);
                let view_top = (-crate::scale::design(f32::from(handle.offset().y))).clamp(0.0, most);
                let (mut first, mut last, mut before, mut after) = slice_spans(heights, CARD_GAP_Y, CARD_GAP_Y, view_top, cap);
                for (at, &ix) in members.iter().enumerate() {
                    let id = self.tabs[ix].id;
                    if open == Some(id) {
                        if first >= last {
                            first = at;
                            last = at + 1;
                        } else {
                            first = first.min(at);
                            last = last.max(at + 1);
                        }
                        let updated = spans_around(heights, CARD_GAP_Y, first, last);
                        before = updated.2;
                        after = updated.3;
                    }
                }
                let mut cards: Vec<gpui_kit::AnyElement> = Vec::new();
                if before > 0.0 {
                    cards.push(div().w_full().h(px(before)).flex_none().into_any_element());
                }
                for &ix in &members[first..last] {
                    drawn += 1;
                    // A card under a head says how it stands itself, and not how its head does.
                    let face = self.inbox_face(ix, &laid, agents, &titles, overview, many, cx);
                    let id = face.id;
                    let inner_w = card_inner_w(tray_w, face.kin == Kin::Kid);
                    cards.push(self.inbox_card(face, open == Some(id), overview.inbox.way(id, now), inner_w, overview, cx));
                }
                if after > 0.0 {
                    cards.push(div().w_full().h(px(after)).flex_none().into_any_element());
                }
                // A lane with no card is folded into its head, which says so (`folded_heading`): there is no well under it.
                if members.is_empty() {
                    let folded = div().id(column.probe_name()).w(px(tray_w)).h(px(0.0)).flex_none();
                    return probe::named(folded, move || column.probe_name().to_string()).into_any_element();
                }
                let content = div().w_full().flex().flex_col().gap(px(CARD_GAP_Y)).px(px(TRAY_PAD)).pt(px(CARD_GAP_Y)).pb(px(TRAY_PAD)).children(cards);
                // The lane scrolls by itself: its well is as high as its cards, or the room the window has, and what is more is reached by
                // the wheel over it, with a bar at its edge. Its head is over it, in a line of its own that does not scroll (`board_heads`).
                let scroller = div().id(("overview-lane", slot)).w_full().max_h(px(cap)).overflow_y_scroll().track_scroll(handle).child(content);
                let well = div()
                    .id(column.probe_name())
                    .relative()
                    .w(px(tray_w))
                    .flex_none()
                    .shaped_bottom(Form::Panel)
                    .tone(&self.theme, Tone::Sunken)
                    .edge(&self.theme, Tone::Sunken)
                    // A press on the tray's own surface is not a press on the ground.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(scroller)
                    .vertical_scrollbar(handle);
                probe::named(well, move || column.probe_name().to_string()).into_any_element()
            })
            .collect();
        overview.drawn.set(drawn);
        // In a window too narrow for them the body is as wide as the row and its two margins, whatever the window is: the row then begins
        // at the left margin (it was centred, and the part that stuck out on the left was out of reach) and the area goes sideways. The
        // wells are as high as their own cards, and each head stays over its own well whatever has scrolled in another.
        let body = div()
            .w_full()
            .min_w(px(row_w + 2.0 * PANEL_PAD))
            .flex()
            .justify_center()
            .pb(px(PANEL_PAD))
            .child(div().flex().items_start().gap(px(TRAY_GAP)).children(wells));
        let seen = (-crate::scale::design(f32::from(overview.scroll.offset().x))).clamp(0.0, most_sideways(viewport.0));
        (Some(self.board_heads(tray_w, row_w, seen, &laid)), body.into_any_element())
    }

    /// The three heads of the Board, each the top of its lane: a line of its own over the scroll area, in the row that the lanes under it
    /// stand in, so that to the eye head and lane are one well. They stay where they are when the cards scroll, and the name of a lane is
    /// in sight however far its cards have gone. When the window shows only part of the row they go sideways with the lanes, `seen`
    /// points of it, so that each is over its own.
    fn board_heads(&self, tray_w: f32, row_w: f32, seen: f32, laid: &Laid) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let heads: Vec<gpui_kit::AnyElement> = (0..LANES)
            .map(|slot| {
                let column = lane_column(slot);
                let (number, cards) = lane_count(laid, slot);
                let head = div().id(column.head_name()).w(px(tray_w)).h(px(TRAY_HEAD_H)).flex_none().px(px(TRAY_PAD)).tone(&theme, Tone::Sunken);
                // A lane with no card is one line, the head with nothing under it: its corners are all round and its words are centred in it.
                let head = if cards == 0 {
                    // A lane that the view took its cards off says so, and is not told from one that has no work (`view_menu`).
                    let hidden_here = self.overview.as_ref().map_or(0, |overview| overview.seen.borrow().hidden.by_lane.get(slot).copied().unwrap_or(0));
                    head.flex().items_center().shaped(Form::Panel).child(self.folded_heading(column, hidden_here))
                } else {
                    head.pt(px(TRAY_PAD)).shaped_top(Form::Panel).child(self.tray_heading(column, number, cards))
                };
                probe::named(head.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()), move || column.head_name().to_string()).into_any_element()
            })
            .collect();
        div()
            .w_full()
            .flex_none()
            .overflow_hidden()
            .child(
                div()
                    .w_full()
                    .min_w(px(row_w + 2.0 * PANEL_PAD))
                    .flex()
                    .justify_center()
                    .relative()
                    .left(px(-seen))
                    .child(div().flex().items_start().gap(px(TRAY_GAP)).children(heads)),
            )
            .into_any_element()
    }

    /// The word over a tray, in plain words and read first (13 pt, 600), and how many cards it has in a small pill beside it (`count_chip`;
    /// for the first tray the cards that call for the person, `Laid::head`, and of how many when its cards are more). The Board pins it
    /// over its tray (`board_heads`).
    fn tray_heading(&self, column: Column, count: usize, cards: usize) -> Div {
        let theme = self.theme;
        let slug = column_slug(column);
        let word = div().flex_none().text_size(px(13.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(column.label());
        div()
            .h(px(HEAD_H - design::XS))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(HEAD_GAP))
            .child(probe::named(word, move || format!("overview-word-{slug}")))
            .child(probe::named(count_chip(&theme, count, cards), move || format!("overview-count-{slug}")))
    }

    /// The head of a lane that has no card, which is all of the lane: its word, and `nothing` after it, quiet (`Needs you \u{b7} nothing`). It has
    /// no pill, for there is nothing to count, and nothing stands under it.
    fn folded_heading(&self, column: Column, hidden_here: usize) -> Div {
        let theme = self.theme;
        let slug = column_slug(column);
        let word = div().flex_none().text_size(px(13.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(column.label());
        let said = if hidden_here > 0 { tr!(NONE_MATCH_WORD) } else { tr!(FOLDED_WORD) };
        let nothing = div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(format!("\u{b7} {said}")));
        div()
            .h(px(HEAD_H - design::XS))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(HEAD_GAP))
            .child(probe::named(word, move || format!("overview-word-{slug}")))
            .child(probe::named(nothing, move || format!("overview-nothing-{slug}")))
    }

    /// The Board's own way out: Escape and a press on the empty ground do the same, and the tip says the key. It is the cross at the end of the Board's line, or, where the head at the top is the
    /// row (`board_close_in_the_row`), the cross of the head at the window's right end, in the place of the pane's own. It is always drawn, and in the quiet ink that the line's cross had, not in
    /// the frame's rest ink of the head's other buttons: with the pointer elsewhere it is the one thing in that row, and a way out of what is in front that is paler than it was is one to look for.
    pub(in crate::workspace) fn board_close(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let button = controls::icon_button("overview-close", assets::CLOSE, theme)
            .tooltip(widgets::tip(tr!("Close the Board"), None, Some(tr!("Esc").to_string()), theme))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.close_overview(window, cx);
            }));
        probe::named(button, || "overview-close".to_string()).into_any_element()
    }

    /// The row over the trays: the blue button (`New Thread`, or `New Terminal` where a new tab is one: `board_new_word`) and, at the other end, the way out.
    /// It says nothing of what waits for the person: the heads of the lanes carry the counts and the button of the Board in the bar carries the number and,
    /// under the pointer, the sentence (`Alerts::words`), so a sentence here said the same thing a third time.
    pub(super) fn inbox_header(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let new_task =
            widgets::button("overview-new-task", self.board_new_word(), widgets::Kind::Primary, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.board_new_tab(window, cx);
            }));
        // The Board's own way out is at the end of the row, unless the head at the top is the row: the cross of that head is the Board's then (`board_close`), and there is one.
        let own_close = !self.board_close_in_the_row();
        head_line(
            width,
            div()
                .gap(px(design::MD))
                .child(probe::named(new_task, || "overview-new-task".to_string()))
                // The filter of the first lane to what one Automation made: nothing where none made a card of it.
                .children(self.automation_chips(cx))
                // The choice of what the Board shows (`view_menu`): nothing where there is nothing to choose between and no view stands.
                .children(self.view_chips(cx))
                .child(div().flex_1().min_w_0())
                .when(own_close, |line| line.child(div().flex_none().child(self.board_close(cx)))),
        )
        // The header is a strip of its own and not the ground: a press on it does not put the Board away.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preview_keeps_quoted_spaces_and_cuts_only_between_words() {
        let text = "run  'a  b'  again";
        assert_eq!(short_row(text, 4), text);
        assert!(short_row(text, 3).starts_with("run  'a  b'"));
        assert!(!short_row(text, 3).contains("again"));
        assert!(short_row(text, 0).is_empty());
    }

    #[test]
    fn the_row_of_trays_fills_the_window_to_its_margins_and_stops_at_the_most_a_tray_is_let_be_and_is_centred_then() {
        // three lanes (build6_board_lanes): the row is three lanes of 220 to 460 points, where it was four trays of 200 to 380.
        // 1440: the three fill the window between its margins.
        let (tray, row, left) = board_row(1440.0);
        assert!((tray - (1440.0 - 2.0 * PANEL_PAD - 2.0 * TRAY_GAP) / 3.0).abs() < 0.01 && TRAY_MIN < tray && tray < TRAY_MAX);
        assert_eq!((row, left), (3.0 * tray + 2.0 * TRAY_GAP, PANEL_PAD));
        // 2560: the lanes stop at their most and the row is centred, with the same room at both ends: that is the row that the header over
        // the lanes is as wide as, so that it is not hundreds of points from them.
        let (tray, row, left) = board_row(2560.0);
        assert_eq!((tray, row), (TRAY_MAX, 3.0 * TRAY_MAX + 2.0 * TRAY_GAP));
        assert_eq!(left, (2560.0 - row) / 2.0);
        assert!(left > 10.0 * PANEL_PAD, "{left}");
        // 640: not room for three lanes at their least, and the margin is what is kept at the left.
        let (tray, _, left) = board_row(640.0);
        assert_eq!((tray, left), (TRAY_MIN, PANEL_PAD));
    }

    #[test]
    fn the_first_column_has_the_alert_only_for_what_asks_or_failed() {
        let none = Count::default();
        assert_eq!(foot_glyph(Column::NeedsInput, true, false, none), Foot::Glyph(assets::ALERT));
        assert_eq!(foot_glyph(Column::NeedsInput, false, true, none), Foot::Glyph(assets::ALERT));
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, none), Foot::Glyph(assets::CHECK), "an agent that ended unseen is done, not in trouble");
        // MENDED to the new fact (the one way to say Working): the tray of what is at work has the sign of work, which was the play of a run.
        assert_eq!(foot_glyph(Column::Working, false, false, none), Foot::Work);
        assert_eq!(foot_glyph(Column::ReviewReady, false, false, none), Foot::Glyph(assets::EYE));
        assert_eq!(foot_glyph(Column::IdleDone, false, false, none), Foot::Glyph(assets::CHECK));
    }

    #[test]
    fn a_card_whose_agent_works_has_the_sign_of_work_in_every_tray_and_no_other_state_has_it() {
        let none = Count::default();
        // The one function (`mark::works`) decides which states are the sign of work, and the foot asks it for the card that is not in the tray of what works.
        for look in [rail::Look::Working, rail::Look::Waiting, rail::Look::Done, rail::Look::Idle, rail::Look::Error] {
            let foot = foot_picture(Column::NeedsInput, false, look == rail::Look::Error, Some(look), none);
            assert_eq!(foot == Foot::Work, crate::mark::works(look), "{look:?}: {foot:?}");
        }
        assert_eq!(foot_picture(Column::Working, false, false, Some(rail::Look::Working), none), Foot::Work);
        assert_eq!(foot_picture(Column::NeedsInput, true, false, Some(rail::Look::Waiting), none), Foot::Glyph(assets::ALERT), "what asks keeps its alert");
        assert_eq!(foot_picture(Column::IdleDone, false, false, Some(rail::Look::Idle), none), Foot::Glyph(assets::MINUS), "what has said nothing keeps its dash");
    }

    #[test]
    fn a_run_that_failed_has_the_alert_in_every_tray_and_never_the_check_of_what_went_well() {
        let none = Count::default();
        for column in [Column::NeedsInput, Column::ReviewReady, Column::IdleDone] {
            assert_eq!(foot_glyph(column, false, true, none), Foot::Glyph(assets::ALERT), "{}", column.label());
        }
        // What went well keeps its own picture in the trays where the failure was shown the alert.
        assert_eq!(foot_glyph(Column::ReviewReady, false, false, none), Foot::Glyph(assets::EYE));
        assert_eq!(foot_glyph(Column::IdleDone, false, false, none), Foot::Glyph(assets::CHECK));
    }

    #[test]
    fn a_card_tells_of_the_pane_that_failed_after_the_person_has_seen_it_when_nothing_in_the_tab_asks_fails_or_works() {
        use rail::Look::{Done, Error, Idle, Waiting, Working};
        // The dots of the tab take a failure that was seen for idle: `looks` has no `Error` for it, and the pane that failed is named.
        assert_eq!(card_looks(&[(7, Idle)], Some(7)), Some((Error, 7)), "seen: the card still says it failed");
        assert_eq!(card_looks(&[(7, Idle), (8, Done)], Some(7)), Some((Error, 7)), "beside a pane that ended well");
        assert_eq!(card_looks(&[(7, Error)], Some(7)), Some((Error, 7)), "not seen: as it was");
        assert_eq!(card_looks(&[(7, Idle)], None), None, "an agent that said nothing stands in no way");
        assert_eq!(card_looks(&[(7, Done)], None), None, "and one that ended well none either");
        // What asks, then what failed, then what is at work still decide which pane a card tells of, and a seen failure does not outrank them.
        assert_eq!(card_looks(&[(7, Idle), (8, Waiting)], Some(7)), Some((Waiting, 8)));
        assert_eq!(card_looks(&[(7, Idle), (8, Working)], Some(7)), Some((Working, 8)), "what the tab does now is what its card says");
        assert_eq!(card_looks(&[(7, Working), (8, Error)], None), Some((Error, 8)), "a failure that was not seen outranks work");
        assert_eq!(card_looks(&[(9, Working), (8, Working)], None), Some((Working, 9)), "of two alike the first, which is the pane in front");
    }

    #[test]
    fn the_card_of_a_manager_has_the_alert_when_any_pane_it_began_asks_or_failed_and_the_check_when_none_does() {
        let family = |working, asking, failed, done| Count { working, asking, failed, done };
        // The picture of the manager: it ended unseen, one of its panes asks, one failed, one is done.
        let (alert, check) = (Foot::Glyph(assets::ALERT), Foot::Glyph(assets::CHECK));
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, family(0, 1, 1, 1)), alert);
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, family(0, 1, 0, 0)), alert, "one that asks is enough");
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, family(2, 0, 1, 0)), alert, "so is one that failed");
        // Nothing asks and nothing failed: the check, as for a card by itself.
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, family(0, 0, 0, 3)), check);
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, family(2, 0, 0, 1)), check, "what works under it is not trouble");
        // A manager that works or is done has the alert as well when its panes ask: its foot says how they stand.
        assert_eq!(foot_glyph(Column::Working, false, false, family(1, 1, 0, 0)), alert);
        assert_eq!(foot_glyph(Column::IdleDone, false, false, family(0, 0, 1, 1)), alert);
        assert_eq!(foot_glyph(Column::Working, false, false, family(2, 0, 0, 0)), Foot::Work);
        assert_eq!(foot_glyph(Column::IdleDone, false, false, family(0, 0, 0, 2)), check);
        // A manager that asks itself has it too, with or without a family.
        assert_eq!(foot_glyph(Column::NeedsInput, true, false, family(0, 0, 0, 2)), alert);
        assert_eq!(
            [Foot::Glyph(assets::ALERT), Foot::Glyph(assets::CHECK), Foot::Work, Foot::Glyph(assets::EYE)].map(foot_glyph_name),
            ["alert", "check", "work", "eye"],
            "a script is told which one"
        );
    }

    #[test]
    fn the_foot_of_a_head_counts_its_helpers_only_where_no_card_under_it_tells_each_of_them() {
        let (three, none) = (Count { working: 1, asking: 1, failed: 0, done: 1 }, Count::default());
        let head = Kin::Head(three);
        // No card stands under it and its helpers sit beside it in its own tab: its foot is where they are counted, and the picture of its foot is theirs.
        assert!(counts_in_foot(three, 0));
        assert_eq!(counted_in_foot(&head, 0), three);
        // MENDED to the new fact (the criticism of its picture): a count of no helper (a Manager that began no one, or whose helpers have said nothing yet)
        // has no news in it, with cards under it or without, and `nothing running` is no longer the foot of a card at work: the foot and its picture are its own.
        assert!(!counts_in_foot(none, 0) && !counts_in_foot(none, 2));
        assert_eq!(counted_in_foot(&Kin::Head(none), 0), none);
        // A card for each of the three helpers it counts: the cards say how they stand, and its foot is its own, with no count and no picture of theirs.
        assert!(!counts_in_foot(three, 3));
        assert_eq!(counted_in_foot(&head, 3), none);
        // Cards for some of them only (the others sit beside it): the count still tells of the ones that no card does.
        assert!(counts_in_foot(three, 1) && counts_in_foot(three, 2));
        assert_eq!(counted_in_foot(&head, 2), three);
        // A card that is no head has nothing to count, whatever stands under it.
        assert_eq!((counted_in_foot(&Kin::Alone, 0), counted_in_foot(&Kin::Kid, 3)), (none, none));
    }

    #[test]
    fn a_head_with_cards_under_it_says_no_word_of_its_lane_where_it_does_not_know_how_long_it_has_stood_so() {
        let head = Kin::Head(Count { working: 0, asking: 1, failed: 1, done: 1 });
        // An ordinary card, and a head that has no card under it, say the word of their lane as they did.
        for column in [Column::NeedsInput, Column::Working, Column::ReviewReady, Column::IdleDone] {
            assert_eq!(foot_when_unknown(column, &Kin::Alone, 0), quiet_foot(column), "{column:?}");
            assert_eq!(foot_when_unknown(column, &Kin::Kid, 0), quiet_foot(column), "{column:?}");
            assert_eq!(foot_when_unknown(column, &head, 0), quiet_foot(column), "{column:?}");
            // The lane of a head with cards under it is the lane of the worst of them: it says nothing of the head, which says no word.
            assert_eq!(foot_when_unknown(column, &head, 3), None, "{column:?}");
        }
    }

    /// Every scheme that the app has, as a theme.
    fn every_theme() -> Vec<Theme> {
        let mut themes = Vec::new();
        for scheme in crate::theme::schemes::all() {
            themes.push(Theme::from_scheme(scheme));
        }
        themes
    }

    #[test]
    fn only_the_card_that_asks_has_the_amber_in_its_foot_and_every_other_card_has_the_dim_text_and_never_the_accent() {
        assert_eq!((FootInk::of(true), FootInk::of(false)), (FootInk::Asks, FootInk::Quiet));
        assert_eq!([FootInk::Asks.word(), FootInk::Quiet.word()], ["asks", "quiet"], "a script is told which");
        let themes = every_theme();
        assert!(themes.len() >= 16, "every scheme is looked at: {}", themes.len());
        for theme in themes {
            assert_eq!(FootInk::Quiet.colour(&theme), theme.text_dim, "{}: a card that asks nothing is in the dim text", theme.scheme);
            assert_ne!(FootInk::Asks.colour(&theme), theme.text_dim, "{}: what asks is not in the colour of what does not", theme.scheme);
            assert_ne!(FootInk::Asks.colour(&theme), theme.accent, "{}: state is told by the status colours and never by the accent", theme.scheme);
        }
    }

    #[test]
    fn the_amber_of_a_foot_is_read_at_four_and_a_half_to_one_on_every_ground_a_foot_stands_on_in_every_scheme() {
        for theme in every_theme() {
            let ink = FootInk::Asks.colour(&theme);
            for tone in [Tone::Raised, Tone::Ground] {
                let grounds = [("at rest", design::fill(&theme, tone)), ("under the pointer", design::hover(&theme, tone)), ("picked", design::selected(&theme, tone))];
                for (state, ground) in grounds {
                    let seen = contrast(ink, ground);
                    assert!(seen >= READABLE, "{}: the amber on {tone:?} {state} is {seen:.2} to 1", theme.scheme);
                }
            }
        }
    }

    #[test]
    fn a_colour_is_told_to_a_script_as_the_six_hex_digits_that_are_drawn() {
        assert_eq!(hex_of(gpui_kit::rgb(0x9a4a04).into()), "#9a4a04");
        assert_eq!(hex_of(gpui_kit::rgb(0x000000).into()), "#000000");
        assert_eq!(hex_of(gpui_kit::rgb(0xffffff).into()), "#ffffff");
    }

    #[test]
    fn the_parts_of_a_head_are_named_by_the_end_of_the_name_of_its_tray() {
        assert_eq!(Column::ALL.map(column_slug), ["needs-input", "working", "review-ready", "idle-done"]);
        for column in Column::ALL {
            assert!(column.probe_name().ends_with(column_slug(column)) && column.head_name().ends_with(column_slug(column)), "{}", column.label());
        }
    }

    #[test]
    fn a_card_with_no_time_to_tell_says_waiting_or_working_and_nothing_where_it_is_idle_or_done() {
        // MENDED to the new fact (the one way to say Working): an agent at work is `Working` here as in every list of agents, and was `running`.
        assert_eq!(Column::ALL.map(quiet_foot), [Some("waiting"), Some("Working"), None, None]);
    }

    #[test]
    fn what_is_quiet_in_a_foot_gives_way_to_a_button_and_every_card_gives_way_to_the_state_at_the_narrowest_tray() {
        // More buttons never leave more room for the project, and a wider card never has less.
        for inner in [100.0, card_inner_w(TRAY_MIN, false), FOOT_PROJECT_FROM, FOOT_PROJECT_FROM + FOOT_SECOND_BUTTON, 600.0] {
            let rooms = [0, 1, 2].map(|buttons| foot_has_room_for_place(inner, buttons));
            assert!(rooms[2] <= rooms[1] && rooms[1] <= rooms[0], "{inner}: {rooms:?}");
        }
        assert!(foot_has_room_for_place(FOOT_PROJECT_FROM + 1.0, 1) && !foot_has_room_for_place(FOOT_PROJECT_FROM - 1.0, 0), "the room is where the constant says it is, for none or one button");
        assert!(!foot_has_room_for_place(card_inner_w(TRAY_MIN, false), 0), "the narrowest tray has the state and no project, whatever stands in the foot");
        assert!(!foot_has_room_for_place(FOOT_PROJECT_FROM, 2), "two buttons need more than one");
    }

    #[test]
    fn the_pointer_opens_the_card_it_is_on_and_the_keys_only_once_they_have_moved() {
        let inbox = Inbox::default();
        assert_eq!(inbox.open_card(Some(4)), None, "an opening does not open the card the keys are on");
        inbox.point(7, true);
        assert_eq!(inbox.open_card(Some(4)), Some(7));
        inbox.point(9, false);
        assert_eq!(inbox.open_card(Some(4)), Some(7), "another card that was left does not close this one");
        inbox.point(7, false);
        assert_eq!(inbox.open_card(Some(4)), None);
        inbox.keyed.set(true);
        assert_eq!(inbox.open_card(Some(4)), Some(4));
    }
}

/// The Board over a real workspace in a window of GPUI's test platform: what is drawn and where, by the names that the scripts know the
/// controls by. The workspace has nothing behind it that could start a program, and its tabs are agents that have said nothing yet (the
/// process poll names one): a plain shell has no card on the Board since S3-12.
#[cfg(all(test, feature = "offscreen"))]
mod window_tests {
    use super::*;
    use crate::testkit::wire::pane_info_for_test;
    use crate::workspace::popover_kit;
    use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

    type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

    fn agent(id: u32) -> PaneInfo {
        PaneInfo {
            pid: id + 100,
            process: "claude".to_string(),
            cwd: Some("/tmp/project".to_string()),
            ..pane_info_for_test(id)
        }
    }

    /// A window with a tab for each of `agents` agents that have said nothing yet. Such an agent has no turn behind it, so each is told in
    /// the last column of the Board: that column is the one that grows, and scrolls when there are enough of them.
    fn window_of(cx: &mut TestAppContext, agents: u32) -> Opened {
        window_sized(cx, agents, None)
    }

    /// The same, in a window of this width and height in points (the platform's own size when none is given). A window is made this size
    /// and not resized: the test platform keeps the size it began with.
    fn window_sized(cx: &mut TestAppContext, agents: u32, size: Option<(f32, f32)>) -> Opened {
        let guard = crate::probe::lock_window();
        let options = gpui_kit::WindowOptions {
            window_bounds: size.map(|(width, height)| {
                gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
                    gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
                    gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)),
                ))
            }),
            ..Default::default()
        };
        let make = move |window: &mut Window, cx: &mut Context<Workspace>| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let mut ws = Workspace::new(scheme, Config::default(), session, State::default(), None, machines, window, cx);
            ws._scan = None;
            ws._quiet = None;
            ws._news = None;
            ws.files.watch = None;
            ws.projects.watch = None;
            ws.browser = crate::workspace::browser_view::Browser::new(cx);
            ws.runs = crate::workspace::schedules::Runs::default();
            let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
            for id in ids {
                ws.session.unregister(id);
            }
            ws.tabs.clear();
            ws.panes.clear();
            for n in 1..=agents {
                let id = ws.attach_pane(&agent(n), window, cx);
                ws.session.unregister(id);
                let tab = ws.next_tab;
                ws.next_tab += 1;
                ws.tabs.push(Tab {
                    id: tab,
                    root: Node::Leaf(id),
                    focused: id,
                    name: Some(format!("agent {n}")),
                    kept_with: None,
                    pinned: false,
                    zoomed: None,
                });
            }
            ws.active = 0;
            ws
        };
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| make(window, cx))).expect("a window")
        });
        (guard, handle, view)
    }

    /// The Board, opened.
    fn open(cx: &mut TestAppContext, (_, handle, workspace): &Opened) {
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_overview(window, cx))).expect("the window is open");
    }

    /// The lanes of the Board, taken `down` points from their top, as the wheel would: they scroll by themselves (three lanes,
    /// build6_board_lanes: the page of the Board only goes sideways).
    fn scroll_to(cx: &mut TestAppContext, (_, handle, workspace): &Opened, down: f32) {
        handle
            .update(cx, |_, _, cx| {
                workspace.update(cx, |ws, cx| {
                    let overview = ws.overview.as_ref().expect("the overview is open");
                    let to = gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-down));
                    overview.inbox.lanes.iter().for_each(|lane| lane.set_offset(to));
                    cx.notify();
                })
            })
            .expect("the window is open");
    }

    /// What the controls of the overview are named, and where each is drawn: its left and top edge, its width and its height.
    fn drawn(cx: &mut TestAppContext, (_, handle, _): &Opened) -> std::collections::BTreeMap<String, [f32; 4]> {
        popover_kit::spots(cx, *handle, "overview-")
    }

    #[gpui_kit::test]
    fn the_names_of_the_columns_stay_where_they_are_while_only_the_cards_scroll(cx: &mut TestAppContext) {
        // three lanes (build6_board_lanes): the cards scroll in their lane, which has its own scroll, and the heads of the three lanes stay.
        let opened = window_of(cx, 24);
        open(cx, &opened);
        let at_rest = drawn(cx, &opened);
        scroll_to(cx, &opened, 240.0);
        let scrolled = drawn(cx, &opened);
        for column in (0..LANES).map(lane_column) {
            let name = column.head_name();
            let rest = at_rest.get(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", at_rest.keys()));
            assert_eq!(Some(rest), scrolled.get(name), "{name} went with the cards");
        }
        // The cards did go by under them: one that was in sight is higher by what the area was scrolled.
        let card = at_rest.keys().find(|name| name.starts_with("overview-card-") && scrolled.contains_key(*name)).expect("a card in sight");
        let (before, after) = (at_rest[card], scrolled[card]);
        assert!((before[1] - after[1] - 240.0).abs() < 1.5, "{card} was at {before:?} and is at {after:?}");
        // And the heads are the tops of their lanes: the first card of a lane begins under its head.
        let head = at_rest[Column::IdleDone.head_name()];
        assert!(at_rest.get("overview-card-0").is_none_or(|first| first[1] >= head[1] + head[3]), "a card under its head: {head:?}");
    }

    #[gpui_kit::test]
    fn the_lanes_are_as_high_as_their_own_cards_and_a_long_one_fills_the_room_with_its_head_over_it_whatever_has_scrolled(cx: &mut TestAppContext) {
        // three lanes (build6_board_lanes): each lane is as high as its own cards, up to the room under the heads, and a longer one scrolls by
        // itself; the four wells used to end together, as high as the highest, and the page scrolled them all. What stays is that each head
        // has its lane under it, however far the cards of a lane have scrolled.
        let opened = window_of(cx, 24);
        open(cx, &opened);
        let boxes = drawn(cx, &opened);
        let heights: Vec<f32> = (0..LANES).map(|lane| boxes[lane_column(lane).probe_name()][3]).collect();
        assert_eq!((heights[0], heights[1]), (0.0, 0.0), "a lane with no card is folded into its head: it has no well: {heights:?}");
        assert!(heights[2] > 400.0, "the Done lane holds twenty-four cards, more than the window: it fills the room it has: {heights:?}");
        let (head, lane) = (boxes[Column::IdleDone.head_name()], boxes[Column::IdleDone.probe_name()]);
        assert!((lane[1] - (head[1] + head[3])).abs() < 0.5, "the lane stands right under its head: {head:?} {lane:?}");
        scroll_to(cx, &opened, 500.0);
        let scrolled = drawn(cx, &opened);
        assert_eq!(scrolled[Column::IdleDone.probe_name()], lane, "the lane stays where it is while its cards go by");
        assert_eq!(scrolled[Column::IdleDone.head_name()], head);
    }

    #[gpui_kit::test]
    fn the_first_opening_of_the_board_draws_every_card_whole_and_asks_for_no_frame(cx: &mut TestAppContext) {
        let opened = window_of(cx, 6);
        let moving = |cx: &mut TestAppContext| cx.update(|cx| opened.2.read(cx).overview.as_ref().is_some_and(|overview| overview.inbox.moving(crate::widgets::now())));
        open(cx, &opened);
        drawn(cx, &opened);
        assert!(!moving(cx), "the Board was opened: its cards were there before the person looked");
        drawn(cx, &opened);
        assert!(!moving(cx), "it draws every card whole and no frame is asked for it");
    }

    #[gpui_kit::test]
    fn in_a_very_wide_window_new_task_stands_over_the_first_tray(cx: &mut TestAppContext) {
        let opened = window_sized(cx, 3, Some((2560.0, 1000.0)));
        open(cx, &opened);
        let boxes = drawn(cx, &opened);
        let first = boxes[Column::NeedsInput.head_name()];
        let new_task = boxes["overview-new-task"];
        assert!(first[0] > 400.0, "the window is wide and the trays are centred in it: {first:?}");
        // What a name marks is inside the padding of the control that has it (14 pt of the button): the line over the trays begins at the edge of
        // the first tray, and not at the edge of the window, which is hundreds of points away.
        let gap = new_task[0] - first[0];
        assert!((0.0..=16.0).contains(&gap), "the blue button is over the first tray: {new_task:?} and {first:?}");
    }

    /// Where the word of a head and the pill beside it are drawn, in the boxes of `drawn`.
    fn head_parts(boxes: &std::collections::BTreeMap<String, [f32; 4]>, column: Column) -> ([f32; 4], [f32; 4]) {
        let slug = column_slug(column);
        let get = |name: String| *boxes.get(&name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", boxes.keys()));
        (get(format!("overview-word-{slug}")), get(format!("overview-count-{slug}")))
    }

    /// The pill of a head stands `HEAD_GAP` after its word, on the line of it, and is as high as the pill is.
    fn assert_a_pill_after_its_word(word: [f32; 4], chip: [f32; 4], what: &str) {
        assert!((chip[3] - CHIP_H).abs() < 0.5, "{what}: the pill is {} high, not {CHIP_H}", chip[3]);
        assert!(chip[2] >= CHIP_H - 0.5, "{what}: the pill is {} wide and is never narrower than it is high", chip[2]);
        let gap = chip[0] - (word[0] + word[2]);
        assert!((gap - HEAD_GAP).abs() < 1.0, "{what}: the pill stands {gap} after its word, the room of a head is {HEAD_GAP}");
        let (on_word, on_chip) = (word[1] + word[3] / 2.0, chip[1] + chip[3] / 2.0);
        assert!((on_word - on_chip).abs() < 1.5, "{what}: the word is centred on {on_word} and the pill on {on_chip}");
    }

    #[gpui_kit::test]
    fn the_head_of_a_tray_says_its_count_in_a_pill_beside_its_word_that_is_round_for_a_digit_and_longer_for_two(cx: &mut TestAppContext) {
        // Twenty-four agents that have said nothing are all told in the last tray (plain shells were, before they had no card: S3-12): it has
        // two digits. The other two lanes have no card and are folded into their heads: a word and `nothing`, and no pill to count with.
        let opened = window_of(cx, 24);
        open(cx, &opened);
        let boxes = drawn(cx, &opened);
        let (word, many) = head_parts(&boxes, Column::IdleDone);
        assert_a_pill_after_its_word(word, many, Column::IdleDone.label());
        let head = boxes[Column::IdleDone.head_name()];
        assert!(many[0] >= head[0] && many[0] + many[2] <= head[0] + head[2], "the pill is inside its head {head:?}: {many:?}");
        for column in [Column::NeedsInput, Column::Working] {
            let slug = column_slug(column);
            assert!(!boxes.contains_key(&format!("overview-count-{slug}")), "{}: a lane with nothing has no pill: {:?}", column.label(), boxes.keys());
        }
        // A count of 24 is a longer pill than the round one of a digit (a test holds one window at a time: the digit is looked at in
        // `a_lane_with_no_card_is_one_line_...`, with three agents).
        assert!(many[2] > CHIP_H + 4.0, "a count of 24 is a longer pill than a round one ({CHIP_H} wide): {many:?}");
    }

    #[gpui_kit::test]
    fn a_lane_with_no_card_is_one_line_its_word_and_nothing_with_no_well_under_it_and_all_its_corners_round(cx: &mut TestAppContext) {
        let opened = window_of(cx, 3);
        open(cx, &opened);
        let boxes = drawn(cx, &opened);
        for column in [Column::NeedsInput, Column::Working] {
            let slug = column_slug(column);
            let head = boxes[column.head_name()];
            let (word, nothing) = (boxes[&format!("overview-word-{slug}")], boxes[&format!("overview-nothing-{slug}")]);
            assert_eq!(head[3], TRAY_HEAD_H, "{}: the folded head is as high as every head, so that the lanes stay level", column.label());
            assert!(nothing[0] >= word[0] + word[2], "{}: `nothing` stands after the word: {word:?} {nothing:?}", column.label());
            let (on_word, on_nothing) = (word[1] + word[3] / 2.0, nothing[1] + nothing[3] / 2.0);
            assert!((on_word - on_nothing).abs() < 1.5, "{}: the two are on one line", column.label());
            assert_eq!(boxes[column.probe_name()][3], 0.0, "{}: nothing stands under a folded head", column.label());
        }
        // The lane that has the cards keeps its head, its pill and its well; three agents are one digit: the pill is a round dot.
        assert!(boxes[Column::IdleDone.probe_name()][3] > 0.0);
        assert!(!boxes.contains_key("overview-nothing-idle-done"), "a lane with cards does not say `nothing`");
        let (_, one) = head_parts(&boxes, Column::IdleDone);
        assert!((one[2] - CHIP_H).abs() < 0.5, "a count of 3 is a round pill: {one:?}");
    }

    #[gpui_kit::test]
    fn at_its_narrowest_a_head_holds_its_word_and_its_pill_inside_its_tray(cx: &mut TestAppContext) {
        // three lanes (build6_board_lanes): the lanes are at their least (220) in a window under 732, where they were in one of 760 with four.
        let opened = window_sized(cx, 24, Some((700.0, 836.0)));
        open(cx, &opened);
        let boxes = drawn(cx, &opened);
        for column in (0..LANES).map(lane_column) {
            let tray = boxes[column.head_name()];
            assert!(tray[2] <= TRAY_MIN + 0.5, "{}: the window is the narrowest and the tray {} wide", column.label(), tray[2]);
        }
        let (_, chip) = head_parts(&boxes, Column::IdleDone);
        let tray = boxes[Column::IdleDone.head_name()];
        assert!(chip[0] + chip[2] <= tray[0] + tray[2] - TRAY_PAD + 0.5, "the pill ends at {}, past the tray's room {tray:?}", chip[0] + chip[2]);
        // A folded head holds `nothing` inside its tray too.
        for column in [Column::NeedsInput, Column::Working] {
            let (head, nothing) = (boxes[column.head_name()], boxes[&format!("overview-nothing-{}", column_slug(column))]);
            assert!(nothing[0] + nothing[2] <= head[0] + head[2] - TRAY_PAD + 0.5, "{}: `nothing` ends at {}, past the tray's room {head:?}", column.label(), nothing[0] + nothing[2]);
        }
    }
}

#[cfg(test)]
#[path = "trays_perf_tests.rs"]
mod perf_tests;

/// One tab, one name, on the Board, in a window of GPUI's test platform.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_names_tests.rs"]
pub(super) mod names_tests;

/// A Thread with a plan at work says how far it has come at the foot of its card on the Board.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_plan_tests.rs"]
mod plan_tests;

/// The Board in a window too narrow for its four trays: whole first tray, sideways scrolling, keys that bring a tray in.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_narrow_tests.rs"]
mod narrow_tests;

/// A Manager's family on the Board: whole in one tray with each card saying how it stands, and the number on the head that can be checked
/// against the cards.
#[cfg(all(test, feature = "offscreen"))]
#[path = "family_trays_tests.rs"]
mod family_tests;

/// One word for an agent that has finished (S3-6): `Done` and how long ago on the Board's foot, the same `Done` in the Sessions list, and
/// `Idle` for an agent that has said nothing.
#[cfg(all(test, feature = "offscreen"))]
#[path = "done_word_tests.rs"]
mod done_word_tests;

/// A plain shell has no card on the Board (S3-12): agents only, the number of what needs the person counts them,
/// a window of none says so in each tray, and a Terminal that runs an agent keeps its card.
#[cfg(all(test, feature = "offscreen"))]
#[path = "shell_tabs_tests.rs"]
mod shell_tabs_tests;


/// What a card says beyond its sentence: what it counts, how an ask is worded, what it is titled, what a finished agent concluded.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_says_tests.rs"]
mod says_tests;

/// The Board's card and the family bar over a Thread's field say the same words for the same facts (`agent_row`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_row_tests.rs"]
mod row_tests;

/// The three lanes of the Board: which lane a card is in, the words of an empty one, how a lane scrolls to a card, and that each lane
/// scrolls by itself and the keys go across the three.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_lanes_tests.rs"]
mod lanes_tests;

/// How high a card is, said in one place, and a card that asks with something to press open at rest.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_height_tests.rs"]
mod height_tests;

/// Stop on the card of an agent at work: its button, its wait, its line and where the card goes.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_stop_tests.rs"]
mod stop_tests;

/// The decision of a Thread pressed in its card: the Thread's own answer, and the card that moves on.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_decide_tests.rs"]
mod decide_tests;

/// A Terminal agent's decision pressed in its card: one event for the shell, which holds it as the rail does and types it after the dialog is
/// read again, and a dialog that moved is refused with the card saying so.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_board_answer_tests.rs"]
mod board_answer_tests;

/// What such a press does to the rail and to the question it was for, with two projects asking the same thing: typed in its own pane and no other,
/// refused when the question has changed, and the rail's open card left as the person had it.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_board_return_tests.rs"]
mod board_return_tests;

/// The measure of the Board after its cards took their numbers from the anatomy of the cards (build12_cards_flow): the boxes of the lanes, of a card
/// closed, asking and open, as they were before.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_flow_tests.rs"]
mod flow_tests;

/// What a card says of a folder whose changes were counted from a list that was cut at the most that is kept (b52): `3,000+ files`.
#[cfg(test)]
#[path = "trays_cut_tests.rs"]
mod cut_tests;

/// A helper that has shown nothing for 15 minutes: `Quiet 15 min` in its foot and its word, in the ink of a state word (b27).
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_quiet_tests.rs"]
mod quiet_tests;

/// Two helpers whose Worktrees changed one file: `Same file as NAME` in the foot and the word of both cards, which one says before `Quiet` (b28).
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_same_file_tests.rs"]
mod same_file_tests;

/// The Computer that a tab runs on, in the foot of its card, and the line of its row (`t4`, `build97_p3_threads_browser_computers`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_host_tests.rs"]
mod host_tests;

/// A card that its pull request sends to another lane comes in with the one fade that every card makes, and is whole at once where motion is not
/// wanted (`build144_board_follows_pr`, t4).
#[cfg(test)]
#[path = "trays_pr_arrival_tests.rs"]
mod pr_arrival_tests;
/// Whether a helper's banner interrupts the person while its Manager works: what the system is told when the helpers of a Manager ask, fail and end in a
/// window that is away, beside what the Board's cards call for at the same moment (build145, t8).
#[cfg(all(test, feature = "offscreen"))]
#[path = "family_banner_tests.rs"]
mod family_banner_tests;
/// The ends of a Manager's helpers that come together are one notice in the Manager's name (`helper_notice.rs`): one, three and ten helpers, five seconds apart and in one second, in a window that is away or in front.
#[cfg(all(test, feature = "offscreen"))]
#[path = "family_notice_tests.rs"]
mod family_notice_tests;
/// A pane that is closed takes its notices and its banners with it, and a press on the banner of a tab that is closed says so (`pane_gone.rs`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "pane_gone_tests.rs"]
mod pane_gone_tests;

/// What a card speaks for when nothing in its tab asks, fails or works: the pane that names the tab, not the pane that has the keyboard (b1471).
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_front_tests.rs"]
mod front_tests;

/// A run that stopped at a limit of its agent's plan: the foot of its card says `Limit · back in 2h`, the word of a helper says `Limit`, and both take the ink of a state word, not the red of a failure (b5054).
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_limit_tests.rs"]
mod limit_tests;

/// Of two cards that wait for the person alike, the one that has waited longest comes first in the first tray and under its head (`needs_order`); what is at work keeps the order of the tabs.
#[cfg(test)]
#[path = "waiting_order_tests.rs"]
mod waiting_order_tests;

/// A press on an offer of a card whose question is not the one that was drawn: the agent is told nothing, the card says why, and the Board stays with the keyboard in it.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_ask_checks_tests.rs"]
mod ask_checks_tests;

/// What the Board shows under a choice of project, agent and lane, the views it keeps, and the step to the next question, in windows.
#[cfg(all(test, feature = "offscreen"))]
#[path = "view_window_tests.rs"]
mod view_window_tests;
