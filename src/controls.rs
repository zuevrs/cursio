//! The frame's one design system: the title bar, its tabs and buttons, the palette, the settings and the menus are all
//! made of what is here, so that a control is the same thing wherever it is.
//!
//! The scale (`design.rs` has it, and these are its names). Spacing is 4, 8, 12, 16 and 24 points (`XS` to `XL`), and nothing in
//! the frame is spaced by another number; the one exception is `HAIR`, the 2 points a raised choice is inset in its track.
//! Corners are the family's (`design::Form`): a control says what it is (`.shaped(Form::Control)`) and never a number. An icon button is 24 points with its picture 16; a control in a form is
//! 28; a row of a list is 32 and a row of a menu is 32 from the next (`MENU_PITCH`).
//!
//! The states. One fill for what is pointed at (`hover_fill`), one for what is pressed (`pressed_fill`), one for what is picked
//! or open (`active_fill`): each is the tone the thing stands on taken a few per cent towards the text (`design::hover`), solid,
//! so that a control is told what it is on (`on`) where that is not a pane. One ring for where the keyboard is (`focus_ring`)
//! and one look for what cannot be used (`DISABLED`). No control here has a stroke of its own.
//!
//! Where motion is wanted (`widgets::moves`) the fill of what is pointed at fades in and out over `FADE_HOVER` (`lit`), or, for a row, a choice or a popover's
//! row that is filled with a tone of the ladder, on the table's own spring for what only changes its strength (`fade_hover`, asked for as
//! `Surface::eased_hover_tone`), and
//! a sheet fades in over `FADE_SHEET` and rises `RISE_SHEET` points into its place (`arrive`), and a popover or a menu mounts in `MOUNT`
//! from `MOUNT_RISE` points below (`mount`). Where it is not, the fill is the plain hover style of the element, and nothing here asks
//! for a frame of its own.

use crate::assets;
use crate::design::{self, Corner, Form, Shaped as _, Surface as _, Tone};
use crate::theme::Theme;
use crate::widgets::{self, MenuDismiss};
use crate::workspace::glyph;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::prelude::FluentBuilder as _;
#[cfg(test)]
use gpui_kit::TestSupportExt as _;
use crate::scale::px;
use gpui_kit::{
    AnyElement, AnyView, App, Bounds, BoxShadow, Div, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement, Interactivity, IntoElement, KeyDownEvent, MouseButton, ParentElement, Pixels, RenderOnce, Role, ScrollHandle,
    SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Window, anchored, div, point, };
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

// ---- the scale --------------------------------------------------------------------------------------------------------

/// The spacing, from the tightest to the widest. Gaps, paddings and margins of the frame are these.
pub use crate::design::{LG, MD, SM, XL, XS};
/// How far a raised choice is inset in the track it is raised in.
pub const HAIR: f32 = 2.0;

/// THE RECIPE OF A CHOICE OF A FEW WORDS, the one every row of choices of the window is drawn by (a page of Settings, the Agents list, Customize, a card): a track `SEGMENT_TRACK` high, and in it the
/// choice that is chosen as a pill `SEGMENT_PILL` high, `SEGMENT_INSET` from the track on every side, with the corner of the track less that inset (`segment_corners`). Cursor's small segmented control is
/// the same arithmetic: 24 with an 18 pill and a 3 point outline, the pill's radius the track's less 3. A choice is as high as its track, so that a hand finds it where the pill is not.
pub const SEGMENT_TRACK: f32 = 24.0;
/// How far the pill of a choice stands from its track, on every side.
pub const SEGMENT_INSET: f32 = 3.0;
/// How high the pill of the choice that is chosen is.
pub const SEGMENT_PILL: f32 = SEGMENT_TRACK - 2.0 * SEGMENT_INSET;

/// The corners of a choice of a few words: the track's (a `Control`) and its pill's, the track's less `SEGMENT_INSET` (`Form::within`), so that the line between the two is one width all the way
/// round. The one place that says it: the track, the pill that is raised in it and the tile of a picture that is raised in its track all take theirs from here.
pub fn segment_corners() -> (Corner, Corner) {
    let track = Form::Control.corner();
    (track, Form::Chip.within(track.points(), SEGMENT_INSET))
}

/// What `IconButton::shown_with` is given where the picture is to stay drawn: no group to wait for.
pub const NO_GROUP: &str = "";

/// What `IconButton::shown_with` is given by a head that the pointer's place does not light (`workspace::heads_still`): no group of the window has this name, so the picture stays out as it
/// does at rest, and the button draws no face for a pointer that is on it without having moved: that would be a square with nothing in it. It is still found and pressed where it stands.
pub const HELD: &str = "held-head";

/// How big an icon button is.
pub const ICON_BUTTON: f32 = 24.0;
/// The least that a control is hit in, each way, in points: a thumb or a trackpad finds a box of this size, and no smaller one (`hit_box`).
/// What is drawn may be smaller than that; what the pointer finds may not.
pub const HIT: f32 = ICON_BUTTON;
/// The pictures are one family in one weight (`assets.rs`: Hugeicons' Stroke Rounded at `ICON_STROKE` 1.75, round ends on a grid of 24) and come in THREE sizes, so
/// the line weighs one of three things however a picture is used (0.88, 1.17 and 1.46 points): 12 beside words (`ICON_SMALL`: a
/// chevron, a tick, the close of a chip, the picture of a chip or of a tool's line), 16 for the picture of a row, of a field and of a
/// button of a head or a bar (this), and 20 for a picture that stands alone over its words (`ICON_LARGE`: an empty page) and for the
/// rail (`in_tile`). A new size is a decision of the design, made here and nowhere else: `look_rules` fails on a size written at a
/// place that is not one of these three.
pub const ICON: f32 = 16.0;
/// The third size: a picture that stands alone, in a page of its own, over its words.
pub const ICON_LARGE: f32 = 20.0;
/// The small one, for a button that sits inside something else (the close of a tab, the clear of a field); its picture is `ICON_SMALL`.
pub const ICON_BUTTON_SMALL: f32 = 16.0;
pub const ICON_SMALL: f32 = 12.0;
/// The room before and after the words of a chip that is a capsule (`Chip::capsule`): the curve of its end is 17 points on a row of 34 and the words clear it from here, between a button's `SM` and a tab's
/// `MD`. The pill of the project and the chip of helpers stand among tabs that need `tabs::CROWDED_WIDTH` each, and a chip with `MD` took 8 points more than the chip it replaced from a strip that was full.
pub const CAPSULE_ROOM: f32 = SM + XS / 2.0;

/// The stop square, in this ink: a filled square of 10 points. ONE shape stops anything, wherever it is: the Send button that becomes
/// Stop, the Stop of a reply on the rail, the mark of a tool that was stopped and the line of a turn that was. It is the
/// filled `assets::SQUARE` (12 on the grid of 24) drawn at `ICON_LARGE`, which comes to 10, so a button of 24 has 7 round it. The outline
/// `assets::STOP` is only what a plugin that names that picture still draws.
pub fn stop_mark(ink: Hsla) -> gpui_kit::Svg {
    // look-allow: the function that makes the stop square: the mark
    glyph(crate::assets::SQUARE, ICON_LARGE, ink)
}

/// How big the picture is that is drawn on a coloured tile `tile` points across (the glyph of an agent on its tile): a little over half
/// of it, put on the nearest of the three sizes so that a tile does not make a fourth. A tile of 20 has 12, of 28 has 16, of 36 has 20.
pub fn in_tile(tile: f32) -> f32 {
    let wanted = tile * 0.56;
    [ICON_SMALL, ICON, ICON_LARGE].into_iter().min_by(|a, b| (a - wanted).abs().total_cmp(&(b - wanted).abs())).unwrap_or(ICON)
}

/// What a round button of this width puts on it, and what the library is told so that it draws exactly that: it draws the picture at
/// three quarters of the size it is given, so the size to give is a third more than the picture. A button up to 22 points wide takes
/// a small picture, a wider one the picture of a button.
pub fn round_picture(button: f32) -> f32 {
    if button <= 22.0 { ICON_SMALL } else { ICON }
}

/// How tall a control in a form is: a choice of a few, a stepper, a button, a field.
pub const CONTROL: f32 = design::rhythm::CONTROL;
/// How tall a row of a list is when it has one line: Sessions, Files, Changes, the tabs, the palette and the choices of a question, the
/// same in all of them so that the eye runs down any list at one pace (`scale::ROWS` says what each is when the density is compact, 4
/// less). The menus have the pitch of their own, which is this (`MENU_PITCH`). A row with 24 points of tile or button has 4 round it.
pub const ROW: f32 = 32.0;
/// How tall a row is that has two lines (a tab that says what its agent does, a recent session of the welcome page): the only other
/// height a row of a list has.
pub const ROW_TWO: f32 = 36.0;
/// How far one row of a menu or a popover is from the next: the same in every one of them, so that the eye runs down any menu at one pace.
pub const MENU_PITCH: f32 = 32.0;
/// What the menu of the component library (`PopupMenu`) leaves between two of its rows. The library has no setting for it, so its rows
/// are made that much shorter than the pitch.
pub const KIT_MENU_GAP: f32 = 2.0;
/// How tall a row is in a menu of the library, so that with the gap the library puts after it the pitch is `MENU_PITCH` (30 and 2). A
/// row of a menu that Cursio lays out itself has no gap between rows and is `MENU_PITCH` tall.
pub const MENU_ROW: f32 = MENU_PITCH - KIT_MENU_GAP;
/// How tall a key cap is.
pub const CAP: f32 = 18.0;

/// How long the fill of what is pointed at takes to come and to go.
pub const FADE_HOVER: Duration = widgets::Motion::FAST;
/// How long a sheet or a menu takes to come up, and how far below its place it starts: a few points, which the eye takes
/// for where it came from and does not follow, as it would a slide.
pub const FADE_SHEET: Duration = widgets::Motion::FAST;
pub const RISE_SHEET: f32 = 4.0;
/// How long a popover or a menu takes to mount, and how far below its place it starts (`design::motion::MENU_IN`: 100 ms,
/// `Curve::OUT_QUINT`, two points of slide). Its small growth from .98 is left out: GPUI has no scale for a box, and a box whose size grew
/// would move the rows under the pointer.
pub const MOUNT: Duration = crate::design::motion::MENU_IN.time;
pub const MOUNT_RISE: f32 = 2.0;

/// How clear what cannot be used is.
pub const DISABLED: f32 = 0.45;

// ---- the states -------------------------------------------------------------------------------------------------------

/// What an element is doing, as far as its fill goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Rest,
    /// The pointer is on it.
    Hover,
    /// The button is down on it.
    Pressed,
    /// It is the one that is picked, or what it opens is open.
    Active,
    Disabled,
}

/// The fill of what is pointed at: the one wash (`design::wash`), over a pane or over anything else.
pub fn hover_fill(theme: &Theme) -> Hsla {
    design::wash(theme)
}

/// The fill of what is pressed: the one press wash (`design::press`), over a pane or over anything else.
pub fn pressed_fill(theme: &Theme) -> Hsla {
    design::press(theme)
}

/// The fill of what is picked, on a pane.
pub fn active_fill(theme: &Theme) -> Hsla {
    design::selected(theme, Tone::Raised)
}

/// What an element is filled with in a state: nothing at rest and when it cannot be used, the wash when it is pointed at or pressed
/// (the same over any surface, so that `on` does not matter to them), and the tone it stands on taken a step when it is the one picked.
pub fn fill_on(state: State, theme: &Theme, on: Tone) -> Hsla {
    match state {
        State::Rest | State::Disabled => gpui_kit::transparent_black(),
        State::Hover => design::wash(theme),
        State::Pressed => design::press(theme),
        State::Active => design::selected(theme, on),
    }
}

/// What is drawn on an element (its picture, its words) in a state.
pub fn ink(state: State, theme: &Theme) -> Hsla {
    match state {
        State::Rest => theme.text_dim,
        State::Hover | State::Pressed | State::Active => theme.text,
        State::Disabled => theme.text_faint,
    }
}

/// The ring as a shadow, which takes no room: two points round the element.
pub fn focus_ring(theme: &Theme) -> Vec<BoxShadow> {
    design::focus_ring(theme)
}

// ---- the fade of what is pointed at ------------------------------------------------------------------------------------

/// Whether the pointer is on an element, and how clear its fill was when that last changed: what the fade of the fill is drawn from. The time is the motion clock's (`widgets::now`), which a scripted
/// run moves by hand, and not the wall's.
#[derive(Default)]
struct Hover {
    on: bool,
    /// When the pointer last came or went, which is when the fade that is going on began.
    since: Option<Instant>,
    /// How clear the fill was at that moment: a fade that is turned on its way goes on from there, and never begins again from one end of it.
    from: f32,
}

impl Hover {
    /// Takes what the pointer does, at the motion clock. Whether it was news.
    fn set(&mut self, on: bool) -> bool {
        if self.on == on {
            return false;
        }
        let now = widgets::now();
        self.from = self.clear_at(now);
        self.on = on;
        self.since = Some(now);
        true
    }

    /// Whether the fade that began at the last change is still going, at the motion clock.
    fn fading(&self) -> bool {
        self.since.is_some_and(|since| widgets::now().saturating_duration_since(since) < FADE_HOVER)
    }

    /// How much of the fade that began at the last change is done at `now`, 0 to 1.
    fn done_at(&self, now: Instant) -> f32 {
        self.since.map_or(1.0, |since| (now.saturating_duration_since(since).as_secs_f32() / FADE_HOVER.as_secs_f32()).min(1.0))
    }

    /// How clear the fill is at `now`: from how clear it was when the pointer last came or went, to where that move ends (whole when it came, none when it went).
    fn clear_at(&self, now: Instant) -> f32 {
        self.from + (fade_opacity(self.on, 1.0) - self.from) * self.done_at(now)
    }
}

/// How clear the fill is when `done` of its fade is done: it comes (`on`) or it goes.
pub fn fade_opacity(on: bool, done: f32) -> f32 {
    let done = done.clamp(0.0, 1.0);
    if on { done } else { 1.0 - done }
}

/// The same for an element that stands on another tone than a pane (a tab on the ground, a row of a menu).
/// Call this before adding the element's children: when motion is on, the hover is an opaque child that lies under what is added after it.
#[allow(clippy::too_many_arguments)]
pub fn lit_on(
    el: Stateful<Div>,
    key: ElementId,
    still: bool,
    corner: Corner,
    on: Tone,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    lit_with(el, key, still, corner, (fill_on(State::Hover, theme, on), fill_on(State::Pressed, theme, on)), (0.0, 0.0), 0.0, window, cx)
}

/// How much of its size a button or a chip keeps while it is pressed (b3417): 98 per cent, as Cursor draws a pressed control (a scale of .98 over 50 milliseconds). GPUI scales a drawn picture and
/// no box, so the face that the press fills is painted that much smaller, by hand (`press_face`): at once, where Cursor eases it, and only where motion is wanted.
pub const PRESS_SCALE: f32 = 0.98;

/// How many points in, on each side, the face of a control that is `height` points tall is drawn while it is pressed: half of what `PRESS_SCALE` takes from its height.
pub fn press_inset(height: f32) -> f32 {
    height * (1.0 - PRESS_SCALE) / 2.0
}

/// `lit_on` for a button or a chip that is `height` points tall: the same fills, and while it is pressed the face that is filled is drawn `PRESS_SCALE` of its height, where motion is wanted. A row or a
/// tab takes `lit_on` and does not shrink.
#[allow(clippy::too_many_arguments)]
pub fn lit_pressed_on(
    el: Stateful<Div>,
    key: ElementId,
    still: bool,
    corner: Corner,
    on: Tone,
    height: f32,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    lit_with(el, key, still, corner, (fill_on(State::Hover, theme, on), fill_on(State::Pressed, theme, on)), (0.0, 0.0), press_inset(height), window, cx)
}

/// The same with the two fills given: what is pointed at, and what is pressed. A button that is drawn smaller than it is found has a `pad`
/// that is the points of its box that are not drawn, across and down (a button that is found taller than it is wide has more of them down): the box takes the pointer and the fills are painted on a face
/// that is inset by it. `squash` is how many points in, on each side, the face is drawn while the button is pressed (`press_inset`); none for what is not a button or a chip.
#[allow(clippy::too_many_arguments)]
fn lit_with(
    el: Stateful<Div>,
    key: ElementId,
    still: bool,
    corner: Corner,
    fills: (Hsla, Hsla),
    pad: (f32, f32),
    squash: f32,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let el = el.on_mouse_down(MouseButton::Left, |_, window, cx| {
        window.prevent_default();
        gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
    });
    if still {
        return el.hover(|style| style);
    }
    let (hovered, pressed) = fills;
    // A press draws the face a little smaller where motion is wanted (b3417); where it is not, the press is the fill alone.
    let squash = if widgets::moves() { squash } else { 0.0 };
    if pad.0 > 0.0 || pad.1 > 0.0 || squash > 0.0 {
        return lit_face(el, key, corner, fills, pad, squash, window, cx);
    }
    if !widgets::moves() {
        return el.hover(move |style| style.bg(hovered)).active(move |style| style.bg(pressed));
    }
    let hover = window.use_keyed_state(ElementId::NamedChild(Arc::new(key.clone()), "lit".into()), cx, |_, _| Hover::default());
    let (on, fading, clear) = {
        let hover = hover.read(cx);
        (hover.on, hover.fading(), hover.clear_at(widgets::now()))
    };
    let wash = div().absolute().top_0().left_0().size_full().rounded_by(corner).bg(hovered);
    let el = el.hover(|style| style).active(move |style| style.bg(pressed)).on_hover(move |now, _, cx| {
        hover.update(cx, |hover, cx| {
            if hover.set(*now) {
                cx.notify();
            }
        });
    });
    if cx.has_active_drag() {
        el
    } else if fading {
        el.child(fading_wash(wash, hovered, clear, window))
    } else if on {
        el.child(wash)
    } else {
        el
    }
}

/// The fill of what is pointed at while its fade goes on: `wash` at `clear` of its colour, which `Hover` read at the motion clock for this frame. No animation of GPUI's runs the fade (it reads the wall's clock
/// and begins again from the first frame of each new id), so a fade that the pointer turns on its way goes on from the colour it had, and a script that holds the clock moves it. The next frame is asked for here, as
/// long as the fade goes on, and not where a script holds the clock: it draws when it likes.
fn fading_wash(wash: Div, hovered: Hsla, clear: f32, window: &mut Window) -> Div {
    if !widgets::step_mode() {
        window.request_animation_frame();
    }
    wash.bg(design::fade(hovered, clear))
}

/// `lit_with` for a button whose box is bigger than what is drawn: the fill of what is pointed at (faded in where motion is wanted) and that of
/// what is pressed are painted on the face, inset by `pad`, and the box is pointed at and pressed over all its points, the ones that are
/// not drawn as well. Call it before adding the picture: the face lies under what is added after it. Where motion is wanted and `squash` is not nothing, the press is painted
/// by hand, that many points further in on every side (`press_face`).
#[allow(clippy::too_many_arguments)]
fn lit_face(el: Stateful<Div>, key: ElementId, corner: Corner, fills: (Hsla, Hsla), pad: (f32, f32), squash: f32, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let (hovered, pressed) = fills;
    let group = SharedString::from(format!("{key}-box"));
    let pressing = face(pad, corner).id(ElementId::NamedChild(Arc::new(key.clone()), "face".into())).group_active(group.clone(), move |style| style.bg(pressed));
    let el = el.group(group.clone());
    if !widgets::moves() {
        let pressing = pressing.group_hover(group, move |style| style.bg(hovered));
        // A window test reads where the face is drawn (inert outside a test).
        #[cfg(test)]
        let pressing = pressing.test_support();
        return el.child(pressing);
    }
    let hover = window.use_keyed_state(ElementId::NamedChild(Arc::new(key.clone()), "lit".into()), cx, |_, _| Hover::default());
    let (on, fading, clear) = {
        let hover = hover.read(cx);
        (hover.on, hover.fading(), hover.clear_at(widgets::now()))
    };
    let wash = face(pad, corner).bg(hovered);
    let el = el.hover(|style| style).on_hover(move |now, _, cx| {
        hover.update(cx, |hover, cx| {
            if hover.set(*now) {
                cx.notify();
            }
        });
    });
    let el = if cx.has_active_drag() {
        el
    } else if fading {
        el.child(fading_wash(wash, hovered, clear, window))
    } else if on {
        el.child(wash)
    } else {
        el
    };
    if squash > 0.0 {
        // The press draws the face a little smaller (b3417). GPUI lays every box on the device pixel, so a style cannot make a face 0.24 points smaller; the fill of the press is painted by hand over the
        // fill of the pointer (`press_face`).
        return el.child(press_face::pressed_face(pad, squash, corner, pressed));
    }
    // GPUI gives an element a hitbox, and with it the press that `group_active` reads, only when it has a pointer's style or handler: an empty style for the pointer on the group is that, and draws nothing.
    let pressing = pressing.group_hover(group, |style| style);
    #[cfg(test)]
    let pressing = pressing.test_support();
    el.child(pressing)
}

/// The gate of the tooltip of a control that opens a list (`widgets::TipGate`): told whether the list is open now, and given to the
/// control's anchor for the tooltip to ask when it is built.
fn list_gate(anchor: &widgets::Anchor, id: ElementId, open: bool, window: &mut Window, cx: &mut App) -> Rc<Cell<widgets::TipGate>> {
    let gate = widgets::gate_of(id, window, cx);
    let mut now = gate.get();
    now.seen_open(open, widgets::pointer(window));
    gate.set(now);
    anchor.gated(&gate);
    gate
}

/// A press on the control is told to its gate: a tooltip that is on its way is for a pointer that has not rested since.
fn pressed_gate(el: Stateful<Div>, gate: Rc<Cell<widgets::TipGate>>) -> Stateful<Div> {
    el.on_mouse_down(MouseButton::Left, move |_, window, _| {
        let mut now = gate.get();
        now.pressed(widgets::pointer(window));
        gate.set(now);
    })
}

// ---- the box a control is found in -------------------------------------------------------------------------------------

/// The box that the pointer finds a control in when the control is `drawn` smaller than `HIT` a side: `HIT` each way at the least, round the
/// drawn control and centred on it, with the margins that take the extra points back, so that it takes the room of the drawn control and
/// not a point more, and nothing beside it moves. Give the box the control's handlers and the drawn control as its child: a press
/// on the points that are only the box's is a press on the control. A side that is `HIT` or more already is left as it is.
pub fn hit_box(id: impl Into<ElementId>, drawn: (f32, f32)) -> Stateful<Div> {
    let (across, down) = ((HIT - drawn.0).max(0.0), (HIT - drawn.1).max(0.0));
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(drawn.0 + across))
        .h(px(drawn.1 + down))
        .mx(px(-across / 2.0))
        .my(px(-down / 2.0))
}

/// What a card of the window casts, the one rule for the panes and the two panels beside them (b3454): in Classic the one soft shadow of `design::card_cast`, in a dark look as in a light one, in
/// the Glass none. The pane's card says it through the fade's `lift` and a panel's directly (`files_view::dock_card`). What is small and raised keeps its point of lift (`design::shadow`), and
/// what floats, a menu or a card that opens over the panes, keeps its own tight one.
pub fn card_lift(theme: &Theme) -> Vec<gpui_kit::BoxShadow> {
    design::card_cast(theme)
}

/// `hit_box` for a control that is as wide as its words are and lower than `HIT` (a small button of words, 22 points): the box is `HIT` high at the least,
/// as wide as what is in it, centred on the drawn control, with the margins that take the extra points back. Same rule, one side: the width
/// of such a button is its words' and is not known here.
pub fn hit_tall(id: impl Into<ElementId>, drawn_height: f32) -> Stateful<Div> {
    let down = (HIT - drawn_height).max(0.0);
    div().id(id).flex_none().flex().items_center().h(px(drawn_height + down)).my(px(-down / 2.0))
}

/// The face of a button that is drawn smaller than it is found: its box less `pad` points across and down, where the fills of the states are
/// painted and the picture stands.
fn face(pad: (f32, f32), corner: Corner) -> Div {
    div().absolute().top(px(pad.1)).left(px(pad.0)).right(px(pad.0)).bottom(px(pad.1)).rounded_by(corner)
}

// ---- the icon button ---------------------------------------------------------------------------------------------------

/// A button with a picture on it: 24 points, the picture 16, a fill when it is pointed at, a stronger one when it is pressed
/// and the picked look while what it opens is open. It is not reached with the Tab key: Tab belongs to the terminal. What it
/// does is for the caller to add (`on_click`), and so is what it says when it is rested on (`tooltip`).
#[derive(IntoElement)]
pub struct IconButton {
    el: Stateful<Div>,
    id: ElementId,
    icon: &'static str,
    theme: Theme,
    selected: bool,
    disabled: bool,
    size: f32,
    corner: Corner,
    /// How many points of its box are not drawn, across and down (`small_button` is drawn 16 and found in 24): the fills are of a face inset by this. Down is more where `reach` made the box taller.
    pad: (f32, f32),
    on: Tone,
    lifted: bool,
    /// Where it was drawn, for its tooltip (`widgets::Anchor`): the card stands beside the button and not at the pointer.
    anchor: widgets::Anchor,
    /// It has a tooltip: only then does it draw the mark that says where it is.
    tipped: bool,
    /// A press on it opens a list, and whether that list is open now (`opens_list`).
    list: Option<bool>,
    reveal: Option<SharedString>,
    /// It waits for the group `HELD`: its head is not lit by the pointer's place, so the pointer on it brings it no face.
    held: bool,
    /// It stands on the window's own frame (`chrome`): its picture rests in `Theme::chrome_rest`.
    chrome: bool,
    /// The picture is drawn in this colour and not in the ink of the button's state (`ink`: the green check of a copy that was done).
    own_ink: Option<Hsla>,
}

/// An icon button with this picture (a path of the assets).
pub fn icon_button(id: impl Into<ElementId>, icon: &'static str, theme: Theme) -> IconButton {
    let id = id.into();
    let el = div()
        .id(id.clone())
        .size(px(ICON_BUTTON))
        .flex_none()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Chip)
        .cursor_pointer();
    IconButton {
        el,
        id,
        icon,
        theme,
        selected: false,
        disabled: false,
        size: ICON,
        corner: Form::Chip.corner(),
        pad: (0.0, 0.0),
        on: Tone::Raised,
        lifted: false,
        anchor: widgets::Anchor::default(),
        tipped: false,
        list: None,
        reveal: None,
        held: false,
        chrome: false,
        own_ink: None,
    }
}

/// The small icon button: drawn 16 points, the picture 12, the corners of a key cap, and found in `HIT` points: its box is the icon
/// button's and its margins take the extra back, so that it takes the room of 16 and its neighbours stay where they were, while the
/// fills of its states are painted on a face of 16 (`lit_face`). For what sits inside something else.
pub fn small_button(id: impl Into<ElementId>, icon: &'static str, theme: Theme) -> IconButton {
    let mut button = icon_button(id, icon, theme).icon_size(ICON_SMALL);
    button.corner = Form::Chip.corner();
    let pad = (HIT - ICON_BUTTON_SMALL) / 2.0;
    button.pad = (pad, pad);
    button.el = button.el.m(px(-pad)).shaped(Form::Chip);
    button
}

/// The size of the picture on the close of a tab, in the strip of the bar and in the list at the side alike: the icon's own 16 points, a cross of 8 (the middle half of the picture) with strokes of
/// a little over a point, where the small button's 12 made a cross of 6 whose strokes were under a point, a mark that a plain display draws faint and that was called very small.
pub const TAB_CLOSE_ICON: f32 = ICON;

/// The close of a tab, one for the strip and the list: a small button (drawn 16 points, found in `HIT`) with its picture at `TAB_CLOSE_ICON`, and the box of it as tall as the chip or the row that holds
/// it (`reach`; none for a row that has a second line, where the close stands on the first). The picture is the same and the size is the same in every state of a tab, at the front or pointed at.
pub fn tab_close(id: impl Into<ElementId>, theme: Theme, reach: f32) -> IconButton {
    small_button(id, crate::assets::CLOSE, theme).icon_size(TAB_CLOSE_ICON).reach(reach)
}

/// A button of the window's frame (the top bar, the head of the list at the side): the icon button at the bar's one height, with the corners of a control,
/// on the ground, drawn in the frame's ink (`design::rhythm::CONTROL`, `build133` t3). What it does and says is for the caller to add.
pub fn bar_button(id: impl Into<ElementId>, icon: &'static str, theme: Theme) -> IconButton {
    icon_button(id, icon, theme).on(Tone::Ground).chrome().boxed(design::rhythm::CONTROL)
}

impl IconButton {
    /// Whether what it opens is open: it stays lit, as when it is picked.
    pub fn selected(mut self, open: bool) -> Self {
        self.selected = open;
        self
    }

    /// A press on it opens a list (a menu, a picker), and its tooltip keeps out of the list's way (`widgets::TipGate`): one that was
    /// on its way when it was pressed does not come, and none is drawn while the list is open. `open` is whether the list is open
    /// now, for a button that keeps that; a button that does not says `false`, and the press is then all that is known.
    pub fn opens_list(mut self, open: bool) -> Self {
        self.list = Some(open);
        self
    }

    /// Whether it cannot be used now.
    pub fn disabled(mut self, off: bool) -> Self {
        self.disabled = off;
        self
    }

    /// A picture of another size than the usual 16 (a button that is not of the bar's size).
    pub fn icon_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// The tone it stands on, which its fill is a step of: a pane unless it is said (the ground for a bar, `Floating` in a menu).
    pub fn on(mut self, tone: Tone) -> Self {
        self.on = tone;
        self
    }

    /// It stands on something that is lit already (the row it is in is pointed at): its own states are a step further than that,
    /// so that pointing at it still shows.
    pub fn lifted(mut self) -> Self {
        self.lifted = true;
        self
    }

    /// It is `side` points square, with the corners of a `Control` (the rung from 28 points), in place of the icon button's 24 and 6: the frame's buttons are the bar's one height (`bar_button`,
    /// `design::rhythm::CONTROL`).
    pub fn boxed(mut self, side: f32) -> Self {
        self.el = self.el.size(px(side)).shaped(Form::Control);
        self.corner = Form::Control.corner();
        self
    }

    /// It is a disc `side` points across (a `Press`), the shape of the ends of a tab's chip: a button that stands among the tabs of the strip, the clock and the plus, is round as they are and
    /// not the rounded square of a control (`boxed`).
    pub fn disc(mut self, side: f32) -> Self {
        self.el = self.el.size(px(side)).shaped(Form::Press);
        self.corner = Form::Press.corner();
        self
    }

    /// The face of a small button (`small_button`) is a disc: the x of a tab is round as the chip it stands in. Its box stays the one that `small_button` found it in.
    pub fn disc_face(mut self) -> Self {
        self.el = self.el.shaped(Form::Press);
        self.corner = Form::Press.corner();
        self
    }

    /// It is found `height` points high, drawn as it was: a small button's face stays 16 points, in the middle of a box that is as tall as the chip or the row that holds it, so that a hand that comes to
    /// the cross a little over or under it still finds it. The margins take the extra points back, so the neighbours stay where they were. A height under the box's own changes nothing. Say it after
    /// `small_button`, whose face it keeps.
    pub fn reach(mut self, height: f32) -> Self {
        let extra = (height - ICON_BUTTON).max(0.0) / 2.0;
        if extra > 0.0 {
            self.el = self.el.h(px(ICON_BUTTON + 2.0 * extra)).my(px(-(self.pad.0 + extra)));
            self.pad.1 += extra;
        }
        self
    }

    /// Whether it stands in a plate (`design::Surface::plate`, a capsule): it is then a disc of `design::rhythm::PLATE_DISC` whatever size it was boxed to, with the corner of
    /// `design::in_plate`, half its height, so the fill of its states runs round in the plate. Say it after `boxed` or `disc`.
    pub fn in_plate(mut self, yes: bool) -> Self {
        if yes {
            let corner = design::in_plate();
            self.el = self.el.size(px(design::rhythm::PLATE_DISC)).rounded_by(corner);
            self.corner = corner;
        }
        self
    }

    /// What it says when it is rested on: its name, and the key that does the same (`widgets::tip_for_icon`). It has no words of
    /// its own, so its name is all the words there are.
    pub fn tip(self, label: &'static str, shortcut: Option<&str>) -> Self {
        let theme = self.theme;
        self.hung(widgets::tip_for_icon(label, shortcut, theme))
    }

    /// `tip`, with a line under the name for a button whose name does not say where its press leaves what it closes (the cross of a tab that holds an agent: the session stays
    /// in Past sessions). No line where `hint` is none, and then it is the name alone, as `tip` has it (`widgets::tip`).
    pub fn tip_hint(self, label: &'static str, hint: Option<&'static str>) -> Self {
        let theme = self.theme;
        self.hung(widgets::tip(label, hint, None, theme))
    }

    /// Has the tooltip that `build` makes stand beside it, and draws the mark that says where it is.
    fn hung(mut self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        // A button that waits for `HELD` is not drawn, and the tooltip of a button that is not drawn says what nothing shows (a slip of the hand over it would bring it).
        if self.held {
            return self;
        }
        self.anchor.hang(self.el.interactivity(), build);
        self.tipped = true;
        self
    }

    /// Its picture shows only while the group is pointed at (the row or the header it is in). The button itself stays where it is,
    /// bound and clickable, so a script can press it and a hand that has come to the row needs no second look for it: only the
    /// picture is left out of the frame, as a hidden thing is. `NO_GROUP` is no group to wait for: the picture stays, as it does for a
    /// button that was not told to wait (a head whose menu is open has the pointer on the menu, and its buttons stay drawn).
    pub fn shown_with(mut self, group: impl Into<SharedString>) -> Self {
        let group = group.into();
        self.held = group.as_ref() == HELD;
        self.reveal = Some(group).filter(|group| !group.is_empty());
        self
    }

    /// It is a button of the window's own frame (the bar, the list of tabs at the side, the head of a pane), which stands on the ground and
    /// not on a card, a menu or a chip: while nobody points at it its picture is drawn in `Theme::chrome_rest`, and once the pointer is on its
    /// box in the quiet ink that an icon button has always had (`picture_inks`; build128, b674). Picked, pressed and disabled it is drawn as any
    /// other icon button is, and so is every button that does not say this: a card's, a menu's, a Thread's and a form's keep their ink.
    pub fn chrome(mut self) -> Self {
        self.chrome = true;
        self
    }

    /// The picture is drawn in `colour` in every state (a copy that was done is a check in the green of a change that was made): the button's own ink is for a button that says nothing of
    /// its own.
    pub fn ink(mut self, colour: Hsla) -> Self {
        self.own_ink = Some(colour);
        self
    }
}

/// What the picture of an icon button is drawn in, as `(now, pointed_at)`. A button of the frame at rest (`IconButton::chrome`) is drawn in
/// `Theme::chrome_rest` and, once the pointer is on its box, in the quiet ink that every icon button at rest has always worn (`ink`); in any other
/// state, and for any other button, there is one ink and `pointed_at` is `None` (a picked button wears the text's colour as it did, a button that
/// cannot be used the faintest words').
fn picture_inks(state: State, chrome: bool, theme: &Theme) -> (Hsla, Option<Hsla>) {
    if chrome && state == State::Rest {
        return (theme.chrome_rest, Some(ink(State::Rest, theme)));
    }
    (ink(state, theme), None)
}

/// The picture of a button of the window's frame that is no `IconButton` (the Board's door in the bar grows by the width of its number): drawn as `IconButton::chrome` draws its own, in
/// `Theme::chrome_rest` at rest and, once the pointer is on the box that wears `group`, in the quiet ink (`picture_inks`); picked, in the text's colour. It says what it wears to
/// `pictures_drawn` under `id`, as an icon button does.
pub fn chrome_picture(id: &str, icon: &'static str, picked: bool, group: impl Into<SharedString>, theme: &Theme) -> gpui_kit::Svg {
    let (colour, pointed) = picture_inks(if picked { State::Active } else { State::Rest }, true, theme);
    #[cfg(test)]
    PICTURES.with(|list| list.borrow_mut().insert(id.to_string(), (colour, pointed)));
    #[cfg(not(test))]
    let _ = id;
    let picture = glyph(icon, ICON, colour);
    match pointed {
        Some(full) => picture.group_hover(group.into(), move |style| style.text_color(full)),
        None => picture,
    }
}

// What the icon buttons drew their pictures in the last time, by the id of the button: `(now, pointed_at)` as `picture_inks` says. Only a
// test reads it (`pictures_drawn`), to say what a button wears, for GPUI keeps the ink that it paints to itself. A window is one thread, so
// this is a list for each test.
#[cfg(test)]
pub type Drawn = std::collections::BTreeMap<String, (Hsla, Option<Hsla>)>;

#[cfg(test)]
thread_local! {
    static PICTURES: std::cell::RefCell<Drawn> = const { std::cell::RefCell::new(Drawn::new()) };
}

/// The pictures that the icon buttons drew in since the last `forget_pictures`, by the id of the button.
#[cfg(test)]
pub fn pictures_drawn() -> Drawn {
    PICTURES.with(|list| list.borrow().clone())
}

// The ids of the icon buttons that waited for `HELD` the last time they were drawn: a window test reads that they have no face for the pointer, which GPUI keeps to itself.
#[cfg(test)]
thread_local! {
    static HELD_FACES: std::cell::RefCell<std::collections::BTreeSet<String>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}

/// The icon buttons that drew no face for the pointer since the last `forget_pictures`, by id: the buttons of a head that the pointer's place does not light.
#[cfg(test)]
pub fn faces_held() -> std::collections::BTreeSet<String> {
    HELD_FACES.with(|set| set.borrow().clone())
}

/// Puts the list of `pictures_drawn` and that of `faces_held` away, so that what a test reads is what the next frame drew.
#[cfg(test)]
pub fn forget_pictures() {
    PICTURES.with(|list| list.borrow_mut().clear());
    HELD_FACES.with(|set| set.borrow_mut().clear());
}

impl Styled for IconButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.el.style()
    }
}

impl InteractiveElement for IconButton {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.el.interactivity()
    }
}

impl StatefulInteractiveElement for IconButton {
    /// Its tooltip is set by where the button was drawn (`widgets::Anchor`) and not 12 points from the pointer, which is on the button:
    /// a card set from there would cover the button's neighbours, or the button itself.
    fn tooltip(self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.hung(build)
    }
}

impl ParentElement for IconButton {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.el.extend(elements)
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let state = if self.disabled {
            State::Disabled
        } else if self.selected {
            State::Active
        } else {
            State::Rest
        };
        let (colour, pointed) = match self.own_ink {
            Some(own) => (own, None),
            None => picture_inks(state, self.chrome, &theme),
        };
        #[cfg(test)]
        PICTURES.with(|list| list.borrow_mut().insert(self.id.to_string(), (colour, pointed)));
        // The box's own group, which `lit_face` names the same way: it is how the picture is told that the pointer is on the button, on any point of its
        // box and not only on the 16 points that are drawn.
        let box_group = SharedString::from(format!("{}-box", self.id));
        #[cfg(test)]
        let picture_id = ElementId::NamedChild(Arc::new(self.id.clone()), "picture".into());
        let el = if pointed.is_some() { self.el.group(box_group.clone()) } else { self.el };
        let fills = if self.lifted {
            (design::selected(&theme, self.on), design::pressed(&theme, self.on))
        } else {
            (fill_on(State::Hover, &theme, self.on), fill_on(State::Pressed, &theme, self.on))
        };
        let gate = self.list.filter(|_| self.tipped).map(|open| list_gate(&self.anchor, self.id.clone(), open, window, cx));
        // A button whose head is held (`HELD`) is not lit by the pointer that is on it: its picture is out, and a face with no picture on it is the one thing that would show.
        #[cfg(test)]
        if self.held {
            HELD_FACES.with(|set| set.borrow_mut().insert(self.id.to_string()));
        }
        let el = lit_with(el, self.id, self.selected || self.disabled || self.held, self.corner, fills, self.pad, press_inset(ICON_BUTTON - 2.0 * self.pad.0), window, cx);
        let el = el.when_some(gate, pressed_gate);
        let mark = self.tipped.then(|| self.anchor.mark());
        // look-allow: the picture of an icon button is the size the caller gave `IconButton::size`, which is one of the three
        let picture = glyph(self.icon, self.size, colour);
        let picture = match pointed {
            Some(full) => picture.group_hover(box_group, move |style| style.text_color(full)),
            None => picture,
        };
        let picture = match self.reveal {
            Some(group) => {
                let shown = div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .invisible()
                    .group_hover(group, |style| style.visible())
                    .child(picture);
                // A window test asks GPUI whether the picture is drawn, which the group and the pointer decide: the picture has an id of its own to
                // be observed by (inert outside a test).
                #[cfg(test)]
                let shown = shown.id(picture_id).test_support();
                shown.into_any_element()
            }
            None => picture.into_any_element(),
        };
        // What is picked is lit on the face where the box is bigger than what is drawn.
        let el = if self.pad.0 > 0.0 || self.pad.1 > 0.0 {
            el.when(self.selected, |el| el.child(face(self.pad, self.corner).selected_tone(&theme, self.on)))
        } else {
            el.when(self.selected, |el| el.selected_tone(&theme, self.on))
        };
        el.child(picture).children(mark)
    }
}

// ---- the settings card -------------------------------------------------------------------------------------------------

/// A group of settings that belong together: a column of rows on the page, with no box round it and no line between one row
/// and the next. The rows are `MD` in from the edge of the group, so that a row that is lit (pointed at, or found by a search)
/// has room round its words, and the words of a heading stand where the words of a row do.
pub fn settings_group() -> Div {
    div().w_full().flex_none().flex().flex_col()
}

/// The size, and the line, of the word over a group of a page. It is larger than the title of a row (`SETTING_TITLE`), so that
/// a page reads in two steps: a section, and what is in it.
pub const SECTION_TITLE: f32 = 15.0;
pub const SECTION_LINE: f32 = 22.0;

/// The size of the title of a setting's row.
pub const SETTING_TITLE: f32 = 13.0;

/// A group of settings as a card of the page: its rows on `Tone::Card`, the one thin line round it (`design::edge`, no stroke
/// and no alpha), the corners of a sheet, and `XS` of room over its first row and under its last. A row is `MD` in from the side
/// of its own (a lit row has room round its words, and the words stand `MD` from the line), and a corner that lies inside a box
/// is the corner of the box less the room between them: a panel's 14 less these 4 is the 10 of a row's wash (a `Control`).
pub fn settings_card(theme: &Theme) -> Div {
    settings_group().py(px(XS)).shaped(Form::Panel).tone(theme, Tone::Card).edge(theme, Tone::Card)
}

/// What stands over a group of a form or of a kit: its name as a title, and in a quiet line under it what the group is for (none when `about` is empty).
/// The name's own box is known to the scripts as `settings-header-NAME`. The groups of the pages of the settings stand under a small grey label
/// instead (`settings_ui::rhythm::group_label`, which keeps these probe names), where a title would read as a second title of the page (`design51`).
pub fn settings_section_header(title: impl Into<SharedString>, about: impl Into<SharedString>, theme: &Theme) -> Div {
    let (title, about) = (title.into(), about.into());
    // The names are made of the English of the title (`i18n::source`): in a Russian window the title is another word.
    let name = format!("settings-header-{}", crate::probe::slug(crate::i18n::source(&title), || "section".to_string()));
    let about_name = format!("settings-about-{}", crate::probe::slug(crate::i18n::source(&title), || "section".to_string()));
    div()
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(XS))
        .px(px(MD))
        .child(crate::probe::named(
            div()
                .text_size(px(SECTION_TITLE))
                .line_height(px(SECTION_LINE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(title),
            move || name,
        ))
        .when(!about.is_empty(), |header| {
            // The line's own box, `settings-about-NAME`, for the tests that say it is one line (`window_tests/notifications_calm.rs`).
            header.child(crate::probe::named(div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(about), move || about_name))
        })
}

// ---- the chip ----------------------------------------------------------------------------------------------------------

/// A small control with words on it: a picture before them when it has one, a chevron after them when it opens a list, and the
/// same states as an icon button. It is 24 points tall, as an icon button is, and so stands in a row with them.
#[derive(IntoElement)]
pub struct Chip {
    el: Stateful<Div>,
    id: ElementId,
    theme: Theme,
    label: SharedString,
    icon: Option<&'static str>,
    /// The picture is `ICON` (an icon button's own) and not `ICON_SMALL` (beside words): a chip with no words stands among icon buttons (`big_icon`).
    big_icon: bool,
    /// It stands in the window's frame beside buttons of it, and its picture is worn as theirs is (`chrome`).
    chrome: bool,
    chevron: bool,
    selected: bool,
    bright: bool,
    tint: Option<Hsla>,
    after: Vec<AnyElement>,
    on: Tone,
    corner: Corner,
    /// How tall it is, which says how far in its face is drawn while it is pressed (`press_inset`).
    height: f32,
    /// Where it was drawn, for its tooltip, and the words it shows (`widgets::Anchor`); the mark is drawn only when it has one.
    anchor: widgets::Anchor,
    tipped: bool,
    /// It stands in a plate (a capsule that has its own rim): while it is picked it is filled and has no line of its own along its top (`in_plate`).
    in_plate: bool,
}

/// A chip with these words on it.
pub fn chip(id: impl Into<ElementId>, label: impl Into<SharedString>, theme: Theme) -> Chip {
    let id = id.into();
    let el = div()
        .id(id.clone())
        .h(px(ICON_BUTTON))
        .px(px(SM))
        .flex_none()
        .relative()
        .flex()
        .items_center()
        .gap(px(XS))
        .shaped(Form::Chip)
        .cursor_pointer();
    Chip {
        el,
        id,
        theme,
        label: label.into(),
        icon: None,
        big_icon: false,
        chrome: false,
        chevron: false,
        selected: false,
        bright: false,
        tint: None,
        after: Vec::new(),
        on: Tone::Raised,
        corner: Form::Chip.corner(),
        height: ICON_BUTTON,
        anchor: widgets::Anchor::default(),
        tipped: false,
        in_plate: false,
    }
}

impl Chip {
    /// A picture before the words.
    pub fn icon(mut self, path: &'static str) -> Self {
        self.icon = Some(path);
        self
    }

    /// The picture is the size of an icon button's (`ICON`): a chip with no words stands among icon buttons and draws its picture as theirs are, where beside words it is `ICON_SMALL`.
    pub fn big_icon(mut self) -> Self {
        self.big_icon = true;
        self
    }

    /// It stands in the window's frame beside buttons of it (`bar_button`): its picture rests in `Theme::chrome_rest` and, once the pointer is on its box, in the quiet ink, as theirs does
    /// (`picture_inks`); open, in the text's colour. A chip that has a tint wears that.
    pub fn chrome(mut self) -> Self {
        self.chrome = true;
        self
    }

    /// A chevron after them: it opens a list.
    pub fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }

    /// Whether what it opens is open.
    pub fn selected(mut self, open: bool) -> Self {
        self.selected = open;
        self
    }

    /// It stands in a plate, a capsule that has its own rim (`Surface::plate`): while it is open it is filled and draws no line of its own along its top, which would be a second outline beside the capsule's.
    pub fn in_plate(mut self, in_plate: bool) -> Self {
        self.in_plate = in_plate;
        self
    }

    /// The words in the text's own colour and not the quieter one: what the chip says matters (a project that is known).
    pub fn bright(mut self, bright: bool) -> Self {
        self.bright = bright;
        self
    }

    /// A colour for the picture and the words (a project's).
    pub fn tint(mut self, colour: Hsla) -> Self {
        self.tint = Some(colour);
        self
    }

    /// The tone it stands on, which its fill is a step of: a pane unless it is said.
    pub fn on(mut self, tone: Tone) -> Self {
        self.on = tone;
        self
    }

    /// It is `height` points tall, with the corners of a `Control`, in place of the 24 and 6 of a chip: a chip of the bar stands at the bar's one height.
    pub fn boxed(mut self, height: f32) -> Self {
        self.el = self.el.h(px(height)).shaped(Form::Control);
        self.corner = Form::Control.corner();
        self.height = height;
        self
    }

    /// It is `height` points tall and a capsule (a `Press`), the shape of the tabs that it stands among in the strip: half its height at each end where `boxed` has the corner of a control.
    /// The room before the words is the caller's (`px`): a chip with a word on it keeps `CAPSULE_ROOM` from the end, so that the curve does not cut a letter.
    pub fn capsule(mut self, height: f32) -> Self {
        self.el = self.el.h(px(height)).shaped(Form::Press);
        self.corner = Form::Press.corner();
        self.height = height;
        self
    }
}

impl Styled for Chip {
    fn style(&mut self) -> &mut StyleRefinement {
        self.el.style()
    }
}

impl InteractiveElement for Chip {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.el.interactivity()
    }
}

impl StatefulInteractiveElement for Chip {
    /// Its tooltip stands beside it (`widgets::Anchor`), and leaves out what repeats the words on the chip.
    fn tooltip(mut self, build: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.anchor.clone().shows(self.label.clone()).hang(self.el.interactivity(), build);
        self.tipped = true;
        self
    }
}

impl ParentElement for Chip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.after.extend(elements)
    }
}

impl RenderOnce for Chip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let state = if self.selected { State::Active } else { State::Rest };
        let (colour, pointed) = match self.tint {
            Some(own) => (own, None),
            None if self.chrome => picture_inks(state, true, &theme),
            None => (ink(state, &theme), None),
        };
        // The chip's own group, which `lit_face` names the same way: it is how the picture is told that the pointer is on the chip, on any point of its box.
        let box_group = SharedString::from(format!("{}-box", self.id));
        let words = self.tint.unwrap_or(if self.selected || self.bright { theme.text } else { theme.text_dim });
        // A chevron says that it opens a list, and `selected` that the list is open.
        let gate = (self.chevron && self.tipped).then(|| list_gate(&self.anchor, self.id.clone(), self.selected, window, cx));
        let el = lit_pressed_on(self.el, self.id, self.selected, self.corner, self.on, self.height, &theme, window, cx);
        let el = if pointed.is_some() { el.group(box_group.clone()) } else { el };
        el.when_some(gate, pressed_gate)
            .when(self.selected, |el| {
                let el = el.selected_tone(&theme, if self.on == Tone::Raised { Tone::Panel } else { self.on });
                // A chip in a capsule has the capsule's rim: a lighter line along its own top would be a second one (his A1144f).
                el.children(top_edge(&theme, self.corner).filter(|_| !self.in_plate))
            })
            .children(self.icon.map(|icon| {
                let picture = if self.big_icon { glyph(icon, ICON, colour) } else { glyph(icon, ICON_SMALL, colour) };
                match pointed {
                    Some(full) => picture.group_hover(box_group, move |style| style.text_color(full)),
                    None => picture,
                }
            }))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(words)
                    .child(self.label),
            )
            .children(self.after)
            .when(self.chevron, |el| el.child(glyph(crate::assets::CHEVRON_DOWN, ICON_SMALL, theme.text_faint)))
            .children(self.tipped.then(|| self.anchor.mark()))
    }
}

// ---- the choice of a few -----------------------------------------------------------------------------------------------

/// The track that holds a row of choices (see `segment` and `SEGMENT_TRACK`): a well, `SEGMENT_TRACK` high, with its choices in it and `SEGMENT_INSET` of room at each end. A choice is a control and no
/// state or count, so the well is a rectangle with the corner of a `Control`, not a capsule.
///
/// The raised fill of the choice that is chosen belongs to the track: it is drawn under the choices, and where another is chosen it slides there
/// (`segment_glide`). It needs nothing of the places that make a row: the choice that is chosen says where it stands, and a track is known between
/// two frames by the line that made it, which is why this is `track_caller`.
#[track_caller]
pub fn segmented(theme: Theme) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(SEGMENT_TRACK))
        .px(px(SEGMENT_INSET))
        .shaped(Form::Control)
        .tone(&theme, Tone::Well)
        // On the Glass the well is see-through, so it has the line that tells where it ends: the edge of the design on its own fill, as every well has (his A1085c: it was the rim of 3 : 1, 147 of 255).
        .when(theme.glass, |track| track.edge(&theme, Tone::Well))
        .child(segment_glide::under_the_choices(theme, std::panic::Location::caller()))
        .on_children_prepainted(|_, window, _| segment_glide::close(window))
}

/// The one-point lighter line along the top edge of a raised control on the Glass (the chosen choice of a row, a chip that is picked): it
/// stands in a little from the corners so that it follows the curve and does not draw outside it. Nothing in any other look.
pub fn top_edge(theme: &Theme, corner: Corner) -> Option<Div> {
    let radius = corner.points();
    theme.glass.then(|| div().absolute().top_0().left(px(radius * 0.6)).right(px(radius * 0.6)).h(px(1.0)).bg(theme.glass_fills.top))
}

/// What the choice that is chosen is filled with: what `design::chosen` says (the tone of a panel, a step lighter on a dark look so that it is not the colour of its track)
/// and what that tone casts, with the corner of the pill (`segment_corners`). It is made for its style: the track paints it under the choices (`segment_glide`), and a choice that is chosen and
/// stands in no track paints it for itself.
fn chosen_fill(theme: &Theme) -> Div {
    div().rounded_by(segment_corners().1).tone(theme, Tone::Panel).bg(design::chosen(theme))
}

/// What the page that is open in the list of the Settings window is filled with (`SettingsView::sidebar`), `on` being the tone of the card of the list. A dark look lights it as everything that
/// is picked is lit (`design::selected`: the tone taken a step towards the text). A light look lays the text's own ink over the card instead, as a wash at the same step (`wash_of`, `SELECTED_STEP`):
/// the lit tone keeps the alpha of the panel where the Glass lets the desktop show through, and over a desktop that has the shade of that tone the plate and the card came to one grey (1.03 : 1
/// on Cursio Light in a picture of the window). Ink laid over a card is darker than the card whatever is behind it, so the plate reads the same over every desktop; on the solid card of Classic
/// the wash and the lit tone are one colour, so nothing changes there.
pub(crate) fn picked_page_fill(theme: &Theme, on: Tone) -> Hsla {
    match theme.appearance {
        crate::theme::Appearance::Light => crate::theme::wash_of(theme.text, crate::theme::SELECTED_STEP),
        crate::theme::Appearance::Dark => design::selected(theme, on),
    }
}

/// One choice in the row: the one that is chosen is raised in the track. What a click does is for the caller to add. It is as high as the track (`SEGMENT_TRACK`), so that a hand finds it, and what
/// is raised or lit under the pointer is its pill (`SEGMENT_PILL`, `segment_corners`), `SEGMENT_INSET` in from the track above and below.
///
/// The raised fill is the track's and not the choice's (`segment_glide`): the choice that is chosen only says where it stands, and its id says which it is, so a
/// track that is made with no id of its own needs none. A choice that is chosen and stands in no track fills itself, as it always did.
pub fn segment(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool, theme: Theme) -> Stateful<Div> {
    let id = id.into();
    let label: SharedString = label.into();
    let chosen = segment_glide::id_of(&id);
    let plate = ElementId::from((id.clone(), "plate"));
    let segment = div()
        .id(id)
        .relative()
        .h(px(SEGMENT_TRACK))
        .px(px(MD))
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .when(active, |segment| segment.text_color(ink(State::Active, &theme)))
        // What lights under the pointer is the pill's own size and corner, and lies under the words: the first child.
        .when(!active, |segment| segment.text_color(ink(State::Rest, &theme)).child(pill_plate(plate, &theme)))
        .children(active.then(|| segment_glide::chosen_mark(chosen, theme)))
        .child(label.clone());
    announce_choice(segment, &label, active)
}

/// The plate of a choice that is not chosen: its pill's place and corner, eased in under the pointer and pressed with the button (`eased_hover_press_tone`), a box of its own because the choice it lies in
/// is as high as the track and the pill is not.
fn pill_plate(id: ElementId, theme: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .absolute()
        .top(px(SEGMENT_INSET))
        .bottom(px(SEGMENT_INSET))
        .left_0()
        .right_0()
        .rounded_by(segment_corners().1)
        .eased_hover_press_tone(theme, Tone::Well)
}

/// One word of a row of choices that a page draws with `words_track`: what it says, the name that a script calls it by, and what resting on it tells (the one line of `widgets::tip`).
pub struct Word {
    pub label: SharedString,
    pub probe: String,
    pub tip: Option<&'static str>,
}

/// A row of choices of a few words, drawn by the recipe, for a page: the track with a choice for each word of `words`, the one at `chosen` raised in it, and a press on a choice calls `pick` with its place (also the one
/// that is chosen, as a press on a word of a track always did). Each word is known to a script by its `probe`. The track is known between two frames by the line that called this (`track_caller`).
#[track_caller]
pub fn words_track(id: impl Into<SharedString>, words: Vec<Word>, chosen: Option<usize>, theme: Theme, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Div {
    let id: SharedString = id.into();
    let pick = Rc::new(pick);
    let choices = words.into_iter().enumerate().map(|(at, word)| {
        let pick = pick.clone();
        let choice = segment((id.clone(), at), word.label, chosen == Some(at), theme).on_click(move |_: &gpui_kit::ClickEvent, window, cx| pick(at, window, cx));
        let choice = match word.tip {
            Some(words) => choice.tooltip(crate::widgets::tip(words, None, None, theme)),
            None => choice,
        };
        crate::probe::named(choice, move || word.probe)
    });
    segmented(theme).children(choices)
}

/// The track that holds a row of choices that are pictures (see `picture_choice`): the well of `segmented`, with the corners of
/// a panel because what is in it is taller than a line. It is as wide as its choices are and never wider than the room it is given: where
/// they do not all fit side by side the last ones go onto a second line, still in the order of their words (`style_cards.rs` does the same).
pub fn picture_track(theme: &Theme) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_wrap()
        .max_w_full()
        .min_w_0()
        .items_start()
        .gap(px(XS))
        .p(px(SEGMENT_INSET))
        .shaped(Form::Panel)
        .tone(theme, Tone::Well)
        .when(theme.glass, |track| track.edge(theme, Tone::Well))
}

/// One picture to choose by, with its word under it: the one that is chosen is raised in the track, as a segment is. What a
/// click does is for the caller to add. The picture is cut to the small corners, so that its edge is the colour of what is drawn
/// in it and never a line.
pub fn picture_choice(id: impl Into<ElementId>, label: &'static str, active: bool, picture: impl IntoElement, theme: &Theme) -> Stateful<Div> {
    let choice = div()
        .id(id)
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(SM))
        .p(px(SM))
        .shaped_in(Form::Control, Form::Panel.corner().points(), SEGMENT_INSET)
        .cursor_pointer()
        .when(active, |choice| choice.tone(theme, Tone::Panel).bg(design::chosen(theme)).children(top_edge(theme, Form::Control.corner())))
        .when(!active, |choice| choice.eased_hover_press_tone(theme, Tone::Well))
        .child(div().overflow_hidden().shaped(Form::Chip).child(picture))
        .child(
            div()
                .text_size(px(12.0))
                .line_height(px(16.0))
                .font_weight(if active { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .text_color(ink(if active { State::Active } else { State::Rest }, theme))
                .child(label),
        );
    announce_choice(choice, label, active)
}

/// What a screen reader says of one choice among a few: its words, then whether it is the one that is chosen, `Dark, Selected` and `Light, Not selected`. What a
/// person who sees the page reads off the raised fill, the ring or the tick, a person who does not hears in these two words, so the unchosen choices say it too and
/// are not left to be told by the silence.
pub fn choice_spoken(label: &str, chosen: bool) -> String {
    format!("{label}, {}", if chosen { tr!("Selected") } else { tr!("Not selected") })
}

/// Gives a choice to a screen reader: a radio button whose name is its words and its state (`choice_spoken`). It is for the choices that this file draws and for the
/// ones that a page makes of its own (a picture to choose by, a row of a list, an icon of a few); the library's tabs say their state themselves and are not given it
/// twice. A choice that has no words of its own (an icon, which is named by its tip) is left as it is: a name made of the state alone would tell nothing.
pub fn announce_choice<E: StatefulInteractiveElement>(choice: E, label: &str, chosen: bool) -> E {
    if label.is_empty() {
        return choice;
    }
    #[cfg(test)]
    SPOKEN.with(|list| list.borrow_mut().push((label.to_string(), chosen)));
    choice.role(Role::RadioButton).aria_label(SharedString::from(choice_spoken(label, chosen)))
}

// The choices that were given to a screen reader since the last `forget_spoken`, as `(words, chosen)` in the order they were drawn. GPUI's tree of the window for a
// screen reader cannot be read in a test, so a test asks what was said here. A window is one thread, so this is a list for each test.
#[cfg(test)]
thread_local! {
    static SPOKEN: std::cell::RefCell<Vec<(String, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The choices that `announce_choice` was given since the last `forget_spoken`.
#[cfg(test)]
pub fn spoken_choices() -> Vec<(String, bool)> {
    SPOKEN.with(|list| list.borrow().clone())
}

/// Puts the list of `spoken_choices` away, so that what a test reads is what the next frame drew.
#[cfg(test)]
pub fn forget_spoken() {
    SPOKEN.with(|list| list.borrow_mut().clear());
}

// ---- what cannot be taken back -----------------------------------------------------------------------------------------

/// The button of an act that cannot be taken back (a remove, a delete, a reset): Quiet, with the colour of danger for its words,
/// and filled with that colour only in its confirm step, the press after the first, where the words say what the next press
/// does. What the first press does is for the caller to add (it asks; it does not do).
pub fn destructive_button(id: impl Into<ElementId>, label: &'static str, confirming: bool, theme: Theme) -> Button {
    if confirming {
        widgets::button(id, label, widgets::Kind::Secondary, theme).danger()
    } else {
        widgets::button(id, label, widgets::Kind::Secondary, theme).text_color(theme.danger)
    }
}

// ---- the field ---------------------------------------------------------------------------------------------------------

/// How a field stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldState {
    Rest,
    /// It has the keyboard: the border is the lit one (`Theme::form_border_lit`, one point), and only now.
    Focused,
    /// What is in it is refused: the pocket takes a little of the red, in its fill and in its edge (`Theme::form_fill_refused`, `form_border_refused`), and the line that says why is written under it.
    Refused,
}

/// The well a text is typed in: the pocket that every field of the app is (`Surface::pocket`: `Theme::form_fill`, a dark pocket just above the window, and `Theme::form_border`
/// round it), a control tall, with the corners of one. The text field of the library goes in it bare (`field.rs`). The edge takes no room. While the keyboard is in the field the
/// edge is the lit one (`Theme::form_border_lit`, one step firmer, still one point and no ring: his A1085c, as the writing field of a Thread has had since A1037a); a refused field is
/// the same pocket with a little of the red in its fill and in its edge.
pub fn field_well(theme: &Theme, state: FieldState) -> Div {
    let well = div().h(px(CONTROL)).px(px(MD)).flex().items_center().gap(px(SM)).shaped(Form::of_height(CONTROL)).text_size(px(12.5));
    match state {
        FieldState::Rest => well.pocket(theme, false),
        FieldState::Focused => well.pocket(theme, true),
        FieldState::Refused => well.bg(theme.form_fill_refused()).edged(theme.form_border_refused()),
    }
}

/// How long the red of a refusal takes to go (b3414). It is a flash that says that this was refused just now; what stays after it is the well's own red and the line that says why.
pub const REFUSAL_FLASH: Duration = Duration::from_millis(900);

/// How much of the red is left when `done` of the flash's time has gone by: all of it at the start and none at the end, going quickly at first, as a light that is put out.
pub fn refusal_left(done: f32) -> f32 {
    (1.0 - done.clamp(0.0, 1.0)).powi(2)
}

/// The flash that lies over the well of a field that is refused (b3414): a wash of the colour of danger with a one-point ring just inside the edge, both going to nothing in `REFUSAL_FLASH`. The caller
/// makes it a child of the well (which is `relative`) for as long as the refusal stands, so it begins when the well turns red and not again until the well has been something else (`widgets::eased` keeps
/// where it began by its `id`). It has a probe name, `ID-flash`. None where motion is not wanted: the red well and the words under it are what a person sees then.
pub fn refusal_flash(id: &'static str, theme: &Theme) -> Option<AnyElement> {
    refusal_flash_when(widgets::moves(), id, theme)
}

/// `refusal_flash` with the answer of `widgets::moves` given, so that a test can say both.
pub fn refusal_flash_when(motion: bool, id: &'static str, theme: &Theme) -> Option<AnyElement> {
    if !motion {
        return None;
    }
    let theme = *theme;
    let flash = div().absolute().top_0().left_0().right_0().bottom_0().shaped(Form::of_height(CONTROL));
    let flash = crate::probe::named(flash, move || format!("{id}-flash"));
    let at = ElementId::NamedChild(Arc::new(ElementId::from(id)), "flash".into());
    Some(widgets::eased(true, flash, at, REFUSAL_FLASH, move |flash: Div, done| {
        let left = refusal_left(done);
        flash.bg(design::refusal_wash(&theme, left)).shadow(design::refusal_ring(&theme, left))
    }))
}

/// The well a shortcut is shown in, and recorded by: a field's own well (the keyed edge while the keys that are pressed are for it, the
/// red of a refusal when what it holds is not a shortcut), the key in it, and a step of tone under the pointer. What a click does
/// is for the caller to add.
pub fn key_well(id: impl Into<ElementId>, theme: &Theme, recording: bool, on: bool, valid: bool, shown: String) -> Stateful<Div> {
    let state = if recording {
        FieldState::Focused
    } else if on && !valid {
        FieldState::Refused
    } else {
        FieldState::Rest
    };
    let ink = if recording {
        theme.text
    } else if !on {
        theme.text_faint
    } else {
        theme.text
    };
    field_well(theme, state)
        .id(id)
        .flex_none()
        .min_w(px(112.0))
        .justify_center()
        .cursor_pointer()
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .when(!recording && (!on || valid), |well| well.lit_on_hover(theme))
        .child(chord(&shown, ink, KEY_MARK))
}

// ---- the Control sign ---------------------------------------------------------------------------------------------------

/// The Control sign of a chord: U+2303, the one of the four signs that every font draws as a small caret (San Francisco's too), so that
/// `^⌥C` in a key box reads as a caret and an Option sign (P2-10 of the third audit). A key chip draws it as a mark of its own, `assets::CONTROL`.
pub const CONTROL_SIGN: char = '\u{2303}';

/// How big the Control mark is where a chord is the text of a key box, of a cap and of the keys at the end of a row: the size of the
/// square it is drawn in, whose chevron is 3/4 of it wide.
const KEY_MARK: f32 = 14.0;
const CAP_MARK: f32 = 11.0;
const ASIDE_MARK: f32 = 12.0;

/// What a chord's text is made of when it is drawn: runs of text, and the Control sign between them.
#[derive(Debug, PartialEq, Eq)]
enum Piece<'a> {
    Text(&'a str),
    Control,
}

/// `text` cut at its Control signs: `⌃⌥C` is the sign and `⌥C`, and a text with no sign is one run (or nothing, when it is empty).
fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut found = Vec::new();
    let mut from = 0;
    for (at, ch) in text.char_indices() {
        if ch == CONTROL_SIGN {
            if from < at {
                found.push(Piece::Text(&text[from..at]));
            }
            found.push(Piece::Control);
            from = at + ch.len_utf8();
        }
    }
    if from < text.len() {
        found.push(Piece::Text(&text[from..]));
    }
    found
}

/// A chord as a key chip shows it: its text, with the Control sign drawn as the mark (`size` points square, in the chip's own ink) and not as a
/// letter of the font, which is a caret. A chord with no Control in it is the text, as it always was; the signs and the key beside the mark are
/// text of the chip's own size, side by side with it. Every key box, cap and aside of the window draws its chord here.
pub fn chord(text: &str, ink: Hsla, size: f32) -> AnyElement {
    if !text.contains(CONTROL_SIGN) {
        return SharedString::from(text.to_string()).into_any_element();
    }
    div()
        .flex()
        .items_center()
        .gap(px(1.0))
        .children(pieces(text).into_iter().map(|piece| match piece {
            Piece::Text(run) => div().child(SharedString::from(run.to_string())).into_any_element(),
            Piece::Control => gpui_kit::svg().path(assets::CONTROL).size(px(size)).flex_none().text_color(ink).into_any_element(),
        }))
        .into_any_element()
}

// ---- keys --------------------------------------------------------------------------------------------------------------

/// The words that a PC writes a modifier with, each followed by a plus (`Ctrl+Shift+T`): what `Chord::pc_words` writes.
const PC_MODIFIERS: [&str; 4] = ["Win", "Ctrl", "Alt", "Shift"];

/// The caps of keys written as a PC writes them: a cap for each modifier word and one for the key, the keys of one chord after another with a space between
/// (`Ctrl+K Ctrl+S`); `Ctrl++` has the plus for its key. Nothing for text with no modifier word and plus in it: a Mac's glyphs, or a key alone (`Esc`), which
/// `key_caps` reads the other way.
fn pc_caps(keys: &str) -> Option<Vec<String>> {
    let (mut caps, mut found) = (Vec::new(), false);
    for chord in keys.split_whitespace() {
        let mut rest = chord;
        while let Some(word) = PC_MODIFIERS.iter().find(|word| rest.strip_prefix(**word).is_some_and(|after| after.len() > 1 && after.starts_with('+'))) {
            caps.push((*word).to_string());
            rest = &rest[word.len() + 1..];
            found = true;
        }
        caps.push(rest.to_string());
    }
    found.then_some(caps)
}

/// What a shortcut is made of, cap by cap: each modifier (`⌃ ⌥ ⇧ ⌘`, or on a PC `Ctrl`, `Alt`, `Shift`) is a cap, and what is left is the key, one cap,
/// whether it is a letter, a symbol or a name (`Esc`, `F12`). Nothing is nothing.
pub fn key_caps(keys: &str) -> Vec<String> {
    if let Some(caps) = pc_caps(keys) {
        return caps;
    }
    let mut caps = Vec::new();
    let mut rest = String::new();
    for ch in keys.chars() {
        if matches!(ch, '\u{2303}' | '\u{2325}' | '\u{21e7}' | '\u{2318}') {
            if !rest.is_empty() {
                caps.push(std::mem::take(&mut rest));
            }
            caps.push(ch.to_string());
        } else if !ch.is_whitespace() {
            rest.push(ch);
        }
    }
    if !rest.is_empty() {
        caps.push(rest);
    }
    caps
}

/// A key cap: what one key is written as, in a small tone of its own (a step lit on what floats), in the faintest words.
pub fn key_cap(text: impl Into<SharedString>, theme: &Theme) -> Div {
    key_cap_over(text, theme.text_faint, design::hover(theme, Tone::Floating))
}

/// A key cap in the colours it is given, for where it stands on a fill of its own (the chosen row of the palette).
pub fn key_cap_over(text: impl Into<SharedString>, ink: Hsla, fill: Hsla) -> Div {
    let cap = div()
        .h(px(CAP))
        .min_w(px(CAP))
        .px(px(XS))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .shaped(Form::Chip)
        .bg(fill)
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .child(chord(&text.into(), ink, CAP_MARK));
    design::keys_line::key_signs(cap)
}

/// The keys of a shortcut as key caps, side by side. Caps are for a tooltip and for the footer of the palette, where a key is the
/// thing being told; a menu writes its keys as plain words (`menu_keys`).
pub fn keys(shortcut: &str, theme: &Theme) -> Div {
    keys_over(shortcut, theme.text_faint, design::hover(theme, Tone::Floating))
}

/// A shortcut as a menu writes it: the way a Mac does, the modifiers and the key one after the other in one piece of text
/// (`⇧⌘A`), not a cap for each; a PC's words keep their pluses (`Ctrl+Shift+A`). Nothing is nothing.
pub fn menu_keys(shortcut: &str) -> String {
    if pc_caps(shortcut).is_some() {
        return shortcut.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    key_caps(shortcut).concat()
}

/// The keys of a shortcut as key caps in the colours they are given.
pub fn keys_over(shortcut: &str, ink: Hsla, fill: Hsla) -> Div {
    div().flex_none().flex().items_center().gap(px(2.0)).children(key_caps(shortcut).into_iter().map(|cap| key_cap_over(cap, ink, fill)))
}

// ---- the menu ----------------------------------------------------------------------------------------------------------

/// What a row of a menu has besides its words.
#[derive(Clone, Default)]
pub struct MenuLook {
    /// A picture before the words (a path of the assets).
    pub icon: Option<&'static str>,
    /// The keys that do the same, at the end of the row.
    pub keys: Option<SharedString>,
    /// It ends or throws away something: the red of the theme.
    pub destructive: bool,
    /// What it will also do, in a word or two at the end of the row, before its keys (`closes tab`): plain faint words like the keys.
    pub note: Option<SharedString>,
}

/// How big what a row of a menu says at its right is: a hair under its words.
const ASIDE: f32 = 12.0;

/// What a row of a menu says at its right besides its words: its keys (`⌘V`), a count, a note. Plain words in the faintest ink, no cap
/// and no fill round them, the same size in every menu and popover, so that the eye finds the keys of any menu in one place.
pub fn menu_aside(text: impl Into<SharedString>, theme: &Theme) -> Div {
    aside_over(text, theme.text_faint)
}

/// The same aside in the ink it is given, for where it stands on a fill of its own: the row of the palette that is chosen. The palette's
/// rows write their keys and the number of a tab this way too, as the menus do; the caps are for the foot of the palette and for tooltips.
pub fn aside_over(text: impl Into<SharedString>, ink: Hsla) -> Div {
    div().flex_none().text_size(px(ASIDE)).text_color(ink).child(chord(&text.into(), ink, ASIDE_MARK))
}

/// What a line of a menu of the library holds: a picture when there is one, the words, and the keys as plain faint words at the end
/// (`menu_aside`). The menu lights the line when it is pointed at or reached by the keys, and takes the click.
pub fn menu_line(label: impl Into<SharedString>, look: MenuLook, enabled: bool, theme: Theme) -> Div {
    let words = if !enabled {
        theme.text_faint
    } else if look.destructive {
        theme.danger
    } else {
        theme.text
    };
    div()
        .w_full()
        .h(px(MENU_ROW))
        .flex()
        .items_center()
        .gap(px(SM))
        .text_size(px(12.5))
        .text_color(words)
        .children(look.icon.map(|icon| glyph(icon, ICON, if look.destructive && enabled { theme.danger } else { theme.text_dim })))
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
        .children(look.note.map(|note| menu_aside(note, &theme)))
        .children(look.keys.map(|shortcut| menu_aside(menu_keys(&shortcut), &theme)))
}

/// How far into its way a sheet or a menu is, and how far below its place, when `done` of its arrival is done.
pub fn rising(done: f32) -> (f32, f32) {
    let way = widgets::settle(done);
    (way, (1.0 - way) * RISE_SHEET)
}

/// The same for a popover or a menu: `design::motion::MENU_IN.curve` (`Curve::OUT_QUINT`), so that most of the way is made in the first
/// third of the time.
pub fn mounting(done: f32) -> (f32, f32) {
    let way = crate::design::motion::MENU_IN.curve.at(done);
    (way, (1.0 - way) * MOUNT_RISE)
}

/// What comes up over the window (the palette, a sheet) arrives: it fades in, in a moment, in its place. `id` tells it
/// from the other things that arrive. Where less motion was asked for it fades in and does not rise.
pub fn arrive(card: Div, id: &'static str) -> AnyElement {
    come_up(card, id, FADE_SHEET, rising)
}

/// What opens beside the thing that asked for it (a popover, a menu) mounts: quicker and shorter than a sheet arrives. Where motion is
/// not wanted it only fades in, and does not rise.
pub fn mount<E: Styled + IntoElement + 'static>(card: E, id: &'static str) -> AnyElement {
    come_up(card, id, MOUNT, mounting)
}

/// What `arrive` and `mount` share: the card fades in and rises, along the way `way` says, over `time`. A card is a `Div` or a `Stateful<Div>`: the probe reads its motion off either.
fn come_up<E: Styled + IntoElement + 'static>(card: E, id: &'static str, time: Duration, way: fn(f32) -> (f32, f32)) -> AnyElement {
    // Less motion keeps the fade and drops the rise: the card comes up clear and stays in its place (b3406).
    if !widgets::moves() {
        return widgets::eased(widgets::fades(), card, id, time, move |card, done| card.opacity(way(done).0));
    }
    widgets::eased(true, card, id, time, move |card, done| {
        let (clear, below) = way(done);
        card.opacity(clear).mt(px(below))
    })
}

/// The frame that a menu of the library is given from outside: the corner and the three layers of step 1 (`design::POP`), no fill and no ring. The library's own menu has a fill and
/// draws a ring and two thin shadows of its own, and there is no way to turn them off from outside (`popover_style` is called by `PopupMenu::render` whatever the theme says, and a
/// clip would leave a dark wedge at each rounded corner), so a menu in this wrapper shows ITS ring and layers and these three under them. The halo is the tight one of a step and
/// no longer the far one of a sheet; the stack of the two is what a wrapper cannot take away (`build166_surfaces_halo_menus`, s6 and s7). On Windows the frame also has the
/// line that a Windows menu has round it (`pop_wrapper_as`); `edge` is the colour of that line and is not read anywhere else.
pub fn pop_wrapper(dark: bool, edge: Hsla) -> Div {
    pop_wrapper_as(crate::caption::windows_window(), dark, edge)
}

/// `pop_wrapper` for a window that is a Windows one (`windows`) or is not, so that a test says both.
///
/// A Windows menu has a line round it, one pixel in the hairline of what floats (`edge`: `design::edge` of `Tone::Floating`, or `design::popover_edge` where a menu is drawn with
/// no `Theme` of ours at hand). The library's own ring is ten per cent of the text laid over the shadows and does not read as a line there, so a menu looked like a soft smudge with
/// no edge. The line is a border of the wrapper: GPUI paints a border after what is inside (`Style::paint`), so it lies over the menu's own edge, in the pixel where the menu's ring
/// is, and the wrapper takes that pixel of room at each side. Every menu and list that stands in this wrapper has it and none has a line of its own, so there is no second style.
/// A Mac and a Linux get the frame as it was, byte for byte.
pub(crate) fn pop_wrapper_as(windows: bool, dark: bool, edge: Hsla) -> Div {
    // The corner is the one of the step's form (`design::POP.form`, a `Popup`): `pop_wrapper_tests` holds the two together.
    let frame = div().shaped(design::POP.form).shadow(design::POP.shadow.cast_in(dark));
    if windows { frame.border_1().border_color(edge) } else { frame }
}

/// A menu of the library drawn with the corner of the family it floats in. The library fills its menu with the theme's own `radius`, which `tune` makes a Control's (a button, a field and a row
/// of a list are drawn by that one), while the frame round it (`pop_wrapper`) and every other menu of ours are a `Popup`'s: the fill was drawn six points less round than its own frame and
/// than the model's popover beside it. This holds the theme's radius at a Popup's for as long as the library renders the menu, which is in the layout of this element,
/// and gives it back at once, so that nothing else the library draws in that frame (a row, a switch) is changed. The theme is written through `global_mut`, not `update`: nothing is
/// refreshed and no colour is touched.
pub struct PopupCorner {
    menu: AnyView,
}

impl PopupCorner {
    pub fn new(menu: impl Into<AnyView>) -> Self {
        PopupCorner { menu: menu.into() }
    }
}

/// The radius the library is to draw a menu with, as the theme of the library has it when `tune` has been run: the corner of a Popup.
fn popup_radius() -> Pixels {
    px(Form::Popup.corner().points())
}

impl IntoElement for PopupCorner {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl gpui_kit::Element for PopupCorner {
    type RequestLayoutState = (AnyElement, menu_rules::Rows);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&gpui_kit::GlobalElementId>, _: Option<&gpui_kit::InspectorElementId>, window: &mut Window, cx: &mut App) -> (gpui_kit::LayoutId, Self::RequestLayoutState) {
        let held = std::mem::replace(&mut gpui_kit::component::Theme::global_mut(cx).radius, popup_radius());
        // The rows of the menu say where they stand as it is laid out, for the lines between its groups (`menu_rules`).
        let (rows, before) = menu_rules::lay_out_begin();
        let mut menu = self.menu.clone().into_any_element();
        let layout = menu.request_layout(window, cx);
        menu_rules::lay_out_end(before);
        gpui_kit::component::Theme::global_mut(cx).radius = held;
        (layout, (menu, rows))
    }

    fn prepaint(&mut self, _: Option<&gpui_kit::GlobalElementId>, _: Option<&gpui_kit::InspectorElementId>, _: Bounds<Pixels>, (menu, _): &mut Self::RequestLayoutState, window: &mut Window, cx: &mut App) {
        menu.prepaint(window, cx);
    }

    fn paint(&mut self, _: Option<&gpui_kit::GlobalElementId>, _: Option<&gpui_kit::InspectorElementId>, bounds: Bounds<Pixels>, (menu, rows): &mut Self::RequestLayoutState, _: &mut (), window: &mut Window, cx: &mut App) {
        menu.paint(window, cx);
        menu_rules::paint_rules(rows, bounds, window, cx);
    }
}

/// Where the menus of the window and its palette lie among the deferred layers: over the cards that a Thread docks over its field (`foot_card`: what runs, what is asked; they are
/// deferred at the default 0) and over the card of a row (`workspace::beside_card::CARD_PRIORITY`, 1), under the kit's own popups and the submenus of a menu (`POPUP_PRIORITY` and
/// one more) and the tips. A menu in the tree's own order was painted before every deferred layer, so the card of what a Thread had left running stood over the middle of the
/// pane's menu and took the presses that were meant for its lines.
pub const MENU_PRIORITY: usize = 2;

/// A menu of the library where it was asked for, over the whole window: what is behind it takes no clicks, and a click on the
/// layer is a click "anywhere else" (`away`). It floats as a menu does (`pop_wrapper`: the corner and the three layers of step 1 round the library's own frame),
/// comes in as a menu does (`mount`), and is kept inside the window. It is drawn at `MENU_PRIORITY`, over the cards of a Thread's field.
pub fn popup_layer(id: &'static str, menu: &Entity<PopupMenu>, at: (f32, f32), away: MenuDismiss) -> AnyElement {
    popup_layer_from(id, menu, at, gpui_kit::Anchor::TopLeft, away)
}

/// `popup_layer` for a menu whose `corner` stands at `at`: the upper left one hangs the menu from the point as `popup_layer` does, a lower one stands the menu ON the point and lets
/// it rise (the menu of a button at the foot of the window, where nothing is under it: his A858, the one menu in the foot of the list). The window keeps it inside either way.
pub fn popup_layer_from(id: &'static str, menu: &Entity<PopupMenu>, at: (f32, f32), corner: gpui_kit::Anchor, away: MenuDismiss) -> AnyElement {
    PopupLayer { id, menu: menu.clone(), at, corner, away }.into_any_element()
}

/// What `popup_layer` is made of when it is drawn, which is when the family of the window is known (the shadow of what floats
/// is the deeper on a dark one).
#[derive(IntoElement)]
struct PopupLayer {
    id: &'static str,
    menu: Entity<PopupMenu>,
    at: (f32, f32),
    corner: gpui_kit::Anchor,
    away: MenuDismiss,
}

impl RenderOnce for PopupLayer {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let library = gpui_kit::component::Theme::global(cx);
        let dark = library.mode.is_dark();
        let edge = design::popover_edge(library.popover, library.popover_foreground);
        let (away_left, away_right) = (self.away.clone(), self.away);
        let (id, at, menu, corner) = (self.id, self.at, self.menu, self.corner);
        gpui_kit::deferred(
            div()
                .id(id)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(MouseButton::Left, move |_, window, cx| away_left(window, cx))
                .on_mouse_down(MouseButton::Right, move |_, window, cx| away_right(window, cx))
                .child(
                    anchored().anchor(corner).position(point(px(at.0), px(at.1))).snap_to_window_with_margin(px(SM)).child(mount(
                        // The library draws its own ring and two thin shadows on its menu and cannot be told not to: the wrapper adds the corner and the three layers of step 1.
                        pop_wrapper(dark, edge).child(crate::probe::named(div().child(PopupCorner::new(menu)), move || id.to_string())),
                        id,
                    )),
                ),
        )
        .with_priority(MENU_PRIORITY)
    }
}

/// The fill of the one thing to do when it is pointed at and when it is pressed (`design::pressable`).
pub use crate::design::pressable as deep_states;

/// Has the component library draw to the scale: a control takes the corners of a `Control`, a popover and a dialog those of a `Popup`. A MENU of the library is filled with `radius` too, the
/// Control's, and `PopupCorner` lifts it to a Popup's for the length of the menu's layout (the library has one radius for a button and for a menu, and a Popup is what a menu is).
/// Called after the library's colours are painted (`theme::apply_component_theme`).
pub fn tune(cx: &mut App) {
    gpui_kit::component::Theme::update(cx, |theme| {
        theme.radius = px(Form::Control.corner().points());
        theme.radius_lg = px(Form::Popup.corner().points());
    });
}

// ---- the keyboard -----------------------------------------------------------------------------------------------------

/// THE rule of the arrow keys, for a list, a menu, a row of choices, a tree and a grid alike: an arrow goes one place on, and from the last
/// place it comes round to the first (from the first, up and left come round to the last); Home and End go to the first and the last. A
/// key that is HELD does not come round: it stops at the end, so that what happens as the keys move (a row of choices that is applied as
/// it is walked) is not cycled and applied again by a finger that stays on the key. `None` is a key that is not of the walk, left to who
/// else may use it; an `at` past the end is the last place. Where the places are laid out in two ways (the cards of a grid) the caller
/// finds the neighbour its own way and goes round the same way, as `overview::step` does.
pub fn walk(key: &str, at: usize, count: usize, held: bool) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let at = at.min(last);
    match key {
        "down" | "right" if at < last => Some(at + 1),
        "down" | "right" => Some(if held { last } else { 0 }),
        "up" | "left" if at > 0 => Some(at - 1),
        "up" | "left" => Some(if held { 0 } else { last }),
        "home" => Some(0),
        "end" => Some(last),
        _ => None,
    }
}

/// How far PageUp and PageDown go in a list that does not know how many rows its room shows: ten places. A list that does (the one search shows eight rows) says its own number.
pub const PAGE: usize = 10;

/// THE rule of the page keys, for a list, a tree and a menu alike: PageDown goes `page` places on and PageUp as many back, and both STOP at the ends: a page never comes round as an arrow does (`walk`),
/// so a person who pages down a long list is left at its last place and not thrown to its first. `None` is a key that is not a page key (or a list of none); an `at` past the end is the last place.
pub fn walk_page(key: &str, at: usize, count: usize, page: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let at = at.min(last);
    match key {
        "pagedown" => Some((at + page).min(last)),
        "pageup" => Some(at.saturating_sub(page)),
        _ => None,
    }
}

/// The key context of a stop of the Tab key that is a control of the library: a button of the library keeps its own focus handle, so the
/// window cannot ask it who it is, and `stop_context("chat-attach")` on the control puts `stop=chat-attach` on the keyboard's path, which
/// `stop_here` reads. No key is bound in it: it is there so that a test and a script can say where the keyboard is.
pub fn stop_context(name: impl Into<SharedString>) -> gpui_kit::KeyContext {
    let mut context = gpui_kit::KeyContext::default();
    context.add("Stop");
    context.set("stop", name);
    context
}

/// The name of the stop that has the keyboard (`stop_context`, `key_stop`), when it is on one, from the innermost.
/// It is read from the last frame that was drawn, and a window's first frame has none (GPUI indexes a tree that has no node), so asked from a render in that frame it says `None`.
/// GPUI has no way to ask whether a frame was drawn but the panic of this asking, which is caught here and which the window's log and crash file say nothing of (`window_log::catch_quietly`).
pub fn stop_here(window: &Window) -> Option<String> {
    let stack = crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(|| window.context_stack())).ok()?;
    stack.iter().rev().find_map(|context| context.get("stop")).map(|name| name.to_string())
}

/// A clickable element made a stop of the Tab key: it keeps `handle` from one frame to the next (so that the keyboard stays on it), it is
/// pressed by Enter and Space as by a click (GPUI does that for a focused element with a click listener), and it has the one ring, grey,
/// drawn only for a key and never for the pointer. `name` is what `stop_here` says of it.
pub fn key_stop(element: Stateful<Div>, handle: &gpui_kit::FocusHandle, name: impl Into<SharedString>, theme: &Theme) -> Stateful<Div> {
    let theme = *theme;
    element
        .track_focus(handle)
        .tab_stop(true)
        .key_context(stop_context(name))
        .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
        // A press of the pointer does not move the keyboard: the field keeps it, as it does for a button of the library (GPUI would
        // otherwise focus an element that tracks a handle when it is pressed, and what is typed next would go nowhere).
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

/// Whether the ring of 3 : 1 is drawn round something that has the keyboard (`focused`): only when a KEY was the last input (`by_key`, `Window::last_input_was_keyboard`). It is GPUI's
/// `focus_visible` rule (what `key_stop` uses) worked out by hand for the places that cannot give the style to the element that tracks the handle: a thing that was pressed with the
/// pointer has been pointed at, and the ring that says where Tab stands is not drawn round it (his A1085c).
pub fn ring_shown(focused: bool, by_key: bool) -> bool {
    focused && by_key
}

// ---- the select ---------------------------------------------------------------------------------------------------------

/// How wide the chip of a select is at the least and at the most, in points: a short word and its chevron fill the least, and a value
/// that is longer is cut at the most (omp's own sheet keeps its 168). The chip stands at the right of a row of the settings, where a
/// control of more than 260 points (`settings_ui/window_tests/row_kit.rs`) takes the room of the sentence.
pub const SELECT_LEAST: f32 = 96.0;
pub const SELECT_MOST: f32 = 160.0;
/// The side of the small thing that may stand before the words of the chip and of each row of the list (`Select::leading`: the swatch of a
/// look). A chip that has one is as much wider at the most as the thing and its gap.
pub const SELECT_LEAD: f32 = 16.0;
/// From this many words a choice is a select and not a track: a track of four words is 255 to 376 points.
pub const SELECT_FROM: usize = 4;
/// The widest the list under a chip is, so that a long word does not make it a sheet of its own.
const SELECT_LIST_MOST: f32 = 300.0;
/// How far the list is from its chip, and how far it keeps from the edge of what it has to stay in.
const SELECT_GAP: f32 = 4.0;
const SELECT_EDGE: f32 = SM;
/// The room inside the card of the list, over its first row and under its last (`workspace::popover_kit::PAD`).
const SELECT_PAD: f32 = 6.0;
/// How many rows the list shows before it scrolls, and how few it is given however little room there is.
const SELECT_ROWS: usize = 8;
const SELECT_LEAST_ROWS: usize = 3;

/// How tall the card of a list of `rows` rows is, in points of design.
fn select_height(rows: usize) -> f32 {
    rows as f32 * MENU_PITCH + 2.0 * SELECT_PAD
}

/// Which side of its chip a list opens on, and how tall it may be there: under the chip when it fits, else over it when it fits there,
/// else on the side that has more room, cut to it (the list then scrolls) but never to less than `least`. Everything is in one unit, the
/// window's points: `wanted` is what the whole list takes, `below` and `above` the room each side has.
pub fn select_side(wanted: f32, least: f32, below: f32, above: f32) -> (bool, f32) {
    if wanted <= below {
        (true, wanted)
    } else if wanted <= above {
        (false, wanted)
    } else if below >= above {
        (true, below.max(least).min(wanted))
    } else {
        (false, above.max(least).min(wanted))
    }
}

/// `select_side` for a list that is asked to stay in a page (`Select::within`): the page's room is used where either side of it holds the whole list;
/// where neither does (a narrow window leaves a page a hand high, and a chip at its foot has two fingers of it under and over), the list goes by the
/// room of the window, where it is drawn over what is round the page, as a menu is, and is whole there. It is cut only when the window cannot hold
/// it either. Each room is `(below, above)` the chip. Where there is no page, the two rooms are one and this is `select_side`.
pub fn select_place(wanted: f32, least: f32, page: (f32, f32), window: (f32, f32)) -> (bool, f32) {
    if wanted <= page.0 {
        (true, wanted)
    } else if wanted <= page.1 {
        (false, wanted)
    } else {
        select_side(wanted, least, window.0, window.1)
    }
}

/// What a select keeps from one frame to the next.
struct SelectState {
    /// Whether its list is open, and the row the keys are on (which is also the row that the pointer is on).
    open: bool,
    cursor: usize,
    /// Where its chip stood in the frame before: the list is put by it.
    chip: Option<Bounds<Pixels>>,
    /// The keyboard's handle when the caller has not given one of its own, and the list's scroll.
    focus: FocusHandle,
    scroll: ScrollHandle,
}

/// The face of a choice that opens a list: the well of a field (the corners of a control, the edge of the design), the value, and a chevron
/// at its end, as omp's own sheet draws its choice. It is a control tall and `SELECT_LEAST` to `SELECT_MOST` wide, a step of tone under the
/// pointer and a step of tone while its list is open. It never draws the ring for being open (his A1085c: a click opens the list, and a click draws no ring): the ring is
/// the keyboard's, and `key_stop` draws it round a chip that has the keyboard. What a press does is for the caller to add.
pub fn select_chip(id: impl Into<ElementId>, value: impl Into<SharedString>, open: bool, theme: &Theme) -> Stateful<Div> {
    chip_face(id, value, open, assets::CHEVRON_DOWN, theme)
}

/// The same face for a line that opens a place under it and not a list (`Name it` on the Computers page): the chevron says which way
/// it goes, and it is not lit while it is open, since what opens is not a list that has the keyboard.
pub fn fold_chip(id: impl Into<ElementId>, value: impl Into<SharedString>, open: bool, theme: &Theme) -> Stateful<Div> {
    chip_face(id, value, false, if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, theme)
}

fn chip_face(id: impl Into<ElementId>, value: impl Into<SharedString>, open: bool, chevron: &'static str, theme: &Theme) -> Stateful<Div> {
    chip_face_led(id, None, value, open, chevron, theme)
}

/// The face of a choice, with a small thing before its value when there is one (`Select::leading`): the chip may then be as much wider as
/// the thing and its gap, so that the word keeps the room it has without one.
fn chip_face_led(
    id: impl Into<ElementId>,
    lead: Option<Div>,
    value: impl Into<SharedString>,
    open: bool,
    chevron: &'static str,
    theme: &Theme,
) -> Stateful<Div> {
    let word = div().min_w_0().truncate().text_color(theme.text).child(value.into());
    let extra = if lead.is_some() { SELECT_LEAD + SM } else { 0.0 };
    // An open list is told by the lit edge that a pointer on the chip gives, never by the ring, which is for a key (`key_stop`).
    field_well(theme, if open { FieldState::Focused } else { FieldState::Rest })
        .id(id)
        .relative()
        .flex_none()
        .min_w(px(SELECT_LEAST))
        .max_w(px(SELECT_MOST + extra))
        .justify_between()
        .cursor_pointer()
        .lit_on_hover(theme)
        .child(match lead {
            Some(lead) => div().min_w_0().flex().items_center().gap(px(SM)).overflow_hidden().child(lead).child(word),
            None => word,
        })
        .child(glyph(chevron, ICON_SMALL, theme.text_faint))
}

/// A choice of four words or more: a chip with the value, and a short list that opens under it (or over it) with the chosen one ticked.
/// A track of that many words is 255 to 376 points and takes the room of the sentence of its row; the chip is 96 to 160, whatever the
/// words, so every row has the pitch of its sentence. Up and Down open the list from the chip and walk it (by `walk`: round, and Home and
/// End), Return and Space take the row the keys are on, Escape puts the list away and leaves the keyboard on the chip (and so does a press
/// beside it), Tab leaves for the next stop. `name` is what a script calls it: the chip is `select-NAME`, the list `select-NAME-list`, and
/// each row keeps the name that its word had in a track, `NAME-WORD`. `on_pick` is told the index of the row that was taken.
pub fn select(
    name: &'static str,
    options: Vec<SharedString>,
    chosen: Option<usize>,
    theme: Theme,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Select {
    Select { name, options, chosen, theme, on_pick: Rc::new(on_pick), within: None, focus: None, leading: None, empty: None }
}

/// The words on the chip of a select: those of the option that is chosen, and `empty` where none is, so that a chip that has no choice does not stand blank.
fn chip_words(options: &[SharedString], chosen: Option<usize>, empty: Option<&SharedString>) -> SharedString {
    chosen.and_then(|at| options.get(at)).or(empty).cloned().unwrap_or_default()
}

/// What a select does with the index of the row that was taken.
type Picked = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// What a select puts before the words of the option at an index.
type Leading = Rc<dyn Fn(usize) -> AnyElement>;

/// What `select` is made of when it is drawn, which is when its keyed state is known.
#[derive(IntoElement)]
pub struct Select {
    name: &'static str,
    options: Vec<SharedString>,
    chosen: Option<usize>,
    theme: Theme,
    on_pick: Picked,
    within: Option<Bounds<Pixels>>,
    focus: Option<FocusHandle>,
    leading: Option<Leading>,
    empty: Option<SharedString>,
}

impl Select {
    /// What the chip says while no option is chosen (a row that is lit in another row of the same setting): without it the chip has no words.
    pub fn empty(mut self, words: impl Into<SharedString>) -> Self {
        self.empty = Some(words.into());
        self
    }

    /// A small thing before the words of each option, `SELECT_LEAD` points to a side: on the chip for the option that is chosen and on each
    /// row of the list. The chip's is called `select-NAME-lead` and a row's `NAME-WORD-lead` to a script.
    pub fn leading(mut self, lead: impl Fn(usize) -> AnyElement + 'static) -> Self {
        self.leading = Some(Rc::new(lead));
        self
    }

    /// The room its list stays inside (in the settings, the page under its head): it opens under the chip, or over it where that has more
    /// room. Where neither side of the page holds the whole list (a chip at the foot of a page in a window that is not tall), the window's
    /// room is used, so that the list is whole and not cut to two fingers of the page (`select_place`). Where it is not said, or is not
    /// laid out yet, the window is the room.
    pub fn within(mut self, room: Bounds<Pixels>) -> Self {
        self.within = Some(room).filter(|room| room.size.width > px(0.0) && room.size.height > px(0.0));
        self
    }

    /// The handle of a stop that the caller keeps, so that the caller knows who has the keyboard.
    pub fn stop(mut self, focus: FocusHandle) -> Self {
        self.focus = Some(focus);
        self
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Select { name, options, chosen, theme, on_pick, within, focus, leading, empty } = self;
        let child = |part: &'static str| ElementId::NamedChild(Arc::new(ElementId::from(name)), part.into());
        let state = window.use_keyed_state(child("select"), cx, |_, cx| SelectState {
            open: false,
            cursor: 0,
            chip: None,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        });
        let count = options.len();
        let (open, cursor, chip_at, own, scroll) = {
            let state = state.read(cx);
            (state.open && count > 0, state.cursor.min(count.saturating_sub(1)), state.chip, state.focus.clone(), state.scroll.clone())
        };
        // GPUI reads whether a tracked handle is a stop of the Tab key from the handle itself (the element's own `tab_stop` is for the handle it
        // makes), and a handle that the caller made with `cx.focus_handle()` is not one: the chip would be passed over by Tab.
        let handle = focus.unwrap_or(own).tab_stop(true);
        let value = chip_words(&options, chosen, empty.as_ref());

        let put_away = {
            let state = state.clone();
            move |cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.open = false;
                    cx.notify();
                })
            }
        };
        let open_it = {
            let state = state.clone();
            move |cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.open = true;
                    state.cursor = chosen.unwrap_or(0);
                    state.scroll.scroll_to_item(state.cursor);
                    cx.notify();
                })
            }
        };

        // The thing that leads the option that is chosen stands on the chip, in a box of its own that a script can find.
        let lead_on_chip = leading.as_ref().zip(chosen).map(|(lead, at)| {
            crate::probe::named(div().flex_none().size(px(SELECT_LEAD)).child((**lead)(at)), move || format!("select-{name}-lead"))
        });
        let face = match lead_on_chip {
            Some(lead) => chip_face_led(child("chip"), Some(lead), value, open, assets::CHEVRON_DOWN, &theme),
            None => select_chip(child("chip"), value, open, &theme),
        };
        let chip = key_stop(face, &handle, name, &theme)
            .on_click({
                let (state, handle, on_pick, put_away, open_it) = (state.clone(), handle.clone(), on_pick.clone(), put_away.clone(), open_it.clone());
                move |_, window, cx| {
                    if state.read(cx).open {
                        // Only a key gets here while the list is open (what lies over the window takes the pointer): Return and Space take
                        // the row that the keys are on, and on the word that is chosen already they only put the list away.
                        let at = state.read(cx).cursor;
                        put_away(cx);
                        if Some(at) != chosen {
                            on_pick(at, window, cx);
                        }
                    } else {
                        window.focus(&handle, cx);
                        open_it(cx);
                    }
                }
            })
            .on_key_down({
                let (state, put_away, open_it) = (state.clone(), put_away.clone(), open_it);
                move |event: &KeyDownEvent, _, cx| {
                    let key = event.keystroke.key.as_str();
                    let held = &event.keystroke.modifiers;
                    let open = state.read(cx).open;
                    if open && key == "tab" {
                        // The keyboard moves on (Shift goes back); the list is put away if this key reaches the chip (the window test saw GPUI's
                        // own focus action take Tab first, and the list stayed open).
                        put_away(cx);
                        return;
                    }
                    if held.control || held.alt || held.platform || held.shift {
                        return;
                    }
                    if !open {
                        // The chip at rest: an arrow up or down opens the list, as the popup button of the system does.
                        if matches!(key, "up" | "down") && !event.is_held {
                            open_it(cx);
                            cx.stop_propagation();
                        }
                        return;
                    }
                    if key == "escape" {
                        put_away(cx);
                        cx.stop_propagation();
                    } else if let Some(to) = walk(key, state.read(cx).cursor, count, event.is_held) {
                        state.update(cx, |state, cx| {
                            state.cursor = to;
                            state.scroll.scroll_to_item(to);
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                }
            })
            .child({
                let state = state.clone();
                gpui_kit::canvas(
                    move |bounds, _, cx| state.update(cx, |state, _| state.chip = Some(bounds)),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full()
            });
        let chip = crate::probe::named(chip, move || format!("select-{name}"));

        if !open {
            return chip.into_any_element();
        }

        // Where the list goes: under the chip, its right edge on the chip's, or over it where there is not the room under it. The room and
        // the chip are in the window's points; the list's own sizes are in design points and are made so (`lens`) to be told against them.
        let viewport = window.viewport_size();
        let shown = count.min(SELECT_ROWS);
        let (below, tall) = match chip_at {
            Some(chip) => {
                let gap = crate::scale::lens(SELECT_GAP + SELECT_EDGE);
                let around = |room: Bounds<Pixels>| (f32::from(room.bottom() - chip.bottom()) - gap, f32::from(chip.top() - room.top()) - gap);
                let of_window = around(Bounds::new(point(gpui_kit::px(0.0), gpui_kit::px(0.0)), viewport));
                let of_page = within.map_or(of_window, around);
                select_place(crate::scale::lens(select_height(shown)), crate::scale::lens(select_height(SELECT_LEAST_ROWS)), of_page, of_window)
            }
            None => (true, crate::scale::lens(select_height(shown))),
        };
        let wide = chip_at.map_or(0.0, |chip| crate::scale::design(f32::from(chip.size.width)));
        let rows = options.iter().enumerate().map(|(ix, label)| {
            let slug = crate::probe::slug(label, || ix.to_string());
            let (state, on_pick, put_away) = (state.clone(), on_pick.clone(), put_away.clone());
            // What a screen reader says of the row is its words and whether it is the one that is chosen (`announce_choice`), as the tick says it to the eye.
            let row = div()
                .id(ElementId::NamedChild(Arc::new(child("row")), ix.to_string().into()))
                .flex_none()
                .w_full()
                .h(px(MENU_PITCH))
                .px(px(SM))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(SM))
                .shaped(Form::Chip)
                .cursor_pointer()
                .text_size(px(12.5))
                .text_color(theme.text)
                .hover_tone(&theme, Tone::Floating)
                .pressed_tone(&theme, Tone::Floating)
                .when(ix == cursor, |row| row.selected_tone(&theme, Tone::Floating))
                // The row the pointer is on is the row the keys are on, so that one row is lit and Return takes the one that is.
                .on_hover({
                    let state = state.clone();
                    move |on, _, cx| {
                        if *on && state.read(cx).cursor != ix {
                            state.update(cx, |state, cx| {
                                state.cursor = ix;
                                cx.notify();
                            });
                        }
                    }
                })
                .on_click(move |_, window, cx| {
                    put_away(cx);
                    on_pick(ix, window, cx);
                })
                .child(match leading.as_ref() {
                    Some(lead) => div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(SM))
                        .child(crate::probe::named(div().flex_none().size(px(SELECT_LEAD)).child((**lead)(ix)), {
                            let slug = slug.clone();
                            move || format!("{name}-{slug}-lead")
                        }))
                        .child(div().min_w_0().truncate().child(label.clone())),
                    None => div().min_w_0().truncate().child(label.clone()),
                })
                .when(Some(ix) == chosen, |row| {
                    row.child(crate::probe::named(div().flex_none().child(glyph(assets::CHECK, ICON_SMALL, theme.text)), move || format!("select-{name}-tick")))
                });
            crate::probe::named(announce_choice(row, label, Some(ix) == chosen), move || format!("{name}-{slug}"))
        });
        let area = div()
            .id(child("area"))
            .max_h(px(crate::scale::design(tall)))
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .flex()
            .flex_col()
            .p(px(SELECT_PAD))
            .children(rows);
        let card = widgets::card(theme)
            .min_w(px(wide))
            .max_w(px(SELECT_LIST_MOST))
            .shaped(design::POP.form)
            .edge(&theme, Tone::Floating)
            // A press on the card is the card's: the layer under it must not hear it and put it away.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(widgets::scrolling(area, &scroll).flex_none());
        let (away_left, away_right) = (put_away.clone(), put_away);
        let scrim = gpui_kit::deferred(anchored().position(point(gpui_kit::px(0.0), gpui_kit::px(0.0))).child(
            div()
                .id(child("scrim"))
                .w(viewport.width)
                .h(viewport.height)
                .occlude()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    away_left(cx);
                    cx.stop_propagation();
                })
                .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                    away_right(cx);
                    cx.stop_propagation();
                }),
        ))
        .with_priority(2);
        let list = gpui_kit::deferred(
            anchored()
                .anchor(if below { gpui_kit::Anchor::TopRight } else { gpui_kit::Anchor::BottomRight })
                .snap_to_window_with_margin(px(SELECT_EDGE))
                .child(mount(crate::probe::named(card, move || format!("select-{name}-list")), "select-menu")),
        )
        .with_priority(2);
        // A point at the chip's right edge, a little under it or over it: what is anchored takes it for its corner.
        let corner = div().absolute().right_0().w(gpui_kit::px(0.0)).h(gpui_kit::px(0.0));
        let corner = if below { corner.top(px(CONTROL + SELECT_GAP)) } else { corner.top(px(-SELECT_GAP)) };
        chip.child(corner.child(scrim).child(list)).into_any_element()
    }
}

// The kit of the rich cards: one row, one label of a section, one hairline and the block that holds a few facts (`design39`), and the card of one agent's plan limits that is made of it.
pub mod card_kit;
pub mod limits_card;
// The drop-down of a button in the frame and the arrival of every other menu (his A994 on b1696).
pub mod dropdown;
pub use dropdown::DropdownFramed;
// The raised fill of the chosen choice of a row, which slides to the next one that is chosen (`segmented`, `segment`).
mod segment_glide;
// The fill of what is pointed at, eased in and out over the pointer's coming and going (`Surface::eased_hover_tone`).
mod hover_fade;
pub use hover_fade::{LitNow, cover_plate, cover_veil, fade_hover, fade_hover_telling, fade_hover_with};
// The line between two groups of a menu of the library, and the row that says where it stands so that the line can be drawn (`PopupCorner`).
mod menu_rules;
pub use menu_rules::{MOST_IN_A_GROUP, balanced, grouped, menu_item, menu_rule_line};
// The fill of a pressed button or chip, painted a little smaller than the control by hand, as GPUI lays no box on a fraction of a point (b3417).
mod press_face;
#[cfg(test)]
#[path = "controls/segment_glide_tests.rs"]
mod segment_glide_tests;
#[cfg(test)]
#[path = "controls/corner_tests.rs"]
mod corner_tests;
#[cfg(test)]
#[path = "controls/select_tests.rs"]
mod select_tests;
// The line round a text field that has the keyboard, and round one that has not (his A1085c).
#[cfg(test)]
#[path = "controls/field_edge_tests.rs"]
mod field_edge_tests;
#[cfg(test)]
#[path = "controls/keys_tests.rs"]
mod keys_tests;
#[cfg(test)]
#[path = "controls/control_sign_tests.rs"]
mod control_sign_tests;
#[cfg(test)]
#[path = "controls/states_look_tests.rs"]
mod states_look_tests;
#[cfg(test)]
#[path = "controls/failed_copy_tests.rs"]
mod failed_copy_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "controls/failed_copy_window_tests.rs"]
mod failed_copy_window_tests;
#[cfg(test)]
#[path = "controls/hostile_tests.rs"]
mod hostile_tests;
// The ink that an icon button of the frame wears at rest and once pointed at (build128, b674).
#[cfg(test)]
#[path = "controls/chrome_rest_tests.rs"]
mod chrome_rest_tests;
#[cfg(test)]
#[path = "controls/pop_wrapper_tests.rs"]
mod pop_wrapper_tests;
// The corner that the library's own menus are drawn with (`PopupCorner`) and the one table of what floats.
#[cfg(all(test, feature = "offscreen"))]
#[path = "controls/popup_corner_tests.rs"]
mod popup_corner_tests;
// The chosen choice of a row, the row of a menu, the page of the Settings and the ring of a picked colour, each read against what it stands on in every look (fix433).
#[cfg(test)]
#[path = "controls/chosen_tests.rs"]
mod chosen_tests;
// The drop-down of a button has the frame and the arrival of every menu, and the library's own is asked for nowhere (his A994 on b1696).
#[cfg(test)]
#[path = "controls/dropdown_tests.rs"]
mod dropdown_tests;
// The fill of what is pointed at comes and goes: the model of the level, and what a window draws of it.
#[cfg(test)]
#[path = "controls/hover_fade_tests.rs"]
pub(crate) mod hover_fade_tests;
// `stop_here` asked while the first frame of a window is drawn, when no frame stands to be asked (b3765).
#[cfg(all(test, feature = "offscreen"))]
#[path = "controls/stop_first_frame_window_tests.rs"]
mod stop_first_frame_window_tests;
// PageDown and PageUp in every list of the window go ten rows and stop at the ends: one rule for the lists (b1850, D5).
#[cfg(test)]
#[path = "controls/page_keys_tests.rs"]
mod page_keys_tests;
// What a screen reader is told of a choice among a few: its words and whether it is the one that is chosen.
#[cfg(test)]
#[path = "controls/spoken_choice_tests.rs"]
mod spoken_choice_tests;
// A pressed chip or icon button is drawn a little smaller (b3417).
#[cfg(all(test, feature = "offscreen"))]
#[path = "controls/press_scale_tests.rs"]
mod press_scale_tests;
// The fill of what is pointed at when the pointer turns on its way, and the clock that its fade is read by (b3826).
#[cfg(test)]
#[path = "controls/fade_turn_tests.rs"]
mod fade_turn_tests;

/// What the tests of the hit areas ask of a frame: the controls it drew under their names for the scripts (`probe::all`) that are under
/// `HIT` in a side, as `name: width x height` lines, but the ones that `excused` names, each with the reason that it is not hit with
/// the pointer, or is hit by a box round it (a name that ends in `*` stands for all that begin so). A window is to be drawn twice first.
///
/// The one place that is drawn lower than `HIT` on purpose is the line under a Thread's field (`chat-foot-line`): it is 20 high and its chips are as high as it is, which is the reference
/// window's own number (the composer's, pinned by `chat_ui::window_tests::zone_s13_numbers`), and a chip of it takes the press in its own 20. A control that stands inside that line
/// and is exactly as high as it is, is excused, and nothing else is: a control of the line that is lower than the line, a control outside it, and every other control of the window are
/// still held to `HIT`.
#[cfg(all(test, feature = "offscreen"))]
pub fn under_hit(excused: &[(&str, &str)]) -> Vec<String> {
    let names: Vec<String> = crate::probe::all().lines().filter_map(|line| line.split_once(": ").map(|(name, _)| name.to_string())).collect();
    let line = crate::probe::drawn_of("chat-foot-line");
    let as_high_as_the_line = |name: &str| {
        let (Some(line), Some(own)) = (line, crate::probe::drawn_of(name)) else { return false };
        let inside = own.0 >= line.0 - 0.5 && own.0 + own.2 <= line.0 + line.2 + 0.5 && own.1 >= line.1 - 0.5 && own.1 + own.3 <= line.1 + line.3 + 0.5;
        inside && (own.3 - line.3).abs() < 0.05
    };
    names
        .into_iter()
        .filter(|name| {
            // A `*` stands for any letters: at the end for a family of names (`tools-agent-*`), or in the middle for the one kind of name that a family has (`page-*-label`).
            !excused.iter().any(|(pattern, _)| match pattern.split_once('*') {
                Some((prefix, suffix)) => name.len() >= prefix.len() + suffix.len() && name.starts_with(prefix) && name.ends_with(suffix),
                None => *pattern == name.as_str(),
            })
        })
        .filter(|name| !as_high_as_the_line(name))
        .filter_map(|name| {
            let (_, _, width, height, ..) = crate::probe::drawn_of(&name)?;
            (width < HIT - 0.05 || height < HIT - 0.05).then(|| format!("{name}: {width:.1} x {height:.1}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Theme, schemes};

    fn themes() -> Vec<Theme> {
        schemes::all().iter().map(Theme::from_scheme).collect()
    }

    #[test]
    fn the_spacing_is_a_scale_of_fours_that_only_goes_up() {
        const SCALE: [f32; 5] = [XS, SM, MD, LG, XL];
        assert_eq!(SCALE, [4.0, 8.0, 12.0, 16.0, 24.0]);
        assert!(SCALE.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(SCALE.iter().all(|step| step % 4.0 == 0.0));
        // The one thing that is not on it is the inset of a raised choice.
        assert!(!SCALE.contains(&HAIR));
    }

    #[test]
    fn the_pill_of_a_choice_is_concentric_with_its_track() {
        let (track, pill) = segment_corners();
        // Arithmetic and no size: the pill stands the inset inside its track on every side, so its corner is the track's less the inset and its height the track's less both.
        assert_eq!(pill.points(), track.points() - SEGMENT_INSET);
        assert_eq!(SEGMENT_PILL, SEGMENT_TRACK - 2.0 * SEGMENT_INSET);
    }

    #[test]
    fn a_button_is_24_points_with_a_picture_of_16_that_sits_on_the_grid() {
        assert_eq!((ICON_BUTTON, ICON), (24.0, 16.0));
        assert_eq!((ICON_BUTTON - ICON) / 2.0, 4.0);
        // The small one sits on the grid too, and is smaller than the one it is inside of.
        assert_eq!((ICON_BUTTON_SMALL, ICON_SMALL), (16.0, 12.0));
        assert_eq!((ICON_BUTTON_SMALL - ICON_SMALL) / 2.0, 2.0);
        const { assert!(ICON_BUTTON_SMALL < ICON_BUTTON) };
        // Mended to the new fact (`build133` t3, rule 8): a button of the bar is as high as a tab chip, 28, the height of a control in a form
        // (`design::rhythm::CONTROL`; a tab was 32 beside buttons of 24, which is what the owner's «не ровно» looked at), while the plain icon
        // button of a panel stays 24: a form's control is a button and its track.
        assert_eq!(crate::tabs::HEIGHT, CONTROL);
        assert_eq!(crate::tabs::HEIGHT - ICON_BUTTON, 2.0 * HAIR);
        assert_eq!(ICON_BUTTON + 2.0 * HAIR, CONTROL);
        const { assert!(CAP < ICON_BUTTON) };
    }

    #[test]
    fn a_row_of_a_menu_is_32_points_from_the_next_whoever_lays_it_out() {
        // The pitch is the number; the library's menu has 2 points between its rows and no setting for them, so a row there is 30 tall.
        assert_eq!((MENU_PITCH, KIT_MENU_GAP, MENU_ROW), (32.0, 2.0, 30.0));
        assert_eq!(MENU_ROW + KIT_MENU_GAP, MENU_PITCH);
        // A menu of rows of our own has no gap, so its row is the whole pitch; and the two menus that have a row of one line agree.
        assert_eq!(widgets::MENU_ROW, MENU_PITCH);
        // A row of a menu has room for a button of 24 points with 3 above and below, and is not smaller than a control in a form.
        const { assert!(MENU_ROW >= ICON_BUTTON + 6.0 && MENU_ROW >= CONTROL) };
    }

    #[test]
    fn what_is_pointed_at_is_lit_less_than_what_is_pressed_and_what_is_picked_stands_apart() {
        for theme in themes() {
            for on in [Tone::Ground, Tone::Raised, Tone::Sunken, Tone::Floating] {
                let (rest, hover, pressed, active) = (
                    fill_on(State::Rest, &theme, on),
                    fill_on(State::Hover, &theme, on),
                    fill_on(State::Pressed, &theme, on),
                    fill_on(State::Active, &theme, on),
                );
                assert_eq!(rest.a, 0.0, "{}: nothing at rest", theme.scheme);
                assert_eq!(fill_on(State::Disabled, &theme, on).a, 0.0, "{}: nothing when it cannot be used", theme.scheme);
                assert_eq!(hover, design::wash(&theme), "{}: the one hover wash, whatever it stands on", theme.scheme);
                assert_eq!(pressed, design::press(&theme), "{}: the one press wash", theme.scheme);
                assert_eq!(active, design::selected(&theme, on), "{}: the picked fill", theme.scheme);
                assert_eq!((hover.a, pressed.a, active.a), (crate::theme::HOVER_STEP, crate::theme::PRESSED_STEP, 1.0), "{}: a wash is its step of an alpha, a pick is solid", theme.scheme);
                // Further from the tone they stand on each time: pointed at, picked, pressed.
                let away = |fill: Hsla| crate::theme::contrast(crate::theme::over(fill, design::fill(&theme, on)), design::fill(&theme, on));
                assert!(away(hover) < away(active) && away(active) < away(pressed), "{}", theme.scheme);
            }
            // What the old names say is the same on a pane.
            assert_eq!((hover_fill(&theme), pressed_fill(&theme), active_fill(&theme)), (fill_on(State::Hover, &theme, Tone::Raised), fill_on(State::Pressed, &theme, Tone::Raised), fill_on(State::Active, &theme, Tone::Raised)));
        }
    }

    #[test]
    fn what_is_drawn_is_brighter_as_the_element_wakes_and_dimmer_when_it_cannot_be_used() {
        for theme in themes() {
            assert_eq!(ink(State::Rest, &theme), theme.text_dim);
            assert_eq!(ink(State::Active, &theme), theme.text);
            assert_eq!(ink(State::Hover, &theme), ink(State::Pressed, &theme));
            assert_eq!(ink(State::Disabled, &theme), theme.text_faint);
        }
        // Dimmed enough to see, and not so much that it cannot be read.
        const { assert!(DISABLED < 1.0 && DISABLED > 0.3) };
    }

    #[test]
    fn the_ring_is_the_focus_colour_and_takes_no_room() {
        for theme in themes() {
            let shadow = focus_ring(&theme);
            assert_eq!(shadow.len(), 1);
            let ring_shadow = &shadow[0];
            // Inside the element's own box: one outside is painted under the whole element, so that on a ghost button (which has no fill)
            // it would be a solid block.
            assert!(ring_shadow.inset && ring_shadow.blur_radius == px(0.0) && ring_shadow.spread_radius == px(2.0));
            assert_eq!((ring_shadow.color.h, ring_shadow.color.s, ring_shadow.color.l), (theme.focus.h, theme.focus.s, theme.focus.l));
            assert_eq!(ring_shadow.color, theme.focus, "the alpha that was fitted, not another");
        }
    }

    /// The owner's sentence as a test: no field is drawn in the accent when it has the keyboard. The well is read as it is built, in
    /// every scheme: the line it carries is the form's lit border (`Theme::form_border_lit`; it was the keyed edge of the Well tone, and before that the ring `Theme::focus`, 158 of 255
    /// round the address field), at rest the form's own border, the fill is the form's in both, and the accent is nowhere in what it draws. MENDED to the new fact (his A1284a): the pair of
    /// tokens is the one that every field of the app draws, so the test names the tokens and no colour.
    #[test]
    fn a_field_well_that_has_the_keyboard_is_not_drawn_in_the_accent_in_any_scheme() {
        use gpui_kit::Fill;
        for theme in themes() {
            let mut well = field_well(&theme, FieldState::Focused);
            let drawn = well.style().box_shadow.clone().unwrap_or_default();
            assert!(!drawn.is_empty(), "{}: a field that has the keyboard has its edge", theme.scheme);
            for shadow in &drawn {
                assert_ne!(shadow.color, theme.accent, "{}: the edge of a field is not the accent", theme.scheme);
                assert_eq!(shadow.color, theme.form_border_lit(), "{}: it is the lit border of the form", theme.scheme);
            }
            assert_eq!(well.style().background, Some(Fill::from(theme.form_fill())), "{}: the fill of the form", theme.scheme);
            let mut quiet = field_well(&theme, FieldState::Rest);
            let rest = quiet.style().box_shadow.clone().unwrap_or_default();
            assert!(!rest.is_empty() && rest.iter().all(|shadow| shadow.color == theme.form_border()), "{}: a field at rest has the form's own border", theme.scheme);
            assert_eq!(quiet.style().background, Some(Fill::from(theme.form_fill())), "{}: and the same fill: only the border tells the keyboard", theme.scheme);
        }
    }

    #[test]
    fn the_name_of_a_section_is_fifteen_points_over_twenty_two_and_a_setting_is_named_in_thirteen() {
        // The ladder: a section's name is the larger step (15 over 13) and its line is room to read it in (22 is over 1.4 times 15).
        assert_eq!((SECTION_TITLE, SECTION_LINE, SETTING_TITLE), (15.0, 22.0, 13.0));
    }

    #[test]
    fn a_settings_card_is_the_card_tone_with_the_one_thin_line_and_the_corners_of_a_sheet() {
        use gpui_kit::Fill;
        for theme in themes() {
            let mut card = settings_card(&theme);
            let style = card.style().clone();
            assert_eq!(style.background, Some(Fill::from(design::fill(&theme, Tone::Card))), "{}: the card tone", theme.scheme);
            assert_eq!(
                style.box_shadow,
                Some(vec![design::edge_ring(design::edge(&theme, Tone::Card))]),
                "{}: the card casts nothing, and has the edge and no other line",
                theme.scheme
            );
            assert!(style.border_widths.top.is_none() && style.border_widths.left.is_none(), "{}: no border", theme.scheme);
            assert!(style.opacity.is_none(), "{}: no opacity", theme.scheme);
            assert_eq!(style.corner_radii.top_left, Some(px(Form::Panel.corner().points()).into()), "{}: the corners of a panel", theme.scheme);
            assert_eq!(style.padding.top, Some(px(XS).into()), "{}: XS over the first row", theme.scheme);
            assert_eq!(style.padding.bottom, Some(px(XS).into()), "{}: XS under the last", theme.scheme);
            assert!(style.padding.left.is_none(), "{}: the rows bring the room at the sides", theme.scheme);
        }
        // A corner that lies inside a box is the corner of the box less the room between them: a row's wash fits the card's corner.
        assert_eq!(Form::Control.within(Form::Panel.corner().points(), XS), Form::Control.corner());
    }

    #[test]
    fn a_fill_fades_in_when_the_pointer_comes_and_out_when_it_goes() {
        assert_eq!((fade_opacity(true, 0.0), fade_opacity(true, 1.0)), (0.0, 1.0));
        assert_eq!((fade_opacity(false, 0.0), fade_opacity(false, 1.0)), (1.0, 0.0));
        // Past its time it is at an end; and in and out are one way, seen from the two ends.
        assert_eq!((fade_opacity(true, 9.0), fade_opacity(false, 9.0)), (1.0, 0.0));
        for step in 0..=10 {
            let done = step as f32 / 10.0;
            assert!((fade_opacity(true, done) + fade_opacity(false, done) - 1.0).abs() < 1e-6);
        }
        assert_eq!((FADE_HOVER, FADE_SHEET), (widgets::Motion::FAST, widgets::Motion::FAST));
    }

    #[test]
    fn a_hover_that_does_not_change_is_not_news_and_does_not_start_a_fade() {
        // Mended to the new fact (b3826): the fade has no counter any more to tell one fade from the next (GPUI's animation wanted an id for each; the model is read at the motion clock now), so what is held
        // is the news and the start of the fade: the same again is no news and does not begin another.
        let mut hover = Hover::default();
        assert!(!hover.set(false) && !hover.fading());
        assert!(hover.set(true) && hover.fading());
        let began = hover.since;
        assert!(!hover.set(true) && hover.since == began);
        assert!(hover.set(false));
    }

    #[test]
    fn a_sheet_fades_in_from_four_points_below_and_ends_in_its_place() {
        assert_eq!(RISE_SHEET, 4.0);
        assert_eq!(rising(0.0), (0.0, 4.0));
        assert_eq!(rising(1.0), (1.0, 0.0));
        let mut last = 0.0;
        for step in 0..=20 {
            let (way, below) = rising(step as f32 / 20.0);
            assert!(way >= last && (way * RISE_SHEET + below - RISE_SHEET).abs() < 1e-4);
            last = way;
        }
    }

    #[test]
    fn a_menu_mounts_in_a_tenth_of_a_second_from_two_points_below_and_most_of_the_way_comes_first() {
        assert_eq!(MOUNT, Duration::from_millis(100));
        assert_eq!((mounting(0.0), mounting(1.0)), ((0.0, MOUNT_RISE), (1.0, 0.0)));
        assert_eq!(MOUNT_RISE, 2.0);
        // `Curve::OUT_FAST`: a third of the time makes most of the way, and more of it than a sheet's curve does.
        let third = 1.0 / 3.0;
        assert!(mounting(third).0 > 0.70 && mounting(third).0 > rising(third).0);
        let mut last = 0.0;
        for step in 0..=20 {
            let (way, below) = mounting(step as f32 / 20.0);
            assert!(way >= last && (way * MOUNT_RISE + below - MOUNT_RISE).abs() < 1e-4);
            last = way;
        }
    }

    #[test]
    fn a_shortcut_is_a_cap_for_each_modifier_and_one_for_the_key() {
        assert_eq!(key_caps("\u{2318}T"), ["\u{2318}", "T"]);
        assert_eq!(key_caps("\u{21e7}\u{2318}D"), ["\u{21e7}", "\u{2318}", "D"]);
        assert_eq!(key_caps("\u{2303}\u{2325}\u{21e7}\u{2318}K"), ["\u{2303}", "\u{2325}", "\u{21e7}", "\u{2318}", "K"]);
        // A key that is a name stays one cap, and so does a symbol.
        assert_eq!(key_caps("\u{2318}Esc"), ["\u{2318}", "Esc"]);
        assert_eq!(key_caps("\u{2318}F12"), ["\u{2318}", "F12"]);
        assert_eq!(key_caps("\u{21e7}\u{2318}\\"), ["\u{21e7}", "\u{2318}", "\\"]);
        assert_eq!(key_caps("\u{2318}\u{2212}"), ["\u{2318}", "\u{2212}"]);
        // A key alone, spaces, and nothing.
        assert_eq!(key_caps("\u{21b5}"), ["\u{21b5}"]);
        assert_eq!(key_caps("\u{2318} T"), ["\u{2318}", "T"]);
        assert!(key_caps("").is_empty() && key_caps("  ").is_empty());
        // Only modifiers: each is a cap.
        assert_eq!(key_caps("\u{2318}\u{21e7}"), ["\u{2318}", "\u{21e7}"]);
    }

    #[test]
    fn a_menu_writes_a_shortcut_as_one_plain_piece_of_text_the_way_a_mac_does() {
        assert_eq!(menu_keys("\u{2318}V"), "\u{2318}V");
        assert_eq!(menu_keys("\u{21e7}\u{2318}A"), "\u{21e7}\u{2318}A");
        assert_eq!(menu_keys("\u{2303}\u{2325}\u{21e7}\u{2318}K"), "\u{2303}\u{2325}\u{21e7}\u{2318}K");
        // A key that is a name stays whole after its modifiers.
        assert_eq!(menu_keys("\u{2318}Esc"), "\u{2318}Esc");
        assert_eq!(menu_keys("\u{21e7}\u{2318}F12"), "\u{21e7}\u{2318}F12");
        // The spaces of a hand-written shortcut do not reach the menu, and nothing is nothing.
        assert_eq!(menu_keys("\u{2318} T"), "\u{2318}T");
        assert_eq!(menu_keys(""), "");
        // One piece of text where the caps were one box for each key: that is the change a menu has, and a tooltip does not.
        assert_eq!(key_caps("\u{21e7}\u{2318}A").len(), 3);
        assert_eq!(menu_keys("\u{21e7}\u{2318}A").chars().count(), 3);
    }

    #[test]
    fn a_pcs_shortcut_is_a_cap_for_each_modifier_word_and_one_for_the_key_and_a_menu_keeps_its_pluses() {
        assert_eq!(key_caps("Ctrl+Shift+T"), ["Ctrl", "Shift", "T"]);
        assert_eq!(key_caps("Alt+Shift+N"), ["Alt", "Shift", "N"]);
        assert_eq!(key_caps("Ctrl++"), ["Ctrl", "+"]);
        assert_eq!(key_caps("Ctrl+-"), ["Ctrl", "-"]);
        assert_eq!(key_caps("Ctrl+Alt+Shift+Left"), ["Ctrl", "Alt", "Shift", "Left"]);
        assert_eq!(key_caps("Shift+F10"), ["Shift", "F10"]);
        assert_eq!(key_caps("Win+T"), ["Win", "T"]);
        // Two chords one after the other are the caps of the first and then of the second.
        assert_eq!(key_caps("Ctrl+K Ctrl+S"), ["Ctrl", "K", "Ctrl", "S"]);
        // A key alone has no modifier word in it, so it is read as it always was.
        assert_eq!(key_caps("Esc"), ["Esc"]);
        assert_eq!(menu_keys("Ctrl+Shift+T"), "Ctrl+Shift+T");
        assert_eq!(menu_keys("Ctrl+K Ctrl+S"), "Ctrl+K Ctrl+S");
        assert_eq!(menu_keys("  Ctrl+T "), "Ctrl+T");
        // Every key that the PC's list binds splits whole: the caps, joined with the plus, are the chord as it is written.
        for row in crate::keymap::table::ROWS {
            for chord in crate::keymap::windows::home_chords(row.id) {
                let written = crate::keymap::chord::Chord::parse(chord).expect(chord).pc_words();
                assert_eq!(key_caps(&written).join("+"), written, "{}", row.id);
                assert_eq!(menu_keys(&written), written, "{}", row.id);
            }
        }
    }

    #[test]
    fn every_shortcut_the_palette_knows_reads_the_same_in_a_menu_as_it_does_in_a_tooltip() {
        for command in crate::palette::Command::ALL {
            let Some(shortcut) = command.shortcut() else { continue };
            assert_eq!(menu_keys(shortcut), shortcut, "{command:?}");
        }
    }

    #[test]
    fn what_a_menu_says_at_the_right_is_the_faintest_ink_in_every_scheme_and_one_size_for_all_of_it() {
        // The one rule is a constant and not a literal at each place; it is a little under the words of a row (12.5) and over the 11
        // that the old key caps were set in, so that a shortcut is read as words of the menu and not as a label stuck to it.
        assert_eq!(ASIDE, 12.0);
        const { assert!(ASIDE < 12.5 && ASIDE > 11.0) };
        for theme in themes() {
            let mut aside = menu_aside("\u{2318}V", &theme);
            let style = aside.style();
            assert_eq!(style.text.color, Some(theme.text_faint), "{}: the faintest ink", theme.scheme);
            assert_eq!(style.text.font_size, Some(px(ASIDE).into()), "{}: one size", theme.scheme);
            assert!(style.background.is_none(), "{}: no fill round it, as a key cap had", theme.scheme);
        }
    }

    #[test]
    fn every_shortcut_the_palette_knows_splits_into_caps_that_say_it_whole() {
        for command in crate::palette::Command::ALL {
            let Some(shortcut) = command.shortcut() else { continue };
            let caps = key_caps(shortcut);
            assert!(!caps.is_empty(), "{command:?}");
            assert_eq!(caps.concat(), shortcut, "{command:?}");
        }
    }
}

// ---- the state block ---------------------------------------------------------------------------------------------------

/// How a place that has nothing to list came to have nothing: there is nothing in it, or it is being read. A place whose reading
/// failed is not a phase: it is `StateBlock::failed`, the one way to make one, which asks for why it failed and a button to do
/// something about it, so that a failure with a title and nothing else cannot be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Empty,
    Loading,
}

/// How much room the place has: a panel beside the panes (the block is one row of its list, at the left) or a page of its
/// own (centred, with air round it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    Panel,
    Page,
}

/// What the button of a failure says when all there is to do is ask again. It is the English key of its words, which `Way::retry` asks for.
pub const RETRY: &str = tr_const!("Try again");

/// The longest reason that is shown, in letters: it is a line, and what is left is in the log of whatever failed.
const REASON_LETTERS: usize = 140;

/// What a failure says under its sentence when the program that failed said nothing at all: a block is never without a reason line.
const SAID_NOTHING: &str = tr_const!("It did not say why");

type OnAction = Box<dyn Fn(&gpui_kit::ClickEvent, &mut Window, &mut App)>;

/// A button of a place that has nothing to show: the words on it, the name scripted runs know it by, and what it does. Its
/// words say what it does ("Open Computers", "New thread"), and for a failure that has nothing to do but ask again they are
/// `RETRY`.
pub struct Way {
    name: SharedString,
    label: &'static str,
    on_click: OnAction,
}

impl Way {
    pub fn new(
        name: impl Into<SharedString>,
        label: &'static str,
        on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Way { name: name.into(), label, on_click: Box::new(on_click) }
    }

    /// The button of a failure that is mended by asking again.
    pub fn retry(name: impl Into<SharedString>, on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        Way::new(name, tr!(RETRY), on_click)
    }

    /// The words on the button.
    #[cfg(test)]
    fn label(&self) -> &'static str {
        self.label
    }
}

/// The line that says why a place failed, under its sentence: it is never left out and never hidden in a tooltip. It is either
/// what the window knows and says in its own plain words, or the first line of what a program said, in the font of the
/// terminal, because that is not for us to reword.
pub struct Why {
    line: SharedString,
    /// The font that a program's words are set in; none for the window's own.
    mono: Option<SharedString>,
    /// All that a program said, whole: the line shows its first line only, and this is what the `Copy` beside it puts on the clipboard (`copy_text`). None for the window's own words, which the line says in full.
    whole: Option<String>,
}

impl Why {
    /// The window's own words: what is wrong, or what to do about it. They may be as long as the room they are in.
    pub fn plain(line: impl Into<SharedString>) -> Self {
        Why { line: line.into(), mono: None, whole: None }
    }

    /// What a program said, cut to its first line and to the length of a line (`reason_line`). A program that said nothing
    /// still leaves a line.
    pub fn said(text: &str, mono: impl Into<SharedString>) -> Self {
        let line = reason_line(text);
        if line.is_empty() {
            return Why::plain(tr!(SAID_NOTHING));
        }
        Why { line: line.into(), mono: Some(mono.into()), whole: Some(text.to_string()) }
    }

    /// The words of the line.
    #[cfg(test)]
    fn line(&self) -> &str {
        &self.line
    }

    /// What the `Copy` beside the reason puts on the clipboard (b3394): the sentence of the block, and under it all that the program said, not its first line only, with the secrets taken
    /// out as every report has them (`report::redact`). The window's own words have no more to copy than the line says, and a program that said nothing has nothing: there is no `Copy` then.
    pub fn copy_text(&self, title: &str) -> Option<String> {
        let whole = self.whole.as_deref().map(str::trim).filter(|whole| !whole.is_empty())?;
        Some(crate::report::redact(&format!("{title}\n{whole}")))
    }
}

/// The text of a program as markdown that shows it as it was said: every ASCII punctuation mark is escaped (CommonMark allows a
/// backslash before any of them, so no `*`, `_`, `#`, `[` or `<` of the program's turns into a mark of the text), and a line that
/// ends is a hard break.
fn as_said(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 4);
    for line in text.trim_matches('\n').split('\n') {
        if !out.is_empty() {
            out.push_str("\\\n");
        }
        let line = line.trim_end();
        // The indent of a line (a trace is indented) would be taken away by markdown: no-break spaces stay.
        let indent = line.len() - line.trim_start_matches(' ').len();
        out.push_str(&"\u{a0}".repeat(indent));
        for letter in line[indent..].chars() {
            if letter.is_ascii_punctuation() {
                out.push('\\');
            }
            out.push(letter);
        }
    }
    out
}

/// What a program said, set as quiet words in the font of the terminal, and selectable: a raw error is the one thing that a person
/// may need to copy (to look it up, or to send it on). It is the one way any state shows the program's own words, under the plain
/// sentence that says what did not happen: a block (`Why::said`) and the card of a Thread that did not open (`chat_states`) both
/// draw it, so that the raw text is the same size, the same ink and selectable in both.
pub fn said_words(text: &str, mono: SharedString, size: f32, line: f32, color: Hsla) -> Div {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    let view = gpui_kit::component::text::TextView::markdown(("said-words", hasher.finish() as usize), as_said(text))
        .selectable(true)
        .on_link_click(|url, _, _, cx| crate::links::clicked(url, cx));
    div().max_w_full().min_w_0().font_family(mono).text_size(px(size)).line_height(px(line)).text_color(color).child(view.text_color(color))
}

/// What is in a place that has nothing to list. Which of the three it is decides what it can carry: only a place that is empty
/// has a picture of its own, and a failed one has no way to be made without a reason and a button.
enum Body {
    Empty { icon: Option<&'static str>, hint: Option<SharedString>, example: Option<(SharedString, SharedString)>, action: Option<Way> },
    Loading,
    Failed {
        why: Why,
        /// What else is worth knowing, under the reason, in a quiet line of its own.
        hint: Option<SharedString>,
        way: Way,
        /// A second way out, under the first.
        also: Option<Way>,
    },
}

/// What a place says when it has nothing to show: a small picture, one sentence, and under it what to do about it. A place that
/// is empty says what it is for in that line, and has one button when there is something the person can do from there; a place
/// that failed says why in a line of its own and has the button that mends it. Every place that is empty, being read or failed
/// is this, so they look the same wherever they are.
#[derive(IntoElement)]
pub struct StateBlock {
    room: Room,
    theme: Theme,
    title: SharedString,
    name: Option<SharedString>,
    body: Body,
}

/// A place that is empty or being read. A place that failed is `StateBlock::failed`.
pub fn state_block(phase: Phase, room: Room, title: impl Into<SharedString>, theme: &Theme) -> StateBlock {
    let body = match phase {
        Phase::Empty => Body::Empty { icon: None, hint: None, example: None, action: None },
        Phase::Loading => Body::Loading,
    };
    StateBlock { room, theme: *theme, title: title.into(), name: None, body }
}

/// The reason of a failure as one line: its first line with words, cut where a line should end.
pub fn reason_line(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    if line.chars().count() <= REASON_LETTERS {
        return line.to_string();
    }
    let cut = crate::graphemes::head(line, REASON_LETTERS);
    format!("{}\u{2026}", cut.trim_end())
}

impl StateBlock {
    /// A place whose reading failed: what happened as its sentence, why in the line under it, and the button that does something
    /// about it. This is the only way to make one, so a failure always says why and what to do.
    pub fn failed(room: Room, title: impl Into<SharedString>, why: Why, way: Way, theme: &Theme) -> Self {
        let body = Body::Failed { why, hint: None, way, also: None };
        StateBlock { room, theme: *theme, title: title.into(), name: None, body }
    }

    /// The small picture of a place with nothing in it. A place that failed has the alert, and one that is being read a
    /// spinner, whatever this says.
    pub fn icon(mut self, icon: &'static str) -> Self {
        if let Body::Empty { icon: slot, .. } = &mut self.body {
            *slot = Some(icon);
        }
        self
    }

    /// What the place is for, or what to do about it, in a line under the sentence (of a failure, under its reason). A place
    /// that is being read has none.
    pub fn hint(mut self, line: impl Into<SharedString>) -> Self {
        match &mut self.body {
            Body::Empty { hint, .. } | Body::Failed { hint, .. } => *hint = Some(line.into()),
            Body::Loading => {}
        }
        self
    }

    /// A real example of what to add, in a line of its own under the hint and over the button, in the font of the terminal (`mono`, the family
    /// the person set for it): it is a thing to type, to paste or to write, and it is quiet words, not a button. Only a place that is empty has one.
    pub fn example(mut self, text: impl Into<SharedString>, mono: impl Into<SharedString>) -> Self {
        if let Body::Empty { example, .. } = &mut self.body {
            *example = Some((text.into(), mono.into()));
        }
        self
    }

    /// The one thing the person can do from a place that is empty: a button, known to the scripted runs as `name`. A place says
    /// one line and has at most one action; where nothing exists to do it stays a line.
    pub fn action(
        mut self,
        name: impl Into<SharedString>,
        label: &'static str,
        on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        if let Body::Empty { action, .. } = &mut self.body {
            *action = Some(Way::new(name, label, on_click));
        }
        self
    }

    /// A second button of a failure, under the first, for one that has two ways out.
    pub fn also(
        mut self,
        name: impl Into<SharedString>,
        label: &'static str,
        on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        if let Body::Failed { also, .. } = &mut self.body {
            *also = Some(Way::new(name, label, on_click));
        }
        self
    }

    /// The whole block known to the scripted runs by this name.
    pub fn named(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// The numbers of a place that says it has nothing to show, read from the empty state of Cursor's own window (module 2280: its `vertical` orientation is a page and its
/// `horizontal` one a panel beside the panes): a picture of 16 whatever the room, the type of its sentence and of the line under it 13 on 18, two points between those two,
/// and for a page 32 above and below, 20 at the sides and 12 between the picture, the words and the buttons.
const STATE_ICON: f32 = ICON;
const STATE_TEXT: f32 = 13.0;
const STATE_LEADING: f32 = 18.0;
const STATE_HEADER_GAP: f32 = 2.0;
const STATE_PAGE_BLOCK: f32 = 32.0;
const STATE_PAGE_INLINE: f32 = 20.0;
const STATE_GAP: f32 = MD;
/// What a block says quietly (the second line of a failure, an example to type): a point smaller and a line shorter than its sentence.
const STATE_QUIET: f32 = 12.0;

/// What a block draws besides its title, whichever kind of place it is: the picture over the words, the line that says why, the hint
/// under it, and up to two buttons.
#[derive(Default)]
struct Parts {
    picture: Option<AnyElement>,
    why: Option<Div>,
    hint: Option<Div>,
    /// The example of an empty place and the font it is set in.
    example: Option<(SharedString, SharedString)>,
    first: Option<Way>,
    second: Option<Way>,
    /// What the `Copy` beside the reason of a failure that a program said puts on the clipboard (`Why::copy_text`).
    copy: Option<String>,
}

impl RenderOnce for StateBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let page = self.room == Room::Page;
        let size = STATE_ICON;
        let button = |slot: Option<Way>| {
            slot.map(|Way { name, label, on_click }| {
                let known = name.to_string();
                crate::probe::named(
                    widgets::button(ElementId::from(name), label, widgets::Kind::Secondary, theme)
                        .on_click(move |event, window, cx| on_click(event, window, cx)),
                    move || known,
                )
            })
        };
        // The sentence of a block is the one thing it says: it is medium in the ink of the window's words, and what is said under it is the same size in the secondary ink, so that a
        // block reads as a title and what it is about. What a block says quietly (the second line of a failure, an example) is the smaller line.
        let describe = |text: SharedString| div().text_size(px(STATE_TEXT)).line_height(px(STATE_LEADING)).text_color(theme.text_dim).child(text);
        let quiet = |text: SharedString| div().text_size(px(STATE_QUIET)).line_height(px(16.0)).text_color(theme.text_faint).child(text);
        let Parts { picture, why, hint, example, first, second, copy } =
            match self.body {
                Body::Loading if widgets::moves() => {
                    // look-allow: the state block and its spinner take `STATE_ICON`, set in one place above
                    Parts { picture: Some(widgets::spinner(size, theme.text_faint, "state-block-wait")), ..Parts::default() }
                }
                Body::Loading => {
                    let dots = div()
                        .flex_none()
                        .h(px(size))
                        .flex()
                        .items_center()
                        .text_size(px(12.0))
                        .text_color(theme.text_faint)
                        .child("...")
                        .into_any_element();
                    Parts { picture: Some(dots), ..Parts::default() }
                }
                Body::Empty { icon, hint, example, action } => Parts {
                    // look-allow: the state block and its picture take `STATE_ICON`, set in one place above
                    picture: icon.map(|icon| glyph(icon, size, theme.text_faint).into_any_element()),
                    hint: hint.map(describe),
                    example,
                    first: action,
                    ..Parts::default()
                },
                Body::Failed { why, hint, way, also } => {
                    let copy = why.copy_text(&self.title);
                    let Why { line: text, mono, .. } = why;
                    let why = match mono {
                        // What a program said stays as the program said it, in the font of the terminal, and can be selected.
                        Some(mono) => said_words(&text, mono, 11.0, 15.0, theme.text_faint),
                        // The window's own words may take the room they need.
                        None => describe(text),
                    };
                    Parts {
                        // look-allow: the state block and its alert take `STATE_ICON`, set in one place above
                        picture: Some(glyph(crate::assets::ALERT, size, theme.danger).into_any_element()),
                        why: Some(why),
                        hint: hint.map(quiet),
                        example: None,
                        first: Some(way),
                        second: also,
                        copy,
                    }
                }
            };
        // A button is as wide as its words, whatever the room, and the buttons stand in a row, eight points apart, that goes on to a second row where the room is
        // too narrow for both (a page centres them, a panel starts them at the left like the words over them).
        let actions = || div().flex().flex_row().flex_wrap().gap(px(SM)).when(page, |row| row.justify_center()).when(!page, |row| row.justify_start());
        let buttons = match (button(first), button(second)) {
            (Some(first), Some(second)) => Some(actions().child(first).child(second)),
            (Some(only), None) | (None, Some(only)) => Some(actions().child(only)),
            (None, None) => None,
        };
        // The lines of a block that has a name have names of their own (`NAME-title`, `NAME-why`, `NAME-hint`), so that a scripted run
        // can tell that a line is in view, where it is, and that it is not a tooltip.
        let part = |suffix: &'static str, line: Div| -> Div {
            match &self.name {
                Some(name) => {
                    let known = format!("{name}-{suffix}");
                    crate::probe::named(line, move || known)
                }
                None => line,
            }
        };
        // The `Copy` beside the reason of a failure that a program said (b3394): a quiet word that says `Copied` for a moment after the press, as the buttons that copy do. It puts the sentence of
        // the block and all that the program said on the clipboard, where the line shows its first line only. It is known to the scripted runs as `NAME-copy`.
        let copy = copy.map(|text| {
            use std::hash::{Hash as _, Hasher as _};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            text.hash(&mut hasher);
            let key = hasher.finish() as usize;
            let copied = window.use_keyed_state(("state-block-copied", key), cx, |_, _| None::<Instant>);
            let done = copied.read(cx).is_some_and(|since| widgets::now().saturating_duration_since(since) < widgets::Dur::CONFIRM);
            let button = widgets::button(("state-block-copy", key), if done { tr!("Copied") } else { tr!("Copy") }, widgets::Kind::Quiet, theme)
                .h(px(ICON_BUTTON))
                .px(px(SM))
                .text_size(px(STATE_QUIET))
                .on_click(move |_: &gpui_kit::ClickEvent, _, cx| {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text.clone()));
                    copied.update(cx, |since, cx| {
                        *since = Some(widgets::now());
                        cx.notify();
                    });
                    // The word goes back when its time is up: the frame that follows it is asked for, and it reads the clock.
                    let copied = copied.clone();
                    cx.spawn(async move |cx| {
                        cx.background_executor().timer(widgets::Dur::CONFIRM).await;
                        copied.update(cx, |_, cx| cx.notify());
                    })
                    .detach();
                });
            part("copy", div().flex_none().child(button))
        });
        // The sentence and what is said under it are one header, two points apart; the example and the buttons follow it, a page's 12 points and a panel's 8 under it.
        let header = div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(px(STATE_HEADER_GAP))
            .when(page, |header| header.items_center())
            .child(part(
                "title",
                div().text_size(px(STATE_TEXT)).line_height(px(STATE_LEADING)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(self.title),
            ))
            .children(why.map(|why| {
                let why = part("why", why);
                match copy {
                    // The reason takes the room that the word leaves, and the word stands at the right of it.
                    Some(copy) => div().w_full().flex().items_center().gap(px(SM)).child(div().flex_1().min_w_0().child(why)).child(copy),
                    None => why,
                }
            }))
            .children(hint.map(|hint| part("hint", hint)));
        let words = div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(px(if page { STATE_GAP } else { SM }))
            .when(page, |words| words.items_center().max_w(px(340.0)))
            .when(!page, |words| words.flex_1())
            .child(header)
            .children(example.map(|(text, mono)| part("example", quiet(text).font_family(mono).text_color(theme.text_dim))))
            .children(buttons);
        let block = if page {
            div()
                .flex_1()
                .w_full()
                .min_h(px(96.0))
                .px(px(STATE_PAGE_INLINE))
                .py(px(STATE_PAGE_BLOCK))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(STATE_GAP))
                .text_center()
                .children(picture)
                .child(words)
        } else {
            div()
                .flex_none()
                .w_full()
                .px(px(MD))
                .py(px(SM))
                .flex()
                .items_start()
                .gap(px(SM))
                // The picture stands in a box as high as the first line of the words, so that it is level with it.
                .children(picture.map(|picture| div().flex_none().h(px(STATE_LEADING)).flex().items_center().child(picture)))
                .child(words)
        };
        match self.name {
            Some(name) => crate::probe::named(block, move || name.to_string()),
            None => block,
        }
    }
}

// ---- an agent that is not there ----------------------------------------------------------------------------------------

/// Which agents were looked for, and not found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentKind {
    /// An agent that a thread can be had with.
    Thread,
}

/// Where they were looked for: the Mac that the window is on, or a computer by the name that the person gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host<'a> {
    ThisMac,
    Computer(&'a str),
}

impl Host<'_> {
    /// Inside a sentence: "this Mac", or the computer's own name.
    pub fn in_a_sentence(&self) -> String {
        match self {
            Host::ThisMac => crate::this_computer::in_a_sentence().to_string(),
            Host::Computer(name) => name.to_string(),
        }
    }

    /// As the name of a computer in a list: "This Mac", or the computer's own name.
    pub fn in_a_list(&self) -> String {
        match self {
            Host::ThisMac => crate::this_computer::in_a_list().to_string(),
            Host::Computer(name) => name.to_string(),
        }
    }
}

/// The one sentence that says that no agent of a kind was found, and where it was looked for. Every place that says it says it with
/// this, so that the words and the way "this Mac" is written are the same on the Agents page, in the palette and in a note of the window.
pub fn no_agent_found(kind: AgentKind, on: Host) -> String {
    let which = match kind {
        AgentKind::Thread => tr!("Thread agent"),
    };
    tr_f!("No {which} found on {on}", which = which, on = on.in_a_sentence())
}

/// The same for a place that has room for one line and no button: it says where the way to get one is.
pub fn no_agent_found_line(kind: AgentKind, on: Host) -> String {
    tr_f!("{found}: Settings, Agents says where to get one", found = no_agent_found(kind, on))
}

#[cfg(test)]
mod deep_tests {
    use super::*;
    use crate::theme::{contrast, luminance, schemes};

    #[test]
    fn the_deep_fill_keeps_its_words_readable_at_rest_pointed_at_and_pressed_in_every_scheme() {
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let (hover, pressed) = deep_states(theme.pick, theme.on_pick);
            for (state, fill) in [("at rest", theme.pick), ("pointed at", hover), ("pressed", pressed)] {
                let seen = contrast(theme.on_pick, fill);
                assert!(seen >= 4.5, "{}: the words on a picked row {state} are {seen} to 1", scheme.id);
            }
            // The thumb of a switch that is on is white on that same fill.
            let thumb = contrast(gpui_kit::white(), theme.pick);
            assert!(thumb >= 4.5, "{}: the thumb on the track of a switch that is on is {thumb} to 1", scheme.id);
        }
    }

    #[test]
    fn the_three_states_of_the_deep_fill_can_be_told_apart_in_every_scheme() {
        for scheme in schemes::all() {
            let theme = Theme::from_scheme(scheme);
            let (hover, pressed) = deep_states(theme.pick, theme.on_pick);
            assert!(luminance(hover) < luminance(theme.pick), "{}: pointed at is not under rest", scheme.id);
            assert!(luminance(pressed) < luminance(hover), "{}: pressed is not under pointed at", scheme.id);
            assert!(contrast(theme.pick, hover) > 1.02, "{}: rest and pointed at look the same", scheme.id);
            assert!(contrast(hover, pressed) > 1.02, "{}: pointed at and pressed look the same", scheme.id);
        }
    }
}

#[cfg(test)]
mod state_block_tests {
    use super::*;

    #[test]
    fn a_reason_is_one_line_and_not_a_long_one() {
        assert_eq!(reason_line("git: command not found"), "git: command not found");
        assert_eq!(reason_line("\n  fatal: not a git repository\nUsage: git"), "fatal: not a git repository");
        assert_eq!(reason_line(""), "");
        assert_eq!(reason_line("  \n "), "");
        let long = "x".repeat(300);
        let line = reason_line(&long);
        assert_eq!(line.chars().count(), REASON_LETTERS + 1);
        assert!(line.ends_with('\u{2026}'));
        // What is cut is cut on a letter, not in the middle of one.
        assert!(reason_line(&"\u{e9}".repeat(300)).starts_with('\u{e9}'));
    }

    #[test]
    fn the_pictures_are_the_three_sizes_and_the_button_of_a_failure_says_what_it_does() {
        assert_eq!((ICON_SMALL, ICON, ICON_LARGE), (12.0, 16.0, 20.0));
        assert_eq!(RETRY, "Try again");
    }

    fn a_failure(why: Why) -> StateBlock {
        let theme = Theme::new(crate::theme::Appearance::Dark);
        StateBlock::failed(Room::Panel, "Could not read the files", why, Way::retry("state-test-retry", |_, _, _| {}), &theme)
    }

    #[test]
    fn a_failure_carries_the_line_that_says_why_and_the_button_that_does_something_about_it() {
        let block = a_failure(Why::said("\n  ssh: connect to host devbox port 22: Connection refused\nsecond line", "Menlo"));
        let Body::Failed { why, way, .. } = &block.body else { panic!("a failure is a Failed body") };
        // The first line with words of what the program said, in the font of the terminal, and a button that is named and worded.
        assert_eq!(why.line(), "ssh: connect to host devbox port 22: Connection refused");
        assert_eq!(why.mono.as_deref(), Some("Menlo"));
        assert_eq!(way.label(), RETRY);
        assert_eq!(&*way.name, "state-test-retry");
        // The window's own words are plain, and not in the font of a program.
        let block = a_failure(Why::plain("Install Git, then try again"));
        let Body::Failed { why, .. } = &block.body else { panic!("a failure is a Failed body") };
        assert_eq!((why.line(), why.mono.is_none()), ("Install Git, then try again", true));
    }

    #[test]
    fn a_program_that_said_nothing_still_leaves_the_failure_a_line() {
        for silence in ["", "   ", "\n \n"] {
            let why = Why::said(silence, "Menlo");
            assert_eq!(why.line(), SAID_NOTHING, "{silence:?}");
            assert!(why.mono.is_none(), "{silence:?}: what the window says itself is not set as a program's words");
        }
    }

    #[test]
    fn a_builder_that_does_not_belong_to_a_kind_of_place_leaves_it_as_it_was() {
        let theme = Theme::new(crate::theme::Appearance::Dark);
        let no = |_: &gpui_kit::ClickEvent, _: &mut Window, _: &mut App| {};
        // A place that is being read has no picture of its own, no line and no button.
        let reading = state_block(Phase::Loading, Room::Panel, "Looking", &theme).icon("x").hint("y").action("a", "B", no);
        assert!(matches!(reading.body, Body::Loading));
        // A place that failed keeps its own button and picture: the one button of an empty place does not replace them.
        let failed = a_failure(Why::plain("why")).icon("x").action("a", "B", no).hint("what else");
        let Body::Failed { way, hint, also, .. } = &failed.body else { panic!("a failure stays a failure") };
        assert_eq!((way.label(), hint.as_deref(), also.is_none()), (RETRY, Some("what else"), true));
        // A place that is empty has its picture, its line and its one button; it cannot be given a second way out.
        let empty = state_block(Phase::Empty, Room::Panel, "Nothing", &theme).icon("x").hint("y").action("a", "B", no).also("c", "D", no);
        let Body::Empty { icon, hint, action, .. } = &empty.body else { panic!("an empty place stays empty") };
        assert_eq!((*icon, hint.as_deref(), action.as_ref().map(Way::label)), (Some("x"), Some("y"), Some("B")));
        // An example is the empty place's alone: a place that is being read or failed keeps none, and the example does not take the button's place.
        let shown = state_block(Phase::Empty, Room::Panel, "Nothing", &theme).example("npx -y server", "Menlo").action("a", "B", no);
        let Body::Empty { example, action, .. } = &shown.body else { panic!("an empty place stays empty") };
        assert_eq!((example.as_ref().map(|(text, mono)| (text.as_ref(), mono.as_ref())), action.is_some()), (Some(("npx -y server", "Menlo")), true));
        assert!(matches!(state_block(Phase::Loading, Room::Panel, "Looking", &theme).example("x", "Menlo").body, Body::Loading));
        assert!(matches!(a_failure(Why::plain("why")).example("x", "Menlo").body, Body::Failed { .. }));
    }

    #[test]
    fn no_agent_found_is_one_sentence_for_every_kind_of_agent_and_every_place_and_this_mac_is_written_one_way_in_it() {
        // Thread has its capital (fix6_thread_capital).
        let table = [
            (AgentKind::Thread, Host::ThisMac, "No Thread agent found on this Mac"),
            (AgentKind::Thread, Host::Computer("devbox"), "No Thread agent found on devbox"),
        ];
        for (kind, on, said) in table {
            assert_eq!(no_agent_found(kind, on), said);
            // A line with no button says where the way to one is, after the same sentence.
            assert_eq!(no_agent_found_line(kind, on), format!("{said}: Settings, Agents says where to get one"));
        }
        // "this Mac" in a sentence, "This Mac" as a name in a list; a computer is called what the person called it in both.
        assert_eq!((Host::ThisMac.in_a_sentence(), Host::ThisMac.in_a_list()), ("this Mac".to_string(), "This Mac".to_string()));
        assert_eq!((Host::Computer("devbox").in_a_sentence(), Host::Computer("devbox").in_a_list()), ("devbox".to_string(), "devbox".to_string()));
    }

    #[test]
    fn the_places_that_say_no_agent_found_say_it_with_the_one_function_and_not_in_words_of_their_own() {
        // The sentences that were written out in each place are gone from the source: a line that says one has the function in it.
        let sources = [
            ("palette.rs", include_str!("palette.rs")),
            ("settings_ui.rs", include_str!("settings_ui.rs")),
            ("settings_ui/catalogue_page.rs", include_str!("settings_ui/catalogue_page.rs")),
            ("settings_ui/teach_page.rs", include_str!("settings_ui/teach_page.rs")),
            ("workspace/palette.rs", include_str!("workspace/palette.rs")),
            ("workspace/send.rs", include_str!("workspace/send.rs")),
            ("welcome_ui.rs", include_str!("welcome_ui.rs")),
        ];
        let mut written_out = Vec::new();
        for (file, source) in sources {
            for line in source.lines().filter(|line| !line.trim_start().starts_with("//") && !line.contains("fn the_places_that_say")) {
                let lower = line.to_lowercase();
                let says_it = lower.contains("no thread agent") || lower.contains("no agent that reads skills") || lower.contains("no coding agent");
                if says_it && !line.contains("no_agent_found") {
                    written_out.push(format!("{file}: {}", line.trim()));
                }
            }
        }
        assert!(written_out.is_empty(), "sentences of 'No agent found' that are written out and not built by the function: {written_out:#?}");
    }

    #[test]
    fn the_words_of_a_state_are_plain() {
        // Every title, hint and reason that is given to a state block, in the source: no shouting, and no "oops".
        let sources = [
            include_str!("controls.rs"),
            include_str!("palette.rs"),
            include_str!("settings_ui.rs"),
            include_str!("workspace/card.rs"),
            include_str!("workspace/files_view.rs"),
            include_str!("workspace/sidebar.rs"),
        ];
        for source in sources {
            for line in source.lines().filter(|line| {
                let line = line.trim_start();
                !line.starts_with("//") && !line.contains("fn the_words_of_a_state_are_plain") && !line.contains("assert!")
                    && (line.contains("state_block(") || line.contains(".hint(") || line.contains("Why::plain("))
            }) {
                let lower = line.to_lowercase();
                assert!(!lower.contains("oops") && !lower.contains("whoops") && !line.contains("!\"") && !line.contains("! "), "{line}");
            }
        }
    }

    /// The block in GPUI's test context, in a frame of a size of its own: where the buttons of a failure are drawn.
    #[cfg(feature = "offscreen")]
    mod laid_out {
        use super::*;
        use gpui_kit::test::TestWindowExt as _;
        use gpui_kit::{AppContext as _, Context, Render, TestAppContext, WindowOptions};
        use std::collections::BTreeMap;

        /// A frame of 800 by 300 points with a block of a failure in it, with one button or with two.
        struct Stage {
            room: Room,
            two: bool,
        }

        impl Render for Stage {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let theme = Theme::new(crate::theme::Appearance::Dark);
                let why = Why::said("ssh: connect to host devbox port 22: Connection refused", "Menlo");
                let way = if self.two { Way::new("state-test-first", "Update there", |_, _, _| {}) } else { Way::retry("state-test-first", |_, _, _| {}) };
                let block = StateBlock::failed(self.room, "Could not read the files", why, way, &theme).named("state-test-block");
                let block = if self.two { block.also("state-test-second", RETRY, |_, _, _| {}) } else { block };
                div().w(px(800.0)).h(px(300.0)).flex().flex_col().child(block)
            }
        }

        /// Where the block and its buttons were drawn, as `[x, y, w, h]` by name. The window is drawn until they are all
        /// there: a test that sweeps the table takes what was drawn away.
        fn drawn(cx: &mut TestAppContext, room: Room, two: bool) -> BTreeMap<String, [f32; 4]> {
            let _guard = crate::probe::lock_window();
            let (handle, _view) = cx.update(|cx| {
                gpui_kit::init(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Stage { room, two })).expect("a window")
            });
            let wanted: &[&str] = if two { &["state-test-block", "state-test-first", "state-test-second"] } else { &["state-test-block", "state-test-first"] };
            for _ in 0..8 {
                crate::probe::forget_named("state-test-");
                cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
                let seen: BTreeMap<String, [f32; 4]> = crate::probe::all()
                    .lines()
                    .filter_map(|line| {
                        let (name, rest) = line.split_once(": ")?;
                        let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                        (name.starts_with("state-test-") && at.len() == 4).then(|| (name.to_string(), [at[0], at[1], at[2], at[3]]))
                    })
                    .collect();
                if wanted.iter().all(|name| seen.contains_key(*name)) {
                    crate::probe::forget_named("state-test-");
                    return seen;
                }
            }
            crate::probe::forget_named("state-test-");
            panic!("the block of {room:?} was not drawn");
        }

        fn middle(at: [f32; 4]) -> f32 {
            at[0] + at[2] / 2.0
        }

        #[gpui_kit::test]
        fn the_button_of_a_failure_is_as_wide_as_its_words_where_the_room_is_wide(cx: &mut TestAppContext) {
            for room in [Room::Panel, Room::Page] {
                let at = drawn(cx, room, false);
                let (block, button) = (at["state-test-block"], at["state-test-first"]);
                assert!(block[2] >= 790.0, "{room:?}: the block is the width of its frame, {block:?}");
                assert!(button[2] < 160.0, "{room:?}: the button {button:?} is wider than its words, in {block:?}");
                match room {
                    // A panel starts it at the left, under the words; a page puts it in the middle.
                    Room::Panel => assert!(button[0] < block[0] + block[2] / 3.0, "{button:?} is not at the left of {block:?}"),
                    Room::Page => assert!((middle(button) - middle(block)).abs() <= 2.0, "{button:?} is not in the middle of {block:?}"),
                }
            }
        }
    }
}

#[cfg(test)]
mod icon_tests {
    use std::path::{Path, PathBuf};

    /// A leading character that is a picture, not a word and not a key: shapes, dingbats, ticks and crosses, a few arrows
    /// that are not on a key, and the dots and the cross that are typed for a button.
    fn is_picture(ch: char) -> bool {
        matches!(ch as u32, 0x25a0..=0x25ff | 0x2600..=0x27bf | 0x2b00..=0x2bff | 0x21a9 | 0x21b3 | 0x21c6 | 0x22ef | 0x2022)
            || matches!(ch, '\u{d7}' | '\u{203a}' | '\u{2039}' | '\u{276f}')
    }

    /// Whether what is said is a picture made of letters of the font: it begins with one (a mark before words) or is nothing else.
    fn says_a_picture(text: &str) -> bool {
        let text = text.trim();
        text.chars().next().is_some_and(is_picture)
    }

    fn decoded(raw: &str) -> String {
        let mut out = String::new();
        let mut chars = raw.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch != '\\' {
                out.push(ch);
                continue;
            }
            match chars.next() {
                Some('u') if chars.peek() == Some(&'{') => {
                    chars.next();
                    let hex: String = chars.by_ref().take_while(|ch| *ch != '}').collect();
                    out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                }
                Some('n') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        }
        out
    }

    /// The words (as written, with the escapes undone) that are given straight to `.child(`, `SharedString::from(`, `.label(`
    /// or `.text(` in a source, with the line they are on.
    fn given_words(source: &str) -> Vec<(usize, String)> {
        let mut found = Vec::new();
        for opener in [".child(", "SharedString::from(", ".label(", ".text("] {
            for (at, _) in source.match_indices(opener) {
                let mut rest = source[at + opener.len()..].trim_start();
                if let Some(inner) = rest.strip_prefix("SharedString::from(") {
                    rest = inner.trim_start();
                }
                let Some(body) = rest.strip_prefix('"') else { continue };
                let mut end = 0;
                let mut escaped = false;
                for (ix, ch) in body.char_indices() {
                    if escaped {
                        escaped = false;
                    } else if ch == '\\' {
                        escaped = true;
                    } else if ch == '"' {
                        end = ix;
                        break;
                    }
                }
                found.push((source[..at].matches('\n').count() + 1, decoded(&body[..end])));
            }
        }
        found
    }

    fn sources(dir: &Path, into: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, into);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                into.push(path);
            }
        }
    }

    /// What there is already that the scan reads and that is not for this set to answer for: nothing. (The chat's typed triangle
    /// before "Details" in `chat_states.rs` was picked by an `if` inside `SharedString::from(`, which the scan did not follow;
    /// it is the chevron icon now, `chat_states::details_trigger`, b4732.)
    const KNOWN: &[(&str, &str)] = &[];

    #[test]
    fn a_picture_is_an_icon_of_the_set_and_not_a_letter_of_the_font() {
        let mut files = Vec::new();
        sources(&crate::testkit::tree::root().join("src"), &mut files);
        let mut offenders = Vec::new();
        for file in files {
            let source = std::fs::read_to_string(&file).unwrap();
            let name = file.strip_prefix(crate::testkit::tree::root()).unwrap().to_string_lossy().into_owned();
            // Tests may write what they like.
            let code = source.split("#[cfg(test)]").next().unwrap_or("");
            for (line, words) in given_words(code) {
                if says_a_picture(&words) && !KNOWN.iter().any(|(known, text)| name.ends_with(known) && *text == words) {
                    offenders.push(format!("{name}:{line}  {words:?}"));
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "a picture is drawn with an icon of the set (assets.rs, or the kit's own), not typed as a character:\n{}",
            offenders.join("\n")
        );
    }

    #[test]
    fn what_is_a_picture_is_told_from_what_is_a_key_or_a_word() {
        for typed in ["\u{25cf}", "\u{25b8} Details", "\u{2713} name", "\u{d7}", "\u{2715}", "\u{25be}"] {
            assert!(says_a_picture(typed), "{typed:?}");
        }
        for written in ["\u{2318}\u{21b5}", "\u{21b5}", "\u{2191}\u{2193} choose", "Details", "\u{2026}", "+", "", "  \u{b7} words"] {
            assert!(!says_a_picture(written), "{written:?}");
        }
        assert_eq!(decoded("a\\u{2713}b\\n\\\"q\\\""), "a\u{2713}b\n\"q\"");
    }
}

/// What the hit areas promise, in GPUI's test window: a control is found in `HIT` points though it is drawn smaller, it takes the room of
/// what is drawn and its neighbours do not move, and a press on the points of its box that are not drawn is a press on the control.
#[cfg(all(test, feature = "offscreen"))]
mod hit_laid_out {
    use super::*;
    use crate::theme::Theme;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AppContext as _, Context, PlatformInput, Render, TestAppContext, WindowOptions};
    use std::collections::BTreeMap;

    /// A row of a small button and a 16 point block beside it, and a column of a block of 10, a box found in 24 over a switch's 36 by 20,
    /// and a block of 10, and a box of 60 by 28 that needs no padding. Each press is counted.
    struct Stage {
        closed: Rc<Cell<u32>>,
        flipped: Rc<Cell<u32>>,
    }

    impl Render for Stage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let theme = Theme::new(crate::theme::Appearance::Dark);
            let (closed, flipped) = (self.closed.clone(), self.flipped.clone());
            let block = |height: f32, name: &'static str| crate::probe::named(div().w(px(36.0)).h(px(height)).flex_none(), move || name.to_string());
            div()
                .w(px(400.0))
                .h(px(300.0))
                .p(px(20.0))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(crate::probe::named(
                            small_button("hit-test-close", crate::assets::CLOSE, theme).on_click(move |_, _, _| closed.set(closed.get() + 1)),
                            || "hit-test-close".to_string(),
                        ))
                        .child(crate::probe::named(div().w(px(16.0)).h(px(16.0)).flex_none(), || "hit-test-next".to_string())),
                )
                .child(block(10.0, "hit-test-above"))
                .child(crate::probe::named(
                    hit_box("hit-test-switch", (36.0, 20.0)).on_click(move |_, _, _| flipped.set(flipped.get() + 1)).child(div().w(px(36.0)).h(px(20.0))),
                    || "hit-test-switch".to_string(),
                ))
                .child(block(10.0, "hit-test-below"))
                .child(crate::probe::named(hit_box("hit-test-big", (60.0, 28.0)).child(div().w(px(60.0)).h(px(28.0))), || "hit-test-big".to_string()))
        }
    }

    fn press(window: &mut Window, cx: &mut App, x: f32, y: f32) {
        let position = gpui_kit::point(px(x), px(y));
        let (down, up) = (
            gpui_kit::MouseDownEvent { button: MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false },
            gpui_kit::MouseUpEvent { button: MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 },
        );
        window.dispatch_event(PlatformInput::MouseDown(down), cx);
        window.dispatch_event(PlatformInput::MouseUp(up), cx);
        window.render_frame(cx);
    }

    /// `[x, y, w, h]` of what the stage drew, by name, and how many presses on the small button and on the box were counted after the
    /// presses that `at` lists (`(x offset, y offset)` from the top left of the named box).
    fn run(cx: &mut TestAppContext, presses: &[(&str, f32, f32)]) -> (BTreeMap<String, [f32; 4]>, u32, u32) {
        let _guard = crate::probe::lock_window();
        let (closed, flipped) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let stage = Stage { closed: closed.clone(), flipped: flipped.clone() };
        let (handle, _view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| stage)).expect("a window")
        });
        let mut seen = BTreeMap::new();
        for _ in 0..8 {
            crate::probe::forget_named("hit-test-");
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
            seen = crate::probe::all()
                .lines()
                .filter_map(|line| {
                    let (name, rest) = line.split_once(": ")?;
                    let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                    (name.starts_with("hit-test-") && at.len() == 4).then(|| (name.to_string(), [at[0], at[1], at[2], at[3]]))
                })
                .collect();
            if seen.len() >= 6 {
                break;
            }
        }
        assert!(seen.len() >= 6, "the stage was not drawn: {seen:?}");
        for (name, dx, dy) in presses {
            let at = seen[*name];
            cx.update_window(handle, |_, window, cx| press(window, cx, at[0] + dx, at[1] + dy)).expect("the window is open");
        }
        crate::probe::forget_named("hit-test-");
        (seen, closed.get(), flipped.get())
    }

    #[gpui_kit::test]
    fn a_small_button_is_found_in_24_points_and_takes_the_room_of_16(cx: &mut TestAppContext) {
        let (at, ..) = run(cx, &[]);
        let (close, next) = (at["hit-test-close"], at["hit-test-next"]);
        assert_eq!((close[2], close[3]), (HIT, HIT), "the box the pointer finds it in: {close:?}");
        // Its neighbour stands where it did when the button was 16: four points of the box are before the room that it takes.
        assert!((next[0] - (close[0] + (HIT - ICON_BUTTON_SMALL) / 2.0 + ICON_BUTTON_SMALL)).abs() <= 1.0, "{close:?} then {next:?}");
        assert!((next[1] - (close[1] + (HIT - ICON_BUTTON_SMALL) / 2.0)).abs() <= 1.0, "the row is as high as the button is drawn: {close:?} {next:?}");
    }

    #[gpui_kit::test]
    fn a_press_on_the_points_round_a_small_button_that_are_not_drawn_is_a_press_on_it(cx: &mut TestAppContext) {
        // The corner of the box is outside the 16 point face, which starts 4 points in.
        let (_, closed, _) = run(cx, &[("hit-test-close", 1.0, 1.0), ("hit-test-close", HIT - 1.0, HIT - 1.0)]);
        assert_eq!(closed, 2, "a press 1 point inside the box, at each of two corners that are not drawn");
    }

    #[gpui_kit::test]
    fn a_box_found_in_24_takes_the_room_of_the_20_that_are_drawn_and_a_box_that_is_24_already_is_left_as_it_is(cx: &mut TestAppContext) {
        let (at, ..) = run(cx, &[]);
        let (above, switch, below, big) = (at["hit-test-above"], at["hit-test-switch"], at["hit-test-below"], at["hit-test-big"]);
        assert_eq!((switch[2], switch[3]), (36.0, HIT), "the box is 24 high round the 20: {switch:?}");
        assert!((switch[1] - (above[1] + above[3] - 2.0)).abs() <= 1.0, "it begins 2 points over the drawn control: {above:?} {switch:?}");
        assert!((below[1] - (switch[1] + 2.0 + 20.0)).abs() <= 1.0, "what is under it is where it was: it takes 20 points of room: {switch:?} {below:?}");
        assert_eq!((big[2], big[3]), (60.0, 28.0), "a control that is 24 points or more each way has no padding: {big:?}");
    }

    #[gpui_kit::test]
    fn a_press_on_the_points_over_and_under_a_drawn_control_is_a_press_on_its_box(cx: &mut TestAppContext) {
        let (_, _, flipped) = run(cx, &[("hit-test-switch", 18.0, 1.0), ("hit-test-switch", 18.0, HIT - 1.0), ("hit-test-switch", 18.0, 12.0)]);
        assert_eq!(flipped, 3, "a press just under the top edge, just over the foot and in the middle of the box");
    }
}

#[cfg(test)]
mod stop_tests {
    use super::*;
    use gpui_kit::AssetSource as _;

    /// The number that an attribute of the rect says: ` width="12"` is 12.
    fn number(rect: &str, name: &str) -> f32 {
        let at = rect.find(&format!(" {name}=\"")).unwrap_or_else(|| panic!("{name} is not in {rect}")) + name.len() + 3;
        rect[at..].split('"').next().and_then(|number| number.parse().ok()).unwrap_or_else(|| panic!("{name} is not a number in {rect}"))
    }

    #[test]
    fn the_stop_is_a_filled_square_of_ten_points_in_the_middle_of_a_button_of_24() {
        let svg = crate::assets::Assets.load(crate::assets::SQUARE).unwrap().expect("the square is drawn");
        let svg = std::str::from_utf8(&svg).unwrap();
        let rect = &svg[svg.find("<rect").expect("the square is a rect")..];
        assert!(rect.contains(r#"fill="currentColor""#), "it is filled, not an outline: {rect}");
        // The rect is a number of the grid of 24 and is drawn at the size of `stop_mark`: what shows is that much of it.
        let scale = ICON_LARGE / 24.0;
        let (side, x, y) = (number(rect, "width"), number(rect, "x"), number(rect, "y"));
        assert_eq!(number(rect, "height"), side, "a square");
        assert_eq!(side * scale, 10.0, "the square that shows is 10 points");
        assert_eq!(((x + side / 2.0) * scale, (y + side / 2.0) * scale), (ICON_LARGE / 2.0, ICON_LARGE / 2.0), "it is in the middle of its picture");
        // The picture is in the middle of a button of 24: seven points of room on every side, and no corner so round that it is a pill.
        assert_eq!((ICON_BUTTON - side * scale) / 2.0, 7.0);
        assert!(number(rect, "rx") * scale < 3.0, "a quiet corner: it is a square and not a pill");
    }
}
