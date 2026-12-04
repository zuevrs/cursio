//! The switch `copy_flash` (build116 t6): with it off a copy lights nothing, and is told all the same; the default is the flash that was always there.
use super::*;
use crate::session::Session;
use crate::theme::Appearance;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::{TestAppContext, px};
use std::cell::Cell;
use std::rc::Rc;

#[gpui_kit::test]
fn a_copy_with_the_flash_turned_off_lights_nothing_and_is_still_told_and_the_default_flashes(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let theme = Theme::new(Appearance::Dark);
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(84), theme.term, cx)));
    session.unregister(84);
    let (_handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
        })
        .expect("a window")
    });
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
    cx.update(|cx| {
        terminal.update(cx, |terminal, _| {
            Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), b"copied-words\r\n");
            terminal.select_all();
        });
    });
    let strength = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).copy_flash.strength(crate::widgets::now()));
    let copy = |cx: &mut TestAppContext| cx.update(|cx| view.update(cx, |view, cx| view.copy_selection(cx)));

    assert!(cx.update(|cx| view.read(cx).flash_copies), "a pane flashes its copies until it is told not to");
    cx.update(|cx| view.update(cx, |view, _| view.flash_copies = false));
    assert!(copy(cx));
    assert_eq!((strength(cx), told.get()), (0.0, 1), "nothing lights, and the copy is told");

    cx.update(|cx| view.update(cx, |view, _| view.flash_copies = true));
    assert!(copy(cx));
    assert_eq!((strength(cx), told.get()), (1.0, 2), "the flash is the one that was always there");
}
