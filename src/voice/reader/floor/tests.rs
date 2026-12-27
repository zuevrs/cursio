use super::*;
use crate::voice::reader::fake::Script;
use crate::voice::reader::passage::Passage;
use crate::voice::turns::{Call, Spoke};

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

fn start(reply: &str) -> (Ticket, Reading) {
    let mut reading = Reading::new(&Passage::of(reply, ""), 0).unwrap();
    let ticket = with(|floor| {
        let ticket = floor.claim().unwrap();
        reading.begin(floor.voice(ticket).unwrap());
        ticket
    });
    (ticket, reading)
}

fn beat(ticket: Ticket, reading: &mut Reading, toggle: bool) -> bool {
    with(|floor| floor.update_reading(ticket, reading, true, toggle))
}

#[test]
fn nested_calls_preserve_the_unpolled_boundary_and_only_continue_on_request() {
    let script = Script::default();
    floor_with(&script);
    let profile = crate::config::VoiceConfig {
        speech_voice: "cedar".into(),
        ..Default::default()
    };
    configure(&profile);
    let (ticket, mut reading) = start("The first measurement was saved.\n\nThe other measurement is pending.");
    let first = script.live().unwrap();
    script.finish();
    call_begins();
    call_begins();
    assert!(beat(ticket, &mut reading, false));
    assert_eq!(reading.stage(), &Stage::Paused);
    assert_eq!(reading.progress(), (1, 2));
    assert!(!beat(ticket, &mut reading, true));
    call_ends();
    assert!(!beat(ticket, &mut reading, true));
    assert_eq!(script.given().len(), 1);
    call_ends();
    assert!(beat(ticket, &mut reading, false));
    assert!(script.live().is_none());
    assert!(beat(ticket, &mut reading, true));
    assert_eq!(script.said(), ["The first measurement was saved.", "The other measurement is pending."]);
    assert_eq!(crate::voice::turns::preferences().voice, profile.speech_voice);
    let cut = script.live().unwrap();
    call_begins();
    assert_eq!(script.stopped(), [cut]);
    // The device reports the cut as a success before the next UI beat.
    script.tell_late(cut, Spoke::Finished);
    call_ends();
    assert!(beat(ticket, &mut reading, false));
    assert_eq!(reading.progress(), (1, 2));
    assert!(beat(ticket, &mut reading, true));
    let resumed = script.live().unwrap();
    assert_ne!(cut, resumed);
    script.tell_late(first, Spoke::Finished);
    script.tell_late(cut, Spoke::Finished);
    assert!(!beat(ticket, &mut reading, false));
    assert_eq!(script.live(), Some(resumed));
    script.finish();
    call_begins();
    assert!(beat(ticket, &mut reading, false));
    assert!(reading.is_over());
    call_ends();
    let_go(ticket);
    configure(&Default::default());
}

#[test]
fn withdrawal_or_a_lost_source_cancels_even_the_parked_reading() {
    let script = Script::default();
    floor_with(&script);
    let mut config = crate::config::VoiceConfig { speech_service_enabled: true, ..Default::default() };
    configure(&config);
    let (old, mut reading) = start("An answer from one assistant.");
    config.speech_service_enabled = false;
    configure(&config);
    assert!(script.live().is_none());
    config.speech_service_enabled = true;
    configure(&config);
    let (next, mut second) = start("The other assistant has the voice.");
    let current = script.live();
    beat(old, &mut reading, true);
    assert_eq!(reading.stage(), &Stage::Over(End::Taken));
    let_go(old);
    assert_eq!(script.live(), current);
    call_begins();
    with(|floor| floor.update_reading(next, &mut second, false, true));
    assert_eq!(second.stage(), &Stage::Over(End::Closed));
    call_ends();
    beat(next, &mut second, true);
    assert!(script.live().is_none());
    let (last, mut third) = start("A fresh request after recovery.");
    call_begins();
    config.speech_voice = "willow".into();
    configure(&config);
    call_ends();
    beat(last, &mut third, true);
    assert_eq!(third.stage(), &Stage::Over(End::Taken));
    assert!(script.live().is_none());
    configure(&Default::default());
}

#[test]
fn failure_before_interruption_is_delivered_once_and_a_fresh_request_can_retry() {
    let script = Script::default();
    floor_with(&script);
    let (ticket, mut reading) = start("A distant lighthouse.");
    script.tell_late(script.live().unwrap(), Spoke::Failed(NoVoice::Unavailable));
    call_begins();
    call_ends();
    beat(ticket, &mut reading, false);
    assert!(matches!(reading.stage(), Stage::Over(End::Failed(_))));
    let_go(ticket);
    let (next, mut retry) = start("Another route.");
    script.finish();
    beat(next, &mut retry, false);
    assert!(matches!(retry.stage(), Stage::Over(End::Done { .. })));
    let_go(next);
}

#[test]
fn an_interrupted_preview_cannot_return_and_a_replacement_owns_its_own_place() {
    let script = Script::default();
    floor_with(&script);
    let sample = with(|floor| floor.claim_clean()).unwrap();
    say_on(sample, 1, "An unsaved preview.");
    call_begins();
    assert!(script.live().is_none());
    call_ends();
    assert!(!with(|floor| floor.holds(sample)));
    let (a, mut parked) = start("Words in the background.");
    call_begins();
    assert!(with(|floor| floor.blocked(a)));
    assert!(with(|floor| floor.voice(a).is_none()));
    assert_eq!(with(|floor| floor.claim_clean()), Err(Refused::Call));
    call_ends();
    let (b, mut active) = start("A separate answer.");
    let current = script.live().unwrap();
    beat(a, &mut parked, true);
    assert_eq!(parked.stage(), &Stage::Over(End::Taken));
    let_go(a);
    assert_eq!(script.live(), Some(current));
    with(|floor| floor.update_reading(b, &mut active, false, false));
    assert!(script.live().is_none());
    assert_eq!(script.stopped().last(), Some(&current));
}

#[test]
fn an_already_paused_reading_stays_paused_after_a_call_and_stop_releases_it_during_the_next() {
    let script = Script::default();
    floor_with(&script);
    let (ticket, mut reading) = start("A step that takes a little while.");
    beat(ticket, &mut reading, true);
    assert_eq!(reading.stage(), &Stage::Paused);
    call_begins();
    assert!(beat(ticket, &mut reading, false));
    assert!(with(|floor| floor.blocked(ticket)));
    call_ends();
    assert!(beat(ticket, &mut reading, false));
    assert!(!with(|floor| floor.blocked(ticket)));
    assert!(script.live().is_none());
    assert_eq!(script.given().len(), 1);
    beat(ticket, &mut reading, true);
    assert!(script.live().is_some());
    call_begins();
    let_go(ticket);
    call_ends();
    beat(ticket, &mut reading, true);
    assert!(script.live().is_none());
    assert!(reading.is_over());
}

#[test]
fn unavailable_local_source_cannot_reach_the_device_and_explicit_recovery_clears_the_error() {
    let script = Script::default();
    floor_with(&script);
    let mut profile = crate::config::VoiceConfig {
        piper_disabled: false,
        piper_model: "../external.onnx".into(),
        ..Default::default()
    };
    configure(&profile);
    let (old, failed) = start("This passage belongs to the first assistant.");
    assert!(matches!(failed.stage(), Stage::Over(End::Failed(_))));
    assert!(script.given().is_empty());
    assert_eq!(script.prepared(), 0);

    profile.piper_disabled = true;
    configure(&profile);
    let (fresh, reading) = start("Another window has requested a new passage.");
    let_go(old);
    assert!(reading.is_reading());
    assert!(script.live().is_some());
    let_go(fresh);
    configure(&Default::default());
}

#[cfg(target_os = "macos")]
#[test]
fn retry_after_a_missing_model_reopens_the_selected_pack_and_late_failure_stays_retired() {
    use crate::voice::sample::{Wrong, play_config};
    let script = Script::default();
    floor_with(&script);
    let config = crate::config::VoiceConfig {
        piper_binary: "/opt/local/synth".into(),
        piper_model: "/verified/voices/cove.onnx".into(),
        piper_disabled: false,
        speech_voice: "unrelated.device".into(),
        ..Default::default()
    };
    configure(&config);
    let preview = play_config(&config, "de", None).unwrap();
    let stale = script.live().unwrap();
    script.tell_late(stale, Spoke::Failed(NoVoice::Unavailable));
    assert!(matches!(preview.poll(), Err(Wrong::Voice(NoVoice::Unavailable))));
    let (ticket, mut active) = start("The model is back.");
    drop(preview);
    assert_eq!(script.model(), config.piper_model);
    script.tell_late(stale, Spoke::Failed(NoVoice::Unavailable));
    beat(ticket, &mut active, false);
    assert!(active.is_reading());
    script.finish();
    beat(ticket, &mut active, false);
    assert!(matches!(active.stage(), Stage::Over(End::Done { .. })));
    let_go(ticket);
    configure(&Default::default());
}
