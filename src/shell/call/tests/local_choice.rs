//! A missing local model uses the system preflight without changing settings.
use super::*;
use crate::config::VoiceRecognizer;
use crate::voice::turns::Place;
use std::sync::Arc;

#[gpui_kit::test]
fn unavailable_local_recognition_uses_the_system_for_this_call_only(cx: &mut TestAppContext) {
    for first in [true, false] {
        let s = scene(cx, "Codex", !first);
        s.o.shell.update(cx, |shell, _| {
            shell.config.voice.recognizer = VoiceRecognizer::Local;
            shell.talk.reading = Some(Arc::new(|language, _, _| Ok(Ready {
                place: Place::OnThisMac, language: language.to_owned(),
            })));
        });
        s.begin(cx, false);
        assert_eq!(s.phase(cx), Phase::Idle);
        s.o.shell.read_with(cx, |shell, _| {
            assert_eq!(shell.talk.input, Some(Provider::System));
            assert_eq!(shell.config.voice.recognizer, VoiceRecognizer::Local);
        });
        assert!(s.mic.borrow().opened.is_empty());
        s.press(cx, 100, CallPanelEvent::End);
    }
}

#[gpui_kit::test]
fn unavailable_local_recognition_preserves_system_device_errors(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", false);
    s.o.shell.update(cx, |shell, _| {
        shell.config.voice.recognizer = VoiceRecognizer::Local;
        shell.talk.reading = Some(Arc::new(|_, _, _| Err(Lack {
            words: "No microphone".into(), fix: Fix::Microphone, own_settings_too: true,
        })));
    });
    s.begin(cx, true);
    assert!(matches!(s.model(cx).what, What::Intro { lack: Some(Lack { fix: Fix::Microphone, .. }), .. }));
    assert!(s.mic.borrow().opened.is_empty());
    assert!(spoken().is_empty());
}
