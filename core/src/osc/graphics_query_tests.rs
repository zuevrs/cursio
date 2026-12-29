//! A program that wants to draw a picture in the terminal asks first (`ESC _ G a=q ... ESC \` and then the device attributes) and reads the
//! answer: `kitten icat` and `yazi` do. The question was never answered, so a program that asked drew nothing (`fix150`, b461). The answer
//! comes from the server, as the version's does, and only that (`advance` with someone to answer); the window's own copy says nothing.

use super::*;
use alacritty_terminal::grid::Dimensions;
use std::sync::{Arc, Mutex};

struct Size;
impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        24
    }
    fn screen_lines(&self) -> usize {
        24
    }
    fn columns(&self) -> usize {
        80
    }
}

#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<PtyEvent>>>);
impl EventListener for Recorder {
    fn send_event(&self, event: PtyEvent) {
        self.0.lock().unwrap().push(event);
    }
}

impl Recorder {
    /// What went back to the program since this was last asked.
    fn said(&self) -> String {
        std::mem::take(&mut *self.0.lock().unwrap())
            .into_iter()
            .filter_map(|event| match event {
                PtyEvent::PtyWrite(text) => Some(text),
                _ => None,
            })
            .collect()
    }
}

/// What the server tells a program that printed `bytes`, the way the server hears them.
fn told(bytes: &[u8]) -> String {
    let events = Recorder::default();
    let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events.clone());
    advance(&mut Processor::<StdSyncHandler>::new(), &mut term, &mut Taps::default(), Some(&events), bytes);
    events.said()
}

#[test]
fn the_question_of_icat_is_answered_ok_and_before_the_device_attributes_that_follow_it() {
    // What `kitten icat` and `yazi` print: a pixel of three bytes sent directly with `a=q`, and then the primary device attributes.
    let said = told(b"\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[c");
    assert_eq!(said, "\x1b_Gi=31;OK\x1b\\\x1b[?6c", "the answer to the picture's question comes first");
}

#[test]
fn the_question_is_answered_once_whole_or_in_pieces_and_the_window_that_hears_it_says_nothing() {
    let question = b"x\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\y";
    // In pieces cut anywhere, one byte at a time.
    let events = Recorder::default();
    let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events.clone());
    let (mut parser, mut taps) = (Processor::<StdSyncHandler>::new(), Taps::default());
    for byte in question {
        advance(&mut parser, &mut term, &mut taps, Some(&events), &[*byte]);
    }
    assert_eq!(events.said(), "\x1b_Gi=31;OK\x1b\\");
    // The window's copy of the same bytes has nobody to answer, and tells nothing.
    advance(&mut parser, &mut term, &mut taps, None, question);
    assert_eq!(events.said(), "");
    // A bell ends the command as the string terminator does.
    assert_eq!(told(b"\x1b_Gi=7,s=1,v=1,a=q,t=d,f=24;AAAA\x07"), "\x1b_Gi=7;OK\x1b\\");
}

#[test]
fn what_is_answered_is_what_the_protocol_answers_by_id_number_and_placement() {
    let pixel = "s=1,v=1,t=d,f=24;AAAA";
    assert_eq!(told(format!("\x1b_GI=13,a=q,{pixel}\x1b\\").as_bytes()), "\x1b_GI=13;OK\x1b\\", "a number alone is answered by the number");
    assert_eq!(told(format!("\x1b_Gi=31,I=13,a=q,{pixel}\x1b\\").as_bytes()), "\x1b_Gi=31,I=13;OK\x1b\\");
    assert_eq!(told(format!("\x1b_Gi=31,p=2,a=q,{pixel}\x1b\\").as_bytes()), "\x1b_Gi=31,p=2;OK\x1b\\");
    // Nothing to answer by, nothing answered: the protocol says no word to a question with no name.
    assert_eq!(told(format!("\x1b_Ga=q,{pixel}\x1b\\").as_bytes()), "");
    // A picture that is sent is not a question; it is the window's, and the server says nothing of it.
    assert_eq!(told(b"\x1b_Gi=31,a=T,f=100;iVBORw0KGgo=\x1b\\"), "");
    assert_eq!(told(b"\x1b_Gi=31,a=t,s=1,v=1,f=24;AAAA\x1b\\"), "");
    // Another application program command is not asked about pictures.
    assert_eq!(told(b"\x1b_Xi=31,a=q\x1b\\"), "");
}

#[test]
fn a_program_that_asked_for_quiet_is_answered_as_far_as_it_asked() {
    let ok = "i=31,s=1,v=1,t=d,f=24;AAAA";
    let bad = "i=31,s=1,v=1,t=d,f=7;AAAA";
    for (quiet, good, wrong) in [(0, true, true), (1, false, true), (2, false, false)] {
        let said_ok = told(format!("\x1b_Ga=q,q={quiet},{ok}\x1b\\").as_bytes());
        let said_bad = told(format!("\x1b_Ga=q,q={quiet},{bad}\x1b\\").as_bytes());
        assert_eq!(!said_ok.is_empty(), good, "q={quiet}: {said_ok:?}");
        assert_eq!(!said_bad.is_empty(), wrong, "q={quiet}: {said_bad:?}");
    }
}

#[test]
fn only_what_the_window_takes_is_promised_and_the_rest_is_an_error_with_its_words() {
    let png = crate::mcp::base64(&crate::term_images::encode_uncompressed_png(1, 1, 6, &[0, 0, 0, 255]).unwrap());
    let ask = |keys: &str, data: &str| told(format!("\x1b_Ga=q,i=1,{keys};{data}\x1b\\").as_bytes());
    // The three ways of sending that a picture is taken in.
    assert_eq!(ask("s=1,v=1,t=d,f=24", "AAAA"), "\x1b_Gi=1;OK\x1b\\");
    assert_eq!(ask("s=1,v=1,t=d,f=32", "AAAAAA=="), "\x1b_Gi=1;OK\x1b\\");
    assert_eq!(ask("t=d,f=100", &png), "\x1b_Gi=1;OK\x1b\\");
    // The default is the direct way, and 32 bits.
    assert_eq!(ask("s=1,v=1", "AAAAAA=="), "\x1b_Gi=1;OK\x1b\\");
    // The pixels have to fill the size that is said.
    let short = ask("s=2,v=2,t=d,f=24", "AAAA");
    assert!(short.starts_with("\x1b_Gi=1;EINVAL:") && short.contains("do not fill the size"), "{short:?}");
    assert!(ask("s=0,v=1,t=d,f=24", "AAAA").contains("EINVAL:"));
    assert!(ask("s=1,v=1,t=d,f=24", "").contains("no picture in the data"));
    assert!(ask("t=d,f=100", "AAAA").contains("not a picture file"));
    assert!(ask("s=1,v=1,t=d,f=7", "AAAA").contains("the format 7 is not drawn"));
    // A file or shared memory is read when it is sent and is not promised: the program that is told no sends the picture itself.
    for medium in ['f', 't', 's'] {
        let said = ask(&format!("s=1,v=1,t={medium},f=24"), "L3RtcC94");
        assert!(said.starts_with("\x1b_Gi=1;EINVAL:only a picture sent directly"), "{said:?}");
    }
    // Every error is a line of one APC command: no escape and no line end in its words.
    for said in [short, ask("s=1,v=1,t=f,f=24", "x"), ask("t=d,f=100", "AAAA")] {
        let inside = said.strip_prefix("\x1b_G").and_then(|rest| rest.strip_suffix("\x1b\\")).expect("one command");
        assert!(!inside.contains(['\x1b', '\n', '\r']), "{said:?}");
    }
}

#[test]
fn a_compressed_question_is_judged_by_what_it_holds() {
    // 1 x 1 x 3 bytes of zeros through zlib (a stored block): `o=z` is read, and a stream that is none is an error.
    let zlib = [0x78, 0x01, 0x01, 0x03, 0x00, 0xfc, 0xff, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01];
    let good = told(format!("\x1b_Ga=q,i=1,s=1,v=1,t=d,f=24,o=z;{}\x1b\\", crate::mcp::base64(&zlib)).as_bytes());
    assert_eq!(good, "\x1b_Gi=1;OK\x1b\\");
    assert!(told(b"\x1b_Ga=q,i=1,s=1,v=1,t=d,f=24,o=z;AAAAAAAA\x1b\\").contains("not compressed as o=z says"));
    assert!(told(b"\x1b_Ga=q,i=1,s=1,v=1,t=d,f=24,o=y;AAAA\x1b\\").contains("only o=z is known"));
}
