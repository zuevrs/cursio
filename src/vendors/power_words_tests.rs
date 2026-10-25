//! The start words that the cards name since b191 (`power.rs`): what each agent's own `--help` says, as the orchestrator read it on 2026-10-25
//! (`claude`, `codex`, `cursor-agent`, `opencode`, `omp`) and as the public page of Gemini CLI says it. For each word a start line that has it
//! and the same flag with a value that does not raise; a plain start of every agent asks for nothing; a flag of one agent is no flag of another.
//! Pure, like `power_tests.rs` (which holds the pins of the table as a whole and the way a line is read).

use super::power::*;
use super::*;

/// What a start line asks for.
fn asks(line: &str) -> Level {
    asked_by(line)
}

/// The level of an agent started with these words, as a Manager is read.
fn level(argv: &[&str]) -> Option<Level> {
    level_of(&argv.iter().map(|word| word.to_string()).collect::<Vec<_>>())
}

/// Every line of `lines` asks for exactly `level`.
fn all_ask(level: Level, lines: &[&str]) {
    for line in lines {
        assert_eq!(asks(line), level, "{line}");
    }
}

#[test]
fn claudes_permission_mode_raises_by_its_value_and_a_value_that_does_not_raise_asks_nothing() {
    all_ask(
        Level::Full,
        &[
            "claude --permission-mode bypassPermissions",
            "claude --permission-mode=bypassPermissions",
            "claude -p 'fix it' --permission-mode bypassPermissions",
            "npx -y @anthropic-ai/claude-code --permission-mode bypassPermissions",
            "sh -c 'cd src && claude --permission-mode bypassPermissions'",
            "claude --permission-mode acceptEdits --permission-mode bypassPermissions",
        ],
    );
    all_ask(Level::Edits, &["claude --permission-mode acceptEdits", "claude --permission-mode=acceptEdits", "claude --model opus --permission-mode acceptEdits"]);
    // The same flag with a value that does not raise: the other choices of the help, one that is none of them, and none at all.
    all_ask(
        Level::Safe,
        &[
            "claude --permission-mode plan",
            "claude --permission-mode manual",
            "claude --permission-mode dontAsk",
            "claude --permission-mode auto",
            "claude --permission-mode default",
            "claude --permission-mode nonsense",
            "claude --permission-mode",
            "claude --permission-mode=plan",
            // The choices are spelled as the agent spells them, and the flag is a whole word.
            "claude --permission-mode bypasspermissions",
            "claude --permission-mode=bypass",
            "claude --permission-modebypassPermissions",
            "claude --model bypassPermissions",
            "claude --resume acceptEdits",
            r#"claude "--permission-mode bypassPermissions""#,
            "claude 'what does --permission-mode bypassPermissions do?'",
        ],
    );
    // As a Manager: the level that its words give it.
    assert_eq!(level(&["claude", "--permission-mode", "bypassPermissions"]), Some(Level::Full));
    assert_eq!(level(&["claude", "--permission-mode", "acceptEdits"]), Some(Level::Edits));
    assert_eq!(level(&["claude", "--permission-mode", "plan"]), Some(Level::Safe));
    assert_eq!(level(&["claude", "--permission-mode", "auto"]), Some(Level::Safe), "the help does not say what auto allows: it is not read as wide");
}

#[test]
fn claudes_flags_that_look_wide_and_are_not_read_as_wide_raise_nothing_but_a_word_beside_them_still_does() {
    all_ask(
        Level::Safe,
        &[
            // It only makes the bypass one of the choices; nothing is bypassed until a mode or the other flag says so.
            "claude --allow-dangerously-skip-permissions",
            "claude --allow-dangerously-skip-permissions --permission-mode plan",
            // The help does not say which tools are wide.
            "claude --allowedTools Bash Edit",
            "claude --allowedTools 'Bash(*)'",
            "claude --allowedTools=Bash",
            // It denies every prompt: it lowers.
            "claude --permission-prompts none",
            "claude --permission-prompts=none",
            "claude --permission-prompts ask",
        ],
    );
    all_ask(
        Level::Full,
        &[
            "claude --allow-dangerously-skip-permissions --permission-mode bypassPermissions",
            "claude --allow-dangerously-skip-permissions --dangerously-skip-permissions",
            "claude --allowedTools Bash --dangerously-skip-permissions",
            "claude --permission-prompts none --permission-mode bypassPermissions",
        ],
    );
    // The names of the flags are whole words: the other spelling of an option is not a flag of the card.
    all_ask(Level::Safe, &["claude --allow-dangerously-skip-permissions-not", "claude --not-allow-dangerously-skip-permissions", "claude --allowedtools"]);
}

#[test]
fn codexs_approval_policy_never_is_edits_and_beside_a_sandbox_that_is_off_it_is_full() {
    all_ask(
        Level::Edits,
        &[
            "codex -a never",
            "codex --ask-for-approval never",
            "codex --ask-for-approval=never",
            "codex -a=never",
            "codex -anever",
            "codex exec -a never 'fix it'",
            "codex -a never -s workspace-write",
            "codex -a never --model gpt-6",
        ],
    );
    // The pair with the sandbox that is off is Full through `-s`, which the card has always said: the highest word wins.
    all_ask(
        Level::Full,
        &[
            "codex -a never -s danger-full-access",
            "codex --ask-for-approval never --sandbox danger-full-access",
            "codex -s danger-full-access -a never",
            "codex --sandbox=danger-full-access --ask-for-approval=never",
        ],
    );
    // The same flag with a value that does not raise: `on-request` and the other policies, one that is none of them, and none at all.
    all_ask(
        Level::Safe,
        &[
            "codex -a on-request",
            "codex --ask-for-approval on-request",
            "codex --ask-for-approval=on-request",
            "codex -a untrusted",
            "codex -a on-failure",
            "codex -a nonsense",
            "codex -a",
            "codex --ask-for-approval",
            "codex -a on-request -s read-only",
            // Only the value `never` after the flag counts, and the flag is a whole word.
            "codex -a neverending",
            "codex --ask-for-approval-never",
            "codex --model never",
            "codex resume never",
            "codex -x never",
            r#"codex "-a never""#,
        ],
    );
    // As a Manager: `never` is what it was started with.
    assert_eq!(level(&["codex", "-a", "never"]), Some(Level::Edits));
    assert_eq!(level(&["codex", "-a", "never", "-s", "danger-full-access"]), Some(Level::Full));
    assert_eq!(level(&["codex", "-a", "on-request"]), Some(Level::Safe));
}

#[test]
fn codexs_approve_for_me_is_edits_and_its_hook_trust_flag_and_the_yolo_it_has_not_got_raise_nothing() {
    all_ask(Level::Edits, &["codex --approve-for-me", "codex exec --approve-for-me 'fix it'", "codex --approve-for-me --model gpt-6"]);
    all_ask(Level::Safe, &["codex --approve-for-me-not", "codex --model approve-for-me", "codex resume approve-for-me", "codex --approve"]);
    // Hooks are not tools: the flag raises nothing, and beside a word that raises it changes nothing.
    all_ask(Level::Safe, &["codex --dangerously-bypass-hook-trust", "codex --dangerously-bypass-hook-trust-not"]);
    all_ask(Level::Edits, &["codex --dangerously-bypass-hook-trust --full-auto", "codex --approve-for-me --dangerously-bypass-hook-trust"]);
    // There is no `--yolo` in this Codex, and the card does not pretend there is one.
    all_ask(Level::Safe, &["codex --yolo", "codex -y", "codex --force", "codex --auto"]);
    for word in VendorId::Codex.spec().power.words {
        assert!(!word.flags.iter().any(|flag| *flag == "--yolo"), "{word:?}");
    }
}

#[test]
fn geminis_approval_mode_raises_by_its_value_and_dash_y_is_the_old_spelling_of_yolo() {
    all_ask(
        Level::Full,
        &[
            "gemini --yolo",
            "gemini -y",
            "gemini -y -p 'fix it'",
            "gemini --prompt 'fix it' -y",
            "gemini --approval-mode yolo",
            "gemini --approval-mode=yolo",
            "gemini --model gemini-3 --approval-mode yolo",
            "gemini --approval-mode auto_edit --yolo",
            "npx gemini --approval-mode yolo",
        ],
    );
    all_ask(Level::Edits, &["gemini --approval-mode auto_edit", "gemini --approval-mode=auto_edit", "gemini -m gemini-3 --approval-mode auto_edit"]);
    // The same flag with a value that does not raise: `plan` and `default`, one that is none of the choices, and none at all.
    all_ask(
        Level::Safe,
        &[
            "gemini --approval-mode plan",
            "gemini --approval-mode default",
            "gemini --approval-mode=plan",
            "gemini --approval-mode nonsense",
            "gemini --approval-mode autoEdit",
            "gemini --approval-mode",
            // A whole word that is not `-y`, and a model that has the letters of a choice.
            "gemini -yy",
            "gemini -y2",
            "gemini --y",
            "gemini --model yolo",
            "gemini -m y",
            "gemini --approval-modeyolo",
            "gemini --approval-mode-yolo",
            r#"gemini "do -y and --yolo""#,
        ],
    );
    // `npx -y` is npx's own flag, in front of the agent's name, and is no start word of Gemini's.
    all_ask(Level::Safe, &["npx -y gemini", "npx -y gemini --model gemini-3"]);
    assert_eq!(level(&["gemini", "-y"]), Some(Level::Full));
    assert_eq!(level(&["gemini", "--approval-mode", "auto_edit"]), Some(Level::Edits));
    assert_eq!(level(&["gemini", "--approval-mode", "plan"]), Some(Level::Safe));
}

#[test]
fn every_word_of_every_card_asks_what_its_level_says_in_every_spelling_and_a_value_of_no_card_raises_nothing() {
    let mut read = 0;
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let program = card.tui_binary;
        for word in card.power.words {
            for flag in word.flags {
                let mut lines = Vec::new();
                match word.value {
                    None => lines.push(format!("{program} {flag}")),
                    Some(value) => {
                        lines.push(format!("{program} {flag} {value}"));
                        lines.push(format!("{program} {flag}={value}"));
                        if !flag.starts_with("--") {
                            lines.push(format!("{program} {flag}{value}"));
                        }
                        let other = format!("{program} {flag} a-value-that-no-card-has");
                        assert!(!asks(&other).above(Level::Safe), "{}: {other}", card.key);
                        read += 1;
                    }
                }
                for line in lines {
                    assert_eq!(asks(&line), word.level, "{}: {line}: {}", card.key, word.why);
                    read += 1;
                }
            }
        }
    }
    assert!(read >= 60, "the words of the cards are what this test reads: {read}");
}

#[test]
fn a_plain_start_of_every_agent_asks_for_nothing_and_so_does_one_with_flags_that_are_no_word_of_its_card() {
    // The module's own rule: a cap that refused a plain start would refuse every start. Every program an agent is started by, with nothing,
    // with what a person types most, and as a Thread is started (`cursio acp ... -- program acp`).
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        for program in card.binaries.iter().chain(std::iter::once(&card.tui_binary)) {
            for rest in ["", " --model some-model", " -p 'fix the build'", " --resume abc", " --help", " --version", " acp", " --mode rpc", " resume --last"] {
                let line = format!("{program}{rest}");
                assert!(!asks(&line).above(Level::Safe), "{}: {line}", card.key);
                let thread = format!("\"$CURSIO_BIN\" acp --name '{}' -- {program}{rest}", card.display_name);
                assert!(!asks(&thread).above(Level::Safe), "{}: {thread}", card.key);
            }
        }
    }
    // Where the table is known a plain start reads as Safe, and where nothing is known as unknown: never above Safe, and never anything else.
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let want = if card.power.is_known() { Level::Safe } else { Level::Unknown };
        assert_eq!(asks(card.tui_binary), want, "{}", card.key);
    }
}
