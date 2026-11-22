//! b2683: a stray `ESC ]` holds the rest of a file. The emulator keeps every byte of a string until it ends, so what the guard gives on of a string that has no end is what the emulator holds;
//! the guard holds no more than `HELD_MOST` of such a string and gives on none of it, and a picture or a write to the clipboard under the bound goes on whole.

use super::*;

#[test]
fn eight_megabytes_after_a_stray_osc_leave_the_guard_holding_and_giving_no_more_than_the_bound() {
    let piece = vec![b'A'; 64 << 10];
    let mut guard = Guard::default();
    let (mut given, mut most_held) = (Vec::new(), 0);
    guard.pass(b"before\x1b]8;;", |part| given.extend_from_slice(part));
    for _ in 0..(8 << 20) / piece.len() {
        guard.pass(&piece, |part| given.extend_from_slice(part));
        most_held = most_held.max(guard.held.len());
    }
    assert!(most_held <= HELD_MOST, "the guard held {most_held} bytes of a string with no end: the bound is {HELD_MOST}");
    assert!(given.len() <= HELD_MOST, "the emulator was given {} bytes of the string with no end, and it keeps them all", given.len());
    assert!(given.starts_with(b"before"), "what came before the string went on");
    // The end of it: BEL goes with it, and what follows is read as it always was.
    let after = b"after \x1b]8;;http://a\x07link\x1b]8;;\x07";
    guard.pass(&[b"\x07".as_slice(), after].concat(), |part| given.extend_from_slice(part));
    assert!(given.ends_with(after), "what follows the end of the string goes on whole: {:?}", String::from_utf8_lossy(&given[given.len().saturating_sub(40)..]));
    assert!(given.len() <= HELD_MOST + 64, "and nothing of the string that was thrown away came with it: {}", given.len());
    assert!(!guard.is_holding());
}

#[test]
fn a_picture_under_the_bound_goes_on_whole_in_whatever_pieces_it_comes() {
    // What a program sends for a picture is `ESC ] 1337 ; File=` and a base64 body, ended by BEL.
    let mut picture = b"\x1b]1337;File=inline=1;size=600000:".to_vec();
    picture.extend(std::iter::repeat_n(b'Q', 800_000));
    picture.push(BEL);
    let by_65536: Vec<&[u8]> = picture.chunks(65_536).collect();
    let by_one_and_the_rest: Vec<&[u8]> = picture.chunks(1).take(40).chain(std::iter::once(&picture[40..])).collect();
    for pieces in [vec![&picture[..]], by_65536, by_one_and_the_rest] {
        let mut out = Vec::new();
        let mut guard = Guard::default();
        for piece in pieces {
            guard.pass(piece, |part| out.extend_from_slice(part));
        }
        assert!(out == picture && !guard.is_holding(), "a picture of {} bytes is under the bound and goes on whole", picture.len());
    }
}
