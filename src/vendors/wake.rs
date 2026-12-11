//! Whether an agent can be let go of while its Thread is quiet and come back from its session, with what was said in it (`VendorSpec::wake`,
//! the last slice of the card; the rule that reads it is `workspace/asleep.rs`, and the engine's own half is `acp/engine/asleep.rs`).
//!
//! A Thread that lets its agent go keeps its rows on the screen and the session's id, and the next message starts the agent again and
//! goes back to that session by the way a resumed Thread already does (`session/load`, or `session/resume` where the agent has only
//! that). So the fact that matters is not what the agent CLAIMS at its start (the engine reads that too, and a Thread whose agent did
//! not claim it is never slept) but whether Cursio has SEEN the agent do it: an agent is `Load` or `Resume` only where a recorded
//! handshake of the real agent says so (`src/vendors/traces/`) or where the Sessions panel already resumes its Threads this way and
//! it is shipped; anything less is `Never`, with the reason in words, so that nobody turns it on by habit.
//!
//! The danger that this guards is the one the feature has: an agent that was let go of and cannot come back with its context is a Thread
//! that lost its memory in the middle of a job. Sleeping only where it is certain costs a few hundred megabytes on the agents that are
//! not certain, and nothing else.

/// How one agent comes back from its session after its process was ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wake {
    /// `session/load`: the agent goes back to the session by its id and tells what was said in it again (the window already has the rows
    /// and does not show that telling a second time).
    Load,
    /// `session/resume`: the agent goes on from the session and tells nothing of it (a window has the rows already, so nothing is lost).
    Resume,
    /// Not with certainty. The words are why, in the card's own line, for the next person who is tempted to change it.
    Never(&'static str),
}

impl Wake {
    /// Whether the card says that the agent comes back, either way.
    pub const fn comes_back(self) -> bool {
        !matches!(self, Wake::Never(_))
    }

    /// The reason that the card gives for not sleeping the agent, none when it comes back.
    pub const fn why_not(self) -> Option<&'static str> {
        match self {
            Wake::Never(why) => Some(why),
            Wake::Load | Wake::Resume => None,
        }
    }
}

/// What a card that has said nothing of this is: an agent that is not known is never let go of.
pub const NOT_KNOWN: Wake = Wake::Never("no card says that this agent comes back from its session");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendors::VendorId;

    /// One row for each agent: what its card says, and the single line of why it is so (the recorded handshake or the shipped path).
    /// A fact about a new agent is a row here and a line in its card; a row that no longer matches its card is a decision to look at.
    /// Mended to the new fact (the card of Droid): a tenth row, and the table said nine.
    const TABLE: [(VendorId, Wake); 13] = [
        // The Sessions panel resumes Claude Code's Threads through `claude-agent-acp`'s `session/load`; the history is Claude Code's own files.
        (VendorId::Claude, Wake::Load),
        // The registry's `codex-acp` goes back to a thread with `thread/resume`; `codex_bridge` is built for exactly that path.
        (VendorId::Codex, Wake::Load),
        // `omp acp` says `loadSession` and `sessionCapabilities.resume` (traces/omp), and its files are read by `sessions`.
        (VendorId::Omp, Wake::Load),
        (VendorId::Pi, Wake::Never("")),
        // The recorded handshake of `cursor-agent acp` says `loadSession: true` (traces/cursor).
        (VendorId::Cursor, Wake::Load),
        // The recorded handshake of `opencode acp` says `loadSession: true` (traces/opencode).
        (VendorId::OpenCode, Wake::Load),
        // Mended to the new fact (a real go-back of 2026-12-09, `traces/gemini/gemini_resume.jsonl`, read by `wake_traces_tests`): `session/load` told the old answer again and the next answer held the word only the first turn had.
        (VendorId::Gemini, Wake::Load),
        // The same (`traces/grok/grok_resume.jsonl`).
        (VendorId::Grok, Wake::Load),
        // dsh answers `session/resume` with nothing of what was said (`dsh_history` reads it from its own file where a window needs it).
        (VendorId::Dsh, Wake::Resume),
        // Mended to the new fact: Droid's handshake says `loadSession` and `resume`, and a real go-back of 2026-12-09 shows a session coming back with what was said in it (`traces/droid/droid_resume.jsonl`).
        (VendorId::Droid, Wake::Load),
        // Mended to the new fact (a real go-back of 2026-12-11, `traces/hermes/hermes_resume.jsonl`, read by `wake_traces_tests`): Hermes Agent's handshake says `loadSession` and `sessionCapabilities.resume`, and `session/load` of
        // the session of an earlier process replayed its rows (the person's words, the thought, the call of its memory tool, the old answer) and the next answer held the word that only the first turn had been given.
        (VendorId::Hermes, Wake::Load),
        // Mended to the new fact: the `initialize` of a real `agy acp` says `loadSession: true` and lists `load` and `resume`, and a real go-back of 2026-12-09 shows a session coming back with what was said in it
        // (`traces/antigravity/antigravity_resume.jsonl`).
        (VendorId::Antigravity, Wake::Load),
        // Mended to the new fact (a real go-back of 2026-12-11, `traces/devin/devin_resume.jsonl`, read by `wake_traces_tests`): Devin's answer to `initialize` says `loadSession` and lists no `resume`, and `session/load` told
        // the old answer again and the next answer held the word that only the first turn had been given, so its only way back is seen.
        (VendorId::Devin, Wake::Load),
    ];

    fn same_kind(card: Wake, wanted: Wake) -> bool {
        std::mem::discriminant(&card) == std::mem::discriminant(&wanted)
    }

    #[test]
    fn each_agents_card_says_how_it_comes_back() {
        for (id, wanted) in TABLE {
            let card = id.spec().wake;
            assert!(same_kind(card, wanted), "{}: the card says {card:?}, this table says {wanted:?}", id.spec().display_name);
        }
    }

    #[test]
    fn the_table_names_every_agent_once() {
        for id in VendorId::ALL {
            assert_eq!(TABLE.iter().filter(|(row, _)| *row == id).count(), 1, "{id:?} has one row");
        }
    }

    #[test]
    fn an_agent_that_is_never_let_go_of_says_why() {
        for id in VendorId::ALL {
            let card = id.spec().wake;
            if let Wake::Never(why) = card {
                assert!(why.len() > 20, "{}: a reason in words, not a mark ({why:?})", id.spec().display_name);
                assert!(!why.ends_with('.'), "{}: the reason is a clause, as the other cards write theirs", id.spec().display_name);
                assert_eq!(card.why_not(), Some(why), "{}: the reason that is asked for is the one that the card holds", id.spec().display_name);
            }
            assert_eq!(card.comes_back(), card.why_not().is_none());
        }
    }

    #[test]
    fn only_a_recorded_or_shipped_way_back_is_certain() {
        // Claude, Codex, omp, Cursor Agent, OpenCode, Gemini CLI, Grok, Droid, Hermes Agent, Antigravity and Devin come back by `session/load`, dsh by `session/resume`; pi never.
        // Mended to the new fact: Gemini CLI, Grok, Droid and Antigravity were seen to come back from `session/load` with what was said in it (2026-12-09, `wake_traces_tests`), and so were Hermes Agent and Devin (2026-12-11).
        let back: Vec<_> = VendorId::ALL.into_iter().filter(|id| id.spec().wake.comes_back()).collect();
        assert_eq!(
            back,
            [
                VendorId::Claude,
                VendorId::Codex,
                VendorId::Omp,
                VendorId::Cursor,
                VendorId::OpenCode,
                VendorId::Gemini,
                VendorId::Grok,
                VendorId::Dsh,
                VendorId::Droid,
                VendorId::Hermes,
                VendorId::Antigravity,
                VendorId::Devin
            ]
        );
    }

    #[test]
    fn an_agent_with_no_card_is_not_known_to_come_back() {
        assert!(!NOT_KNOWN.comes_back());
        assert!(NOT_KNOWN.why_not().is_some());
    }
}
