//! What the agent's own screen is started with, from what the person had picked in its Thread (`build176_switch_keeps_the_picks`, s2; A635 and A636).
//!
//! The Thread's model and effort used to be lost on the way to the agent's screen: the line that opens the screen said the session and nothing else, so the
//! screen began at the agent's own defaults (and at whatever its settings say), and the person read another model and another level than the ones they had set. A
//! card says which of a Thread's options its CLI takes as a flag of its own, and in which words. ONLY a flag that the agent's own `--help` names is written
//! down (the saved helps are in `.par/ref/agent_help/`), a value goes on the line only where the card's own words have it, and an agent whose help names no flag
//! for an option gets none: its screen begins as it did. Nothing a person picked is put in a shell as it stands: `Product::terminal_with` quotes every word.

use crate::chat::Setting;

/// The flag with which an agent's CLI takes how much the model thinks, and the levels it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffortFlag {
    /// The flag, as the agent's `--help` writes it (`--effort`).
    pub flag: &'static str,
    /// The levels, as that help words them. A pick that is not among them (the agent's own `default`, a level of another agent) is not put on the line.
    pub levels: &'static [&'static str],
}

/// Which of a Thread's options the agent's own screen is started with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalPicks {
    /// The model goes on the line with the card's `terminal_model_flag` (the flag that helpers started with a model already use).
    pub model: bool,
    /// How much the model thinks, where the CLI has a flag for it.
    pub effort: Option<EffortFlag>,
}

impl TerminalPicks {
    /// An agent whose help names no flag for any of them.
    pub const NONE: TerminalPicks = TerminalPicks { model: false, effort: None };

    /// The words that go on the line after the agent's program, for `picks`: the model's flag and the model, then the effort's flag and the level. Nothing for an
    /// option that the card has no flag for, for a pick that is the agent's own choice (`default`), and for a value that is not a word of the card's.
    pub fn words(&self, model_flag: Option<&'static str>, picks: &[Setting]) -> Vec<String> {
        let mut words = Vec::new();
        if let (true, Some(flag)) = (self.model, model_flag)
            && let Some(model) = picks.iter().find(|pick| is_model(pick)).map(|pick| pick.current.trim()).filter(|model| is_a_model(model))
        {
            words.extend([flag.to_string(), model.to_string()]);
        }
        if let Some(effort) = &self.effort {
            let level = picks.iter().find(|pick| is_effort(pick)).map(|pick| pick.current.trim().to_ascii_lowercase());
            if let Some(level) = level.filter(|level| effort.levels.contains(&level.as_str())) {
                words.extend([effort.flag.to_string(), level]);
            }
        }
        words
    }
}

fn is_model(pick: &Setting) -> bool {
    pick.id == "model" || pick.category == "model"
}

fn is_effort(pick: &Setting) -> bool {
    pick.category == "thought_level" || pick.id == "thought_level"
}

/// Whether `value` is a model's name that a CLI can be given: one word with no control character and no space, that does not begin with a hyphen (a CLI would take it for a
/// flag of its own), and not the agent's `default`, which is its own choice and no name.
fn is_a_model(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && !value.starts_with('-')
        && !value.chars().any(|ch| ch.is_control() || ch.is_whitespace())
        && !value.eq_ignore_ascii_case("default")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::Product;
    use crate::vendors::VendorId;

    fn pick(id: &str, category: &str, current: &str) -> Setting {
        Setting { id: id.into(), name: id.into(), category: category.into(), current: current.into(), choices: Vec::new(), note: String::new() }
    }

    /// The model `opus` at the level `xhigh`, as Claude Code's Thread has them.
    fn claude_picks() -> Vec<Setting> {
        vec![pick("model", "model", "opus"), pick("effort", "thought_level", "xhigh")]
    }

    fn words(line: &str) -> Vec<&str> {
        line.split_whitespace().collect()
    }

    #[test]
    fn claude_is_started_with_the_model_and_the_effort_of_its_thread_right_after_its_name() {
        let line = Product::Claude.terminal_with(Some("abc-1"), &claude_picks()).expect("the agent has a screen");
        assert_eq!(line, "claude --model opus --effort xhigh --resume abc-1");
        assert!(line.ends_with("--effort xhigh --resume abc-1"));
        // A screen that begins anew (nothing written to go back to) takes them as well.
        assert_eq!(Product::Claude.terminal_with(None, &claude_picks()).as_deref(), Some("claude --model opus --effort xhigh"));
    }

    #[test]
    fn a_pick_that_is_the_agents_own_choice_is_no_flag() {
        let at_default = vec![pick("model", "model", "default"), pick("effort", "thought_level", "default")];
        for session in [Some("abc-1"), None] {
            assert_eq!(Product::Claude.terminal_with(session, &at_default), Product::Claude.terminal(session), "{session:?}");
        }
        assert_eq!(Product::Claude.terminal_with(Some("abc-1"), &[]), Product::Claude.terminal(Some("abc-1")), "nothing was picked");
    }

    #[test]
    fn a_value_that_is_not_one_of_the_cards_words_never_reaches_the_line() {
        let today = Product::Claude.terminal(Some("abc-1"));
        for level in ["turbo", "xhigh; rm -rf ~", "$(reboot)", "", "ultra", "  "] {
            let picks = vec![pick("effort", "thought_level", level)];
            assert_eq!(Product::Claude.terminal_with(Some("abc-1"), &picks), today, "level {level:?}");
        }
        // A model with a space or a control character in it is no name that a CLI can be given, and one that begins with a hyphen would be read as a flag.
        for model in ["two words", "tab\there", "new\nline", "", "-x", "--dangerously-skip-permissions"] {
            let picks = vec![pick("model", "model", model)];
            assert_eq!(Product::Claude.terminal_with(Some("abc-1"), &picks), today, "model {model:?}");
        }
        // The case of a level is the person's, not the card's.
        let picks = vec![pick("effort", "thought_level", "XHigh")];
        assert_eq!(Product::Claude.terminal_with(Some("abc-1"), &picks).as_deref(), Some("claude --effort xhigh --resume abc-1"));
    }

    #[test]
    fn what_a_model_name_could_do_in_a_shell_is_quoted() {
        let picks = vec![pick("model", "model", "a;b$c'd")];
        let line = Product::Claude.terminal_with(Some("abc-1"), &picks).expect("the agent has a screen");
        assert_eq!(line, r#"claude --model 'a;b$c'\''d' --resume abc-1"#);
    }

    #[test]
    fn an_agent_whose_help_names_no_effort_flag_is_started_with_the_model_only_and_before_its_subcommand() {
        // Codex: `-m, --model` is a flag of the program, and its `resume` is a subcommand that comes after the program's own flags. Its help names no effort flag.
        assert_eq!(Product::Codex.terminal_with(Some("abc-1"), &claude_picks()).as_deref(), Some("codex --model opus resume abc-1"));
        // OpenCode and Cursor Agent: the model only too.
        for product in [Product::OpenCode, Product::Cursor] {
            let line = product.terminal_with(None, &claude_picks()).expect("the agent has a screen");
            assert_eq!(words(&line), [product.key(), "--model", "opus"], "{product:?}");
        }
    }

    #[test]
    fn omp_and_pi_take_their_thinking_level_as_their_help_words_it() {
        let picks = vec![pick("model", "model", "m1"), pick("thinking", "thought_level", "high")];
        assert_eq!(words(&Product::Omp.terminal_with(None, &picks).expect("a screen")), ["omp", "--model", "m1", "--thinking", "high"]);
        assert_eq!(words(&Product::Pi.terminal_with(None, &picks).expect("a screen")), ["pi", "--model", "m1", "--thinking", "high"]);
        // omp's help has `auto` and `max`, pi's does not have them.
        let auto = vec![pick("thinking", "thought_level", "auto"), pick("model", "model", "default")];
        assert_eq!(words(&Product::Omp.terminal_with(None, &auto).expect("a screen")), ["omp", "--thinking", "auto"]);
        assert_eq!(Product::Pi.terminal_with(None, &auto), Product::Pi.terminal(None));
    }

    #[test]
    fn an_agent_with_no_flag_is_started_as_it_always_was() {
        // dsh's help has no model or effort flag; Gemini and Grok have no help on this Mac to read a flag from.
        let mut checked = Vec::new();
        for id in VendorId::ALL {
            let card = id.spec();
            let Some(product) = Product::try_from(id).ok().filter(|_| card.terminal_picks == TerminalPicks::NONE) else { continue };
            checked.push(card.key);
            for session in [Some("abc-1"), None] {
                assert_eq!(product.terminal_with(session, &claude_picks()), product.terminal(session), "{} {session:?}", card.key);
            }
        }
        assert!(checked.contains(&"dsh"), "dsh is one of them: {checked:?}");
    }

    #[test]
    fn six_cards_take_the_model_and_three_take_the_level() {
        let with_model: Vec<&str> = VendorId::ALL.iter().map(|id| id.spec()).filter(|card| card.terminal_picks.model).map(|card| card.key).collect();
        assert_eq!(with_model, ["claude", "codex", "omp", "pi", "cursor", "opencode"], "the agents whose help was read for `--model`");
        let with_level: Vec<&str> = VendorId::ALL.iter().map(|id| id.spec()).filter(|card| card.terminal_picks.effort.is_some()).map(|card| card.key).collect();
        assert_eq!(with_level, ["claude", "omp", "pi"], "the agents whose help names a flag for it");
    }

    #[test]
    fn every_flag_of_a_card_is_one_that_can_be_typed() {
        for id in VendorId::ALL {
            let card = id.spec();
            if card.terminal_picks.model {
                assert!(card.terminal_model_flag.is_some_and(|flag| flag.starts_with('-')), "{id:?}: the model goes on the line with the card's own flag");
            }
            if let Some(effort) = card.terminal_picks.effort {
                assert!(effort.flag.starts_with("--") && !effort.levels.is_empty(), "{id:?}");
                assert!(effort.levels.iter().all(|level| !level.is_empty() && level.chars().all(|ch| ch.is_ascii_lowercase())), "{id:?}: the levels are plain words");
                assert!(!effort.levels.contains(&"default"), "{id:?}: `default` is the agent's own choice and no level to give it");
            }
        }
    }
}
