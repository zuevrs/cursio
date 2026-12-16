//! The place that a pane was scrolled to when its history was let go of (`Terminal::lighten`) is kept for that pane and put back by it when its tab is in front again (`Terminal::restore`).
//! Every server numbers its panes from 1, so pane 7 of a Computer and pane 7 of another Computer or of this Mac are three panes, and the place that is kept for one is neither read, taken nor
//! let go of by another. Nothing is started: the panes are made as the window makes them over sessions that are let go of, and the server's picture of a pane is put in by hand.

use super::*;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// A pane of the Computer called `computer` (`None`: this Mac) that keeps ten thousand lines of history, with `lines` lines printed in it, as the server's picture of a long pane is.
fn long_pane(cx: &mut TestAppContext, computer: Option<&str>, id: u32, lines: usize) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    if let Some(computer) = computer {
        session.set_machine_for_test(computer);
    }
    let info = PaneInfo { scrollback: 10_000, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    let picture: String = (0..lines).map(|n| format!("line {n:04}\r\n")).collect();
    cx.update(|cx| terminal.read(cx).first_screen_for_test(picture.as_bytes()));
    (session, terminal)
}

/// How far up its history the pane is looking: none at the bottom.
fn looking_up(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| terminal.read(cx).term.lock().grid().display_offset())
}

fn scroll_up(cx: &mut TestAppContext, terminal: &Entity<Terminal>, lines: i32) {
    cx.update(|cx| terminal.read(cx).scroll(Scroll::Delta(lines)));
}

/// The tab is left for a while and the pane lets go of most of its history. Whether it did.
fn let_go(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> bool {
    cx.update(|cx| terminal.update(cx, |t, _| t.lighten()))
}

/// The tab is in front again: the pane asks for its history, the server's picture comes with the screen at the bottom, and the pane looks at what came.
fn taken_back(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    cx.update(|cx| terminal.update(cx, |t, _| t.restore()));
    cx.update(|cx| terminal.read(cx).scroll(Scroll::Bottom));
    cx.update(|cx| terminal.update(cx, |t, cx| t.flush_incoming(cx)));
}

#[gpui_kit::test]
fn the_places_that_two_lightened_panes_of_two_computers_were_scrolled_to_are_their_own_though_their_numbers_are_one(cx: &mut TestAppContext) {
    const ID: u32 = 48_117;
    let (_devbox_session, devbox) = long_pane(cx, Some("devbox"), ID, 1_500);
    let (_attic_session, attic) = long_pane(cx, Some("attic"), ID, 1_500);
    scroll_up(cx, &devbox, 30);
    scroll_up(cx, &attic, 50);
    assert_eq!(looking_up(cx, &devbox), 30);
    assert!(let_go(cx, &devbox), "a pane that keeps ten thousand lines lets go of them when its tab waits");
    assert!(let_go(cx, &attic));

    taken_back(cx, &devbox);
    taken_back(cx, &attic);
    assert_eq!(looking_up(cx, &devbox), 30, "devbox's pane is where it was left, and not where the pane of attic that has its number was left");
    assert_eq!(looking_up(cx, &attic), 50, "and attic's pane is where it was left");
}

#[gpui_kit::test]
fn a_pane_of_this_mac_with_the_number_of_a_lightened_pane_of_a_computer_neither_takes_its_place_nor_lets_go_of_it(cx: &mut TestAppContext) {
    const ID: u32 = 48_118;
    let (_devbox_session, devbox) = long_pane(cx, Some("devbox"), ID, 1_500);
    let (_mac_session, mac) = long_pane(cx, None, ID, 1_500);
    scroll_up(cx, &devbox, 40);
    assert!(let_go(cx, &devbox));

    // The pane of this Mac is at the bottom of a long history and looks at what comes in, as a pane in front does: nothing that was kept for the Computer's pane is put on it.
    cx.update(|cx| mac.update(cx, |t, cx| t.flush_incoming(cx)));
    assert_eq!(looking_up(cx, &mac), 0, "a pane of this Mac is not scrolled to where a pane of a Computer was left");

    // It is closed, and what is kept for a pane that is closed is let go of: that is not what is kept for the Computer's pane.
    drop(mac);
    cx.run_until_parked();
    taken_back(cx, &devbox);
    assert_eq!(looking_up(cx, &devbox), 40, "the place that was kept for devbox's pane is still its own");
}
