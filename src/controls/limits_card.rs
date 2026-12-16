//! The card of ONE agent's plan limits (`design39_rich_cards_modes_limits_hover`, the owner's picture b01 of MonoCode): the agent's mark and name with when what it told is from,
//! then a block for each window it told (`5-hour limit`, `Weekly limit`, `Monthly limit`, the month being where a plan has one in the week's place: Codex on Free and Go): the
//! window's name and `N% used`, a thin bar, `N% remaining` and `Resets in 3h 30m`, and under them, for a window that is used up faster than its time passes, one dim line of when it is full at
//! that pace (`pace`). It is made of the kit (`card_kit`) and of what `limits::Said` already says, so the foot's card of the Usage panel, the list beside the plan's row of the Thread's menu and
//! the plan part of an agent's page in Settings draw the same card, and a number is said in one place.
//!
//! The bar is a fill, so its colour is a DOT token (`done`, `waiting`, `danger`, by the same level as the rail's bars: `rail::Level`), never the accent. The card reaches no
//! network: the agent told these numbers a while ago and the card says how long (`Updated 4m ago`). The agents that can be asked again, Codex, Antigravity and Cursor Agent (`limits::can_ask`), have a refresh
//! sign at the head's right end (`sign`): a press asks Codex's own server, or the own CLI of Antigravity or of Cursor Agent, once, and the head says that it is asking, or why it could not (`head_note`). Claude Code tells its limits
//! in its status line and has nothing to ask, so its card has no sign. An agent that has told nothing yet has the head, the sign and one plain line of what stands in the way (`plain`).

use super::card_kit::{self, Lead, Row};
use crate::design::{self, Tone};
use crate::limits::at_hand::{self, Kind, Outcome};
use crate::limits::{Ask, Pace, Part, Said};
use crate::rail::Level;
use crate::scale::px;
use crate::sessions::Product;
use crate::theme::Theme;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::{AnyElement, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement, SharedString, Styled, div};
use crate::design::{Form, Shaped};

mod pace;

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
            Which::Five => tr!("5h"),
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
        Some(Ask::Failed(words)) => Some(on_the_line(words)),
        _ => {
            let words: Vec<String> = plan_words(plan).into_iter().chain(updated.map(|ago| tr_f!("Updated {ago}", ago = ago))).collect();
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

/// The windows that the agent told, the most used first and no more than `most` of them, each with its short name (`5h`, `Week`, `Month`).
/// Two windows that are as used as each other stand in the card's order. The quiet lines say the one that presses most (`headline`), and the card that a press on them opens has all of them.
pub fn pressing(said: &Said, most: usize) -> Vec<(&'static str, &Part)> {
    let mut windows: Vec<(&'static str, &Part)> = told(said).into_iter().map(|(which, part)| (which.short(), part)).collect();
    // The sort is stable, so a tie keeps the card's order.
    windows.sort_by_key(|window| std::cmp::Reverse(window.1.percent));
    windows.truncate(most);
    windows
}

/// The figure of a window as the quiet lines of the plan say it (the foot of the tab list and the line under the field): what is used (`62%`), or what is left where the person asked the bars to say that
/// (`38% left`, `limits_left`). The rule that draws a figure in the ink of a warning goes by what is used.
pub fn figure(percent: u32, left: bool) -> String {
    if left { tr_f!("{percent}% left", percent = 100u32.saturating_sub(percent)) } else { format!("{percent}%") }
}

/// The agent's mark for the quiet lines of the plan, flat as the marks of the list are: its logo at the small size of an icon in `ink`, or its letters at `size` where it has no logo.
pub fn mark(who: &str, ink: Hsla, size: f32) -> AnyElement {
    match crate::mark::auto_logo(who) {
        Some(path) => crate::workspace::glyph(path, super::ICON_SMALL, ink).into_any_element(),
        None => div().flex_none().text_size(px(size)).text_color(ink).child(SharedString::from(crate::rail::monogram(who))).into_any_element(),
    }
}

/// What the quiet lines of the plan (the foot of the tab list, the line under the field) say of ONE agent: how much of the window that presses most is used, and how the plan stands by the worst of its
/// windows, so that a window that is going faster than its time is not left unsaid where another is more used. None where no window was told.
pub fn headline(said: &Said) -> Option<(u32, Level)> {
    let &(_, tightest) = pressing(said, 1).first()?;
    let level = told(said).into_iter().map(|(_, part)| Level::of(part)).fold(Level::Ok, |worst, level| match (worst, level) {
        (Level::Danger, _) | (_, Level::Danger) => Level::Danger,
        (Level::Warn, _) | (_, Level::Warn) => Level::Warn,
        _ => Level::Ok,
    });
    Some((tightest.percent, level))
}

/// What resting the pointer on one of the quiet lines of the plan says of each window the agent told (the foot of the tab list, the line under the field): a line in the card's own words and the window's
/// language (`5-hour limit: 85% used · Resets in 1h (13:58)`). The window is said used or left as the figure of the line says it (`block_words`), so that a tip never gives the number of the figure
/// another meaning.
pub fn window_lines(said: &Said, left: bool) -> Vec<String> {
    told(said)
        .into_iter()
        .map(|(which, part)| {
            let (head, _) = block_words(part, left);
            let clock = if part.at.is_empty() { String::new() } else { format!(" ({})", part.at) };
            format!("{}: {head} \u{b7} {}{clock}", which.title(), resets_words(part))
        })
        .collect()
}

/// How long ago the agent told the numbers, in the words the card's head has, where that is long ago.
pub fn updated_line(said: &Said) -> Option<String> {
    said.age().map(|ago| tr_f!("Updated {ago}", ago = ago))
}

/// The tooltip of one of the quiet lines of the plan: `title`, a small line under it for each window (`window_lines`), and last, under all of them, how long ago it was told (`updated_line`). A tip
/// sets a newline as a space, so each window is a line of its own of the tip's small print, as the ring of the context has its figures.
pub fn tip_of(title: String, said: &Said, left: bool, theme: Theme) -> impl Fn(&mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static {
    crate::widgets::tip_stack_of(vec![(SharedString::from(title), None)], window_lines(said, left), updated_line(said).map(SharedString::from), theme)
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

/// One window as a block, the `at`th of those the agent told: its name at the left and `N% used` at the right, the bar, `N% remaining` and when it resets, and under them, where the pace says
/// when the window is full (`full_in_of`), that line. The block is named `{stem}-{at}` and its parts `{stem}-{at}-title`, `-used`, `-bar`, `-left`, `-resets` and, where there is one, `-pace`:
/// a script reads the first window as the first block, whichever window it is.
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
    // One dim line, never a second row of numbers: the same size and ink as the line above it, and cut with an ellipsis rather than wrapped where the card is narrow.
    let line = full_in_of(which, part).map(|full| {
        name(
            "pace",
            div().w_full().min_w_0().truncate().text_size(px(card_kit::NOTE)).line_height(px(card_kit::NOTE_LINE)).text_color(theme.text_faint).child(SharedString::from(pace::words(full))),
        )
    });
    name("", card_kit::block(theme, on).child(top).child(bar).child(foot).children(line))
}

/// The windows that the agent told as blocks, one for each (each with its own pace line where the pace says when it is full), and under them one quiet line where a window goes faster than its time
/// and there is no pace line to say what that comes to: what `body` draws under its head, and what a place that has a head of its own (the card of an agent in Settings) draws under that head.
/// Parts are named `{stem}-{at}...` (`window_block`).
pub fn windows(said: &Said, stem: &str, on: Tone, theme: &Theme) -> Vec<AnyElement> {
    let mut column: Vec<AnyElement> = told(said).into_iter().enumerate().map(|(at, (which, part))| window_block(at, which, part, stem, on, theme).into_any_element()).collect();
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

/// The card's body, without a frame (the caller's menu or card has one): the head, a block for each window told, and a quiet line where a window goes faster than its time and says no more.
/// `mark` is the agent's own mark (the caller draws it: the card never draws a logo of its own), `tail` the buttons that stand at the head's right end (the refresh `sign`, the way back), `stem` names the
/// parts for a script (`{stem}-head`, `{stem}-five-block`, ...), and `on` is the tone of what the card stands on.
pub fn body(facts: Facts<'_>, mark: AnyElement, tail: Vec<AnyElement>, stem: &str, on: Tone, theme: &Theme) -> Div {
    let Facts { name, said, updated, ask, plan } = facts;
    let mut head = Row::new(Lead::Mark(mark), tr_f!("{name} usage", name = name)).parts(format!("{stem}-head"));
    if let Some(note) = head_note(name, plan.as_deref(), updated.as_deref(), ask.as_ref()) {
        head = head.note(note);
    }
    if !tail.is_empty() {
        head = head.tail(div().flex().items_center().gap(px(design::XS)).children(tail));
    }
    div().w_full().flex().flex_col().gap(px(design::SM)).child(head.build(theme)).children(windows(said, stem, on, theme))
}

/// The card of an agent that has told no numbers: its head with the sign at the right end, one quiet line under it that says what stands in the way (or what the sign does), and under the line the button of the door
/// to a sign-in where the agent asks for one. The line is named `{stem}-unasked`. For the half minute after a failed ask the head says what went wrong, and the line does not say it again beside it.
#[allow(clippy::too_many_arguments)]
pub fn plain(name: &str, ask: &Ask, mark: AnyElement, tail: Vec<AnyElement>, stem: &str, theme: &Theme, words: String, door: Option<AnyElement>) -> Div {
    let mut head = Row::new(Lead::Mark(mark), tr_f!("{name} usage", name = name)).parts(format!("{stem}-head"));
    let note = head_note(name, None, None, Some(ask));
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
    div().w_full().flex().flex_col().gap(px(design::SM)).child(head.build(theme)).children(line).children(door.map(|door| div().w_full().flex().justify_start().child(door)))
}

/// What a press on the card's door does: the window starts the agent's own sign-in in a new tab.
pub type Door = std::rc::Rc<dyn Fn(&mut gpui_kit::Window, &mut gpui_kit::App)>;

/// How wide a menu that holds a plan's card is at the least, so that a window's sentence stands on one line, and at the most (the width of the Thread's own menus).
pub const MENU_MIN: f32 = 300.0;
pub const MENU_MAX: f32 = 320.0;

/// What a place knew of an agent's numbers when it opened its card: they stand in where the agent's own are gone since (a window that has reset).
#[derive(Clone, Debug)]
pub struct Fallback {
    pub said: Said,
    pub updated: Option<String>,
    pub plan: Option<String>,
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

/// The card of the plan of the agent `who` as it stands now, read afresh at each frame: the numbers where the agent told them (`body`), and where it has not, its head with the sign and one line of what is the matter
/// (`plain`), and, where the card says that the agent asks for a sign-in (its last answer did) and the place gave a `door`, the button that goes to the agent's own sign-in. It is the one drawing of the foot of the
/// tab list, the line under the field and the chip of the bar; `fallback` is what the place knew when it opened, which stands in where the agent's numbers are gone since.
pub fn card_for(who: &str, fallback: Option<&Fallback>, door: Option<&Door>, stem: &str, on: Tone, theme: &Theme) -> Div {
    let name = Product::named(who).map_or(who.to_string(), |product| product.name().to_string());
    let mark = crate::welcome_ui::agent_tile(*theme, &name, card_kit::TILE, None).into_any_element();
    let shown = crate::limits::shown();
    let told = shown.of(who);
    let updated = told.and_then(|told| updated_words(told.seen_at, crate::limits::now())).or_else(|| fallback.and_then(|held| held.updated.clone()));
    let plan = told.and_then(|told| told.plan.clone()).or_else(|| fallback.and_then(|held| held.plan.clone()));
    let ask = crate::limits::can_ask(who).then(|| crate::limits::ask_state_for(who));
    let tail: Vec<AnyElement> = ask.iter().map(|ask| sign(stem, who, *ask == Ask::Asking, on, *theme)).collect();
    match crate::limits::said_for(who).or_else(|| fallback.map(|held| held.said.clone())) {
        Some(said) => body(Facts { name: &name, said: &said, updated, ask, plan }, mark, tail, stem, on, theme),
        None => {
            let kind = at_hand::kind_of(who, false).unwrap_or(Kind::NotRead);
            let could = match at_hand::outcome_of(who) {
                Some(Outcome::Could(words)) => Some(words),
                _ => None,
            };
            let door = door.filter(|_| kind == Kind::SignIn).map(|door| door_button(door, stem, *theme));
            let standing = ask.unwrap_or(Ask::Idle);
            plain(&name, &standing, mark, tail, stem, theme, state_line(&name, kind, could.as_deref()), door)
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

/// The windows that the agent told, in the order the card draws them.
fn told(said: &Said) -> Vec<(Which, &Part)> {
    [(Which::Five, said.five.as_ref()), (Which::Week, said.week.as_ref()), (Which::Month, said.month.as_ref())]
        .into_iter()
        .filter_map(|(which, part)| Some((which, part?)))
        .collect()
}

/// Whether a window is marked as used up faster than its time passes (the dot beside its figure) and has no pace line of its own to say what that comes to: the window's numbers, such as the
/// agent told them, give no clear forecast (`full_in_of`). The card then says the one thing that it always said, once, under the blocks.
fn unexplained(said: &Said) -> bool {
    told(said).iter().any(|&(which, part)| part.pace == Pace::Over && full_in_of(which, part).is_none())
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
fn full_in_of(which: Which, part: &Part) -> Option<pace::FullIn> {
    let span = which.span();
    let left = seconds_of(&part.resets_in);
    if part.pace != Pace::Over || left == 0 || left >= span {
        return None;
    }
    pace::full_in(part.fill, (span - left) as f32 / span as f32, span as i64)
}

/// How tall a block is, counted high: its padding, the line of the name, the bar, the line under it and the gaps between them, and the edge of its box.
const BLOCK: f32 = 2.0 * design::MD + card_kit::TITLE_LINE + design::SM + BAR + design::SM + card_kit::NOTE_LINE + 2.0;

/// How tall the body of the card is for what the agent told, counted high (never short of what is drawn): the head, a block for each window, a line in each block that has a pace line, and the
/// one line under the blocks where a window goes faster than its time and says no more, with the gaps between them. A menu is told how tall it is before it opens (`newroom::menus::left`),
/// and one that is told too little is put over the head of the pane.
pub fn height(said: &Said) -> f32 {
    // A line of the card is its own height and the gap that the column puts before it.
    let line = design::SM + card_kit::NOTE_LINE;
    let paced = told(said).iter().filter(|&&(which, part)| full_in_of(which, part).is_some()).count();
    let under = if unexplained(said) { line } else { 0.0 };
    card_kit::row_height(1.0, true) + told(said).len() as f32 * (design::SM + BLOCK) + paced as f32 * line + under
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
    // MENDED to the new fact: the quiet lines say the window that presses most (`headline`); `pressing` still puts the windows most used first, and the card's order breaks a tie.
    fn the_windows_that_press_most_come_most_used_first_and_the_card_order_breaks_a_tie() {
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
    fn the_headline_is_the_window_that_presses_most_in_the_ink_of_the_worst_window_there_is() {
        let said = |five: Option<Part>, week: Option<Part>, month: Option<Part>| Said { five, week, month, resets: None, old: None };
        assert_eq!(headline(&said(Some(part(18, Pace::On)), Some(part(9, Pace::On)), None)), Some((18, Level::Ok)));
        assert_eq!(headline(&said(Some(part(78, Pace::On)), Some(part(40, Pace::On)), None)), Some((78, Level::Warn)), "from three in four it warns");
        assert_eq!(headline(&said(Some(part(60, Pace::On)), Some(part(95, Pace::On)), None)), Some((95, Level::Danger)));
        // A window that is going faster than its time warns where another is more used: the figure is the tightest window's, the warning is the plan's.
        assert_eq!(headline(&said(Some(part(20, Pace::Over)), Some(part(50, Pace::On)), None)), Some((50, Level::Warn)));
        assert_eq!(headline(&said(Some(part(20, Pace::Over)), None, None)), Some((20, Level::Warn)));
        assert_eq!(headline(&said(None, None, Some(part(8, Pace::On)))), Some((8, Level::Ok)));
        assert_eq!(headline(&said(None, None, None)), None, "no window told, no figure");
    }

    #[test]
    fn the_tip_says_each_window_in_the_cards_words_and_used_or_left_as_the_figure_does() {
        let said = |old: Option<&str>| Said { five: Some(part(85, Pace::On)), week: Some(part(10, Pace::On)), month: None, resets: None, old: old.map(str::to_string) };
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
        assert!(window_lines(&Said { five: None, week: None, month: None, resets: None, old: None }, false).is_empty(), "no window told, no line");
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
mod pace_tests;
#[cfg(test)]
mod press_tests;
#[cfg(test)]
mod seconds_one_tests;
