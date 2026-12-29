//! A tool server of a session is ended with everything it started when its client goes. A server that a person names by `npx` is a script of npm on Windows (`npx.cmd`, which the system runs through `cmd`),
//! and the server is a program that the script started: ending the program that was started ended the script and left the server behind, running for as long as it liked, with nobody to say a word to it. The
//! server here is a batch file that starts a program of its own (a copy of `ping`, which says nothing and which the test can tell is running by its image) and then waits, as a script of npm waits for what it
//! started; no real tool server is run.

#![cfg(windows)]

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage_windows;
use std::process::Stdio;
use std::time::{Duration, Instant};

/// The script of a tool server in `folder`, and the image of the program that it starts: the script starts the server (a copy of `ping` of a minute, under a name of its own), says that it did (the file
/// `started`), and waits with its own output open and nothing said on it.
fn script(folder: &std::path::Path, tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let image = stage_windows::copy_of_system_program(folder, &format!("omp-tool-{tag}-{}.exe", std::process::id()), "PING.EXE");
    let line = format!("start /b \"\" \"{}\" -n 60 127.0.0.1 >nul\r\necho.>\"%~dp0started\"\r\nping -n 60 127.0.0.1 >nul", image.display());
    (stage_windows::batch(folder, "silent-tool", &line), image)
}

/// Waits until `folder` has the file `started`, or the end of a hang.
fn started(folder: &std::path::Path) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    while !folder.join("started").exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    folder.join("started").exists()
}

/// Waits until the program of `image` is gone, or the end of a hang, and says whether it is.
fn gone(image: &std::path::Path) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    while stage_windows::runs(image) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    !stage_windows::runs(image)
}

#[test]
fn a_tool_server_that_is_a_script_is_ended_with_the_program_it_started_when_its_client_goes() {
    let scratch = Scratch::new("omp-tool-group");
    let folder = scratch.create().to_path_buf();
    let (program, image) = script(&folder, "server");
    // The client is not answered, and is dropped when its time is up.
    let waits = Waits { start: crate::testkit::slack_for(Duration::from_secs(4)), call: Duration::from_secs(4) };
    let Err(why) = StdioMcpClient::spawn_within(&program.display().to_string(), &[], &[], waits) else { panic!("a server that says nothing did not start") };
    assert!(folder.join("started").exists(), "the script did not get as far as starting its server in time ({why})");
    // What it started goes with it, and the wait for that is the end of a hang.
    assert!(gone(&image), "the program that the tool server started is still running after its client went");
}

/// What ended a tool server before: its leader alone. The same script, ended so, leaves the program that it started running, which is what the test above would find if the client did not end the group. A test
/// that cannot be red shows nothing, and this is the proof that it can.
#[test]
fn the_program_that_a_script_started_goes_on_when_only_the_script_is_ended() {
    let scratch = Scratch::new("omp-tool-leader");
    let folder = scratch.create().to_path_buf();
    let (program, image) = script(&folder, "alone");
    let mut leader = crate::os_exec::command(&program).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("the script to start");
    let there = started(&folder);
    let _ = leader.kill();
    let _ = leader.wait();
    std::thread::sleep(Duration::from_millis(500));
    let left = stage_windows::runs(&image);
    // What was left is the test's own, under the name of its own: it is ended here, so that nothing of it stays on the computer.
    let name = image.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let _ = crate::os_exec::command(stage_windows::system_program("TASKKILL.EXE")).args(["/F", "/IM", &name]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    assert!(there, "the script did not get as far as starting its program in time");
    assert!(left, "the program that the script started went with the script alone, so the test above cannot tell a client that ends the group from one that ends the leader");
    assert!(gone(&image), "the program that the test left is still running");
}
