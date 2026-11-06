//! The Board and the List drawn. The Board is three soft lanes on the ground of the window (Needs you, Working, Done) and a card in
//! the lane its tab belongs to, each lane scrolling by itself under its head (`lanes`); the List is the same cards as wide rows
//! under the same three heads (`list`). A card says what the agent is doing in a title, two lines and a foot, and nothing more at rest. Pointed at (or
//! reached by the keys) it grows under the pointer: the model, the last steps of the agent on a thin line, and one quiet button and the
//! one thing to do. A card never has a stroke: its lane is a well, the card is raised on it, and the place it stands in says what it needs.
//!
//! What moves here moves only where motion is wanted (`widgets::moves`): a card grows in 160 ms and cards under it are pushed
//! down, a card that comes to another place flies there in 220 ms from where it was, and in a scripted run both are done at once.

use super::board::{Act, Delta, Glance, Pressed};
use super::motion::{self, FLY, GROW, Tween};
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
/// The List: the cards of the Board as wide rows under its three heads, with where each row lies said in one place.
#[path = "trays_list.rs"]
mod list;
use ask::open_room;
use lanes::{EMPTY_LINE_H, board_row};
pub(super) use lanes::{LANES, lane_cap, lane_column, lane_content_h, lane_count, lanes_of, most_sideways, seen_in_lane, seen_with_tray};
use says::{Asked, Counts, card_counts};
pub(in crate::workspace::overview) use list::{list_reveal, list_view_h};
/// The helpers that a Manager began and that are over: a block under the last card of its family, with the way back (build62).
#[path = "trays_closed.rs"]
mod closed;
pub(in crate::workspace::overview) use closed::Backs;

// ---- the sizes ----------------------------------------------------------------------------------------------------------

/// The line over the trays: "New task", a few words, and the choice of how the tabs are told.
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
/// The corner of a tray, its head and its body alike: that of a card that stands alone (`anatomy::CORNER`). The card in it has `CARD_CORNER`, one
/// step inside on the ladder of corners (14 round 10), so that the two corners run side by side round the room between them and are not the
/// same curve at two sizes.
const TRAY_CORNER: f32 = anatomy::CORNER;
const HEAD_H: f32 = 28.0;
/// The pill beside a heading that says how many cards the tray has: this high, and no narrower than it is high, so that one digit is a
/// round dot and two are a short pill.
const CHIP_H: f32 = 18.0;
/// The room between the word of a head and its pill.
const HEAD_GAP: f32 = 6.0;
/// The head of a tray on the Board: the room over its heading and the line of the heading. It is the top of the tray and stays where it
/// is when the cards scroll (`board_heads`); the first card begins `CARD_GAP_Y` under it, as it always did.
const TRAY_HEAD_H: f32 = TRAY_PAD + HEAD_H - design::XS;

/// The line over every way of telling the tabs, holding `row`: as high as the Board's header, so that the switch of the ways stands in one
/// place in all four, and in a container that is at most as wide as the row of lanes and centred as it is. In a very wide window "New
/// task" is then over the first lane and the switch over the last, and not at the two edges of the window, hundreds of points from what
/// they belong to.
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
/// A card at rest: the room round it (the padding of a card), a line of title (14 points), two of words (13 on 18) and a line of foot, and
/// the air between.
const CARD_PAD: f32 = anatomy::PAD;
const TITLE_H: f32 = 22.0;
/// What a card's title keeps at the least beside the word that says how it stands (`Same file as NAME`): the word is cut first, never the name.
const TITLE_LEAST: f32 = 48.0;
const SUMMARY_H: f32 = 36.0;
const FOOT_H: f32 = 18.0;
const REST_H: f32 = CARD_PAD + TITLE_H + design::XS + SUMMARY_H + design::SM + FOOT_H + CARD_PAD;
/// What a card has under its foot when it grows: the model, one line for each step, the buttons.
const MODEL_H: f32 = 18.0;
const STEP_H: f32 = 20.0;
/// The foot of a card is a row of the height of every row of a list in a card (`anatomy::ROW`): the library's button is as high.
const BUTTONS_H: f32 = anatomy::ROW;
/// The air over the model of an open card, where a rule of a point stood between two spaces of `MD` until the cards took the anatomy of the calm
/// way. The rule is gone and its room is kept, so that no card is a point shorter than it was counted.
const OPEN_TOP: f32 = design::MD + 1.0 + design::MD;
/// What a finished agent concluded, in the open card: its last lines as one run of words, cut to three lines of 16 points.
const OUTCOME_LINES: usize = 3;
const OUTCOME_LINE_H: f32 = 16.0;
const OUTCOME_H: f32 = OUTCOME_LINES as f32 * OUTCOME_LINE_H;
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

/// How much of the scroll area above and below the visible window is still built as cards or rows: two cards each way, so a wheel
/// step shows a card or row at once.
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

/// How much room a card needs under its foot to say what it says when it is grown: the air before the model (`OPEN_TOP`), the model, the
/// steps with the air before them, and the buttons with the air before them.
fn grown_room(steps: usize, buttons: bool) -> f32 {
    let mut room = OPEN_TOP + MODEL_H;
    if steps > 0 {
        room += design::SM + steps as f32 * STEP_H;
    }
    if buttons {
        room += design::MD + BUTTONS_H;
    }
    room
}

/// How an act of the foot of a card is drawn, in the two recipes that a card has for an action (`design::card`): the act that is the thing to do
/// is the library's primary button, and every quiet act keeps the faint box that the Board's card has always had round it. That is the card
/// the owner SAW in way A of `design11_cards` (`compare_board_card_pointed_at`: `Open` in its box, the Board "A already"); the words with no
/// box are the family card's (`chat_ui::family_bar`), where his picture showed them. Stop is the main act of a card at work and is a quiet
/// button as well, in the red of what cannot be undone (the caller gives the ink): it ends the work and is not the next step of it.
fn foot_kind(act: Act, primary: bool) -> widgets::Kind {
    if primary && act != Act::Stop { widgets::Kind::Primary } else { widgets::Kind::Secondary }
}

/// What a card says at its foot when nothing is known of how long its agent has been so (a shell in a tab has none to ask). A card that
/// waits or runs says so; one that is idle or done has no sentence of its own for it, which would be the same under every shell.
fn quiet_foot(column: Column) -> Option<&'static str> {
    match column {
        Column::NeedsInput => Some("waiting"),
        Column::Working => Some("running"),
        Column::ReviewReady | Column::IdleDone => None,
    }
}

/// What a tray says when it has no card: one quiet line, and no picture.
pub(super) fn empty_line(column: Column) -> &'static str {
    match column {
        Column::NeedsInput => "Nothing needs you",
        // `Nothing is working` would read as "nothing works": the line says that no agent is.
        Column::Working => "No agent is working",
        Column::ReviewReady => "Nothing to review",
        Column::IdleDone => "Nothing is done yet",
    }
}

impl Alerts {
    /// The forms that the line over the trays can say what waits for the person in, the whole sentence first (`words`) and then one that is
    /// shorter and a whole sentence too: the line draws the first that its room is wide enough for, and none when the room is not wide
    /// enough for the last (`fit::Forms`). What is kept in the short form is what asks, in the words of every other count of the window
    /// (`manager::Count`: `1 needs you`, `3 need you`; a number that is not followed by what it counts says nothing), and for nothing
    /// that waits, the words of the first tray's empty line, which are as true: a tab that asks is the one that needs the person.
    pub(super) fn forms(self) -> Vec<String> {
        let short = match (self.asking, self.review) {
            (0, 0) => empty_line(Column::NeedsInput).to_string(),
            (0, review) => format!("{review} to review"),
            (asking, _) => crate::manager::Count { asking, ..Default::default() }.words(),
        };
        let mut forms = vec![self.words(), short];
        // Where the sentence is as short as it can be (`3 to review`) the two are one.
        forms.dedup();
        forms
    }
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
        .rounded(px(design::R_FULL))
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
            Remark::Quiet(minutes) => steps::quiet_words(*minutes),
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
    /// The card of a run that stopped with an error, on the Board: the red that the chip of a failed agent and the pill of a failed run in
    /// the Timeline have, moved as little as the words need to be read. A row of the List keeps its quiet words for it.
    Failed,
    /// Any other card: its words say it, and no colour does.
    Quiet,
    /// The card of a helper that has a remark to make (`Face::quiet`, `Remark`: `Quiet 15 min`, `Same file as NAME`): its words take `warn`, the colour
    /// that reads as TEXT for a state (`waiting` is for dots and fills), and its dot stays what its state says.
    Hush,
}

impl FootInk {
    fn of(asks: bool) -> FootInk {
        if asks { FootInk::Asks } else { FootInk::Quiet }
    }

    /// The ink of a card of the Board: what `of` says, and the red for a card that failed and asks nothing.
    fn of_card(asks: bool, failed: bool, quiet: bool) -> FootInk {
        if failed && !asks {
            FootInk::Failed
        } else if quiet && !asks {
            FootInk::Hush
        } else {
            FootInk::of(asks)
        }
    }

    /// The word of it for a script (`describe`).
    fn word(self) -> &'static str {
        match self {
            FootInk::Asks => "asks",
            FootInk::Failed => "failed",
            FootInk::Quiet => "quiet",
            FootInk::Hush => "hush",
        }
    }

    /// The colour, the same at rest, under the pointer and picked by the keys.
    fn colour(self, theme: &Theme) -> Hsla {
        match self {
            FootInk::Asks => readable_ink(theme, theme.waiting),
            FootInk::Failed => readable_ink(theme, theme.danger),
            FootInk::Quiet => theme.text_dim,
            FootInk::Hush => theme.warn,
        }
    }
}

/// The amber of "needs you" (`Theme::waiting`) or the red of `Theme::danger` as words and as a dot: that colour itself where it can be read
/// on every ground that a foot stands on, and where it cannot (a light scheme's amber is a mark of 3 : 1 at best, and words need 4.5) its
/// lightness moved, by as little as makes it so: deeper on a light ground, paler on a dark one. Its hue and its strength stay, so it is
/// still an orange and not the brown that a mix with the text makes of it.
fn readable_ink(theme: &Theme, base: Hsla) -> Hsla {
    // A card of the Board is on Raised and a row of the List on the window's Ground; each is lit a step under the pointer and by the keys.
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
/// head of a family (a manager) has the alert when any pane under it asks or failed, whatever it does itself, for its foot says how they
/// stand: the check is for a card of which nothing asks and nothing failed. `family` is how the panes under the card stand (nothing for
/// a card that began none).
fn foot_glyph(column: Column, asks: bool, failed: bool, family: Count) -> &'static str {
    if family.asking > 0 || family.failed > 0 || failed {
        return assets::ALERT;
    }
    match column {
        Column::NeedsInput if asks => assets::ALERT,
        Column::NeedsInput => assets::CHECK,
        Column::Working => assets::PLAY,
        Column::ReviewReady => assets::EYE,
        Column::IdleDone => assets::CHECK,
    }
}

/// The picture that a card is drawn with at its foot: `foot_glyph`, except that the check is for an agent that finished (S3-12: a card
/// with a check and nothing else was a plain shell). `state` is how the agent that the card tells of stands. One that has said nothing (no
/// turn behind it) has a dash, the picture of nothing yet, where it would have had the check, and one that is at work has the play of the
/// tray of what is at work, also in the first tray where a pane that rang puts it with the others that want a look.
fn foot_picture(column: Column, asks: bool, failed: bool, state: Option<rail::Look>, family: Count) -> &'static str {
    match (foot_glyph(column, asks, failed, family), state) {
        (assets::CHECK, Some(rail::Look::Idle)) => assets::MINUS,
        (assets::CHECK, Some(rail::Look::Working)) => assets::PLAY,
        (glyph, _) => glyph,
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

/// The name of a picture at the foot of a card, for a script (`describe`).
fn foot_glyph_name(glyph: &str) -> &'static str {
    match glyph {
        assets::ALERT => "alert",
        assets::CHECK => "check",
        assets::PLAY => "play",
        assets::EYE => "eye",
        assets::MINUS => "dash",
        _ => "other",
    }
}

// ---- how the trays stand -------------------------------------------------------------------------------------------------

/// Where a card lay at rest in the last frame: its tray, and its corner in the window.
type Spot = (usize, f32, f32);

/// A card on its way to the place it was given: how far it was from there when it began, and when.
#[derive(Clone, Copy, Debug)]
struct Flight {
    dx: f32,
    dy: f32,
    since: Instant,
}

/// How far a flight still has to go at `now`: all of it at first, none at the end.
fn flight_at(flight: Option<&Flight>, now: Instant) -> (f32, f32) {
    let Some(flight) = flight else { return (0.0, 0.0) };
    let done = now.saturating_duration_since(flight.since).as_secs_f32() / FLY.as_secs_f32();
    if done >= 1.0 {
        return (0.0, 0.0);
    }
    let left = 1.0 - widgets::settle(done);
    (flight.dx * left, flight.dy * left)
}

/// What the trays remember between frames: which card the pointer is on, how far each is grown, and the flights. All of it is
/// in cells, since a frame is drawn from `&self`.
#[derive(Default)]
pub(super) struct Inbox {
    pointed: Cell<Option<u64>>,
    /// The keys have moved the cursor, which is what grows its card where the pointer is on none.
    pub(super) keyed: Cell<bool>,
    /// How far each lane of the Board is scrolled: each scrolls by itself, so each has its own handle.
    pub(super) lanes: [ScrollHandle; LANES],
    grown: RefCell<HashMap<u64, Tween>>,
    placed: RefCell<HashMap<u64, Spot>>,
    flying: RefCell<HashMap<u64, Flight>>,
    /// Which form of the line over the trays the last frame drew, and in what room (`fit::Forms`), for `describe` and for a test.
    pub(super) hint: Rc<RefCell<fit::Shown>>,
}

impl Inbox {
    /// The pointer came onto the card of tab `id`, or left it.
    fn point(&self, id: u64, on: bool) {
        if on {
            self.pointed.set(Some(id));
        } else if self.pointed.get() == Some(id) {
            self.pointed.set(None);
        }
    }

    /// The card that is grown: the pointer's, else the one the keys are on once they have moved it.
    fn open_card(&self, cursor: Option<u64>) -> Option<u64> {
        motion::grown_card(None, self.pointed.get(), cursor.filter(|_| self.keyed.get()))
    }

    /// How much of its growth the card of tab `id` has made at `now`, going to `goal` (1 grown, 0 at rest).
    fn grow(&self, id: u64, goal: f32, over: Duration, now: Instant) -> f32 {
        let mut grown = self.grown.borrow_mut();
        let tween = grown.entry(id).or_insert_with(|| Tween::at(0.0, now));
        tween.go(goal, over, now);
        tween.value(now)
    }

    /// Takes the places the cards have this frame, and sends a card from where it was to where it is now when those are not the
    /// same: it is a card that changed its tray, or one that a card above it left or joined. Where motion is not wanted nothing
    /// flies. What is gone is forgotten.
    fn settle(&self, spots: &[(u64, usize, f32, f32)], on: bool, now: Instant) {
        let mut placed = self.placed.borrow_mut();
        let mut flying = self.flying.borrow_mut();
        for &(id, tray, x, y) in spots {
            if let Some(&(was, wx, wy)) = placed.get(&id)
                && on
                && (was != tray || (wx - x).abs() > 0.5 || (wy - y).abs() > 0.5)
            {
                let (rx, ry) = flight_at(flying.get(&id), now);
                flying.insert(id, Flight { dx: wx - x + rx, dy: wy - y + ry, since: now });
            }
            placed.insert(id, (tray, x, y));
        }
        placed.retain(|id, _| spots.iter().any(|spot| spot.0 == *id));
        flying.retain(|id, flight| placed.contains_key(id) && now.saturating_duration_since(flight.since) < FLY);
        self.grown.borrow_mut().retain(|id, _| placed.contains_key(id));
    }

    /// How far the card of tab `id` still has to fly to its place.
    fn flight(&self, id: u64, now: Instant) -> (f32, f32) {
        flight_at(self.flying.borrow().get(&id), now)
    }

    /// Whether something is still on its way, and so wants another frame: nothing else asks for one.
    pub(super) fn moving(&self, now: Instant) -> bool {
        self.grown.borrow().values().any(|tween| tween.moving(now))
            || self.flying.borrow().values().any(|flight| now.saturating_duration_since(flight.since) < FLY)
    }
}

// ---- what a card says ------------------------------------------------------------------------------------------------------

/// How a card stands in a family (`Laid`): by itself, as the head of the tabs it began, or under its head.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Kin {
    Alone,
    /// The head of a family, or a manager, says how the panes it began stand, as the feed of a manager counts them (`2 working, 1 needs
    /// you`), in the place of its foot, which says how long it has been in its own state; and its foot's picture is the alert when any
    /// of them asks or failed.
    Head(Count),
    /// Under the card of the head that began it: smaller, and it says how it stands itself.
    Kid,
}

/// What a card or a row says, worked out once for a frame from what the window knows of the tab.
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
    /// The name of the head that began this tab, where it is another tab: a row of the List says `under <name>` beside its own, since the List
    /// does not keep a family together and a child may stand far from its head.
    under: Option<String>,
    /// How its own agent stands, in the one set of words of every list of agents, for a card that stands with its family (`card_word`): its
    /// tray is its family's most urgent member's, and only this tells the card's own state. None for a card that is in the tray of its own.
    word: Option<String>,
    /// The card says a remark in place of the state's word (`card_remark`: `Same file as NAME`, or `Quiet 15 min`): its foot and its word take the
    /// ink of a state word.
    quiet: bool,
    /// The last steps of the agent, each with how long ago; none is the agent said nothing that is kept.
    steps: Vec<(String, String)>,
    /// What the agent is, for the line a grown card has under its rule.
    agent: Option<String>,
    /// What its Thread runs on, in the agent's own words, where the Thread knows it: said after the agent's name on that line (`model_line`).
    how: Option<String>,
    asks: bool,
    /// It stopped with an error.
    failed: bool,
    /// How the agent that the card tells of stands: what asks, failed or works, else its own look at rest (`Done`, or `Idle` when it has said
    /// nothing and there is no turn behind it). None for a card with no agent in it. The foot's words and picture say it.
    state: Option<rail::Look>,
    reading: Option<Act>,
    /// How the panes under the card stand, when it is the head of a family: the picture at its foot says it (`foot_glyph`).
    family: Count,
    /// What the family cost, when the card is the head of one: the sum at the right end of its foot (`card_cost`).
    cost: crate::family::Cost,
    /// The pane whose agent the card tells of, when it is one: what its offers are pressed in.
    pane: Option<PaneId>,
    /// What the agent asks, when it does: the command or the file, and the offers.
    asked: Option<Asked>,
    /// What its turn counted: the foot says it at its right.
    counts: Option<Counts>,
    /// What an agent that finished said last, in its own lines, for the open card to say whole; none for any other card, and none where it
    /// is only what the card says already.
    outcome: Vec<String>,
    /// The helpers of the Manager that are over, when this is the last card of its family: the block that stands under the card.
    closed: Option<closed::Block>,
    /// The Computer that the tab runs on, when it is not this Mac: its name, quiet, at the foot of a card and in the line of a row (`t4`,
    /// `build97_p3_threads_browser_computers`; `card_host`). None for a tab of this Mac.
    host: Option<String>,
}

/// The line that a grown card has under its rule: what the agent is and, after it, what its Thread runs on where the Thread knows it (`Claude Code \u{b7} Sonnet 5.5
/// \u{b7} high`); `Shell` for a card that has no agent. Nothing is made up: an agent in a terminal says no model.
pub(super) fn model_line(agent: Option<&str>, how: Option<&str>) -> String {
    match (agent, how.map(str::trim).filter(|how| !how.is_empty())) {
        (Some(agent), Some(how)) => format!("{agent} \u{b7} {how}"),
        (Some(agent), None) => agent.to_string(),
        (None, _) => "Shell".to_string(),
    }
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

/// What a card of the grid says of a tab's name and folder, with the Computer after them in the same quiet words when the tab is not on this Mac
/// (`Workspace::card_host`): `folder · devbox`, or `devbox` alone for a tab with no folder.
pub(super) fn host_label(label: (String, Option<String>), host: Option<String>) -> (String, Option<String>) {
    match host {
        Some(host) => (label.0, Some(match label.1 {
            Some(folder) => format!("{folder} \u{b7} {host}"),
            None => host,
        })),
        None => label,
    }
}

impl Workspace {
    /// The Computer this window is of, for the quiet word on each card and row of a tab that is not on this Mac: none in a window of this Mac.
    pub(in crate::workspace) fn card_host(&self) -> Option<String> {
        self.machine.as_deref().map(str::trim).filter(|name| !name.is_empty()).map(str::to_string)
    }

    /// How the card of the tab at `ix` stands in its family: under the head that began it, as the head of the tabs it began or as a
    /// manager (with what it says of what it began, which for a manager that began nothing is that nothing runs), or by itself.
    fn card_kin(&self, ix: usize, laid: &Laid, agents: &[rail::Agent]) -> Kin {
        if laid.under[ix].is_some() {
            return Kin::Kid;
        }
        let panes = self.float.panes(&self.tabs[ix]);
        if laid.kids[ix].is_empty() && !panes.iter().any(|&pane| self.session.is_manager(pane)) {
            return Kin::Alone;
        }
        Kin::Head(self.family_count(&panes, agents))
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
    /// card under its head, and the head of a family that has cards under it, since the tray of those is the family's and not their own.
    /// Any other card is in the tray of its own state, which says it.
    fn card_word(&self, ix: usize, kin: &Kin, laid: &Laid, stand: &Stand, agents: &[rail::Agent]) -> Option<String> {
        let with_family = match kin {
            Kin::Kid => true,
            Kin::Head(_) => !laid.kids[ix].is_empty(),
            Kin::Alone => false,
        };
        with_family.then(|| match self.card_remark(ix, stand, agents) {
            Some(remark) => remark.words(),
            None => steps::state_word(stand.look, self.card_rest(ix, stand, agents)).to_string(),
        })
    }

    /// What the card of the tab at `ix` says in place of the state's word, when there is something to say: a helper whose Worktree changed the
    /// same file as another helper's (`Same file as NAME`: a person can act on it) before one that has been quiet for a quarter of an hour. A card
    /// that asks for the person or that failed says its own, and neither.
    fn card_remark(&self, ix: usize, stand: &Stand, agents: &[rail::Agent]) -> Option<Remark> {
        let pane = stand.pane.unwrap_or(self.tabs[ix].focused);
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
        let pane = stand.pane.unwrap_or(self.tabs[ix].focused);
        (stand.look.or(self.card_rest(ix, stand, agents)) == Some(rail::Look::Working)).then(|| self.session.quiet_minutes(pane)).flatten()
    }

    /// How the agent of the pane that a card tells of stands, queue and all, whatever the card says of the tab: what the foot and the
    /// word of the card fall back to when no pane of the tab asks, failed or works (it finished, or has said nothing). None for a card with
    /// no agent in it.
    fn card_rest(&self, ix: usize, stand: &Stand, agents: &[rail::Agent]) -> Option<rail::Look> {
        let pane = stand.pane.unwrap_or(self.tabs[ix].focused);
        self.card_agent(pane, agents).map(|agent| rail::look_by_queue(agent.look, self.queue_view.get(&pane)))
    }

    /// What the card of the tab at `ix` says at the end of its title for how its agent stands, in words for a script (`describe`): the word,
    /// or `-` for a card in the tray of its own state, which says none.
    pub(in crate::workspace) fn word_words(&self, ix: usize, laid: &Laid, agents: &[rail::Agent]) -> String {
        let (kin, stand) = (self.card_kin(ix, laid, agents), self.card_stand(ix, agents));
        self.card_word(ix, &kin, laid, &stand, agents).unwrap_or_else(|| "-".to_string())
    }

    /// What the card of the tab at `ix` says, in the column and with the kin that the layout gave it. `titles` are what the tabs are called
    /// (`tab_titles`: the strip's words), the same for every card and row of a frame.
    #[allow(clippy::too_many_arguments)]
    fn inbox_face(&self, ix: usize, laid: &Laid, agents: &[rail::Agent], titles: &[String], overview: &Overview, many: bool, cx: &gpui_kit::App) -> Face {
        let (column, kin) = (laid.own[ix], self.card_kin(ix, laid, agents));
        let tab = &self.tabs[ix];
        let stand = self.card_stand(ix, agents);
        let glance = self.board_glance(ix, column, &stand, agents, overview, cx);
        let agent = stand.pane.or(Some(tab.focused)).and_then(|pane| self.card_agent(pane, agents));
        let failed = stand.look == Some(rail::Look::Error);
        let state = stand.look.or(self.card_rest(ix, &stand, agents));
        let foot = self.card_foot(ix, column, &kin, &stand, agents);
        let word = self.card_word(ix, &kin, laid, &stand, agents);
        let quiet = self.card_remark(ix, &stand, agents).is_some();
        let family = match &kin {
            Kin::Head(count) => *count,
            Kin::Alone | Kin::Kid => Count::default(),
        };
        let manager = self.float.panes(tab).into_iter().any(|pane| self.session.is_manager(pane));
        let said = self.card_steps(ix, cx);
        let pane = stand.pane.or(Some(tab.focused));
        let strip = titles.get(ix).cloned().unwrap_or_else(|| self.tab_label(ix, cx).0);
        let title = self.card_title_for(ix, &stand, agents, strip, cx);
        let under = laid.under[ix].map(|head| titles.get(head).cloned().unwrap_or_else(|| self.tab_label(head, cx).0));
        let project = if many { self.card_project(ix, cx).filter(|name| *name != title) } else { None };
        let asked = if stand.asks { pane.and_then(|pane| self.card_ask_of(pane, agents, cx)) } else { None };
        let counts = agent.and_then(|agent| rail::doing_of(&agent.key)).and_then(|(doing, _)| Counts::of(&doing.tally));
        let outcome = match agent {
            Some(agent) if state == Some(rail::Look::Done) => {
                let lines = agent.last_reply_lines();
                if lines.join(" ") == glance.said { Vec::new() } else { lines }
            }
            _ => Vec::new(),
        };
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
            under,
            word,
            quiet,
            steps: said,
            agent: agent.map(|agent| agent.name.clone()),
            how: agent.and_then(|agent| agent.how.clone()),
            asks: stand.asks,
            failed,
            state,
            reading: overview.board.reading(tab.id),
            family,
            pane,
            asked,
            counts,
            outcome,
            closed: self.closed_block(ix, laid),
            host: self.card_host(),
        }
    }

    /// The last steps of the agent of the tab at `ix`, each with how long ago; where it has said none that are kept, the first sentence of
    /// what it said last. The open card lists them, and its height counts them: one place says how many there are.
    pub(super) fn card_steps(&self, ix: usize, cx: &gpui_kit::App) -> Vec<(String, String)> {
        let now = Instant::now();
        let mut said: Vec<(String, String)> = self
            .tab_steps(ix)
            .into_iter()
            .map(|(when, text)| (crate::elapsed::ago(steps::seconds_since(now, when)), text))
            .collect();
        // Which file it shares with another helper's Worktree, first: the card's word says who, and this says what (`Remark::SameFile`).
        if let Some(same) = self.session.same_file(self.tabs[ix].focused) {
            said.insert(0, (String::new(), steps::same_file_detail(&same.path)));
        }
        if said.is_empty()
            && let Some(last) = self.tab_facts(ix, cx).last
        {
            said.push((String::new(), widgets::tip_words(&last.text, 80)));
        }
        said
    }

    /// The pane of the tab at `ix` whose agent's last run failed, whether or not the person has seen it (the pane in front first): the
    /// agent says how it ended until it runs again, and the cards, the rows and the lanes say it as long.
    pub(super) fn failed_pane(&self, ix: usize, agents: &[rail::Agent]) -> Option<PaneId> {
        let tab = self.tabs.get(ix)?;
        let leaves = self.float.panes(tab);
        std::iter::once(tab.focused).chain(leaves.into_iter().filter(|pane| *pane != tab.focused)).find(|pane| {
            self.card_agent(*pane, agents)
                .is_some_and(|agent| rail::look_by_queue(agent.look, self.queue_view.get(pane)) == rail::Look::Error)
        })
    }

    /// The line of the task that the agent of `pane` is at, in the words that the card of the Board tells it with (`Needs you: <the
    /// question>`, `Failed: <what failed>`, what it does, what it said last), made the way the card makes them: a lane of the Timeline
    /// says this where the row of the List says `Face::told`, for the one agent. None when it has said nothing that is its own.
    pub(super) fn pane_told(&self, pane: PaneId, agents: &[rail::Agent], overview: &Overview, cx: &gpui_kit::App) -> Option<String> {
        let ix = self.tabs.iter().position(|tab| self.float.holds(tab, pane))?;
        let look = rail::look_by_queue(self.card_agent(pane, agents)?.look, self.queue_view.get(&pane));
        // The tray its look puts a card in (what asks or failed, what works, the rest): it only decides which of the words come first.
        let column = match look {
            rail::Look::Waiting | rail::Look::Error => Column::NeedsInput,
            rail::Look::Working => Column::Working,
            rail::Look::Done | rail::Look::Idle => Column::IdleDone,
        };
        let stands = matches!(look, rail::Look::Waiting | rail::Look::Error | rail::Look::Working);
        let stand = Stand { disc: None, chip: None, look: stands.then_some(look), pane: Some(pane), asks: look == rail::Look::Waiting, ended: false };
        self.board_glance(ix, column, &stand, agents, overview, cx).told
    }

    /// What the foot of the card of the tab at `ix` says beside its picture: how long its agent has been as it is, except for the head of
    /// a family, which counts the tabs it began where the others say how long they have been so.
    fn card_foot(&self, ix: usize, column: Column, kin: &Kin, stand: &Stand, agents: &[rail::Agent]) -> String {
        if let Kin::Head(count) = kin {
            return count.words();
        }
        if let Some(remark) = self.card_remark(ix, stand, agents) {
            return remark.words();
        }
        let agent = stand.pane.or(Some(self.tabs[ix].focused)).and_then(|pane| self.card_agent(pane, agents));
        // What the agent says when nothing in the tab asks, failed or works decides between `Done` and `Idle`: an agent that has said
        // nothing has finished nothing.
        steps::foot_words(column, stand.look.or(self.card_rest(ix, stand, agents)), agent.map(|agent| agent.for_secs))
            .or_else(|| quiet_foot(column).map(str::to_string))
            .unwrap_or_default()
    }

    /// The foot of the card of the tab at `ix`, in words for a script (`describe`): the picture it has (`alert`, `check`, `play`, `eye`)
    /// and what it says beside it, and the sum of what its family cost after them when it has one (`| cost $1.20`).
    pub(in crate::workspace) fn foot_words(&self, ix: usize, laid: &Laid, agents: &[rail::Agent], cx: &gpui_kit::App) -> String {
        let (column, kin) = (laid.own[ix], self.card_kin(ix, laid, agents));
        let stand = self.card_stand(ix, agents);
        let family = match &kin {
            Kin::Head(count) => *count,
            Kin::Alone | Kin::Kid => Count::default(),
        };
        let state = stand.look.or(self.card_rest(ix, &stand, agents));
        let glyph = foot_picture(column, stand.asks, stand.look == Some(rail::Look::Error), state, family);
        let cost = self.card_cost(ix, &kin, agents, cx).words().map(|words| format!(" | cost {words}")).unwrap_or_default();
        format!("{} | {}{cost}", foot_glyph_name(glyph), self.card_foot(ix, column, &kin, &stand, agents))
    }

    /// What the foot of the card of the tab at `ix` is set in, in words for a script (`describe`): `asks` and the colour that is drawn for
    /// a card that asks for the person, `failed` and its red for a card of the Board whose run stopped (`board`: a row of the List has the
    /// quiet words for it), `quiet` and its colour for any other, as they come out on the card (the dim text is a text colour with some of
    /// itself let through, so it is laid on the card's tone first).
    pub(in crate::workspace) fn foot_ink_words(&self, ix: usize, agents: &[rail::Agent], board: bool) -> String {
        let stand = self.card_stand(ix, agents);
        let failed = board && stand.look == Some(rail::Look::Error);
        let ink = FootInk::of_card(stand.asks, failed, self.card_remark(ix, &stand, agents).is_some());
        format!("{} {}", ink.word(), hex_of(over(ink.colour(&self.theme), design::fill(&self.theme, Tone::Raised))))
    }

    /// The project the tab at `ix` belongs to, by name: the folder it is grouped under (a task is in the project it was made from, not
    /// in the folder of its copy), else the folder its shell is in. A tab that is in no folder has none.
    fn card_project(&self, ix: usize, cx: &gpui_kit::App) -> Option<String> {
        let tab = self.tabs.get(ix)?;
        self.tab_group(tab)
            .and_then(|root| root.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .or_else(|| self.tab_label(ix, cx).1)
    }

    /// A button of a grown card or of a row: the one that is the thing to do is the primary, except Stop, which ends the work and is not the
    /// next step of it: it is a quiet button (the faint box of the Board) with its word in the colour of what cannot be undone (`foot_kind`).
    /// A button that waits says so in its `reading` words and is dimmed.
    fn inbox_button(&self, ix: usize, act: Act, primary: bool, busy: bool, short: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let stop = act == Act::Stop;
        let button = widgets::button((act.slug(), ix), act.said(busy, short), foot_kind(act, primary), theme)
        .when(stop, |button| button.text_color(theme.danger))
        .when(busy, |button| button.opacity(0.5))
        // The library's button is a stop of the Tab key; this gives it a name, for the step `keyboard` and `controls::stop_here`, the day a walk
        // reaches the cards of the Board (it reaches none today, Open as little as Stop: `board_stop_gui.sh` writes the walk down).
        .key_context(crate::controls::stop_context(format!("{}-{ix}", act.slug())))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.board_do(act, ix, window, cx);
        }));
        probe::named(button, move || format!("{}-{ix}", act.slug())).into_any_element()
    }

    /// The buttons a card or a row offers: the quiet one, then the one to do. `short` is a row too narrow for the longer word of a button
    /// that waits (`Act::said`).
    fn inbox_buttons(&self, face: &Face, short: bool, cx: &mut Context<Self>) -> Div {
        let offer = face.glance.offer;
        let quiet = offer.quiet.map(|act| self.inbox_button(face.ix, act, false, face.reading == Some(act), short, cx));
        let main = offer.main.map(|act| self.inbox_button(face.ix, act, true, face.reading == Some(act), short, cx));
        // The foot of a card: its actions at the bottom right, the main one last, `GAP` apart (`anatomy::foot`).
        anatomy::foot(quiet.into_iter().chain(main)).flex_none()
    }

    /// The click on a card or a row, the middle click, and the pointer coming and going: how the two of them are reached.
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

    /// One card of a tray, `grown` of the way open, `fly` from where it is to where it was.
    fn inbox_card(&self, face: Face, grown: f32, fly: (f32, f32), inner_w: f32, overview: &Overview, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Face { ix, id, column, .. } = face;
        let picked = overview.cursor == ix && !overview.on_a_button.get();
        let kid = face.kin == Kin::Kid;
        let ink = FootInk::of_card(face.asks, face.failed, face.quiet).colour(&theme);
        // The picture beside the words keeps what the state says: only the WORDS of a quiet helper take the amber of text.
        let picture_ink = FootInk::of_card(face.asks, face.failed, false).colour(&theme);
        // How high it is, from the one place that says it: a card that asks with something to press is open at rest, with its decision in
        // it, and any other grows from closed to open as the pointer or the keys come to it.
        let (height, decides) = {
            let build = face.build(inner_w);
            (build.at(grown), build.open_at_rest())
        };
        let opened = grown > 0.0 || decides;
        let noted = face.glance.noted;
        // What the card says of its agent is the row's (`Face::row`): the sentence under the title comes from it, as the family bar's rows say theirs.
        let row = face.row();
        // A card that asks with offers has them as its buttons, in the open part; any other has the buttons of its own state.
        let buttons = (grown > 0.0 && !decides).then(|| self.inbox_buttons(&face, false, cx));
        let counts = card_counts(face.counts, column, face.glance.delta);
        let title = div()
            .h(px(TITLE_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::SM))
            // A card under a head says it was begun, with the branch the tabs and the rows of the Sessions panel have for it.
            .when(kid, |row| row.child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_faint)))
            .children(face.tile)
            .child(
                div()
                    .flex_1()
                    .min_w(px(TITLE_LEAST))
                    .truncate()
                    .text_size(px(if kid { 12.0 } else { 14.0 }))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(SharedString::from(face.title)),
            )
            .when(face.manager, |row| row.child(glyph(assets::CROWN, controls::ICON_SMALL, theme.text_faint)))
            // A card that stands with its family says how it stands itself at the end of its title, in the words of every list of agents: its
            // tray is the family's most urgent member's and not its own, and a kid has no foot to say it in.
            .children(face.word.map(|word| div().min_w_0().truncate().text_size(px(11.0)).text_color(ink).child(word)))
            .when(face.asks, |row| row.child(widgets::dot(ink, 6.0)));
        let summary = div()
            .h(px(if kid { KID_SUMMARY_H } else { SUMMARY_H }))
            .flex_none()
            .text_size(px(if kid { 11.5 } else { 13.0 }))
            .line_height(px(if kid { 16.0 } else { 18.0 }))
            .text_color(if noted { theme.warn } else { theme.text_dim })
            .line_clamp(if kid { 1 } else { 2 })
            .text_ellipsis()
            .child(SharedString::from(row.says.clone().unwrap_or_default()));
        let foot = div()
            .h(px(FOOT_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(12.0))
            // The project and the counts are quiet beside the picture and the words, which are the card's state and take its ink.
            .text_color(theme.text_faint)
            .child(glyph(foot_picture(column, face.asks, face.failed, face.state, face.family), controls::ICON_SMALL, picture_ink))
            .child(div().min_w_0().truncate().text_color(ink).child(SharedString::from(face.foot.clone())))
            .child(div().flex_1())
            .children(face.project.clone().map(|name| div().max_w(px(96.0)).flex_shrink(2.0).truncate().child(SharedString::from(name))))
            // The Computer that the tab runs on, in the same quiet words as the project and after it (`card_host`): a tab of this Mac says none.
            .children(face.host.clone().map(|name| {
                probe::named(div().max_w(px(96.0)).flex_shrink(2.0).truncate().child(SharedString::from(name)), move || format!("overview-host-{ix}"))
            }))
            .children(counts.map(|counts| div().flex_none().child(SharedString::from(counts))))
            .children(self.cost_chip(&face.cost, ix));

        let more = opened.then(|| {
            let ask = face.asked.as_ref().filter(|asked| asked.decides()).map(|asked| self.ask_block(ix, face.pane, asked, inner_w, cx));
            // What a finished agent concluded: its last lines as one run of words, cut to three lines.
            let outcome = (!face.outcome.is_empty()).then(|| {
                div()
                    .flex_none()
                    .mt(px(design::SM))
                    .h(px(OUTCOME_H))
                    .text_size(px(12.0))
                    .line_height(px(OUTCOME_LINE_H))
                    .text_color(theme.text_dim)
                    .line_clamp(OUTCOME_LINES)
                    .text_ellipsis()
                    .child(SharedString::from(face.outcome.join(" ")))
            });
            let steps_list = (!face.steps.is_empty()).then(|| {
                let line = design::line(&theme, Tone::Raised);
                div()
                    .relative()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .mt(px(design::SM))
                    .pl(px(design::MD))
                    // The thin line the steps hang on.
                    .child(div().absolute().left(px(2.0)).top(px(4.0)).bottom(px(4.0)).w(px(1.0)).bg(line))
                    .children(face.steps.iter().map(|(ago, text)| {
                        div()
                            .h(px(STEP_H))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(design::SM))
                            .relative()
                            .child(div().absolute().left(px(-design::MD + 0.5)).size(px(4.0)).rounded_full().bg(theme.text_faint))
                            .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(text.clone())))
                            .child(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(ago.clone())))
                    }))
            });
            div()
                .flex_none()
                .flex()
                .flex_col()
                // No line stands across the open part: the card's parts are told apart by the air between them, as in every card of the calm way.
                .child(div().h(px(OPEN_TOP)).flex_none())
                .child(
                    div()
                        .h(px(MODEL_H))
                        .flex_none()
                        .text_size(px(11.5))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(model_line(face.agent.as_deref(), face.how.as_deref()))),
                )
                .children(steps_list)
                .children(outcome)
                .children(ask)
                .children((!decides).then(|| div().h(px(design::MD)).flex_none()))
                .children(buttons)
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
            .rounded(px(CARD_CORNER))
            .tone(&theme, Tone::Raised)
            .edge(&theme, Tone::Raised)
            .hover_tone(&theme, Tone::Raised)
            .when(picked && overview.inbox.keyed.get(), |card| card.selected_tone(&theme, Tone::Raised))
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
        // The helpers of the Manager that are over stand under the last card of its family, and fly with it.
        let card = match face.closed.as_ref() {
            Some(block) => div().w_full().flex_none().flex().flex_col().child(card).child(self.closed_element(block, cx)).into_any_element(),
            None => card,
        };
        if fly == (0.0, 0.0) {
            return card;
        }
        // Deferred, so that a card flying over the trays beside its own is drawn over them and not under: a tray drawn after it would
        // otherwise hide it until it had come home.
        gpui_kit::deferred(div().w_full().flex_none().relative().left(px(fly.0)).top(px(fly.1)).child(card)).with_priority(1).into_any_element()
    }

    /// The Board and the List: what goes in the scroll area of the overview, and for the Board the four heads of its columns, which are
    /// drawn over that area and do not scroll with it (`board_heads`).
    pub(super) fn render_inbox(
        &self,
        viewport: (f32, f32),
        overview: &Overview,
        agents: &[rail::Agent],
        cx: &mut Context<Self>,
    ) -> (Option<gpui_kit::AnyElement>, gpui_kit::AnyElement) {
        let laid = self.board_layout(agents, cx);
        let titles = self.tab_titles(agents, cx);
        let now = Instant::now();
        let on = widgets::moves();
        let many = {
            let mut names: Vec<String> = (0..self.tabs.len()).filter(|&ix| laid.shows(ix)).filter_map(|ix| self.card_project(ix, cx)).collect();
            names.sort();
            names.dedup();
            names.len() > 1
        };
        let open = overview.inbox.open_card(self.tabs.get(overview.cursor).map(|tab| tab.id));
        if overview.mode == ViewMode::List {
            overview.inbox.settle(&[], on, now);
            return (None, self.render_list(viewport, &laid, open, overview, agents, &titles, many, cx));
        }
        let (tray_w, row_w, left) = board_row(viewport.0);
        let lanes = lanes_of(&laid.by_col);
        // What a lane's well is high at most: what is under the heads in the room of the window, so that the page never scrolls up and
        // down and each lane scrolls by itself.
        let cap = lane_cap(viewport.1 - self.bar_height());
        let heights = self.lane_heights(&lanes, &laid, agents, tray_w, cx);
        // Where each card lies at rest in its lane (the lane's own scroll does not move it), for the cards that change place to fly from
        // where they were.
        let mut spots: Vec<(u64, usize, f32, f32)> = Vec::new();
        for (slot, members) in lanes.iter().enumerate() {
            let mut y = CARD_GAP_Y;
            for (at, &ix) in members.iter().enumerate() {
                let kid = laid.under[ix].is_some();
                let x = left + slot as f32 * (tray_w + TRAY_GAP) + TRAY_PAD + if kid { KID_INDENT } else { 0.0 };
                spots.push((self.tabs[ix].id, slot, x, y));
                y += heights[slot][at] + CARD_GAP_Y;
            }
        }
        overview.inbox.settle(&spots, on, now);
        let mut drawn = 0;
        let wells: Vec<gpui_kit::AnyElement> = lanes
            .iter()
            .enumerate()
            .map(|(slot, members)| {
                let column = lane_column(slot);
                let heights = &heights[slot];
                let content_h = lane_content_h(heights);
                let handle = &overview.inbox.lanes[slot];
                // How far down the lane is, never past its end: a card that is open makes the lane longer than its cards at rest, and the
                // handle knows how long the last frame laid it out.
                let most = (content_h - cap).max(crate::scale::design(f32::from(handle.max_offset().y))).max(0.0);
                let view_top = (-crate::scale::design(f32::from(handle.offset().y))).clamp(0.0, most);
                let (mut first, mut last, mut before, mut after) = slice_spans(heights, CARD_GAP_Y, CARD_GAP_Y, view_top, cap);
                for (at, &ix) in members.iter().enumerate() {
                    let id = self.tabs[ix].id;
                    if open == Some(id) || overview.inbox.flight(id, now) != (0.0, 0.0) {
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
                    let grown = overview.inbox.grow(id, if open == Some(id) { 1.0 } else { 0.0 }, motion::takes(on, GROW), now);
                    let inner_w = card_inner_w(tray_w, face.kin == Kin::Kid);
                    cards.push(self.inbox_card(face, grown, overview.inbox.flight(id, now), inner_w, overview, cx));
                }
                if after > 0.0 {
                    cards.push(div().w_full().h(px(after)).flex_none().into_any_element());
                }
                // A lane with no card says so in one quiet line, in the words of an empty tray that the List says too.
                if members.is_empty() {
                    cards.push(
                        div()
                            .h(px(EMPTY_LINE_H))
                            .flex_none()
                            .px(px(design::SM))
                            .text_size(px(12.0))
                            .text_color(self.theme.text_faint)
                            .child(empty_line(column))
                            .into_any_element(),
                    );
                }
                let content = div().w_full().flex().flex_col().gap(px(CARD_GAP_Y)).px(px(TRAY_PAD)).pt(px(CARD_GAP_Y)).pb(px(TRAY_PAD)).children(cards);
                // The lane scrolls by itself: its well is as high as its cards (a card that opens makes it higher), or the room the window has,
                // and what is more is reached by the wheel over it, with a bar at its edge. Its head is over it, in a line of its own that
                // does not scroll (`board_heads`).
                let scroller = div().id(("overview-lane", slot)).w_full().max_h(px(cap)).overflow_y_scroll().track_scroll(handle).child(content);
                let well = div()
                    .id(column.probe_name())
                    .relative()
                    .w(px(tray_w))
                    .flex_none()
                    .rounded_b(px(TRAY_CORNER))
                    .tone(&self.theme, Tone::Sunken)
                    .edge(&self.theme, Tone::Sunken)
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
                let head = div()
                    .id(column.head_name())
                    .w(px(tray_w))
                    .h(px(TRAY_HEAD_H))
                    .flex_none()
                    .px(px(TRAY_PAD))
                    .pt(px(TRAY_PAD))
                    .rounded_t(px(TRAY_CORNER))
                    .tone(&theme, Tone::Sunken)
                    .child(self.tray_heading(column, number, cards));
                probe::named(head, move || column.head_name().to_string()).into_any_element()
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
    /// over its tray (`board_heads`) and the List puts it over its rows, so that both say it in one way.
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

    /// The line over the trays: "New task", what waits for the person in a few words, and how the tabs are told, in a window `width` wide.
    /// What waits is said in the first of its forms that the room between the button and the switch is wide enough for, and it is not said
    /// where that room is not wide enough for the last of them (`Alerts::forms`, `fit::Forms`): a hint that is cut to "Nothing waits for..."
    /// says less than none.
    pub(super) fn inbox_header(&self, width: f32, agents: &[rail::Agent], modes: Div, inbox: &Inbox, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let forms = self.board_alerts(agents, cx).forms();
        let new_task = widgets::button("overview-new-task", "New task", widgets::Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.board_new_task(window, cx);
        }));
        let hint = div().flex_1().min_w_0().flex().items_center().child(fit::Forms::new(&forms, 12.5, gpui_kit::FontWeight::NORMAL, theme.text_dim, inbox.hint.clone()));
        head_line(
            width,
            div()
                .gap(px(design::MD))
                .child(probe::named(new_task, || "overview-new-task".to_string()))
                .child(probe::named(hint, || "overview-hint".to_string()))
                .child(modes),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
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
    fn a_card_at_rest_has_the_room_its_lines_need_and_a_grown_one_has_more_for_each_thing_it_says() {
        // three lanes (build6_board_lanes): the title is 22 (14 points), the words 36 (13 on 18, two lines) and the foot 18: 112, not 104.
        assert_eq!(REST_H, 12.0 + 22.0 + 4.0 + 36.0 + 8.0 + 18.0 + 12.0);
        let bare = grown_room(0, false);
        let with_steps = grown_room(3, false);
        let with_buttons = grown_room(0, true);
        assert_eq!(with_steps - bare, design::SM + 3.0 * STEP_H);
        assert_eq!(with_buttons - bare, design::MD + BUTTONS_H);
        assert!(grown_room(4, true) > grown_room(1, true));
    }

    #[test]
    fn a_card_under_a_head_is_smaller_than_a_card_of_its_own_and_stands_in_a_step_with_no_foot() {
        // The kid has the title (where its state is said), one line of words and no foot: 62 against 112 (three lanes, build6_board_lanes:
        // the title line is 22, as the card's is, and it was 60 against 104).
        assert_eq!(KID_REST_H, 10.0 + 22.0 + 4.0 + 16.0 + 10.0);
        assert_eq!(REST_H - KID_REST_H, 50.0);
    }

    #[test]
    fn the_first_column_has_the_alert_only_for_what_asks_or_failed() {
        let none = Count::default();
        assert_eq!(foot_glyph(Column::NeedsInput, true, false, none), assets::ALERT);
        assert_eq!(foot_glyph(Column::NeedsInput, false, true, none), assets::ALERT);
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, none), assets::CHECK, "an agent that ended unseen is done, not in trouble");
        assert_eq!(foot_glyph(Column::Working, false, false, none), assets::PLAY);
        assert_eq!(foot_glyph(Column::ReviewReady, false, false, none), assets::EYE);
        assert_eq!(foot_glyph(Column::IdleDone, false, false, none), assets::CHECK);
    }

    #[test]
    fn a_run_that_failed_has_the_alert_in_every_tray_and_never_the_check_of_what_went_well() {
        let none = Count::default();
        for column in [Column::NeedsInput, Column::ReviewReady, Column::IdleDone] {
            assert_eq!(foot_glyph(column, false, true, none), assets::ALERT, "{}", column.label());
        }
        // What went well keeps its own picture in the trays where the failure was shown the alert.
        assert_eq!(foot_glyph(Column::ReviewReady, false, false, none), assets::EYE);
        assert_eq!(foot_glyph(Column::IdleDone, false, false, none), assets::CHECK);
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
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, family(0, 1, 1, 1)), assets::ALERT);
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, family(0, 1, 0, 0)), assets::ALERT, "one that asks is enough");
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, family(2, 0, 1, 0)), assets::ALERT, "so is one that failed");
        // Nothing asks and nothing failed: the check, as for a card by itself.
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, family(0, 0, 0, 3)), assets::CHECK);
        assert_eq!(foot_glyph(Column::NeedsInput, false, false, family(2, 0, 0, 1)), assets::CHECK, "what works under it is not trouble");
        // A manager that works or is done has the alert as well when its panes ask: its foot says how they stand.
        assert_eq!(foot_glyph(Column::Working, false, false, family(1, 1, 0, 0)), assets::ALERT);
        assert_eq!(foot_glyph(Column::IdleDone, false, false, family(0, 0, 1, 1)), assets::ALERT);
        assert_eq!(foot_glyph(Column::Working, false, false, family(2, 0, 0, 0)), assets::PLAY);
        assert_eq!(foot_glyph(Column::IdleDone, false, false, family(0, 0, 0, 2)), assets::CHECK);
        // A manager that asks itself has it too, with or without a family.
        assert_eq!(foot_glyph(Column::NeedsInput, true, false, family(0, 0, 0, 2)), assets::ALERT);
        assert_eq!(
            [assets::ALERT, assets::CHECK, assets::PLAY, assets::EYE].map(foot_glyph_name),
            ["alert", "check", "play", "eye"],
            "a script is told which one"
        );
    }

    #[test]
    fn the_corner_of_a_card_on_the_board_is_one_step_inside_the_corner_of_its_tray_on_the_ladder_of_corners() {
        let ladder = [design::R_SMALL, design::R_CONTROL, design::R_PANEL];
        let rung = |corner: f32| ladder.iter().position(|rung| *rung == corner).unwrap_or_else(|| panic!("{corner} is not a rung of the ladder {ladder:?}"));
        assert_eq!(rung(TRAY_CORNER), rung(CARD_CORNER) + 1, "the card's corner {CARD_CORNER} is one step inside the tray's {TRAY_CORNER}");
        assert_eq!((TRAY_CORNER, CARD_CORNER), (design::R_PANEL, design::R_CONTROL));
        // A row of the List, which stands on the window and in no tray, is the same corner as a card of the Board and a card of the Grid:
        // the one card of the overview is the same card in every way of telling the tabs.
        assert_eq!(CARD_CORNER, design::R_CONTROL, "a row of the List has the corner of a control");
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
    fn the_amber_of_a_foot_is_the_amber_of_the_tabs_where_it_reads_and_deeper_with_its_hue_and_strength_where_it_does_not() {
        use crate::theme::schemes;
        // Cursio Dark: the dots of the tabs and the foot of the card that asks are one colour.
        let dark = Theme::from_scheme(schemes::default_for(Appearance::Dark));
        assert_eq!(FootInk::Asks.colour(&dark), Hsla { a: 1.0, ..dark.waiting });
        // Cursio Light: its amber is a mark (1.9 to 1 on its lit rows), so the words are a deeper orange of the same hue and strength.
        let light = Theme::from_scheme(schemes::default_for(Appearance::Light));
        let ink = FootInk::Asks.colour(&light);
        assert!(contrast(light.waiting, design::selected(&light, Tone::Ground)) < READABLE, "the amber of the tabs is a mark and does not read as words");
        assert!(ink.l < light.waiting.l, "deeper on a light ground: {} against {}", ink.l, light.waiting.l);
        // The same in every scheme: the hue and the strength of the app's amber, and only its lightness moved.
        for theme in every_theme() {
            let ink = FootInk::Asks.colour(&theme);
            assert!((ink.h - theme.waiting.h).abs() < 1e-4 && (ink.s - theme.waiting.s).abs() < 1e-4, "{}: {ink:?} is not {:?} made lighter or deeper", theme.scheme, theme.waiting);
            assert_eq!(ink.a, 1.0, "{}: words are solid", theme.scheme);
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
    fn a_section_of_the_list_with_nothing_in_it_says_so_in_one_quiet_line() {
        let lines: Vec<&str> = Column::ALL.into_iter().map(empty_line).collect();
        // MENDED to the new fact (build157, item 8): the lane is Working, and its empty line says that no agent is.
        assert_eq!(lines, ["Nothing needs you", "No agent is working", "Nothing to review", "Nothing is done yet"]);
    }

    #[test]
    fn a_card_with_no_time_to_tell_says_waiting_or_running_and_nothing_where_it_is_idle_or_done() {
        assert_eq!(Column::ALL.map(quiet_foot), [Some("waiting"), Some("running"), None, None]);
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

    #[test]
    fn a_card_grows_in_a_hundred_and_sixty_milliseconds_and_at_once_where_motion_is_not_wanted() {
        let start = Instant::now();
        let inbox = Inbox::default();
        assert_eq!(inbox.grow(1, 1.0, GROW, start), 0.0);
        let half = inbox.grow(1, 1.0, GROW, at(start, 80));
        assert!(half > 0.5 && half < 1.0, "{half}");
        assert!(inbox.moving(at(start, 80)));
        assert_eq!(inbox.grow(1, 1.0, GROW, at(start, 160)), 1.0);
        assert!(!inbox.moving(at(start, 160)));
        let still = Inbox::default();
        assert_eq!(still.grow(2, 1.0, motion::takes(false, GROW), start), 1.0);
        assert!(!still.moving(start));
    }

    #[test]
    fn a_card_that_changes_its_tray_flies_from_where_it_was_and_one_that_stays_does_not() {
        let start = Instant::now();
        let inbox = Inbox::default();
        let before = [(1, 0, 20.0, 40.0), (2, 1, 300.0, 40.0)];
        inbox.settle(&before, true, start);
        assert_eq!(inbox.flight(1, start), (0.0, 0.0), "the first frame has nowhere to come from");
        // Card 1 goes to the second tray, below card 2.
        let after = [(2, 1, 300.0, 40.0), (1, 1, 300.0, 160.0)];
        inbox.settle(&after, true, at(start, 1000));
        let (dx, dy) = inbox.flight(1, at(start, 1000));
        assert_eq!((dx, dy), (-280.0, -120.0), "it starts where it was");
        assert_eq!(inbox.flight(2, at(start, 1000)), (0.0, 0.0));
        let (mx, _) = inbox.flight(1, at(start, 1110));
        assert!(mx < 0.0 && mx > -140.0, "ease-out: more than half done at half the time, was {mx}");
        assert!(inbox.moving(at(start, 1110)));
        assert_eq!(inbox.flight(1, at(start, 1000 + 220)), (0.0, 0.0));
    }

    #[test]
    fn nothing_flies_where_motion_is_not_wanted_and_what_is_gone_is_forgotten() {
        let start = Instant::now();
        let inbox = Inbox::default();
        inbox.settle(&[(1, 0, 20.0, 40.0)], false, start);
        inbox.settle(&[(1, 1, 300.0, 40.0)], false, at(start, 10));
        assert_eq!(inbox.flight(1, at(start, 10)), (0.0, 0.0));
        assert!(!inbox.moving(at(start, 10)));
        inbox.grow(1, 1.0, GROW, start);
        inbox.settle(&[], true, at(start, 20));
        assert!(inbox.grown.borrow().is_empty() && inbox.placed.borrow().is_empty());
    }

    #[test]
    fn a_card_that_is_sent_on_again_mid_flight_goes_on_from_where_it_is() {
        let start = Instant::now();
        let inbox = Inbox::default();
        inbox.settle(&[(1, 0, 0.0, 0.0)], true, start);
        inbox.settle(&[(1, 1, 100.0, 0.0)], true, at(start, 100));
        let here = inbox.flight(1, at(start, 210));
        inbox.settle(&[(1, 2, 200.0, 0.0)], true, at(start, 210));
        let (dx, _) = inbox.flight(1, at(start, 210));
        assert!((dx - (here.0 - 100.0)).abs() < 0.01, "it was {} from the second place and the third is 100 further: {dx}", here.0);
    }
}

/// The Board over a real workspace in a window of GPUI's test platform: what is drawn and where, by the names that the scripts know the
/// controls by. The workspace has nothing behind it that could start a program, and its tabs are agents that have said nothing yet (the
/// process poll names one): a plain shell has no card on the Board since S3-12.
#[cfg(all(test, feature = "offscreen"))]
mod window_tests {
    use super::*;
    use crate::wire::pane_info_for_test;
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

    /// The overview, opened in this way of telling the tabs.
    fn open(cx: &mut TestAppContext, (_, handle, workspace): &Opened, mode: ViewMode) {
        handle
            .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_overview_in(mode, window, cx)))
            .expect("the window is open");
    }

    /// The scroll area of the overview, taken `down` points from its top, as the wheel would: the page of every way but the Board, and
    /// the lanes of the Board, which scroll by themselves (three lanes, build6_board_lanes: the page of the Board only goes sideways).
    fn scroll_to(cx: &mut TestAppContext, (_, handle, workspace): &Opened, down: f32) {
        handle
            .update(cx, |_, _, cx| {
                workspace.update(cx, |ws, cx| {
                    let overview = ws.overview.as_ref().expect("the overview is open");
                    let to = gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-down));
                    match overview.mode {
                        ViewMode::Board => overview.inbox.lanes.iter().for_each(|lane| lane.set_offset(to)),
                        _ => overview.scroll.set_offset(to),
                    }
                    cx.notify();
                })
            })
            .expect("the window is open");
    }

    /// How far the scroll area of the overview is taken from its top, in points: the page, or for the Board its last lane (where the
    /// agents that have said nothing are told).
    fn scrolled(cx: &mut TestAppContext, (_, handle, workspace): &Opened) -> f32 {
        handle
            .update(cx, |_, _, cx| {
                workspace.read(cx).overview.as_ref().map_or(0.0, |overview| match overview.mode {
                    ViewMode::Board => -f32::from(overview.inbox.lanes[LANES - 1].offset().y),
                    _ => -f32::from(overview.scroll.offset().y),
                })
            })
            .expect("the window is open")
    }

    /// A way of telling the tabs is picked, as the click on its name does.
    fn pick(cx: &mut TestAppContext, (_, handle, workspace): &Opened, mode: ViewMode) {
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_overview_mode(mode, window, cx))).expect("the window is open");
    }

    /// What the controls of the overview are named, and where each is drawn: its left and top edge, its width and its height.
    fn drawn(cx: &mut TestAppContext, (_, handle, _): &Opened) -> std::collections::BTreeMap<String, [f32; 4]> {
        popover_kit::spots(cx, *handle, "overview-")
    }

    const SWITCH: [&str; 4] = ["overview-board", "overview-list", "overview-grid", "overview-timeline"];

    #[gpui_kit::test]
    fn the_names_of_the_columns_stay_where_they_are_while_only_the_cards_scroll(cx: &mut TestAppContext) {
        // three lanes (build6_board_lanes): the cards scroll in their lane, which has its own scroll, and the heads of the three lanes stay.
        let opened = window_of(cx, 24);
        open(cx, &opened, ViewMode::Board);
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
        open(cx, &opened, ViewMode::Board);
        let boxes = drawn(cx, &opened);
        let heights: Vec<f32> = (0..LANES).map(|lane| boxes[lane_column(lane).probe_name()][3]).collect();
        assert_eq!((heights[0], heights[1]), (EMPTY_LINE_H + CARD_GAP_Y + TRAY_PAD, EMPTY_LINE_H + CARD_GAP_Y + TRAY_PAD), "a lane with no card is the line of its words: {heights:?}");
        assert!(heights[2] > 400.0, "the Done lane holds twenty-four cards, more than the window: it fills the room it has: {heights:?}");
        let (head, lane) = (boxes[Column::IdleDone.head_name()], boxes[Column::IdleDone.probe_name()]);
        assert!((lane[1] - (head[1] + head[3])).abs() < 0.5, "the lane stands right under its head: {head:?} {lane:?}");
        scroll_to(cx, &opened, 500.0);
        let scrolled = drawn(cx, &opened);
        assert_eq!(scrolled[Column::IdleDone.probe_name()], lane, "the lane stays where it is while its cards go by");
        assert_eq!(scrolled[Column::IdleDone.head_name()], head);
    }

    #[gpui_kit::test]
    fn the_switch_of_the_ways_to_tell_the_tabs_stands_in_one_place_in_all_four(cx: &mut TestAppContext) {
        let opened = window_of(cx, 3);
        open(cx, &opened, ViewMode::Board);
        let mut first: Option<Vec<[f32; 4]>> = None;
        for mode in [ViewMode::Board, ViewMode::List, ViewMode::Grid, ViewMode::Timeline] {
            pick(cx, &opened, mode);
            let boxes = drawn(cx, &opened);
            let segments: Vec<[f32; 4]> = SWITCH.iter().map(|name| *boxes.get(*name).unwrap_or_else(|| panic!("{name} in {mode:?}: {:?}", boxes.keys()))).collect();
            let first = first.get_or_insert_with(|| segments.clone());
            for (at, (was, now)) in first.iter().zip(&segments).enumerate() {
                assert!(was.iter().zip(now).all(|(a, b)| (a - b).abs() < 0.5), "{} in {mode:?} is at {now:?}, in the Board at {was:?}", SWITCH[at]);
            }
        }
    }

    #[gpui_kit::test]
    fn in_a_very_wide_window_new_task_and_the_switch_stand_over_the_first_tray_and_the_last(cx: &mut TestAppContext) {
        let opened = window_sized(cx, 3, Some((2560.0, 1000.0)));
        open(cx, &opened, ViewMode::Board);
        let boxes = drawn(cx, &opened);
        let (first, last) = (boxes[Column::NeedsInput.head_name()], boxes[Column::IdleDone.head_name()]);
        let (new_task, switch) = (boxes["overview-new-task"], boxes["overview-timeline"]);
        assert!(first[0] > 400.0, "the window is wide and the trays are centred in it: {first:?}");
        // What a name marks is inside the padding of the control that has it (14 pt of the button, 12 of a word of the pill, 2 of its
        // track): the controls begin and end at the edges of the first tray and the last, and not at the edges of the window, which are
        // hundreds of points away.
        let gap = new_task[0] - first[0];
        assert!((0.0..=16.0).contains(&gap), "New task is over the first tray: {new_task:?} and {first:?}");
        let (tray_end, switch_end) = (last[0] + last[2], switch[0] + switch[2]);
        assert!((0.0..=24.0).contains(&(tray_end - switch_end)), "the switch ends at {switch_end}, the last tray at {tray_end}");
    }

    #[gpui_kit::test]
    fn a_view_that_is_picked_begins_at_its_top_whatever_the_view_before_it_was_scrolled_to(cx: &mut TestAppContext) {
        let opened = window_of(cx, 24);
        open(cx, &opened, ViewMode::Board);
        // Each that has more than a window of cards (the Timeline has a lane for each agent and does not) is left scrolled, and the next one
        // that is picked begins at its top.
        for (left, picked) in [
            (ViewMode::Board, ViewMode::List),
            (ViewMode::List, ViewMode::Grid),
            (ViewMode::Grid, ViewMode::Board),
            (ViewMode::Board, ViewMode::Timeline),
        ] {
            drawn(cx, &opened);
            scroll_to(cx, &opened, 300.0);
            drawn(cx, &opened);
            let down = scrolled(cx, &opened);
            assert!(down > 0.0, "{left:?} was left scrolled ({down})");
            pick(cx, &opened, picked);
            drawn(cx, &opened);
            assert_eq!(scrolled(cx, &opened), 0.0, "{picked:?} begins at its top after {left:?} was left {down} down");
        }
        // The one that is on is not taken back to its top when it is picked again.
        pick(cx, &opened, ViewMode::Board);
        drawn(cx, &opened);
        scroll_to(cx, &opened, 200.0);
        drawn(cx, &opened);
        let down = scrolled(cx, &opened);
        assert!(down > 0.0, "the Board was scrolled ({down})");
        pick(cx, &opened, ViewMode::Board);
        drawn(cx, &opened);
        assert_eq!(scrolled(cx, &opened), down, "the view the person is in stays where it is");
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
        // two digits, the others have none.
        let opened = window_of(cx, 24);
        open(cx, &opened, ViewMode::Board);
        let boxes = drawn(cx, &opened);
        // three lanes (build6_board_lanes): the Board has three heads, and Review is no lane.
        for column in (0..LANES).map(lane_column) {
            let (word, chip) = head_parts(&boxes, column);
            assert_a_pill_after_its_word(word, chip, column.label());
            let head = boxes[column.head_name()];
            assert!(chip[0] >= head[0] && chip[0] + chip[2] <= head[0] + head[2], "{}: the pill is inside its head {head:?}: {chip:?}", column.label());
        }
        let (none, many) = (head_parts(&boxes, Column::NeedsInput).1, head_parts(&boxes, Column::IdleDone).1);
        assert!((none[2] - CHIP_H).abs() < 0.5, "a count of 0 is a round pill: {none:?}");
        assert!(many[2] > none[2] + 4.0, "a count of 24 is a longer one: {many:?} against {none:?}");
    }

    #[gpui_kit::test]
    fn the_list_puts_the_same_head_over_its_rows_that_the_board_puts_over_its_trays(cx: &mut TestAppContext) {
        let opened = window_of(cx, 3);
        open(cx, &opened, ViewMode::List);
        let boxes = drawn(cx, &opened);
        // the List in wide rows (build6_board_decide): the List has the three heads of the Board's lanes, and Review is no head of it any more.
        for column in (0..LANES).map(lane_column) {
            let (word, chip) = head_parts(&boxes, column);
            assert_a_pill_after_its_word(word, chip, &format!("{} in the List", column.label()));
        }
        // The word is the same size in both: the Board's heads are the same drawing.
        pick(cx, &opened, ViewMode::Board);
        let on_board = drawn(cx, &opened);
        let (list_word, board_word) = (head_parts(&boxes, Column::Working).0, head_parts(&on_board, Column::Working).0);
        assert!((list_word[3] - board_word[3]).abs() < 0.5, "the List's word is {} high, the Board's {}", list_word[3], board_word[3]);
    }

    #[gpui_kit::test]
    fn at_its_narrowest_a_head_holds_its_word_and_its_pill_inside_its_tray(cx: &mut TestAppContext) {
        // three lanes (build6_board_lanes): the lanes are at their least (220) in a window under 732, where they were in one of 760 with four.
        let opened = window_sized(cx, 24, Some((700.0, 836.0)));
        open(cx, &opened, ViewMode::Board);
        let boxes = drawn(cx, &opened);
        for column in (0..LANES).map(lane_column) {
            let (_, chip) = head_parts(&boxes, column);
            let tray = boxes[column.head_name()];
            assert!(tray[2] <= TRAY_MIN + 0.5, "{}: the window is the narrowest and the tray {} wide", column.label(), tray[2]);
            assert!(chip[0] + chip[2] <= tray[0] + tray[2] - TRAY_PAD + 0.5, "{}: the pill ends at {}, past the tray's room {tray:?}", column.label(), chip[0] + chip[2]);
        }
    }
}

#[cfg(test)]
#[path = "trays_perf_tests.rs"]
mod perf_tests;

/// One tab, one name, in the Board, the List and the Timeline, in a window of GPUI's test platform.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_names_tests.rs"]
pub(super) mod names_tests;

/// The Board in a window too narrow for its four trays: whole first tray, sideways scrolling, keys that bring a tray in.
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_narrow_tests.rs"]
mod narrow_tests;

/// A Manager's family on the Board and in the List: whole in one tray with each card saying how it stands, the number on the head that can
/// be checked against the cards, and the List's rows each under its own state.
#[cfg(all(test, feature = "offscreen"))]
#[path = "family_trays_tests.rs"]
mod family_tests;

/// One word for an agent that has finished (S3-6): `Done` and how long ago on the Board's foot, `Done` in the Timeline's lane chip, and
/// `Idle` for an agent that has said nothing.
#[cfg(all(test, feature = "offscreen"))]
#[path = "done_word_tests.rs"]
mod done_word_tests;

/// A plain shell has no card on the Board and no row in the List (S3-12): agents only, the number of what needs the person counts them,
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

/// Stop on the card of an agent at work and in the row of the List: its button, its wait, its line and where the card goes.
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

/// The List as wide rows (build6_board_decide, S5): one place for the heights, one row for each ask, 60 rows that scroll to the end and back.
#[cfg(test)]
#[path = "trays_list_tests.rs"]
mod list_tests;

/// The measure of the Board after its cards took their numbers from the anatomy of the cards (build12_cards_flow): the boxes of the lanes, of a card
/// closed, asking and open, and of a row of the List, as they were before.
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

/// The Computer that a tab runs on, in the foot of its card, the line of its row and the title of its card in the grid (`t4`, `build97_p3_threads_browser_computers`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "trays_host_tests.rs"]
mod host_tests;

/// A card that its pull request sends to another lane makes the one flight that every card makes, and stands at its place where motion is not
/// wanted (`build144_board_follows_pr`, t4).
#[cfg(test)]
#[path = "trays_pr_flight_tests.rs"]
mod pr_flight_tests;
/// Whether a helper's banner interrupts the person while its Manager works: what the system is told when the helpers of a Manager ask, fail and end in a
/// window that is away, beside what the Board's cards call for at the same moment (build145, t8).
#[cfg(all(test, feature = "offscreen"))]
#[path = "family_banner_tests.rs"]
mod family_banner_tests;
