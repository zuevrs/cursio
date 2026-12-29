//! What an agent SAYS in `initialize` that it can do with the sessions it keeps, as the controls of the window need it before any agent is started: whether the
//! Sessions row may offer `Delete…` and a rename that goes to the agent, and whether the Thread's menu may offer `Add folder…`. The window never claims more than
//! the agent says: each of these is `sessionCapabilities` of the Agent Client Protocol (`delete`, `title`, `additionalDirectories`), and an agent that does not list
//! one is asked nothing about it (`acp::keeping`, which reads the agent's own `initialize` again at the moment of the press and says `NotOffered` for an older agent that
//! lacks what its card lists here).
//!
//! It is one exhaustive table and not a field of the thirteen cards: a card that is added has to say here what its agent advertises, or this does not compile, and a
//! guess is never the answer: where nothing was seen the answer is `NONE`, which is what the row then says (`Cursio's record only`).
//!
//! WHERE EACH WAS SEEN. Claude Code, Codex and pi: the recorded handshakes of `src/acp/tests/wires/` (`claude-0.99.0`: `additionalDirectories`, `delete`; `codex-2.3.0`:
//! the same two; `pi-0.0.34`: `delete`). `title` is Codex's of 2.6.0 and later, by the adapter's own source (it lists `title` and answers `session/set_title`); Claude Code's
//! adapter lists none (a rename of a Claude Code session is the typed `/rename` of its Thread, which is words and not a method). Devin and Antigravity: their cards
//! (`devin.rs`, `antigravity.rs`: `initialize` as the agents answered it when they were looked at). omp, dsh, Droid, Hermes Agent, Cursor Agent, OpenCode, Gemini CLI and
//! Grok list none of the three that were looked at.
//!
//! A FOLDER BY A FLAG. omp lists none of them in its protocol, and its own `--help` says `--add-dir=<value>  Add a workspace directory beyond the working directory (repeatable)`: a
//! program that is started with the flag works in the folders from its first moment, so its card names the flag and the Thread puts it in the words that start omp
//! (`acp::options::with_folder_flag`), where the protocol's way is a field of `session/new`. Both are `takes_folders`; only the protocol's is a claim about `initialize`.

use super::VendorId;

/// What an agent lists of the sessions it keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionReach {
    /// `sessionCapabilities.delete`: `session/delete` takes a session out of the agent's own list.
    pub delete: bool,
    /// `sessionCapabilities.title`: `session/set_title` gives a session a name in the agent's own list.
    pub title: bool,
    /// `sessionCapabilities.additionalDirectories`: `session/new` takes folders besides the one the agent works in.
    pub folders: bool,
    /// The flag of the agent's own start line that gives it a folder besides the one it works in, for an agent that lists no `additionalDirectories` but has the flag in its own
    /// `--help` (omp's `--add-dir`). A Thread of it is started with one flag for each folder that was added.
    pub folder_flag: Option<&'static str>,
}

impl SessionReach {
    /// An agent that lists none of them, or that nobody has seen list one.
    pub const NONE: SessionReach = SessionReach { delete: false, title: false, folders: false, folder_flag: None };

    /// A Thread of the agent can be given a folder besides the one it works in, by the protocol or by the flag of its start line: `Add folder…` is offered for it.
    pub fn takes_folders(&self) -> bool {
        self.folders || self.folder_flag.is_some()
    }
}

/// What the agent of this card lists.
pub fn of(vendor: VendorId) -> SessionReach {
    match vendor {
        VendorId::Claude => SessionReach { delete: true, title: false, folders: true, folder_flag: None },
        VendorId::Codex => SessionReach { delete: true, title: true, folders: true, folder_flag: None },
        VendorId::Pi => SessionReach { delete: true, title: false, folders: false, folder_flag: None },
        VendorId::Devin => SessionReach { delete: true, title: false, folders: true, folder_flag: None },
        VendorId::Antigravity => SessionReach { delete: false, title: false, folders: true, folder_flag: None },
        // `omp --help` lists `--add-dir=<value>`, repeatable. Its protocol lists no `additionalDirectories`, so the folder goes on the line that starts it.
        VendorId::Omp => SessionReach { folder_flag: Some("--add-dir"), ..SessionReach::NONE },
        VendorId::Cursor | VendorId::OpenCode | VendorId::Gemini | VendorId::Grok | VendorId::Dsh | VendorId::Droid | VendorId::Hermes => SessionReach::NONE,
        #[cfg(any(test, test_support))]
        VendorId::Tenth => SessionReach::NONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// The `sessionCapabilities` of the agent that a recorded handshake of `src/acp/tests/wires/` shows.
    fn recorded(file: &str) -> Vec<String> {
        let path = crate::testkit::tree::root().join("core/src/acp/tests/wires").join(file);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
        for line in text.lines() {
            let Ok(record) = serde_json::from_str::<Value>(line) else { continue };
            let Some(message) = record.get("line").and_then(Value::as_str).and_then(|line| serde_json::from_str::<Value>(line).ok()) else { continue };
            if let Some(sessions) = message.pointer("/result/agentCapabilities/sessionCapabilities").and_then(Value::as_object) {
                return sessions.keys().cloned().collect();
            }
        }
        panic!("{file} has no `initialize` answer");
    }

    #[test]
    fn the_table_never_claims_what_a_recorded_handshake_does_not_show() {
        for (vendor, file) in [
            (VendorId::Claude, "claude-0.99.0-handshake.jsonl"),
            (VendorId::Codex, "codex-2.3.0-handshake.jsonl"),
            (VendorId::Pi, "pi-0.0.34-handshake-unsigned.jsonl"),
            (VendorId::Omp, "omp-18.13.3-acp-handshake.jsonl"),
            (VendorId::Dsh, "dsh-0.0.1-handshake.jsonl"),
        ] {
            let shown = recorded(file);
            let says = of(vendor);
            assert!(!says.delete || shown.iter().any(|key| key == "delete"), "{vendor:?}: the table lists a delete that {file} does not show: {shown:?}");
            assert!(!says.folders || shown.iter().any(|key| key == "additionalDirectories"), "{vendor:?}: folders: {file}: {shown:?}");
            // A card that says nothing is a card whose agent was seen to list nothing, never one that was forgotten. The flag of a start line is no claim about `initialize`
            // (omp's card has one and its recorded handshake lists nothing): only the protocol's three are looked at here.
            if (SessionReach { folder_flag: None, ..says }) == SessionReach::NONE {
                assert!(!shown.iter().any(|key| matches!(key.as_str(), "delete" | "title" | "additionalDirectories")), "{vendor:?} lists what its card does not say: {shown:?}");
            }
        }
        // The title of Codex is the adapter of 2.6.0's, which no recorded handshake of ours is of yet.
        assert!(of(VendorId::Codex).title);
        assert!(!recorded("codex-2.3.0-handshake.jsonl").iter().any(|key| key == "title"), "if the recorded Codex lists a title now, the doc above is out of date");
    }

    #[test]
    fn omp_takes_a_folder_by_the_flag_of_its_own_start_line_and_the_flag_is_one_its_card_names() {
        let reach = of(VendorId::Omp);
        assert_eq!(reach.folder_flag, Some("--add-dir"), "omp's own help says `--add-dir=<value>`, repeatable");
        assert!(!reach.folders && reach.takes_folders(), "it lists no field of the protocol, and a Thread may still be given a folder: by the flag");
        // The flag is one that the card of the agent lists as taking a value, so that a start line that carries it comes back as it was typed (`restore_flags`).
        for vendor in VendorId::ALL.iter().copied() {
            let Some(flag) = of(vendor).folder_flag else { continue };
            assert!(!of(vendor).folders, "{vendor:?}: an agent that lists the protocol's field is told the folder there, and no flag is put on its line");
            assert!(vendor.spec().terminal_picks.typed.iter().any(|typed| typed.flag == flag && typed.takes_value), "{vendor:?}: its card does not list {flag} as a flag with a value");
        }
        // And the flag is on no other card: only omp has been seen to have it without the protocol.
        let by_flag: Vec<VendorId> = VendorId::ALL.iter().copied().filter(|vendor| of(*vendor).folder_flag.is_some()).collect();
        assert_eq!(by_flag, [VendorId::Omp]);
        // Every agent that was offered `Add folder…` still is.
        let takers: Vec<VendorId> = VendorId::ALL.iter().copied().filter(|vendor| of(*vendor).takes_folders()).collect();
        assert_eq!(takers, [VendorId::Claude, VendorId::Codex, VendorId::Omp, VendorId::Antigravity, VendorId::Devin]);
    }

    #[test]
    fn what_is_offered_is_what_four_agents_list_and_not_one_more() {
        let deletes: Vec<VendorId> = VendorId::ALL.iter().copied().filter(|vendor| of(*vendor).delete).collect();
        assert_eq!(deletes, [VendorId::Claude, VendorId::Codex, VendorId::Pi, VendorId::Devin], "the agents that list `session/delete`");
        let titles: Vec<VendorId> = VendorId::ALL.iter().copied().filter(|vendor| of(*vendor).title).collect();
        assert_eq!(titles, [VendorId::Codex], "the agents that list `session/set_title`");
    }
}
