//! Tests only, on Windows: a program that stands in for another one and writes down what it was given, and the reading of what it wrote.
//!
//! A test that runs Open or Open in Editor for real must not start the program of the person's PC (Notepad keeps one window for every file it is given, and an editor
//! is a program of its own): it puts `RECORDER` in a file `NAME.cmd` of a folder of its own, which the door starts as it starts the real one, and `given` says what the
//! stand-in was handed, a line for each argument, as the batch of Windows reads them out of its command line (`%*`). A name that Windows would run when it opens it is
//! made a file that writes a marker, and the marker is looked for afterwards: the stand-in only writes down.

use std::path::Path;
use std::time::{Duration, Instant};

/// The batch file of the stand-in. It writes `START`, the arguments one on a line each (the code page is UTF-8, for a name in Russian), and `END` last, to a file
/// that is made whole and then renamed to `given.txt` beside it, so that a reader that finds `given.txt` finds all of it.
pub const RECORDER: &str = "@echo off\r\nchcp 65001 >nul\r\n> \"%~dp0given.tmp\" echo START\r\nfor %%a in (%*) do >> \"%~dp0given.tmp\" echo %%~a\r\n>> \"%~dp0given.tmp\" echo END\r\nmove /y \"%~dp0given.tmp\" \"%~dp0given.txt\" >nul\r\n";

/// What the stand-in in `folder` was given, once it has written it (a line for each argument): the file is taken away as it is read, so that the next start is read fresh.
/// None when it has not written it by the time that is allowed, which a program that did not start is.
pub fn given(folder: &Path) -> Option<Vec<String>> {
    let file = folder.join("given.txt");
    let until = Instant::now() + super::slack_for(Duration::from_secs(30));
    while Instant::now() < until {
        if let Ok(bytes) = std::fs::read(&file) {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
            if lines.first().map(String::as_str) == Some("START") && lines.last().map(String::as_str) == Some("END") {
                let _ = std::fs::remove_file(&file);
                lines.remove(0);
                lines.pop();
                return Some(lines);
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}
