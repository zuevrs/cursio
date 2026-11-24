//! `stop_here` asked by a view while it is drawn, in the first frame of a window: no frame has been drawn before that one, so the keyboard has no path to read
//! (GPUI indexes a tree with no node there, and panics). It says `None` in that frame, and once a frame stands it says the stop that has the keyboard, as it did.

use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Context, Render, TestAppContext, WindowOptions};
use std::cell::RefCell;

/// A view of one control that is a stop of the Tab key. Each time it is drawn it asks `stop_here` and keeps what it was told, in order.
struct Asks {
    focus: FocusHandle,
    told: Rc<RefCell<Vec<Option<String>>>>,
}

impl Render for Asks {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.told.borrow_mut().push(stop_here(window));
        let theme = Theme::new(crate::theme::Appearance::Dark);
        key_stop(div().id("first-frame-stop").w(px(40.0)).h(px(40.0)), &self.focus, "first-frame-stop", &theme)
    }
}

#[gpui_kit::test]
fn asked_while_the_first_frame_is_drawn_it_says_none_and_once_a_frame_stands_it_says_the_stop(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let told = Rc::new(RefCell::new(Vec::new()));
    // The window draws its first frame before `open_window` gives it back, and the view asks in that frame.
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        let told = told.clone();
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|cx| Asks { focus: cx.focus_handle(), told })).expect("a window")
    });
    {
        let told = told.borrow();
        assert!(!told.is_empty(), "the view was drawn, and asked, when the window opened");
        assert!(told.iter().all(Option::is_none), "no frame stands yet, so nothing has the keyboard: {told:?}");
    }

    // The keyboard goes to the stop; the frame that is drawn next is asked of the frame that stands.
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let told = told.borrow();
    assert_eq!(told.last(), Some(&Some("first-frame-stop".to_string())), "a frame stands: the stop that has the keyboard is named: {told:?}");
}

/// The panic that `stop_here` catches in a first frame is no fault of the window: the hook that `main` puts in place (`window_log::start`) writes nothing for it, no line of the log
/// and, on Windows, no file of a crash, which a person who is asked to send it would take for a crash of a window that only opened.
#[gpui_kit::test]
fn the_catch_in_a_first_frame_is_no_crash_and_the_hook_of_the_window_writes_no_line_and_no_crash_file_for_it(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let told = Rc::new(RefCell::new(Vec::new()));
    // The folder of the log is the test's own (`data_dir` of a test is one); where the first line does not make it, it is made here.
    std::fs::create_dir_all(crate::config::logs_dir()).expect("the folder of the logs");
    let kept = std::panic::take_hook();
    crate::window_log::start();
    let opened = cx.update(|cx| {
        gpui_kit::init(cx);
        let told = told.clone();
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|cx| Asks { focus: cx.focus_handle(), told }))
    });
    // The hook that was there is put back before anything is asked of what came, whatever it is.
    std::panic::set_hook(kept);
    opened.expect("a window");
    assert!(!told.borrow().is_empty() && told.borrow().iter().all(Option::is_none), "the view asked in the first frame, and was told none: {:?}", told.borrow());
    // The words of the panic are the library's own and its place is a file of the library, which is where the hook would have told it.
    let log = std::fs::read_to_string(crate::window_log::path()).unwrap_or_default();
    let written: Vec<&str> = log.lines().filter(|line| line.contains("gpui")).collect();
    assert!(written.is_empty(), "the log has a line for the panic that `stop_here` caught: {written:?}");
    let crashes: Vec<String> = std::fs::read_dir(crate::config::logs_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|file| file.file_name().to_string_lossy().starts_with("crash-"))
        .filter_map(|file| std::fs::read_to_string(file.path()).ok())
        .filter(|text| text.contains("gpui"))
        .collect();
    assert!(crashes.is_empty(), "a file of a crash was written for the panic that `stop_here` caught: {crashes:?}");
}
