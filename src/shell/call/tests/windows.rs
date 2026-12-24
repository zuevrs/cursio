//! The window around a spoken conversation on Windows: the PC is read before one begins, what is missing is said with the one page of the Settings of Windows that mends it, a yes to hearing
//! online is asked for in words and is kept in memory only, a PC names no key for talking (none of the system's reaches a conversation there; what a script presses is a toggle), and a whole turn goes
//! from the button to the voice of Windows with each of the three agents, in English and in Russian. Every device is a stand-in: the PC lists what a test says it has, the recognizer hears what the
//! test tells it and the voice of Windows says nothing aloud.
//! What this cannot say is how a real microphone, recognizer and voice behave: that is the report's list of what needs the hardware.

use super::*;
use crate::speech::windows::tests::fake::{Fake, pc, recognizer, wait_until};
use crate::speech::windows::{Event as PcEvent, Facts, Mic, Takes, WindowsMic};
use crate::testkit::pc_keys::as_a_pc;
use crate::voice::turns::{Fix, WindowsInput, WindowsStandIn, ready_from};
use std::sync::{Arc, Mutex};

/// What the window asked of a PC, a row for each reading: the language that was asked for, whether the person asked to stay on this PC, and whether they said yes to hearing online.
pub(super) type Asked = Arc<Mutex<Vec<(String, bool, bool)>>>;

/// The PC as `facts` say it is, read as the window reads one: nothing is opened or asked of anybody, and what each reading was asked is kept.
pub(super) fn pc_reading(facts: Facts) -> (Reading, Asked) {
    let asked: Asked = Arc::default();
    let seen = Arc::clone(&asked);
    let reading: Reading = Arc::new(move |language, on_device, online| {
        seen.lock().expect("what was asked").push((language.to_string(), on_device, online));
        ready_from(&facts, language, on_device, online)
    });
    (reading, asked)
}

/// The window reads a PC that is as `facts` say, with the language and the staying on this PC that the person set for the voice.
pub(super) fn on_a_pc(s: &Scene, cx: &mut TestAppContext, facts: Facts, language: &str, on_device: bool) -> Asked {
    let (reading, asked) = pc_reading(facts);
    s.o.shell.update(cx, |shell, _| {
        shell.talk.reading = Some(reading);
        shell.config.voice.language = language.to_string();
        shell.config.voice.on_device = on_device;
    });
    asked
}

/// A PC that has a desktop recognizer for Russian as well as for English.
fn pc_with_russian() -> Arc<Fake> {
    let mut facts = pc();
    facts.offline.push(recognizer("MS-1049-80-DESK", &["ru-RU", "ru"], Takes::Dictation));
    Fake::new(facts)
}

/// What the strip says before a conversation: where the voice would be recognized, and what is missing.
pub(super) fn intro_of(s: &Scene, cx: &mut TestAppContext) -> (Where, Option<Lack>) {
    match s.model(cx).what {
        What::Intro { place, lack, .. } => (place, lack),
        #[cfg(target_os = "macos")]
        What::Direct { .. } => panic!("a local conversation cannot become a Codex preview"),
        What::Call { .. } => panic!("the conversation began"),
    }
}

pub(super) fn is_on(s: &Scene, cx: &mut TestAppContext) -> bool {
    matches!(s.model(cx).what, What::Call { .. })
}

pub(super) fn heard_nothing(s: &Scene) -> bool {
    s.mic.borrow().opened.is_empty() && s.mic.borrow().asked == 0
}

pub(super) fn online_ok(s: &Scene, cx: &mut TestAppContext) -> bool {
    s.o.shell.read_with(cx, |shell, _| shell.talk.online_ok)
}

fn names_in(folder: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

// ---- a PC that is read before a conversation ----------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_pc_that_can_hear_is_read_before_a_conversation_and_the_conversation_begins_by_itself(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let asked = on_a_pc(&s, cx, pc(), "en-US", true);
    s.begin(cx, false);
    assert!(is_on(&s, cx), "it was read and the conversation is on");
    assert_eq!(*asked.lock().expect("what was asked"), vec![("en-US".to_string(), true, false)], "the PC was read once: for the language that is set, staying on this PC, with no yes to hearing online");
    assert!(heard_nothing(&s), "reading a PC opens no microphone and asks the system for nothing");
    assert_eq!(s.phase(cx), Phase::Idle);
}

#[gpui_kit::test]
fn the_first_conversation_on_a_pc_says_where_the_voice_is_recognized_and_waits_for_the_persons_yes(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", false);
    on_a_pc(&s, cx, pc(), "en-US", true);
    s.begin(cx, false);
    assert_eq!(intro_of(&s, cx), (Where::OnThisPc, None), "the voice stays on this PC, and nothing is missing");
    assert!(!call::intro_seen_in(&s.folder), "it is not marked as read until it was");
    assert!(heard_nothing(&s), "no microphone was opened or asked for");
    s.press(cx, 100, CallPanelEvent::Begin);
    assert!(is_on(&s, cx), "the person's yes begins it");
    assert!(call::intro_seen_in(&s.folder));
    assert!(heard_nothing(&s), "and it listens to nothing until the button is held");
}

// ---- what is missing, and the one thing that mends it ---------------------------------------------------------------------------------------------

/// A PC that lacks something: the strip says so with the words of the lack, nothing begins on any press, nothing is listened for, the Thread is told nothing, and the one button that mends it opens the
/// page of the Settings of Windows that is its own.
fn a_lack_is_told(cx: &mut TestAppContext, facts: Facts, language: &str, on_device: bool, fix: Fix, pane: &str) {
    let s = scene(cx, "Claude Code", true);
    on_a_pc(&s, cx, facts, language, on_device);
    s.begin(cx, false);
    let (place, lack) = intro_of(&s, cx);
    let lack = lack.expect("what is missing is said");
    assert_eq!((place, lack.fix), (Where::Nowhere, fix), "{}", lack.words);
    assert!(!lack.words.trim().is_empty());
    s.press(cx, 100, CallPanelEvent::Begin);
    s.press(cx, 150, CallPanelEvent::TalkDown);
    s.press(cx, 200, CallPanelEvent::TalkUp);
    assert!(matches!(s.model(cx).what, What::Intro { .. }), "no conversation begins on what is missing");
    assert!(heard_nothing(&s), "nothing was opened or asked for");
    assert_eq!(cx.opened_url(), None, "nothing is opened by saying what is missing");
    as_a_pc(|| s.press(cx, 300, CallPanelEvent::OpenAccess));
    assert_eq!(cx.opened_url().as_deref(), Some(pane), "the page of Windows that mends it, and no other");
    s.press(cx, 400, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None, "the person put it away");
    assert!(spoken().is_empty() && ChatView::said_so().is_empty(), "the Thread was told nothing: typing in it goes on as it did");
}

#[gpui_kit::test]
fn a_language_that_neither_the_pc_nor_online_dictation_has_is_said_with_the_page_that_adds_it(cx: &mut TestAppContext) {
    a_lack_is_told(cx, pc(), "ja-JP", true, Fix::Languages, call::WINDOWS_LANGUAGE_PANE);
}

#[gpui_kit::test]
fn a_microphone_that_windows_refuses_is_said_with_the_page_of_its_privacy_settings(cx: &mut TestAppContext) {
    let mut facts = pc();
    facts.microphone = Mic::Denied;
    a_lack_is_told(cx, facts, "en-US", true, Fix::Microphone, call::WINDOWS_MICROPHONE_PANE);
}

#[gpui_kit::test]
fn a_pc_with_no_input_is_said_with_the_page_of_its_sound_settings(cx: &mut TestAppContext) {
    let mut facts = pc();
    facts.microphone = Mic::NoDevice;
    a_lack_is_told(cx, facts, "en-US", true, Fix::Sound, call::WINDOWS_SOUND_PANE);
}

#[gpui_kit::test]
fn online_dictation_that_windows_has_switched_off_is_said_with_the_page_of_its_speech_settings(cx: &mut TestAppContext) {
    let mut facts = pc();
    facts.online.switched_on = Some(false);
    a_lack_is_told(cx, facts, "ru-RU", false, Fix::OnlineSwitch, call::WINDOWS_SPEECH_PANE);
}

#[gpui_kit::test]
fn russian_on_a_pc_that_stays_on_this_pc_and_has_no_russian_is_said_with_the_settings_of_cursio_and_never_goes_online(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    let asked = on_a_pc(&s, cx, pc(), "ru-RU", true);
    s.begin(cx, false);
    let (place, lack) = intro_of(&s, cx);
    let lack = lack.expect("what is missing is said");
    assert_eq!((place, lack.fix), (Where::Nowhere, Fix::OwnSettings), "the way out is the person's own setting, in Cursio's Settings");
    assert!(lack.words.contains("ru-RU") && lack.words.contains("turn off On this PC"), "{}", lack.words);
    let reads = asked.lock().expect("what was asked").clone();
    assert!(reads.iter().all(|(_, on_device, online)| *on_device && !online), "the PC was read staying on it and with no yes: {reads:?}");
    // A yes that nothing asked for is nobody's: the strip did not ask for one, and staying on this PC is the person's own word.
    s.press(cx, 100, CallPanelEvent::AllowOnline);
    assert!(!online_ok(&s, cx), "no yes was given");
    assert_eq!(asked.lock().expect("what was asked").len(), reads.len(), "and the PC was not read again for it");
    assert_eq!(intro_of(&s, cx).1.map(|lack| lack.fix), Some(Fix::OwnSettings));
    assert!(heard_nothing(&s));
}

// ---- hearing online, which is never begun without a yes -----------------------------------------------------------------------------------------

#[gpui_kit::test]
fn russian_that_only_windows_online_dictation_hears_is_asked_for_and_the_yes_is_kept_in_memory_only(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let asked = on_a_pc(&s, cx, pc(), "ru-RU", false);
    let set = s.o.shell.read_with(cx, |shell, _| shell.config.voice.clone());
    let files = names_in(&s.folder);
    s.begin(cx, false);
    let (place, lack) = intro_of(&s, cx);
    let lack = lack.expect("the question is asked");
    assert_eq!((place, lack.fix), (Where::Nowhere, Fix::Consent));
    assert!(lack.words.contains("Microsoft"), "the person is told where the voice would go: {}", lack.words);
    assert_eq!(*asked.lock().expect("what was asked"), vec![("ru-RU".to_string(), false, false)], "it was read with no yes: nothing online was counted");
    assert!(heard_nothing(&s) && !online_ok(&s, cx), "nothing was opened, and nothing was said yes to");
    s.press(cx, 100, CallPanelEvent::AllowOnline);
    assert!(is_on(&s, cx), "with the yes the conversation begins");
    assert_eq!(asked.lock().expect("what was asked").last(), Some(&("ru-RU".to_string(), false, true)), "the PC was read again, with the yes");
    assert!(online_ok(&s, cx), "it is held for this run of the window");
    assert_eq!(s.o.shell.read_with(cx, |shell, _| shell.config.voice.clone()), set, "it is written to no setting");
    assert_eq!(names_in(&s.folder), files, "and to no file");
    assert!(heard_nothing(&s), "and nothing is listened to until the button is held");
}

#[gpui_kit::test]
fn a_yes_that_comes_when_no_conversation_asked_for_it_is_nobodys(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    on_a_pc(&s, cx, pc(), "ru-RU", false);
    s.press(cx, 100, CallPanelEvent::AllowOnline);
    assert!(!online_ok(&s, cx), "with no conversation there is nothing to say yes to");
    s.begin(cx, false);
    s.press(cx, 200, CallPanelEvent::End);
    s.press(cx, 300, CallPanelEvent::AllowOnline);
    assert!(!online_ok(&s, cx), "a press that comes late, after the question went, says nothing either");
    assert!(heard_nothing(&s));
}

#[test]
fn a_new_run_of_the_window_asks_again() {
    assert!(!Talk::default().online_ok, "the yes was kept in memory only: a window that starts has none");
}

// ---- the key of a PC ----------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_pc_names_no_key_for_talking_in_what_the_strip_is_given_and_a_mac_names_its_own(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    let key_words = |cx: &mut TestAppContext| s.o.shell.update(cx, |shell, _| shell.call_key_words());
    assert!(!key_words(cx).is_empty(), "a Mac holds the key of dictation for its conversations, and the strip names it");
    assert_eq!(as_a_pc(|| key_words(cx)), "", "a PC holds no key for them (`shell/place.rs`), so the strip names the button and no key that would do nothing");
    assert!(as_a_pc(|| s.o.shell.update(cx, |shell, _| shell.call_key_toggles())), "and what a key would be, if one were pressed there, is a toggle: Windows tells only that it went down");
}

// What a script can press on a PC (the shell takes a key as `voice_key`, and none of the system's reaches it there): the key is a toggle, and a button is held.
#[gpui_kit::test]
fn on_a_pc_the_key_is_pressed_to_begin_and_pressed_again_to_send_and_a_release_that_comes_is_nobodys(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    as_a_pc(|| s.key(cx, 1000, true));
    assert_eq!(s.phase(cx), Phase::Listening, "the first press opens the microphone");
    assert_eq!(s.mic.borrow().opened.len(), 1);
    s.hears(WORDS);
    s.at(cx, 1400);
    as_a_pc(|| s.key(cx, 1500, false));
    assert_eq!(s.phase(cx), Phase::Listening, "Windows tells nothing of a key coming up, and if something did it would change nothing");
    as_a_pc(|| s.key(cx, 2500, true));
    s.said(WORDS);
    s.at(cx, 2600);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the second press hands the words over, once");
    assert_eq!(s.mic.borrow().opened.len(), 1, "and no second microphone was opened for it");
}

#[gpui_kit::test]
fn on_a_pc_the_button_of_the_strip_is_held_and_let_go_as_it_is_on_a_mac(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    as_a_pc(|| s.press(cx, 1000, CallPanelEvent::TalkDown));
    assert_eq!(s.phase(cx), Phase::Listening);
    s.hears(WORDS);
    s.at(cx, 1400);
    as_a_pc(|| s.press(cx, 2000, CallPanelEvent::TalkUp));
    s.said(WORDS);
    s.at(cx, 2100);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the words went when the button was let go");
}

// ---- a whole turn over the stand-ins of Windows ---------------------------------------------------------------------------------------------------

/// The Windows voice over a stand-in for SAPI, the recognizer of a PC, and the PC that the window reads: put where the window looks for its devices.
pub(super) struct Devices {
    pub(super) pc: Arc<Fake>,
    voice: WindowsStandIn,
}

pub(super) fn over_windows(s: &Scene, cx: &mut TestAppContext, pc: Arc<Fake>, language: &str) -> Devices {
    let (speaker, voice) = WindowsStandIn::new();
    let facts = pc.facts.lock().expect("the facts").clone();
    let (reading, _) = pc_reading(facts);
    let turns = Turns::new(Box::new(WindowsInput::over(WindowsMic::with(pc.clone()))), speaker);
    s.o.shell.update(cx, |shell, _| {
        shell.talk.devices = Some(turns);
        shell.talk.reading = Some(reading);
        shell.config.voice.language = language.to_string();
    });
    voice.settle();
    Devices { pc, voice }
}

/// The window looks at its devices, a millisecond of its own time at a time, until `done` says so: the threads of a capture and of the voice run in real time, and a state is waited for.
fn looks_until(s: &Scene, cx: &mut TestAppContext, ms: &mut u64, what: &str, mut done: impl FnMut(&Scene, &mut TestAppContext) -> bool) {
    wait_until(what, || {
        *ms += 1;
        s.at(cx, *ms);
        done(s, cx)
    });
}

/// What is said in one turn, in which language, what the agent answers, and the voice of Windows that is to say the answer.
struct Turn {
    language: &'static str,
    said: &'static str,
    reply: &'static str,
    voice: &'static str,
}

const IN_ENGLISH: Turn = Turn { language: "en-US", said: "Fix the parser.", reply: "The fix is in the parser. Nothing else changed.", voice: "en-us-david" };
const IN_RUSSIAN: Turn = Turn { language: "ru-RU", said: "Исправь разбор.", reply: "Исправил разбор. Больше ничего не менялось.", voice: "ru-ru-irina" };

/// The person holds the button of the strip and says what `turn` says, the PC hears it, the Thread is handed it once and takes it, the agent answers in its own pieces, and the voice of Windows says the reply once,
/// with the voice that the turn names. Nothing listens while it is said.
fn a_whole_turn_on_windows(cx: &mut TestAppContext, who: &str, agent: Agent, pc: Arc<Fake>, turn: Turn) {
    let Turn { language, said, reply, voice } = turn;
    let s = scene(cx, who, true);
    let devices = over_windows(&s, cx, pc, language);
    s.begin(cx, false);
    assert!(is_on(&s, cx), "{who}: the PC was read and the conversation is on");
    assert!(devices.pc.opened().is_empty(), "{who}: beginning a conversation opens no recognizer");
    let mut ms = 1000;
    as_a_pc(|| s.press(cx, ms, CallPanelEvent::TalkDown));
    looks_until(&s, cx, &mut ms, "the recognizer is open", |_, _| devices.pc.opened().len() == 1);
    devices.pc.tell(PcEvent::Listening);
    devices.pc.phrase(said, 1);
    looks_until(&s, cx, &mut ms, "the words are on the screen", |s, cx| s.snapshot(cx).words == said);
    ms += 900;
    devices.pc.when_finished(vec![PcEvent::Ended]);
    as_a_pc(|| s.press(cx, ms, CallPanelEvent::TalkUp));
    looks_until(&s, cx, &mut ms, "the words go to the Thread", |_, _| !spoken().is_empty());
    assert_eq!(spoken(), vec![said.to_string()], "{who}: what was said went to the Thread, once and whole");
    let told = ChatView::said_so();
    assert!(matches!(told.as_slice(), [Input::Say { text, files }] if text == said && files.is_empty()), "{who}: by the Thread's own way, as final text only: {told:?}");
    assert_eq!(s.phase(cx), Phase::Sending, "{who}: the line has not yet said that it took them");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, ms + 100);
    s.a_turn(cx, agent, said, reply);
    looks_until(&s, cx, &mut ms, "the voice has the reply", |s, cx| s.phase(cx) == Phase::Speaking);
    assert_eq!(devices.voice.said(), vec![reply.to_string()], "{who}: the reply is said once, and all of it");
    assert_eq!(devices.voice.voices_said_with(), vec![Some(voice.to_string())], "{who}");
    for _ in 0..5 {
        ms += 500;
        s.at(cx, ms);
    }
    assert_eq!(devices.pc.opened().len(), 1, "{who}: nothing listens while the voice is on");
    assert_eq!(s.phase(cx), Phase::Speaking, "{who}");
    devices.voice.finish();
    looks_until(&s, cx, &mut ms, "the conversation knows that the voice is done", |s, cx| s.phase(cx) == Phase::Idle);
    ms += 20_000;
    s.at(cx, ms);
    assert_eq!(devices.pc.opened().len(), 1, "{who}: push to talk does not listen again by itself");
    assert_eq!(spoken().len(), 1, "{who}: one message in all");
    s.press(cx, ms + 100, CallPanelEvent::End);
    wait_until("the recognizer is let go of", || devices.pc.released() == 1);
}

#[gpui_kit::test]
fn a_turn_with_claude_code_goes_from_the_button_to_the_voice_of_windows(cx: &mut TestAppContext) {
    a_whole_turn_on_windows(cx, AGENTS[0].0, AGENTS[0].1, Fake::english(), IN_ENGLISH);
}

#[gpui_kit::test]
fn a_turn_with_codex_goes_from_the_button_to_the_voice_of_windows(cx: &mut TestAppContext) {
    a_whole_turn_on_windows(cx, AGENTS[1].0, AGENTS[1].1, Fake::english(), IN_ENGLISH);
}

#[gpui_kit::test]
fn a_turn_with_omp_goes_from_the_button_to_the_voice_of_windows(cx: &mut TestAppContext) {
    a_whole_turn_on_windows(cx, AGENTS[2].0, AGENTS[2].1, Fake::english(), IN_ENGLISH);
}

#[gpui_kit::test]
fn a_turn_in_russian_goes_from_the_button_to_the_russian_voice_of_windows_with_no_network(cx: &mut TestAppContext) {
    a_whole_turn_on_windows(cx, AGENTS[1].0, AGENTS[1].1, pc_with_russian(), IN_RUSSIAN);
}
