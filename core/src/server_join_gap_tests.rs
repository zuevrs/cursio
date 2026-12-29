//! A window that joins is told the panes that are there (`Welcome`), and is put among the windows that are told what happens only after that: the first frame that a window reads is its welcome, and a
//! window that was registered first could be sent a word before it. What happens between the two (a pane is seated, a pane ends: `tell_everyone` tells the windows that are registered, and this one is
//! not yet) was told to no one who joins: the list of its welcome was made before, and the news came while it was not yet there. A pane that was seated then was never shown to it, and a pane
//! that ended then was shown to it for good. The window is told once it is registered, of what changed since the list that it was welcomed with.
//!
//! The gap is held open by the test: it holds the list of windows, which is what `serve` waits for between making its welcome and registering the window (the welcome is written to the line by the
//! thread that is started after that, so it is read when the gap is shut, and it says what was there when it was made).

use super::*;
use crate::wire::Outgoing;

/// A pane's number is the key of stores that every test of the binary shares, so these are unusual ones.
const ENDS: u32 = 5103;
const SEATED: u32 = 5104;

#[test]
fn a_window_that_joins_is_told_of_the_panes_seated_or_ended_between_its_welcome_and_its_registration() {
    let server = Server::new_test_server();
    let _ends = server.add_test_pane(ENDS, None, "zsh", None);
    let (window, serving) = UnixStream::pair().expect("a pair of sockets");
    window.set_read_timeout(Some(Duration::from_secs(5))).expect("a timeout");
    let mut greeting = window.try_clone().expect("the window's line");
    let mut reader = BufReader::new(window.try_clone().expect("the window's line"));
    // The gap is held open: `serve` makes its welcome and then waits for the list of windows, to register this one.
    let gap = lock(&server.clients);
    let before = server.next_client.load(Ordering::Relaxed);
    let serve = std::thread::spawn({
        let server = server.clone();
        move || server.serve(serving)
    });
    greeting
        .write_all(&wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false }))
        .expect("the greeting");
    // `serve` has made the window's number when it begins on the welcome; the rest of it takes no time, and a wait that is long for it is the margin.
    let looked = Instant::now();
    while server.next_client.load(Ordering::Relaxed) == before && looked.elapsed() < crate::testkit::slack_for(Duration::from_secs(5)) {
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(500));
    // In the gap: a pane is seated and another ends. The windows that are registered were told (this one is not among them).
    let _seated = server.add_test_pane(SEATED, None, "zsh", None);
    lock(&server.panes).remove(&ENDS);
    drop(gap);
    // The welcome is first, with the pane that was there when it was made.
    let welcomed = match wire::read_raw(&mut reader).and_then(|raw| raw.into_outgoing()).expect("the welcome") {
        Outgoing::Reply(Reply::Welcome { panes, .. }) => panes.iter().map(|pane| pane.id).collect::<Vec<_>>(),
        _ => panic!("the first word of the server is its welcome"),
    };
    assert_eq!(welcomed, vec![ENDS], "the welcome tells the panes that were there when it was made");
    // The window is told of both once it is registered.
    window.set_read_timeout(Some(Duration::from_secs(2))).expect("a timeout");
    let (mut appeared, mut gone) = (false, false);
    while !(appeared && gone) {
        match wire::read_raw(&mut reader).and_then(|raw| raw.into_outgoing()) {
            Ok(Outgoing::Reply(Reply::Appeared(info))) if info.id == SEATED => appeared = true,
            Ok(Outgoing::Reply(Reply::Gone { pane })) if pane == ENDS => gone = true,
            Ok(_) => {}
            Err(_) => break,
        }
    }
    drop(reader);
    drop(window);
    drop(greeting);
    let _ = serve.join();
    assert!(appeared, "a pane that was seated between the welcome and the registration is never told to the window that joined");
    assert!(gone, "a pane that ended between the welcome and the registration is shown to the window that joined for good");
}
