//! Menu-only identifiers. Native IDs cannot contain NUL.
pub(super) const PIPER: &str = "\0";
pub(super) const BROKEN: &str = "\0\0";

use crate::config_edit::Pick;

/// Leaving an opted-in service is explicit. Never start a new service
/// from a device token or save an internal menu identifier as a voice.
pub(super) fn changes(
    id: &str,
    service: bool,
    local: bool,
    quiet: bool,
    piper_ready: bool,
    installed: impl FnOnce(&str) -> bool,
) -> Option<Vec<Pick>> {
    if (service && !quiet) || !allowed(id, local, quiet, piper_ready, installed) {
        return None;
    }
    let mut picks = Vec::new();
    if service {
        picks.push(Pick::SpeechService(false));
    }
    if id == PIPER {
        picks.push(Pick::PiperDisabled(false));
    } else {
        picks.push(Pick::SpeechVoice(id.to_owned()));
        if local {
            picks.push(Pick::PiperDisabled(true));
        }
    }
    Some(picks)
}

fn allowed(id: &str, local: bool, quiet: bool, piper_ready: bool, installed: impl FnOnce(&str) -> bool) -> bool {
    if id == PIPER {
        return piper_ready && (local || quiet);
    }
    (!local || quiet) && !id.chars().any(char::is_control) && id.trim() == id && (id.is_empty() || installed(id))
}

// The turn machine owns microphone exclusion. A paused sample may still
// occupy the speaker, and a retained message belongs to the user.
pub(super) fn preview(available: bool, speaking: bool, kept: bool, can_sample: bool) -> bool {
    available && !speaking && !kept && can_sample
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_exit_requires_idle_and_an_available_destination() {
        for local in [false, true] {
            for id in ["", "native-π", PIPER] {
                assert!(changes(id, true, local, false, true, |_| true).is_none());
                let picks = changes(id, true, local, true, true, |_| true).unwrap();
                assert!(matches!(picks.first(), Some(Pick::SpeechService(false))));
                assert_eq!(picks.iter().any(|p| matches!(p, Pick::SpeechVoice(token) if token == id)), id != PIPER);
                assert_eq!(picks.iter().any(|p| matches!(p, Pick::PiperDisabled(true))), local && id != PIPER);
                assert_eq!(picks.iter().any(|p| matches!(p, Pick::PiperDisabled(false))), id == PIPER);
            }
        }
        assert!(changes(PIPER, true, false, true, false, |_| true).is_none());
        assert!(changes("removed", true, false, true, true, |_| false).is_none());
        for token in [BROKEN, "\0\0\0", "native\0token", " forged", "forged\n"] {
            assert!(changes(token, true, false, true, true, |_| true).is_none());
        }
    }

    #[test]
    fn preview_recovers_after_playback_capture_or_a_missing_voice() {
        for _ in 0..2 {
            assert!(preview(true, false, false, true));
            assert!(!preview(true, true, false, true));
            assert!(!preview(true, false, true, true));
            assert!(!preview(true, false, false, false));
            assert!(!preview(false, false, false, true));
        }
    }

    #[test]
    fn only_a_quiet_call_can_change_engines() {
        for quiet in [false, true] {
            assert_eq!(allowed(PIPER, false, quiet, true, |_| false), quiet);
            assert_eq!(allowed("", true, quiet, false, |_| false), quiet);
            assert!(allowed("system-id", false, quiet, false, |_| true));
            assert!(!allowed(PIPER, false, quiet, false, |_| true));
            assert!(!allowed(BROKEN, true, quiet, true, |_| true));
        }
    }

    #[test]
    fn disappearance_and_reinstall_are_checked_again_per_selection() {
        for available in [true, false, false, true] {
            assert_eq!(allowed("A", false, true, false, |_| available), available);
            assert!(allowed("", false, true, false, |_| available));
            assert!(!allowed("B", false, true, false, |id| id == "A"));
        }
    }
}
