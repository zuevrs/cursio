//! A spoken conversation with one agent in one Thread: the person talks, the Thread takes the words as a message, the agent answers, and the last
//! reply of the turn is read aloud. Ordinary dictation (`voice`, `dictation`) is another thing and is left as it is.
//!
//! What it is:
//!
//! - It begins by the person's own ask (`Turns::start`), tied to one Thread, one computer, one agent, one account and one session of it
//!   (`Binding`). Nothing that happens to the window moves it: another Thread in front, another agent, a new login or a restart pauses it, and
//!   its words and its recording are never carried to another agent.
//! - By default the person holds a key to talk and the words go when it is let go (push to talk). Hands-free is for those who switched it on:
//!   the microphone opens by itself between replies, the end of a phrase shows a grace period that can be cancelled, and speech that goes on
//!   cancels it. The period is counted from the last words, with the quiet that ended the phrase inside it, so no second wait follows that quiet.
//! - Only the recognizer's last words of a talk, if there are any, ever go. A partial result, a fragment that the recognizer did not finish, an
//!   empty final and a repeated final do not. The send words of ordinary dictation have no meaning here.
//! - What the person types and pastes while a conversation is on can be one message with what they say (`Message`): they take it into their hands
//!   (`Input::Edit`), nothing goes until they send it, and what they say goes into it only in its last form.
//! - The words are handed to the Thread as a message of the person by a way of their own, apart from the composer: the draft, its files, the
//!   selection and the queue are never touched, the Thread's own checks and permission paths decide, and a message that may or may not have gone
//!   is never sent again by itself: it is kept for the person to send again or let go.
//! - While the agent is at work the person can go on talking: what is said is kept, never lost and never joined to the turn by itself. Where the
//!   session of the Thread says it takes a message behind the turn or into it, the person is offered that, and only a press of theirs does it
//!   (`Delivery`, `Input::Queue`, `Input::Steer`); where it says nothing the words stay for the person to send when the turn is over.
//! - Of the agent's turn only its last visible reply is read (`reply`, `clean`): no thought, no call of a tool, no log, no code, nothing told
//!   twice, nothing told again from the history. A question of the agent that waits on the screen is never answered by voice.
//! - Where the agent's words come as a stream, the first whole phrase of them is said before the turn is over (`Seen::Early`), once the stream has gone far enough for it to stand: a message that is
//!   long enough, in several pieces, with no thought, no open call and no question behind it. The rest is said once, in its order, when the turn is over, and the phrase is not said again. What the
//!   agent does after it (a tool, a thought, a question, another message) takes it back and the voice stops; a stop or a failure of the turn, or the person's own stop, says nothing more. Words that
//!   come whole in one piece, as Codex tells a message, and an answer that is short are read in full when the turn is over: nothing says that such words are the last.
//! - One thing speaks or listens at a time: the microphone is shut while a reply is said and for a moment after, and what it hears after that
//!   is looked at for the voice's own words. Stopping the voice stops the voice and nothing else; the agent is stopped from the Thread.
//! - The one exception is a wish of the person's (`Config::interrupt_by_voice`, `barge`), off where they set nothing and no way was tried on real equipment.
//!   In hands-free, on a sound path that keeps the voice out of the microphone and that was tried on real equipment, the microphone is open
//!   for its level alone while a reply is said, the system's own sign of an open microphone shows it, nothing it hears then is kept, recognized or sent until a person is
//!   heard, and it is shut again at once when it hears the voice instead. Where that is not so, a key or the button cuts the voice short, as always, and the strip says
//!   what is missing.
//!
//! How a window uses it is written at `Turns` (`driver`). The order of it, which can be run with no devices and no clock, is `Machine`. The voice
//! that reads is the Mac's own or the one that Windows has (`speak`), the microphone is the one that dictation has on a Mac and the port of Windows
//! on a PC (`mic`), and what the system says it can and cannot do with the person's voice is `limits`.

mod barge;
mod clean;
mod driver;
#[cfg(target_os = "macos")]
mod loopback;
#[cfg(target_os = "macos")]
mod pcm_out;
#[cfg(windows)]
#[path = "turns/pcm_out/windows.rs"]
mod pcm_out;
#[cfg(target_os = "macos")]
pub(crate) mod realtime;
mod echo;
mod evidence;
mod ids;
mod limits;
mod machine;
pub(crate) use machine::suggest_step;
mod message;
mod mic;
mod news;
mod onset;
mod pace;
mod ports;
mod press;
pub(crate) mod control;
mod reply;
mod route;
mod speak;
#[cfg(target_os = "macos")]
pub(crate) use speak::{piper_model, piper_program, sample_rate};
mod state;
mod thread;

pub use barge::{CutIn, Limit, PROVEN, Platform, Processing, Proven, Route, Sound, Way, decide};
pub use clean::{LeftOut, Speakable, speakable};
pub use driver::{Refused, Submission, Turns};
pub use ids::{Agent, Binding, Call, CaptureId, SpeechId, TurnId};
pub use limits::{Fix, Lack, Limits, Place, Ready, Reading, local_lack, reading, recognition};
#[cfg(test)]
pub use limits::{chosen_lack, local_reading};
#[cfg(any(windows, test))]
pub use limits::{lack_of, ready_from};
#[cfg(target_os = "macos")]
pub use limits::{mac_says, ready_on_a_mac};
pub use machine::{Effect, Input, Machine};
pub use mic::SenseMic;
pub use news::announcement;
#[cfg(any(windows, test))]
pub use mic::WindowsInput;
pub use onset::Tuning;
pub use ports::{MicEvent, Microphone, Mute, Overhear, Routes, Speaker};
pub use press::Press;
#[cfg(target_os = "macos")]
pub(crate) use press::exact_order;
pub use reply::{Lost, ReplyTap, Seen};
pub use route::{NoRoutes, SystemRoutes};
pub use state::{
    AtWork, Config, Delivery, End, Facts, How, Kept, KeptWays, KeptWhy, Last, Look, Mode, NoVoice, Notice, Pause, Phase, Refusal, Snapshot, Spoke, Submitted, Timing,
};
pub use thread::{is_command_like, listen_verdict, offered, verdict, verdict_by};

// What the cleaning of a reply and the Mac's voice do that knows nothing of a conversation, for what else reads a reply aloud (`voice::reader`).
pub(crate) use clean::{closes_fence, is_log_line, is_rule, is_table_row, opens_fence, plain, strip_bullet, with_stop};
pub(crate) use speak::{Grade, Pace, Prefs, Voice, language_of, listed as installed_voices, preferences, set_preferences, system as system_voice};
// What reads the levels of a microphone that is open for a talk, for the port of Windows, which waits for the end of a word as the Mac's adapter does (`speech::windows`).
pub(crate) use onset::Talking;
// The Windows voice over a stand-in for SAPI, for the tests of a window that reads aloud with it.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use speak::WindowsStandIn;

#[cfg(test)]
pub(crate) mod tests;
