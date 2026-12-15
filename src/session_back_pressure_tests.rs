//! What the reader of a window's line does while a pane holds more chat text than the window has applied (`Proxy::wait_for_room`). It holds back for the window, and never for long: the
//! server cuts a window whose line takes nothing for ten seconds, so a reader that stood still for a window that does not apply would lose the line, and with it every pane of the window.
//! Here a window applies none of what a pane has heard, and the line is still read to its end, every frame once and in the order it was said.

use super::hostile_kit::within;
use super::*;
use alacritty_terminal::term::Config;

const PANE: u32 = 5;

/// The key that the pane's Thread says its events with.
const KEY: &str = "00112233445566778899aabbccddeeff";

/// A server of this process that welcomes the window, waits for `go`, says each of `told` as the output of the pane, a frame each, as fast as the line takes them, and stays until the window
/// hangs up.
fn tells(told: Vec<Vec<u8>>, go: mpsc::Receiver<()>) -> UnixStream {
    let (window, server) = UnixStream::pair().expect("a socket pair");
    std::thread::Builder::new()
        .name("a server that tells a Thread".into())
        .spawn(move || {
            let mut write = server.try_clone().expect("the server's end of the pair twice");
            let mut read = BufReader::new(server);
            if wire::read_raw(&mut read).is_err() {
                return;
            }
            let welcome = Reply::Welcome {
                version: wire::VERSION,
                server_id: 1,
                pid: 1,
                panes: Vec::new(),
                chat_tokens: true,
                parent_panes: Vec::new(),
                plugins: false,
                manager: true,
                wake: None,
                park: true,
                reads: Vec::new(),
                build: None,
            };
            let _ = write.write_all(&wire::control(&welcome));
            if go.recv().is_err() {
                return;
            }
            for data in &told {
                if write.write_all(&wire::output(PANE, data)).is_err() {
                    return;
                }
            }
            while wire::read_raw(&mut read).is_ok() {}
        })
        .expect("a thread");
    window
}

#[test]
fn a_window_that_applies_none_of_it_is_still_given_every_frame_of_a_thread_that_is_told_and_in_order() {
    const FRAMES: usize = 12;
    let said = |n: usize| format!(r#"{{"t":"user","text":"told {n}"}}"#);
    let told: Vec<Vec<u8>> = (0..FRAMES).map(|n| format!("\x1b]7700;{KEY};{}\x07", said(n)).into_bytes()).collect();
    let (go, wait) = mpsc::channel();
    let session = Session::over(tells(told, wait), false, None).expect("the server welcomes the window");

    let (tx, _unheard) = unbounded();
    let inbox = Arc::new(Mutex::new(Vec::new()));
    let proxy = Proxy::buffered(tx, inbox.clone(), Arc::new(AtomicBool::new(false)));
    let term = Arc::new(FairMutex::new(Term::new(Config::default(), &GridSize { cols: 80, rows: 24 }, proxy.clone())));
    let sink = Sink::new(term, proxy.clone());
    sink.hold_key(chat::Token::parse(KEY).expect("a key of the pane"));
    // The pane has heard more than the reader lets a window keep unapplied, and nothing here applies any of it: every frame that comes finds the reader asked to wait.
    proxy.send(Incoming::Chat("x".repeat(INBOX_MOST + 1)));
    assert!(proxy.unapplied() > INBOX_MOST, "the pane holds more than the size that the reader holds to");
    session.register(PANE, sink);
    go.send(()).expect("the server waits to be told to go");

    let chats = |inbox: &Mutex<Vec<Incoming>>| lock(inbox).iter().filter(|event| matches!(event, Incoming::Chat(_))).count();
    let all = FRAMES + 1;
    let given = within(Duration::from_secs(20), || chats(&inbox) >= all);
    assert!(given, "the reader stood still for a window that applies nothing: {} of the {all} events were heard", chats(&inbox));
    let heard: Vec<String> = std::mem::take(&mut *lock(&inbox))
        .into_iter()
        .skip(1)
        .filter_map(|event| if let Incoming::Chat(json) = event { Some(json) } else { None })
        .collect();
    assert_eq!(heard, (0..FRAMES).map(said).collect::<Vec<_>>(), "every frame once, in the order it was said");
    assert!(proxy.unapplied() > INBOX_MOST, "and the window still has not applied any of it: the reader went on all the same");
    session.close();
}
