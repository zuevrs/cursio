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
