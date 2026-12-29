//! What a hook line does once Cursio's app is gone (b4685). The line is written into an agent's own settings, and a plain drag of the app to the Trash leaves it there. Outside a pane it
//! tests two files first, the server's socket and the program, and runs the program only when both are there: with the program gone it does nothing, says nothing and succeeds, whether the
//! socket's file is still there or not, so an agent that runs it sees no error. Inside a pane the line runs the program that the pane's `CURSIO_BIN` names, and that is the one place where
//! an agent sees the program gone: a pane of a session server that outlived the app (the server is not ended by dragging the app away; the sheet that removes Cursio ends it first).

use super::*;

/// The line of `agent`, written as it is outside a pane, with the server's socket put at `socket`: the line names the socket of this computer's server, which a test does not listen at.
#[cfg(unix)]
fn line_at(agent: &str, socket: &std::path::Path) -> String {
    let line = run_for(agent);
    let written = format!("'{}'", config::socket_path().to_string_lossy());
    assert!(line.contains(&written), "outside a pane the line names the socket of the server: {line}");
    line.replace(&written, &format!("'{}'", socket.display()))
}

/// The line run as an agent runs it: by a shell, with nothing on its standard input, and in the environment of a pane when `pane` says what `CURSIO_BIN` is there.
#[cfg(unix)]
fn ran(line: &str, pane: Option<&str>) -> std::process::Output {
    let mut command = std::process::Command::new("sh");
    command.args(["-c", line]).env_remove("CURSIO_BIN").stdin(std::process::Stdio::null());
    if let Some(program) = pane {
        command.env("CURSIO_BIN", program);
    }
    command.output().expect("a shell")
}

#[cfg(unix)]
#[test]
fn a_hook_line_outside_a_pane_does_nothing_and_says_nothing_when_the_program_is_gone_though_the_servers_socket_is_still_there() {
    let dir = crate::testkit::scratch::socket_folder("hook-app-gone", "cursio.sock");
    let path = dir.join("cursio.sock");
    // A server that listens, so that the socket's file is there for the first test of the line.
    let _server = match crate::os_socket::Listener::bind(&path) {
        Ok(listener) => listener,
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            println!("SKIPPED: this place does not let a program listen on a socket ({error})");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    assert!(std::fs::metadata(&path).is_ok(), "the socket's file is there");
    for agent in ["claude", "codex", "cursor", "grok"] {
        let line = line_at(agent, &path);
        assert!(line.contains("/nonexistent/cursio"), "the program that the line names is one that a test never has: {line}");
        let out = ran(&line, None);
        assert!(out.status.success(), "{agent}: it succeeds, so the agent has nothing to report: {line}");
        assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{agent}: it says nothing: {:?} {:?}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
    // Gemini CLI wants an object from whoever runs the command: it is given that and nothing else.
    let out = ran(&line_at("gemini", &path), None);
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "{}");
    assert!(out.stderr.is_empty());
}

#[cfg(unix)]
#[test]
fn a_pane_that_outlived_the_app_still_runs_its_line_and_the_agent_in_it_is_told_that_the_program_is_not_there() {
    // The one place where the line is not silent: a pane's own `CURSIO_BIN`, which names the program that the pane was started with.
    let out = ran(&run_for("claude"), Some("/nonexistent/cursio"));
    assert!(!out.status.success(), "the shell could not run it, and the agent is told so");
    assert!(!out.stderr.is_empty(), "and the shell says why on the standard error");
}
