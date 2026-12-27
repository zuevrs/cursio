//! Compiled in the Windows speaker's test module, with its queued worker and simulated output.
use super::fake::{Fake, usual};
use super::ready_over;
use crate::voice::turns::speak::{Prefs, preferences, set_preferences};
use crate::voice::turns::{Call, NoVoice, Speaker, SpeechId, Spoke};

struct Restore(Prefs);

impl Drop for Restore {
    fn drop(&mut self) {
        set_preferences(self.0.clone());
    }
}

#[test]
fn queued_reply_resolves_the_saved_token_after_refresh_and_restores_it_when_reinstalled() {
    let _restore = Restore(preferences());
    let fake = Fake::default();
    let fallback = usual().into_iter().find(|voice| !voice.skip).unwrap();
    let mut chosen = fallback.clone();
    chosen.id = String::from(r"HKEY_LOCAL_MACHINE\Voices\Tokens\Órbita");
    fake.lists(vec![fallback.clone(), chosen.clone()]);
    set_preferences(Prefs { voice: chosen.id.clone(), ..Prefs::default() });
    let (mut voice, probe) = ready_over(&fake);
    fake.hold_the_list();
    voice.prepare();
    fake.wait_until_listing();
    fake.lists(vec![fallback.clone()]);
    let first = SpeechId::in_reading(Call::next(), 1);
    voice.speak(first, "Compute the new balance", &chosen.language).unwrap();
    fake.release();
    probe.settle();
    // A missing saved token now requires an explicit switch to automatic selection.
    assert!(matches!(voice.poll().as_slice(), [(id, Spoke::Failed(NoVoice::Failed(_)))] if *id == first));
    assert!(fake.said().is_empty());
    assert_eq!(fake.opens(), 2);
    voice.stop(first);
    fake.lists(vec![chosen.clone(), fallback]);
    voice.prepare();
    probe.settle();
    let next = SpeechId::in_reading(Call::next(), 1);
    voice.speak(next, "Review the totals", &chosen.language).unwrap();
    probe.settle();
    assert_eq!(fake.voices_said_with().last(), Some(&Some(chosen.id)));
    assert_eq!(fake.opens(), 3);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(next, Spoke::Finished)]);
}

#[test]
fn an_exact_preview_never_uses_another_token_after_removal() {
    let _restore = Restore(preferences());
    let fake = Fake::default();
    let (mut voice, probe) = ready_over(&fake);
    let mut list = usual();
    let selected = list.pop().unwrap();
    set_preferences(Prefs { voice: selected.id.clone(), anywhere: true, ..Prefs::default() });
    fake.hold_the_list();
    voice.prepare();
    fake.wait_until_listing();
    fake.lists(list);
    let id = SpeechId::in_reading(Call::next(), 1);
    voice.speak(id, "Preview", "").unwrap();
    fake.release();
    probe.settle();
    assert_eq!(voice.poll(), [(id, Spoke::Failed(NoVoice::Unavailable))]);
    assert!(fake.said().is_empty());

    // Try prepares and speaks in one window callback. A stale negative must
    // not block the very first preview when the voice is reinstalled.
    fake.lists(vec![selected.clone()]);
    fake.hold_the_list();
    voice.prepare();
    fake.wait_until_listing();
    let restored = SpeechId::in_reading(Call::next(), 1);
    let queued = voice.speak(restored, "Retry preview", "");
    fake.release();
    queued.unwrap();
    probe.settle();
    assert_eq!(fake.voices_said_with(), [Some(selected.id)]);
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(restored, Spoke::Finished)]);
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn new_call_cancels_waiting_speech_and_forgets_unread_ends_on_its_own_speaker() {
    use crate::voice::turns::speak::service::pc::Pc;

    let fake = Fake::default();
    let other = Fake::default();
    let (system, probe) = ready_over(&fake);
    let mut voice = Pc::new(Box::new(system));
    let (mut peer, peer_probe) = ready_over(&other);
    let previous = SpeechId::in_reading(Call::next(), 1);
    let current = SpeechId::in_reading(Call::next(), 1);
    peer.speak(current, "Independent reply", "en").unwrap();
    peer_probe.settle();
    voice.speak(previous, "First reply", "en").unwrap();
    probe.settle();
    fake.finish();
    probe.settle();
    voice.prepare();
    assert!(voice.poll().is_empty());
    probe.settle();
    fake.hold_the_list();
    voice.prepare();
    fake.wait_until_listing();
    let queued = SpeechId::in_reading(Call::next(), 1);
    voice.speak(queued, "Queued reply", "en").unwrap();
    voice.prepare();
    fake.release();
    probe.settle();
    assert_eq!(fake.said(), ["First reply"]);
    assert!(!voice.busy());
    voice.speak(current, "Current reply", "en").unwrap();
    voice.stop(queued);
    probe.settle();
    assert_eq!(fake.said(), ["First reply", "Current reply"]);
    assert!(voice.poll().is_empty());
    assert!(peer.busy());
    fake.finish();
    other.finish();
    probe.settle();
    peer_probe.settle();
    assert_eq!(voice.poll(), [(current, Spoke::Finished)]);
    assert_eq!(peer.poll(), [(current, Spoke::Finished)]);
}

#[test]
fn removed_token_during_activation_refreshes_for_retry_without_replaying() {
    use super::super::engine::Fault;
    let _restore = Restore(preferences());
    let fake = Fake::default();
    let replacement = usual().into_iter().find(|voice| !voice.skip).unwrap();
    let mut missing = replacement.clone();
    missing.id = String::from("installed-before-activation");
    fake.lists(vec![missing.clone(), replacement.clone()]);
    set_preferences(Prefs { voice: missing.id, ..Prefs::default() });
    let (mut voice, probe) = ready_over(&fake);
    fake.lists(vec![replacement.clone()]);
    fake.cannot_say(Fault::Unavailable);
    let call = Call::next();
    let failed = SpeechId::in_reading(call, 1);
    voice.speak(failed, "Calculate interest", &missing.language).unwrap();
    probe.settle();
    assert_eq!(voice.poll(), [(failed, Spoke::Failed(NoVoice::Unavailable))]);
    fake.says_again();
    assert!(matches!(voice.speak(SpeechId::in_reading(call, 2), "Recalculate", &missing.language), Err(NoVoice::Failed(_))));
    assert_eq!(fake.said(), ["Calculate interest"]);
    set_preferences(Prefs::default());
    let retry = SpeechId::in_reading(call, 3);
    voice.speak(retry, "Recalculate", &missing.language).unwrap();
    probe.settle();
    assert_eq!(fake.said(), ["Calculate interest", "Recalculate"]);
    assert_eq!(fake.voices_said_with().last(), Some(&Some(replacement.id)));
    fake.finish();
    probe.settle();
    assert_eq!(voice.poll(), [(retry, Spoke::Finished)]);
}
