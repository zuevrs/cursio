use super::*;
use crate::voice::reader::fake::Script;
use crate::voice::turns::Spoke;

fn floor_with(script: &Script) {
    floor::with(|floor| floor.use_voice(Box::new(script.voice())));
}

fn named(voice: &str, pace: Pace) -> Prefs {
    Prefs { voice: voice.into(), pace, anywhere: false }
}

#[test]
fn the_sample_has_words_for_the_languages_it_knows_whatever_the_place_and_none_for_the_rest() {
    assert_eq!(sentence("en-US"), Some("This is how replies will sound."));
    assert_eq!(sentence("pt_BR"), sentence("pt-PT"));
    assert_eq!(sentence("RU"), sentence("ru-RU"));
    assert!(sentence("ru-RU").is_some_and(|words| words != sentence("en").unwrap_or_default()));
    assert_eq!(sentence("th-TH"), None);
    assert_eq!(sentence(""), None);
}

#[test]
fn a_sample_is_said_with_what_was_chosen_and_the_process_is_given_back_what_it_was_set_to() {
    let script = Script::default();
    floor_with(&script);
    let before = Prefs { voice: "kept".into(), pace: Pace::Fast, anywhere: false };
    set_preferences(before.clone());
    let sample = play(&named("milena", Pace::Slow), "en-US", Some("ru-RU")).expect("said");
    assert_eq!(script.said(), [sentence("ru").expect("a sentence").to_string()], "a voice is heard in the words of its own language");
    assert_eq!(script.languages(), ["ru-RU"]);
    assert_eq!(preferences(), before, "what the process was set to is put back");
    assert!(!sample.is_over());
    set_preferences(Prefs::default());
}

#[test]
fn the_voice_that_was_left_to_the_mac_says_the_sentence_of_the_persons_language_and_english_where_there_is_none() {
    let script = Script::default();
    floor_with(&script);
    drop(play(&named("", Pace::Normal), "ru-RU", None).expect("said"));
    drop(play(&named("", Pace::Normal), "th-TH", None).expect("said"));
    assert_eq!(script.said(), [sentence("ru").unwrap_or_default().to_string(), sentence("en").unwrap_or_default().to_string()]);
}

#[test]
fn a_sample_is_over_when_it_has_been_said_and_when_a_reading_takes_the_voice() {
    let script = Script::default();
    floor_with(&script);
    let sample = play(&named("", Pace::Normal), "en", None).expect("said");
    assert!(!sample.is_over());
    script.finish();
    assert!(sample.is_over(), "said to its end");
    drop(sample);
    let again = play(&named("", Pace::Normal), "en", None).expect("said");
    let reading = floor::with(|floor| floor.claim()).expect("a reading may take the voice from a sample");
    assert!(again.is_over(), "a sample that was taken from is over");
    floor::let_go(reading);
}

#[test]
fn dropping_a_sample_silences_it_and_lets_go_of_the_voice() {
    let script = Script::default();
    floor_with(&script);
    let sample = play(&named("", Pace::Normal), "en", None).expect("said");
    assert!(script.live().is_some());
    drop(sample);
    assert_eq!(script.live(), None);
    assert!(floor::with(|floor| !floor.is_held()));
}

#[test]
fn a_conversation_that_is_on_keeps_the_voice_and_the_sample_says_so_and_says_nothing() {
    let script = Script::default();
    floor_with(&script);
    floor::call_begins();
    assert!(matches!(play(&named("", Pace::Normal), "en", None), Err(Wrong::Busy)));
    assert!(script.said().is_empty());
    floor::call_ends();
    assert!(play(&named("", Pace::Normal), "en", None).is_ok(), "and it is free when the conversation is over");
}

#[test]
fn a_voice_that_cannot_say_it_is_told_why_and_the_voice_is_not_held() {
    let script = Script::default();
    floor_with(&script);
    script.has_no_voice();
    assert!(matches!(play(&named("", Pace::Normal), "en", None), Err(Wrong::Voice(NoVoice::Unavailable))));
    assert!(floor::with(|floor| !floor.is_held()), "nothing is held for what was never said");
}

#[test]
fn a_late_word_about_an_old_sample_is_nothing_to_the_next() {
    let script = Script::default();
    floor_with(&script);
    let first = play(&named("", Pace::Normal), "en", None).expect("said");
    let old = script.live().expect("said");
    drop(first);
    let second = play(&named("", Pace::Normal), "en", None).expect("said");
    script.tell_late(old, Spoke::Finished);
    assert!(!second.is_over(), "the end of the first is not the end of the second");
}

#[test]
fn the_choice_in_the_file_is_what_the_voice_is_given() {
    let mut voice = crate::config::VoiceConfig::default();
    assert_eq!(chosen_in(&voice), Prefs::default(), "nothing chosen leaves the Mac's own voice and pace");
    voice.speech_voice = " com.example.alex ".into();
    voice.speech_rate = crate::config::SpeechRate::Slow;
    assert_eq!(chosen_in(&voice), Prefs { voice: "com.example.alex".into(), pace: Pace::Slow, anywhere: false });
}

#[test]
fn an_async_failure_reaches_only_the_current_preview() {
    let old = SpeechId::in_reading(Call::next(), 0);
    let current = SpeechId::in_reading(Call::next(), 0);
    let failure = Spoke::Failed(NoVoice::Unavailable);
    assert_eq!(outcome(current, vec![(old, failure.clone())]), Ok(false));
    assert_eq!(outcome(current, vec![(old, Spoke::Finished), (current, failure)]), Err(Wrong::Voice(NoVoice::Unavailable)));
    assert_eq!(outcome(current, vec![(current, Spoke::Finished)]), Ok(true));
}

#[test]
fn a_missing_narrator_does_not_interrupt_another_windows_preview_and_can_return() {
    let script = Script::default();
    floor_with(&script);
    let mut first = crate::config::VoiceConfig::default();
    first.speech_voice = "a".into();
    let mut second = first.clone();
    second.speech_voice = "b".into();
    let playing = play_config(&first, "en", Some("ru-RU")).unwrap();
    assert!(!playing.matches_config(&second));
    assert!(matches!(play_config(&second, "ru", None), Err(Wrong::Voice(NoVoice::Unavailable))));
    assert!(!playing.is_over());
    let replacement = play_config(&second, "ru", Some("en-US")).unwrap();
    drop(playing);
    assert!(!replacement.is_over());
    assert_eq!(script.languages(), ["ru-RU", "en-US"]);
    drop(replacement);
    assert!(!floor::with(|floor| floor.is_held()));
}

#[test]
fn switching_engines_keeps_the_device_preference_and_the_provider_choice_separate() {
    let mut voice = crate::config::VoiceConfig::default();
    voice.speech_voice = "native".into();
    voice.realtime_voice = "provider".into();
    voice.speech_rate = crate::config::SpeechRate::Fast;
    let device = chosen_in(&voice);
    let local = preview_for(&device, true);
    assert_eq!(local.pace, device.pace);
    assert!(local.voice.is_empty());
    assert_eq!(words_for(&local, "en", Some("ru-RU")), sentence("en").unwrap());
    assert_eq!(preview_for(&device, false), device);
    voice.realtime_voice.clear();
    assert_eq!(chosen_in(&voice), device);
}

#[test]
fn a_failed_start_restores_preferences_before_the_next_assistant_tries() {
    let bad = Script::default();
    bad.has_no_voice();
    floor_with(&bad);
    let original = named("assistant-a", Pace::Slow);
    set_preferences(original.clone());
    let other = named("assistant-b", Pace::Fast);
    assert!(matches!(play(&other, "ru", Some("en-US")), Err(Wrong::Voice(NoVoice::Unavailable))));
    assert_eq!(preferences(), original);
    assert!(!floor::with(|floor| floor.is_held()));
    let good = Script::default();
    floor_with(&good);
    let next = play(&original, "en", Some("ru-RU")).unwrap();
    assert_eq!(good.languages(), ["ru-RU"]);
    assert_eq!(preferences(), original);
    drop(next);
    set_preferences(Prefs::default());
}

#[test]
fn restored_profiles_route_only_active_files_and_keep_native_tokens() {
    let mut profile = crate::config::VoiceConfig::default();
    profile.speech_voice = r"HKLM\Tokens\Vendor.11".into();
    profile.piper_binary = "/Applications/Local Voice/piper".into();
    profile.piper_model = "/voices/a.onnx".into();
    profile.piper_disabled = false;
    let windows = selection_for(&profile, false);
    assert_eq!(windows.prefs.voice, profile.speech_voice);
    assert!(windows.model.is_none());
    let mac = selection_for(&profile, true);
    assert!(mac.prefs.voice.is_empty());
    assert_eq!(mac.model.as_ref().unwrap().1, profile.piper_model);
    let mut restarted = profile.clone();
    restarted.piper_model.clear();
    assert!(selection_for(&restarted, true).model.is_some());
    assert!(selection_for(&restarted, true) != mac);
    assert!(selection_for(&restarted, false) == windows);
    restarted.piper_disabled = true;
    assert!(selection_for(&restarted, true) != windows, "explicit System recovers an unsupported selection");
    assert!(windows.validate().is_err());
    assert!(selection_for(&restarted, false).validate().is_ok());
    let before = selection_for(&restarted, true);
    restarted.language = "de-DE".into();
    assert!(selection_for(&restarted, true) != before);
}

#[test]
fn missing_language_releases_the_floor_and_retry_uses_the_returned_voice() {
    let mut config = crate::config::VoiceConfig::default();
    config.speech_voice = "vendor".into();
    config.piper_disabled = true;
    let missing = Script::default();
    missing.lacks("ru");
    floor_with(&missing);
    assert!(matches!(play_config(&config, "en", Some("ru-RU")), Err(Wrong::Voice(NoVoice::Language(_)))));
    assert!(!floor::with(|floor| floor.is_held()));
    let restored = Script::default();
    floor_with(&restored);
    let playing = play_config(&config, "en", Some("ru-RU")).unwrap();
    assert!(playing.matches_config(&config));
    config.speech_voice.clear();
    assert!(!playing.matches_config(&config));
    let system = play_config(&config, "en", None).unwrap();
    drop(playing);
    assert!(!system.is_over());
    assert_eq!(restored.languages(), ["ru-RU", "en"]);
}

#[test]
fn retry_after_repair_does_not_replace_a_running_sample_with_an_incomplete_choice() {
    let script = Script::default();
    floor_with(&script);
    let mut profile = crate::config::VoiceConfig::default();
    profile.piper_disabled = true;
    let first = play_config(&profile, "en", None).unwrap();
    profile.piper_disabled = false;
    profile.piper_model = "/voices/restored.onnx".into();
    assert_eq!(selection_for(&profile, true).engine, engine::Engine::Incomplete);
    #[cfg(target_os = "macos")]
    {
        assert!(matches!(play_config(&profile, "en", None), Err(Wrong::Voice(NoVoice::Failed(_)))));
        assert!(!first.is_over());
    }
    profile.piper_binary = "/Applications/Piper/piper".into();
    assert_eq!(selection_for(&profile, true).engine, engine::Engine::Piper);
    #[cfg(not(target_os = "macos"))]
    {
        assert!(matches!(play_config(&profile, "en", Some("ru-RU")), Err(Wrong::Voice(NoVoice::Failed(_)))));
        assert!(!first.is_over());
        profile.piper_disabled = true;
    }
    let next = play_config(&profile, "en", Some("ru-RU")).unwrap();
    assert!(first.is_over());
    drop(first);
    assert!(!next.is_over());
    assert_eq!(script.languages(), ["en", "en"]);
    assert!(next.matches_config(&profile));
}

#[test]
fn a_fresh_device_scan_can_recover_but_cannot_replace_a_later_request() {
    use crate::voice::turns::{Grade, Voice};
    let script = Script::default();
    floor_with(&script);
    let config = crate::config::VoiceConfig {
        speech_voice: "speaker.Δ".into(),
        piper_disabled: true,
        ..Default::default()
    };
    let lookup = || Lookup::begin(&config, "de".into()).unwrap();
    let mut device = Voice {
        id: config.speech_voice.clone(), name: "Reader".into(), language: "es-MX".into(),
        grade: Grade::Compact, preferred: false, skip: false,
    };
    let resolve = |request: Lookup, voice: &Voice| request.finish(&config, "de", std::slice::from_ref(voice));
    let mut changed = config.clone();
    changed.speech_voice.clear();
    assert!(lookup().finish(&changed, "de", &[]).is_none());
    let outdated = lookup();
    floor::configure(&changed);
    floor::configure(&config);
    assert!(resolve(outdated, &device).is_none());
    let mut switched = config.clone();
    switched.speech_rate = crate::config::SpeechRate::Fast;
    assert!(lookup().finish(&switched, "de", &[]).is_none());
    let stale = lookup();
    let mut impostor = device.clone();
    impostor.id.push('\0');
    assert!(matches!(resolve(lookup(), &impostor), Some(Err(Wrong::Voice(_)))));
    assert!(resolve(stale, &device).is_none());
    assert!(script.given().is_empty());
    let first = resolve(lookup(), &device).unwrap().unwrap();
    let id = script.live().unwrap();
    let delayed = lookup();
    let second = play_config(&Default::default(), "fr", None).unwrap();
    assert!(resolve(delayed, &device).is_none());
    assert!(script.stopped().contains(&id));
    drop(first);
    assert!(!second.is_over());
    let pending = lookup();
    floor::call_begins();
    floor::call_ends();
    assert!(resolve(pending, &device).is_none());
    assert!(lookup().finish(&config, "ja", &[]).is_none());
    device.language = "it-IT".into();
    let retry = resolve(lookup(), &device).unwrap().unwrap();
    drop(second);
    assert!(!retry.is_over());
    assert_eq!(script.languages(), ["es-MX", "fr", "it-IT"]);
    assert_eq!(script.narrators(), [&config.speech_voice, "", &config.speech_voice]);
    floor::configure(&Default::default());
}

#[test]
fn menu_auditions_use_fresh_tokens_without_committing_or_borrowing_a_different_profile() {
    use crate::voice::turns::{Grade, Voice};
    let script = Script::default();
    floor_with(&script);
    let mut profile = crate::config::VoiceConfig::default();
    profile.piper_disabled = true;
    profile.speech_voice = "saved".into();
    floor::configure(&profile);
    let saved = preferences();
    let candidate = Voice {
        id: r"Vendor\Narrators\Álvaro.12".into(), name: "Reader".into(), language: "pt_BR".into(),
        grade: Grade::Compact, preferred: false, skip: false,
    };
    let request = || Lookup::audition(&profile, "fr".into(), candidate.id.clone()).unwrap();
    let installed = std::slice::from_ref(&candidate);
    let first = request().finish(&profile, "fr", installed).unwrap().unwrap();
    assert!(first.matches_config(&profile));
    assert_eq!(preferences(), saved);
    assert_eq!(script.narrators(), [candidate.id.as_str()]);
    assert_eq!(script.languages(), [candidate.language.as_str()]);
    let mut other = profile.clone();
    other.speech_voice = candidate.id.clone();
    assert!(!first.matches_config(&other));
    assert!(request().finish(&other, "fr", installed).is_none());
    let mut replaced = candidate.clone();
    replaced.id.push_str(".new");
    assert!(matches!(request().finish(&profile, "fr", &[replaced]), Some(Err(Wrong::Voice(NoVoice::Unavailable)))));
    assert!(!first.is_over());
    for invalid in [" ", "device\nname", "token\0suffix"] {
        assert!(Lookup::audition(&profile, "fr".into(), invalid.into()).is_err());
    }
    let pending = request();
    floor::call_begins();
    assert!(first.is_over());
    assert!(matches!(Lookup::audition(&profile, "fr".into(), candidate.id.clone()), Err(Wrong::Busy)));
    floor::call_ends();
    assert!(pending.finish(&profile, "fr", installed).is_none());
    let retry = request().finish(&profile, "fr", installed).unwrap().unwrap();
    drop(first);
    assert!(!retry.is_over());
    let system = Lookup::audition(&profile, "fr".into(), String::new()).unwrap().finish(&profile, "fr", installed).unwrap().unwrap();
    drop(retry);
    assert!(!system.is_over());
    assert_eq!(script.narrators(), [candidate.id.as_str(), candidate.id.as_str(), ""]);
    assert_eq!(preferences(), saved);
    assert_eq!(profile.speech_voice, saved.voice);
    drop(system);
    floor::configure(&Default::default());
}


#[test]
fn an_output_cut_releases_the_speaker_and_a_late_cut_cannot_end_a_retry() {
    let script = Script::default();
    floor_with(&script);
    let play_again = || play(&Prefs::default(), "es", None).unwrap();
    let interrupted = play_again();
    let old = script.live().unwrap();
    script.cut_from_outside();
    assert!(matches!(interrupted.poll(), Err(Wrong::Voice(NoVoice::Failed(_)))));
    assert!(!floor::with(|floor| floor.is_held()));
    assert!(interrupted.is_over());
    let retry = play_again();
    script.tell_late(old, Spoke::Cut);
    drop(interrupted);
    assert!(!retry.is_over());
    script.finish();
    assert!(retry.is_over());
    assert!(retry.is_over());
}
