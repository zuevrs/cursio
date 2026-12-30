//! What a spoken conversation (`voice::turns`) tells the Thread that it is tied to: the model of its strip (`Model`), what a person asks of it (`CallPanelEvent`) and the words of both. The
//! strip is drawn by the Thread (`chat_ui/call_strip.rs`) over its field, and the conversation is the window's (`shell/call.rs`).
//!
//! This decides nothing about the conversation and sends nothing: the window gives the Thread a `Model` at every change and takes its `CallPanelEvent`s back, which is the whole of the way between
//! them. The strip uses `stage_word` for its heading and the window uses `unavailable_words` when a call cannot begin.

use crate::config::SpeechRate;
use crate::voice::call::Unavailable;
use crate::voice::turns::{Lack, Mode, Phase, Place as Where, Snapshot};

/// What a person asks of the strip. The window does what each means; a press never does it there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallPanelEvent {
    /// The main button was pressed (push to talk: the key goes down) and let go (the key goes up).
    TalkDown,
    TalkUp,
    /// The main button of a hands-free conversation: begin to listen, or stop.
    Listen,
    StopListening,
    /// Drop the phrase that is about to go.
    CancelPhrase,
    /// Stop the voice, and nothing else.
    StopSpeaking,
    /// Stop the agent's work: the Thread's own Stop, which the voice's Stop is not.
    StopTask,
    HandsFree(bool),
    Resume,
    /// The words that were kept: say them again as a message of their own, or let them go.
    Resend,
    Discard,
    /// End the conversation. The microphone is let go of before anything else is done.
    End,
    /// The strip is put away (the conversation is over).
    Close,
    /// First use: the explanation was read and the conversation may begin; or it was not wanted.
    Begin,
    NotNow,
    /// The conversation stands still, with nothing heard or sent, until it is resumed: the agent's work goes on, and a reply that comes is read when the conversation goes on.
    Pause,
    /// Show where the system lets the microphone and the speech recognition be allowed (macOS' System Settings, the Settings of Windows), for a conversation that was not allowed to listen
    /// or that lacks what it needs to.
    OpenAccess,
    /// The words that were kept because the agent is at work: hand them over to wait behind its turn, or into it. Offered only where the session of the Thread says it takes them there.
    Queue,
    Steer,
    /// The phrase that is being said, that waits to go, or that did not go, is taken into the person's hands as a message that nothing but they send (`Phase::Editing`); and the press that sends it.
    Edit,
    Send,
    /// The message as its field holds it now: its words, where the caret stands in them (UTF-8 bytes), and whether an input method has letters marked in them.
    Edited { text: String, caret: usize, composing: bool },
    /// Show Cursio's own settings of the voice (the language, and staying on this computer), for a conversation that lacks a language or has to be let leave this computer.
    OpenOwnSettings,
    /// The person's informed yes to hearing through the online dictation of Windows, asked for in words (`Fix::Consent`). It is given for this run of the window and written nowhere.
    AllowOnline,
    /// A choice of the gear, made while the conversation goes (`Gear`).
    Choose(CallChoice),
    /// Under what a conversation lacks before it begins: the system is read once more, in the same Thread, and the conversation begins if it can now. Nothing reads it for the person meanwhile.
    Retry,
    #[cfg(any(target_os = "macos", windows))]
    Direct,
    #[cfg(any(target_os = "macos", windows))]
    DirectWithHistory,
    #[cfg(any(target_os = "macos", windows))]
    DirectWindow,
    #[cfg(any(target_os = "macos", windows))]
    DirectMute { call: u64, muted: bool },
    #[cfg(any(target_os = "macos", windows))]
    DirectTask,
}

/// What the gear of the strip lets a person do with a conversation that is going, besides the ways that the strip has: the language and the voice are the settings' own and are written where the
/// settings write them, so that a choice made here is the one that the Settings show, and the conversation goes on in the same Thread with the same words in its field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallChoice {
    /// The language that the next words are listened in: a value of the language list of the dictation settings (`auto`, empty for the system's, or a code).
    Language(String),
    /// Read installed voices and the configured local model again.
    RefreshVoices,
    /// The voice that reads the next reply: the id of an installed voice, or empty for the system's own.
    Voice(String),
    /// How fast the next reply is read.
    Speed(SpeechRate),
    /// Say one sentence with the voice and the speed that are chosen, with the microphone shut, and send nothing (`Turns::sample`).
    Hear,
    /// Show where the system lets the microphone that is listened to be chosen.
    SoundSettings,
    Input { from: crate::speech::providers::Provider, to: crate::speech::providers::Provider },
}

/// An active call service can be left, but only Settings can opt into it.
/// NUL cannot be part of an installed voice ID.
pub(crate) const NEXT_CALL_VOICE: &str = "\0\0\0\0";
pub(crate) const SERVICE_VOICE: &str = "\0\0\0";

/// What the gear of the strip is drawn from: what is chosen now, and the lists that the choices are made from, as the settings list them. The window gives it to the Thread with the model of the
/// strip, and only while a conversation that has begun goes on; the Thread decides nothing of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Gear {
    /// The language that the next words are listened in, as the settings keep it, and the choices: each is the words it is shown by and the value that is written.
    pub language: String,
    pub languages: Vec<(String, String)>,
    /// The voice that reads the next reply, empty where the system's own does, and the choices: the voices that are installed, with the system's own first.
    pub voice: String,
    pub voices: Vec<(String, String)>,
    pub speed: SpeechRate,
    /// The voice can be heard now: nothing that the person says or puts together is in the way (`Turns::can_sample`).
    pub can_hear: bool,
}

/// What the strip draws a conversation from.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub agent: String,
    pub thread: String,
    /// The computer the agent runs on, empty for this computer.
    pub computer: String,
    /// How the key that talks is written, for the hint: empty where no key of the system reaches a conversation (a PC holds none, `hotkey::holds_the_talk_key`) or the setting is not a key.
    pub key: String,
    /// The key is pressed to begin and pressed to end, and not held: the person set it to toggle, or the system cannot tell when it comes up (Windows' keys). The button of the strip is held either way.
    pub toggles: bool,
    pub what: What,
    /// How long the conversation has gone, in whole seconds, from its beginning: none before it has begun. It stops where the conversation is over.
    pub elapsed: Option<std::time::Duration>,
}

impl Model {
    /// Whether the conversation stands still until the person goes on (`Phase::Paused`, whatever the reason): its tab says so while its Thread is out of sight (`workspace/tab_call.rs`).
    pub fn is_paused(&self) -> bool {
        matches!(&self.what, What::Call { snapshot } if matches!(snapshot.phase, Phase::Paused(_)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// Before a conversation: what is said before the microphone is asked for (the first one ever), and how the conversation will be held (`hands_free`). Where the system is read before the
    /// conversation begins (`Place::Checking` while it is, and the exact `lack` where something is missing), this is also what says so.
    Intro { place: Where, input: Option<String>, language: String, hands_free: bool, lack: Option<Lack> },
    /// A conversation that is going.
    Call { snapshot: Box<Snapshot> },
    #[cfg(any(target_os = "macos", windows))]
    Direct { scoped: bool, call: u64, mic: crate::codex_bridge::subscription::Mic, stage: crate::codex_bridge::subscription::Stage, history: bool, window: bool },
}

// ---- the words of the strip ---------------------------------------------------------------------------------------------------

/// The one word that says where the conversation stands, in the head.
pub fn stage_word(snapshot: &Snapshot) -> &'static str {
    if snapshot.muted && !matches!(snapshot.phase, Phase::Ended(_)) {
        return tr!("Mic off");
    }
    match snapshot.phase {
        Phase::Idle if snapshot.mode == Mode::HandsFree && snapshot.armed => tr!("Listening soon"),
        // The clock beside the head runs from the beginning of the conversation, whatever the microphone does, and "Ready" beside a running clock reads as an open microphone. A conversation that
        // listens to nothing says so, and one that is talked to by holding says that it waits for the hold.
        Phase::Idle if snapshot.mode == Mode::HandsFree => tr!("Not listening"),
        Phase::Idle => tr!("Hold to talk"),
        Phase::Listening => tr!("Listening"),
        Phase::Finalizing => tr!("Finishing"),
        Phase::Pending => tr!("Sending soon"),
        Phase::Sending => tr!("Sending"),
        Phase::Waiting => tr!("Working"),
        Phase::Speaking => tr!("Speaking"),
        Phase::Editing => tr!("Editing"),
        Phase::Paused(_) => tr!("Paused"),
        Phase::Ended(_) => tr!("Ended"),
    }
}

/// Why a conversation could not be begun, in the words of the window. `agent` names the agent that was asked for, where one was.
pub fn unavailable_words(why: &Unavailable, agent: &str) -> String {
    match why {
        Unavailable::NotAThread => tr!("A voice call is held in a Thread").to_string(),
        Unavailable::NoAgent => tr!("This Thread has no agent yet").to_string(),
        Unavailable::OtherAgent(name) if name.trim().is_empty() => tr!("A voice call is not available for this agent yet").to_string(),
        Unavailable::OtherAgent(name) => tr_f!("A voice call is not available for {agent} yet", agent = name),
        Unavailable::NotThisSystem => tr!("A voice call is only on a Mac or a Windows PC").to_string(),
        Unavailable::Off => tr!("Voice is off in Settings").to_string(),
        Unavailable::Taken if agent.trim().is_empty() => tr!("Dictation has the microphone").to_string(),
        Unavailable::Taken => tr_f!("A voice call with {agent} is going on. End it first", agent = agent),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_that_has_neither_device_of_a_conversation_is_told_so_in_words_that_name_both_that_have_them() {
        let said = unavailable_words(&Unavailable::NotThisSystem, "");
        assert!(said.contains("Mac") && said.contains("Windows"), "{said}");
    }
}
