//! The card of Gemini CLI against the `--help` of a REAL 0.68.0 (npm, run on 2026-11-21): the flags that its power table names, the ones that its start line and its switch use, and what
//! the help leaves open. The text below is the help's own `Options:` as it printed them (the list of commands above them is cut to the ones that matter). Nothing runs here.

use super::*;

/// The `Options:` of `gemini --help` of 0.68.0, line for line as it printed them, and the list of the commands above them.
const HELP: &str = r#"Usage: gemini [options] [command]

Commands:
  gemini mcp                   Manage MCP servers
  gemini extensions <command>  Manage Gemini CLI extensions.  [aliases: extension]
  gemini skills <command>      Manage agent skills.  [aliases: skill]
  gemini hooks <command>       Manage Gemini CLI hooks.  [aliases: hook]
  gemini gemma                 Manage local Gemma model routing
  gemini models [command]      Manage or list Gemini models.
  gemini [query..]             Launch Gemini CLI  [default]

Options:
  -d, --debug                     Run in debug mode (open debug console with F12)  [boolean] [default: false]
  -m, --model                     Model  [string]
  -p, --prompt                    Run in non-interactive (headless) mode with the given prompt. Appended to input on stdin (if any).  [string]
  -i, --prompt-interactive        Execute the provided prompt and continue in interactive mode  [string]
      --skip-trust                Trust the current workspace for this session.  [boolean] [default: false]
  -w, --worktree                  Start Gemini in a new git worktree. If no name is provided, one is generated automatically.  [string]
  -s, --sandbox                   Run in sandbox?  [boolean]
  -y, --yolo                      Automatically accept all actions (aka YOLO mode, see https://www.youtube.com/watch?v=xvFZjo5PgG0 for more details)?  [boolean] [default: false]
      --approval-mode             Set the approval mode: default (prompt for approval), auto_edit (auto-approve edit tools), yolo (auto-approve all tools), plan (read-only mode)  [string] [choices: "default", "auto_edit", "yolo", "plan"]
      --policy                    Additional policy files or directories to load (comma-separated or multiple --policy)  [array]
      --admin-policy              Additional admin policy files or directories to load (comma-separated or multiple --admin-policy)  [array]
      --acp                       Starts the agent in ACP mode  [boolean]
      --experimental-acp          Starts the agent in ACP mode (deprecated, use --acp instead)  [boolean]
      --allowed-mcp-server-names  Allowed MCP server names  [array]
      --allowed-tools             [DEPRECATED: Use Policy Engine instead See https://geminicli.com/docs/core/policy-engine] Tools that are allowed to run without confirmation  [array]
  -e, --extensions                A list of extensions to use. If not provided, all extensions are used.  [array]
  -l, --list-extensions           List all available extensions and exit.  [boolean]
      --list-models               List available Gemini models and exit.  [boolean]
  -r, --resume                    Resume a previous session. Use "latest" for most recent or index number (e.g. --resume 5)  [string]
      --session-file              Load a session from a JSON file  [string]
      --session-id                Start a new session with a manually provided UUID.  [string]
      --list-sessions             List available sessions for the current project and exit.  [boolean]
      --delete-session            Delete a session by index number (use --list-sessions to see available sessions).  [string]
      --include-directories       Additional directories to include in the workspace (comma-separated or multiple --include-directories)  [array]
      --screen-reader             Enable screen reader mode for accessibility.  [boolean]
  -o, --output-format             The format of the CLI output.  [string] [choices: "text", "json", "stream-json"]
      --raw-output                Disable sanitization of model output (e.g. allow ANSI escape sequences). WARNING: This can be a security risk if the model output is untrusted.  [boolean]
      --accept-raw-output-risk    Suppress the security warning when using --raw-output.  [boolean]
  -v, --version                   Show version number  [boolean]
  -h, --help                      Show help  [boolean]
"#;

/// Each option line of the help: its spellings (`-m`, `--model`) and the whole line.
fn option_lines() -> Vec<(Vec<&'static str>, &'static str)> {
    HELP.lines()
        .skip_while(|line| *line != "Options:")
        .skip(1)
        .filter(|line| line.trim_start().starts_with('-'))
        .map(|line| (line.split_whitespace().take_while(|word| word.starts_with('-')).map(|word| word.trim_end_matches(',')).collect(), line))
        .collect()
}

/// The help line of the option that has `flag` among its spellings; a flag that no line has is a fault of whoever named it.
fn option(flag: &str) -> &'static str {
    option_lines().into_iter().find(|(flags, _)| flags.contains(&flag)).unwrap_or_else(|| panic!("no option {flag} in the help of 0.68.0")).1
}

/// The values that a help line lists as `[choices: "a", "b"]`.
fn choices(line: &str) -> Vec<&str> {
    let Some((_, rest)) = line.split_once("[choices: ") else { return Vec::new() };
    rest.split(']').next().unwrap_or_default().split(", ").map(|choice| choice.trim_matches('"')).collect()
}

#[test]
fn every_flag_and_value_that_the_power_table_names_is_one_that_the_real_help_prints_and_each_row_quotes_it() {
    let card = VendorId::Gemini.spec();
    for word in card.power.words {
        let lines: Vec<&str> = word.flags.iter().map(|flag| option(flag)).collect();
        if let Some(value) = word.value {
            assert!(lines.iter().all(|line| choices(line).contains(&value)), "{word:?}: the value is not one of the choices of its help line");
        }
        // The row says that it was read off the real help of 0.68.0 on the day it was seen, and quotes the help's own words (the odd pieces between the double quotes).
        assert!(word.why.contains("0.68.0") && word.why.contains("2026-11-21"), "{word:?}: say which help it was read on");
        assert!(!word.why.contains("not seen on a real help"), "{word:?}: the help was seen");
        let quoted: Vec<&str> = word.why.split('"').skip(1).step_by(2).collect();
        assert!(quoted.first().is_some_and(|piece| lines.iter().any(|line| line.contains(piece))), "{word:?}: its first quotation is not in its own help line");
    }
    // Every value that the help lists for `--approval-mode` has its row, and the table names nothing that the help does not list.
    let mode = option("--approval-mode");
    assert_eq!(choices(mode), ["default", "auto_edit", "yolo", "plan"]);
    for value in choices(mode) {
        let rows = card.power.words.iter().filter(|word| word.flags == ["--approval-mode"] && word.value == Some(value)).count();
        assert_eq!(rows, 1, "--approval-mode {value} has one row");
    }
    // `-y` is the short spelling of `--yolo` in ONE help line, and the line does not call it deprecated (the page that the card was first made from did).
    assert_eq!(option("-y"), option("--yolo"));
    assert!(!option("--yolo").contains("deprecated") && option("--yolo").starts_with("  -y, --yolo"));
    // The worktree flag, the one that the cards of Claude Code, Codex and Cursor Agent already name, is Gemini's too: a start with it asks for what it asked without it.
    let worktree: Vec<_> = card.power.words.iter().filter(|word| word.flags.contains(&"--worktree")).collect();
    assert_eq!(worktree.len(), 1);
    assert_eq!(worktree[0].flags, ["-w", "--worktree"]);
    assert!(option("-w").contains("Start Gemini in a new git worktree"));
}

#[test]
fn what_the_card_starts_gemini_with_is_what_the_help_names_and_what_the_help_leaves_open_is_left_open() {
    let card = VendorId::Gemini.spec();
    // The start of a Thread is a flag, and the old spelling of it is the one that the help calls deprecated.
    assert_eq!(card.default_acp_command, Some("gemini --acp"));
    assert!(option("--acp").contains("Starts the agent in ACP mode") && option("--experimental-acp").contains("deprecated, use --acp instead"));
    // The model flag is the help's own, and the help says nothing of what a model is called: only that it is a string. So a pick of a Thread is not put on the line of its screen
    // (`terminal_picks` is NONE) until one run says that the id a Thread shows is what the flag takes.
    assert_eq!(card.terminal_model_flag, Some("--model"));
    assert!(option("-m").contains("Model  [string]") && choices(option("-m")).is_empty());
    assert_eq!(card.terminal_picks, super::terminal_picks::TerminalPicks::NONE);
    // The first message on the line is `-i`: it runs the prompt and goes on in the screen (`-p` would end after the answer).
    assert_eq!(card.initial_prompt_flag, Some("-i "));
    assert!(option("-i").contains("--prompt-interactive") && option("-i").contains("Execute the provided prompt and continue in interactive mode"));
    assert!(option("-p").contains("non-interactive"));
    // Going back to a session is `--resume`; its help names two words for it, `latest` and an index, and none for an id.
    assert_eq!(card.session.resume_words, ["gemini", "--resume"]);
    assert!(option("-r").contains("\"latest\"") && option("-r").contains("index number") && !option("-r").to_lowercase().contains("uuid"));
    // Nothing in the help forks a session, on a flag or a command.
    assert!(!HELP.to_lowercase().contains("fork") && matches!(card.session.fork, super::session_facts::ForkOnScreen::No));
    // The version word, and the program that is started.
    assert_eq!(card.version_args, Some(&["--version"][..]));
    assert!(option("--version").contains("Show version number"));
    assert_eq!(card.tui_binary, "gemini");
}

#[cfg(feature = "gui")]
#[test]
fn the_help_names_two_ways_to_list_the_models_and_the_card_relies_on_neither_and_says_why() {
    // `gemini models [command]` and `--list-models` are in the help; what they print was never run, so there is no reader for it, and a Thread's `session/new` made only to read the
    // models would leave a session that its handshake gives no way to delete (it lists no `sessionCapabilities` at all).
    assert!(HELP.contains("gemini models [command]      Manage or list Gemini models.") && option("--list-models").contains("List available Gemini models and exit."));
    let super::model_list::ModelList::None { why } = VendorId::Gemini.spec().model_list else { panic!("no reader of a list that was never run") };
    for named in ["--list-models", "gemini models", "sessionCapabilities"] {
        assert!(why.contains(named), "the reason names {named}: {why}");
    }
}

