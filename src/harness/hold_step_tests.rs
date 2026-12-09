//! The steps that take a control by its name and stay on it: `ctlhold` presses a control and keeps the button down, `ctlup` lets go of it (over another control, to take the press back),
//! and `ctlfocus` brings the keyboard to a stop of the Tab key. A picture of a button PRESSED or FOCUSED needed a point read from a dump, and a press stayed down until some click
//! elsewhere; these steps say the name and nothing else. Each is tried on a small stage with the function that the step is made of, given the words that a script gives it.

use super::{draw_now, focus_control, hold_control, let_go_control};
use crate::shell::Shell;
use crate::theme::{Appearance, Theme};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, WeakEntity, Window, WindowOptions, div, px,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// What a button of the stage was told: the presses that went down on it, and the clicks (a press and a release on the same control) that it got.
#[derive(Default)]
struct Told {
    downs: Cell<u32>,
    clicks: Cell<u32>,
}

impl Told {
    fn seen(&self) -> (u32, u32) {
        (self.downs.get(), self.clicks.get())
    }
}

/// Two buttons side by side, each counting what it was told.
struct Pair {
    left: Rc<Told>,
    right: Rc<Told>,
}

impl Render for Pair {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, told: &Rc<Told>| {
            let (down, click) = (told.clone(), told.clone());
            let element = div()
                .id(id)
                .w(px(100.0))
                .h(px(30.0))
                .flex_none()
                .on_mouse_down(MouseButton::Left, move |_, _, _| down.downs.set(down.downs.get() + 1))
                .on_click(move |_, _, _| click.clicks.set(click.clicks.get() + 1));
            crate::probe::named(element, || id.to_string())
        };
        div().w(px(300.0)).h(px(100.0)).flex().flex_row().gap(px(20.0)).child(button("hold-left", &self.left)).child(button("hold-right", &self.right))
    }
}

/// Three controls that are stops of the Tab key, named as `stop_here` says them and as the probe does. GPUI reads whether a handle is a stop from the handle, so each is made with `tab_stop(true)` as the
/// handles of the window's own stops are.
struct Stops {
    handles: [FocusHandle; 3],
}

impl Render for Stops {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::new(Appearance::Dark);
        let stop = |ix: usize, name: &'static str| {
            crate::probe::named(crate::controls::key_stop(div().id(name).w(px(80.0)).h(px(24.0)), &self.handles[ix], name, &theme), || name.to_string())
        };
        div().w(px(300.0)).h(px(100.0)).flex().flex_row().gap(px(10.0)).child(stop(0, "stop-a")).child(stop(1, "stop-b")).child(stop(2, "stop-c"))
    }
}

/// A window of a stage, drawn as the steps of a script draw it: a few frames, until every control is there.
fn open_stage<V: Render>(cx: &mut TestAppContext, build: impl FnOnce(&mut Context<V>) -> V + 'static) -> (AnyWindowHandle, Entity<V>) {
    let (window, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(build)).expect("a window")
    });
    let mut app = cx.to_async();
    for _ in 0..4 {
        draw_now(&window, &mut app);
    }
    (window, view)
}

/// A step run to its end: its waits are timers of 20 ms, which the clock of the test is moved over, and what it returns is given back.
fn finish<T: 'static, F: std::future::Future<Output = T> + 'static>(cx: &mut TestAppContext, step: impl FnOnce(gpui_kit::AsyncApp) -> F + 'static) -> T {
    let slot: Rc<RefCell<Option<T>>> = Rc::new(RefCell::new(None));
    let task = cx.spawn({
        let slot = slot.clone();
        move |app| async move {
            let out = step(app).await;
            *slot.borrow_mut() = Some(out);
        }
    });
    for _ in 0..200 {
        cx.run_until_parked();
        if slot.borrow().is_some() {
            break;
        }
        cx.executor().advance_clock(Duration::from_millis(20));
    }
    drop(task);
    let out = slot.borrow_mut().take();
    out.expect("the step ended")
}

/// The stop of the Tab key that has the keyboard, as `keyboard /tmp/k.txt` says it, and whether a key was the last input (which is when the ring that a key gives is drawn).
fn keyboard(cx: &mut TestAppContext, window: AnyWindowHandle) -> (Option<String>, bool) {
    cx.update_window(window, |_, window, _| (crate::controls::stop_here(window), window.last_input_was_keyboard())).expect("the window is open")
}

/// The keyboard put on the stop `ix` of a stage of `Stops`, as a click on a control does it, so that the first Tab has somewhere to move on from.
fn keyboard_to(cx: &mut TestAppContext, window: AnyWindowHandle, view: &Entity<Stops>, ix: usize) {
    let handle = view.read_with(&*cx, |stops, _| stops.handles[ix].clone());
    cx.update_window(window, |_, window, cx| window.focus(&handle, cx)).expect("the window is open");
    let mut app = cx.to_async();
    draw_now(&window, &mut app);
}

fn two_buttons(cx: &mut TestAppContext) -> (AnyWindowHandle, Rc<Told>, Rc<Told>) {
    let (left, right) = (Rc::new(Told::default()), Rc::new(Told::default()));
    let (window, _) = open_stage(cx, {
        let (left, right) = (left.clone(), right.clone());
        move |_| Pair { left, right }
    });
    (window, left, right)
}

#[gpui_kit::test]
fn ctlhold_presses_a_control_by_its_name_and_the_button_stays_down_until_ctlup_lets_go(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (window, left, right) = two_buttons(cx);
    let shell = WeakEntity::<Shell>::new_invalid();
    finish(cx, move |mut app| async move { hold_control(&window, &shell, &mut app, "hold-left").await }).expect("the control is drawn, and is pressed");
    assert_eq!(left.seen(), (1, 0), "the button went down on the control and has not come up: a press, and no click yet");
    assert_eq!(right.seen(), (0, 0), "the control beside it was not touched");
    // `ctlup` with no name lets go where the pointer stands, which is on the control that was pressed: the click is made now.
    finish(cx, move |mut app| async move { let_go_control(&window, &mut app, "").await }).expect("the button is let go");
    assert_eq!(left.seen(), (1, 1), "let go over the control that was pressed, it is the click that a tap makes");
    assert_eq!(right.seen(), (0, 0));
}

#[gpui_kit::test]
fn ctlup_over_another_control_takes_the_press_back_and_neither_control_is_clicked(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (window, left, right) = two_buttons(cx);
    let shell = WeakEntity::<Shell>::new_invalid();
    finish(cx, move |mut app| async move { hold_control(&window, &shell, &mut app, "hold-left").await }).expect("pressed");
    finish(cx, move |mut app| async move { let_go_control(&window, &mut app, "hold-right").await }).expect("let go over the other control");
    assert_eq!(left.seen(), (1, 0), "the control that was pressed is not clicked by a release somewhere else");
    assert_eq!(right.seen(), (0, 0), "and the control that the button was let go over never had the press: no click");
}

#[gpui_kit::test]
fn a_name_that_is_not_drawn_is_told_and_nothing_is_pressed_or_let_go(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (window, left, right) = two_buttons(cx);
    let shell = WeakEntity::<Shell>::new_invalid();
    let said = finish(cx, move |mut app| async move { hold_control(&window, &shell, &mut app, "nowhere-at-all").await }).expect_err("no such control");
    assert!(said.contains("nowhere-at-all"), "the line names what was asked for: {said}");
    assert_eq!((left.seen(), right.seen()), ((0, 0), (0, 0)), "nothing was pressed");
    let said = finish(cx, move |mut app| async move { let_go_control(&window, &mut app, "nowhere-at-all").await }).expect_err("no such control");
    assert!(said.contains("nowhere-at-all"), "{said}");
}

#[gpui_kit::test]
fn ctlfocus_presses_tab_until_the_stop_that_is_named_has_the_keyboard_and_a_key_was_the_last_input(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (window, view) = open_stage(cx, |cx| Stops { handles: [cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true)] });
    assert_eq!(keyboard(cx, window).0, None, "nothing has the keyboard in a window that has just opened");
    keyboard_to(cx, window, &view, 0);
    assert_eq!(keyboard(cx, window).0.as_deref(), Some("stop-a"), "the first stop has it");
    let pressed = finish(cx, move |mut app| async move { focus_control(&window, &mut app, "stop-c").await }).expect("the third stop is reached");
    assert_eq!(pressed, 2, "from the first stop Tab goes to the second and on to the third: two presses");
    let (stop, by_key) = keyboard(cx, window);
    assert_eq!(stop.as_deref(), Some("stop-c"));
    assert!(by_key && crate::controls::ring_shown(true, by_key), "the keyboard was brought by keys, so the ring that a key gives is drawn round it");
    // Already there: no press at all. And from the last stop Tab goes round to the first.
    assert_eq!(finish(cx, move |mut app| async move { focus_control(&window, &mut app, "stop-c").await }), Ok(0));
    assert_eq!(finish(cx, move |mut app| async move { focus_control(&window, &mut app, "stop-a").await }), Ok(1));
    assert_eq!(keyboard(cx, window).0.as_deref(), Some("stop-a"));
}

#[gpui_kit::test]
fn ctlfocus_gives_up_when_tab_comes_round_and_says_which_stops_it_passed(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (window, view) = open_stage(cx, |cx| Stops { handles: [cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true)] });
    keyboard_to(cx, window, &view, 0);
    let why = finish(cx, move |mut app| async move { focus_control(&window, &mut app, "stop-z").await }).expect_err("there is no such stop");
    assert!(why.contains("came round") && why.contains("stop-z") && why.contains("stop-a, stop-b, stop-c"), "the line says what was looked for and the stops that Tab passed: {why}");
    let why = finish(cx, move |mut app| async move { focus_control(&window, &mut app, "").await }).expect_err("a name is wanted");
    assert!(why.contains("name"), "{why}");
}

#[gpui_kit::test]
fn ctlfocus_from_a_window_with_nothing_focused_gets_to_the_stop_or_says_that_the_keyboard_went_nowhere(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let (window, _) = open_stage(cx, |cx| Stops { handles: [cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true)] });
    assert_eq!(keyboard(cx, window).0, None, "nothing has the keyboard in a window that has just opened");
    // Whether a Tab with nothing focused reaches the window's handler is the window's own: either way the step ends at once and says which, and never presses Tab sixty-four times in vain.
    match finish(cx, move |mut app| async move { focus_control(&window, &mut app, "stop-b").await }) {
        Ok(pressed) => {
            assert!(pressed <= 2, "the second stop is a press or two from nowhere, not {pressed}");
            assert_eq!(keyboard(cx, window).0.as_deref(), Some("stop-b"));
        }
        Err(why) => assert!(why.contains("nowhere") && why.contains("stop-b"), "the line says that the keyboard went nowhere and what was looked for: {why}"),
    }
}
