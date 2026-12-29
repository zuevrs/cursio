//! The program that started a program is told by its number on every system: the program of this test started the one that waits, and a number that is nobody's has none.
//! Windows told none for any program (`parent_of` was an arm that said nothing), so a list of what an agent left running (`running`) took each program for one that nobody started.

use super::*;

#[test]
fn the_program_that_started_a_program_is_told_and_a_number_that_is_nobodys_has_none() {
    let mut command = if cfg!(windows) {
        let mut command = std::process::Command::new("ping.exe");
        command.args(["-n", "30", "127.0.0.1"]);
        command
    } else {
        let mut command = std::process::Command::new("sleep");
        command.arg("30");
        command
    };
    let mut child = command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("a program that waits starts");
    let (own, kid) = (std::process::id() as Pid, child.id() as Pid);
    let started_by = parent_of(kid);
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(started_by, Some(own), "the program of this test started it");
    assert_eq!(parent_of(0x7fff_fff0), None, "a number that is nobody's has no program that started it");
}
