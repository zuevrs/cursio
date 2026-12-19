//! The tests of the conversation, with stand-ins for every device: the order of a talk (`machine`), what each agent says back that is read aloud
//! (`reply`), and the two together (`driver`). The stand-ins (`fixtures`) are for whatever tests the conversation where it is taken up. The microphone is not opened while the voice can be
//! heard (`playback`), and the Windows input and voice are tried with the conversation, end to end and over stand-ins for the PC (`windows_talk`, and `windows_limits` for what is said before
//! anyone speaks). That what a Thread reads of a PC is what its microphone then gets is `windows_seam`, and what a person who chose the recognizer on this computer is told is `local_choice`.

mod acoustic;
mod adapters;
mod barge;
mod boundaries;
mod cut_in;
mod cut_over;
mod driver;
mod editing;
mod evidence;
pub(crate) mod fixtures;
mod hands_free_call;
mod interplay;
mod follow_up;
mod news;
mod local_choice;
mod machine;
mod overhear;
mod playback;
mod reply;
mod sample;
mod sample_interrupted;
mod speech_kinds;
mod windows_limits;
mod windows_seam;
#[cfg(feature = "offscreen")]
mod windows_talk;
