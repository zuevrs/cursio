//! What the dialogs have in common, so that a button is the same thing
//! wherever it is, and a card the same card.

use crate::theme::Theme;
use crate::workspace::soft_shadow;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Selectable as _, Size, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, AnyView, App, AppContext as _, ClickEvent, Context, Div, ElementId, Entity,
    FocusHandle, FontWeight, Hsla, InteractiveElement, Interactivity, IntoElement, KeyDownEvent, Keystroke, MouseButton, ParentElement,
    Render, RenderOnce, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Window,
    anchored, div, point, px,
};
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The corners of what is clicked or typed in.
pub const RADIUS: f32 = 8.0;
/// The corners of a card that floats above the window.
pub const CARD_RADIUS: f32 = 14.0;

/// How much a button matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The one thing to do here.
    Primary,
    /// Something else that can be done.
    Secondary,
    /// A word that is a button, with nothing round it until it is pointed at.
    Quiet,
}

/// A button with a word on it. What it does is for the caller to add. It is the
/// library's button, in the colours the theme gave it (`theme::apply_component_theme`):
/// it has what a button of the library has, a ring where the keyboard is, and
/// that a key presses it.
pub fn button(id: impl Into<ElementId>, label: &'static str, kind: Kind, theme: Theme) -> Button {
    let button = Button::new(id)
        .label(label)
        .with_size(Size::Small)
        .h(px(28.0))
        .px(px(14.0))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM);
    match kind {
        Kind::Primary => button.primary(),
        Kind::Secondary => button,
        // A word that is a button: the accent's colour, and nothing round it until it is pointed at.
        Kind::Quiet => button.ghost().text_color(theme.accent),
    }
}

/// A word on a small chip, to pick one of a few: the one that is chosen has the accent round it. It is the
/// library's button as well, a little smaller than the rest.
pub fn chip(id: impl Into<ElementId>, label: impl Into<SharedString>, chosen: bool, theme: Theme) -> Button {
    let chip = Button::new(id)
        .label(label)
        .with_size(Size::Small)
        .h(px(26.0))
        .px(px(10.0))
        .flex_none()
        .text_size(px(12.5));
    if chosen { chip.outline().text_color(theme.accent).border_color(theme.accent) } else { chip }
}

/// A round button with a picture on it, to close, to add, to open something: the library's button, in the colours
/// the pills of Cursio have (a little lit when pointed at, a little more when pressed or when what it opens is
/// open). It is not reached with the Tab key: Tab belongs to the terminal. What it does is for the caller to add
/// (`on_click`), and so is what it says when it is rested on (`tooltip`).
#[derive(IntoElement)]
pub struct RoundButton {
    button: Button,
    theme: Theme,
}

/// A round button of this width, with this picture (a path of the assets) on it.
pub fn round_button(id: impl Into<ElementId>, icon: &'static str, theme: Theme, size: f32) -> RoundButton {
    let button = Button::new(id)
        .icon(Icon::empty().path(icon))
        // The library draws the picture at three quarters of the size it is given: this makes it half of the button.
        .with_size(Size::Size(px(size * 2.0 / 3.0)))
        .rounded(px(size / 2.0))
        .size(px(size))
        .p_0()
        .cursor_pointer()
        .tab_stop(false);
    RoundButton { button, theme }
}

impl RoundButton {
    /// What is done when it is clicked.
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.button = self.button.on_click(handler);
        self
    }

    /// What shows beside the pointer when it rests on the button (`tip`, `tip_of`, `tip_with`): the library's own
    /// tooltip says one line, and these say what it does, a line more, and its key.
    pub fn tooltip(mut self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.button.interactivity().tooltip(build);
        self
    }

    /// Whether what it opens is open: it stays lit, as when it is pressed.
    pub fn selected(mut self, open: bool) -> Self {
        self.button = self.button.selected(open).toggled(open);
        self
    }
}

impl Styled for RoundButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.button.style()
    }
}

impl InteractiveElement for RoundButton {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.button.interactivity()
    }
}

impl ParentElement for RoundButton {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.button.extend(elements)
    }
}

impl RenderOnce for RoundButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let look = ButtonCustomVariant::new(cx)
            .color(gpui_kit::transparent_black())
            .foreground(theme.text_dim)
            .hover(theme.pill_hover)
            .active(theme.pill_active);
        self.button.custom(look)
    }
}

/// The colours of a pill: what it is filled with, what is written on it, and what the fill is when it is pointed at
/// and when it is pressed.
#[derive(Clone, Copy, Debug)]
pub struct Colours {
    pub fill: Hsla,
    pub text: Hsla,
    pub hover: Hsla,
    pub press: Hsla,
}

/// A small button painted in colours of its own: the pills that say something (the project a tab belongs to, how
/// much has changed, what is to be set up). It is the library's button, so it has what a button of the library has:
/// the pointer, the press, a label that a screen reader reads. It is not reached with the Tab key: Tab belongs to the
/// terminal. What it holds (a word, a dot, a picture) is the caller's to add, and so is what it does (`on_click`).
#[derive(IntoElement)]
pub struct Pill {
    button: Button,
    colours: Colours,
}

/// A pill of this height, with its colours.
pub fn pill(id: impl Into<ElementId>, height: f32, colours: Colours) -> Pill {
    let button = Button::new(id)
        .with_size(Size::XSmall)
        .h(px(height))
        .p_0()
        .gap(px(5.0))
        .rounded(px(height / 2.0))
        .flex_none()
        .cursor_pointer()
        .tab_stop(false);
    Pill { button, colours }
}

impl Pill {
    /// What is done when it is clicked.
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.button = self.button.on_click(handler);
        self
    }

    /// What shows beside the pointer when it rests on the pill.
    pub fn tooltip(mut self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.button.interactivity().tooltip(build);
        self
    }
}

impl Styled for Pill {
    fn style(&mut self) -> &mut StyleRefinement {
        self.button.style()
    }
}

impl InteractiveElement for Pill {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.button.interactivity()
    }
}

impl ParentElement for Pill {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.button.extend(elements)
    }
}

impl RenderOnce for Pill {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colours = self.colours;
        let look = ButtonCustomVariant::new(cx)
            .color(colours.fill)
            .foreground(colours.text)
            .hover(colours.hover)
            .active(colours.press);
        self.button.custom(look)
    }
}

/// What scrolls, with the library's scrollbar at its edge: the bar shows while the content moves or is pointed
/// at, and can be taken and dragged. `area` is the element that scrolls and tracks `handle`; what comes out takes
/// the room in a column that `area` would have taken.
pub fn scrolling(area: impl IntoElement, handle: &ScrollHandle) -> Div {
    div().relative().flex_1().min_h_0().flex().flex_col().child(area).vertical_scrollbar(handle)
}

/// Whether the system was asked for less motion ("Reduce motion", under Accessibility, Display).
static ASKED_FOR_LESS: AtomicBool = AtomicBool::new(false);

/// Takes what the system says of motion, which the library has read into the app: at the start, and each time the
/// window is brought up, since macOS tells no one when it is switched.
pub fn follow_the_system(cx: &App) {
    ASKED_FOR_LESS.store(cx.reduce_motion(), Ordering::Relaxed);
}

/// Whether what comes up on the screen moves as it does. It does not for someone who asked the system for less
/// motion. A scripted run takes its pictures a moment after, and wants them of how things end up, so there it
/// does not either, unless `CURSIO_MOTION` is set to see the motion itself.
pub fn moves() -> bool {
    static SHOWN: OnceLock<bool> = OnceLock::new();
    let shown = *SHOWN.get_or_init(|| {
        let scripted = std::env::var_os("CURSIO_SCRIPT").is_some();
        let wanted = std::env::var_os("CURSIO_MOTION").is_some_and(|value| !value.is_empty());
        shows_motion(scripted, wanted)
    });
    shown && !ASKED_FOR_LESS.load(Ordering::Relaxed)
}

/// Whether a run shows motion at all: a scripted one does not, unless it was asked to.
fn shows_motion(scripted: bool, wanted: bool) -> bool {
    !scripted || wanted
}

/// A dot that breathes while something is going on, and sits still where motion is not wanted.
pub fn breathing(dot: Div, id: impl Into<ElementId>) -> AnyElement {
    if !moves() {
        return dot.into_any_element();
    }
    dot.with_animation(id, Animation::new(Duration::from_millis(900)).repeat(), |dot, delta| {
        dot.opacity(0.3 + 0.7 * (1.0 - (delta * 2.0 - 1.0).abs()))
    })
    .into_any_element()
}

/// How far into its way something is, from how far into its time: quick at
/// first, and settling.
pub fn settle(time: f32) -> f32 {
    1.0 - (1.0 - time.clamp(0.0, 1.0)).powi(3)
}

/// How far into its way something is that goes there and back (a layer that slides aside and returns): slow
/// at both ends, quick between. It is 0 at the start and 1 at the end, and `1 - f(1 - t)` is `f(t)`.
pub fn settle_in_out(time: f32) -> f32 {
    let time = time.clamp(0.0, 1.0);
    if time < 0.5 { 4.0 * time * time * time } else { 1.0 - (2.0 - 2.0 * time).powi(3) / 2.0 }
}

/// The speed of what grows or moves by itself: a panel arriving, the sidebar, the overview. Rex takes a quarter
/// of a second; this is a little under, which is as long as the eye wants and no longer than a person waits.
pub const MOTION: Duration = Duration::from_millis(200);

/// The speed of what only fades: a row or a tab that comes into a list, a button lit by the pointer.
pub const FADE: Duration = Duration::from_millis(150);

/// How long what comes up takes to arrive.
pub const ARRIVAL: Duration = MOTION;

/// How long a row that has begun to ask for the user stays lit while it fades.
pub const LIGHT: Duration = Duration::from_millis(600);

/// What an element does as `done` of `time` goes by, which `step` says; where motion is not wanted (`on` is false: the
/// callers pass `moves()`) it is the element as it is, with no animation in it.
pub fn eased<E: IntoElement + 'static>(
    on: bool,
    element: E,
    id: impl Into<ElementId>,
    time: Duration,
    step: impl Fn(E, f32) -> E + 'static,
) -> AnyElement {
    if !on {
        return element.into_any_element();
    }
    element.with_animation(id, Animation::new(time), step).into_any_element()
}

/// A wash of `fill` over a row that fades away in `LIGHT`: what lights a row once, as its agent begins to ask for the user.
/// `since` is how long ago it began; a row that began longer ago than the wash lasts, and a run where motion is not wanted
/// (`on` is false), get nothing, so that the row is the plain one.
pub fn lit(on: bool, since: Option<Duration>, fill: Hsla, radius: f32, id: impl Into<ElementId>) -> Option<AnyElement> {
    if !on || since.is_none_or(|since| since >= LIGHT) {
        return None;
    }
    let wash = div().absolute().top_0().left_0().size_full().rounded(px(radius)).bg(fill);
    Some(eased(true, wash, id, LIGHT, |wash: Div, done| wash.opacity(1.0 - settle(done))))
}

/// How far a card of a stagger has come when `done` of the whole is done: the cards start `step` apart, each takes
/// `each`, and the whole takes `each` plus a `step` for every card after the first `limit` of them (those come
/// at once with the last of the staggered, so that a long list is not a long wait).
pub fn stagger(done: f32, index: usize, limit: usize, step: Duration, each: Duration) -> f32 {
    // The end is the end, to the last bit: a card must come to rest exactly in its place.
    if done >= 1.0 {
        return 1.0;
    }
    let at = done.max(0.0) * stagger_total(limit, step, each).as_secs_f32();
    let late = step.as_secs_f32() * index.min(limit.saturating_sub(1)) as f32;
    ((at - late) / each.as_secs_f32()).clamp(0.0, 1.0)
}

/// How long a stagger of `limit` cards takes from the first card starting to the last one done.
pub fn stagger_total(limit: usize, step: Duration, each: Duration) -> Duration {
    each + step * limit.saturating_sub(1) as u32
}

/// How big a card is that comes up from `from` of its size to the whole of it, when `done` of the way is done.
pub fn scaled(size: f32, from: f32, done: f32) -> f32 {
    size * (from + (1.0 - from) * settle(done))
}

/// How far below its place it starts.
const RISE: f32 = 8.0;

/// Where something is, and how clear, when `done` of its arrival is done.
pub fn arriving(done: f32) -> (f32, f32) {
    let way = settle(done);
    (way, (1.0 - way) * RISE)
}

/// What comes up (a list, a dialog, a menu) arrives rather than appears: it
/// fades in and rises a few points, in a moment. `id` tells it from the other
/// things that arrive, and it starts again when it is brought up again.
pub fn arrive(card: Div, id: &'static str) -> AnyElement {
    if !moves() {
        return card.into_any_element();
    }
    card.with_animation(id, Animation::new(ARRIVAL), |card, done| {
        let (clear, below) = arriving(done);
        card.opacity(clear).mt(px(below))
    })
    .into_any_element()
}

/// A card that floats above the window: the settings, the welcome. It is
/// opaque, and the caller says how big it is.
pub fn card(theme: Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(CARD_RADIUS))
        .bg(theme.overlay)
        .border_1()
        .border_color(theme.overlay_border)
        .shadow(soft_shadow(gpui_kit::black().opacity(0.28), 48.0))
}

/// How tall a row of a menu is.
pub const MENU_ROW: f32 = 28.0;

/// A row of a menu: the words, a picture before them when there is one, and
/// at the end what else says it (the keys). What the row does is for the
/// caller to add. It is lit when it is pointed at, and a little more while it
/// is pressed, and `cursor` lights it for the keyboard.
pub fn menu_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    hint: Option<SharedString>,
    lead: Option<AnyElement>,
    enabled: bool,
    cursor: bool,
    theme: Theme,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(MENU_ROW))
        .px(px(10.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .rounded(px(7.0))
        .cursor_pointer()
        .text_size(px(12.5))
        .text_color(if enabled { theme.text } else { theme.text_faint })
        .when(cursor, |row| row.bg(theme.pill_hover))
        .hover(|style| style.bg(theme.pill_hover))
        .active(|style| style.bg(theme.pill_active))
        .children(lead)
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
        .children(hint.map(|hint| div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(hint)))
}

/// What a line of a menu of the library holds: the words, and at the end what else says it (the keys). The menu
/// lights it when it is pointed at or reached by the keys, and takes the click.
pub fn menu_line(label: impl Into<SharedString>, hint: Option<SharedString>, enabled: bool, theme: Theme) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(10.0))
        .text_size(px(12.5))
        .text_color(if enabled { theme.text } else { theme.text_faint })
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
        .children(hint.map(|hint| div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(hint)))
}

/// A menu of the library where it was asked for, over the whole window: what is behind it takes no clicks, and a
/// click on the layer is a click "anywhere else" (`away`). The menu lets itself go when Esc is pressed, a line is
/// taken or a click lands outside it, and says so (`DismissEvent`); where it opens is kept inside the window.
pub fn popup_layer(id: &'static str, menu: &Entity<PopupMenu>, at: (f32, f32), away: MenuDismiss) -> AnyElement {
    let (away_left, away_right) = (away.clone(), away);
    div()
        .id(id)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| away_left(window, cx))
        .on_mouse_down(MouseButton::Right, move |_, window, cx| away_right(window, cx))
        .child(arrive(
            div().child(
                anchored().position(point(px(at.0), px(at.1))).snap_to_window_with_margin(px(8.0)).child(
                    // The library keeps its menu flat (see `apply_component_theme`): this one floats like the rest.
                    div().rounded(px(CARD_RADIUS)).shadow(soft_shadow(gpui_kit::black().opacity(0.28), 48.0)).child(menu.clone()),
                ),
            ),
            id,
        ))
        .into_any_element()
}

/// How tall a menu is with this many rows and rules between them.
pub fn menu_height(rows: usize, rules: usize) -> f32 {
    rows as f32 * MENU_ROW + rules as f32 * 9.0 + 12.0
}

/// What a menu does with the keys it does not take itself.
pub type MenuKeys = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;
/// What a menu does when it is let go.
pub type MenuDismiss = Rc<dyn Fn(&mut Window, &mut App)>;

/// A menu over the whole window: a card with the rows in it, put where it was
/// asked for and kept inside the window, that takes the keyboard (`focus`) and
/// lets it go when `dismiss` is told: by Esc, or by a click anywhere else.
/// `keys` hears the other keys first.
#[allow(clippy::too_many_arguments)]
pub fn menu_overlay(
    id: &'static str,
    focus: &FocusHandle,
    at: (f32, f32),
    window_size: (f32, f32),
    width: f32,
    height: f32,
    rows: Vec<AnyElement>,
    keys: Option<MenuKeys>,
    dismiss: MenuDismiss,
    theme: Theme,
) -> AnyElement {
    let left = at.0.min(window_size.0 - width - 8.0).max(8.0);
    let top = at.1.min(window_size.1 - height - 8.0).max(8.0);
    let (away_left, away_right, escape) = (dismiss.clone(), dismiss.clone(), dismiss);
    div()
        .id(id)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .track_focus(focus)
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                escape(window, cx);
            } else if let Some(keys) = &keys {
                keys(event, window, cx);
            }
        })
        // Anywhere else closes it.
        .on_mouse_down(MouseButton::Left, move |_, window, cx| away_left(window, cx))
        .on_mouse_down(MouseButton::Right, move |_, window, cx| away_right(window, cx))
        .child(arrive(
            card(theme)
                .absolute()
                .top(px(top))
                .left(px(left))
                .w(px(width))
                // What is inside is not "anywhere else".
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .child(div().flex().flex_col().p(px(6.0)).children(rows)),
            id,
        ))
        .into_any_element()
}

/// The pill that holds a row of choices (see `segment`).
pub fn segments() -> Div {
    div().flex_none().flex().items_center().gap(px(2.0)).p(px(2.0)).rounded(px(RADIUS))
}

/// One choice in the row: the one that is chosen is raised. Colours are the
/// theme's, and what a click does is for the caller to add.
pub fn segment(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool, theme: Theme) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(26.0))
        .px(px(12.0))
        .flex()
        .items_center()
        .rounded(px(RADIUS - 2.0))
        .cursor_pointer()
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .when(active, |segment| {
            segment
                .bg(theme.pill_active)
                .border_1()
                .border_color(theme.pill_active_border)
                .text_color(theme.text)
                .shadow(soft_shadow(theme.card_shadow, 4.0))
        })
        .when(!active, |segment| {
            segment
                .border_1()
                .border_color(gpui_kit::transparent_black())
                .text_color(theme.text_dim)
                .hover(|style| style.bg(theme.pill_hover))
                .active(|style| style.bg(theme.pill_active))
        })
        .child(label.into())
}

/// What shows beside the pointer when it rests on a control: what the control
/// does, said in a few words, and the key that does the same, so that a
/// control that is a picture is not a riddle, and the key is learnt from it.
pub struct Tip {
    label: SharedString,
    hint: Option<SharedString>,
    key: Option<SharedString>,
    theme: Theme,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .max_w(px(300.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(RADIUS))
            .bg(theme.overlay)
            .border_1()
            .border_color(theme.overlay_border)
            .shadow(soft_shadow(gpui_kit::black().opacity(0.22), 18.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(self.label.clone())
                    .children(self.key.clone().map(|key| key_cap(&key, theme))),
            )
            .children(
                self.hint
                    .clone()
                    .map(|hint| div().text_size(px(11.0)).line_height(px(15.0)).text_color(theme.text_dim).child(hint)),
            )
    }
}

/// The key that does what a control does, as the library's key cap when it can be told as a keystroke (`⇧⌘D`),
/// and as it was written when it cannot.
fn key_cap(text: &str, theme: Theme) -> AnyElement {
    match keystroke_of(text) {
        Some(stroke) => Kbd::new(stroke).into_any_element(),
        None => div().text_color(theme.text_faint).font_weight(FontWeight::NORMAL).child(text.to_string()).into_any_element(),
    }
}

/// The keystroke that symbols such as `⇧⌘D` stand for: the modifiers in front of the key.
fn keystroke_of(symbols: &str) -> Option<Keystroke> {
    let (mut control, mut option, mut shift, mut command) = (false, false, false, false);
    let mut key = String::new();
    for ch in symbols.chars() {
        match ch {
            '\u{2303}' => control = true,
            '\u{2325}' => option = true,
            '\u{21e7}' => shift = true,
            '\u{2318}' => command = true,
            other => key.extend(other.to_lowercase()),
        }
    }
    if key.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for (held, name) in [(control, "ctrl"), (option, "alt"), (shift, "shift"), (command, "cmd")] {
        if held {
            parts.push(name);
        }
    }
    parts.push(&key);
    Keystroke::parse(&parts.join("-")).ok()
}

/// The same for a label that is not known beforehand: the words of a row that was cut short to fit.
pub fn tip_of(
    label: String,
    hint: Option<&'static str>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let label = SharedString::from(label);
    move |_, cx| {
        let label = label.clone();
        cx.new(|_| Tip { label, hint: hint.map(SharedString::from), key: None, theme }).into()
    }
}

/// The same, with a line more that is not known beforehand either.
pub fn tip_with(
    label: String,
    hint: String,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let (label, hint) = (SharedString::from(label), SharedString::from(hint));
    move |_, cx| {
        let (label, hint) = (label.clone(), hint.clone());
        cx.new(|_| Tip { label, hint: Some(hint), key: None, theme }).into()
    }
}

/// The tooltip of a control (`.tooltip(tip(..))`): what it is, a line more
/// about it when that helps, and its key when it has one.
pub fn tip(
    label: &'static str,
    hint: Option<&'static str>,
    key: Option<String>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |_, cx| {
        cx.new(|_| Tip {
            label: label.into(),
            hint: hint.map(SharedString::from),
            key: key.clone().map(SharedString::from),
            theme,
        })
        .into()
    }
}

/// A dot of a colour: how something stands.
pub fn dot(color: gpui_kit::Hsla, size: f32) -> Div {
    div().size(px(size)).flex_none().rounded_full().bg(color)
}

/// What is shown in a disc of an agent.
#[derive(Clone)]
pub enum Face {
    /// Its two letters.
    Initials(String),
    /// A picture the user chose.
    Glyph(&'static str),
    /// What the program is: its logo.
    Logo(&'static str),
}

/// What is drawn on a colour so that it can be read: white where white can be
/// (the colour is deep enough), the dark of the theme's own text where it
/// cannot (amber, lime).
pub fn on_tint(tint: gpui_kit::Hsla) -> gpui_kit::Hsla {
    let rgb = tint.to_rgb();
    let line = |part: f32| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
    let light = 0.2126 * line(rgb.r) + 0.7152 * line(rgb.g) + 0.0722 * line(rgb.b);
    // How much white stands out from it, as the web counts contrast. A picture
    // is bold, so a little under what small print wants is enough.
    if 1.05 / (light + 0.05) >= 2.4 { gpui_kit::white() } else { gpui_kit::rgb(0x14181d).into() }
}

/// The face of a colour that is filled: a little lighter above, a little
/// deeper below, so that a disc is a thing and not a stain.
pub fn tile(tint: gpui_kit::Hsla) -> gpui_kit::Background {
    use crate::theme::mix;
    gpui_kit::linear_gradient(
        180.0,
        gpui_kit::linear_color_stop(mix(tint, gpui_kit::white(), 0.16), 0.0),
        gpui_kit::linear_color_stop(mix(tint, gpui_kit::black(), 0.14), 1.0),
    )
}

/// How big the letters of a disc are set, for a disc of `disc` points with `letters` letters in it. One letter
/// fills more of the circle than two do. A disc of 16 or more never gets letters under 8.5 points: the tab
/// strip's is 16, and at 0.42 of it the letters were a smudge. Two letters stay inside the circle: two capitals of
/// a semibold system font are about 1.25 times the size wide and 0.72 times it high.
pub fn initials_size(disc: f32, letters: usize) -> f32 {
    let wanted = if letters <= 1 { disc * 0.56 } else { disc * 0.46 };
    if disc >= 16.0 { wanted.max(8.5) } else { wanted }
}

/// The disc an agent is told by: its colour, filled, with its letters or the
/// picture that was chosen for it drawn on it. A ring in the colour of how it
/// stands goes round it when it is at work, wants something, or failed. It is
/// not see-through, so that discs can lie over one another.
pub fn disc(size: f32, tint: u32, face: Face, ring: Option<gpui_kit::Hsla>, theme: Theme) -> Div {
    use crate::theme::Appearance;
    let tint: gpui_kit::Hsla = gpui_kit::rgb(tint).into();
    let on = on_tint(tint);
    // The rim that sets a disc off from what is under it.
    let rim = match theme.appearance {
        Appearance::Dark => gpui_kit::white().opacity(0.22),
        Appearance::Light => gpui_kit::black().opacity(0.12),
    };
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(tile(tint))
        .map(|disc| match ring {
            Some(ring) => disc.border_2().border_color(ring),
            None => disc.border_1().border_color(rim),
        })
        .child(match face {
            Face::Initials(letters) => div()
                .text_size(px(initials_size(size, letters.chars().count())))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(on)
                .child(SharedString::from(letters))
                .into_any_element(),
            Face::Glyph(path) => crate::workspace::glyph(path, size * 0.56, on).into_any_element(),
            // A logo fills more of its square than a picture does.
            Face::Logo(path) => crate::workspace::glyph(path, size * 0.6, on).into_any_element(),
        })
}

/// A third of a ring that turns while something is at work (a tool that runs, an agent that thinks). Where motion is not
/// wanted (see `moves`) it is a dot of the same colour in the same place, so that what is beside it does not move.
pub fn spinner(size: f32, color: gpui_kit::Hsla, id: impl Into<ElementId>) -> AnyElement {
    if !moves() {
        return div().size(px(size)).flex_none().flex().items_center().justify_center().child(dot(color, (size * 0.45).round())).into_any_element();
    }
    gpui_kit::svg()
        .path(crate::assets::ARC)
        .size(px(size))
        .flex_none()
        .text_color(color)
        .with_animation(id, Animation::new(Duration::from_millis(900)).repeat(), |svg, delta| {
            svg.with_transformation(gpui_kit::Transformation::rotate(gpui_kit::percentage(delta)))
        })
        .into_any_element()
}

/// How far something has come, as a ring of this size: `percent` of it is drawn in `color`, clockwise from the top, over a faint
/// track. The fraction is taken to the nearest five, which are the only rings that are ever made (see `assets`).
pub fn ring(percent: u32, size: f32, color: gpui_kit::Hsla) -> gpui_kit::Svg {
    let step = (percent.min(100) + 2) / 5 * 5;
    gpui_kit::svg().path(SharedString::from(format!("cursio/ring-{step}.svg"))).size(px(size)).flex_none().text_color(color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_mixed_with_another_goes_from_the_one_to_the_other() {
        use crate::theme::mix;
        let (black, white) = (gpui_kit::black(), gpui_kit::white());
        assert_eq!(mix(black, white, 0.0).to_rgb().r, 0.0);
        assert!((mix(black, white, 1.0).to_rgb().r - 1.0).abs() < 1e-4);
        let half = mix(black, white, 0.5).to_rgb();
        assert!((half.r - 0.5).abs() < 1e-3 && (half.g - 0.5).abs() < 1e-3 && (half.b - 0.5).abs() < 1e-3);
        // More than all of it, or less than none, is all, or none.
        assert!((mix(black, white, 3.0).to_rgb().r - 1.0).abs() < 1e-4);
        assert_eq!(mix(black, white, -2.0).to_rgb().r, 0.0);
    }

    #[test]
    fn the_letters_of_a_disc_are_as_big_as_the_disc_allows_and_never_a_smudge() {
        // One letter about 0.56 of the disc, two about 0.46.
        for disc in [20.0_f32, 22.0, 28.0, 32.0, 40.0] {
            assert!((initials_size(disc, 1) - disc * 0.56).abs() < 1e-3, "{disc}");
            assert!((initials_size(disc, 2) - disc * 0.46).abs() < 1e-3, "{disc}");
        }
        // The tab strip's disc is 16: its two letters are held at the floor, one letter is above it.
        assert_eq!(initials_size(16.0, 2), 8.5);
        assert!((initials_size(16.0, 1) - 8.96).abs() < 1e-3);
        // Never under 8.5 for a disc of 16 or more, and a smaller disc keeps its proportion.
        for tenths in 160..=640 {
            let disc = tenths as f32 / 10.0;
            for letters in 1..=2 {
                assert!(initials_size(disc, letters) >= 8.5, "{disc} with {letters}");
            }
        }
        assert!((initials_size(12.0, 2) - 5.52).abs() < 1e-3);
        // Nothing is no letters: it is set as one.
        assert_eq!(initials_size(32.0, 0), initials_size(32.0, 1));
        // Two capitals are about 1.25 times the size wide and 0.72 high, one about half as wide: the box they fill
        // sits inside the circle of the disc.
        for tenths in 120..=640 {
            let disc = tenths as f32 / 10.0;
            for (letters, wide) in [(1, 0.625), (2, 1.25)] {
                let size = initials_size(disc, letters);
                let (across, up) = (size * wide, size * 0.72);
                assert!(across.hypot(up) <= disc, "{disc} with {letters}: {across} x {up}");
            }
        }
    }

    #[test]
    fn what_is_drawn_on_a_colour_can_be_read_on_it() {
        use crate::mark::TINTS;
        let white = gpui_kit::white().to_rgb();
        let contrast = |a: f32, b: f32| (a.max(b) + 0.05) / (a.min(b) + 0.05);
        let line = |part: f32| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
        let light = |hsla: gpui_kit::Hsla| {
            let rgb = hsla.to_rgb();
            0.2126 * line(rgb.r) + 0.7152 * line(rgb.g) + 0.0722 * line(rgb.b)
        };
        for (name, rgb) in TINTS {
            let tint: gpui_kit::Hsla = gpui_kit::rgb(rgb).into();
            let on = on_tint(tint);
            // Whichever is drawn, it stands out from the colour.
            let seen = contrast(light(tint), light(on));
            assert!(seen >= 2.4, "{name}: {seen}");
            // The pale ones carry the dark, the deep ones white.
            let is_white = (on.to_rgb().r - white.r).abs() < 1e-3;
            assert_eq!(is_white, !matches!(name, "amber" | "lime"), "{name}");
        }
    }

    #[test]
    fn the_key_of_a_tooltip_is_the_keystroke_it_is_written_as() {
        let stroke = keystroke_of("\u{21e7}\u{2318}D").expect("a key with two modifiers");
        assert!(stroke.modifiers.shift && stroke.modifiers.platform && !stroke.modifiers.alt && !stroke.modifiers.control);
        assert_eq!(stroke.key, "d");
        // Whatever is not a modifier is the key, a comma too.
        assert_eq!(keystroke_of("\u{2318},").map(|stroke| stroke.key), Some(",".to_string()));
        // Modifiers alone are no key.
        assert!(keystroke_of("\u{2318}\u{21e7}").is_none());
        assert!(keystroke_of("").is_none());
        // The cap says it as it was written.
        #[cfg(target_os = "macos")]
        for written in ["\u{2318}T", "\u{21e7}\u{2318}D", "\u{2318},", "\u{2325}\u{2318}K", "\u{2303}\u{2318}A"] {
            assert_eq!(Kbd::format(&keystroke_of(written).unwrap()), written);
        }
    }

    #[test]
    fn a_scripted_run_shows_no_motion_unless_it_was_asked_to() {
        assert!(shows_motion(false, false));
        assert!(!shows_motion(true, false));
        assert!(shows_motion(true, true));
    }

    #[test]
    fn what_arrives_starts_clear_of_nothing_and_ends_in_its_place() {
        assert_eq!(arriving(0.0), (0.0, RISE));
        assert_eq!(arriving(1.0), (1.0, 0.0));
        // Past the end it stays where it ended, and before the start where it began.
        assert_eq!(arriving(2.0), (1.0, 0.0));
        assert_eq!(arriving(-1.0), (0.0, RISE));
        // It settles: more of the way is done in the first half than in the second.
        let (half, _) = arriving(0.5);
        assert!(half > 0.5 && half < 1.0);
        // And it never goes back; how clear it is and how far below are one way, seen twice.
        let mut last = 0.0;
        for step in 0..=20 {
            let (way, below) = arriving(step as f32 / 20.0);
            assert!(way >= last);
            assert!((way * RISE + below - RISE).abs() < 1e-4);
            last = way;
        }
    }

    #[test]
    fn what_goes_there_and_back_is_slow_at_both_ends_and_the_same_from_either() {
        assert_eq!(settle_in_out(0.0), 0.0);
        assert_eq!(settle_in_out(1.0), 1.0);
        assert!((settle_in_out(0.5) - 0.5).abs() < 1e-6);
        // Outside its time it is at an end.
        assert_eq!(settle_in_out(-3.0), 0.0);
        assert_eq!(settle_in_out(7.0), 1.0);
        let mut last = 0.0;
        for step in 0..=100 {
            let time = step as f32 / 100.0;
            let way = settle_in_out(time);
            assert!(way >= last, "{time}: {way} after {last}");
            // Seen from the other end it is the same way, turned round.
            assert!((way + settle_in_out(1.0 - time) - 1.0).abs() < 1e-5, "{time}");
            last = way;
        }
        // Slow at the start (less than the ease-out has done) and quick in the middle.
        assert!(settle_in_out(0.2) < settle(0.2));
        assert!(settle_in_out(0.55) - settle_in_out(0.45) > settle_in_out(0.1) - settle_in_out(0.0));
    }

    #[test]
    fn what_grows_takes_longer_than_what_only_fades_and_neither_is_slow() {
        assert!(MOTION > FADE);
        assert!(MOTION <= Duration::from_millis(250), "Rex takes a quarter of a second at most");
        assert!(FADE >= Duration::from_millis(100));
        assert_eq!(ARRIVAL, MOTION);
    }

    #[test]
    fn cards_of_a_stagger_start_a_step_apart_and_the_whole_ends_with_the_last() {
        let (step, each) = (Duration::from_millis(20), Duration::from_millis(150));
        let limit = 8;
        let total = stagger_total(limit, step, each);
        assert_eq!(total, Duration::from_millis(150 + 7 * 20));
        // At the start nothing has come; at the end every card is whole.
        for card in 0..12 {
            assert_eq!(stagger(0.0, card, limit, step, each), 0.0, "card {card}");
            assert_eq!(stagger(1.0, card, limit, step, each), 1.0, "card {card}");
        }
        // The first begins at once and a later one waits for its turn: 40 ms in, the first has come 40 of 150 and the
        // third is just starting.
        let at = 40.0 / total.as_millis() as f32;
        assert!((stagger(at, 0, limit, step, each) - 40.0 / 150.0).abs() < 1e-4);
        assert!(stagger(at, 2, limit, step, each).abs() < 1e-4);
        assert_eq!(stagger(at, 3, limit, step, each), 0.0);
        // Each card is steady in its time: it never goes back.
        for card in 0..10 {
            let mut last = 0.0;
            for tick in 0..=50 {
                let way = stagger(tick as f32 / 50.0, card, limit, step, each);
                assert!(way >= last, "card {card}");
                last = way;
            }
        }
        // Past the first eight they come with the eighth: forty cards are no longer a wait than eight.
        for tick in 0..=20 {
            let done = tick as f32 / 20.0;
            assert_eq!(stagger(done, 8, limit, step, each), stagger(done, 7, limit, step, each));
            assert_eq!(stagger(done, 39, limit, step, each), stagger(done, 7, limit, step, each));
        }
        // One card, or none, is plainly one fade.
        assert_eq!(stagger_total(1, step, each), each);
        assert_eq!(stagger_total(0, step, each), each);
        assert!((stagger(0.5, 0, 1, step, each) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_card_that_comes_up_grows_from_a_little_under_its_size_to_the_whole() {
        assert!((scaled(200.0, 0.96, 0.0) - 192.0).abs() < 1e-4);
        assert!((scaled(200.0, 0.96, 1.0) - 200.0).abs() < 1e-4);
        let mut last = 0.0;
        for step in 0..=20 {
            let size = scaled(200.0, 0.96, step as f32 / 20.0);
            assert!(size >= last && (192.0..=200.0).contains(&size));
            last = size;
        }
    }

    #[test]
    fn a_row_is_lit_once_for_a_while_and_only_where_motion_is_wanted() {
        let wash = |on, since| lit(on, since, gpui_kit::white().opacity(0.18), 10.0, "a-test");
        let kind = |element: Option<AnyElement>| element.map(|mut element| element.downcast_mut::<gpui_kit::AnimationElement<Div>>().is_some());
        // Fresh, and wanted: a wash that is animated.
        assert_eq!(kind(wash(true, Some(Duration::ZERO))), Some(true));
        assert_eq!(kind(wash(true, Some(LIGHT - Duration::from_millis(1)))), Some(true));
        // Over (it fades in LIGHT), never begun, or motion not wanted: no wash at all, the plain row.
        assert!(wash(true, Some(LIGHT)).is_none());
        assert!(wash(true, None).is_none());
        assert!(wash(false, Some(Duration::ZERO)).is_none());
        assert_eq!(LIGHT, Duration::from_millis(600));
    }

    /// What kind of element `eased` made, which is all there is to see of it without a window.
    fn made(on: bool) -> (bool, bool) {
        let mut element = eased(on, div(), "a-test", FADE, |element: Div, done| element.opacity(done));
        (element.downcast_mut::<Div>().is_some(), element.downcast_mut::<gpui_kit::AnimationElement<Div>>().is_some())
    }

    #[test]
    fn where_motion_is_not_wanted_the_element_is_the_plain_one() {
        // Off: the very div that was given, with no animation round it. On: the animation, and not the plain div.
        assert_eq!(made(false), (true, false));
        assert_eq!(made(true), (false, true));
    }
}
