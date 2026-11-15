// The agent's own screen of the proofs (see run.ps1), as a program: run.ps1 compiles this file with `rustc` into `claude.exe`, in a folder of the run that is on the
// app's PATH. A pane is an agent's to the window by the NAME of the program in front of it, so the stand-in has the name of the agent's own program and takes the whole
// screen as that program does (the alternate screen). It is no agent: it says what it was started with, writes that to a file, and waits for the keyboard until it is ended
// (Ctrl+C, or the pane that holds it going away). It reaches no model, no network and no sign-in.
//
//   claude.exe --resume standin-1      the screen says `arguments: --resume standin-1`, and the file screen_log.txt in the folder named by PROOF_LOG gets a line with them
use std::io::{Read, Write};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let said = arguments.join(" ");
    if let Some(folder) = std::env::var_os("PROOF_LOG") {
        let line = format!("{} claude.exe {}\n", std::process::id(), said);
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(std::path::Path::new(&folder).join("screen_log.txt")) {
            let _ = file.write_all(line.as_bytes());
        }
    }
    let mut out = std::io::stdout();
    // The alternate screen, cleared, as the screen of an agent takes the pane; then what a person would read on it.
    let _ = write!(out, "\x1b[?1049h\x1b[2J\x1b[H");
    let _ = writeln!(out, "Claude Code (the stand-in's own screen)\r");
    let _ = writeln!(out, "arguments: {said}\r");
    let _ = writeln!(out, "\r");
    let _ = writeln!(out, "> \r");
    let _ = out.flush();
    let mut buffer = [0u8; 256];
    let mut input = std::io::stdin();
    loop {
        match input.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
    }
}
