//! The chip of a server that the Thread names (`127.0.0.1:3000 Open`, over the field) is offered while something listens on its port, and not after the server has stopped (b2653): the
//! Thread's text is only a scan for an address, and a server that the session started and that has since gone kept its chip for good. The answer comes by a connection that a task makes, so
//! the window never waits for it and the chip is drawn from the frame after the answer; a Thread of another computer cannot be asked from here and keeps what it had.

use super::edit_and_revert::Boxes;
use super::foot_height::drawn_in;
use super::*;

const CHIP: &str = "chat-above-localhost";

/// A turn that is over, whose answer names a server on `port`.
fn names_a_server(port: u16) -> Vec<Event> {
    vec![
        Event::User { text: "start it".into(), queued: false, files: Vec::new() },
        Event::Said { text: format!("The page is up on http://localhost:{port}/ now."), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]
}

/// A port that nothing listens on: the one that a listener had, and has let go of.
fn a_closed_port() -> u16 {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port of this computer");
    listener.local_addr().expect("its address").port()
}

/// The window drawn until it settles.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_in(window, cx, 700.0, 600.0)).expect("the window is open")
}

#[gpui_kit::test]
fn a_server_that_has_stopped_keeps_no_chip(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, names_a_server(a_closed_port()));
    // Not at the first frame, and not once the answer has come: nothing listens.
    for frame in 0..3 {
        let boxes = drawn(cx, handle);
        assert!(!boxes.contains_key(CHIP), "frame {frame}: a server that is not there is offered: {:?}", names_with(&boxes, "chat-above"));
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn a_server_that_listens_has_its_chip_from_the_frame_after_the_answer(cx: &mut TestAppContext) {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port of this computer");
    let port = listener.local_addr().expect("its address").port();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, names_a_server(port));
    drawn(cx, handle);
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(boxes.contains_key(CHIP), "a server that listens is offered: {:?}", names_with(&boxes, "chat-above"));
    drop(listener);
}

#[gpui_kit::test]
fn a_server_that_stops_loses_its_chip_when_the_answer_is_old_and_not_before(cx: &mut TestAppContext) {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port of this computer");
    let port = listener.local_addr().expect("its address").port();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, names_a_server(port));
    drawn(cx, handle);
    cx.run_until_parked();
    assert!(drawn(cx, handle).contains_key(CHIP), "it listens");
    drop(listener);
    // The answer holds for a few seconds, and the frames that come meanwhile do not ask again: the chip is what it was.
    assert!(drawn(cx, handle).contains_key(CHIP), "the answer that was given holds for a while");
    let minute = std::time::Duration::from_secs(60);
    crate::widgets::advance_clock(minute);
    cx.executor().advance_clock(minute);
    cx.run_until_parked();
    // The question is asked at the frame after the time has gone by, and the chip leaves with the answer to it.
    drawn(cx, handle);
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(!boxes.contains_key(CHIP), "a server that stopped is offered still: {:?}", names_with(&boxes, "chat-above"));
}

#[gpui_kit::test]
fn a_thread_of_another_computer_keeps_the_chip_it_had(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, names_a_server(a_closed_port()));
    view.update(cx, |view, _| view.local = false);
    for frame in 0..3 {
        let boxes = drawn(cx, handle);
        assert!(boxes.contains_key(CHIP), "frame {frame}: a port of another computer is not asked of this one: {:?}", names_with(&boxes, "chat-above"));
        cx.run_until_parked();
    }
}
