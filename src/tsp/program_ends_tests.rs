//! A cell of the hostile-agent audit that no pass drove: a program that ends inside an APC string (it was killed, or the shell around it went away) before the string was closed, in a pane that goes on.
//!
//! What it leaves is the scanner in the middle of a message and, for a message that was said in pieces, the pieces that came before the last. The window resets the pane when the shell is back at its
//! prompt and a surface is open (`Tsp::reset`), and the cells hold what each of the two does with what comes after.

use super::omp_fixtures::*;
use super::*;

fn open_body() -> Value {
    json!({ "id": "s:1", "mode": "inline", "title": "omp", "role": "omp.session" })
}

fn frame_body() -> Value {
    json!({ "sf": "s:1", "s": 1, "ops": [["add", "layer", "s:1", null, { "id": "layer", "k": "col" }]] })
}

/// The message that opens a surface, as a program says it.
fn opening() -> Vec<u8> {
    format!("\x1b_tsp;o;{}\x1b\\", open_body()).into_bytes()
}

/// One piece of a message that is said in pieces: `c=` names the message, `m=1` says that more follows.
fn piece(verb: char, id: &str, more: bool, body: &[u8]) -> Vec<u8> {
    let mut bytes = format!("\x1b_tsp;{verb};c={id};{}", if more { "m=1;" } else { "" }).into_bytes();
    bytes.extend_from_slice(body);
    bytes.extend_from_slice(b"\x1b\\");
    bytes
}

/// What the program was told as errors, as the words of each.
fn errors_told(reply: &[u8]) -> Vec<String> {
    said(reply).into_iter().filter(|event| event["ev"] == "error").filter_map(|event| event["msg"].as_str().map(str::to_string)).collect()
}

/// A program that ends after any byte of the message that opens a surface leaves no surface, and says nothing to the emulator, the program or a window; the pane that is reset then (the way of
/// the window) takes the text after it as the emulator's and a program that comes next opens its surface. A pane that is not reset has the scanner where the program left it: the text up to the first
/// escape went with the message, and from that escape on all is the emulator's, as when an escape of its own ends a message, so that a prompt that begins with a colour is whole.
#[test]
fn a_program_that_ends_at_any_byte_of_a_message_opens_nothing_and_the_pane_goes_on_whether_it_is_reset_or_not() {
    let whole = opening();
    for cut in 1..whole.len() {
        let mut tsp = Tsp::new(SIZE, true);
        assert_eq!(tsp.feed(&whole[..cut]), Fed::default(), "ended after {cut} bytes: what a message that was not closed says is for no one");
        assert!(!tsp.is_live(), "ended after {cut} bytes: no surface is open");
        // Not reset: the next output meets the scanner where it was left.
        let mut kept = Tsp::new(SIZE, true);
        kept.feed(&whole[..cut]);
        let next = kept.feed(b"lost\x1b[32m$ \x1b[0m");
        assert!(next.clean.ends_with(b"\x1b[32m$ \x1b[0m"), "ended after {cut} bytes, and not reset: the prompt that follows is the emulator's whole, and it was {:?}", String::from_utf8_lossy(&next.clean));
        assert!(next.reply.is_empty() && next.native.is_empty(), "ended after {cut} bytes: nothing is answered");
        // Reset, as the window does when the shell is back: the pane is a new one.
        tsp.reset();
        let after = tsp.feed(b"$ ls\r\n");
        assert_eq!(after.clean, b"$ ls\r\n", "ended after {cut} bytes, and reset: the text is the emulator's");
        tsp.feed(&whole);
        assert!(tsp.is_live(), "ended after {cut} bytes, and reset: the next program opens its surface");
    }
}

/// A program that ends between the pieces of a message leaves the pieces that came. The window resets the pane (a surface is open and the shell is back) and they are gone: the next message is applied and
/// nobody is told of them. Where the pane is not reset, the first message that is not a piece of theirs breaks them off, is applied, and the program that sent it is told that they were dropped, once.
#[test]
fn a_program_that_ends_between_the_pieces_of_a_message_leaves_pieces_that_a_reset_forgets_and_the_next_message_breaks_off() {
    let frame = frame_body().to_string();
    let (first, rest) = frame.as_bytes().split_at(frame.len() / 3);
    let (second, _never_sent) = rest.split_at(rest.len() / 2);
    let ended = || {
        let mut tsp = Tsp::new(SIZE, true);
        feed(&mut tsp, 'o', open_body());
        for part in [first, second] {
            assert_eq!(tsp.feed(&piece('f', "one", true, part)), Fed::default(), "a piece that is not the last is held and no more");
        }
        tsp
    };
    // The window resets the pane, and the surface is opened again by the program that comes.
    let mut tsp = ended();
    tsp.reset();
    feed(&mut tsp, 'o', open_body());
    let said_now = feed(&mut tsp, 'f', frame_body());
    assert!(errors_told(&said_now.reply).is_empty(), "nothing of the pieces is left: {:?}", errors_told(&said_now.reply));
    assert!(said(&said_now.reply).iter().any(|event| event["ev"] == "ack" && event["s"] == 1), "and the frame is applied");
    // Not reset: the next message is not one of the pieces.
    let mut tsp = ended();
    let said_now = feed(&mut tsp, 'f', frame_body());
    let told = errors_told(&said_now.reply);
    assert!(told.len() == 1 && told[0].contains("c=one"), "the program is told once which pieces were dropped: {told:?}");
    assert!(said(&said_now.reply).iter().any(|event| event["ev"] == "ack" && event["s"] == 1), "and the frame that broke them off is applied");
    let again = feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 2, "ops": [] }));
    assert!(errors_told(&again.reply).is_empty(), "and the next is told of nothing");
}
