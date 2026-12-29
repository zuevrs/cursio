//! The unfinished end of what a program printed.
//!
//! A pane is read in pieces that end where the pipe ends them, and the server's terminal takes each piece as it comes (`osc::advance`). A letter or an escape sequence that a piece ends in
//! the middle of shows nothing until the piece after it finishes it: the terminal keeps the start of it (`osc::Letter` keeps the start of a letter, the guard of `osc::guard` the start of
//! a string and the `ESC` that a piece ends in, the parser the start of a sequence). A window that is shown the pane at that moment is sent a picture of what the terminal has drawn,
//! which has no such start, and then the pieces that come after: the first of them begins in the middle of something that the window did not see begin, so the rest of a letter is drawn
//! as the replacement character and the rest of a sequence as text (`31m`, the end of a link).
//!
//! `Tail` is told every piece that the guard gives the emulator and keeps the bytes of what the last of them left unfinished: the letter that has some of its bytes to come, the sequence
//! that has not ended. What the guard holds back (`Guard::held`: a string that has not ended, an `ESC` that is the last byte of a read) is after them in the stream and has not been given,
//! so `osc::Taps::pending` is the two, one after the other. They are sent to a window right after its picture: the window starts from nothing at a picture (`Sink::restore`: a parser and
//! `Taps` that are new), takes them as the server did, and is in the same place as the server when the next piece comes. That the guard holds an `ESC` back matters: in `ESC ] 8 ; ; link`
//! and the `ESC` that a read ends in, the link is not made until the `\` comes, and what a window needs is the whole of it, not the `ESC`.
//!
//! The places are those of the parser of the emulator (`vte` 0.15.0, `Parser::change_state`), written out here for the one question that is asked of them, where a sequence ends. The
//! test that keeps the two the same is `pane_tail_tests`, which holds `Taps::pending` to `osc::advance` itself.
//!
//! What it does not say: where the emulator holds bytes of its own that are not the start of a sequence or of a letter (the lines of a synchronized update: `osc::Taps::pending_for` keeps a copy
//! of them and sends them after the sequence that began the update, so that the window holds them undrawn as the pane does), and the first part of a letter that
//! is cut by the start of another (`F0 9F F0`, which is not text), which the parser keeps when a piece ends there. The painting of a console that a read ended in the middle of is kept by
//! `os_pty::advance` and not by the emulator: `Taps::pending` says all of it, from its `ESC [ H` on (`pane_tail_painting_tests`).

/// The byte that begins every sequence, and that takes the parser to its start from wherever it is.
const ESC: u8 = 0x1B;

/// The most that is kept of one sequence that has not ended, the most that the guard of `osc::guard` holds of a string (1 MiB, `HELD_MOST`): a longer one is let go of by the guard, and has
/// no pending bytes here, for a frame of megabytes is not worth the few bytes of an end that a window lacks. A window that is shown the pane in the middle of it is where it was before
/// there was a `Tail`.
const MOST_KEPT: usize = 1 << 20;

/// Where the parser is, as far as where a sequence ends is concerned (the states of the emulator's parser, with the ones that end alike as one).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum Place {
    /// Not in a sequence (a letter that is not whole is `Tail::owed`).
    #[default]
    Ground,
    /// After `ESC`.
    Escape,
    /// After `ESC` and a byte of `0x20..=0x2F` (`ESC ( B`).
    EscapeIntermediate,
    /// After `ESC [`.
    CsiEntry,
    /// In the numbers of a `CSI`.
    CsiParam,
    /// After a byte of `0x20..=0x2F` in a `CSI`.
    CsiIntermediate,
    /// In a `CSI` that is not one, which ends where one would.
    CsiIgnore,
    /// After `ESC P`.
    DcsEntry,
    /// In the numbers of a `DCS`.
    DcsParam,
    /// After a byte of `0x20..=0x2F` in a `DCS`.
    DcsIntermediate,
    /// In the data of a `DCS`, which only `CAN`, `SUB`, `ESC` and the C1 string terminator end.
    DcsPassthrough,
    /// In a `DCS` that is not one, which only `CAN`, `SUB` and `ESC` end.
    DcsIgnore,
    /// In an `OSC`, which `BEL`, `CAN`, `SUB` and `ESC` end.
    Osc,
    /// In a string of `SOS`, `PM` or `APC`, which only `CAN`, `SUB` and `ESC` end.
    Str,
}

/// The place that the parser comes to from `place` at `byte`, for a place that is not the ground: `Ground` where a sequence ends or is given up.
fn next(place: Place, byte: u8) -> Place {
    use Place::{CsiEntry, CsiIgnore, CsiIntermediate, CsiParam, DcsEntry, DcsIgnore, DcsIntermediate, DcsParam, DcsPassthrough, Escape, EscapeIntermediate, Ground, Osc, Str};
    // `CAN` and `SUB` give up a sequence and `ESC` begins another, wherever they come (`Parser::anywhere`); the places below that take no more of them leave the rest as it is.
    let anywhere = |stay: Place| match byte {
        0x18 | 0x1A => Ground,
        ESC => Escape,
        _ => stay,
    };
    match place {
        Ground => Ground,
        Escape => match byte {
            0x20..=0x2F => EscapeIntermediate,
            0x50 => DcsEntry,
            0x58 | 0x5E | 0x5F => Str,
            0x5B => CsiEntry,
            0x5D => Osc,
            0x30..=0x7E => Ground,
            _ => anywhere(Escape),
        },
        EscapeIntermediate => match byte {
            0x30..=0x7E => Ground,
            _ => anywhere(EscapeIntermediate),
        },
        CsiEntry => match byte {
            0x20..=0x2F => CsiIntermediate,
            0x30..=0x3F => CsiParam,
            0x40..=0x7E => Ground,
            _ => anywhere(CsiEntry),
        },
        CsiParam => match byte {
            0x20..=0x2F => CsiIntermediate,
            0x3C..=0x3F => CsiIgnore,
            0x40..=0x7E => Ground,
            _ => anywhere(CsiParam),
        },
        CsiIntermediate => match byte {
            0x30..=0x3F => CsiIgnore,
            0x40..=0x7E => Ground,
            _ => anywhere(CsiIntermediate),
        },
        CsiIgnore => match byte {
            0x40..=0x7E => Ground,
            _ => anywhere(CsiIgnore),
        },
        DcsEntry => match byte {
            0x20..=0x2F => DcsIntermediate,
            0x30..=0x3F => DcsParam,
            0x40..=0x7E => DcsPassthrough,
            _ => anywhere(DcsEntry),
        },
        DcsParam => match byte {
            0x20..=0x2F => DcsIntermediate,
            0x3C..=0x3F => DcsIgnore,
            0x40..=0x7E => DcsPassthrough,
            _ => anywhere(DcsParam),
        },
        DcsIntermediate => match byte {
            0x30..=0x3F => DcsIgnore,
            0x40..=0x7E => DcsPassthrough,
            _ => anywhere(DcsIntermediate),
        },
        DcsPassthrough => match byte {
            0x9C => Ground,
            _ => anywhere(DcsPassthrough),
        },
        DcsIgnore => anywhere(DcsIgnore),
        Osc => match byte {
            0x07 => Ground,
            _ => anywhere(Osc),
        },
        Str => anywhere(Str),
    }
}

/// Whether the parser does a control that it is given in `place` (the ones below `0x20`, but `CAN`, `SUB` and `ESC`) where it is, and goes on with the sequence: the places of the
/// escape sequences and of the control sequences do. In the strings the same bytes are data or are let go of.
fn done_at_once_in(place: Place) -> bool {
    matches!(place, Place::Escape | Place::EscapeIntermediate | Place::CsiEntry | Place::CsiParam | Place::CsiIntermediate | Place::CsiIgnore)
}

/// What the last piece that the terminal was given left unfinished: a letter that has some of its bytes to come, or a sequence that has not ended.
#[derive(Default)]
pub struct Tail {
    place: Place,
    /// How many bytes of a letter that has begun are still to come (only on the ground).
    owed: u8,
    /// The bytes of the letter or of the sequence that has begun and not ended, from its first.
    kept: Vec<u8>,
    /// The sequence that has begun is longer than `MOST_KEPT`: none of it is kept until it ends.
    long: bool,
}

impl Tail {
    /// Takes in a piece that the emulator was given.
    pub fn feed(&mut self, bytes: &[u8]) {
        // An `ESC` takes the parser to its `Escape` from wherever it is, and gives up a letter that was not whole, so nothing before the last one in `bytes` has a say in where the
        // parser is at the end of them.
        let mut rest = match bytes.iter().rposition(|&byte| byte == ESC) {
            Some(at) => {
                self.begin();
                &bytes[at + 1..]
            }
            None => bytes,
        };
        // Text on the ground: only the last three of its bytes can be the first part of a letter that the next piece finishes (a letter is four at the most, and what is before them has
        // ended or been given up by then), so the rest of it is not looked at.
        if self.place == Place::Ground && rest.len() > 3 {
            self.end();
            rest = &rest[rest.len() - 3..];
        }
        for &byte in rest {
            self.step(byte);
        }
    }

    /// The bytes that begin what the pieces so far left unfinished, none where they ended whole (`Taps::pending` adds what the guard holds back).
    pub fn pending(&self) -> Vec<u8> {
        if self.long { Vec::new() } else { self.kept.clone() }
    }

    fn step(&mut self, byte: u8) {
        if self.place == Place::Ground {
            self.on_ground(byte);
            return;
        }
        let before = self.place;
        match next(before, byte) {
            Place::Ground => self.end(),
            Place::Escape if byte == ESC => self.begin(),
            place => {
                self.place = place;
                // A control that comes in the middle of a sequence is done at once and is no part of it (`Parser::execute`): what it did is in the picture, and sent again it would be done twice.
                if !(done_at_once_in(before) && matches!(byte, 0x00..=0x17 | 0x19 | 0x1C..=0x1F)) {
                    self.keep(byte);
                }
            }
        }
    }

    fn on_ground(&mut self, byte: u8) {
        if self.owed > 0 {
            if (0x80..0xC0).contains(&byte) {
                self.kept.push(byte);
                self.owed -= 1;
                if self.owed == 0 {
                    self.end();
                }
                return;
            }
            // The letter is not finished by this byte: the parser draws the replacement character for what there was and takes the byte as the first of what follows.
            self.end();
        }
        match byte {
            ESC => self.begin(),
            0xC2..=0xDF => self.letter(byte, 1),
            0xE0..=0xEF => self.letter(byte, 2),
            0xF0..=0xF4 => self.letter(byte, 3),
            _ => {}
        }
    }

    fn letter(&mut self, byte: u8, owed: u8) {
        self.kept.push(byte);
        self.owed = owed;
    }

    /// An `ESC` begins a sequence, whatever there was.
    fn begin(&mut self) {
        self.end();
        self.place = Place::Escape;
        self.kept.push(ESC);
    }

    /// What there was has ended, whole or given up: nothing is kept.
    fn end(&mut self) {
        self.place = Place::Ground;
        self.owed = 0;
        self.long = false;
        if self.kept.capacity() > 4096 {
            self.kept = Vec::new();
        } else {
            self.kept.clear();
        }
    }

    fn keep(&mut self, byte: u8) {
        if self.long {
            return;
        }
        if self.kept.len() >= MOST_KEPT {
            self.long = true;
            self.kept = Vec::new();
        } else {
            self.kept.push(byte);
        }
    }
}
