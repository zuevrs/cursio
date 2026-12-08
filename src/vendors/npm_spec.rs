//! A package as an npm line names it: `NAME` or `NAME@VERSION`, the name scoped (`@scope/name`) or not (fix153, t1).
//!
//! The cards of the three agents that speak ACP through an adapter pin it (`npx -y @agentclientprotocol/claude-agent-acp@0.115.1`). What the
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

/// How the adapter of a card is pointed at the person's OWN copy of the program it would otherwise fetch a copy of (`pack_adapter_first_start_offline_1203`, row 3).
/// The adapters of Claude Code and Codex bring the agent's program as an optional package of their dependencies (a 174 MB and a 160 MB download), and the
/// person who has the agent has that program already; so the fetch leaves it out where the way below is open, and a new agent that starts through a package gets
/// the same by naming it in its card (`VendorAcpQuirks::own_program`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// The adapter reads the path of the program from this variable of its environment: Claude Code's `CLAUDE_CODE_EXECUTABLE`. It is open where the card's own program is found
    /// on this computer, and not a script that a program cannot start without a shell.
    Variable(&'static str),
    /// Cursio's own relay (`cursio app-server`) runs the person's program in the adapter's place, so the adapter's own copy is never run: Codex. It is open wherever the relay is
    /// Cursio's own file AND has a program to run: one that the person named or a `codex` that is found, by its whole way (`codex_bridge::codex_program_in`). With none the relay
    /// would run the adapter's own `codex` by its bare name, which a lean install leaves without its program (`Missing optional dependency`, no Thread): the package comes whole.
    Relay,
}

/// What a card says of the person's own program, for the adapter that fetches one of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnProgram {
    /// How the adapter reaches the person's program.
    pub reach: Reach,
    /// The package whose `optionalDependencies` name the program for each machine (`@anthropic-ai/claude-agent-sdk`, `@openai/codex`): what an install is looked at by to say that the
    /// program should have come (`adapters::program_is_missing`). A folder whose package says nothing of it (a stand-in) is never said to lack one.
    pub carrier: &'static str,
    /// The oldest version of the person's program that the adapter is read to work with, as the program prints it (`claude --version`: `2.1.331 (Claude Code)`); a program that prints
    /// none, or an older one, is told to update. None where no floor is known.
    pub oldest: Option<&'static str>,
    /// The agent's own line that brings its program to the newest: typed into a terminal of the window and never run by Cursio. None where the agent has none of its own.
    pub update: Option<&'static str>,
    /// About how many megabytes the adapter's own copy of the program is on the line, for the words of a card that says what is fetched before it is: the tarballs of the real packages,
    /// read from the registry's metadata on 2026-12-03 (Claude Code 174 to 199 MB, Codex 161 to 199 MB, by machine).
    pub whole_mb: u32,
    /// About how many megabytes the rest of the package is (the adapter and its libraries), which is all that is fetched where the person's program is used.
    pub lean_mb: u32,
}

/// The numbers of a version as a program prints it, `2.1.331 (Claude Code)`: the first run of digits and dots in the text, as at most three numbers. None where the text has none.
pub fn version_in(text: &str) -> Option<[u64; 3]> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let word: String = text[start..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let mut numbers = word.split('.').filter(|part| !part.is_empty()).map(|part| part.parse::<u64>().ok());
    let mut out = [0u64; 3];
    for (place, slot) in out.iter_mut().enumerate() {
        match numbers.next() {
            Some(Some(number)) => *slot = number,
            Some(None) => return None,
            None if place == 0 => return None,
            None => break,
        }
    }
    Some(out)
}

/// Whether the version that a program printed is older than `oldest`. A text with no version in it is no news: it is not called old.
pub fn is_older(printed: &str, oldest: &str) -> bool {
    match (version_in(printed), version_in(oldest)) {
        (Some(found), Some(floor)) => found < floor,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn a_version_follows_the_last_at_sign_and_a_scope_is_not_one() {
        for (word, name, version) in [
            ("pi-acp", "pi-acp", None),
            ("pi-acp@0.0.35", "pi-acp", Some("0.0.35")),
            ("@agentclientprotocol/codex-acp", "@agentclientprotocol/codex-acp", None),
            ("@agentclientprotocol/codex-acp@2.13.0", "@agentclientprotocol/codex-acp", Some("2.13.0")),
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
    fn the_version_of_a_program_is_read_from_what_it_prints_and_an_older_one_is_found() {
        use super::{is_older, version_in};
        assert_eq!(version_in("2.1.331 (Claude Code)"), Some([2, 1, 331]));
        assert_eq!(version_in("claude 2.0.5"), Some([2, 0, 5]));
        assert_eq!(version_in("v10.2"), Some([10, 2, 0]));
        assert_eq!(version_in("3"), Some([3, 0, 0]));
        assert_eq!(version_in("1.2.3.4"), Some([1, 2, 3]));
        for none in ["", "Claude Code", "dev build", "...", "version: none"] {
            assert_eq!(version_in(none), None, "{none:?}");
        }
        // Numbers, not text: 2.0.10 is newer than 2.0.9, and 10 is newer than 9.
        assert!(is_older("1.0.88 (Claude Code)", "2.0.0"));
        assert!(is_older("2.0.9", "2.0.10"));
        assert!(!is_older("2.0.10", "2.0.9"));
        assert!(!is_older("2.0.0 (Claude Code)", "2.0.0"), "the floor itself is enough");
        assert!(!is_older("2.1.331", "2.0.0"));
        // A program that says no version, or a floor that is none, is no news: it is never called old.
        assert!(!is_older("", "2.0.0") && !is_older("Claude Code", "2.0.0") && !is_older("1.0.0", "nothing"));
    }

    #[test]
    fn the_cards_that_fetch_a_program_of_their_own_say_how_it_is_reached_and_what_is_left_out() {
        use super::Reach;
        use crate::vendors::{VendorId, by_key};
        let claude = by_key("claude").expect("the card").spec().acp_quirks.own_program().expect("Claude Code fetches the SDK's own program");
        assert_eq!(claude.reach, Reach::Variable("CLAUDE_CODE_EXECUTABLE"));
        assert_eq!((claude.carrier, claude.update), ("@anthropic-ai/claude-agent-sdk", Some("claude update")));
        assert!(claude.whole_mb > 100 && claude.lean_mb < 30, "the lean part is the small one: {claude:?}");
        let codex = by_key("codex").expect("the card").spec().acp_quirks.own_program().expect("Codex's adapter brings a program that its relay never runs");
        assert_eq!((codex.reach, codex.carrier), (Reach::Relay, "@openai/codex"));
        assert!(codex.oldest.is_none() && codex.update.is_none(), "no floor is known, and Cursio's own relay is what runs it");
        // Every card that says so names a package that its own `native_program` names the platform packages of, so that the fetched folder can be looked at for it.
        for id in VendorId::ALL {
            let spec = id.spec();
            if let Some(own) = spec.acp_quirks.own_program() {
                assert!(spec.acp_quirks.native_program("macos", "aarch64").is_some(), "{}: a card that leaves the program out can say where it would be", spec.key);
                assert!(own.carrier.starts_with('@'), "{}: {own:?}", spec.key);
            }
        }
        // pi's package brings no program of the agent's: its card says nothing of one.
        assert!(by_key("pi").is_none_or(|card| card.spec().acp_quirks.own_program().is_none()));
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
