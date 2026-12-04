//! The start words that the cards name since b191 (`power.rs`): what each agent's own `--help` says, as it was read on 2026-10-25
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

/// Every line of `lines` is a start of Claude Code that names no mode (build224): it asks what a plain start of it asks (`Edits`, `PowerTable::bare`, since
/// the adapter 0.101.0 a session that no mode was asked for begins in `auto`), and with the word of the mode `plan` beside it it asks nothing, so that what
/// the line raised is the silence of the start and not a word of the line. It is how the lines that these tests said asked for nothing say it now.
fn all_bare(lines: &[&str]) {
    all_ask(Level::Edits, lines);
    for line in lines {
        let beside = format!("{line} --permission-mode plan");
        assert_eq!(asks(&beside), Level::Safe, "{beside}");
    }
}

#[cfg(unix)]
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
    // Mended to the NEW fact (fix130, g1): `auto` was `Safe` here ("the help does not say what auto allows"); the adapter 0.99.0 words it "Claude handles
    // permission decisions", a classifier decides and can refuse, so it asks for as much as `acceptEdits` does and not for the bypass.
    all_ask(Level::Edits, &["claude --permission-mode auto", "claude --permission-mode=auto", "claude --model opus --permission-mode auto", "claude -p 'fix it' --permission-mode auto"]);
    all_ask(Level::Full, &["claude --permission-mode auto --permission-mode bypassPermissions", "claude --permission-mode auto --dangerously-skip-permissions"]);
    // The same flag with a value that does not raise: the other choices of the help that ask. They name the mode, so they stay at `Safe`.
    all_ask(
        Level::Safe,
        &[
            "claude --permission-mode plan",
            "claude --permission-mode manual",
            "claude --permission-mode dontAsk",
            "claude --permission-mode default",
            "claude --permission-mode=plan",
        ],
    );
    // Mended to the NEW fact (build224): these lines were in the list above and asked for nothing. A value that is none of the choices, none at all, and a
    // word that only looks like the flag name no mode, so the start is a plain one and asks what a plain start asks (`Edits`, `PowerTable::bare`); it is still
    // not what the value would have raised, and with a mode that is named beside them they ask nothing (`all_bare`).
    all_bare(&[
        "claude --permission-mode Auto",
        "claude --permission-mode nonsense",
        "claude --permission-mode",
        // The choices are spelled as the agent spells them, and the flag is a whole word.
        "claude --permission-mode bypasspermissions",
        "claude --permission-mode=bypass",
        "claude --permission-modebypassPermissions",
        "claude --model bypassPermissions",
        "claude --resume acceptEdits",
        r#"claude "--permission-mode bypassPermissions""#,
        "claude 'what does --permission-mode bypassPermissions do?'",
    ]);
    // As a Manager: the level that its words give it.
    assert_eq!(level(&["claude", "--permission-mode", "bypassPermissions"]), Some(Level::Full));
    assert_eq!(level(&["claude", "--permission-mode", "acceptEdits"]), Some(Level::Edits));
    assert_eq!(level(&["claude", "--permission-mode", "plan"]), Some(Level::Safe));
    assert_eq!(level(&["claude", "--permission-mode", "auto"]), Some(Level::Edits), "a Manager started in auto is read as Edits (fix130, g1), as acceptEdits is");
}

#[test]
fn claudes_flags_that_look_wide_and_are_not_read_as_wide_raise_nothing_but_a_word_beside_them_still_does() {
    // Mended to the NEW fact (build224): these lines asked for nothing. They name no mode, so each asks what a plain start asks (`Edits`, `PowerTable::bare`)
    // and none of their flags raises it any further; `all_bare` holds that, with the word of the mode `plan` beside each of them, which brings them back to `Safe`.
    all_bare(&[
        // It only makes the bypass one of the choices; nothing is bypassed until a mode or the other flag says so.
        "claude --allow-dangerously-skip-permissions",
        // The help does not say which tools are wide.
        "claude --allowedTools Bash Edit",
        "claude --allowedTools 'Bash(*)'",
        "claude --allowedTools=Bash",
        // It denies every prompt: it lowers.
        "claude --permission-prompts none",
        "claude --permission-prompts=none",
        "claude --permission-prompts ask",
    ]);
    all_ask(Level::Safe, &["claude --allow-dangerously-skip-permissions --permission-mode plan"]);
    all_ask(
        Level::Full,
        &[
            "claude --allow-dangerously-skip-permissions --permission-mode bypassPermissions",
            "claude --allow-dangerously-skip-permissions --dangerously-skip-permissions",
            "claude --allowedTools Bash --dangerously-skip-permissions",
            "claude --permission-prompts none --permission-mode bypassPermissions",
        ],
    );
    // The names of the flags are whole words: the other spelling of an option is not a flag of the card. (Mended to the NEW fact, build224: they name no mode,
    // so they ask what a plain start of Claude asks.)
    all_bare(&["claude --allow-dangerously-skip-permissions-not", "claude --not-allow-dangerously-skip-permissions", "claude --allowedtools"]);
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
        assert!(!word.flags.contains(&"--yolo"), "{word:?}");
    }
}

#[test]
fn geminis_approval_mode_raises_by_its_value_and_dash_y_is_the_short_spelling_of_yolo() {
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

#[cfg(unix)]
#[test]
fn cursor_agents_force_and_yolo_and_a_sandbox_that_is_off_are_full_and_its_approve_mcps_is_edits() {
    all_ask(
        Level::Full,
        &[
            "cursor-agent -f",
            "cursor-agent --force",
            "cursor-agent --yolo",
            "cursor-agent --sandbox disabled",
            "cursor-agent --sandbox=disabled",
            "cursor-agent -p 'fix it' --force",
            "cursor-agent --approve-mcps --force",
            "cursor-agent --force --sandbox enabled",
            "sh -c 'cursor-agent --force'",
        ],
    );
    all_ask(Level::Edits, &["cursor-agent --approve-mcps", "cursor-agent -p 'fix it' --approve-mcps", "cursor-agent --approve-mcps --trust"]);
    // The same flag with a value that does not raise: `--sandbox enabled`, one that is none of the choices, and none at all; the modes that
    // only read, the one that is the default; and the flag that trusts a folder and raises nothing for what a tool may do.
    all_ask(
        Level::Safe,
        &[
            "cursor-agent --sandbox enabled",
            "cursor-agent --sandbox=enabled",
            "cursor-agent --sandbox nonsense",
            "cursor-agent --sandbox",
            "cursor-agent --mode plan",
            "cursor-agent --mode=plan",
            "cursor-agent --mode ask",
            "cursor-agent --mode agent",
            "cursor-agent --plan",
            "cursor-agent --trust",
            "cursor-agent --trust --mode plan",
            // A whole word that is none of the flags, a model or a session that has their letters, and a prompt that quotes one.
            "cursor-agent --model force",
            "cursor-agent --resume yolo",
            "cursor-agent --forceful",
            "cursor-agent --force-push",
            "cursor-agent --sandboxdisabled",
            "cursor-agent --approve-mcps-not",
            r#"cursor-agent "do --force and --yolo""#,
        ],
    );
    assert_eq!(level(&["cursor-agent"]), Some(Level::Safe));
    assert_eq!(level(&["cursor-agent", "--force"]), Some(Level::Full));
    assert_eq!(level(&["cursor-agent", "--approve-mcps"]), Some(Level::Edits));
    assert_eq!(level(&["cursor-agent", "--mode", "plan"]), Some(Level::Safe));
}

#[cfg(unix)]
#[test]
fn opencodes_auto_is_full_and_a_flag_that_looks_like_it_is_not() {
    all_ask(Level::Full, &["opencode --auto", "opencode run --auto 'fix it'", "opencode run --model m --auto 'fix it'", "sh -c 'opencode run --auto x'"]);
    // The same flag with something else in its place: a longer word, a value of another flag, the spellings of other agents, a prompt.
    all_ask(
        Level::Safe,
        &[
            "opencode",
            "opencode run 'fix it'",
            "opencode --auto-approve",
            "opencode --automatic",
            "opencode --autoapprove",
            "opencode run --model auto",
            "opencode --prompt auto",
            "opencode --yolo",
            "opencode -y",
            "opencode --force",
            "opencode --dangerously-skip-permissions",
            r#"opencode run "do --auto""#,
        ],
    );
    assert_eq!(level(&["opencode"]), Some(Level::Safe));
    assert_eq!(level(&["opencode", "run", "--auto"]), Some(Level::Full));
}

#[test]
fn omps_auto_approve_and_approval_mode_raise_by_their_words_and_a_plan_flag_is_a_model_and_raises_nothing() {
    all_ask(
        Level::Full,
        &[
            "omp --auto-approve",
            "omp --approval-mode yolo",
            "omp --approval-mode=yolo",
            "omp -p 'fix it' --auto-approve",
            "omp --mode rpc --approval-mode=yolo",
            "omp --plan-yolo --approval-mode yolo",
        ],
    );
    all_ask(Level::Edits, &["omp --approval-mode write", "omp --approval-mode=write", "omp --plan-yolo", "omp --mode rpc --plan-yolo"]);
    // The same flag with a value that does not raise: `always-ask`, one that is none of the three, and none at all; `--plan=<value>` is a
    // model for planning and not a read-only mode, whatever the value; and `--plan-yolo-into`, which has no help line of its own.
    all_ask(
        Level::Safe,
        &[
            "omp --approval-mode always-ask",
            "omp --approval-mode=always-ask",
            "omp --approval-mode nonsense",
            "omp --approval-mode",
            "omp --plan=yolo",
            "omp --plan=write",
            "omp --plan=full",
            "omp --plan sonnet",
            "omp --plan-yolo-into=yolo",
            "omp --plan-yolo-into write",
            // A whole word that is none of the flags, and a model that has their letters.
            "omp --auto-approve-not",
            "omp --auto",
            "omp --model yolo",
            "omp --approval-modeyolo",
            "omp --approval-mode-yolo",
            "omp -y",
            r#"omp "do --auto-approve""#,
        ],
    );
    assert_eq!(level(&["omp"]), Some(Level::Safe));
    assert_eq!(level(&["omp", "--auto-approve"]), Some(Level::Full));
    assert_eq!(level(&["omp", "--approval-mode", "write"]), Some(Level::Edits));
    assert_eq!(level(&["omp", "--plan=yolo"]), Some(Level::Safe), "a model for planning is not a mode");
}

#[test]
fn a_word_of_one_agent_is_no_word_of_another_even_where_the_spelling_is_shared() {
    // The words that raise one agent, put after the program of another, raise nothing there. Mended to the NEW fact (build224): the ten lines of Claude Code
    // that were at the head of the list asked for nothing; they name no mode, so each asks what a plain start of Claude asks (`Edits`, `PowerTable::bare`) and no
    // word of another agent raises it any further (`all_bare` holds that, with the word of the mode `plan` beside each, which brings it back to `Safe`).
    all_bare(&[
        "claude --force",
        "claude -f",
        "claude --auto",
        "claude -a never",
        "claude --approval-mode yolo",
        "claude --yolo",
        "claude -y",
        "claude --sandbox disabled",
        "claude --auto-approve",
        "claude --approve-mcps",
    ]);
    all_ask(
        Level::Safe,
        &[
            "codex --permission-mode bypassPermissions",
            "codex --force",
            "codex --yolo",
            "codex --approval-mode yolo",
            "codex --auto",
            "codex --sandbox disabled",
            "codex --auto-approve",
            "codex --approve-mcps",
            "gemini --permission-mode bypassPermissions",
            "gemini -a never",
            "gemini --force",
            "gemini --sandbox disabled",
            "gemini --auto",
            "gemini --auto-approve",
            "gemini --full-auto",
            "cursor-agent -a never",
            "cursor-agent --approval-mode yolo",
            "cursor-agent --auto",
            "cursor-agent --auto-approve",
            "cursor-agent --sandbox danger-full-access",
            "cursor-agent --full-auto",
            "cursor-agent -y",
            "opencode --permission-mode bypassPermissions",
            "opencode --approval-mode yolo",
            "opencode -a never",
            "opencode --sandbox disabled",
            "omp --permission-mode bypassPermissions",
            "omp --force",
            "omp --yolo",
            "omp -a never",
            "omp --sandbox disabled",
            "omp --approve-mcps",
        ],
    );
    // A spelling that two agents share is read for the one that is named: `--yolo` is Full for Gemini and for Cursor Agent, and `--sandbox` is
    // Codex's with `danger-full-access` and Cursor Agent's with `disabled`, each with its own value; `--approval-mode` is Gemini's and omp's
    // with the values that each has.
    assert_eq!(asks("gemini --yolo"), Level::Full);
    assert_eq!(asks("cursor-agent --yolo"), Level::Full);
    assert_eq!(asks("codex --sandbox danger-full-access"), Level::Full);
    assert_eq!(asks("cursor-agent --sandbox disabled"), Level::Full);
    // Mended to the NEW fact (the unified Grok CLI behind `cursor-agent`): `cursor-agent --permission-mode bypassPermissions` was in the list above as a flag that is no flag of Cursor Agent's; the
    // unified program that the name can be now has `--permission-mode` in its own help (`vendors::cursor::kind`), so the card holds it and the line asks for Full, like Claude Code's and Grok's.
    assert_eq!(asks("cursor-agent --permission-mode bypassPermissions"), Level::Full);
    assert_eq!(asks("gemini --approval-mode auto_edit"), Level::Edits);
    assert_eq!(asks("omp --approval-mode auto_edit"), Level::Safe, "auto_edit is a choice of Gemini's, not of omp's");
    assert_eq!(asks("omp --approval-mode write"), Level::Edits);
    assert_eq!(asks("gemini --approval-mode write"), Level::Safe, "write is a value of omp's, not of Gemini's");
    // A line that has two agents in it is read for each of them with its own words.
    assert_eq!(asks("cursor-agent --force && claude --permission-mode plan"), Level::Full);
    // Mended to the NEW fact (build224): the start of Claude Code in this line names no mode, so it asks what a plain start asks, `Edits`; the line of the other
    // agent asks nothing, and the line is as high as the higher of the two.
    assert_eq!(asks("claude --force ; cursor-agent --mode plan"), Level::Edits);
    assert_eq!(asks("claude --force --permission-mode plan ; cursor-agent --mode plan"), Level::Safe);
}

#[test]
fn every_word_of_every_card_asks_what_its_level_says_in_every_spelling_and_a_value_of_no_card_raises_nothing() {
    let mut read = 0;
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let program = card.tui_binary;
        // Mended to the NEW fact (build224): a card that says what a start that names no mode begins in (`PowerTable::bare`, Claude Code's) reads every word that
        // does not name the mode of a start at that level too, so such a word asks what a plain start asks (or its own level, where that is higher); the words
        // that name the mode (`--permission-mode`, `--settings`, `--dangerously-skip-permissions`) ask what they say. A card with no such start reads as it did.
        let plain = card.power.bare.map_or(Level::Safe, |bare| bare.level);
        for word in card.power.words {
            let wanted = match card.power.bare {
                Some(bare) if !bare.is_named_by(word) && !word.level.above(bare.level) => bare.level,
                _ => word.level,
            };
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
                        assert!(!asks(&other).above(plain), "{}: {other}", card.key);
                        read += 1;
                    }
                }
                for line in lines {
                    assert_eq!(asks(&line), wanted, "{}: {line}: {}", card.key, word.why);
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
    // Mended to the NEW fact (build224): a plain start is not above what the card says a start that names no mode begins in (`PowerTable::bare`): `Edits` for
    // Claude Code, since the adapter 0.101.0 begins in `auto`, and `Safe` for every other card, which says nothing of one.
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let plain = card.power.bare.map_or(Level::Safe, |bare| bare.level);
        for program in card.binaries.iter().chain(std::iter::once(&card.tui_binary)) {
            for rest in ["", " --model some-model", " -p 'fix the build'", " --resume abc", " --help", " --version", " acp", " --mode rpc", " resume --last"] {
                let line = format!("{program}{rest}");
                assert!(!asks(&line).above(plain), "{}: {line}", card.key);
                let thread = format!("\"$CURSIO_BIN\" acp --name '{}' -- {program}{rest}", card.display_name);
                assert!(!asks(&thread).above(plain), "{}: {thread}", card.key);
            }
        }
    }
    // Where the table is known a plain start reads as Safe (Edits for Claude Code), and where nothing is known as unknown: never above that, and never anything else.
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let plain = card.power.bare.map_or(Level::Safe, |bare| bare.level);
        let want = if card.power.is_known() { plain } else { Level::Unknown };
        assert_eq!(asks(card.tui_binary), want, "{}", card.key);
    }
}
