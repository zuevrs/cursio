//! What a program of a pane is called: the words a person typed, read back from the arguments of the process.

use super::{command_words, is_agent_machinery, is_cursio_helper};

fn args(line: &[&str]) -> Vec<String> {
    line.iter().map(|word| (*word).to_string()).collect()
}

fn words(line: &[&str]) -> String {
    command_words(&args(line), "fallback")
}

#[test]
fn a_program_is_called_by_what_was_typed_and_not_by_the_file_that_runs() {
    // An interpreter that runs a script is told with it; a tool that is installed as a script is its own name.
    assert_eq!(words(&["node", "server.js"]), "node server.js");
    assert_eq!(words(&["node", "/Users/me/app/server.js"]), "node server.js");
    assert_eq!(words(&["node", "--inspect", "src/server.js", "--port", "3000"]), "node server.js");
    assert_eq!(words(&["node", "/opt/homebrew/bin/npm", "run", "dev"]), "npm run dev");
    assert_eq!(words(&["node", "./node_modules/.bin/vite"]), "vite");
    assert_eq!(words(&["python3", "manage.py", "runserver", "0.0.0.0:8000"]), "python3 manage.py runserver");
    assert_eq!(words(&["python3", "-m", "http.server", "8000"]), "python3 -m http.server");
    assert_eq!(words(&["java", "-jar", "app.jar"]), "java app.jar");
    assert_eq!(words(&["bun", "run", "dev"]), "bun run dev");
    // Code given on the command line has no name but the interpreter's.
    assert_eq!(words(&["node", "-e", "console.log(1)"]), "node");
}

#[test]
fn what_a_program_was_told_to_do_is_kept_while_it_is_plain_words() {
    assert_eq!(words(&["/Users/me/.cargo/bin/cargo", "build", "--release"]), "cargo build");
    assert_eq!(words(&["cargo", "test", "-p", "cursio"]), "cargo test");
    assert_eq!(words(&["docker", "compose", "up", "-d"]), "docker compose up");
    assert_eq!(words(&["npm", "run", "serve:dev", "--", "--port", "1"]), "npm run serve:dev");
    // A path or a flag ends the words: a test file is not a part of the name.
    assert_eq!(words(&["pytest", "tests/test_a.py", "-x"]), "pytest");
    assert_eq!(words(&["tail", "-f", "log.txt"]), "tail");
    // Three words at most.
    assert_eq!(words(&["make", "build", "test", "install", "all"]), "make build test");
    assert_eq!(words(&["sleep", "600"]), "sleep 600");
}

#[cfg(unix)]
#[test]
fn a_shell_that_was_given_a_line_is_told_by_the_line() {
    assert_eq!(words(&["sh", "-c", "sleep 600"]), "sleep 600");
    assert_eq!(words(&["-zsh"]), "zsh");
    assert_eq!(words(&["bash", "-l"]), "bash");
    // The folder that the line goes into is not the program, and nor is the `exec` that replaces the shell.
    assert_eq!(words(&["/bin/zsh", "-c", "cd app && npm start"]), "npm start");
    assert_eq!(words(&["sh", "-c", "cd web; cd ui; npm run dev"]), "npm run dev");
    assert_eq!(words(&["sh", "-c", "exec node server.js"]), "node server.js");
    assert_eq!(words(&["sh", "-c", "cd app"]), "cd app");
}

#[test]
fn a_script_that_a_shell_runs_is_told_by_the_script_and_not_by_the_shell() {
    // A script that starts with `#!/bin/sh` and is run by its name is a `sh` with its path in the arguments of the process.
    assert_eq!(words(&["/bin/sh", "/Users/me/app/bin/run-tests", "--fast"]), "run-tests");
    assert_eq!(words(&["/bin/sh", "/Users/me/app/bin/deploy", "staging"]), "deploy staging");
    assert_eq!(words(&["bash", "scripts/deploy.sh", "staging"]), "bash deploy.sh staging");
    assert_eq!(words(&["bash", "-e", "./build.sh"]), "bash build.sh");
    assert_eq!(words(&["zsh", "-l", "-i"]), "zsh");
}

#[test]
fn what_cannot_be_read_is_called_by_the_name_the_system_gave() {
    assert_eq!(command_words(&[], "pid-7"), "pid-7");
    assert_eq!(command_words(&args(&[""]), "pid-7"), "pid-7");
}

#[test]
fn only_cursios_own_helpers_are_helpers() {
    assert!(is_cursio_helper(&args(&["cursio", "acp", "--name", "omp", "--", "omp"])));
    assert!(is_cursio_helper(&args(&["/Applications/Cursio.app/Contents/MacOS/cursio", "mcp"])));
    assert!(is_cursio_helper(&args(&["cursio", "hooks", "event"])));
    assert!(is_cursio_helper(&args(&["cursio", "app-server"])), "the relay that Codex's Thread starts is Cursio's own (b716)");
    // What a person runs of Cursio's command line is a program of theirs, and so is a program that is only called alike.
    assert!(!is_cursio_helper(&args(&["cursio", "screen"])));
    assert!(!is_cursio_helper(&args(&["cursio"])));
    assert!(!is_cursio_helper(&args(&["omp", "acp"])));
    assert!(!is_cursio_helper(&[]));
}

#[cfg(unix)]
#[test]
fn the_holder_that_cursio_keeps_in_an_agents_group_is_a_helper_and_a_shell_that_is_only_called_alike_is_not() {
    // The group of an agent's adapter has one `/bin/sh` of Cursio's own in it (`os_process::guard_group_gently`), told from a program of the agent's by the
    // word `cursio-holder` in the place of the script's name and the group's number after it (`os_process::is_holder`). It runs beside the agent and a person never
    // started it: the card of a Thread's programs listed it as a row, the one program of a Thread that ran nothing else.
    // A Windows holds the group by a job and keeps no such shell in it, so there the words of the one of a Unix are the words of a program that a person ran.
    assert_eq!(is_cursio_helper(&args(&["/bin/sh", "-c", "read line; kill -TERM -- \"-$1\"", "cursio-holder", "4242"])), cfg!(unix));
    // The same shell with another name in that place is the person's own script.
    assert!(!is_cursio_helper(&args(&["/bin/sh", "-c", "sleep 100", "my-script", "4242"])));
}

/// What Unix does with the words of the holder (the test above): there it is Cursio's own shell and not a program of the person's. On Windows a group is
/// held by a job, which is in no listing of programs (`os_process::is_holder`), so the same words are a program that is only called alike: the person's.
#[cfg(windows)]
#[test]
fn on_windows_the_words_of_a_unix_holder_are_a_program_of_the_person_as_no_holder_is_started_there() {
    assert!(!is_cursio_helper(&args(&["/bin/sh", "-c", "read line; kill -TERM -- \"-$1\"", "cursio-holder", "4242"])));
    assert!(!is_cursio_helper(&args(&["/bin/sh", "-c", "sleep 100", "my-script", "4242"])));
}

#[test]
fn a_helper_that_runs_as_the_file_of_a_build_is_a_helper_as_cursios_own_is() {
    // The server of a Computer that Cursio updated is `~/.cursio/bin/cursio-<build>` (Linux says the file the link points at), and it gives
    // its panes `CURSIO_BIN` as that path (`server::pane_chat_and_env`): the helpers of a pane there are run by that name, and were listed
    // as programs of the person's, with a row to stop, and the Thread's own agent as a row of the pane it is.
    for program in [
        "cursio-9d8b40f12",
        "/home/me/.cursio/bin/cursio-9d8b40f12",
        "/home/me/.cursio/bin/cursio-9d8b40f12+0f0f0f0",
        "/home/me/.cursio/bin/cursio-0123456789ab",
        // Still the bare name, as it was, in either case.
        "/Applications/Cursio.app/Contents/MacOS/Cursio",
    ] {
        for verb in ["acp", "mcp", "hooks"] {
            assert!(is_cursio_helper(&args(&[program, verb, "--name", "omp"])), "{program} {verb}");
        }
        // The verb still tells a helper from what a person runs of Cursio's command line.
        assert!(!is_cursio_helper(&args(&[program, "screen"])), "{program} screen");
        assert!(!is_cursio_helper(&args(&[program])), "{program}");
    }
    // A program that is only called alike is a program of the person's, and so is cargo's test binary (`cursio-<16 digits of a hash>`).
    for program in [
        "cursiox",
        "my-cursio",
        "cursio-notes",
        "/work/target/release/deps/cursio-585a734bdabb9712",
        "cursio-linux-x86_64",
        "cursio-9d8b40f12.part",
    ] {
        for verb in ["acp", "mcp", "hooks"] {
            assert!(!is_cursio_helper(&args(&[program, verb])), "{program} {verb}");
        }
    }
}

#[test]
fn a_helper_that_runs_through_the_link_of_a_mac_computer_is_a_helper_as_cursios_own_is() {
    // `current_exe` says the link `~/.cursio/bin/current` on a Mac that a Computer's Cursio was run through (Linux says the file it points
    // at), and the server gives its panes `CURSIO_BIN` as that path: the helpers of a pane there are run by it, and the arguments of the
    // process begin with it. They were listed as programs of the person's, as the file of a build was before b118 (b129).
    for program in ["/Users/me/.cursio/bin/current", "/Users/my name/.cursio/bin/current", "/home/me/.cursio/bin/current", ".cursio/bin/current"] {
        for verb in ["acp", "mcp", "hooks"] {
            assert!(is_cursio_helper(&args(&[program, verb, "--name", "omp"])), "{program} {verb}");
        }
        // The verb still tells a helper from what a person runs of Cursio's command line.
        assert!(!is_cursio_helper(&args(&[program, "screen"])), "{program} screen");
        assert!(!is_cursio_helper(&args(&[program])), "{program}");
    }
    // A program that is only called `current` is a program of the person's, wherever it is but in the folder that an update makes.
    for program in [
        "current",
        "./current",
        "/usr/local/bin/current",
        "/Users/me/.cursio/current",
        "/Users/me/cursio/bin/current",
        "/Users/me/x.cursio/bin/current",
        "/Users/me/.cursio/bin/current/x",
        "/Users/me/.cursio/bin/previous",
    ] {
        for verb in ["acp", "mcp", "hooks"] {
            assert!(!is_cursio_helper(&args(&[program, verb])), "{program} {verb}");
        }
    }
}

/// What an agent's hook runs, as the system gives the arguments of it: the program of Cursio with the verb `hook`, or the shell that an agent runs
/// the line of its settings through (`hooks::run_for`, and the `notify` of an earlier Cursio), which stays while that line runs.
#[cfg(unix)]
#[test]
fn the_hook_that_an_agent_runs_is_a_helper_as_the_program_and_as_the_shell_that_runs_it() {
    // The program: a Mac's app, the link of a Computer's Cursio and the file of a build, with the JSON of a turn as the last argument.
    let turn = r#"{"type":"agent-turn-complete","thread-id":"0199-aa"}"#;
    for program in ["cursio", "/Applications/Cursio.app/Contents/MacOS/cursio", "/Users/me/.cursio/bin/current", "/home/me/.cursio/bin/cursio-9d8b40f12"] {
        assert!(is_cursio_helper(&args(&[program, "hook", "codex"])), "{program}");
        assert!(is_cursio_helper(&args(&[program, "hook", "codex", turn])), "{program} with the turn");
        // What an agent's status line runs is Cursio's too, and quick.
        assert!(is_cursio_helper(&args(&[program, "statusline"])), "{program} statusline");
    }
    // The shell, as `sh -c LINE cursio JSON` (the notify), and `zsh -lc LINE` (a hook of the settings): in every shape of the line that Cursio writes.
    for line in [
        r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook codex "$1""#,
        r#"[ -z "$CURSIO_BIN" ] || "$CURSIO_BIN" hook claude"#,
        r#"if [ -n "$CURSIO_BIN" ]; then "$CURSIO_BIN" hook gemini; else echo '{}'; fi"#,
        r#"if [ -n "$CURSIO_BIN" ]; then "$CURSIO_BIN" hook claude; elif [ -S '/Users/me/.cursio/server.sock' ] && [ -x '/Applications/Cursio.app/Contents/MacOS/Cursio' ]; then '/Applications/Cursio.app/Contents/MacOS/Cursio' hook claude; fi"#,
        r#"${CURSIO_BIN} hook codex"#,
    ] {
        assert!(is_cursio_helper(&args(&["sh", "-c", line, "cursio", turn])), "sh -c {line}");
        assert!(is_cursio_helper(&args(&["/bin/zsh", "-lc", line])), "zsh -lc {line}");
        assert!(is_cursio_helper(&args(&["-bash", "-l", "-c", line])), "bash -l -c {line}");
    }
}

/// What an agent runs for a hook on Windows: the one PowerShell line that Cursio writes there (`os_shell::hook_line`), through `cmd /c`, through a Git Bash
/// with `-c`, or as the PowerShell that the line itself starts (`powershell.exe FLAGS -Command BODY`). Each is Cursio's, as the shell of a Unix is.
#[test]
fn the_powershell_line_of_a_hook_is_cursios_as_the_shell_that_runs_it_and_as_the_powershell_that_it_starts() {
    for agent in ["claude", "codex", "gemini"] {
        let line = crate::os_shell::hook_line(agent);
        let body = line.split_once(" -Command ").map(|(_, body)| body.trim_matches('"').to_string()).expect("the line has a command");
        assert!(is_cursio_helper(&args(&["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", &body])), "powershell {agent}: {body}");
        assert!(is_cursio_helper(&args(&["POWERSHELL.EXE", "-noprofile", "-c", &body])), "a flag is read in any case and cut short: {body}");
        assert!(is_cursio_helper(&args(&["pwsh", "-com", &body])), "pwsh {body}");
        assert!(is_cursio_helper(&args(&["bash", "-c", &line])), "bash -c {line}");
        assert!(is_cursio_helper(&args(&["/bin/zsh", "-lc", &line])), "zsh -lc {line}");
        let mut through_cmd = args(&["cmd.exe", "/c"]);
        through_cmd.extend(line.split_whitespace().map(str::to_string));
        assert!(is_cursio_helper(&through_cmd), "cmd /c {line}");
    }
    // What only speaks of a hook, or runs another command, is the person's, whichever shell it is run by.
    for body in ["Write-Output hook claude", "Get-ChildItem hook", "& ([Environment]::GetEnvironmentVariable('CURSIO_BIN')) screen windows", ""] {
        assert!(!is_cursio_helper(&args(&["powershell.exe", "-NoProfile", "-Command", body])), "powershell {body}");
        assert!(!is_cursio_helper(&args(&["cmd.exe", "/c", body])), "cmd /c {body}");
    }
    assert!(!is_cursio_helper(&args(&["powershell.exe", "-NoProfile"])));
    assert!(!is_cursio_helper(&args(&["powershell.exe", "-NonInteractive", "-NoProfile"])), "no line is no hook, and a flag with a `c` in it is not the flag of a line");
}

// ---- what an agent keeps for itself (fix181_agents_by_hand, t4, b716) -------------------------------------------------------------------------------

/// The arguments of a process as the system keeps them: a line split at its spaces.
fn line(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

#[test]
fn the_server_of_a_tool_a_kernel_and_a_language_server_are_what_an_agent_keeps_for_itself() {
    for kept in [
        "npx -y @modelcontextprotocol/server-memory",
        "node /Users/me/.nvm/versions/node/v22/lib/node_modules/@modelcontextprotocol/server-filesystem/dist/index.js /work",
        "uvx mcp-server-git --repository /work",
        "node /Users/me/.npm/_npx/abc/node_modules/@playwright/mcp/cli.js",
        "bunx @upstash/context7-mcp",
        "npx -y chrome-devtools-mcp@latest",
        "npx -y exa-mcp-server",
        "npx mcp-remote https://mcp.example.com/sse",
        "python3 -m mcp_server_time",
        "python3 -m ipykernel_launcher -f /tmp/kernel-1.json",
        "/usr/local/bin/python3.12 -m kernel_gateway --KernelGatewayApp.port=0",
        "typescript-language-server --stdio",
        "/Users/me/.cargo/bin/rust-analyzer",
        "gopls serve",
    ] {
        assert!(is_agent_machinery(&line(kept)), "{kept}");
    }
}

#[cfg(unix)]
#[test]
fn what_only_speaks_of_a_hook_or_runs_another_command_of_cursio_is_a_program_of_the_person() {
    // The line has to RUN Cursio's `hook`: the word beside it is Cursio's own program, and it is followed by the agent's name.
    for line in [
        "echo hook codex",
        "git hook codex",
        r#""$HOOK" hook codex"#,
        r#""$CURSIO_BIN" screen windows"#,
        r#""$CURSIO_BIN" hook"#,
        r#"echo "$CURSIO_BIN""#,
        "cursio hooks install codex",
        "sleep 600",
        "",
    ] {
        assert!(!is_cursio_helper(&args(&["sh", "-c", line])), "sh -c {line}");
    }
    // A shell that runs a script, or has none, is no hook, and a program that is not a shell is told by its own name.
    assert!(!is_cursio_helper(&args(&["bash", "deploy.sh", "-c", r#""$CURSIO_BIN" hook codex"#])));
    assert!(!is_cursio_helper(&args(&["zsh", "-l"])));
    assert!(!is_cursio_helper(&args(&["python3", "-c", r#""$CURSIO_BIN" hook codex"#])));
    assert!(!is_cursio_helper(&args(&["my-cursio", "hook", "codex"])));
    assert!(!is_cursio_helper(&args(&["cursio", "screen", "windows"])));
    assert!(!is_cursio_helper(&args(&["cursio", "statusline-x"])));
}

#[test]
fn what_a_person_or_a_tool_runs_is_not_machinery_even_when_its_name_has_mcp_in_it() {
    for shown in [
        "cargo build",
        "npm run dev",
        "node server.js",
        "python3 manage.py runserver",
        "sleep 600",
        "jupyter lab",
        "bun run mcpx-style-dev-thing",
        "make",
        "node /Users/me/tools/mcp-inspector/cli.js",
        "vim mcp",
        "cursio mcp",
        "omp",
        "claude -p hello",
        "docker compose up",
    ] {
        assert!(!is_agent_machinery(&line(shown)), "{shown}");
    }
    assert!(!is_agent_machinery(&[]));
}

#[test]
fn the_node_repl_that_an_agent_keeps_for_its_tools_is_machinery_and_a_folder_or_a_longer_name_is_not() {
    // b2646: a row `node_repl` (6 MB, with a Stop) stood in the card of a Thread that had left nothing running. The server that omp and Codex name so has no
    // `mcp` in its name, and no rule knew it. It is told by its own name: the program, or the script of that name, wherever it sits and however it is cased.
    for kept in ["node_repl", "/Users/me/.omp/bin/node_repl --stdio", "node /Users/me/.codex/bin/node_repl", "NODE_REPL"] {
        assert!(is_agent_machinery(&line(kept)), "{kept}");
    }
    // Only the last part of a path is the server's name: the folder of a project that is called so, a longer name and a script with an extension are a person's.
    for shown in ["node /Users/me/code/node_repl/server.js", "node_repl_demo", "my-node_repl", "node node_repl.js", "node server.js --about node_repl_notes"] {
        assert!(!is_agent_machinery(&line(shown)), "{shown}");
    }
}

#[test]
fn a_hostile_text_is_never_machinery_by_accident_and_never_panics() {
    for (name, text) in crate::testkit::hostile::texts() {
        let one = vec![text.clone()];
        let many = line(&text);
        let _ = (is_agent_machinery(&one), is_agent_machinery(&many));
        assert!(!is_agent_machinery(&one), "{name}: a program of that name is no tool's server");
    }
}
