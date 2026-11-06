//! What the program of a Claude Code adapter is started with, by NAME (build154, B4). Tern gives its Claude row a `CLAUDE_CODE_EXECUTABLE`, so that its
//! Thread runs the `claude` that is on the Mac. The question here is what Cursio hands the same adapter, and the answer is pinned: the environment it came
//! with, less the names of an outer session (b856) and the key of this pane, and nothing added by Cursio's own choice. So `CLAUDE_CODE_EXECUTABLE` is the
//! person's alone: where they set none, the adapter (`@agentclientprotocol/claude-agent-acp` 0.99.0, `acp-agent.js`: `claudeCliPath`, and the `query`
//! option `pathToClaudeCodeExecutable`) runs the native `claude` that its own SDK carries, which is not the one the person starts in a terminal, and it
//! hands its whole environment on to that program (`env: { ...process.env, ... }`), so what the person set to steer Claude Code reaches it too.
//!
//! A test names variables and never prints a value, and none changes the environment of the process that runs it: the test starts itself again as a
//! program of its own with the names in the environment it gives that one, and the second run looks at what the program it starts sees (as
//! `acp::cli::tests` does for b856). A stand-in program prints its own names, never a real adapter.

use super::*;
use std::collections::BTreeSet;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Instant;

const CHILD: &str = "CURSIO_ADAPTER_ENV_TEST_CHILD";
const THIS: &str = "acp::tests::adapter_env::the_program_of_a_claude_adapter_gets_the_environment_it_came_with_less_a_sessions_names_and_nothing_of_cursios_choosing";

/// What the adapter reads to decide WHICH Claude Code runs and how it thinks and routes (`acp-agent.js` 0.99.0: 676 and 9017, 8864, 8866, 2002 to 2018).
/// Each is the person's, and each must reach the adapter as they set it.
const READ_BY_THE_ADAPTER: [&str; 5] =
    ["CLAUDE_CODE_EXECUTABLE", "MAX_THINKING_TOKENS", "CLAUDE_CODE_THINKING_DISPLAY", "CLAUDE_MODEL_CONFIG", "ANTHROPIC_BASE_URL"];

/// What a shell makes up for itself and prints: not a name that Cursio gave.
const SHELL_OWN: [&str; 4] = ["PWD", "OLDPWD", "SHLVL", "_"];

/// The names that are taken out on the way: the key of this pane, and what a Claude Code session leaves in the environment of what it starts.
fn taken_out() -> BTreeSet<&'static str> {
    let mut names: BTreeSet<&'static str> = crate::vendors::VendorId::Claude.spec().outer_session_env.iter().copied().collect();
    names.insert(crate::chat::PANE_VARIABLE);
    names
}

#[test]
fn the_program_of_a_claude_adapter_gets_the_environment_it_came_with_less_a_sessions_names_and_nothing_of_cursios_choosing() {
    if std::env::var_os(CHILD).is_some() {
        let mine: BTreeSet<String> = std::env::vars_os().filter_map(|(name, _)| name.into_string().ok()).collect();
        for name in READ_BY_THE_ADAPTER.iter().chain(taken_out().iter()) {
            assert!(mine.contains(*name), "the test was not given {name}: what follows would prove nothing");
        }
        // A line that has `claude` in it is a Claude Code adapter for the account that Cursio looks at (`accounts::product_for_command`); there is no
        // profile in the folder of the accounts, so none is put, and no Thread has asked for tools, so no `CURSIO_TOOLS` is.
        let command = vec!["sh".to_string(), "-c".to_string(), "env | cut -d= -f1".to_string(), "claude".to_string()];
        let cwd = std::env::temp_dir();
        let accounts = crate::testkit::scratch::fresh("adapter-env-accounts");
        let own = |name: &str| std::env::var_os(name).is_some();
        let start = cli::Start { command: &command, cwd: &cwd, omp_rpc: false, accounts: &accounts, own: &own, direct: false };
        let (tx, rx) = mpsc::channel::<Ev>();
        let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
        let agent = cli::start_agent_logged(&start, &tx, &backlog, None).unwrap();
        let mut theirs: BTreeSet<String> = BTreeSet::new();
        while let Ok(ev) = rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))) {
            match ev {
                Ev::Noise(name) => {
                    theirs.insert(name);
                }
                Ev::Gone(_) => break,
                _ => {}
            }
        }
        drop(agent);
        // Not Cursio's doing, whichever way it goes: what a shell makes up, and the `DYLD_` names that macOS takes away from a program of the system's
        // (`sh` is one) whoever starts it, as cargo gives them to every test.
        let kept = |name: &&String| !SHELL_OWN.contains(&name.as_str()) && !name.starts_with("DYLD_");
        let theirs: BTreeSet<&String> = theirs.iter().filter(kept).collect();
        let mine: BTreeSet<&String> = mine.iter().filter(kept).collect();
        let added: Vec<&&String> = theirs.difference(&mine).collect();
        assert!(
            added.is_empty(),
            "Cursio put {added:?} in the environment of the adapter's program: a name that picks the `claude` it runs or how it thinks is a decision, and this test says it was made"
        );
        let gone: BTreeSet<&str> = mine.difference(&theirs).map(|name| name.as_str()).collect();
        assert_eq!(gone, taken_out(), "what the adapter's program lost on the way is the key of the pane and the names of an outer session, and no other");
        for name in READ_BY_THE_ADAPTER {
            assert!(theirs.iter().any(|seen| seen.as_str() == name), "the adapter's program lost {name}, which the person set and the adapter reads");
        }
        return;
    }
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command.args(["--test-threads", "1", "--exact", THIS]).env(CHILD, "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for name in READ_BY_THE_ADAPTER.iter().chain(taken_out().iter()) {
        command.env(name, "a-value-of-the-test");
    }
    let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
    let out = child.wait_with_output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && said.contains("1 passed; 0 failed"), "the second run:\n{said}");
}
