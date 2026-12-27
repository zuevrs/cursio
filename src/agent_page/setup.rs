//! Recovery stays local to the selected card. Only an explicit Check may talk to ACP.
use super::Stand;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Retry {
    Discover,
    Check,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Setup {
    pub program: bool,
    pub retry: Option<Retry>,
}

pub(crate) fn setup(stand: Stand, acp: bool, custom: bool, incompatible: bool, busy: bool) -> Setup {
    let program = matches!(stand, Stand::NotInstalled | Stand::Failed | Stand::Update)
        || incompatible
        || (custom && stand == Stand::Seen);
    let retry = match stand {
        _ if busy => None,
        Stand::SignIn if acp => Some(Retry::Check),
        Stand::NotInstalled | Stand::SignIn | Stand::Update => Some(Retry::Discover),
        Stand::Failed if !acp => Some(Retry::Discover),
        Stand::Seen | Stand::OneStep if custom && acp => Some(Retry::Check),
        _ => None,
    };
    Setup { program, retry }
}

/// A terminal can repeat discovery and its supported status command.
/// A local ACP adapter can answer for the selected installation itself.
pub(crate) fn retry_unknown(stand: Stand, acp: bool, unknown: bool, busy: bool) -> Option<Retry> {
    if !unknown || busy || !matches!(stand, Stand::Seen | Stand::Found | Stand::OneStep) {
        return None;
    }
    Some(if acp { Retry::Check } else { Retry::Discover })
}

/// Check may start a local program, never a package launcher that fetches on first use.
pub(crate) fn check_local<T>(fetches: bool, refuse: impl FnOnce() -> T, talk: impl FnOnce() -> T) -> T {
    if fetches { refuse() } else { talk() }
}

/// A stock binary's status and version cannot identify a different launch command.
pub(crate) fn uses_default(saved: Option<&str>, valid: impl FnOnce(&str) -> bool) -> bool {
    !saved.is_some_and(valid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Stand::*;

    #[test]
    fn an_unknown_answer_only_retries_the_available_protocol_when_idle() {
        for stand in [Found, OneStep, Seen] {
            assert_eq!(retry_unknown(stand, true, true, false), Some(Retry::Check));
            assert_eq!(retry_unknown(stand, false, true, false), Some(Retry::Discover));
            assert_eq!(retry_unknown(stand, true, true, true), None);
            assert_eq!(retry_unknown(stand, true, false, false), None);
        }
        for stand in [Ready, SignIn, Failed, NotInstalled, Update] {
            assert_eq!(retry_unknown(stand, true, true, false), None);
        }
    }

    #[test]
    fn a_launcher_never_reaches_the_handshake() {
        for _ in 0..2 {
            assert!(!check_local(true, || false, || panic!("would download")));
            assert!(check_local(false, || panic!("local fixture refused"), || true));
        }
    }

    #[test]
    fn replacement_is_checked_explicitly_then_account_then_setup() {
        for _ in 0..2 {
            assert_eq!(setup(NotInstalled, true, false, false, false).retry, Some(Retry::Discover));
            assert!(setup(Failed, true, false, false, false).program);
            assert_eq!(setup(Seen, true, true, false, false).retry, Some(Retry::Check));
            assert_eq!(setup(Seen, true, true, false, true).retry, None);
            assert_eq!(setup(SignIn, true, true, false, false), Setup { program: false, retry: Some(Retry::Check) });
            assert_eq!(setup(OneStep, true, true, false, false).retry, Some(Retry::Check));
            for stand in [Found, Ready] {
                assert_eq!(setup(stand, true, true, false, false), Setup::default());
            }
        }
    }

    #[test]
    fn recovery_is_per_program_and_terminal_failures_never_request_acp() {
        let saved = [Some("fixture"), None, Some("invalid")];
        assert_eq!(saved.map(|line| uses_default(line, |s| s == "fixture")), [false, true, true]);
        assert_eq!(setup(Failed, false, false, false, false).retry, Some(Retry::Discover));
        assert_eq!(setup(Seen, false, true, false, false).retry, None);
        assert!(setup(Ready, true, false, true, false).program);
        assert_eq!(setup(Ready, true, false, false, false), Setup::default());
        assert!(setup(Update, true, false, true, true).program);
    }
}
