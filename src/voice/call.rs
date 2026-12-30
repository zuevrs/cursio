//! A spoken conversation as the window offers it: which Thread it can be held with, what it is tied to, and what the strip of the conversation does at each stage of it.
//!
//! The order of the conversation itself is `turns`. This is what is decided around it, as plain functions with tests, so that the window that draws it and drives it is thin:
//! whether a pane can have one (and why not, in no worse words than the truth), the one place that the target's identity is read from, and what the main button of the strip does at
//! each stage.

use super::turns::{Binding, Facts, Fix, Look, Mode, Pause, Phase, Snapshot, VoiceEngine};

// Read the actual lane, including after a fallback. The agent name in the
// panel belongs to the Thread, even when several agents share a reply profile.
impl crate::call_panel::Model {
    pub fn voice_engine(&self) -> VoiceEngine {
        match &self.what {
            #[cfg(any(target_os = "macos", windows))]
            crate::call_panel::What::Direct { .. } => VoiceEngine::Realtime,
            _ => VoiceEngine::Local,
        }
    }

    pub fn voice_label(&self) -> String {
        self.voice_engine().label(&self.agent)
    }
}

/// Why a conversation cannot be begun with a pane. None of them is worked round: what cannot be held is not offered as if it could.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// The pane is gone, or what it shows is no Thread: a Terminal, the Browser, the page of a new tab.
    NotAThread,
    /// The Thread has no agent yet.
    NoAgent,
    /// The agent is one that a conversation is not held with (carries the name it gave): only those whose replies are told apart from their work are supported.
    OtherAgent(String),
    /// Only a Mac and a Windows PC listen and speak for a conversation: this system has neither device of one.
    NotThisSystem,
    /// Voice is switched off in the settings.
    Off,
    /// Another conversation of this app has the microphone.
    Taken,
}

/// The Thread that a conversation is held with, as it was found at one moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The pane of the Thread (its number on the computer it is on).
    pub pane: u32,
    pub binding: Binding,
    /// What the agent is called, as the Thread calls it.
    pub agent: String,
    /// What the Thread is called.
    pub thread: String,
    /// The computer that the agent runs on; empty for this Mac.
    pub computer: String,
    pub facts: Facts,
}

impl Target {
    /// What the conversation is told of the Thread.
    pub fn look(&self) -> Look {
        Look { binding: Some(self.binding.clone()), facts: self.facts.clone() }
    }
}

/// What the account of a Thread is called to tell one from another: the name of the folder of the account that the agent is signed in with, never anything inside it.
pub fn account_of(folder: Option<&std::path::Path>) -> String {
    folder.and_then(|folder| folder.file_name()).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
}

/// What changes whenever the agent's session of a Thread is begun again: the program that ran it ended (a restart, a sign-in, a switch of agent, a resume from the history) or the
/// session is another. Two numbers that are not the same mean another agent, though the name is the same.
pub fn generation_of(restarts: u32, session: Option<&str>) -> u64 {
    // The one number for a start that the view of what a session can do names it by too (`vendors::session_actions::Target`), so that the two never say one start differently.
    crate::vendors::session_actions::Target::generation_of(restarts, session)
}

/// Whether this system has the two devices of a conversation behind its ports: the dictation and the voice of a Mac, or the microphone and the voice of Windows. A system that has neither is
/// not offered a conversation, and no part of the window pretends that it is. (Whether the devices can be used just now, a microphone that is not there or a language that no recognizer
/// has, is another matter, and is told where it is found: before the first word, and not by hiding the conversation.)
pub fn is_supported() -> bool {
    cfg!(any(target_os = "macos", windows, test))
}

/// Whether the system and the settings let a conversation be begun at all, before any pane is looked at.
pub fn may_begin(enabled: bool, taken_elsewhere: bool) -> Result<(), Unavailable> {
    if !is_supported() {
        return Err(Unavailable::NotThisSystem);
    }
    if !enabled {
        return Err(Unavailable::Off);
    }
    if taken_elsewhere {
        return Err(Unavailable::Taken);
    }
    Ok(())
}

/// The file whose presence says that the person has been told what a conversation does with their voice, and does not need to be told again: the first conversation shows it before any
/// microphone is asked for, and no other one does.
fn intro_marker_in(folder: &std::path::Path) -> std::path::PathBuf {
    folder.join("voice_call_intro")
}

/// Whether the explanation of a first conversation was read.
pub fn intro_seen_in(folder: &std::path::Path) -> bool {
    intro_marker_in(folder).exists()
}

/// Notes that it was read (the strip's `Begin`).
pub fn mark_intro_seen_in(folder: &std::path::Path) {
    let _ = std::fs::create_dir_all(folder);
    let _ = crate::atomic_file::write_quick(&intro_marker_in(folder), b"1\n", crate::atomic_file::PRIVATE);
}

/// Whether the Mac slept between two looks: the wall clock went on while the clock that stops in sleep did not. The windows of an app are told of no sleep, so this is how it is known.
pub fn slept(wall: std::time::Duration, kept: std::time::Duration) -> bool {
    wall > kept + SLEPT
}

/// The gap that is taken for a sleep: no beat of the conversation is this late unless the computer was away.
pub const SLEPT: std::time::Duration = std::time::Duration::from_secs(3);

/// What the main button of the strip is, at a stage of the conversation. The one control that changes: the others (pause, hands-free, End) stand where they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Main {
    /// Held to talk, as the key is: a press opens the microphone, and letting go hands the words over.
    HoldToTalk,
    /// Hands-free is on and nothing listens: begins to listen.
    Listen,
    /// Hands-free listens or will: stops that, and drops what was being said.
    StopListening,
    /// Hands-free has a phrase that is about to go: drops it.
    CancelPhrase,
    /// The reply is said aloud: stops the voice, and nothing else.
    StopSpeaking,
    /// Nothing can be asked for now, and the person is told what is waited for.
    Wait,
    /// The conversation stands still and can go on.
    Resume,
    /// The conversation is over: the strip can be closed.
    Close,
}

/// A preview must not take over a reply or a retained message.
pub fn quiet(snapshot: &Snapshot) -> bool {
    snapshot.phase == Phase::Idle && snapshot.kept.is_none() && snapshot.saying.is_none()
}

/// What the main button does for a conversation that stands as `snapshot` says.
pub fn main_of(snapshot: &Snapshot) -> Main {
    let hands_free = snapshot.mode == Mode::HandsFree;
    match snapshot.phase {
        Phase::Idle if hands_free => {
            if snapshot.armed {
                Main::StopListening
            } else {
                Main::Listen
            }
        }
        Phase::Idle => Main::HoldToTalk,
        Phase::Listening if hands_free => Main::StopListening,
        Phase::Listening => Main::HoldToTalk,
        Phase::Pending => Main::CancelPhrase,
        // The agent is at work on the message: the person may go on talking, and what is said is kept for them (`Machine::key_down`). Hands-free listens by itself when the work is over.
        Phase::Waiting if !hands_free => Main::HoldToTalk,
        // The message is put together: the microphone is the same to hold (or to switch on and off) as before, and what it hears goes into the message.
        Phase::Editing if hands_free => {
            if snapshot.listening {
                Main::StopListening
            } else {
                Main::Listen
            }
        }
        Phase::Editing => Main::HoldToTalk,
        Phase::Finalizing | Phase::Sending | Phase::Waiting => Main::Wait,
        Phase::Speaking => Main::StopSpeaking,
        Phase::Paused(Pause::Uncertain) => Main::Wait,
        Phase::Paused(_) => Main::Resume,
        Phase::Ended(_) => Main::Close,
    }
}

/// Whether the agent's own work can be stopped from the strip: only while a message of the conversation is with the agent. It is a control apart from the voice's, and from End. That includes the
/// time that the first phrase of its reply is said before the turn is over: the words that were sent are still in the snapshot then (`Snapshot::words`), and they are gone when the turn is.
pub fn can_stop_task(snapshot: &Snapshot) -> bool {
    matches!(snapshot.phase, Phase::Sending | Phase::Waiting) || (snapshot.phase == Phase::Speaking && !snapshot.words.is_empty())
}

/// Whether the person is asked for something on the screen that no word said into the microphone can answer.
pub fn needs_the_screen(snapshot: &Snapshot) -> bool {
    snapshot.ask_waits
}

/// The pane of System Settings that a person is shown when the conversation may not listen: the one of Speech Recognition when that is what is off, and the microphone's otherwise (the one
/// the settings of Dictation open for the same two things).
pub fn access_pane(standing: &crate::speech::Standing) -> &'static str {
    use crate::speech::Grant;
    match standing.speech {
        Grant::Refused | Grant::Restricted => crate::screen::SPEECH_PANE,
        Grant::Given | Grant::NotAsked => crate::screen::MICROPHONE_PANE,
    }
}

/// The pane of System Settings that mends what a conversation lacks on a Mac (`Fix`): the Keyboard settings for a language and for Dictation, where both are switched on and added, the Sound settings
/// where the input is chosen, and for anything else the pane that holds the leave that is off (`access_pane`).
pub fn mac_pane(fix: Option<Fix>, standing: &crate::speech::Standing) -> &'static str {
    match fix {
        Some(Fix::Languages) => crate::screen::KEYBOARD_PANE,
        Some(Fix::Sound) => crate::screen::SOUND_PANE,
        _ => access_pane(standing),
    }
}

/// The pages of the Settings of Windows that a conversation that lacks something sends a person to. They are the addresses that Windows gives its own pages (`ms-settings:`), names and no words
/// of the window: Privacy & security, Microphone.
pub const WINDOWS_MICROPHONE_PANE: &str = "ms-settings:privacy-microphone";
/// Sound, where the input that is listened to is chosen.
pub const WINDOWS_SOUND_PANE: &str = "ms-settings:sound";
/// Privacy & security, Speech: the switch of Online speech recognition.
pub const WINDOWS_SPEECH_PANE: &str = "ms-settings:privacy-speech";
/// Time & language, Language & region: where a language, and with it the recognizer of its speech, is added.
pub const WINDOWS_LANGUAGE_PANE: &str = "ms-settings:regionlanguage";

/// The page of the Settings of Windows that mends what the conversation lacks (`Fix`): the microphone's where nothing says more, as the Mac's first place to look is.
pub fn windows_pane(fix: Option<Fix>) -> &'static str {
    match fix {
        Some(Fix::Sound) => WINDOWS_SOUND_PANE,
        Some(Fix::OnlineSwitch) => WINDOWS_SPEECH_PANE,
        Some(Fix::Languages) => WINDOWS_LANGUAGE_PANE,
        Some(Fix::Microphone | Fix::Words | Fix::OwnSettings | Fix::Consent) | None => WINDOWS_MICROPHONE_PANE,
    }
}

#[cfg(test)]
mod tests {
    use super::super::turns::{Agent, Call, CutIn, End, KeptWays, Notice};
    use super::*;

    #[test]
    fn a_gap_of_the_wall_clock_over_the_one_that_stops_in_sleep_is_a_sleep() {
        use std::time::Duration;
        assert!(!slept(Duration::from_millis(100), Duration::from_millis(100)), "an ordinary beat");
        assert!(!slept(Duration::from_secs(2), Duration::from_millis(100)), "a beat that was late, not asleep");
        assert!(slept(Duration::from_secs(600), Duration::from_millis(100)), "ten minutes of the wall clock and no time of the other");
        assert!(!slept(Duration::from_secs(600), Duration::from_secs(600)), "a long wait that was lived through");
    }

    #[test]
    fn the_explanation_is_asked_for_until_it_was_read_and_then_never() {
        let folder = std::env::temp_dir().join(format!("cursio-intro-{}-{}", std::process::id(), line!()));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(!intro_seen_in(&folder));
        mark_intro_seen_in(&folder);
        assert!(intro_seen_in(&folder));
        let _ = std::fs::remove_dir_all(&folder);
    }

    fn snapshot(phase: Phase) -> Snapshot {
        Snapshot {
            call: Call(1),
            binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
            phase,
            mode: Mode::PushToTalk,
            armed: false,
            muted: false,
            listening: false,
            words: String::new(),
            saying: None,
            grace_left: None,
            levels: Vec::new(),
            notice: None::<Notice>,
            kept: None,
            ask_waits: false,
            reply_held: false,
            cut_in: CutIn::Off,
            kept_ways: KeptWays::default(),
            message: None,
            message_caret: 0,
            message_blocked: None,
            last: None,
        }
    }

    #[test]
    fn a_session_that_is_begun_again_is_another_generation_and_the_same_one_is_the_same() {
        assert_eq!(generation_of(0, Some("abc")), generation_of(0, Some("abc")));
        assert_ne!(generation_of(0, Some("abc")), generation_of(0, Some("abd")), "another session of the agent");
        assert_ne!(generation_of(0, Some("abc")), generation_of(1, Some("abc")), "the same session after the program ended and began again");
        assert_ne!(generation_of(0, None), generation_of(0, Some("abc")));
    }

    #[test]
    fn an_account_is_told_by_the_name_of_its_folder_and_nothing_inside_it() {
        assert_eq!(account_of(Some(std::path::Path::new("/home/p/.config/cursio/accounts/claude/work"))), "work");
        assert_eq!(account_of(None), "");
    }

    #[test]
    fn nothing_begins_where_voice_is_off_or_the_microphone_is_taken() {
        assert_eq!(may_begin(true, false), Ok(()));
        assert_eq!(may_begin(false, false), Err(Unavailable::Off));
        assert_eq!(may_begin(true, true), Err(Unavailable::Taken));
    }

    #[test]
    fn the_main_button_follows_the_stage_of_a_push_to_talk_conversation() {
        assert_eq!(main_of(&snapshot(Phase::Idle)), Main::HoldToTalk);
        assert_eq!(main_of(&snapshot(Phase::Listening)), Main::HoldToTalk);
        assert_eq!(main_of(&snapshot(Phase::Finalizing)), Main::Wait);
        assert_eq!(main_of(&snapshot(Phase::Sending)), Main::Wait);
        // Changed on purpose: while the agent is at work the person may go on talking and the words are kept, so the button that is held is there (it was `Wait`).
        assert_eq!(main_of(&snapshot(Phase::Waiting)), Main::HoldToTalk);
        let mut hands_free = snapshot(Phase::Waiting);
        hands_free.mode = Mode::HandsFree;
        assert_eq!(main_of(&hands_free), Main::Wait, "hands-free listens by itself when the work is over");
        assert_eq!(main_of(&snapshot(Phase::Speaking)), Main::StopSpeaking);
        assert_eq!(main_of(&snapshot(Phase::Paused(Pause::Person))), Main::Resume);
        assert_eq!(main_of(&snapshot(Phase::Paused(Pause::Uncertain))), Main::Wait, "the words are decided on, not the pause");
        assert_eq!(main_of(&snapshot(Phase::Ended(End::Person))), Main::Close);
    }

    #[test]
    fn the_main_button_of_a_hands_free_conversation_listens_stops_or_drops_the_phrase() {
        let mut idle = snapshot(Phase::Idle);
        idle.mode = Mode::HandsFree;
        assert_eq!(main_of(&idle), Main::Listen);
        idle.armed = true;
        assert_eq!(main_of(&idle), Main::StopListening);
        let mut listening = snapshot(Phase::Listening);
        listening.mode = Mode::HandsFree;
        assert_eq!(main_of(&listening), Main::StopListening);
        let mut pending = snapshot(Phase::Pending);
        pending.mode = Mode::HandsFree;
        assert_eq!(main_of(&pending), Main::CancelPhrase);
    }

    #[test]
    fn stopping_the_task_is_offered_only_while_the_agent_has_a_message_of_the_conversation() {
        assert!(can_stop_task(&snapshot(Phase::Waiting)));
        assert!(can_stop_task(&snapshot(Phase::Sending)));
        assert!(!can_stop_task(&snapshot(Phase::Speaking)), "stopping the voice and stopping the task are two things");
        // The first phrase of a reply is said while the turn is still at work (its words are still the snapshot's): the task is stopped by its own control, as before, and not by the voice's.
        let mut ahead = snapshot(Phase::Speaking);
        ahead.words = "fix the parser".into();
        assert!(can_stop_task(&ahead), "the agent has not finished, whatever the voice is saying");
        assert_eq!(main_of(&ahead), Main::StopSpeaking, "and the main button still stops the voice and nothing else");
        assert!(!can_stop_task(&snapshot(Phase::Idle)));
    }

    #[test]
    fn the_way_to_where_listening_is_allowed_goes_to_the_one_that_is_off() {
        use crate::speech::{Grant, Standing};
        assert_eq!(access_pane(&Standing { microphone: Grant::Refused, ..Standing::GIVEN }), crate::screen::MICROPHONE_PANE);
        assert_eq!(access_pane(&Standing { speech: Grant::Refused, ..Standing::GIVEN }), crate::screen::SPEECH_PANE);
        assert_eq!(access_pane(&Standing { speech: Grant::Restricted, ..Standing::GIVEN }), crate::screen::SPEECH_PANE);
        assert_eq!(access_pane(&Standing::GIVEN), crate::screen::MICROPHONE_PANE, "where nothing is off the microphone's is the first place to look");
    }

    #[test]
    fn the_way_to_where_a_mac_lets_a_missing_language_be_added_goes_to_the_keyboard_settings_and_the_rest_to_the_leave_that_is_off() {
        use crate::speech::{Grant, Standing};
        assert_eq!(mac_pane(Some(Fix::Languages), &Standing::GIVEN), crate::screen::KEYBOARD_PANE, "Dictation and its languages are in the Keyboard settings");
        let refused = Standing { speech: Grant::Refused, ..Standing::GIVEN };
        assert_eq!(mac_pane(Some(Fix::Languages), &refused), crate::screen::KEYBOARD_PANE, "a language is added there whatever else is off");
        assert_eq!(mac_pane(Some(Fix::Microphone), &refused), crate::screen::SPEECH_PANE, "a leave that is refused goes to the pane of the one that is off");
        assert_eq!(mac_pane(Some(Fix::Microphone), &Standing { microphone: Grant::Refused, ..Standing::GIVEN }), crate::screen::MICROPHONE_PANE);
        assert_eq!(mac_pane(None, &Standing::GIVEN), crate::screen::MICROPHONE_PANE, "where nothing says more the microphone's is the first place to look");
        // Where the input is what is wrong, the Mac goes to its Sound settings as Windows goes to its own, whatever leave is off.
        assert_eq!(mac_pane(Some(Fix::Sound), &Standing::GIVEN), crate::screen::SOUND_PANE);
        assert_eq!(mac_pane(Some(Fix::Sound), &refused), crate::screen::SOUND_PANE, "the leave is not what a Sound fix mends");
    }

    #[test]
    fn the_way_to_where_windows_lets_a_missing_thing_be_mended_goes_to_the_page_of_that_thing() {
        assert_eq!(windows_pane(Some(Fix::Microphone)), WINDOWS_MICROPHONE_PANE);
        assert_eq!(windows_pane(Some(Fix::Sound)), WINDOWS_SOUND_PANE);
        assert_eq!(windows_pane(Some(Fix::OnlineSwitch)), WINDOWS_SPEECH_PANE);
        assert_eq!(windows_pane(Some(Fix::Languages)), WINDOWS_LANGUAGE_PANE);
        assert_eq!(windows_pane(None), WINDOWS_MICROPHONE_PANE, "where nothing says more the microphone's is the first place to look");
        for fix in [Fix::Words, Fix::OwnSettings, Fix::Consent] {
            assert_eq!(windows_pane(Some(fix)), WINDOWS_MICROPHONE_PANE, "{fix:?} is no page of the Settings of Windows, and the microphone's is the first place to look");
        }
        let all = [WINDOWS_MICROPHONE_PANE, WINDOWS_SOUND_PANE, WINDOWS_SPEECH_PANE, WINDOWS_LANGUAGE_PANE];
        for pane in all {
            assert!(pane.starts_with("ms-settings:") && crate::links::is_address(pane), "{pane} is an address that Windows opens by its own name");
        }
        let mut each = all.to_vec();
        each.sort_unstable();
        each.dedup();
        assert_eq!(each.len(), all.len(), "each page has its own address");
    }

    #[test]
    fn a_target_tells_the_conversation_what_it_is_tied_to() {
        let binding = Binding { thread: 4, host: String::new(), agent: Agent::Claude, account: "work".into(), generation: 9 };
        let target = Target { pane: 4, binding: binding.clone(), agent: "Claude Code".into(), thread: "Search".into(), computer: String::new(), facts: Facts::open() };
        assert_eq!(target.look().binding, Some(binding));
    }
}
