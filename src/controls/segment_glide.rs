//! The chosen choice of a row of choices slides (`segmented`, `segment`): the raised fill that says which one is chosen is not drawn by the
//! choice that is chosen but by the track under all of them, and when another choice is chosen it goes there, with the time and the curve of
//! `springs::SOFT`, where it was gone from one and there at the next. The choices are as wide as their words, so the pill carries its width
//! and its place together.
//!
//! How it is done with nothing said at the places that draw a row of choices: the track opens a scope as it is prepainted, the choice that is
//! chosen tells the scope where it stands, and the track closes the scope after its children and works out where the pill is. The track is
//! known from one frame to the next by the line of the code that made it and by where it stands in the window (an element state of the window,
//! kept for as long as the track is drawn in every frame), so two tracks made by one line of code are two. A choice that is chosen and stands
//! in no track (three words in a row with no well under them) draws its own fill where it stands, in the same pixels as it always did.
//!
//! Where motion is not wanted (`widgets::moves`: a scripted run, Reduce motion) the pill is at the chosen choice at once and in the pixels of
//! the choice itself, so a picture is what it was.

use std::cell::{Cell, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::panic::Location;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::{AnyElement, Bounds, ElementId, IntoElement, Pixels, Refineable as _, Style, Styled, Window, canvas, point, px, size};

use crate::design::springs::{self, Glide};
use crate::scale;
use crate::theme::Theme;
use crate::widgets;

/// A box as the move carries it: left, top, width and height in points, from the corner of the track.
pub(super) type Box4 = [f32; 4];

/// Where the pill of one track is, and the move that carries it from one choice to the next.
#[derive(Debug, Default)]
pub(super) struct Pill {
    /// The choice it is under (`id_of`) and the move that brings it there.
    under: Option<(u64, Glide<4>)>,
}

impl Pill {
    /// The pill is told that the choice `chosen` stands at `to` at `now`, and says where it is to be drawn.
    ///
    /// A choice that is not the one it was under sets it going from where it is, with the speed it has: one that is chosen while it is on its way
    /// turns it and does not begin again. The same choice at another place is a track that was laid out again (the window was made wider, a choice was
    /// added before it), and the pill stands there at once, unless it is on its way, which then ends there. The first choice that a track has is where
    /// it stands: nothing slides in.
    pub(super) fn follow(&mut self, chosen: u64, to: Box4, now: Instant) -> Box4 {
        match self.under.as_mut() {
            None => self.under = Some((chosen, Glide::resting(springs::SOFT, to, now))),
            Some((was, glide)) if *was != chosen => {
                *was = chosen;
                glide.retarget(to, now);
            }
            Some((_, glide)) if glide.target() != to => {
                if glide.settled(now) {
                    *glide = Glide::resting(springs::SOFT, to, now);
                } else {
                    glide.retarget(to, now);
                }
            }
            Some(_) => {}
        }
        self.under.as_ref().map_or(to, |(_, glide)| glide.drawn(now))
    }

    /// Whether the pill is on the choice and not on its way (or motion is not wanted): its box is then the box of the choice, as the layout gave it.
    pub(super) fn at_rest(&self, now: Instant) -> bool {
        self.under.as_ref().is_none_or(|(_, glide)| !widgets::moves() || glide.settled(now))
    }

    /// Whether the window must be drawn again for the pill to go on.
    pub(super) fn wants_frame(&self, now: Instant) -> bool {
        self.under.as_ref().is_some_and(|(_, glide)| glide.wants_frame(now))
    }

    /// No choice is chosen: the next one that is stands where it stands.
    pub(super) fn forget(&mut self) {
        self.under = None;
    }
}

/// What a track keeps from one frame to the next, and what it worked out for the frame that is drawn now.
#[derive(Default)]
struct Kept {
    pill: Pill,
    shown: Option<Shown>,
}

/// Where the pill is drawn in this frame: its box from the corner of the track, and the box of the choice itself when the pill is at rest on it.
#[derive(Clone, Copy)]
struct Shown {
    at: Box4,
    exact: Option<Bounds<Pixels>>,
}

/// A track as it is prepainted: where it stands, what it keeps, and the choices that said they are chosen.
struct Scope {
    track: Bounds<Pixels>,
    kept: Rc<RefCell<Kept>>,
    chosen: Vec<Chosen>,
}

/// A choice that is chosen, as it told the scope that holds it: which, where, and the word that the scope gives back when the pill is its fill.
struct Chosen {
    id: u64,
    at: Bounds<Pixels>,
    taken: Rc<Cell<bool>>,
}

std::thread_local! {
    /// The tracks that are being prepainted, the innermost last. A window is drawn on one thread, and a scope lives between the first child of its track and
    /// the end of its children.
    static OPEN: RefCell<Vec<Scope>> = const { RefCell::new(Vec::new()) };
}

#[cfg(test)]
std::thread_local! {
    /// The fills that were painted on this thread since they were last taken, for a test: `true` for the pill of a track, `false` for a choice that is no track's.
    static PAINTED: RefCell<Vec<(bool, Bounds<Pixels>)>> = const { RefCell::new(Vec::new()) };
}

/// The fills painted since the last call, in the order they were painted (a test reads what a frame drew).
#[cfg(test)]
pub(super) fn take_painted() -> Vec<(bool, Bounds<Pixels>)> {
    PAINTED.with(|painted| std::mem::take(&mut *painted.borrow_mut()))
}

/// The number of a choice for the move: from the id its caller gave it.
pub(super) fn id_of(id: &ElementId) -> u64 {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    hasher.finish()
}

/// What a track is called to the window between two frames: the line of the code that made it and the point where it stands, in whole points.
fn key_of(here: &Location<'_>, track: Bounds<Pixels>) -> usize {
    let mut hasher = DefaultHasher::new();
    (here.file(), here.line(), here.column(), f32::from(track.origin.x).round() as i32, f32::from(track.origin.y).round() as i32).hash(&mut hasher);
    hasher.finish() as usize
}

/// What a chosen choice is filled with (`chosen_fill`: the tone of a panel and what that casts, with the corner of a choice). A `Style` and not a box of its own, so
/// that it is painted as a box with this style is, shadow and all.
fn fill_of(theme: &Theme) -> Style {
    let mut raised = super::chosen_fill(theme);
    let mut style = Style::default();
    style.refine(raised.style());
    style
}

/// A fill at `at`: the pill, or the choice's own. On the Glass it has the line along its top edge (`controls::top_edge`) as the box of the choice has.
fn paint_fill(theme: &Theme, at: Bounds<Pixels>, pill: bool, window: &mut Window, cx: &mut gpui_kit::App) {
    fill_of(theme).paint(at, window, cx, |_, _| {});
    if theme.glass {
        let stand_in = scale::px(super::segment_corners().1.points() * 0.6);
        let line = Bounds::new(point(at.origin.x + stand_in, at.origin.y), size(at.size.width - stand_in - stand_in, scale::px(1.0)));
        window.paint_quad(gpui_kit::fill(line, theme.glass_fills.top));
    }
    #[cfg(test)]
    PAINTED.with(|painted| painted.borrow_mut().push((pill, at)));
    #[cfg(not(test))]
    let _ = pill;
}

/// The first child of a track: it opens the scope of the track as the track is prepainted, and paints the pill under the choices, which come after it.
pub(super) fn under_the_choices(theme: Theme, here: &'static Location<'static>) -> AnyElement {
    canvas(
        move |bounds, window, cx| {
            let key = ElementId::named_usize("segment-glide", key_of(here, bounds));
            let kept = window.use_keyed_state(key, cx, |_, _| Rc::new(RefCell::new(Kept::default()))).read(cx).clone();
            OPEN.with(|open| open.borrow_mut().push(Scope { track: bounds, kept: kept.clone(), chosen: Vec::new() }));
            kept
        },
        move |bounds, kept, window, cx| {
            let Some(shown) = kept.borrow().shown else { return };
            let at = shown.exact.unwrap_or_else(|| {
                Bounds::new(point(bounds.origin.x + px(shown.at[0]), bounds.origin.y + px(shown.at[1])), size(px(shown.at[2]), px(shown.at[3])))
            });
            paint_fill(&theme, at, true, window, cx);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The children of the track are prepainted: the scope is closed, and the pill is told where the one choice that is chosen stands. Two choices that are chosen
/// at once (a row that is not a choice of one) are no pill's to carry, so each draws its own fill.
pub(super) fn close(window: &mut Window) {
    let Some(scope) = OPEN.with(|open| open.borrow_mut().pop()) else { return };
    let now = widgets::now();
    let mut kept = scope.kept.borrow_mut();
    let [only] = scope.chosen.as_slice() else {
        kept.pill.forget();
        kept.shown = None;
        return;
    };
    only.taken.set(true);
    let (corner, at) = (scope.track.origin, only.at);
    let to = [f32::from(at.origin.x - corner.x), f32::from(at.origin.y - corner.y), f32::from(at.size.width), f32::from(at.size.height)];
    let drawn = kept.pill.follow(only.id, to, now);
    let exact = kept.pill.at_rest(now).then_some(at);
    kept.shown = Some(Shown { at: drawn, exact });
    if kept.pill.wants_frame(now) {
        window.request_animation_frame();
    }
}

/// A child of a choice that is chosen, the box of its pill (the choice's own width, `SEGMENT_INSET` in from it above and below): it tells the track that holds the choice where the pill stands. The fill is the pill's where a track
/// holds it, and its own where none does.
pub(super) fn chosen_mark(id: u64, theme: Theme) -> AnyElement {
    canvas(
        move |bounds, _, _| {
            let taken = Rc::new(Cell::new(false));
            let held = OPEN.with(|open| match open.borrow_mut().last_mut() {
                Some(scope) => {
                    scope.chosen.push(Chosen { id, at: bounds, taken: taken.clone() });
                    true
                }
                None => false,
            });
            (held, taken)
        },
        move |bounds, (held, taken), window, cx| {
            if !(held && taken.get()) {
                paint_fill(&theme, bounds, false, window, cx);
            }
        },
    )
    .absolute()
    .top(scale::px(super::SEGMENT_INSET))
    .bottom(scale::px(super::SEGMENT_INSET))
    .left_0()
    .right_0()
    .into_any_element()
}
