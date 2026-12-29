//! The screen of a program that draws with the Tern Surface Protocol, painted once for the frames that came together (b1785). `hear_surface` takes what the program printed, lays out the whole
//! document that it describes (tens of milliseconds for a document of a hundred thousand nodes) and tells the windows, all under the pane's lock. A program that prints each frame as a write
//! of its own, which a pseudo-terminal hands over a piece at a time, had the screen painted for every piece. What is already there behind the first read, when the reader looks, is now
//! taken with it, and the screen is painted once for all of it. The paints are counted by what they write (each is made in a synchronized update that begins with `ESC [ ? 2026 h`), so
//! no clock is in it.

use super::*;
use crate::tsp::Tsp;

/// An unusual number: a pane's number is the key of stores that every test of the binary shares.
const PANE: u32 = 6310;

/// How many frames the program prints together.
const FRAMES: usize = 12;

/// A message of the protocol, as the program prints it.
fn apc(verb: char, body: &str) -> Vec<u8> {
    format!("\x1b_tsp;{verb};{body}\x1b\\").into_bytes()
}

/// How many paints were written to the screen: each one is a synchronized update.
fn paints(written: &[u8]) -> usize {
    String::from_utf8_lossy(written).matches("\x1b[?2026h").count()
}

/// A pane whose program draws, and what is typed into it (the program's answers).
struct Seat {
    pane: Arc<Pane>,
    answers: mpsc::Receiver<Vec<u8>>,
    _server: Arc<Server>,
}

fn seat() -> Seat {
    let server = Server::new_test_server();
    let answers = server.add_test_pane(PANE, None, "omp", None);
    let pane = server.pane(PANE).expect("the pane");
    {
        let mut inner = lock(&pane.inner);
        let size = inner.size;
        inner.tsp = Some(Box::new(Tsp::new(size, true)));
    }
    Seat { pane, answers, _server: server }
}

/// The reads of a program that opens a surface and draws a line, and then adds a dot to the line in each of the other frames: the first read has the opening and the first frame.
fn reads(frames: usize) -> Vec<Vec<u8>> {
    let mut reads = vec![
        [
            apc('o', r#"{"id":"s:1","mode":"screen"}"#),
            apc('f', r#"{"sf":"s:1","s":1,"ops":[["add","main","s:1",null,{"id":"main","k":"col","c":[{"id":"t","k":"text","p":{"text":"frame"}}]}]]}"#),
        ]
        .concat(),
    ];
    for n in 2..=frames {
        reads.push(apc('f', &format!(r#"{{"sf":"s:1","s":{n},"ops":[["text","t","append","."]]}}"#)));
    }
    reads
}

/// What `read_pane` does with a read and with the reads that are already there behind it, one after the other: how much it wrote to the screen, and how many of the reads
/// behind the first it took.
fn heard(seat: &Seat, reads: &[Vec<u8>]) -> (Vec<u8>, usize) {
    let mut behind = reads[1..].iter();
    let mut taken = 0;
    let mut inner = lock(&seat.pane.inner);
    let written = hear_surface_burst(&seat.pane, &mut inner, &reads[0], |held| match behind.next() {
        Some(read) => {
            held.extend_from_slice(read);
            taken += 1;
            true
        }
        None => false,
    });
    (written, taken)
}

/// What the program was told: its acknowledgements, as the text of their messages.
fn told(seat: &Seat) -> String {
    let bytes: Vec<u8> = seat.answers.try_iter().flatten().collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

#[test]
fn frames_that_come_together_are_painted_once_and_it_is_the_last_of_them_that_is_painted() {
    let seat = seat();
    let (written, taken) = heard(&seat, &reads(FRAMES));
    let screen = String::from_utf8_lossy(&written);
    assert_eq!(taken, FRAMES - 1, "every read that was there was taken with the first");
    assert_eq!(paints(&written), 1, "{FRAMES} frames came together and the screen is painted once, not {FRAMES} times: {screen:?}");
    assert!(screen.contains(&format!("frame{}", ".".repeat(FRAMES - 1))), "what is painted is the document after the last frame: {screen:?}");
    // One acknowledgement covers the frames before it, and it is the last frame's.
    let said = told(&seat);
    assert_eq!(said.matches(r#""ev":"ack""#).count(), 1, "{said:?}");
    assert!(said.contains(&format!(r#""s":{FRAMES}"#)), "{said:?}");
}

#[test]
fn a_frame_that_comes_alone_is_painted_at_once() {
    let seat = seat();
    let (written, taken) = heard(&seat, &reads(1));
    assert_eq!((taken, paints(&written)), (0, 1), "nothing is waited for: {:?}", String::from_utf8_lossy(&written));
    assert!(String::from_utf8_lossy(&written).contains("frame"));
    // The next frame, in a read of its own, is painted when it comes, and only the row that changed is written again.
    let next = vec![apc('f', r#"{"sf":"s:1","s":2,"ops":[["text","t","append","."]]}"#)];
    let (written, taken) = heard(&seat, &next);
    assert_eq!((taken, paints(&written)), (0, 1));
}

#[test]
fn a_program_that_never_pauses_is_painted_after_what_the_burst_may_hold() {
    let seat = seat();
    // What a program that prints without a pause is: always another read behind the one that was taken. The reads that it has are a few more than the burst may hold.
    const PIECE: usize = 64 << 10;
    let mut reads = vec![reads(1).remove(0)];
    reads.extend((0..2 * SURFACE_BURST / PIECE).map(|_| vec![b'x'; PIECE]));
    let (written, taken) = heard(&seat, &reads);
    assert_eq!(paints(&written), 1, "one paint for the burst");
    assert!(taken > 1, "the burst is more than the first read");
    assert!(taken * PIECE <= SURFACE_BURST + PIECE, "it takes no more than it may hold ({SURFACE_BURST} bytes) and the read that passes it: {taken} reads of {PIECE}");
    assert!(reads.len() - 1 > taken, "reads were left for the next burst");
}
