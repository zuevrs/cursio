//! A program that asks the terminal questions and never reads the answers (b2684). The terminal's answers to what a program prints (where the cursor is, what the terminal is,
//! what colour the background has, how big the window is) are written into the pane's terminal by the pane's writer thread, and a program that does not read holds that thread
//! up: the answers that came after waited in a queue that had no end, and a program that printed `ESC [ 6 n` a million times a second filled the server's memory with them. A pane
//! now holds at most 64 KiB that its program has not read (typed text and answers together); an answer that comes when it holds that much is thrown away, counted, and said ONCE in the
//! pane's notices (the banner that `cursio notify` shows), and what a person types is never thrown away. When the program reads again the answers go on.
//!
//! The panes are the server's test panes (no program, no terminal): the test holds the end of the queue that the writer thread takes from, and does not take from it until it says so.

use super::unread::written;
use super::*;

/// A pane's number is the key of stores that every test of the binary shares, so this one is unusual.
const PANE: u32 = 4801;

/// What a pane may hold that its program has not read (`unread::MOST_UNREAD`), in bytes.
const MOST: usize = 64 * 1024;

/// The words that the pane's notices say once.
const TITLE: &str = "Answers dropped";
const WORDS: &str = "A program here keeps asking the terminal questions and does not read the answers, so the answers are dropped.";

/// A window that knows the word of a notice (`Hello::tabs`), seated at the server: what it is sent can be read from the queue.
fn window(server: &Server, id: u64) -> mpsc::Receiver<Frame> {
    let (out, queue) = mpsc::sync_channel::<Frame>(1024);
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Client { id, out, stream, alive: Arc::new(AtomicBool::new(true)), outside: false, native: false, feeds: AtomicBool::new(false), tabs: true, lag: Arc::new(Lag::default()) };
    lock(&server.clients).push(Arc::new(client));
    queue
}

/// The notices that a window was sent, oldest first: the pane, the title and the words.
fn told(queue: &mpsc::Receiver<Frame>) -> Vec<(Option<u32>, Option<String>, String)> {
    std::iter::from_fn(|| queue.try_recv().ok())
        .filter_map(|frame| {
            let mut bytes: &[u8] = &frame;
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(Reply::Banner { pane, title, text, .. }) => Some((pane, title, text)),
                _ => None,
            }
        })
        .collect()
}

/// What `read_pane` does with what the program printed: the screen takes it, the terminal's answers go to the program, and what is to be told to the windows is told when the
/// pane's lock is let go.
fn print(server: &Arc<Server>, bytes: &[u8]) {
    let pane = server.pane(PANE).expect("the pane");
    {
        let mut inner = lock(&pane.inner);
        inner.parse_output(bytes);
        answer(server, &pane, &mut inner);
    }
    server.tell_dropped_answers(&pane);
}

/// What the pane's program has not read: the queue of the writer thread, emptied by looking. The bytes and the pieces.
fn unread(heard: &mpsc::Receiver<Vec<u8>>) -> (usize, usize) {
    let pieces: Vec<Vec<u8>> = heard.try_iter().collect();
    (pieces.iter().map(Vec::len).sum(), pieces.len())
}

fn dropped(server: &Server) -> usize {
    server.pane(PANE).expect("the pane").unread.dropped.load(Ordering::Relaxed)
}

#[test]
fn a_program_that_asks_and_never_reads_is_answered_for_64_kib_and_no_more() {
    // The three questions that every terminal answers, and a mixture of them: where is the cursor, what are you, what colour is the background.
    for (what, ask) in [("the cursor", "\x1b[6n"), ("the terminal", "\x1b[c"), ("the background", "\x1b]11;?\x07"), ("all three", "\x1b[6n\x1b[c\x1b]11;?\x07")] {
        let server = Server::new_test_server();
        let heard = server.add_test_pane(PANE, None, "zsh", None);
        let (rounds, asks) = (10, 20_000);
        for _ in 0..rounds {
            print(&server, ask.repeat(asks).as_bytes());
        }
        let (bytes, pieces) = unread(&heard);
        // The cap is on what is not read before an answer is made, so the last answer may go over it by its own size.
        assert!(bytes <= MOST + 128, "{what}: the pane holds {bytes} bytes that nobody read");
        assert!(bytes + 128 >= MOST, "{what}: the program was answered up to the cap, and not less ({bytes} bytes)");
        let questions = rounds * asks * ask.matches(|ch| ch == '\x1b').count();
        assert_eq!(pieces + dropped(&server), questions, "{what}: every answer is given or counted as dropped");
    }
}

#[test]
fn it_is_said_once_in_the_notices_of_the_pane() {
    let server = Server::new_test_server();
    let heard = server.add_test_pane(PANE, None, "zsh", None);
    let window = window(&server, 1);
    print(&server, "\x1b[6n".repeat(100).as_bytes());
    assert!(told(&window).is_empty(), "a program that is answered is not told of");
    for _ in 0..10 {
        print(&server, "\x1b[6n".repeat(20_000).as_bytes());
    }
    assert_eq!(told(&window), vec![(Some(PANE), Some(TITLE.to_string()), WORDS.to_string())], "once, and for the pane");
    // The program reads and asks again, and then is not answered again: it is not told a second time.
    let (bytes, _) = unread(&heard);
    written(&server.pane(PANE).expect("the pane").unread.bytes, bytes);
    for _ in 0..10 {
        print(&server, "\x1b[6n".repeat(20_000).as_bytes());
    }
    assert!(told(&window).is_empty(), "once");
    assert!(dropped(&server) > 0);
}

#[test]
fn the_answers_go_on_when_the_program_reads_again() {
    let server = Server::new_test_server();
    let heard = server.add_test_pane(PANE, None, "zsh", None);
    for _ in 0..10 {
        print(&server, "\x1b[6n".repeat(20_000).as_bytes());
    }
    let (bytes, _) = unread(&heard);
    assert!(bytes > MOST / 2);
    // Not yet: the writer has not said that it wrote what it took.
    print(&server, "\x1b[6n".repeat(100).as_bytes());
    assert_eq!(unread(&heard), (0, 0), "a program that has not read is not answered");
    // The writer wrote it all into the terminal.
    written(&server.pane(PANE).expect("the pane").unread.bytes, bytes);
    print(&server, "\x1b[6n".repeat(100).as_bytes());
    assert_eq!(unread(&heard).1, 100, "a program that reads is answered, every time");
}

#[test]
fn what_a_person_types_is_never_thrown_away() {
    let server = Server::new_test_server();
    let heard = server.add_test_pane(PANE, None, "zsh", None);
    for _ in 0..10 {
        print(&server, "\x1b[6n".repeat(20_000).as_bytes());
    }
    let _ = unread(&heard);
    // The pane holds more than the cap that the program has not read, and a paste of a megabyte is queued whole.
    let pane = server.pane(PANE).expect("the pane");
    pane.write(vec![b'x'; 1 << 20]);
    assert_eq!(unread(&heard), (1 << 20, 1));
    // And what is typed in pieces too.
    for _ in 0..100 {
        pane.write(b"ls\r".to_vec());
    }
    assert_eq!(unread(&heard), (300, 100));
}

#[test]
fn a_program_that_reads_is_answered_for_every_question_and_nothing_is_said() {
    let server = Server::new_test_server();
    let heard = server.add_test_pane(PANE, None, "zsh", None);
    let window = window(&server, 1);
    let pane = server.pane(PANE).expect("the pane");
    // Ten times as much as the cap in all, read as it comes (the writer says so after each piece).
    for _ in 0..100 {
        print(&server, "\x1b[6n".repeat(1_000).as_bytes());
        let (bytes, pieces) = unread(&heard);
        assert_eq!(pieces, 1_000);
        written(&pane.unread.bytes, bytes);
    }
    assert_eq!(dropped(&server), 0);
    assert!(told(&window).is_empty());
}
