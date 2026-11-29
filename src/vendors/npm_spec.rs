//! A package as an npm line names it: `NAME` or `NAME@VERSION`, the name scoped (`@scope/name`) or not (fix153, t1).
//!
//! The cards of the three agents that speak ACP through an adapter pin it (`npx -y @agentclientprotocol/claude-agent-acp@0.113.0`). What the
//! card says, what `adapters` installs and what `by_binary` takes a program by must all cut that word at the same place, so the cut is here.

/// The name and the version of a package word. A leading `@` is the scope's and never begins a version: `@scope/name` has none and
/// `@scope/name@1.2.3` has `1.2.3`. A word that ends in `@` has none either. What follows the last `@` is taken as written (`latest`,
/// `^1.2.0`): whether it is an exact version is for the caller to say.
pub fn split(package: &str) -> (&str, Option<&str>) {
    match package.rfind('@') {
        Some(at) if at > 0 && !package[at..].contains('/') => (&package[..at], Some(&package[at + 1..]).filter(|version| !version.is_empty())),
        _ => (package, None),
    }
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn a_version_follows_the_last_at_sign_and_a_scope_is_not_one() {
        for (word, name, version) in [
            ("pi-acp", "pi-acp", None),
            ("pi-acp@0.0.34", "pi-acp", Some("0.0.34")),
            ("@agentclientprotocol/codex-acp", "@agentclientprotocol/codex-acp", None),
            ("@agentclientprotocol/codex-acp@2.12.1", "@agentclientprotocol/codex-acp", Some("2.12.1")),
            ("@agentclientprotocol/codex-acp@latest", "@agentclientprotocol/codex-acp", Some("latest")),
            ("pi-acp@^0.0.30", "pi-acp", Some("^0.0.30")),
            // Nothing after the sign is no version; the name goes on without it.
            ("pi-acp@", "pi-acp", None),
            // A lone scope, an empty word and a sign at the front are names as they stand.
            ("@", "@", None),
            ("@0.1.0", "@0.1.0", None),
            ("", "", None),
            // A sign that has a slash after it is inside a path and begins no version; the last sign that has none is the one that counts.
            ("claude@work/bin", "claude@work/bin", None),
            ("a@b@1.0.0", "a@b", Some("1.0.0")),
        ] {
            assert_eq!(split(word), (name, version), "{word:?}");
        }
    }

    #[test]
    fn a_word_in_any_script_is_cut_at_a_sign_and_never_inside_a_letter() {
        // Right-to-left letters, accents and a family emoji around the sign: the cut is at the ASCII sign, which is one byte, so no cluster is split.
        for word in ["пакет@1.0.0", "حزمة@1.0.0", "e\u{301}@1.0.0", "👨‍👩‍👧‍👦@1.0.0"] {
            let (name, version) = split(word);
            assert_eq!(version, Some("1.0.0"), "{word:?}");
            assert_eq!(format!("{name}@1.0.0"), word);
        }
    }
}
