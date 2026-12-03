//! The three buttons shown over the top right corner for a window of Windows that hides them at rest (`chrome_when_list_away = "hover"`, his A979b of 2026-11-17: «светофор с другой
//! стороны и его бы тоже как-то прятать»; his A1159d of 2026-11-28 on how they looked: «не нравится как светофор виндоус выглядит»). The Mac hides the buttons of its corner and brings
//! them as a pill under the pointer (`workspace::chrome_pill`, `sidebar::reveal` is the one rule that says when); a Windows window does the same at the other corner, with the same rule and
//! the same coming and going (120 ms, fading, no wait), and what comes is the three buttons of the caption: minimize, maximize, close, in the order of Windows, the very strip that the bar
//! draws when it does not hide them (`caption::strip`), flush with the corner, with no capsule, rim, shadow or slide of its own: the system's buttons do not float. A window that is
//! maximized is no exception (his A1159e of 2026-11-28): its top is the same at rest and the buttons come at the same corner, which is the corner of the screen there. A window in full
//! screen has none: the bar draws none of the three there (`rules::room`) and they are all the group holds.
//!
//! The group is drawn by the workspace (it knows the pointer, the clock and what the window is doing); the shell draws the buttons of a window that does not hide them (`wrap`, which
//! comes before the workspace in the frame). So the workspace says, in each frame it is drawn in, whether it hides the buttons now and how much of the right end of the top row the group
//! takes (`tell`), the bar and the heads that keep clear of the buttons read it (`caption::room`), and `wrap` reads it when the layout of the frame reaches the buttons (`late.rs`).
//! A window that says nothing in a frame (a page of the shell in the place of the workspace, a window with no tab) has its buttons drawn and its room kept, as before.
//!
//! The buttons here are the buttons of the bar in another place: the same names, the same picture and washes, and the same `window_control_area` each, so that the system moves,
//! minimizes, maximizes (and opens its snap layouts from the maximize button) and closes by them, from here as from the bar.

use super::rules::BUTTONS_WIDTH;
use crate::theme::Theme;
use gpui_kit::{AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _, Window, WindowId, div};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// How much of the right end of the top row the shown buttons take: the three of them, flush with the edge. What stands in the row keeps clear of this much, and of nothing at rest.
pub(crate) const ROOM: f32 = BUTTONS_WIDTH;

/// What the registry knows of one window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Entry {
    /// How many times the shell has drawn the window.
    frame: u64,
    /// What the workspace said last, and in which frame.
    told: Option<Told>,
}

/// What the workspace of a window said, and in which of its frames.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Told {
    frame: u64,
    /// How much of the right end of the top row the pill takes now; none where the buttons are not hidden.
    room: Option<f32>,
}

impl Entry {
    fn next_frame(&mut self) {
        self.frame += 1;
    }

    fn tell(&mut self, room: Option<f32>) {
        self.told = Some(Told { frame: self.frame, room });
    }

    /// What the workspace said in the frame that is drawn now; nothing where it said nothing in it.
    fn taken(&self) -> Option<f32> {
        self.told.filter(|told| told.frame == self.frame).and_then(|told| told.room)
    }
}

thread_local! {
    /// The windows of this thread: a window is one thread's.
    static WINDOWS: RefCell<BTreeMap<u64, Entry>> = const { RefCell::new(BTreeMap::new()) };
}

fn with<R>(window: &Window, then: impl FnOnce(&mut Entry) -> R) -> R {
    with_id(window.window_handle().window_id(), then)
}

fn with_id<R>(window: WindowId, then: impl FnOnce(&mut Entry) -> R) -> R {
    WINDOWS.with_borrow_mut(|windows| then(windows.entry(window.as_u64()).or_default()))
}

/// A window that is closed leaves its entry (and the rows of its bar, `widgets::forget_bar_rows`, which are kept the same way) where it was: nothing asks for them again, for a window that is
/// opened has an id of its own, so what stayed was one entry for each window that the program had ever opened. Called once, when the app starts, and it holds for every window after.
pub(crate) fn forget_closed_windows(cx: &mut App) {
    cx.on_window_closed(|_, window| {
        WINDOWS.with_borrow_mut(|windows| windows.remove(&window.as_u64()));
        crate::widgets::forget_bar_rows(window);
    })
    .detach();
}

/// The shell draws the window: one more frame of it. What the workspace says is for the frame it says it in.
pub(super) fn next_frame(window: &Window) {
    with(window, Entry::next_frame);
}

/// The workspace of this window says, in the frame it is drawn in, how much of the right end of the top row the pill takes: `Some(ROOM)` while the pill is shown, `Some(0.0)` where the
/// buttons are hidden and the pill is away, `None` where they are not hidden (the window is narrow, in full screen where there is no pill, or asked to show them always).
pub(crate) fn tell(window: &Window, room: Option<f32>) {
    with(window, |entry| entry.tell(room));
}

/// What the workspace said in this frame: how much of the right end of the top row the pill takes; none where the buttons are drawn as the window's own, or nothing was said.
pub(crate) fn taken(window: &Window) -> Option<f32> {
    with(window, |entry| entry.taken())
}

/// The buttons shown over the corner: the strip of the bar (`caption::strip`) in the corner of the window, as clear as `reveal` says (0 to 1) and nothing else. While `up` it takes the pointer
/// from what is under it (the places that move the window are drawn before it), so that a press on a button is not a press on the head under it; one that is going has no hold on what
/// is under it, though a button that can still be seen can still be pressed. A window that is `maximized` has the restore picture on its maximize button, as the bar's would.
pub(crate) fn pill(theme: Theme, active: bool, maximized: bool, reveal: f32, up: bool) -> AnyElement {
    // The same buttons as the bar's, in the state of the window: a maximized window hides them at rest as a window does, so its group is where its restore button is.
    let strip = super::strip(theme, maximized, active).id("chrome-pill-caption");
    let strip = if up { strip.occlude() } else { strip };
    crate::probe::named(
        div().id("chrome-pill").absolute().top_0().right_0().opacity(reveal).child(crate::probe::named(strip, || "chrome-pill-caption".to_string())),
        || "chrome-pill".to_string(),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::BarRow;
    use gpui_kit::{AppContext as _, Context, IntoElement, Render, TestAppContext, WindowOptions};

    #[test]
    fn what_the_workspace_says_in_a_frame_is_the_answer_of_that_frame_and_of_no_later_one() {
        let mut entry = Entry::default();
        assert_eq!(entry.taken(), None, "nobody has said anything: the buttons are drawn");
        entry.tell(Some(0.0));
        assert_eq!(entry.taken(), Some(0.0), "said at rest: hidden, no room kept");
        entry.next_frame();
        assert_eq!(entry.taken(), None, "a frame in which the workspace has said nothing (a page of the shell in its place) draws the buttons, whatever it said in the one before");
        entry.tell(Some(ROOM));
        assert_eq!(entry.taken(), Some(ROOM), "said with the pill shown");
        entry.tell(None);
        assert_eq!(entry.taken(), None, "said that the buttons are not hidden");
    }

    /// The content of a window that has nothing to draw.
    struct Nothing;

    impl Render for Nothing {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[gpui_kit::test]
    fn a_window_that_closes_takes_its_entry_and_the_rows_of_its_bar_with_it_and_leaves_the_other_windows_theirs(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        let open = |cx: &mut App| crate::theme::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Nothing)).expect("a window").0;
        let (first, second) = cx.update(|cx| {
            gpui_kit::init(cx);
            forget_closed_windows(cx);
            (open(cx), open(cx))
        });
        let row = BarRow { top: 0.0, bottom: 46.0, from: 0.0, to: 1280.0, below: true, line: 44.0 };
        let mut ids = Vec::new();
        for handle in [first, second] {
            cx.update_window(handle, |_, window, _| {
                tell(window, Some(0.0));
                crate::widgets::note_bar_rows(window, vec![row]);
                ids.push(window.window_handle().window_id());
            })
            .expect("the window is open");
        }
        let known = |id: WindowId| (WINDOWS.with_borrow(|windows| windows.contains_key(&id.as_u64())), crate::widgets::has_bar_rows(id));
        assert_eq!((known(ids[0]), known(ids[1])), ((true, true), (true, true)), "both windows are in both registries while they are open");
        cx.update_window(first, |_, window, _| window.remove_window()).expect("the window is open");
        cx.run_until_parked();
        assert_eq!(known(ids[0]), (false, false), "the window that closed is in neither registry");
        assert_eq!(known(ids[1]), (true, true), "the window that stays open keeps its entry and its rows");
        cx.update_window(second, |_, window, _| window.remove_window()).expect("the window is open");
        cx.run_until_parked();
        assert_eq!(known(ids[1]), (false, false), "and so does it when it closes");
    }

    #[test]
    fn an_entry_is_dropped_by_the_window_it_is_of_and_no_other() {
        let (one, two) = (WindowId::from(1), WindowId::from(2));
        with_id(one, |entry| entry.tell(Some(0.0)));
        with_id(two, |entry| entry.tell(Some(ROOM)));
        WINDOWS.with_borrow_mut(|windows| windows.remove(&one.as_u64()));
        assert_eq!(WINDOWS.with_borrow(|windows| windows.keys().copied().collect::<Vec<_>>()), vec![two.as_u64()]);
        assert_eq!(with_id(two, |entry| entry.taken()), Some(ROOM), "the other window's answer is as it was");
    }
}
