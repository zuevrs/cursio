//! Settings, Dictation, on a PC (`pc_voice.rs`): the page that a spoken conversation is set by, drawn as Windows draws it over a PC of stand-ins. No microphone is opened, no recognizer of the
//! system is made, nobody is asked and no pane of the Settings of the PC that runs the test is opened: the PC is what a test says it has (`speech::windows::tests::fake`), and the panes that the page
//! asks to open are only noted.
//!
//! What these hold: the rows that a PC has are drawn and the ones that only typed dictation reads are not; the card says where the words of the language that is set would be heard, or exactly what
//! is missing and where it is mended; the card never hears through the online recognition of Windows (that is a spoken conversation's, with a yes); and a test that is begun opens one recognizer
//! and lets go of it.

use super::dictation_try::line;
use super::keyboard_page::touch;
use super::mac_only_rows::PretendWindows;
use super::welcome_settings::narrow;
use super::*;
use crate::settings_ui::pc_voice::{Pc, Relay, hand_on};
use crate::speech::windows::tests::fake::{Fake as Machine, pc, tag};
use crate::speech::windows::{Event, Mic};
use crate::voice::call::{WINDOWS_LANGUAGE_PANE, WINDOWS_MICROPHONE_PANE, WINDOWS_SOUND_PANE, WINDOWS_SPEECH_PANE};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The page over a PC: the window that is held, the pages drawn as Windows draws them while it is, and what the page asked to open.
struct Scene {
    // Put back before the window is let go of: the flag is shared by the window tests of one run.
    _windows: PretendWindows,
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<SettingsView>,
    machine: Arc<Machine>,
    opened: Arc<Mutex<Vec<String>>>,
    /// What the thread of a capture says, to be handed to the page on the thread of the test (`pc_voice::hand_on`).
    relay: Relay,
}

impl Scene {
    fn opened(&self) -> Vec<String> {
        self.opened.lock().expect("the panes").clone()
    }
}

/// The page `Dictation` of a window of Windows, the PC being `machine` from the moment the page opens.
fn scene(cx: &mut TestAppContext, config: &str, machine: Arc<Machine>) -> Scene {
    let config = Config::parse(config).expect("a config");
    let (guard, handle, view) = settings_window(cx, Page::General, &config);
    let windows = PretendWindows::on();
    // No other test of the run has a microphone open as far as this page is told, and the PC is read for as long as it takes.
    let pc = Pc::with(machine.clone()).patient_for(Duration::from_secs(5)).counting(|| 0);
    let (opened, relay) = (pc.opened.clone(), pc.relay.clone());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.permissions_system = Box::new(pc);
            view.go(Page::Dictation, window, cx);
        })
    })
    .expect("the window is open");
    narrow(cx, handle, 900.0, 1400.0);
    Scene { _windows: windows, _guard: guard, handle, view, machine, opened, relay }
}

/// Looks again at the line of the test until `done` is true of it: what the card is told by a thread of the capture comes when that thread has run, and is handed to the page here.
fn until(cx: &mut TestAppContext, scene: &Scene, what: &str, done: impl Fn(&str) -> bool) -> String {
    let deadline = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    loop {
        hand_on(&scene.relay);
        cx.run_until_parked();
        let now = line(cx, &scene.view);
        if done(&now) {
            return now;
        }
        assert!(Instant::now() < deadline, "gave up waiting until {what}: {now}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[gpui_kit::test]
fn a_pc_has_the_page_with_its_language_microphone_voice_and_card_and_not_the_key_nor_the_rows_that_only_typed_dictation_reads(cx: &mut TestAppContext) {
    let scene = scene(cx, "", Machine::english());
    open_more(cx, scene.handle, &scene.view, dictation_page::MORE_ID);
    let boxes = narrow(cx, scene.handle, 900.0, 1400.0);
    let shown = boxes.0.keys().collect::<Vec<_>>();
    for name in ["dictation", "select-voice-language", "voice-input-open", "voice-speech-try", "dictation-test-start", "voice-device"] {
        assert!(boxes.has(name), "{name} is drawn on a PC; drawn: {shown:?}");
    }
    // A PC holds no key for talking (`hotkey::holds_the_talk_key`): a well for one would be a control that does nothing.
    for name in ["shortcut-1", "voice-mode-hold", "voice-mode-toggle", "voice-send", "voice-send-words-field", "not-on-windows-dictation"] {
        assert!(!boxes.has(name), "{name} is not drawn on a PC: no key of the system talks, and no recognizer of Windows types into a pane; drawn: {shown:?}");
    }
    let titles = cx.update(|cx| scene.view.read(cx).searchable_of(Page::Dictation).into_iter().map(|(title, ..)| title).collect::<Vec<_>>());
    assert!(titles.contains(&"On this PC") && titles.contains(&"Reply voice"), "the search finds what the page draws: {titles:?}");
    for left_out in ["Dictation key", "Key mode", "Send with Return", "Words that send"] {
        assert!(!titles.contains(&left_out), "and not {left_out}: {titles:?}");
    }
    // Reading the PC opened nothing and asked nobody.
    assert!(scene.machine.opened().is_empty() && scene.opened().is_empty());
}

#[gpui_kit::test]
fn the_key_of_dictation_is_nobodys_on_a_pc_for_it_holds_none_for_talking(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::Shortcuts, &Config::default());
    let key = Config::default().voice.key;
    let who_has = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).used_by(crate::config_edit::Shortcut::Window, &key));
    assert_eq!(who_has(cx), Some("Dictation key"), "on a Mac the key of dictation is taken, and a key that is the same is refused in its name");
    let _windows = PretendWindows::on();
    assert_eq!(who_has(cx), None, "a PC holds no key for talking and shows none, so a key that is the same is not refused in the name of a row that nobody sees");
}

#[gpui_kit::test]
fn the_card_says_where_the_words_would_be_heard_and_what_is_missing_where_they_would_not(cx: &mut TestAppContext) {
    // English is heard on this PC, by the recognizer that Windows lists.
    let english = scene(cx, "[voice]\nlanguage = \"en-US\"\n", Machine::english());
    let now = line(cx, &english.view);
    assert!(now.starts_with("dictation test: idle") && now.contains("path on-this-pc") && !now.contains("door"), "{now}");
    assert!(!drawn(cx, english.handle).has("dictation-test-door"), "nothing is missing, so there is no way to where it is mended");
    drop(english);
    // Russian where neither a recognizer on this PC nor the online dictation of Windows has it: the language is added in the settings of Windows, and the card has the way there.
    let mut facts = pc();
    facts.online.languages = vec![tag("en-US")];
    let russian = scene(cx, "[voice]\nlanguage = \"ru-RU\"\n", Machine::new(facts));
    let now = line(cx, &russian.view);
    assert!(now.contains("path unavailable") && now.contains(&format!("door {WINDOWS_LANGUAGE_PANE}")), "{now}");
    assert!(drawn(cx, russian.handle).has("dictation-test-door"));
    touch(cx, russian.handle, &russian.view, "dictation-test-door");
    assert_eq!(russian.opened(), [WINDOWS_LANGUAGE_PANE], "the way to the language settings of Windows, and no other");
    assert!(russian.machine.opened().is_empty(), "and nothing was opened to find that out");
}

#[gpui_kit::test]
fn a_language_that_only_the_online_dictation_has_is_told_so_and_is_never_heard_that_way_by_the_card(cx: &mut TestAppContext) {
    // Windows lists Russian online and has it on, and the person did not ask to stay on this PC: it is the yes that is missing, which only a spoken conversation can ask for.
    let scene = scene(cx, "[voice]\nlanguage = \"ru-RU\"\non_device = false\n", Machine::english());
    let now = line(cx, &scene.view);
    assert!(now.contains("path unavailable") && !now.contains("door"), "{now}");
    touch(cx, scene.handle, &scene.view, "dictation-test-start");
    let now = until(cx, &scene, "the card is told that it cannot", |now| now.contains("note failed"));
    assert!(now.starts_with("dictation test: idle"), "{now}");
    assert!(scene.machine.opened().is_empty(), "no recognizer was made, so nothing of the voice went anywhere");
    assert_eq!(scene.machine.released(), 0);
}

#[gpui_kit::test]
fn a_test_that_is_begun_opens_one_recognizer_shows_what_it_hears_and_lets_go_of_it(cx: &mut TestAppContext) {
    let scene = scene(cx, "[voice]\nlanguage = \"en-US\"\non_device = true\n", Machine::english());
    touch(cx, scene.handle, &scene.view, "dictation-test-start");
    until(cx, &scene, "the recognizer is open", |now| now.starts_with("dictation test: listening"));
    assert_eq!(scene.machine.opened().len(), 1, "one recognizer, and it is one on this PC");
    scene.machine.tell(Event::Listening);
    scene.machine.phrase("fix the login", 1);
    until(cx, &scene, "the words are in the card", |now| now.contains("words \"fix the login\""));
    scene.machine.when_finished(vec![Event::Ended]);
    touch(cx, scene.handle, &scene.view, "dictation-test-stop");
    let now = until(cx, &scene, "the test is over", |now| now.starts_with("dictation test: idle"));
    assert!(now.contains("words \"fix the login\""), "what was said stays in the field: {now}");
    crate::speech::windows::tests::fake::wait_until("the recognizer is let go of", || scene.machine.released() == 1);
    assert!(scene.opened().is_empty(), "nothing was sent to the Settings of Windows");
    say_nothing_more(cx, &scene);
}

/// What the recognizer says after the test is over goes to nobody: the field is as it was.
fn say_nothing_more(cx: &mut TestAppContext, scene: &Scene) {
    scene.machine.phrase("too late", 2);
    std::thread::sleep(Duration::from_millis(60));
    hand_on(&scene.relay);
    cx.run_until_parked();
    assert!(!line(cx, &scene.view).contains("too late"));
}

#[gpui_kit::test]
fn a_microphone_that_windows_refuses_is_told_in_its_words_and_the_button_is_the_way_to_where_it_is_allowed(cx: &mut TestAppContext) {
    let machine = Machine::english();
    machine.facts.lock().expect("the facts").microphone = Mic::Denied;
    *machine.refusal.lock().expect("the refusal") = Some(crate::speech::windows::Trouble::Denied);
    let scene = scene(cx, "", machine);
    let now = line(cx, &scene.view);
    assert!(now.contains(&format!("door {WINDOWS_MICROPHONE_PANE}")), "{now}");
    let boxes = drawn(cx, scene.handle);
    assert!(boxes.has("dictation-test-open") && !boxes.has("dictation-test-start"), "Start is the way to the pane where the microphone is allowed");
    touch(cx, scene.handle, &scene.view, "dictation-test-open");
    assert_eq!(scene.opened(), [WINDOWS_MICROPHONE_PANE]);
    assert!(scene.machine.opened().is_empty());
}

#[gpui_kit::test]
fn a_pc_without_an_input_sends_the_person_to_the_sound_settings_and_the_row_of_the_microphone_is_that_way_too(cx: &mut TestAppContext) {
    let machine = Machine::english();
    machine.facts.lock().expect("the facts").microphone = Mic::NoDevice;
    *machine.refusal.lock().expect("the refusal") = Some(crate::speech::windows::Trouble::NoDevice);
    let scene = scene(cx, "", machine);
    touch(cx, scene.handle, &scene.view, "dictation-test-open");
    touch(cx, scene.handle, &scene.view, "voice-input-open");
    assert_eq!(scene.opened(), [WINDOWS_SOUND_PANE, WINDOWS_SOUND_PANE], "the Sound settings of Windows, where an input is chosen or plugged in");
}

#[gpui_kit::test]
fn the_online_dictation_that_windows_has_switched_off_has_its_pane_named_by_the_card(cx: &mut TestAppContext) {
    // Only the online dictation lists Russian, and Windows has it off: that is not the person's yes to give, it is a switch of Windows.
    let mut facts = pc();
    facts.online.switched_on = Some(false);
    let scene = scene(cx, "[voice]\nlanguage = \"ru-RU\"\non_device = false\n", Machine::new(facts));
    let now = line(cx, &scene.view);
    assert!(now.contains(&format!("door {WINDOWS_SPEECH_PANE}")), "{now}");
}
