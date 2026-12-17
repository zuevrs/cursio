//! The sheet as it is drawn in a window: the names that a script presses, what a press asks of the window, and that the keyboard stays inside it.
//!
//! The agents are made up; nothing is started and the window is the test window of the toolkit. What a press on `Prepare a draft` makes is the window's business and is not here: the sheet
//! only says that it was pressed.

use super::*;
use crate::connection_help::case::{Account, Case};
use crate::connection_help::draft::{Environment, Field};
use crate::connection_help::offer::{Loops, Recipient};
use crate::connection_help::trouble::Seen;
use crate::probe::lock_window;
use crate::theme::Appearance;
use crate::thread_states::ended::Why as Ended;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Subscription, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::rc::Rc;

fn recipient() -> Recipient {
    Recipient { key: "b".to_string(), name: "Agent B".to_string(), account: Account::InUse, line: Ok("start b --tools none --approve ask -- b".to_string()) }
}

struct Opened {
    handle: AnyWindowHandle,
    view: Entity<HelpView>,
    said: Rc<RefCell<Vec<&'static str>>>,
    _subscription: Subscription,
}

fn opened(cx: &mut TestAppContext, recipients: &[Recipient]) -> Opened {
    let theme = Theme::new(Appearance::Dark);
    let env = Environment { cursio: "9.9.9".to_string(), system: "testos x86_64".to_string() };
    let case = Case::new(Seen::Ended(Ended::NotInstalled), "a", "Agent A");
    let sheet = Sheet::open(case, Decision::Trouble(Trouble::MissingProgram), recipients, &Loops::default(), &env);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| cx.new(|cx| HelpView::new(sheet, theme, window, cx))).expect("a window")
    });
    let said = Rc::new(RefCell::new(Vec::new()));
    let subscription = cx.update(|cx| {
        let said = said.clone();
        cx.subscribe(&view, move |_, event: &HelpEvent, _| {
            said.borrow_mut().push(match event {
                HelpEvent::Close => "close",
                HelpEvent::Do(_) => "do",
                HelpEvent::Look => "look",
                HelpEvent::Prepare => "prepare",
            })
        })
    });
    let opened = Opened { handle, view, said, _subscription: subscription };
    draw(cx, &opened);
    opened
}

fn draw(cx: &mut TestAppContext, o: &Opened) {
    cx.update_window(o.handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn is_drawn(name: &str) -> bool {
    crate::probe::centre(name).is_some()
}

fn press(cx: &mut TestAppContext, o: &Opened, name: &str) {
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn:\n{}", crate::probe::all()));
    let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
    cx.update_window(o.handle, |_, window, cx| {
        use gpui_kit::InputEvent as _;
        window.dispatch_event(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(), cx);
        window.dispatch_event(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
    })
    .expect("the window is open");
    draw(cx, o);
    cx.run_until_parked();
}

fn said(o: &Opened) -> Vec<&'static str> {
    o.said.borrow().clone()
}

#[gpui_kit::test]
fn the_parts_of_the_sheet_have_the_names_that_a_script_presses(cx: &mut TestAppContext) {
    let _guard = lock_window();
    crate::probe::forget();
    let _o = opened(cx, &[recipient()]);
    for name in [
        "help-sheet",
        "help-trouble",
        "help-step-0",
        "help-look",
        "help-to",
        "help-account",
        "help-opens-on",
        "help-thread",
        "help-field-toggle-cursio",
        "help-field-toggle-system",
        "help-cancel",
        "help-prepare",
    ] {
        assert!(is_drawn(name), "{name} is not drawn:\n{}", crate::probe::all());
    }
    assert!(!is_drawn("help-close"), "a sheet that asks has Cancel and Prepare, not Close");
}

#[gpui_kit::test]
fn a_sheet_with_nobody_to_ask_has_a_close_and_no_prepare(cx: &mut TestAppContext) {
    let _guard = lock_window();
    crate::probe::forget();
    let o = opened(cx, &[]);
    assert!(is_drawn("help-close"), "{}", crate::probe::all());
    assert!(is_drawn("help-local"), "the line that says why nobody is asked is drawn:\n{}", crate::probe::all());
    assert!(!is_drawn("help-prepare") && !is_drawn("help-cancel"));
    // Whatever is pressed, no Thread is asked for.
    o.view.update(cx, |view, cx| view.prepare(cx));
    assert!(said(&o).is_empty());
    press(cx, &o, "help-close");
    assert_eq!(said(&o), vec!["close"]);
}

#[gpui_kit::test]
fn prepare_is_asked_of_the_window_once_per_press_and_never_once_a_thread_is_being_made(cx: &mut TestAppContext) {
    let _guard = lock_window();
    crate::probe::forget();
    let o = opened(cx, &[recipient()]);
    press(cx, &o, "help-prepare");
    assert_eq!(said(&o), vec!["prepare"]);
    press(cx, &o, "help-prepare");
    assert_eq!(said(&o), vec!["prepare", "prepare"], "a press that the window does not answer is asked again: the sheet holds nothing back");
    // The window made the Thread: more presses, from the keyboard or a click, ask nothing.
    o.view.update(cx, |view, cx| view.made(cx));
    draw(cx, &o);
    press(cx, &o, "help-prepare");
    o.view.update(cx, |view, cx| view.prepare(cx));
    assert_eq!(said(&o), vec!["prepare", "prepare"]);
}

#[gpui_kit::test]
fn cancel_and_escape_put_the_sheet_away_and_ask_nothing_else(cx: &mut TestAppContext) {
    let _guard = lock_window();
    crate::probe::forget();
    let o = opened(cx, &[recipient()]);
    press(cx, &o, "help-cancel");
    assert_eq!(said(&o), vec!["close"]);
    cx.update_window(o.handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse("escape").expect("a keystroke"), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    assert_eq!(said(&o), vec!["close", "close"]);
}

#[gpui_kit::test]
fn a_step_button_and_the_look_ask_the_window_and_change_nothing_themselves(cx: &mut TestAppContext) {
    let _guard = lock_window();
    crate::probe::forget();
    let o = opened(cx, &[recipient()]);
    let before = o.view.read_with(cx, |view, _| view.describe());
    press(cx, &o, "help-step-0");
    press(cx, &o, "help-look");
    assert_eq!(said(&o), vec!["do", "look"]);
    assert_eq!(o.view.read_with(cx, |view, _| view.describe()), before, "the sheet is as it was until the window answers");
}

#[gpui_kit::test]
fn a_field_that_is_taken_out_is_left_out_of_what_a_press_hands_over_and_can_be_put_back(cx: &mut TestAppContext) {
    let _guard = lock_window();
    crate::probe::forget();
    let o = opened(cx, &[recipient()]);
    let included = |cx: &mut TestAppContext| o.view.read_with(cx, |view, _| view.sheet().snapshot().expect("a report").is_included(Field::System));
    assert!(included(cx));
    press(cx, &o, "help-field-toggle-system");
    assert!(!included(cx), "Remove takes the field out");
    assert!(is_drawn("help-field-system"), "the row stays, saying that it is left out");
    press(cx, &o, "help-field-toggle-system");
    assert!(included(cx), "Put back brings it in again");
}

#[gpui_kit::test]
fn the_keyboard_stays_in_the_sheet_when_tab_is_pressed(cx: &mut TestAppContext) {
    let _guard = lock_window();
    crate::probe::forget();
    let o = opened(cx, &[recipient()]);
    let held = o.view.read_with(cx, |view, _| view.focus.clone());
    for (keys, times) in [("tab", 10), ("shift-tab", 10)] {
        for press in 1..=times {
            let inside = cx
                .update_window(o.handle, |_, window, cx| {
                    window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
                    window.render_frame(cx);
                    window.render_frame(cx);
                    gpui_kit::base::active_focus_trap(window, cx).as_ref() == Some(&held)
                })
                .expect("the window is open");
            assert!(inside, "after {press} presses of {keys} the keyboard is not held in the sheet");
        }
    }
}
