//! Reading one saved reply of an agent aloud, from the paragraph the person chose to the end of that reply, in the voice this computer has installed.
//!
//! What it is, and what it is not:
//!
//! - It begins by the person's own ask (`Read from here` in the menu over a selection of what the agent said) and is tied to that one reply of that one Thread. It reads
//!   nothing else: when the reply is over, so is the reading, and no reply that comes later is taken up.
//! - It says the words of the reply with the system's own voices (`output`). It never opens a microphone, never asks an agent or a model for a turn, a prompt or a summary,
//!   never fetches a voice or sends text to a service, and a voice that is not installed is not downloaded for the person.
//! - What is no words stays on the screen and is not read: a block of code, a table, the output of a program, what a shut fold or a tag of thought hides, the marks of
//!   Markdown and the addresses of links. A short word of code in a sentence (`main`) is read with the sentence, and a list is read in the order of its items (`passage`).
//! - It is a pause and a stop, and a continue that says again only the sentence that was cut, never the reply from its start (`reading`).
//! - One voice at a time for the whole process: a new reading takes the place of the one that is going, and a spoken conversation that is on is never talked over
//!   (`floor`). A reading ends with what it was started from: the Thread, its pane or window, the session of its agent, the reply itself.
//!
//! The words that are read are plain data (`passage`) and the order of a reading is a state machine that is given a voice (`reading`), so that all of it runs
//! with no window, no clock and no sound, and a platform that has another voice plugs it in at one place (`output`).

pub(crate) mod passage;
pub(crate) mod floor;
pub(crate) mod output;
pub(crate) mod reading;

#[cfg(test)]
pub(crate) mod fake;
