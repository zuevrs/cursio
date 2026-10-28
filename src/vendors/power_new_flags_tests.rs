//! The start words that fix120 (d2, backlog b191) added to the cards after the helps of 2026-10-28 were read again (`.par/ref/agent_help/`): one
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
    // A KNOWN LIMIT, pinned so that nobody takes it for a fact: TOML lets a person put spaces round the `=`, the shell then hands over a word that
    // is not either of the two spellings above, and the card does not read it. If a later change reads it, mend this line to the new fact.
    assert_eq!(asks("codex -c 'sandbox_mode = \"danger-full-access\"'"), Level::Safe, "spaces round the = are not read");
    // `-c` is another option in another agent: Claude's is `--continue`, and the other cards have no such word.
    all_ask(
        Level::Safe,
        &[
            "claude -c sandbox_mode=danger-full-access",
            "omp -c sandbox_mode=danger-full-access",
            "opencode -c approval_policy=never",
            "cursor-agent -c sandbox_mode=danger-full-access",
            "gemini -c approval_policy=never",
        ],
    );
    assert_eq!(asks("codex -c sandbox_mode=danger-full-access && claude --permission-mode plan"), Level::Full);
    assert_eq!(asks("claude -c sandbox_mode=danger-full-access ; codex -c sandbox_mode=read-only"), Level::Safe);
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
    all_ask(Level::Safe, &["codex --add-directory /x", "codex --searching", "codex --no-search", "codex --model --search", "claude --search", "claude --add-dir=/x"]);
    assert_eq!(level(&["codex", "--search"]), Some(Level::Safe));
    assert_eq!(level(&["codex", "--add-dir", "/work/other"]), Some(Level::Safe));
}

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
    all_ask(Level::Safe, &["claude --auto-review", "codex --auto-review", "omp --auto-review", "opencode --auto-review", "gemini --auto-review"]);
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
            "claude --allow-home",
            "codex --approval-mode always-ask-cached",
        ],
    );
    assert_eq!(level(&["omp", "--approval-mode", "always-ask-cached"]), Some(Level::Safe));
}

#[test]
fn claudes_allowed_tools_has_two_spellings_and_add_dir_is_named_and_none_of_them_raises() {
    all_ask(
        Level::Safe,
        &[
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
        ],
    );
    // Beside the words that raise, they change nothing.
    all_ask(Level::Full, &["claude --allowed-tools Edit --dangerously-skip-permissions", "claude --add-dir /x --permission-mode bypassPermissions"]);
    all_ask(Level::Edits, &["claude --allowed-tools Edit --permission-mode acceptEdits", "claude --add-dir /x --permission-mode acceptEdits"]);
    // Whole words, and Claude's own.
    all_ask(Level::Safe, &["claude --allowed-toolset Edit", "claude --allowed_tools Edit", "claude --add-directory /x", "codex --allowed-tools Edit", "cursor-agent --add-dir=/x"]);
    // A KNOWN LIMIT, pinned so that nobody takes it for a fact: `--settings` takes a file or a JSON string "to load additional settings from",
    // and such a string can carry a permission mode; the help does not say so, the card does not read inside a JSON word, and the question is the
    // owner's (`Listed for the owner` in the report of fix120). If a later change reads it, mend this line to the new fact.
    assert_eq!(asks(r#"claude --settings '{"permissions":{"defaultMode":"bypassPermissions"}}'"#), Level::Safe, "a JSON word is not read");
    assert_eq!(level(&["claude", "--allowed-tools", "Bash"]), Some(Level::Safe));
}

#[test]
fn the_cards_that_have_no_flag_of_power_in_their_help_say_so_and_pi_is_full_by_what_it_is() {
    // dsh and Grok say nothing: no word of any agent is read for them, and nothing of them is ever refused.
    for line in [
        "dsh --profile web",
        "dsh --profile tui --patch ./extra.yml",
        "dsh --profile headless 'run the tests'",
        "dsh --dangerously-skip-permissions --yolo --auto --force",
        "grok --yolo --dangerously-skip-permissions",
        "grok agent stdio",
    ] {
        assert_eq!(asks(line), Level::Unknown, "{line}");
    }
    assert_eq!(level(&["dsh", "--profile", "web"]), Some(Level::Unknown));
    assert_eq!(level(&["grok"]), Some(Level::Unknown));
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
fn every_fact_of_geminis_table_says_that_it_was_not_seen_on_a_real_help_and_grok_has_none_to_say() {
    let gemini = VendorId::Gemini.spec();
    assert!(!gemini.power.words.is_empty());
    for word in gemini.power.words {
        assert!(word.why.contains("not seen on a real help"), "gemini: a fact that no real help was read for says so: {word:?}");
    }
    // The agent is not installed on the Mac that this was read on, and nobody has seen a help of Grok at all: its card says nothing, as `NO_POWER` does.
    assert!(!VendorId::Grok.spec().power.is_known());
    assert_eq!(VendorId::Grok.spec().power.words.len(), 0);
    // The cards that WERE read from a help of their own say where: the file that the help is kept in, and the day.
    for vendor in [VendorId::Claude, VendorId::Codex, VendorId::Cursor, VendorId::Omp, VendorId::OpenCode] {
        let table = vendor.spec().power;
        let read = table.words.iter().filter(|word| word.why.contains("read on 2026-10-2")).count();
        assert!(read >= 1, "{}: its words say which help they were read from and when", vendor.spec().key);
    }
}
