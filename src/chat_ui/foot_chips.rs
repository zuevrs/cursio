//! The row of pills over the field, drawn, and the trays that a pill opens (build125, `foot_stack_calm`; the rule of the row is `foot_row.rs`; his A1146 of 2026-11-27: «мне не нравится что мы над полем
//! ввода дорисовываем форму когда есть агенты или например предложения файлов. а не делаем как в курсоре»). What stood over the card as strips and pills was ONE band docked on the field's top
//! edge, with a fill, a ring and round corners at its top, the field's own top corners squared to meet it, and the card of the agents joined to it as a tab: a form drawn over the field. It is
//! gone. The row is what Cursor draws (`ui-agent-tray__prompt-header-agents-pill`, composer/m09032): outline pills `POD` (28) high standing `POD_AIR` (8) over the field's top edge, with nothing
//! under them and no ground of their own, and the field has all four of its corners. The row holds the working line first (the pill, where the agent works and its own line is out of sight), then
//! the pills in the order of the row: `Plan 3/7`, `Agents 2`, `Queue 2`, `Files 3`, then the ones that say how the folder stands (the changes, the server; the branch is no pill of the row, it is the chain at the left of the bar's foot, `branch_chip`), and last
//! `Running 2`, which is the one way in to what the agent left running: its tray lists a row for each command, and the pill is there only while something is (`tray_view.rs`).
//!
//! A press on a pill opens ITS TRAY over the row: one shape for all (`tray_shell`: the field's width as Cursor's trays are, the corner of a tray on the ladder, one soft shadow, at most `CARD_MOST` high and
//! scrolling inside itself), `POD_AIR` over the pills and over the Thread without taking any room from either, and ONE motion for its coming (`motion::tray_in`). One tray is open at a time; a press away
//! from it or Escape shuts it, and the pill is lit while its tray is open. The offered files (`Files 3`) are no tray: they are the rows of the small popover of `@` (`popover_shell`), at the row's left
//! edge and as wide as that list. What each tray holds is the strip that it replaced (the plan, the roster of the agents and the panes the Thread started, the queued lines, the offered files), and the pills that say how the folder stands keep the action that their pill had.
//!
//! The pills stand in ONE place whatever the row holds: it is absolute on the field's top edge, as wide as the field with `STRIP_SIDE` kept at each end, and the working line is its first thing, so
//! the pills stand where they stood when one comes. The row is `STRIP` high (the pills and the air under them) and has no height in the flow, so the box of the list keeps its height and the room under
//! the end of the Thread is never asked to give anything up (`rest.rs`, `Room::give_up`): a pill that comes or goes moves no row, in a pane with room and in one without. The list keeps `END` (no less
//! than `STRIP`) under its last row, and what stands over the field in the flow (what asks the person something, one at a time: `over_order.rs`) is given `STRIP` more under it while the row is there
//! (`lift`). The Thread asks something (`ask_dock`): nothing stands on the edge then, and while a list of what can be named is up (`held_back`) the row is not drawn but keeps its room. The row is drawn
//! after the field and the tray that a pill opens before it (`Foot`), so that the keyboard goes through the tray's stops before it reaches the field.

use super::cursor::Acts;
use super::foot_row::{self, Chip, Dot, Facts, Hold, Kind, PlanFacts, Row, Slot};
use super::*;
use std::cell::Cell;
use std::rc::Rc;
use crate::design::{Form, Shaped};

/// The most that a tray is tall, and the least: Cursor caps its trays by height (320 for the questionnaire, 200 for the queue: `ComposerAnchorTrayOverlay`) and makes them as wide as the field; it scrolls
/// inside itself above the first, and gives up at the second where the pane has no more room.
const CARD_MOST: f32 = 320.0;
const CARD_LEAST: f32 = 96.0;

/// What the Thread keeps of the row between frames.
#[derive(Default)]
pub(super) struct FootHold {
    /// Which card is open over the row.
    pub hold: Hold,
    /// Where the row was drawn at the last frame: a press on it is a chip's own, and does not shut the card as a press away from it does.
    row_at: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    /// How far to the right the things of the row reach at the last frame (the live line and the chips): a press on the row that lies further right is on nothing, and shuts the card as a
    /// press away from it does. Without it the whole width of the row, which is the field's, was taken for the chips' own and a press beside them did nothing at all.
    chips_right: Rc<Cell<Option<gpui_kit::Pixels>>>,
    /// Where the pill `Files` was drawn at the last frame: the popover of the offered files stands over it.
    files_at: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    /// Where the Thread's live line was painted at the last frame (`live_line::hang` writes it, `foot` takes it): a tray stands over the line only where the line is right over the pills (`clear_over`).
    pub(super) line_at: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
}

/// What the plan's chip needs of the plan (`ChatView::plan_strip`): how far it has come, whether the agent holds a goal, and its card where it is open.
pub(super) struct PlanLook {
    pub facts: Option<PlanFacts>,
    pub goal: bool,
    pub card: Option<AnyElement>,
}

/// What the foot gives back to the composer: two pieces of the tree, because they stand in two places of it. The row is drawn AFTER the field; the tray that a pill
/// has open is drawn BEFORE it, so that the stops of the Tab key in it (the offered files) stay what Shift+Tab reaches first from the field (the order of
/// the screen: they are over it). They stand in the same box (`spot`), so the tray is over the row all the same.
pub(super) struct Foot {
    /// The row of pills on the field's top edge: none where there is neither the working line nor a pill.
    pub line: Option<AnyElement>,
    /// The tray that a pill has open, over the row: none where no tray is open.
    pub card: Option<AnyElement>,
}

/// How tall a pill of the row is: Cursor's `Agents` pill is 28 (`ui-agent-tray__prompt-header-agents-pill`, composer/m09032), and so are the others of its row.
pub(super) const POD: f32 = 28.0;

/// The air between the pills and the field's top edge, and between a tray and the pills: Cursor's 8.
const POD_AIR: f32 = S2;

/// How far the row reaches over the field's top edge: its pills and the air under them. The Thread keeps `END` clear under its end, which is no less than this, so the row lies over the last of
/// that air and never over a row.
pub(super) const STRIP: f32 = POD + POD_AIR;

/// How far in from each end of the row the first and the last pill stand (8, as the strip kept: a pill's own box must lie inside the arc of the field's round corner of 20 where it ends).
/// The planner is given the row's room less this at both ends.
pub(super) const STRIP_SIDE: f32 = S2;

/// How much higher than its own air a tray stands over the pills. The Thread's live line hangs under its last row, which lies right over the pills only in a Thread as tall as its window: there the tray's
/// lower edge (`POD_AIR` over the row) would cut the line in two, so the tray goes up to stand over the line, `POD_AIR` clear of it. Where the line is far over the pills (a Thread shorter than its window)
/// or not drawn, the tray keeps its air and covers what is under it as it covers a row. `line` and `row` are the boxes of the last frame; where either was not drawn yet there is no lift.
pub(super) fn clear_over(line: Option<gpui_kit::Bounds<gpui_kit::Pixels>>, row: Option<gpui_kit::Bounds<gpui_kit::Pixels>>) -> f32 {
    let (Some(line), Some(row)) = (line, row) else { return 0.0 };
    let edge = row.origin.y - px(POD_AIR);
    if line.origin.y < edge && line.bottom() > edge { f32::from(edge - line.origin.y) + POD_AIR } else { 0.0 }
}

// ---- the pill of the row: Cursor's outline `Pill`, as numbers -------------------------------------------------------------------------------------------------------------------------------
//
// A pill over the field is the `Pill` of Cursor's ui_kit in its outline variant (ui_kit/m03061_Pill.tsx.js), in the box that its follow-up header gives it (`pillRoot` of
// composer/m09032_subagent-tray.surfaces.react.js.js): the count chips here, the `+N` chip and the pills of the folder (`cursor.rs`: the line of git, the commit pill, the server's) take their
// frame, rim, inks and fill from this block and have none of their own (his A1159b: the chips were not Cursor's). What is not read in Cursor's code is marked `?` in the doc of its number.

/// How much of the text's ink a lit pill is filled with: Cursor's `--cursor-bg-tertiary`, 8 per cent of its base ink (tokens.tsv:251). It is the fill of an outline pill under the pointer
/// (stylex/m01999_non-filled-button `outline`: `background: transparent`, hover `--cursor-bg-tertiary`), while the pill is the open one (`hbe.engaged`, stylex/m01991: the very fill of the hover) and
/// while it is pressed (`:active` takes `--ui-button-bg-active`, which falls back to the hover's, stylex/m01991 `appearance`). The chips had three: a hover of 38 of 255, the picked step of 47 while open and
/// a press of 58, on the dark pane. The Light value of Cursor's base ink is `?` (the extraction holds the dark root), so the same share of ours is taken.
pub(super) const PILL_WASH: f32 = 0.08;

/// The one fill of a lit pill (`PILL_WASH`): the text's ink at that share of an alpha, laid over whatever the pill stands on, as Cursor's is.
pub(super) fn chip_wash(theme: &Theme) -> gpui_kit::Hsla {
    crate::theme::wash_of(theme.text, PILL_WASH)
}

/// What a pill is filled with where it stands: nothing at rest, since it is an outline pill on the ground of the Thread, and the one fill while its tray is open (`foot_toggle`).
pub(super) fn chip_fill(theme: &Theme, open: bool) -> Option<gpui_kit::Hsla> {
    open.then(|| chip_wash(theme))
}

/// The rim of a pill: one point in Cursor's `--cursor-stroke-secondary` (`border: 1px solid`, stylex/m01999 `outline`), 12 per cent of the text, 57 of 255 on its dark pane. It is the line that a field has
/// at rest (`Theme::form_border`), so that the row and the field stand as one family; a Light look has the same line, which is a step firmer than the white paper reads at 12 per cent.
pub(super) fn pill_rim(theme: Theme) -> gpui_kit::Hsla {
    theme.form_border()
}

/// The ink of the words of a pill: the quiet ink of the Thread (`dim`, the one that the working line beside it is set in; Cursor's `KTi.secondary`, `--cursor-text-secondary`, stylex/m01990) at rest, and the
/// text's own while the pointer is on it or its tray is open (`--cursor-text-primary` on hover and when engaged; Cursor eases it over 100 ms, `transition-property: color`, ui_kit/m03061 base).
pub(super) fn chip_ink(theme: Theme, lit: bool) -> gpui_kit::Hsla {
    if lit { theme.text } else { dim(theme) }
}

/// How much of itself a pill keeps while the button is down: Cursor's `&:active` scales the pill to .98 about its centre (`--ui-press-scale`, `stylex/m01998_press`), and the `part` form of the same
/// rule scales its plate and leaves the words where they are, which is what a pill here does.
const PRESS_SCALE: f32 = 0.98;

/// How much of itself a pill gives up at each end while the button is down: the share of `PRESS_SCALE` of its length. A pill that is 70 points long gives 0.7 at each end; its height, `POD`, gives 0.28 at the top and
/// at the bottom.
fn press_gives(length: f32) -> f32 {
    length * (1.0 - PRESS_SCALE) / 2.0
}

/// What lights a pill: the one fill under the pointer, laid at once (Cursor changes the background of a pill without a transition: its `transition-property` is `color` alone, ui_kit/m03061 base rows
/// 7238-7240), the same fill where its tray is open, and the same again while the button is down; and the words in the full ink under the pointer. While the button is down the pill gives under the finger as
/// Cursor's does (`PRESS_SCALE`). GPUI has no scale for a box, so the box is made smaller from its inside: the room at its sides gives what the plate gives and a margin of the same size takes the
/// place back, so the row does not move and the words stand where they stood; only the plate and its rim draw in.
pub(super) fn lit_chip(chip: gpui_kit::Stateful<Div>, theme: Theme, open: bool) -> gpui_kit::Stateful<Div> {
    let (wash, pointed) = (chip_wash(&theme), chip_ink(theme, true));
    let (across, along) = (press_gives(70.0), press_gives(POD));
    chip.when_some(chip_fill(&theme, open), |chip, fill| chip.bg(fill))
        .hover(move |style| style.bg(wash).text_color(pointed))
        .active(move |style| style.px(px(foot_row::SIDE - across)).mx(px(across)).h(px(POD - 2.0 * along)).my(px(along)))
}

/// How wide a whole pill is drawn, in points: its words as `pill_frame` sets them (`LABEL` points and each digit one width), the room at both sides, the rim that is drawn inside that room, and the dot or the glyph
/// before the words. The row reads it from the font and does not count letters (`foot_row::plan_by`): a guess that was a letter too wide in each pill folded `Files 3` into `+1` at 410 points where the four pills take 290 of
/// the 320. The room it was measured in is the room it gets, so a pill that fits is never cut.
fn pill_width(window: &Window, text: &str, lead: bool) -> f32 {
    let words = if text.is_empty() {
        0.0
    } else {
        let mut run = window.text_style().to_run(text.len());
        run.font.features = super::motion::tabular();
        let line = window.text_system().shape_line(SharedString::from(text.to_string()), crate::scale::px(foot_row::LABEL), &[run], None);
        crate::scale::design(f32::from(line.width))
    };
    2.0 * (foot_row::SIDE + crate::design::rhythm::RIM) + words + if lead { foot_row::LEAD } else { 0.0 }
}

/// The frame of a pill of the row, whatever it holds: `POD` high, `foot_row::SIDE` of room at each side of what it holds, the corner of a control (`Form::Control`, 10: what his picture of Cursor's pill measures,
/// a rim-centre radius of 19 pixels at two to the point; the code of 3.31.11 says a capsule or 8, `rounded` of m03061:149 and m01992, and his picture is followed), the rim (`pill_rim`) and no fill. What is in it is
/// one row, a leading dot first and the words after it a `S2` away (Cursor's 4 of `pillRoot` and 4 of `pillLeading`, m09032, together 8). The digits stand each in one width, as Cursor's `pillLabel` has them
/// (`font-variant-numeric: tabular-nums`, m09032:476-481): the counts tick while the agent works, and `Queue 1` turning into `Queue 2` was a pill 2 points wider (the face's 1 is narrower) that moved
/// every pill after it.
fn pill_frame(theme: Theme) -> Div {
    div().flex_none().h(px(POD)).px(px(foot_row::SIDE)).flex().items_center().gap(px(S2)).font_features(super::motion::tabular()).shaped(Form::Control).edged(pill_rim(theme))
}

/// How big a glyph is that stands before the words of a pill: 12 in a box of 16 in Cursor's follow-up pills (commands_keys/m08751:137), which is the size of a picture beside words (`ICON_SMALL`).
const GLYPH: f32 = crate::controls::ICON_SMALL;

/// What stands before the words of a pill: a dot that tells how a thing stands (`dot_ink`) or a glyph that tells what it is, in the ink given. Both stand centred in a box as wide as the dot is, with
/// the pill's one gap after it, so the words begin at the same place after either and the planner's one `foot_row::LEAD` is true of both (the glyph is wider than the box and stands over it by two and a
/// half points at each side).
pub(super) enum Lead {
    Dot(gpui_kit::Hsla),
    Glyph(&'static str, gpui_kit::Hsla),
}

fn lead_box(lead: Lead) -> Div {
    let mark = match lead {
        Lead::Dot(ink) => widgets::dot(ink, foot_row::DOT).into_any_element(),
        Lead::Glyph(path, ink) => glyph(path, crate::controls::ICON_SMALL, ink).flex_none().into_any_element(),
    };
    div().flex_none().w(px(foot_row::DOT)).h(px(GLYPH)).flex().items_center().justify_center().child(mark)
}

/// A pill that only stands: the frame and its words in the quiet ink, with no wash, no pointer and no press (the step of git while it is under way).
pub(super) fn pill_still(theme: Theme, body: impl IntoElement) -> Div {
    pill_frame(theme).text_size(px(foot_row::LABEL)).text_color(chip_ink(theme, false)).child(body)
}

/// A pill of the row, whatever it holds, and the only one: the frame (`pill_frame`), the one wash and the full ink of its words under the pointer and while its tray is open (`lit_chip`), the words
/// at `LABEL` in the quiet ink at rest, what stands before them (`Lead`) and the body, which is the words as one text and, for the step of git, the state and the step side by side; a reader is told
/// `heard`, as a button named by it. The count chips, the chip of `+N`, the step of git, the commit pill and the address of a server are this pill and differ in what they put in it and in what a
/// press does; nothing about how they look is theirs, and no word of one has an ink of its own (the step of git and the word that opened a server were set apart in the full ink and in the accent;
/// Cursor's pill has one ink and the pointer brings all of it up). The caller adds what makes it a control: its press, its stop of the Tab key, its tip and its name.
pub(super) fn pill(theme: Theme, id: impl Into<gpui_kit::ElementId>, lead: Option<Lead>, heard: SharedString, body: impl IntoElement, open: bool) -> gpui_kit::Stateful<Div> {
    lit_chip(pill_frame(theme).id(id).relative(), theme, open)
        .cursor_pointer()
        .text_size(px(foot_row::LABEL))
        .text_color(chip_ink(theme, open))
        .role(gpui_kit::Role::Button)
        .aria_label(heard)
        .children(lead.map(lead_box))
        .child(body)
}

/// What the chips were told to wear in the frames drawn since `forget_chips`, by their names: the ink of the words at rest, the ink under the pointer and the fill at rest. The test
/// platform draws no picture and GPUI keeps the colour of a word to itself, so what a window test can read of a chip's words is what `count_chip` handed over (b2898; as the icons of
/// `controls` do: `pictures_drawn`).
#[cfg(test)]
pub(super) type Drawn = std::collections::BTreeMap<String, (gpui_kit::Hsla, gpui_kit::Hsla, Option<gpui_kit::Hsla>)>;

#[cfg(test)]
thread_local! {
    static CHIPS: std::cell::RefCell<Drawn> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// The chips drawn since `forget_chips`, for a test.
#[cfg(test)]
pub(super) fn chips_drawn() -> Drawn {
    CHIPS.with(|chips| chips.borrow().clone())
}

/// Forgets what the chips were told, so that a test reads only the frames it draws next.
#[cfg(test)]
pub(super) fn forget_chips() {
    CHIPS.with(|chips| chips.borrow_mut().clear());
}

/// The place of the row: ONE box that stands on the field's top edge, as wide as the field and `STRIP` high, so that its bottom edge is `POD_AIR` under the pills. It
/// is absolute, so it takes no room from the field or from the Thread.
fn spot() -> Div {
    div().absolute().top(px(-STRIP)).left_0().right_0().h(px(STRIP))
}

/// The place of a tray that has no row under it (the way out of a failed turn, where no pill stands): the field's top edge, with no height, so that the tray that stands in it ends `POD_AIR` over that edge.
fn on_the_field() -> Div {
    div().absolute().top_0().left_0().right_0().h(px(0.0))
}

/// The row of pills over the field: its place with the height of a pill, and nothing else: no ground, no ring, no round corners (it was a band docked on the field, one block with it, and that was
/// the form drawn over the field of his A1146). What it holds stands `STRIP_SIDE` in from each end, a gap apart, in the middle of the row. A press on a pill is its own, and a press on the
/// space between them reaches what lies under, which is the last of the Thread's own room.
fn pills() -> Div {
    spot().h(px(POD)).px(px(STRIP_SIDE)).flex().items_center().gap(px(foot_row::GAP))
}

/// The working line in its place in the row: the first thing of it, which gives way to the chips (they never shrink) and is cut by its own `overflow_hidden`.
/// The row keeps `PILL_LEAST` of the line for it (`foot_row::plan`), so it has that wherever the chips fit; where even `+N` does not fit beside that (a pane of
/// 200 points: the line is 144 wide, the two need 162) it gives way further, and `+N` stays on the tray, not over its right side.
fn pill_slot(pill: AnyElement) -> Div {
    div().flex().min_w_0().child(pill)
}

/// The hues of a status dot on a pill, as Cursor's `Badge` has them in its dark look: the warning where a helper asks the person (`--cursor-bg-warning-primary`, F69F16: tokens.tsv:253), the error where one
/// failed (`--cursor-bg-danger-primary`, FF6161: :144) and the success where one is done (`--cursor-added`, 41CB7E: :111; his picture of Cursor's `Agents 1` has the dot at 65,210,126). Their Light values are `?`
/// (the extraction holds the dark root): on a light pane each is taken toward the text until it reads `DOT_LEAST`, keeping its hue as far as that allows. The theme's own `waiting`, `danger` and `done` are
/// the tones that WORDS and the marks of other places are made from, and the Glass makes the word of a failure the palest pink (255,208,205), which as a dot on the pane read as a white one.
const HUE_WAITING: u32 = 0xF69F16;
const HUE_DANGER: u32 = 0xFF6161;
const HUE_DONE: u32 = 0x41CB7E;

/// The least that a dot, which is a sign and no word, reads on the pane: 3 : 1, the floor of a part of a control (`field::working::SIGN_FLOOR`).
const DOT_LEAST: f32 = 3.0;

/// The colour of a dot on a pill: the hue of its state (`HUE_WAITING`, `HUE_DANGER`, `HUE_DONE`), and for work the colour that tells work everywhere (`Theme::working`).
pub(super) fn dot_ink(dot: Dot, theme: Theme) -> gpui_kit::Hsla {
    let hue = match dot {
        Dot::Waiting => HUE_WAITING,
        Dot::Danger => HUE_DANGER,
        Dot::Done => HUE_DONE,
        // How work is told everywhere (`Theme::working`): a helper that works has no live line of its own to move, and the dot stands still (his A829: one thing moves for the Thread in front).
        Dot::Working => return theme.working(),
    };
    let hue = gpui_kit::Hsla::from(gpui_kit::rgb(hue));
    let ground = pane(theme);
    (0..=10).map(|step| mix(hue, theme.text, step as f32 / 10.0)).find(|tried| crate::theme::contrast(*tried, ground) >= DOT_LEAST).unwrap_or(theme.text)
}

impl ChatView {
    /// What the chip `Agents` is told of the helpers: how many the tray lists, the ones that are over too (the subagents of the roster while it is shown, and every pane
    /// that this Thread started and that is still open), how many of them are at work, whether one asks or failed, and whether a start was refused by the caps.
    fn agents_facts(&self, family: &super::family_bar::FamilyCounts, cx: &App) -> foot_row::AgentsFacts {
        let list = self.sub_listing(cx);
        let (offers, rules) = self.delegate_standing(cx);
        foot_row::AgentsFacts {
            started: list.total() + family.open,
            running: list.working() + family.running,
            helpers_working: list.working(),
            unread_results: list.recent.iter().filter(|entry| entry.unread).count(),
            asks: list.asks() || !family.asking.is_empty(),
            failed: list.failed() || family.failed,
            refused: family.refused,
            run: family.run,
            run_waits: family.run_waits,
            offers,
            rules,
            open: self.pills.foot.hold.is_open(Kind::Agents),
            unreported: self.unreported_ends(&family.done, cx),
        }
    }

    /// How many of the panes in `done` have no row in this Thread that says how they ended (`Item::Report` with the state `Done`): a helper whose end is in the feed has said it there, with its result.
    /// Looked for from the last row back, and not at all where no pane is over.
    fn unreported_ends(&self, done: &[u32], cx: &App) -> usize {
        if done.is_empty() {
            return 0;
        }
        let Some(log) = self.terminal.read(cx).chat() else { return done.len() };
        let mut left = done.to_vec();
        for item in log.items.iter().rev() {
            if let Item::Report { pane, state: crate::wire::AgentState::Done, .. } = item {
                left.retain(|other| other != pane);
                if left.is_empty() {
                    break;
                }
            }
        }
        left.len()
    }

    /// The chip `Agents` as the row plans it now, its words and its dot: what a test reads of the pill that the tray is the open state of.
    #[cfg(test)]
    pub(super) fn agents_chip(&self, cx: &App) -> Option<(String, Option<Dot>)> {
        let agents = self.agents_facts(&self.family_counts(cx), cx);
        foot_row::chips(&Facts { agents, ..Facts::default() }).into_iter().find(|chip| chip.kind == Kind::Agents).map(|chip| (chip.text, chip.dot))
    }

    /// A press on a chip, or on the head of a card, or the key of the plan: the card of the slot opens, and the one that was open goes; a press on the
    /// open one shuts it.
    pub(super) fn foot_toggle(&mut self, slot: Slot, cx: &mut Context<Self>) {
        self.pills.foot.hold.toggle(slot);
        cx.notify();
    }

    /// Shuts the card that is open over the row, and says whether one was.
    pub(super) fn foot_close(&mut self, cx: &mut Context<Self>) -> bool {
        let was = self.pills.foot.hold.close();
        if was {
            cx.notify();
        }
        was
    }

    /// Opens the list of what the agent left running, as a press on its chip does, and leaves it open where it is open already: the line `Processes` of the pane's menu,
    /// a press on a row of the tab's card and the palette's `Show what is running` all come here. Says whether it is open now, and so false where nothing runs,
    /// which has no chip and no list.
    pub fn show_running(&mut self, cx: &mut Context<Self>) -> bool {
        if self.running_count(cx) == 0 {
            return false;
        }
        if !self.pills.foot.hold.is_open(Kind::Running) {
            self.pills.foot.hold.toggle(Slot::Chip(Kind::Running));
            cx.notify();
        }
        true
    }

    /// Whether the card of the plan is open over the row, for a test.
    #[cfg(test)]
    pub(super) fn strip_open(&self) -> bool {
        self.pills.foot.hold.is_open(Kind::Plan)
    }

    /// Which card is open over the row, for a test.
    #[cfg(test)]
    pub fn foot_open(&self) -> Option<&'static str> {
        match self.pills.foot.hold.open()? {
            Slot::Chip(kind) => Some(kind.probe()),
            Slot::More => Some("chat-foot-chip-more"),
        }
    }

    /// Keeps the memory of the queued lines (`queue_moves`) as of this frame where the card of the queue is not up to look at it: a line that went while
    /// the card was shut is not played when the card opens.
    fn queue_watch(&self, cx: &App) {
        let (rows, _) = self.queued_lines(cx);
        let summaries: Vec<String> = rows.iter().map(|(_, text, files)| queued_summary(text, files.len())).collect();
        self.queue_moves.borrow_mut().look(&summaries, widgets::now(), widgets::moves());
    }

    /// The row of pills over the field for this frame: the working line and the chips of the row after it, on the field's top edge, or none where there is neither, and the
    /// tray that a chip has open. `asking` is whether the Thread asks the person something in a card of its own (nothing else stands over the field then),
    /// `working` whether the agent is at work, `field_is_there` whether there is a field to add to (a Thread that ended has a band in its place), `pill` the working line.
    pub(super) fn foot(&mut self, asking: bool, working: bool, field_is_there: bool, pill: Option<AnyElement>, window: &mut Window, cx: &mut Context<Self>) -> Foot {
        // What is not drawn is not named: a script draws frame after frame and never clears what it knows, so the card that was shut, and the chips that stood
        // in the card of `+N` or are folded behind it, are named again only by the frame that draws them.
        forget_named("chat-foot-chip-");
        forget_named("chat-foot-card");
        // The rows are drawn after this, and read it: the way out of a failed turn is the card from here, not a button on its line.
        self.draws_foot.set(true);
        // What `Clear` and `Stop all` kept of the list is read again before the list is: a helper that works again is listed when it ends, and a confirmation is only for the helpers it was asked about.
        self.subs_settle(cx);
        // What the pills say, and what the plan says, in this order: each says which card of the Thread it stands for (`spans.watch`), and the first to
        // say it is the one that is asked.
        let mut acts = self.pills_above(working, cx);
        let plan = self.plan_strip(self.pills.foot.hold.is_open(Kind::Plan) && !asking, cx);
        let family = self.family_counts(cx);
        let agents = self.agents_facts(&family, cx);
        let queued = self.queued_lines(cx).0.len();
        let files_up = self.pills.foot.hold.is_open(Kind::Files) && !asking;
        let (files, error) = self.offered(field_is_there, files_up, window, cx);
        let facts = Facts {
            plan: plan.facts,
            goal: plan.goal,
            agents,
            // The card of a side that is out of sight leaves its chip, which says how its answer stands (b2677).
            side: self.side_standing(cx),
            queued,
            files: files.len(),
            error: error.is_some(),
            changes: acts.changes.as_ref().map(|(words, _)| words.clone()),
            ports: acts.ports.as_ref().map(|(words, _)| words.clone()),
            running: self.running_count(cx),
            asking,
        };
        // The room is the row's: the field's width (the pane without the sides of the composer, and no wider than the column) less the `STRIP_SIDE` that the row
        // keeps at each end.
        let (pane, list) = self.rail.read(cx).room().unwrap_or((column_guess(), 480.0));
        let room = pane.min(column_cap()) - 2.0 * self.column_margin() - 2.0 * STRIP_SIDE;
        let row = {
            let window: &Window = window;
            foot_row::plan_by(&facts, room, pill.is_some().then_some(foot_row::PILL_LEAST), &|text, lead| pill_width(window, text, lead))
        };
        self.pills.foot.hold.keep(&row);
        // The list of what can be named stands over the field, where the card would: the card is shut, and the line is held back (not drawn, with its room
        // kept, so that nothing moves) for as long as the list is up. What is being typed is what is looked at.
        let held_back = self.offering.is_some();
        // A helper's own ask (Allow once, Reject, a question with its well and Send) is what the person has to answer, so it is not left behind the chip: the tray
        // of the agents opens by itself in the frame in which the ask comes, in the place of a tray that was open. What he does with the tray is his: shut, it stays
        // shut for that ask. The Thread's own question stands over the field and wins (`asking`), as the list of names does (`held_back`): the ask opens its tray
        // when they are gone.
        // Surface a new question without undoing a manual fold in the family tree.
        self.pills.foot.hold.ask(&family.asking, &row, asking || held_back);
        if held_back {
            self.pills.foot.hold.close();
        }
        let open = self.pills.foot.hold.open();
        // The keyboard is among the lines of the queue only while their card is up with lines in it and the lines' handle has the keyboard: when any of it is gone (the card was shut, the lines were taken up,
        // the keyboard went elsewhere) the walk is over, and a keyboard that the card's handle still has goes back to the field.
        if self.queue_walk.is_some() && (open != Some(Slot::Chip(Kind::Queue)) || queued == 0 || !self.queue_focus.is_focused(window)) {
            self.queue_walk = None;
            if self.queue_focus.is_focused(window) {
                self.focus.focus(window, cx);
            }
        }
        // What is not drawn is not named: a script's `ctl` must not find a control where it was.
        if open != Some(Slot::Chip(Kind::Agents)) {
            forget_named("chat-subagents-");
            forget_named("chat-subagent-");
            forget_named("chat-family-");
            // `Stop all` that was pressed once and not confirmed is forgotten with the card it was pressed in.
            self.subs.confirming = None;
        }
        if open != Some(Slot::Chip(Kind::Queue)) {
            forget_named("chat-queued-");
            self.queue_watch(cx);
        }
        if open != Some(Slot::Chip(Kind::Files)) {
            forget_named("chat-suggest-");
        }
        if open != Some(Slot::Chip(Kind::Running)) {
            forget_named("chat-tray");
            self.tray_own_open = false;
        }
        // A hidden box is measured all the same, so the probe is told that it is drawn at nothing: that is how a test and a script see that it is not
        // there to be pressed.
        let opacity = if held_back { 0.0 } else { 1.0 };
        // The way out of a turn that failed stands over the field of itself, as the tray of a chip does, in the place that a tray has. It gives way to what the person asks
        // for: the tray that a chip opens, the Thread's own question and the list of names; it is there again when they are gone (`error_card`).
        let error_card = if asking || held_back { None } else { self.error_card(cx) };
        // Where the live line stands right over the pills (a Thread as tall as its window) a tray that opened over them would cut its words in two with its lower edge, so it stands over the line; in a
        // Thread that does not reach the field the line is far above and the tray keeps its air over its pill (`clear_over`, from the boxes that the last frame painted).
        let clear = clear_over(self.pills.foot.line_at.take(), self.pills.foot.row_at.get()) + self.delegate_room(asking);
        if row.is_empty() {
            forget_named("chat-foot-");
            acts.forget_unplaced();
            // The working line alone is the row, in the place that it has with chips: the first thing of it, `STRIP_SIDE` in from the field's left side.
            let line = pill.map(|pill| crate::probe::with_opacity(opacity, (0.0, 0.0), pills().when(held_back, |line| line.invisible()).child(pill_slot(pill))));
            // With the working line in the row the tray stands over it; with nothing in the row it ends over the field's top edge.
            let card = error_card.map(|card| {
                let place = if line.is_some() { spot() } else { on_the_field() };
                place.child(self.tray_shell(vec![card], list, clear, cx)).into_any_element()
            });
            return Foot { line, card };
        }
        let chips: Vec<AnyElement> = row.chips.iter().map(|chip| self.chip_element(chip, open == Some(Slot::Chip(chip.kind)), &mut acts, cx)).collect();
        let more = row.more.map(|more| self.more_chip(more, open == Some(Slot::More), cx));
        let body: Option<Vec<AnyElement>> = match open {
            Some(Slot::Chip(Kind::Plan)) => plan.card.map(|card| vec![card]),
            // The helpers of the agents: the roster of the subagents and the panes the Thread started, in the ground of a tray (`chrome`; the rows have no frame of their own, `family_bar`).
            Some(Slot::Chip(Kind::Agents)) => {
                // The list of the helpers that work and worked (`subagent_list`) is a card of its own; the panes that the Thread started stand under it in the ground of a tray (`chrome`).
                let listing = self.sub_listing(cx);
                // The work that the assistant of the Thread would hand over, and the rules that stand, come first: what waits for the person is what the card is opened for.
                let handoffs = self.delegate_tray(cx).map(|rows| self.chrome(rows));
                let plate = self.subagents_plate(&listing, cx);
                let panes = self.family_bar(window, cx).map(|rows| self.chrome(div().w_full().min_w_0().flex().flex_col().gap(px(S1)).child(rows).into_any_element()));
                let parts: Vec<AnyElement> = handoffs.into_iter().chain(plate).chain(panes).collect();
                (!parts.is_empty()).then_some(parts)
            }
            Some(Slot::Chip(Kind::Queue)) => self.queued_strip(cx).map(|strip| vec![strip]),
            Some(Slot::Chip(Kind::Files)) => self.suggestions_card(files, error, cx).map(|card| vec![card]),
            Some(Slot::More) => Some(vec![self.more_card(&row, &mut acts, cx)]),
            // What the agent left running lists its commands, each with its Stop (`tray_view.rs`).
            Some(Slot::Chip(Kind::Running)) => self.running_tray(cx).map(|card| vec![card]),
            // The chips of a side answer, of the changes and of the server have no card of their own here: their press is what their pill did.
            Some(Slot::Chip(_)) | None => None,
        };
        // A piece that the row did not take, and the card of `+N` did not either, was not drawn: the names inside it are not to be believed (b708).
        acts.forget_unplaced();
        // The way out of a failed turn takes the place of a card that a chip opened never.
        let body = body.or_else(|| error_card.map(|card| vec![card]));
        // The card is in a box that is the row's place, so that it stands over the row as it stood over the strip; it is no part of the row, which is drawn after
        // the field (see `Foot`).
        let popover = open == Some(Slot::Chip(Kind::Files));
        let card = body.map(|parts| {
            let shell = if popover { self.popover_shell(parts, clear, cx) } else { self.tray_shell(parts, list, clear, cx) };
            spot().child(shell).into_any_element()
        });
        let at = self.pills.foot.row_at.clone();
        // The children are the canvas that says where the row is (first), then the working line, the chips and `+N`, and the box that a probe names the row by (last, as wide as the row): what stands in
        // from the row's own left edge is what the row holds, and how far right the last of it reaches is how much of the row is theirs.
        let reach = self.pills.foot.chips_right.clone();
        let row_el = pills()
            .on_children_prepainted(move |children, _, _| {
                let edge = children.first().map_or(gpui_kit::px(0.0), |place| place.left());
                reach.set(children.iter().filter(|child| child.left() > edge + gpui_kit::px(1.0)).map(|child| child.right()).reduce(|most, right| most.max(right)));
            })
            .id("chat-foot-row")
            .when(held_back, |row| row.invisible())
            // Where the row is, so that a press on it is not taken for one away from the card.
            .child(gpui_kit::canvas(move |bounds, _, _| at.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
            // The working line is the first thing of it, and gives way before a chip is folded, down to what it can still say.
            .children(pill.map(pill_slot))
            .children(chips)
            .children(more);
        let row_el = named(row_el, || "chat-foot-row".to_string());
        Foot { line: Some(crate::probe::with_opacity(opacity, (0.0, 0.0), row_el)), card }
    }

    /// One chip of the row: a count that opens its tray (`Plan 3/7`, `Agents 2`, `Queue 2`, `Files 3`), or the pill that says how the folder stands, which
    /// keeps its own press and its own names inside a box that is the chip's name.
    fn chip_element(&self, chip: &Chip, open: bool, acts: &mut Acts, cx: &mut Context<Self>) -> AnyElement {
        let piece = |taken: Option<AnyElement>| div().flex_none().children(taken);
        let kind = chip.kind;
        match kind {
            Kind::Plan | Kind::Agents | Kind::Side | Kind::Queue | Kind::Files | Kind::Running => self.count_chip(chip, open, cx),
            Kind::Changes => named(piece(acts.changes.take().map(|(_, element)| element)), move || kind.probe().to_string()).into_any_element(),
            Kind::Ports => named(piece(acts.ports.take().map(|(_, element)| element)), move || kind.probe().to_string()).into_any_element(),
        }
    }

    /// A chip that opens a tray: Cursor's outline pill (`pill_frame`, with no fill at rest) holding, in the order of Cursor's `Agents` pill, a dot where the thing needs the person or has a state to tell
    /// (`dot_ink`) and then its words as ONE text, `label count`, at `LABEL` in the quiet ink; lit as `lit_chip` says. It is a stop of the Tab key like the controls of the field (`controls::key_stop`: the
    /// window's one ring, drawn for a key and never for the pointer, Enter and Space press it), named as it is drawn. The chip of a side opens no tray of the row: its press brings the side's own card back,
    /// where it was (b2677).
    fn count_chip(&self, chip: &Chip, open: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let kind = chip.kind;
        let words = SharedString::from(chip.text.clone());
        #[cfg(test)]
        CHIPS.with(|chips| chips.borrow_mut().insert(kind.probe().to_string(), (chip_ink(theme, open), chip_ink(theme, true), chip_fill(&theme, open))));
        let at = self.pills.foot.files_at.clone();
        let stop = self.stop_handle(kind.probe(), cx);
        // A reader hears the pill as a button named by its words, as the Send and the Stop are heard (`screen_reader`): a stop of the Tab key that nothing announces is half a stop.
        let chip = pill(theme, ("chat-foot-chip", kind as usize), chip.dot.map(|dot| Lead::Dot(dot_ink(dot, theme))), words.clone(), words, open).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| match kind {
            Kind::Side => {
                this.foot_close(cx);
                this.ask_on_the_side(window, cx);
            }
            _ => this.foot_toggle(Slot::Chip(kind), cx),
        }));
        let chip = crate::controls::key_stop(chip, &stop, kind.probe(), &theme)
            // Where the pill of the offered files is, so that the popover of their rows stands over it (`popover_shell`).
            .when(kind == Kind::Files, move |chip| chip.child(gpui_kit::canvas(move |bounds, _, _| at.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full()));
        let chip = named(chip, move || kind.probe().to_string());
        // A window test reads the node that a reader is given (inert outside a test).
        #[cfg(test)]
        let chip = gpui_kit::TestSupportExt::test_support(chip);
        chip.into_any_element()
    }

    /// The chip that holds what did not fit (`+2`): it opens the tray that lists it.
    fn more_chip(&self, more: foot_row::More, open: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let stop = self.stop_handle("chat-foot-chip-more", cx);
        let words = SharedString::from(more.text());
        let chip = pill(theme, "chat-foot-chip-more", more.dot.map(|dot| Lead::Dot(dot_ink(dot, theme))), words.clone(), words, open).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.foot_toggle(Slot::More, cx)));
        let chip = crate::controls::key_stop(chip, &stop, "chat-foot-chip-more", &theme);
        let chip = named(chip, || "chat-foot-chip-more".to_string());
        // A window test reads the node that a reader is given (inert outside a test).
        #[cfg(test)]
        let chip = gpui_kit::TestSupportExt::test_support(chip);
        chip.into_any_element()
    }

    /// The tray of `+N`: one row for each chip that was folded, which is that chip as it would have stood in the row (a press on it does what it does there).
    fn more_card(&self, row: &Row, acts: &mut Acts, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = row.folded.iter().map(|chip| self.chip_element(chip, false, acts, cx)).collect();
        self.chrome(div().w_full().min_w_0().p(px(S2)).flex().flex_col().items_start().gap(px(S1)).children(rows).into_any_element())
    }

    /// What a body that has no card of its own is given: the one fill and hairline of the blocks round the field (`design::block_fill`), and the corner of a tray.
    pub(super) fn chrome(&self, body: AnyElement) -> AnyElement {
        let theme = self.theme;
        div()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .shaped(Form::Card)
            .bg(design::block_fill(&theme))
            .edged(design::block_edge(&theme))
            .child(body)
            .into_any_element()
    }

    /// The place of a tray, the one shape of them all (Cursor's: `ComposerAnchorTrayOverlay`, `Tray.stylex`): over the row, as wide as the field, `POD_AIR` over the pills, with the bodies one under the
    /// other, the ONE soft shadow of a floating thing (`design::CARD`'s) round the corner of a tray, a panel's (what stands in it brings its own ground and its ring: `chrome`, `ThreadCard`), and coming up as
    /// `motion::tray_in` says. It floats over the Thread and takes no room from it; where it is taller than the Thread has room for (`list` is how tall the Thread was drawn, and `CARD_MOST`
    /// is the most) it scrolls in itself, inside the frame, so that the shadow is not cut. A press away from it (that is not on the row, whose chips take their own) shuts it, after the
    /// press has done what it was for: a press on an item of a list that a tray opened is away from the tray too. A press on it is its own (`occlude`): a part of it that holds no control is no way
    /// through to what lies under it. `clear` is what stands over the pills besides their air: the box of the live line where it is right over them (`clear_over`), which the tray stands over and never cuts.
    fn tray_shell(&self, parts: Vec<AnyElement>, list: f32, clear: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let most = (list - S4 - clear).clamp(CARD_LEAST, CARD_MOST);
        let tray = named(div().id("chat-foot-card"), || "chat-foot-card".to_string())
            .absolute()
            .left(px(0.0))
            .right(px(0.0))
            .bottom(relative(1.0))
            .mb(px(POD_AIR + clear))
            .shaped(Form::Card)
            // A tray floats over the Thread's own words, so what is in it is laid on a solid ground: the blocks in it let the desktop through on the Glass, and the words of the Thread must not.
            .bg(gpui_kit::Hsla { a: 1.0, ..theme.field_ground() })
            .shadow(design::CARD.shadow.of(&theme))
            .occlude()
            .on_mouse_up_out(MouseButton::Left, self.shut_by_a_press_away(cx))
            .child(div().id("chat-foot-card-rows").max_h(px(most)).overflow_y_scroll().shaped(Form::Card).flex().flex_col().gap(px(S1)).children(parts));
        super::motion::tray_in(super::motion::tray_moves(), tray, "chat-foot-card-in", move |tray, below| tray.mb(px(POD_AIR + clear - below)))
    }

    /// The place of the offered files: no tray but the rows of the small popover of `@` (`suggestions_card`), over the pill that opened it, `POD_AIR` over the pills and `clear` more where the live line stands (as a tray
    /// stands, `tray_shell`), coming as a popover does (`motion::pop_in`). The rows bring their own frame, and a press away from them shuts them as it shuts a tray.
    fn popover_shell(&self, parts: Vec<AnyElement>, clear: f32, cx: &mut Context<Self>) -> AnyElement {
        // Over the pill that opened it, as far as the row has room for it, and no wider than the row keeps for it (it is told where the pill stood at the last frame; the first frame has it
        // at the row's start): a pane narrower than the list shrinks the list to the row, as it does the list of `@`, and it never leaves the column of the field.
        let (left, wide) = match (self.pills.foot.row_at.get(), self.pills.foot.files_at.get()) {
            (Some(row), Some(pill)) => {
                let width = f32::from(row.size.width);
                let left = f32::from(pill.origin.x - row.origin.x).clamp(STRIP_SIDE, (width - super::view_offers::POPOVER_WIDTH).max(STRIP_SIDE));
                (left, (width - left - STRIP_SIDE).clamp(0.0, super::view_offers::POPOVER_WIDTH))
            }
            _ => (STRIP_SIDE, super::view_offers::POPOVER_WIDTH),
        };
        let list = named(div().id("chat-foot-card"), || "chat-foot-card".to_string())
            .absolute()
            .left(px(left))
            .w(px(wide))
            .bottom(relative(1.0))
            .mb(px(POD_AIR + clear))
            .occlude()
            .on_mouse_up_out(MouseButton::Left, self.shut_by_a_press_away(cx))
            .children(parts);
        super::motion::pop_in(super::motion::tray_moves(), list, "chat-foot-popover-in", move |list, below| list.mb(px(POD_AIR + clear - below)))
    }

    /// What a press away from an open card does: it shuts it, after the press has done what it was for, unless the press was on the row, whose chips take their own.
    fn shut_by_a_press_away(&self, cx: &mut Context<Self>) -> impl Fn(&gpui_kit::MouseUpEvent, &mut Window, &mut App) + 'static {
        let (at, reach) = (self.pills.foot.row_at.clone(), self.pills.foot.chips_right.clone());
        let view = cx.entity().downgrade();
        move |event: &gpui_kit::MouseUpEvent, _: &mut Window, cx: &mut App| {
            // On the row, and not in the room that it has to the right of what is in it: that room is no chip's, and a press there is away from the card.
            if at.get().is_some_and(|row| row.contains(&event.position)) && reach.get().is_none_or(|right| event.position.x <= right) {
                return;
            }
            let view = view.clone();
            cx.defer(move |cx| {
                view.update(cx, |this, cx| {
                    this.foot_close(cx);
                })
                .ok();
            });
        }
    }
}
