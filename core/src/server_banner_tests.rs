//! `cursio notify` at the server (`Server::banner`, build109 t5): which windows are told, the count of five banners in a minute for each pane, and what
//! is refused. The words are made plain and cut at the server whoever sent them, a window of a build that does not know the word is never sent it, and
//! a server with no window that knows it answers `windows: 0` (the command ends 3 on that) and counts nothing against the pane.
//!
//! The panes are the server's test panes (no program, no terminal) and the windows are queues that can be read; no agent runs.

use super::*;
use unicode_segmentation::UnicodeSegmentation as _;

type Banner = (Option<u32>, Option<String>, String);

/// A pane's number is the key of stores that every test of the binary shares, so these are unusual.
const PANE: u32 = 4701;
const OTHER: u32 = 4702;

fn server_with_panes() -> (Arc<Server>, Vec<mpsc::Receiver<Vec<u8>>>) {
    let server = Server::new_test_server();
    let inputs = vec![server.add_test_pane(PANE, None, "zsh", None), server.add_test_pane(OTHER, None, "zsh", None)];
    (server, inputs)
}

/// A window seated at the server: one that knows the word (`Hello::tabs`) or one of a build that does not. What it is sent can be read from the queue.
fn seat(server: &Server, id: u64, knows: bool) -> mpsc::Receiver<Frame> {
    let (out, queue) = mpsc::sync_channel::<Frame>(1024);
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Client { id, out, stream, alive: Arc::new(AtomicBool::new(true)), outside: false, native: false, feeds: AtomicBool::new(false), tabs: knows, lag: Arc::new(Lag::default()) };
    lock(&server.clients).push(Arc::new(client));
    queue
}

/// The banners a window was sent, oldest first: the pane, the title and the words.
fn told(queue: &mpsc::Receiver<Frame>) -> Vec<Banner> {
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

/// What the caller is answered: how many windows were told, and whether the pane's count was over.
fn answer(reply: Reply) -> (u32, bool) {
    match reply {
        Reply::Banner { windows, dropped, .. } => (windows, dropped),
        other => panic!("a banner was asked for and the answer is {other:?}"),
    }
}

#[test]
fn a_window_that_knows_the_word_is_told_once_and_the_caller_is_told_how_many_were() {
    let (server, _inputs) = server_with_panes();
    let window = seat(&server, 1, true);
    let reply = server.banner("tests are green", Some("Build done"), Some(PANE));
    assert_eq!(answer(reply), (1, false));
    assert_eq!(told(&window), vec![(Some(PANE), Some("Build done".to_string()), "tests are green".to_string())], "the window is sent the pane, the title and the words");
}

#[test]
fn every_window_that_knows_the_word_is_told_and_one_of_an_older_build_never_is() {
    let (server, _inputs) = server_with_panes();
    let (one, two, old) = (seat(&server, 1, true), seat(&server, 2, true), seat(&server, 3, false));
    assert_eq!(answer(server.banner("hello", None, Some(PANE))), (2, false), "two windows were told");
    assert_eq!(told(&one).len(), 1);
    assert_eq!(told(&two).len(), 1, "the window that has the pane shows it; the other is told the same and says nothing");
    assert!(told(&old).is_empty(), "a window that does not know the word is sent nothing it cannot read");
    assert!(old.try_recv().is_err(), "not even a frame of another kind");
}

#[test]
fn with_no_window_that_knows_the_word_nothing_is_told_and_the_answer_says_none_was() {
    let (server, _inputs) = server_with_panes();
    assert_eq!(answer(server.banner("nobody is there", None, Some(PANE))), (0, false), "a headless server has no window at all");
    let old = seat(&server, 1, false);
    assert_eq!(answer(server.banner("nobody is there", None, Some(PANE))), (0, false), "a window of an older build is no window for it");
    assert!(told(&old).is_empty());
}

#[test]
fn a_call_that_no_window_heard_is_not_counted_against_the_pane() {
    let (server, _inputs) = server_with_panes();
    for _ in 0..12 {
        assert_eq!(answer(server.banner("into the void", None, Some(PANE))), (0, false), "no window, so no count");
    }
    let window = seat(&server, 1, true);
    for at in 1..=5 {
        assert_eq!(answer(server.banner(&format!("banner {at}"), None, Some(PANE))), (1, false), "the window came, and five are still allowed");
    }
    assert_eq!(told(&window).len(), 5);
}

#[test]
fn the_sixth_call_of_a_pane_in_a_minute_is_dropped_and_no_window_is_told_of_it() {
    let (server, _inputs) = server_with_panes();
    let window = seat(&server, 1, true);
    for at in 1..=5 {
        assert_eq!(answer(server.banner(&format!("banner {at}"), None, Some(PANE))), (1, false));
    }
    assert_eq!(answer(server.banner("banner 6", None, Some(PANE))), (0, true), "over the count: dropped, and the answer says so");
    assert_eq!(answer(server.banner("banner 7", None, Some(PANE))), (0, true));
    let heard = told(&window);
    assert_eq!(heard.len(), 5, "five banners reached the window");
    assert!(heard.iter().all(|(_, _, text)| !text.contains("banner 6") && !text.contains("banner 7")), "and none of the dropped ones");
}

#[test]
fn another_pane_and_a_call_from_no_pane_have_counts_of_their_own() {
    let (server, _inputs) = server_with_panes();
    let window = seat(&server, 1, true);
    for _ in 0..5 {
        assert_eq!(answer(server.banner("one", None, Some(PANE))), (1, false));
    }
    assert_eq!(answer(server.banner("one more", None, Some(PANE))), (0, true));
    assert_eq!(answer(server.banner("the other pane", None, Some(OTHER))), (1, false), "a pane that is not over its count is told");
    assert_eq!(answer(server.banner("from outside", None, None)), (1, false), "a call from outside a pane is counted by itself");
    let heard = told(&window);
    assert_eq!(heard.len(), 7);
    assert_eq!(heard.last().map(|(pane, _, _)| *pane), Some(None), "a banner from no pane carries no pane");
}

#[test]
fn no_words_is_an_error_and_nothing_is_told_or_counted() {
    let (server, _inputs) = server_with_panes();
    let window = seat(&server, 1, true);
    for empty in ["", "   ", "\n\t\n", "\u{1b}\u{7}\u{0}", "\u{200b}"] {
        match server.banner(empty, None, Some(PANE)) {
            Reply::Error { message, .. } => assert!(message.contains("no words"), "{empty:?}: {message}"),
            other => panic!("{empty:?} should be refused, the answer is {other:?}"),
        }
    }
    assert!(told(&window).is_empty(), "no banner was told");
    for _ in 0..5 {
        assert_eq!(answer(server.banner("after the empty ones", None, Some(PANE))), (1, false), "and the refused calls took nothing of the five");
    }
}

#[test]
fn a_pane_that_is_not_on_this_server_is_an_error_that_names_it() {
    let (server, _inputs) = server_with_panes();
    let window = seat(&server, 1, true);
    match server.banner("hello", None, Some(9999)) {
        Reply::Error { pane, message } => {
            assert_eq!(pane, Some(9999));
            assert!(message.contains("no pane 9999") && message.contains("cursio ps"), "{message}");
        }
        other => panic!("a pane that is not here is an error, the answer is {other:?}"),
    }
    assert!(told(&window).is_empty());
}

#[test]
fn the_words_are_made_plain_and_cut_at_the_server_whoever_sent_them() {
    let (server, _inputs) = server_with_panes();
    let window = seat(&server, 1, true);
    // 100 KB of words, ended by a family of emoji: cut at 200 letters, with an ellipsis, and never in the middle of the family.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let big = format!("{}{family}", "x".repeat(100_000));
    server.banner(&big, Some(&"t".repeat(5000)), Some(PANE));
    server.banner(&format!("{}{family}tail", "y".repeat(197)), None, Some(PANE));
    // Controls are spaces, markup stays the characters that came, right to left words stay whole.
    server.banner("a\u{1b}[31mred\u{7}b\u{0}c", None, Some(PANE));
    server.banner("**bold** <b>x</b> [a](http://b.c) `code`", None, Some(PANE));
    server.banner("\u{5e9}\u{5dc}\u{5d5}\u{5dd} world", None, Some(PANE));
    let heard = told(&window);
    assert_eq!(heard.len(), 5);
    let (_, title, text) = &heard[0];
    assert!(text.graphemes(true).count() <= 200, "{} letters", text.graphemes(true).count());
    assert!(text.ends_with('\u{2026}'), "an ellipsis shows that it was cut");
    assert!(text.starts_with("xxxx"));
    assert!(title.as_deref().is_some_and(|title| title.graphemes(true).count() <= 80), "the title is cut too");
    // 197 letters and a family that does not fit before the ellipsis: the family goes whole, none of its joiners is left behind.
    assert_eq!(heard[1].2, format!("{}\u{2026}", "y".repeat(197)), "a family is whole or gone");
    assert_eq!(heard[2].2, "a [31mred b c", "controls are spaces");
    assert_eq!(heard[3].2, "**bold** <b>x</b> [a](http://b.c) `code`", "markup is the characters that came");
    assert_eq!(heard[4].2, "\u{5e9}\u{5dc}\u{5d5}\u{5dd} world");
}
