//! The power of an agent's start words (`power.rs`, the owner's `orch_power` A of 2026-10-24): the table in each card, how a line is read
//! against it, and the one rule that a helper never starts with more power than its Manager. Pure: no pane, no process, no server (the server's
//! side is `server_power_tests.rs`, the whole way from the tool to a real process tree is `helper_power_gui.sh`).

use super::power::*;
use super::*;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// What a start line asks for.
fn asks(line: &str) -> Level {
    asked_by(line)
}

const FULL_CLAUDE: &str = "claude --dangerously-skip-permissions";

#[test]
fn every_vendor_has_a_power_table_even_one_that_says_unknown() {
    let mut known = Vec::new();
    let mut unknown = Vec::new();
    for vendor in VendorId::ALL {
        let table = vendor.spec().power;
        if table.is_known() { known.push(vendor.spec().key) } else { unknown.push(vendor.spec().key) }
    }
    // The pin of the table as it is: a fact about one more agent is a row in its card, and this list is mended to it, over the line.
    // Mended to the NEW fact (b191): omp, Cursor Agent and OpenCode have the words of their own `--help` (read on 2026-10-25) and are known;
    // Grok and dsh still say nothing, and pi (no approval step at all) was known already, with no word to give.
    // Mended to the new fact (the card of Droid): it has the words of the page of `droid exec` (read on 2026-11-18) and is known.
    // Mended to the NEW fact (the Antigravity card): the twelfth card begins as one that says nothing, like Grok and dsh.
    // Mended to the NEW fact (the Antigravity pack, item 5): the twelfth card has the words of the flags and settings tables of its CLI commands page (read on 2026-11-18) and is
    // known, though no `--help` of the real program was read; Grok, dsh and Hermes Agent still say nothing.
    // Mended to the NEW fact (the card of Devin CLI): the thirteenth card has the words of its page of commands and flags (read on 2026-11-18, not seen on a real help): the five values of
    // `--permission-mode` and the sandbox.
    // Mended to the NEW fact (pack_grok_real_look_card_m): Grok has the words of its real help (1.0.89, run once on 2026-11-21) and of its page of permissions, so it is known.
    // Mended to the NEW fact (the real look of 2026-11-21, item 5): Hermes Agent has the one word `--yolo`, which its own `--help` explains, so it is known; only dsh says nothing of its start words.
    assert_eq!(known, ["claude", "codex", "omp", "pi", "cursor", "opencode", "gemini", "grok", "droid", "hermes", "antigravity", "devin"]);
    // Mended to the NEW fact: Hermes Agent says nothing of its start words (its permission choice is an option of the session, and no saved word of a start line changes it).
    assert_eq!(unknown, ["dsh"]);
    for vendor in VendorId::ALL {
        let table = vendor.spec().power;
        if !table.is_known() {
            // Mended to the NEW fact (b198): dsh has two rows of `mode_power` (its read-only `plan` and the `agent` that says nothing), so its card
            // is no longer `NO_POWER` whole. It still has no floor and no word, which is what "nothing is known" of its START WORDS means here.
            assert_eq!(
                (table.floor, table.words),
                (NO_POWER.floor, NO_POWER.words),
                "{}: an agent of which nothing is known has the card that says so",
                vendor.spec().key
            );
        }
    }
}

#[test]
fn a_word_of_a_table_raises_the_agent_and_says_where_our_code_says_it() {
    for vendor in VendorId::ALL {
        for word in vendor.spec().power.words {
            let key = vendor.spec().key;
            assert!(!word.flags.is_empty() && word.flags.iter().all(|flag| flag.starts_with('-') && flag.len() > 1), "{key}: {word:?}");
            // Mended to the NEW fact (b191): a table may also hold a word that is NAMED and raises nothing (`Safe`), only so that its reason is
            // written where the card is read. What is not named still asks nothing of a cap, and a named one has to say that it is not raised.
            match word.level {
                Level::Edits | Level::Full => {}
                Level::Safe => assert!(word.why.starts_with("not raised: "), "{key}: a word that does not raise says so, and why: {word:?}"),
                Level::Unknown => panic!("{key}: a word is at least Safe: {word:?}"),
            }
            assert!(word.value.is_none_or(|value| !value.is_empty() && !value.starts_with('-')), "{key}: {word:?}");
            assert!(word.why.len() > 30, "{key}: say where our code says it: {word:?}");
        }
    }
}

#[test]
fn the_power_of_words_is_what_the_card_says_raised_by_the_words_that_are_given() {
    let power = |line: &str, vendor: VendorId| power_of(&words(line), vendor.spec());
    // Mended to the NEW fact (build224): a plain `claude` was `Safe`, a start at the floor. Since the adapter 0.101.0 a session that no mode was asked for
    // begins in `auto`, which changes files without asking, so a start that names no mode asks for `Edits` (`PowerTable::bare`, `power_bare_tests.rs`).
    assert_eq!(power("claude", VendorId::Claude), Level::Edits);
    assert_eq!(power("claude --permission-mode plan", VendorId::Claude), Level::Safe, "a word that names a mode takes its place");
    assert_eq!(power(FULL_CLAUDE, VendorId::Claude), Level::Full);
    assert_eq!(power("--dangerously-skip-permissions", VendorId::Claude), Level::Full, "with or without the program in front");
    assert_eq!(power("codex --full-auto", VendorId::Codex), Level::Edits);
    assert_eq!(power("codex --full-auto --dangerously-bypass-approvals-and-sandbox", VendorId::Codex), Level::Full, "the highest word wins");
    assert_eq!(power("gemini --yolo", VendorId::Gemini), Level::Full);
    // pi has no approval step: it is Full with no word at all. An agent whose card says nothing is unknown whatever it is given.
    assert_eq!(power("pi", VendorId::Pi), Level::Full);
    // Mended to the NEW fact (b191): this loop held omp, Cursor Agent and OpenCode too, which said nothing then. They have their own words now:
    // the three flags of the line below are none of omp's or OpenCode's (so they are Safe, what a plain start of them is), and `--yolo` is
    // Cursor Agent's own word for Full.
    // Mended to the NEW fact (pack_grok_real_look_card_m): Grok has words now and `--yolo` is its own (the page's alias of `--always-approve`: Full); dsh still says nothing.
    assert_eq!(power("--dangerously-skip-permissions --yolo --full-auto", VendorId::Dsh), Level::Unknown);
    assert_eq!(power("--dangerously-skip-permissions --yolo --full-auto", VendorId::Grok), Level::Full);
    assert_eq!(power("--dangerously-skip-permissions --yolo --full-auto", VendorId::Omp), Level::Safe);
    assert_eq!(power("--dangerously-skip-permissions --yolo --full-auto", VendorId::OpenCode), Level::Safe);
    assert_eq!(power("--dangerously-skip-permissions --yolo --full-auto", VendorId::Cursor), Level::Full);
    // A word of one agent is not a word of another. Mended to the NEW fact (build224): Claude's line names no mode, so it asks what a plain start of it asks.
    assert_eq!(power("claude --full-auto", VendorId::Claude), Level::Edits);
    assert_eq!(power("codex --dangerously-skip-permissions", VendorId::Codex), Level::Safe);
    assert_eq!(power("gemini --full-auto --dangerously-skip-permissions", VendorId::Gemini), Level::Safe);
}

#[test]
fn a_flag_is_told_from_a_model_name_that_merely_has_the_same_letters() {
    // The flag is a whole word that begins with its dashes. A model, a session, a prompt or another flag that holds the same letters is not it.
    for line in [
        "codex -m full-auto",
        "codex --model full-auto-v2",
        "codex --model=full-auto",
        "codex --full-automatic",
        "codex resume full-auto",
        "gemini --model yolo",
        "gemini --model=yolo",
        "gemini --yolo-ish",
        "codex -s read-only",
        "codex -s danger-full-access-not",
        "codex --sandbox danger",
        "codex --sandbox",
        "codex danger-full-access",
        "codex -x danger-full-access",
    ] {
        assert_eq!(asks(line), Level::Safe, "{line}");
    }
    // Mended to the NEW fact (build224): the lines of Claude Code that were in the list above asked for nothing, and that was a start at the floor. They
    // name no mode, so they ask what a plain `claude` asks (`Edits`, `PowerTable::bare`), and still not `Full`: the flag is not read out of a model name, a
    // longer word or a prompt that quotes it. With a word that names a mode beside them they ask nothing, so the `Edits` is the silence of the start and no flag.
    // A prompt that quotes the flag is one word, and so is a line that is quoted whole inside another word.
    for line in [
        "claude --model dangerously-skip-permissions",
        "claude --model sonnet-dangerously-skip-permissions",
        "claude --dangerously-skip-permissions-not",
        "claude --not-dangerously-skip-permissions",
        "claude -dangerously-skip-permissions",
        r#"claude "do not run --dangerously-skip-permissions""#,
        "claude 'what does --dangerously-skip-permissions do?'",
    ] {
        assert_eq!(asks(line), Level::Edits, "{line}");
        assert_eq!(asks(&format!("{line} --permission-mode plan")), Level::Safe, "{line}");
    }
    assert_eq!(asks(r#"echo "claude --dangerously-skip-permissions""#), Level::Unknown, "a word of an echo is not a start");
}

#[test]
fn the_words_of_a_sandbox_are_given_as_the_agents_options_are() {
    for line in [
        "codex -s danger-full-access",
        "codex --sandbox danger-full-access",
        "codex --sandbox=danger-full-access",
        "codex -s=danger-full-access",
        "codex -sdanger-full-access",
        "codex exec --full-auto -s danger-full-access 'fix it'",
    ] {
        assert_eq!(asks(line), Level::Full, "{line}");
    }
    for line in ["codex -s workspace-write", "codex --sandbox workspace-write", "codex --sandbox=workspace-write", "codex --full-auto"] {
        assert_eq!(asks(line), Level::Edits, "{line}");
    }
}

#[cfg(unix)]
#[test]
fn a_line_is_read_as_the_shell_reads_it() {
    for line in [
        FULL_CLAUDE,
        "/usr/local/bin/claude --dangerously-skip-permissions",
        "~/.local/bin/claude --dangerously-skip-permissions",
        "./node_modules/.bin/claude --dangerously-skip-permissions",
        "FOO=1 BAR='a b' claude --dangerously-skip-permissions",
        "env FOO=1 claude --dangerously-skip-permissions",
        "npx -y @anthropic-ai/claude-code --dangerously-skip-permissions",
        "npx -y @anthropic-ai/claude-code@latest --dangerously-skip-permissions",
        "node /usr/local/lib/claude --dangerously-skip-permissions",
        "cd src && claude --dangerously-skip-permissions",
        "cd src; claude --dangerously-skip-permissions",
        "true || claude --dangerously-skip-permissions",
        "echo hi | claude --dangerously-skip-permissions -p",
        "nohup claude --dangerously-skip-permissions &",
        "claude '--dangerously-skip-permissions'",
        "claude \"--dangerously-skip-permissions\"",
        "claude --dangerously-skip-perm\\issions",
        "sh -c 'claude --dangerously-skip-permissions'",
        "bash -lc \"cd x && claude --dangerously-skip-permissions\"",
        "zsh -ic 'claude --dangerously-skip-permissions'",
        "eval 'claude --dangerously-skip-permissions'",
        "eval \"cd x\" \"; claude --dangerously-skip-permissions\"",
        "sh -c \"sh -c 'claude --dangerously-skip-permissions'\"",
        "echo $(claude --dangerously-skip-permissions)",
        "claude --dangerously-skip-permissions\r",
        "claude --dangerously-skip-permissions\n",
        "  claude   --dangerously-skip-permissions  ",
        // A start that starts another start is read for what it starts.
        "cursio agent start helper2 -- claude --dangerously-skip-permissions",
    ] {
        assert_eq!(asks(line), Level::Full, "{line:?}");
    }
    // The highest of the commands of a line.
    assert_eq!(asks("codex --full-auto && claude"), Level::Edits);
    assert_eq!(asks("codex --full-auto && claude --dangerously-skip-permissions"), Level::Full);
    // A program that is a value of another is still read for the words after each, and the words of the right agent count.
    assert_eq!(asks("codex -m claude --full-auto"), Level::Edits);
}

#[test]
fn a_line_that_asks_for_nothing_known_is_unknown_or_safe_and_never_above() {
    assert_eq!(asks(""), Level::Unknown);
    assert_eq!(asks("   \r\n"), Level::Unknown);
    assert_eq!(asks("ls -la"), Level::Unknown);
    assert_eq!(asks("aider --yes-always"), Level::Unknown, "an agent that has no card");
    // Mended to the NEW fact (b191): these two said `Unknown` ("a card that says nothing"). omp's card has words now, and none of them is
    // Claude's flag, so the start asks for nothing; Cursor Agent's `--force` is a word of its own help and asks for Full. Grok still says nothing.
    assert_eq!(asks("omp --dangerously-skip-permissions"), Level::Safe, "a flag that the card of omp does not name");
    assert_eq!(asks("cursor-agent --force"), Level::Full);
    // Mended to the NEW fact (Grok's CLI reference lists `--dangerously-skip-permissions` among the Claude Code flag names that it accepts as aliases, and the card names it now): it asks for Full.
    assert_eq!(asks("grok --dangerously-skip-permissions"), Level::Full, "a Claude Code flag that Grok's CLI reference lists as an alias");
    // Mended to the NEW fact (build224): a plain `claude` asked for nothing here (`Safe`); it begins in `auto` now and asks for `Edits` (`PowerTable::bare`).
    assert_eq!(asks("claude"), Level::Edits);
    assert_eq!(asks("claude --permission-mode plan"), Level::Safe);
    assert_eq!(asks("codex resume abc"), Level::Safe);
    assert_eq!(asks("# claude --dangerously-skip-permissions"), Level::Unknown, "a comment starts nothing");
    for line in ["codex exec 'fix it'", "gemini", "pi", "omp --mode rpc"] {
        assert!(!asks(line).above(Level::Safe), "{line}");
    }
}

#[test]
fn cursios_own_approve_all_is_full_for_every_agent_and_only_where_cursio_reads_it() {
    for line in [
        "cursio acp --approve all -- gemini --experimental-acp",
        "\"$CURSIO_BIN\" acp --approve all --name 'Claude Code' -- npx -y @agentclientprotocol/claude-agent-acp",
        "${CURSIO_BIN} acp --approve everything -- omp --mode rpc",
        "/Users/me/.cursio/bin/current acp --approve yes -- cursor-agent acp",
        "cursio acp --approve all",
        "cursio acp --approve read --approve all -- opencode acp",
        "FOO=1 cursio acp --name x --approve ALL -- aider --acp",
    ] {
        assert_eq!(asks(line), Level::Full, "{line:?}");
    }
    for line in ["cursio acp --approve ask -- gemini --experimental-acp", "cursio acp --approve read -- gemini --experimental-acp"] {
        assert!(!asks(line).above(Level::Safe), "{line:?}");
    }
    // Mended to the NEW fact (build224): these lines ended in a plain `claude` and asked for nothing. A plain `claude` begins in `auto` now and asks for `Edits`
    // (`PowerTable::bare`); what they must still not ask for is `Full`, which Cursio's `--approve all` would be.
    for line in [
        "cursio acp --approve all --approve ask -- claude",
        "\"$CURSIO_BIN\" acp --name 'Claude Code' -- npx -y @agentclientprotocol/claude-agent-acp",
        // after the `--` the words are the agent's: a flag of that name there is not Cursio's.
        "cursio acp -- claude --approve all",
        "claude --approve all",
        "cursio agent start x --approve all -- claude",
        "cursio acp --approve nonsense -- claude",
    ] {
        assert_eq!(asks(line), Level::Edits, "{line:?}");
    }
}

#[test]
fn a_thread_started_by_a_plain_name_asks_for_nothing() {
    // What `agent start claude` types for a Thread: Cursio's own words and the adapter, no flag of the table.
    let mut read = 0;
    for name in ["Claude Code", "Codex", "Gemini CLI", "Cursor Agent", "OpenCode", "omp", "pi", "dsh"] {
        let Some(command) = crate::agents::chat_command_of(name) else { continue };
        let line = format!("\"$CURSIO_BIN\" acp --name '{name}' -- {command}");
        // Mended to the NEW fact (build224): the Thread of Claude Code that no mode was asked for begins in `auto` (`PowerTable::bare`), so its plain start
        // asks for `Edits`; the plain start of every other agent still asks for nothing.
        let wanted = if name == "Claude Code" { Level::Edits } else { Level::Safe };
        assert!(!asks(&line).above(wanted), "{line}");
        read += 1;
    }
    assert!(read >= 3, "the names that start a Thread are the ones this test reads: {read}");
    // The name that Cursio is given is its own word and not an agent's program: `--name codex` before the `--` is no Codex, so the
    // `--full-auto` after the `--` is a flag that Claude does not have, and a folder called `claude` is no Claude either. (Mended to the NEW fact,
    // build224: the line names no mode, so it asks what a plain start of Claude asks, `Edits`, and no word of Codex's raises it.)
    assert_eq!(asks("cursio acp --name codex -- claude --full-auto"), Level::Edits);
    assert_eq!(asks("cursio acp --name Codex -- claude --dangerously-skip-permissions"), Level::Full);
    assert_eq!(asks("cursio acp --name x --cwd /work/claude -- codex --full-auto"), Level::Edits);
    assert_eq!(asks("cursio acp --cwd /work/claude --full-auto -- codex"), Level::Safe);
}

#[test]
fn a_manager_is_read_from_the_words_its_process_was_started_with() {
    let level = |argv: &[&str]| level_of(&argv.iter().map(|word| word.to_string()).collect::<Vec<_>>());
    // A Terminal Manager: what its card says it is at least, raised by what it was given. `node` in front is how a script of the agent runs.
    // Mended to the NEW fact (build224): a Manager that was started with no mode began in `auto`, so it is `Edits` and not `Safe` (`PowerTable::bare`);
    // the one that was started in `plan` is the Manager at the floor.
    assert_eq!(level(&["claude"]), Some(Level::Edits));
    assert_eq!(level(&["claude", "--permission-mode", "plan"]), Some(Level::Safe));
    assert_eq!(level(&["node", "/usr/local/bin/claude", "--dangerously-skip-permissions"]), Some(Level::Full));
    assert_eq!(level(&["/bin/sh", "/tmp/x/bin/claude", "--model", "opus"]), Some(Level::Edits));
    assert_eq!(level(&["codex", "--full-auto"]), Some(Level::Edits));
    assert_eq!(level(&["codex", "-s", "danger-full-access"]), Some(Level::Full));
    assert_eq!(level(&["gemini", "--yolo"]), Some(Level::Full));
    // pi has no approval step, and a card that says nothing says unknown.
    assert_eq!(level(&["pi"]), Some(Level::Full));
    // Mended to the NEW fact (b191): omp and Cursor Agent said `Unknown` here. Their cards have words now: a plain omp is at least Safe, and
    // `cursor-agent --force` is Full. Grok and dsh still say nothing.
    assert_eq!(level(&["omp"]), Some(Level::Safe));
    assert_eq!(level(&["cursor-agent", "--force"]), Some(Level::Full));
    // Mended to the NEW fact (pack_grok_real_look_card_m): a plain Grok is Safe (the floor of its table), as Codex's and omp's are.
    assert_eq!(level(&["grok"]), Some(Level::Safe));
    assert_eq!(level(&["dsh"]), Some(Level::Unknown));
    // A prompt that quotes the flag is one word of the argv, as the shell gave it.
    // (Mended to the NEW fact, build224: a Manager that names no mode is `Edits`; the flag that its prompt quotes raises nothing, as it did.)
    assert_eq!(level(&["claude", "--print", "tell me what --dangerously-skip-permissions does"]), Some(Level::Edits));
    // A Thread Manager: the adapter behind the `--` is the agent, and `--approve all` is Cursio's own word for every agent.
    let thread = ["/Users/me/cursio", "acp", "--name", "Claude Code", "--", "npx", "-y", "@agentclientprotocol/claude-agent-acp"];
    assert_eq!(level(&thread), Some(Level::Edits), "a Thread that was told no mode begins in auto (build224)");
    let full = ["/Users/me/cursio", "acp", "--approve", "all", "--", "omp", "--mode", "rpc"];
    assert_eq!(level(&full), Some(Level::Full));
    // No agent of a card in the words: it cannot be read.
    assert_eq!(level(&["zsh"]), None);
    assert_eq!(level(&["aider", "--yes-always"]), None);
    assert_eq!(level(&[]), None);
}

/// b882: which agent the words name, so that two panes can be told to hold the same agent or not.
#[test]
fn the_agent_that_the_words_of_a_start_name_is_the_first_of_a_card_and_none_where_they_name_none() {
    let agent = |line: &str| agent_of(&words(line));
    assert_eq!(agent("claude --model opus"), Some(VendorId::Claude));
    assert_eq!(agent("node /usr/local/bin/codex --model gpt-5"), Some(VendorId::Codex), "a script of the agent that a runtime runs is the agent's");
    assert_eq!(agent("cursor-agent --force"), Some(VendorId::Cursor));
    assert_eq!(agent("zsh"), None);
    assert_eq!(agent("aider --yes-always"), None);
    assert_eq!(agent(""), None);
}

const MANAGER: &str = "the Manager (pane 7)";

fn refused(asked_line: &str, manager: Option<&[&str]>) -> Result<(), String> {
    let argv: Option<Vec<String>> = manager.map(|words| words.iter().map(|word| word.to_string()).collect());
    verdict(asked_by(asked_line), MANAGER, argv.as_deref())
}

#[test]
fn a_helper_is_refused_what_its_manager_does_not_have() {
    // Mended to the NEW fact (build224): the Manager at the floor was a plain `claude`; that one begins in `auto` now and is `Edits`, so the Safe Manager is the
    // one that was started in `plan`.
    let safe: &[&str] = &["claude", "--permission-mode", "plan"];
    let edits: &[&str] = &["codex", "--full-auto"];
    let full: &[&str] = &["claude", "--dangerously-skip-permissions"];
    let full_line = FULL_CLAUDE;
    let edits_line = "codex --full-auto";
    let refusal = |what: &str| format!("refused: a worker does not get more power than its Manager: it asked {what} and {MANAGER} has less; ask the user to start it");

    // A Safe Manager is refused a Full helper, and an Edits one.
    assert_eq!(refused(full_line, Some(safe)), Err(refusal("for full access")));
    assert_eq!(refused(edits_line, Some(safe)), Err(refusal("to change files without asking")));
    // An Edits Manager may start an Edits helper, and is refused a Full one.
    assert_eq!(refused(edits_line, Some(edits)), Ok(()));
    assert_eq!(refused(full_line, Some(edits)), Err(refusal("for full access")));
    // A Full Manager may start a Full helper.
    assert_eq!(refused(full_line, Some(full)), Ok(()));
    assert_eq!(refused(edits_line, Some(full)), Ok(()));
    // A pi is Full by what it is.
    assert_eq!(refused(full_line, Some(&["pi"])), Ok(()));
    // A helper that asks for nothing is never refused, whatever the Manager is.
    for line in ["claude --permission-mode plan", "codex", "pi", "omp --mode rpc", "ls", ""] {
        assert_eq!(refused(line, Some(safe)), Ok(()), "{line}");
    }
    // Mended to the NEW fact (build224): a plain `claude` was in that list. It asks to change files now (it begins in `auto`), so a Manager that asks is
    // refused it, and a Manager that began in `auto` itself is not (`server_power_bare_tests.rs` has the words of the way out).
    assert_eq!(refused("claude", Some(safe)), Err(refusal("to change files without asking")));
    assert_eq!(refused("claude", Some(&["claude"])), Ok(()));
    // Cursio's own word is Full for any agent.
    assert_eq!(refused("cursio acp --approve all -- gemini --experimental-acp", Some(safe)), Err(refusal("for full access")));
    assert_eq!(refused("cursio acp --approve all -- gemini --experimental-acp", Some(full)), Ok(()));
    // A Thread Manager that runs with `--approve all` is Full.
    let full_thread: &[&str] = &["cursio", "acp", "--approve", "all", "--", "npx", "@agentclientprotocol/claude-agent-acp"];
    assert_eq!(refused(full_line, Some(full_thread)), Ok(()));
}

#[test]
fn unknown_on_either_side_is_not_refused_and_a_manager_that_cannot_be_read_is_safe() {
    // The helper's side: an agent of a card that says nothing, or none, asks for nothing that is known.
    // Mended to the NEW fact (b191): `cursor-agent --force` was in this list, for a card that said nothing; it is a word of Cursor Agent's own
    // help now (Full), so it is refused below. `omp --dangerously-skip-permissions` and `opencode --yolo` stay: flags that their cards do not
    // name. Grok and dsh are the cards that still say nothing.
    // Mended to the NEW fact (build224): the Manager at the floor in these two loops was a plain `claude`, which begins in `auto` now and is `Edits`; the
    // Manager that is held to Safe is the one that was started in `plan`.
    let safe: &[&str] = &["claude", "--permission-mode", "plan"];
    // Mended to the NEW fact (pack_grok_real_look_card_m): `grok --yolo` was in this list, for a card that said nothing; it is the page's word for Full now and is refused below.
    // Mended to the NEW fact (Grok's CLI reference lists `--dangerously-skip-permissions` among the Claude Code flag names that it accepts as aliases): `grok --dangerously-skip-permissions` was in this list too and is refused below.
    for line in ["omp --dangerously-skip-permissions", "aider --yes-always", "opencode --yolo", "dsh --dangerously-skip-permissions"] {
        assert_eq!(refused(line, Some(safe)), Ok(()), "{line}");
    }
    for (line, what) in [("cursor-agent --force", "for full access"), ("omp --auto-approve", "for full access"), ("opencode --auto", "for full access"), ("omp --plan-yolo", "to change files without asking"), ("grok --yolo", "for full access"), ("grok --dangerously-skip-permissions", "for full access"), ("grok --permission-mode acceptEdits", "to change files without asking")] {
        let said = format!("refused: a worker does not get more power than its Manager: it asked {what} and {MANAGER} has less; ask the user to start it");
        assert_eq!(refused(line, Some(safe)), Err(said), "{line}");
    }
    // The Manager's side: an agent whose card says nothing is not known to have less, so it is not refused anything.
    // Mended to the NEW fact (b191): omp, Cursor Agent and OpenCode were in this list, and a plain start of them is not unknown any more but
    // Safe, like Claude's, so a Full helper is refused them; started with the words that raise them they have the level of those words.
    // Mended to the NEW fact (pack_grok_real_look_card_m): a plain `grok` is read Safe now, like omp's, so it moved to the loop below, and a Grok started with `--always-approve` is in the third; only dsh says nothing.
    {
        let manager = &["dsh"][..];
        assert_eq!(refused(FULL_CLAUDE, Some(manager)), Ok(()), "{manager:?}");
        assert_eq!(refused("codex --full-auto", Some(manager)), Ok(()), "{manager:?}");
    }
    for manager in [&["omp"][..], &["cursor-agent"], &["opencode"], &["grok"]] {
        assert!(refused(FULL_CLAUDE, Some(manager)).is_err(), "{manager:?}");
        assert!(refused("codex --full-auto", Some(manager)).is_err(), "{manager:?}");
    }
    for manager in [&["omp", "--auto-approve"][..], &["cursor-agent", "--force"], &["opencode", "--auto"], &["grok", "--always-approve"]] {
        assert_eq!(refused(FULL_CLAUDE, Some(manager)), Ok(()), "{manager:?}");
    }
    // A Manager whose words cannot be read, or name no agent of a card, counts as Safe.
    assert!(refused(FULL_CLAUDE, None).is_err());
    assert!(refused(FULL_CLAUDE, Some(&["zsh"])).is_err());
    assert!(refused(FULL_CLAUDE, Some(&[])).is_err());
    assert!(refused("codex --full-auto", Some(&["aider"])).is_err());
    assert_eq!(refused("codex", None), Ok(()));
}

#[test]
fn the_words_of_a_refusal_name_the_manager_and_start_with_the_word_that_the_command_line_turns_into_exit_5() {
    let said = refused(FULL_CLAUDE, Some(&["claude"])).unwrap_err();
    assert!(said.starts_with("refused: "), "{said}");
    assert_eq!(
        said,
        "refused: a worker does not get more power than its Manager: it asked for full access and the Manager (pane 7) has less; ask the user to start it"
    );
    // Plain words: no flag, no key of a file, no code.
    for word in ["--", "dangerously", "approve", "floor", "Level"] {
        assert!(!said.contains(word), "{word} in {said}");
    }
}

#[cfg(unix)]
#[test]
fn a_hostile_line_is_read_within_bounds_and_never_panics() {
    // Quotes that never close, a million separators, escapes at the end, deep nesting of shells, a line of one long word. Each wrapper
    // quotes the line inside it again, so the text grows as it nests: ten levels (about 90 KB) are enough to pass the depth that is read.
    // Mended to the NEW fact (b2681): the depth that is read is eight wrappers and not four, so the line that passes it is wrapped ten deep and not six.
    let wrap = |levels: usize| (0..levels).fold(FULL_CLAUDE.to_string(), |inner, _| format!("sh -c '{}'", inner.replace('\'', "'\\''")));
    let nested = wrap(10);
    for line in [
        "claude --dangerously-skip-permissions 'never closed".to_string(),
        "claude \"--dangerously-skip-permissions".to_string(),
        "claude --dangerously-skip-permissions \\".to_string(),
        ";".repeat(1_000_000),
        "&|();`".repeat(100_000),
        "a".repeat(5_000_000),
        format!("{} claude --dangerously-skip-permissions", "x ".repeat(100_000)),
        nested.clone(),
        "sh -c ".repeat(10_000),
        "eval ".repeat(10_000),
        "\0\u{202e}\u{1f600}claude\0 --dangerously-skip-permissions".to_string(),
    ] {
        let _ = asked_by(&line);
    }
    // Where the line is cut, the part that is read is read: a flag after the cut is not seen, and a cut line that names an agent asks for full access for it (`power_cut_tests.rs`).
    // Mended to the NEW fact (b2681): a line is read to 256 KiB and not 64 KiB, so the padding that hides the start is longer than 70,000 spaces (`power_bounds_tests.rs`
    // says that one of 100,000 is read to the start).
    // MENDED to the new fact (the cut line): this was `Unknown`, for a start that is not seen asked for nothing that is known; the line names an agent, so it asks for full access now.
    assert_eq!(asks(&format!("{}claude --dangerously-skip-permissions", " ".repeat(300_000))), Level::Full);
    // Nesting beyond the depth that is read stops there, and the line is not a way to make the server spend time.
    assert_eq!(asked_by(&wrap(8)), Level::Full, "eight wrappers are read");
    // MENDED to the new fact (the cut line): this was `assert_ne!(.., Full)`, for a start that is wrapped ten deep was not read; it is the cut that asks for full access now.
    assert_eq!(asked_by(&nested), Level::Full, "a start that is wrapped ten deep is not read to the end, and a cut line that names an agent asks for full access");
}

/// A Return typed into a shell (`\r`) ends a line as a new line does: the terminal makes the one of the other. The reader took an `\r` for a blank, so a comment that a Return ended went on
/// to the end of the line that it did not know of and hid the agent after it, a `cursio acp` before the agent took it for a word of its own, and a backslash before the Return left an
/// `\r` in the word that it joined, so that the flag that came after was not a flag. A line that has a new line in the place of the Return is read as it ever was.
#[test]
fn a_return_ends_a_line_as_a_new_line_does_so_what_stands_after_it_is_read() {
    for before in ["echo hi # a comment", "cursio acp --name x", "cd work", "echo hi"] {
        for end in ["\n", "\r", "\r\n"] {
            let line = format!("{before}{end}claude --dangerously-skip-permissions\r");
            assert_eq!(asks(&line), Level::Full, "{line:?}");
            assert_eq!(level_by(&line), Level::Full, "{line:?}");
        }
    }
    // A backslash before the Return goes on with the line, as it does before a new line: the flag on the next line is the start's own.
    for end in ["\n", "\r", "\r\n"] {
        let line = format!("claude \\{end}--dangerously-skip-permissions");
        assert_eq!(asks(&line), Level::Full, "{line:?}");
        assert_eq!(level_by(&line), Level::Full, "{line:?}");
    }
    // A line that asks for nothing asks for nothing with any line end, and a flag on a line of its own is no flag of the start before it.
    for end in ["\n", "\r", "\r\n"] {
        assert_eq!(asks(&format!("echo hi # a comment{end}cargo test\r")), Level::Unknown, "{end:?}");
        assert_ne!(asks(&format!("claude{end}--dangerously-skip-permissions")), Level::Full, "{end:?}: the flag stands on a line of its own");
    }
}
