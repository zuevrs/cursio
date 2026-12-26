//! Keep legacy profiles working, including incomplete ones. A broken opt-in
//! must stay visible until the owner explicitly switches to the OS.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Engine {
    System,
    Piper,
    Incomplete,
    Unsupported,
}

pub(crate) fn engine(mac: bool, disabled: bool, binary: &str, model: &str) -> Engine {
    if disabled || (binary.is_empty() && model.is_empty()) {
        Engine::System
    } else if !mac {
        Engine::Unsupported
    } else if !binary.starts_with('/') || !model.starts_with('/') || !model.ends_with(".onnx") {
        Engine::Incomplete
    } else {
        Engine::Piper
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_preserves_opt_in_and_explicit_system_override() {
        for mac in [true, false] {
            assert_eq!(engine(mac, false, "", ""), Engine::System);
            assert_eq!(engine(mac, true, "/bin/piper", "/model.onnx"), Engine::System);
        }
        assert_eq!(engine(true, false, "/bin/piper", "/model.onnx"), Engine::Piper);
        assert_eq!(engine(false, false, "/bin/piper", "/model.onnx"), Engine::Unsupported);
    }

    #[test]
    fn broken_opt_in_is_distinct_from_automatic_selection() {
        for (binary, model) in [("", "/model.onnx"), ("piper", "/model.onnx"), ("/bin/piper", ""), ("/bin/piper", "/model")] {
            assert_eq!(engine(true, false, binary, model), Engine::Incomplete);
        }
    }
}

// These are candidates, never a claim about the signed-in account. The call
// checks listVoices for this version before opening its temporary thread.
pub(crate) const PRESETS: &[&str] = &["arbor", "breeze", "cove", "ember", "juniper", "maple", "sol", "spruce", "vale"];

pub(crate) fn offered(saved: &str, mut live: impl Iterator<Item = impl AsRef<str>>) -> bool {
    saved.is_empty() || (PRESETS.contains(&saved) && live.any(|name| name.as_ref() == saved))
}

#[cfg(test)]
mod subscription_tests {
    use super::*;

    #[test]
    fn only_a_supported_explicit_choice_can_override_the_service() {
        assert!(offered("", ["cove"].into_iter()));
        assert!(offered("cove", ["arbor", "cove"].into_iter()));
        assert!(!offered("cove", ["arbor"].into_iter()));
        assert!(!offered("obsolete", ["obsolete"].into_iter()));
    }
}
