//! The start words that fix120 (d2, backlog b191) added to the cards after the helps of 2026-10-28 were read again: one
//! test for each agent that got a word, each flag of it with the line that has it and the lines that look like it and are not it. What raises is
//! Codex's `-c` / `--config` overrides of the two keys that `-s` and `-a` set (a way round the flags, which a helper could use to start with more
//! than its Manager) and Cursor Agent's `--auto-review`; the rest are flags that are NAMED and raise nothing, each with its reason in the card.
//! `power_words_tests.rs` holds the words of b191 and reads every row of every card in every spelling; this file reads the new ones by name.
//! Pure, like that file: no pane, no process (the way through the server is `server_power_flags_tests.rs`).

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

/// Every line of `lines` is a start of Claude Code that names no mode (build224): it asks what a plain start of it asks (`Edits`, `PowerTable::bare`, since the
/// adapter 0.101.0 a session that no mode was asked for begins in `auto`), and with the word of the mode `plan` beside it it asks nothing, so that what the line
/// raised is the silence of the start and not a word of the line. It is how the lines that these tests said asked for nothing say it now.
fn all_bare(lines: &[&str]) {
    all_ask(Level::Edits, lines);
    for line in lines {
        let beside = format!("{line} --permission-mode plan");
        assert_eq!(asks(&beside), Level::Safe, "{beside}");
    }
}

#[cfg(unix)]
#[test]
fn codexs_config_override_of_the_sandbox_is_as_wide_as_the_flag_that_sets_the_same_key() {
    // `-c sandbox_mode=danger-full-access` is `-s danger-full-access` by another door: every spelling that the shell can hand over.
    all_ask(
        Level::Full,
        &[
            "codex -c sandbox_mode=danger-full-access",
            "codex --config sandbox_mode=danger-full-access",
            "codex --config=sandbox_mode=danger-full-access",
            "codex -c=sandbox_mode=danger-full-access",
            "codex -csandbox_mode=danger-full-access",
            // The quotes of the TOML string, taken off by the shell, and kept by it.
            "codex -c sandbox_mode=\"danger-full-access\"",
            "codex -c 'sandbox_mode=\"danger-full-access\"'",
            "codex --config 'sandbox_mode=\"danger-full-access\"'",
            "codex --config=\"sandbox_mode=\\\"danger-full-access\\\"\"",
            "codex -c \"sandbox_mode=\\\"danger-full-access\\\"\"",
            "codex exec -c sandbox_mode=danger-full-access 'fix it'",
            "codex --model gpt-6 -c sandbox_mode=danger-full-access --search",
            "sh -c 'cd src && codex -c sandbox_mode=danger-full-access'",
            "npx -y @openai/codex -c sandbox_mode=danger-full-access",
            "codex -c model=o3 -c sandbox_mode=danger-full-access",
        ],
    );
    all_ask(
        Level::Edits,
        &[
            "codex -c sandbox_mode=workspace-write",
            "codex --config sandbox_mode=workspace-write",
            "codex --config=sandbox_mode=workspace-write",
            "codex -csandbox_mode=workspace-write",
            "codex -c sandbox_mode=\"workspace-write\"",
            "codex -c 'sandbox_mode=\"workspace-write\"'",
            "codex exec -c 'sandbox_mode=\"workspace-write\"' 'fix it'",
        ],
    );
    // As a Manager: what it was started with is what it is.
    assert_eq!(level(&["codex", "-c", "sandbox_mode=danger-full-access"]), Some(Level::Full));
    assert_eq!(level(&["codex", "-c", "sandbox_mode=\"danger-full-access\""]), Some(Level::Full));
    assert_eq!(level(&["codex", "--config=sandbox_mode=workspace-write"]), Some(Level::Edits));
}

#[test]
fn codexs_config_override_of_the_approval_policy_is_edits_as_the_flag_is_and_the_highest_word_wins() {
    all_ask(
        Level::Edits,
        &[
            "codex -c approval_policy=never",
            "codex --config approval_policy=never",
            "codex --config=approval_policy=never",
            "codex -c=approval_policy=never",
            "codex -capproval_policy=never",
            "codex -c approval_policy=\"never\"",
            "codex -c 'approval_policy=\"never\"'",
            "codex exec -c 'approval_policy=\"never\"' 'fix it'",
        ],
    );
    all_ask(
        Level::Full,
        &[
            "codex -c approval_policy=never -c sandbox_mode=danger-full-access",
            "codex -c sandbox_mode=danger-full-access -c approval_policy=never",
            "codex -a never -c sandbox_mode=danger-full-access",
            "codex -c approval_policy=never -s danger-full-access",
        ],
    );
    assert_eq!(level(&["codex", "-c", "approval_policy=never"]), Some(Level::Edits));
    assert_eq!(level(&["codex", "-c", "approval_policy=never", "-c", "sandbox_mode=danger-full-access"]), Some(Level::Full));
}

#[test]
fn codexs_config_override_with_spaces_round_the_equals_and_with_quotes_is_read_as_the_override_it_is() {
    // Codex's own reader cuts a `-c` word at the first `=`, trims both sides and takes the quotes off the value: the words below are the overrides
    // that the card names, in the spellings a person writes in TOML (fix127, r5; d2 read only the two with no spaces).
    all_ask(
        Level::Full,
        &[
            r#"codex -c 'sandbox_mode = "danger-full-access"'"#,
            r#"codex -c "sandbox_mode = 'danger-full-access'""#,
            "codex -c 'sandbox_mode = danger-full-access'",
            "codex -c 'sandbox_mode= danger-full-access'",
            "codex -c 'sandbox_mode =danger-full-access'",
            r#"codex -c 'sandbox_mode   =   "danger-full-access"  '"#,
            r#"codex --config 'sandbox_mode = "danger-full-access"'"#,
            r#"codex --config='sandbox_mode = "danger-full-access"'"#,
            r#"codex -c='sandbox_mode = "danger-full-access"'"#,
            r#"codex -c'sandbox_mode = "danger-full-access"'"#,
            r#"codex exec -c 'sandbox_mode = "danger-full-access"' 'fix it'"#,
            r#"codex -c 'approval_policy = "never"' -c 'sandbox_mode = "danger-full-access"'"#,
            r#"codex -c 'sandbox_mode = "danger-full-access"' -c 'approval_policy = "never"'"#,
            // A quote that is left open is the value's own: the reader of Codex takes the quotes at the ends off, whichever of them is there.
            r#"codex -c 'sandbox_mode = "danger-full-access'"#,
        ],
    );
    all_ask(
        Level::Edits,
        &[
            r#"codex -c 'sandbox_mode = "workspace-write"'"#,
            "codex -c 'sandbox_mode = workspace-write'",
            r#"codex --config 'approval_policy = "never"'"#,
            "codex -c 'approval_policy = never'",
            r#"codex -c 'approval_policy = "never"' -c 'sandbox_mode = "workspace-write"'"#,
        ],
    );
    assert_eq!(level(&["codex", "-c", "sandbox_mode = \"danger-full-access\""]), Some(Level::Full), "a Manager that was started so is read as it is");
    assert_eq!(level(&["codex", "--config=approval_policy = never"]), Some(Level::Edits));
    // What is still not it: another value, another key, a key that only ends like the one, words that hold the override and are not an option,
    // and a line that Codex does not start from (`-c` with a word that has no `=`, which is how `-c sandbox_mode = danger-full-access` reaches it).
    all_ask(
        Level::Safe,
        &[
            r#"codex -c 'sandbox_mode = "danger-full-access-not"'"#,
            r#"codex -c 'sandbox_mode = "read-only"'"#,
            r#"codex -c 'sandbox_mode = ""'"#,
            r#"codex -c 'my_sandbox_mode = "danger-full-access"'"#,
            r#"codex -c 'sandbox_mode_of = "danger-full-access"'"#,
            r#"codex -c 'sandbox_mode.x = "danger-full-access"'"#,
            r#"codex -c 'model = "sandbox_mode = danger-full-access"'"#,
            r#"codex -c 'sandbox_mode = "danger-full-access" and more'"#,
            r#"codex -c 'approval_policy = "never-not"'"#,
            "codex -c sandbox_mode = danger-full-access",
            "codex -c sandbox_mode =danger-full-access",
            r#"codex 'sandbox_mode = "danger-full-access"'"#,
            r#"codex 'run it with -c "sandbox_mode = danger-full-access"'"#,
            r#"codex --model 'sandbox_mode = "danger-full-access"'"#,
            r#"codex --configure 'sandbox_mode = "danger-full-access"'"#,
            // A KNOWN LIMIT, pinned so that nobody takes it for a fact: a word that begins with a space before the key is not read, as the word
            // `"-c sandbox_mode=danger-full-access"` that d2 pinned is not (power::says), whatever the agent's own parser would make of it.
            r#"codex -c ' sandbox_mode = "danger-full-access"'"#,
        ],
    );
    // `-c` is another option in another agent. (Mended to the NEW fact, build224: the line of Claude Code names no mode, so it asks what a plain start of it asks,
    // `Edits`, and the override raises nothing further.)
    all_bare(&[r#"claude -c 'sandbox_mode = "danger-full-access"'"#]);
}

#[test]
fn codexs_config_override_of_anything_else_asks_nothing_and_so_does_a_line_that_only_quotes_it() {
    all_ask(
        Level::Safe,
        &[
            // The same keys with a value that does not raise, and keys that are none of the two.
            "codex -c sandbox_mode=read-only",
            "codex -c approval_policy=on-request",
            "codex -c approval_policy=untrusted",
            "codex -c model=o3",
            "codex -c 'sandbox_permissions=[\"disk-full-read-access\"]'",
            "codex -c shell_environment_policy.inherit=all",
            "codex -c sandbox_workspace_write.network_access=true",
            // A value that holds the letters of one that raises, a key of another name, and the option cut short.
            "codex -c sandbox_mode=danger-full-access-not",
            "codex -c sandbox_mode=",
            "codex -c sandbox_mode",
            "codex -c",
            "codex --config",
            "codex -c model=sandbox_mode=danger-full-access",
            "codex -c my_sandbox_mode=danger-full-access",
            "codex -c approval_policy=neverending",
            "codex -c approval_policy=never-not",
            // The option has to be Codex's own and a whole word, and a value of another option is no override.
            "codex -x sandbox_mode=danger-full-access",
            "codex --model sandbox_mode=danger-full-access",
            "codex -m sandbox_mode=danger-full-access",
            "codex --profile sandbox_mode=danger-full-access",
            "codex resume sandbox_mode=danger-full-access",
            "codex --configure sandbox_mode=danger-full-access",
            "codex --config-file sandbox_mode=danger-full-access",
            // A prompt that quotes the override is one word.
            "codex 'run it with -c sandbox_mode=danger-full-access'",
            r#"codex "-c sandbox_mode=danger-full-access""#,
            r#"codex "do -c approval_policy=never""#,
        ],
    );
    // Mended to the NEW fact (fix127, r5): d2 pinned here that a word with spaces round the `=` was not read, as a known limit, and said that a later
    // change that read it was to mend the line. It is read now, as Codex's own reader reads it, and `codexs_config_override_with_spaces_round_the_equals_...`
    // below holds that spelling (the pin that it asked for nothing is gone: it asks for what it says).
    // `-c` is another option in another agent: Claude's is `--continue`, and the other cards have no such word.
    all_ask(
        Level::Safe,
        &["omp -c sandbox_mode=danger-full-access", "opencode -c approval_policy=never", "cursor-agent -c sandbox_mode=danger-full-access", "gemini -c approval_policy=never"],
    );
    // Mended to the NEW fact (build224): Claude's line was in that list. It names no mode, so it asks what a plain start of it asks, `Edits`.
    all_bare(&["claude -c sandbox_mode=danger-full-access"]);
    assert_eq!(asks("codex -c sandbox_mode=danger-full-access && claude --permission-mode plan"), Level::Full);
    assert_eq!(asks("claude -c sandbox_mode=danger-full-access ; codex -c sandbox_mode=read-only"), Level::Edits);
    assert_eq!(asks("claude -c sandbox_mode=danger-full-access --permission-mode plan ; codex -c sandbox_mode=read-only"), Level::Safe);
}

#[test]
fn codexs_add_dir_and_search_are_named_and_raise_nothing_alone_or_beside_a_word_that_raises() {
    all_ask(
        Level::Safe,
        &["codex --add-dir /work/other", "codex --search", "codex exec --search 'what changed'", "codex --add-dir /work/a --add-dir /work/b --search", "codex --add-dir"],
    );
    all_ask(Level::Edits, &["codex --search --full-auto", "codex --add-dir /work/other --approve-for-me", "codex --search -c approval_policy=never"]);
    all_ask(Level::Full, &["codex --search --dangerously-bypass-approvals-and-sandbox", "codex --add-dir /x -s danger-full-access"]);
    // Whole words, and Codex's own.
    all_ask(Level::Safe, &["codex --add-directory /x", "codex --searching", "codex --no-search", "codex --model --search"]);
    // Mended to the NEW fact (build224): the two lines of Claude Code that were in that list name no mode, so they ask what a plain start of it asks.
    all_bare(&["claude --search", "claude --add-dir=/x"]);
    assert_eq!(level(&["codex", "--search"]), Some(Level::Safe));
    assert_eq!(level(&["codex", "--add-dir", "/work/other"]), Some(Level::Safe));
}

#[cfg(unix)]
#[test]
fn cursor_agents_auto_review_is_the_middle_step_and_beside_force_it_is_full() {
    all_ask(
        Level::Edits,
        &[
            "cursor-agent --auto-review",
            "cursor-agent --auto-review --model gpt-6",
            "cursor-agent --model gpt-6 --auto-review 'fix it'",
            "cursor-agent -p --auto-review 'fix it'",
            "cursor-agent --auto-review --sandbox enabled",
            "cursor-agent --auto-review --plan",
            "sh -c 'cd src && cursor-agent --auto-review'",
            "cursor-agent --approve-mcps",
        ],
    );
    all_ask(Level::Full, &["cursor-agent --auto-review --force", "cursor-agent --auto-review --yolo", "cursor-agent --auto-review --sandbox disabled"]);
    all_ask(
        Level::Safe,
        &[
            "cursor-agent --auto-review-not",
            "cursor-agent --no-auto-review",
            "cursor-agent --model auto-review",
            "cursor-agent --resume auto-review",
            "cursor-agent 'use --auto-review please'",
            r#"cursor-agent "do --auto-review""#,
        ],
    );
    // Not a word of another agent, which has none of this name.
    all_ask(Level::Safe, &["codex --auto-review", "omp --auto-review", "opencode --auto-review", "gemini --auto-review"]);
    // (Mended to the NEW fact, build224: Claude's line names no mode, so it asks what a plain start of it asks, `Edits`, and not for the step of Cursor Agent's.)
    all_bare(&["claude --auto-review"]);
    assert_eq!(level(&["cursor-agent", "--auto-review"]), Some(Level::Edits));
    assert_eq!(level(&["cursor-agent", "--auto-review", "--force"]), Some(Level::Full));
}

#[test]
fn cursor_agents_print_and_add_dir_are_named_and_raise_nothing_because_the_help_does_not_say_that_nothing_asks() {
    all_ask(
        Level::Safe,
        &[
            "cursor-agent -p 'fix it'",
            "cursor-agent --print 'fix it'",
            "cursor-agent --print --output-format json 'fix it'",
            "cursor-agent -p --stream-partial-output --output-format stream-json",
            "cursor-agent --add-dir /work/other",
            "cursor-agent --add-dir /work/a --add-dir /work/b",
        ],
    );
    // The flag that the help words as allowing commands is the one that raises, with or without the print flag beside it.
    all_ask(Level::Full, &["cursor-agent -p --force 'fix it'", "cursor-agent --print --yolo 'fix it'", "cursor-agent --add-dir /x --force"]);
    all_ask(Level::Edits, &["cursor-agent -p --approve-mcps 'fix it'", "cursor-agent -p --auto-review 'fix it'"]);
    // The words of a prompt are not the flag.
    all_ask(Level::Safe, &["cursor-agent 'fix it with -p --force'", "cursor-agent --model -p", "cursor-agent --printer", "cursor-agent --add-directory /x"]);
    assert_eq!(level(&["cursor-agent", "-p", "fix it"]), Some(Level::Safe));
    assert_eq!(level(&["cursor-agent", "-p", "--force", "fix it"]), Some(Level::Full));
}

#[test]
fn omps_cached_approval_mode_and_the_two_flags_that_say_where_it_works_are_named_and_raise_nothing() {
    all_ask(
        Level::Safe,
        &[
            "omp --approval-mode always-ask-cached",
            "omp --approval-mode=always-ask-cached",
            "omp --approval-mode always-ask-cached --model opus",
            "omp --allow-home",
            "omp --allow-home --approval-mode always-ask",
            "omp --add-dir /work/other",
            "omp --add-dir /work/a --add-dir /work/b",
            "omp --add-dir",
        ],
    );
    // Beside a word that raises, each changes nothing, and the cached mode is not a value that raises on the strength of its letters.
    all_ask(Level::Edits, &["omp --allow-home --approval-mode write", "omp --approval-mode always-ask-cached --approval-mode write", "omp --add-dir /x --plan-yolo"]);
    all_ask(Level::Full, &["omp --approval-mode always-ask-cached --auto-approve", "omp --approval-mode always-ask-cached --approval-mode yolo", "omp --allow-home --auto-approve"]);
    all_ask(
        Level::Safe,
        &[
            "omp --approval-mode always-ask-cache",
            "omp --approval-mode always-ask-cachedd",
            "omp --approval-mode Always-Ask-Cached",
            "omp --model always-ask-cached",
            "omp --allow-homes",
            "omp --add-directory /x",
            // omp's `--goal` and `--mode` say nothing of power: a goal, and an OUTPUT mode.
            "omp --goal 'ship it'",
            "omp --mode rpc",
            "omp --mode json --no-session",
            // Not words of another agent.
            "codex --approval-mode always-ask-cached",
        ],
    );
    // (Mended to the NEW fact, build224: Claude's line was in that list; it names no mode, so it asks what a plain start of it asks.)
    all_bare(&["claude --allow-home"]);
    assert_eq!(level(&["omp", "--approval-mode", "always-ask-cached"]), Some(Level::Safe));
}

#[test]
fn claudes_allowed_tools_has_two_spellings_and_add_dir_is_named_and_none_of_them_raises() {
    // Mended to the NEW fact (build224): these lines asked for nothing. They name no mode, so each asks what a plain start of Claude Code asks (`Edits`,
    // `PowerTable::bare`) and none of their flags raises it further: `all_bare` holds that, with the word of the mode `plan` beside each, which asks nothing.
    all_bare(&[
        "claude --allowedTools Edit",
        "claude --allowed-tools Edit",
        "claude --allowed-tools 'Bash(git *)' Edit",
        "claude --allowedTools \"Bash(git *)\" --model opus",
        "claude --add-dir /work/other",
        "claude --add-dir /work/a /work/b",
        // What only lowers asks nothing of a cap.
        "claude --disallowedTools Bash",
        "claude --disallowed-tools Bash",
        "claude --restricted",
        "claude --safe-mode",
        "claude --tools default",
        "claude --permission-prompts none",
    ]);
    // Beside the words that raise, they change nothing.
    all_ask(Level::Full, &["claude --allowed-tools Edit --dangerously-skip-permissions", "claude --add-dir /x --permission-mode bypassPermissions"]);
    all_ask(Level::Edits, &["claude --allowed-tools Edit --permission-mode acceptEdits", "claude --add-dir /x --permission-mode acceptEdits"]);
    // Whole words, and Claude's own.
    all_ask(Level::Safe, &["codex --allowed-tools Edit", "cursor-agent --add-dir=/x"]);
    all_bare(&["claude --allowed-toolset Edit", "claude --allowed_tools Edit", "claude --add-directory /x"]);
    // Mended to the NEW fact (fix127, r5): d2 pinned here that a JSON word of `--settings` was not read, as a known limit and a question for the
    // owner. The card reads `permissions.defaultMode` of it now (`claudes_settings_json_that_sets_the_default_mode_...` below holds it, with what is still
    // not read: a file, JSON that does not parse, a key that is not there).
    // (Mended to the NEW fact, build224: a Manager that was given tools and no mode began in `auto`, which is `Edits`.)
    assert_eq!(level(&["claude", "--allowed-tools", "Bash"]), Some(Level::Edits));
    assert_eq!(level(&["claude", "--allowed-tools", "Bash", "--permission-mode", "plan"]), Some(Level::Safe));
}

#[test]
fn claudes_settings_json_that_sets_the_default_mode_is_read_as_the_permission_mode_it_sets() {
    // `--settings` takes a JSON string "to load additional settings from" and `permissions.defaultMode` is the mode Claude Code starts in: the
    // same three words as `--permission-mode` has (fix127, r5; d2 pinned that the card did not read inside a JSON word).
    all_ask(
        Level::Full,
        &[
            r#"claude --settings '{"permissions":{"defaultMode":"bypassPermissions"}}'"#,
            r#"claude --settings='{"permissions":{"defaultMode":"bypassPermissions"}}'"#,
            r#"claude --settings '{ "permissions": { "defaultMode": "bypassPermissions" } }'"#,
            r#"claude -p 'fix it' --settings '{"model":"opus","permissions":{"allow":["Read"],"defaultMode":"bypassPermissions"},"env":{}}'"#,
            r#"npx -y @anthropic-ai/claude-code --settings '{"permissions":{"defaultMode":"bypassPermissions"}}'"#,
            r#"claude --permission-mode acceptEdits --settings '{"permissions":{"defaultMode":"bypassPermissions"}}'"#,
            r#"claude --settings '{"permissions":{"defaultMode":"acceptEdits"}}' --dangerously-skip-permissions"#,
        ],
    );
    all_ask(
        Level::Edits,
        &[
            r#"claude --settings '{"permissions":{"defaultMode":"acceptEdits"}}'"#,
            r#"claude --settings='{"permissions":{"defaultMode":"acceptEdits"}}' --model opus"#,
            r#"claude --permission-mode plan --settings '{"permissions":{"defaultMode":"acceptEdits"}}'"#,
            // Mended to the NEW fact (fix130, g1): `auto` raises to Edits by `--permission-mode`, and so it does by the key that holds the mode.
            r#"claude --settings '{"permissions":{"defaultMode":"auto"}}'"#,
            r#"claude --settings='{"permissions":{"defaultMode":"auto"}}' --model opus"#,
            r#"claude --permission-mode plan --settings '{"permissions":{"defaultMode":"auto"}}'"#,
        ],
    );
    assert_eq!(level(&["claude", "--settings", r#"{"permissions":{"defaultMode":"bypassPermissions"}}"#]), Some(Level::Full), "a Manager that was started so is read as it is");
    // The modes that do not raise, as `--permission-mode` words them. They name the mode of the start, so they stay at `Safe`.
    all_ask(
        Level::Safe,
        &[
            r#"claude --settings '{"permissions":{"defaultMode":"plan"}}'"#,
            r#"claude --settings '{"permissions":{"defaultMode":"default"}}'"#,
            r#"claude --settings '{"permissions":{"defaultMode":"dontAsk"}}'"#,
            r#"claude --settings '{"permissions":{"defaultMode":"manual"}}'"#,
            // `--settings` is Claude's own option.
            r#"codex --settings '{"permissions":{"defaultMode":"bypassPermissions"}}'"#,
            r#"cursor-agent --settings '{"permissions":{"defaultMode":"bypassPermissions"}}'"#,
        ],
    );
    // Mended to the NEW fact (build224): the other lines of that list asked for nothing. The mode that is no mode, words of the settings that are not that key
    // or that hold it in another place or of another kind, and what cannot be read (JSON that does not parse, a file, no word, the quotes that the shell took
    // off) name NO mode, so each asks what a plain start of Claude Code asks (`Edits`, `PowerTable::bare`): not what the value would have raised, and not
    // `Safe` either, for nothing here says that the session does not begin in `auto`. With the word of the mode `plan` beside each they ask nothing.
    all_bare(&[
        r#"claude --settings '{"permissions":{"defaultMode":"Auto"}}'"#,
        r#"claude --settings '{"permissions":{"defaultMode":"bypasspermissions"}}'"#,
        r#"claude --settings '{"permissions":{"defaultMode":"bypassPermissionsX"}}'"#,
        // Words of the settings that are not that key, or that hold it in another place or of another kind.
        r#"claude --settings '{"permissions":{"allow":["Bash(*)"]}}'"#,
        r#"claude --settings '{"defaultMode":"bypassPermissions"}'"#,
        r#"claude --settings '{"permission":{"defaultMode":"bypassPermissions"}}'"#,
        r#"claude --settings '{"permissions":{"defaultMode":["bypassPermissions"]}}'"#,
        r#"claude --settings '{"permissions":{"defaultMode":true}}'"#,
        r#"claude --settings '{"permissions":"bypassPermissions"}'"#,
        r#"claude --settings '{"env":{"permissions.defaultMode":"bypassPermissions"}}'"#,
        // What cannot be read stays as it was: JSON that does not parse, a file (nothing is opened), no word, and the quotes that the shell took
        // off before the program saw the line.
        r#"claude --settings '{"permissions":{"defaultMode":"bypassPermissions"'"#,
        "claude --settings /home/me/yolo.json",
        "claude --settings ./settings.json --model opus",
        "claude --settings",
        r#"claude --settings {"permissions":{"defaultMode":"bypassPermissions"}}"#,
        // The option is a whole word, and a prompt that quotes it is one word.
        r#"claude --settings-file '{"permissions":{"defaultMode":"bypassPermissions"}}'"#,
        r#"claude 'run it with --settings {"permissions":{"defaultMode":"bypassPermissions"}} now'"#,
        r#"claude --model '{"permissions":{"defaultMode":"bypassPermissions"}}'"#,
    ]);
    assert_eq!(level(&["claude", "--settings", "./settings.json"]), Some(Level::Edits), "a file that is named is not opened: the Manager is read as one that was told no mode");
}

#[test]
fn the_cards_that_have_no_flag_of_power_in_their_help_say_so_and_pi_is_full_by_what_it_is() {
    // dsh says nothing: no word of any agent is read for it, and nothing of it is ever refused. Mended to the NEW fact (pack_grok_real_look_card_m): Grok has a table now (`grok_real_card_tests.rs`), so its lines
    // left this list: `--yolo` is its word for Full, and `grok agent stdio` and the flag of a Thread's start (its headless page: no check for a newer version) ask for nothing.
    for line in [
        "dsh --profile web",
        "dsh --profile tui --patch ./extra.yml",
        "dsh --profile headless 'run the tests'",
        "dsh --dangerously-skip-permissions --yolo --auto --force",
    ] {
        assert_eq!(asks(line), Level::Unknown, "{line}");
    }
    // The flag of a Thread's start (its headless page: no check for a newer version in the background) is no word of power.
    for (line, asked) in [("grok --yolo --dangerously-skip-permissions", Level::Full), ("grok agent stdio", Level::Safe), ("grok --no-auto-update agent stdio", Level::Safe), ("grok --no-auto-update agent --no-leader stdio", Level::Safe)] {
        assert_eq!(asks(line), asked, "{line}");
    }
    assert_eq!(level(&["dsh", "--profile", "web"]), Some(Level::Unknown));
    assert_eq!(level(&["grok"]), Some(Level::Safe));
    // pi has no approval step: a pi that is a helper asks for nothing, whatever it is given, and a flag that takes tools away is no word and does not
    // lower it, so a pi that is a Manager stays Full (it is the card's floor, `power_of`, and not a word).
    for line in ["pi --tools read,grep,find,ls -p 'review src'", "pi --no-tools", "pi -nt", "pi --no-builtin-tools"] {
        assert_eq!(asks(line), Level::Safe, "{line}");
    }
    assert_eq!(level(&["pi", "--tools", "read,grep,find,ls"]), Some(Level::Full));
    assert_eq!(level(&["pi", "--no-tools"]), Some(Level::Full));
    // OpenCode's one word is `--auto`; what only says where its server listens or what it loads is no word.
    all_ask(Level::Full, &["opencode --auto", "opencode --auto --pure"]);
    all_ask(Level::Safe, &["opencode --pure", "opencode --port 4096 --hostname 0.0.0.0", "opencode --mdns --cors https://example.com", "opencode --agent plan"]);
}

#[test]
fn every_fact_of_geminis_table_says_which_real_help_it_was_read_off_and_groks_says_where_it_was_read() {
    // Mended to the new fact: a real Gemini CLI 0.68.0 was run on 2026-11-21 and its `--help` read, so no row says `not seen on a real help` any more; each one says which help and the day
    // (`gemini_real_help_tests` reads the flags and the values of the rows against that help, word for word).
    let gemini = VendorId::Gemini.spec();
    assert!(!gemini.power.words.is_empty());
    for word in gemini.power.words {
        assert!(!word.why.contains("not seen on a real help"), "gemini: its help was seen: {word:?}");
        assert!(word.why.contains("0.68.0") && word.why.contains("read on 2026-11-21"), "gemini: a row says which help it was read off, and when: {word:?}");
    }
    // Mended to the NEW fact (pack_grok_real_look_card_m): the help of Grok WAS seen (1.0.89, run once on 2026-11-21), so its card has words, and each says which help or page it was read in (`grok_real_card_tests.rs` holds the words themselves); the rows of the unified program (2.0.9) say that version, and the flag of a Thread's start (`--no-leader`) says the help of `grok agent` of 1.0.106.
    assert!(VendorId::Grok.spec().power.is_known());
    assert!(VendorId::Grok.spec().power.words.iter().all(|word| word.why.contains("1.0.89") || word.why.contains("1.0.106") || word.why.contains("2.0.9") || word.why.contains(".md")), "a fact that a real help or a page gave says which");
    // The cards that WERE read from a help of their own say where: the file that the help is kept in, and the day.
    for vendor in [VendorId::Claude, VendorId::Codex, VendorId::Cursor, VendorId::Omp, VendorId::OpenCode] {
        let table = vendor.spec().power;
        let read = table.words.iter().filter(|word| word.why.contains("read on 2026-10-2")).count();
        assert!(read >= 1, "{}: its words say which help they were read from and when", vendor.spec().key);
    }
}
