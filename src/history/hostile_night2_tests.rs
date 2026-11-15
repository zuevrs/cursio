//! The second pass of the audit `night_hostile_sessions` on the row of a shell's history file: the places and the names that a Windows has and a
//! Unix has not (the first pass's cells of places are a Unix's: a link, a mode, a pipe). What a history that cannot be read says is the person's
//! words (`io_words::why`), because the palette shows them under the list (`workspace/palette.rs`).

use super::*;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;

const COMMANDS: [&str; 3] = ["ls -la", "git status", "cargo test"];

fn good() -> Vec<u8> {
    COMMANDS.iter().enumerate().map(|(n, command)| format!(": {}:0;{command}\n", 1_700_000_000 + n)).collect::<String>().into_bytes()
}

/// What the palette tells of a history that cannot be read.
fn told(kind: Kind, path: &Path) -> Result<String, String> {
    match load(kind, path) {
        Ok(commands) => Err(format!("{} commands are read where there is no history", commands.len())),
        Err(error) => Ok(crate::io_words::why(&error)),
    }
}

/// A name that is not text: a half of a pair of UTF-16 letters where a Windows has one (its names are 16-bit), bytes of no letter where a Unix has.
fn not_text() -> std::ffi::OsString {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt as _;
        std::ffi::OsString::from_wide(&[0x68, 0xD800, 0x69])
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;
        std::ffi::OsString::from_vec(b"h\xff\xfei".to_vec())
    }
}

#[test]
fn a_folder_where_the_history_is_said_to_be_is_told_as_a_folder_by_every_system() {
    // A Unix opens a folder and finds out when it reads it; a Windows refuses to open it with `access denied`, which is no word of what it is.
    let mut matrix = Matrix::new("history folder");
    for kind in [Kind::Zsh, Kind::Bash, Kind::Fish, Kind::PowerShell] {
        matrix.cell(&format!("a folder, read as {}", kind.name()), 0, || {
            let scratch = Scratch::new("night2-history");
            let path = scratch.create().join("history");
            std::fs::create_dir(&path).unwrap();
            let words = told(kind, &path)?;
            if words == "it is a folder, not a file" { Ok(()) } else { Err(format!("a folder is told as {words:?}")) }
        });
    }
    matrix.end();
}

#[test]
fn a_history_that_another_program_holds_is_told_in_words_and_one_with_a_name_that_is_not_text_is_read() {
    let mut matrix = Matrix::new("history names and holds");
    #[cfg(windows)]
    matrix.cell("a file that another program holds and shares with none", 0, || {
        use std::os::windows::fs::OpenOptionsExt as _;
        let scratch = Scratch::new("night2-history");
        let path = scratch.create().join("history");
        std::fs::write(&path, good()).unwrap();
        let _held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&path).map_err(|error| format!("the stand-in cannot hold it: {error}"))?;
        let words = told(Kind::Zsh, &path)?;
        if words.is_empty() || words.contains("os error") { Err(format!("a held file is told as {words:?}")) } else { Ok(()) }
    });
    matrix.cell("a file with a name that is not text", good().len() as u64, || {
        let scratch = Scratch::new("night2-history");
        let path = scratch.create().join(not_text());
        // A disk that does not let a name like that be made (a Mac's) has no such file.
        if std::fs::write(&path, good()).is_err() {
            return Ok(());
        }
        let read = load(Kind::Zsh, &path).map_err(|error| format!("cannot read: {}", crate::io_words::why(&error)))?;
        for command in COMMANDS {
            if !read.iter().any(|read| read == command) {
                return Err(format!("{command:?} is not among the {} commands read", read.len()));
            }
        }
        Ok(())
    });
    matrix.cell("a place with a name that is not text and no file in it", 0, || {
        let scratch = Scratch::new("night2-history");
        let path = scratch.create().join(not_text());
        let error = load(Kind::Bash, &path).err().ok_or("a file that is not there is read")?;
        // Not there where a disk takes the name (the palette says so in its own words), and in the system's where it does not (a Mac's).
        let words = crate::io_words::why(&error);
        if error.kind() == std::io::ErrorKind::NotFound || (!words.is_empty() && !words.contains("os error")) { Ok(()) } else { Err(format!("it is told as {words:?}")) }
    });
    matrix.end();
}
