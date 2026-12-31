//! What the dialogs have in common, so that a button is the same thing
//! wherever it is, and a card the same card.

use crate::config::AgentIcons;
use crate::design::{self, Lit, Surface as _, Tone};
use crate::theme::Theme;
use crate::vendors::MarkInk;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use crate::controls::DropdownFramed as _;
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::scroll::{ScrollableElement as _, ScrollbarAxis};
use gpui_kit::component::{Icon, Size, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::{lens, px, raw};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, AnyView, App, AppContext as _, Bounds, ClickEvent, Context, Div, Element,
    ElementId, FocusHandle, FontWeight, GlobalElementId, Hsla, InspectorElementId, InteractiveElement, Interactivity,
    IntoElement, KeyDownEvent, LayoutId, MouseButton, ParentElement, Pixels, Point, Render, RenderOnce, ScrollHandle,
    SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Window, canvas, div, point,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::OnceLock;
#[cfg(not(test))]
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use crate::design::{Corner, Form, Shaped};
use std::time::{Duration, Instant};

/// The flags of motion live in the engine (`motion_flags`): it reads some of them. The window's callers say them here.
pub use crate::motion_flags::{MotionMode, deterministic_clock, fades, moves, parse_motion_mode, step_mode, still};
#[cfg(test)]
pub(crate) use crate::testkit::motion_flags::asked_for_less_in_test;

/// The way back from `follow_the_system` for a window test that turned the flag (the flag is `motion_flags`'). It is a function here and not a re-export because
/// `probe::flag_rules` reads this file after its first `#[cfg(test)]` as test code, `follow_the_system` with it, and wants the name of a way back in the same file.
#[cfg(test)]
pub fn forget_the_ask_for_less_in_test() {
    crate::testkit::motion_flags::forget_the_ask_for_less_in_test();
}

/// How much a button matters. There is no outlined kind: a button is told from what it is on by a tone, and not by a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The one thing to do here: filled (the accent in a scheme that has a colour, the text's own colour in the two that have
    /// not).
    Primary,
    /// Something else that can be done: a tone, no line (the design calls it Quiet).
    Secondary,
    /// A word that is a button, with nothing round it until it is pointed at (the design calls it Ghost).
    Quiet,
}

#[cfg(test)]
thread_local! {
    /// The kind of each button that `button` made since `forget_buttons`, by its id: what the kit's rules for the settings read to say which
    /// buttons a page filled (`window_tests/buttons_calm.rs`). A window is one thread, so one list for each test.
    static BUTTONS_DRAWN: RefCell<std::collections::BTreeMap<String, Kind>> = const { RefCell::new(std::collections::BTreeMap::new()) };
}

/// Starts the list of the buttons that are drawn afresh (tests only).
#[cfg(test)]
pub(crate) fn forget_buttons() {
    BUTTONS_DRAWN.with(|drawn| drawn.borrow_mut().clear());
}

/// The kind of each button drawn since `forget_buttons`, by its id (tests only).
#[cfg(test)]
pub(crate) fn buttons_drawn() -> std::collections::BTreeMap<String, Kind> {
    BUTTONS_DRAWN.with(|drawn| drawn.borrow().clone())
}

/// A button with a word on it. What it does is for the caller to add. It is the
/// library's button, in the colours the theme gave it (`theme::apply_component_theme`):
/// it has what a button of the library has, a ring where the keyboard is, and
/// that a key presses it.
///
/// Its words are drawn at 14, and that is what it asks for (`b905`): the library puts the label of a button at its own small size over the size that
/// the button's box is asked, so the 12.5 that stood here was never the size of any word that a button drew. Measured in `button_text_tests`: the
/// label is the same width whether the box asks 12.5 or 14, and it is the width of 14, so asking 14 moves nothing in any picture.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, kind: Kind, theme: Theme) -> Button {
    button_inner(id.into(), label.into(), kind, theme)
}

#[inline(never)]
fn button_inner(id: ElementId, label: SharedString, kind: Kind, theme: Theme) -> Button {
    base_button(id, kind, theme).label(label)
}

/// What a button is before it has a word: the box, the size and the weight of its words, and its colours.
#[inline(never)]
fn base_button(id: ElementId, kind: Kind, theme: Theme) -> Button {
    #[cfg(test)]
    BUTTONS_DRAWN.with(|drawn| drawn.borrow_mut().insert(id.to_string(), kind));
    let button = Button::new(id)
        .with_size(Size::Small)
        .h(px(28.0))
        .px(px(14.0))
        .text_size(px(14.0))
        .font_weight(crate::theme::medium());
    match kind {
        // The fill is the accent of the look: the sheet that edits a look is told so where the button is pressed (`window_spots`).
        Kind::Primary => button.primary().children(crate::window_spots::mark_button(crate::theme::custom::spots::Owner::ACCENT)),
        // The colours of the library's secondary are the quiet tones (`theme::apply_component_theme`).
        Kind::Secondary => button.secondary(),
        // The same with nothing under it at rest: the tone comes when it is pointed at.
        Kind::Quiet => button.secondary().bg(gpui_kit::transparent_black()).text_color(theme.text),
    }
}

/// The words of a control whose word changes with what it is doing (`Copy` and then `Copied`): `words` are all the words it can have and `shown` is the one it has now, which is returned for the
/// label that a reader of the screen is told. The words that are not shown are laid out in the same box as the one that is, unseen and no taller than a line of nothing, so that the box is as wide
/// as the widest of them whichever is shown.
pub fn room_for_words(words: &[&str], shown: usize) -> (String, Div) {
    let now = words.get(shown).copied().unwrap_or_default().to_string();
    let unseen = words.iter().map(|word| div().h_0().overflow_hidden().whitespace_nowrap().invisible().child(SharedString::from(word.to_string())));
    let stack = div().flex().flex_col().items_center().child(div().whitespace_nowrap().child(SharedString::from(now.clone()))).children(unseen);
    (now, stack)
}

/// A button whose word changes with what it is doing (`Copy` and then `Copied`, `Check now` and then `Checking…`): `words` are all the words it can have and `shown` is the one it has now. The
/// button is as wide as the widest of them (`room_for_words`): it stays in its box when the word changes, and what stands beside it does not move, nor does the edge that the person's hand is on.
pub fn button_of(id: impl Into<ElementId>, words: &[&str], shown: usize, kind: Kind, theme: Theme) -> Button {
    button_of_inner(id.into(), words, shown, kind, theme)
}

#[inline(never)]
fn button_of_inner(id: ElementId, words: &[&str], shown: usize, kind: Kind, theme: Theme) -> Button {
    let (now, stack) = room_for_words(words, shown);
    base_button(id, kind, theme).accessibility_label(now).child(stack)
}

/// A button of `button`, for a thing that is picked (a card of the Board with the keys on it): the Secondary one is filled with the very colour that such a thing is lit to and would
/// be a word with no box on it, so this one has the fill that goes a step further (`design::quiet_on_picked`), and its states from there. The fill at rest is the button's own
/// (`bg`): the kit lays the colour of a custom button on what is under it at a fifth of its alpha, which made the box two steps of 256 from the card; the pointed and pressed
/// fills are the variant's, and the kit draws them as they are given.
pub fn on_picked(button: Button, theme: Theme, cx: &App) -> Button {
    let fills = design::quiet_on_picked(&theme);
    button.custom(ButtonCustomVariant::new(cx).color(fills.fill).foreground(fills.ink).hover(fills.hover).active(fills.pressed)).bg(fills.fill)
}

/// A word on a small chip, to pick one of a few: the one that is chosen is filled with a tone, the others are words. It is
/// the library's button as well, a little smaller than the rest.
pub fn chip(id: impl Into<ElementId>, label: impl Into<SharedString>, chosen: bool, theme: Theme) -> Button {
    chip_inner(id.into(), label.into(), chosen, theme)
}

#[inline(never)]
fn chip_inner(id: ElementId, label: SharedString, chosen: bool, theme: Theme) -> Button {
    let chip = Button::new(id)
        .label(label)
        .with_size(Size::Small)
        .h(px(26.0))
        .px(px(10.0))
        .flex_none()
        .text_size(px(12.5))
        .secondary();
    if chosen { chip.text_color(theme.text) } else { chip.bg(gpui_kit::transparent_black()).text_color(theme.text_dim) }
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
    round_button_inner(id.into(), icon, theme, size)
}

#[inline(never)]
fn round_button_inner(id: ElementId, icon: &'static str, theme: Theme, size: f32) -> RoundButton {
    let button = Button::new(id)
        .icon(Icon::empty().path(icon))
        // The library draws the picture at three quarters of the size it is given: this makes it one of the three sizes of a picture.
        .with_size(Size::Size(px(crate::controls::round_picture(size) * 4.0 / 3.0)))
        .shaped(Form::Round)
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
    pub fn tooltip(self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.tooltip_inner(Rc::new(build))
    }

    #[inline(never)]
    fn tooltip_inner(mut self, build: TipView) -> Self {
        // GPUI waits nothing: the wait is the tooltip's own, so that the next of a run (`TIP_WARM`) can have none.
        self.button.interactivity().tooltip_show_delay(Duration::ZERO);
        self.button.interactivity().tooltip(move |window, cx| {
            let view = build(window, cx);
            if let Ok(tip) = view.clone().downcast::<Tip>() {
                tip.update(cx, |tip, _| tip_arrives(tip));
            }
            view
        });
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
        let (hover, pressed) = (design::hover(&theme, Tone::Raised), design::pressed(&theme, Tone::Raised));
        let look = ButtonCustomVariant::new(cx).color(gpui_kit::transparent_black()).foreground(theme.text_dim).hover(hover).active(pressed);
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

/// A small button painted in colours of its own (the project a tab belongs to, how much has changed, what is to be set
/// up). A label that is a control is a small rectangle, as a chip is (`Form::Chip`); only what SAYS a state or a count
/// is a pill, and that is not drawn with this. It is the library's button, so it has what a button of the library has:
/// the pointer, the press, a label that a screen reader reads. It is not reached with the Tab key: Tab belongs to the
/// terminal. What it holds (a word, a dot, a picture) is the caller's to add, and so is what it does (`on_click`).
#[derive(IntoElement)]
pub struct Pill {
    button: Button,
    colours: Colours,
    /// Where it was drawn, for its tooltip, which stands beside it (`Anchor`); the mark is drawn only when it has one.
    anchor: Anchor,
    tipped: bool,
}

/// A pill of this height, with its colours. Its fill at rest is the pill's own (`bg`, which a caller may put another over): the kit lays the
/// colour of a custom button on what is under it at a fifth of its alpha, which left a primary pill grey with dark words on it (2.3 to 1).
pub fn pill(id: impl Into<ElementId>, height: f32, colours: Colours) -> Pill {
    pill_inner(id.into(), height, colours)
}

#[inline(never)]
fn pill_inner(id: ElementId, height: f32, colours: Colours) -> Pill {
    let button = Button::new(id)
        .with_size(Size::XSmall)
        .h(px(height))
        .p_0()
        .gap(px(5.0))
        .shaped(Form::Chip)
        .bg(colours.fill)
        .flex_none()
        .cursor_pointer()
        .tab_stop(false);
    Pill { button, colours, anchor: Anchor::default(), tipped: false }
}

impl Pill {
    /// What is done when it is clicked.
    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.button = self.button.on_click(handler);
        self
    }

    /// What shows beside the pill when it is rested on.
    pub fn tooltip(mut self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.anchor.hang(self.button.interactivity(), build);
        self.tipped = true;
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
        // A pill always has what it holds as a child, so the mark does not make it a button that is only a picture.
        self.button.children(self.tipped.then(|| self.anchor.mark())).custom(look)
    }
}

/// What scrolls, with the library's scrollbar at its edge: the bar shows while the content moves or is pointed
/// at, and can be taken and dragged. `area` is the element that scrolls and tracks `handle`; what comes out takes
/// the room in a column that `area` would have taken.
pub fn scrolling(area: impl IntoElement, handle: &ScrollHandle) -> Div {
    scrolling_inner(area.into_any_element(), handle)
}

#[inline(never)]
fn scrolling_inner(area: AnyElement, handle: &ScrollHandle) -> Div {
    div().relative().flex_1().min_h_0().flex().flex_col().child(area).vertical_scrollbar(handle)
}

/// `scrolling` for an area that goes sideways as well (it has `overflow_x_scroll` too): each axis has its bar at its own edge, shown as
/// the other is, while there is more of that axis than the window holds.
pub fn scrolling_both(area: impl IntoElement, handle: &ScrollHandle) -> Div {
    scrolling_both_inner(area.into_any_element(), handle)
}

#[inline(never)]
fn scrolling_both_inner(area: AnyElement, handle: &ScrollHandle) -> Div {
    div().relative().flex_1().min_h_0().flex().flex_col().child(area).scrollbar(handle, ScrollbarAxis::Both)
}

/// Takes what the system says of motion, which the library has read into the app: at the start, and each time the
/// window is brought up, since macOS tells no one when it is switched. In `CURSIO_MOTION=step`, `cx.reduce_motion()`
/// is turned on so GPUI's own `with_animation` renders its steady end state rather than sampling wall-clock `Instant::now()`,
/// while `motion_flags::ASKED_FOR_LESS` stays false so `moves()`, `Eased` and `Shimmer` step with `widgets::now()`.
pub fn follow_the_system(cx: &mut App) {
    // How hot the system says it is decides the pace of the loops that never end (`pace`); the platform tells when that changes.
    pace::watch_thermal(cx);
    if step_mode() {
        cx.set_reduce_motion(true);
        crate::theme::sync_scrollbar_motion(cx);
        return;
    }
    // `reduce_motion = "on" | "off"` is the file's own word over what the library read from the system (`access::motion_reduced`);
    // `auto` leaves it as it was read.
    let reduced = crate::access::motion_reduced(crate::access::motion_setting(), cx.reduce_motion());
    cx.set_reduce_motion(reduced);
    crate::motion_flags::ask_for_less(reduced);
    crate::theme::sync_scrollbar_motion(cx);
}

static CLOCK_START: OnceLock<Instant> = OnceLock::new();
#[cfg(not(test))]
static VIRTUAL_NS: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
std::thread_local! {
    static VIRTUAL_NS: Cell<u64> = const { Cell::new(0) };
    static TEST_STEP_CLOCK: Cell<Option<Instant>> = const { Cell::new(None) };
}

#[cfg(test)]
pub struct TestStepClockGuard {
    prev: Option<Instant>,
    /// The wall clock that was pinned together with the motion clock (b671); it is put back when the guard is dropped, after `prev`.
    _wall: crate::testkit::sessions::WallPin,
}

#[cfg(test)]
impl Drop for TestStepClockGuard {
    fn drop(&mut self) {
        let prev = self.prev;
        TEST_STEP_CLOCK.with(|slot| slot.set(prev));
    }
}

/// Pins `widgets::now()` on the current test thread so that it advances only via `advance_clock`, never by wall-clock drift. It pins the wall
/// clock too (`sessions::wall_now()`, which `chat_ui::when::wall` and the day and age words read) to 12:00 on a fixed day, so that a test that steps
/// the clock starts at noon wherever and whenever it is run: a Thread that talks for an hour from 23:10 would otherwise cross the real midnight (b671).
/// A test that needs another hour pins it itself after this (`sessions::pin_wall_in_test`); a pin gives back the one it found, so pins that are
/// taken one inside another are let go in the reverse order.
#[cfg(test)]
pub fn step_clock_in_test() -> TestStepClockGuard {
    let base = *CLOCK_START.get_or_init(Instant::now);
    let prev = TEST_STEP_CLOCK.with(|slot| {
        let prev = slot.get();
        slot.set(Some(base));
        prev
    });
    TestStepClockGuard { prev, _wall: crate::testkit::sessions::pin_wall_in_test(crate::testkit::sessions::test_noon()) }
}

fn virtual_ns() -> u64 {
    #[cfg(not(test))]
    {
        VIRTUAL_NS.load(Ordering::Relaxed)
    }
    #[cfg(test)]
    {
        VIRTUAL_NS.with(Cell::get)
    }
}

/// The clock that every motion in the window reads. In normal and `CURSIO_MOTION=1` runs it is `Instant::now()`, and whatever
/// `advance_clock` moved it by (a test lets a pointer rest that way: the motion clock is the wall's, and the test's clock is not);
/// in `CURSIO_MOTION=step` it is a monotonic virtual `Instant` that advances only when `advance_clock` is called.
pub fn now() -> Instant {
    #[cfg(test)]
    if let Some(base) = TEST_STEP_CLOCK.with(Cell::get) {
        return base + Duration::from_nanos(virtual_ns());
    }
    if step_mode() {
        let base = *CLOCK_START.get_or_init(Instant::now);
        base + Duration::from_nanos(virtual_ns())
    } else {
        Instant::now() + Duration::from_nanos(virtual_ns())
    }
}

/// How long has elapsed on `widgets::now()` since the motion clock began.
pub fn clock_elapsed() -> Duration {
    let base = *CLOCK_START.get_or_init(Instant::now);
    now().saturating_duration_since(base)
}

/// Advances the virtual motion clock by `delta` and returns the new virtual time in milliseconds.
pub fn advance_clock(delta: Duration) -> u64 {
    let _ = CLOCK_START.get_or_init(Instant::now);
    let add = u64::try_from(delta.as_nanos()).unwrap_or(u64::MAX);
    #[cfg(not(test))]
    let prev = VIRTUAL_NS.fetch_add(add, Ordering::Relaxed);
    #[cfg(test)]
    let prev = VIRTUAL_NS.with(|slot| {
        let prev = slot.get();
        slot.set(prev.saturating_add(add));
        prev
    });
    prev.saturating_add(add) / 1_000_000
}

/// The current virtual motion clock in milliseconds since the run began.
#[cfg(any(feature = "offscreen", test))]
pub fn clock_ms() -> u64 {
    virtual_ns() / 1_000_000
}

/// The animation of what pulses or turns while something is going on: one `Motion::PULSE` long, repeated, and drawn `Motion::PULSE_FPS` times a
/// second. GPUI's `repeat` alone asks for a frame at every refresh of the display (60 or 120 a second), and each frame is a redraw of the whole
/// view that the dot is in, for as long as an agent is at work; with `with_max_fps` a timer asks for the next one, so the pulse is drawn in
/// steps that the eye does not take for steps.
fn pulse() -> Animation {
    pulse_over(Motion::PULSE)
}

/// The pulse over `time`: a loop that asks for its frames by a timer (`Motion::PULSE_FPS`) and never at every refresh of the display. The breath of a dot is `Motion::PULSE`; a chip that waits
/// takes longer (`waiting`).
fn pulse_over(time: Duration) -> Animation {
    Animation::new(time).repeat().with_max_fps(Motion::paced(Motion::PULSE_FPS))
}

/// A dot that breathes while something is going on. Where the window was asked for less motion it is a slow pulse of its opacity alone (`quiet`), and it sits still where nothing may fade.
pub fn breathing(dot: Div, id: impl Into<ElementId>) -> AnyElement {
    breathing_inner(dot, id.into())
}

#[inline(never)]
fn breathing_inner(dot: Div, id: ElementId) -> AnyElement {
    if step_mode() {
        return dot.into_any_element();
    }
    if !moves() {
        return quiet(dot, id);
    }
    dot.with_animation(id, pulse(), |dot, delta| {
        dot.opacity(0.3 + 0.7 * (1.0 - (delta * 2.0 - 1.0).abs()))
    })
    .into_any_element()
}

/// How long a chip that names what is being done dims and comes back, once: two seconds, as the branch segment of Cursor's status bar pulses while a switch of branch runs.
const WAIT_PULSE: Duration = Duration::from_millis(2000);

/// How clear a chip is that waits, `done` of the way through one dimming: whole at the start and at the end, two fifths of that in the middle, on the curve of a swing (slow at both turns).
fn wait_clearness(done: f32) -> f32 {
    0.4 + 0.6 * (0.5 + 0.5 * (done * std::f32::consts::TAU).cos())
}

/// A chip that names what is being done, dimmed and brought back again and again for as long as it is (`WAIT_PULSE`), and plain where motion is not wanted. `id` tells it from the other things that
/// pulse; the animation starts from the beginning when the chip is drawn after having been plain.
pub fn waiting<E: Styled + IntoElement + 'static>(element: E, id: impl Into<ElementId>) -> AnyElement {
    if !moves() || step_mode() {
        return element.into_any_element();
    }
    element.with_animation(id, pulse_over(WAIT_PULSE), |element, done| element.opacity(wait_clearness(done))).into_any_element()
}

/// How far into its way something is, from how far into its time: quick at
/// first, and settling (`Curve::OUT_STRONG`).
pub fn settle(time: f32) -> f32 {
    Curve::OUT_STRONG.at(time)
}

/// How far into its way the tab list's move is, from how far into its time (`design::motion::SIDEBAR`: quick at first, settling for the rest of 300 ms). ONE curve for everything that
/// moves with the list's edge, so that however the list is brought, the list in the layout, the panes that give way to it, the head's corner room, the drawer and the panel that crosses to
/// the other edge are at the same share of their way at every moment. It is 0 at the start and 1 at the end.
pub fn list_way(done: f32) -> f32 {
    crate::design::springs::way(done, |done| crate::design::motion::SIDEBAR.curve.at(done))
}

/// The time of what moves with the tab list's edge: the list in the layout, the panes that give way to it, the drawer, the panel that crosses (`design::motion::SIDEBAR`, 300 ms).
pub const MOTION: Duration = crate::design::motion::SIDEBAR.time;

/// The speed of what only fades: a row or a tab that comes into a list, a button lit by the pointer (`FAST`, 100 ms).
pub const FADE: Duration = Motion::FAST;

/// How long what comes up (a dialog card) takes to arrive (`NORMAL`, 150 ms).
pub const ARRIVAL: Duration = crate::design::motion::NORMAL;

/// An element that steps from `0.0` to `1.0` over `time` without putting its own id on GPUI's element stack, so that
/// every child inside it keeps the same `GlobalElementId` (its open popovers, hover and click state) while the
/// animation runs, changes epoch, or ends.
pub struct Eased<E> {
    id: ElementId,
    time: Duration,
    element: Option<E>,
    animator: Box<dyn Fn(E, f32) -> AnyElement + 'static>,
}

impl<E: IntoElement + 'static> IntoElement for Eased<E> {
    type Element = Eased<E>;

    fn into_element(self) -> Self::Element {
        self
    }
}

fn style_motion(style: &StyleRefinement) -> (f32, (f32, f32)) {
    let length_px = |len: Option<gpui_kit::Length>| match len {
        Some(gpui_kit::Length::Definite(gpui_kit::DefiniteLength::Absolute(gpui_kit::AbsoluteLength::Pixels(p)))) => f32::from(p),
        _ => 0.0,
    };
    let opacity = style.opacity.unwrap_or(1.0);
    let dx = length_px(style.inset.left) + length_px(style.margin.left);
    let dy = length_px(style.inset.top) + length_px(style.margin.top);
    (opacity, (dx, dy))
}

fn element_motion(child: &mut AnyElement) -> (f32, (f32, f32)) {
    if let Some(div) = child.downcast_mut::<Div>() {
        return style_motion(div.style());
    }
    if let Some(div) = child.downcast_mut::<Stateful<Div>>() {
        return style_motion(div.style());
    }
    (1.0, (0.0, 0.0))
}

impl<E: IntoElement + 'static> Element for Eased<E> {
    type RequestLayoutState = (AnyElement, f32, (f32, f32));
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let now = now();
        let start = *window.use_keyed_state(self.id.clone(), cx, move |_, _| now).read(cx);
        let secs = self.time.as_secs_f32();
        let done = if secs <= 0.0 {
            1.0
        } else {
            (now.saturating_duration_since(start).as_secs_f32() / secs).clamp(0.0, 1.0)
        };
        if done < 1.0 && !step_mode() {
            window.request_animation_frame();
        }
        let element = self.element.take().expect("Eased laid out once");
        let mut child = (self.animator)(element, done);
        let (opacity, offset) = element_motion(&mut child);
        (child.request_layout(window, cx), (child, opacity, offset))
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        (child, opacity, offset): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let (opacity, offset) = (*opacity, *offset);
        crate::probe::with_motion(opacity, offset, || child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        (child, opacity, offset): &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (opacity, offset) = (*opacity, *offset);
        crate::probe::with_motion(opacity, offset, || child.paint(window, cx));
    }
}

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
    Eased {
        id: id.into(),
        time,
        element: Some(element),
        animator: Box::new(move |this, done| step(this, done).into_any_element()),
    }
    .into_any_element()
}

/// How big a card is that comes up from `from` of its size to the whole of it, when `done` of the way is done.
pub fn scaled(size: f32, from: f32, done: f32) -> f32 {
    size * (from + (1.0 - from) * settle(done))
}

/// How far below its place it starts.
const RISE: f32 = 2.0;

/// Where something is, and how clear, when `done` of its arrival is done.
pub fn arriving(done: f32) -> (f32, f32) {
    let way = settle(done);
    (way, (1.0 - way) * RISE)
}

/// What comes up (a list, a dialog, a menu) arrives rather than appears: it
/// fades in and rises a few points, in a moment. `id` tells it from the other
/// things that arrive, and it starts again when it is brought up again.
pub fn arrive(card: Div, id: &'static str) -> AnyElement {
    if id.ends_with("-menu") {
        return crate::controls::mount(card, id);
    }
    // Less motion keeps the fade and drops the rise (b3406).
    if !moves() {
        return eased(fades(), card, id, ARRIVAL, |card, done| card.opacity(arriving(done).0));
    }
    eased(true, card, id, ARRIVAL, |card, done| {
        let (clear, below) = arriving(done);
        card.opacity(clear).mt(px(below))
    })
}

/// A card that floats above the window: the settings, the welcome. It is
/// opaque, with a shadow and no line round it, and the caller says how big it is.
/// GPUI's `overflow_hidden` clips to the axis-aligned box, not to `rounded`, so any child
/// with its own fill that reaches a corner of the card must round that corner too.
pub fn card(theme: Theme) -> Div {
    div().flex().flex_col().overflow_hidden().shaped(Form::Panel).tone(&theme, Tone::Floating)
}

/// `card` taken one step of what floats (`design::CARD` for a card with a head and parts, `design::POP` for what comes up beside what asked for it): the corner and the fill of the
/// step, its shadow and then the one ring, and NO room of its own, since what stands in a card brings its own (a head, a body, rows); a card that has room of its own says it after
/// this. A card that is taken a step here was one with no line round it and the wide shadow of a sheet (build168, s9).
pub fn card_of(theme: Theme, step: design::Elevation) -> Div {
    card(theme).elevated(&theme, step).p_0()
}

/// How tall a row of a menu of rows of our own is: the pitch of every menu (`controls::MENU_PITCH`), as there is no gap between them.
pub const MENU_ROW: f32 = crate::controls::MENU_PITCH;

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
    menu_row_inner(id.into(), label.into(), hint, lead, enabled, cursor, theme)
}

#[inline(never)]
fn menu_row_inner(
    id: ElementId,
    label: SharedString,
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
        .cursor_pointer()
        .text_size(px(12.5))
        .text_color(if enabled { theme.text } else { theme.text_faint })
        .when(cursor, |row| row.selected_tone(&theme, Tone::Floating))
        .lit(&theme, Lit::Menu)
        .children(lead)
        .child(div().flex_1().min_w_0().truncate().child(label))
        .children(hint.map(|hint| crate::controls::menu_aside(hint, &theme)))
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
/// `keys` hears the other keys first. `foot` is a row that is laid under the rows across the whole of the card, not in the room that the rows keep round themselves: the line of keys
/// that the lists have at their foot (`design::keys_line::foot`). The card is no taller than the window has room for, and its rows scroll where they are more.
#[allow(clippy::too_many_arguments)]
pub fn menu_overlay(
    id: &'static str,
    focus: &FocusHandle,
    at: (f32, f32),
    window_size: (f32, f32),
    width: f32,
    height: f32,
    rows: Vec<AnyElement>,
    foot: Option<AnyElement>,
    keys: Option<MenuKeys>,
    dismiss: MenuDismiss,
    theme: Theme,
) -> AnyElement {
    menu_overlay_lit(id, focus, at, window_size, width, height, rows, foot, keys, None, dismiss, theme)
}

/// `menu_overlay` for a list that has a row that the keys are on (`lit`, the place of that row among `rows`): the rows scroll to keep it in view as the keys walk.
#[allow(clippy::too_many_arguments)]
pub fn menu_overlay_lit(
    id: &'static str,
    focus: &FocusHandle,
    at: (f32, f32),
    window_size: (f32, f32),
    width: f32,
    height: f32,
    rows: Vec<AnyElement>,
    foot: Option<AnyElement>,
    keys: Option<MenuKeys>,
    lit: Option<usize>,
    dismiss: MenuDismiss,
    theme: Theme,
) -> AnyElement {
    let left = at.0.min(window_size.0 - width - 8.0).max(8.0);
    let top = at.1.min(window_size.1 - height - 8.0).max(8.0);
    MenuOverlay { id, focus: focus.clone(), left, place: MenuPlace::Top(top), high: Some(window_size.1), width, rows, foot, keys, lit, dismiss, theme }.into_any_element()
}

/// Where the card of a menu stands in its layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuPlace {
    /// Its top edge this far under the window's top: a menu that hangs from a bar along the top.
    Top(f32),
    /// Its bottom edge this far over the window's foot: a menu that rises from a bar at the foot (`Workspace::card_rises_from`), whatever its height is.
    Rise(f32),
}

/// `menu_overlay` with the place of the card given as it is: `left` from the window's left edge and `place` at the top or at the foot. For a caller that knows where the card stands and not how tall it
/// will be, which `menu_overlay` needs to keep it inside the window. Its height is the caller's own to hold (it does not know the window's).
#[allow(clippy::too_many_arguments)]
pub fn menu_overlay_at(
    id: &'static str,
    focus: &FocusHandle,
    left: f32,
    place: MenuPlace,
    width: f32,
    rows: Vec<AnyElement>,
    foot: Option<AnyElement>,
    keys: Option<MenuKeys>,
    dismiss: MenuDismiss,
    theme: Theme,
) -> AnyElement {
    MenuOverlay { id, focus: focus.clone(), left, place, high: None, width, rows, foot, keys, lit: None, dismiss, theme }.into_any_element()
}

/// What a menu over the window keeps from one frame to the next: how far its rows are scrolled, and the row that the keys were on when the scroll last followed them.
#[derive(Default)]
struct Walk {
    scroll: ScrollHandle,
    lit: Option<usize>,
}

/// The room that a menu over the window keeps between its card and the window's edge.
const OVERLAY_EDGE: f32 = 8.0;

/// The card of `menu_overlay`: it asks the window for the scroll of its rows, which it keeps between frames.
#[derive(IntoElement)]
struct MenuOverlay {
    id: &'static str,
    focus: FocusHandle,
    left: f32,
    place: MenuPlace,
    /// How high the window is, where the card is held to it; none where the caller holds the card's height.
    high: Option<f32>,
    width: f32,
    rows: Vec<AnyElement>,
    foot: Option<AnyElement>,
    keys: Option<MenuKeys>,
    lit: Option<usize>,
    dismiss: MenuDismiss,
    theme: Theme,
}

impl RenderOnce for MenuOverlay {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, focus, left, place, high, width, rows, foot, keys, lit, dismiss, theme } = self;
        let walk = window.use_keyed_state(SharedString::from(format!("{id}-walk")), cx, |_, _| Walk::default());
        let scroll = walk.read(cx).scroll.clone();
        if walk.read(cx).lit != lit {
            walk.update(cx, |walk, _| walk.lit = lit);
            if let Some(row) = lit {
                scroll.scroll_to_item(row);
            }
        }
        // What the rows may be as tall as: the card's room in the window, less the room round its rows and the line of keys under them.
        let rows_room = high.map(|high| {
            let room = match place {
                MenuPlace::Top(top) => high - top,
                MenuPlace::Rise(rise) => high - rise,
            };
            let foot_room = if foot.is_some() { crate::design::keys_line::HEIGHT } else { 0.0 };
            (room - OVERLAY_EDGE - 12.0 - foot_room).max(MENU_ROW)
        });
        let (away_left, away_right, escape) = (dismiss.clone(), dismiss.clone(), dismiss);
        let list = crate::probe::named(
            div()
                .id(SharedString::from(format!("{id}-rows")))
                .flex()
                .flex_col()
                .p(px(6.0))
                .when_some(rows_room, |list, room| list.max_h(px(room + 12.0)))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .children(rows),
            move || format!("{id}-rows"),
        );
        div()
            .id(id)
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .track_focus(&focus)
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
            .child(
                div()
                    .absolute()
                    .map(|this| match place {
                        MenuPlace::Top(top) => this.top(px(top)),
                        MenuPlace::Rise(rise) => this.bottom(px(rise)),
                    })
                    .left(px(left))
                    .child(crate::controls::mount(
                        crate::probe::named(
                            card(theme)
                                .w(px(width))
                                // A menu is a `Popup`, and its rows are controls: they are 6 points in from its edge, concentric with it, and the
                                // edge of the design (one point inside the outline) is in that room.
                                .shaped(Form::Popup)
                                .edge(&theme, Tone::Floating)
                                // What is inside is not "anywhere else".
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                                .child(div().relative().child(list).vertical_scrollbar(&scroll))
                                .children(foot),
                            move || id.to_string(),
                        ),
                        id,
                    )),
            )
    }
}

/// What GPUI waits on its own before it builds a tooltip (its `DEFAULT_TOOLTIP_SHOW_DELAY`).
const GPUI_TIP_DELAY: Duration = Duration::from_millis(500);
/// How long a pointer rests on a control before its tooltip shows (`design::motion::TIP_DELAY`, 500 ms).
pub const TIP_DELAY: Duration = crate::design::motion::TIP_DELAY;
/// And on a title that was cut short to fit: sooner (350 ms), because the words are needed to read what was cut.
pub const TIP_DELAY_CUT: Duration = Duration::from_millis(350);
/// The room round a tooltip that was not given where its element is: it sits this far from the pointer, down and to the right of it,
/// or up and to the left where the window's edge is near (GPUI flips it there), and never under it.
pub const TIP_GAP: f32 = 12.0;
/// The gap from the edge of the anchor or the bottom of its header.
pub const TIP_BESIDE: f32 = 6.0;
/// What a card is: a frame of step 1 (`design::POP`) with the corner of what is small, a `Chip`: Cursor's hover card has 4 (measured in Cursor 2.6.13), and the smallest corner of the
/// family is 6, the nearest to it. Its room is the step's.
const TIP_STEP: design::Elevation = design::POP.small();
/// What a card takes round its rows, over and under, and to the sides: the room of its step, 12 across and `design::HALF` above and below (it was Cursio's own 10 and 7).
const TIP_PAD_X: f32 = TIP_STEP.pad.across;
/// Vertical padding inside a tooltip card, shared by height clamping and tests.
const TIP_PAD_Y: f32 = TIP_STEP.pad.down;
/// What stands between one row of a card and the next, and between the rows and the line under them.
const TIP_ROW_GAP: f32 = 3.0;
/// The line under the rows of a card: its size and the height of the line it is set on.
const TIP_HINT_SIZE: f32 = 11.0;
const TIP_HINT_LINE: f32 = 14.0;
/// How long after a tooltip was up the next one shows at once: a pointer that goes on from one control to the next is reading a row of
/// them, and the second card does not make it wait again. Cursor's hover service answers with no delay while the last card went less
/// than 200 ms ago (measured in Cursor 2.6.13); the kit's own tooltip layer keeps 300 ms. The smaller is taken: a pause of a fifth of a
/// second is a pointer that has stopped, and it waits as it did (`tip_is_warm`).
pub const TIP_WARM: Duration = Duration::from_millis(200);
/// The most a control's tooltip says on its one line.
pub const TIP_LINE_CHARS: usize = 40;

/// How long a pointer must rest on a control before its tooltip shows: `TIP_DELAY_CUT` (350 ms) when the title was cut short,
/// `TIP_DELAY` (500 ms) otherwise, and `0 ms` where motion is not wanted or the pointer is going on from a tooltip that was up
/// just now (`warm`).
fn tip_delay(cut: bool, moves: bool, warm: bool) -> Duration {
    if !moves || warm {
        return Duration::ZERO;
    }
    if cut { TIP_DELAY_CUT } else { TIP_DELAY }
}

/// Whether a tooltip that is built now is the next of a run (`TIP_WARM`): another is up, or the last one went less than `TIP_WARM` ago
/// (`since`, which is none when none has been up). It shows at once, as in Cursor, and the one after a pause waits as the first.
fn tip_is_warm(up: bool, since: Option<Duration>) -> bool {
    up || since.is_some_and(|since| since < TIP_WARM)
}

/// The tooltips of the window that are in sight and when the last one went out of it: what the next one asks (`tip_is_warm`).
#[derive(Clone, Copy)]
struct TipRun {
    up: usize,
    went: Option<Instant>,
}

thread_local! {
    /// What this window's tooltips have done lately: one thread is one window, so the run is the window's.
    static TIP_RUN: Cell<TipRun> = const { Cell::new(TipRun { up: 0, went: None }) };
}

/// A tooltip came into sight.
fn tip_comes() {
    TIP_RUN.with(|run| run.set(TipRun { up: run.get().up + 1, ..run.get() }));
}

/// A tooltip that was in sight is gone: the run is warm for the next `TIP_WARM`.
fn tip_goes() {
    TIP_RUN.with(|run| run.set(TipRun { up: run.get().up.saturating_sub(1), went: Some(now()) }));
}

/// Whether a tooltip is in sight in the window now. What else hangs over the same hover (the card of a row of the list) gives way to it: one hovered thing shows one layer, and the one that is
/// about the thing the pointer is on now (the cross of a row, not the row) is the one that stays.
pub(crate) fn tip_in_sight() -> bool {
    TIP_RUN.with(|run| run.get().up > 0)
}

/// Whether a tooltip that is built now shows at once because it follows one (`tip_is_warm`).
fn tip_warm_now() -> bool {
    let run = TIP_RUN.with(Cell::get);
    tip_is_warm(run.up > 0, run.went.map(|went| now().saturating_duration_since(went)))
}

/// What an element that hangs its tooltip on itself does with it when GPUI builds it, which is as soon as the pointer is on the
/// element (it is told to wait nothing, so that the wait is the tooltip's own and the next of a run can have none): the tooltip is kept
/// out of sight for `tip_delay`, which is nothing when it follows another.
fn tip_arrives(tip: &mut Tip) {
    let warm = tip_warm_now();
    tip.started = now();
    tip.held = tip_delay(tip.cut, moves(), warm);
    // A card that comes in a run is the card of the one before it, moved on (`tip_travel`): it is drawn from where that one was.
    tip.follows = moves() && warm;
}

/// What shows beside a control when it is rested on: what the control does, said in a few words, and the key that does the
/// same, so that a control that is a picture is not a riddle, and the key is learnt from it. It is the one tooltip of the
/// window: solid, floating, with no line round it, 8 points from the element it is for (12 from the pointer when it was not given
/// where its element is), after 500 ms (or 350 ms when its words were cut short) and at once when it follows another within
/// `TIP_WARM`. A control with more than one thing to do has a row for each (`tip_rows_of`). A control that has words of its
/// own says nothing more than they do: it tells its tooltip what it shows (`Anchor::shows`) and what repeats that is left out, so
/// that a tooltip of nothing else is no card at all; a title that was cut short (`tip_of`) has what was cut. A control that knows
/// where it is (`Anchor`) has it stand beside it, on the side where nothing of its own is; any other has it 12 points from the
/// pointer.
pub struct Tip {
    label: SharedString,
    hint: Option<SharedString>,
    key: Option<SharedString>,
    /// The rows after the first, when the control has more than one thing to do (`tip_rows_of`): the words, and the keys that do it as
    /// caps at the right edge of the card. A tooltip with none is the one line it always was.
    more: Vec<TipRow>,
    /// Dim lines, one each, between the first row and the rows after it: the small print of a headline (`tip_stack_of`).
    dim: Vec<SharedString>,
    theme: Theme,
    /// What it says is a title that was cut short to fit: it says all of it, and it shows sooner.
    cut: bool,
    /// Its label is said whole, as a title that was cut short is, without the card being the sooner one: the card of a row's facts (`tip_facts_of`) for a
    /// title that fits its row but is longer than a line of a card. It is what `cut` is for every other tooltip.
    whole: bool,
    /// When the tooltip was built (`widgets::now()`).
    started: Instant,
    /// How long it is kept out of sight after it was built (`tip_arrives`).
    held: Duration,
    /// The card has been drawn: the tooltip was in sight, and when it goes the next one is warm (`TIP_WARM`).
    in_sight: bool,
    /// Where the element it is for is, when that is known (`Anchor::hang` says it).
    beside: Option<Beside>,
    /// The words the element shows itself, when it has said (`Anchor::shows`): what repeats them is left out.
    shown: Option<SharedString>,
    /// The gate of an element that opens a list, and what it said when this was built (`TipGate`).
    gate: Option<(Rc<Cell<TipGate>>, Admitted)>,
    /// It was built while the run was warm, so it is the card of the one before it moved on (`tip_travel`) and not a new card.
    follows: bool,
    /// Its voyage from the place of the card before it, when it follows one.
    voyage: Rc<RefCell<tip_travel::Voyage>>,
    /// A picture under its words, drawn again each time the card is (`tip_picture`).
    picture: Option<Rc<dyn Fn() -> gpui_kit::AnyElement>>,
    /// Whether the pointer had not moved since a press when the card was first due (`press_watch`): a control that was pressed while this was on its way says nothing until the
    /// pointer has been off it. Asked once, when the card is first due.
    after_press: Option<bool>,
}

impl Tip {
    fn new(label: SharedString, hint: Option<SharedString>, key: Option<SharedString>, theme: Theme, cut: bool) -> Self {
        let on = moves();
        // A tooltip of an element that did not hang it on itself was built by GPUI after its own wait of 500 ms, which is no longer
        // in front of anything that runs after it: it is never the next of a run.
        let held = if step_mode() {
            tip_delay(cut, on, false)
        } else {
            tip_delay(cut, on, false).saturating_sub(GPUI_TIP_DELAY)
        };
        Tip {
            label,
            hint,
            key,
            more: Vec::new(),
            dim: Vec::new(),
            theme,
            cut,
            whole: cut,
            started: now(),
            held,
            in_sight: false,
            beside: None,
            shown: None,
            gate: None,
            follows: false,
            voyage: Rc::default(),
            picture: None,
            after_press: None,
        }
    }

    /// The card is being drawn: from now on, when the tooltip goes, the next one is the next of a run (`tip_goes`). The window is drawn once more, so that a layer that gives way to a tip in
    /// sight (`tip_in_sight`) is asked again with the tip in it.
    fn comes_into_sight(&mut self, window: &Window) {
        if self.note_in_sight() {
            window.request_animation_frame();
        }
    }

    /// The run of tooltips takes this one in: true the first time only, which is when the window is asked for one more frame. The run needs no window, so a test can say it alone.
    fn note_in_sight(&mut self) -> bool {
        let first = !self.in_sight;
        if first {
            self.in_sight = true;
            tip_comes();
        }
        first
    }
}

impl Drop for Tip {
    fn drop(&mut self) {
        if self.in_sight {
            tip_goes();
        }
    }
}

impl Render for Tip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.gate.as_ref().is_some_and(|(gate, admitted)| !gate.get().speaks(*admitted)) {
            // The list that the element opened is open (or was when this was built): the list says what the element is.
            crate::probe::forget_exact("tooltip");
            return div().into_any_element();
        }
        if *self.after_press.get_or_insert_with(|| press_watch::unmoved_since_press(window, cx)) {
            // The control was pressed while this card was on its way (GPUI takes back one that is up, and not one that is not yet), and the pointer has not moved since: what the control is
            // is no news to a hand that has just used it. The card comes when the pointer has been away and rests on it again.
            crate::probe::forget_exact("tooltip");
            return div().into_any_element();
        }
        let theme = self.theme;
        let said = if self.more.is_empty() && self.dim.is_empty() {
            tip_said(&self.label, self.hint.as_deref(), self.cut, self.shown.as_deref())
        } else {
            // Each row is one of the things the control does, so none of them is what the element shows again.
            let hint = self.hint.as_deref().map(|hint| tip_words(hint, TIP_CHARS)).filter(|hint| !hint.is_empty());
            Some((tip_words(&self.label, TIP_CHARS), hint))
        };
        let Some((label, hint)) = said else {
            // Everything it would say is in front of the pointer already: there is no card.
            crate::probe::forget_exact("tooltip");
            return div().into_any_element();
        };
        // A summary without a shortcut or detail has both lines. Measure it before
        // wrapping so a trailing count survives the single-line label limit.
        let summary = self.more.is_empty() && self.dim.is_empty() && hint.is_none() && self.key.is_none();
        let label = if self.whole || summary { label } else { tip_words(&label, TIP_LINE_CHARS) };
        let (label, hint) = (SharedString::from(label), hint.map(SharedString::from));
        let most = tip_most(f32::from(crate::scale::viewport(window).width));
        // How wide it would be set on one line decides whether it has to wrap. A width that is not given is worked out
        // by the layout in passes of its own, and a word that cannot be cut short ran out of the box made for it, and the
        // box was made as high as the lines that were not there: so what wraps is given the width that it wraps at.
        let key_room = |key: &Option<SharedString>| if key.is_some() { TIP_KEY } else { 0.0 };
        let (label_wide, hint_wide) = (tip_measure(window, &label, 12.0, crate::theme::medium()), hint.as_ref().map_or(0.0, |hint| tip_measure(window, hint, TIP_HINT_SIZE, FontWeight::NORMAL)));
        let mut wraps = tip_wraps(label_wide, hint_wide, key_room(&self.key), most);
        // How wide the card is, for an element that asked for a side of it (`Anchor::beside`) and has it where the card fits: what it said on one line and the room round it, or the width it wraps at.
        let mut wide = label_wide + key_room(&self.key);
        // The rows after the first are said as the first is: on one line each, and a row that is too wide for the card wraps them all.
        let more: Vec<TipRow> = self.more.iter().map(|(words, key)| (SharedString::from(tip_words(words, TIP_LINE_CHARS)), key.clone())).collect();
        for (words, key) in &more {
            let row_wide = tip_measure(window, words, 12.0, crate::theme::medium());
            wraps |= tip_wraps(row_wide, 0.0, key_room(key), most);
            wide = wide.max(row_wide + key_room(key));
        }
        // The dim lines are set as the line under the rows is, one line each.
        let dim: Vec<SharedString> = self.dim.iter().map(|words| SharedString::from(tip_words(words, TIP_CHARS))).filter(|words| !words.is_empty()).collect();
        let mut dim_wide = 0.0_f32;
        for words in &dim {
            let line_wide = tip_measure(window, words, TIP_HINT_SIZE, FontWeight::NORMAL);
            wraps |= tip_wraps(0.0, line_wide, 0.0, most);
            dim_wide = dim_wide.max(line_wide);
        }
        let wide = if wraps { most } else { (wide.max(hint_wide).max(dim_wide) + TIP_AROUND).min(most) };
        let rows: Vec<TipRow> = std::iter::once((label, self.key.clone())).chain(more).collect();
        let card = tip_box_stack(theme, &rows, &dim, hint, wraps, most);
        // The picture of a tooltip that has one stands under its words and its line (`tip_picture`).
        let card = match &self.picture {
            Some(picture) => card.child(picture()),
            None => card,
        };
        let viewport = window.viewport_size();
        let pointer = window.mouse_position();
        let (x, y) = (f32::from(pointer.x), f32::from(pointer.y));
        let on = self.beside.map_or((x, y, 0.0, 0.0), |beside| beside.rect());
        let size = (f32::from(viewport.width), f32::from(viewport.height));
        let row = bar_row::spot_in_row(window, on, size, lens(most));
        let header = header_bottom(window);
        let top = if row.is_some_and(|spot| spot.side == TipSide::Below && on.1 < header) {
            header + lens(TIP_BESIDE)
        } else {
            header + lens(TIP_MARGIN)
        };
        let room = size.1 - top - lens(TIP_MARGIN);
        if room < lens(2.0 * TIP_PAD_Y + 17.0) || most <= TIP_AROUND {
            return div().into_any_element();
        }
        let card = card.max_h(raw(room)).overflow_hidden();
        let window_id = window.window_handle().window_id().as_u64();
        if !moves() {
            self.comes_into_sight(window);
            let card = tip_travel::Travelling::new(None, window_id, top, card);
            return tip_stand(card, self.beside, window, most, wide, row).into_any_element();
        }
        let elapsed = now().saturating_duration_since(self.started);
        if elapsed < self.held {
            // Out of sight (and so not painted at all, with what is in it) until its delay is over.
            if !step_mode() {
                window.request_animation_frame();
            }
            crate::probe::forget_exact("tooltip");
            return div().into_any_element();
        }
        self.comes_into_sight(window);
        // A card that follows another goes from where that one was (and is as big as it was) to its own place and size: it is the same card (`tip_travel`).
        let (travelling, size) = {
            let mut voyage = self.voyage.borrow_mut();
            voyage.begin(self.follows, window_id, now());
            (voyage.travelling(), voyage.size(now()))
        };
        let card = match size {
            Some((wide, high)) => card.w(raw(wide)).h(raw(high)).overflow_hidden(),
            None => card,
        };
        let card = tip_travel::Travelling::new(Some(self.voyage.clone()), window_id, top, card);
        let placed = tip_stand(card, self.beside, window, most, wide, row);
        let in_elapsed = elapsed.saturating_sub(self.held);
        let in_secs = crate::design::motion::TIP_IN.time.as_secs_f32();
        let done = if in_secs <= 0.0 {
            1.0
        } else {
            (in_elapsed.as_secs_f32() / in_secs).clamp(0.0, 1.0)
        };
        if done < 1.0 && !step_mode() {
            window.request_animation_frame();
        }
        // A card that is moving on is not a new one: it does not come up from nothing.
        let opacity = if travelling { 1.0 } else { crate::design::motion::TIP_IN.curve.at(done) };
        crate::probe::with_opacity(opacity, (0.0, 0.0), placed.opacity(opacity))
    }
}

/// One row of a tooltip: what the control does, and the keys that do it when it has some, which stand as caps at the right edge.
pub type TipRow = (SharedString, Option<SharedString>);

/// The box of a tooltip: the label on one line (a key cap beside it), a line under it when there is one, floating, with no line round
/// it. Named for the scripted runs of an offscreen build, which check that it is where it should be (see `controls`).
pub fn tip_box(theme: Theme, label: SharedString, hint: Option<SharedString>, key: Option<SharedString>, wraps: bool, most: f32) -> Div {
    tip_box_rows(theme, &[(label, key)], hint, wraps, most)
}

/// The box of a tooltip with a row for each thing the control does, one under the other, each with the keys that do it as caps at the
/// right edge of the card, and a line under them all when there is one. A control with one thing to do has one row, which is the
/// box it always had. A row that is too long is cut at the last of its lines, as the label of a card has always been.
pub fn tip_box_rows(theme: Theme, rows: &[TipRow], hint: Option<SharedString>, wraps: bool, most: f32) -> Div {
    tip_box_stack(theme, rows, &[], hint, wraps, most)
}

/// The box of `tip_box_rows` with dim lines (`dim`) between its first row and the others: a headline, its small print, and then what else the control says. Each dim line is
/// `tooltip-dim-{n}`; the rows keep their `tooltip-row-{n}`, counted without the dim lines, so a script that reads the rows after the first reads the same ones with or without them.
pub fn tip_box_stack(theme: Theme, rows: &[TipRow], dim: &[SharedString], hint: Option<SharedString>, wraps: bool, most: f32) -> Div {
    let most = most.min(TIP_WIDTH);
    // The title and its detail share one budget, including shortcuts and stacked hints.
    let count = rows.len() + dim.len() + usize::from(hint.is_some());
    let lines = if count > 1 { 1 } else { TIP_LINES };
    let row_at = |row: usize, words: &SharedString, key: &Option<SharedString>| {
        crate::probe::named(
            div()
                .flex()
                .items_start()
                // The least between the words and the caps, so that the longest row is never a word against its keys; the caps of
                // a shorter row are pushed out to the same right edge.
                .justify_between()
                .gap(px(10.0))
                .child(
                    tip_line(wraps, lines)
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .font_weight(crate::theme::medium())
                        .text_color(theme.text)
                        .child(words.clone()),
                )
                // The key cap is a little taller than the line it stands beside, and does not make it a line taller.
                .children(key.as_ref().map(|key| {
                    crate::probe::named(
                        div().flex_none().h(px(17.0)).flex().items_center().child(crate::controls::keys(key, &theme)),
                        move || format!("tooltip-keys-{row}"),
                    )
                })),
            move || format!("tooltip-row-{row}"),
        )
    };
    let small = |words: SharedString| tip_line(wraps, lines).text_size(px(TIP_HINT_SIZE)).line_height(px(TIP_HINT_LINE)).text_color(tip_hint(theme)).child(words);
    let mut card = crate::probe::named(div(), || "tooltip".to_string())
        .flex()
        .flex_col()
        .gap(px(TIP_ROW_GAP))
        .max_w(px(most))
        .when(wraps, |this| this.w(px(most)))
        .elevated(&theme, TIP_STEP);
    if let Some((words, key)) = rows.first() {
        card = card.child(row_at(0, words, key));
    }
    let last = |text: &SharedString| if count > TIP_LINES {
        SharedString::from(format!("{text}…"))
    } else {
        text.clone()
    };
    if let Some(words) = dim.first() {
        card.child(crate::probe::named(small(last(words)), || "tooltip-dim-0".into()))
    } else if let Some((words, key)) = rows.get(1) {
        card.child(row_at(1, &last(words), key))
    } else {
        card.children(hint.map(small))
    }
}

/// One line of what a tooltip says, as the layout is to take it. Where it wraps it is cut at the last of `TIP_LINES` and may
/// shrink to nothing (`min_w_0`); that is only safe in a box that has its width. A tooltip that fits on one line has no width
/// given, the layout asks what the least width of it is, and a line that may shrink and may wrap is then laid out at
/// width nought, a word to a line, `TIP_LINES` lines high: the box under a short tip. Such a line is kept on one line instead.
fn tip_line(wraps: bool, lines: usize) -> Div {
    if wraps { div().min_w_0().line_clamp(lines).text_ellipsis() } else { div().whitespace_nowrap() }
}

/// The tooltip of a title that was cut short to fit: all of it, sooner than the rest (`TIP_DELAY_CUT`).
pub fn tip_of(
    label: String,
    hint: Option<&'static str>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let label = SharedString::from(label);
    move |_, cx| {
        let label = label.clone();
        cx.new(|_| Tip::new(label, hint.map(SharedString::from), None, theme, true)).into()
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
        cx.new(|_| Tip::new(label, Some(hint), None, theme, true)).into()
    }
}

/// The same, with a picture under the words: `picture` makes it each time the card is drawn (the small map of where a pane stands among the others of its tab,
/// `workspace/pane_minimap.rs`). The card comes as that of `tip_of` does, for the words are the title of a thing.
pub fn tip_picture(
    label: String,
    hint: Option<String>,
    picture: impl Fn() -> gpui_kit::AnyElement + 'static,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    tip_picture_inner(label, hint, Rc::new(picture), theme)
}

#[inline(never)]
fn tip_picture_inner(
    label: String,
    hint: Option<String>,
    picture: Rc<dyn Fn() -> gpui_kit::AnyElement>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let (label, hint) = (SharedString::from(label), hint.map(SharedString::from));
    move |_, cx| {
        let (label, hint, picture) = (label.clone(), hint.clone(), picture.clone());
        cx.new(|_| {
            let mut tip = Tip::new(label, hint, None, theme, true);
            tip.picture = Some(picture);
            tip
        })
        .into()
    }
}

/// What a control says when it is rested on, to be given to its `tooltip`: what it is on one line of 40 characters at most, a line
/// more about it when that helps, and its key when it has one.
pub fn tip(
    label: &'static str,
    hint: Option<&'static str>,
    key: Option<String>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    tip_card(vec![(label, key)], hint, theme)
}

/// What a control with more than one thing to do says when it is rested on (given to its `tooltip`), its words made as it is drawn
/// (the count in "From this folder, 12 times"): a row for each of `rows` (the first of them is the label), in the order they are given,
/// the words that say it and the keys that do it as caps at the right edge of the card, and a line under them when `hint` is some. A
/// control with one thing to do has the one line of `tip`. Only what the control does today, with the keys it has today, is a row: a
/// gesture that has no key is not one (it is the line `tip` puts under the first).
pub fn tip_rows_of(
    rows: Vec<TipRow>,
    hint: Option<SharedString>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |_, cx| {
        let mut rows = rows.iter().cloned();
        let (label, key) = rows.next().unwrap_or_else(|| (SharedString::from(""), None));
        let more: Vec<TipRow> = rows.collect();
        let hint = hint.clone();
        cx.new(|_| {
            let mut tip = Tip::new(label, hint, key, theme, false);
            tip.more = more;
            tip
        })
        .into()
    }
}

/// The tooltip of a headline with small print: `rows` are as `tip_rows_of` has them (the first is the headline), `dim` are lines in the ink of the line under the rows, one each, right
/// under the headline, and `hint` is the line under everything. The ring of the context says `37% · 74k of 200k` this way.
pub fn tip_stack_of(
    rows: Vec<TipRow>,
    dim: Vec<String>,
    hint: Option<SharedString>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let dim: Vec<SharedString> = dim.into_iter().map(SharedString::from).collect();
    move |_, cx| {
        let mut rows = rows.iter().cloned();
        let (label, key) = rows.next().unwrap_or_else(|| (SharedString::from(""), None));
        let more: Vec<TipRow> = rows.collect();
        let (hint, dim) = (hint.clone(), dim.clone());
        cx.new(|_| {
            let mut tip = Tip::new(label, hint, key, theme, false);
            tip.more = more;
            tip.dim = dim;
            tip
        })
        .into()
    }
}

/// The card of a thing that has facts to tell (a session in the Sessions list, b3371): its `label` whole, a line under it for each of `facts` (each on one
/// line of `TIP_LINE_CHARS` at most, and a line that is too wide for the card wraps them all, as the rows of `tip_rows_of` do), and a line under them all
/// when `hint` is some. A label that is longer than a line is said whole, as a title that was cut short is; `cut` says that this one was, which is what
/// brings the card up sooner (`TIP_DELAY_CUT`).
pub fn tip_facts_of(
    label: String,
    facts: Vec<String>,
    hint: Option<String>,
    cut: bool,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let whole = cut || label.chars().count() > TIP_LINE_CHARS;
    let label = SharedString::from(label);
    let hint = hint.map(SharedString::from);
    let facts: Vec<TipRow> = facts.into_iter().map(|fact| (SharedString::from(fact), None)).collect();
    move |_, cx| {
        let (label, hint, facts) = (label.clone(), hint.clone(), facts.clone());
        cx.new(|_| {
            let mut tip = Tip::new(label, hint, None, theme, cut);
            tip.more = facts;
            tip.whole = whole;
            tip
        })
        .into()
    }
}

/// The tooltip of the rows `rows` (the first of them is the label), and a line under them when `hint` is some.
fn tip_card(
    rows: Vec<(&'static str, Option<String>)>,
    hint: Option<&'static str>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |_, cx| {
        let mut rows = rows.iter().map(|(words, key)| (SharedString::from(*words), key.clone().map(SharedString::from)));
        let (label, key) = rows.next().unwrap_or_else(|| (SharedString::from(""), None));
        let more: Vec<TipRow> = rows.collect();
        cx.new(|_| {
            let mut tip = Tip::new(label, hint.map(SharedString::from), key, theme, false);
            tip.more = more;
            tip
        })
        .into()
    }
}

/// What a control that is a picture and has no words of its own says when it is rested on (given to its `tooltip`): what it does,
/// in a few words, and the key that does the same as a key cap. Nothing else: a line that explains it is a control that wants words.
pub fn tip_for_icon(
    label: &'static str,
    shortcut: Option<&str>,
    theme: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    tip(label, None, shortcut.map(str::to_string), theme)
}

// ---- a tooltip that keeps out of a list's way ---------------------------------------------------------------------------

/// Where the pointer is, in the points of the window. The same place twice is a pointer that has not moved.
pub type Pointer = (f32, f32);

/// Where the pointer is now.
pub(crate) fn pointer(window: &Window) -> Pointer {
    let at = window.mouse_position();
    (f32::from(at.x), f32::from(at.y))
}

/// What a control that opens a list tells its tooltip, so that the two are never up together. A tooltip says what a control is; once
/// the control has been used, its list says it, and a second small card beside the list is noise. GPUI builds a tooltip half a second
/// after the pointer came onto a control and does not take back one that is on its way when the control is pressed, so a press that
/// opens a list is followed by the tooltip, and so is a pointer that goes off the control and back while the list stays open. The one
/// rule, for every control that opens a list:
///   - a tooltip that is built while the list is open says nothing, for as long as GPUI keeps it (until the pointer is off the
///     control), whatever the list does after; and so does one that was up when the list opened;
///   - one that is built for a pointer that has not moved since the control was pressed, or its list closed, says nothing either: it
///     was on its way when the press came, and the pointer has not rested again;
///   - one that is built for a pointer that has moved is the control's tooltip as ever, and comes after the pointer has rested.
///
/// A hand that closes the list and leaves the pointer where it is sees nothing come back at that moment; one that moves, and rests
/// again, sees the tooltip.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TipGate {
    /// The list is open.
    open: bool,
    /// How many times it has been opened: a tooltip that was built before the last time is over.
    opened: u32,
    /// Where the pointer was when the control was last pressed or its list last closed, for as long as the pointer has not moved.
    used: Option<Pointer>,
}

/// What a tooltip was told when it was built (`TipGate::admit`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Admitted {
    hushed: bool,
    opened: u32,
}

impl TipGate {
    /// The control was pressed, with the pointer at `at`.
    pub fn pressed(&mut self, at: Pointer) {
        self.used = Some(at);
    }

    /// The list opened.
    pub fn opened(&mut self) {
        self.open = true;
        self.opened += 1;
    }

    /// The list closed, with the pointer at `at`.
    pub fn closed(&mut self, at: Pointer) {
        self.open = false;
        self.used = Some(at);
    }

    /// What a control that keeps whether its list is open says each time it is drawn: `open` is how it is now.
    pub fn seen_open(&mut self, open: bool, at: Pointer) {
        match (self.open, open) {
            (false, true) => self.opened(),
            (true, false) => self.closed(at),
            _ => {}
        }
    }

    /// GPUI built a tooltip for the pointer resting at `at`: whether it may speak, for as long as GPUI keeps it.
    pub fn admit(&mut self, at: Pointer) -> Admitted {
        let still = self.used == Some(at);
        if !still {
            self.used = None;
        }
        Admitted { hushed: self.open || still, opened: self.opened }
    }

    /// Whether a tooltip that was admitted as `admitted` may be drawn now.
    pub fn speaks(&self, admitted: Admitted) -> bool {
        !admitted.hushed && admitted.opened == self.opened
    }
}

/// The gate of the control with this id, kept for as long as the control is drawn. A control is made again every time its parent is
/// drawn, so what the gate has learnt cannot be in the control.
pub(crate) fn gate_of(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Rc<Cell<TipGate>> {
    gate_of_inner(id.into(), window, cx)
}

#[inline(never)]
fn gate_of_inner(id: ElementId, window: &mut Window, cx: &mut App) -> Rc<Cell<TipGate>> {
    let key = ElementId::NamedChild(std::sync::Arc::new(id), "tip-gate".into());
    window.use_keyed_state(key, cx, |_, _| Rc::new(Cell::new(TipGate::default()))).read(cx).clone()
}

/// What fills the list that a button opens.
type ListRows = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;

/// What builds the tooltip of a control when it is rested on.
type TipView = Rc<dyn Fn(&mut Window, &mut App) -> AnyView>;

/// A button that opens a list, with the tooltip of the control that keeps out of the list's way (`TipGate`). It is as wide as its
/// button, in the id a script knows it by; what a script needs to find it by (`probe::named`) is added as a child, as to a `div`.
/// The tooltip stands beside the button, `TIP_BESIDE` off, as an icon button's does: the pointer is on the middle of a small button, and
/// a card that was set from it stood one to three points from the button's edge.
#[derive(IntoElement)]
pub struct ListButton {
    el: Stateful<Div>,
    id: ElementId,
    button: Button,
    corner: gpui_kit::Anchor,
    menu: ListRows,
    tip: TipView,
    marks: Vec<AnyElement>,
    gap: Option<f32>,
}

impl ListButton {
    /// How far from the button the list is held, in points, where it is not the library's own four: a button that stands inside a card whose edge the list is to clear holds it that much
    /// farther (`FramedDropdown::gap`).
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = Some(gap);
        self
    }
}

/// The button `button`, opening the list that `menu` fills from the `corner` of it, and saying what it is with `tip` (one of `tip`,
/// `tip_of`, `tip_with`) when it is rested on, unless the list is open.
pub fn list_button(
    id: impl Into<ElementId>,
    button: Button,
    corner: gpui_kit::Anchor,
    menu: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    tip: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
) -> ListButton {
    list_button_inner(id.into(), button, corner, Rc::new(menu), Rc::new(tip))
}

#[inline(never)]
fn list_button_inner(
    id: ElementId,
    button: Button,
    corner: gpui_kit::Anchor,
    menu: ListRows,
    tip: TipView,
) -> ListButton {
    ListButton {
        el: div().id(id.clone()).flex_none(),
        id,
        button,
        corner,
        menu,
        tip,
        marks: Vec::new(),
        gap: None,
    }
}

impl ParentElement for ListButton {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.marks.extend(elements)
    }
}

impl RenderOnce for ListButton {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let gate = gate_of(self.id.clone(), window, cx);
        let (menu, told) = (self.menu.clone(), gate.clone());
        let popover = self
            .button
            .dropdown_framed(self.corner, move |popup, window, cx| menu(popup, window, cx))
            .gap(self.gap)
            // The list tells when it opens and when it shuts, by a press on the button, a key or a click away from it.
            .on_open_change(move |open, window, _| {
                let mut now = told.get();
                if *open {
                    now.opened();
                } else {
                    now.closed(pointer(window));
                }
                told.set(now);
            });
        let anchor = Anchor::default();
        anchor.gated(&gate);
        let tip = self.tip.clone();
        anchor.hang(self.el.interactivity(), move |window, cx| tip(window, cx));
        self.el.child(popover).child(anchor.mark()).children(self.marks)
    }
}

/// A dot of a colour: how something stands.
pub fn dot(color: gpui_kit::Hsla, size: f32) -> Div {
    div().size(px(size)).flex_none().shaped(Form::Round).bg(color)
}

/// What is shown in a disc of an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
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

/// How many letters a face of initials has, as a person counts them: a whole cluster is one, so that a name that begins with a lone
/// family of emoji (seven `char`s) or a flag (two) is set as one letter in the larger size and not as two (`initials_size`).
pub fn letters_count(letters: &str) -> usize {
    unicode_segmentation::UnicodeSegmentation::graphemes(letters, true).count()
}

/// How the marks of agents are drawn (the config's `agent_icons`). A window takes it when it opens and each time the file
/// changes; every mark that is drawn afterwards, in the window, the rail or the settings, follows it without being handed it. A process
/// starts with the look that the config has when it says nothing (`plain`, m4 of A681).
#[cfg(not(test))]
static AGENT_ICONS: AtomicU8 = AtomicU8::new(AgentIcons::Plain as u8);

// A test starts with the plain look, as a process does: the hundreds of tests that measure a tab's mark and the rail's square marks keep measuring them in the quiet look,
// and a test of the other one says so (`set_agent_icons(AgentIcons::Colour)`; each test is a thread of its own, so it needs no guard).
#[cfg(test)]
std::thread_local! {
    static AGENT_ICONS: Cell<u8> = const { Cell::new(AgentIcons::Plain as u8) };
}

pub fn set_agent_icons(icons: AgentIcons) {
    #[cfg(not(test))]
    AGENT_ICONS.store(icons as u8, Ordering::Relaxed);
    #[cfg(test)]
    AGENT_ICONS.with(|slot| slot.set(icons as u8));
}

pub fn agent_icons() -> AgentIcons {
    #[cfg(not(test))]
    let raw = AGENT_ICONS.load(Ordering::Relaxed);
    #[cfg(test)]
    let raw = AGENT_ICONS.with(Cell::get);
    match raw {
        1 => AgentIcons::Colour,
        _ => AgentIcons::Plain,
    }
}

// The avatar cache and all GPUI windows share the UI thread.
thread_local! {
    static BOT_ICONS: Cell<AgentIcons> = const { Cell::new(AgentIcons::Colour) };
}

pub(crate) fn set_bot_icons(icons: AgentIcons) {
    BOT_ICONS.set(icons);
}

pub(crate) fn bot_icons() -> AgentIcons {
    BOT_ICONS.get()
}

/// The colour of a disc, and whether a person chose a colour or a picture for the pane it stands for. What was chosen is a
/// filled disc whichever way the agent icons are set (`painted_chosen`); what was not follows the setting. A plain number
/// is a colour that nobody chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tint {
    pub rgb: u32,
    pub chosen: bool,
}

impl From<u32> for Tint {
    fn from(rgb: u32) -> Tint {
        Tint { rgb, chosen: false }
    }
}

/// What the quiet icons stand on: a solid grey a little off the card, so that a tile is seen on the bar, the card and a
/// tab that is lit, and discs can lie over one another (a chip is see-through).
pub fn quiet_tile(theme: Theme) -> gpui_kit::Hsla {
    use crate::theme::{Appearance, mix};
    let solid = |colour: gpui_kit::Hsla| gpui_kit::Hsla { a: 1.0, ..colour };
    mix(solid(theme.card), solid(theme.text), if theme.appearance == Appearance::Dark { 0.16 } else { 0.10 })
}

/// How far apart a picture and what it stands on must be to be seen: 3 to 1, as the web counts it for graphics.
pub const READS: f32 = 3.0;

/// An agent's own colour as it is drawn on a tile: itself where it stands out against the tile (`READS`), else moved towards the
/// text's colour, in small steps, until it does. Amber and lime are what that is for, on the light theme.
pub fn brand_ink(brand: gpui_kit::Hsla, tile: gpui_kit::Hsla, text: gpui_kit::Hsla) -> gpui_kit::Hsla {
    use crate::theme::{contrast, mix};
    let text = gpui_kit::Hsla { a: 1.0, ..text };
    (0..=10).map(|step| mix(brand, text, step as f32 * 0.1)).find(|ink| contrast(*ink, tile) >= READS).unwrap_or(text)
}

/// How many bands the picture of a mark whose original is a gradient is painted in, from its top to its bottom (`banded_glyph`).
pub const GLYPH_BANDS: usize = 8;

/// What a tile is made of, once its look, the ink of its mark and the theme are known: the colour of its plate, whether the plate is a
/// filled disc (a gradient of that colour, `tile`) and not a flat one, the colour its picture or its letters are drawn in, and, where
/// the original is a gradient and the look draws the original, the colour of each band of the picture from its top to its bottom. The card
/// of a stack (`stack_card`) also has a `card`: the rim round it and the lift under it, on the flat plate of the mark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Painted {
    pub plate: gpui_kit::Hsla,
    pub shaded: bool,
    pub on: gpui_kit::Hsla,
    pub bands: Option<[gpui_kit::Hsla; GLYPH_BANDS]>,
    pub card: Option<stack_card::Card>,
}

impl Painted {
    /// What the tile is filled with.
    pub fn fill(self) -> gpui_kit::Background {
        if self.shaded { tile(self.plate) } else { self.plate.into() }
    }

    /// The quiet plate with the picture in the theme's muted ink: what a mark is where the colour is not to show (`painted_in`).
    pub fn muted(theme: Theme) -> Painted {
        Painted { plate: quiet_tile(theme), shaded: false, on: theme.text_dim, bands: None, card: None }
    }

    /// This paint on a ground that is nearly its plate's own colour: a picked cell is filled with `design::selected`, which is as light as the quiet tile, so the mark that stands
    /// out of a resting cell as a lighter square stood in the picked one with no holder to be seen (`before_start_picked_codex_dark`, one level apart). The plate is moved away from
    /// `ground`, towards white where it is the lighter of the two and towards black where it is the darker, in small steps, until it stands as far from `ground` as it stood from
    /// `rest`, the ground the same mark has when nothing is picked. A plate that is far enough already is not touched, and the picture on it keeps the paint's own colour.
    pub fn off(self, ground: gpui_kit::Hsla, rest: gpui_kit::Hsla) -> Painted {
        use crate::theme::{contrast, luminance, mix};
        let step = contrast(self.plate, rest);
        if contrast(self.plate, ground) >= step {
            return self;
        }
        let towards = if luminance(self.plate) >= luminance(ground) { gpui_kit::white() } else { gpui_kit::black() };
        let plate = (1..=40).map(|n| mix(self.plate, towards, n as f32 * 0.025)).find(|plate| contrast(*plate, ground) >= step).unwrap_or(towards);
        Painted { plate, ..self }
    }
}

/// The one colour a mark is told by where it can have only one: its colour, the middle of a gradient, and none where the original
/// has no colour.
fn flat_colour(ink: MarkInk) -> Option<gpui_kit::Hsla> {
    match ink {
        MarkInk::Solid(rgb) => Some(gpui_kit::rgb(rgb).into()),
        MarkInk::Gradient(stops) => stops.get(stops.len() / 2).map(|rgb| gpui_kit::rgb(*rgb).into()),
        MarkInk::Mono => None,
    }
}

/// What a colour of the original is drawn in on `plate`: itself where it stands out against the plate, else moved towards the text a
/// little (`brand_ink`). This is the one place that moves an original colour, and it does it only so that the picture can be seen.
fn read_on(colour: gpui_kit::Hsla, plate: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Hsla {
    brand_ink(colour, plate, theme.text)
}

/// What a mark's picture is drawn in on `plate`: its own colour (`read_on`), and the colour of the text where the mark has no colour
/// of its own, which is white on the dark theme and black on the light one, and so reads on both without a colour being invented for it.
fn ink_on(ink: MarkInk, plate: gpui_kit::Hsla, theme: Theme) -> gpui_kit::Hsla {
    flat_colour(ink).map_or(theme.text, |colour| read_on(colour, plate, theme))
}

/// The colour the original has at each band of the picture, from its top to its bottom: one colour all the way for a solid one, the
/// stops of a gradient spread evenly (each band is the colour at its middle). None where the original has no colour.
pub(crate) fn original_bands(ink: MarkInk) -> Option<[gpui_kit::Hsla; GLYPH_BANDS]> {
    use crate::theme::mix;
    let stop = |rgb: u32| -> gpui_kit::Hsla { gpui_kit::rgb(rgb).into() };
    match ink {
        MarkInk::Mono => None,
        MarkInk::Solid(rgb) => Some([stop(rgb); GLYPH_BANDS]),
        MarkInk::Gradient(stops) => match stops {
            [] => None,
            [only] => Some([stop(*only); GLYPH_BANDS]),
            _ => Some(std::array::from_fn(|band| {
                let along = (band as f32 + 0.5) / GLYPH_BANDS as f32 * (stops.len() - 1) as f32;
                let from = (along.floor() as usize).min(stops.len() - 2);
                mix(stop(stops[from]), stop(stops[from + 1]), along - from as f32)
            })),
        },
    }
}

/// The colour look on one flat `plate`: the picture in the colours of the original, each moved towards the text only as far as it takes
/// to be seen on the quiet tile (`read_on`; the quiet tile is what every look measures a picture against, whatever plate it is then
/// drawn on). Where the original is a gradient its bands are kept, one colour each.
fn inked_on(ink: MarkInk, plate: gpui_kit::Hsla, theme: Theme) -> Painted {
    let quiet = quiet_tile(theme);
    let bands = original_bands(ink).map(|original| original.map(|colour| read_on(colour, quiet, theme)));
    Painted { plate, shaded: false, on: ink_on(ink, quiet, theme), bands: bands.filter(|_| matches!(ink, MarkInk::Gradient(_))), card: None }
}

/// The one rule that paints a mark of an agent, for one of the two looks, what the mark is inked in (`mark::ink_of`: what its card
/// says, or the one colour a person or a palette gave it) and the theme. `plain` is a quiet tile with the picture in the colour of the
/// text, the same for every agent; `colour` is the picture in the colours of the original, on the quiet tile with a touch of the colour in
/// it where every colour of the original is seen on the quiet tile as it is (`READS`), and on the quiet tile itself where one has to be moved
/// towards the text to be seen: a colour that has been moved is never put on a plate tinted with it, and a plate is never tinted with a colour
/// that the provider does not use. A mark that has no colour of its own is the `plain` one in both looks. What a person coloured himself is
/// not either look's: it is a filled disc (`painted_chosen`).
pub fn painted(look: AgentIcons, ink: MarkInk, theme: Theme) -> Painted {
    use crate::theme::contrast;
    let quiet = quiet_tile(theme);
    let Some(colour) = flat_colour(ink) else { return inked_on(ink, quiet, theme) };
    match look {
        AgentIcons::Plain => Painted { plate: quiet, shaded: false, on: theme.text, bands: None, card: None },
        AgentIcons::Colour => {
            let as_it_is = original_bands(ink).is_some_and(|original| original.iter().all(|band| contrast(*band, quiet) >= READS));
            inked_on(ink, if as_it_is { tinted_plate(quiet, colour) } else { quiet }, theme)
        }
    }
}

/// `painted`, with the colour taken away where the caller says it is not to show (`tab_icon_colour`, `mark::colour_shows`): the quiet tile with
/// the picture in the theme's muted ink. A look that is plain and a mark that has no colour of its own have none to take away and are painted
/// as they are.
pub fn painted_in(look: AgentIcons, ink: MarkInk, theme: Theme, colour: bool) -> Painted {
    if colour || look == AgentIcons::Plain || flat_colour(ink).is_none() {
        return painted(look, ink, theme);
    }
    Painted::muted(theme)
}

/// What a mark is that a person coloured himself in the mark menu (a colour or a picture): that colour, filled, with the picture in white or dark,
/// whichever reads. It was chosen to be seen, so it is the same in both looks; where the rule of `tab_icon_colour` takes the colour away it is the quiet
/// tile with the picture in the muted ink, as every other colour is.
pub fn painted_chosen(ink: MarkInk, theme: Theme, colour: bool) -> Painted {
    match flat_colour(ink) {
        Some(chosen) if colour => Painted { plate: chosen, shaded: true, on: on_tint(chosen), bands: None, card: None },
        _ => Painted::muted(theme),
    }
}

/// The plate with a touch of a mark's colour in it: the quiet tile of the theme, a fifth of the way towards the colour.
fn tinted_plate(quiet: gpui_kit::Hsla, colour: gpui_kit::Hsla) -> gpui_kit::Hsla {
    crate::theme::mix(quiet, colour, 0.22)
}

/// The mark an agent is told by: a rounded square with the corner of `tile_corner`, as every mark of an agent is (the name is from the
/// time it was a circle), painted by `painted`. Nothing in the window shouts but what was asked to. How it stands (at work, wants
/// something, failed) is one dot at its corner, in the colour of the state. It is not see-through, so that discs can lie over one
/// another.
pub fn disc(size: f32, tint: impl Into<Tint>, face: Face, ring: Option<gpui_kit::Hsla>, theme: Theme) -> Div {
    brand_tile(size, tint, face, ring, theme)
}

/// A rounded-square tile for an agent or a shell, the one thing that every place which draws a mark of an agent draws it with
/// (`disc` is this with the corner of its size): painted by `painted` as the agent icons are set, with a plain glyph or letters on
/// it. No line goes round it; how the agent stands (`ring`, in the colour of the state) is one dot at its corner.
pub fn brand_tile(size: f32, tint: impl Into<Tint>, face: Face, ring: Option<gpui_kit::Hsla>, theme: Theme) -> Div {
    brand_tile_in(size, tint, face, ring, true, theme)
}

/// `brand_tile` for a mark that stands on a ground that is lit (a picked cell of the start page): its plate is kept off that ground as far as it is off the ground the mark
/// has at rest (`Painted::off`), where `brand_tile` would give it the quiet tile, which a picked cell is nearly filled with.
pub fn brand_tile_off(size: f32, tint: impl Into<Tint>, face: Face, ground: gpui_kit::Hsla, rest: gpui_kit::Hsla, theme: Theme) -> Div {
    let place = Place::square(size);
    let paint = card_painted(place, tint.into(), &face, true, theme).off(ground, rest);
    tile_card(place, paint, face, None)
}

/// `brand_tile` where the tab's own rule says whether the colour shows (`colour`: `mark::colour_shows`, `painted_in`): the tiles of the strip,
/// the list of tabs and the overview are drawn with it, every other mark with `brand_tile`.
pub fn brand_tile_in(size: f32, tint: impl Into<Tint>, face: Face, ring: Option<gpui_kit::Hsla>, colour: bool, theme: Theme) -> Div {
    brand_card_in(Place::square(size), tint, face, ring, colour, theme)
}

/// Where a card stands and how big it is (`build147`): its width and height, its corner, how many cards are in front of it (0 is the front: a card
/// behind is a shade deeper, `stack_card::DEEPER`), whether it casts the lift of the card in front (only the front card does) and whether it is a card of
/// a stack (m1): the stack's cards, the front one too, have the rim of `stack_card::flat_card` in both looks, a mark that stands for one pane has none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub w: f32,
    pub h: f32,
    pub corner: Corner,
    pub depth: usize,
    pub lifted: bool,
    pub in_stack: bool,
}

impl Place {
    /// The square tile of every place that is not a stack: the front card, `size` across, with the corner that a mark of that size has (`Form::of_side`).
    pub fn square(size: f32) -> Place {
        Place { w: size, h: size, corner: Form::of_side(size).corner(), depth: 0, lifted: true, in_stack: false }
    }
}

use crate::workspace::assistant_identity::{BloubState, Preset as BloubPreset};

type BloubImage = std::sync::Arc<gpui_kit::RenderImage>;

/// Keep the alpha mask intact, including the antialiased edge and shadow. Only
/// alpha is read from neighbours, so the colour pass can run in place.
pub(crate) fn tint_bloub(pixels: &mut image::RgbaImage, preset: BloubPreset, calm: bool, dark: bool) {
    let matrix = preset.is_matrix();
    let mono = preset.is_mono();
    let calm = calm || mono;
    let chroma = if mono { 0.0 } else { 0.14 };
    if !(calm || matrix && dark) { return }
    let sticker = preset.is_sticker();
    let smooth = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let luma_of = |[r, g, b]: [f32; 3]| 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let [_, r, g, b] = preset.accent().to_be_bytes();
    let base = luma_of([r, g, b].map(f32::from));
    let (width, height) = pixels.dimensions();
    for y in 0..height {
        for x in 0..width {
            let [r, g, b, alpha] = pixels[(x, y)].0;
            if alpha == 0 {
                if mono { pixels[(x, y)] = image::Rgba([0; 4]); }
                continue;
            }
            let rgb = [r, g, b].map(f32::from);
            let luma = luma_of(rgb);
            let peak = r.max(g).max(b) as f32;
            let panel = if matrix {
                // Expand the graphite grid's narrow tonal range, keeping a dark
                // edge around the lights so they stay distinct from the casing.
                let grid = (136.0 + 2.4 * (luma - 27.0)).clamp(90.0, 164.0);
                if dark {
                    // Trace the inside of the half-coverage contour. The shadow
                    // extends beyond it, so testing for zero alpha misses the rim.
                    let rim = alpha >= 128 && (x == 0 || y == 0 || x + 1 == width || y + 1 == height
                        || pixels[(x - 1, y)][3] < 128 || pixels[(x + 1, y)][3] < 128
                        || pixels[(x, y - 1)][3] < 128 || pixels[(x, y + 1)][3] < 128);
                    if rim {
                        luma + (grid + 36.0 - luma) * smooth((175.0 - peak) / 35.0)
                    } else {
                        luma + (grid - luma) * smooth((100.0 - peak) / 40.0) * smooth(alpha as f32 / 128.0)
                    }
                } else {
                    grid + 10.0
                }
            } else {
                luma
            };
            let colour = if !calm {
                rgb.map(|channel| channel + (panel - luma))
            } else {
                // White eyes on Flat and Plush, ink on Sticker, tinted lights
                // on Matrix. Keep the sticker's white paper border separate.
                let eye = if matrix {
                    smooth((peak - 115.0) / 80.0)
                } else if sticker {
                    smooth((115.0 - peak) / 55.0)
                } else {
                    smooth((r.min(g).min(b) as f32 - 130.0) / 120.0)
                };
                let body = if matrix {
                    panel
                } else if sticker {
                    62.0 + luma * 0.38 + 68.0 * smooth((luma - 208.0) / 45.0)
                } else {
                    // Preserve the nap and shading around the original swatch.
                    94.0 + base * 0.24 + ((luma - base) * 0.75).clamp(-36.0, 24.0)
                };
                let body = body + if dark || matrix { 0.0 } else { 24.0 };
                let ink = if dark { 250.0 } else { 25.0 };
                rgb.map(|channel| (body + (channel - luma) * chroma) * (1.0 - eye) + ink * eye)
            };
            let [r, g, b] = colour.map(|channel| channel.round() as u8);
            pixels[(x, y)] = image::Rgba([r, g, b, alpha]);
        }
    }
}

// Decode each small embedded PNG once, before replacing the old pose.
// An asynchronous image miss would flash an empty tile at every blink.
fn bloub_image(preset: BloubPreset, index: usize, calm: bool, dark: bool, window: &mut Window, cx: &mut App) -> Option<BloubImage> {
    type Key = (BloubPreset, usize, bool, bool);
    thread_local! {
        static FRAMES: RefCell<std::collections::VecDeque<(Key, BloubImage)>> = RefCell::default();
    }
    FRAMES.with_borrow_mut(|cache| {
        let key = (preset, index, calm, dark);
        if let Some((_, image)) = cache.iter().find(|(slot, _)| *slot == key) {
            return Some(image.clone());
        }
        let png = preset.png(index)?;
        let mut pixels = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.into_rgba8();
        tint_bloub(&mut pixels, preset, calm, dark);
        // GPUI's atlas expects BGRA.
        for pixel in pixels.pixels_mut() { pixel.0.swap(0, 2); }
        let image = BloubImage::new(gpui_kit::RenderImage::new([image::Frame::new(pixels)]));
        // Bound CPU and atlas storage even after cycling through all presets.
        if cache.len() >= 160 && let Some((_, old)) = cache.pop_front() {
            cx.drop_image(old, Some(window));
        }
        cache.push_back((key, image.clone()));
        Some(image)
    })
}

/// The live avatar's parent is keyed by bot id. Its single timer is dropped
/// when the row leaves the viewport, changes deadline or stops moving.
fn bloub_wake(ms: u64, wait: u64, window: &mut Window, cx: &mut App) {
    type Wake = RefCell<Option<(u64, gpui_kit::Task<()>)>>;
    let wake = window.use_state(cx, |_, _| Wake::default());
    let deadline = ms + wait;
    if wake.read(cx).borrow().as_ref().is_some_and(|(at, task)| *at == deadline && !task.is_ready()) {
        return;
    }
    let view = window.current_view();
    let task = window.spawn(cx, async move |cx| {
        cx.background_executor().timer(Duration::from_millis(wait)).await;
        cx.update(move |_, cx| cx.notify(view)).ok();
    });
    wake.read(cx).replace(Some((deadline, task)));
}

/// Crossfade only when the expression changes. Blinks and scans keep their own frame timing.
#[derive(IntoElement)]
struct LiveBloub {
    dark: bool,
    preset: BloubPreset,
    state: BloubState,
    offset: u64,
    side: f32,
}

impl RenderOnce for LiveBloub {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { preset, state, offset, side, dark } = self;
        let time = now();
        let pose = window.use_state(cx, |_, _| Cell::new((state, None)));
        let pose = pose.read(cx);
        let (current, mut previous) = pose.get();
        if current != state {
            previous = Some((current, time));
        }
        let mut tile = div().relative().flex_none().size(px(side));
        let mut level = 1.0;
        if let Some((old, start)) = previous {
            level = (time.saturating_duration_since(start).as_secs_f32() / design::motion::NORMAL.as_secs_f32()).min(1.0);
            if level < 1.0 && window.is_window_active() {
                window.request_animation_frame();
                tile = tile.child(bloub_frame(preset, old, offset, false, side, dark).absolute().inset_0().opacity(1.0 - level));
            } else {
                previous = None;
                level = 1.0;
            }
        }
        pose.set((state, previous));
        tile.child(bloub_frame(preset, state, offset, true, side, dark).opacity(level))
    }
}

fn bloub_frame(preset: BloubPreset, state: BloubState, offset: u64, animate: bool, side: f32, dark: bool) -> Div {
    let avatar = canvas(move |bounds, window, cx| {
        if !bounds.intersects(&window.content_mask().bounds) { return None }
        let elapsed = (animate && window.is_window_active()).then(|| clock_elapsed().as_millis() as u64);
        let (index, wait) = state.sample(elapsed.map(|ms| ms + offset));
        if let (Some(ms), Some(wait)) = (elapsed, wait) {
            bloub_wake(ms, wait, window, cx);
        }
        bloub_image(preset, index, bot_icons() == AgentIcons::Plain, dark, window, cx)
    }, |bounds, image, window, _| {
        if let Some(image) = image {
            window.paint_image(bounds, bounds, Default::default(), image, 0, false).ok();
        }
    });
    div().flex_none().size(px(side)).child(avatar.size_full())
}

pub(crate) fn bloub_tile(place: Place, preset: BloubPreset, live: Option<(BloubState, u64)>, theme: Theme) -> Div {
    let dark = theme.appearance == crate::theme::Appearance::Dark;
    let tile = div().relative().flex_none().w(px(place.w)).h(px(place.h)).flex().items_center().justify_center();
    let side = place.w.min(place.h);
    let (state, offset) = live.unwrap_or((BloubState::Idle, 0));
    if live.is_some() && moves() && !crate::flavour::scripted() {
        tile.child(LiveBloub { preset, state, offset, side, dark })
    } else {
        tile.child(bloub_frame(preset, state, offset, false, side, dark))
    }
}

/// `brand_tile_in` for a card that is not a square or is not the one in front: the same paint, from the same rule, on a box of `place`.
pub fn brand_card_in(place: Place, tint: impl Into<Tint>, face: Face, ring: Option<gpui_kit::Hsla>, colour: bool, theme: Theme) -> Div {
    let tint = tint.into();
    if let Face::Glyph(key) = &face
        && key.starts_with("bloub:")
        && let Some(preset) = BloubPreset::read(key)
    {
        return bloub_tile(place, preset, None, theme).children(ring.map(status_dot));
    }
    let paint = card_painted(place, tint, &face, colour, theme);
    tile_card(place, paint, face, ring)
}

/// The paint `brand_card_in` gives the card in `place` (`place.depth` is how many cards are in front of it, 0 the one in front): the look's own paint of the mark (a filled
/// disc where a person coloured the pane himself), and, for a card of a stack, the flat card with its rim that both looks give it (m1, `stack_card::flat_card`).
pub fn card_painted(place: Place, tint: Tint, face: &Face, colour: bool, theme: Theme) -> Painted {
    let look = agent_icons();
    let is_shell = matches!(face, Face::Glyph(path) if *path == crate::assets::PROMPT);
    let ink = crate::mark::ink_of(face, tint);
    // The cards of the tab icons are the cards of a stack (`Place::in_stack`); the head of a pane and the other marks are not, and the tint says nothing of them.
    let tab_tint = if place.in_stack { tint_source(crate::mark::tab_icon_tint(), theme) } else { None };
    // What `shell_icons` says of a program's picture (the picture of a pane that has no agent), and nothing for a face that is not one.
    let program_look = matches!(face, Face::Glyph(path) if crate::mark::is_program_picture(path)).then(crate::mark::shell_icons);
    let paint = if tint.chosen {
        painted_chosen(ink, theme, colour)
    } else if program_look == Some(crate::config::ShellIcons::Themed) {
        // `shell_icons = themed` (b3173): the program's picture of a pane that has no agent is drawn in the accent of the look, where `drawn` has the grey of nobody's colour.
        themed_shell(theme, colour)
    } else if program_look == Some(crate::config::ShellIcons::Ink) {
        // `shell_icons = ink` (b3482; Rex's `Use theme`): the same picture in the text colour of the Terminal, on the same quiet tile.
        quiet_in(crate::theme::to_hsla(theme.term.fg), theme, colour)
    } else if let Some(source) = tab_tint {
        // `tab_icon_tint` (b3324): the picture on a tab icon is drawn in the colour of the tint, whatever the look of the agents' icons is.
        quiet_in(source, theme, colour)
    } else if is_shell && look == AgentIcons::Colour {
        // The prompt of a shell is nobody's colour, however the grey it is handed is told.
        Painted::muted(theme)
    } else {
        painted_in(look, ink, theme, colour)
    };
    if place.in_stack { stack_card::flat_card(paint, place.depth, theme) } else { paint }
}

/// What a pane with no agent in it is where `shell_icons` says `themed` (b3173; Rex's `Use theme accent`): the quiet tile of the look with the picture in the look's own accent, moved towards the text only as far as it takes to be
/// seen on the tile (`read_on`, as every colour of a mark is). Where the rule of `tab_icon_colour` takes the colour away (`colour` is false) it is the quiet tile with the muted ink, as every other colour is.
fn themed_shell(theme: Theme, colour: bool) -> Painted {
    if !colour {
        return Painted::muted(theme);
    }
    let plate = quiet_tile(theme);
    Painted { plate, shaded: false, on: read_on(look_accent(theme), plate, theme), bands: None, card: None }
}

/// Shared ink for links, choices and the active step. Panels adjust it for contrast on their own surface.
pub(crate) fn action_ink(theme: Theme) -> gpui_kit::Hsla {
    // accent: press — links and controls that act on the current selection
    theme.accent
}

/// The accent of the look, for the pictures that a setting asks to be drawn in it (`shell_icons = themed`, `tab_icon_tint = accent`): the one place that names it for them, so that a picture never has a colour of its own making.
fn look_accent(theme: Theme) -> gpui_kit::Hsla {
    // accent: own-colour — a picture is drawn in the look's own accent where the person asked for it (`shell_icons = themed`, `tab_icon_tint = accent`)
    theme.accent
}

/// The colour that `tab_icon_tint` says the picture on a tab icon is drawn in: the look's accent, or the text colour of the Terminal; none for `off`, which leaves the icon as it always was.
fn tint_source(source: crate::config::TabIconTint, theme: Theme) -> Option<gpui_kit::Hsla> {
    use crate::config::TabIconTint;
    match source {
        TabIconTint::Off => None,
        TabIconTint::Accent => Some(look_accent(theme)),
        TabIconTint::Terminal => Some(crate::theme::to_hsla(theme.term.fg)),
    }
}

/// The quiet tile of the look with the picture in `source` (`tab_icon_tint`, b3324; Rex Beta's tint source for the picture of a tab icon; `shell_icons = ink`, b3482), moved towards the text only as far as it takes to be seen on the tile
/// (`read_on`, as every colour of a mark is). Where the rule of `tab_icon_colour` takes the colour away (`colour` is false) it is the quiet tile with the muted ink, as every other colour is.
fn quiet_in(source: gpui_kit::Hsla, theme: Theme, colour: bool) -> Painted {
    if !colour {
        return Painted::muted(theme);
    }
    let plate = quiet_tile(theme);
    Painted { plate, shaded: false, on: read_on(source, plate, theme), bands: None, card: None }
}

/// A tile that is drawn in the paint it is given, and not in the one its look would make (`brand_tile` is this with the paint of
/// `painted`): the design gallery uses it to show a mark on the plate that `painted` did not choose.
pub fn tile_painted(size: f32, paint: Painted, face: Face, ring: Option<gpui_kit::Hsla>) -> Div {
    tile_card(Place::square(size), paint, face, ring)
}

/// A card of `place` in the paint it is given. A card of a stack has a hairline rim (a point, which takes a point of its box, so the picture stays in the middle) and the flat
/// plate and nothing else (a lift under the front one only where `stack_card::LIFT` says); every other mark is the flat or shaded plate with no line round it.
pub fn tile_card(place: Place, paint: Painted, face: Face, ring: Option<gpui_kit::Hsla>) -> Div {
    let Place { w, h, lifted, .. } = place;
    let size = w.min(h);
    let mut card = div().relative().w(px(w)).h(px(h)).flex_none().flex().items_center().justify_center().rounded_by(place.corner).bg(paint.fill());
    if let Some(look) = paint.card {
        card = card.border_1().border_color(look.rim);
        if lifted && look.lift.a > 0.0 {
            card = card.shadow(vec![gpui_kit::BoxShadow {
                color: look.lift,
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(1.0),
                spread_radius: px(0.0),
                inset: false,
            }]);
        }
    }
    card.child(match face {
        Face::Initials(letters) => div()
            .text_size(px(initials_size(size, letters_count(&letters))))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(paint.on)
            .child(SharedString::from(letters))
            .into_any_element(),
        Face::Glyph(path) | Face::Logo(path) => match paint.bands {
            Some(bands) => banded_glyph(path, size, bands).into_any_element(),
            None => crate::workspace::glyph(path, crate::controls::in_tile(size), paint.on).into_any_element(),
        },
    })
    .children(ring.map(status_dot))
}

/// The picture of a face with no card behind it, in one ink: the mark of a pane in the card of panes (`build147`, t4), where Rex draws a pane's
/// glyph plain. A glyph is the ladder's `ICON` (16); `size` is what a face that is letters takes (the size a tile of that width gives them).
pub fn plain_face(face: Face, size: f32, ink: gpui_kit::Hsla) -> Div {
    let holder = div().flex_none().flex().items_center().justify_center();
    match face {
        Face::Initials(letters) => holder
            .text_size(px(initials_size(size, letters_count(&letters))))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ink)
            .child(SharedString::from(letters)),
        Face::Glyph(path) | Face::Logo(path) => holder.child(crate::workspace::glyph(path, crate::controls::ICON, ink)),
    }
}

/// A picture painted in several colours from its top to its bottom, as an original that is a gradient is (a picture can only be one
/// colour in itself): it is drawn once for each band of its height, each time in that band's colour and shown through the band only.
/// A band runs a hair into the next, so that a pixel on the line between two is drawn by one of them and never by neither.
fn banded_glyph(path: &'static str, tile: f32, bands: [gpui_kit::Hsla; GLYPH_BANDS]) -> Div {
    let size = crate::controls::in_tile(tile);
    let height = size / GLYPH_BANDS as f32;
    div().relative().size(px(size)).flex_none().children(bands.into_iter().enumerate().map(|(ix, colour)| {
        let top = height * ix as f32;
        div()
            .absolute()
            .top(px(top))
            .left_0()
            .w(px(size))
            .h(px(height + 0.001))
            .overflow_hidden()
            .child(crate::workspace::glyph(path, crate::controls::in_tile(tile), colour).absolute().top(px(-top)).left_0())
    }))
}

/// How wide the dot is that says how an agent stands, in points: 6, as Cursor's `AgentStatusDot` is (the judge's row 9 of `pack_heads_cards_and_overlays_1201`; it was a third of the tile, 7 across
/// on a tile of 20 and up to 9 on a larger one, which touched the rays of the logo under it).
pub const STATUS_DOT: f32 = 6.0;
/// The box that dot stands in, in points: 14 across, the dot in the middle of it, as Cursor's `AgentStatusDot` has it. The box hangs at the corner of the tile so that its middle is a point in from the
/// corner, the place the sign of work stands in (`work_motion::Size::out`), so that every state of a tile stands at the same place and the dot is clear of the picture on the tile.
pub const STATUS_BOX: f32 = 14.0;

/// How a tile or a disc says how its agent stands: one dot at its corner, in the colour of the state, in its own box (`STATUS_BOX`). No ring goes round it.
pub fn status_dot(colour: gpui_kit::Hsla) -> Div {
    div()
        .absolute()
        .top(px(1.0 - STATUS_BOX / 2.0))
        .right(px(1.0 - STATUS_BOX / 2.0))
        .size(px(STATUS_BOX))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(dot(colour, STATUS_DOT))
}

/// A third of a ring that turns while something is at work (a tool that runs, an agent that thinks). Where motion is not
/// wanted (see `moves`) it is a dot of the same colour in the same place, so that what is beside it does not move, and where the window was asked for less motion that dot pulses slowly in its opacity
/// (`quiet`).
pub fn spinner(size: f32, color: gpui_kit::Hsla, id: impl Into<ElementId>) -> AnyElement {
    spinner_inner(size, color, id.into())
}

#[inline(never)]
fn spinner_inner(size: f32, color: gpui_kit::Hsla, id: ElementId) -> AnyElement {
    if step_mode() {
        return still_dot(size, color);
    }
    if !moves() {
        return quiet(still_dot_in(size, color), id);
    }
    gpui_kit::svg()
        .path(crate::assets::ARC)
        .size(px(size))
        .flex_none()
        .text_color(color)
        .with_animation(id, pulse(), |svg, delta| {
            svg.with_transformation(gpui_kit::Transformation::rotate(gpui_kit::percentage(delta)))
        })
        .into_any_element()
}

/// The highlight half-width of the text shimmer as a fraction of the label's width (`0.4` gives a full band of `0.8` of the label).
pub const SHIMMER_SPREAD: f32 = 0.4;

// The word that shimmers while an agent works, and the pace that asks for its frames (`src/widgets/shimmer.rs`, fix104 g1): the library's
// `ShimmerText` asked for one at every refresh of the display, this asks for `SHIMMER_FPS` of the second.
mod shimmer;
pub use shimmer::Shimmer;
/// The pace that every shimmer is asked for frames at, for the test that holds it to the number of the machine (`pace_tests`).
#[cfg(test)]
pub use shimmer::pace as shimmer_pace;
// What pulses slowly where it stands in a window that was asked for less motion, in its opacity alone (`src/widgets/quiet.rs`, b3406).
mod quiet;
pub use quiet::{quiet, quiet_together};
// The bead that says how a tab stands: a nine point disc lit from above with a ring and a short shadow (`src/widgets/gloss.rs`, b5276).
mod gloss;
pub use gloss::glossy_dot;
// How often what never ends asks for a frame, by the machine's power and heat (F09). The system's word that it is critically hot is also what the hold that keeps the Mac awake reads (`this_computer::power`).
mod pace;
#[cfg_attr(test, allow(unused_imports))]
pub use pace::critically_hot;
// Where the words of a Shimmer were painted since the last call (a window test counts how many words shimmer in one frame, `workspace::one_working_window_tests`).
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use shimmer::painted as shimmer_painted;
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use shimmer::painted_at as shimmer_painted_at;

// A tooltip that follows another is the same card, moved on: one label glides along the bar and takes the size of what it says (`src/widgets/tip_travel.rs`, design42).
mod tip_travel;

// Where the pointer was when a button last went down in a window, so that a card that was on its way when a control was pressed is not drawn after it (`src/widgets/press_watch.rs`).
mod press_watch;
pub(crate) use press_watch::watch as watch_presses;

// The row of the bar (or of the first head) and where the tip of what stands in it begins: on the panes' side of the row, never at the button's side (`src/widgets/bar_row.rs`).
mod bar_row;
pub use bar_row::{BarRow, forget_bar_rows, note_bar_rows};
pub(crate) use bar_row::header_bottom;
#[cfg(test)]
pub use bar_row::has_bar_rows;

// What a card of a stack is made of (`build147`; m1 of A681: the look's plate, a hairline rim and a shade deeper for each card behind).
pub mod stack_card;

/// Where the shimmer band is along its sweep (`0.0..=1.0`) at `elapsed` into a repeating `Dur::SHIMMER` (1000 ms) cycle:
/// a linear sweep over the first 0.9 of the period (900 ms), followed by a 0.1 rest (100 ms) at `1.0`.
/// (`ShimmerText` in `gpui-component` runs a continuous linear sweep without a rest hook, leaving the 0.1 rest out; `Shimmer` is read from this.)
pub fn shimmer_phase(elapsed: Duration) -> f32 {
    let period_ns = Dur::SHIMMER.as_nanos();
    if period_ns == 0 {
        return 1.0;
    }
    let cycle = (elapsed.as_nanos() % period_ns) as f32 / period_ns as f32;
    (cycle / 0.9).min(1.0)
}

/// The still dot of an agent at work: a dot of `0.45` of `size`, in `colour`, in a box of `size`, so that a mark may stop and start again and nothing beside it moves. It is what the
/// arc (`spinner`) is where motion is not wanted (see `moves`).
pub fn still_dot(size: f32, colour: gpui_kit::Hsla) -> AnyElement {
    still_dot_in(size, colour).into_any_element()
}

/// `still_dot` before it is an element, for what draws it pulsing (`quiet`).
pub fn still_dot_in(size: f32, colour: gpui_kit::Hsla) -> Div {
    div().size(px(size)).flex_none().flex().items_center().justify_center().child(dot(colour, (size * 0.45).round()))
}

/// How far something has come, as a ring of this size: `percent` of it is drawn in `color`, clockwise from the top, over a faint
/// track. The fraction is taken to the nearest five, which are the only rings that are ever made (see `assets`), and the full ring is the whole only
/// and the empty one none only (`figures::ring_step`).
pub fn ring(percent: f64, size: f32, color: gpui_kit::Hsla) -> gpui_kit::Svg {
    let step = crate::figures::ring_step(percent);
    gpui_kit::svg().path(SharedString::from(format!("cursio/ring-{step}.svg"))).size(px(size)).flex_none().text_color(color)
}

/// `ring`, thin, for a picture to stand in the middle of: the same fractions (`figures::ring_step`) and the same track, drawn at the stroke of a line and not of a figure's ring (`assets::thin_ring`).
pub fn thin_ring(percent: f64, size: f32, color: gpui_kit::Hsla) -> gpui_kit::Svg {
    let step = crate::figures::ring_step(percent);
    gpui_kit::svg().path(SharedString::from(format!("cursio/ring-thin-{step}.svg"))).size(px(size)).flex_none().text_color(color)
}

// card

/// The widest a tooltip is, in points: what it says wraps there, and a word that is longer than the line (a path, an
/// address) is broken where the line ends.
pub(crate) const TIP_WIDTH: f32 = 280.0;
/// How many lines of what a tooltip says show; an ellipsis ends the last. The whole of it is in what was pointed at.
const TIP_LINES: usize = 2;
/// How many characters of what is said are laid out at all: a row can say a great deal and a tooltip is a glance.
const TIP_CHARS: usize = 420;
/// How near the edge of the window a tooltip may come.
pub(crate) const TIP_MARGIN: f32 = 8.0;
/// Near either end of a panel, line a card up with its row before the final measured clamp.
const TIP_ROOM: f32 = 120.0;
/// What a tooltip takes round its words: the padding on both sides.
const TIP_AROUND: f32 = 2.0 * TIP_PAD_X;
/// The room a key cap and the gap before it are given when it is not known how wide the cap is. It was 70 while a card's padding was 10 across; at 12 (build168, s8) it is 66, so that
/// the room a label has beside its cap, which is what decides whether a card wraps, is what it was (320 less 24 and 66, as it was 320 less 20 and 70: 230).
const TIP_KEY: f32 = 66.0;

/// What a tooltip says as it is laid out: on one line (a newline or a tab is a space and a run of spaces is one, and what
/// is not meant for the eye, a control character or a mark that turns text round, is gone), and no more than `most`
/// characters: more is cut where a word ends when one does in the last fifth, else at the limit, and an ellipsis stands
/// where it was cut.
pub fn tip_words(text: &str, most: usize) -> String {
    let mut words = String::with_capacity(text.len().min(most.saturating_mul(4)));
    let mut apart = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            apart = !words.is_empty();
        } else if ch.is_control() || matches!(ch, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
            continue;
        } else {
            if apart {
                words.push(' ');
                apart = false;
            }
            words.push(ch);
        }
        // Past the limit with room to spare, the rest is not looked at.
        if words.len() > most.saturating_mul(4) {
            break;
        }
    }
    if words.chars().count() <= most {
        return words;
    }
    // At the limit the cut is between whole clusters (a family of emoji is not left with half of its members); at a space it is already.
    let kept: Vec<char> = crate::graphemes::head(&words, most.saturating_sub(1)).chars().collect();
    let end = match kept.iter().rposition(|ch| *ch == ' ') {
        Some(space) if space >= kept.len() * 4 / 5 => space,
        _ => kept.len(),
    };
    let mut cut: String = kept[..end].iter().collect();
    cut.truncate(cut.trim_end_matches([' ', ',', ';', ':']).len());
    cut.push('\u{2026}');
    cut
}

/// What a tooltip says, as it is laid out (`tip_words`): the label, and the line under it, which is none when it is empty or
/// is the label said again (a tab whose title is its folder's name: "tmp" over "tmp"). Words that the element shows itself
/// (`shown`) are no more said than that: a card that repeats what is in front of the pointer is noise. The one exception is the
/// label of a title that was cut short (`cut`), which is the whole of a text that the element shows the start of. When the label
/// goes, the line under it takes its place; when both go there is nothing to say, and no card.
fn tip_said(label: &str, hint: Option<&str>, cut: bool, shown: Option<&str>) -> Option<(String, Option<String>)> {
    let shown = shown.map(|shown| tip_words(shown, TIP_CHARS));
    let again = |words: &str| shown.as_deref() == Some(words);
    let label = tip_words(label, TIP_CHARS);
    let hint = hint.map(|hint| tip_words(hint, TIP_CHARS)).filter(|hint| !hint.is_empty() && *hint != label && !again(hint));
    if label.is_empty() || (again(&label) && !cut) {
        return hint.map(|hint| (hint, None));
    }
    Some((label, hint))
}

/// How wide a tooltip is at most in a window `window` points wide: the width it wraps at, and never so wide that it
/// runs off the window.
pub fn tip_most(window: f32) -> f32 {
    (window - 2.0 * TIP_MARGIN).clamp(0.0, TIP_WIDTH)
}

/// Clamp the measured box in window points, including frames in flight between two anchors.
/// If even its padding cannot fit, a tooltip must wait for more room.
fn bounded_tip([x, y, w, h]: [f32; 4], (width, height): (f32, f32), top: f32, margin: f32) -> Option<[f32; 4]> {
    let top = top.max(margin);
    let (right, bottom) = (width - margin - w, height - margin - h);
    if right < margin || bottom < top { return None }
    Some([x.clamp(margin, right), y.clamp(top, bottom), w, h])
}

/// Whether what a tooltip says is wider than it may be: the label (with the room of its key cap) or the hint, each set on
/// one line, against the width left of `most` when the padding is taken.
fn tip_wraps(label: f32, hint: f32, key: f32, most: f32) -> bool {
    label + key > most - TIP_AROUND || hint > most - TIP_AROUND
}

/// How wide `text` is on one line in the window's own font at `size` and `weight`.
fn tip_measure(window: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut style = window.text_style();
    style.font_weight = weight;
    let run = style.to_run(text.len());
    f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width)
}

/// What a tooltip is filled with: what floats (`Tone::Floating`), solid, so that it reads over anything that is under it, a
/// terminal or the desktop through a glass window.
pub fn tip_fill(theme: Theme) -> Hsla {
    Hsla { a: 1.0, ..design::fill(&theme, Tone::Floating) }
}

/// The colour of the second line of a tooltip: the theme's dim text, brought towards its text as far as it takes to be
/// read (4.5 to 1) on the fill.
pub fn tip_hint(theme: Theme) -> Hsla {
    use crate::theme::{contrast, mix, over};
    let ground = Hsla { a: 1.0, ..tip_fill(theme) };
    let dim = over(theme.text_dim, ground);
    (0..=10)
        .map(|step| mix(dim, over(theme.text, ground), step as f32 * 0.1))
        .find(|hint| contrast(*hint, ground) >= 4.5)
        .unwrap_or_else(|| over(theme.text, ground))
}

// ---- a tooltip beside its element ---------------------------------------------------------------------------------------

/// How far down the window the bar at the top and the header under it reach: an element in them has its card below it, and not over
/// the tabs.
const TIP_TOP: f32 = 96.0;

/// Which side of its element a tooltip stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TipSide {
    Above,
    Below,
    Right,
    Left,
}

/// How a card lines up with its element along the side it stands on, as a coordinate of the window: its middle on a point (the
/// middle of the element), or its start or its end on one (the element's edge, where a card as wide as the widest there is would
/// run out of the window).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Along {
    Middle(f32),
    Start(f32),
    End(f32),
}

/// Where the card stands, in the real points of the window: the side, the coordinate of the edge of the card that is nearest the
/// element (`line`: its bottom edge above the element, its top below it, its left edge at the element's right, its right edge at
/// the element's left) and how it lines up along that side.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    side: TipSide,
    line: f32,
    along: Along,
}

/// Where the card of a tooltip stands for an element that was drawn at `on` (left, top, width, height) in a window of `window`
/// (width, height), `gap` from the element and on a side where its neighbours are not. In the bar at the top and the header under
/// it (the first `top_zone` points of the window) the card hangs below the element and does not cover the tabs; a row of a list is
/// covered by a card above or below it, so in a panel at either side the card stands beside the element, toward the panes;
/// anywhere else it is above. `most` is how wide a card can be: along its side the card is centred on the element, unless one as
/// wide as that would run out of the window, and then it lines up with the element's near edge. Beside the element the same is said of its
/// height (`TIP_ROOM`): the card grows up from the bottom edge of an element near the foot of the window, and down from the top edge of one near the top.
fn tip_spot(on: (f32, f32, f32, f32), window: (f32, f32), gap: f32, most: f32, top_zone: f32) -> Spot {
    let (left, top, width, height) = on;
    let (right, bottom) = (left + width, top + height);
    let across = (left + right) / 2.0;
    let side = if top < top_zone {
        TipSide::Below
    } else if across < window.0 * 0.25 {
        TipSide::Right
    } else if across > window.0 * 0.75 {
        TipSide::Left
    } else {
        TipSide::Above
    };
    // Above or below the element the card lines up along its width.
    let along = || along_width(left, right, window.0, most);
    // Beside the element the card lines up along its height.
    let beside = || beside_along(top, bottom, window.1);
    match side {
        TipSide::Above => Spot { side, line: top - gap, along: along() },
        TipSide::Below => Spot { side, line: bottom + gap, along: along() },
        TipSide::Right => Spot { side, line: right + gap, along: beside() },
        TipSide::Left => Spot { side, line: left - gap, along: beside() },
    }
}

/// How a card `wide` points across lines up with an element that it stands above or below: centred on the element, and where a card so wide would run out of the window, against the
/// element's edge that is nearest the window's, with the margin that a card keeps from the window's edge (`TIP_MARGIN`).
fn along_width(left: f32, right: f32, window_width: f32, wide: f32) -> Along {
    let across = (left + right) / 2.0;
    if across - wide / 2.0 < TIP_MARGIN {
        Along::Start(left)
    } else if across + wide / 2.0 > window_width - TIP_MARGIN {
        Along::End(right)
    } else {
        Along::Middle(across)
    }
}

/// How a card that stands at the side of an element lines up along its height: centred on the element's middle, from its bottom edge up near the foot of the window and from its top edge down
/// near the top (`TIP_ROOM`).
fn beside_along(top: f32, bottom: f32, window_height: f32) -> Along {
    let down = (top + bottom) / 2.0;
    if down + TIP_ROOM > window_height {
        Along::End(bottom)
    } else if down - TIP_ROOM < 0.0 {
        Along::Start(top)
    } else {
        Along::Middle(down)
    }
}

/// Where the card stands when its element asked for `side` (`Anchor::beside`): at that side, `gap` from the element, when a card `wide` points across is all in the window there with the margin
/// that a card keeps from its edge, and nowhere when it would run out of it. Right, left and above can be asked for; a card over an element stands centred on it where the element is below the bar
/// at the top (`top_zone`, as for every card), and a card below one is `tip_spot`'s.
fn tip_spot_at(side: TipSide, on: (f32, f32, f32, f32), window: (f32, f32), gap: f32, wide: f32, top_zone: f32) -> Option<Spot> {
    let (left, top, width, height) = on;
    let right = left + width;
    let along = beside_along(top, top + height, window.1);
    match side {
        TipSide::Right if right + gap + wide + TIP_MARGIN <= window.0 => Some(Spot { side, line: right + gap, along }),
        TipSide::Left if left - gap - wide - TIP_MARGIN >= 0.0 => Some(Spot { side, line: left - gap, along }),
        TipSide::Above if top >= top_zone => Some(Spot { side, line: top - gap, along: along_width(left, right, window.0, wide) }),
        _ => None,
    }
}

/// What a tooltip knows of the element it is for: where it was drawn, and where the pointer was when the tooltip was built (the
/// corner that GPUI sets a tooltip from).
#[derive(Clone, Copy)]
struct Beside {
    on: Bounds<Pixels>,
    corner: Point<Pixels>,
    /// The side that the element asked for (`Anchor::beside`), when it did.
    prefer: Option<TipSide>,
}

impl Beside {
    fn rect(self) -> (f32, f32, f32, f32) {
        let on = self.on;
        (f32::from(on.origin.x), f32::from(on.origin.y), f32::from(on.size.width), f32::from(on.size.height))
    }
}

/// What an element tells its tooltip of itself: where it was drawn the last time, and the words it shows. GPUI builds a tooltip
/// without saying what it is for and sets it a point from the pointer, which is on the element: over its neighbours in a list, or
/// under the card where the element is small. An element that wants its tooltip to stand beside it draws a `mark` (it takes no
/// room) and `hang`s the tooltip on itself; one that shows words says them with `shows`, so that its tooltip does not say them
/// again. A tooltip that was not hung is set 12 points from the pointer, as before.
#[derive(Clone, Default)]
pub struct Anchor {
    seen: Rc<Cell<Option<Bounds<Pixels>>>>,
    shown: Option<SharedString>,
    /// The gate of the element when it opens a list, put here each time it is drawn (`gated`): the anchor is made again with the
    /// element, and the gate is not.
    gate: Rc<RefCell<Option<Rc<Cell<TipGate>>>>>,
    /// The side the element would have its card on (`beside`).
    prefer: Option<TipSide>,
}

impl Anchor {
    /// The element has its card stand on `side` of it where the card is as wide as it is and the window has that room, and where it has not, where `tip_spot` puts every card. A row in the
    /// middle of the Thread has its card at its side, where the eye is, and not over the row above it; in a window that is narrow the card is where it has always been. `Above` puts
    /// the card over the element, centred on it, where `tip_spot` would put one for an element near the Thread's left edge at its side, over the words next to it (the time under an answer).
    pub fn beside(mut self, side: TipSide) -> Self {
        self.prefer = Some(side);
        self
    }

    /// The element opens a list and `gate` (from `gate_of`) is what it has learnt of it: a tooltip hung on it keeps to `TipGate`.
    pub fn gated(&self, gate: &Rc<Cell<TipGate>>) {
        *self.gate.borrow_mut() = Some(gate.clone());
    }

    /// The words the element shows itself: what its tooltip says is not what these say (`tip_said`).
    pub fn shows(mut self, words: impl Into<SharedString>) -> Self {
        self.shown = Some(words.into());
        self
    }

    /// A child for the element, to write down where it is drawn. It takes no room.
    pub fn mark(&self) -> AnyElement {
        let seen = self.seen.clone();
        canvas(move |bounds, _, _| seen.set(Some(bounds)), |_, _, _, _| {})
            // At the corner of what it is in, over all of it, whatever else is in it.
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .into_any_element()
    }

    /// Hangs on `element` what `build` makes (one of `tip`, `tip_of`, `tip_with`, `tip_for_icon`), told where the element is and
    /// what it shows. GPUI builds a tooltip at the moment that it reads where the pointer is, so the pointer is where the tooltip
    /// is set from.
    pub fn hang(&self, element: &mut Interactivity, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) {
        self.hang_inner(element, Rc::new(build))
    }

    #[inline(never)]
    fn hang_inner(&self, element: &mut Interactivity, build: TipView) {
        let (seen, shown, gate, prefer) = (self.seen.clone(), self.shown.clone(), self.gate.clone(), self.prefer);
        // GPUI waits nothing and builds the tooltip as soon as the pointer is on the element: the wait is the tooltip's own
        // (`tip_arrives`), so that the next of a run (`TIP_WARM`) can have none. A tooltip that was built a hair after the pointer came
        // is the same card as one built after 350 ms, because it is kept out of sight for what GPUI no longer waits.
        element.tooltip_show_delay(Duration::ZERO);
        element.tooltip(move |window, cx| {
            let view = build(window, cx);
            if let Ok(tip) = view.clone().downcast::<Tip>() {
                let corner = window.mouse_position() + point(gpui_kit::px(1.0), gpui_kit::px(1.0));
                // The pointer has rested: the gate says whether what is built for it may speak.
                let told = gate.borrow().clone().map(|gate| {
                    let mut now = gate.get();
                    let admitted = now.admit(pointer(window));
                    gate.set(now);
                    (gate, admitted)
                });
                tip.update(cx, |tip, _| {
                    tip_arrives(tip);
                    tip.beside = seen.get().map(|on| Beside { on, corner, prefer });
                    tip.shown = shown.clone();
                    tip.gate = told;
                });
            }
            view
        });
    }
}

/// A plain element whose tooltip stands beside it, `TIP_BESIDE` off, as an icon button's does. A tooltip that GPUI sets from the pointer is
/// 12 points from it, and the pointer is on the middle of a small element: the card stood one to three points from its edge, over what was
/// next to it (the Board button, the `+` of the Sessions panel, the tile of a tab). `tip_beside` takes the place of `tooltip` on such an
/// element and draws the mark that tells the card where the element is (`Anchor`).
pub trait TipBeside: InteractiveElement + ParentElement + Sized {
    /// Hangs on the element what `build` makes (one of `tip`, `tip_of`, `tip_with`, `tip_for_icon`), standing beside it. Said once: an
    /// element has one tooltip.
    fn tip_beside(mut self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        let anchor = Anchor::default();
        anchor.hang(self.interactivity(), build);
        self.child(anchor.mark())
    }
}

impl TipBeside for Stateful<Div> {}

/// The card where its tooltip puts it: beside the element it is for where that is known, and a point from the pointer where it is not.
fn tip_stand(card: impl IntoElement, beside: Option<Beside>, window: &Window, most: f32, wide: f32, row: Option<Spot>) -> Div {
    match (beside, row) {
        (Some(beside), row) => tip_beside(card, beside, window, most, wide, row),
        (None, Some(row)) => {
            let at = window.mouse_position();
            tip_placed(card, row, (f32::from(at.x) + 1.0, f32::from(at.y) + 1.0))
        }
        // GPUI puts what it is given a point from the pointer and flips it at the window's edge: the gap is part of what it is
        // given, so the card is TIP_GAP from the pointer on whichever side it falls.
        (None, None) => div().p(px(TIP_GAP)).child(card),
    }
}

/// The card standing where `tip_spot` puts it for the element it is for.
fn tip_beside(card: impl IntoElement, beside: Beside, window: &Window, most: f32, wide: f32, row: Option<Spot>) -> Div {
    let size = window.viewport_size();
    let (on, real) = (beside.rect(), (f32::from(size.width), f32::from(size.height)));
    // A side that the element asked for is its card's where the card fits there; where it does not the card stands where it does for every other element.
    let asked = beside.prefer.and_then(|side| tip_spot_at(side, on, real, lens(TIP_BESIDE), lens(wide), lens(TIP_TOP)));
    // An element in the bar's row (or in the head that is the top row) has its card on the side of the panes, clear of the row's holders, wherever in the window it stands (`bar_row.rs`).
    let spot = row.or(asked).unwrap_or_else(|| tip_spot(on, real, lens(TIP_BESIDE), lens(most), lens(TIP_TOP)));
    tip_placed(card, spot, (f32::from(beside.corner.x), f32::from(beside.corner.y)))
}

/// The card in a root that takes no room. GPUI sets the root of a tooltip at a corner (a point from the pointer) and moves it only to
/// keep it in the window, and a root with no size is never out of it: so the card stays where it is put, whatever its size. A holder
/// set from the corner puts it in its place; along the side it stands on, the card is centred on a line, wider than the line as it is,
/// as far out on one side as on the other.
fn tip_placed(card: impl IntoElement, spot: Spot, corner: (f32, f32)) -> Div {
    let (x, y) = corner;
    let holder = div().absolute().flex().flex_none();
    let holder = match spot.side {
        TipSide::Above => holder.bottom(raw(y - spot.line)),
        TipSide::Below => holder.top(raw(spot.line - y)),
        TipSide::Right => holder.left(raw(spot.line - x)),
        TipSide::Left => holder.right(raw(x - spot.line)),
    };
    let holder = match (spot.side, spot.along) {
        (TipSide::Above | TipSide::Below, Along::Middle(at)) => holder.left(raw(at - x)).w(raw(0.0)).justify_center(),
        (TipSide::Above | TipSide::Below, Along::Start(at)) => holder.left(raw(at - x)),
        (TipSide::Above | TipSide::Below, Along::End(at)) => holder.right(raw(x - at)),
        (_, Along::Middle(at)) => holder.top(raw(at - y)).h(raw(0.0)).items_center(),
        (_, Along::Start(at)) => holder.top(raw(at - y)),
        (_, Along::End(at)) => holder.bottom(raw(y - at)),
    };
    div().child(holder.child(div().flex_none().child(card)))
}

// motion

/// The motion of the chrome, named once. Three durations carry all of it, so that what moves feels moved by one hand:
/// `FAST` answers a pointer (a fill that fades in, a menu that comes up), `BASE` is what grows or slides by itself (the
/// rail's plate, a card that arrives), `SLOW` is what the eye follows (a toast that leaves, the flash of a bell). The tab list
/// and what moves with its edge have a move of their own (`MOTION`, `list_way`). What
/// comes in eases out (quick, then settling) and what goes away eases in (slow, then quickening), so that it is seen to go.
/// Everything that starts an animation asks `moves()` first: for someone who asked for less motion, and in a scripted
/// run, nothing animates and the element is the plain one. What only fades asks `fades()`, which stays true for less motion (b3406).
pub struct Motion;

impl Motion {
    /// What answers the pointer or a key: a fill, a menu, a row that is lit (`design::motion::FAST`, 100 ms).
    pub const FAST: Duration = crate::design::motion::FAST;
    /// What grows or slides by itself, short of the tab list's own move (`design::motion::SLOW`, 200 ms): the rail's plate between two agents' cards. The list and what goes with its
    /// edge take `MOTION` (300 ms), which `BASE` was until the list took the time of a spring (`design::motion::SIDEBAR`).
    pub const BASE: Duration = crate::design::motion::SLOW;
    /// What goes away, or flashes, and is looked at while it does (`design::motion::TOAST`, 300 ms).
    pub const SLOW: Duration = crate::design::motion::TOAST.time;
    /// One turn of what goes round and one breath of what pulses: a loop, not a transition, and the only duration that repeats.
    pub const PULSE: Duration = Duration::from_millis(900);
    /// How many times a second what pulses or turns is drawn (`pulse`): the rate of film, 22 steps in a breath of 900 ms. A display that
    /// refreshes 120 times a second is not asked for 120.
    pub const PULSE_FPS: f32 = 24.0;

    /// The frames a second that a loop whose full pace is `full` (`PULSE_FPS`, the shimmer's) is asked for on this machine: all of them on power, half on
    /// the battery, a quarter in Low Power Mode and where the system says it is hot (`pace`). Every loop that never ends asks through this, so no two are at two paces.
    pub fn paced(full: f32) -> f32 {
        pace::paced(full)
    }

    /// `FAST` where motion is wanted, and nothing where it is not. The chrome's own animations ask through `eased`, `arrive` and
    /// `lit`; this is for the next one that is written by hand.
    #[cfg(test)]
    pub fn fast() -> Option<Duration> {
        moves().then_some(Self::FAST)
    }

    /// `BASE` where motion is wanted, and nothing where it is not. The chrome's own animations ask through `eased`, `arrive` and
    /// `lit`; this is for the next one that is written by hand.
    #[cfg(test)]
    pub fn base() -> Option<Duration> {
        moves().then_some(Self::BASE)
    }

    /// `SLOW` where motion is wanted, and nothing where it is not. The chrome's own animations ask through `eased`, `arrive` and
    /// `lit`; this is for the next one that is written by hand.
    #[cfg(test)]
    pub fn slow() -> Option<Duration> {
        moves().then_some(Self::SLOW)
    }

    /// How far along its way something is that comes in, `time` of its time being gone: ease-out (`design::motion::TOAST`), quick and settling.
    pub fn enter(time: f32) -> f32 {
        crate::design::motion::TOAST.curve.at(time)
    }

    /// How far along its way something is that goes away: ease-in, slow at first and quickening, so that it is seen to
    /// leave. What fades is `1 - leave(time)` clear.
    pub fn leave(time: f32) -> f32 {
        let time = time.clamp(0.0, 1.0);
        time * time
    }

    /// How clear something is that comes in over `into`, stays, and goes away over `out`, when `done` of `total` is gone
    /// (a toast, a flash that is left lit for a while). A `total` shorter than the two is all coming and going.
    pub fn clear(done: f32, total: Duration, into: Duration, out: Duration) -> f32 {
        let (total, into, out) = (total.as_secs_f32(), into.as_secs_f32().max(f32::EPSILON), out.as_secs_f32().max(f32::EPSILON));
        let at = done.clamp(0.0, 1.0) * total;
        let coming = Self::enter((at / into).min(1.0));
        let going = 1.0 - Self::leave(1.0 - ((total - at) / out).clamp(0.0, 1.0));
        coming.min(going)
    }
}

pub use crate::design::motion::{Curve, Tempo};

/// Cursor's durations, number for number (`motion.durationMs` of its tokens), so that a move of the chat is named "150 ms outStrong" and
/// has no number of its own. `Motion` above is the chrome's older three, and stays for the rest of the window.
pub struct Dur;

// The table is Cursor's whole, whether or not each of its entries is the time of a move yet.
impl Dur {
    /// What answers at once.
    pub const INSTANT: Duration = crate::design::motion::INSTANT;
    /// What answers a pointer.
    pub const FAST: Duration = crate::design::motion::FAST;
    /// What opens or shuts, and what arrives: the usual move.
    pub const NORMAL: Duration = crate::design::motion::NORMAL;
    /// What is a little more than a gesture. Only a golden picture (the told time of a tool) and the tests read it, so the window as it ships does not carry it.
    #[cfg(any(test, feature = "offscreen"))]
    pub const SLOW: Duration = crate::design::motion::SLOW;
    /// The longest of a move that is followed by the eye: a line that rolls to the next.
    pub const SLOWER: Duration = crate::design::motion::SLOWER;
    /// The to-do drawer, which is the one surface of the table that has a time that is not a token: 250 ms.
    #[cfg(test)]
    pub const DRAWER: Duration = crate::design::motion::DRAWER;
    /// One sweep of the shimmer of a word that says that something is at work (`shimmerCycle`).
    pub const SHIMMER: Duration = crate::design::motion::SHIMMER.time;
    /// The least time that a status of a rolling line stays before the line rolls to the next (`textRollHoldMin`).
    pub const HOLD: Duration = crate::design::motion::HOLD;
    /// How long a button says that it did what it was pressed for (`Copied`) before it is the button again. A dwell, not a move.
    pub const CONFIRM: Duration = crate::design::motion::CONFIRM;
}

/// `n` milliseconds, for a test that sets the time of what it tests: the files of the chat write no number of milliseconds of their own.
#[cfg(test)]
pub(crate) const fn ms(n: u64) -> Duration {
    crate::design::motion::ms(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURVES: [(&str, Curve); 13] = [
        ("linear", Curve::LINEAR),
        ("ease", Curve::EASE),
        ("ease-in", Curve::EASE_IN),
        ("ease-out", Curve::EASE_OUT),
        ("ease-in-out", Curve::EASE_IN_OUT),
        ("inStrong", Curve::IN_STRONG),
        ("outStrong", Curve::OUT_STRONG),
        ("outCubic", Curve::OUT_CUBIC),
        ("outQuint", Curve::OUT_QUINT),
        ("inOutStrong", Curve::IN_OUT_STRONG),
        ("springSmooth", Curve::SPRING_SMOOTH),
        ("springStandard", Curve::SPRING_STANDARD),
        ("materialEmphasized", Curve::MATERIAL_EMPHASIZED),
    ];

    #[test]
    fn the_durations_are_the_numbers_of_cursors_table() {
        use crate::design::motion as dm;
        let ms = |dur: Duration| dur.as_millis();
        assert_eq!(
            [Dur::INSTANT, Dur::FAST, Dur::NORMAL, Dur::SLOW, Dur::SLOWER].map(ms),
            [50, 100, 150, 200, 300],
            "instant, fast, normal, slow, slower"
        );
        assert_eq!((ms(Dur::DRAWER), ms(Dur::SHIMMER), ms(Dur::HOLD)), (250, 1000, 1200));
        assert_eq!(
            [dm::AT_ONCE, dm::TIP_DELAY, dm::CONFIRM].map(ms),
            [0, 500, 1600],
            "extra duration tokens in design::motion"
        );
        for t in [0.0_f32, 0.25, 0.5, 0.75, 1.0] {
            assert_eq!(Curve::LINEAR.at(t), t, "LINEAR is identity at {t}");
        }
        assert_eq!((ms(dm::FOLLOW.time), dm::FOLLOW.curve), (100, Curve::OUT_CUBIC));
        assert_eq!((ms(dm::FOLLOW_LONG.time), dm::FOLLOW_LONG.curve), (120, Curve::OUT_CUBIC));
        assert_eq!(dm::WORD_IN, Tempo::WORD_IN, "the move is the table's, by its module and by Tempo");
        assert_eq!((ms(dm::SHIMMER.time), dm::SHIMMER.curve), (1000, Curve::LINEAR));
        assert_eq!((ms(dm::MENU_IN.time), dm::MENU_IN.curve), (100, Curve::OUT_QUINT));
        assert_eq!((ms(dm::TIP_IN.time), dm::TIP_IN.curve), (100, Curve::LINEAR));
        assert_eq!((ms(dm::DIALOG_IN.time), dm::DIALOG_IN.curve), (28, Curve(0.22, 0.9, 0.35, 1.0)));
        // Mended to the new fact (his A1044a-b, rule 8): the list's time was 200 ms; it is the 300 ms of Rex's spring.
        assert_eq!((ms(dm::SIDEBAR.time), dm::SIDEBAR.curve), (300, Curve::OUT_STRONG));
        assert_eq!((ms(dm::CHROME_IN.time), dm::CHROME_IN.curve), (120, Curve::EASE_OUT), "the window's top buttons come in 120 ms on an ease-out");
        assert_eq!((ms(dm::CHROME_OUT.time), dm::CHROME_OUT.curve), (120, Curve::EASE_IN), "and go in 120 ms on an ease-in");
        assert_eq!((ms(dm::TOAST.time), dm::TOAST.curve), (300, Curve::EASE_OUT));
        assert_eq!((ms(dm::SCROLLBAR_IN.time), dm::SCROLLBAR_IN.curve), (100, Curve::LINEAR));
        assert_eq!((ms(dm::SCROLLBAR_OUT.time), dm::SCROLLBAR_OUT.curve), (800, Curve::LINEAR));
    }

    #[test]
    fn motion_mode_and_virtual_clock_advance_monotonically() {
        assert_eq!(parse_motion_mode(None), MotionMode::Off);
        assert_eq!(parse_motion_mode(Some("")), MotionMode::Off);
        assert_eq!(parse_motion_mode(Some("0")), MotionMode::Off);
        assert_eq!(parse_motion_mode(Some("1")), MotionMode::Wall);
        assert_eq!(parse_motion_mode(Some("true")), MotionMode::Wall);
        assert_eq!(parse_motion_mode(Some("step")), MotionMode::Step);

        let before = clock_ms();
        let after_25 = advance_clock(Duration::from_millis(25));
        let after_100 = advance_clock(Duration::from_millis(75));
        assert_eq!(after_25, before + 25);
        assert_eq!(after_100, before + 100);
        assert_eq!(clock_ms(), before + 100);
    }

    #[test]
    fn every_curve_starts_at_nothing_ends_at_all_of_it_and_only_goes_forward() {
        for (name, curve) in CURVES {
            assert_eq!(curve.at(0.0), 0.0, "{name} starts at nothing, exactly");
            assert_eq!(curve.at(1.0), 1.0, "{name} ends at all of it, exactly");
            assert_eq!(curve.at(-3.0), 0.0, "{name}: before the start is the start");
            assert_eq!(curve.at(7.0), 1.0, "{name}: after the end is the end");
            let steps: Vec<f32> = (0..=200).map(|step| curve.at(step as f32 / 200.0)).collect();
            assert!(steps.windows(2).all(|pair| pair[1] >= pair[0] - 1e-5), "{name} never goes back: {steps:?}");
            assert!(steps.iter().all(|value| (0.0..=1.0).contains(value)), "{name} stays between its two ends");
        }
    }

    #[test]
    fn the_curves_are_the_shapes_their_names_say() {
        // What eases out has done most of its way early; what eases in has done little of it; in-out is even about the middle.
        for curve in [Curve::OUT_STRONG, Curve::OUT_CUBIC, Curve::OUT_QUINT, Curve::SPRING_SMOOTH] {
            assert!(curve.at(0.25) > 0.5, "{curve:?} has done most of its way by a quarter of its time");
        }
        assert!(Curve::IN_STRONG.at(0.25) < 0.1, "easing in is slow at first");
        for curve in [Curve::EASE_IN_OUT, Curve::IN_OUT_STRONG] {
            assert!(curve.at(0.1) < 0.1, "{curve:?} is slow at first");
            assert!(curve.at(0.9) > 0.9, "{curve:?} is nearly done before the end");
        }
        assert!((Curve::EASE_IN_OUT.at(0.5) - 0.5).abs() < 0.01, "ease-in-out is half way at half its time");
        // The reference values of CSS: `ease` at 0.5 is 0.8024.
        assert!((Curve::EASE.at(0.5) - 0.8024).abs() < 1e-3);
        // `easing` is `at`, for the animations that GPUI runs.
        let easing = Curve::OUT_STRONG.easing();
        assert_eq!((easing(0.0), easing(1.0), easing(0.3)), (0.0, 1.0, Curve::OUT_STRONG.at(0.3)));
    }

    #[test]
    fn a_thing_that_goes_back_takes_the_same_curve_the_other_way() {
        for (name, curve) in CURVES {
            assert_eq!((curve.back(0.0), curve.back(1.0)), (1.0, 0.0), "{name} shuts from all of it to nothing");
            assert!((curve.at(0.3) + curve.back(0.3) - 1.0).abs() < 1e-6, "{name}: the two ways are the two halves of one");
        }
    }

    #[test]
    fn each_move_of_the_chat_is_a_time_and_a_curve_of_the_table() {
        // The numbers of the CSV of Cursor's motion, surface by surface.
        assert_eq!((Tempo::DRAWER.time, Tempo::DRAWER.curve), (Dur::DRAWER, Curve::EASE_IN_OUT), "the to-do bar: 250 ms ease-in-out");
        assert_eq!((crate::design::motion::SHIMMER.time, crate::design::motion::SHIMMER.curve), (Dur::SHIMMER, Curve::LINEAR), "the shimmer: 1000 ms linear");
        assert!(Dur::HOLD > Tempo::ROLL.time, "a status is held for longer than the roll that brings it takes");
    }

    #[test]
    fn shimmer_phase_sweeps_linearly_for_900ms_and_rests_for_100ms_over_1000ms_period() {
        assert_eq!(Dur::SHIMMER, ms(1000));
        assert!((SHIMMER_SPREAD - 0.4).abs() < 1e-6, "half-width 0.4 gives a 0.8 band");
        assert!((shimmer_phase(ms(0)) - 0.0).abs() < 1e-6);
        assert!((shimmer_phase(ms(225)) - 0.25).abs() < 1e-5);
        assert!((shimmer_phase(ms(450)) - 0.5).abs() < 1e-5);
        assert!((shimmer_phase(ms(675)) - 0.75).abs() < 1e-5);
        assert!((shimmer_phase(ms(900)) - 1.0).abs() < 1e-6, "sweep reaches 1.0 at 900 ms (0.9 of period)");
        assert_eq!(shimmer_phase(ms(950)), 1.0, "rests at 1.0 during the 0.9..1.0 tail");
        assert_eq!(shimmer_phase(ms(999)), 1.0, "still resting at 999 ms");
        assert!((shimmer_phase(ms(1000)) - 0.0).abs() < 1e-6, "wraps at 1000 ms period");
        assert!((shimmer_phase(ms(1450)) - 0.5).abs() < 1e-5, "periodic in subsequent cycles");
    }

    // The test that stood here pinned the frames of the dotted loader (eight 3x3 masks, a step each 175 ms). The loader is gone: the mark that tells work is the sign of three dots
    // (`work_motion`), whose levels are read there, as a sequence. A pin of the look of a picture that a deliberate change took away is deleted and not mended.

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
    fn the_two_looks_draw_in_the_text_colour_and_in_the_agents_own_and_a_colour_that_a_person_chose_is_a_filled_disc() {
        let theme = Theme::from_scheme(crate::theme::schemes::default_for(crate::theme::Appearance::Dark));
        let coral = 0xE8765A;
        let plain = painted(AgentIcons::Plain, MarkInk::Solid(coral), theme).on;
        assert_eq!(plain, theme.text, "plain is one colour, the text's");
        // Where the agent's own colour is seen against the tile it is drawn as it is, on the SAME quiet plate that plain has (with a touch of the colour in it).
        let colour = painted(AgentIcons::Colour, MarkInk::Solid(coral), theme);
        let own: gpui_kit::Hsla = gpui_kit::rgb(coral).into();
        assert_eq!(colour.on.to_rgb(), own.to_rgb(), "colour keeps the original's colour where it reads");
        assert!(!colour.shaded, "colour is no filled disc: the original is on a quiet plate");
        // A colour that is chosen for a pane is a filled disc, white or dark on it, whichever look is set; one that was not follows the setting.
        assert_eq!(Tint::from(coral), Tint { rgb: coral, chosen: false });
        let chosen = painted_chosen(MarkInk::Solid(coral), theme, true);
        assert_eq!((chosen.plate.to_rgb(), chosen.on, chosen.shaded), (own.to_rgb(), on_tint(own), true), "a chosen colour is a filled disc");
        assert_eq!(painted_chosen(MarkInk::Solid(coral), theme, false), Painted::muted(theme), "and where the colour is not to show it is the muted tile like the rest");
        let face = Face::Initials("A".to_string());
        for icons in [AgentIcons::Plain, AgentIcons::Colour] {
            set_agent_icons(icons);
            let place = Place::square(20.0);
            assert_eq!(card_painted(place, Tint { rgb: coral, chosen: true }, &face, true, theme), chosen, "{icons:?}: what a person chose is that disc");
            assert_ne!(card_painted(place, Tint::from(coral), &face, true, theme).plate.to_rgb(), own.to_rgb(), "{icons:?}: what nobody chose is never the filled disc");
        }
        set_agent_icons(AgentIcons::Plain);
    }

    #[test]
    fn neither_look_has_a_card_and_only_the_stack_gives_a_mark_a_rim() {
        for theme in [Theme::from_scheme(crate::theme::schemes::default_for(crate::theme::Appearance::Dark)), Theme::from_scheme(crate::theme::schemes::default_for(crate::theme::Appearance::Light))] {
            for look in [AgentIcons::Plain, AgentIcons::Colour] {
                for ink in [MarkInk::Solid(0xD77757), MarkInk::Gradient(&[0xB6B1FA, 0x7089F7, 0x3731F5]), MarkInk::Mono] {
                    assert_eq!(painted(look, ink, theme).card, None, "{look:?} {ink:?}");
                    assert_eq!(painted_in(look, ink, theme, false).card, None, "{look:?} {ink:?} with no colour");
                }
            }
        }
    }

    #[test]
    fn a_quiet_tile_is_solid_apart_from_the_card_and_what_is_drawn_on_it_is_read_on_every_look() {
        use crate::mark::TINTS;
        use crate::theme::{Theme, contrast, schemes};
        let mut themes = Vec::new();
        for scheme in schemes::all() {
            themes.push((scheme.name, Theme::from_scheme(scheme)));
            themes.push((scheme.name, Theme::from_scheme(scheme).glassy()));
        }
        for (name, theme) in themes {
            let tile = quiet_tile(theme);
            assert_eq!(tile.a, 1.0, "{name}: discs lie over one another, so a tile is not see-through");
            let card = gpui_kit::Hsla { a: 1.0, ..theme.card };
            assert!(contrast(tile, card) >= 1.08, "{name}: the tile is seen on the card ({})", contrast(tile, card));
            // Solarized sets its own text at about 5 to 1 on its ground: as readable as that scheme's words are.
            assert!(contrast(theme.text, tile) >= 4.5, "{name}: plain letters on the tile ({})", contrast(theme.text, tile));
            for (colour, rgb) in TINTS {
                let ink = painted(AgentIcons::Colour, MarkInk::Solid(rgb), theme).on;
                assert!(contrast(ink, tile) >= 3.0, "{name}: {colour} on the tile ({})", contrast(ink, tile));
            }
        }
        // The light theme is what amber and lime are moved for: darker than they are, and still theirs in kind (not grey).
        let light = Theme::from_scheme(schemes::default_for(crate::theme::Appearance::Light));
        let amber: gpui_kit::Hsla = gpui_kit::rgb(0xE0A030).into();
        let ink = painted(AgentIcons::Colour, MarkInk::Solid(0xE0A030), light).on;
        assert!(crate::theme::luminance(ink) < crate::theme::luminance(amber));
        assert!(ink.to_rgb().r > ink.to_rgb().b, "still warm");
    }

    #[test]
    fn the_look_of_the_agent_icons_is_kept_for_every_window_to_draw_by() {
        for icons in [AgentIcons::Colour, AgentIcons::Plain] {
            set_agent_icons(icons);
            assert_eq!(agent_icons(), icons);
        }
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
    fn a_tooltip_shows_500_ms_after_the_pointer_came_and_a_title_that_was_cut_350() {
        assert_eq!(TIP_DELAY, Duration::from_millis(500));
        assert_eq!(TIP_DELAY_CUT, Duration::from_millis(350));
        // GPUI waits nothing for an element that hangs its tooltip on itself (`tip_arrives`): the card holds the whole of it.
        assert_eq!(tip_delay(false, true, false), TIP_DELAY);
        assert_eq!(tip_delay(true, true, false), TIP_DELAY_CUT);
        // Where nothing moves (a script, someone who asked for less) it is there when it is built.
        assert_eq!((tip_delay(false, false, false), tip_delay(true, false, false)), (Duration::ZERO, Duration::ZERO));
    }

    /// Where the pointer rests, and a place a little way from it (a hand that moves is never at the same point twice).
    const HERE: Pointer = (120.0, 40.0);
    const THERE: Pointer = (121.5, 40.0);

    #[test]
    fn a_control_that_nobody_used_says_what_it_is_to_a_pointer_that_rests_on_it() {
        let mut gate = TipGate::default();
        let built = gate.admit(HERE);
        assert!(gate.speaks(built));
        // And as often as the pointer rests: nothing was used, so nothing is kept.
        let again = gate.admit(THERE);
        assert!(gate.speaks(again) && gate.speaks(built));
    }

    #[test]
    fn a_tooltip_that_was_on_its_way_when_the_control_was_pressed_says_nothing_and_one_for_a_pointer_that_moved_does() {
        let mut gate = TipGate::default();
        // The pointer came, a press on the control opens a list, GPUI builds the tooltip half a second after the pointer came: for the
        // place where the press was.
        gate.pressed(HERE);
        let on_its_way = gate.admit(HERE);
        assert!(!gate.speaks(on_its_way), "a tooltip for a pointer that has not moved since the press");
        // The pointer moves and rests: that is a tooltip as ever, and it does not wake the other.
        let rested = gate.admit(THERE);
        assert!(gate.speaks(rested), "a tooltip for a pointer that has moved since the press");
        assert!(!gate.speaks(on_its_way), "the first stays as it was built");
        // The press is forgotten once the pointer has moved: back at the first place, a tooltip is the control's.
        let back = gate.admit(HERE);
        assert!(gate.speaks(back));
    }

    #[test]
    fn a_tooltip_built_while_the_list_is_open_says_nothing_not_even_when_the_list_has_closed() {
        let mut gate = TipGate::default();
        gate.pressed(HERE);
        gate.opened();
        // The pointer goes off the control and comes back while the list stays open: GPUI builds a tooltip for it.
        let beside_the_list = gate.admit(THERE);
        assert!(!gate.speaks(beside_the_list), "no tooltip beside an open list");
        // The list closes, the pointer on the control where it is: what GPUI kept is not the control's to say.
        gate.closed(THERE);
        assert!(!gate.speaks(beside_the_list), "it does not come back at the moment the list closes");
        // A tooltip for the place where the pointer rests as the list closed is the same: it was on its way.
        let on_its_way = gate.admit(THERE);
        assert!(!gate.speaks(on_its_way));
        // The pointer moves and rests again: now the control says what it is.
        let rested = gate.admit(HERE);
        assert!(gate.speaks(rested), "after the pointer moved and rested");
        assert!(!gate.speaks(beside_the_list), "and the one that was built beside the list stays quiet until GPUI lets go of it");
    }

    #[test]
    fn a_tooltip_that_was_up_when_the_list_opened_is_over_for_good() {
        let mut gate = TipGate::default();
        let up = gate.admit(HERE);
        assert!(gate.speaks(up));
        // Something other than a press on the control opens the list (a key): the tooltip that is up goes.
        gate.opened();
        assert!(!gate.speaks(up), "not while the list is open");
        gate.closed(HERE);
        assert!(!gate.speaks(up), "and not when it has closed: it is the tooltip of a visit that the list ended");
        gate.opened();
        gate.closed(THERE);
        assert!(!gate.speaks(up), "however often the list opens and closes");
    }

    #[test]
    fn a_control_that_keeps_whether_its_list_is_open_tells_the_gate_by_what_it_sees_each_time_it_is_drawn() {
        let mut gate = TipGate::default();
        gate.seen_open(false, HERE);
        let before = gate.admit(HERE);
        assert!(gate.speaks(before), "a list that was never open leaves the gate as it was");
        gate.seen_open(true, HERE);
        let open = gate.admit(THERE);
        assert!(!gate.speaks(before) && !gate.speaks(open), "the list opened, and both are over");
        // Drawn again and again with the list open: it was opened once.
        gate.seen_open(true, THERE);
        gate.seen_open(true, THERE);
        let still_open = gate.admit(THERE);
        assert!(!gate.speaks(still_open));
        // It shuts with the pointer at THERE: a tooltip for that place is on its way, one for another place is the control's.
        gate.seen_open(false, THERE);
        let on_its_way = gate.admit(THERE);
        assert!(!gate.speaks(on_its_way) && !gate.speaks(open));
        let rested = gate.admit(HERE);
        assert!(gate.speaks(rested), "after the pointer has moved and rested again");
    }

    #[test]
    fn what_names_a_control_is_one_short_line_and_what_was_cut_from_a_title_is_all_of_it() {
        let long = "Open the settings window of this project and its folders";
        let said = tip_words(long, TIP_LINE_CHARS);
        assert!(said.chars().count() <= TIP_LINE_CHARS && said.ends_with('\u{2026}'), "{said}");
        assert_eq!(tip_words("Close the tab", TIP_LINE_CHARS), "Close the tab");
        assert_eq!(tip_words(long, TIP_CHARS), long);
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

    /// Mended to the new fact (his A1044a-b, rule 8): the list's move was slow at both ends and the same from either (`settle_in_out`, 200 ms); it is ONE move for the list and everything at
    /// its edge now, quick at first and settling, 300 ms, the table's own curve (`design::motion::SIDEBAR`).
    #[test]
    fn the_list_moves_on_the_one_curve_of_the_table_quick_at_first_and_settling_for_300_ms() {
        assert_eq!(list_way(0.0), 0.0);
        assert_eq!(list_way(1.0), 1.0);
        // Outside its time it is at an end.
        assert_eq!(list_way(-3.0), 0.0);
        assert_eq!(list_way(7.0), 1.0);
        let mut last = 0.0;
        for step in 0..=100 {
            let time = step as f32 / 100.0;
            let way = list_way(time);
            assert!(way >= last, "{time}: {way} after {last}");
            assert_eq!(way, crate::design::motion::SIDEBAR.curve.at(time), "the table's curve at {time}");
            last = way;
        }
        // Quick at first: more than a third of the way in the first tenth of the time, and most of it by the half.
        assert!(list_way(0.1) > 0.33, "{}", list_way(0.1));
        assert!(list_way(0.5) > 0.85, "{}", list_way(0.5));
        assert_eq!(MOTION, Duration::from_millis(300), "and the time is the table's");
    }

    #[test]
    fn what_grows_takes_longer_than_what_only_fades_and_neither_is_slow() {
        assert!(MOTION > FADE);
        // Mended to the new fact (his A1044a-b, rule 8): the list's spring in Rex settles in 0.3 s, so the list takes 300 ms and no more.
        assert!(MOTION <= Duration::from_millis(300), "Rex's list takes three tenths of a second at most");
        assert!(FADE >= Duration::from_millis(100));
        assert_eq!(ARRIVAL, crate::design::motion::NORMAL);
    }

    /// What kind of element `eased` made, which is all there is to see of it without a window.
    fn made(on: bool) -> (bool, bool) {
        let mut element = eased(on, div(), "a-test", FADE, |element: Div, done| element.opacity(done));
        (element.downcast_mut::<Div>().is_some(), element.downcast_mut::<Eased<Div>>().is_some())
    }

    #[test]
    fn where_motion_is_not_wanted_the_element_is_the_plain_one() {
        // Off: the very div that was given, with no animation round it. On: the animation, and not the plain div.
        assert_eq!(made(false), (true, false));
        assert_eq!(made(true), (false, true));
    }

    #[test]
    fn the_words_of_a_tooltip_are_on_one_line_and_short_ones_stay_as_they_are() {
        assert_eq!(tip_words("Close the tab", 420), "Close the tab");
        assert_eq!(tip_words("  fix\tthe \n\n bug  ", 420), "fix the bug");
        assert_eq!(tip_words("", 420), "");
        assert_eq!(tip_words(" \n\t ", 420), "");
        // What is not for the eye is gone: a control character, and a mark that makes text run backwards.
        assert_eq!(tip_words("fix \u{1b}]0;x\u{7} the \u{202e}build\u{200f}", 420), "fix ]0;x the build");
        // A title of a session is 90 characters at most, with or without spaces: it is never cut.
        let title = "Refactor the parser so it keeps going after an error and then reports every problem together";
        assert_eq!(tip_words(title, TIP_CHARS), title);
        let word = "Supercalifragilisticexpialidocious_".repeat(3);
        assert_eq!(tip_words(&word, TIP_CHARS), word);
    }

    #[test]
    fn what_is_too_long_for_a_tooltip_is_cut_at_a_word_and_ends_in_an_ellipsis() {
        let said = "word ".repeat(200);
        let cut = tip_words(&said, 100);
        assert!(cut.chars().count() <= 100, "{}", cut.chars().count());
        assert!(cut.ends_with("word\u{2026}"), "a word is not cut in two: {cut:?}");
        // A word that there is none of in the last fifth is not looked for: it is cut at the limit.
        let long = format!("go {}", "x".repeat(500));
        let cut = tip_words(&long, 50);
        assert_eq!(cut.chars().count(), 50);
        assert!(cut.starts_with("go xxx") && cut.ends_with('\u{2026}'), "{cut:?}");
        // One word with no end (an address) is cut at the limit, and its last character is the ellipsis.
        let cut = tip_words(&"a".repeat(1000), 60);
        assert_eq!(cut, format!("{}\u{2026}", "a".repeat(59)));
        // Exactly the limit stays whole; one more is cut.
        assert_eq!(tip_words(&"b".repeat(60), 60), "b".repeat(60));
        assert_eq!(tip_words(&"b".repeat(61), 60).chars().count(), 60);
        // Letters of more bytes are counted as letters, and are never cut in the middle.
        let russian = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} ".repeat(100);
        let cut = tip_words(&russian, 40);
        assert!(cut.chars().count() <= 40 && cut.ends_with("\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}\u{2026}"), "{cut:?}");
        // Punctuation that was left at the cut does not stand in front of the ellipsis.
        assert_eq!(tip_words("alpha, beta, gamma, delta", 13), "alpha, beta\u{2026}");
    }

    #[test]
    fn a_tooltip_leaves_both_margins_even_in_a_narrow_window() {
        assert_eq!(tip_most(1280.0), 280.0);
        assert_eq!(tip_most(296.0), 280.0);
        assert_eq!(tip_most(100.0), 84.0);
        assert_eq!(tip_most(10.0), 0.0);
        assert_eq!(TIP_LINES, 2);
    }

    #[test]
    fn measured_tips_clear_the_header_and_every_window_edge() {
        for x in [-300.0, 0.0, 200.0, 900.0] {
            for y in [-100.0, 12.0, 150.0, 600.0] {
                let [left, top, w, h] = bounded_tip([x, y, 280.0, 46.0], (640.0, 400.0), 52.0, 8.0).unwrap();
                assert!(left >= 8.0 && left + w <= 632.0);
                assert!(top >= 52.0 && top + h <= 392.0);
            }
        }
        assert!(bounded_tip([0.0, 0.0, 80.0, 46.0], (100.0, 100.0), 52.0, 8.0).is_none());
    }

    #[test]
    fn a_tooltip_wraps_when_a_line_of_it_is_wider_than_the_room_it_has() {
        let room = 320.0 - TIP_AROUND;
        // A few words fit as they are, with or without a key.
        assert!(!tip_wraps(120.0, 0.0, 0.0, 320.0));
        assert!(!tip_wraps(120.0, 200.0, TIP_KEY, 320.0));
        // The label, the label with its key, or the hint is wider than the room.
        assert!(tip_wraps(room + 1.0, 0.0, 0.0, 320.0));
        assert!(tip_wraps(room - 10.0, 0.0, TIP_KEY, 320.0));
        assert!(tip_wraps(100.0, room + 1.0, 0.0, 320.0));
        assert!(!tip_wraps(room, room, 0.0, 320.0));
    }

    /// What a tooltip says of an element that shows no words, or none that it says.
    fn said(label: &str, hint: Option<&str>) -> (String, Option<String>) {
        tip_said(label, hint, false, None).expect("a tooltip with a label has something to say")
    }

    #[test]
    fn a_tooltip_has_no_second_line_that_says_the_first_again() {
        // A tab whose title is the name of its folder: the folder is the hint.
        assert_eq!(said("tmp", Some("tmp")), ("tmp".to_string(), None));
        // Said again with other white space between the same words: still the same line.
        assert_eq!(said("tmp", Some("  tmp \n")), ("tmp".to_string(), None));
        assert_eq!(said(" fork  here ", Some("fork here")), ("fork here".to_string(), None));
        // A different line stays, and so does one that only begins like the label.
        let line = "Branch a new thread seeded up to this turn";
        assert_eq!(said("Fork from here", Some(line)), ("Fork from here".to_string(), Some(line.to_string())));
        assert_eq!(said("tmp", Some("tmp/src")), ("tmp".to_string(), Some("tmp/src".to_string())));
        // No line, or a line with nothing in it, is none.
        assert_eq!(said("Close the tab", None), ("Close the tab".to_string(), None));
        assert_eq!(said("Close the tab", Some(" \t")), ("Close the tab".to_string(), None));
        // Both are cut as the words of a tooltip are: a long one is the same cut twice.
        let long = "word ".repeat(200);
        assert_eq!(said(&long, Some(&long)).1, None);
    }

    #[test]
    fn a_tooltip_does_not_say_again_the_words_its_element_shows() {
        let shown = Some("All tabs");
        // The label is what the element shows: the line under it is what there is to say.
        assert_eq!(tip_said("All tabs", Some("Go to a tab by its name"), false, shown), Some(("Go to a tab by its name".to_string(), None)));
        // The same words with other white space between them, and the element's own are cut as the tooltip's are.
        assert_eq!(tip_said(" All  tabs ", Some("Go to a tab"), false, Some("All tabs\n")), Some(("Go to a tab".to_string(), None)));
        // The line under it is what the element shows: the label stays alone.
        assert_eq!(tip_said("Branch", Some("main"), false, Some("main")), Some(("Branch".to_string(), None)));
        // Nothing is left: no card.
        assert_eq!(tip_said("All tabs", None, false, shown), None);
        assert_eq!(tip_said("All tabs", Some("All tabs"), false, shown), None);
        assert_eq!(tip_said("", None, false, None), None);
        // Words that only begin like what is shown are another thing to say.
        assert_eq!(tip_said("All tabs open", None, false, shown), Some(("All tabs open".to_string(), None)));
        // An element that shows nothing it says, or says nothing, is as it was.
        assert_eq!(tip_said("All tabs", Some("Go to a tab"), false, Some("12")), Some(("All tabs".to_string(), Some("Go to a tab".to_string()))));
        assert_eq!(tip_said("All tabs", None, false, None), Some(("All tabs".to_string(), None)));
    }

    #[test]
    fn a_title_that_was_cut_short_is_said_whole_even_though_its_element_shows_it() {
        // The element holds the whole title and shows the start of it: the card is what was cut off, and it stays.
        let title = "Refactor the parser so it keeps going when a line is not valid";
        assert_eq!(tip_said(title, Some("Claude Code"), true, Some(title)), Some((title.to_string(), Some("Claude Code".to_string()))));
        // What is under it is still left out when the element shows that.
        assert_eq!(tip_said(title, Some("Claude Code"), true, Some("Claude Code")), Some((title.to_string(), None)));
    }

    #[test]
    fn a_tooltip_stands_where_its_element_has_no_neighbours_to_cover() {
        let window = (1800.0, 1055.0);
        let spot = |on: (f32, f32, f32, f32)| tip_spot(on, window, 12.0, 320.0, 96.0);
        let at = |side, line, along| Spot { side, line, along };
        // In the bar at the top, and in the header under it: below the element, centred on it, and not over the tabs.
        assert_eq!(spot((1000.0, 8.0, 24.0, 24.0)), at(TipSide::Below, 44.0, Along::Middle(1012.0)));
        assert_eq!(spot((900.0, 60.0, 24.0, 24.0)), at(TipSide::Below, 96.0, Along::Middle(912.0)));
        // In a panel at the left or at the right, whose rows are above and below the element: beside it, toward the panes, centred
        // on its height.
        assert_eq!(spot((20.0, 300.0, 24.0, 24.0)), at(TipSide::Right, 56.0, Along::Middle(312.0)));
        assert_eq!(spot((1700.0, 300.0, 24.0, 24.0)), at(TipSide::Left, 1688.0, Along::Middle(312.0)));
        // Anywhere else: above it.
        assert_eq!(spot((900.0, 500.0, 24.0, 24.0)), at(TipSide::Above, 488.0, Along::Middle(912.0)));
        // Where a card as wide as the widest there is would run out of the window, it lines up with the edge of the element that
        // is nearest the window's edge (and a card never nearer than 8 points to it).
        assert_eq!(spot((4.0, 8.0, 24.0, 24.0)).along, Along::Start(4.0));
        assert_eq!(spot((1770.0, 8.0, 24.0, 24.0)).along, Along::End(1794.0));
        assert_eq!(spot((170.0, 8.0, 24.0, 24.0)).along, Along::Middle(182.0));
    }

    #[test]
    fn a_tooltip_beside_an_element_near_the_foot_or_the_top_of_the_window_lines_up_with_the_elements_edge() {
        // His shot01 (A899a): the update mark at the foot of the tab column has a card of several rows, and the card is taller than the mark is from the window's foot: centred on the mark, the
        // foot of the card ran out of the window. A card grows away from the window's edge: up from the bottom edge of an element near the foot, down from the top edge of one near the top.
        let window = (1800.0, 700.0);
        let spot = |on: (f32, f32, f32, f32)| tip_spot(on, window, 12.0, 320.0, 96.0);
        let at = |side, line, along| Spot { side, line, along };
        // 20 points from the foot of the window, in a panel at the left and in one at the right.
        assert_eq!(spot((20.0, 656.0, 24.0, 24.0)), at(TipSide::Right, 56.0, Along::End(680.0)));
        assert_eq!(spot((1700.0, 656.0, 24.0, 24.0)), at(TipSide::Left, 1688.0, Along::End(680.0)));
        // Just under the bar's zone, which is as near the top as an element beside a panel's rows gets.
        assert_eq!(spot((20.0, 100.0, 24.0, 24.0)), at(TipSide::Right, 56.0, Along::Start(100.0)));
        // In the middle there is room for the tallest card above and below the element: it stays centred on it.
        assert_eq!(spot((20.0, 340.0, 24.0, 24.0)), at(TipSide::Right, 56.0, Along::Middle(352.0)));
        // The line is `TIP_ROOM` from the window's foot, measured to the element's middle: an element whose middle has that room is centred, and one a point nearer is not.
        assert!(matches!(spot((20.0, 700.0 - TIP_ROOM - 12.0, 24.0, 24.0)).along, Along::Middle(_)));
        assert!(matches!(spot((20.0, 700.0 - TIP_ROOM - 11.0, 24.0, 24.0)).along, Along::End(_)));
    }

    #[test]
    fn a_tooltip_stands_at_the_side_that_its_element_asked_for_where_the_card_fits_there_and_nowhere_when_it_does_not() {
        // A row in the middle of the Thread asks for its right (`Anchor::beside`): the card is `gap` from the row's edge, centred on its height, where it fits with the margin that a card
        // keeps from the window's edge.
        let window = (1100.0, 800.0);
        let row = (200.0, 400.0, 500.0, 28.0);
        let at = |side, line, along| Some(Spot { side, line, along });
        assert_eq!(tip_spot_at(TipSide::Right, row, window, 8.0, 300.0, 96.0), at(TipSide::Right, 708.0, Along::Middle(414.0)));
        // It fits to the last point and not one more.
        assert!(tip_spot_at(TipSide::Right, row, window, 8.0, 1100.0 - 708.0 - TIP_MARGIN, 96.0).is_some());
        assert!(tip_spot_at(TipSide::Right, row, window, 8.0, 1100.0 - 708.0 - TIP_MARGIN + 1.0, 96.0).is_none(), "a card that would run out of the window is not put there");
        // At the left of the element where it asked for that, by the same rule.
        assert_eq!(tip_spot_at(TipSide::Left, row, window, 8.0, 150.0, 96.0), at(TipSide::Left, 192.0, Along::Middle(414.0)));
        assert!(tip_spot_at(TipSide::Left, row, window, 8.0, 200.0, 96.0).is_none());
        // Over the element it asked for, centred on it (the footer's time in an answer asks for it, as Cursor's card stands), and against its near edge where a card so wide would run out of
        // the window; not in the bar at the top, where every card is below its element; and a card below an element is `tip_spot`'s.
        assert_eq!(tip_spot_at(TipSide::Above, row, window, 8.0, 100.0, 96.0), at(TipSide::Above, 392.0, Along::Middle(450.0)));
        assert_eq!(tip_spot_at(TipSide::Above, (4.0, 400.0, 24.0, 20.0), window, 8.0, 300.0, 96.0), at(TipSide::Above, 392.0, Along::Start(4.0)));
        assert!(tip_spot_at(TipSide::Above, (200.0, 40.0, 500.0, 28.0), window, 8.0, 100.0, 96.0).is_none());
        assert!(tip_spot_at(TipSide::Below, row, window, 8.0, 100.0, 96.0).is_none());
        // Near the foot of the window it lines up with the row's bottom edge, as every card beside an element does.
        let low = (200.0, 760.0, 500.0, 28.0);
        assert_eq!(tip_spot_at(TipSide::Right, low, window, 8.0, 300.0, 96.0), at(TipSide::Right, 708.0, Along::End(788.0)));
    }

    /// The tooltip in GPUI's test context, laid out as the window lays one out: as a root that is given no width to go by.
    #[cfg(feature = "offscreen")]
    mod laid_out {
        use super::*;
        use gpui_kit::{AvailableSpace, Context, Render, TestAppContext, point};

        /// What the window holds while a tooltip is drawn on its own. A window draws its own root view again and again, at the
        /// size of the window, and what it draws would be written over what the tooltip was measured at.
        struct Blank;
        impl Render for Blank {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
            }
        }

        /// The controls that were drawn are known by one table for the whole process: the tests that read it take turns.
        static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

        /// How wide and how high a tooltip is that says `label`, a line `hint` under it, and has the key `key`: the box, laid out
        /// as the window lays out a tooltip (a root that is asked what the least it needs is).
        fn size_of(cx: &mut TestAppContext, label: &str, hint: Option<&str>, key: Option<&str>) -> (f32, f32) {
            let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            cx.update(gpui_kit::init);
            let theme = Theme::new(crate::theme::Appearance::Dark);
            let tip = Tip {
                label: label.to_string().into(),
                hint: hint.map(|hint| hint.to_string().into()),
                key: key.map(|key| key.to_string().into()),
                more: Vec::new(),
                dim: Vec::new(),
                theme,
                cut: true,
                whole: true,
                started: now(),
                held: Duration::ZERO,
                in_sight: false,
                beside: None,
                shown: None,
                gate: None,
                follows: false,
                voyage: Rc::default(),
                picture: None,
                after_press: None,
            };
            let (_, cx) = cx.add_window_view(|_, _| Blank);
            let view = cx.new(|_| tip);
            // A test that sweeps the table takes what was drawn away: it is drawn again until it is there.
            for _ in 0..8 {
                crate::probe::forget_named("tooltip");
                cx.draw(point(px(0.0), px(0.0)), AvailableSpace::min_size(), |_, _| view.clone().into_any_element());
                if let Some(line) = crate::probe::all().lines().find_map(|line| line.strip_prefix("tooltip: ")) {
                    let at: Vec<f32> = line.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                    return (at[2], at[3]);
                }
            }
            panic!("the tooltip of {label:?} was not drawn");
        }

        /// A measure that is what was counted: the table has whole points.
        fn is(got: f32, want: f32) -> bool {
            (got - want).abs() <= 1.5
        }

        /// The padding is 6 over and under, a line of the label is 17 and a line of the hint 14 with 3 between: a tooltip is as
        /// high as the lines it has, wherever the layout asks how wide it would be. build168 s8 mended these numbers to the new fact: the
        /// room over and under was 7 and is `HALF` of the table, 6, and the line under the rows was 16 (in 11.5) and is 14 (in 11).
        const ONE: f32 = 6.0 + 17.0 + 6.0;

        #[gpui_kit::test]
        fn a_tooltip_that_fits_on_a_line_is_as_high_as_its_lines_and_not_as_its_words(cx: &mut TestAppContext) {
            let (_, label) = size_of(cx, "Close the tab", None, None);
            assert!(is(label, ONE), "a label of three words is {label} high");
            let (_, both) = size_of(cx, "Fork from here", Some("Branch a new thread"), None);
            assert!(is(both, ONE + 3.0 + 14.0), "a label and a line of five words under it are {both} high");
            // The line that says the label again is not there: a tab named for its folder.
            let (_, again) = size_of(cx, "tmp project", Some("tmp  project"), None);
            assert!(is(again, ONE), "the label said twice is {again} high");
        }

        #[gpui_kit::test]
        fn a_tooltip_with_a_key_that_fits_on_a_line_has_one_line_and_the_key_beside_it(cx: &mut TestAppContext) {
            let (width, high) = size_of(cx, "Close browser window", Some("Back to the panes"), Some("Esc"));
            assert!(is(high, ONE + 3.0 + 14.0), "a label with its key and a line of four words under it are {high} high");
            assert!(width < 320.0, "{width}");
            // The key does not take a line of its own: with none, it is as high.
            let (_, without) = size_of(cx, "Close browser window", Some("Back to the panes"), None);
            assert!(is(high, without), "{high} with the key, {without} without");
        }

        /// Where the card of a tooltip is (left, top, width, height) when it is for an element at `on` and the pointer is in the middle
        /// of that, drawn from the corner GPUI sets a tooltip from (a point down and to the right of the pointer), and how big the
        /// window is.
        fn card_beside(cx: &mut TestAppContext, on: (f32, f32, f32, f32), label: &str) -> ((f32, f32, f32, f32), (f32, f32)) {
            card_beside_saying(cx, on, label, None)
        }

        /// The same for a card that has a line `hint` under its label, which wraps at the card's width up to two lines.
        fn card_beside_saying(cx: &mut TestAppContext, on: (f32, f32, f32, f32), label: &str, hint: Option<&str>) -> ((f32, f32, f32, f32), (f32, f32)) {
            let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            cx.update(gpui_kit::init);
            let (_, cx) = cx.add_window_view(|_, _| Blank);
            let real = cx.update(|window, _| window.viewport_size());
            let (left, top, width, height) = on;
            let corner = point(gpui_kit::px(left + width / 2.0 + 1.0), gpui_kit::px(top + height / 2.0 + 1.0));
            let beside = Beside {
                on: Bounds::new(point(gpui_kit::px(left), gpui_kit::px(top)), gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height))),
                corner,
                prefer: None,
            };
            let tip = Tip {
                label: label.to_string().into(),
                hint: hint.map(|hint| hint.to_string().into()),
                key: None,
                more: Vec::new(),
                dim: Vec::new(),
                theme: Theme::new(crate::theme::Appearance::Dark),
                cut: false,
                whole: false,
                started: now(),
                held: Duration::ZERO,
                in_sight: false,
                beside: Some(beside),
                shown: None,
                gate: None,
                follows: false,
                voyage: Rc::default(),
                picture: None,
                after_press: None,
            };
            let view = cx.new(|_| tip);
            for _ in 0..8 {
                crate::probe::forget_named("tooltip");
                cx.draw(corner, AvailableSpace::min_size(), |_, _| view.clone().into_any_element());
                if let Some(line) = crate::probe::all().lines().find_map(|line| line.strip_prefix("tooltip: ")) {
                    let at: Vec<f32> = line.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                    return ((at[0], at[1], at[2], at[3]), (f32::from(real.width), f32::from(real.height)));
                }
            }
            panic!("the tooltip of {label:?} was not drawn");
        }

        #[gpui_kit::test]
        fn a_tooltip_stands_clear_of_its_anchor_on_the_side_that_has_room(cx: &mut TestAppContext) {
            // Below an element of the bar at the top, centred on it.
            let ((x, y, w, _), (width, _)) = card_beside(cx, (400.0, 8.0, 24.0, 24.0), "Split right");
            assert!(is(y, 8.0 + 24.0 + TIP_BESIDE), "the top of the card is {y}");
            assert!(is(x + w / 2.0, 412.0), "its middle is {}", x + w / 2.0);
            // Above an element in the middle of the window.
            let ((x, y, w, h), _) = card_beside(cx, (width / 2.0, 400.0, 24.0, 24.0), "Split right");
            assert!(is(y + h, 400.0 - TIP_BESIDE), "the foot of the card is {}", y + h);
            assert!(is(x + w / 2.0, width / 2.0 + 12.0), "its middle is {}", x + w / 2.0);
            // Beside an element in a panel at the left: to the right of it, as high as it is in the middle.
            let ((x, y, _, h), _) = card_beside(cx, (20.0, 300.0, 24.0, 24.0), "Split right");
            assert!(is(x, 20.0 + 24.0 + TIP_BESIDE), "the left of the card is {x}");
            assert!(is(y + h / 2.0, 312.0), "its middle is {}", y + h / 2.0);
            // And to the left of one in a panel at the right.
            let ((x, y, w, h), _) = card_beside(cx, (width - 44.0, 300.0, 24.0, 24.0), "Split right");
            assert!(is(x + w, width - 44.0 - TIP_BESIDE), "the right of the card is {}", x + w);
            assert!(is(y + h / 2.0, 312.0), "its middle is {}", y + h / 2.0);
        }

        /// His shot01 (A899a): the card of the update mark at the foot of the tab column is a card of rows and is taller than the mark is from the window's foot; centred on the mark it ran out of the
        /// window and its last rows were cut. Beside an element near the foot of a panel the card is as high as it is, and its foot is the element's.
        #[gpui_kit::test]
        fn a_tooltip_beside_an_element_at_the_foot_of_a_panel_stays_inside_the_window(cx: &mut TestAppContext) {
            // A long hint shares the two-line budget with its title.
            let words = "word ".repeat(60);
            let (_, (_, height)) = card_beside_saying(cx, (20.0, 300.0, 24.0, 24.0), "Update", Some(&words));
            // 20 points from the foot of the window.
            let ((x, y, _, h), _) = card_beside_saying(cx, (20.0, height - 44.0, 24.0, 24.0), "Update", Some(&words));
            assert!(h > ONE, "the hint is present: {h}");
            assert!(y + h <= height + 0.5, "the foot of the card, {}, is inside the window, which is {height} high", y + h);
            assert!(is(y + h, height - 20.0), "and it is the foot of the element: {}", y + h);
            assert!(is(x, 20.0 + 24.0 + TIP_BESIDE), "it is still beside the element: {x}");
        }

        #[gpui_kit::test]
        fn a_tooltip_that_says_only_what_its_element_shows_draws_no_card(cx: &mut TestAppContext) {
            let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            cx.update(gpui_kit::init);
            let (_, cx) = cx.add_window_view(|_, _| Blank);
            for (shown, drawn) in [("All tabs", false), ("12", true)] {
                let tip = Tip {
                    label: "All tabs".into(),
                    hint: None,
                    key: None,
                    more: Vec::new(),
                    dim: Vec::new(),
                    theme: Theme::new(crate::theme::Appearance::Dark),
                    cut: false,
                    whole: false,
                    started: now(),
                    held: Duration::ZERO,
                    in_sight: false,
                    beside: None,
                    shown: Some(shown.to_string().into()),
                    gate: None,
                    follows: false,
                    voyage: Rc::default(),
                    picture: None,
                    after_press: None,
                };
                let view = cx.new(|_| tip);
                let mut seen = false;
                for _ in 0..8 {
                    crate::probe::forget_named("tooltip");
                    cx.draw(point(px(0.0), px(0.0)), AvailableSpace::min_size(), |_, _| view.clone().into_any_element());
                    seen |= crate::probe::all().lines().any(|line| line.starts_with("tooltip: "));
                }
                assert_eq!(seen, drawn, "the tooltip \"All tabs\" of an element that shows {shown:?}");
            }
        }

        #[gpui_kit::test]
        fn a_tooltip_for_an_element_at_the_edge_of_the_window_stays_in_it(cx: &mut TestAppContext) {
            let ((x, _, _, _), (width, _)) = card_beside(cx, (4.0, 8.0, 24.0, 24.0), "Split right");
            assert!(is(x, TIP_MARGIN), "the card keeps its margin even when the element does not: {x}");
            let ((x, _, w, _), _) = card_beside(cx, (width - 28.0, 8.0, 24.0, 24.0), "Split right");
            assert!(is(x + w, width - TIP_MARGIN), "the right of the card is {}", x + w);
            assert!(x + w <= width, "it does not run out of the window");
        }

        #[gpui_kit::test]
        fn a_long_title_and_a_title_with_a_long_hint_share_the_same_line_budget(cx: &mut TestAppContext) {
            let (width, high) = size_of(cx, &"word ".repeat(60), None, None);
            assert!(is(width, TIP_WIDTH), "{width}");
            assert!(is(high, 2.0 * TIP_PAD_Y + TIP_LINES as f32 * 17.0), "{high}");
            let (width, high) = size_of(cx, "Fork from here", Some(&"another word ".repeat(30)), None);
            assert!(is(width, TIP_WIDTH), "{width}");
            assert!(is(high, ONE + TIP_ROW_GAP + TIP_HINT_LINE), "{high}");
        }

        #[gpui_kit::test]
        fn a_child_inside_eased_keeps_its_state_when_the_animation_changes_epoch_or_ends(cx: &mut TestAppContext) {
            #[derive(IntoElement)]
            struct Child(std::rc::Rc<std::cell::Cell<usize>>, bool);
            impl RenderOnce for Child {
                fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
                    let state = window.use_keyed_state("child-inside-eased", cx, |_, _| 7usize);
                    if self.1 {
                        state.update(cx, |val, _| *val = 42);
                    }
                    self.0.set(*state.read(cx));
                    div()
                }
            }
            struct Host {
                on: bool,
                epoch: usize,
                bump: bool,
                seen: std::rc::Rc<std::cell::Cell<usize>>,
            }
            impl Render for Host {
                fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                    eased(
                        self.on,
                        div().id("inner").child(Child(self.seen.clone(), self.bump)),
                        ("ring", self.epoch),
                        FADE,
                        |el, done| el.opacity(done),
                    )
                }
            }
            cx.update(gpui_kit::init);
            let (_, cx) = cx.add_window_view(|_, _| Blank);
            let seen = std::rc::Rc::new(std::cell::Cell::new(0usize));
            let host = cx.new(|_| Host { on: true, epoch: 1, bump: true, seen: seen.clone() });
            for (on, epoch, bump) in [(true, 1usize, true), (true, 2usize, false), (false, 2usize, false)] {
                host.update(cx, |host, _| {
                    host.on = on;
                    host.epoch = epoch;
                    host.bump = bump;
                });
                let view = host.clone();
                cx.draw(point(px(0.0), px(0.0)), AvailableSpace::min_size(), move |_, _| view.into_any_element());
                assert_eq!(seen.get(), 42);
            }
        }
    }

    #[test]
    fn a_tooltip_is_solid_and_its_second_line_is_read_on_every_look() {
        use crate::theme::{Theme, contrast, over, schemes};
        for scheme in schemes::all() {
            for theme in [Theme::from_scheme(scheme), Theme::from_scheme(scheme).glassy()] {
                let fill = tip_fill(theme);
                assert_eq!(fill.a, 1.0, "{}: a tooltip's fill is {}", scheme.name, fill.a);
                // Over the worst there could be (white or black behind it), the words are still readable.
                for behind in [gpui_kit::white(), gpui_kit::black()] {
                    let ground = over(fill, behind);
                    assert!(contrast(over(theme.text, ground), ground) >= 7.0, "{}: label on {behind:?}", scheme.name);
                    assert!(contrast(over(tip_hint(theme), ground), ground) >= 4.5, "{}: hint on {behind:?}", scheme.name);
                }
            }
        }
    }

    #[test]
    fn the_three_durations_are_fast_base_and_slow_and_a_loop_is_the_only_long_one() {
        assert_eq!((Motion::FAST, Motion::BASE, Motion::SLOW), (Duration::from_millis(100), Duration::from_millis(200), Duration::from_millis(300)));
        assert!(Motion::FAST < Motion::BASE && Motion::BASE < Motion::SLOW);
        // What the old names meant is now one of the three (or twice the slow one), within the eye's notice.
        // Mended to the new fact (his A1044a-b, rule 8): `MOTION` is the list's own 300 ms, which is the slow one of the three; `BASE` is no longer the list's.
        assert_eq!((MOTION, FADE), (Motion::SLOW, Motion::FAST));
        assert!(Motion::SLOW <= Duration::from_millis(300), "nothing that is a transition takes more than three tenths of a second");
    }

    #[test]
    fn a_scripted_run_has_no_duration_to_animate_by() {
        // Tests are not scripted runs, but `moves` is read from the environment once: what is asked is the same answer.
        assert_eq!(Motion::fast().is_some(), moves());
        assert_eq!(Motion::base().is_some(), moves());
        assert_eq!(Motion::slow().is_some(), moves());
    }

    #[test]
    fn what_comes_in_eases_out_and_what_goes_away_eases_in() {
        for time in [0.1_f32, 0.25, 0.5, 0.75, 0.9] {
            assert!(Motion::enter(time) > time, "in at {time}: quick at first");
            assert!(Motion::leave(time) < time, "out at {time}: slow at first");
        }
        for ease in [Motion::enter, Motion::leave] {
            assert_eq!((ease(0.0), ease(1.0)), (0.0, 1.0));
            assert_eq!((ease(-1.0), ease(2.0)), (0.0, 1.0), "outside its time it is at an end");
            let mut last = 0.0;
            for step in 0..=20 {
                let now = ease(step as f32 / 20.0);
                assert!(now >= last, "it never goes back");
                last = now;
            }
        }
        // What the old bell flash did, 1 - t * t, is leaving.
        assert_eq!(1.0 - Motion::leave(0.5), 0.75);
    }

    #[test]
    fn a_toast_comes_in_in_fast_stays_and_goes_in_slow() {
        let total = Duration::from_millis(2400);
        let at = |ms: f32| Motion::clear(ms / 2400.0, total, Motion::FAST, Motion::SLOW);
        assert_eq!(at(0.0), 0.0, "it starts clear of nothing");
        assert!(at(50.0) > 0.5 && at(50.0) < 1.0, "half way in, it is more than half there (it eases out)");
        assert_eq!(at(100.0), 1.0, "in, in FAST");
        assert_eq!(at(1200.0), 1.0, "and stays");
        assert_eq!(at(2400.0 - 300.0), 1.0, "until the last SLOW");
        assert!(at(2400.0 - 150.0) > 0.5, "half way out, it is still more than half there (it eases in)");
        assert_eq!(at(2400.0), 0.0, "and gone at the end");
        // Too short for both: it is coming and going, and never above one.
        let short = Motion::clear(0.5, Duration::from_millis(100), Motion::FAST, Motion::SLOW);
        assert!((0.0..=1.0).contains(&short));
    }

    #[test]
    fn agent_icons_and_virtual_clock_are_isolated_per_test_thread() {
        std::thread::scope(|s| {
            let a = s.spawn(|| {
                let start = clock_ms();
                for i in 1..=200 {
                    set_agent_icons(AgentIcons::Colour);
                    assert_eq!(agent_icons(), AgentIcons::Colour);
                    assert_eq!(advance_clock(Duration::from_millis(10)), start + i * 10);
                }
                set_agent_icons(AgentIcons::Plain);
            });
            let b = s.spawn(|| {
                let start = clock_ms();
                for i in 1..=200 {
                    set_agent_icons(AgentIcons::Plain);
                    assert_eq!(agent_icons(), AgentIcons::Plain);
                    assert_eq!(advance_clock(Duration::from_millis(25)), start + i * 25);
                }
                set_agent_icons(AgentIcons::Plain);
            });
            a.join().unwrap();
            b.join().unwrap();
        });
    }
}

// Added at the end of the file on purpose (other work adds to the middle of it, and an addition at the end does not meet it in a merge).
#[allow(clippy::items_after_test_module)]
impl RoundButton {
    /// The button is a stop of the Tab key, known as `name` to `controls::stop_here`: what a person of the keyboard can press has to be
    /// reachable by it, and Enter and Space press it as a click does, with the library's grey ring drawn only for a key.
    pub fn stop(mut self, name: impl Into<SharedString>) -> Self {
        self.button = self.button.tab_stop(true).key_context(crate::controls::stop_context(name));
        self
    }
}

// The voyage of a card that follows another, and the card's size and place on the way (`src/widgets/tip_travel_tests.rs`).
#[cfg(test)]
mod tip_travel_tests;
#[cfg(test)]
mod tip_travel_lock_tests;

// The card of a tooltip, its rows and the run of tooltips (`src/widgets/tip_tests.rs`).
#[cfg(test)]
mod tip_tests;
// What a press on a control does to the tooltip that is up or on its way (`src/widgets/tip_press_tests.rs`).
#[cfg(all(test, feature = "offscreen"))]
mod tip_press_tests;
// A mark's plate on a ground that is nearly its own colour (`Painted::off`).
#[cfg(test)]
mod plate_tests;
// What `card_of` is made of (build168, s9).
#[cfg(test)]
mod card_of_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(all(test, feature = "offscreen"))]
pub(crate) mod idle_frames_tests;
#[cfg(all(test, feature = "offscreen"))]
mod shimmer_window_tests;
// The table of every ask for a frame, and the lint that reads the program for a call that has no row (fix104 g2).
#[cfg(test)]
mod frame_asks_tests;
#[cfg(test)]
mod initials_tests;
// What the button asks for its words against the size the library draws them at (`b905`).
#[cfg(all(test, feature = "offscreen"))]
mod button_text_tests;
// How often what never ends asks for a frame by the machine's power and heat (F09).
#[cfg(test)]
mod pace_tests;
// What pulses slowly in a window that was asked for less motion, and what fades in there without rising (b3406).
#[cfg(all(test, feature = "offscreen"))]
mod quiet_tests;
