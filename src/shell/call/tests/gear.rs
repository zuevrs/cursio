//! The gear of the strip as the window does it (`shell/call/gear.rs`): the Thread of the conversation is given what the gear is drawn from and no other Thread is, a choice is written where the Settings
//! write theirs and is what the Settings hold afterwards, the conversation that goes on is the same one and says only what it was told, and hearing the voice is the conversation's own act, with the
//! microphone shut, nothing sent and what was going on put back after it. The engine is the real one with stand-ins for the microphone, the voice and the clock; the settings file is a scratch one
//! while a choice is made, so that nothing of the person's is written, and the door to the system's sound settings is not opened, only noted.

use super::*;
use crate::call_panel::{CallChoice, Gear};
use crate::config::SpeechRate;
#[cfg(target_os = "macos")]
use crate::screen::SOUND_PANE;
#[cfg(target_os = "macos")]
use crate::settings_ui::{SETTINGS_ROOT, panes_handed, pretend_panes_not_taken};
use crate::testkit::scratch::Scratch;
use crate::voice::turns::{Notice, Pace, Prefs, preferences, set_preferences};

/// The settings file is a scratch one for as long as this is held, and the voice that the process reads with is what it was when this is dropped. Only a test that holds the window lock (a `Scene` does)
/// holds this, so that no other window test reads the file while it is another one.
pub(super) struct ScratchConfig {
    place: Scratch,
    before: Option<std::ffi::OsString>,
    voice: Prefs,
}

impl ScratchConfig {
    pub(super) fn held() -> Self {
        let place = Scratch::new("call-gear-config");
        place.create();
        let before = std::env::var_os("CURSIO_CONFIG");
        // SAFETY: it is given back when this is dropped, before the test ends, and the only readers of the name in a window test are the window's own, which ask under the lock that the test holds.
        unsafe { std::env::set_var("CURSIO_CONFIG", place.path().join("config.toml")) };
        ScratchConfig { place, before, voice: preferences() }
    }

    /// What the settings file says now.
    pub(super) fn text(&self) -> String {
        std::fs::read_to_string(self.place.path().join("config.toml")).unwrap_or_default()
    }
}

impl Drop for ScratchConfig {
    fn drop(&mut self) {
        set_preferences(self.voice.clone());
        match self.before.take() {
            // SAFETY: as in `held`.
            Some(path) => unsafe { std::env::set_var("CURSIO_CONFIG", path) },
            // SAFETY: as in `held`.
            None => unsafe { std::env::remove_var("CURSIO_CONFIG") },
        }
    }
}

impl Scene {
    /// What the Thread of `pane` was given to draw the gear from, if anything.
    fn gear_in(&self, cx: &mut TestAppContext, pane: PaneId) -> Option<Gear> {
        self.o.shell.read_with(cx, |shell, cx| {
            let chat = shell.local().read(cx).voice_chat_to_stop(pane)?;
            chat.read(cx).call_gear().cloned()
        })
    }

    /// What the settings hold of the voice now: the language, the voice and the speed.
    fn chosen(&self, cx: &mut TestAppContext) -> (String, String, SpeechRate) {
        self.o.shell.read_with(cx, |shell, _| (shell.config.voice.language.clone(), shell.config.voice.speech_voice.clone(), shell.config.voice.speech_rate))
    }

    /// The person chooses in the gear.
    fn chooses(&self, cx: &mut TestAppContext, ms: u64, choice: CallChoice) {
        self.press(cx, ms, CallPanelEvent::Choose(choice));
    }

    /// What the agent last said in the Thread of the pane: the replies are the Thread's, whatever the voice did with them.
    fn last_reply(&self, cx: &mut TestAppContext) -> Option<String> {
        self.o.shell.read_with(cx, |shell, cx| {
            let terminal = shell.local().read(cx).terminal_of(PANE)?;
            terminal.read(cx).chat().and_then(|log| log.items.last_said())
        })
    }
}

/// A turn that was heard and answered, the answer is being read, and the person asked to hear the voice: the sentence has the place of the reply, which is put aside.
fn a_sentence_over_a_reply(cx: &mut TestAppContext) -> (ScratchConfig, Scene) {
    let s = scene(cx, "Codex", true);
    let config = ScratchConfig::held();
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 3000);
    s.chooses(cx, 3100, CallChoice::Hear);
    assert_eq!(s.voice.borrow().said.len(), 2, "the sentence is said in the reply's place");
    (config, s)
}

#[gpui_kit::test]
fn the_thread_of_the_conversation_is_given_the_gear_once_the_call_has_begun_and_no_other_is_and_it_goes_with_the_end(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", false);
    s.thread(cx, OTHER);
    s.begin(cx, false);
    assert!(matches!(s.model(cx).what, What::Intro { .. }), "the explanation comes first");
    assert_eq!(s.gear_in(cx, PANE), None, "and it has nothing to change");
    s.press(cx, 300, CallPanelEvent::Begin);
    let gear = s.gear_in(cx, PANE).expect("the conversation has begun, and its Thread has the gear");
    assert!(!gear.languages.is_empty() && !gear.voices.is_empty(), "there are languages and voices to choose from");
    assert!(gear.can_hear, "nothing is being said, so the voice can be heard");
    assert_eq!(s.gear_in(cx, OTHER), None, "no other Thread is given it");
    s.press(cx, 500, CallPanelEvent::End);
    assert_eq!(s.gear_in(cx, PANE), None, "it goes with the end");
}

#[gpui_kit::test]
fn a_language_that_is_chosen_is_written_where_the_settings_write_it_and_the_next_talk_is_listened_to_in_it_in_the_same_call(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let config = ScratchConfig::held();
    s.begin(cx, false);
    let (call, seat) = (s.snapshot(cx).call, s.seat_is(cx));
    s.chooses(cx, 100, CallChoice::Language("de-DE".into()));
    assert_eq!(s.chosen(cx).0, "de-DE", "the settings hold it");
    assert!(config.text().contains("de-DE"), "and the file says it: {}", config.text());
    assert_eq!(s.gear_in(cx, PANE).map(|gear| gear.language), Some("de-DE".to_string()), "the gear shows it");
    assert_eq!((s.snapshot(cx).call, s.seat_is(cx), s.phase(cx)), (call, seat, Phase::Idle), "it is the same call, in the same Thread, and nothing began");
    assert!(s.mic.borrow().opened.is_empty() && spoken().is_empty(), "nothing was heard or sent");
    s.key(cx, 200, true);
    assert_eq!(s.mic.borrow().languages.last().map(String::as_str), Some("de-DE"), "the next talk is listened to in the language that was chosen");
    s.key(cx, 300, false);
    s.press(cx, 400, CallPanelEvent::End);
}

#[gpui_kit::test]
fn a_voice_and_a_speed_that_are_chosen_are_the_settings_and_the_next_reply_is_read_with_them_and_the_one_that_is_read_is_not_stopped(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let config = ScratchConfig::held();
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 3000);
    assert_eq!(s.phase(cx), Phase::Speaking, "a reply is being read");
    assert_eq!(s.voice.borrow().said.len(), 1);
    s.chooses(cx, 3100, CallChoice::Voice("Samantha".into()));
    s.chooses(cx, 3200, CallChoice::Speed(SpeechRate::Fast));
    let (_, voice, speed) = s.chosen(cx);
    assert_eq!((voice.as_str(), speed), ("Samantha", SpeechRate::Fast), "the settings hold both");
    assert!(config.text().contains("Samantha") && config.text().to_lowercase().contains("fast"), "and the file says them: {}", config.text());
    let read_with = preferences();
    assert_eq!((read_with.voice.as_str(), read_with.pace), ("Samantha", Pace::Fast), "the next reply is read with them");
    assert_eq!(s.phase(cx), Phase::Speaking, "the reply that is being read goes on");
    assert!(s.voice.borrow().stopped.is_empty() && s.voice.borrow().said.len() == 1, "and is not stopped or said again");
    let gear = s.gear_in(cx, PANE).expect("the gear");
    assert_eq!((gear.voice.as_str(), gear.speed), ("Samantha", SpeechRate::Fast), "the gear shows both");
    s.voice_ends(cx, 9000);
    assert_eq!(s.phase(cx), Phase::Idle, "the person's turn, as it was to be");
    assert_eq!(spoken().len(), 1, "nothing was sent for a choice");
}

#[gpui_kit::test]
fn hearing_the_voice_says_one_sentence_with_the_microphone_shut_sends_nothing_and_leaves_the_call_ready(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    s.begin(cx, false);
    assert!(s.gear_in(cx, PANE).is_some_and(|gear| gear.can_hear));
    s.chooses(cx, 100, CallChoice::Hear);
    assert_eq!(s.voice.borrow().said.len(), 1, "one sentence is said");
    assert!(!s.voice.borrow().said[0].1.trim().is_empty(), "and it is words");
    assert_eq!(s.phase(cx), Phase::Speaking, "the conversation says it, as it says a reply");
    assert!(s.mic.borrow().opened.is_empty(), "the microphone is shut while it is said");
    assert!(spoken().is_empty() && s.answers_told() == 0 && s.stops_told() == 0, "nothing was sent to the Thread, and it was not told to stop");
    s.voice_ends(cx, 4000);
    assert_eq!(s.phase(cx), Phase::Idle, "the call is ready again");
    s.at(cx, 20_000);
    assert!(s.mic.borrow().opened.is_empty(), "push to talk does not listen by itself after it");
    assert!(spoken().is_empty(), "and the voice that was heard was never made a message");
}

#[gpui_kit::test]
fn a_voice_that_is_picked_where_the_call_is_quiet_is_heard_once_with_the_microphone_shut_and_nothing_sent(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let config = ScratchConfig::held();
    s.begin(cx, false);
    s.chooses(cx, 100, CallChoice::Voice("Samantha".into()));
    assert_eq!(s.chosen(cx).1, "Samantha", "the settings hold it");
    assert!(config.text().contains("Samantha"), "and the file says it: {}", config.text());
    assert_eq!(s.voice.borrow().said.len(), 1, "the voice that was picked is heard once");
    assert_eq!(s.phase(cx), Phase::Speaking, "the conversation says it, as it says a reply");
    assert!(s.mic.borrow().opened.is_empty() && spoken().is_empty(), "the microphone is shut and nothing was sent");
    s.voice_ends(cx, 4000);
    assert_eq!(s.phase(cx), Phase::Idle, "the call is ready again, as it was");
    s.press(cx, 4500, CallPanelEvent::End);
}

#[gpui_kit::test]
fn hearing_the_voice_while_words_are_in_the_making_says_nothing_keeps_the_words_and_the_gear_says_why_not(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    s.begin(cx, true);
    s.press(cx, 100, CallPanelEvent::Listen);
    s.hears("open the");
    s.at(cx, 600);
    assert!(s.gear_in(cx, PANE).is_some_and(|gear| !gear.can_hear), "the voice cannot be heard over words in the making");
    s.chooses(cx, 700, CallChoice::Hear);
    assert!(s.voice.borrow().said.is_empty(), "nothing was said over the person");
    assert_eq!(s.snapshot(cx).words, "open the", "and the words are still the person's");
    assert_eq!(s.snapshot(cx).notice, Some(Notice::SampleWaits), "the call says why: it can be heard when the person has finished");
    s.press(cx, 800, CallPanelEvent::End);
}

#[gpui_kit::test]
fn a_sentence_over_a_reply_is_paused_and_resumed_with_the_conversation_and_the_reply_is_read_again_after_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    s.a_turn(cx, Agent::Codex, WORDS, REPLY);
    s.at(cx, 3000);
    assert_eq!(s.voice.borrow().said.len(), 1, "the reply is being read");
    let opened = s.mic.borrow().opened.len();
    s.chooses(cx, 3100, CallChoice::Hear);
    assert_eq!(s.voice.borrow().said.len(), 2, "the sentence is said in its place");
    assert_eq!(s.voice.borrow().said[0].1, REPLY);
    assert_eq!(s.voice.borrow().stopped.len(), 1, "the reply was put aside, not lost");
    // The person pauses: the sentence is silenced with the rest, and nothing is heard or sent.
    s.press(cx, 3300, CallPanelEvent::Pause);
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Person)), "{:?}", s.phase(cx));
    assert_eq!(s.mic.borrow().opened.len(), opened, "no microphone is opened while it stands still");
    s.press(cx, 3500, CallPanelEvent::Resume);
    assert_eq!(s.phase(cx), Phase::Speaking, "the reply that was put aside is read again from its start");
    assert_eq!(s.voice.borrow().said.last().map(|said| said.1.as_str()), Some(REPLY));
    s.voice_ends(cx, 9000);
    assert_eq!(s.phase(cx), Phase::Idle);
    assert_eq!(spoken().len(), 1, "the one message that the person sent, and nothing for the sentence");
}

#[gpui_kit::test]
fn the_door_to_the_sound_settings_is_handed_to_the_system_once_and_the_call_goes_on_as_it_was(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    s.begin(cx, false);
    assert_eq!(cx.opened_url(), None);
    s.chooses(cx, 100, CallChoice::SoundSettings);
    let door = cx.opened_url().expect("the door was handed to the system");
    assert!(!door.is_empty() && door.contains(':'), "an address of the system's own: {door}");
    assert_eq!(s.phase(cx), Phase::Idle, "the call is as it was");
    assert!(s.mic.borrow().opened.is_empty() && spoken().is_empty());
}

// The panes of a Mac, with the step that follows a pane that this macOS has not: the same one as the Settings' own buttons take (`settings_ui::open_system_pane`). The system is a stand-in that says what a
// test tells it to (`pretend_panes_not_taken`): nothing of the machine that runs the test is opened or asked.

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_sound_pane_that_opens_is_handed_over_once_and_nothing_follows_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    s.begin(cx, false);
    let _system = pretend_panes_not_taken(&[]);
    s.chooses(cx, 100, CallChoice::SoundSettings);
    assert_eq!(panes_handed(), [SOUND_PANE], "the pane, and no System Settings after a pane that opened");
    assert_eq!(cx.opened_url().as_deref(), Some(SOUND_PANE));
    assert_eq!(s.phase(cx), Phase::Idle, "the call is as it was");
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_sound_pane_that_this_macos_has_not_is_followed_by_system_settings_itself_once_and_the_call_goes_on_as_it_was(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    s.begin(cx, false);
    let _system = pretend_panes_not_taken(&[SOUND_PANE]);
    s.chooses(cx, 100, CallChoice::SoundSettings);
    assert_eq!(panes_handed(), [SOUND_PANE, SETTINGS_ROOT], "the pane that is not there, and then System Settings itself");
    assert_eq!(cx.opened_url().as_deref(), Some(SETTINGS_ROOT), "System Settings itself reached the system's hand");
    assert_eq!(s.phase(cx), Phase::Idle, "the call is as it was");
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0 && spoken().is_empty(), "nothing was listened to, asked of the system or said");
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn a_choice_whose_pane_and_system_settings_are_both_refused_is_over_after_the_two_and_a_choice_again_tries_the_same_two(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    s.begin(cx, false);
    let _system = pretend_panes_not_taken(&[SOUND_PANE, SETTINGS_ROOT]);
    s.chooses(cx, 100, CallChoice::SoundSettings);
    assert_eq!(panes_handed(), [SOUND_PANE, SETTINGS_ROOT], "the pane, then System Settings itself, and nothing after the two");
    assert_eq!(cx.opened_url(), None, "and the system took neither");
    s.chooses(cx, 200, CallChoice::SoundSettings);
    assert_eq!(panes_handed(), [SOUND_PANE, SETTINGS_ROOT, SOUND_PANE, SETTINGS_ROOT], "a choice again is the same two and never a loop of its own");
    assert_eq!(s.phase(cx), Phase::Idle, "the call is as it was");
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0 && spoken().is_empty());
}

#[gpui_kit::test]
fn a_choice_that_comes_when_no_call_has_begun_is_nobodys_and_changes_nothing(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", false);
    let config = ScratchConfig::held();
    s.begin(cx, false);
    assert!(matches!(s.model(cx).what, What::Intro { .. }));
    s.chooses(cx, 100, CallChoice::Language("de-DE".into()));
    s.chooses(cx, 200, CallChoice::Speed(SpeechRate::Slow));
    s.chooses(cx, 300, CallChoice::Hear);
    assert_eq!(s.chosen(cx).0, "", "the settings are as they were");
    assert!(config.text().is_empty(), "and no file was written: {}", config.text());
    assert!(s.voice.borrow().said.is_empty(), "nothing was said");
    s.press(cx, 400, CallPanelEvent::NotNow);
}

#[gpui_kit::test]
fn stopping_the_voice_over_the_sentence_leaves_both_voices_still_and_the_reply_in_the_thread_and_the_microphone_shut(cx: &mut TestAppContext) {
    let (_config, s) = a_sentence_over_a_reply(cx);
    let opened = s.mic.borrow().opened.len();
    s.press(cx, 3300, CallPanelEvent::StopSpeaking);
    assert_eq!(s.voice.borrow().stopped.len(), 2, "the reply was put aside and the sentence is stopped: both are still");
    assert_eq!(s.phase(cx), Phase::Idle, "the person's turn");
    s.at(cx, 20_000);
    assert_eq!(s.voice.borrow().said.len(), 2, "and the reply is not begun again behind the stop");
    assert!(s.last_reply(cx).is_some_and(|said| said.contains("The suite is green")), "it is in the Thread to be read");
    assert_eq!(s.stops_told(), 0, "the stop of the voice is not the stop of the agent's work");
    assert_eq!(s.mic.borrow().opened.len(), opened, "push to talk opens nothing by itself");
}

#[gpui_kit::test]
fn a_key_pressed_over_the_sentence_cuts_it_and_opens_the_microphone_and_the_reply_that_was_put_aside_is_not_read_over_the_next_message(cx: &mut TestAppContext) {
    let (_config, s) = a_sentence_over_a_reply(cx);
    let opened = s.mic.borrow().opened.len();
    s.key(cx, 3300, true);
    assert_eq!(s.voice.borrow().stopped.len(), 2, "the sentence is cut at the press, and the reply was put aside for it");
    assert_eq!(s.phase(cx), Phase::Listening, "the microphone is open in the same breath");
    assert_eq!(s.mic.borrow().opened.len(), opened + 1);
    assert_eq!(s.stops_told(), 0, "speaking over the voice does not stop the agent's work");
    s.hears("and then the lint");
    s.at(cx, 3700);
    s.key(cx, 4200, false);
    s.said("and then the lint");
    s.at(cx, 4300);
    assert_eq!(spoken(), vec![WORDS.to_string(), "and then the lint".to_string()], "what was said over the voice goes whole, as a message of its own");
    assert_eq!(s.voice.borrow().said.len(), 2, "and the reply that was put aside is not read over it");
    assert!(s.last_reply(cx).is_some_and(|said| said.contains("The suite is green")), "it is in the Thread");
}

#[gpui_kit::test]
fn ending_the_conversation_over_the_sentence_lets_go_of_the_voice_takes_the_gear_away_and_leaves_the_reply_in_the_thread(cx: &mut TestAppContext) {
    let (_config, s) = a_sentence_over_a_reply(cx);
    s.press(cx, 3300, CallPanelEvent::End);
    assert_eq!(s.voice.borrow().stopped.len(), 2, "the voice is let go of with the conversation");
    assert_eq!(s.seat_is(cx), None);
    assert!(s.gear_in(cx, PANE).is_none(), "the gear goes with it");
    s.at(cx, 20_000);
    assert_eq!(s.voice.borrow().said.len(), 2, "nothing is said after the end");
    assert!(s.last_reply(cx).is_some_and(|said| said.contains("The suite is green")), "the reply is in the Thread");
    assert_eq!(s.stops_told(), 0, "ending a conversation leaves the agent's work alone");
}
