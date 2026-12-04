//! The flash of a copy as the view keeps it: a copy that copied something begins it whole, a second copy begins it again and never adds to
//! it, and a copy of nothing leaves it (and the people who are told of copies) alone. How the flash is drawn is `element.rs`, and how
//! it fades is pinned in `copy_flash`; the clock here is the window's motion clock, which a test moves by hand.
use super::*;
use crate::session::Session;
use crate::theme::Appearance;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{TestAppContext, px};
use std::cell::Cell;
use std::rc::Rc;

#[gpui_kit::test]
fn a_copy_begins_the_flash_whole_each_time_and_a_copy_of_nothing_does_not(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let theme = Theme::new(Appearance::Dark);
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(83), theme.term, cx)));
    session.unregister(83);
    let (_handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
        })
        .expect("a window")
    });
    // Whoever holds the view is told of each copy.
    let told = Rc::new(Cell::new(0usize));
    cx.update(|cx| {
        let told = told.clone();
        cx.subscribe(&view, move |_, event: &TerminalViewEvent, _| {
            if let TerminalViewEvent::Copied(_) = event {
                told.set(told.get() + 1);
            }
        })
        .detach();
    });
    let strength = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).copy_flash.strength(crate::widgets::now()));
    let copy = |cx: &mut TestAppContext| cx.update(|cx| view.update(cx, |view, cx| view.copy_selection(cx)));

    // Nothing is selected: nothing is copied, nothing flashes, and nobody is told.
    assert!(!copy(cx));
    assert_eq!((strength(cx), told.get()), (0.0, 0));

    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), b"copied-words\r\n");
            terminal.select_all();
        });
    });
    // A copy flashes the cells whole, and is told once.
    assert!(copy(cx));
    assert_eq!((strength(cx), told.get()), (1.0, 1));

    // It fades; a second copy before it is over begins it again, whole, and never more than whole.
    crate::widgets::advance_clock(Duration::from_millis(400));
    let fading = strength(cx);
    assert!(fading > 0.0 && fading < 0.05, "the first flash is nearly gone: {fading}");
    assert!(copy(cx));
    assert_eq!((strength(cx), told.get()), (1.0, 2));

    // It is over a flash's time after the second copy, and not before: the first copy's own end has passed by then.
    crate::widgets::advance_clock(Duration::from_millis(300));
    assert!(strength(cx) > 0.0, "the second flash is going on, though the first one's time is up");
    crate::widgets::advance_clock(crate::copy_flash::LASTS - Duration::from_millis(300));
    assert_eq!(strength(cx), 0.0, "and gone at the end of its own time");
}
