//! The first picture that a window is sent of a pane with a long history (b469, the part about "the attach of a 100,000-row session over a
//! slow pipe"). It is ONE frame: the screen and every row of the history under it, made when the window asks and sent whole (`Server::attach`),
//! so that on a slow line the window has nothing to draw until the last row of the history has come. What the window does while it waits is
//! `src/session_slow_snapshot_tests.rs`; this is the size of what it waits for, which is the number that a way to send the screen first and
//! the history after it (a change of the protocol, and the owner's) would have to beat. The pane is the server's test pane: no program runs.

use super::light_tests::{feed, pane_of, varied, window};
use super::*;

/// A pane's number is the key of stores that every test of the binary shares, so it is an unusual one.
const PANE: u32 = 4331;

/// How many rows of history the pane keeps: more than the 10,000 of the default (`config::scrollback`) that a person can set.
const ROWS: usize = 100_000;

#[test]
fn the_first_picture_of_a_pane_with_a_history_of_a_hundred_thousand_rows_is_one_frame_with_all_of_it() {
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, PANE, ROWS, 100, 40);
    let fed = Instant::now();
    feed(&pane, &varied(ROWS, 7));
    let fed = fed.elapsed();
    let (looking, heard) = window(1);
    let began = Instant::now();
    assert!(server.handle(&looking, Request::Attach { pane: PANE, cols: 0, rows: 0, cell_w: 8, cell_h: 16 }), "the connection goes on");
    let made = began.elapsed();
    let pictures: Vec<(u16, u16, usize, usize)> = std::iter::from_fn(|| heard.try_recv().ok())
        .filter_map(|frame| {
            let mut bytes: &[u8] = &frame;
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Snapshot { cols, rows, data, .. } => Some((cols, rows, data.len(), frame.len())),
                _ => None,
            }
        })
        .collect();
    eprintln!("b469: a pane of {ROWS} rows of mixed output, fed in {fed:?}: its first picture is {pictures:?} (cols, rows, bytes of the screen and history, bytes of the frame), made in {made:?}");
    assert_eq!(pictures.len(), 1, "the history and the screen are sent as one picture: {pictures:?}");
    let (_, _, text, frame) = pictures[0];
    assert!(frame >= text, "the frame holds the text");
    assert!(text > 1 << 20, "a history of {ROWS} rows is more than a megabyte in the one frame that a window waits for: {text} bytes");
}

/// A pane that names its runs (`osc::Taps::naming`, which every started pane has) ends the one frame of its picture with the name that it has got to (`osc::Taps::seed`), and the picture is followed by no frame
/// that the pane did not queue before: where the terminal is in the middle of nothing, nothing comes after it, and a window of an earlier build leaves the name out as any command that it does not know.
#[test]
fn the_picture_of_a_pane_that_names_its_runs_ends_with_the_name_and_is_followed_by_no_frame_of_output() {
    const NAMED: u32 = 4332;
    let server = Server::new_test_server();
    let (pane, _inputs) = pane_of(&server, NAMED, 100, 40, 10);
    lock(&pane.inner).taps = osc::Taps::naming();
    feed(&pane, b"\x1b]133;A\x07$ \x1b]133;B\x07ls\r\n\x1b]133;C\x07out\r\n\x1b]133;D;0\x07");
    let name = lock(&pane.inner).taps.seed();
    assert!(!name.is_empty(), "the pane names its runs");
    let (looking, heard) = window(2);
    assert!(server.handle(&looking, Request::Attach { pane: NAMED, cols: 0, rows: 0, cell_w: 8, cell_h: 16 }), "the connection goes on");
    let (mut pictures, mut outputs) = (Vec::new(), 0);
    for frame in std::iter::from_fn(|| heard.try_recv().ok()) {
        let mut bytes: &[u8] = &frame;
        match wire::read_raw(&mut bytes).ok().and_then(|raw| raw.into_outgoing().ok()) {
            Some(wire::Outgoing::Snapshot { data, .. }) => pictures.push(data),
            Some(wire::Outgoing::Output { .. }) => outputs += 1,
            _ => {}
        }
    }
    assert_eq!(pictures.len(), 1, "the screen and the name are one picture");
    assert!(pictures[0].ends_with(&name), "the picture ends with the name that the pane has got to");
    assert_eq!(crate::osc::seed_of(&pictures[0]), crate::osc::seed_of(&name));
    assert_eq!(outputs, 0, "no frame of output follows the picture, as before the name was there");
}
