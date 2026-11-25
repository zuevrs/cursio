//! The stand-in `ssh` of the tests of the forwards, for a Windows, where a shell script is no program: a program that the compiler of the tests builds. It writes what it was given in `args`
//! and its own number in `pid` beside it, adds a line to `count` for each start, and then does what the file `mode` says: `hold` waits for ten minutes, `fail:WORDS` says WORDS on its error
//! output and ends with 255, and `blip:WORDS` says them the first time and holds from the second start on.

use super::*;
use crate::testkit::stage_windows::built;

const SSH_SOURCE: &str = r#"
use std::io::Write;
use std::time::Duration;

fn main() {
    let dir = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let words: Vec<String> = std::env::args().skip(1).collect();
    std::fs::write(dir.join("args"), format!("{}\n", words.join(" "))).unwrap();
    std::fs::write(dir.join("pid"), format!("{}\n", std::process::id())).unwrap();
    let mut count = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("count")).unwrap();
    writeln!(count, "x").unwrap();
    drop(count);
    let mode = std::fs::read_to_string(dir.join("mode")).unwrap_or_default();
    let mode = mode.trim();
    let hold = || std::thread::sleep(Duration::from_secs(600));
    if mode == "hold" {
        hold();
    } else if let Some(said) = mode.strip_prefix("fail:") {
        eprintln!("{said}");
        std::process::exit(255);
    } else if let Some(said) = mode.strip_prefix("blip:") {
        let starts = std::fs::read_to_string(dir.join("count")).unwrap_or_default().lines().count();
        if starts < 2 {
            eprintln!("{said}");
            std::process::exit(255);
        }
        hold();
    } else {
        std::process::exit(64);
    }
}
"#;

/// A stand-in `ssh` in a folder of its own, doing what `mode` says.
pub(super) fn standin(name: &str, mode: &str) -> Standin {
    let dir = std::env::temp_dir().join(format!("cursio-forward-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("mode"), mode).unwrap();
    let program = built(&dir, "ssh.exe", "forward-ssh", SSH_SOURCE).expect("a compiler to build the stand-in with");
    Standin { program: program.to_string_lossy().into_owned(), dir }
}
