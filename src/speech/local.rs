//! An optional recognizer that runs on this computer, offered only where it was measured to help.
//!
//! The system's own recognizer is the way to dictate, and nothing here replaces it or switches to this behind a person's back. This is a second way, for a person who chooses it where the evidence
//! says it is worth having (`catalogue`): a language that the system has no recognizer for on that computer without a network, or a gain that a paired run measured.
//!
//! The parts, each of which can be tested without the others:
//! - `catalogue`: where the engine is offered and on what evidence (the table of results, the kinds of computer, what the system has).
//! - `pins`: what it is made of: the program and the model, their sizes, digests and terms, and where the program is looked for.
//! - `verify`: a file against its pin (size, head, SHA-256), cheapest first, and stopped between pieces.
//! - `cancel`: the `stop` that every piece of background work is given.
//! - `disk`, `store`, `fetch`: the model on the disk. How much room there is, where it lives and what stands there (`Standing`), and how it comes: only on a person's press, to a part file
//!   that is resumed and not restarted, checked whole before it is put in its place by one rename, never retried by itself, and removed by name without touching another file.
//! - `audio`, `engine`, `ear`: the sound and the program. 16 kHz mono samples cut at the pauses of speech; the engine as a program that is run once for each piece and ended when it is stopped;
//!   and the `Ear` that reads a source on a thread of its own, says the words as the pieces are answered, and ends all of it on `cancel`.
//! - `ready`, `says`: what stands between a person and a recognizer that works (a step at a time, in the order they are done), and the words for each, with what to do about it.
//! - `stream`, `live`: what a dictation takes of all this. The microphone's sound on its way to the ear (converted to 16 kHz as it comes, all of it handed over before its end is told); whether a talk can
//!   begin (`live::access`, which says what stands in the way and never puts the system's recognizer in its place); and the ear that a press of the key opens, where a stop has the last piece answered
//!   before the words are said, a cancel ends the program that is running, and an ear that is let go of closes the microphone.
//!
//! What the app carries: no model and no engine code. The model is fetched on a person's press and kept in a folder of Cursio's own; the program is a small file beside Cursio's, staged by the
//! person who builds the package (`pins`, the top of the file). A headless build and a baseline install have neither.
//!
//! What the package of a computer needs (the hand-over to whoever builds it, and what `ready` checks for): the program `speech/<file>` beside Cursio's own, built from the commit that `pins::RUNTIME`
//! names and written down in `pins::program`; the licence texts of the engine and of what it is built with, which `NOTICES.md` names; and for a source of sound, a `Pcm` that gives 16 kHz mono 16-bit
//! samples (`ear`). None of these is in the build until the person who stages them has made and measured them.

// Until the port of Windows takes the engine in (`speech/windows`, the conversation's `Senses`), only the offer, the settings and the tests read most of this.
#![cfg_attr(not(test), expect(dead_code, reason = "the engine is taken in by the port of Windows when its capture and its proof are in; until then the settings and the tests read most of this"))]

pub mod audio;
pub mod bundle_health;
pub mod cancel;
pub mod catalogue;
pub mod cli_health;
pub mod disk;
pub mod ear;
pub mod engine;
pub mod fetch;
pub mod live;
pub mod pins;
pub mod ready;
pub mod says;
pub mod store;
pub(crate) mod session;
pub mod stream;
pub mod verify;

/// Where this meets what a PC decides for speech (`speech::windows::decide`): the one place that adds this recognizer to the facts of a PC, and says what a person who chose it is told.
#[cfg(any(windows, test))]
pub mod seam;

/// A made-up model, a road that serves it and the ways such a road fails, for the tests of this module and of the settings that draw it.
#[cfg(test)]
pub(crate) mod fake_tests;

/// The whole road, end to end, over those stand-ins (and over the real engine where a tester names its files).
#[cfg(test)]
mod flow_tests;
