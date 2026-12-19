//! The way that a conversation is begun in is remembered (`Shell::call_mode_chosen`, the `voice.call_mode` setting): what the person chooses at the menu of the wave, or in the gear of the strip,
//! is written where the Settings write theirs, the next conversation begins in it, and nothing listens because of the choice. The settings file is a scratch one (`ScratchConfig`), so that
//! nothing of the person's is written; the microphone and the clock are stand-ins.

use super::gear::ScratchConfig;
use super::*;
use crate::config::CallMode;
use crate::voice::turns::Mode;

impl Scene {
    /// The Thread asks the window for a conversation, as its wave and the rows of its menu do (`ChatEvent::Converse` reaches the window as this event).
    fn asks_for_a_conversation(&self, cx: &mut TestAppContext, hands_free: bool) {
        self.set_time(0);
        self.go_to(cx, PANE);
        cx.update(|cx| {
            let local = self.o.shell.read(cx).local();
            local.update(cx, |_, cx| cx.emit(WorkspaceEvent::Converse { pane: PANE, hands_free }));
        });
    }

    /// The way that the settings of the window hold for the next conversation.
    fn way_held(&self, cx: &mut TestAppContext) -> CallMode {
        self.o.shell.read_with(cx, |shell, _| shell.config.voice.call_mode)
    }
}

#[gpui_kit::test]
fn a_conversation_asked_for_hands_free_is_begun_so_and_writes_nothing_that_the_settings_say_already(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let config = ScratchConfig::held();
    assert_eq!(s.way_held(cx), CallMode::HandsFree, "a file that says nothing begins hands-free");
    s.asks_for_a_conversation(cx, true);
    assert_eq!(s.snapshot(cx).mode, Mode::HandsFree, "the conversation is begun in the way that was asked for");
    assert_eq!(s.way_held(cx), CallMode::HandsFree);
    assert!(!config.text().contains("call_mode"), "what the settings say already is not written again: {}", config.text());
}

#[gpui_kit::test]
fn a_conversation_asked_for_with_the_key_is_the_way_of_the_next_one_and_the_gear_can_choose_the_way_back(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let config = ScratchConfig::held();
    s.asks_for_a_conversation(cx, false);
    assert_eq!(s.snapshot(cx).mode, Mode::PushToTalk, "the conversation is held with the key, as it was asked for");
    assert_eq!(s.way_held(cx), CallMode::Hold, "and that is the way that the settings hold from now on");
    assert!(config.text().contains("call_mode") && config.text().contains("hold"), "the file says it: {}", config.text());
    assert!(s.mic.borrow().opened.is_empty(), "no microphone was opened by asking for a conversation to be held with the key");
    s.press(cx, 100, CallPanelEvent::HandsFree(true));
    assert_eq!(s.way_held(cx), CallMode::HandsFree, "a way back in the gear is a choice as well");
    assert!(config.text().contains("hands-free"), "{}", config.text());
}

#[gpui_kit::test]
fn the_mode_that_is_chosen_in_the_gear_is_the_way_of_the_next_conversation_and_listens_to_nothing(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let config = ScratchConfig::held();
    s.begin(cx, false);
    assert_eq!(s.way_held(cx), CallMode::HandsFree, "the call that is begun directly is no choice of the settings");
    let (call, seat) = (s.snapshot(cx).call, s.seat_is(cx));
    s.press(cx, 100, CallPanelEvent::HandsFree(false));
    assert_eq!(s.way_held(cx), CallMode::Hold, "the settings hold what the gear chose");
    assert!(config.text().contains("call_mode") && config.text().contains("hold"), "and the file says it: {}", config.text());
    assert_eq!((s.snapshot(cx).call, s.seat_is(cx), s.phase(cx)), (call, seat, Phase::Idle), "it is the same call in the same Thread, and nothing began");
    assert!(s.mic.borrow().opened.is_empty() && spoken().is_empty(), "nothing was heard or sent because of a choice");
}
