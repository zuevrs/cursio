//! The flags that the real `devin --help` named (3000.14.30821, 2026-11-21) for the start of its own screen, and what the card does with each: `--version` (the number is read with it), `--model MODEL` (the model
//! that a Thread had picked goes on the line of the screen), `-r` / `--resume [SESSION_ID]` (the one way back to a session, typed in the long form), and, in the help and not in the card, `-c` / `--continue`,
//! `-p` / `--print` and `--prompt-file`. The first message of a screen is the words after a `--` (`devin [OPTIONS] [PATH]... [-- <PROMPT>...]`: a word that stands alone is a PATH). `devin acp --model`
//! is the server's own flag: a Thread's model is chosen over the protocol, so no pick goes on the line that starts it.

use super::VendorId;
use crate::chat::Setting;
use crate::sessions::Product;

fn pick(id: &str, category: &str, current: &str) -> Setting {
    Setting { id: id.into(), name: id.into(), category: category.into(), current: current.into(), choices: Vec::new(), note: String::new() }
}

#[test]
fn the_version_is_asked_with_the_flag_that_the_real_program_answered() {
    let card = VendorId::Devin.spec();
    assert_eq!(card.version_args, Some(&["--version"][..]), "`devin --version` printed `devin 3000.14.30821 (a09cd7f323ee)`; `-V` and the subcommand `version` printed the same");
    assert!(card.update_line.is_some(), "an agent that has a line to update by has a version that can be read (`version_args_tests`)");
}

#[test]
fn a_models_pick_goes_on_the_line_of_its_screen_with_the_flag_of_its_help_and_a_plain_name_only() {
    let card = VendorId::Devin.spec();
    assert_eq!(card.terminal_model_flag, Some("--model"));
    assert!(card.terminal_picks.model && card.terminal_picks.effort.is_none(), "the model, and no level: no flag of its help says how much it thinks");
    let words = |model: &str| card.terminal_picks.words(card.terminal_model_flag, &[pick("model", "model", model)]);
    assert_eq!(words("swe-1.6"), ["--model", "swe-1.6"]);
    assert!(words("default").is_empty(), "the agent's own choice is no name to give it");
    assert!(words("-c").is_empty(), "a name that begins with a hyphen would be read by Devin as a flag of its own");
    assert!(words("two words").is_empty(), "and a name with a space in it is no name");
    let line = Product::Devin.terminal_with(None, &[pick("model", "model", "swe-1.6")]).expect("a screen");
    assert_eq!(line, "devin --model swe-1.6", "the screen is started with the pick");
    assert_eq!(Product::Devin.terminal_with(None, &[]), Product::Devin.terminal(None), "no pick, no word more on the line");
}

#[test]
fn the_way_back_to_a_session_is_the_long_resume_flag_and_no_other_word_of_its_help() {
    let card = VendorId::Devin.spec();
    assert_eq!(card.session.resume_words, ["devin", "--resume"], "`-r` / `--resume [SESSION_ID]`: the card types the long one");
    assert_eq!(card.session.fork, super::session_facts::ForkOnScreen::No, "no word of its help forks a session on its screen");
    // Mended to the new fact: the card said `Some("")` ("`devin [OPTIONS] [prompt]`: the first message is the word after the options"), which was a reading of a page. The real help
    // says `devin [OPTIONS] [PATH]... [-- <PROMPT>...]`, a word that stands alone is a PATH ("Open Devin Desktop on the given path(s)") and the prompt is what follows `--` ("use -- before the prompt").
    assert_eq!(card.initial_prompt_flag, Some("-- "), "the first message is the words after `--`, never a bare word");
    // `-c` / `--continue`, `-p` / `--print` and `--prompt-file` are in its help and are not what Cursio types: a line that Cursio makes for a screen never has them.
    let line = Product::Devin.resume("innate-mind").expect("a line that goes back to a session");
    assert_eq!(line, "devin --resume innate-mind");
    for word in ["-c", "--continue", "-p", "--print", "--prompt-file"] {
        assert!(!line.split_whitespace().any(|each| each == word), "{word}: not typed by Cursio");
    }
    assert_eq!(card.default_acp_command, Some("devin acp"), "the server's own `--model` is not put on the line that starts a Thread");
}

#[test]
fn a_first_message_goes_in_the_line_of_the_screen_after_the_two_dashes_and_as_one_word() {
    // The line that a Task, a hand-over and `agent start` type for a screen that is given its first message in the line (`handoff::terminal_with_prompt`, `control::terminal_start_with_prompt`).
    assert_eq!(crate::handoff::terminal_with_prompt(Product::Devin, "devin", "fix the failing tests"), "devin -- 'fix the failing tests'");
    assert_eq!(crate::control::terminal_start_with_prompt("devin", "review the diff please").as_deref(), Some("devin -- 'review the diff please'"));
    assert_eq!(
        crate::control::terminal_start_with_prompt("devin --model swe-1.6", "review the diff please").as_deref(),
        Some("devin --model swe-1.6 -- 'review the diff please'"),
        "the model that a start adds stands before the two dashes: after them it would be a word of the prompt"
    );
    // A prompt that begins with a dash is not put in the line: after `--` it would be safe for Devin, but the rule of the line is the same for every card, and it is typed as before.
    assert_eq!(crate::control::terminal_start_with_prompt("devin", "-p review the diff"), None);
}
