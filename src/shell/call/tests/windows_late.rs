//! A call on Windows whose PC is still being read when the person does something else. The window reads what the PC can hear before a call begins (`Shell::call_read_system`), off its own thread,
//! and the answer comes back a moment later. In that moment the person may end the call and ask again, go to another Thread, change the language or the way that the call is held in, or leave the
//! window. What comes back is the answer of the call that asked and of the settings that it asked with, and nothing else's: it opens no microphone where the person is not, none for a call that is
//! gone, and none in a language or a way that is not the one asked for last; and it never takes the voice off this PC or to another recognizer than the person chose.
//!
//! The PC is a stand-in that lists what a test says it has, and the answer is made late by stopping the window's tasks between the reading and its delivery (`until_read`). No microphone of the PC is
//! opened, nothing is asked of Windows, and no real settings file is touched (`ScratchConfig`). What this cannot say is how long a real PC takes to answer, or what a real recognizer does with a
//! microphone that was opened a moment too early.

use super::gear::ScratchConfig;
use super::windows::{Asked, heard_nothing, intro_of, is_on, on_a_pc, online_ok, over_windows, pc_reading};
use super::*;
use crate::config::{CallMode, VoiceRecognizer};
use crate::speech::windows::Mic;
use crate::speech::windows::tests::fake::{Fake, pc};
use crate::voice::turns::{Fix, Mode, chosen_lack, ready_from};

impl Scene {
    /// The Thread of `pane` asks the window for a conversation, as its wave does at either width of the bar and as the rows of its menu do (`ChatEvent::Converse` reaches the window as this event), and
    /// nothing runs after it: the window has asked for the PC to be read, and the answer is not waited for.
    fn late_asks(&self, cx: &mut TestAppContext, pane: PaneId, hands_free: bool) {
        cx.update(|cx| {
            let local = self.o.shell.read(cx).local();
            local.update(cx, |_, cx| cx.emit(WorkspaceEvent::Converse { pane, hands_free }));
        });
    }

    /// Something is done in the window, and nothing runs after it either.
    fn late_does(&self, cx: &mut TestAppContext, what: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>)) {
        self.o.handle.update(cx, |_, window, cx| self.o.shell.update(cx, |shell, cx| what(shell, window, cx))).expect("the window is open");
    }

    /// The person goes to the Thread of `pane`, and nothing runs after it.
    fn late_goes_to(&self, cx: &mut TestAppContext, pane: PaneId) {
        self.late_does(cx, move |shell, window, cx| {
            shell.local().update(cx, |workspace, cx| workspace.voice_show(pane, window, cx));
        });
    }
}

/// The window's tasks run until the PC has been read `reads` times in all, and not one task further: the answer of the last reading is made, and is on its way to the window.
fn until_read(cx: &mut TestAppContext, asked: &Asked, reads: usize) {
    for _ in 0..500 {
        if asked.lock().expect("what was asked").len() >= reads {
            return;
        }
        cx.executor().tick();
    }
    panic!("the PC was not read {reads} times");
}

fn reads_of(asked: &Asked) -> Vec<(String, bool, bool)> {
    asked.lock().expect("what was asked").clone()
}

/// What the person's settings hold for the way that the next call begins in.
fn chosen_way(s: &Scene, cx: &mut TestAppContext) -> CallMode {
    s.o.shell.read_with(cx, |shell, _| shell.config.voice.call_mode)
}

/// A window that the app counts as not in front, for as long as this is held.
struct Behind;

impl Behind {
    fn held() -> Behind {
        crate::notify::pretend_active(Some(false));
        Behind
    }
}

impl Drop for Behind {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

// ---- the call that asked is the call that is answered ----------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn an_answer_on_its_way_when_the_call_was_put_away_is_not_the_next_calls_and_the_next_call_listens_once(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let asked = on_a_pc(&s, cx, pc(), "en-US", true);
    s.set_time(0);
    s.go_to(cx, PANE);
    s.late_asks(cx, PANE, true);
    assert_eq!(intro_of(&s, cx).0, Where::Checking, "the strip says that the PC is being read");
    until_read(cx, &asked, 1);
    assert!(heard_nothing(&s), "the answer is made and has not come: nothing is open");
    // The person puts the call away while the answer is on its way, and asks again at once.
    s.press(cx, 50, CallPanelEvent::Close);
    assert_eq!(s.seat_is(cx), None);
    assert!(heard_nothing(&s), "the answer that was on its way found nobody to open anything for");
    s.late_asks(cx, PANE, true);
    until_read(cx, &asked, 2);
    assert!(heard_nothing(&s), "the second answer is on its way too, and nothing is open yet");
    cx.run_until_parked();
    assert!(is_on(&s, cx), "the second asking began its own call");
    assert_eq!(s.mic.borrow().opened.len(), 1, "one microphone, for the call that is on");
    assert_eq!(reads_of(&asked).len(), 2, "each asking read the PC once");
}

#[gpui_kit::test]
fn an_answer_that_names_another_call_is_nobodys(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let asked = on_a_pc(&s, cx, pc(), "en-US", true);
    s.set_time(0);
    s.go_to(cx, PANE);
    s.late_asks(cx, PANE, true);
    until_read(cx, &asked, 1);
    // What an earlier call's reading would say, if it came: the seat that it names is not the one that waits.
    s.late_does(cx, |shell, window, cx| {
        let seat = shell.talk.seat.as_ref().map_or(0, |seat| seat.number);
        let earlier = shell.call_read_for(seat + 100);
        shell.call_system_read(&earlier, ready_from(&pc(), "en-US", true, false), window, cx);
    });
    assert_eq!(intro_of(&s, cx).0, Where::Checking, "the call that waits still waits for its own answer");
    assert!(heard_nothing(&s));
    cx.run_until_parked();
    assert!(is_on(&s, cx), "and its own answer begins it");
    assert_eq!(s.mic.borrow().opened.len(), 1);
}

// ---- where the person is when the answer comes -----------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_hands_free_call_whose_thread_was_left_while_the_pc_was_read_opens_no_microphone_when_the_answer_comes(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.thread(cx, OTHER);
    let asked = on_a_pc(&s, cx, pc(), "en-US", true);
    s.set_time(0);
    s.go_to(cx, PANE);
    s.late_asks(cx, PANE, true);
    until_read(cx, &asked, 1);
    // The person goes to the other Thread before the answer comes.
    s.late_goes_to(cx, OTHER);
    cx.run_until_parked();
    assert!(s.mic.borrow().opened.is_empty(), "nothing is listened to where the person cannot see that it is, not for a moment");
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive), "the call stands still while its Thread is not in front");
    // Back at its Thread, it does not go on by itself: the person resumes it, and only then does it listen.
    s.go_to(cx, PANE);
    s.at(cx, 300);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    assert!(s.mic.borrow().opened.is_empty());
    s.press(cx, 400, CallPanelEvent::Resume);
    s.at(cx, 500);
    assert_eq!(s.phase(cx), Phase::Listening, "the person resumed it");
    assert_eq!(s.mic.borrow().opened.len(), 1);
}

#[gpui_kit::test]
fn a_hands_free_call_whose_window_was_not_in_front_when_the_pc_answered_opens_no_microphone(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let asked = on_a_pc(&s, cx, pc(), "en-US", true);
    s.set_time(0);
    s.go_to(cx, PANE);
    s.late_asks(cx, PANE, true);
    until_read(cx, &asked, 1);
    {
        let _behind = Behind::held();
        cx.run_until_parked();
        assert!(s.mic.borrow().opened.is_empty(), "nothing is listened to behind the person's back, not for a moment");
        assert_eq!(s.phase(cx), Phase::Paused(Pause::Inactive));
    }
    s.at(cx, 300);
    assert!(s.mic.borrow().opened.is_empty(), "coming back does not begin the listening by itself");
    s.press(cx, 400, CallPanelEvent::Resume);
    s.at(cx, 500);
    assert_eq!((s.phase(cx), s.mic.borrow().opened.len()), (Phase::Listening, 1));
}

// ---- what the person changed while the PC was read ---------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_language_changed_while_the_pc_was_read_is_read_again_and_nothing_is_heard_for_the_one_asked_before(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let asked = on_a_pc(&s, cx, pc(), "en-US", true);
    s.set_time(0);
    s.go_to(cx, PANE);
    s.late_asks(cx, PANE, true);
    until_read(cx, &asked, 1);
    // The person sets another language before the answer for English comes.
    s.o.shell.update(cx, |shell, _| shell.config.voice.language = "ru-RU".to_string());
    cx.run_until_parked();
    assert!(!is_on(&s, cx), "the answer for English is not the answer for Russian: no call begins on it");
    assert_eq!(reads_of(&asked), vec![("en-US".to_string(), true, false), ("ru-RU".to_string(), true, false)], "the PC was read again, for the language that is set now");
    let (place, lack) = intro_of(&s, cx);
    assert_eq!((place, lack.map(|lack| lack.fix)), (Where::Nowhere, Some(Fix::OwnSettings)), "a PC with no Russian of its own says so, and does not go online for it");
    assert!(heard_nothing(&s), "nothing was opened");
}

#[gpui_kit::test]
fn a_lack_that_comes_late_for_a_language_that_was_changed_does_not_keep_a_call_that_can_be_heard(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let asked = on_a_pc(&s, cx, pc(), "ja-JP", true);
    s.set_time(0);
    s.go_to(cx, PANE);
    s.late_asks(cx, PANE, true);
    until_read(cx, &asked, 1);
    s.o.shell.update(cx, |shell, _| shell.config.voice.language = "en-US".to_string());
    cx.run_until_parked();
    assert_eq!(reads_of(&asked), vec![("ja-JP".to_string(), true, false), ("en-US".to_string(), true, false)]);
    assert!(is_on(&s, cx), "what is set now can be heard, and the call begins on the answer for it");
    assert_eq!(s.mic.borrow().opened.len(), 1);
    assert_eq!(s.mic.borrow().languages, vec!["en-US".to_string()], "and it listens in the language that is set");
}

#[gpui_kit::test]
fn a_recognizer_chosen_on_this_computer_while_the_pc_was_read_is_told_at_once_and_the_pc_is_not_read_for_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let asked = on_a_pc(&s, cx, pc(), "en-US", true);
    s.set_time(0);
    s.go_to(cx, PANE);
    s.late_asks(cx, PANE, true);
    until_read(cx, &asked, 1);
    s.o.shell.update(cx, |shell, _| shell.config.voice.recognizer = VoiceRecognizer::Local);
    cx.run_until_parked();
    let (place, lack) = intro_of(&s, cx);
    let told = chosen_lack(VoiceRecognizer::Local).expect("the one on this computer does not hear calls yet");
    assert_eq!((place, lack.map(|lack| lack.words)), (Where::Nowhere, Some(told.words)), "the person is told what they chose, and no other recognizer takes its place");
    assert_eq!(reads_of(&asked).len(), 1, "nothing of the system was read for it");
    assert!(heard_nothing(&s));
}

#[gpui_kit::test]
fn a_yes_to_hearing_online_does_not_outlive_a_change_to_stay_on_this_pc_made_before_the_answer_came(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let devices = over_windows(&s, cx, Fake::english(), "ru-RU");
    let (reading, asked) = pc_reading(pc());
    s.o.shell.update(cx, |shell, _| {
        shell.talk.reading = Some(reading);
        shell.config.voice.on_device = false;
    });
    s.set_time(0);
    s.go_to(cx, PANE);
    s.late_asks(cx, PANE, true);
    cx.run_until_parked();
    assert_eq!(intro_of(&s, cx).1.map(|lack| lack.fix), Some(Fix::Consent), "Russian is heard only by Windows' online dictation, which is not allowed yet");
    // The person says yes, and the PC is read again under it; before that answer comes they ask to stay on this PC.
    s.late_does(cx, |shell, window, cx| shell.call_panel_does(&CallPanelEvent::AllowOnline, window, cx));
    until_read(cx, &asked, 2);
    s.o.shell.update(cx, |shell, _| shell.config.voice.on_device = true);
    cx.run_until_parked();
    assert!(online_ok(&s, cx), "the yes was given, for this run");
    assert!(!is_on(&s, cx), "the answer for the yes does not begin a call that was asked to stay on this PC");
    let reads = reads_of(&asked);
    assert_eq!(reads.last(), Some(&("ru-RU".to_string(), true, true)), "the PC was read again for what is asked now: staying on it, with the yes: {reads:?}");
    assert_eq!(intro_of(&s, cx).1.map(|lack| lack.fix), Some(Fix::OwnSettings), "and the way out is the person's own setting");
    assert!(devices.pc.opened().is_empty(), "no recognizer of the PC was opened, and nothing went online");
}

// ---- the way the call is begun in, and the retry after a refusal ---------------------------------------------------------------------------------------

#[gpui_kit::test]
fn hold_to_talk_chosen_while_the_pc_is_read_is_the_way_the_call_begins_in_and_nothing_listens(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let config = ScratchConfig::held();
    // Choosing a call mode reloads the file. Keep the simulated PC's language there too, so the
    // mode is the only setting that changes, independent of the test computer's keyboard layout.
    s.late_does(cx, |shell, window, cx| {
        use crate::config_edit::Pick;
        assert!(shell.picks(&[Pick::DictationLanguage("en-US".into()), Pick::DictationOnDevice(true)], window, cx));
    });
    let asked = on_a_pc(&s, cx, pc(), "en-US", true);
    s.set_time(0);
    s.go_to(cx, PANE);
    s.late_asks(cx, PANE, true);
    until_read(cx, &asked, 1);
    // The wave began it hands-free; the person chooses Hold to talk in the menu before the answer comes.
    s.late_asks(cx, PANE, false);
    cx.run_until_parked();
    let shown = s.snapshot(cx);
    assert_eq!((shown.mode, shown.phase), (Mode::PushToTalk, Phase::Idle), "the way that was asked for last is the way that it begins in");
    assert!(s.mic.borrow().opened.is_empty(), "by the key, nothing listens");
    assert_eq!(chosen_way(&s, cx), CallMode::Hold, "and that is the way of the next call");
    assert!(config.text().contains("hold"), "{}", config.text());
    assert_eq!(reads_of(&asked).len(), 1, "the second asking did not read the PC again: the call that waits was asked for already");
}

#[gpui_kit::test]
fn hands_free_chosen_while_the_pc_is_read_over_a_call_by_the_key_listens_when_the_answer_comes(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    let asked = on_a_pc(&s, cx, pc(), "en-US", true);
    s.set_time(0);
    s.go_to(cx, PANE);
    s.late_asks(cx, PANE, false);
    until_read(cx, &asked, 1);
    s.late_asks(cx, PANE, true);
    cx.run_until_parked();
    let shown = s.snapshot(cx);
    assert_eq!((shown.mode, shown.phase), (Mode::HandsFree, Phase::Listening), "it was asked for hands-free last, so it listens from its first moment");
    assert_eq!(s.mic.borrow().opened.len(), 1);
    assert_eq!(chosen_way(&s, cx), CallMode::HandsFree);
}

/// A PC whose microphone Windows refuses, and the same PC once the person has allowed it in Windows' Privacy settings: what each was asked, and the reading of the second, to put where the first was.
fn refused_then_allowed(s: &Scene, cx: &mut TestAppContext) -> (Asked, Asked, Reading) {
    let mut refused = pc();
    refused.microphone = Mic::Denied;
    let first = on_a_pc(s, cx, refused, "en-US", true);
    let (reading, second) = pc_reading(pc());
    (first, second, reading)
}

#[gpui_kit::test]
fn a_hands_free_call_that_was_refused_late_begins_on_the_next_asking_and_hears_a_phrase_once(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let _config = ScratchConfig::held();
    let (refused, allowed, mended) = refused_then_allowed(&s, cx);
    s.set_time(0);
    s.go_to(cx, PANE);
    s.late_asks(cx, PANE, true);
    until_read(cx, &refused, 1);
    cx.run_until_parked();
    assert_eq!(intro_of(&s, cx).1.map(|lack| lack.fix), Some(Fix::Microphone), "Windows refuses the microphone, and the strip says which page mends it");
    assert!(heard_nothing(&s), "nothing was opened for a refusal");
    // The person puts it away, allows the microphone in Windows, and asks again.
    s.press(cx, 100, CallPanelEvent::Close);
    assert_eq!(s.seat_is(cx), None);
    s.o.shell.update(cx, |shell, _| shell.talk.reading = Some(mended));
    s.late_asks(cx, PANE, true);
    until_read(cx, &allowed, 1);
    assert!(heard_nothing(&s), "the answer is on its way, and nothing is open yet");
    cx.run_until_parked();
    assert!(is_on(&s, cx));
    assert_eq!(s.mic.borrow().opened.len(), 1, "it listens from its first moment, once");
    s.hears(WORDS);
    s.at(cx, 1500);
    s.at(cx, 2800);
    s.at(cx, 4900);
    s.said(WORDS);
    s.at(cx, 5000);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the phrase after the retry went once, whole");
    assert_eq!(s.mic.borrow().opened.len(), 1, "with one microphone for all of it");
}

#[gpui_kit::test]
fn a_call_by_the_key_that_was_refused_late_is_asked_for_again_in_the_way_the_person_chose_and_hears_a_talk_once(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let _config = ScratchConfig::held();
    let (refused, allowed, mended) = refused_then_allowed(&s, cx);
    s.set_time(0);
    s.go_to(cx, PANE);
    // The person chose Hold to talk at the menu.
    s.late_asks(cx, PANE, false);
    until_read(cx, &refused, 1);
    cx.run_until_parked();
    assert_eq!(intro_of(&s, cx).1.map(|lack| lack.fix), Some(Fix::Microphone));
    assert!(heard_nothing(&s));
    assert_eq!(chosen_way(&s, cx), CallMode::Hold, "the choice stands after a refusal");
    s.press(cx, 100, CallPanelEvent::Close);
    s.o.shell.update(cx, |shell, _| shell.talk.reading = Some(mended));
    // The wave asks as the settings say: the next explicit start is by the key, not hands-free.
    let way = chosen_way(&s, cx).is_hands_free();
    s.late_asks(cx, PANE, way);
    until_read(cx, &allowed, 1);
    cx.run_until_parked();
    let shown = s.snapshot(cx);
    assert_eq!((shown.mode, shown.phase), (Mode::PushToTalk, Phase::Idle), "the held key is still the person's choice");
    assert!(s.mic.borrow().opened.is_empty(), "nothing listens until the button is held");
    s.press(cx, 1000, CallPanelEvent::TalkDown);
    s.hears(WORDS);
    s.at(cx, 1400);
    s.press(cx, 2500, CallPanelEvent::TalkUp);
    s.said(WORDS);
    s.at(cx, 2600);
    assert_eq!(spoken(), vec![WORDS.to_string()], "what was said after the retry went once, whole");
    assert_eq!(s.mic.borrow().opened.len(), 1);
}
