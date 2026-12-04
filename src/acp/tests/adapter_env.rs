//! What the program of a Claude Code adapter is started with, by NAME (build154, B4; mended to a new fact by fix215, 2026-11-06, and once more by fix325, 2026-11-10). Tern gives its Claude row a
//! `CLAUDE_CODE_EXECUTABLE`, so that its Thread runs the `claude` that is on the Mac. The question here is what Cursio hands the same adapter, and the answer is
//! pinned: the environment it came with, less the names of an outer session (b856) and the key of this pane, and ONE name added by Cursio's own choice since
//! fix215 (his order A549 (3): a Thread and the agent's own screen run the same program, so that a session one wrote is resumed by the other):
//! `CLAUDE_CODE_EXECUTABLE`, the person's own `claude`, where they set none and one is found as `agent start` finds it and is a program that the adapter can
//! start with no shell (fix325: not the `claude.cmd` that an npm install leaves on Windows, which Node refuses, `spawn EINVAL`; there the adapter's own `claude`
//! runs, as where none is found). It was the person's alone before: where
//! they set none, the adapter (`@agentclientprotocol/claude-agent-acp` 0.99.0, `acp-agent.js`: `claudeCliPath`, and the `query` option `pathToClaudeCodeExecutable`)
//! runs the native `claude` that its own SDK carries, which is not the one the person starts in a terminal, and that is still what runs where no `claude` is
//! found. Where the person set the name, theirs is left as it is, and the adapter hands its whole environment on to that program (`env: { ...process.env, ... }`),
//! so what the person set to steer Claude Code reaches it too.
//!
//! A test names variables and never prints a value (the one value that is read is the path of the stand-in `claude` that a test of fix215 made itself), and none
//! changes the environment of the process that runs it: the test starts itself again as a program of its own with the names in the environment it gives that
//! one, and the second run looks at what the program it starts sees (as `acp::cli::tests` does for b856). A stand-in program prints its own names, never a
//! real adapter.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use std::collections::BTreeSet;
#[cfg(unix)]
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Stdio;
#[cfg(unix)]
use std::sync::Arc;
#[cfg(unix)]
use std::time::Instant;

#[cfg(unix)]
const CHILD: &str = "CURSIO_ADAPTER_ENV_TEST_CHILD";
#[cfg(unix)]
const THIS: &str = "acp::tests::adapter_env::the_program_of_a_claude_adapter_gets_the_environment_it_came_with_less_a_sessions_names_and_nothing_of_cursios_choosing";

/// What the adapter reads to decide WHICH Claude Code runs and how it thinks, routes and loads its tools (`acp-agent.js` 0.99.0: 676 and 9017, 8864, 8866, 2002 to 2018).
/// Each is the person's, and each must reach the adapter as they set it (since fix215 Cursio also gives `CLAUDE_CODE_EXECUTABLE` a value where they set none
/// and their own `claude` is found, and since b5366 `ENABLE_TOOL_SEARCH` the value `true` where they set none: the tests below and `claude_launch_env` say when).
/// MENDED to the new fact: the tool search switch is set here like the other five, so that what this test pins stays what it said, that Cursio adds nothing to what the person set.
#[cfg(unix)]
const READ_BY_THE_ADAPTER: [&str; 6] =
    ["CLAUDE_CODE_EXECUTABLE", "MAX_THINKING_TOKENS", "CLAUDE_CODE_THINKING_DISPLAY", "CLAUDE_MODEL_CONFIG", "ANTHROPIC_BASE_URL", "ENABLE_TOOL_SEARCH"];

/// What a shell makes up for itself and prints: not a name that Cursio gave.
#[cfg(unix)]
const SHELL_OWN: [&str; 4] = ["PWD", "OLDPWD", "SHLVL", "_"];

/// The names that are taken out on the way: the key of this pane, and what a Claude Code session leaves in the environment of what it starts.
#[cfg(unix)]
fn taken_out() -> BTreeSet<&'static str> {
    let mut names: BTreeSet<&'static str> = crate::vendors::VendorId::Claude.spec().outer_session_env.iter().copied().collect();
    names.insert(crate::chat::PANE_VARIABLE);
    names
}

#[cfg(unix)]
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
        // Every one of the six is set here, `CLAUDE_CODE_EXECUTABLE` and `ENABLE_TOOL_SEARCH` too. Cursio gives a value by its own choice to those two only, and only where the person set none
        // (`CLAUDE_CODE_EXECUTABLE` since fix215, 2026-11-06, and only where their `claude` is found: the test below says so; `ENABLE_TOOL_SEARCH` since b5366): here it has nothing to give, so nothing is added.
        assert!(
            added.is_empty(),
            "Cursio put {added:?} in the environment of the adapter's program: it adds `CLAUDE_CODE_EXECUTABLE` (fix215) and `ENABLE_TOOL_SEARCH` (b5366) only where the person set none, and a name that picks the `claude` it runs or how it thinks is a decision, and this test says it was made"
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

#[cfg(unix)]
const OWN_CHILD: &str = "CURSIO_ADAPTER_OWN_CLAUDE_TEST_FOLDER";
#[cfg(unix)]
const OWN_THIS: &str = "acp::tests::adapter_env::a_claude_adapter_is_started_with_the_persons_own_claude_where_one_is_found_and_they_set_none";

/// What `CLAUDE_CODE_EXECUTABLE` is in the environment of the program that `line` starts, as that program says it: `executable=VALUE`, or `executable=unset`
/// where the name is not there at all (an empty value is a value). The program is `sh`, which prints it and ends; `line` is the words after it that make it
/// the adapter of one agent or of another for the card (`vendors::acp_vendor`) and for nothing else. `own` is what the person set in their environment.
#[cfg(unix)]
fn executable_the_adapter_sees(line: &[&str], own: &dyn Fn(&str) -> bool) -> String {
    let script = r#"printf 'executable=%s\n' "${CLAUDE_CODE_EXECUTABLE-unset}""#;
    let command: Vec<String> = ["sh", "-c", script].into_iter().chain(line.iter().copied()).map(str::to_string).collect();
    let cwd = std::env::temp_dir();
    let accounts = crate::testkit::scratch::fresh("adapter-own-claude-accounts");
    let start = cli::Start { command: &command, cwd: &cwd, omp_rpc: false, accounts: &accounts, own, direct: false };
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let agent = cli::start_agent_logged(&start, &tx, &backlog, None).unwrap();
    let own_program = agent.own_program;
    let mut said: Vec<String> = Vec::new();
    while let Ok(ev) = rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))) {
        match ev {
            Ev::Noise(text) => said.push(text),
            Ev::Gone(_) => break,
            _ => {}
        }
    }
    drop(agent);
    assert_eq!(said.len(), 1, "the stand-in says one line: {said:?}");
    let said = said.remove(0);
    // The engine is told what was done (`Engine::delivers_by_argv`): the agent says it was given a program exactly where the program saw one.
    assert_eq!(own_program, said != "executable=unset", "{said}");
    said
}

/// fix215 (2026-11-06): where the person set no `CLAUDE_CODE_EXECUTABLE` and their own `claude` is found as `agent start` finds it, the adapter of Claude Code
/// is started with that program, so that a Thread and the agent's own screen run the same one (his order A549 (3)); in every other case it is as it was.
/// The lookup is the real one (`agents::search_dirs`): the test starts itself again with a PATH of its own that holds a stand-in `claude`, and `CURSIO_PATH_ONLY`
/// so that no `claude` that the Mac under it has is on the way. The stand-in is never run.
#[cfg(unix)]
#[test]
fn a_claude_adapter_is_started_with_the_persons_own_claude_where_one_is_found_and_they_set_none() {
    if let Some(folder) = std::env::var_os(OWN_CHILD).map(PathBuf::from) {
        let found = folder.join("claude");
        let none_set = |_: &str| false;
        // The package that the line of a Thread names (`npx -y @agentclientprotocol/claude-agent-acp@0.99.0`) makes it the adapter of Claude Code.
        let the_adapter = ["@agentclientprotocol/claude-agent-acp@0.99.0"];
        assert_eq!(
            executable_the_adapter_sees(&the_adapter, &none_set),
            format!("executable={}", found.display()),
            "the person set none and their `claude` is on the lookup's path: the adapter is told to run it"
        );
        // What the person set is theirs and reaches the adapter as it is (the test above says so for the names): nothing is put in its place.
        let set = |name: &str| name == "CLAUDE_CODE_EXECUTABLE";
        assert_eq!(executable_the_adapter_sees(&the_adapter, &set), "executable=unset", "the person set one: Cursio puts none beside it or over it");
        // Another agent's adapter has no use for it, however its line is worded.
        assert_eq!(executable_the_adapter_sees(&["gemini"], &none_set), "executable=unset", "an adapter of another agent is never given it");
        // No `claude` found: the adapter runs the one that its own SDK carries, as it did.
        std::fs::remove_file(&found).unwrap();
        assert_eq!(executable_the_adapter_sees(&the_adapter, &none_set), "executable=unset", "no `claude` is found: nothing is added");
        return;
    }
    let folder = crate::testkit::scratch::fresh("adapter-own-claude");
    crate::testkit::stage::executable(&folder.join("claude"), "#!/bin/sh\nexit 0\n");
    let path = std::env::join_paths([folder.as_path(), Path::new("/usr/bin"), Path::new("/bin")]).unwrap();
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command
        .args(["--test-threads", "1", "--exact", OWN_THIS])
        .env(OWN_CHILD, &folder)
        .env("PATH", path)
        .env("CURSIO_PATH_ONLY", "1")
        .env_remove("CLAUDE_CODE_EXECUTABLE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
    let out = child.wait_with_output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && said.contains("1 passed; 0 failed"), "the second run:\n{said}");
}

/// fix325 (2026-11-10): where the `claude` that is found is a script that runs Claude Code and not the program itself, the adapter is told none. An npm install
/// on Windows leaves `claude.cmd`; the adapter starts what it is given with no shell, and Node refuses a `.cmd` or a `.bat` that way (`spawn EINVAL`), so the first
/// real Claude Code on a Windows machine never began a Thread (`no session: Internal error (spawn EINVAL)`), where the `claude.exe` of the installer of Claude Code
/// is fine. With nothing given the adapter runs the `claude` that its own SDK carries, as it did before fix215.
/// The endings are the pure part, the same on every machine; the decision is the one `own_program_env` makes, with what finds a program handed in as what a Windows
/// finds for `claude` in an npm folder, because a Unix looks for the bare name only and can never meet `claude.cmd` by looking. No program is started, so this
/// runs on every machine (the rest of this file starts `sh`).
#[test]
fn a_script_shim_that_is_found_for_claude_is_not_handed_to_its_adapter_as_the_program_to_run() {
    let starts_itself = |name: &str| crate::acp::cli::spawns_without_shell(std::path::Path::new(name));
    for script in ["claude.cmd", "CLAUDE.CMD", "claude.Cmd", "claude.bat", "claude.ps1"] {
        assert!(!starts_itself(script), "{script}: Node refuses to start a script with no shell, and the adapter starts what it is given so");
    }
    for program in ["claude", "claude.exe", "claude.EXE", "claude.com"] {
        assert!(starts_itself(program), "{program}: a program that Node starts itself is handed over as it always was");
    }
    // The decision: the line of the card as a Thread starts it, the person set none, and the lookup finds `claude` in an npm folder under each of the names.
    let line: Vec<String> =
        crate::vendors::VendorId::Claude.spec().default_acp_command.expect("Claude Code has a line for a Thread").split_whitespace().map(str::to_string).collect();
    let npm = std::env::temp_dir().join("npm");
    let told = |found: &str| crate::acp::cli::own_program_env_with(&line, false, &|_: &str| false, |binary| (binary == "claude").then(|| npm.join(found)));
    for script in ["claude.cmd", "CLAUDE.CMD", "claude.bat", "claude.ps1"] {
        assert_eq!(told(script), None, "{script} is what is found for `claude`: nothing is given, and the adapter runs the one it carries");
    }
    for program in ["claude", "claude.exe", "claude.EXE", "claude.com"] {
        assert_eq!(told(program), Some(("CLAUDE_CODE_EXECUTABLE", npm.join(program))), "{program} is a program: it is given");
    }
}

/// The decision alone (`cli::own_program_env`), with no program started: for the lines that name the adapter of Claude Code, and for the own line of every other
/// card, so that a card that is added or reworded cannot take the person's `claude` in by a word of its line.
#[cfg(unix)]
#[test]
fn only_a_claude_code_adapter_is_told_the_program_and_only_where_the_person_set_none_and_one_is_found() {
    let folder = crate::testkit::scratch::fresh("adapter-own-claude-decision");
    let claude = crate::testkit::stage::executable(&folder.join("claude"), "#!/bin/sh\nexit 0\n");
    let words = |line: &str| -> Vec<String> { line.split_whitespace().map(str::to_string).collect() };
    let none_set = |_: &str| false;
    let told = |line: &str, own: &dyn Fn(&str) -> bool, places: &[PathBuf]| cli::own_program_env(&words(line), false, own, places);
    let line = crate::vendors::VendorId::Claude.spec().default_acp_command.expect("Claude Code has a line for a Thread");
    let want = Some(("CLAUDE_CODE_EXECUTABLE", claude));
    // The line of the card, as a Thread starts it, and the other ways to name the same adapter: the older package, the program on the PATH, a path to it.
    for line in [line, "npx -y @zed-industries/claude-code-acp", "claude-agent-acp", "/opt/homebrew/bin/claude-agent-acp"] {
        assert_eq!(told(line, &none_set, std::slice::from_ref(&folder)), want, "{line}");
    }
    // The person set it (the name is in their environment: what it holds, an empty value too, is theirs): none is put beside it.
    assert_eq!(told(line, &|name| name == "CLAUDE_CODE_EXECUTABLE", std::slice::from_ref(&folder)), None);
    // No `claude` in the places that are looked in, or none that can be run: nothing is added.
    assert_eq!(told(line, &none_set, &[]), None);
    let not_a_program = crate::testkit::scratch::fresh("adapter-own-claude-not-a-program");
    crate::testkit::stage::with_mode(&not_a_program.join("claude"), "#!/bin/sh\nexit 0\n", 0o644);
    assert_eq!(told(line, &none_set, &[not_a_program]), None, "a file that cannot be run is not the program");
    // Every other card's own line, with a `claude` there to be found: none of them is told it.
    for vendor in crate::vendors::all().iter().filter(|vendor| **vendor != crate::vendors::VendorId::Claude) {
        let spec = vendor.spec();
        let own_line = spec.default_acp_command.unwrap_or(spec.tui_binary);
        assert_eq!(told(own_line, &none_set, std::slice::from_ref(&folder)), None, "{}: {own_line}", spec.key);
    }
}
