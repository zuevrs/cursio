use super::*;
use crate::config::voice_provider::KeyName;


#[test]
fn explicit_packs_are_independent_of_recommendations_and_live_accounts() {
    for platform in [Platform::MacArm, Platform::WindowsX64] {
        let all: Vec<_> = registry(platform).collect();
        assert!(all.contains(&Provider::System) && all.contains(&Provider::Piper));
        assert!(pack_supported(platform, &pins::MODEL, "de-DE"));
        assert!(!pack_supported(platform, &pins::MODEL, "ja-JP"));
        assert!(pins::is_digest(pins::MODEL.sha256));
        assert!(all.contains(&Provider::Live("codex-v3")));
        assert!(all.contains(&Provider::Live("claude")));
        assert_eq!(all.iter().filter(|p| matches!(p, Provider::External(_))).count(), 4);
    }
    assert!(!(BRIDGES.iter().find(|b| b.id == "claude").unwrap().installed)());
    assert!(!pack_supported(Platform::Other, &pins::MODEL, "en"));
    assert_eq!(input(&VoiceConfig::default()), Provider::System);
}

#[test]
fn only_key_names_are_configurable_and_router_always_requests_zdr() {
    for bad in ["", "sk-fake", "a b", "$KEY", "A_API_KEY\n", "1_API_KEY", "PATH", "A=KEY", "secret://path"] {
        assert!(KeyName::try_from(bad.to_string()).is_err());
    }
    let mut config: VoiceConfig = toml::from_str(r#"
        [cloud_input]
        provider = "openrouter"
        key_env = "ROUTER_API_KEY"
        model = "example/stt"
    "#).unwrap();
    assert_eq!(input(&config), Provider::External(Cloud::OpenRouter));
    config.recognizer = VoiceRecognizer::Local;
    assert_eq!(input(&config), Provider::Parakeet);
    let mut cloud = config.cloud_input.unwrap();
    let (cmd, body) = cloud::request(&cloud, vec![1,2,3]).unwrap();
    assert!(cmd.get_args().all(|arg| !arg.to_string_lossy().contains("ROUTER_API_KEY")));
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(value["provider"]["zdr"], true);
    assert_eq!(value["input_audio"]["format"], "wav");
    cloud.model = None;
    assert!(cloud::request(&cloud, vec![]).is_none());
    cloud.provider = Cloud::ElevenLabs;
    let (cmd, bytes) = cloud::request(&cloud, vec![1,2,3]).unwrap();
    assert_eq!(bytes, [1,2,3]);
    assert!(cmd.get_args().any(|arg| arg == "--form"));
    for provider in [Cloud::OpenAI, Cloud::Grok] {
        cloud.provider = provider;
        let (cmd, bytes) = cloud::request_with_endpoint(&cloud, "https://example.invalid/stt", vec![1,2,3]).unwrap();
        assert_eq!(bytes, [1,2,3]);
        assert!(cmd.get_args().any(|arg| arg == "--form"));
    }
}

#[test]
fn audio_requires_consent_capability_canonical_format_and_remaining_budget() {
    let mut config = VoiceConfig::default();
    let wav = audio::wav::encode(&[10,20]);
    assert!(attachment(&config, true, false, 0, &wav).is_none());
    config.raw_audio = true;
    assert!(attachment(&config, false, false, 0, &wav).is_none());
    assert!(attachment(&config, true, true, 0, &wav).is_none());
    for used in [usize::MAX, LIMIT, LIMIT + 1 - wav.len()] {
        assert!(attachment(&config, true, false, used, &wav).is_none());
    }
    assert_eq!(attachment(&config, true, false, LIMIT - wav.len(), &wav).unwrap()["mimeType"], "audio/wav");
    for invalid in [audio::wav::encode(&[]), wav[..wav.len()-1].to_vec(), [wav.as_slice(), b"extra"].concat(), b"mp4".to_vec()] {
        assert!(attachment(&config, true, false, 0, &invalid).is_none());
    }
}

#[test]
fn the_draft_is_bound_to_the_agent_session_and_checks_capability_again() {
    use crate::voice::turns::{Agent, Binding};
    let config = VoiceConfig { raw_audio: true, ..Default::default() };
    let target = Binding { thread: 4, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 1 };
    let draft = || Recording { target: target.clone(), wav: audio::wav::encode(&[42]) };
    let mut agent = crate::vendors::session_actions::Said::default();
    assert!(draft().submit(&config, &target, &agent, false, 0).is_none());
    agent.audio = true;
    let mut other = target.clone();
    other.generation += 1;
    assert!(draft().submit(&config, &other, &agent, false, 0).is_none());
    assert!(draft().submit(&config, &target, &agent, false, 0).is_some());
}

#[test]
fn both_desktops_list_the_same_verified_voice_pairs() {
    for platform in [Platform::MacArm, Platform::WindowsX64] {
        let voices = packs::voices(platform);
        assert!(!voices.is_empty());
        for pack in voices {
            assert!(pack.hashes.into_iter().all(pins::is_digest));
            assert_ne!(pack.hashes[0], pack.hashes[1]);
            assert!(pack.sizes.into_iter().all(|n| n > 0));
        }
    }
    assert!(packs::voices(Platform::Other).is_empty());
}
