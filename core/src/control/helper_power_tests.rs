//! The power of a helper against its Manager's, as the COMMAND LINE looks at it (build30_helper_power_down, the owner's `orch_power` A of
//! 2026-10-24: a helper never starts with more power than its Manager). The server takes the same look at every start it is given
//! (`server_power_tests.rs`); the command line takes it where the server cannot: a start on another computer (`--machine`, whose server is sent
//! no parent) and `worktree new --agent` (which makes the folder before the agent starts, `worktree/power_tests.rs`).
//!
//! The panes are made up (`pane_info_for_test`) and what each Manager was started with is given by a function, so no process is read and no
//! server is asked. What the command line cannot ask is whether a pane was started as an agent (`started_as_agent` is the server's): a pane
//! is an agent here when an agent said something in it, its foreground program is a known agent, or its words are found. The `cursio` that
//! runs the command is none of those: it is a person's own command in a plain shell. It is the server's own question, `server::is_agent_pane`,
//! asked with fewer facts (b192); where the two answer differently for one pane, `agent_pane_*` in `server_power_tests.rs` says so.

use super::*;
use crate::wire::pane_info_for_test;

fn pane(id: u32, process: &str) -> PaneInfo {
    PaneInfo { process: process.into(), ..pane_info_for_test(id) }
}

const MANAGER: u32 = 7;
const SHELL: u32 = 8;

/// The panes of a local server: an agent's (started with `words`, when they can be read) and a person's plain shell.
fn verdict(asked_line: &str, manager: &PaneInfo, words: Option<&[&str]>, parent: u32) -> Result<(), String> {
    let panes = vec![manager.clone(), pane(SHELL, "zsh")];
    let config = Config::default();
    let asked = power::asked_by_all([asked_line]);
    power_verdict_among(&panes, &config, parent, asked, |info| {
        (info.id == MANAGER).then(|| words.map(|words| words.iter().map(|word| word.to_string()).collect())).flatten()
    })
}

fn refusal(asked: &str, name: &str) -> String {
    format!("refused: a worker does not get more power than its Manager: it asked {asked} and {name} has less; ask the user to start it")
}

const FULL_LINE: &str = "claude --dangerously-skip-permissions";
const EDITS_LINE: &str = "codex --full-auto";

#[test]
fn a_manager_is_read_against_what_its_helper_asks_for() {
    let claude = pane(MANAGER, "claude");
    // Mended to the NEW fact (build224): the Manager that was Safe here was a plain `claude`. That one begins in `auto` now (the adapter 0.101.0) and is `Edits`
    // (`PowerTable::bare`), so the Manager that only asks is the one that was started in `plan`.
    let safe: Option<&[&str]> = Some(&["claude", "--permission-mode", "plan"]);
    let edits: Option<&[&str]> = Some(&["codex", "--full-auto"]);
    let full: Option<&[&str]> = Some(&["claude", "--dangerously-skip-permissions"]);
    // A Safe Manager is refused a Full helper and an Edits one.
    assert_eq!(verdict(FULL_LINE, &claude, safe, MANAGER), Err(refusal("for full access", "pane 7")));
    assert_eq!(verdict(EDITS_LINE, &claude, safe, MANAGER), Err(refusal("to change files without asking", "pane 7")));
    // An Edits Manager may start an Edits helper, and is refused a Full one.
    assert_eq!(verdict(EDITS_LINE, &claude, edits, MANAGER), Ok(()));
    assert_eq!(verdict(FULL_LINE, &claude, edits, MANAGER), Err(refusal("for full access", "pane 7")));
    // A Full Manager may start a Full helper.
    assert_eq!(verdict(FULL_LINE, &claude, full, MANAGER), Ok(()));
    assert_eq!(verdict(EDITS_LINE, &claude, full, MANAGER), Ok(()));
    // Starts that ask for nothing are never refused. (Mended to the NEW fact, build224: a plain `claude` is not one of them, it asks for `Edits`; the one that
    // names `plan` is.)
    for line in ["claude --permission-mode plan", "codex exec 'fix it'", "omp --mode rpc", "ls"] {
        assert_eq!(verdict(line, &claude, safe, MANAGER), Ok(()), "{line}");
    }
    assert_eq!(verdict("claude", &claude, safe, MANAGER), Err(refusal("to change files without asking", "pane 7")));
    // And an Edits Manager is not refused it.
    assert_eq!(verdict("claude", &claude, edits, MANAGER), Ok(()));
}

#[test]
fn the_words_name_the_manager_by_the_name_it_was_given() {
    let named = PaneInfo { name: Some("lead".into()), ..pane(MANAGER, "claude") };
    assert_eq!(verdict(FULL_LINE, &named, Some(&["claude"]), MANAGER), Err(refusal("for full access", "lead")));
}

#[test]
fn unknown_is_not_refused_and_a_manager_that_cannot_be_read_is_safe() {
    // A Manager whose card says nothing is not known to have less, and a helper whose card says nothing asks for nothing that is known.
    // Mended to the NEW fact (b191): omp, Cursor Agent and OpenCode were in this list, for cards that said nothing. Their cards have words now,
    // so a plain start of them is Safe and a Full helper is refused them; one started with a word that raises is Full. (Claude's plain start was Safe like
    // theirs when this was written; it is `Edits` since build224, and these three are unchanged.)
    // Mended to the NEW fact again (pack_grok_real_look_card_m): Grok was in the first list, for a card that said nothing of its start words. Its card has them now (the real
    // help of 1.0.89: `--always-approve` raises to Full, a plain start is Safe), so Grok moved to the two lists below and dsh alone is still unknown.
    {
        let manager = &["dsh"][..];
        let info = pane(MANAGER, manager[0]);
        assert_eq!(verdict(FULL_LINE, &info, Some(manager), MANAGER), Ok(()), "{manager:?}");
    }
    for manager in [&["omp"][..], &["cursor-agent"], &["opencode"], &["grok"]] {
        let info = pane(MANAGER, manager[0]);
        assert_eq!(verdict(FULL_LINE, &info, Some(manager), MANAGER), Err(refusal("for full access", "pane 7")), "{manager:?}");
    }
    for manager in [&["omp", "--auto-approve"][..], &["cursor-agent", "--force"], &["opencode", "--auto"], &["grok", "--always-approve"]] {
        let info = pane(MANAGER, manager[0]);
        assert_eq!(verdict(FULL_LINE, &info, Some(manager), MANAGER), Ok(()), "{manager:?}");
    }
    let claude = pane(MANAGER, "claude");
    assert_eq!(verdict("omp --dangerously-skip-permissions", &claude, Some(&["claude"]), MANAGER), Ok(()));
    // An agent pane (its foreground program is a known agent) whose words cannot be read counts as Safe.
    assert_eq!(verdict(FULL_LINE, &claude, None, MANAGER), Err(refusal("for full access", "pane 7")));
    // So does one that an agent has reported from, whatever its foreground is.
    let said = crate::wire::PaneStatus {
        state: AgentState::Working,
        message: None,
        serial: 1,
        task: None,
        activity: None,
        agent: None,
        subagents: Vec::new(),
        session: None,
        doing: None,
    };
    let reported = PaneInfo { status: Some(said), ..pane(MANAGER, "node") };
    assert_eq!(verdict(FULL_LINE, &reported, None, MANAGER), Err(refusal("for full access", "pane 7")));
    // A pane that the local server does not show is an agent whose words cannot be read, as the server takes it.
    assert_eq!(verdict(FULL_LINE, &claude, Some(&["claude"]), 99), Err(refusal("for full access", "pane 99")));
}

#[test]
fn a_persons_plain_shell_is_never_capped_not_even_by_the_cursio_that_runs_the_command() {
    let claude = pane(MANAGER, "claude");
    // The plain shell where a person typed the command.
    assert_eq!(verdict(FULL_LINE, &claude, Some(&["claude"]), SHELL), Ok(()));
    // The pane whose foreground is `cursio` itself, which is what a plain shell shows while the person's own `cursio agent start` runs: no agent
    // was said in it, `cursio` is no agent's program, and the reader that leaves this command out found nothing.
    let at_the_command = pane(SHELL, "cursio");
    let panes = vec![at_the_command];
    let asked = power::asked_by_all([FULL_LINE]);
    assert_eq!(power_verdict_among(&panes, &Config::default(), SHELL, asked, |_| None), Ok(()));
}

#[test]
fn a_start_with_no_parent_or_asking_for_nothing_is_never_looked_at() {
    // No parent: a person's start, nobody set `CURSIO_PANE`. Nothing is asked of a server for it.
    assert_eq!(check_helper_power(None, &[FULL_LINE]), Ok(()));
    // Nothing known is asked: the server is not asked either, so this holds with no server to ask. (Mended to the NEW fact, build224: a plain `claude` is not
    // "nothing" any more, it asks for `Edits`; the one that names `plan` is.)
    assert_eq!(check_helper_power(Some(4_000_000_000), &["claude --permission-mode plan", "codex", "omp", "ls"]), Ok(()));
    assert_eq!(check_helper_power(Some(4_000_000_000), &[]), Ok(()));
    // The plain `claude` reads the Manager, which here cannot be seen and counts Safe, and the command that has the line tells the way out in the refusal.
    let said = check_helper_power(Some(4_000_000_000), &["claude", "codex", "omp", "ls"]).unwrap_err();
    assert!(
        said.starts_with("refused: a worker does not get more power than its Manager: it asked to change files without asking and pane 4000000000 has less; "),
        "{said}"
    );
    assert!(said.contains("--permission-mode plan") && said.ends_with(", or ask the user to start it"), "{said}");
}

#[test]
fn a_start_on_this_computer_is_left_to_its_own_server() {
    // `check_machine_power` is for `--machine` alone: without it, the server that gets the start judges it (`Server::check_power`), and
    // judging it here as well would be the same verdict twice, from a reader that has less to go on.
    assert!(machine().is_none());
    assert_eq!(check_machine_power(Some(4_000_000_000), &[FULL_LINE]), Ok(()));
    assert_eq!(check_machine_power(None, &[FULL_LINE]), Ok(()));
}

#[test]
fn a_pane_that_is_not_there_is_refused_a_full_start_whatever_the_local_server_is() {
    // The number is one that no server has (a server counts up from 1), so the answer does not depend on which panes this computer has, or
    // on whether a server runs at all: the Manager cannot be seen, which is an agent that cannot be read, which is Safe.
    let said = check_helper_power(Some(4_000_000_000), &[FULL_LINE]).unwrap_err();
    assert_eq!(said, refusal("for full access", "pane 4000000000"));
    // The refusal is the one that ends the command with the code of a refusal.
    assert!(said.starts_with("refused:"));
}

// ---- what an agent is told, and what the command ends with (b193) -------------------------------------------------------------------
//
// A refused helper is told in three places that an agent reads: the entries of `cursio --help` (this file's `USAGE` and `NOTES`, the skill
// that `cursio skill` prints) and the descriptions of the MCP tools (`mcp/tests/power_words.rs`). `worktree new` has its entry in
// `worktree.rs` (`worktree/power_tests.rs`). Each is pinned by the words that say the facts, so a reworded entry that loses one fails here.

/// One command's entry of the help, from its first line to the line before the next command's, as a single line of single spaces.
fn entry(usage: &str, command: &str) -> String {
    let start = usage.find(&format!("\n       {command}")).unwrap_or_else(|| panic!("the help has no entry for {command}"));
    let rest = &usage[start + 8..];
    let end = rest.find("\n       cursio ").unwrap_or(rest.len());
    rest[..end].split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_help_of_each_command_that_starts_an_agent_says_what_a_helper_with_too_much_power_gets() {
    for command in ["cursio spawn", "cursio tab new", "cursio agent start", "cursio pane split"] {
        let said = entry(USAGE, command);
        for fact in [
            "more power than its Manager has",
            "refused whole",
            "exit 5",
            "a line that begins `refused:` and says what it asked for",
            "the Manager's person can start the wider worker by hand",
        ] {
            assert!(said.contains(fact), "{command} does not say {fact:?}: {said}");
        }
        assert!(said.contains("no pane made") || said.contains("no tab or pane made"), "{command} does not say that nothing is made: {said}");
        assert_eq!(said.matches("more power than its Manager has").count(), 1, "{command} says it once: {said}");
    }
    // What the entries said before stays: `agent start` is refused with 5, and `tab new` still names the key of the person's.
    assert!(entry(USAGE, "cursio agent start").contains("exit 5 when refused"));
    let tab = entry(USAGE, "cursio tab new");
    assert!(tab.contains("agents_may_focus") && tab.contains("--focus"), "{tab}");
    // The commands that start nothing do not say it.
    for command in ["cursio whoami", "cursio read", "cursio send", "cursio close", "cursio agent prompt", "cursio agent list"] {
        assert!(!entry(USAGE, command).contains("more power"), "{command} starts no worker");
    }
    assert!(USAGE.is_ascii() && NOTES.is_ascii());
}

#[test]
fn the_notes_and_the_skill_say_that_five_is_a_refusal_for_power_too_and_what_to_do_with_it() {
    let notes = NOTES.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        // Mended for fix95 p3 (b318): the notes said "the orchestration caps", an old word; the setting is called Workers per agent.
        notes.contains("5 refused (by the cap on agents each, by an idempotence mismatch, or because a worker asked for more power than its Manager has)"),
        "{notes}"
    );
    let skill = SKILL_MARKDOWN.split_whitespace().collect::<Vec<_>>().join(" ");
    for fact in [
        // The rule an agent follows: report it, and do not start it again with other flags.
        "A worker that asks for more power than its Manager (you) has is refused the same way: whole, nothing made, a `refused:` line that says what it asked for.",
        "Do not start it again with other flags: tell the user, who can start the wider worker by hand.",
        // The exit code list of `wait`.
        "or a worker that asks for more power than its Manager has, refused by the server",
        // `worktree new`: where the old refusal exited 2.
        // Mended for fix95 p3 (b318): "the orchestration caps" and "the caps' refusal" became the cap on agents each.
        "A refused start (the cap on agents each, or a worker that asks for more power than its Manager has) exits `5` and makes no worktree (the cap's refusal exited `2` here before); a wrong command exits `2`.",
    ] {
        assert!(skill.contains(fact), "the skill does not say {fact:?}");
    }
}

#[test]
fn a_helper_the_server_refuses_ends_the_command_with_5_and_a_wrong_command_with_2() {
    use crate::os_socket::Stream as UnixStream;
    // The `launch` that `agent start`, `spawn` and `tab new` send their request by, to a server of this process whose Manager is an agent that
    // no process can be read for (it counts as Safe), and the request that `agent start` builds from a Full line.
    let server = crate::server::Server::new_test_server();
    let _manager = server.add_test_pane(3020, None, "claude", None);
    let (client, theirs) = UnixStream::pair().unwrap();
    let serving = server.clone();
    std::thread::spawn(move || serving.serve(theirs));
    let mut line = Line::over(client).unwrap();
    // `--name` is the Manager's own name, so that a start that the cap let through would stop at the name and open nothing: no program may
    // start here, and a real agent least of all.
    let named = ["--name".to_string(), "pane-3020".to_string()];
    let args = Args::read(&named, &["--wait", "--terminal"], &["--name", "--cwd", "--prompt", "--timeout", "--idem", "--model"]).unwrap();
    let before = panes_of(&mut line).unwrap().len();
    let refused = launch(&mut line, agent_start_launch(&args, FULL_LINE, Some(3020), None)).unwrap_err();
    assert!(refused.starts_with("refused: a worker does not get more power than its Manager: it asked for full access and "), "{refused}");
    assert!(refused.ends_with(" has less; ask the user to start it"), "{refused}");
    assert_eq!(exit_of(Err(refused)), EXIT_REFUSED);
    assert_eq!(EXIT_REFUSED, 5);
    assert_eq!(panes_of(&mut line).unwrap().len(), before, "a refused start makes no pane");
    // The caps' refusal and an idempotence refusal are told the same way, and any other fault is not.
    assert_eq!(exit_of(Err("refused: worker orchestration is disabled; set `orchestration.enabled = true` in config.toml or Settings".into())), 5);
    assert_eq!(exit_of(Err("a --layout is not one".into())), 2);
    assert_eq!(exit_of(Err("the worker was refused: by nobody".into())), 2);
    assert_eq!(exit_of(Ok(0)), 0);
    assert_eq!(exit_of(Ok(124)), 124);

    // The real commands, with words that are wrong before any server is asked: 2.
    let say = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    for (command, words) in [
        ("agent", vec![]),
        ("agent", vec!["bogus"]),
        ("agent", vec!["start"]),
        ("spawn", vec!["extra"]),
        ("spawn", vec!["--nonsense"]),
        ("tab", vec![]),
        ("tab", vec!["bogus"]),
        ("tab", vec!["new", "--layout", "diagonal", "--", "sh"]),
    ] {
        assert_eq!(run(command, &say(&words)), Some(2), "cursio {command} {words:?}");
    }
}
