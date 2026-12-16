//! A spoken conversation with one agent in one Thread: the person talks, the Thread takes the words as a message, the agent answers, and the last
//! reply of the turn is read aloud. Ordinary dictation (`voice`, `dictation`) is another thing and is left as it is.
//!
//! What it is:
//!
//! - It begins by the person's own ask (`Turns::start`), tied to one Thread, one computer, one agent, one account and one session of it
//!   (`Binding`). Nothing that happens to the window moves it: another Thread in front, another agent, a new login or a restart pauses it, and
//!   its words and its recording are never carried to another agent.
//! - By default the person holds a key to talk and the words go when it is let go (push to talk). Hands-free is for those who switched it on:
//!   the microphone opens by itself between replies, the end of a phrase starts a visible grace period that can be cancelled, and speech that goes
//!   on cancels it.
//! - Only the recognizer's last words of a talk, if there are any, ever go. A partial result, a fragment that the recognizer did not finish, an
//!   empty final and a repeated final do not. The send words of ordinary dictation have no meaning here.
//! - The words are handed to the Thread as a message of the person by a way of their own, apart from the composer: the draft, its files, the
//!   selection and the queue are never touched, the Thread's own checks and permission paths decide, and a message that may or may not have gone
//!   is never sent again by itself: it is kept for the person to send again or let go.
//! - Of the agent's turn only its last visible reply is read (`reply`, `clean`): no thought, no call of a tool, no log, no code, nothing told
//!   twice, nothing told again from the history. A question of the agent that waits on the screen is never answered by voice.
//! - One thing speaks or listens at a time: the microphone is shut while a reply is said and for a moment after, and what it hears after that
//!   is looked at for the voice's own words. Stopping the voice stops the voice and nothing else; the agent is stopped from the Thread.
//!
//! How a window uses it is written at `Turns` (`driver`). The order of it, which can be run with no devices and no clock, is `Machine`. The voice
//! that reads is `voice::speak`, the microphone is the one that dictation has (`mic`).

mod clean;
mod driver;
mod echo;
mod ids;
mod machine;
mod mic;
mod ports;
mod reply;
mod state;
mod thread;

pub use clean::{LeftOut, Speakable, speakable};
pub use driver::{Refused, Submission, Turns};
pub use ids::{Agent, Binding, Call, CaptureId, SpeechId, TurnId};
pub use machine::{Effect, Input, Machine};
pub use mic::SenseMic;
pub use ports::{MicEvent, Microphone, Mute, Speaker};
pub use reply::{Lost, ReplyTap, Seen};
pub use state::{
    Config, End, Facts, How, Kept, KeptWhy, Look, Mode, NoVoice, Notice, Pause, Phase, Refusal, Snapshot, Spoke, Submitted, Timing,
};
pub use thread::{is_command_like, verdict};

/// What reads a reply aloud in this build: the Mac's own voices where there are some, and nothing where there are not.
fn voice_out() -> Box<dyn Speaker> {
    Box::new(Mute)
}

#[cfg(test)]
pub(crate) mod tests;
