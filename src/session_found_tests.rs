//! What the sink says of the blocks of the terminal it feeds (`Sink::found`, fix104 g3, b335): every way of writing into the rows says that they
//! changed, so the blocks that were kept for the state before are never given for the state after. A test run checks every set of blocks that is
//! given again against a read of the rows (`Found::of`), so a writer that is added without saying is a panic in whatever test goes through it.

use super::*;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Config;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

fn sink() -> (Arc<Sink>, UnboundedReceiver<Incoming>) {
    let (tx, rx) = unbounded();
    let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
    let term = Term::new(Config::default(), &GridSize { cols: 40, rows: 12 }, proxy.clone());
    (Sink::new(Arc::new(FairMutex::new(term)), proxy), rx)
}

/// A prompt, a command that printed two lines and the prompt after it, as a shell with its marks prints them.
const BLOCK: &[u8] = b"\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07ls\r\n\x1b]133;C\x07a\r\nb\r\n\x1b]133;D;0\x07\x1b]133;A\x07~/proj main\r\n$ \x1b]133;B\x07";

/// The server's picture of a screen where one command ran, as a window is sent it: the mark is a hyperlink on the first cell of its row.
const PICTURE: &[u8] = b"\x1b]8;id=up0,s1000,e1050,x0;cursio-mark:prompt\x1b\\$\x1b]8;;\x1b\\ ls\r\na\r\nb\r\n";

/// Whether a command that printed anything is among the blocks that the sink gives for the rows as they are. It asks twice, so that the
/// second is the one that is given again and is checked.
fn has_a_block(sink: &Sink) -> bool {
    let term = sink.term.lock();
    let first = sink.found.of(&term).last_with_output().is_some();
    assert_eq!(sink.found.of(&term).last_with_output().is_some(), first);
    first
}

fn first_cell(sink: &Sink) -> char {
    sink.term.lock().grid()[Line(0)][Column(0)].c
}

#[test]
fn what_a_program_prints_says_the_rows_changed() {
    let (sink, _rx) = sink();
    assert!(!has_a_block(&sink));
    let before = sink.found.version();
    sink.feed(BLOCK);
    assert!(sink.found.version() > before, "feed is a write into the rows");
    assert!(has_a_block(&sink), "the blocks that were kept for the empty screen are not the ones given for a screen with a block in it");
}

#[test]
fn what_a_program_prints_a_few_bytes_at_a_time_is_never_given_the_blocks_of_the_bytes_before() {
    let (sink, _rx) = sink();
    for piece in BLOCK.chunks(7) {
        sink.feed(piece);
        has_a_block(&sink);
    }
    assert!(has_a_block(&sink));
}

#[test]
fn the_picture_the_server_sends_in_place_of_the_screen_says_the_rows_changed() {
    let (sink, _rx) = sink();
    assert!(!has_a_block(&sink));
    let before = sink.found.version();
    sink.restore(40, 12, PICTURE);
    assert!(sink.found.version() > before, "restore is a write into the rows");
    assert!(has_a_block(&sink), "the command of the picture is a block of the screen");
}

#[test]
fn a_picture_that_comes_with_another_size_says_so_too() {
    let (sink, _rx) = sink();
    sink.feed(BLOCK);
    assert!(has_a_block(&sink));
    let before = sink.found.version();
    sink.restore(30, 8, PICTURE);
    assert!(sink.found.version() > before);
    assert!(has_a_block(&sink));
}

#[test]
fn a_synchronized_update_that_never_ended_writes_its_rows_when_it_runs_out_and_says_so() {
    let (sink, _rx) = sink();
    sink.feed(b"\x1b[?2026hheld words");
    assert_eq!(first_cell(&sink), ' ', "nothing of it is on the screen while the update is open");
    // It is not due yet: nothing is written and nothing is said.
    let open = sink.found.version();
    sink.expire_sync();
    assert_eq!(sink.found.version(), open, "an update that is not due is no write");
    // The terminal's own timer is 150 ms.
    std::thread::sleep(Duration::from_millis(300));
    sink.expire_sync();
    assert_eq!(first_cell(&sink), 'h', "the held words are on the screen now");
    assert!(sink.found.version() > open, "and the rows have been written into, which is said");
}

#[test]
fn a_program_that_takes_the_screen_of_its_own_and_gives_it_back_is_seen_by_the_blocks_both_times() {
    let (sink, _rx) = sink();
    sink.feed(BLOCK);
    assert!(has_a_block(&sink));
    sink.feed(b"\x1b[?1049h");
    assert!(!has_a_block(&sink), "an editor has no blocks");
    sink.feed(b"\x1b[?1049l");
    assert!(has_a_block(&sink), "and the shell's blocks are back when it leaves");
}
