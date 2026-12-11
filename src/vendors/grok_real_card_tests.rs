//! What the card of Grok Build says of its program, its model flag, its power and its modes, held to what Grok Build 1.0.89 (28be5bb1bf65, `[stable]`) printed and answered when it
//! was run for real on 2026-11-21 in a private home, with a placeholder key and a stand-in model (the run folder `agents_here/grok`: `help.txt`, `version.txt`, `acp_new_full.json`,
//! `FACTS.md`, and the 28 pages of the guide that Grok ships in its own home; none of it is in this repository). A cell that those files do not settle is not set here, and its test
//! says what is owed. No real agent runs in this file.

use super::VendorId;
use super::power::{Level, power_of};
use crate::chat::Setting;
use crate::sessions::Product;

fn grok() -> &'static super::VendorSpec {
    VendorId::Grok.spec()
}

fn pick(id: &str, category: &str, current: &str) -> Setting {
    Setting { id: id.into(), name: id.into(), category: category.into(), current: current.into(), choices: Vec::new(), note: String::new() }
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

fn level(line: &str) -> Level {
    power_of(&words(line), grok())
}

/// The id that the one recorded `session/new` gave (`acp_hooks.json`); a UUID of the shape the guide says Grok makes (a version 7).
const SEEN_ID: &str = "01a1fd93-c43e-7283-a773-2a5935740b40";

// ---- the version ----------------------------------------------------------------------------------------------------------------------------------

/// SEEN: `grok version` and `grok --version` exit 0 and print the same line, with the channel after the build (`version.txt`, the header of the screen says `Grok Build  1.0.89 [stable]`).
/// The card keeps the word its reference lists (`grok version`, alias `v`): both spellings work, and the one that a page names is the one that is asked.
#[test]
fn the_version_is_read_from_the_line_that_its_version_commands_print() {
    assert_eq!(grok().version_args, Some(&["version"][..]));
    for line in ["grok 1.0.89 (28be5bb1bf65) [stable]", "grok 1.0.89 (28be5bb1bf65)"] {
        assert_eq!(crate::update_check::agents::installed_in(line).as_deref(), Some("1.0.89"), "the build's hash is no version: {line}");
    }
}

// ---- the model, and what a start line is given --------------------------------------------------------------------------------------------------

/// SEEN in `help.txt`: `-m, --model <MODEL>  Model ID to use` is an option of the TOP-LEVEL command, and `grok agent stdio -m X` is an error (`unexpected argument '-m' found`). The id was
/// seen to be the Thread's own: a screen started with `-m glm-5.3-flash` drew `glm-5.3-flash` in the border of its box, and that is one of the ids that `session/new` lists
/// (`models.availableModels[].modelId`). So the model goes on the line of the SCREEN, before `--resume`, and never on the line of a Thread (the Thread has its own `model` option).
#[test]
fn the_model_of_a_thread_goes_to_its_screen_as_the_flag_of_the_top_level_command_and_not_to_a_thread() {
    let card = grok();
    assert_eq!(card.terminal_model_flag, Some("--model"));
    assert!(card.terminal_picks.model, "its help names the flag, and the id is the one the Thread lists");
    let picks = vec![pick("model", "model", "glm-5.3-flash")];
    assert_eq!(
        Product::Grok.terminal_with(Some(SEEN_ID), &picks).as_deref(),
        Some(format!("grok --model glm-5.3-flash --resume {SEEN_ID}").as_str())
    );
    assert_eq!(Product::Grok.terminal_with(None, &picks).as_deref(), Some("grok --model glm-5.3-flash"));
    // The agent's own choice is no name, and a name that a shell would read as more is quoted; the plain line is what it was.
    assert_eq!(Product::Grok.terminal_with(Some(SEEN_ID), &[pick("model", "model", "default")]), Product::Grok.terminal(Some(SEEN_ID)));
    assert_eq!(Product::Grok.terminal_with(None, &[pick("model", "model", "a;b")]).as_deref(), Some("grok --model 'a;b'"));
    // The line of a Thread has no model flag, whatever was picked: `grok agent stdio` takes none.
    let chat = Product::Grok.chat(Some(SEEN_ID)).expect("a Thread of Grok has a line");
    // Mended to the new fact (a deliberate change of the card): the line also has `--no-leader` after `agent`.
    assert!(chat.ends_with("-- grok --no-auto-update agent --no-leader stdio") && !chat.contains("--model") && !chat.contains(" -m "), "{chat}");
}

/// SEEN in `help.txt`: `--reasoning-effort <EFFORT>  Reasoning effort for reasoning models [aliases: --effort]`. The help lists no level, and the one `session/new` that was seen
/// (1.0.89) offers only the model as an option, so no level is a word of the card and the level of a Thread is not put on the line (owed: the levels, from a run of a reasoning model).
#[test]
fn the_level_of_a_thread_is_not_put_on_the_line_of_its_screen_for_the_help_lists_no_level() {
    assert!(grok().terminal_picks.effort.is_none());
    let both = vec![pick("model", "model", "glm-5.3-flash"), pick("effort", "thought_level", "high")];
    let model_only = vec![pick("model", "model", "glm-5.3-flash")];
    assert_eq!(Product::Grok.terminal_with(None, &both), Product::Grok.terminal_with(None, &model_only));
    assert_eq!(Product::Grok.terminal_with(None, &[pick("effort", "thought_level", "high")]), Product::Grok.terminal(None));
}

/// SEEN in `help.txt`: `Usage: grok [OPTIONS] [PROMPT] [COMMAND]` and `[PROMPT]  Initial prompt for the interactive session`, so the first words of a start go on its line, as Claude
/// Code's do (`Some("")`), and `agents::first_words_flag`, which reads the card, says the same word (`first_words_tests`). A prompt on the line does not go round the question of a folder
/// that is new (the screen asks it first: see `grok_trust_screen_tests`), and an `Initial prompt` that begins with a dash is a flag, which `terminal_start_with_prompt` already keeps off a line.
///
/// Mended to the new fact: this pinned `None` in both places and was called `known_gap_the_initial_prompt_is_an_argument_of_the_screen_and_the_card_does_not_say_so_yet`; the card
/// says `Some("")` now, and the list of programs reads it.
#[test]
fn the_initial_prompt_is_an_argument_of_the_screen_and_the_card_says_so() {
    assert_eq!(grok().initial_prompt_flag, Some(""));
    assert_eq!(crate::agents::first_words_flag("grok"), Some(""));
}

// ---- what a start line is allowed ---------------------------------------------------------------------------------------------------------------

/// What each word that raises a Grok start is, from `help.txt` (`--always-approve  Auto-approve all tool executions`; `--permission-mode <MODE>` with `default, acceptEdits, auto,
/// dontAsk, bypassPermissions, plan`) and the page of permissions (`22-permissions-and-safety.md`): `bypassPermissions` is always-approve, `acceptEdits` runs file edits without a prompt,
/// `auto` runs "work the safety check allows" (read as Edits, as Claude Code's `auto` is, since the ladder has no step between), and `--yolo` is the page's alias of `--always-approve`
/// (it is on three pages and NOT in the help of 1.0.89, which hides it, so its row says it is the page's).
#[test]
fn the_words_that_raise_a_grok_start_are_the_ones_its_help_and_its_permissions_page_name() {
    for line in [
        "grok --always-approve",
        "grok --yolo",
        "grok --permission-mode bypassPermissions",
        "grok --permission-mode=bypassPermissions",
        "grok agent --always-approve stdio",
        "grok -m glm-5.3-flash --always-approve --resume 01a1fd93-c43e-7283-a773-2a5935740b40",
    ] {
        assert_eq!(level(line), Level::Full, "{line}");
    }
    for line in ["grok --permission-mode acceptEdits", "grok --permission-mode=auto", "grok --permission-mode auto --model glm-5.3-flash"] {
        assert_eq!(level(line), Level::Edits, "{line}");
    }
    // The highest word wins, and a word that is only quoted in a prompt is one long word and raises nothing.
    assert_eq!(level("grok --permission-mode acceptEdits --always-approve"), Level::Full);
    let quoted = vec!["grok".to_string(), "fix the docs of --always-approve".to_string()];
    assert_eq!(power_of(&quoted, grok()), Level::Safe);
}

/// A plain start asks for nothing by its words, and so do the words that only narrow it or only name what is allowed. `--sandbox` is off by default (`18-sandbox.md`: "Sandbox mode is off by
/// default"), every profile narrows what the agent can reach, and `off` is the default itself; `--allow` takes a rule and the help does not say how wide a rule is, as Claude Code's
/// `--allowedTools` is named and not read.
#[test]
fn a_plain_start_the_line_of_a_thread_and_the_words_that_only_narrow_ask_for_nothing_more() {
    for line in [
        "grok",
        "grok --no-auto-update agent stdio",
        // The line of a Thread since `--no-leader` joined it: the flag keeps the Thread's agent apart from a process that a person's own screen shares and asks for nothing.
        "grok --no-auto-update agent --no-leader stdio",
        "grok --permission-mode default",
        "grok --permission-mode plan",
        "grok --sandbox workspace",
        "grok --sandbox read-only",
        "grok --sandbox off",
        "grok --sandbox=strict",
        "grok --model glm-5.3-flash",
        "grok -c",
        "grok --resume 01a1fd93-c43e-7283-a773-2a5935740b40",
    ] {
        assert_eq!(level(line), Level::Safe, "{line}");
    }
    // Mended to the new fact: `grok` and `cursor-agent` are one program since 2.0.9, and its `--permission-mode dontAsk` never asks, so a start that carries it is full power under the Grok name
    // as it is under Cursor's (`grok_unified_tests.rs` holds the rows).
    assert_eq!(level("grok --permission-mode dontAsk"), Level::Full);
    let rule = vec!["grok".to_string(), "--allow".to_string(), "Bash(git status)".to_string()];
    assert_eq!(power_of(&rule, grok()), Level::Safe, "a rule's width is not read");
    // A word of another agent is not a word of Grok's. Mended to the NEW fact: `--dangerously-skip-permissions` was in this line, and Grok's CLI reference lists it among the Claude Code flag names that it accepts
    // as aliases, so it is a word of Grok's now (Full: `grok_tune_tests.rs`); `--full-auto` and `--auto` are still words of Codex's and Cursor Agent's that Grok does not have.
    assert_eq!(level("grok --full-auto --auto"), Level::Safe);
}

#[test]
fn the_table_says_what_a_plain_start_is_at_least_and_that_the_default_mode_is_not_settled() {
    let table = grok().power;
    assert!(table.is_known() && table.floor == Level::Safe);
    // The Thread of 1.0.89 lists no mode (`session/new`: no `modes`, `configOptions` has only `model`), so there is no row to name by `bare`, and `bare` is one level of the Thread's own
    // mode: the page says the screen begins in auto-review, the payloads of the real run said `permissionMode: "default"` (the page words it as a collapse of modes it does not map),
    // so what a plain start begins in is NOT settled, and nothing is read for it beyond the floor (owed).
    assert!(table.mode_power.is_empty() && table.bare.is_none());
    // Mended to the new fact: the card names the two modes that the 2.x program lists (Grok's own since 2026-11-30); the Thread of 1.0.89 still lists none, so every other word is a quiet dot.
    let look = grok().mode_look;
    let (other, plan) = (super::mode_look::ModeKind::Other, super::mode_look::ModeKind::Plan);
    assert_eq!((look.mode_kind("default"), look.mode_kind("plan"), look.mode_kind("acceptEdits")), (Some(other), Some(plan), None));
}

/// Every word of the table says which file of the real run it was read in, as Gemini's says that it was not seen on a real help.
#[test]
fn every_word_of_the_table_says_where_it_was_read() {
    assert!(!grok().power.words.is_empty());
    for word in grok().power.words {
        // Mended to the new fact: the words that the 2.x program adds say the help of 2.0.9 as the place they were read in, as the Cursor card's rows for the same program do, and the flag of a
        // Thread's start (`--no-leader`) says the help of `grok agent` of 1.0.106, where it was read.
        assert!(
            word.why.contains("1.0.89") || word.why.contains("1.0.106") || word.why.contains("2.0.9") || word.why.contains("22-permissions-and-safety.md") || word.why.contains("18-sandbox.md"),
            "a fact says where it was read: {word:?}"
        );
    }
    let yolo = grok().power.words.iter().find(|word| word.flags.contains(&"--yolo")).expect("the alias is named");
    assert!(yolo.why.contains("not in the help of 1.0.89"), "{}", yolo.why);
}
