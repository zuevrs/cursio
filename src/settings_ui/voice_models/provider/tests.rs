use super::*;

fn change(text: &str, choice: Choice) -> String {
    edit(text, &Config::parse(text).unwrap().voice, &choice).unwrap()
}

#[test]
fn cloud_is_explicit_and_never_reappears_after_leaving_local() {
    for (provider, _, _, reference) in PROVIDERS {
        let input = external(provider, reference, "vendor/transcribe").unwrap();
        let cloud = change("[voice]\non_device = true\nwindow_port = 4000\n", Choice::External(input.clone()));
        let voice = Config::parse(&cloud).unwrap().voice;
        assert_eq!(voice.cloud_input, Some(input));
        assert!(voice.on_device);
        assert_eq!(voice.window_port, 4000);
        let local = change(&cloud, Choice::Local);
        let voice = Config::parse(&local).unwrap().voice;
        assert_eq!(voice.recognizer, VoiceRecognizer::Local);
        assert!(voice.cloud_input.is_none());
        let system = Config::parse(&change(&local, Choice::System)).unwrap().voice;
        assert!(system.cloud_input.is_none() && system.on_device);
        assert_eq!(system.recognizer, VoiceRecognizer::System);
    }
}

#[test]
fn timeout_never_changes_provider_or_online_consent_and_stale_writes_fail() {
    let before = change("", Choice::External(external(Cloud::Grok, "DICTATION_API_KEY", "").unwrap()));
    let saved = Config::parse(&before).unwrap().voice;
    for delay in [Some(0), Some(300), Some(1800), None] {
        let after = change(&before, Choice::Idle(delay));
        let current = Config::parse(&after).unwrap().voice;
        assert_eq!(current.model_idle_seconds, delay);
        assert_eq!(current.cloud_input, saved.cloud_input);
        assert_eq!(current.on_device, saved.on_device);
    }
    assert!(edit(&change(&before, Choice::System), &saved, &Choice::Local).is_err());
}

#[test]
fn only_reference_names_and_valid_router_model_ids_are_accepted() {
    for name in ["", "mixed_API_KEY", "API KEY", "A_API_KEY\nB_API_KEY", "1_API_KEY"] {
        assert!(external(Cloud::OpenAI, name, "").is_none());
    }
    for model in ["", "two words", "name?query", &"x".repeat(129)] {
        assert!(external(Cloud::OpenRouter, "VOICE_API_KEY", model).is_none());
    }
}
