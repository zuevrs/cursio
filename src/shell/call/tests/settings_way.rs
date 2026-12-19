//! The way that the next conversation begins in, as the Settings choose it (the row `Call mode` of the Dictation page, `Pick::CallMode`): it is written where the menu of the wave and the gear write
//! theirs, the wave of the Threads begins in it at its very next press (and not once the few seconds are over that the wave keeps the settings for), and a first conversation waits for Start
//! and then listens by itself when it is hands-free and waits for the key when it is held. The settings file is a scratch one (`ScratchConfig`), so that nothing of the person's is written;
//! the microphone and the clock are stand-ins.

use super::gear::ScratchConfig;
use super::*;
use crate::config::CallMode;
use crate::config_edit::Pick;
use crate::voice::turns::Mode;

/// What the wave kept of the way is let go of when this is dropped, whether the test ends well or not: the thread may run another test, which reads the settings again.
struct WayForgotten;

impl WayForgotten {
    fn held() -> Self {
        crate::chat_ui::call_way_forgotten();
        WayForgotten
    }
}

impl Drop for WayForgotten {
    fn drop(&mut self) {
        crate::chat_ui::call_way_forgotten();
    }
}

impl Scene {
    /// A press on a word of the row `Call mode` in the Settings: the window writes the way where its settings are and takes it up, as it does for every row.
    fn chooses_in_settings(&self, cx: &mut TestAppContext, mode: CallMode) {
        ask(cx, &self.o, move |shell, window, cx| shell.pick(&Pick::CallMode(mode), window, cx));
    }

    /// The person presses the wave of the Thread: it asks the window for a conversation in the way that it says it begins in (`ChatView::converse_as_chosen`, which asks `call_is_hands_free`;
    /// `hands_free` is what that said).
    fn presses_the_wave(&self, cx: &mut TestAppContext, ms: u64, hands_free: bool) {
        self.set_time(ms);
        self.go_to(cx, PANE);
        cx.update(|cx| {
            let local = self.o.shell.read(cx).local();
            local.update(cx, |_, cx| cx.emit(WorkspaceEvent::Converse { pane: PANE, hands_free }));
        });
    }
}

#[gpui_kit::test]
fn a_way_chosen_in_settings_is_the_way_of_the_very_next_press_of_the_wave_and_the_file_keeps_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let config = ScratchConfig::held();
    let _way = WayForgotten::held();
    assert!(crate::chat_ui::call_is_hands_free(), "the wave has read the settings and a file that says nothing is hands-free");
    s.chooses_in_settings(cx, CallMode::Hold);
    let way = crate::chat_ui::call_is_hands_free();
    assert!(!way, "the wave does not wait for the settings to be read again: its next press is held");
    assert!(config.text().contains("call_mode") && config.text().contains("hold"), "the file says it: {}", config.text());
    s.presses_the_wave(cx, 0, way);
    assert_eq!(s.snapshot(cx).mode, Mode::PushToTalk, "the conversation that the press begins is held with the key");
    assert!(s.mic.borrow().opened.is_empty(), "a choice and a press listen to nothing until the key is held");
    s.press(cx, 100, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None);
    // The way back: the settings say hands-free and the next press begins listening by itself.
    s.chooses_in_settings(cx, CallMode::HandsFree);
    let way = crate::chat_ui::call_is_hands_free();
    assert!(way, "the way back is known at once as well");
    assert!(config.text().contains("hands-free"), "{}", config.text());
    s.presses_the_wave(cx, 500, way);
    let shown = s.snapshot(cx);
    assert_eq!((shown.mode, shown.phase), (Mode::HandsFree, Phase::Listening), "the next conversation listens from its first moment");
    assert_eq!(s.mic.borrow().opened.len(), 1, "and its microphone was opened once, for it");
    s.press(cx, 900, CallPanelEvent::End);
}

#[gpui_kit::test]
fn a_choice_that_stands_where_it_was_leaves_what_the_wave_kept_alone(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    let _way = WayForgotten::held();
    // The wave began a held conversation from its menu a moment ago, which is the way that it keeps, and the settings still say hands-free (nothing was written yet).
    crate::chat_ui::call_way_chosen(false);
    // A choice of a setting that has nothing to do with calls is no word about the way.
    ask(cx, &s.o, |shell, window, cx| shell.pick(&Pick::SpeechRate(crate::config::SpeechRate::Fast), window, cx));
    assert!(!crate::chat_ui::call_is_hands_free(), "only a change of the way moves what the wave keeps of it");
}

#[gpui_kit::test]
fn the_first_conversation_waits_for_start_and_then_listens_by_itself_when_it_is_hands_free(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", false);
    s.begin(cx, true);
    assert!(matches!(s.model(cx).what, What::Intro { .. }), "the explanation comes first");
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0, "and nothing listens, or asks for the microphone, before Start");
    s.press(cx, 300, CallPanelEvent::Begin);
    assert!(matches!(s.model(cx).what, What::Call { .. }), "Start begins the conversation");
    let shown = s.snapshot(cx);
    assert_eq!((shown.mode, shown.phase), (Mode::HandsFree, Phase::Listening), "a hands-free conversation listens from the press on Start, with no key held");
    assert_eq!(s.mic.borrow().opened.len(), 1, "its microphone was opened once");
}

#[gpui_kit::test]
fn the_first_conversation_that_is_held_waits_for_the_key_after_start(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", false);
    s.begin(cx, false);
    s.press(cx, 300, CallPanelEvent::Begin);
    assert!(matches!(s.model(cx).what, What::Call { .. }), "Start begins the conversation");
    assert_eq!(s.snapshot(cx).mode, Mode::PushToTalk, "the key that is held is the person's turn");
    assert!(s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0, "Start does not listen in a held conversation");
    s.key(cx, 1000, true);
    assert_eq!(s.phase(cx), Phase::Listening, "the key held is the turn");
}
