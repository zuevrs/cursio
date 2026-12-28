//! What a spoken conversation (`voice::turns`) tells the Thread that it is tied to: the model of its strip (`Model`), what a person asks of it (`CallPanelEvent`) and the words of both. The
//! strip is drawn by the Thread (`chat_ui/call_strip.rs`) over its field, and the conversation is the window's (`shell/call.rs`).
//!
//! This decides nothing about the conversation and sends nothing: the window gives the Thread a `Model` at every change and takes its `CallPanelEvent`s back, which is the whole of the way between
//! them. What it shows of the conversation is plain functions with tests (`voice::call`: the main button, the words of a notice, of a pause and of a hint); every word of it is the window's.

use crate::config::SpeechRate;
use crate::os_words::by_system;
use crate::voice::call::{Main, Unavailable};
use crate::voice::turns::{CutIn, End, How, Lack, Limit, Mode, NoVoice, Notice, Pause, Phase, Place as Where, Platform, Refusal, Snapshot};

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
    #[cfg(target_os = "macos")]
    Direct,
    #[cfg(target_os = "macos")]
    DirectWithHistory,
    #[cfg(target_os = "macos")]
    DirectWindow,
    #[cfg(target_os = "macos")]
    DirectMute { call: u64, muted: bool },
    #[cfg(target_os = "macos")]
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
    #[cfg(target_os = "macos")]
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

/// The words of the main button.
pub fn main_words(main: Main, mode: Mode) -> &'static str {
    match main {
        Main::HoldToTalk => tr!("Hold to talk"),
        Main::Listen => tr!("Start listening"),
        Main::StopListening if mode == Mode::HandsFree => tr!("Stop listening"),
        Main::StopListening => tr!("Stop"),
        Main::CancelPhrase => tr!("Cancel"),
        Main::StopSpeaking => tr!("Stop speaking"),
        Main::Wait => tr!("Wait"),
        Main::Resume => tr!("Resume"),
        Main::Close => tr!("Close"),
    }
}

pub fn refusal_words(refusal: &Refusal, agent: &str) -> String {
    match refusal {
        Refusal::Empty => tr!("Nothing was heard").to_string(),
        Refusal::Target => tr!("This is not the Thread the call is with").to_string(),
        Refusal::NoText => tr!("This Thread takes no typed words").to_string(),
        Refusal::LinkDown => tr!("The connection is down").to_string(),
        Refusal::NotReady => tr_f!("{agent} is not ready", agent = agent),
        Refusal::Busy => tr_f!("{agent} is at work", agent = agent),
        Refusal::QueueWaits => tr!("Messages are waiting in the Thread").to_string(),
        Refusal::AskWaits => tr_f!("{agent} is waiting for your answer on the screen", agent = agent),
        Refusal::Budget => tr!("The spending limit of this task is reached").to_string(),
        Refusal::FirstChoice => tr!("The Thread needs a choice first: where its work goes").to_string(),
        Refusal::Command => tr!("That would run a command, so it was not sent").to_string(),
        Refusal::Declined(why) => why.clone(),
    }
}

/// Why a message that is put together cannot go now, said before anything was tried: the words of a refusal that was already given (`refusal_words`) say it was not sent.
pub fn blocked_words(refusal: &Refusal, agent: &str) -> String {
    match refusal {
        Refusal::Command => tr!("That would run a command, so it cannot be sent").to_string(),
        other => refusal_words(other, agent),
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

/// What a notice of the conversation says, in the words of the window.
pub fn notice_words(notice: &Notice, agent: &str) -> String {
    match notice {
        Notice::AccessAsked => tr!("macOS is asking to allow the microphone. Hold the key again after you answer").to_string(),
        Notice::AccessGiven => tr!("Allowed. Hold the key and speak").to_string(),
        // Sound came in and no words were made of it: not the same as no sound at all (`NoSound`, `Faint`), which has its own words and the way to the microphone's settings.
        Notice::HeardNothing => tr!("Speech not recognized").to_string(),
        Notice::NoSound => tr!("No sound from the microphone").to_string(),
        Notice::Faint => tr!("The sound is too faint to recognize").to_string(),
        Notice::TooShort => tr!("Hold a little longer and speak").to_string(),
        Notice::DidNotFinish => tr!("The recognizer did not finish, so nothing was sent").to_string(),
        Notice::Silence => tr!("Nothing was said, so listening stopped").to_string(),
        Notice::Failed(why) if why.trim().is_empty() => tr!("Listening failed").to_string(),
        Notice::Failed(why) => tr_f!("Listening failed: {why}", why = why),
        Notice::NotSent(refusal) => tr_f!("Not sent: {why}", why = refusal_words(refusal, agent)),
        Notice::Uncertain => tr!("It may or may not have reached the agent").to_string(),
        Notice::Echo => tr!("That was the voice itself, so it was dropped").to_string(),
        Notice::NothingToSay => tr!("The reply is code or a log, so it is only on the screen").to_string(),
        Notice::CutShort => tr!("Only the start of the reply is read; the rest is on the screen").to_string(),
        Notice::NoVoice(NoVoice::Language(language)) => tr_f!("No voice for {language} is installed, so the reply is only on the screen", language = language),
        Notice::NoVoice(NoVoice::Unavailable) => by_system(|| tr!("This Mac has no voice to read with, so the reply is only on the screen").to_string(), || tr!("This PC has no voice to read with, so the reply is only on the screen").to_string()),
        Notice::NoVoice(NoVoice::Failed(why)) => tr_f!("The voice failed: {why}", why = why),
        Notice::NoReply(How::Stopped) => tr_f!("{agent} was stopped, so there is no reply to read", agent = agent),
        Notice::NoReply(How::Failed) => tr_f!("{agent} failed, so there is no reply to read", agent = agent),
        Notice::NoReply(How::Empty) => tr_f!("{agent} had nothing to say", agent = agent),
        Notice::MicTaken => tr!("Dictation has the microphone; finish it first").to_string(),
        Notice::FocusLost => tr!("This Thread left the front, so what was said was dropped").to_string(),
        Notice::HandsFreeOff => tr!("Hands-free is off").to_string(),
        Notice::Cannot(refusal) => refusal_words(refusal, agent),
        Notice::SampleWaits => tr!("The voice can be heard when you have finished talking").to_string(),
    }
}

/// The line under the buttons: what holds now, and what is left to do. `toggles`: the key is pressed to begin and pressed to end (`Model::toggles`), the button is held either way.
pub fn hint_words(snapshot: &Snapshot, agent: &str, key: &str, toggles: bool) -> String {
    if snapshot.ask_waits && !matches!(snapshot.phase, Phase::Ended(_)) {
        return tr_f!("{agent} needs your approval on the screen. What you say does not answer it", agent = agent);
    }
    match snapshot.phase {
        Phase::Idle if snapshot.mode == Mode::HandsFree && snapshot.armed => tr!("Hands-free listens after each reply and sends after a short pause").to_string(),
        Phase::Idle if snapshot.mode == Mode::HandsFree => tr!("Press Start listening and speak. It sends after a short pause").to_string(),
        Phase::Idle if key.is_empty() => tr!("Hold the button and speak. Let go to send").to_string(),
        Phase::Idle if toggles => tr_f!("Press {key} to talk and press it again to send, or hold the button and speak. Let go to send", key = key),
        Phase::Idle => tr_f!("Hold {key} or the button and speak. Let go to send", key = key),
        Phase::Listening if snapshot.mode == Mode::HandsFree => tr!("Say it, and pause to send").to_string(),
        Phase::Listening if toggles && !key.is_empty() => tr_f!("Press {key} again or let go of the button to send", key = key),
        Phase::Listening => tr!("Let go to send").to_string(),
        Phase::Finalizing => tr!("Getting the last words").to_string(),
        Phase::Pending => match snapshot.grace_left {
            Some(left) if key.is_empty() => tr_f!("Sends in {time}. Cancel to drop it, or keep talking", time = crate::elapsed::span(left.as_secs() + 1)),
            Some(left) => tr_f!("Sends in {time}. Press {key} or Cancel to drop it, or keep talking", time = crate::elapsed::span(left.as_secs() + 1), key = key),
            None => tr!("Cancel to drop it, or keep talking").to_string(),
        },
        Phase::Sending => tr!("Handing the words to the Thread").to_string(),
        Phase::Waiting => tr_f!("Waiting for {agent}. Stopping the voice never stops the task", agent = agent),
        Phase::Speaking => tr!("Stopping the voice does not stop the agent's work").to_string(),
        Phase::Editing if snapshot.listening => tr!("Say it, and it goes into the message").to_string(),
        Phase::Editing => tr!("Nothing goes until you send it").to_string(),
        Phase::Paused(why) => pause_words(why, agent),
        Phase::Ended(End::Person) => tr!("The call ended. The words stay in the Thread").to_string(),
        Phase::Ended(End::ThreadClosed) => tr!("The Thread was closed, so the call ended").to_string(),
        Phase::Ended(End::Quit) => tr!("The call ended").to_string(),
    }
}

/// What is said of cutting a reply short by speaking over it, once the person has asked for it: that the microphone listens while the reply is read, or exactly why it does not. Nothing
/// when they did not ask, which is the usual. The button that stops the voice is always the way, and the words say so.
pub fn cut_in_words(cut_in: &CutIn) -> Option<String> {
    let words = match cut_in {
        CutIn::Off => return None,
        CutIn::On(_) => tr!("The microphone listens while the reply is read. Speak to cut in"),
        CutIn::Held(Limit::NotAsked) => return None,
        CutIn::Held(Limit::NoPath(Platform::Windows)) => tr!("Cutting in by voice is not built for Windows yet. Use the Stop speaking button"),
        CutIn::Held(Limit::NoPath(_)) => tr!("Cutting in by voice is not available here. Use the Stop speaking button"),
        CutIn::Held(Limit::NotHandsFree) => tr!("Cutting in by voice needs hands-free. Use the Stop speaking button"),
        CutIn::Held(Limit::NoWatch) => tr!("This microphone cannot be listened to while the reply is read. Use the Stop speaking button"),
        CutIn::Held(Limit::Speakers) => tr!("Cutting in by voice is off on loudspeakers, which the microphone would hear. Use headphones or the Stop speaking button"),
        CutIn::Held(Limit::UnknownRoute) => tr!("Cutting in by voice is off: it is not known where the sound goes. Use the Stop speaking button"),
        CutIn::Held(Limit::OtherRoute) => tr!("Cutting in by voice is off on this output. Use the Stop speaking button"),
        CutIn::Held(Limit::NotProven(_)) => tr!("Cutting in by voice is off until it is checked on this setup. Use the Stop speaking button"),
        CutIn::Held(Limit::Leaks) => tr!("Cutting in by voice was shut because the microphone cannot tell the voice from other sounds. Use the Stop speaking button"),
        CutIn::Held(Limit::Mic(_)) => tr!("Cutting in by voice was shut because the microphone cannot be listened to. Use the Stop speaking button"),
        CutIn::Held(Limit::Mistook) => tr!("Cutting in by voice was shut because a sound was taken for you. Use the Stop speaking button"),
    };
    Some(words.to_string())
}

/// Why the conversation stands still, and what to do.
pub fn pause_words(why: Pause, agent: &str) -> String {
    match why {
        Pause::Person => tr!("Paused. Nothing is heard or sent").to_string(),
        Pause::Inactive => tr!("Paused while this Thread is not in front").to_string(),
        Pause::Sleep => by_system(|| tr!("Paused while the Mac was asleep").to_string(), || tr!("Paused while the PC was asleep").to_string()),
        Pause::Target => tr_f!("The Thread or {agent} is not what this began with. End it and begin another", agent = agent),
        Pause::Link => tr_f!("{agent} cannot be reached just now", agent = agent),
        Pause::Permission => by_system(|| tr!("Cursio may not listen. Allow it in System Settings, Privacy and Security").to_string(), || tr!("Cursio may not listen. Allow it in Settings, Privacy & security, Microphone").to_string()),
        Pause::Uncertain => tr!("The words may or may not have gone. Send them again or discard them").to_string(),
        Pause::ReplyLost => tr!("The reply can no longer be told from the rest of the Thread. It is on the screen").to_string(),
        Pause::Device => tr!("The microphone is gone or cannot be opened").to_string(),
    }
}

/// Whether the words shown are words that did not go, and wait for the person.
pub fn text_is_kept(snapshot: &Snapshot) -> bool {
    snapshot.kept.is_some() && snapshot.words.trim().is_empty() && snapshot.saying.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_notice_and_every_pause_of_a_call_has_words_to_show() {
        let agent = "Codex";
        let notices = [
            Notice::AccessAsked,
            Notice::AccessGiven,
            Notice::HeardNothing,
            Notice::NoSound,
            Notice::Faint,
            Notice::TooShort,
            Notice::DidNotFinish,
            Notice::Silence,
            Notice::Failed(String::new()),
            Notice::Failed("no input".into()),
            Notice::NotSent(Refusal::AskWaits),
            Notice::Uncertain,
            Notice::Echo,
            Notice::NothingToSay,
            Notice::CutShort,
            Notice::NoVoice(NoVoice::Unavailable),
            Notice::NoReply(How::Stopped),
            Notice::MicTaken,
            Notice::FocusLost,
            Notice::HandsFreeOff,
            Notice::Cannot(Refusal::Busy),
            Notice::SampleWaits,
        ];
        for notice in &notices {
            assert!(!notice_words(notice, agent).trim().is_empty(), "{notice:?}");
        }
        for why in [Pause::Person, Pause::Inactive, Pause::Sleep, Pause::Target, Pause::Link, Pause::Permission, Pause::Uncertain, Pause::ReplyLost, Pause::Device] {
            assert!(!pause_words(why, agent).trim().is_empty(), "{why:?}");
        }
    }

    #[test]
    fn cutting_in_says_nothing_unless_it_was_asked_for_and_then_says_why_it_is_not_so() {
        use crate::voice::turns::Way;
        assert_eq!(cut_in_words(&CutIn::Off), None);
        assert_eq!(cut_in_words(&CutIn::Held(Limit::NotAsked)), None);
        let held = [
            Limit::NoPath(Platform::Windows),
            Limit::NoPath(Platform::Other),
            Limit::NotHandsFree,
            Limit::NoWatch,
            Limit::Speakers,
            Limit::UnknownRoute,
            Limit::OtherRoute,
            Limit::NotProven(Way::Isolated),
            Limit::Leaks,
            Limit::Mic(String::new()),
            Limit::Mistook,
        ];
        let mut said = std::collections::BTreeSet::new();
        for limit in held {
            let words = cut_in_words(&CutIn::Held(limit.clone())).unwrap_or_default();
            assert!(!words.trim().is_empty(), "{limit:?}");
            assert!(words.contains("Stop speaking"), "the button that stops the voice is always the way: {limit:?}");
            said.insert(words);
        }
        assert_eq!(said.len(), 11, "each reason has its own words");
        assert!(cut_in_words(&CutIn::On(Way::Isolated)).is_some());
    }

    #[test]
    fn the_words_of_a_pause_and_of_a_voice_name_the_system_that_runs_the_window() {
        use crate::testkit::pc_keys::as_a_pc;
        let permission = pause_words(Pause::Permission, "Codex");
        assert!(permission.contains("System Settings") && !permission.contains("Privacy & security"), "{permission}");
        let on_a_pc = as_a_pc(|| pause_words(Pause::Permission, "Codex"));
        assert!(on_a_pc.contains("Settings, Privacy & security, Microphone") && !on_a_pc.contains("System Settings"), "{on_a_pc}");
        assert!(pause_words(Pause::Sleep, "Codex").contains("Mac"));
        assert!(as_a_pc(|| pause_words(Pause::Sleep, "Codex")).contains("PC"));
        let voice = Notice::NoVoice(NoVoice::Unavailable);
        assert!(notice_words(&voice, "Codex").contains("This Mac"));
        let on_a_pc = as_a_pc(|| notice_words(&voice, "Codex"));
        assert!(on_a_pc.contains("This PC") && !on_a_pc.contains("Mac"), "{on_a_pc}");
    }

    #[test]
    fn a_system_that_has_neither_device_of_a_conversation_is_told_so_in_words_that_name_both_that_have_them() {
        let said = unavailable_words(&Unavailable::NotThisSystem, "");
        assert!(said.contains("Mac") && said.contains("Windows"), "{said}");
    }
}
