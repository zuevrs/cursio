//! The card of ONE agent's plan limits (`design39_rich_cards_modes_limits_hover`, the owner's picture b01 of MonoCode, and the compact usage that he confirmed on 12-16, his A1566): the agent's mark and name with
//! its plan quietly after the name and the sign that asks again at the right, then a section for each window it told, the one that presses most first (`Said::ranked`, the order of the foot of the tab list's own
//! figure): ONE figure at the left of a line, `N% used` (or `N% left` where the person asked the bars to say that), and when the window resets at its right (`Resets in 6d 3h`), under the line a thin bar that is
//! filled as far as the figure says, in the tone of the ring that the foot of the tab list draws for the same window, and under the bar, muted, the period (`Weekly`, `5-hour`, `Monthly`, the month being where a plan
//! has one in the week's place: Codex on Free and Go) with the word for a window that is going; a window that is used up faster than its time passes has under them one dim line of when it is full at that pace
//! (`pace`). The sections stand in no frame of their own, and a hairline is between two of them; when the agent told them is said once, under all of them at the right (`Updated 4m ago`, or that it is being asked, or
//! why asking went wrong). It is made of the kit (`card_kit`) and of what `limits::Said` already says, so the foot's card of the Usage panel, the list beside the plan's row of the Thread's menu and the plan part of an
//! agent's page in Settings draw the same sections, and a number is said in one place.
//!
//! The quiet lines of the plan (the foot of the tab list, the line under the field) say the section that comes first as ONE figure with its ring and its period beside it (`headline`,
//! `headline_figure`): `8% wk` of the week and `8% 5h` of the 5 hours are not the same thing.
//!
//! The bar is a fill in the tone of its ring (`ring_tone`): the small words' own ink while the plan is far from used up, the words' `warn` and `danger` by the same level as the rail's bars (`rail::Level`), and the
//! quietest ink where the numbers are old; never the accent. (The bars of an account in Settings keep the dots' tokens: `meter`.) The card reaches no
//! network: the agent told these numbers a while ago and the card says how long (`Updated 4m ago`). The agents that can be asked again, Codex, Antigravity and Cursor Agent (`limits::can_ask`), have a refresh
//! sign at the head's right end (`sign`): a press asks Codex's own server, or the own CLI of Antigravity or of Cursor Agent, once, and the head says that it is asking, or why it could not (`head_note`). Claude Code tells its limits
//! in its status line and has nothing to ask, so its card has no sign. An agent that has told nothing yet has the head, the sign and one plain line of what stands in the way (`plain`).

use super::card_kit::{self, Lead, Row};
use crate::design::{self, Tone};
use crate::limits::at_hand::{self, Kind, Outcome};
use crate::limits::{Ask, Limits, Pace, Part, Period, Said, Share};
use crate::rail::Level;
use crate::scale::px;
use crate::sessions::Product;
use crate::theme::Theme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::{AnyElement, Div, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement, SharedString, Styled, div};
use crate::design::{Form, Shaped};

mod pace;

/// How tall the bar of a window is: a thin one, as thin as the ring that stands for the same window at the foot of the tab list.
pub const BAR: f32 = 4.0;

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
}

/// The window of a period in full: the name of its section in the card, and of the window in what a screen reader says.
pub fn title(period: Period) -> &'static str {
    match period {
        Period::Five => tr!("5-hour limit"),
        Period::Week => tr!("Weekly limit"),
        Period::Month => tr!("Monthly limit"),
    }
}

/// The window as the label of a small meter says it (the bars of an account in Settings).
pub fn short(period: Period) -> &'static str {
    match period {
        Period::Five => tr!("5h"),
        Period::Week => tr!("Week"),
        Period::Month => tr!("Month"),
    }
}

/// The period as the word that leads a window's line in the card (`Weekly \u{b7} Resets in 6d 3h`): one word, where `title` is the window in full.
pub fn period_word(period: Period) -> &'static str {
    match period {
        Period::Five => tr!("5-hour"),
        Period::Week => tr!("Weekly"),
        Period::Month => tr!("Monthly"),
    }
}

/// The period as the quiet lines of the plan say it beside a figure, in a word or two that stands next to the number and is never left to wrap away from it (`8% wk`, `78% 5h`).
pub fn tag(period: Period) -> &'static str {
    match period {
        Period::Five => tr!("5h"),
        Period::Week => tr!("wk"),
        Period::Month => tr!("mo"),
    }
}

/// How long a window of this period stands for, in seconds.
fn span_of(period: Period) -> u64 {
    period.span().max(0) as u64
}

/// The plan's name as the agent says it, with a capital (`plus` is `Plus`): none where the agent said nothing or only blanks.
pub fn plan_name(plan: Option<&str>) -> Option<String> {
    let plan = plan?.trim();
    let mut letters = plan.chars();
    let first = letters.next()?;
    Some(format!("{}{}", first.to_uppercase(), letters.as_str()))
}

/// The plan as a person reads it where nothing else says whose it is: its name and the word `plan` (`plus` is `Plus plan`), none where the agent said nothing or only blanks.
pub fn plan_words(plan: Option<&str>) -> Option<String> {
    plan_name(plan).map(|plan| tr_f!("{plan} plan", plan = plan))
}

/// The words under the agent's name in a head: the plan where the agent says it, then when it told (`Plus plan \u{b7} Updated 4m ago`), while Codex is being asked that it is
/// (`Asking Codex...`), and when asking went wrong what went wrong in its place (it is for half a minute, and then the age is back). One line, whatever it says: the card's height
/// is counted before it opens (`height`). A place that has the agent's name above it says the plan by its name alone (`card_note`).
pub fn head_note(name: &str, plan: Option<&str>, updated: Option<&str>, ask: Option<&Ask>) -> Option<String> {
    words_under_name(name, plan_words(plan), updated, ask)
}

/// The words under the agent's name in the head of its usage card, where the name is the title: the same as `head_note` but the plan stands by its name alone (`Plus \u{b7} Updated 4m ago`).
pub fn card_note(name: &str, plan: Option<&str>, updated: Option<&str>, ask: Option<&Ask>) -> Option<String> {
    words_under_name(name, plan_name(plan), updated, ask)
}

fn words_under_name(name: &str, plan: Option<String>, updated: Option<&str>, ask: Option<&Ask>) -> Option<String> {
    match ask {
        Some(Ask::Asking) => Some(tr_f!("Asking {name}\u{2026}", name = name)),
        Some(Ask::Failed(words)) => Some(on_the_line(words)),
        _ => {
            let words: Vec<String> = plan.into_iter().chain(updated.map(|ago| tr_f!("Updated {ago}", ago = ago))).collect();
            (!words.is_empty()).then(|| words.join(" \u{b7} "))
        }
    }
}

/// How many chars a quiet line of the card holds at the most. A line that does not wrap is a floor under the width of the menu that holds it (the menu measures it as one line), so what an
/// agent said is cut here, with an ellipsis, rather than left to stand out of the card at its right.
const LINE_MOST: usize = 44;

/// `words` as one line of the card: the start of them that fits, with an ellipsis where they are longer.
fn on_the_line(words: &str) -> String {
    if crate::graphemes::head(words, LINE_MOST).len() == words.len() {
        return words.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(words, LINE_MOST - 1).trim_end())
}

/// The sign that asks the agent for its limits again: a refresh arrow at the head's right end. It waits (not pressable) while a question is out, and `stem` names it for a script
/// (`{stem}-refresh`). A press asks Codex through `limits::ask_now` (`who` is the agent's name as the window says it) and looks at the window again at once, so that the head says
/// it is asking, and again when the answer has come or has not, so that it says what the answer was: the card reads `limits::said_for` and `limits::ask_state` at each frame.
pub fn sign(stem: &str, who: &str, asking: bool, on: Tone, theme: Theme) -> AnyElement {
    let name = format!("{stem}-refresh");
    sign_of(super::icon_button(SharedString::from(name.clone()), crate::assets::RELOAD, theme), name, who, asking, on, false)
}

/// The same sign for the line of a list (`workspace/list_limits.rs`): the small button, drawn 16 points and found in 24, that does not pass its press on to the line it stands in.
pub fn sign_small(stem: &str, who: &str, asking: bool, on: Tone, theme: Theme) -> AnyElement {
    let name = format!("{stem}-refresh");
    sign_of(super::small_button(SharedString::from(name.clone()), crate::assets::RELOAD, theme), name, who, asking, on, true)
}

fn sign_of(button: super::IconButton, name: String, who: &str, asking: bool, on: Tone, in_a_line: bool) -> AnyElement {
    let who = who.to_string();
    let button = button
        .on(on)
        .disabled(asking)
        .tip(if asking { tr!("Asking") } else { tr!("Refresh") }, None)
        .when(in_a_line, |button| button.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()))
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

/// The colour of a window's bar where it is a dot's: a DOT token by how full the window is and whether it goes faster than its time (the rail's levels). The bars of an account in Settings are this.
pub fn bar_tone(part: &Part, theme: &Theme) -> Hsla {
    match Level::of(part) {
        Level::Danger => theme.danger,
        Level::Warn => theme.waiting,
        Level::Ok => theme.done,
    }
}

/// The ink of a ring that stands for a window and of the bar of the card that stands for the same one: the small words' own ink while all is well (a plan far from used up is no news, so it is no green and no
/// accent), the words' pair where the plan is going (`warn`, `danger`, by the rail's levels), and the quietest ink where the numbers are old (`stale`), so that old numbers are not read as live ones.
pub fn ring_tone(level: Level, stale: bool, theme: &Theme) -> Hsla {
    match level {
        _ if stale => theme.text_faint,
        Level::Ok => theme.text_dim,
        Level::Warn => theme.warn,
        Level::Danger => theme.danger,
    }
}

/// A window's bar: a thin pill, the track a shade over what it stands on and the fill in the window's token. `width` is a fixed one for the quiet line under the field, none for the
/// card's, which is as wide as its block.
pub fn meter(part: &Part, width: Option<f32>, height: f32, on: Tone, theme: &Theme) -> Div {
    meter_in(part, width, height, bar_tone(part, theme), on, theme)
}

/// A bar filled as far as the window says (`Part::shown_fill`) in `tone`.
fn meter_in(part: &Part, width: Option<f32>, height: f32, tone: Hsla, on: Tone, theme: &Theme) -> Div {
    div()
        .when_some(width, |this, width| this.w(px(width)).flex_none())
        .when(width.is_none(), |this| this.w_full())
        .h(px(height))
        .shaped(Form::Round)
        .bg(design::pressed(theme, on))
        .child(div().h_full().w(gpui_kit::relative(part.shown_fill().clamp(0.0, 1.0))).shaped(Form::Round).bg(tone))
}

/// The figure of a window as the quiet lines of the plan say it (the foot of the tab list and the line under the field): what is used (`62%`), or what is left where the person asked the bars to say that
/// (`38% left`, `limits_left`). The rule that draws a figure in the ink of a warning goes by what is used.
pub fn figure(percent: u32, left: bool) -> String {
    if left { tr_f!("{percent}% left", percent = 100u32.saturating_sub(percent)) } else { format!("{percent}%") }
}

/// How full the ring beside a figure is: what is used, or what is left where the bars say that, as the figure beside it says. A window that used nothing is an empty ring and says `0%`, and a window that
/// is used up is a full one: the ring is made of the figure and never of what the agent said before it was cut to a whole percent, so the two cannot differ (`figures::ring_step`).
pub fn ring_share(percent: u32, left: bool) -> f64 {
    f64::from(if left { 100u32.saturating_sub(percent) } else { percent.min(100) })
}

/// The agent's mark for the quiet lines of the plan, flat as the marks of the list are: its logo at the small size of an icon in `ink`, or its letters at `size` where it has no logo.
pub fn mark(who: &str, ink: Hsla, size: f32) -> AnyElement {
    match crate::mark::auto_logo(who) {
        Some(path) => crate::workspace::glyph(path, super::ICON_SMALL, ink).into_any_element(),
        None => div().flex_none().text_size(px(size)).text_color(ink).child(SharedString::from(crate::rail::monogram(who))).into_any_element(),
    }
}

/// What the quiet lines of the plan (the foot of the tab list, the line under the field) say of ONE agent: the window that presses most, with its period (`Said::pressing`, the one rule for it: the figure, the
/// ring and the period are all that window's, whichever way the bars are asked to say it), how much of it is used, and how the plan stands by the worst of ALL its windows, so that a window that is going faster
/// than its time is not left unsaid where another is more used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Headline {
    pub period: Period,
    /// How much of the window is used, in whole per cent as the card says it.
    pub percent: u32,
    pub level: Level,
}

/// The headline of a plan. None where no window was told. A window that was told and used nothing is a headline of `0%` (a figure of 0 is a figure).
pub fn headline(said: &Said) -> Option<Headline> {
    let share = said.pressing()?;
    let level = said.shares().into_iter().map(|share| Level::of(share.part)).fold(Level::Ok, |worst, level| match (worst, level) {
        (Level::Danger, _) | (_, Level::Danger) => Level::Danger,
        (Level::Warn, _) | (_, Level::Warn) => Level::Warn,
        _ => Level::Ok,
    });
    Some(Headline { period: share.period, percent: share.part.percent, level })
}

/// How big the ring beside a figure is: the size of the agent's mark, so that the two read as a pair.
pub const RING: f32 = super::ICON_SMALL;

/// The quiet lines' figure of a headline, in one box that never breaks: the ring of how much is used, the figure (`8%`) and the period it is of (`wk`) right after it. A figure that warns is drawn in `ink` and
/// in the medium weight, so that it does not rest on its colour alone (the ring says how full the window is by its shape, and the words of a screen reader say it too). `period_ink` is the quiet ink of the period.
/// The parts are named `{stem}-ring`, `{stem}-window-0` (the figure) and `{stem}-period` for a script.
pub fn headline_figure(head: &Headline, left: bool, size: f32, ink: Hsla, period_ink: Hsla, stem: &str) -> Div {
    let ring = div().flex_none().size(px(RING)).child(crate::widgets::ring(ring_share(head.percent, left), RING, ink));
    let ring = crate::probe::named(ring, {
        let name = format!("{stem}-ring");
        move || name
    });
    div().flex_none().flex().items_center().gap(px(design::XS)).text_size(px(size)).child(ring).child(headline_words(head, left, size, ink, period_ink, stem))
}

/// What `headline_figure` says beside its ring, for a place that draws the ring itself (the strip at the foot of the tab list has the agent's mark in the middle of a ring of its own): the figure and the
/// period right after it, in one box that never breaks, the figure in `ink` and the medium weight where the plan warns. Named `{stem}-window-0` and `{stem}-period`.
pub fn headline_words(head: &Headline, left: bool, size: f32, ink: Hsla, period_ink: Hsla, stem: &str) -> Div {
    let named = |part: &str, element: Div| {
        let name = format!("{stem}-{part}");
        crate::probe::named(element, move || name)
    };
    let said = div().flex_none().text_color(ink).when(head.level != Level::Ok, |this| this.font_weight(crate::theme::medium())).child(SharedString::from(figure(head.percent, left)));
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(design::XS))
        .text_size(px(size))
        .child(named("window-0", said))
        .child(named("period", div().flex_none().text_color(period_ink).child(tag(head.period))))
}

/// The windows of a plan, as they are said: the one that presses most first (`Said::ranked`).
fn told(said: &Said) -> Vec<Share<'_>> {
    said.ranked()
}

struct Group<'a> {
    name: Option<&'a str>,
    windows: Vec<Share<'a>>,
}

/// Keep the same periods aligned across model groups. Show an unlabelled period
/// only when no group supplied it, so the compact summary never becomes another bar.
fn groups(said: &Said) -> Vec<Group<'_>> {
    const OTHER: &str = tr_const!("Other models");
    let mut groups = Vec::new();
    for (name, pool) in &said.pools {
        let name = if name == OTHER { tr!(OTHER) } else { name.as_str() };
        groups.push(Group { name: Some(name), windows: pool.shares() });
    }
    let mut windows = told(said);
    windows.retain(|share| !said.pools.iter().any(|(_, pool)| pool.part(share.period).is_some()));
    if !windows.is_empty() {
        groups.push(Group { name: None, windows });
    }
    groups
}

/// What resting the pointer on one of the quiet lines of the plan says of each window the agent told (the foot of the tab list, the line under the field): a line in the card's own words and the window's
/// language (`5-hour limit: 85% used · Resets in 1h (13:58)`), the one that presses most first. The window is said used or left as the figure of the line says it (`block_words`), so that a tip never gives the
/// number of the figure another meaning.
pub fn window_lines(said: &Said, left: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for group in groups(said) {
        lines.extend(group.name.map(str::to_string));
        lines.extend(group.windows.into_iter().map(|share| {
            let head = block_words(share.part, left);
            format!("{}: {head} \u{b7} {}", title(share.period), resets_line(share.part))
        }));
    }
    lines
}

/// The word that says a window is going, for what is read and for the card, where the figure's colour is not seen: `Limit reached` from the whole, `Almost used up` from nine in ten, `Running low` from three in four
/// (the rail's own levels: `Level::of`). None under that, and a window that goes faster than its time says it in its own line (`pace`, `unexplained`).
pub fn state_word(part: &Part) -> Option<&'static str> {
    match part.percent {
        100.. => Some(tr!("Limit reached")),
        90.. => Some(tr!("Almost used up")),
        75.. => Some(tr!("Running low")),
        _ => None,
    }
}

/// One window as a screen reader says it, in the direction of the figure beside it and with its period in full: `Weekly limit: 8% used. Resets in 6d 9h (Tue 08:59)`, and `Weekly limit: 92% left`
/// where the bars say what is left. A window that is going says so after it, in words.
pub fn window_spoken(share: Share<'_>, left: bool) -> String {
    let mut words = vec![format!("{}: {}", title(share.period), block_words(share.part, left)), resets_line(share.part)];
    words.extend(state_word(share.part).map(str::to_string));
    words.join(". ")
}

/// What a screen reader says of a plan's quiet line: the agent, each window it told (the one that presses most first, as the figure is), and how long ago it told them where that is long ago. Said in the
/// direction of the figure (`left`), so that a number is never read as used where the eye reads it as left.
pub fn spoken(who: &str, said: &Said, left: bool) -> String {
    let mut words = vec![who.to_string()];
    for group in groups(said) {
        words.extend(group.name.map(str::to_string));
        words.extend(group.windows.into_iter().map(|share| window_spoken(share, left)));
    }
    words.extend(updated_line(said));
    words.join(". ")
}

/// How long ago the agent told the numbers, in the words the card's head has, where that is long ago.
pub fn updated_line(said: &Said) -> Option<String> {
    said.age().map(|ago| tr_f!("Updated {ago}", ago = ago))
}

/// How long ago the numbers were told as the quiet lines say it, after a window's figure and its period (`62% 5h \u{b7} 12m ago`): the dot keeps the age from being read as one more period.
pub(crate) fn old_words(age: &str) -> String {
    format!("\u{b7} {age}")
}

/// The tooltip of one of the quiet lines of the plan: `title`, a small line under it for each window (`window_lines`), and last, under all of them, how long ago it was told (`updated_line`). A tip
/// sets a newline as a space, so each window is a line of its own of the tip's small print, as the ring of the context has its figures.
pub fn tip_of(title: String, said: &Said, left: bool, theme: Theme) -> impl Fn(&mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static {
    crate::widgets::tip_stack_of(vec![(SharedString::from(title), None)], window_lines(said, left), updated_line(said).map(SharedString::from), theme)
}

/// What a window's section says of how much: ONE figure, `42% used`, and where the person asked the bars to say what is left (`limits_left`), `58% left`. The bar under it is filled as far as this
/// says (`Part::shown_fill`), and the other number is never beside it: a second figure of the same window is one more thing to read and to disagree with.
pub(crate) fn block_words(part: &Part, left: bool) -> String {
    if left { tr_f!("{percent}% left", percent = 100u32.saturating_sub(part.percent)) } else { tr_f!("{percent}% used", percent = part.percent) }
}

/// The words after `Resets`: `in 3h 30m`, `now` when it is time, and, where the agent's time is not a time (nothing says when), that it is not known: never a time that is made up.
fn resets_words(part: &Part) -> String {
    if part.resets_in == "now" {
        tr!("Resets now").to_string()
    } else if part.resets_in.trim().is_empty() {
        tr!("Reset time unknown").to_string()
    } else {
        tr_f!("Resets in {time}", time = part.resets_in)
    }
}

/// When a window resets as the card says it: the words (`Resets in 3h 30m`) and, where the time of the clock is known and the reset is not here already, the clock after them (`(17:00)`).
fn resets_line(part: &Part) -> String {
    let words = resets_words(part);
    if part.at.trim().is_empty() || part.resets_in == "now" || part.resets_in.trim().is_empty() { words } else { format!("{words} ({})", part.at) }
}

/// The room between the parts of a window's section: its line of figure and reset time, its bar, and the period under it.
const SECTION_GAP: f32 = design::XS + 2.0;

/// How tall a window's section is while the figure and the reset time stand on one line, counted high: that line, the bar and the muted line of the period under it, with the room between them. A section whose
/// reset time may not fit beside its figure has a line more (`lines_more`).
const SECTION: f32 = card_kit::TITLE_LINE + SECTION_GAP + BAR + SECTION_GAP + card_kit::NOTE_LINE;

/// From how many chars the figure and the reset time of a section together (`Resets in 6d 3h (Tue 08:59)` and `48% used`) may not fit side by side in the card's width and are counted as two lines: the clock goes
/// whole to the next line then. The card is told how tall it is before it opens (`height`), so a section that might wrap is counted as one that does and never as one that is short. A language whose word for
/// `used` is long (Russian) is the one that crosses it.
const WRAPS_AT: usize = 40;

/// The ink of the figure of a window: the text's own where all is well, and the words' pair (`warn`, `danger`) where the window is going, as a WORD is (the dots' tokens are for the dot).
fn figure_ink(level: Level, theme: &Theme) -> Hsla {
    match level {
        Level::Ok => theme.text,
        Level::Warn => theme.warn,
        Level::Danger => theme.danger,
    }
}

/// What a window's section says under its bar, muted, in the order that it is read, each with the name that a script knows it by: the period (`Weekly`) and, where the window is going, the word for it (`Almost used
/// up`, so that it is said without the ink). When it resets is not here: it stands beside the figure (`resets_line`), and where nothing says when, its words say that it is not known.
fn beneath_words(share: Share<'_>) -> Vec<(&'static str, String)> {
    let mut words = vec![("title", period_word(share.period).to_string())];
    words.extend(state_word(share.part).map(|word| ("state", word.to_string())));
    words
}

/// How many lines beyond the first the line of the figure and the reset time of a section may need in the width of the card (`WRAPS_AT`), counted high.
fn lines_more(share: Share<'_>) -> usize {
    let figure = block_words(share.part, crate::limits::showing_left()).chars().count();
    usize::from(figure + resets_line(share.part).chars().count() > WRAPS_AT)
}

/// The room between two parts of the words under a bar: the middle dot that separates them stands in the middle of it.
const DOT_ROOM: f32 = 10.0;

/// The middle dot at the left of a part of a section's words, outside the part's own box (see `window_block`).
fn dot_before_part(theme: &Theme) -> Div {
    div().absolute().top(px(0.0)).left(px(-(DOT_ROOM / 2.0 + 1.5))).text_color(theme.text_faint).child("\u{b7}")
}

/// The room between the words of a reset time and its clock: the width of one space.
const CLOCK_ROOM: f32 = 3.0;

/// One part of the words of a section, as a unit that is not broken inside. A reset time with its clock (`Resets in 6d 3h (Tue 08:59)`) is two of them side by side, so that where the card is narrow the clock
/// goes whole to the next line and its last number is never left alone on one.
fn unit_of(text: String) -> Div {
    let unit = div().relative().min_w_0();
    let cut = text.rsplit_once(" (").filter(|(_, clock)| clock.ends_with(')')).map(|(words, clock)| (words.to_string(), format!("({clock}")));
    match cut {
        Some((words, clock)) => unit.flex().flex_wrap().gap_x(px(CLOCK_ROOM)).child(SharedString::from(words)).child(SharedString::from(clock)),
        None => unit.child(SharedString::from(text)),
    }
}

/// One window as a section, the `at`th of those the agent told: its ONE figure at the left of the first line (`11% used`) and when it resets at the right of the same line (`Resets in 6d 3h`, and the clock after it, going
/// whole to a second line where there is no room), under them the thin bar, filled as far as the figure says and in the tone of the window's ring (`ring_tone`, quiet where the numbers are `stale`), and under the bar, muted,
/// the period (`Weekly`) with, where the window is going, the word for it (`state_word`). Where the pace says when the window is full (`full_in_of`) that is one dim line under all of these. The section is named
/// `{stem}-{at}` and its parts `{stem}-{at}-used`, `-resets`, `-bar`, `-title` (the period), `-state` and `-pace`: a script reads the first window as the first section, whichever window it is. It stands in no frame of
/// its own, and a reader finds it as a meter with the window's name and the figure's words.
fn window_block(at: usize, share: Share<'_>, pool: Option<&str>, stem: &str, stale: bool, on: Tone, theme: &Theme) -> AnyElement {
    let Share { period, part } = share;
    let id = format!("{stem}-{at}");
    let name = |part: &str, element: Div| {
        let name = if part.is_empty() { format!("{stem}-{at}") } else { format!("{stem}-{at}-{part}") };
        crate::probe::named(element, move || name)
    };
    let left = crate::limits::showing_left();
    let level = Level::of(part);
    let ink = figure_ink(level, theme);
    let figure = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(design::XS))
        .text_size(px(card_kit::TITLE))
        .line_height(px(card_kit::TITLE_LINE))
        .font_weight(crate::theme::medium())
        // The mark of a window that is used up faster than its time passes: a dot of the one token that says it, before the figure.
        .when(part.pace == Pace::Over, |this| this.child(crate::widgets::dot(theme.waiting, 5.0)))
        .child(name("used", div().text_color(ink).child(SharedString::from(block_words(part, left)))));
    // When it resets stands at the right of the figure's line, in the quiet ink. It is one unit that does not break, except that the clock goes whole to the next line where there is no room for both.
    let resets = name(
        "resets",
        div()
            .flex_1()
            .min_w_0()
            .pt(px(2.0))
            .flex()
            .justify_end()
            .text_right()
            .text_size(px(card_kit::NOTE))
            .line_height(px(card_kit::NOTE_LINE))
            .text_color(theme.text_dim)
            .child(unit_of(resets_line(part)).justify_end()),
    );
    let top = div().w_full().flex().items_start().justify_between().gap(px(design::SM)).child(figure).child(resets);
    let bar = name("bar", meter_in(part, None, BAR, ring_tone(level, stale, theme), on, theme));
    // Each part is a unit that does not break. The dot between two parts hangs at the left of the part that follows it, outside its box and in the room that the gap leaves: where that part begins a line the dot is
    // outside the words' box and is cut, so that no line of the words ends or begins with a dot.
    let beneath = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_wrap()
        .gap_x(px(DOT_ROOM))
        .overflow_hidden()
        .text_size(px(card_kit::NOTE))
        .line_height(px(card_kit::NOTE_LINE))
        .text_color(theme.text_dim)
        .children(beneath_words(share).into_iter().enumerate().map(|(place, (part_name, text))| {
            let unit = unit_of(text);
            let unit = if part_name == "state" { unit.text_color(ink).font_weight(crate::theme::medium()) } else { unit };
            let unit = if place == 0 { unit } else { unit.child(dot_before_part(theme)) };
            name(part_name, unit)
        }));
    // One dim line, never a second row of numbers: the same size and ink as the words above it, and cut with an ellipsis rather than wrapped where the card is narrow.
    let line = full_in_of(period, part).map(|full| {
        name(
            "pace",
            div().w_full().min_w_0().truncate().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(theme.text_faint).child(SharedString::from(pace::words(full))),
        )
    });
    let section = div().id(SharedString::from(id.clone())).w_full().min_w_0().flex().flex_col().gap(px(SECTION_GAP)).child(top).child(bar).child(beneath).children(line);
    let section = crate::probe::named(section, move || id);
    // A reader hears the window by name and the figure by its direction, then when it resets: the section is a meter of 0 to 100, whose value is what the figure says.
    let label = match pool {
        Some(pool) => SharedString::from(format!("{pool} · {}", title(period))),
        None => SharedString::from(title(period)),
    };
    let section = section
        .role(gpui_kit::Role::Meter)
        .aria_label(label)
        .aria_value(SharedString::from(format!("{}. {}", block_words(part, left), resets_line(part))))
        .aria_min_numeric_value(0.0)
        .aria_max_numeric_value(100.0)
        .aria_numeric_value(f64::from(part.shown_percent()));
    // The test seam keeps the node, so that a test can read what a reader is offered (inert outside a test).
    #[cfg(test)]
    let section = gpui_kit::TestSupportExt::test_support(section);
    section.into_any_element()
}

/// The windows that the agent told as sections, one for each, the one that presses most first (each with its own pace line where the pace says when it is full), a hairline between two of them, and under
/// them one quiet line where a window goes faster than its time and there is no pace line to say what that comes to: what `body` draws under its head, and what a place that has a head of its own (the
/// card of an agent in Settings) draws under that head. Parts are named `{stem}-{at}...` (`window_block`).
pub fn windows(said: &Said, stem: &str, on: Tone, theme: &Theme) -> Vec<AnyElement> {
    let stale = said.age().is_some();
    let mut column = Vec::new();
    let mut at = 0;
    for group in groups(said) {
        if at > 0 {
            column.push(card_kit::hairline(theme, on, 0.0).into_any_element());
        }
        if let Some(name) = group.name {
            let label = div().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE))
                .font_weight(crate::theme::medium()).text_color(theme.text_dim).child(SharedString::from(name.to_string()));
            let id = format!("{stem}-pool-{at}");
            column.push(crate::probe::named(label, move || id).into_any_element());
        }
        let sections = group.windows.into_iter().map(|share| {
            let section = window_block(at, share, group.name, stem, stale, on, theme);
            at += 1;
            section
        }).collect();
        column.extend(card_kit::between(sections, |_| card_kit::hairline(theme, on, 0.0).into_any_element()));
    }
    if unexplained(said) {
        column.push(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(design::XS + 1.0))
                .text_size(px(card_kit::NOTE))
                .line_height(px(card_kit::NOTE_LINE))
                .text_color(theme.text_faint)
                .child(crate::widgets::dot(theme.waiting, 5.0))
                .child(div().min_w_0().truncate().child(SharedString::from(tr!("Used up faster than the time passes"))))
                .into_any_element(),
        );
    }
    column
}

/// The words at the foot of the card, once for the whole card: when the agent told (`Updated 4m ago`), while it is being asked that it is (`Asking Codex...`), and when asking went wrong what went wrong in their place.
/// None where nothing is known of either.
pub fn foot_note(name: &str, updated: Option<&str>, ask: Option<&Ask>) -> Option<String> {
    words_under_name(name, None, updated, ask)
}

/// The card's body, without a frame (the caller's menu or card has one): the head (the agent's mark and name, its plan quietly after the name, and at the right end the sign that asks again), a section for each
/// window told, a quiet line where a window goes faster than its time and says no more, and, once, at the right of the last line, when the agent told (`foot_note`). `mark` is the agent's own mark (the caller draws
/// it: the card never draws a logo of its own), `tail` the buttons that stand at the head's right end (the refresh `sign`, the way back), `stem` names the parts for a script (`{stem}-head`, `{stem}-0`, `{stem}-updated`,
/// ...), and `on` is the tone of what the card stands on.
pub fn body(facts: Facts<'_>, mark: AnyElement, tail: Vec<AnyElement>, stem: &str, on: Tone, theme: &Theme) -> Div {
    let Facts { name, said, updated, ask, plan } = facts;
    let mut head = Row::new(Lead::Mark(mark), name.to_string()).parts(format!("{stem}-head"));
    // The plan stands on the line of the name, after it and quieter (`note_beside`): the card has one line of head and not two, and where the agent does not say its plan nothing stands there.
    if let Some(plan) = plan_name(plan.as_deref()) {
        head = head.note(plan).note_beside();
    }
    if !tail.is_empty() {
        head = head.tail(div().flex().items_center().gap(px(design::XS)).children(tail));
    }
    let foot = foot_note(name, updated.as_deref(), ask.as_ref()).map(|words| {
        let words = div().min_w_0().truncate().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(theme.text_faint).child(SharedString::from(words));
        let name = format!("{stem}-updated");
        crate::probe::named(div().w_full().min_w_0().flex().justify_end().child(words), move || name)
    });
    div().w_full().min_w_0().flex().flex_col().gap(px(design::SM)).child(head.build(theme)).children(windows(said, stem, on, theme)).children(foot)
}

/// The card of an agent that has told no numbers: its head with the sign at the right end, one quiet line under it that says what stands in the way (or what the sign does), and under the line the button of the door
/// to a sign-in where the agent asks for one. The line is named `{stem}-unasked`. For the half minute after a failed ask the head says what went wrong, and the line does not say it again beside it.
#[allow(clippy::too_many_arguments)]
pub fn plain(name: &str, ask: &Ask, mark: AnyElement, tail: Vec<AnyElement>, stem: &str, theme: &Theme, words: String, door: Option<AnyElement>) -> Div {
    let mut head = Row::new(Lead::Mark(mark), name.to_string()).parts(format!("{stem}-head"));
    let note = card_note(name, None, None, Some(ask));
    let words = on_the_line(&words);
    let again = note.as_deref() == Some(words.as_str());
    if let Some(note) = note {
        head = head.note(note);
    }
    if !tail.is_empty() {
        head = head.tail(div().flex().items_center().gap(px(design::XS)).children(tail));
    }
    let line = (!again).then(|| {
        crate::probe::named(
            div().w_full().min_w_0().truncate().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(theme.text_faint).child(SharedString::from(words)),
            {
                let name = format!("{stem}-unasked");
                move || name
            },
        )
    });
    div().w_full().min_w_0().flex().flex_col().gap(px(design::SM)).child(head.build(theme)).children(line).children(door.map(|door| div().w_full().flex().justify_start().child(door)))
}

/// What a press on the card's door does: the window starts the agent's own sign-in in a new tab.
pub type Door = std::rc::Rc<dyn Fn(&mut gpui_kit::Window, &mut gpui_kit::App)>;

/// How wide a menu that holds a plan's card is at the least, so that a window's sentence stands on one line, and at the most (the width of the Thread's own menus).
pub const MENU_MIN: f32 = 300.0;
pub const MENU_MAX: f32 = 320.0;

/// What a place knew of an agent's plan when it opened its card: the reading as the agent told it, and not the words that said it, so that a card that stays open says it afresh by the clock at each frame
/// (`said_at`): a window that has reset is gone from it as it is from the ring, the time to a reset is what is left of it and the age is the age now. What it held stands in where the agent's own numbers are
/// gone from the feed since, while some window of it is still running, and is all of the card where the place is of an account that is not the one in use any more (`Read`).
#[derive(Clone, Debug)]
pub struct Fallback {
    /// What the agent told when the place opened, none where the place has only the words of it.
    pub told: Option<Limits>,
    /// The account that the place was of when it opened, as the Thread's program told it (`Said::account`: the name of the folder of its profile, empty for the person's own login). None where the
    /// program told nothing of it, which is taken to be on the account in use, as before accounts were told apart (`limits::feed_is_of`).
    pub account: Option<String>,
}

impl Fallback {
    /// What the place held, said at `now` as the ring says it: the windows that have not reset, with the time that each has left. None where every window it held has reset, or it held none.
    fn said_at(&self, now: i64) -> Option<Said> {
        crate::limits::said_by(self.told.as_ref()?, now, crate::limits::offset_at)
    }

    /// How long ago the agent told what the place held, at `now`.
    fn age_at(&self, now: i64) -> Option<String> {
        updated_words(self.told.as_ref()?.seen_at, now)
    }

    /// Whether the place held windows at all, whether they have reset since or not.
    fn held_windows(&self) -> bool {
        self.told.as_ref().is_some_and(Limits::has_a_window)
    }
}

/// What the card of an agent reads of the limits for the frame (`read_of`). What the feed holds is of the account in use and of no other (`limits::feed_is_of`), so a card that was opened for a Thread
/// of another account reads none of it: its numbers, its age and its plan are what the place held when it opened (`Fallback`), said by the clock, and there is no sign on it, since a press on the sign asks
/// the account in use and the answer would be put on a card that is of another. Where the place has no account (`Fallback::account`, or no `Fallback` at all) every read is the account in use's, as it always was.
struct Read {
    said: Option<Said>,
    updated: Option<String>,
    plan: Option<String>,
    /// How asking stands, for an agent that can be asked: none for a card that is not of the account in use.
    ask: Option<Ask>,
    /// The card is of an account that is not the one in use: how the agent stands (what asking came to, a sign-in that it asks for) is the account in use's and is not said of it.
    apart: bool,
    /// Windows were told, and every one of them has reset since: the card has no number to say, and says so and not that nothing was read.
    over: bool,
}

/// What the card of `who` reads now, for the account that its place was of (`fallback`); see `Read`.
fn read_of(who: &str, fallback: Option<&Fallback>) -> Read {
    read_at(who, fallback, crate::limits::now())
}

/// `read_of` where what the place held is said by the clock `now`. What the feed holds is said by the clock of the machine, as the ring says it (`limits::said_on`).
fn read_at(who: &str, fallback: Option<&Fallback>, now: i64) -> Read {
    let account = fallback.and_then(|place| place.account.as_deref());
    // What the place held, said by the clock: a window of it that has reset is not there, and nothing is when all of them have. Its age is the age of that, and none where nothing of it is said.
    let own = fallback.and_then(|place| place.said_at(now));
    let own_age = own.as_ref().and(fallback.and_then(|place| place.age_at(now)));
    let own_plan = fallback.and_then(|place| place.told.as_ref()?.plan.clone());
    if !crate::limits::feed_is_of(who, account) {
        let over = own.is_none() && fallback.is_some_and(Fallback::held_windows);
        return Read { said: own, updated: own_age, plan: own_plan, ask: None, apart: true, over };
    }
    let told = crate::limits::shown_on(who, account);
    // The age is of the reading that the card draws, as the ring's is (`Said::old`). A reading that the clock has not reached yet says none (`updated_words`), and the age that the place held is of the
    // reading it knew when it opened: it stands in only where the figures are the place's own too, and never beside the figures of another reading.
    let (said, updated) = match crate::limits::said_on(who, account) {
        Some(said) => (Some(said), told.as_ref().and_then(|told| updated_words(told.seen_at, now))),
        None => (own, own_age),
    };
    let plan = told.as_ref().and_then(|told| told.plan.clone()).or(own_plan);
    let ask = crate::limits::can_ask(who).then(|| crate::limits::ask_state_for(who));
    let over = said.is_none() && (told.as_ref().is_some_and(Limits::has_a_window) || fallback.is_some_and(Fallback::held_windows));
    Read { said, updated, plan, ask, apart: false, over }
}

/// What the card says under its head for an agent that told no numbers, by how it stands (`at_hand::Kind`): one plain line, in the words that the pages already have. For an agent that is read only by
/// a press the line says what the press does, that it starts the agent: the one thing that the sign costs, and a card has room for no more than a line of it (`state_hint` says the rest).
fn state_line(name: &str, kind: Kind, could: Option<&str>) -> String {
    match kind {
        Kind::Told | Kind::Reading | Kind::NotRead => tr!("Press the sign to read what is left.").to_string(),
        Kind::PressToRead => tr_f!("Press the sign: it starts {who}", who = name),
        Kind::SignIn => tr_f!("Sign in to {who} to refresh", who = name),
        Kind::CouldNot => could.map_or_else(|| tr_f!("{who} did not answer", who = name), str::to_string),
        Kind::NothingCounted => tr_f!("No usage counted yet in {who}", who = name),
    }
}

/// The button of the door: `Sign in`, named `{stem}-sign-in`.
fn door_button(door: &Door, stem: &str, theme: Theme) -> AnyElement {
    let (name, door) = (format!("{stem}-sign-in"), door.clone());
    let button = card_kit::row_button(SharedString::from(name.clone()), tr!("Sign in"), crate::widgets::Kind::Primary, theme).on_click(move |_, window, cx| door(window, cx));
    crate::probe::named(button, move || name).into_any_element()
}

/// What the plain card says of an agent whose windows were told and have all reset since, and what the plan part of its page in Settings says of it: it is not one that was never read, and what it told is not shown as used.
pub const RESET_SINCE: &str = tr_const!("Every window it told has reset since, so none is shown.");

/// What the plain card says under its head. How the agent stands (`state_line`) where it stands in some way that a person can do something about; where it has no such state (an agent that tells its limits on
/// its own, or a card that is of an account that is not the one in use, which says nothing of how the agent stands) that what it told has reset (`Read::over`), else to press the sign where the card has one, and
/// that it is not read where it has none: a card never tells a person to press a sign that it has not got.
fn plain_words(name: &str, kind: Option<Kind>, could: Option<&str>, over: bool, signed: bool) -> String {
    match kind {
        Some(kind) => state_line(name, kind, could),
        None if over => tr!(RESET_SINCE).to_string(),
        None if signed => state_line(name, Kind::NotRead, None),
        None => state_words(Kind::NotRead).to_string(),
    }
}

/// The card of the plan of the agent `who` as it stands now, read afresh at each frame: the numbers where the agent told them (`body`), and where it has not, its head with the sign and one line of what is the matter
/// (`plain`), and, where the card says that the agent asks for a sign-in (its last answer did) and the place gave a `door`, the button that goes to the agent's own sign-in. It is the one drawing of the foot of the
/// tab list, the line under the field and the chip of the bar; `fallback` is what the place knew when it opened, which is said again by the clock and stands in where the agent's numbers are gone since while a
/// window of it is still running, and is all of the card where the place was of an account that is not the one in use now (`Read`).
pub fn card_for(who: &str, fallback: Option<&Fallback>, door: Option<&Door>, stem: &str, on: Tone, theme: &Theme) -> Div {
    let name = Product::named(who).map_or(who.to_string(), |product| product.name().to_string());
    let mark = crate::welcome_ui::agent_tile(*theme, &name, card_kit::TILE, None).into_any_element();
    let Read { said, updated, plan, ask, apart, over } = read_of(who, fallback);
    let tail: Vec<AnyElement> = ask.iter().map(|ask| sign(stem, who, *ask == Ask::Asking, on, *theme)).collect();
    match said {
        Some(said) => body(Facts { name: &name, said: &said, updated, ask, plan }, mark, tail, stem, on, theme),
        None => {
            // How the agent stands and what its last answer came to are the account in use's: a card of another account has none of it.
            let kind = if apart { None } else { at_hand::kind_of(who, false) };
            let could = match at_hand::outcome_of(who) {
                Some(Outcome::Could(words)) if !apart => Some(words),
                _ => None,
            };
            let door = door.filter(|_| kind == Some(Kind::SignIn)).map(|door| door_button(door, stem, *theme));
            let words = plain_words(&name, kind, could.as_deref(), over, ask.is_some());
            let standing = ask.unwrap_or(Ask::Idle);
            plain(&name, &standing, mark, tail, stem, theme, words, door)
        }
    }
}

/// The item of a menu that is the plan's card of `who`, drawn afresh at each frame (`card_for`) in the theme `live` holds, its parts named from `stem`. It is disabled: the card is no row to pick, and its buttons
/// are its own.
pub fn card_item(who: String, fallback: Option<Fallback>, door: Option<Door>, live: std::rc::Rc<std::cell::Cell<Theme>>, stem: &'static str) -> gpui_kit::component::menu::PopupMenuItem {
    super::menu_item(move |_, _| card_for(&who, fallback.as_ref(), door.as_ref(), stem, Tone::Floating, &live.get())).disabled(true)
}

/// The words of a line that has no numbers (the foot of the tab list and the line under the field): one for each state, the first thing that a person reads there.
pub fn state_words(kind: Kind) -> &'static str {
    match kind {
        Kind::Told => "",
        Kind::Reading => tr!("Reading\u{2026}"),
        Kind::NotRead => tr!("Not read yet"),
        Kind::PressToRead => tr!("Press to read"),
        Kind::SignIn => tr!("Sign in"),
        Kind::CouldNot => tr!("Could not read"),
        Kind::NothingCounted => tr!("Nothing used yet"),
    }
}

/// What resting the pointer on a line that has no numbers says (and what the agent's page in Settings says in the line of its plan): the same plain line that the card has under its head (`state_line`),
/// with the agent's own words where it did not answer. For an agent that is read only by a press it is the sentence of the sign and then what the press costs: the agent starts in the background, and
/// that can take half a minute (a program that is started for the first time, as `limits::at_hand::TELLERS` says).
pub fn state_hint(who: &str, kind: Kind) -> String {
    let name = Product::named(who).map_or(who.to_string(), |product| product.name().to_string());
    if kind == Kind::PressToRead {
        return format!("{} {}", tr!("Press the sign to read what is left."), tr_f!("It starts {who} in the background and can take half a minute.", who = name));
    }
    let could = match at_hand::outcome_of(who) {
        Some(Outcome::Could(words)) => Some(words),
        _ => None,
    };
    state_line(&name, kind, could.as_deref())
}

/// Whether a window is marked as used up faster than its time passes (the dot beside its figure) and has no pace line of its own to say what that comes to: the window's numbers, such as the
/// agent told them, give no clear forecast (`full_in_of`). The card then says the one thing that it always said, once, under the sections.
fn unexplained(said: &Said) -> bool {
    groups(said).into_iter().flat_map(|group| group.windows).any(|share| share.part.pace == Pace::Over && full_in_of(share.period, share.part).is_none())
}

/// How many seconds a length of time stands for as `elapsed::span_fine` writes it in the language that is spoken (`Part::resets_in`): `3d 4h`, `2h 10m`, `35m`, `42s`, and `3д 4ч`, `2ч 10мин` in a
/// Russian window. A piece that is not one of these counts for nothing, and `now` is none. The words of the units are the table's own (`elapsed::span` of one of each), so that what a language writes is
/// what is read in it. The one place that counts these words: the pace line of a window reads them here, and so does the line over the field of a new Thread (`chat_ui::limit_ahead::wait_of`), which
/// looks for the window that resets last.
pub(crate) fn seconds_of(span: &str) -> u64 {
    let units = [86_400_u64, 3_600, 60, 1].map(|each| (crate::elapsed::span(each), each));
    span.split_whitespace()
        .filter_map(|piece| {
            units.iter().find_map(|(one, each)| {
                let number: u64 = piece.strip_suffix(one.trim_start_matches('1'))?.parse().ok()?;
                Some(number * each)
            })
        })
        .sum()
}

/// When a window is full at the pace it has had, where the pace says it (`pace::full_in`): only a window that is marked as going faster than its time (`Pace::Over`, the dot beside its figure), and
/// that the agent told a time to its reset for, which is inside the window's own length. How much of the window's time has passed is what that time leaves of its length. None for `now` (the reset is
/// here or past) and for a text that is no time.
fn full_in_of(period: Period, part: &Part) -> Option<pace::FullIn> {
    let span = span_of(period);
    let left = seconds_of(&part.resets_in);
    if part.pace != Pace::Over || left == 0 || left >= span {
        return None;
    }
    pace::full_in(part.fill, (span - left) as f32 / span as f32, span as i64)
}

/// What the column of the card puts between the head and the first section, and between a section and the hairline after it: a little more than the room inside a section, so that two sections do
/// not run into one.
const GAP: f32 = design::SM;

/// How tall the body of the card is for what the agent told, counted high (never short of what is drawn): the head, a section for each window, a line in each section that has a pace line, a hairline
/// between two sections with the room round it, the one line under the sections where a window goes faster than its time and says no more, and the foot that says when the agent told. A menu is told how tall it is
/// before it opens (`newroom::menus::left`), and one that is told too little is put over the head of the pane.
pub fn height(said: &Said) -> f32 {
    let shares: Vec<_> = groups(said).into_iter().flat_map(|group| group.windows).collect();
    // A line under a section's figures is its own height and the room that the section puts before it; one under all the sections has the gap that the column puts before it.
    let paced = shares.iter().filter(|share| full_in_of(share.period, share.part).is_some()).count();
    let wrapped: usize = shares.iter().map(|share| lines_more(*share)).sum();
    let under = if unexplained(said) { GAP + card_kit::NOTE_LINE } else { 0.0 };
    let rules = shares.len().saturating_sub(1);
    card_kit::row_height(1.0, true)
        + said.pools.len() as f32 * (GAP + card_kit::NOTE_LINE)
        + shares.len() as f32 * (GAP + SECTION)
        + wrapped as f32 * card_kit::NOTE_LINE
        + rules as f32 * (GAP + 1.0)
        + paced as f32 * (SECTION_GAP + card_kit::NOTE_LINE)
        + under
        + GAP
        + card_kit::NOTE_LINE
}

/// The line that the head of the plan's card says under the agent's name for `who` as it stands now: the plan where the agent says it and when it told (`Plus plan \u{b7} Updated 4m ago`), that it is being
/// asked, or why asking went wrong. None where nothing is known of either. A place that has a head of its own (the card of an agent in Settings) says it as the line under its title.
pub fn head_line_for(who: &str) -> Option<String> {
    let shown = crate::limits::shown();
    let told = shown.of(who);
    let updated = told.and_then(|told| updated_words(told.seen_at, crate::limits::now()));
    let plan = told.and_then(|told| told.plan.clone());
    let ask = crate::limits::can_ask(who).then(|| crate::limits::ask_state_for(who));
    head_note(who, plan.as_deref(), updated.as_deref(), ask.as_ref())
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
    fn the_ring_and_the_bar_of_a_window_are_one_tone_quiet_where_all_is_well_and_the_words_pair_where_it_goes_and_quietest_where_it_is_old() {
        let theme = Theme::from_scheme(crate::theme::schemes::find("cursio-dark").unwrap());
        assert_eq!(ring_tone(Level::Ok, false, &theme), theme.text_dim, "a plan far from used up is no news: the small words' own ink");
        assert_eq!(ring_tone(Level::Warn, false, &theme), theme.warn);
        assert_eq!(ring_tone(Level::Danger, false, &theme), theme.danger);
        for level in [Level::Ok, Level::Warn, Level::Danger] {
            assert_eq!(ring_tone(level, true, &theme), theme.text_faint, "numbers that are old are not read as live ones, whatever level they were at");
            let tone = ring_tone(level, false, &theme);
            assert!(tone != theme.accent && tone != theme.done && tone != theme.waiting, "never the accent and never a dot's token: {level:?}");
        }
        // The level is the rail's: a window that goes faster than its time warns where little of it is used.
        assert_eq!(Level::of(&part(10, Pace::Over)), Level::Warn);
        assert_eq!(Level::of(&part(10, Pace::On)), Level::Ok);
    }

    #[test]
    fn the_age_is_told_only_where_it_is_known() {
        assert_eq!(updated_words(0, 1_000), None);
        assert_eq!(updated_words(2_000, 1_000), None, "a clock that went back says nothing");
        assert_eq!(updated_words(1_000 - 240, 1_000), Some("4m ago".to_string()));
    }

    /// A window that resets soon and says no time of the clock: its words stand on one line (`Weekly \u{b7} Resets in 3h`) in the card's width.
    fn quick(percent: u32, pace: Pace) -> Part {
        Part { resets_in: "3h".to_string(), at: String::new(), ..part(percent, pace) }
    }

    // MENDED to the new fact: a section is the line of its figure and reset time, the thin bar and the muted line of the period under it (`SECTION`), with a line more where the figure and the reset time
    // may not fit side by side (`lines_more`), and the card ends with the one foot that says when the agent told, counted with the rest.
    #[test]
    fn the_height_counts_the_head_a_section_for_each_window_the_hairline_between_them_and_the_line_of_the_pace() {
        let said = |five: Option<Part>, week: Option<Part>| Said { pools: Vec::new(), five, week, month: None, resets: None, old: None };
        let none = height(&said(None, None));
        let one = height(&said(Some(quick(10, Pace::On)), None));
        let two = height(&said(Some(quick(10, Pace::On)), Some(quick(20, Pace::On))));
        assert_eq!(one - none, GAP + SECTION);
        assert_eq!(two - one, GAP + SECTION + GAP + 1.0, "the second section has the hairline that stands between them");
        let faster = height(&said(Some(quick(10, Pace::Over)), None));
        assert_eq!(faster - one, GAP + card_kit::NOTE_LINE, "the line that says the pace is counted once, not for each window");
        assert_eq!(height(&said(Some(quick(10, Pace::Over)), Some(quick(20, Pace::Over)))) - two, GAP + card_kit::NOTE_LINE);
    }

    // MENDED to the new fact: the words that said how long to the reset and the word for a window that is going were one line beside the figure; the reset time stands beside the figure alone now, and the word
    // for a window that is going is under the bar with the period, so it adds no line of its own.
    #[test]
    fn a_section_whose_figure_and_reset_time_may_not_fit_side_by_side_is_counted_with_a_line_more_and_the_word_for_a_window_that_is_going_adds_none() {
        let said = |five: Part| Said { pools: Vec::new(), five: Some(five), week: None, month: None, resets: None, old: None };
        let short_words = height(&said(quick(10, Pace::On)));
        // English: `10% used` and `Resets in 3h 30m (17:00)` stand side by side in the card's width.
        assert_eq!(height(&said(part(10, Pace::On))), short_words, "the figure and the reset time with its clock fit on a line in the card's width");
        // A window that is going has its word under the bar, in the line of the period.
        assert_eq!(height(&said(quick(95, Pace::On))), short_words, "`5-hour \u{b7} Almost used up` is one line under the bar");
        // Russian: the word for `used` is long, and the figure and the reset time with its clock may not fit side by side.
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        let short_ru = height(&said(quick(10, Pace::On)));
        assert_eq!(height(&said(part(10, Pace::On))) - short_ru, card_kit::NOTE_LINE, "the clock goes whole to a second line where the language is long");
    }

    // MENDED to the new fact: the words of a section were the period, the state where it goes and the reset time, in one sentence at the left of the figure; the reset time is beside the figure now and what is
    // under the bar is the period and the state where it goes. DELETED: the pin that counted a third line for a reset part longer than the room beside the figure; the reset time wraps to two lines at most now
    // (the clock goes whole to the second), which `lines_more` counts.
    #[test]
    fn the_words_under_a_bar_are_the_period_then_the_state_where_it_goes_and_the_reset_is_never_a_made_up_time() {
        fn share(period: Period, part: &Part) -> Share<'_> {
            Share { period, part }
        }
        let steady = quick(10, Pace::On);
        let names = |words: Vec<(&'static str, String)>| words.into_iter().map(|(name, _)| name).collect::<Vec<_>>();
        assert_eq!(names(beneath_words(share(Period::Week, &steady))), ["title"]);
        let words = beneath_words(share(Period::Week, &steady));
        assert_eq!(words[0].1.as_str(), "Weekly");
        assert_eq!(resets_line(&steady), "Resets in 3h");
        assert_eq!(names(beneath_words(share(Period::Week, &quick(92, Pace::On)))), ["title", "state"]);
        // Where nothing says when the window resets the words say that: the card never shows a time that nothing told.
        let unknown = Part { resets_in: String::new(), at: "17:00".to_string(), ..part(10, Pace::On) };
        assert_eq!(resets_line(&unknown), "Reset time unknown", "and its clock, which cannot be a time of this window, is not put after it");
    }

    #[test]
    fn the_foot_says_when_the_agent_told_once_and_that_it_asks_or_why_it_could_not_in_place_of_that() {
        assert_eq!(foot_note("Codex", Some("4m ago"), None), Some("Updated 4m ago".to_string()));
        assert_eq!(foot_note("Codex", Some("4m ago"), Some(&Ask::Idle)), Some("Updated 4m ago".to_string()));
        assert_eq!(foot_note("Codex", None, Some(&Ask::Idle)), None, "where the age is not known the foot says nothing: no time is made up");
        assert_eq!(foot_note("Codex", Some("4m ago"), Some(&Ask::Asking)), Some("Asking Codex\u{2026}".to_string()));
        assert_eq!(foot_note("Codex", Some("4m ago"), Some(&Ask::Failed("Codex did not answer".to_string()))), Some("Codex did not answer".to_string()));
        // The plan stands in the head and is not said twice.
        assert!(!foot_note("Codex", Some("4m ago"), None).is_some_and(|words| words.contains("plan")));
    }

    #[test]
    // MENDED to the new fact: the card draws its sections in the order that the figure of the quiet lines is chosen by (`Said::ranked`): the one that presses most first, and the card's order breaks a tie.
    fn the_windows_that_press_most_come_most_used_first_and_the_card_order_breaks_a_tie() {
        let said = |five: Option<Part>, week: Option<Part>, month: Option<Part>| Said { pools: Vec::new(), five, week, month, resets: None, old: None };
        let names = |said: &Said| told(said).iter().map(|share| format!("{} {}", short(share.period), share.part.percent)).collect::<Vec<_>>();
        assert_eq!(names(&said(Some(part(46, Pace::On)), Some(part(71, Pace::On)), None)), ["Week 71", "5h 46"], "the week presses more, so it is first");
        assert_eq!(names(&said(Some(part(71, Pace::On)), Some(part(71, Pace::On)), None)), ["5h 71", "Week 71"], "as used as each other: the card's order");
        assert_eq!(names(&said(None, Some(part(71, Pace::On)), None)), ["Week 71"], "a window that was not told is not there");
        assert_eq!(names(&said(Some(part(0, Pace::Under)), None, None)), ["5h 0"]);
        assert!(names(&said(None, None, None)).is_empty());
        assert_eq!(
            names(&said(Some(part(10, Pace::On)), Some(part(20, Pace::On)), Some(part(90, Pace::On)))),
            ["Month 90", "Week 20", "5h 10"],
            "three windows are told and the card has all of them, the one that presses most first"
        );
    }

    #[test]
    fn the_headline_is_the_window_that_presses_most_in_the_ink_of_the_worst_window_there_is() {
        let said = |five: Option<Part>, week: Option<Part>, month: Option<Part>| Said { pools: Vec::new(), five, week, month, resets: None, old: None };
        let head = |period, percent, level| Some(Headline { period, percent, level });
        assert_eq!(headline(&said(Some(part(18, Pace::On)), Some(part(9, Pace::On)), None)), head(Period::Five, 18, Level::Ok));
        assert_eq!(headline(&said(Some(part(78, Pace::On)), Some(part(40, Pace::On)), None)), head(Period::Five, 78, Level::Warn), "from three in four it warns");
        assert_eq!(headline(&said(Some(part(60, Pace::On)), Some(part(95, Pace::On)), None)), head(Period::Week, 95, Level::Danger));
        // A window that is going faster than its time warns where another is more used: the figure is the tightest window's, the warning is the plan's.
        assert_eq!(headline(&said(Some(part(20, Pace::Over)), Some(part(50, Pace::On)), None)), head(Period::Week, 50, Level::Warn));
        assert_eq!(headline(&said(Some(part(20, Pace::Over)), None, None)), head(Period::Five, 20, Level::Warn));
        assert_eq!(headline(&said(None, None, Some(part(8, Pace::On)))), head(Period::Month, 8, Level::Ok));
        assert_eq!(headline(&said(None, None, None)), None, "no window told, no figure");
    }

    #[test]
    fn the_tip_says_each_window_in_the_cards_words_and_used_or_left_as_the_figure_does() {
        let said = |old: Option<&str>| Said { pools: Vec::new(), five: Some(part(85, Pace::On)), week: Some(part(10, Pace::On)), month: None, resets: None, old: old.map(str::to_string) };
        let used = window_lines(&said(None), false);
        assert_eq!(used.len(), 2, "a line for each window that was told, and none for the one that was not: {used:?}");
        assert!(used[0].starts_with("5-hour limit: 85% used") && used[0].contains("Resets in 3h 30m") && used[0].ends_with("(17:00)"), "{}", used[0]);
        assert!(used[1].starts_with("Weekly limit: 10% used"), "{}", used[1]);
        // Where the figure says what is left, so does the tip: the same number is never said as used by one and as left by the other.
        let left = window_lines(&said(None), true);
        assert!(left[0].starts_with("5-hour limit: 15% left") && left[1].starts_with("Weekly limit: 90% left"), "{left:?}");
        assert!(!left.concat().contains("85%") && !used.concat().contains("15%"), "no window is said both ways");
        // How long ago it was told stands in the words that the card's head has, and only where it is long ago.
        assert_eq!(updated_line(&said(Some("as of 12m ago"))).as_deref(), Some("Updated 12m ago"));
        assert_eq!(updated_line(&said(None)), None);
        assert!(window_lines(&Said { pools: Vec::new(), five: None, week: None, month: None, resets: None, old: None }, false).is_empty(), "no window told, no line");
    }

    #[test]
    fn a_month_is_told_after_the_week_and_has_its_own_words() {
        let said = Said { pools: Vec::new(), five: None, week: None, month: Some(part(8, Pace::On)), resets: None, old: None };
        assert_eq!(told(&said).iter().map(|share| short(share.period)).collect::<Vec<_>>(), ["Month"]);
        assert_eq!(told(&said).len(), 1);
        assert_eq!((title(Period::Month), short(Period::Month)), ("Monthly limit", "Month"));
        let all = Said { pools: Vec::new(), five: Some(quick(46, Pace::On)), week: Some(quick(71, Pace::On)), month: Some(quick(8, Pace::On)), resets: None, old: None };
        assert_eq!(height(&all) - height(&Said { month: None, ..all.clone() }), GAP + SECTION + GAP + 1.0, "a section for the month and its hairline, counted as the others are");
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
    fn the_head_of_the_card_names_the_plan_by_its_name_alone_under_the_name_of_the_agent() {
        assert_eq!(card_note("Codex", Some("prolite"), Some("1m ago"), None), Some("Prolite \u{b7} Updated 1m ago".to_string()));
        assert_eq!(card_note("Codex", Some("pro"), None, None), Some("Pro".to_string()));
        assert_eq!(card_note("Codex", Some("  "), Some("4m ago"), None), Some("Updated 4m ago".to_string()), "a plan of blanks is no plan");
        // Asking and failing take the line whole, as they do under any head.
        assert_eq!(card_note("Codex", Some("plus"), Some("4m ago"), Some(&Ask::Asking)), Some("Asking Codex\u{2026}".to_string()));
        assert_eq!(card_note("Codex", Some("plus"), None, Some(&Ask::Failed("Codex did not answer".to_string()))), Some("Codex did not answer".to_string()));
        // Settings says the plan with its word where nothing above it says whose it is.
        assert_eq!(head_note("Codex", Some("prolite"), Some("1m ago"), None), Some("Prolite plan \u{b7} Updated 1m ago".to_string()));
    }

    #[test]
    fn the_plan_is_the_agents_word_with_a_capital() {
        assert_eq!(plan_name(Some("plus")), Some("Plus".to_string()));
        assert_eq!(plan_name(Some(" \u{e9}quipe ")), Some("\u{c9}quipe".to_string()));
        assert_eq!(plan_name(Some("")), None);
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
        assert_eq!(resets_line(&now), "Resets now", "a time of the clock is not put after a reset that is here");
    }

    #[test]
    fn the_ring_is_filled_as_far_as_the_figure_says_in_the_direction_it_says_it() {
        assert_eq!((ring_share(8, false), ring_share(8, true)), (8.0, 92.0));
        assert_eq!((ring_share(0, false), ring_share(0, true)), (0.0, 100.0), "a window that used nothing is an empty ring where used is said, and a full one where left is");
        assert_eq!((ring_share(100, false), ring_share(100, true)), (100.0, 0.0));
        assert_eq!((ring_share(130, false), ring_share(130, true)), (100.0, 0.0), "a figure over a hundred never goes past the ring");
    }

    #[test]
    fn the_word_of_a_window_that_is_going_comes_where_the_rails_levels_do() {
        let word = |percent| state_word(&part(percent, Pace::On));
        assert_eq!((word(0), word(74)), (None, None));
        assert_eq!((word(75), word(89)), (Some("Running low"), Some("Running low")));
        assert_eq!((word(90), word(99)), (Some("Almost used up"), Some("Almost used up")));
        assert_eq!(word(100), Some("Limit reached"));
        for percent in [0, 74, 75, 89, 90, 99, 100] {
            assert_eq!(state_word(&part(percent, Pace::On)).is_some(), Level::of(&part(percent, Pace::On)) != Level::Ok, "{percent}: the word and the level that draws the bar agree");
        }
    }

    #[test]
    fn a_reader_is_told_the_window_by_its_period_and_the_figure_by_its_direction() {
        let week = part(8, Pace::On);
        let share = Share { period: Period::Week, part: &week };
        assert_eq!(window_spoken(share, false), "Weekly limit: 8% used. Resets in 3h 30m (17:00)");
        assert_eq!(window_spoken(share, true), "Weekly limit: 92% left. Resets in 3h 30m (17:00)");
        let full = part(100, Pace::On);
        assert_eq!(window_spoken(Share { period: Period::Five, part: &full }, false), "5-hour limit: 100% used. Resets in 3h 30m (17:00). Limit reached");
        let said = Said { pools: Vec::new(), five: Some(part(70, Pace::On)), week: Some(part(8, Pace::On)), month: None, resets: None, old: Some("as of 12m ago".to_string()) };
        let words = spoken("Codex", &said, false);
        assert!(words.starts_with("Codex. 5-hour limit: 70% used."), "the window that presses most is first, and the agent before it: {words}");
        assert!(words.contains("Weekly limit: 8% used") && words.ends_with("Updated 12m ago"), "{words}");
        assert!(!spoken("Codex", &said, true).contains("used"), "where the bars say what is left, nothing is read as used");
    }

    #[test]
    fn the_card_and_reader_keep_each_models_windows_and_warning_together() {
        use crate::limits::{PoolLimits, Window, said};
        let now = 1_790_000_000;
        let pool = |name: &str, five: f32, week: f32, after| PoolLimits {
            name: name.into(),
            five_hour: Some(Window { used: five, resets_at: now + after }),
            week: Some(Window { used: week, resets_at: now + after + 86_400 }),
            month: None,
        };
        let limits = Limits {
            pools: vec![pool("Gemini", 20.0, 15.0, 3600), pool("Other models", 100.0, 50.0, 7200)],
            seen_at: now,
            ..Default::default()
        };
        let card = said(&limits, now, 0).unwrap();
        let sections = groups(&card);
        assert_eq!(sections.len(), 2);
        let figures = |group: &Group<'_>| group.windows.iter().map(|share| (share.period, share.part.percent)).collect::<Vec<_>>();
        assert_eq!(figures(&sections[0]), [(Period::Five, 20), (Period::Week, 15)]);
        assert_eq!(figures(&sections[1]), [(Period::Five, 100), (Period::Week, 50)]);
        let full = state_word(sections[1].windows[0].part).unwrap();
        for left in [false, true] {
            let words = spoken("Antigravity", &card, left);
            let lines = window_lines(&card, left);
            let mut rest = words.as_str();
            for (section, pool) in sections.iter().zip(&limits.pools) {
                assert_eq!(section.name, Some(pool.name.as_str()));
                assert!(lines.contains(&pool.name));
                rest = rest.split_once(&pool.name).unwrap().1;
                for share in &section.windows {
                    let window = window_spoken(*share, left);
                    assert_eq!(window.contains(full), share.part.percent == 100);
                    rest = rest.split_once(&window).unwrap().1;
                }
            }
            assert_eq!(words.matches(full).count(), 1);
            assert_eq!(lines.len(), 6, "two labels and four windows with no repeated summary");
        }
        let single = said(&limits, now + 86_400 + 3600, 0).unwrap();
        assert_eq!(groups(&single)[0].name, Some(limits.pools[1].name.as_str()));
    }

    #[test]
    fn the_headline_of_a_window_that_used_nothing_is_a_zero_and_the_period_is_the_one_that_presses() {
        let said = |five: Option<Part>, week: Option<Part>| Said { pools: Vec::new(), five, week, month: None, resets: None, old: None };
        // Both windows are at nothing: a figure of 0 is a figure, and the card's order (the 5 hours first) breaks the tie.
        assert_eq!(headline(&said(Some(part(0, Pace::Under)), Some(part(0, Pace::Under)))), Some(Headline { period: Period::Five, percent: 0, level: Level::Ok }));
        // A plan that has only a week has no 5-hour window made up for it.
        let week_only = headline(&said(None, Some(part(8, Pace::On)))).unwrap();
        assert_eq!((week_only.period, week_only.percent), (Period::Week, 8));
        // A high short window is the figure even where the week is more used than most.
        assert_eq!(headline(&said(Some(part(78, Pace::On)), Some(part(8, Pace::On)))).map(|head| (head.period, head.percent, head.level)), Some((Period::Five, 78, Level::Warn)));
    }

    #[test]
    fn the_words_that_lead_a_line_and_stand_beside_a_figure_are_one_word_for_each_period() {
        assert_eq!([Period::Five, Period::Week, Period::Month].map(period_word), ["5-hour", "Weekly", "Monthly"]);
        assert_eq!([Period::Five, Period::Week, Period::Month].map(tag), ["5h", "wk", "mo"]);
        assert_eq!([Period::Five, Period::Week, Period::Month].map(title), ["5-hour limit", "Weekly limit", "Monthly limit"]);
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod account_tests;
#[cfg(all(test, feature = "offscreen"))]
mod ahead_tests;
#[cfg(all(test, feature = "offscreen"))]
mod reset_tests;
#[cfg(test)]
mod pace_tests;
#[cfg(test)]
mod press_tests;
#[cfg(test)]
mod seconds_one_tests;
