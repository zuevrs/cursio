//! The window's part of the server turning into this build in place (`Request::Upgrade`): what it keeps while the server turns and says again afterwards, when it asks and when it does not, what it makes of a refusal,
//! and what it tells the row `Server` of About (`Session::turn`). The server's part, with real programs in the panes, is `server_swap_real_tests.rs`; here the server is a far end that a test writes, which says what a
//! server says and ends the connection when it would put a program over itself.

use super::hostile_kit::{info, scripted};
use super::*;
use crate::testkit::slack_for;
use std::io::BufReader;
use std::sync::mpsc;

/// What the far end heard from the window, with the number of the connection it heard it on.
// A few are made in a test, so the size of the largest is of no matter.
#[allow(clippy::large_enum_variant)]
enum Said {
    Request(usize, Request),
    Input(usize, u32, Vec<u8>),
}

/// The welcome of a server that says `reads` and is of the build `build`: the same number on every connection, as a server that turns into another build is.
fn welcome(reads: &[&str], build: Option<&str>) -> Vec<u8> {
    wire::control(&Reply::Welcome {
        version: wire::VERSION,
        server_id: 5,
        pid: 100,
        panes: vec![info(1)],
        chat_tokens: true,
        parent_panes: Vec::new(),
        plugins: false,
        manager: true,
        wake: None,
        park: true,
        reads: reads.iter().map(|word| word.to_string()).collect(),
        build: build.map(str::to_string),
    })
}

/// Reads what the window says on one connection and tells the test, until the window or the test ends it. `until` is asked after each word, and it ends the reading by saying true.
fn hear(number: usize, read: &mut BufReader<UnixStream>, told: &mpsc::Sender<Said>, mut until: impl FnMut(&Request) -> bool) {
    while let Ok(raw) = wire::read_raw(read) {
        match raw.into_incoming() {
            Ok(wire::Incoming::Request(request)) => {
                let end = until(&request);
                let _ = told.send(Said::Request(number, request));
                if end {
                    return;
                }
            }
            Ok(wire::Incoming::Input { pane, data }) => {
                let _ = told.send(Said::Input(number, pane, data));
            }
            Err(_) => {}
        }
    }
}

/// A session of this Mac's kind: a server that outlives the window, looked for again for a few seconds when it goes (`Pace::Near`).
fn near_session(far_end: &super::hostile_kit::Scripted) -> super::hostile_kit::Closing {
    let reach = Reach {
        existing: far_end.connect.clone(),
        start: far_end.connect.clone(),
        give_up: slack_for(Duration::from_secs(10)),
        greeting: slack_for(Duration::from_secs(10)),
        pace: Pace::Near,
        host: String::new(),
    };
    super::hostile_kit::Closing(Session::over((far_end.connect)().unwrap(), true, Some(reach)).unwrap())
}

/// What the far end has heard, until `quiet` has passed with nothing more.
fn heard_for(told: &mpsc::Receiver<Said>, quiet: Duration) -> Vec<Said> {
    let mut all = Vec::new();
    while let Ok(said) = told.recv_timeout(quiet) {
        all.push(said);
    }
    all
}

fn waited_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let until = Instant::now() + slack_for(Duration::from_secs(20));
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < until, "waited for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn nothing_is_kept_until_the_server_says_that_it_begins() {
    let turning = Turning::default();
    assert!(!turning.keeps(b"a word", &Fate::Keep, None));
    assert!(!turning.keeps(b"typed", &Fate::Drop, Some(1)));
    assert!(!turning.keeps(b"a size", &Fate::Drop, None));
    let (was, kept) = turning.take();
    assert!(!was && kept.is_empty());
}

#[test]
fn what_is_kept_while_the_server_turns_is_given_back_in_order_and_as_it_was_kept() {
    let turning = Turning::default();
    turning.begin();
    assert!(turning.keeps(b"one", &Fate::Keep, None));
    assert!(turning.keeps(b"two", &Fate::KeepFor(3), None));
    assert!(turning.keeps(b"three", &Fate::Start(4), None));
    assert!(turning.keeps(b"typed", &Fate::Drop, Some(5)), "what is typed is kept: a person must not lose it");
    assert!(!turning.keeps(b"a size", &Fate::Drop, None), "a word that nobody would want afterwards is not kept");
    let (was, kept) = turning.take();
    assert!(was);
    assert_eq!(kept.iter().map(|word| word.frame.as_slice()).collect::<Vec<_>>(), vec![&b"one"[..], b"two", b"three", b"typed"]);
    assert_eq!(kept.iter().map(|word| (word.starts, word.of)).collect::<Vec<_>>(), vec![(None, None), (None, Some(3)), (Some(4), None), (None, Some(5))]);
    // Each is said again as it was kept: for the server that has the pane, as the start of the pane, or as a plain word.
    let fates: Vec<String> = kept
        .iter()
        .map(|word| match fate_of(word) {
            Fate::Keep => "keep".to_string(),
            Fate::KeepFor(pane) => format!("keep for {pane}"),
            Fate::Start(pane) => format!("start {pane}"),
            Fate::Drop => "drop".to_string(),
        })
        .collect();
    assert_eq!(fates, ["keep", "keep for 3", "start 4", "keep for 5"]);
    assert!(!turning.keeps(b"later", &Fate::Keep, None), "the keeping is over once it was taken");
}

#[test]
fn what_is_kept_is_bounded_and_a_turn_that_does_not_end_is_not_waited_for() {
    let turning = Turning::default();
    turning.begin();
    for at in 0..TURN_KEEPS {
        assert!(turning.keeps(&at.to_le_bytes(), &Fate::Keep, None), "word {at}");
    }
    assert!(!turning.keeps(b"one too many", &Fate::Keep, None));
    // A server that has not come back by the end of `TURN_LASTS` is not one that is coming: what was kept would be said minutes late.
    let late = Turning::default();
    late.begin();
    assert!(late.keeps(b"kept", &Fate::Keep, None));
    *lock(&late.since) = Instant::now().checked_sub(TURN_LASTS + Duration::from_secs(1));
    assert!(!late.keeps(b"too late", &Fate::Keep, None));
    assert!(!late.on.load(Ordering::Acquire), "it stopped keeping");
    assert!(late.take().1.is_empty(), "and let go of what it kept");
    // A server that says that it begins again starts the keeping anew.
    turning.begin();
    assert!(turning.keeps(b"again", &Fate::Keep, None));
    assert_eq!(turning.take().1.len(), 1);
}

#[test]
fn the_row_is_told_what_the_server_said_of_turning() {
    let session = Session::from_panes_for_test(1, vec![info(1)]);
    assert_eq!(session.turn(), Turn::Rest);
    heard_swap(&session.shared, wire::SwapNews::Begins);
    assert_eq!(session.turn(), Turn::Turning);
    heard_swap(&session.shared, wire::SwapNews::Off("a pane is being replaced".to_string()));
    assert_eq!(session.turn(), Turn::Refused("a pane is being replaced".to_string()));
    heard_swap(&session.shared, wire::SwapNews::Begins);
    assert_eq!(session.turn(), Turn::Turning, "a turn that begins after a refusal is the one that is told");
}

#[test]
fn a_window_asks_a_server_of_another_build_to_turn_and_says_again_what_was_typed_while_it_did() {
    let (told_tx, told) = mpsc::channel();
    let (typed_tx, typed_rx) = mpsc::channel::<()>();
    let typed_rx = Mutex::new(typed_rx);
    let told_tx = Mutex::new(told_tx);
    let far_end = scripted(move |number, mut write, mut read| {
        let told = lock(&told_tx).clone();
        if number == 0 {
            write.write_all(&welcome(&[wire::READS_UPGRADE], Some("a build before this one"))).unwrap();
            hear(number, &mut read, &told, |request| matches!(request, Request::Upgrade { .. }));
            write.write_all(&wire::control(&Reply::Swap(wire::SwapNews::Begins))).unwrap();
            // The program is put over the server once the window has typed: its end of the connection ends, and nothing more is read from it.
            let _ = lock(&typed_rx).recv_timeout(slack_for(Duration::from_secs(30)));
            let _ = write.shutdown(std::net::Shutdown::Both);
        } else {
            write.write_all(&welcome(&[wire::READS_UPGRADE], Some(crate::BUILD))).unwrap();
            hear(number, &mut read, &told, |_| false);
        }
    });
    let session = near_session(&far_end);
    let mut heard = Vec::new();
    // It says that it wants to be told, and it asks the server to turn into the program that it is.
    let asked = waited_for("the ask", || {
        while let Ok(said) = told.try_recv() {
            if let Said::Request(0, Request::Upgrade { binary }) = &said {
                let binary = binary.clone();
                heard.push(said);
                return Some(binary);
            }
            heard.push(said);
        }
        None
    });
    assert_eq!(asked, std::env::current_exe().unwrap().to_string_lossy());
    assert!(heard.iter().any(|said| matches!(said, Said::Request(0, Request::UpgradeNews))), "it said that it wants to be told, before it asked");
    waited_for("the window to be told that the server begins", || (session.turn() == Turn::Turning).then_some(()));
    assert_eq!(session.holder(), Holder::Server(crate::remote::Build::Other("a build before this one".to_string())));
    assert!(session.server_turns());
    // What is typed now is kept, and the person is not told that it was not sent.
    assert!(session.input(1, b"typed while the server turns"));
    typed_tx.send(()).unwrap();
    // The connection ends; the window finds the server again, which is of this build, and says what it kept.
    let mut all = heard;
    waited_for("what was typed to be said again", || {
        while let Ok(said) = told.try_recv() {
            all.push(said);
        }
        all.iter().any(|said| matches!(said, Said::Input(1, 1, _))).then_some(())
    });
    all.extend(heard_for(&told, Duration::from_millis(300)));
    let on_the_new = |number: usize| all.iter().filter(|said| matches!(said, Said::Request(at, _) | Said::Input(at, ..) if *at == number)).count();
    assert!(on_the_new(1) >= 2, "the window spoke to the server that came back");
    let typed: Vec<&Said> = all.iter().filter(|said| matches!(said, Said::Input(_, 1, data) if data == b"typed while the server turns")).collect();
    assert_eq!(typed.len(), 1, "what was typed arrived once");
    assert!(matches!(typed[0], Said::Input(1, ..)), "and at the server that came back, not at the one that was left");
    assert!(all.iter().any(|said| matches!(said, Said::Request(1, Request::UpgradeNews))), "it says again that it wants to be told");
    assert!(!all.iter().any(|said| matches!(said, Said::Request(1, Request::Upgrade { .. }))), "and it does not ask a server that is of its own build");
    waited_for("the row to say that the server was updated", || (session.turn() == Turn::Done).then_some(()));
    assert_eq!(session.holder(), Holder::Server(crate::remote::Build::Same));
}

#[test]
fn a_refusal_is_said_to_the_row_and_what_was_kept_goes_to_the_server_that_goes_on_and_it_is_asked_again_a_few_times() {
    let (told_tx, told) = mpsc::channel();
    let (typed_tx, typed_rx) = mpsc::channel::<()>();
    let typed_rx = Mutex::new(typed_rx);
    let told_tx = Mutex::new(told_tx);
    let far_end = scripted(move |number, mut write, mut read| {
        let told = lock(&told_tx).clone();
        write.write_all(&welcome(&[wire::READS_UPGRADE], Some("a build before this one"))).unwrap();
        // The first ask is answered with the turn that begins and is then refused; every other with a refusal.
        let mut asks = 0;
        let mut refusal = write.try_clone().unwrap();
        hear(number, &mut read, &told, |request| {
            if matches!(request, Request::Upgrade { .. }) {
                asks += 1;
                if asks == 1 {
                    refusal.write_all(&wire::control(&Reply::Swap(wire::SwapNews::Begins))).unwrap();
                    let _ = lock(&typed_rx).recv_timeout(slack_for(Duration::from_secs(30)));
                }
                refusal.write_all(&wire::control(&Reply::Swap(wire::SwapNews::Off(format!("a pane is being replaced ({asks})"))))).unwrap();
            }
            false
        });
    });
    let session = near_session(&far_end);
    waited_for("the window to be told that the server begins", || (session.turn() == Turn::Turning).then_some(()));
    assert!(session.input(1, b"typed while the server turns"));
    typed_tx.send(()).unwrap();
    waited_for("the row to be told why", || matches!(session.turn(), Turn::Refused(_)).then_some(()));
    let all = heard_for(&told, Duration::from_millis(1200));
    let typed: Vec<&Said> = all.iter().filter(|said| matches!(said, Said::Input(_, 1, data) if data == b"typed while the server turns")).collect();
    assert_eq!(typed.len(), 1, "what was typed is said to the server that goes on, once");
    let asks = all.iter().filter(|said| matches!(said, Said::Request(_, Request::Upgrade { .. }))).count();
    assert_eq!(asks, 4, "it asks again after each refusal, three times, and then no more");
    assert!(matches!(session.turn(), Turn::Refused(why) if why.starts_with("a pane is being replaced")));
}

#[test]
fn a_server_that_cannot_turn_is_not_asked_and_the_window_knows_it() {
    let (told_tx, told) = mpsc::channel();
    let told_tx = Mutex::new(told_tx);
    let far_end = scripted(move |number, mut write, mut read| {
        let told = lock(&told_tx).clone();
        // A server of a build from before the turn says nothing of it, and hangs up on a word that it cannot read.
        write.write_all(&welcome(&[], Some("a build before this one"))).unwrap();
        hear(number, &mut read, &told, |_| false);
    });
    let session = near_session(&far_end);
    let all = heard_for(&told, Duration::from_millis(500));
    assert!(!all.iter().any(|said| matches!(said, Said::Request(_, Request::Upgrade { .. } | Request::UpgradeNews))), "a word that the server cannot read is never sent to it");
    assert!(!session.server_turns());
    assert_eq!(session.turn(), Turn::Rest);
    assert_eq!(session.holder(), Holder::Server(crate::remote::Build::Other("a build before this one".to_string())));
}

/// A window of a Mac that was started from the image that Cursio comes on, beside the Cursio that is installed and has Threads in the server: it is of another build than the server, and does not ask the
/// server to become it, whatever the place, but for the places that stay. Only a Mac has such places.
#[cfg(target_os = "macos")]
#[test]
fn a_window_that_runs_from_a_disk_image_does_not_ask_the_server_to_become_it_and_the_row_says_why() {
    let (told_tx, told) = mpsc::channel();
    let told_tx = Mutex::new(told_tx);
    let far_end = scripted(move |number, mut write, mut read| {
        let told = lock(&told_tx).clone();
        write.write_all(&welcome(&[wire::READS_UPGRADE], Some(crate::BUILD))).unwrap();
        hear(number, &mut read, &told, |_| false);
    });
    let session = near_session(&far_end);
    heard_for(&told, Duration::from_millis(300));
    // The server is of another build than this window's, as the one of the installed Cursio is when the app on the image is another.
    *lock(&session.shared.build) = Some("a build before this one".to_string());
    for goes in [
        "/Volumes/Cursio/Cursio.app/Contents/MacOS/cursio",
        "/private/var/folders/zz/T/AppTranslocation/4F0E8E1C-1B53-4C79-8B0D-6D8D3E2D3C11/d/Cursio.app/Contents/MacOS/cursio",
    ] {
        ask_to_turn_from(&session.shared, std::path::PathBuf::from(goes));
    }
    let all = heard_for(&told, Duration::from_millis(500));
    assert!(!all.iter().any(|said| matches!(said, Said::Request(_, Request::Upgrade { .. }))), "the server is not asked to become a program that stands where it goes");
    assert!(matches!(session.turn(), Turn::Refused(why) if why.contains("disk image")), "the row says why: {:?}", session.turn());
    assert_eq!(session.shared.turning.asked.load(Ordering::Acquire), 0, "no ask was counted, so no row waits for an answer");
    // The same window in Applications asks, as every window does.
    ask_to_turn_from(&session.shared, std::path::PathBuf::from("/Applications/Cursio.app/Contents/MacOS/cursio"));
    let asked = waited_for("the ask", || {
        while let Ok(said) = told.try_recv() {
            if let Said::Request(_, Request::Upgrade { binary }) = said {
                return Some(binary);
            }
        }
        None
    });
    assert_eq!(asked, "/Applications/Cursio.app/Contents/MacOS/cursio");
}

#[test]
fn a_server_of_this_build_is_told_that_the_window_listens_and_is_not_asked_to_turn() {
    let (told_tx, told) = mpsc::channel();
    let told_tx = Mutex::new(told_tx);
    let far_end = scripted(move |number, mut write, mut read| {
        let told = lock(&told_tx).clone();
        write.write_all(&welcome(&[wire::READS_UPGRADE], Some(crate::BUILD))).unwrap();
        hear(number, &mut read, &told, |_| false);
    });
    let session = near_session(&far_end);
    let all = heard_for(&told, Duration::from_millis(500));
    assert!(all.iter().any(|said| matches!(said, Said::Request(_, Request::UpgradeNews))));
    assert!(!all.iter().any(|said| matches!(said, Said::Request(_, Request::Upgrade { .. }))), "a server of this build has nothing to turn into");
    assert_eq!(session.turn(), Turn::Rest);
    assert_eq!(session.holder(), Holder::Server(crate::remote::Build::Same));
}

#[test]
fn a_computer_across_the_network_is_never_asked_to_turn() {
    let (told_tx, told) = mpsc::channel();
    let told_tx = Mutex::new(told_tx);
    let far_end = scripted(move |number, mut write, mut read| {
        let told = lock(&told_tx).clone();
        write.write_all(&welcome(&[wire::READS_UPGRADE], Some("a build before this one"))).unwrap();
        hear(number, &mut read, &told, |_| false);
    });
    let reach = Reach {
        existing: far_end.connect.clone(),
        start: far_end.connect.clone(),
        give_up: slack_for(Duration::from_secs(10)),
        greeting: slack_for(Duration::from_secs(10)),
        pace: Pace::Far { quiet: slack_for(Duration::from_secs(600)), answer: slack_for(Duration::from_secs(600)) },
        host: "me@box".into(),
    };
    let session = super::hostile_kit::Closing(Session::over((far_end.connect)().unwrap(), true, Some(reach)).unwrap());
    let all = heard_for(&told, Duration::from_millis(500));
    assert!(!all.iter().any(|said| matches!(said, Said::Request(_, Request::Upgrade { .. } | Request::UpgradeNews))), "the server of another computer is updated where it is, by the person");
    assert_eq!(session.turn(), Turn::Rest);
}

#[test]
fn a_window_with_a_server_of_its_own_has_nothing_to_turn() {
    let session = Session::connect(false).expect("a server inside the test");
    assert_eq!(session.turn(), Turn::Rest);
    assert_eq!(session.holder(), Holder::ThisWindow);
    session.close();
}
