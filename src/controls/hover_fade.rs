//! A fill that comes and goes with the pointer instead of being there at once: the one helper that eases the lit fill of a row, a choice or a
//! button over the pointer's arrival and over its leaving.
//!
//! The recipe of the fill is the window's own (`Surface::hover_tone`: the solid tone that `design::hover` gives for the tone the thing stands on),
//! and what it ends on is that very colour, so a thing that eases is the thing that was, a few frames later. What is new is only the time: the
//! level of the fill (0 to 1) is a move on the table's spring for what only changes its strength (`springs::FADE`, which has the window's clock and
//! turns where it is when the pointer turns, so a row that is left a moment after it was entered fades back from where it had got to and never
//! jumps). It is a pure model (`Wash`), and the window only reads it.
//!
//! How it is drawn: the fill is laid by a child that is the first of the thing's children, so that it is under what the thing holds. It paints the
//! lit colour with the level as its alpha over what the thing already is: over no fill it is the fill coming up, over a fill of its own (a row that
//! is picked) it is the one fill going over the other, which is what a fade of `background-color` is. The child keeps the pointer for itself (a
//! hitbox of the thing's own box, which is hovered exactly when the thing is, since both are the same box under the same blockers) and asks the
//! window for a frame when the pointer comes or goes and while the level moves, and for nothing else. The corners are the thing's own: the helper
//! reads what `rounded` was said before it, so say it first.
//!
//! What it leaves as it was: the fill that comes while the button is down (`pressed_tone`, kept as the element's own style, and the lit fill is not
//! drawn while the button is down on the thing, so it never covers it), the ring of the keyboard, the text's ink and the border (an ease of those
//! is not a fill and is not done here), and every place where motion is not wanted (`widgets::moves`: a scripted run, Reduce motion), where the
//! thing is given the plain hover style it always had and no child at all, so a picture of it is what it was.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::{
    AnyElement, Corners, DispatchPhase, ElementId, HitboxBehavior, Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement,
    StatefulInteractiveElement, Styled, canvas, fill, px,
};

use crate::design::springs::{self, Glide};
use crate::design::{self, Lit, LitFill, Surface as _, Tone};
use crate::theme::{HOVER_STEP, PRESSED_STEP, Theme};
use crate::widgets;

/// How much of the lit fill is showing: a move between clear (0) and whole (1) that the pointer's coming sends one way and its going the other.
#[derive(Debug)]
pub(super) struct Wash {
    on: bool,
    glide: Glide<1>,
}

impl Wash {
    /// A wash that is where the pointer is at `now`, with nowhere to go: a thing that is first drawn under the pointer is lit, and one that is
    /// not is clear, and nothing fades in for it.
    pub(super) fn resting(on: bool, now: Instant) -> Wash {
        Wash { on, glide: Glide::resting(springs::FADE, [if on { 1.0 } else { 0.0 }], now) }
    }

    /// The pointer is on the thing (`on`) or off it, at `now`. A change turns the move where it is, with the speed it has; the same again changes nothing.
    pub(super) fn point(&mut self, on: bool, now: Instant) {
        if on != self.on {
            self.on = on;
            self.glide.retarget([if on { 1.0 } else { 0.0 }], now);
        }
    }

    /// How much of the fill shows at `now`, from clear to whole. The spring may run a hair past either end on its way, which no fill can show.
    pub(super) fn level(&self, now: Instant) -> f32 {
        self.glide.drawn(now)[0].clamp(0.0, 1.0)
    }

    /// Whether the window must be drawn again for the move to go on (motion is wanted, no script holds the clock, and the move is not over).
    pub(super) fn wants_frame(&self, now: Instant) -> bool {
        self.glide.wants_frame(now)
    }

    /// Whether the fill is on its way at `now` (motion is wanted and the move is not over), on the clock of the window, which a script may hold: it is drawn at the level it has got to.
    pub(super) fn moving(&self, now: Instant) -> bool {
        widgets::moves() && !self.glide.settled(now)
    }

    /// Whether the pointer is on the thing, as the move was last told.
    pub(super) fn is_on(&self) -> bool {
        self.on
    }
}

/// What the child keeps from one frame to the next.
#[derive(Default)]
struct Kept {
    wash: Option<Wash>,
    /// Whether the pointer was on the thing when it was last drawn: a move of the pointer that changes this is what asks for a frame.
    on: bool,
    /// Whether the button is down on the thing (kept only where the thing has a pressed fill of its own).
    down: bool,
}

/// A lit fill that was painted, for a test: its box, its colour and its corners.
#[cfg(all(test, feature = "offscreen"))]
type Laid = (gpui_kit::Bounds<gpui_kit::Pixels>, Hsla, Corners<gpui_kit::Pixels>);

#[cfg(all(test, feature = "offscreen"))]
std::thread_local! {
    /// What was painted on this thread since it was last taken, for a test.
    static PAINTED: RefCell<Vec<Laid>> = const { RefCell::new(Vec::new()) };
}

/// The lit fills painted since the last call, in the order they were painted (a test reads what a frame drew).
#[cfg(all(test, feature = "offscreen"))]
pub(super) fn take_painted() -> Vec<Laid> {
    PAINTED.with(|painted| std::mem::take(&mut *painted.borrow_mut()))
}

/// Whether the pointer is on the thing as the window itself says it is: its hitbox is the topmost under the pointer, nothing is being dragged, and the last
/// input was not a touch (the three things that the plain hover style asks too).
fn pointer_on(hitbox: &gpui_kit::Hitbox, window: &gpui_kit::Window, cx: &gpui_kit::App) -> bool {
    hitbox.is_hovered(window) && !cx.has_active_drag() && !window.last_input_was_touch()
}

/// The first child of a thing: it lays `lit` over the thing's box with the level of the wash as its alpha, with the corners `radii` that the thing was
/// given. `press` is whether the thing has a pressed fill of its own, which the lit fill must leave alone while the button is down on it.
fn under_the_content(lit: Hsla, radii: gpui_kit::CornersRefinement<gpui_kit::AbsoluteLength>, press: bool) -> AnyElement {
    canvas(
        move |bounds, window, cx| {
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            let kept = window.use_keyed_state(ElementId::Name("hover-fade".into()), cx, |_, _| Rc::new(RefCell::new(Kept::default()))).read(cx).clone();
            (hitbox, kept)
        },
        move |bounds, (hitbox, kept), window, cx| {
            let now = widgets::now();
            let on = pointer_on(&hitbox, window, cx);
            let (level, down) = {
                let mut kept = kept.borrow_mut();
                kept.on = on;
                let wash = kept.wash.get_or_insert_with(|| Wash::resting(on, now));
                wash.point(on, now);
                if wash.wants_frame(now) {
                    window.request_animation_frame();
                }
                (wash.level(now), kept.down && press)
            };
            // A pointer that comes or goes is a frame: the thing's own hover style would have asked for it, and this thing has none.
            let view = window.current_view();
            window.on_mouse_event({
                let (kept, hitbox) = (kept.clone(), hitbox.clone());
                move |_: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && pointer_on(&hitbox, window, cx) != kept.borrow().on {
                        cx.notify(view);
                    }
                }
            });
            if press {
                window.on_mouse_event({
                    let (kept, hitbox) = (kept.clone(), hitbox.clone());
                    move |event: &MouseDownEvent, phase, window, _| {
                        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left && hitbox.is_hovered(window) {
                            kept.borrow_mut().down = true;
                        }
                    }
                });
                window.on_mouse_event({
                    let kept = kept.clone();
                    move |_: &MouseUpEvent, phase, _, _| {
                        if phase == DispatchPhase::Capture {
                            kept.borrow_mut().down = false;
                        }
                    }
                });
            }
            if level > 0.0 && !down {
                let rem = window.rem_size();
                let corner = |side: Option<gpui_kit::AbsoluteLength>| side.map_or(px(0.0), |length| length.to_pixels(rem));
                let corners = Corners { top_left: corner(radii.top_left), top_right: corner(radii.top_right), bottom_right: corner(radii.bottom_right), bottom_left: corner(radii.bottom_left) };
                let colour = lit.opacity(level);
                window.paint_quad(fill(bounds, colour).corner_radii(corners));
                #[cfg(all(test, feature = "offscreen"))]
                PAINTED.with(|painted| painted.borrow_mut().push((bounds, colour, corners)));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// `el` filled with the tone it takes when the pointer is on it (`Surface::hover_tone`), eased in and out where motion is wanted; with the tone it takes
/// while the button is down on it (`Surface::pressed_tone`) as well when `press` is set. Say it after `rounded` and before the children are added, so that
/// the fill has the thing's corners and lies under what the thing holds.
pub fn fade_hover<E>(el: E, theme: &Theme, tone: Tone, press: bool) -> E
where
    E: Styled + ParentElement + StatefulInteractiveElement,
{
    faded(el, theme, tone, press)
}

/// `el` lit as its KIND says (`design::Lit`, the table of the window's hover): the one way a place says what is under its pointer. The corner of the fill is the kind's (`LitLook::form`), given
/// here and not asked of the place, so that one kind has one corner. Say it before the children are added, as `fade_hover` says. A control that stands in a lit row and has a press of its own
/// stops the row's press with `own_press`.
pub fn lit<E>(el: E, theme: &Theme, kind: Lit) -> E
where
    E: Styled + ParentElement + StatefulInteractiveElement,
{
    lit_shaped(crate::design::Shaped::shaped(el, kind.look().form), theme, kind)
}

/// `lit` for a thing that has the corner it needs already, which the kind's form cannot say: the header of a fold that is the whole card when it is shut (the card's own corner) or only the top of
/// it when it is open, a thing whose corner is its height's. What fills it is the kind's, as `lit` has it: a kind whose hover is a wash is laid the wash of the window (`design::wash`) on
/// the spring, and where the kind has a press of its own the press (`design::press`) is the element's own style, drawn at once over the fill (which is not laid while the button is down); a kind
/// that steps from a fill of its own takes the steps of the quiet button (`design::quiet`); a kind with no fill has the ink alone step up to the text's, at once. The wash is the text's ink and
/// see-through, so it reads over any ground, the Glass too. It is NOT laid over a pick: a row or a menu row is bare at rest (`Lit::has_pick`), so one that has a fill when this is said is the
/// one that is picked, and a picked thing that is pointed at is the picked thing and no third look (the pointer adds nothing; a press still has its fill). Say the fill of a pick BEFORE this.
/// The fill is laid by a first child that takes the corners the thing has, so the corner is said before this.
pub fn lit_shaped<E>(el: E, theme: &Theme, kind: Lit) -> E
where
    E: Styled + ParentElement + StatefulInteractiveElement,
{
    let mut el = el;
    let look = kind.look();
    // The ink of words steps up to the text's at once (an ink has no fill to ease); where the plain hover is what is drawn it says the fill and the ink together, as one hover style replaces another.
    let ink = look.ink.then_some(theme.text);
    let Some(fills) = kind.fills(theme) else {
        return el.hover(move |style| match ink {
            Some(ink) => style.text_color(ink),
            None => style,
        });
    };
    // What is laid while motion is wanted: a wash is laid as it is, the thing having no fill at rest; a kind that steps from a fill of its own lays only the step that takes that fill to the lit
    // one, as a tint over a tint would be a third colour.
    let (lit, pressed) = (fills.hover, fills.pressed);
    let laid = if matches!(look.fill, LitFill::Step) { step_to(fills.fill, lit) } else { lit };
    let picked = kind.has_pick() && el.style().background.is_some();
    let el = match ink {
        Some(ink) => el.hover(move |style| style.text_color(ink)),
        None => el,
    };
    if picked {
        return if look.press { el.active(move |style| style.bg(pressed)) } else { el };
    }
    let plain = move |el: E| {
        el.hover(move |style| match ink {
            Some(ink) => style.bg(lit).text_color(ink),
            None => style.bg(lit),
        })
    };
    if look.press {
        fade_hover_with_press(el, laid, plain).active(move |style| style.bg(pressed))
    } else {
        fade_hover_with(el, laid, plain)
    }
}

/// A control that stands in a lit row and does its own work (a button at the end of the row): a press on it is its own and neither lights the row's press fill nor reaches the row's click,
/// which the library's button does not stop itself. Wrap the control in a box and say this of the box.
pub fn own_press<E>(el: E) -> E
where
    E: InteractiveElement,
{
    el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// `fade_hover` for a thing whose lit fill is a colour of its own and not the tone's (a changed line, whose fill is the git colour at a share): `el` is laid `lit` over what it is when the pointer
/// is on it, eased in and out where motion is wanted, and where it is not `plain` gives it the fill it always had, which the caller says in its own way (`hover(|style| style.bg(...))`).
/// `lit` is laid OVER the thing's own fill, so a thing that has one says what it takes for the two to come to the colour it means. Say it after `rounded` and before the children are added.
pub fn fade_hover_with<E>(el: E, lit: Hsla, plain: impl FnOnce(E) -> E) -> E
where
    E: Styled + ParentElement,
{
    laid_with(el, lit, false, plain)
}

/// `fade_hover_with` for a thing that has a fill of its own for the moment it is pressed (`active`): while the button is down the wash is not laid, so that what is seen is the pressed fill and not the
/// pressed fill with the pointer's wash over it, as `fade_hover` does for a tone.
pub fn fade_hover_with_press<E>(el: E, lit: Hsla, plain: impl FnOnce(E) -> E) -> E
where
    E: Styled + ParentElement,
{
    laid_with(el, lit, true, plain)
}

/// `fade_hover_with` for the commonest thing there is, a chip or a button that takes ONE fill under the pointer (`hover(|style| style.bg(fill))`): the fill comes and goes where motion is wanted,
/// and is the plain hover fill where it is not. Say it after `shaped` or `rounded` and before the children are added.
pub fn fade_fill<E>(el: E, fill: Hsla) -> E
where
    E: Styled + ParentElement + StatefulInteractiveElement,
{
    let plain = move |el: E| el.hover(move |style| style.bg(fill));
    match press_of(fill) {
        Some(pressed) => fade_hover_with_press(el, fill, plain).active(move |style| style.bg(pressed)),
        None => fade_hover_with(el, fill, plain),
    }
}

/// `fade_fill` for a button whose words also come to `ink` under the pointer: the ink changes at once (it is no fill), and the fill is the one that eases.
pub fn fade_fill_inked<E>(el: E, fill: Hsla, ink: Hsla) -> E
where
    E: Styled + ParentElement + StatefulInteractiveElement,
{
    let el = el.hover(move |style| style.text_color(ink));
    let plain = move |el: E| el.hover(move |style| style.bg(fill).text_color(ink));
    match press_of(fill) {
        Some(pressed) => fade_hover_with_press(el, fill, plain).active(move |style| style.bg(pressed)),
        None => fade_hover_with(el, fill, plain),
    }
}

/// What a thing lit by the wash `fill` shows while the button is down on it: the same ink, more of it (`PRESSED_STEP` where the wash is `HOVER_STEP`), which is `design::press` for the wash of the
/// window, as the element's own `active` style, drawn at once over the wash (which is not laid while the button is down). A fill that is a whole colour (a tone, a chip's own) is no wash and has
/// none: a place that has one says it itself (`fade_fill_with_press`).
pub(super) fn press_of(fill: Hsla) -> Option<Hsla> {
    (fill.a > 0.0 && fill.a < 1.0).then(|| Hsla { a: (fill.a * PRESSED_STEP / HOVER_STEP).min(1.0), ..fill })
}

/// `fade_fill` for a button that has a fill of its own for the moment it is pressed (`active`): while the button is down the wash is not laid, so that what is seen is the pressed fill and not
/// the pressed fill with the pointer's wash over it. The caller says `active` itself, as it did with the plain hover.
pub fn fade_fill_with_press<E>(el: E, fill: Hsla) -> E
where
    E: Styled + ParentElement + StatefulInteractiveElement,
{
    fade_hover_with_press(el, fill, move |el| el.hover(move |style| style.bg(fill)))
}

/// `fade_fill` for a thing that has a fill of its own (`own`) that is see-through, which the plain hover style REPLACES with `lit`. A wash is laid over what the thing is, so laying `lit` as it
/// is would come to a third colour (a tint over a tint); what is laid is the one step that takes `own` to `lit` over whatever the thing stands on (`step_to`), and the thing ends on the colour
/// that the plain style gives it. Where `lit` is no stronger than `own` there is no step to lay and `lit` is laid as it is.
pub fn fade_fill_over<E>(el: E, own: Hsla, lit: Hsla) -> E
where
    E: Styled + ParentElement + StatefulInteractiveElement,
{
    fade_hover_with(el, step_to(own, lit), move |el| el.hover(move |style| style.bg(lit)))
}

/// The colour that, laid over `own`, comes to `lit` laid over the same ground, whatever the ground is: the alpha that is missing (`1 - (1 - lit) / (1 - own)`) in the colour that makes up what
/// `own` does not already give. Both are straight (not premultiplied) red, green, blue and alpha. A `lit` that is no stronger than `own`, or an `own` that is whole, has no such step, and the
/// answer is `lit`; a colour that the step would need beyond the range of a colour is held to the range, so that the end is near the plain one and never out of it.
pub(super) fn step_between(own: [f32; 4], lit: [f32; 4]) -> [f32; 4] {
    let (own_alpha, lit_alpha) = (own[3], lit[3]);
    if own_alpha >= 1.0 || lit_alpha <= own_alpha {
        return lit;
    }
    let alpha = (lit_alpha - own_alpha) / (1.0 - own_alpha);
    let channel = |at: usize| ((lit[at] * lit_alpha - own[at] * own_alpha * (1.0 - alpha)) / alpha).clamp(0.0, 1.0);
    [channel(0), channel(1), channel(2), alpha]
}

fn step_to(own: Hsla, lit: Hsla) -> Hsla {
    let (own, lit) = (own.to_rgb(), lit.to_rgb());
    let [r, g, b, a] = step_between([own.r, own.g, own.b, own.a], [lit.r, lit.g, lit.b, lit.a]);
    gpui_kit::Rgba { r, g, b, a }.into()
}

fn laid_with<E>(el: E, lit: Hsla, press: bool, plain: impl FnOnce(E) -> E) -> E
where
    E: Styled + ParentElement,
{
    if !widgets::moves() {
        return plain(el);
    }
    let mut el = el;
    let radii = el.style().corner_radii.clone();
    el.child(under_the_content(lit, radii, press))
}

fn faded<E>(el: E, theme: &Theme, tone: Tone, press: bool) -> E
where
    E: Styled + ParentElement + StatefulInteractiveElement,
{
    if !widgets::moves() {
        let el = el.hover_tone(theme, tone);
        return if press { el.pressed_tone(theme, tone) } else { el };
    }
    let mut el = if press { el.pressed_tone(theme, tone) } else { el };
    let radii = el.style().corner_radii.clone();
    let lit = design::hover(theme, tone);
    el.child(under_the_content(lit, radii, press))
}

