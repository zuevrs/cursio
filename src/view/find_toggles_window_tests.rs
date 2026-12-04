//! The Terminal's find bar and its two switches (b1715, his A994): `Aa` tells capitals from small letters, `.*` reads the query as a regular
//! expression, a query that does not parse says so where the count stood, a press on a switch goes through the real input path, and the pane keeps
//! its switches from one opening of the bar to the next. What each switch makes of a text is pinned in `search::options_tests`.

use super::*;
use crate::find_kit::Switch;
use crate::findbar::FindBar;
use crate::osc::{self, Taps};
use crate::probe::{WindowGuard, centre, drawn_of};
use crate::session::Session;
use crate::theme::Appearance;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, PlatformInput, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

/// What the pane of a workspace makes of a view (`workspace::pane_view`): the view, and the find bar, when it is open, standing over it from the top right corner.
/// The bar is not the view's own element, so a window that holds the view alone never draws it.
struct Host {
    view: Entity<TerminalView>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().relative().size_full().child(self.view.clone()).children(self.view.read(cx).find.clone())
    }
}

/// A pane that printed `text`, drawn.
fn pane(cx: &mut TestAppContext, text: &str) -> (WindowGuard, AnyWindowHandle, Entity<TerminalView>) {
    let guard = crate::probe::lock_window();
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { cwd: Some("/Users/me/project".into()), scrollback: 20_000, ..pane_info_for_test(89) };
    let theme = Theme::new(Appearance::Dark);
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
    session.unregister(89);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        let made: Rc<RefCell<Option<Entity<TerminalView>>>> = Rc::default();
        let slot = made.clone();
        let (handle, _) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let view = cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx));
            *slot.borrow_mut() = Some(view.clone());
            cx.new(|_| Host { view })
        })
        .expect("a window");
        let view = made.borrow().clone().expect("the view was made with the window");
        (handle, view)
    });
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
            osc::advance(&mut parser, &mut *terminal.term.lock(), &mut taps, None, text.replace('\n', "\r\n").as_bytes());
            terminal.grid_changed();
        })
    });
    draw(cx, handle);
    (guard, handle, view)
}

/// Two frames, so that what the first one laid out is where the second finds it.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The bar of the pane, opened as Command-F opens it.
fn open_bar(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<TerminalView>) -> Entity<FindBar> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_find("", window, cx))).expect("the window is open");
    draw(cx, handle);
    cx.update(|cx| view.read(cx).find.clone().expect("the bar is open"))
}

/// Text typed into the query, as the input method would.
fn type_into(cx: &mut TestAppContext, handle: AnyWindowHandle, bar: &Entity<FindBar>, text: &str) {
    cx.update_window(handle, |_, window, cx| bar.update(cx, |bar, cx| bar.type_text(text, window, cx))).expect("the window is open");
}

/// How many matches the bar has, and what it says.
fn found(cx: &mut TestAppContext, bar: &Entity<FindBar>) -> (usize, String) {
    cx.update(|cx| (bar.read(cx).matches().len(), bar.read(cx).describe()))
}

/// The left button, pressed and let go in the middle of what the probe `name` drew.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let (x, y) = centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    cx.update_window(handle, |_, window, cx| {
        let position = point(px(x), px(y));
        window.dispatch_event(PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::none() }), cx);
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: 1, first_mouse: false }),
            cx,
        );
        window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::none(), click_count: 1 }), cx);
    })
    .expect("the window is open");
    draw(cx, handle);
}

#[gpui_kit::test]
fn the_case_switch_and_the_pattern_switch_change_what_the_bar_finds_and_a_pattern_that_does_not_parse_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = pane(cx, "Error one\nerror two\nERROR three\n");
    let bar = open_bar(cx, handle, &view);
    type_into(cx, handle, &bar, "error");
    assert_eq!(found(cx, &bar).0, 3, "as before the switches: a capital and its small letter alike");
    cx.update(|cx| bar.update(cx, |bar, cx| bar.turn(Switch::Case, cx)));
    let (count, said) = found(cx, &bar);
    assert_eq!(count, 1, "capitals count: only `error two`; {said}");
    assert!(said.ends_with(" case"), "a script reads that the switch is on: {said}");
    cx.update(|cx| bar.update(cx, |bar, cx| bar.turn(Switch::Case, cx)));
    assert_eq!(found(cx, &bar).0, 3, "and the same press turns it off");

    type_into(cx, handle, &bar, " (one|two)");
    assert_eq!(found(cx, &bar).0, 0, "as plain letters the brackets are brackets");
    cx.update(|cx| bar.update(cx, |bar, cx| bar.turn(Switch::Regex, cx)));
    let (count, said) = found(cx, &bar);
    assert_eq!(count, 2, "as a regular expression it finds `Error one` and `error two`: {said}");
    assert!(said.ends_with(" regex"), "{said}");
    cx.update(|cx| bar.update(cx, |bar, cx| bar.turn(Switch::Case, cx)));
    assert_eq!(found(cx, &bar).0, 1, "and with capitals counting, `error two` alone");

    type_into(cx, handle, &bar, " (");
    let (count, said) = found(cx, &bar);
    assert_eq!(count, 0);
    assert!(said.contains("Invalid pattern"), "a pattern that does not parse says so where the count stood: {said}");
    cx.update(|cx| bar.update(cx, |bar, cx| bar.turn(Switch::Regex, cx)));
    let (count, said) = found(cx, &bar);
    assert!(count == 0 && !said.contains("Invalid pattern") && said.contains("No results"), "as plain letters it is only a text that is not there: {said}");
}

#[gpui_kit::test]
fn the_switches_are_drawn_in_the_bar_are_pressed_like_its_other_controls_and_stay_as_set_when_the_bar_is_opened_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = pane(cx, "alpha\nbeta\n");
    let bar = open_bar(cx, handle, &view);
    let (case, regex) = (drawn_of("find-case").expect("`Aa` is drawn"), drawn_of("find-regex").expect("`.*` is drawn"));
    assert!(case.0 + case.2 <= regex.0 + 0.5, "in the order Aa, .*: {case:?} {regex:?}");
    assert!(case.3 > 0.0 && regex.3 > 0.0 && (case.1 - regex.1).abs() <= 0.5, "on one line: {case:?} {regex:?}");
    let pane_right = cx.update(|cx| {
        let bounds = view.read(cx).geometry.bounds;
        f32::from(bounds.origin.x) + f32::from(bounds.size.width)
    });
    assert!(regex.0 + regex.2 <= pane_right + 0.5, "the bar has them inside the pane: {regex:?} {pane_right}");

    press(cx, handle, "find-regex");
    assert_eq!(cx.update(|cx| bar.read(cx).options()), crate::search::Options { regex: true, ..Default::default() }, "a press on `.*` turns it on");
    press(cx, handle, "find-case");
    assert_eq!(cx.update(|cx| bar.read(cx).options()), crate::search::Options { case: true, regex: true, ..Default::default() });

    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_find(window, cx))).expect("the window is open");
    let again = open_bar(cx, handle, &view);
    assert_eq!(cx.update(|cx| again.read(cx).options()), crate::search::Options { case: true, regex: true, ..Default::default() }, "the pane keeps its switches");
    press(cx, handle, "find-case");
    press(cx, handle, "find-regex");
    assert_eq!(cx.update(|cx| again.read(cx).options()), crate::search::Options::default(), "and a press on each turns it off again");
}

/// A key, pressed with the keyboard where the bar's field has it, and the frame that follows.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.press(keys, cx)).expect("the window is open");
    draw(cx, handle);
}

#[gpui_kit::test]
fn the_whole_word_switch_stands_between_the_other_two_and_option_with_c_w_and_r_turn_the_three_while_the_field_has_the_keyboard(cx: &mut TestAppContext) {
    // b2692: the third switch (`ab`, a match that stands by itself) and the keys of all three, Option with C, W and R, which a person presses where the cursor is.
    let (_guard, handle, view) = pane(cx, "the parse\nthe parser\nParse and parser\n");
    let bar = open_bar(cx, handle, &view);
    let (case, word, regex) = (drawn_of("find-case").expect("`Aa` is drawn"), drawn_of("find-word").expect("`ab` is drawn"), drawn_of("find-regex").expect("`.*` is drawn"));
    assert!(case.0 + case.2 <= word.0 + 0.5 && word.0 + word.2 <= regex.0 + 0.5, "in the order Aa, ab, .*: {case:?} {word:?} {regex:?}");
    assert!((case.1 - word.1).abs() <= 0.5 && (word.1 - regex.1).abs() <= 0.5, "on one line: {case:?} {word:?} {regex:?}");

    type_into(cx, handle, &bar, "parse");
    assert_eq!(found(cx, &bar).0, 4, "as before the switches: the inside of a word counts, and a capital is a small letter");
    key(cx, handle, "alt-w");
    let (count, said) = found(cx, &bar);
    assert_eq!(count, 2, "only `the parse` and `Parse and` have it as a word of its own: {said}");
    assert!(said.ends_with(" word"), "a script reads that the switch is on: {said}");
    key(cx, handle, "alt-c");
    let (count, said) = found(cx, &bar);
    assert_eq!(count, 1, "capitals count too: `Parse` is not `parse`: {said}");
    assert!(said.ends_with(" case word"), "{said}");
    key(cx, handle, "alt-w");
    key(cx, handle, "alt-c");
    assert_eq!(found(cx, &bar).0, 4, "the same keys turn them off, and what was found is what it was");

    type_into(cx, handle, &bar, "r$");
    assert_eq!(found(cx, &bar).0, 0, "as letters, `parser$` is not on the screen");
    key(cx, handle, "alt-r");
    let (count, said) = found(cx, &bar);
    assert_eq!(count, 2, "as a pattern it is `parser` at the end of a line: {said}");
    assert!(said.ends_with(" regex"), "{said}");
    // Pressed on the switch itself, the third one goes as the others do.
    press(cx, handle, "find-word");
    assert!(found(cx, &bar).1.contains(" word"), "a press on `ab` turns it on: {}", found(cx, &bar).1);
    // The press leaves the keyboard in the field, so that the key of the switch is still the field's and typing goes on.
    assert!(cx.update_window(handle, |_, window, cx| bar.read(cx).has_focus(window, cx)).expect("the window is open"), "a press on a switch keeps the keyboard in the field");
    key(cx, handle, "alt-w");
    assert!(!found(cx, &bar).1.contains(" word"), "and the key turns the switch off again: {}", found(cx, &bar).1);
}

#[gpui_kit::test]
fn the_empty_button_is_there_while_the_field_has_words_and_a_press_on_it_empties_the_field_and_leaves_the_keyboard_in_it(cx: &mut TestAppContext) {
    // b2692: the button at the end of the field. It has nothing to do while the field is empty, so it is not drawn then.
    let (_guard, handle, view) = pane(cx, "alpha\nbeta\n");
    let bar = open_bar(cx, handle, &view);
    crate::probe::forget_exact("find-empty");
    draw(cx, handle);
    assert!(drawn_of("find-empty").is_none(), "an empty field has nothing to empty");
    type_into(cx, handle, &bar, "alpha");
    draw(cx, handle);
    let (switch, button) = (drawn_of("find-case").expect("the switches are drawn"), drawn_of("find-empty").expect("the field has words: its empty button is drawn"));
    assert!(button.0 + button.2 <= switch.0 + 0.5, "it is at the end of the field, before the count and the switches: {button:?} {switch:?}");
    assert_eq!(found(cx, &bar).0, 1);

    press(cx, handle, "find-empty");
    assert_eq!(cx.update(|cx| bar.read(cx).query().to_string()), "", "a press on it empties the field");
    assert_eq!(found(cx, &bar).0, 0, "and nothing is looked for");
    assert!(cx.update_window(handle, |_, window, cx| bar.read(cx).has_focus(window, cx)).expect("the window is open"), "the keyboard is in the field, to type on");
    type_into(cx, handle, &bar, "beta");
    assert_eq!(found(cx, &bar).0, 1, "what is typed next is the new words");
}
