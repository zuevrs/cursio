//! Where the controls are, for the scripted runs of an offscreen build: a
//! control that has a name can be clicked by it, so that a run does not
//! depend on where on the card the control happens to be.
//!
//! A build for people leaves all of this out: `mark` gives nothing, and the
//! name is not even made.

use gpui_kit::AnyElement;

#[cfg(feature = "offscreen")]
use std::collections::BTreeMap;
#[cfg(all(not(test), feature = "offscreen"))]
use std::sync::Mutex;

/// Where a named control was drawn: x, y, width, height, opacity, dx, dy, in points from the top left of the window, and the frame that drew it.
#[cfg(feature = "offscreen")]
type Seen = (f32, f32, f32, f32, f32, f32, f32, Stamp);

/// The frame that a name was painted in: the number of the window and the number of the frame (`begin_frame`), or none for a name that was painted
/// where no frame was opened (a window test draws by itself and forgets by itself).
#[cfg(feature = "offscreen")]
type Stamp = Option<(u64, u64)>;

#[cfg(feature = "offscreen")]
std::thread_local! {
    /// The frame that is being drawn on this thread, between `begin_frame` and `end_frame`: a window is drawn, and its canvases painted, on one thread.
    static OPEN_FRAME: std::cell::Cell<Stamp> = const { std::cell::Cell::new(None) };
    /// How many frames were opened on this thread: the number that the next one has.
    static FRAMES_OPENED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The frame of a window is about to be drawn (`window` is its number): what its controls paint from now to `end_frame` is stamped with this frame.
#[cfg(feature = "offscreen")]
pub fn begin_frame(window: u64) {
    let number = FRAMES_OPENED.with(|opened| {
        opened.set(opened.get() + 1);
        opened.get()
    });
    OPEN_FRAME.with(|open| open.set(Some((window, number))));
}

/// The frame is drawn: the names of this window that it did not paint are gone. A control that a frame leaves out is not where it was drawn last (a pane that
/// was closed, a card that was put away, a Thread that a Terminal took the place of), and a script that pressed it by its name would press where nothing is,
/// or list a box that is not there. The names of another window, and those that no frame stamped, stay as they were.
#[cfg(feature = "offscreen")]
pub fn end_frame() {
    let Some((window, number)) = OPEN_FRAME.with(|open| open.take()) else { return };
    with_seen(|seen| {
        seen.retain(|_, at| match at.7 {
            Some((owner, frame)) => owner != window || frame == number,
            None => true,
        });
    });
}

/// The frame that a control painted now belongs to.
#[cfg(feature = "offscreen")]
fn stamp() -> Stamp {
    OPEN_FRAME.with(std::cell::Cell::get)
}

/// A name is painted: where, and in which frame. Painted where no frame is open (a draw that the platform asked for between two frames of a script), a name keeps
/// the frame it had, so that the next frame that leaves it out still takes it.
#[cfg(feature = "offscreen")]
fn put(seen: &mut BTreeMap<String, Seen>, name: String, mut at: Seen) {
    use std::collections::btree_map::Entry;
    match seen.entry(name) {
        Entry::Occupied(mut held) => {
            if at.7.is_none() {
                at.7 = held.get().7;
            }
            *held.get_mut() = at;
        }
        // A name that the table does not have is one that the last frame of its window did not paint (`end_frame`): this is its first frame, and its size is what it opened at.
        Entry::Vacant(room) => {
            FIRST_SIZES.with(|first| first.borrow_mut().insert(room.key().clone(), (at.2, at.3)));
            room.insert(at);
        }
    }
}

/// Takes out of the table the names that begin with `prefix` and that `takes` says are to go, except those that the window beside painted (`painted_beside`). The names that
/// begin with a prefix stand together in the table's order, from where the prefix itself would stand, so only that run is looked at: a sweep is made by a Thread for a hundred
/// prefixes in every frame, and a look at the whole table for each was the larger part of what the table cost.
#[cfg(feature = "offscreen")]
fn sweep(seen: &mut BTreeMap<String, Seen>, prefix: &str, takes: impl Fn(&str) -> bool) {
    use std::ops::Bound;
    let gone: Vec<String> = seen
        .range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
        .take_while(|(name, _)| name.starts_with(prefix))
        .filter(|(name, at)| takes(name) && !painted_beside(at))
        .map(|(name, _)| name.clone())
        .collect();
    for name in gone {
        seen.remove(&name);
    }
}

#[cfg(feature = "offscreen")]
std::thread_local! {
    /// The width and height that each name had in the first frame of its last appearance: a card that is put away and comes again has a new first frame (`first_size`).
    static FIRST_SIZES: std::cell::RefCell<BTreeMap<String, (f32, f32)>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// The width and height that the control of this name had in the first frame that painted it after it was away: what a card opened at, to be set beside what it is now
/// (`card_sizes`). None for a name that was never painted.
#[cfg(feature = "offscreen")]
pub fn first_size(name: &str) -> Option<(f32, f32)> {
    FIRST_SIZES.with(|first| first.borrow().get(name).copied())
}

/// Whether this name is that of a card that a head opens (the pane's card, the card of its programs, the pane's menu, the list of what is going on, the door of a hand-off):
/// the ones that open at the size they keep.
#[cfg(feature = "offscreen")]
fn is_a_head_card(name: &str) -> bool {
    let numbered = |prefix: &str| name.strip_prefix(prefix).is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()));
    numbered("tab-card-") || numbered("pane-proc-popover-") || matches!(name, "pane-menu" | "activity-card" | "handoff-door")
}

/// One line for each card of a head that is drawn now: its name, the size it had in its first frame, the size it has now, and `same` where the two are within half a point
/// and `differs` where they are not. A card that opens small and grows is the line that says `differs`.
#[cfg(feature = "offscreen")]
pub fn card_sizes() -> String {
    let names: Vec<String> = with_seen(|seen| seen.keys().filter(|name| is_a_head_card(name)).cloned().collect());
    let mut out = String::new();
    for name in names {
        let (Some((w0, h0)), Some((_, _, w, h, ..))) = (first_size(&name), drawn_of(&name)) else { continue };
        let same = (w0 - w).abs() <= 0.5 && (h0 - h).abs() <= 0.5;
        out.push_str(&format!("{name} first {w0:.1}x{h0:.1} now {w:.1}x{h:.1} {}\n", if same { "same" } else { "differs" }));
    }
    out
}

/// Where each named control was drawn last. In `cargo test`, each test thread runs its own `TestAppContext` and keeps its own table
/// so concurrent tests cannot wipe or overwrite one another's controls.
#[cfg(all(not(test), feature = "offscreen"))]
static SEEN: Mutex<BTreeMap<String, Seen>> = Mutex::new(BTreeMap::new());

#[cfg(all(not(test), feature = "offscreen"))]
static MOTION_STACK: Mutex<Vec<(f32, f32, f32)>> = Mutex::new(Vec::new());

#[cfg(all(test, feature = "offscreen"))]
std::thread_local! {
    static MOTION_STACK: std::cell::RefCell<Vec<(f32, f32, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(feature = "offscreen")]
fn with_motion_stack<R>(f: impl FnOnce(&mut Vec<(f32, f32, f32)>) -> R) -> R {
    #[cfg(not(test))]
    {
        f(&mut MOTION_STACK.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }
    #[cfg(test)]
    {
        MOTION_STACK.with(|stack| f(&mut stack.borrow_mut()))
    }
}

#[cfg(feature = "offscreen")]
fn current_motion() -> (f32, f32, f32) {
    with_motion_stack(|stack| stack.iter().fold((1.0, 0.0, 0.0), |(op, dx, dy), &(o, x, y)| (op * o, dx + x, dy + y)))
}

/// Runs `f` while recording an ancestor motion opacity and `(dx, dy)` offset for `probe::mark`.
#[cfg(feature = "offscreen")]
pub fn with_motion<R>(opacity: f32, offset: (f32, f32), f: impl FnOnce() -> R) -> R {
    with_motion_stack(|stack| stack.push((opacity, offset.0, offset.1)));
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            with_motion_stack(|stack| {
                stack.pop();
            });
        }
    }
    let _guard = Guard;
    f()
}

#[cfg(not(feature = "offscreen"))]
pub fn with_motion<R>(_opacity: f32, _offset: (f32, f32), f: impl FnOnce() -> R) -> R {
    f()
}

#[cfg(feature = "offscreen")]
struct MotionScope {
    inner: AnyElement,
    opacity: f32,
    offset: (f32, f32),
}

#[cfg(feature = "offscreen")]
impl gpui_kit::IntoElement for MotionScope {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

#[cfg(feature = "offscreen")]
impl gpui_kit::Element for MotionScope {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui_kit::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&gpui_kit::GlobalElementId>,
        _: Option<&gpui_kit::InspectorElementId>,
        window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::App,
    ) -> (gpui_kit::LayoutId, ()) {
        (self.inner.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui_kit::GlobalElementId>,
        _: Option<&gpui_kit::InspectorElementId>,
        _: gpui_kit::Bounds<gpui_kit::Pixels>,
        _: &mut (),
        window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::App,
    ) {
        let (opacity, offset) = (self.opacity, self.offset);
        with_motion(opacity, offset, || self.inner.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&gpui_kit::GlobalElementId>,
        _: Option<&gpui_kit::InspectorElementId>,
        _: gpui_kit::Bounds<gpui_kit::Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::App,
    ) {
        let (opacity, offset) = (self.opacity, self.offset);
        with_motion(opacity, offset, || self.inner.paint(window, cx));
    }
}

/// Wraps an element so any `probe::named` descendants record `opacity` and `offset` during `prepaint`/`paint`.
#[cfg(feature = "offscreen")]
pub fn with_opacity(opacity: f32, offset: (f32, f32), element: impl gpui_kit::IntoElement) -> AnyElement {
    use gpui_kit::IntoElement;
    MotionScope { inner: element.into_any_element(), opacity, offset }.into_any_element()
}

#[cfg(not(feature = "offscreen"))]
pub fn with_opacity(_opacity: f32, _offset: (f32, f32), element: impl gpui_kit::IntoElement) -> AnyElement {
    element.into_any_element()
}

#[cfg(all(test, feature = "offscreen"))]
std::thread_local! {
    static SEEN: std::cell::RefCell<BTreeMap<String, Seen>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

// The places each name was painted at since the last `start_counting_places`, as whole points `(x, y, width, height)`: a test of the window
// (`workspace::model_walk_tests`) asks which names stood at two places in one frame. A control that is painted twice at one place is one
// control; two at two places are two controls of one name, and `ctl NAME` could press only the last.
#[cfg(all(test, feature = "offscreen"))]
type Place = (i32, i32, i32, i32);

#[cfg(all(test, feature = "offscreen"))]
std::thread_local! {
    static PAINTED: std::cell::RefCell<BTreeMap<String, Vec<Place>>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

// The turn in which each name was last painted since the last `start_counting_places`, counted from one: a window paints its elements in the order of its tree, so the name with the
// greater number lies over the one with the less (`painted_over`). The first of the pair is the count. It is kept only once a test has started the count, so a window that never asks
// (`chat_ui::window_tests::hostile_third` holds the menu of two thousand models to a bound that it comes within a few KiB of) pays nothing for it.
#[cfg(all(test, feature = "offscreen"))]
std::thread_local! {
    static TURNS: std::cell::RefCell<Option<(u64, BTreeMap<String, u64>)>> = const { std::cell::RefCell::new(None) };
}

#[cfg(all(test, feature = "offscreen"))]
fn painted(name: &str, at: Seen) {
    let place = (at.0.round() as i32, at.1.round() as i32, at.2.round() as i32, at.3.round() as i32);
    PAINTED.with(|all| {
        let mut all = all.borrow_mut();
        let places = all.entry(name.to_string()).or_default();
        if !places.contains(&place) {
            places.push(place);
        }
    });
    TURNS.with(|turns| {
        if let Some((count, seen)) = turns.borrow_mut().as_mut() {
            *count += 1;
            match seen.get_mut(name) {
                Some(turn) => *turn = *count,
                None => {
                    seen.insert(name.to_string(), *count);
                }
            }
        }
    });
}

/// Whether `name` was painted after `other` since `start_counting_places`, so that it lies over it: none if either was not painted in that time. A test of the window asks it of a
/// control and of the scene that is laid over a card (`workspace::head_over_scene_tests`), where a picture of the pixels would have to read colours.
#[cfg(all(test, feature = "offscreen"))]
pub fn painted_over(name: &str, other: &str) -> Option<bool> {
    TURNS.with(|turns| {
        let turns = turns.borrow();
        let (_, seen) = turns.as_ref()?;
        Some(seen.get(name)? > seen.get(other)?)
    })
}

// What each name was painted at last, cut to what the elements round it let through (an `overflow_hidden` box clips what lies outside it): a test of the window asks whether a
// control that is laid out past the edge of its card is drawn past it (`visible_part`). The box that `mark` and `spots` read is the control's layout box, which no clip changes.
#[cfg(all(test, feature = "offscreen"))]
std::thread_local! {
    static VISIBLE: std::cell::RefCell<BTreeMap<String, [f32; 4]>> = const { std::cell::RefCell::new(BTreeMap::new()) };
}

#[cfg(all(test, feature = "offscreen"))]
fn visible_through(name: &str, bounds: gpui_kit::Bounds<gpui_kit::Pixels>, window: &gpui_kit::Window) {
    let seen = bounds.intersect(&window.content_mask().bounds);
    let at = [f32::from(seen.origin.x), f32::from(seen.origin.y), f32::from(seen.size.width), f32::from(seen.size.height)];
    VISIBLE.with(|all| all.borrow_mut().insert(name.to_string(), at));
}

/// Where the control of this name was painted last, cut to what the elements round it let through: left, top, width and height, none if it was never painted. A control that is
/// wholly outside such a box has no width or no height left.
#[cfg(all(test, feature = "offscreen"))]
pub fn visible_part(name: &str) -> Option<[f32; 4]> {
    VISIBLE.with(|all| all.borrow().get(name).copied())
}

/// Starts the count of the places that names are painted at: the frame that is drawn next is the first of it.
#[cfg(all(test, feature = "offscreen"))]
pub fn start_counting_places() {
    PAINTED.with(|all| all.borrow_mut().clear());
    TURNS.with(|turns| *turns.borrow_mut() = Some((0, BTreeMap::new())));
}

/// The names that were painted at more than one place since `start_counting_places`, one line for each, with the places.
#[cfg(all(test, feature = "offscreen"))]
pub fn names_at_two_places() -> Vec<String> {
    PAINTED.with(|all| {
        all.borrow().iter().filter(|(_, places)| places.len() > 1).map(|(name, places)| format!("{name} at {places:?}")).collect()
    })
}

#[cfg(feature = "offscreen")]
fn with_seen<R>(f: impl FnOnce(&mut BTreeMap<String, Seen>) -> R) -> R {
    #[cfg(not(test))]
    {
        f(&mut SEEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }
    #[cfg(test)]
    {
        SEEN.with(|seen| f(&mut seen.borrow_mut()))
    }
}

std::thread_local! {
    /// Whether what is being built now is only the picture of something that is gone (`unnamed`): nothing in it is a control, so nothing in it is known by a name.
    static UNNAMED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Builds what `build` makes with no control in it known by a name: a card that was taken away is drawn for a moment where it stood, and a script, a test or a walk that looks for
/// the controls of that card must not find it a second time beside the live one.
pub fn unnamed<R>(build: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            UNNAMED.with(|flag| flag.set(self.0));
        }
    }
    let _restore = Restore(UNNAMED.with(|flag| flag.replace(true)));
    build()
}

/// Something to put among the children of a control, to have it known by
/// this name. It takes no room.
#[cfg(feature = "offscreen")]
pub fn mark(name: impl FnOnce() -> String) -> Option<AnyElement> {
    use gpui_kit::{IntoElement, Styled, canvas};
    if UNNAMED.with(std::cell::Cell::get) {
        return None;
    }
    let name = name();
    let prepaint_name = name.clone();
    Some(
        canvas(
            move |bounds, window, _| {
                // A window that is drawn for longer than the bound ends its test here (`testkit/wall.rs`).
                #[cfg(test)]
                crate::testkit::wall::on_draw();
                let offset = window.element_offset();
                let (ox, oy) = (f32::from(offset.x), f32::from(offset.y));
                let (opacity, mdx, mdy) = current_motion();
                let at = (
                    f32::from(bounds.origin.x),
                    f32::from(bounds.origin.y),
                    f32::from(bounds.size.width),
                    f32::from(bounds.size.height),
                    opacity,
                    ox + mdx,
                    oy + mdy,
                    stamp(),
                );
                with_seen(|seen| put(seen, prepaint_name, at));
                (ox, oy)
            },
            move |bounds, (ox, oy), window, _| {
                let (opacity, mdx, mdy) = current_motion();
                let at = (
                    f32::from(bounds.origin.x),
                    f32::from(bounds.origin.y),
                    f32::from(bounds.size.width),
                    f32::from(bounds.size.height),
                    opacity,
                    ox + mdx,
                    oy + mdy,
                    stamp(),
                );
                #[cfg(test)]
                painted(&name, at);
                #[cfg(test)]
                visible_through(&name, bounds, window);
                #[cfg(not(test))]
                let _ = window;
                with_seen(|seen| put(seen, name, at));
            },
        )
        // At the corner of what it is in, whatever is in front of it: a parent that is not a row or a column would
        // put it where it would have been if it were a child like the others, after them.
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element(),
    )
}

#[cfg(not(feature = "offscreen"))]
pub fn mark(_: impl FnOnce() -> String) -> Option<AnyElement> {
    None
}

/// A control, known by a name to the scripted runs of an offscreen build.
pub fn named<E: gpui_kit::ParentElement>(element: E, name: impl FnOnce() -> String) -> E {
    element.children(mark(name))
}

/// A control that is painted by hand and finds its place only as it paints (a canvas that stands where a rule of the frame says, or not at
/// all) has no element of its own to carry a mark: it says where it stood, in the window's pixels, with this. `forget_exact` is its end.
#[cfg(feature = "offscreen")]
pub fn note(name: &str, bounds: gpui_kit::Bounds<gpui_kit::Pixels>) {
    let (opacity, dx, dy) = current_motion();
    let at = (f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height), opacity, dx, dy, stamp());
    #[cfg(test)]
    painted(name, at);
    with_seen(|seen| put(seen, name.to_string(), at));
}

#[cfg(not(feature = "offscreen"))]
pub fn note(_: &str, _: gpui_kit::Bounds<gpui_kit::Pixels>) {}

/// What a label is called in a name: its letters and digits, or this
/// instead when it has none (a language written in its own letters).
/// A window that speaks another language names a control by the English of its words (`i18n::source`), so that it has one name in every language
/// and the script that presses it does not depend on the language; a text that has no English (a file's name, a person's own words) is made a name
/// as it stands.
pub fn slug(label: &str, instead: impl FnOnce() -> String) -> String {
    letters_of(called_as(crate::i18n::source(label)), instead)
}

/// The words that a text was called by before its spelling changed (`probe_names.tsv`), so that a script's name for a control does not change with the spelling: the text itself where
/// the file has no line for it.
fn called_as(english: &str) -> &str {
    static NAMES: std::sync::OnceLock<std::collections::HashMap<&'static str, &'static str>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        include_str!("probe_names.tsv").lines().filter(|line| !line.is_empty() && !line.starts_with('#')).filter_map(|line| line.split_once('\t')).collect()
    });
    names.get(english).copied().unwrap_or(english)
}

pub use crate::i18n::letters_of;

/// A card is about to be drawn again: what was known of its controls is not
/// to be believed any more.
///
/// Where a frame of one window is open (a scripted run draws the first window and then the settings window), only that window's names go: the names of the other windows are theirs,
/// and the card that is drawn now is not to wipe what the window beside it painted a moment ago. With no frame open (a window test draws by itself) everything goes.
pub fn forget() {
    #[cfg(feature = "offscreen")]
    with_seen(|seen| match stamp() {
        Some((window, _)) => seen.retain(|_, at| at.7.is_some_and(|(owner, _)| owner != window)),
        None => seen.clear(),
    });
}

/// The number of the window that painted this name last, where a frame stamped it (`begin_frame`): which window a script's press on the name goes to.
#[cfg(feature = "offscreen")]
pub fn window_of(name: &str) -> Option<u64> {
    with_seen(|seen| seen.get(name).and_then(|at| at.7).map(|(window, _)| window))
}

/// Whether the window that painted this name is the one beside the window whose frame is open. A sweep by name is made by the window that draws, for the names it may have painted, and the
/// settings are a window of their own beside the first with names that begin as the first window's do (`terminal-scrollbar-always` and `terminal-scrollbar`, `tabs-fill` and `tabs-`,
/// `files-machine-0` and `files-`, `card-usage-30d` and `card-`): the first window's sweep must not take what the settings painted a moment before. Where no frame is open (a window test
/// draws by itself), or where no frame stamped the name, nothing is beside and the sweep takes it, as it always did.
#[cfg(feature = "offscreen")]
fn painted_beside(at: &Seen) -> bool {
    matches!((stamp(), at.7), (Some((open, _)), Some((owner, _))) if owner != open)
}

/// The same for the controls whose names start with this: they are about to
/// be drawn again, or not at all. Where a frame is open the names of the window beside it stay (`painted_beside`), as in `forget`.
pub fn forget_named(prefix: &str) {
    #[cfg(feature = "offscreen")]
    with_seen(|seen| sweep(seen, prefix, |_| true));
    #[cfg(not(feature = "offscreen"))]
    let _ = prefix;
}

/// The control of exactly this name is not drawn now: it is not where it was. (`forget_named` takes every name that begins with
/// its argument, and `pane-proc-1` is the beginning of `pane-proc-10`.) A name that the window beside painted is that window's (`tooltip` is one that both paint).
pub fn forget_exact(name: &str) {
    #[cfg(feature = "offscreen")]
    with_seen(|seen| {
        if seen.get(name).is_some_and(|at| !painted_beside(at)) {
            seen.remove(name);
            // The next frame that paints it is a first frame again.
            FIRST_SIZES.with(|first| first.borrow_mut().remove(name));
        }
    });
    #[cfg(not(feature = "offscreen"))]
    let _ = name;
}

/// The controls of the tabs (`tab-3`, `tab-disc-3-0`, `tab-more-3`): a tab that is gone must not be
/// found where it was. Other names that begin with `tab-` are not theirs, and the window beside keeps its own (`painted_beside`).
pub fn forget_tabs() {
    #[cfg(feature = "offscreen")]
    with_seen(|seen| {
        sweep(seen, "tab-", |name| {
            let numbered = name.strip_prefix("tab-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()));
            numbered || name.starts_with("tab-disc-") || name.starts_with("tab-more-")
        });
    });
}

/// The middle of the control of this name, in points.
#[cfg(feature = "offscreen")]
pub fn centre(name: &str) -> Option<(f32, f32)> {
    with_seen(|seen| seen.get(name).map(|(x, y, w, h, ..)| (x + w / 2.0, y + h / 2.0)))
}

/// The last drawn bounds, opacity and motion offset `(x, y, w, h, opacity, dx, dy)` of `name`.
#[cfg(feature = "offscreen")]
pub fn drawn_of(name: &str) -> Option<(f32, f32, f32, f32, f32, f32, f32)> {
    with_seen(|seen| seen.get(name).map(|&(x, y, w, h, opacity, dx, dy, _)| (x, y, w, h, opacity, dx, dy)))
}

#[cfg(not(feature = "offscreen"))]
pub fn drawn_of(_name: &str) -> Option<(f32, f32, f32, f32, f32, f32, f32)> {
    None
}

/// Where a context menu (`ContextMenu` / `Shift-F10` / `Menu`) opens for a control whose probe name is `probe_name`: if the
/// pointer (`window.mouse_position()`) is inside the control's last drawn bounds, it opens at the pointer's position; otherwise
/// it opens at the control's left edge just under the row (`(x, y + h)`), or `fallback` when the bounds are not in the table.
pub fn context_menu_at(probe_name: &str, fallback: (f32, f32), window: &gpui_kit::Window) -> gpui_kit::Point<gpui_kit::Pixels> {
    let mouse = window.mouse_position();
    let (mx, my) = (crate::scale::design(f32::from(mouse.x)), crate::scale::design(f32::from(mouse.y)));
    if let Some((x, y, w, h, ..)) = drawn_of(probe_name) {
        if w > 0.0 && h > 0.0 && mx >= x && mx <= x + w && my >= y && my <= y + h {
            return mouse;
        }
        return gpui_kit::point(crate::scale::px(x), crate::scale::px(y + h));
    }
    gpui_kit::point(crate::scale::px(fallback.0), crate::scale::px(fallback.1))
}

/// The name and middle of the lowest control starting with `prefix` whose vertical centre lies in `y_min..=y_max`.
#[cfg(feature = "offscreen")]
pub fn lowest_with_prefix(prefix: &str, y_min: f32, y_max: f32) -> Option<(String, (f32, f32))> {
    with_seen(|seen| {
        seen.iter()
            .filter_map(|(name, (x, y, w, h, ..))| {
                let cy = y + h / 2.0;
                (name.starts_with(prefix) && cy >= y_min && cy <= y_max).then(|| (name.clone(), (x + w / 2.0, cy)))
            })
            .max_by(|a, b| a.1.1.total_cmp(&b.1.1))
    })
}

/// Every control that is known, one to a line.
#[cfg(feature = "offscreen")]
pub fn all() -> String {
    with_seen(|seen| {
        seen.iter()
            .map(|(name, (x, y, w, h, ..))| format!("{name}: {x:.0} {y:.0} {w:.0} {h:.0}\n"))
            .collect()
    })
}

/// Every control that was painted by the window numbered `window`, one to a line (a script's `controls FILE agent`): two windows draw some names alike, and the registry keeps the one
/// that painted a name last.
#[cfg(feature = "offscreen")]
pub fn all_in(window: u64) -> String {
    with_seen(|seen| {
        seen.iter()
            .filter(|(_, at)| at.7.is_some_and(|(owner, _)| owner == window))
            .map(|(name, (x, y, w, h, ..))| format!("{name}: {x:.0} {y:.0} {w:.0} {h:.0}\n"))
            .collect()
    })
}

/// The flags of the PROCESS that a window test may turn and that the tests after it would find (b667). `motion_flags::ASKED_FOR_LESS` is one flag for the whole test process: a test that
/// turns it and does not put it back leaves motion off for every window test that runs after it in the same process and asks for nothing (r155: build124's `sidebar_hide_tests` left it, and
/// six tests of two other files failed, only in the order that one process gave them).
///
/// Only a flag that IS the process's is read here. `notify::pretend_active` is a thread's own in a test (`pretend_active_is_isolated_per_test_thread`: the flag was a global once and
/// leaked), so it cannot reach another test, and forty tests of five files end with it set and harm nothing: reading it would turn them red for a leak that cannot happen. A new flag
/// that is global (a `static` that a window test can turn) is one more field of `ProcessFlags` and one more arm of `Flag`.
///
/// The variables of the environment are NOT read here either: a test that does not take the window lock sets `HOME` for a while (`chat_ui::tests::suggested_files`), and a change that is
/// seen when a window test ends is as likely to be its neighbour's as its own. `flag_rules` reads the sources for those.
#[cfg(all(test, feature = "offscreen"))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ProcessFlags {
    asked_for_less: bool,
}

/// One flag of the process that a test left turned.
#[cfg(all(test, feature = "offscreen"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flag {
    AskedForLess,
}

#[cfg(all(test, feature = "offscreen"))]
impl Flag {
    /// What the failure says of it: the flag, and the call that gives it back.
    fn words(self) -> &'static str {
        match self {
            Flag::AskedForLess => "`motion_flags::ASKED_FOR_LESS` (motion asked away; give it back with `widgets::forget_the_ask_for_less_in_test()`)",
        }
    }

    /// Puts the flag where a process starts it, so that the tests after the one that left it do not find it turned.
    fn put_back(self) {
        match self {
            Flag::AskedForLess => crate::widgets::forget_the_ask_for_less_in_test(),
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
impl ProcessFlags {
    fn read() -> ProcessFlags {
        ProcessFlags { asked_for_less: crate::widgets::asked_for_less_in_test() }
    }

    /// The flags that are turned now and were not when `found` was read: what a test that found the process one way and leaves it another has to give back. A flag
    /// that was found turned is not its doing (an earlier test that never held the lock turned it), and a flag it turned and turned off again is no leak.
    fn turned_since(self, found: ProcessFlags) -> Vec<Flag> {
        let mut turned = Vec::new();
        if self.asked_for_less && !found.asked_for_less {
            turned.push(Flag::AskedForLess);
        }
        turned
    }
}

/// The controls of a window are known to one registry (`SEEN`): one window test at a time opens a window.
#[cfg(all(test, feature = "offscreen"))]
pub struct WindowGuard {
    /// The home of the window test (b644): an empty folder made for it, which `procinfo::home()` gives on this thread until the test lets go, so that a window that lists projects, shows
    /// `~` or reads what an agent keeps at home does not read the folders of whoever runs the test. Dropped first, so the home is the one it was before the lock goes. A test that took a
    /// home of its own before it took the lock keeps that one (`None` here). A test that wants the home folder the WINDOW has reads `procinfo::home()` once the window is open and never before
    /// it: the value read before the lock is the Mac's, and a window that compares a path with its home does not agree with it (`start_in_folder_tests`, `open_from_outside_tests`).
    _home: Option<crate::testkit::home::ThrowawayHome>,
    /// What the store of model lists (`small_jobs`) held for the agents when the lock was taken: it is the process's, a Thread that opens its model menu writes it, and the window test after this
    /// one would find the list that this one left (`small_jobs::Kept`). It sits before the mutex, so it is given back while the lock is still held, also when the test fails.
    _models: crate::testkit::small_jobs::Kept,
    _file: Option<std::fs::File>,
    /// The place in the lock of the process, given back after the file so that the test that takes it next finds the file free (`Taken`).
    _taken: Taken,
    /// When the lock was taken: how long it was kept is what a window test costs the gate (see `Drop`).
    taken: std::time::Instant,
    /// The process's flags as the test found them when it took the lock: a test leaves them so (see `Drop`).
    found: ProcessFlags,
}

/// What the gate reads as the cost of a window test (fix161 t1, b573). The gate deals its shards by what each test costs, and a window test costs the time it keeps this lock, because the window
/// tests of a process wait for it one after another. From the order of the result lines alone that time cannot be told: a test that takes the lock in pieces and gives it back between them (the
/// walk of `fuzz_found_tests` did) is charged only its last piece, and the quick test that waited behind it the rest (10 s on a test that takes 0.1 s). So when `CURSIO_LOCK_TIMES` names a file (the
/// gate gives each shard one of its own), every hold is added to it as a line `TEST<TAB>SECONDS`, TEST being the name of the thread, which libtest gives the name of the test. Nothing is written when the
/// variable is not set, which is every run but the gate's.
///
/// It is also where a test that leaves a flag of the process turned is told (b667, `ProcessFlags`, proved by `leak_tests`): the lock is let go once for each window test, at its end.
#[cfg(all(test, feature = "offscreen"))]
impl Drop for WindowGuard {
    fn drop(&mut self) {
        if let Some(path) = std::env::var_os("CURSIO_LOCK_TIMES") {
            note_hold(std::path::Path::new(&path), std::thread::current().name(), self.taken.elapsed());
        }
        let left = ProcessFlags::read().turned_since(self.found);
        if left.is_empty() {
            return;
        }
        // b667: a test that lets go of the lock with a flag of the process turned is the one that fails, by name, and the flag is put back so that the tests after it are not its victims. A test that
        // fails by itself and leaves one is told on the side, since a panic while one is in flight ends the whole process.
        for flag in &left {
            flag.put_back();
        }
        let who = std::thread::current().name().unwrap_or("a window test").to_owned();
        let turned: Vec<&str> = left.iter().map(|flag| flag.words()).collect();
        let words = format!(
            "{who} left the process's flags turned when it let go of the window lock: {}. They were put back, so that the tests after it find a process as it starts, but a test gives back what it \
             turned before its window goes, well or not (a guard whose `Drop` does it, as `workspace::sidebar_hide_tests::Held`)",
            turned.join("; ")
        );
        if std::thread::panicking() {
            eprintln!("{words}");
        } else {
            panic!("{words}");
        }
    }
}

/// Adds the line of one hold to the file of the gate: one `write` of a whole line, so that two threads of the process never share a line. A thread with no name has no test to say, and a file that
/// cannot be written is no fault of the test that held the lock.
#[cfg(all(test, feature = "offscreen"))]
fn note_hold(path: &std::path::Path, thread: Option<&str>, held: std::time::Duration) {
    use std::io::Write as _;
    let Some(name) = thread else { return };
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(format!("{name}\t{:.3}\n", held.as_secs_f64()).as_bytes());
    }
}

/// Who has the window lock now and since when: a test that waits for it names the holder when the hold has gone on too long.
#[cfg(all(test, feature = "offscreen"))]
struct Holder {
    test: String,
    since: std::time::Instant,
}

#[cfg(all(test, feature = "offscreen"))]
static HOLDER: std::sync::Mutex<Option<Holder>> = std::sync::Mutex::new(None);

/// Rung when the window lock is given back, for the test that waits for it.
#[cfg(all(test, feature = "offscreen"))]
static LET_GO: std::sync::Condvar = std::sync::Condvar::new();

#[cfg(all(test, feature = "offscreen"))]
std::thread_local! {
    /// Whether this thread holds the window lock now: a test that asks for it again, which is what a window opened under the one it holds does, would wait for itself.
    static HOLDS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The place in the window lock that a guard holds: giving it back says so to the thread, to the record of the holder and to the test that waits.
#[cfg(all(test, feature = "offscreen"))]
struct Taken;

#[cfg(all(test, feature = "offscreen"))]
impl Drop for Taken {
    fn drop(&mut self) {
        HOLDS.with(|holds| holds.set(false));
        *HOLDER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        LET_GO.notify_one();
    }
}

/// How long a window test may hold the window lock before the tests that wait behind it call it stuck. The longest hold seen in a run of thousands of window tests is under two minutes,
/// so ten minutes is a test that waits for something that will not come. A run once lost 55 minutes to one: every window test of it waited behind it.
#[cfg(all(test, feature = "offscreen"))]
const HELD_TOO_LONG: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// How often a test that waits for the window lock looks at how long the holder has had it. The holder's letting go wakes the waiter at once; this is for a holder that never does.
#[cfg(all(test, feature = "offscreen"))]
const WAIT_TICK: std::time::Duration = std::time::Duration::from_secs(5);

/// Takes the process-wide window lock (`cursio-window-lock-{pid}`) before a test opens an offscreen window or reads `probe`.
///
/// It does not wait for ever. A test that asks for it while it holds it (a second window opened under the first) fails at once and says so, and a test that waits behind a holder
/// that has had it for `HELD_TOO_LONG` fails and names the holder, so that one stuck test is a few reds with its name and not an hour in which every window test stands still.
#[cfg(all(test, feature = "offscreen"))]
pub fn lock_window() -> WindowGuard {
    take_window_lock(HELD_TOO_LONG, WAIT_TICK)
}

/// `lock_window` with its two limits as arguments, so that a test of them takes a moment and not ten minutes.
#[cfg(all(test, feature = "offscreen"))]
fn take_window_lock(limit: std::time::Duration, tick: std::time::Duration) -> WindowGuard {
    let test = std::thread::current().name().unwrap_or("a window test").to_owned();
    if HOLDS.with(std::cell::Cell::get) {
        panic!(
            "{test} asked for the window lock while it holds it: a window opened under a window waits for itself, and every window test of the run waits behind it. \
             Let go of the first guard before the second, or open both windows under one"
        );
    }
    {
        let mut holder = HOLDER.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        while let Some(has) = holder.as_ref() {
            let held = has.since.elapsed();
            if held >= limit {
                let words = format!(
                    "{test} waited for the window lock, which {} has held for {} s: a test that holds it that long is stuck (most likely on a window opened under its first), \
                     and the tests behind it fail now and do not wait one after the other for an hour",
                    has.test,
                    held.as_secs()
                );
                drop(holder);
                panic!("{words}");
            }
            holder = LET_GO.wait_timeout(holder, tick).unwrap_or_else(|poisoned| poisoned.into_inner()).0;
        }
        *holder = Some(Holder { test, since: std::time::Instant::now() });
    }
    HOLDS.with(|holds| holds.set(true));
    // From here the lock is given back when the guard goes, and when something below panics.
    let place = Taken;
    let path = std::env::temp_dir().join(format!("cursio-window-lock-{}", std::process::id()));
    // One file for every thread of the process, locked on purpose, so no test can take it away: it goes when the process ends.
    static TAKEN_AWAY_AT_EXIT: std::sync::Once = std::sync::Once::new();
    TAKEN_AWAY_AT_EXIT.call_once(|| crate::testkit::scratch::remove_at_exit(&path));
    let file = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(path).ok();
    #[cfg(unix)]
    if let Some(ref f) = file {
        unsafe { libc::flock(std::os::unix::io::AsRawFd::as_raw_fd(f), libc::LOCK_EX) };
    }
    forget();
    crate::machines::forget_kept_hosts();
    crate::testkit::config::forget_test_marks();
    let home = (!crate::testkit::procinfo::home_is_pinned_in_test()).then(|| crate::testkit::home::ThrowawayHome::new("window-home"));
    WindowGuard { _home: home, _models: crate::testkit::small_jobs::Kept::take(), _file: file, _taken: place, taken: std::time::Instant::now(), found: ProcessFlags::read() }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::*;

    /// The words of the file that the tool which deals the tests into shards reads (`read_locks`): the name of the test, a tab, the seconds with three decimals, one line for each hold; a
    /// thread with no name adds nothing; a folder that is not there adds nothing and is no fault.
    #[test]
    fn a_hold_of_the_window_lock_is_a_line_of_the_name_of_the_test_and_its_seconds() {
        let dir = crate::testkit::scratch::fresh("lock-times");
        let file = dir.join("locks-1.tsv");
        note_hold(&file, Some("workspace::a_tests::one"), std::time::Duration::from_millis(1500));
        note_hold(&file, Some("workspace::a_tests::two"), std::time::Duration::from_micros(250));
        note_hold(&file, Some("workspace::a_tests::one"), std::time::Duration::from_secs(2));
        note_hold(&file, None, std::time::Duration::from_secs(9));
        note_hold(&dir.join("not-there").join("locks.tsv"), Some("workspace::a_tests::three"), std::time::Duration::from_secs(1));
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, "workspace::a_tests::one\t1.500\nworkspace::a_tests::two\t0.000\nworkspace::a_tests::one\t2.000\n");
        assert!(!dir.join("not-there").exists(), "a hold never makes the folder of a file");
    }

    #[test]
    fn motion_stack_accumulates_opacity_and_offsets_and_pops_on_drop() {
        let _guard = lock_window();
        assert_eq!(current_motion(), (1.0, 0.0, 0.0));
        with_motion(0.5, (2.0, -4.0), || {
            assert_eq!(current_motion(), (0.5, 2.0, -4.0));
            with_motion(0.5, (1.0, 6.0), || {
                assert_eq!(current_motion(), (0.25, 3.0, 2.0));
            });
            assert_eq!(current_motion(), (0.5, 2.0, -4.0));
        });
        assert_eq!(current_motion(), (1.0, 0.0, 0.0));
        std::thread::scope(|s| {
            let a = s.spawn(|| {
                for _ in 0..200 {
                    with_motion(0.5, (1.0, 2.0), || {
                        assert_eq!(current_motion(), (0.5, 1.0, 2.0));
                    });
                    assert_eq!(current_motion(), (1.0, 0.0, 0.0));
                }
            });
            let b = s.spawn(|| {
                for _ in 0..200 {
                    with_motion(0.25, (-3.0, 4.0), || {
                        assert_eq!(current_motion(), (0.25, -3.0, 4.0));
                    });
                    assert_eq!(current_motion(), (1.0, 0.0, 0.0));
                }
            });
            a.join().unwrap();
            b.join().unwrap();
        });
    }

    /// The frame that a window is drawn in forgets what it did not paint (b1070). After a Thread had been put away for a Terminal, `controls` still listed the boxes of the
    /// panes that were closed, and `ctl NAME` of one of them pressed where nothing is. The names that a frame leaves out go when the frame ends; the names of another window,
    /// and those that no frame stamped (a window test draws by itself), stay.
    #[test]
    fn a_name_that_the_last_frame_of_its_window_did_not_paint_is_gone_and_the_names_of_other_windows_and_of_no_frame_stay() {
        let _guard = lock_window();
        let at = |x: f32| gpui_kit::Bounds {
            origin: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(8.0)),
            size: gpui_kit::size(gpui_kit::px(40.0), gpui_kit::px(20.0)),
        };
        // A Thread is in window 1: its send button and the head of its pane. The pill of the rail is window 2, with its one dot.
        begin_frame(1);
        note("chat-send", at(10.0));
        note("pane-head-3", at(60.0));
        end_frame();
        begin_frame(2);
        note("pill-dot", at(200.0));
        end_frame();
        assert_eq!((centre("chat-send"), centre("pane-head-3"), centre("pill-dot")), (Some((30.0, 18.0)), Some((80.0, 18.0)), Some((220.0, 18.0))));
        // The pane is a Terminal now: the next frame of window 1 paints the head alone, a little to the right. The send button is gone from the list and from the
        // places that a script finds a control at; the head is where that frame put it, and the pill, which is not window 1's, is untouched.
        begin_frame(1);
        note("pane-head-3", at(70.0));
        end_frame();
        assert_eq!(centre("chat-send"), None, "{}", all());
        assert_eq!(drawn_of("chat-send"), None);
        assert!(!all().contains("chat-send"), "{}", all());
        assert_eq!(centre("pane-head-3"), Some((90.0, 18.0)));
        assert_eq!(centre("pill-dot"), Some((220.0, 18.0)), "a frame of another window does not take the names of this one");
        // A name that was painted where no frame was open is nobody's to sweep, as it has always been: a frame of any window leaves it.
        note("outside", at(300.0));
        begin_frame(1);
        end_frame();
        assert_eq!(centre("outside"), Some((320.0, 18.0)));
        assert_eq!(centre("pane-head-3"), None, "a frame that paints nothing takes every name of its window");
        // A draw that the platform asked for between two frames paints a name where no frame is open: the name keeps the frame it had, so the next frame that
        // leaves it out still takes it.
        begin_frame(1);
        note("card-close", at(400.0));
        end_frame();
        note("card-close", at(400.0));
        begin_frame(1);
        end_frame();
        assert_eq!(centre("card-close"), None);
        // The end of a frame that was never begun takes nothing.
        end_frame();
        assert_eq!(centre("pill-dot"), Some((220.0, 18.0)));
    }

    /// A window that sweeps names by their beginning sweeps its own. The settings are a window of their own beside the first, and a name of theirs begins as one of the first window's can:
    /// the Terminal page's `terminal-scrollbar-always` with the `terminal-scrollbar` that a pane takes out of the list when its bar is not drawn, `tabs-fill` with `tabs-`, the Computers
    /// page's `files-machine-0` with `files-`, the Usage page's `card-usage-30d` with `card-`. A scripted step for the settings draws the first window after them, so its sweep took their names
    /// and `ctl terminal-scrollbar-always` found no control (the scripts of the Terminal, Rail, Tabs, Computers and Usage pages were red on it). Inside a frame a sweep takes the names of that
    /// frame's window and those that no frame stamped, by its beginning, by one exact name (`tooltip` is painted by both windows) and as the tabs'; with no frame open (a window test draws
    /// by itself) it takes every name, as it always did.
    #[test]
    fn a_sweep_of_names_by_their_beginning_takes_the_names_of_its_own_window_and_not_of_the_one_beside() {
        let _guard = lock_window();
        let at = |x: f32| gpui_kit::Bounds {
            origin: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(8.0)),
            size: gpui_kit::size(gpui_kit::px(40.0), gpui_kit::px(20.0)),
        };
        // The settings are window 2 and are drawn first; window 1 has the bar of a pane, the hide mark of its tabs, a file row and a card.
        begin_frame(2);
        note("terminal-scrollbar-always", at(10.0));
        note("tabs-fill", at(60.0));
        note("files-machine-0", at(110.0));
        note("card-usage-30d", at(160.0));
        note("tab-1", at(210.0));
        end_frame();
        begin_frame(1);
        note("terminal-scrollbar", at(300.0));
        note("tabs-hide-mark", at(350.0));
        note("file-row-0", at(400.0));
        note("card-top", at(450.0));
        note("tab-0", at(500.0));
        end_frame();
        // The next frame of window 1 paints none of its own, and sweeps their beginnings: its names go, the settings' stay.
        begin_frame(1);
        forget_named("terminal-scrollbar");
        forget_named("tabs-");
        forget_named("file-");
        forget_named("files-");
        forget_named("card-");
        forget_tabs();
        end_frame();
        let first: Vec<_> = ["terminal-scrollbar", "tabs-hide-mark", "file-row-0", "card-top", "tab-0"].map(centre).into();
        assert_eq!(first, [None; 5], "a window's sweep takes its own names: {}", all());
        let settings: Vec<_> = ["terminal-scrollbar-always", "tabs-fill", "files-machine-0", "card-usage-30d", "tab-1"].map(centre).into();
        assert_eq!(
            settings,
            [Some((30.0, 18.0)), Some((80.0, 18.0)), Some((130.0, 18.0)), Some((180.0, 18.0)), Some((230.0, 18.0))],
            "a sweep in the first window leaves what the settings window painted: {}",
            all()
        );
        // A name with no frame (painted between two frames) is nobody's, and the sweep of a window takes it.
        note("tabs-hide-always", at(550.0));
        begin_frame(1);
        forget_named("tabs-");
        end_frame();
        assert_eq!(centre("tabs-hide-always"), None);
        assert_eq!(centre("tabs-fill"), Some((80.0, 18.0)));
        // With no frame open every window's names go, as a window test that draws by itself has always had them go.
        forget_named("tabs-");
        assert_eq!(centre("tabs-fill"), None);
        assert_eq!(centre("terminal-scrollbar-always"), Some((30.0, 18.0)));
        // A name that both windows paint (`tooltip`) belongs to the one that painted it last: the other window's sweep of that exact name leaves it, and its own takes it.
        begin_frame(2);
        note("tooltip", at(600.0));
        end_frame();
        begin_frame(1);
        forget_exact("tooltip");
        end_frame();
        assert_eq!(centre("tooltip"), Some((620.0, 18.0)), "the first window's sweep of an exact name leaves the settings' tooltip");
        begin_frame(2);
        forget_exact("tooltip");
        end_frame();
        assert_eq!(centre("tooltip"), None);
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod leak_tests;

#[cfg(all(test, feature = "offscreen"))]
mod unnamed_tests;

#[cfg(all(test, feature = "offscreen"))]
mod lock_tests;

#[cfg(all(test, feature = "offscreen"))]
mod model_store_tests;

#[cfg(test)]
mod flag_rules;

#[cfg(test)]
mod motion_lock_order_tests;

#[cfg(test)]
mod names_in_russian_tests;

#[cfg(all(test, feature = "offscreen"))]
mod sweep_tests;
