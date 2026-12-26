//! Menu-only identifiers. Native IDs cannot contain NUL.
pub(super) const PIPER: &str = "\0";
pub(super) const BROKEN: &str = "\0invalid";

pub(super) fn allowed(id: &str, local: bool, quiet: bool, piper_ready: bool, installed: impl FnOnce(&str) -> bool) -> bool {
    if id == PIPER {
        return piper_ready && (local || quiet);
    }
    (!local || quiet) && !id.contains('\0') && (id.is_empty() || installed(id))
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
