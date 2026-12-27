//! The voice that reads a reply, on the Dictation page: the two rows, the sample that `Try` says with a stand-in voice (no sound is made), and the words of what could not be said.

use super::keyboard_page::point_at;
use super::*;
use crate::voice::reader::fake::Script;
use crate::voice::reader::floor;
use crate::voice::sample::sentence;

/// A stand-in for the system's voice, in the floor of this test's thread; the real one is never asked.
fn stand_in() -> Script {
    let script = Script::default();
    floor::with(|floor| floor.use_voice(Box::new(script.voice())));
    script
}

/// The page is drawn, the voices that it asked for are in, and it is drawn again with them.
fn with_voices(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    drawn(cx, handle);
    cx.run_until_parked();
    drawn(cx, handle)
}

#[gpui_kit::test]
fn the_page_has_the_voice_and_its_speed_and_a_press_on_a_speed_writes_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let open = with_voices(cx, handle);
    for name in ["voice-speech-try", "select-voice-speech-voice", "voice-speech-rate-slow", "voice-speech-rate-normal", "voice-speech-rate-fast"] {
        assert!(open.has(name), "{name} stands on the page: {:?}", open.0.keys().filter(|name| name.contains("speech")).collect::<Vec<_>>());
    }
    click(cx, handle, "voice-speech-rate-fast");
    assert_eq!(*picked.borrow(), [Pick::SpeechRate(config::SpeechRate::Fast)]);
}

#[gpui_kit::test]
fn the_list_of_voices_is_the_ones_installed_and_a_press_on_one_writes_its_id(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The voices are asked for off the window's thread, and the page is drawn again when they are in.
    with_voices(cx, handle);
    point_at(cx, handle, &view, "select-voice-speech-voice");
    click(cx, handle, "select-voice-speech-voice");
    let open = drawn(cx, handle);
    let listed: Vec<&String> = open.0.keys().filter(|name| name.starts_with("voice-speech-voice-")).collect();
    assert!(listed.len() >= 3, "the Mac's own voice and the installed ones are the words of the list: {listed:?}");
    let milena = listed.iter().find(|name| name.contains("milena")).unwrap_or_else(|| panic!("an installed voice is in the list: {listed:?}"));
    let milena = (*milena).clone();
    click(cx, handle, &milena);
    assert_eq!(*picked.borrow(), [Pick::SpeechVoice("stand-in.milena".into())]);
}

#[gpui_kit::test]
fn try_says_a_sample_in_the_chosen_voice_and_the_same_button_cuts_it(cx: &mut TestAppContext) {
    let script = stand_in();
    let config = Config::parse("[voice]\nspeech_voice = \"stand-in.milena\"\nspeech_rate = \"slow\"\n").expect("a config the test wrote");
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &config);
    with_voices(cx, handle);
    click(cx, handle, "voice-speech-try");
    cx.run_until_parked();
    assert_eq!(script.said(), [sentence("ru").expect("a sentence").to_string()], "a voice is heard in the words of its own language");
    assert!(cx.update(|cx| view.read(cx).speech_is_playing()));
    assert!(script.live().is_some());
    drawn(cx, handle);
    // While it is said the button is `Stop`: the same name, and a press cuts the voice and lets go of it.
    click(cx, handle, "voice-speech-try");
    assert_eq!(script.live(), None);
    assert!(!cx.update(|cx| view.read(cx).speech_is_playing()));
    assert!(floor::with(|floor| !floor.is_held()), "the voice is free again");
}

#[gpui_kit::test]
fn a_sample_that_ends_by_itself_is_over_for_the_button_too(cx: &mut TestAppContext) {
    let script = stand_in();
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    drawn(cx, handle);
    click(cx, handle, "voice-speech-try");
    assert!(cx.update(|cx| view.read(cx).speech_is_playing()));
    script.finish();
    let goes_on = cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.speech_ticked(cx))).expect("the window is open");
    assert!(!goes_on, "the sample said its last word");
    assert!(!cx.update(|cx| view.read(cx).speech_is_playing()));
}

#[gpui_kit::test]
fn a_conversation_that_is_on_keeps_the_voice_and_the_row_says_so_without_a_sound(cx: &mut TestAppContext) {
    let script = stand_in();
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    drawn(cx, handle);
    floor::call_begins();
    click(cx, handle, "voice-speech-try");
    assert!(script.said().is_empty(), "nothing is said over a conversation");
    let (words, _) = cx.update(|cx| view.read(cx).speech_hint());
    assert!(words.contains("call"), "the row says why: {words}");
    floor::call_ends();
    // A press when the conversation is over says the sample and the old refusal is gone.
    click(cx, handle, "voice-speech-try");
    assert_eq!(script.said().len(), 1);
    let (words, _) = cx.update(|cx| view.read(cx).speech_hint());
    assert!(!words.contains("call has"), "{words}");
}

#[gpui_kit::test]
fn a_voice_that_the_file_names_and_the_mac_does_not_have_is_said_in_its_row_and_not_hidden(cx: &mut TestAppContext) {
    let config = Config::parse("[voice]\nspeech_voice = \"com.example.voice.Gone\"\n").expect("a config the test wrote");
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &config);
    with_voices(cx, handle);
    let (words, _) = cx.update(|cx| view.read(cx).speech_hint());
    assert!(words.contains("not installed"), "the row says that the Mac reads in its place: {words}");
}

#[gpui_kit::test]
fn a_sample_that_is_being_said_is_cut_when_the_page_is_left(cx: &mut TestAppContext) {
    let script = stand_in();
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    drawn(cx, handle);
    click(cx, handle, "voice-speech-try");
    assert!(script.live().is_some());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::General, window, cx))).expect("the window is open");
    assert_eq!(script.live(), None, "leaving the page silences the sample");
    assert!(!cx.update(|cx| view.read(cx).speech_is_playing()));
}

#[gpui_kit::test]
fn the_search_finds_the_voice_and_the_speed_by_the_words_a_person_asks_with(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Dictation, &Config::default());
    drawn(cx, handle);
    for (typed, title) in [("read aloud", "Reply voice"), ("tts", "Reply voice"), ("pace", "Speaking speed"), ("faster", "Speaking speed")] {
        let found = cx.update(|cx| view.read(cx).found_rows(typed));
        assert!(
            found.iter().any(|hit| hit.page == Page::Dictation && hit.title == title),
            "{typed:?} finds `{title}` on Dictation; what it finds: {:?}",
            found.iter().map(|hit| format!("{}/{}", hit.page.name(), hit.title)).collect::<Vec<_>>()
        );
    }
}
