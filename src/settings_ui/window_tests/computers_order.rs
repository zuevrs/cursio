//! The order of the computers by hand (`machine_order`, `computer_order.rs`): a line of Settings, Computers is taken and let go on the line of another, which it
//! takes the place of, and the order is what is written. The pointer is moved with the button down, as a hand does it, so what is tried is the kit's own drag.

use super::*;

fn machine(name: &str) -> crate::config::MachineConfig {
    crate::config::MachineConfig { name: name.into(), host: format!("me@{name}.example"), command: None, ssh_args: Vec::new(), watch: false }
}

fn three() -> Config {
    Config { machines: vec![machine("alpha"), machine("beta"), machine("gamma")], ..Config::default() }
}

fn at(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(px(x), px(y))
}

/// Where the line named `name` is drawn, in the middle of its press: the place a hand takes it by.
fn middle_of(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    (0..4)
        .find_map(|_| {
            crate::probe::centre(name).or_else(|| {
                drawn(cx, handle);
                crate::probe::centre(name)
            })
        })
        .unwrap_or_else(|| panic!("{name} is not drawn"))
}

fn down(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to the place, with the button down.
fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: at(x, y), pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The button is let go where the pointer is.
pub(super) fn release(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The line named `from` is taken in the middle and carried a little way, and then to the middle of the line named `to`: the carry is on, and the pointer is over it.
pub(super) fn carry_to(cx: &mut TestAppContext, handle: AnyWindowHandle, from: &str, to: &str) -> (f32, f32) {
    let start = middle_of(cx, handle, from);
    let end = middle_of(cx, handle, to);
    down(cx, handle, start);
    glide(cx, handle, (start.0 + 6.0, start.1 + 6.0));
    glide(cx, handle, (start.0 + 8.0, start.1 + 8.0));
    glide(cx, handle, end);
    end
}

fn names(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).config.machines.iter().map(|machine| machine.name.clone()).collect())
}

fn order_of(picks: &Rc<RefCell<Vec<Pick>>>) -> Vec<Vec<String>> {
    picks
        .borrow()
        .iter()
        .filter_map(|pick| if let Pick::MachineOrder(order) = pick { Some(order.clone()) } else { None })
        .collect()
}

#[gpui_kit::test]
fn a_computer_taken_by_hand_and_let_go_on_another_takes_its_place_and_the_order_is_written(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &three());
    let (picks, _listening) = listen(cx, &view);
    let end = carry_to(cx, handle, "machine-row-0", "machine-row-2");
    // While it is carried the line that it would take the place of is lit, and a card with its name follows the pointer.
    let carried = drawn(cx, handle);
    assert!(carried.has("machine-lit-2") && !carried.has("machine-lit-0") && !carried.has("machine-lit-1"), "{:?}", carried.0.keys().collect::<Vec<_>>());
    assert!(carried.has("computer-ghost"), "{:?}", carried.0.keys().collect::<Vec<_>>());
    release(cx, handle, end);
    // From above it goes under the line it is let go on, and what is written is the whole list, in the order it was left in.
    assert_eq!(order_of(&picks), [["beta", "gamma", "alpha"]], "{:?}", picks.borrow());
    assert_eq!(names(cx, &view), ["beta", "gamma", "alpha"], "the list stands so at once");
    let after = drawn(cx, handle);
    assert!(!after.has("machine-lit-2") && !after.has("computer-ghost"), "nothing is lit or carried once it is let go");
    assert!(after.at("machine-row-0").y < after.at("machine-row-1").y && after.at("machine-row-1").y < after.at("machine-row-2").y);
}

#[gpui_kit::test]
fn a_computer_taken_from_below_goes_over_the_line_it_is_let_go_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &three());
    let (picks, _listening) = listen(cx, &view);
    let end = carry_to(cx, handle, "machine-row-2", "machine-row-0");
    release(cx, handle, end);
    assert_eq!(order_of(&picks), [["gamma", "alpha", "beta"]], "{:?}", picks.borrow());
    assert_eq!(names(cx, &view), ["gamma", "alpha", "beta"]);
}

#[gpui_kit::test]
fn a_computer_let_go_on_its_own_line_changes_nothing_and_a_press_that_does_not_move_still_opens_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &three());
    let (picks, _listening) = listen(cx, &view);
    let end = carry_to(cx, handle, "machine-row-1", "machine-row-1");
    assert!(!drawn(cx, handle).has("machine-lit-1"), "a computer is not lit over its own line");
    release(cx, handle, end);
    assert!(picks.borrow().is_empty(), "{:?}", picks.borrow());
    assert_eq!(names(cx, &view), ["alpha", "beta", "gamma"]);
    // A press that does not move is the press that opens the line, as it was.
    click(cx, handle, "machine-row-1");
    assert!(drawn(cx, handle).has("forget-machine-1"), "the line opened");
    assert!(picks.borrow().is_empty(), "{:?}", picks.borrow());
}

#[gpui_kit::test]
fn this_mac_is_neither_taken_nor_a_place_to_let_go_on(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &three());
    let (picks, _listening) = listen(cx, &view);
    // It is not taken ...
    let end = carry_to(cx, handle, "machine-row-this-mac", "machine-row-2");
    release(cx, handle, end);
    assert!(picks.borrow().is_empty(), "{:?}", picks.borrow());
    assert_eq!(names(cx, &view), ["alpha", "beta", "gamma"]);
    // ... and no computer is let go on it, nor lit over it.
    let end = carry_to(cx, handle, "machine-row-2", "machine-row-this-mac");
    assert!(!drawn(cx, handle).0.keys().any(|name| name.starts_with("machine-lit-")), "nothing is lit over this Mac");
    release(cx, handle, end);
    assert!(picks.borrow().is_empty(), "{:?}", picks.borrow());
}
