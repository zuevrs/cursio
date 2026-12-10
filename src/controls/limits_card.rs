//! The card of ONE agent's plan limits (`design39_rich_cards_modes_limits_hover`, the owner's picture b01 of MonoCode): the agent's mark and name with when what it told is from,
//! then a block for each window it told (`5-hour limit`, `Weekly limit`, `Monthly limit`, the month being where a plan has one in the week's place: Codex on Free and Go): the
//! window's name and `N% used`, a thin bar, `N% remaining` and `Resets in 3h 30m`. It is made of the kit (`card_kit`) and of what `limits::Said` already says, so the foot's card
//! of the Usage panel and the list beside the plan's row of the Thread's menu draw the same card, and a number is said in one place.
//!
//! The bar is a fill, so its colour is a DOT token (`done`, `waiting`, `danger`, by the same level as the rail's bars: `rail::Level`), never the accent. The card reaches no
//! network: the agent told these numbers a while ago and the card says how long (`Updated 4m ago`). The agents that can be asked again, Codex, Antigravity and Cursor Agent (`limits::can_ask`), have a refresh
//! sign at the head's right end (`sign`): a press asks Codex's own server, or the own CLI of Antigravity or of Cursor Agent, once, and the head says that it is asking, or why it could not (`head_note`). Claude Code tells its limits
//! in its status line and has nothing to ask, so its card has no sign. An agent that is asked and has said nothing yet has the head and the sign alone (`unasked`).

use super::card_kit::{self, Lead, Row};
use crate::design::{self, Tone};
use crate::limits::{Ask, Pace, Part, Said};
use crate::rail::Level;
use crate::scale::px;
use crate::theme::Theme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::{AnyElement, Div, FontWeight, Hsla, IntoElement, ParentElement, SharedString, Styled, div};
use crate::design::{Form, Shaped};

/// How tall the bar of a window is: the thin one of the rail's meters, a little taller so that a block reads as a block.
pub const BAR: f32 = 6.0;

/// What the card is told.
pub struct Facts<'a> {
    /// The agent's name as the window says it (`Claude Code`).
    pub name: &'a str,
    /// What its windows say (`limits::said`).
    pub said: &'a Said,
    /// How long ago the agent told them, as the window says an age (`4m ago`), where that is known.
    pub updated: Option<String>,
    /// Where asking the agent again stands, for an agent that can be asked (`limits::can_ask`); none for the others, whose card says no more than its age.
    pub ask: Option<Ask>,
    /// The plan as the agent's own file words it (`plus`, `pro`), where the agent says it (Codex does, Claude Code does not): the head says it before the age.
    pub plan: Option<String>,
    /// What the agent used in the days that the page of the subscriptions is at (`12.4M · $18.20`), as the last quiet line of the card; none in a popover, which reads no sessions.
    pub used: Option<String>,
}

/// The three windows that an agent can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Which {
    Five,
    Week,
    Month,
}

impl Which {
    fn title(self) -> &'static str {
        match self {
            Which::Five => tr!("5-hour limit"),
            Which::Week => tr!("Weekly limit"),
            Which::Month => tr!("Monthly limit"),
        }
    }

    /// How long the window stands for, in seconds.
    fn span(self) -> u64 {
        match self {
            Which::Five => crate::limits::FIVE_HOURS as u64,
            Which::Week => crate::limits::WEEK as u64,
            Which::Month => crate::limits::MONTH as u64,
        }
    }

    /// The window as the quiet line under the field says it.
    fn short(self) -> &'static str {
        match self {
            Which::Five => "5h",
            Which::Week => tr!("Week"),
            Which::Month => tr!("Month"),
        }
    }
}

/// The plan as a person reads it: the agent's own word with a capital and the word `plan` (`plus` is `Plus plan`), none where the agent said nothing or only blanks.
pub fn plan_words(plan: Option<&str>) -> Option<String> {
    let plan = plan?.trim();
    let mut letters = plan.chars();
    let first = letters.next()?;
    let plan = format!("{}{}", first.to_uppercase(), letters.as_str());
    Some(tr_f!("{plan} plan", plan = plan))
}

/// The words under the agent's name in the head: the plan where the agent says it, then when it told (`Plus plan \u{b7} Updated 4m ago`), while Codex is being asked that it is
/// (`Asking Codex...`), and when asking went wrong what went wrong in its place (it is for half a minute, and then the age is back). One line, whatever it says: the card's height
/// is counted before it opens (`height`).
pub fn head_note(name: &str, plan: Option<&str>, updated: Option<&str>, ask: Option<&Ask>) -> Option<String> {
    match ask {
        Some(Ask::Asking) => Some(tr_f!("Asking {name}\u{2026}", name = name)),
        Some(Ask::Failed(words)) => Some(words.clone()),
        _ => {
            let words: Vec<String> = plan_words(plan).into_iter().chain(updated.map(|ago| tr_f!("Updated {ago}", ago = ago))).collect();
            (!words.is_empty()).then(|| words.join(" \u{b7} "))
        }
    }
}

/// The sign that asks the agent for its limits again: a refresh arrow at the head's right end. It waits (not pressable) while a question is out, and `stem` names it for a script
/// (`{stem}-refresh`). A press asks Codex through `limits::ask_now` (`who` is the agent's name as the window says it) and looks at the window again at once, so that the head says
/// it is asking, and again when the answer has come or has not, so that it says what the answer was: the card reads `limits::said_for` and `limits::ask_state` at each frame.
pub fn sign(stem: &str, who: &str, asking: bool, on: Tone, theme: Theme) -> AnyElement {
    let (name, who) = (format!("{stem}-refresh"), who.to_string());
    let button = super::icon_button(SharedString::from(name.clone()), crate::assets::RELOAD, theme)
        .on(on)
        .disabled(asking)
        .tip(if asking { tr!("Asking") } else { tr!("Refresh") }, None)
        .on_click(move |_, window, cx| ask_again(&who, window, cx));
    crate::probe::named(button, move || name).into_any_element()
}

/// What a press on the sign does.
fn ask_again(who: &str, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    if !crate::limits::ask_now(who) {
        return;
    }
    window.refresh();
    let who = who.to_string();
    cx.spawn(async move |cx| {
        while crate::limits::ask_state_for(&who) == Ask::Asking {
            cx.background_executor().timer(std::time::Duration::from_millis(200)).await;
        }
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

/// The colour of a window's bar: a DOT token by how full the window is and whether it goes faster than its time (the rail's levels).
pub fn bar_tone(part: &Part, theme: &Theme) -> Hsla {
    match Level::of(part) {
        Level::Danger => theme.danger,
        Level::Warn => theme.waiting,
        Level::Ok => theme.done,
    }
}

/// A window's bar: a thin pill, the track a shade over what it stands on and the fill in the window's token. `width` is a fixed one for the quiet line under the field, none for the
/// card's, which is as wide as its block.
pub fn meter(part: &Part, width: Option<f32>, height: f32, on: Tone, theme: &Theme) -> Div {
    let tone = bar_tone(part, theme);
    div()
        .when_some(width, |this, width| this.w(px(width)).flex_none())
        .when(width.is_none(), |this| this.w_full())
        .h(px(height))
        .shaped(Form::Round)
        .bg(design::pressed(theme, on))
        .child(div().h_full().w(gpui_kit::relative(part.shown_fill().clamp(0.0, 1.0))).shaped(Form::Round).bg(tone))
}

/// The windows that the agent told, the most used first and no more than `most` of them, each with its short name for the quiet line under the field (`5h`, `Week`, `Month`).
/// Two windows that are as used as each other stand in the card's order. The line names the two that press, and the card that a press on it opens has all of them.
pub fn pressing(said: &Said, most: usize) -> Vec<(&'static str, &Part)> {
    let mut windows: Vec<(&'static str, &Part)> = told(said).into_iter().map(|(which, part)| (which.short(), part)).collect();
    // The sort is stable, so a tie keeps the card's order.
    windows.sort_by_key(|window| std::cmp::Reverse(window.1.percent));
    windows.truncate(most);
    windows
}

/// What a window's block says besides its name and when it resets: `42% used` over `58% remaining`, and where the person asked the bars to say what is left (`limits_left`), `58% left` over
/// `42% used`. A block always has both numbers; the head is the one that the bar's fill says.
pub(crate) fn block_words(part: &Part, left: bool) -> (String, String) {
    if left {
        (tr_f!("{percent}% left", percent = 100u32.saturating_sub(part.percent)), tr_f!("{percent}% used", percent = part.percent))
    } else {
        (tr_f!("{percent}% used", percent = part.percent), tr_f!("{percent}% remaining", percent = 100u32.saturating_sub(part.percent)))
    }
}

/// The words after `Resets`: `in 3h 30m`, or `now` when it is time.
fn resets_words(part: &Part) -> String {
    if part.resets_in == "now" { tr!("Resets now").to_string() } else { tr_f!("Resets in {time}", time = part.resets_in) }
}

/// One window as a block, the `at`th of those the agent told: its name at the left and `N% used` at the right, the bar, `N% remaining` and when it resets. The block is named
/// `{stem}-{at}` and its parts `{stem}-{at}-title`, `-used`, `-bar`, `-left` and `-resets`: a script reads the first window as the first block, whichever window it is.
fn window_block(at: usize, which: Which, part: &Part, stem: &str, on: Tone, theme: &Theme) -> Div {
    let name = |part: &str, element: Div| crate::probe::named(element, { let name = if part.is_empty() { format!("{stem}-{at}") } else { format!("{stem}-{at}-{part}") }; move || name });
    let (used, remaining) = block_words(part, crate::limits::showing_left());
    let top = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(design::SM))
        .text_size(px(card_kit::TITLE))
        .line_height(px(card_kit::TITLE_LINE))
        .font_weight(FontWeight::MEDIUM)
        .child(name("title", div().min_w_0().truncate().text_color(theme.text_dim).child(which.title())))
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(design::XS))
                // The mark of a window that is used up faster than its time passes: a dot of the one token that says it, before the figure.
                .when(part.pace == Pace::Over, |this| this.child(crate::widgets::dot(theme.waiting, 5.0)))
                .child(name("used", div().text_color(theme.text).child(SharedString::from(used)))),
        );
    let bar = name("bar", meter(part, None, BAR, on, theme));
    let foot = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(design::SM))
        .text_size(px(card_kit::NOTE))
        .line_height(px(card_kit::NOTE_LINE))
        .text_color(theme.text_faint)
        .child(name("left", div().min_w_0().truncate().child(SharedString::from(remaining))))
        .child(name("resets", div().flex_none().child(SharedString::from(resets_words(part)))));
    name("", card_kit::block(theme, on).child(top).child(bar).child(foot))
}

/// The card's body, without a frame (the caller's menu or card has one): the head, a block for each window told, and a quiet line when a window goes faster than its time.
/// `mark` is the agent's own mark (the caller draws it: the card never draws a logo of its own), `tail` the buttons that stand at the head's right end (the refresh `sign`, the way back), `stem` names the
/// parts for a script (`{stem}-head`, `{stem}-five-block`, ...), and `on` is the tone of what the card stands on.
pub fn body(facts: Facts<'_>, mark: AnyElement, tail: Vec<AnyElement>, stem: &str, on: Tone, theme: &Theme) -> Div {
    let Facts { name, said, updated, ask, plan, used } = facts;
    let mut head = Row::new(Lead::Mark(mark), tr_f!("{name} usage", name = name)).parts(format!("{stem}-head"));
    if let Some(note) = head_note(name, plan.as_deref(), updated.as_deref(), ask.as_ref()) {
        head = head.note(note);
    }
    if !tail.is_empty() {
        head = head.tail(div().flex().items_center().gap(px(design::XS)).children(tail));
    }
    let blocks: Vec<Div> = told(said).into_iter().enumerate().map(|(at, (which, part))| window_block(at, which, part, stem, on, theme)).collect();
    let faster = goes_faster(said);
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(design::SM))
        .child(head.build(theme))
        .children(blocks)
        .when(faster, |this| {
            // Where the pace is a clear overrun the line says which window runs out and in how long (`forecast`); where a window only goes faster than its time it says what it always said. It is one
            // line in the one place either way, and the bars keep the colours of their levels.
            let words: SharedString = match forecast(said) {
                Some((which, secs)) => tr_f!("{window} runs out in {time} at this pace", window = which.title(), time = crate::elapsed::span_fine(secs)).into(),
                None => tr!("Used up faster than the time passes").into(),
            };
            this.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(design::XS + 1.0))
                    .text_size(px(card_kit::NOTE))
                    .line_height(px(card_kit::NOTE_LINE))
                    .text_color(theme.text_faint)
                    .child(crate::widgets::dot(theme.waiting, 5.0))
                    .child(div().min_w_0().truncate().child(words)),
            )
        })
        .when_some(used, |this, used| {
            this.child(
                crate::probe::named(
                    div().w_full().min_w_0().truncate().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(theme.text_faint).child(SharedString::from(used)),
                    {
                        let name = format!("{stem}-used");
                        move || name
                    },
                ),
            )
        })
}

/// The card of an agent that can be asked and has said nothing yet (Antigravity tells nothing of itself): its head with the sign at the right end, and one quiet line under it that says what the sign does.
/// While it is asked, and when asking went wrong, the head says so as it does on any card. `mark`, `tail` and `stem` are as `body` has them; the line is named `{stem}-unasked`.
pub fn unasked(name: &str, ask: &Ask, mark: AnyElement, tail: Vec<AnyElement>, stem: &str, theme: &Theme) -> Div {
    let mut head = Row::new(Lead::Mark(mark), tr_f!("{name} usage", name = name)).parts(format!("{stem}-head"));
    if let Some(note) = head_note(name, None, None, Some(ask)) {
        head = head.note(note);
    }
    if !tail.is_empty() {
        head = head.tail(div().flex().items_center().gap(px(design::XS)).children(tail));
    }
    let line = crate::probe::named(
        div()
            .w_full()
            .min_w_0()
            .truncate()
            .text_size(px(card_kit::NOTE))
            .line_height(px(card_kit::NOTE_LINE))
            .text_color(theme.text_faint)
            .child(SharedString::from(tr_f!("Press the sign to ask {name} for what is left of its quotas.", name = name))),
        {
            let name = format!("{stem}-unasked");
            move || name
        },
    );
    div().w_full().flex().flex_col().gap(px(design::SM)).child(head.build(theme)).child(line)
}

/// The card of an agent whose plan windows nothing here reads and whose own screen says what it used (`limits::own_usage`, b4767: Cursor Agent, Devin, Gemini CLI, Grok and OpenCode): its head and one quiet line that names
/// the command of its screen and, where the head has no door to it, the way to it. What that screen says is the agent's own output, which the card never reads or asks for. `mark`, `tail` (the door that starts the agent where its screen is) and `stem` are as `body` has them; the line is named `{stem}-own`.
pub fn own_word(name: &str, commands: &str, mark: AnyElement, tail: Vec<AnyElement>, stem: &str, theme: &Theme) -> Div {
    let mut head = Row::new(Lead::Mark(mark), tr_f!("{name} usage", name = name)).parts(format!("{stem}-head"));
    // With the door in the head the line need not say how to get to the screen: the word of it is enough, as on the agent's own page.
    let words = if tail.is_empty() {
        tr_f!("Not read here: look in {name}'s own screen (Show Terminal, then {commands}).", name = name, commands = commands)
    } else {
        tr_f!("Not read here: its own screen says it ({commands})", commands = commands)
    };
    if !tail.is_empty() {
        head = head.tail(div().flex().items_center().gap(px(design::XS)).children(tail));
    }
    let line = crate::probe::named(
        div()
            .w_full()
            .min_w_0()
            .text_size(px(card_kit::NOTE))
            .line_height(px(card_kit::NOTE_LINE))
            .text_color(theme.text_faint)
            .child(SharedString::from(words)),
        {
            let name = format!("{stem}-own");
            move || name
        },
    );
    div().w_full().flex().flex_col().gap(px(design::SM)).child(head.build(theme)).child(line)
}

/// The windows that the agent told, in the order the card draws them.
fn told(said: &Said) -> Vec<(Which, &Part)> {
    [(Which::Five, said.five.as_ref()), (Which::Week, said.week.as_ref()), (Which::Month, said.month.as_ref())]
        .into_iter()
        .filter_map(|(which, part)| Some((which, part?)))
        .collect()
}

/// Whether a window is used up faster than the time of it passes.
fn goes_faster(said: &Said) -> bool {
    told(said).iter().any(|(_, part)| part.pace == Pace::Over)
}

/// How many seconds a length of time stands for as `elapsed::span_fine` writes it (`Part::resets_in`): `3d 4h`, `2h 10m`, `35m`, `42s`. A piece that is not one of these counts for nothing,
/// and `now` is none. The one place that counts these words: the forecast of the card reads them here, and so does the line over the field of a new Thread (`chat_ui::limit_ahead::wait_of`), which
/// looks for the window that resets last.
pub(crate) fn seconds_of(span: &str) -> u64 {
    span.split_whitespace()
        .filter_map(|piece| {
            let unit = piece.chars().last()?;
            let number: u64 = piece[..piece.len() - unit.len_utf8()].parse().ok()?;
            let each = match unit {
                'd' => 86_400,
                'h' => 3_600,
                'm' => 60,
                's' => 1,
                _ => return None,
            };
            Some(number * each)
        })
        .sum()
}

/// The window that the pace says will be used up before it resets, and in how many seconds from now (to the minute): of the windows where that is a clear overrun, the one that runs out
/// first, the card's order breaking a tie; none where there is none. The card says it in a line and never in the colour of a bar.
fn forecast(said: &Said) -> Option<(Which, u64)> {
    told(said).into_iter().filter_map(|(which, part)| Some((which, runs_out_in(which, part)?))).min_by_key(|(_, secs)| *secs)
}

/// How many seconds a window has until it is used up at the pace it has had, when that is a clear overrun: the window already says it goes faster than its time (`Pace::Over`), a tenth of it
/// has passed and a tenth of it is used (before that a pace is a guess), it is not used up yet, it would be used up in three quarters of the time that is left or less, and the time that
/// it would still have after that is ten minutes or more (a few minutes short of the reset are not worth a line). The pace is the used share over the time passed, and the answer is to the minute.
fn runs_out_in(which: Which, part: &Part) -> Option<u64> {
    let span = which.span();
    let left = seconds_of(&part.resets_in);
    let used = f64::from(part.fill);
    if part.pace != Pace::Over || left == 0 || left >= span || !(0.1..1.0).contains(&used) {
        return None;
    }
    let passed = span - left;
    if passed * 10 < span {
        return None;
    }
    let secs = (passed as f64 * (1.0 - used) / used / 60.0).round() as u64 * 60;
    (secs * 4 <= left * 3 && left - secs >= 600).then_some(secs)
}

/// How tall a block is, counted high: its padding, the line of the name, the bar, the line under it and the gaps between them, and the edge of its box.
const BLOCK: f32 = 2.0 * design::MD + card_kit::TITLE_LINE + design::SM + BAR + design::SM + card_kit::NOTE_LINE + 2.0;

/// How tall the body of the card is for what the agent told, counted high (never short of what is drawn): the head, a block for each window and the line that says a window
/// goes faster than its time, with the gaps between them. A menu is told how tall it is before it opens (`newroom::menus::left`), and one that is told too little is put over the
/// head of the pane.
pub fn height(said: &Said) -> f32 {
    let line = if goes_faster(said) { design::SM + card_kit::NOTE_LINE } else { 0.0 };
    card_kit::row_height(1.0, true) + told(said).len() as f32 * (design::SM + BLOCK) + line
}

/// How long ago the agent told its limits, in the words of an age (`4m ago`): none where it is not known when (`seen_at` 0) or the clock has gone back.
pub fn updated_words(seen_at: i64, now: i64) -> Option<String> {
    (seen_at > 0 && now >= seen_at).then(|| crate::elapsed::ago((now - seen_at) as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(percent: u32, pace: Pace) -> Part {
        Part { percent, fill: percent as f32 / 100.0, pace, resets_in: "3h 30m".to_string(), at: "17:00".to_string() }
    }

    #[test]
    fn the_bar_is_a_dot_token_by_the_rails_own_levels() {
        let theme = Theme::from_scheme(crate::theme::schemes::find("cursio-dark").unwrap());
        assert_eq!(bar_tone(&part(10, Pace::On), &theme), theme.done);
        assert_eq!(bar_tone(&part(10, Pace::Over), &theme), theme.waiting, "a window used up faster than its time passes is the warm one");
        assert_eq!(bar_tone(&part(85, Pace::On), &theme), theme.waiting);
        assert_eq!(bar_tone(&part(97, Pace::On), &theme), theme.danger);
        assert_ne!(bar_tone(&part(10, Pace::On), &theme), theme.accent, "never the accent");
    }

    #[test]
    fn the_age_is_told_only_where_it_is_known() {
        assert_eq!(updated_words(0, 1_000), None);
        assert_eq!(updated_words(2_000, 1_000), None, "a clock that went back says nothing");
        assert_eq!(updated_words(1_000 - 240, 1_000), Some("4m ago".to_string()));
    }

    #[test]
    fn the_height_counts_the_head_a_block_for_each_window_and_the_line_of_the_pace() {
        let said = |five: Option<Part>, week: Option<Part>| Said { five, week, month: None, resets: None, old: None };
        let none = height(&said(None, None));
        let one = height(&said(Some(part(10, Pace::On)), None));
        let two = height(&said(Some(part(10, Pace::On)), Some(part(20, Pace::On))));
        assert_eq!(one - none, design::SM + BLOCK);
        assert_eq!(two - one, design::SM + BLOCK);
        let faster = height(&said(Some(part(10, Pace::Over)), None));
        assert_eq!(faster - one, design::SM + card_kit::NOTE_LINE, "the line that says the pace is counted once, not for each window");
        assert_eq!(height(&said(Some(part(10, Pace::Over)), Some(part(20, Pace::Over)))) - two, design::SM + card_kit::NOTE_LINE);
    }

    #[test]
    fn the_line_under_the_field_names_the_two_windows_that_press_most_and_the_card_order_breaks_a_tie() {
        let said = |five: Option<Part>, week: Option<Part>, month: Option<Part>| Said { five, week, month, resets: None, old: None };
        let names = |said: &Said| pressing(said, 2).iter().map(|(label, part)| format!("{label} {}", part.percent)).collect::<Vec<_>>();
        assert_eq!(names(&said(Some(part(46, Pace::On)), Some(part(71, Pace::On)), None)), ["Week 71", "5h 46"], "the week presses more, so it is first");
        assert_eq!(names(&said(Some(part(71, Pace::On)), Some(part(71, Pace::On)), None)), ["5h 71", "Week 71"], "as used as each other: the card's order");
        assert_eq!(names(&said(None, Some(part(71, Pace::On)), None)), ["Week 71"], "a window that was not told is not there");
        assert_eq!(names(&said(Some(part(0, Pace::Under)), None, None)), ["5h 0"]);
        assert!(names(&said(None, None, None)).is_empty());
        assert_eq!(
            names(&said(Some(part(10, Pace::On)), Some(part(20, Pace::On)), Some(part(90, Pace::On)))),
            ["Month 90", "Week 20"],
            "three windows are told and only the two that press are named"
        );
        assert_eq!(pressing(&said(Some(part(10, Pace::On)), Some(part(20, Pace::On)), None), 1).len(), 1);
    }

    #[test]
    fn a_month_is_told_after_the_week_and_has_its_own_words() {
        let said = Said { five: None, week: None, month: Some(part(8, Pace::On)), resets: None, old: None };
        assert_eq!(pressing(&said, 2).iter().map(|(label, _)| *label).collect::<Vec<_>>(), ["Month"]);
        assert_eq!(told(&said).len(), 1);
        assert_eq!((Which::Month.title(), Which::Month.short()), ("Monthly limit", "Month"));
        let all = Said { five: Some(part(46, Pace::On)), week: Some(part(71, Pace::On)), month: Some(part(8, Pace::On)), resets: None, old: None };
        assert_eq!(height(&all) - height(&Said { month: None, ..all.clone() }), design::SM + BLOCK, "a block for the month, counted as the others are");
    }

    #[test]
    fn the_head_says_its_age_while_it_waits_that_it_asks_and_why_it_could_not() {
        assert_eq!(head_note("Codex", None, Some("4m ago"), None), Some("Updated 4m ago".to_string()), "an agent that cannot be asked says its age");
        assert_eq!(head_note("Codex", None, Some("4m ago"), Some(&Ask::Idle)), Some("Updated 4m ago".to_string()));
        assert_eq!(head_note("Codex", None, None, Some(&Ask::Idle)), None);
        assert_eq!(head_note("Codex", None, Some("4m ago"), Some(&Ask::Asking)), Some("Asking Codex\u{2026}".to_string()));
        assert_eq!(head_note("Codex", None, Some("4m ago"), Some(&Ask::Failed("Codex did not answer".to_string()))), Some("Codex did not answer".to_string()));
        // The plan comes before the age, and says itself where the age is not known; asking and failing still take the line whole.
        assert_eq!(head_note("Codex", Some("plus"), Some("4m ago"), None), Some("Plus plan \u{b7} Updated 4m ago".to_string()));
        assert_eq!(head_note("Codex", Some("pro"), None, None), Some("Pro plan".to_string()));
        assert_eq!(head_note("Codex", Some("plus"), Some("4m ago"), Some(&Ask::Asking)), Some("Asking Codex\u{2026}".to_string()));
        assert_eq!(head_note("Codex", Some("  "), Some("4m ago"), None), Some("Updated 4m ago".to_string()), "a plan of blanks is no plan");
    }

    #[test]
    fn the_plan_is_the_agents_word_with_a_capital() {
        assert_eq!(plan_words(Some("plus")), Some("Plus plan".to_string()));
        assert_eq!(plan_words(Some("Free")), Some("Free plan".to_string()));
        assert_eq!(plan_words(Some("")), None);
        assert_eq!(plan_words(None), None);
        assert_eq!(plan_words(Some("\u{e9}quipe")), Some("\u{c9}quipe plan".to_string()), "a letter with an accent is one letter");
    }

    #[test]
    fn a_window_that_resets_now_says_so() {
        let mut now = part(40, Pace::On);
        now.resets_in = "now".to_string();
        assert_eq!(resets_words(&now), "Resets now");
        assert_eq!(resets_words(&part(40, Pace::On)), "Resets in 3h 30m");
    }
}

#[cfg(test)]
mod forecast_tests;
#[cfg(test)]
mod seconds_one_tests;
