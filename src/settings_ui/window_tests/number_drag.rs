//! A number of Settings pulled sideways (`number_drag.rs`): the pointer is pressed on the number of a row and moved with the button down, as a hand does it, and what the window says of each
//! step is heard as a pick. What a distance makes is `value_after_drag` (its own tests); here is what the window does with it: which row answers, how far the keys held change a step, that a
//! press that does not move changes nothing and leaves the keyboard on the stepper, that Escape puts the number back and ends the pull, and that a stepper with no walk is not pulled.

use super::cursor_rows::into_view;
use super::keyboard_page::hit;
use super::*;
use gpui_kit::Modifiers;

fn terminal() -> Config {
    Config::parse("[font]\nsize = 13\n").expect("a config")
}

fn at(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(px(x), px(y))
}

/// Where the number of the row is drawn, in the middle: the place a hand presses it by.
fn middle_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, row: &str) -> (f32, f32) {
    let number = format!("{row}-value");
    into_view(cx, handle, view, &number);
    crate::probe::centre(&number).unwrap_or_else(|| panic!("{number} is not drawn"))
}

fn down(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to the place with the button down and the keys held.
fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32), modifiers: Modifiers) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: at(x, y), pressed_button: Some(gpui_kit::MouseButton::Left), modifiers };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The button is let go where the pointer is.
fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The number is pressed and the pointer goes a few points, which is what starts a pull; nothing is written by that.
fn take(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    down(cx, handle, (x, y));
    glide(cx, handle, (x + 3.0, y), Modifiers::none());
    glide(cx, handle, (x + 4.0, y), Modifiers::none());
}

/// Who has the keyboard, as the window says it.
fn keyboard_now(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find_map(|line| line.trim().strip_prefix("keyboard: ")).map(str::to_string).unwrap_or_default()
}

fn row_pulled(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<&'static str> {
    cx.update(|cx| view.read(cx).pulled_row())
}

fn sized(points: f64) -> Pick {
    Pick::FontSize(points as f32)
}

#[gpui_kit::test]
fn a_pull_sideways_makes_a_step_of_the_row_for_each_six_points_and_a_part_of_a_step_makes_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &terminal());
    let (picks, _listening) = listen(cx, &view);
    let (x, y) = middle_of(cx, handle, &view, "font-size");
    take(cx, handle, (x, y));
    assert_eq!(row_pulled(cx, &view), Some("font-size"), "the number is held");
    glide(cx, handle, (x + 5.0, y), Modifiers::none());
    assert!(picks.borrow().is_empty(), "five points are short of a step: {:?}", picks.borrow());
    glide(cx, handle, (x + 30.0, y), Modifiers::none());
    glide(cx, handle, (x + 31.0, y), Modifiers::none());
    glide(cx, handle, (x + 12.0, y), Modifiers::none());
    glide(cx, handle, (x - 6.0, y), Modifiers::none());
    release(cx, handle, (x - 6.0, y));
    // Five steps, then two, then one down from where it stood: a move that makes no new step (31 points after 30) says nothing.
    assert_eq!(*picks.borrow(), [sized(18.0), sized(15.0), sized(12.0)], "{:?}", picks.borrow());
    assert_eq!(row_pulled(cx, &view), None, "the button is up: nothing is held");
}

#[gpui_kit::test]
fn shift_makes_ten_steps_of_each_and_option_a_tenth_of_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &terminal());
    let (picks, _listening) = listen(cx, &view);
    let (x, y) = middle_of(cx, handle, &view, "font-size");
    take(cx, handle, (x, y));
    glide(cx, handle, (x + 6.0, y), Modifiers { shift: true, ..Modifiers::none() });
    glide(cx, handle, (x + 6.0, y), Modifiers { alt: true, ..Modifiers::none() });
    glide(cx, handle, (x + 6.0, y), Modifiers::none());
    release(cx, handle, (x + 6.0, y));
    assert_eq!(*picks.borrow(), [sized(23.0), sized(13.1), sized(14.0)], "Shift ten steps, Option a tenth, none one: {:?}", picks.borrow());
}

#[gpui_kit::test]
fn a_pull_goes_no_further_than_the_ends_of_the_rows_range(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &terminal());
    let (picks, _listening) = listen(cx, &view);
    let (x, y) = middle_of(cx, handle, &view, "font-size");
    take(cx, handle, (x, y));
    glide(cx, handle, (x + 600.0, y), Modifiers::none());
    glide(cx, handle, (x + 900.0, y), Modifiers::none());
    glide(cx, handle, (x - 600.0, y), Modifiers::none());
    release(cx, handle, (x - 600.0, y));
    assert_eq!(*picks.borrow(), [sized(f64::from(crate::settings_ui::TEXT_SIZES.1)), sized(f64::from(crate::settings_ui::TEXT_SIZES.0))], "the most, once, and then the least: {:?}", picks.borrow());
}

#[gpui_kit::test]
fn a_press_that_does_not_move_changes_nothing_and_gives_the_stepper_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &terminal());
    let (picks, _listening) = listen(cx, &view);
    let (x, y) = middle_of(cx, handle, &view, "font-size");
    down(cx, handle, (x, y));
    assert_eq!(keyboard_now(cx, &view), "font-size", "the press gave the stepper the keyboard");
    release(cx, handle, (x, y));
    assert!(picks.borrow().is_empty(), "a press that goes nowhere writes nothing: {:?}", picks.borrow());
    assert_eq!(row_pulled(cx, &view), None);
    // The keyboard is on the stepper, so an arrow key steps it by the one step it always had.
    hit(cx, handle, "up");
    assert_eq!(*picks.borrow(), [sized(14.0)], "{:?}; the keyboard is on {:?}", picks.borrow(), keyboard_now(cx, &view));
}

#[gpui_kit::test]
fn escape_while_the_number_is_held_puts_it_back_and_ends_the_pull(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &terminal());
    let (picks, _listening) = listen(cx, &view);
    let (x, y) = middle_of(cx, handle, &view, "font-size");
    take(cx, handle, (x, y));
    glide(cx, handle, (x + 30.0, y), Modifiers::none());
    assert!(cx.update(|cx| cx.has_active_drag()), "the number is held");
    hit(cx, handle, "escape");
    assert_eq!(*picks.borrow(), [sized(18.0), sized(13.0)], "it was written as it went and Escape wrote what it was: {:?}", picks.borrow());
    assert!(!cx.update(|cx| cx.has_active_drag()), "the pull is over");
    assert_eq!(row_pulled(cx, &view), None);
    // The pointer that still goes with the button down makes nothing more of it.
    glide(cx, handle, (x + 60.0, y), Modifiers::none());
    release(cx, handle, (x + 60.0, y));
    assert_eq!(picks.borrow().len(), 2, "{:?}", picks.borrow());
}

#[gpui_kit::test]
fn escape_before_the_number_has_moved_a_step_writes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &terminal());
    let (picks, _listening) = listen(cx, &view);
    let (x, y) = middle_of(cx, handle, &view, "font-size");
    take(cx, handle, (x, y));
    hit(cx, handle, "escape");
    assert!(picks.borrow().is_empty(), "nothing was written, so nothing is put back: {:?}", picks.borrow());
    assert_eq!(row_pulled(cx, &view), None);
    release(cx, handle, (x + 4.0, y));
}

#[gpui_kit::test]
fn a_stepper_that_has_no_walk_is_not_pulled(cx: &mut TestAppContext) {
    // On the Appearance page the scale of the interface says how it walks and the size of the sidebar's text, which begins at the system's, does not.
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = into_view(cx, handle, &view, "sidebar-text-size-up");
    assert!(boxes.has("sidebar-text-size-down") && boxes.has("ui-scale-down"), "both steppers are on the page: {:?}", boxes.0.keys().filter(|name| name.contains("-size") || name.contains("-scale")).collect::<Vec<_>>());
    assert!(boxes.has("ui-scale-value"), "a stepper with a walk has a number to pull");
    assert!(!boxes.has("sidebar-text-size-value"), "a stepper with none has not");
}
