//! What the agent's own screen is started with, from what the person had picked in its Thread (`build176_switch_keeps_the_picks`, s2; A635 and A636).
//!
//! The Thread's model and effort used to be lost on the way to the agent's screen: the line that opens the screen said the session and nothing else, so the
//! screen began at the agent's own defaults (and at whatever its settings say), and the person read another model and another level than the ones they had set. A
//! card says which of a Thread's options its CLI takes as a flag of its own, and in which words. ONLY a flag that the agent's own `--help` names is written
//! down, a value goes on the line only where the card's own words have it, and an agent whose help names no flag
//! for an option gets none: its screen begins as it did. Nothing a person picked is put in a shell as it stands: `Product::terminal_with` quotes every word.
//! Where the person's own settings force a level (Claude Code's `CLAUDE_CODE_EFFORT_LEVEL`, `forced_effort.rs`) the line carries no level at all (`words_in`): the agent ranks that level
//! above the flag, and the file is the person's.

use crate::chat::Setting;

/// The flag with which an agent's CLI takes how much the model thinks, and the levels it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffortFlag {
    /// The flag, as the agent's `--help` writes it (`--effort`; Codex's `-c`).
    pub flag: &'static str,
    /// The key that the level is the value of, where the flag is a general `key=value` one and not the level's own (Codex's `-c, --config <key=value>` and the key of its
    /// config file, `model_reasoning_effort`, `fix255`): the two words are then the flag and `key=level`. None: the flag and the level (Claude's `--effort xhigh`).
    pub key: Option<&'static str>,
    /// The levels, as that help words them. A pick that is not among them (the agent's own `default`, a level of another agent) is not put on the line.
    pub levels: &'static [&'static str],
}

/// A flag of an agent's own `--help` that a person types by hand and that comes back with the agent after a restart of the server: it narrows what the agent does or moves where it keeps
/// its things (`pi --tools read`, `omp --profile work`, `codex --add-dir DIR`). Only a flag whose help says how many words it takes is listed, so that a flag with a value is never kept
/// without it (kept alone, it would take the next flag of the line for its value) and a switch never takes a word of the person's own message (`restore_flags`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypedFlag {
    /// The flag as the help writes it, a long one (`--tools`) or a short one (`-t`): each spelling of a flag is a row of its own.
    pub flag: &'static str,
    /// Whether the word after it is its value (`--tools <tools>`), and not a switch (`--no-tools`).
    pub takes_value: bool,
}

/// A flag that is a switch, for the list of a card's `TerminalPicks::typed`.
pub const fn switch(flag: &'static str) -> TypedFlag {
    TypedFlag { flag, takes_value: false }
}

/// A flag that has a value of its own, for the list of a card's `TerminalPicks::typed`.
pub const fn valued(flag: &'static str) -> TypedFlag {
    TypedFlag { flag, takes_value: true }
}

/// Which of a Thread's options the agent's own screen is started with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalPicks {
    /// The model goes on the line with the card's `terminal_model_flag` (the flag that helpers started with a model already use).
    pub model: bool,
    /// How much the model thinks, where the CLI has a flag for it.
    pub effort: Option<EffortFlag>,
    /// The other flags of the agent's own screen that a person types by hand and that it comes back with after a restart (`vendors::restore_flags`); none where the card lists none, which
    /// is what an agent whose help was not read for them has.
    pub typed: &'static [TypedFlag],
}

impl TerminalPicks {
    /// An agent whose help names no flag for any of them.
    pub const NONE: TerminalPicks = TerminalPicks { model: false, effort: None, typed: &[] };

    /// The words that go on the line after the agent's program, for `picks`: the model's flag and the model, then the effort's flag and the level. Nothing for an
    /// option that the card has no flag for, for a pick that is the agent's own choice (`default`), and for a value that is not a word of the card's.
    pub fn words(&self, model_flag: Option<&'static str>, picks: &[Setting]) -> Vec<String> {
        self.words_in(model_flag, picks, false)
    }

    /// `words` for a screen where the person's own settings force a level of effort (`level_forced`; `fix294_claude_forced_level_respected`, A675). The agent ranks that level above the
    /// card's flag and above every pick, so a level on the line would only say another one than the screen shows (the screen read `max` where the Thread had `xhigh`, A635), and the file is
    /// the person's: the line carries no level at all and the screen says what the file says, as it does by itself (`build196` beat the file with a settings document on the line; it is out).
    /// The model is the flag's own, as ever.
    pub fn words_in(&self, model_flag: Option<&'static str>, picks: &[Setting], level_forced: bool) -> Vec<String> {
        let mut words = Vec::new();
        if let (true, Some(flag)) = (self.model, model_flag)
            && let Some(model) = picks.iter().find(|pick| is_model(pick)).map(|pick| pick.current.trim()).filter(|model| is_a_model(model))
        {
            words.extend([flag.to_string(), model.to_string()]);
        }
        if let Some(effort) = &self.effort
            && !level_forced
        {
            let level = picks.iter().find(|pick| is_effort(pick)).map(|pick| pick.current.trim().to_ascii_lowercase());
            if let Some(level) = level.filter(|level| effort.levels.contains(&level.as_str())) {
                let value = match effort.key {
                    Some(key) => format!("{key}={level}"),
                    None => level,
                };
                words.extend([effort.flag.to_string(), value]);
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
pub(super) fn is_a_model(value: &str) -> bool {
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

    /// The line of `product`'s screen for `picks` begun on this computer, where an OpenCode is read as the 1 line: the one of its two lines whose screen takes `--model`, and only
    /// where its program is read as that (`vendors::opencode::here`). The screens of the other agents do not ask where they begin.
    fn begun_here(product: Product, session: Option<&str>, picks: &[Setting]) -> String {
        let opencode = product == Product::OpenCode;
        let _one = opencode.then(|| crate::vendors::opencode::forced(crate::vendors::opencode::Line::One));
        product.terminal_with_in(session, picks, opencode.then_some("/work/app")).expect("the agent has a screen")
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

    /// Mended to the new fact (`fix255`, rule 8): this test said that Codex's help names no effort flag and pinned `codex --model opus resume abc-1`. Codex's help names the general
    /// `-c, --config <key=value>` and `model_reasoning_effort` is its key for the level, so Codex has its own test below; the two agents left with no way to give the level on the
    /// line are Cursor Agent (its effort is inside the model word) and OpenCode.
    #[test]
    fn an_agent_whose_help_names_no_way_to_set_the_effort_is_started_with_the_model_only() {
        // Mended to the new fact: OpenCode's screen takes `--model` only where its program is read as the 1 line, and `terminal_with` begins a screen on another computer.
        for product in [Product::OpenCode, Product::Cursor] {
            let line = begun_here(product, None, &claude_picks());
            assert_eq!(words(&line), [product.key(), "--model", "opus"], "{product:?}");
        }
    }

    /// Codex's help has no flag of its own for the level, but its `-c, --config <key=value>` takes any key of its config file and `model_reasoning_effort` is the key of the
    /// level (`fix255`; A635, A549 (3)): its screen began at the level of the person's `config.toml` (`GPT-6.1-Sol ultra`) while the Thread had been set to High, and the
    /// person read another level than the one they had set. Like `--model` the flag is the program's own and stands before its `resume` subcommand.
    #[test]
    fn codex_is_started_at_the_level_of_its_thread_through_its_config_flag_and_before_its_subcommand() {
        let picks = |level: &str| vec![pick("model", "model", "M"), pick("reasoning_effort", "thought_level", level)];
        let line = Product::Codex.terminal_with(Some("abc-1"), &picks("high")).expect("the agent has a screen");
        assert_eq!(line, "codex --model M -c model_reasoning_effort=high resume abc-1");
        // A screen that begins anew (nothing written to go back to) takes the level as well.
        assert_eq!(Product::Codex.terminal_with(None, &picks("high")).as_deref(), Some("codex --model M -c model_reasoning_effort=high"));
        // Every stop that its Thread offers (the adapter's `reasoning_effort`, `fixtures/codex.json`) goes on as the one word `key=level`, in the case that the card has it.
        for level in ["low", "medium", "high", "xhigh", "max", "ultra"] {
            let line = Product::Codex.terminal_with(None, &picks(&level.to_ascii_uppercase())).expect("a screen");
            assert_eq!(line, format!("codex --model M -c model_reasoning_effort={level}"), "level {level:?}");
        }
        // The agent's own `default` is no level, `minimal` is no stop of the Thread that its adapter offers (a Thread at it begins as it did), and a word that is not a stop
        // never reaches the line: the model still does.
        for level in ["default", "minimal", "turbo", "xhigh; rm -rf ~", "$(reboot)", "-c", "", "  "] {
            assert_eq!(Product::Codex.terminal_with(Some("abc-1"), &picks(level)).as_deref(), Some("codex --model M resume abc-1"), "level {level:?}");
        }
        // The plain line, which a start that a person typed and a Thread with no picks are given, is not changed by any of it.
        assert_eq!(Product::Codex.terminal(Some("abc-1")).as_deref(), Some("codex resume abc-1"));
        assert_eq!(Product::Codex.terminal_with(Some("abc-1"), &[]), Product::Codex.terminal(Some("abc-1")));
        // Cursor Agent and OpenCode have no such key: the level of their Thread is not on their line.
        for product in [Product::OpenCode, Product::Cursor] {
            let line = begun_here(product, None, &picks("high"));
            assert_eq!(words(&line), [product.key(), "--model", "M"], "{product:?}");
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
        // dsh's help has no model or effort flag; Gemini has no help on this Mac to read a flag from (Grok's help was read: it takes the model, `grok_real_card_tests.rs`).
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
    fn six_cards_take_the_model_and_four_take_the_level() {
        let with_model: Vec<&str> = VendorId::ALL.iter().map(|id| id.spec()).filter(|card| card.terminal_picks.model).map(|card| card.key).collect();
        // Mended to the new fact (the card of Devin CLI): its page of commands and flags names `--model`, so its card takes the model as the six do, and no level.
        // Mended to the NEW fact (pack_grok_real_look_card_m): the real help of Grok 1.0.89 names `-m, --model` at the top level (and `grok agent stdio -m X` is an error), so its card takes the model and no level.
        assert_eq!(with_model, ["claude", "codex", "omp", "pi", "cursor", "opencode", "grok", "devin"], "the agents whose help or page was read for `--model`");
        let with_level: Vec<&str> = VendorId::ALL.iter().map(|id| id.spec()).filter(|card| card.terminal_picks.effort.is_some()).map(|card| card.key).collect();
        // Mended to the new fact (`fix255`, rule 8): Codex joined the three, through the `-c` of its `key=value` flag.
        assert_eq!(with_level, ["claude", "codex", "omp", "pi"], "the agents whose help names a flag for it");
    }

    #[test]
    fn every_flag_of_a_card_is_one_that_can_be_typed() {
        for id in VendorId::ALL {
            let card = id.spec();
            if card.terminal_picks.model {
                assert!(card.terminal_model_flag.is_some_and(|flag| flag.starts_with('-')), "{id:?}: the model goes on the line with the card's own flag");
            }
            if let Some(effort) = card.terminal_picks.effort {
                // Mended to the new fact (`fix255`, rule 8): a flag is a long one (`--effort`) or the short `-c` of Codex's `key=value` flag, which has a plain config key beside it.
                let typed = effort.flag.starts_with("--") || (effort.flag.len() == 2 && effort.flag.starts_with('-') && effort.key.is_some());
                assert!(typed && !effort.levels.is_empty(), "{id:?}");
                assert!(effort.key.is_none_or(|key| !key.is_empty() && key.chars().all(|ch| ch.is_ascii_lowercase() || ch == '_')), "{id:?}: a config key is plain words");
                assert!(effort.levels.iter().all(|level| !level.is_empty() && level.chars().all(|ch| ch.is_ascii_lowercase())), "{id:?}: the levels are plain words");
                assert!(!effort.levels.contains(&"default"), "{id:?}: `default` is the agent's own choice and no level to give it");
            }
        }
    }

    #[test]
    fn where_the_persons_settings_force_a_level_the_line_carries_none_and_the_rest_is_as_it_was() {
        // MENDED to the new fact (`fix294_claude_forced_level_respected`, rule 8): this said that the pick went in a `--settings` document that beat the file (`build196`, e4). A level that the
        // person's own settings force is theirs: the line carries no level, neither `--effort`, which the file beats (the screen read `max` where the Thread had `xhigh`, A635), nor a document
        // that would beat the file, so the screen says what the file says. The model is still the flag's own.
        // The person's home is a folder of this test, with a settings file that forces `max`; a second folder says `auto` in its own local file, which wins over the person's and forces none.
        let dir = std::env::temp_dir().join(format!("cursio-terminal-picks-forced-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("home/.claude")).unwrap();
        std::fs::create_dir_all(dir.join("project")).unwrap();
        std::fs::create_dir_all(dir.join("free/.claude")).unwrap();
        std::fs::write(dir.join("home/.claude/settings.json"), r#"{"env":{"CLAUDE_CODE_EFFORT_LEVEL":"max"}}"#).unwrap();
        std::fs::write(dir.join("free/.claude/settings.local.json"), r#"{"env":{"CLAUDE_CODE_EFFORT_LEVEL":"auto"}}"#).unwrap();
        let _home = crate::procinfo::pin_home_in_test(dir.join("home"));
        let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
        let project = dir.join("project").to_string_lossy().into_owned();
        let line = Product::Claude.terminal_with_in(Some("abc-1"), &claude_picks(), Some(&project)).expect("the agent has a screen");
        assert_eq!(line, "claude --model opus --resume abc-1", "no level on the line where the file forces one");
        assert!(!line.contains("--effort") && !line.contains("--settings"), "{line}");
        // Where nothing is forced the line is what it was.
        let free = dir.join("free").to_string_lossy().into_owned();
        assert_eq!(Product::Claude.terminal_with_in(Some("abc-1"), &claude_picks(), Some(&free)).as_deref(), Some("claude --model opus --effort xhigh --resume abc-1"));
        // A screen on another computer has no folder here to read: the flag, as it was. The agent's own choice (`default`) is no level to tell, forced or not.
        assert_eq!(Product::Claude.terminal_with_in(Some("abc-1"), &claude_picks(), None), Product::Claude.terminal_with(Some("abc-1"), &claude_picks()));
        let own = vec![pick("model", "model", "opus"), pick("effort", "thought_level", "default")];
        assert_eq!(Product::Claude.terminal_with_in(Some("abc-1"), &own, Some(&project)).as_deref(), Some("claude --model opus --resume abc-1"));
        // Another agent's line is what it was, whatever Claude's file says.
        assert_eq!(Product::Codex.terminal_with_in(None, &claude_picks(), Some(&project)), Product::Codex.terminal_with(None, &claude_picks()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
