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

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::{
    AnyElement, Corners, DispatchPhase, ElementId, HitboxBehavior, Hsla, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement,
    StatefulInteractiveElement, Styled, canvas, fill, linear_color_stop, linear_gradient, px,
};

use crate::design::springs::{self, Glide};
use crate::design::{self, Surface as _, Tone};
use crate::theme::Theme;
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

/// How much of the lit fill a thing shows now, and whether the button is down on it, as its own wash drew it in this frame (`fade_hover_telling`). A piece
/// that lies over the thing and has to be the colour that the thing is at every step of the way (`cover_plate`, `cover_veil`) reads it when it is drawn, which
/// is after the thing's wash, since the wash is the first of the thing's children. It is made anew by whoever draws the thing and the piece, for each frame's
/// drawing of them, and keeps nothing from one frame to the next: what is kept is the wash's.
#[derive(Clone, Debug, Default)]
pub struct LitNow(Rc<Cell<(f32, bool)>>);

impl LitNow {
    fn tell(&self, level: f32, down: bool) {
        self.0.set((level, down));
    }

    fn read(&self) -> (f32, bool) {
        self.0.get()
    }
}

/// The colour of a piece that lies over a thing whose wash shows `level` of the lit fill: the colour that the thing has at that step, so that the piece is
/// not told from it. It is the lit fill with the level as its alpha, which is what the wash lays; where the thing has a fill of its own that it was
/// before the lit one came over it (`under`, as a row that has the keyboard's ring has), that is laid under it and the piece is whole, so that what lies
/// beneath the piece does not show through. While the button is down it is the pressed tone, as the thing is.
fn cover_colour(theme: &Theme, tone: Tone, under: Option<Hsla>, level: f32, down: bool) -> Hsla {
    if down {
        return design::pressed(theme, tone);
    }
    let lit = design::hover(theme, tone).opacity(level.clamp(0.0, 1.0));
    under.map_or(lit, |under| crate::theme::over(lit, under))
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
/// given. `press` is whether the thing has a pressed fill of its own, which the lit fill must leave alone while the button is down on it. `shown`, when there is
/// one, is told how much of the fill is showing, at every frame.
fn under_the_content(lit: Hsla, radii: gpui_kit::CornersRefinement<gpui_kit::AbsoluteLength>, press: bool, shown: Option<LitNow>) -> AnyElement {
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
            if let Some(shown) = &shown {
                shown.tell(level, down);
            }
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
                let shown = lit.opacity(level);
                window.paint_quad(fill(bounds, shown).corner_radii(corners));
                #[cfg(all(test, feature = "offscreen"))]
                PAINTED.with(|painted| painted.borrow_mut().push((bounds, shown, corners)));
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
    faded(el, theme, tone, press, None)
}

/// `fade_hover` that also tells `shown` how much of the fill the thing shows at each frame, for a piece that lies over the thing and is to be the colour that
/// it is (`cover_plate`, `cover_veil`). Where motion is not wanted the thing has the plain hover style and tells nothing, and the piece is to be given the
/// plain style too (`widgets::moves` says which).
pub fn fade_hover_telling<E>(el: E, theme: &Theme, tone: Tone, press: bool, shown: &LitNow) -> E
where
    E: Styled + ParentElement + StatefulInteractiveElement,
{
    faded(el, theme, tone, press, Some(shown.clone()))
}

fn faded<E>(el: E, theme: &Theme, tone: Tone, press: bool, shown: Option<LitNow>) -> E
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
    el.child(under_the_content(lit, radii, press, shown))
}

/// The plate of a piece that lies over a thing that fades (`fade_hover_telling`): the first child of the piece, filling it with the colour that the thing has
/// at the step it is at (`cover_colour`), at every frame. `under` is the fill that the thing has of its own before the lit one comes over it, when it has one.
pub fn cover_plate(shown: &LitNow, theme: &Theme, tone: Tone, under: Option<Hsla>) -> AnyElement {
    cover(shown, theme, tone, under, false)
}

/// The same for the strip of a piece that goes from clear at its left to the colour of the thing at its right, so that what is cut by the piece goes into it
/// and is not cut off.
pub fn cover_veil(shown: &LitNow, theme: &Theme, tone: Tone, under: Option<Hsla>) -> AnyElement {
    cover(shown, theme, tone, under, true)
}

fn cover(shown: &LitNow, theme: &Theme, tone: Tone, under: Option<Hsla>, veil: bool) -> AnyElement {
    let (shown, theme) = (shown.clone(), *theme);
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let (level, down) = shown.read();
            let colour = cover_colour(&theme, tone, under, level, down);
            if colour.a <= 0.0 {
                return;
            }
            if veil {
                window.paint_quad(fill(bounds, linear_gradient(90.0, linear_color_stop(design::fade(colour, 0.0), 0.0), linear_color_stop(colour, 1.0))));
            } else {
                window.paint_quad(fill(bounds, colour));
                #[cfg(all(test, feature = "offscreen"))]
                PAINTED.with(|painted| painted.borrow_mut().push((bounds, colour, Corners::default())));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}
