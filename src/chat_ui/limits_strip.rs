//! The subscription under the field, quietly (`build280_subscriptions_place`, the owner's A812: the Usage block leaves the Sessions panel and the plan has a place of its own, as
//! MonoCode's: its line at the foot of the window, `0% 3h 30m · 0% 3d 5h`, and a press on it opens the card). ONE dim line under the field of a Thread whose agent can tell its plan on this
//! computer, in the words of the foot of the tab list (`workspace/list_limits.rs`): the agent's mark and ONE figure, the window that presses most (`Said::pressing`), with the ring of how much of it is used
//! and its period beside it (`62% wk`), because the line is there for one decision, how much room the plan has left; each window with what is left of it and when it refills is in the tip, in the words of a
//! screen reader and on the card that a press opens. Where the agent has told no numbers yet
//! the line says how it stands in the place where the figure will stand (`Press to read`, `Could not read`, `Nothing used yet`, `Sign in`, `limits_card::state_words`), with
//! the sign that asks again beside it; the two states before the first answer (`Not read yet`, `Reading…`) are said nowhere, for the answer may be that the agent has no plan and the line would come and go
//! (`at_hand::standing`). The tab list draws numbers and nothing else (`at_hand::listed`), so this is the one place that says each state that holds for an agent that is on. A press opens the
//! card of the plan over it (`calm_rows::left_menu` and `plan_menu`, which are `controls::limits_card::card_for`: the same card as the foot of the tab list and the chip of the bar), so the line holds no
//! number that the card does not. The line is no door: the card of a Thread that asks for a sign-in has its own.
//!
//! WHEN IT IS THERE is a rule as plain data (`plan`, `at_hand::Here::thread_says`), so that every case is tested without a window: for the agent of the Thread when it can tell its plan (`at_hand::kind_of`),
//! never where the agent has no plan to read (an account with no limits, a program that is not here), never where the chip of the bar says it (from nine in ten used, and always for an agent with no model
//! to choose: the line would say it twice), never where the tab list beside the panes has a piece for the agent (`limits_in_list`, `list_limits.rs`: the list says the plan of each agent once,
//! in the same words; with the list away, a window too narrow for it or the foot's line turned off, this line is the one place), and otherwise always: it comes with the Thread, the empty one too, and
//! goes with no window crossing a number, so the field never moves for it. A plan with nothing used has its line too, `0%`: it says that the whole plan is there, and a line that came only with the first use would
//! come in the middle of a piece of work. `FROM_PERCENT` is the one number that makes it a line that only comes when the plan is going.
//!
//! Its figure is in the ink of the bar's labels; that of a window that is going (from three in four used, or faster than its time) is in the ink of a warning, the words' pair
//! (`warn`), never a dot's token.

use super::*;
use crate::controls::limits_card;
use crate::limits::at_hand::{self, Kind, Tells};
use crate::limits::Said;
use crate::rail::Level;
use crate::design::{Form, Shaped};

/// From how much of the most used window the line is there: none, so that it is always there. A line that came only from half used would come in the middle of a piece of work and move the
/// field under the person's hands; the owner is asked which of the two he wants (`build280`), and this is the number that follows his word.
pub(super) const FROM_PERCENT: u32 = 0;
/// What the rule is given about a Thread, as values.
pub(super) struct Standing<'a> {
    /// How the agent of the Thread stands where this line is the one place that says it (`at_hand::kind_of` and `Here::thread_says`): none where it has no plan to read on this computer, where the Thread is
    /// on another computer, where the tab list has a line of numbers for it in this frame (the window knows: `Workspace::limits_here`), or where it has told nothing and is not on.
    pub kind: Option<Kind>,
    /// What the agent told of its windows on this computer, for the account that the Thread runs on (`limits::said_on`).
    pub said: Option<&'a Said>,
    /// The chip of the bar says how much of the plan is left (`calm::plan`), and opens the same card.
    pub chip_in_bar: bool,
}

/// The window that the line says: which period it is of, how much of it is used and how the plan stands (`limits_card::Headline`, the one that the foot of the tab list says too).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Piece {
    pub period: crate::limits::Period,
    /// How much of it is used, in whole per cent as the card says it.
    pub percent: u32,
    /// How it stands, by the rail's own levels: a figure at `Warn` is drawn in the ink of a warning.
    pub level: Level,
}

impl Piece {
    fn head(&self) -> limits_card::Headline {
        limits_card::Headline { period: self.period, percent: self.percent, level: self.level }
    }
}

/// What the line says: the window that presses most, or the state that stands in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Strip {
    /// How the agent stands: `Told` has a window, every other state has words only.
    pub kind: Kind,
    pub piece: Option<Piece>,
}

#[cfg(test)]
impl Strip {
    /// The words as they are read: the figure (`62%`), or the words of the state, for a test and for a picture's caption.
    pub(super) fn words(&self) -> String {
        match &self.piece {
            Some(piece) if self.kind == Kind::Told => format!("{}%", piece.percent),
            _ => limits_card::state_words(self.kind).to_string(),
        }
    }
}

/// The rule: what the line says for a Thread, or none where it is not there.
pub(super) fn plan(standing: &Standing) -> Option<Strip> {
    // Where the list says the plan it is said once: `standing.kind` is none then (`Here::thread_says`). Every state is said here, a sign-in too, where the list does not have the agent's numbers.
    let kind = standing.kind?;
    if kind != Kind::Told {
        return Some(Strip { kind, piece: None });
    }
    if standing.chip_in_bar {
        return None;
    }
    let said = standing.said?;
    // The window that presses most is the one that stops the work first, so its figure says how much room the plan has; the ink is the worst that any window has (`limits_card::headline`).
    let head = limits_card::headline(said)?;
    let piece = Piece { period: head.period, percent: head.percent, level: head.level };
    // Where even it is under the number the line is for, there is nothing to say. With `FROM_PERCENT` at 0 the line is always there and the comparison cannot fail, which is what clippy says
    // and why it is let through: the number is the owner's to change, not a thing to be written out of the code.
    #[allow(clippy::absurd_extreme_comparisons)]
    let quiet = piece.percent < FROM_PERCENT;
    if quiet {
        return None;
    }
    Some(Strip { kind, piece: Some(piece) })
}

/// How the agent of a Thread stands where this line is the one place that says it: its state by the rule (`at_hand::kind_of`), kept only where the Thread says it (`Here::thread_says`): not where the tab list has
/// a line of numbers for the agent, and no state for an agent that is not on.
fn kind_here(kind: Option<Kind>, here: &at_hand::Here) -> Option<Kind> {
    kind.filter(|kind| here.thread_says(*kind))
}

impl ChatView {
    /// The line under the field (see the top of this file): the agent's mark and the figure of its plan, in the one row of the footer, or the state of the agent where it has told nothing. A press opens the card of the plan
    /// over it. Nothing is read for it but what the chip and the card read. None where the rule says it is not there; the name is let go of then, so that a script does not find a box that is not drawn.
    pub(super) fn limits_strip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let setup = self.setup_for_count(cx);
        // An agent that is not up, or whose Thread is on another computer, has no plan of this computer's to say.
        if setup.who.is_empty() || !self.agent_is_here() {
            return None;
        }
        let who = setup.who.clone();
        let here = self.placing.list_limits.as_ref().map(|source| source(&who, cx)).unwrap_or_default();
        // How the agent stands (it asks for a sign-in, it did not answer) is the account in use's, as the numbers are: a Thread that runs on another has no state of its own told, and says none.
        let account = self.terminal.read(cx).chat().and_then(|log| log.account_told().map(str::to_string));
        let standing = Standing {
            kind: kind_here(at_hand::standing_of(&who, here.signed_out), &here).filter(|_| crate::limits::feed_is_of(&who, account.as_deref())),
            said: setup.left.as_ref().map(|left| &left.said),
            chip_in_bar: setup.left.is_some() && calm::plan(&setup.facts()).has(slots::Slot::Left),
        };
        let strip = plan(&standing)?;
        if strip.kind != Kind::Told {
            return Some(self.limits_state(&who, strip.kind, cx));
        }
        let left = setup.left.as_ref()?;
        let piece = strip.piece?;
        // Numbers that are old are drawn quietly with how long ago they were told after them, as the foot of the tab list draws them, and the sign that asks again stands beside them where the agent can be asked.
        let quiet = left.said.old.is_some();
        let dim_ink = if quiet { theme.text_faint } else { dim(theme) };
        // The figure is in the ink of a warning where the window is going, and says what is used or what is left as the bars do (`limits_left`); the rule above goes by what is used.
        let figure_ink = if piece.level == Level::Ok || quiet { dim_ink } else { legible(theme.warn, theme) };
        // The ring, the figure and the period are the one box that the foot of the tab list draws (`limits_card::headline_figure`), so the two places say the same window in the same way.
        let words = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(S1))
            .text_size(px(META))
            .child(limits_card::headline_figure(&piece.head(), crate::limits::showing_left(), META, figure_ink, dim_ink, "chat-limits"))
            .children(left.said.age().map(|age| div().text_color(dim_ink).child(SharedString::from(limits_card::old_words(age)))));
        let bare = theme.pill_hover.opacity(0.0);
        let look = ButtonCustomVariant::new(cx).color(bare).foreground(dim_ink).hover(theme.pill_hover).active(crate::design::press(&theme));
        let button = Button::new("chat-limits-pill")
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(CHIP))
            .px(px(S2))
            .shaped(Form::Chip)
            .text_size(px(META))
            .tab_stop(true)
            .key_context(crate::controls::stop_context("chat-limits"))
            // A reader hears the agent and each window by its period in the direction of the figure, as the foot of the tab list's piece says it (the pill is a row of cells with no word of its own).
            .accessibility_label(SharedString::from(limits_card::spoken(&who, &left.said, crate::limits::showing_left())))
            .child(div().flex().items_center().gap(px(S1)).child(limits_card::mark(&who, dim(theme), META)).child(words));
        // The tip says each window in the card's own words, used or left as the figure does: not the words of the bar's chip, which say what is left whatever the figure says.
        let tip = limits_card::tip_of(tr!("Subscription").to_string(), &left.said, crate::limits::showing_left(), theme);
        let chip = widgets::list_button("chat-limits", button, Anchor::BottomLeft, calm_rows::left_menu(left, self.card_theme.clone(), CARD), tip);
        let asks = at_hand::teller(&who).is_some_and(|teller| teller.tells != Tells::OnItsOwn);
        let asking = crate::limits::ask_state_for(&who) == crate::limits::Ask::Asking;
        let sign = (quiet && asks).then(|| limits_card::sign_small(LINE_STEM, &who, asking, crate::design::Tone::Raised, theme));
        Some(div().flex().items_center().gap(px(S1)).child(named(chip, || "chat-limits".to_string())).children(sign).into_any_element())
    }

    /// The line for an agent that has told no numbers: how it stands, in words, where the numbers will stand, and the sign that asks again beside it where the agent can be asked. A press on the words opens the same
    /// card as the numbers have (`calm_rows::plan_menu`).
    fn limits_state(&self, who: &str, kind: Kind, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let dim_ink = dim(theme);
        let words = div().flex_none().text_size(px(META)).text_color(dim_ink).child(limits_card::state_words(kind));
        let words = div().flex().items_center().gap(px(S1)).child(limits_card::mark(who, dim_ink, META)).child(words);
        let bare = theme.pill_hover.opacity(0.0);
        let look = ButtonCustomVariant::new(cx).color(bare).foreground(dim_ink).hover(theme.pill_hover).active(crate::design::press(&theme));
        let button = Button::new("chat-limits-pill")
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(CHIP))
            .px(px(S2))
            .shaped(Form::Chip)
            .text_size(px(META))
            .tab_stop(true)
            .key_context(crate::controls::stop_context("chat-limits"))
            .child(words);
        let tip = widgets::tip_with(tr!("Subscription").to_string(), limits_card::state_hint(who, kind), theme);
        let chip = widgets::list_button("chat-limits", button, Anchor::BottomLeft, calm_rows::plan_menu(who, self.card_theme.clone(), CARD), tip);
        // Claude Code tells by what it writes while it works and has nothing to ask: no sign for it.
        let asks = at_hand::teller(who).is_some_and(|teller| teller.tells != Tells::OnItsOwn);
        let asking = crate::limits::ask_state_for(who) == crate::limits::Ask::Asking;
        let sign = asks.then(|| limits_card::sign_small(LINE_STEM, who, asking, crate::design::Tone::Raised, theme));
        div().flex().items_center().gap(px(S1)).child(named(chip, || "chat-limits".to_string())).children(sign).into_any_element()
    }
}

/// What the parts of the card that the line opens are named from: `chat-limits-card-head`, `chat-limits-card-0`, `chat-limits-card-refresh`.
pub(super) const CARD: &str = "chat-limits-card";
/// What the sign on the line itself is named from, where the line has no numbers: `chat-limits-line-refresh`.
const LINE_STEM: &str = "chat-limits-line";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::{Pace, Part, Period};

    fn part(percent: u32, pace: Pace) -> Part {
        Part { percent, fill: percent as f32 / 100.0, pace, resets_in: "3h 30m".to_string(), at: "17:00".to_string() }
    }

    fn said(five: Option<u32>, week: Option<u32>, month: Option<u32>) -> Said {
        let on = |percent: Option<u32>| percent.map(|percent| part(percent, Pace::On));
        Said { pools: Vec::new(), five: on(five), week: on(week), month: on(month), resets: None, old: None }
    }

    fn standing(said: Option<&Said>) -> Standing<'_> {
        Standing { kind: said.map(|_| Kind::Told), said, chip_in_bar: false }
    }

    fn stands(kind: Kind) -> Option<Strip> {
        plan(&Standing { kind: Some(kind), said: None, chip_in_bar: false })
    }

    fn words(said: &Said) -> Option<String> {
        plan(&standing(Some(said))).map(|strip| strip.words())
    }

    #[test]
    fn a_plan_with_nothing_used_has_its_line_and_the_line_is_quiet() {
        let strip = plan(&standing(Some(&said(Some(0), Some(0), None)))).expect("always there: the field does not move for it");
        assert_eq!(strip.words(), "0%");
        assert!(strip.piece.is_some_and(|piece| piece.level == Level::Ok), "and nothing in it is in the ink of a warning");
        assert_eq!(FROM_PERCENT, 0, "the owner's choice between always and from half used is this number");
    }

    #[test]
    fn at_eighty_five_the_figure_that_presses_is_the_one_in_the_ink_of_a_warning() {
        let strip = plan(&standing(Some(&said(Some(85), Some(30), None)))).unwrap();
        assert_eq!(strip.piece, Some(Piece { period: Period::Five, percent: 85, level: Level::Warn }));
        // A window that goes faster than its time is a warning at any figure, as the rail says it, and where another window is more used the warning is still the line's.
        let over = Said { five: Some(part(20, Pace::Over)), ..said(None, Some(10), None) };
        assert_eq!(plan(&standing(Some(&over))).unwrap().piece, Some(Piece { period: Period::Five, percent: 20, level: Level::Warn }));
        let beside = Said { five: Some(part(20, Pace::Over)), ..said(None, Some(50), None) };
        assert_eq!(plan(&standing(Some(&beside))).unwrap().piece, Some(Piece { period: Period::Week, percent: 50, level: Level::Warn }));
    }

    #[test]
    fn from_nine_in_ten_the_chip_of_the_bar_says_it_and_the_line_does_not_say_it_twice() {
        let gone = said(Some(100), Some(40), None);
        assert_eq!(plan(&Standing { kind: Some(Kind::Told), said: Some(&gone), chip_in_bar: true }), None);
        // The chip is what `calm::plan` decides, and it has the plan from the danger level of the rail: at 100 per cent, and at 90, and not at 89.
        for (percent, danger) in [(100, true), (90, true), (89, false)] {
            assert_eq!(Level::of(&part(percent, Pace::On)) == Level::Danger, danger, "{percent}");
        }
        assert_eq!(words(&gone).as_deref(), Some("100%"), "the rule alone does not hide it: the chip's presence does");
    }

    #[test]
    fn a_window_that_reset_is_not_named_and_both_having_reset_leaves_no_line() {
        let now = 1_790_000_000;
        let window = |used: f32, resets_in: i64| crate::limits::Window { used, resets_at: now + resets_in };
        let told = |five: Option<crate::limits::Window>, week: Option<crate::limits::Window>| crate::limits::Limits { pools: Vec::new(), five_hour: five, week, month: None, seen_at: now - 60, plan: None };
        let live = crate::limits::said(&told(Some(window(80.0, -1)), Some(window(20.0, 3600))), now, 0).unwrap();
        assert_eq!(words(&live).as_deref(), Some("20%"), "the five hours reset: only the week is told");
        assert!(crate::limits::said(&told(Some(window(80.0, -1)), Some(window(20.0, 0))), now, 0).is_none(), "both reset: the agent says nothing now");
        assert_eq!(plan(&standing(None)), None, "and no word of the agent is no line");
    }

    // MENDED to the new fact: the list draws numbers and nothing else (`at_hand::listed`), so this line is the one place of every other state that holds, a sign-in too. `Reading…` and `Not read yet` are
    // said nowhere: they are the moment before the first answer, which may be that there is no plan, and a line that said them would come and go.
    /// The line under the field is the one place for the plan of the Thread's agent exactly where the list does not say it: the list has a line for the agent, or this has (when the state holds), never both.
    #[test]
    fn where_the_tab_list_has_a_line_of_numbers_the_line_under_the_field_is_not_a_second_one_and_it_says_every_other_state_that_holds() {
        let told = said(Some(15), Some(38), None);
        for kind in Kind::ALL {
            let here = at_hand::Here { in_list: at_hand::listed(kind), signed_out: false, on: true };
            let strip = plan(&Standing { kind: kind_here(Some(kind), &here), said: (kind == Kind::Told).then_some(&told), chip_in_bar: false });
            assert_eq!(strip.is_some(), !here.in_list && kind.holds(), "{kind:?}: the list says it, or this line does, unless it is before the first answer");
            assert_eq!(strip.map(|strip| strip.kind), (!here.in_list && kind.holds()).then_some(kind), "{kind:?}: and what this line says is the state");
        }
        let no_list = at_hand::Here { on: true, ..Default::default() };
        assert!(plan(&Standing { kind: kind_here(Some(Kind::Told), &no_list), said: Some(&told), chip_in_bar: false }).is_some(), "with no list that says it, this line is the one place of the numbers");
    }

    /// The empty Thread is no exception any more (mended to the new fact: the plan of the agent is always on one of the two places, so that a collapsed list and a new Thread do not leave a person with none).
    #[test]
    fn the_empty_thread_has_the_line_too_where_the_list_does_not_say_it() {
        let told = said(Some(15), Some(38), None);
        assert!(plan(&standing(Some(&told))).is_some());
        assert_eq!(stands(Kind::PressToRead).map(|strip| strip.words()).as_deref(), Some(limits_card::state_words(Kind::PressToRead)));
    }

    // MENDED to the new fact: an agent that asks for a sign-in has its words here (`Sign in`) where the list has no numbers of it. The line was left out for it, because the list's line was the door; the list
    // has no door now, and the person who works with the agent is told here. No button is drawn on this line: the Thread's own card and the agent's card in Settings have it.
    #[test]
    fn an_agent_that_asks_for_a_sign_in_has_the_words_for_it_here_and_an_agent_with_no_plan_to_read_has_none() {
        assert_eq!(stands(Kind::SignIn).map(|strip| strip.words()).as_deref(), Some(limits_card::state_words(Kind::SignIn)));
        assert_eq!(plan(&Standing { kind: None, said: None, chip_in_bar: false }), None, "an agent with no plan to read has none");
    }

    // MENDED to the new fact: the line says ONE figure, the window that presses most (it named two, each with its word, and drew a meter of the first).
    #[test]
    fn the_figure_is_the_window_that_presses_most() {
        assert_eq!(words(&said(Some(15), Some(38), None)).as_deref(), Some("38%"));
        assert_eq!(words(&said(Some(15), Some(15), None)).as_deref(), Some("15%"), "a tie says the same figure");
        assert_eq!(words(&said(Some(10), Some(20), Some(60))).as_deref(), Some("60%"), "three told, one said");
        assert_eq!(words(&said(None, None, Some(8))).as_deref(), Some("8%"));
        assert_eq!(words(&said(None, None, None)), None, "a plan that told no window has no line");
    }
}
