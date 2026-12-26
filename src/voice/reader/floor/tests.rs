use super::*;
use crate::voice::reader::fake::Script;
use crate::voice::turns::Call;

fn floor_with(script: &Script) {
    with(|floor| floor.use_voice(Box::new(script.voice())));
}

fn say_on(ticket: Ticket, n: u32, text: &str) {
    with(|floor| {
        let voice = floor.voice(ticket).expect("the voice is this ticket's");
        voice.speak(SpeechId::in_reading(Call::next(), n), text, "en").expect("said");
    });
}

#[test]
fn a_new_reading_takes_the_voice_from_the_one_that_has_it_and_silences_it_at_once() {
    let script = Script::default();
    floor_with(&script);
    let first = with(|floor| floor.claim()).expect("the voice is free");
    say_on(first, 1, "First reading.");
    assert!(script.live().is_some());
    let second = with(|floor| floor.claim()).expect("taken from the first");
    assert_eq!(script.live(), None, "the first was silenced when the second asked");
    assert!(with(|floor| floor.holds(second) && !floor.holds(first)));
    assert!(with(|floor| floor.voice(first).is_none()), "the first is given no voice any more");
    assert!(with(|floor| floor.voice(second).is_some()));
}

#[test]
fn a_conversation_that_is_on_keeps_the_voice_and_one_that_begins_silences_a_reading() {
    let script = Script::default();
    floor_with(&script);
    let reading = with(|floor| floor.claim()).expect("free");
    say_on(reading, 1, "Reading.");
    call_begins();
    assert_eq!(script.live(), None, "silenced when the conversation began");
    assert!(with(|floor| !floor.holds(reading)));
    assert_eq!(with(|floor| floor.claim()), Err(Refused::Call));
    call_ends();
    assert!(with(|floor| floor.claim()).is_ok(), "and free again when it is over");
}

#[test]
fn letting_go_silences_the_one_that_has_the_voice_and_a_late_let_go_of_an_old_one_does_nothing() {
    let script = Script::default();
    floor_with(&script);
    let first = with(|floor| floor.claim()).expect("free");
    let second = with(|floor| floor.claim()).expect("free");
    say_on(second, 1, "Second.");
    // The first reading is dropped after the second has the voice: it lets go of nothing.
    with(|floor| floor.release(first));
    assert!(script.live().is_some(), "the voice of the second goes on");
    with(|floor| floor.release(second));
    assert_eq!(script.live(), None);
    assert!(with(|floor| !floor.is_held()));
}

#[test]
fn changing_the_active_narrator_stops_the_old_thread_and_late_cleanup_spares_the_next() {
    let script = Script::default();
    floor_with(&script);
    let mut profile = crate::config::VoiceConfig { speech_voice: "atlas".into(), ..Default::default() };
    configure(&profile);
    let first = with(|floor| floor.claim()).unwrap();
    say_on(first, 1, "A passage in one window.");
    let old = script.live().unwrap();
    profile.realtime_voice = "other".into();
    configure(&profile);
    assert_eq!(script.live(), Some(old));
    profile.speech_voice = "birch".into();
    configure(&profile);
    assert_eq!(script.stopped(), [old]);
    assert!(!with(|floor| floor.holds(first)));
    assert_eq!(crate::voice::turns::preferences().voice, profile.speech_voice);
    let second = with(|floor| floor.claim()).unwrap();
    say_on(second, 1, "A passage in the other window.");
    let_go(first);
    assert!(script.live().is_some());
    profile.language = "es-MX".into();
    configure(&profile);
    assert!(script.live().is_none());
    configure(&Default::default());
}

#[cfg(target_os = "macos")]
#[test]
fn preview_and_passage_use_the_same_model_and_an_unsaved_preview_cannot_replace_it() {
    use crate::voice::sample::play_config;
    let script = Script::default();
    floor_with(&script);
    let mut profile = crate::config::VoiceConfig {
        piper_binary: "/opt/tools/piper".into(),
        piper_model: "/voices/north.onnx".into(),
        piper_disabled: false,
        ..Default::default()
    };
    configure(&profile);
    let sample = play_config(&profile, "de", None).unwrap();
    assert_eq!(script.model(), profile.piper_model);
    let first = with(|floor| floor.claim()).unwrap();
    drop(sample);
    say_on(first, 1, "Ein neuer Abschnitt.");
    assert_eq!(script.model(), profile.piper_model);
    let mut draft = profile.clone();
    draft.piper_model = "/voices/south.onnx".into();
    let preview = play_config(&draft, "de", None).unwrap();
    assert_eq!(script.model(), draft.piper_model);
    let next = with(|floor| floor.claim()).unwrap();
    drop(preview);
    assert_eq!(script.model(), profile.piper_model);
    configure(&draft);
    assert!(!with(|floor| floor.holds(next)));
    profile.piper_disabled = true;
    configure(&profile);
    let system = with(|floor| floor.claim()).unwrap();
    assert!(script.model().is_empty());
    let_go(system);
    configure(&Default::default());
}
