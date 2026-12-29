//! The night audit `night_hostile_sessions`, the row of a shell's history file: every damage that a file can have, against `load` (what
//! the one search and the grey rest of a command read). A cell passes when nothing panics, the file's good commands that are in what
//! `load` reads are shown whatever stands beside them, and no more than three times the file's size is held at once (`testkit::matrix`).
//! What a file that cannot be read says is the person's words (`io_words`), because the palette shows them under the list.

use super::*;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::os::unix::ffi::OsStrExt as _;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(unix)]
use crate::os_fs::symlink;
#[cfg(unix)]
use std::sync::mpsc;
#[cfg(unix)]
use std::time::Duration;

/// The commands that must be seen in each cell that has them; `echo first` is the one that a damage glued to the beginning of the
/// file may take with it.
const FIRST: &str = "echo first";
const REQUIRED: [&str; 3] = ["ls -la", "git status", "cargo test"];

fn written(kind: Kind, command: &str) -> String {
    match kind {
        Kind::Zsh => format!(": 1700000000:0;{command}\n"),
        Kind::Bash => format!("#1700000000\n{command}\n"),
        Kind::Fish => format!("- cmd: {command}\n  when: 1700000000\n"),
        Kind::PowerShell => format!("{command}\n"),
    }
}

/// A good file of `kind`: `FIRST` and then `REQUIRED`, as the shell writes them.
fn good(kind: Kind) -> Vec<u8> {
    [FIRST].into_iter().chain(REQUIRED).map(|command| written(kind, command)).collect::<String>().into_bytes()
}

fn chunk(kind: Kind, command: &str) -> Vec<u8> {
    written(kind, command).into_bytes()
}

fn utf16(utf8: &[u8]) -> Vec<u8> {
    [0xFF, 0xFE].into_iter().chain(String::from_utf8_lossy(utf8).encode_utf16().flat_map(u16::to_le_bytes)).collect()
}

/// Every damage of the bytes of a file of `kind`: its name, the bytes, and the commands that must be read from it all the same.
fn damages(kind: Kind) -> Vec<(String, Vec<u8>, Vec<&'static str>)> {
    let good = good(kind);
    let all = REQUIRED.to_vec();
    let mut out: Vec<(String, Vec<u8>, Vec<&'static str>)> = Vec::new();
    let mut add = |name: &str, bytes: Vec<u8>, required: Vec<&'static str>| out.push((name.to_string(), bytes, required));
    add("empty file", Vec::new(), vec![]);
    add("a newline only", b"\n".to_vec(), vec![]);
    add("the last line cut in the middle", good[..good.len() - 5].to_vec(), all[..2].to_vec());
    add("a line cut inside a multi-byte letter", [good.clone(), chunk(kind, "echo é")[..chunk(kind, "echo é").len() - 2].to_vec()].concat(), all.clone());
    add("last line with no newline", good[..good.len() - 1].to_vec(), all.clone());
    add("NUL bytes before the good lines", [vec![0; 4096], b"\n".to_vec(), good.clone()].concat(), all.clone());
    add("NUL bytes after the good lines", [good.clone(), vec![0; 4096]].concat(), all.clone());
    add("NUL bytes only (1 MiB)", vec![0; 1 << 20], vec![]);
    add("one line of 20 MiB before the good lines", [vec![b'x'; 20 << 20], b"\n".to_vec(), good.clone()].concat(), all.clone());
    add("one line of 20 MiB after the good lines", [good.clone(), vec![b'x'; 20 << 20]].concat(), vec![]);
    add("a line of 1 MiB before the good lines", [vec![b'y'; 1 << 20], b"\n".to_vec(), good.clone()].concat(), all.clone());
    add(
        "100,000 tiny lines before the good lines",
        [(0..100_000).map(|n| format!("c{n}\n")).collect::<String>().into_bytes(), good.clone()].concat(),
        all.clone(),
    );
    add("20 MiB of newlines before the good lines", [vec![b'\n'; 20 << 20], good.clone()].concat(), all.clone());
    add("UTF-8 BOM glued to the first line", [vec![0xEF, 0xBB, 0xBF], good.clone()].concat(), all.clone());
    add("UTF-16 with a BOM", utf16(&good), vec![]);
    add("a Latin-1 letter inside a command", [chunk(kind, "echo caf\u{1}").iter().map(|byte| if *byte == 1 { 0xE9 } else { *byte }).collect(), good.clone()].concat(), all.clone());
    add("CRLF line ends", String::from_utf8(good.clone()).unwrap().replace('\n', "\r\n").into_bytes(), all.clone());
    add("CR line ends only", String::from_utf8(good.clone()).unwrap().replace('\n', "\r").into_bytes(), vec![]);
    add(
        "the keys of every kind written wrong",
        [b": x:y;echo a\n: 1:;echo b\n- cmd:\n- cmd: \n- cmd: \\\n- cmd: \\n\n#17\n\\\n\\\\\n".to_vec(), good.clone()].concat(),
        all.clone(),
    );
    add("a command of 700 characters between the good ones", [chunk(kind, FIRST), chunk(kind, &"z".repeat(700)), good.clone()].concat(), all.clone());
    out
}

fn damage_matrix(kind: Kind) {
    let mut matrix = Matrix::new(&format!("history {}", kind.name()));
    for (name, bytes, required) in damages(kind) {
        matrix.cell(&name, bytes.len() as u64, || {
            let scratch = Scratch::new("hostile-history");
            let path = scratch.create().join("history");
            std::fs::write(&path, &bytes).unwrap();
            let (read, counts) = load_counted(kind, &path).map_err(|error| format!("cannot read: {}", crate::io_words::why(&error)))?;
            for command in required {
                if !read.iter().any(|read| read == command) {
                    return Err(format!("{command:?} is not among the {} commands read", read.len()));
                }
                if counts.get(command).copied().unwrap_or(0) == 0 {
                    return Err(format!("{command:?} has no count"));
                }
            }
            if read.len() > KEEP {
                return Err(format!("{} commands are kept, at most {KEEP} are meant to be", read.len()));
            }
            Ok(())
        });
    }
    matrix.end();
}

#[test]
fn a_zsh_history_with_every_damage_of_bytes() {
    damage_matrix(Kind::Zsh);
}

#[test]
fn a_bash_history_with_every_damage_of_bytes() {
    damage_matrix(Kind::Bash);
}

#[test]
fn a_fish_history_with_every_damage_of_bytes() {
    damage_matrix(Kind::Fish);
}

#[test]
fn a_powershell_history_with_every_damage_of_bytes() {
    damage_matrix(Kind::PowerShell);
}

/// What `load` says of a place that is not a history file: it comes back, with the words a person can use, and never waits.
#[cfg(unix)]
fn load_within(kind: Kind, path: PathBuf) -> Result<std::io::Result<Vec<String>>, String> {
    let (sent, received) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sent.send(load(kind, &path));
    });
    received.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))).map_err(|_| "it waits for the file for ever".to_string())
}

/// Whether `error` is the loop itself, which is what the system says of a link that leads round to itself, of two that lead to each other and of a path that goes through one (`ELOOP`),
/// and is told in words and not as the number that the system gave. It is the number that says it is a loop, so that the loop is told from every other failure (a place that is not there, a
/// folder, a file that is shut) whatever words `io_words` has for it: those words are `io_words`'s to change, and `io_words`'s own tests hold them.
#[cfg(unix)]
fn is_a_loop(error: &std::io::Error) -> Result<(), String> {
    if error.raw_os_error() != Some(libc::ELOOP) {
        return Err(format!("a loop is told as {error:?}"));
    }
    let words = crate::io_words::why(error);
    (!words.is_empty() && !words.contains("os error")).then_some(()).ok_or_else(|| format!("a loop is told as {words:?}"))
}

#[cfg(unix)]
#[test]
fn what_is_not_a_file_where_the_history_is_said_to_be_is_told_in_words_and_never_waited_for() {
    let mut matrix = Matrix::new("history places");
    matrix.cell("a folder", 0, || {
        let scratch = Scratch::new("hostile-history");
        let path = scratch.create().join("history");
        std::fs::create_dir(&path).unwrap();
        let error = load_within(Kind::Zsh, path)?.err().ok_or("a folder is read as a history")?;
        match crate::io_words::why(&error).as_str() {
            "it is a folder, not a file" => Ok(()),
            other => Err(format!("a folder is told as {other:?}")),
        }
    });
    // Mended to the new fact: `io_words` now tells a loop in words of its own, so the system's sentence that this cell looked for (`symbolic links`, `loop`) is gone. What the cell holds is that
    // the loader comes back with the loop itself, which is the number that the system gave (`is_a_loop`), and not with another failure; the words are held by `io_words::kinds_tests`.
    matrix.cell("a link that leads to itself", 0, || {
        let scratch = Scratch::new("hostile-history");
        let path = scratch.create().join("history");
        symlink(&path, &path).unwrap();
        let error = load_within(Kind::Bash, path)?.err().ok_or("a loop is read as a history")?;
        is_a_loop(&error)
    });
    matrix.cell("two links that lead to each other", 0, || {
        let scratch = Scratch::new("hostile-history");
        let dir = scratch.create();
        // A link that is not whole is read from the folder of the link, so the ring closes wherever the folder is.
        symlink("other", dir.join("history")).unwrap();
        symlink("history", dir.join("other")).unwrap();
        let error = load_within(Kind::Zsh, dir.join("history"))?.err().ok_or("a ring of links is read as a history")?;
        is_a_loop(&error)
    });
    matrix.cell("a path that goes through a link that leads to itself", 0, || {
        let scratch = Scratch::new("hostile-history");
        let dir = scratch.create();
        symlink("home", dir.join("home")).unwrap();
        let error = load_within(Kind::Fish, dir.join("home").join("history"))?.err().ok_or("a path through a loop is read as a history")?;
        is_a_loop(&error)
    });
    matrix.cell("a link that leads to the folder it is in", 0, || {
        let scratch = Scratch::new("hostile-history");
        let dir = scratch.create();
        symlink(".", dir.join("history")).unwrap();
        let error = load_within(Kind::Bash, dir.join("history"))?.err().ok_or("a folder is read as a history")?;
        (error.kind() == std::io::ErrorKind::IsADirectory).then_some(()).ok_or_else(|| format!("it is told as {error:?}"))
    });
    matrix.cell("a link to a history that is there", 0, || {
        let scratch = Scratch::new("hostile-history");
        let dir = scratch.create();
        std::fs::write(dir.join("kept"), good(Kind::Zsh)).unwrap();
        symlink("kept", dir.join("history")).unwrap();
        let read = load_within(Kind::Zsh, dir.join("history"))?.map_err(|error| format!("cannot read: {}", crate::io_words::why(&error)))?;
        for command in REQUIRED {
            if !read.iter().any(|read| read == command) {
                return Err(format!("{command:?} is not among the {} commands read through the link", read.len()));
            }
        }
        Ok(())
    });
    matrix.cell("a link that leads nowhere", 0, || {
        let scratch = Scratch::new("hostile-history");
        let path = scratch.create().join("history");
        symlink("/nonexistent-dir-of-cursio/history", &path).unwrap();
        let error = load_within(Kind::Fish, path)?.err().ok_or("a dangling link is read as a history")?;
        (error.kind() == std::io::ErrorKind::NotFound).then_some(()).ok_or_else(|| format!("it is told as {:?}", crate::io_words::why(&error)))
    });
    matrix.cell("a file nobody may read (mode 000)", 0, || {
        let scratch = Scratch::new("hostile-history");
        let path = scratch.create().join("history");
        std::fs::write(&path, good(Kind::Zsh)).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o0)).unwrap();
        if unsafe { libc::geteuid() } == 0 {
            return Ok(());
        }
        let outcome = load_within(Kind::Zsh, path.clone())?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        let error = outcome.err().ok_or("a file that is shut is read")?;
        match crate::io_words::why(&error).as_str() {
            "permission was denied" => Ok(()),
            other => Err(format!("a shut file is told as {other:?}")),
        }
    });
    matrix.cell("a named pipe that nobody writes to", 0, || {
        let scratch = Scratch::new("hostile-history");
        let path = scratch.create().join("history");
        let name = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o644) }, 0);
        let error = load_within(Kind::Zsh, path)?.err().ok_or("a pipe is read as a history")?;
        match crate::io_words::why(&error).as_str() {
            "it is not an ordinary file" => Ok(()),
            other => Err(format!("a pipe is told as {other:?}")),
        }
    });
    matrix.cell("a file of 5 GiB that is a hole", 4 << 20, || {
        let scratch = Scratch::new("hostile-history");
        let path = scratch.create().join("history");
        std::fs::File::create(&path).unwrap().set_len(5 << 30).unwrap();
        let read = load_within(Kind::Bash, path)?.map_err(|error| format!("cannot read: {}", crate::io_words::why(&error)))?;
        (read.is_empty()).then_some(()).ok_or_else(|| format!("{} commands are read from a hole", read.len()))
    });
    matrix.cell("a path that is not UTF-8", 0, || {
        let path = PathBuf::from(std::ffi::OsStr::from_bytes(b"/tmp/cursio-\xff\xfe-no-such-history"));
        let error = load_within(Kind::Zsh, path)?.err().ok_or("a missing file is read")?;
        (error.kind() == std::io::ErrorKind::NotFound).then_some(()).ok_or_else(|| format!("it is told as {:?}", crate::io_words::why(&error)))
    });
    matrix.end();
}

#[test]
fn a_history_file_that_grows_while_it_is_read_gives_what_was_there() {
    let mut matrix = Matrix::new("history grows");
    matrix.cell("a file that grows while it is read", 2 << 20, || {
        let scratch = Scratch::new("hostile-history");
        let path = scratch.create().join("history");
        std::fs::write(&path, good(Kind::Zsh)).unwrap();
        let writing = path.clone();
        let writer = std::thread::spawn(move || {
            use std::io::Write as _;
            let mut file = std::fs::OpenOptions::new().append(true).open(&writing).unwrap();
            for n in 0..2_000 {
                let line = written(Kind::Zsh, &format!("echo grown {n}"));
                let (first, second) = line.split_at(line.len() / 2);
                file.write_all(first.as_bytes()).unwrap();
                file.write_all(second.as_bytes()).unwrap();
            }
        });
        while !writer.is_finished() {
            let read = load(Kind::Zsh, &path).map_err(|error| format!("cannot read: {}", crate::io_words::why(&error)))?;
            for command in REQUIRED {
                if !read.iter().any(|read| read == command) {
                    return Err(format!("{command:?} is gone while the file grows"));
                }
            }
        }
        writer.join().unwrap();
        let read = load(Kind::Zsh, &path).map_err(|error| format!("cannot read: {}", crate::io_words::why(&error)))?;
        (read.first().map(String::as_str) == Some("echo grown 1999")).then_some(()).ok_or_else(|| format!("the latest is {:?}", read.first()))
    });
    matrix.end();
}
