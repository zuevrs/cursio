//! A wheel of Windows over Threads, in a window, for what the glide leaves to the rest of the window and for what it must not let through (`scroller.rs`, `wheel_glide`). A turn to the side (a tilt of the wheel, or
//! the wheel with Shift held: the Windows layer says it in the `x` of the delta and has no `y`) moves no row and begins no glide, and a turn that says both is the Thread's by its up and down. Two Threads in one
//! window are each moved by the wheel that is over them and by nothing that is over the other, whatever has the focus. An agent that writes on at the end of a Thread does not move a reader who is away from it, and a
//! notch moves him by what it says. The input is the window's own (`dispatch_event`) and the clock is the test's, moved by hand: none of it is a real display or a real wheel.

use super::scroll_scan::*;
use super::*;
// GPUI's own `px`, not the interface's scaled one that `super::*` brings: a wheel's delta and the places of an event are real points.
use gpui_kit::{Context, IntoElement, Modifiers, Render, ScrollDelta, div, point, px};

/// A notch of a wheel that the system turns one screen at a time, as the backend of the window says it (`wheel::screens`).
const SCREEN: f32 = u32::MAX as f32;

/// The Thread of the tests: turns that are over, far more than the pane shows.
fn thread(turns: usize) -> Scene {
    Scene { name: "native", history: finished(turns), later: Vec::new(), front: true, find: false }
}

/// The wheel with Shift held, as the Windows layer says it: the `x` of the delta is what the wheel turned.
fn shift() -> Modifiers {
    Modifiers { shift: true, ..Modifiers::none() }
}

/// A turn of the wheel over the middle of the list, as the window gets it, with the keys that are held.
fn dispatch_with(opened: &Opened, cx: &mut TestAppContext, delta: ScrollDelta, modifiers: Modifiers) {
    let at = opened.read(cx);
    let (x, y) = (at.left + at.width / 2.0, at.top + (at.bottom - at.top) / 2.0);
    cx.update_window(opened.handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
                position: point(px(x), px(y)),
                delta,
                modifiers,
                touch_phase: gpui_kit::TouchPhase::Moved,
                source: gpui_kit::ScrollSource::Pointer,
            }),
            cx,
        )
    })
    .expect("the window is open");
}

fn dispatch(opened: &Opened, cx: &mut TestAppContext, delta: ScrollDelta) {
    dispatch_with(opened, cx, delta, Modifiers::none());
}

/// A wheel that counts in lines turns `lines` of them, towards the end of the Thread where it is more than nothing (the reader goes on): a mouse says it with a minus.
fn notches(opened: &Opened, cx: &mut TestAppContext, lines: f32) {
    dispatch(opened, cx, ScrollDelta::Lines(point(0.0, -lines)));
}

/// What a notch counts: a line of the window.
fn line_of(opened: &Opened, cx: &mut TestAppContext) -> f32 {
    cx.update_window(opened.handle, |_, window, _| f32::from(window.line_height())).expect("the window is open")
}

/// How far a page key takes the list in this window: the height of its box less the margin (`MessageScrollerState::page`).
fn page_of(opened: &Opened, cx: &mut TestAppContext) -> f32 {
    let view = opened.view.clone();
    cx.update(|cx| view.read(cx).list.read(cx).page())
}

/// Whether the move of a wheel is on its way.
fn goes(opened: &Opened, cx: &mut TestAppContext) -> bool {
    let view = opened.view.clone();
    cx.update(|cx| view.read(cx).list.read(cx).wheel_goes())
}

/// Frames of the window, the clocks gone on by each of `steps` (milliseconds) before each is drawn: how far the reader has gone towards the end by each of them, from where `seen` was drawn. `seen` is the last
/// frame when it returns.
fn gone(opened: &Opened, cx: &mut TestAppContext, seen: &mut Snap, steps: &[u64]) -> Vec<f32> {
    let mut by = 0.0;
    let mut track = Vec::new();
    for ms in steps {
        opened.pass(cx, Duration::from_millis(*ms));
        let now = opened.draw(cx);
        by -= seen.step_to(&now).scroll;
        *seen = now;
        track.push(by);
    }
    track
}

/// A turn of the wheel to the side moves no row of the Thread and begins no glide: a tilt (`WM_MOUSEHWHEEL`) and the wheel with Shift held (`WM_MOUSEWHEEL` with the `x` of the delta), whatever they say, and a swipe that
/// says points to the side. What the wheel does to a box inside a row that scrolls to the side is that box's own (`nested_scroll`), and it is not asked here.
#[gpui_kit::test]
fn a_turn_to_the_side_moves_no_row_of_the_thread_and_begins_no_glide(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(1500.0));
    let mut seen = opened.draw(cx);
    let sideways = [
        (ScrollDelta::Lines(point(3.0, 0.0)), Modifiers::none()),
        (ScrollDelta::Lines(point(-3.0, 0.0)), Modifiers::none()),
        (ScrollDelta::Lines(point(-3.0, 0.0)), shift()),
        (ScrollDelta::Lines(point(40.0, 0.0)), shift()),
        (ScrollDelta::Lines(point(-120.0, 0.0)), Modifiers::none()),
        (ScrollDelta::Pixels(point(px(40.0), px(0.0))), Modifiers::none()),
        (ScrollDelta::Pixels(point(px(-40.0), px(0.0))), Modifiers::none()),
        (ScrollDelta::Lines(point(0.0, 0.0)), Modifiers::none()),
    ];
    for (delta, modifiers) in sideways {
        dispatch_with(&opened, cx, delta, modifiers);
    }
    assert!(!goes(&opened, cx), "no turn to the side begins a glide");
    let track = gone(&opened, cx, &mut seen, &[0, 17, 33, 100, 100, 200]);
    assert!(track.iter().all(|by| by.abs() < 0.5), "no row moves for a turn to the side: {track:?}");
}

/// A turn that says both ways is the Thread's by its up and down, when that is the more: the glide gives the rows what it says up and down and none of what it says across, whichever way across it says it. (A turn
/// that says more across is the side's.)
#[gpui_kit::test]
fn a_turn_that_says_more_up_and_down_than_across_is_the_threads_by_its_up_and_down_only(cx: &mut TestAppContext) {
    let opened = thread(30).open(cx, BIG);
    opened.put(cx, Start::Above(1500.0));
    let line = line_of(&opened, cx);
    let mut seen = opened.draw(cx);
    dispatch(&opened, cx, ScrollDelta::Lines(point(2.0, -3.0)));
    dispatch(&opened, cx, ScrollDelta::Lines(point(-2.0, -3.0)));
    assert!(goes(&opened, cx), "the glide has the turns");
    let track = gone(&opened, cx, &mut seen, &[0, 17, 17, 33, 50, 100, 100, 100, 100]);
    assert!((track[track.len() - 1] - 6.0 * line).abs() < 1.0, "six lines of the up and down, and none of the across: {} for {}", track[track.len() - 1], 6.0 * line);
    assert!(!goes(&opened, cx), "and the move is over");
}

/// The Thread of a turn at work: an answer that is being written, at the end of a long Thread.
fn at_work() -> Scene {
    let later = vec![user("Tell me what you find"), Event::Started, Event::Working { doing: None, secs: 12 }, said(answer(3, 60), true)];
    Scene { name: "native_at_work", history: finished(30), later, front: true, find: false }
}

/// What the agent tells the window, and the Thread that takes it in (the session's reader notifies after each batch of lines, and `hears` does not).
fn hear(opened: &Opened, cx: &mut TestAppContext, told: Vec<Event>) {
    cx.update(|cx| {
        opened.terminal.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        });
        opened.view.update(cx, |view, cx| view.sync(cx));
    });
}

/// More of the answer, as an agent writes it: words that go on the last message of the turn.
fn writes_on() -> Vec<Event> {
    vec![said(" and some more words of the answer, written on as the agent goes.".repeat(3), false)]
}

/// An agent that writes on at the end of the Thread does not move a reader who is away from it: the rows go by what the wheel says, a glide per notch, and by nothing else; the reader is away from the end when it is all
/// done, and the list does not follow the end.
#[gpui_kit::test]
fn while_the_agent_writes_on_a_reader_away_from_the_end_is_moved_by_the_wheel_and_by_nothing_else(cx: &mut TestAppContext) {
    let opened = at_work().open(cx, BIG);
    opened.put(cx, Start::Above(900.0));
    let line = line_of(&opened, cx);
    let mut seen = opened.draw(cx);
    let (mut moved, mut turned) = (0.0, 0.0);
    for k in 0..24u32 {
        hear(&opened, cx, writes_on());
        if k.is_multiple_of(3) {
            notches(&opened, cx, 3.0);
            turned += 3.0 * line;
        }
        opened.pass(cx, Duration::from_millis(17));
        let now = opened.draw(cx);
        moved -= seen.step_to(&now).scroll;
        seen = now;
    }
    let rest = gone(&opened, cx, &mut seen, &[50, 50, 100, 100, 100]);
    moved += rest[rest.len() - 1];
    assert!(turned > 600.0, "eight notches of three lines: {turned}");
    assert!((moved - turned).abs() < 2.0, "the rows went by what the notches said and by nothing that was written: {moved} for {turned}");
    let end = opened.read(cx);
    assert!(end.up && !end.follows, "the reader is still away from the end: up {}, follows {}", end.up, end.follows);
}

/// A notch of a wheel that is set to a screen at a time, while the agent writes on, is a page from where the reader is: not to the end of the Thread, which has grown by what was written, and not by the page and what was written.
#[gpui_kit::test]
fn a_screen_of_a_wheel_while_the_agent_writes_on_is_a_page_from_where_the_reader_is(cx: &mut TestAppContext) {
    let opened = at_work().open(cx, BIG);
    opened.put(cx, Start::Above(1400.0));
    let page = page_of(&opened, cx);
    let mut seen = opened.draw(cx);
    dispatch(&opened, cx, ScrollDelta::Lines(point(0.0, SCREEN)));
    let mut moved = 0.0;
    for _ in 0..24u32 {
        hear(&opened, cx, writes_on());
        opened.pass(cx, Duration::from_millis(17));
        let now = opened.draw(cx);
        moved -= seen.step_to(&now).scroll;
        seen = now;
    }
    let rest = gone(&opened, cx, &mut seen, &[50, 100, 100]);
    moved += rest[rest.len() - 1];
    assert!((moved + page).abs() < 1.5, "a notch away from the hand is a page towards the start, whatever was written: {moved} for {}", -page);
    let end = opened.read(cx);
    assert!(end.up && !end.follows, "the reader is away from the end: up {}, follows {}", end.up, end.follows);
}

// ---- two Threads in one window ------------------------------------------------------------------------------------------------------------

/// The width of each of the two panes, and their height.
const PANE: f32 = 420.0;
const HIGH: f32 = 700.0;

/// A window of two panes side by side, each a Thread of its own: the root has no state but the two views, as the panes of a workspace have none of each other's.
struct Pair {
    left: Entity<ChatView>,
    right: Entity<ChatView>,
}

impl Render for Pair {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .child(div().id("pair-left").w(px(PANE)).h_full().child(self.left.clone()))
            .child(div().id("pair-right").w(px(PANE)).h_full().child(self.right.clone()))
    }
}

/// The window of the two panes, drawn by hand at the clock that a test steps.
struct Twin {
    handle: AnyWindowHandle,
    left: Entity<ChatView>,
    right: Entity<ChatView>,
    _clock: crate::widgets::TestStepClockGuard,
    _guard: WindowGuard,
}

/// Two Threads in one window, the first of `left` and the second of `right`: each over a pane of an agent that is ready and has said what is given (`chat_window`, twice).
fn twin(cx: &mut TestAppContext, left: Vec<Event>, right: Vec<Event>) -> Twin {
    let clock = crate::widgets::step_clock_in_test();
    let guard = lock_window();
    let session = Session::connect(false).expect("a server inside the test");
    let theme = Theme::new(Appearance::Dark);
    let (handle, left, right) = cx.update(|cx| {
        gpui_kit::init(cx);
        let mut terminals = Vec::new();
        for (pane, said) in [(3, left), (4, right)] {
            let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(pane) };
            let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
            // The stand-in session has no such pane on its server, as in `chat_window`: the sink goes before the server's reply comes.
            session.unregister(info.id);
            let mut events = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some(format!("s{pane}")) }];
            events.extend(said);
            terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
            terminals.push(terminal);
        }
        let (handle, pair) = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let mut views = Vec::new();
            for terminal in &terminals {
                views.push(cx.new(|cx| {
                    let mut view = ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx);
                    view.draft_task = None;
                    if !view.draft(cx).is_empty() {
                        view.composer.update(cx, |input, cx| input.set_value("", window, cx));
                    }
                    view.mentions = Default::default();
                    view
                }));
            }
            cx.new(|_| Pair { left: views[0].clone(), right: views[1].clone() })
        })
        .expect("a window");
        let (left, right) = {
            let pair = pair.read(cx);
            (pair.left.clone(), pair.right.clone())
        };
        (handle, left, right)
    });
    let twin = Twin { handle, left, right, _clock: clock, _guard: guard };
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(2.0 * PANE), px(HIGH)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    twin.settle(cx, 300);
    twin
}

impl Twin {
    /// A frame of the window, with the clock where it is.
    fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            self.left.update(cx, |_, cx| cx.notify());
            self.right.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// The clocks of the window go on by `by`, and the tasks that were waiting for it run.
    fn pass(&self, cx: &mut TestAppContext, by: Duration) {
        crate::widgets::advance_clock(by);
        cx.executor().advance_clock(by);
        cx.run_until_parked();
    }

    /// `ms` of the clock in frames of 50 ms, the last one drawn.
    fn settle(&self, cx: &mut TestAppContext, ms: u64) {
        self.draw(cx);
        for _ in 0..ms.div_ceil(50) {
            self.pass(cx, Duration::from_millis(50));
            self.draw(cx);
        }
    }

    /// The views, the first of them the left one.
    fn views(&self) -> [&Entity<ChatView>; 2] {
        [&self.left, &self.right]
    }

    /// Where each Thread stands, in points from the start of its rows (`place`): the rows are all measured, so it is the true place.
    fn places(&self, cx: &mut TestAppContext) -> [f32; 2] {
        self.views().map(|view| cx.update(|cx| view.read(cx).list.read(cx).place()))
    }

    /// Whether each Thread has the move of a wheel on its way.
    fn goes(&self, cx: &mut TestAppContext) -> [bool; 2] {
        self.views().map(|view| cx.update(|cx| view.read(cx).list.read(cx).wheel_goes()))
    }

    /// Every row of each Thread is measured, and each is put at the row `at` from the start of its rows: the places are true ones after that.
    fn put(&self, cx: &mut TestAppContext, at: [usize; 2]) {
        for view in self.views() {
            cx.update(|cx| view.read(cx).list.read(cx).measure_every_row());
        }
        self.settle(cx, 100);
        for (view, item) in self.views().into_iter().zip(at) {
            cx.update(|cx| view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(item, cx))));
        }
        self.settle(cx, 600);
    }

    /// The focus goes to the Thread `which` (0 is the left one): a person clicks on a pane, or the keys take him to it.
    fn focus(&self, cx: &mut TestAppContext, which: usize) {
        let view = self.views()[which].clone();
        cx.update_window(self.handle, |_, window, cx| {
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
        })
        .expect("the window is open");
    }

    /// A turn of the wheel over the middle of the pane `which`.
    fn turn(&self, cx: &mut TestAppContext, which: usize, delta: ScrollDelta) {
        let (x, y) = (PANE * which as f32 + PANE / 2.0, HIGH / 2.0);
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(
                gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
                    position: point(px(x), px(y)),
                    delta,
                    modifiers: Modifiers::none(),
                    touch_phase: gpui_kit::TouchPhase::Moved,
                    source: gpui_kit::ScrollSource::Pointer,
                }),
                cx,
            )
        })
        .expect("the window is open");
    }

    fn line(&self, cx: &mut TestAppContext) -> f32 {
        cx.update_window(self.handle, |_, window, _| f32::from(window.line_height())).expect("the window is open")
    }

    /// How far a page key takes the pane `which`.
    fn page(&self, cx: &mut TestAppContext, which: usize) -> f32 {
        let view = self.views()[which].clone();
        cx.update(|cx| view.read(cx).list.read(cx).page())
    }
}

/// Two Threads in one window, with histories of their own (40 turns and 30), each at a place of its own: the wheel over a pane moves that pane and no other, and the pane that has the focus is not the one that the wheel
/// goes to. Turns that come in turn over the two panes, with the focus going from one to the other between them, are each pane's own sum.
#[gpui_kit::test]
fn two_threads_in_one_window_are_each_moved_by_the_wheel_over_them_and_by_nothing_over_the_other(cx: &mut TestAppContext) {
    let pair = twin(cx, finished(40), finished(30));
    pair.put(cx, [36, 24]);
    let line = pair.line(cx);
    let start = pair.places(cx);
    assert!(start[0] > 1000.0 && start[1] > 800.0 && (start[0] - start[1]).abs() > 100.0, "two places of their own: {start:?}");

    // A notch over the left pane (towards the end) while the focus is in the right one: the left goes, the right does not.
    pair.focus(cx, 1);
    pair.turn(cx, 0, ScrollDelta::Lines(point(0.0, -3.0)));
    assert_eq!(pair.goes(cx), [true, false], "only the pane that the wheel is over has a move");
    for _ in 0..12 {
        pair.pass(cx, Duration::from_millis(17));
        pair.draw(cx);
    }
    let places = pair.places(cx);
    assert!((places[0] - start[0] - 3.0 * line).abs() < 1.0, "the left pane went three lines towards its end: {} for {}", places[0] - start[0], 3.0 * line);
    assert!((places[1] - start[1]).abs() < 0.01, "and the right pane, which has the focus, stood: {}", places[1] - start[1]);

    // A notch over the right pane (towards its start) while the focus is in the left one.
    pair.focus(cx, 0);
    pair.turn(cx, 1, ScrollDelta::Lines(point(0.0, 3.0)));
    assert_eq!(pair.goes(cx), [false, true], "now the right pane has the move, and the left has none");
    for _ in 0..12 {
        pair.pass(cx, Duration::from_millis(17));
        pair.draw(cx);
    }
    let then = pair.places(cx);
    assert!((then[1] - places[1] + 3.0 * line).abs() < 1.0, "the right pane went three lines towards its start: {} for {}", then[1] - places[1], -3.0 * line);
    assert!((then[0] - places[0]).abs() < 0.01, "and the left pane stood: {}", then[0] - places[0]);

    // Turns that come in turn, a few milliseconds apart, with the focus going from one pane to the other between them: the left pane is turned by one line towards its end, the right by two towards its start, twelve times.
    for _ in 0..12 {
        pair.focus(cx, 1);
        pair.turn(cx, 0, ScrollDelta::Lines(point(0.0, -1.0)));
        pair.pass(cx, Duration::from_millis(5));
        pair.draw(cx);
        pair.focus(cx, 0);
        pair.turn(cx, 1, ScrollDelta::Lines(point(0.0, 2.0)));
        pair.pass(cx, Duration::from_millis(5));
        pair.draw(cx);
    }
    for _ in 0..40 {
        pair.pass(cx, Duration::from_millis(17));
        pair.draw(cx);
    }
    let last = pair.places(cx);
    assert_eq!(pair.goes(cx), [false, false], "both moves are over");
    assert!((last[0] - then[0] - 12.0 * line).abs() < 1.5, "the left pane is turned by its own twelve lines: {} for {}", last[0] - then[0], 12.0 * line);
    assert!((last[1] - then[1] + 24.0 * line).abs() < 1.5, "and the right by its own twenty-four, the other way: {} for {}", last[1] - then[1], -24.0 * line);
}

/// A move on its way in one pane goes on when the other pane is turned, by a wheel that says a screen as by one of lines: each pane's move is its own. A finger over a pane lets go of what is left of that pane's move, and
/// of no other's.
#[gpui_kit::test]
fn a_move_on_its_way_in_one_pane_goes_on_whatever_the_other_is_turned_by_and_a_finger_lets_go_of_its_own_pane_only(cx: &mut TestAppContext) {
    let pair = twin(cx, finished(40), finished(30));
    pair.put(cx, [36, 24]);
    let line = pair.line(cx);
    let page = pair.page(cx, 1);
    let start = pair.places(cx);

    // The left pane begins a notch of five lines; 40 ms into it the right pane is turned by a screen of a wheel that is set to turn one at a time.
    pair.turn(cx, 0, ScrollDelta::Lines(point(0.0, -5.0)));
    for _ in 0..2 {
        pair.pass(cx, Duration::from_millis(20));
        pair.draw(cx);
    }
    pair.turn(cx, 1, ScrollDelta::Lines(point(0.0, -SCREEN)));
    assert_eq!(pair.goes(cx), [true, true], "each pane has a move: the left its notch, the right its page");
    for _ in 0..40 {
        pair.pass(cx, Duration::from_millis(17));
        pair.draw(cx);
    }
    let places = pair.places(cx);
    assert!((places[0] - start[0] - 5.0 * line).abs() < 1.0, "the left pane's move went on to the end of its five lines: {} for {}", places[0] - start[0], 5.0 * line);
    assert!((places[1] - start[1] - page).abs() < 1.0, "and the right pane went its own page: {} for {page}", places[1] - start[1]);

    // Both panes have a notch of five lines on their way; 20 ms into them a finger comes over the left pane: it lets go of what is left of the left pane's move, and the right pane goes on to the end of its own.
    let before = places;
    pair.turn(cx, 0, ScrollDelta::Lines(point(0.0, -5.0)));
    pair.turn(cx, 1, ScrollDelta::Lines(point(0.0, -5.0)));
    pair.pass(cx, Duration::from_millis(20));
    pair.draw(cx);
    let mid = pair.places(cx);
    pair.turn(cx, 0, ScrollDelta::Pixels(point(px(0.0), px(-5.0))));
    assert_eq!(pair.goes(cx), [false, true], "the finger over the left pane let go of the left pane's move and left the right pane's");
    for _ in 0..40 {
        pair.pass(cx, Duration::from_millis(17));
        pair.draw(cx);
    }
    let after = pair.places(cx);
    assert!((after[1] - before[1] - 5.0 * line).abs() < 1.0, "the right pane went all of its five lines: {} for {}", after[1] - before[1], 5.0 * line);
    assert!((after[0] - mid[0] - 5.0).abs() < 1.0, "and the left pane went by the finger and by nothing more: {}", after[0] - mid[0]);
}
