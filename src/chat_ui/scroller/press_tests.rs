//! What a press on a row does to a list that follows its end (`MessageScrollerState::press`): the row stays where it is while the card that the press opens grows under it, the end that is
//! no longer followed is left alone by what is said later, and the list follows it again when the reader goes back to it. The rows are bare boxes in a bare list, so what the test reads is
//! the place of the row and whether the list follows, and nothing of how a Thread looks.

use super::*;
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, IntoElement, Render, TestAppContext, WindowOptions};

/// How many rows the list has, how tall each is, and which one is pressed: the third from the last, so that two rows stand under it at the end.
const ROWS: usize = 40;
const ROW: f32 = 100.0;
const PRESSED: usize = ROWS - 3;

/// A list of `ROWS` rows of `ROW` points; the pressed one is taller by what its card is (`card`, which the test sets as the move of a card sets it frame by frame).
struct Bare {
    list: Entity<MessageScrollerState>,
    card: Rc<Cell<f32>>,
}

impl Render for Bare {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        probe::forget_named("press-row-");
        let card = self.card.clone();
        let row = move |ix: usize, _: &mut Window, _: &mut App| {
            let height = ROW + if ix == PRESSED { card.get() } else { 0.0 };
            probe::named(div().w_full().h(px(height)), move || format!("press-row-{ix}"))
        };
        MessageScroller::new("press", self.list.clone(), row).jump_button(false).with_row_style(StyleRefinement::default().pb(px(0.0))).into_any_element()
    }
}

/// `count` frames of the window.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Bare>, count: usize) {
    for _ in 0..count {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
    }
}

/// Where the top of the pressed row was drawn in the last frame: none where it was not drawn at all (it is out of the box).
fn pressed_top() -> Option<f32> {
    probe::drawn_of(&format!("press-row-{PRESSED}")).map(|(_, y, ..)| y)
}

#[gpui_kit::test]
fn a_press_keeps_its_row_where_it_is_and_the_follow_of_the_end_comes_back_when_the_reader_goes_to_it(cx: &mut TestAppContext) {
    let _guard = probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    assert!(crate::widgets::moves(), "the hold is for a window that shows motion: the test needs one");
    let card = Rc::new(Cell::new(0.0f32));
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
            let list = cx.new(|cx| MessageScrollerState::new(ROWS, cx));
            cx.new(|_| Bare { list, card: card.clone() })
        })
        .expect("a window")
    });
    let list = cx.update(|cx| view.read(cx).list.clone());
    let follows = |cx: &mut TestAppContext| cx.update(|cx| list.read(cx).is_following_tail());
    let mut problems: Vec<String> = Vec::new();

    frames(cx, handle, &view, 4);
    assert!(follows(cx), "the list follows its end before the press");
    let at = pressed_top().expect("the pressed row is in the box when the list stands at its end");

    // The press lets go of the end, and measures the row again as the Thread's press does. Whether the list follows is not asked right after it: the window is drawn when an update leaves it dirty,
    // that frame has the card no taller than the row was, and a list that stands at its end takes it again in a frame like that. What the press did is read from where the rows stand.
    cx.update(|cx| {
        list.update(cx, |list, cx| {
            list.press(cx);
            list.remeasure_items(PRESSED..PRESSED + 1, cx);
        })
    });

    // The card grows under the row over a few frames. The first of them is no taller than the row was, and a list that stands at its end takes it again in a frame like that, so the row would be
    // carried up by every frame after it; the hold is what keeps the row where it is.
    for (step, height) in [0.0, 40.0, 120.0, 260.0, 400.0].into_iter().enumerate() {
        card.set(height);
        frames(cx, handle, &view, 1);
        match pressed_top() {
            Some(top) if (top - at).abs() <= 0.5 => {}
            other => problems.push(format!("with the card {height} points tall (frame {step}) the pressed row is at {other:?}, and it was at {at} when it was pressed")),
        }
        crate::widgets::advance_clock(Duration::from_millis(60));
    }
    if follows(cx) {
        problems.push("the list follows its end again while the card is open and its end is out of the box".to_string());
    }

    // The move is over and the hold has gone with it: the row is where it was, and the list still does not follow the end that is a card away.
    crate::widgets::advance_clock(Duration::from_millis(600));
    frames(cx, handle, &view, 2);
    if !pressed_top().is_some_and(|top| (top - at).abs() <= 0.5) {
        problems.push(format!("a moment after the card was open the pressed row is at {:?}, and it was at {at}", pressed_top()));
    }
    if follows(cx) {
        problems.push("a moment after the card was open the list follows its end again".to_string());
    }

    // What is said while the list is let go of does not carry it: a row that is added at the end leaves every row where it is.
    cx.update(|cx| list.update(cx, |list, cx| list.append(1, cx)));
    frames(cx, handle, &view, 3);
    if !pressed_top().is_some_and(|top| (top - at).abs() <= 0.5) {
        problems.push(format!("a row that was added moved the pressed row to {:?}, from {at}", pressed_top()));
    }
    if follows(cx) {
        problems.push("a row that was added made the list follow its end".to_string());
    }

    // The reader goes to the end: the list follows it again, and stands on it.
    cx.update(|cx| list.update(cx, |list, cx| list.scroll_to_end(cx)));
    frames(cx, handle, &view, 3);
    let below = cx.update(|cx| list.read(cx).below());
    if !follows(cx) || below > 0.5 {
        problems.push(format!("after the reader went to the end the list follows {} and its end is {below} points below the box", follows(cx)));
    }

    // A press whose first frame is drawn at once and whose next frame comes after the time of the hold is up (a stall, a clock that is stepped): the frame that ends the hold is held as well, or the
    // list takes the end at the card that had not grown in the first frame, and the next frame, which finds the card whole, carries the row up by all of it.
    card.set(0.0);
    frames(cx, handle, &view, 3);
    let again = pressed_top().expect("the pressed row is in the box when the list stands at its end");
    cx.update(|cx| {
        list.update(cx, |list, cx| {
            list.press(cx);
            list.remeasure_items(PRESSED..PRESSED + 1, cx);
        })
    });
    crate::widgets::advance_clock(Duration::from_millis(600));
    card.set(260.0);
    frames(cx, handle, &view, 1);
    if !pressed_top().is_some_and(|top| (top - again).abs() <= 0.5) {
        problems.push(format!("a frame that came after the time of the hold was up carried the pressed row to {:?}, from {again}", pressed_top()));
    }

    assert!(problems.is_empty(), "{problems:#?}");
}
