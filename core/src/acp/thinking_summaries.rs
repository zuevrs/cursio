//! The switch `Thinking summaries` (`thinking_summaries`) as the engine of a Claude Code Thread reads it. Recent Claude models send a thought with no text unless the client asks for a
//! summary of it, and the adapter streams a thought only where its block has text, so a Thread that never asks has no `Thought` rows to show, however many times the model thought
//! (the reading of the adapter's `acp-agent.js`, and the wire seen with the pinned adapter 0.113.0, X14 of the parity study: with nothing set the request says
//! `thinking: {type: adaptive, display: updates}`; with `display: summarized` the text of the thought comes back). With the switch on, the requests that begin a session or go back to one carry
//! `thinking: {type: adaptive, display: summarized}` in `_meta.claudeCode.options`, the same value that the adapter makes of its own variable `CLAUDE_CODE_THINKING_DISPLAY=summarized`, and a
//! client's options win over what the adapter works out for itself (`session.rs`: `with_thinking_summaries`).
//!
//! It is the request and not that variable because a warm adapter (`warm`) is started before a switch of the settings is moved, and the request is made when a Thread begins: the next Thread
//! takes the switch, and one that runs keeps what it began with. Off, which is how it starts, nothing is added and Claude Code thinks as its own settings and its default say.
//!
//! The person's own word comes first, as it does for every name that Cursio gives Claude Code (`vendors::forced_effort::tool_search_in`): a person who set how many tokens it may think
//! (`MAX_THINKING_TOKENS`) or how its thoughts are shown (`CLAUDE_CODE_THINKING_DISPLAY`) in the environment Cursio runs in has chosen, the adapter works the choice out from those two names,
//! and the option of a client would replace it. Nothing is written into the person's settings.

use serde_json::{Value, json};

/// The two names that the adapter reads to decide how Claude Code thinks (`resolveThinkingConfig`): what the person set there is theirs, and the switch gives way to it.
const THEIRS: [&str; 2] = ["MAX_THINKING_TOKENS", "CLAUDE_CODE_THINKING_DISPLAY"];

/// Whether a session of Claude Code is asked for summaries of its thoughts: the switch is on and the person has set none of the names in `THEIRS` (`own` says whether a name is in the environment
/// that Cursio runs in; an empty value is theirs too).
pub(super) fn asked(switch_on: bool, own: &dyn Fn(&str) -> bool) -> bool {
    switch_on && !THEIRS.iter().any(|name| own(name))
}

/// `asked` for this computer, as it is now: the config's switch (`thinking_summaries`, off unless the file says `true`) and the environment this process runs in. The engine asks at each request that
/// begins a session or goes back to one, so a switch of the settings reaches the next Thread and never one that runs.
pub(super) fn by_config() -> bool {
    let (config, _) = crate::config::Config::load();
    asked(config.thinking_summaries, &|name| std::env::var_os(name).is_some())
}

/// The value of the option `thinking` for a session that asks for summaries: the adapter's own words for adaptive thinking whose text is a summary. Built key by key: they are protocol words and
/// no text that a person reads.
pub(super) fn option() -> Value {
    let mut thinking = serde_json::Map::new();
    thinking.insert("type".to_string(), json!("adaptive"));
    thinking.insert("display".to_string(), json!("summarized"));
    Value::Object(thinking)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_option_is_asked_for_only_where_the_switch_is_on_and_the_person_set_no_word_of_their_own() {
        assert!(!asked(false, &|_| false), "off is how it starts: nothing is asked");
        assert!(asked(true, &|_| false));
        // Another variable of theirs is none of its business; either of the two that the adapter reads is theirs and stops it, whatever it holds.
        assert!(asked(true, &|name| name == "ENABLE_TOOL_SEARCH"));
        for name in ["MAX_THINKING_TOKENS", "CLAUDE_CODE_THINKING_DISPLAY"] {
            assert!(!asked(true, &|own| own == name), "{name} is the person's");
        }
        assert!(!asked(false, &|name| name == "MAX_THINKING_TOKENS"));
    }

    #[test]
    fn the_option_says_adaptive_thinking_with_summaries_and_nothing_else() {
        assert_eq!(option(), json!({"type": "adaptive", "display": "summarized"}));
    }
}
