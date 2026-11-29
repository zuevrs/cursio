//! Tests only: the one file of the person's own that `cursio completions install` adds to, the rc file of a shell (`~/.zshrc`, `~/.bash_profile`),
//! against the states it can be found in. What Cursio does to it is to add three lines at its end, after the person says yes. The way back is
//! `cursio completions uninstall`, which `completions_uninstall_tests` holds; this file asks only the append: what the person had is the first
//! part of the file as it was, to the byte; a second `install` adds nothing; a link stays a link; and a file that cannot be read is left alone.

use crate::os_fs::symlink;
use std::path::{Path, PathBuf};

use super::states::*;
use crate::completions::{Plan, RcLines, Shell, put_in_place};
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rc {
    NoFile,
    Empty,
    Spaces,
    Plain,
    Crlf,
    NoFinalNewline,
    Bom,
    NotUtf8,
    HasTheLines,
    HasTheFirstLineOnly,
    FiveMegabytes,
    Link,
    LinkToNowhere,
    ReadOnly,
    IsAFolder,
}

const RCS: [Rc; 15] = [
    Rc::NoFile,
    Rc::Empty,
    Rc::Spaces,
    Rc::Plain,
    Rc::Crlf,
    Rc::NoFinalNewline,
    Rc::Bom,
    Rc::NotUtf8,
    Rc::HasTheLines,
    Rc::HasTheFirstLineOnly,
    Rc::FiveMegabytes,
    Rc::Link,
    Rc::LinkToNowhere,
    Rc::ReadOnly,
    Rc::IsAFolder,
];

impl Rc {
    fn name(self) -> &'static str {
        match self {
            Rc::NoFile => "file absent",
            Rc::Empty => "empty",
            Rc::Spaces => "spaces and newlines only",
            Rc::Plain => "the person's own rc",
            Rc::Crlf => "CRLF",
            Rc::NoFinalNewline => "no final newline",
            Rc::Bom => "BOM",
            Rc::NotUtf8 => "bytes not UTF-8",
            Rc::HasTheLines => "has the lines already",
            Rc::HasTheFirstLineOnly => "has the first line only",
            Rc::FiveMegabytes => "5 MB",
            Rc::Link => "link into dotfiles",
            Rc::LinkToNowhere => "link to nowhere",
            Rc::ReadOnly => "read-only",
            Rc::IsAFolder => "path is a folder",
        }
    }
}

fn person_rc() -> String {
    format!("# my zshrc, key {SECRET}\nexport EDITOR=vim\nalias ll='ls -l'   # long\nsource ~/.zsh/local.zsh\n")
}

fn plan_in(home: &Path) -> Plan {
    let dir = home.join(".zsh/completions");
    Plan {
        file: dir.join("_cursio"),
        rc: Some(RcLines {
            file: home.join(".zshrc"),
            lines: vec!["fpath=(~/.zsh/completions $fpath)".to_string(), "autoload -Uz compinit && compinit".to_string()],
        }),
    }
}

struct Placed {
    rc: PathBuf,
    real: PathBuf,
    link: bool,
    before: Option<Vec<u8>>,
}

fn place(state: Rc, home: &Path) -> Placed {
    let rc = home.join(".zshrc");
    let mut real = rc.clone();
    let mut link = false;
    let person = person_rc();
    let lines = plan_in(home).rc.unwrap().lines;
    let put = |bytes: &[u8]| std::fs::write(&rc, bytes).unwrap();
    match state {
        Rc::NoFile => {}
        Rc::Empty => put(b""),
        Rc::Spaces => put(b"\n\n  \n"),
        Rc::Plain => put(person.as_bytes()),
        Rc::Crlf => put(person.replace('\n', "\r\n").as_bytes()),
        Rc::NoFinalNewline => put(person.trim_end().as_bytes()),
        Rc::Bom => put(format!("\u{feff}{person}").as_bytes()),
        Rc::NotUtf8 => {
            let mut bytes = person.clone().into_bytes();
            bytes.extend_from_slice(b"# caf\xe9\n");
            put(&bytes);
        }
        Rc::HasTheLines => put(format!("{person}\n{}\n{}\n", lines[0], lines[1]).as_bytes()),
        Rc::HasTheFirstLineOnly => put(format!("{person}{}\n", lines[0]).as_bytes()),
        Rc::FiveMegabytes => put(format!("{person}# {}\n", "x".repeat(5_000_000)).as_bytes()),
        Rc::Link => {
            let theirs = home.join("dotfiles").join("zshrc");
            std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
            std::fs::write(&theirs, person.as_bytes()).unwrap();
            symlink(&theirs, &rc).unwrap();
            real = theirs;
            link = true;
        }
        Rc::LinkToNowhere => {
            let nowhere = home.join("dotfiles").join("gone").join("zshrc");
            symlink(&nowhere, &rc).unwrap();
            real = nowhere;
            link = true;
        }
        Rc::ReadOnly => {
            put(person.as_bytes());
            crate::os_fs::set_mode(&rc, 0o444).unwrap();
        }
        Rc::IsAFolder => std::fs::create_dir_all(&rc).unwrap(),
    }
    let before = std::fs::read(&rc).ok();
    Placed { rc, real, link, before }
}

/// What `cursio completions install --yes` comes to for the plan: the words it said, and whether it failed.
fn install(home: &Path) -> Told {
    let plan = plan_in(home);
    let mut said = Vec::new();
    let done = put_in_place(Shell::Zsh, &plan, true, &mut std::io::empty(), &mut said);
    let lines: Vec<String> = String::from_utf8_lossy(&said).lines().map(str::to_string).collect();
    (lines, done.err())
}

fn exercise(state: Rc) -> Broken {
    let scratch = Scratch::new("agent-files-rc");
    let home = scratch.create().to_path_buf();
    let placed = place(state, &home);
    let mut broken = Broken::default();
    let rc_bytes = || std::fs::read(&placed.rc).ok();

    let start = snapshot(&home);
    let inst1 = install(&home);
    let after1 = snapshot(&home);
    let bytes1 = rc_bytes();
    let inst2 = install(&home);
    let after2 = snapshot(&home);
    broken.words("install", &inst1);
    broken.words("install again", &inst2);
    let installed = inst1.1.is_none();

    match state {
        Rc::IsAFolder => {
            broken.ask("f", !installed, || "said it added to a folder".into());
            // The script is written first, and is Cursio's own: what is the person's is the rc file.
            let mut without_script = after1.clone();
            without_script.retain(|name, _| !name.contains(".zsh"));
            let mut start_without = start.clone();
            start_without.retain(|name, _| !name.contains(".zsh"));
            broken.ask("f", without_script == start_without, || "the rc path that cannot be read was changed".into());
        }
        Rc::ReadOnly | Rc::LinkToNowhere => {
            broken.ask("f", installed || bytes1 == placed.before, || "a refused install changed the rc file".into());
        }
        _ => {
            broken.ask("f", installed, || format!("refused an rc file it can add to: {:?}", inst1.1));
        }
    }
    if installed {
        // (b) the second one adds nothing (the script is the same file, whole)
        broken.ask("b", inst2.1.is_none() && after2 == after1, || "a second install changed something".into());
        // (d) what the person had is the first part of what is there now, to the byte
        if let (Some(before), Some(after)) = (&placed.before, &bytes1) {
            broken.ask("d", after.starts_with(before), || "what the person had is not the first part of the rc file any more".into());
        }
        let lines = plan_in(&home).rc.unwrap().lines;
        let text = String::from_utf8_lossy(&bytes1.clone().unwrap_or_default()).into_owned();
        broken.ask("k", lines.iter().all(|line| text.lines().any(|have| have.trim() == line)), || "the lines are not in the rc file after install".into());
        // each line once, by the second install too
        let twice = lines.iter().any(|line| text.lines().filter(|have| have.trim() == line).count() > 1);
        broken.ask("b", !twice || matches!(state, Rc::HasTheFirstLineOnly), || "a line of Cursio's is in the rc file twice".into());
        if placed.link {
            let still = std::fs::symlink_metadata(&placed.rc).is_ok_and(|meta| meta.file_type().is_symlink());
            broken.ask("e", still, || "the link was replaced by a file".into());
            broken.ask("e", std::fs::read(&placed.real).ok() == bytes1, || "the target of the link has not the lines".into());
        }
        let names: Vec<String> = [placed.rc.parent(), placed.real.parent()]
            .into_iter()
            .flatten()
            .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>())
            .filter(|name| name.contains(".cursio-new") || name.ends_with(".tmp") || name.ends_with(".part"))
            .collect();
        broken.ask("h", names.is_empty(), || format!("left {names:?}"));
    }
    broken
}

#[test]
fn zsh_rc_file_against_every_state() {
    let mut matrix = Matrix::new("completions rc");
    for state in RCS {
        if matches!(state, Rc::Link | Rc::LinkToNowhere) && !links_allowed() {
            eprintln!("CELL completions-rc | {} | NOT RUN: no right to make a symbolic link here", state.name());
            continue;
        }
        let size = if state == Rc::FiveMegabytes { 5_000_000 } else { 4_000 };
        let times = if state == Rc::FiveMegabytes { 14 } else { 3 };
        matrix.cell_costing(state.name(), size, 1, times, || {
            let broken = exercise(state);
            let said = broken.0.iter().map(|(ask, why)| format!("{ask}: {why}")).collect::<Vec<_>>().join(" ; ");
            eprintln!("CELL completions-rc | {} | {said}", state.name());
            if broken.0.is_empty() { Ok(()) } else { Err(said) }
        });
    }
    matrix.end();
}

/// The states of the script that `cursio completions install` writes (`~/.zsh/completions/_cursio`, a file of Cursio's own that the
/// shell reads each time it starts) and of the folder it goes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Script {
    NoFolder,
    FolderThere,
    Older,
    Same,
    Link,
    LinkToNowhere,
    FileReadOnly,
    FolderReadOnly,
    FolderIsAFile,
    ParentIsAFile,
    PathIsAFolder,
}

const SCRIPTS: [Script; 11] = [
    Script::NoFolder,
    Script::FolderThere,
    Script::Older,
    Script::Same,
    Script::Link,
    Script::LinkToNowhere,
    Script::FileReadOnly,
    Script::FolderReadOnly,
    Script::FolderIsAFile,
    Script::ParentIsAFile,
    Script::PathIsAFolder,
];

impl Script {
    fn name(self) -> &'static str {
        match self {
            Script::NoFolder => "no folder",
            Script::FolderThere => "folder there, no script",
            Script::Older => "an older script",
            Script::Same => "the same script",
            Script::Link => "link into dotfiles",
            Script::LinkToNowhere => "link to nowhere",
            Script::FileReadOnly => "script read-only",
            Script::FolderReadOnly => "folder read-only",
            Script::FolderIsAFile => "the folder is a file",
            Script::ParentIsAFile => "the folder above is a file",
            Script::PathIsAFolder => "the script is a folder",
        }
    }

    /// The states in which nothing can be written, and that must be told in one line and leave the rc file alone.
    fn is_refused(self) -> bool {
        // A script with the read-only attribute is put over on a Unix (the folder's right counts) and is refused on Windows, where a rename
        // over such a file is told `access denied` (`os_fs::rename_over`, which says it in words after a second of trying).
        matches!(self, Script::FolderReadOnly | Script::FolderIsAFile | Script::ParentIsAFile | Script::PathIsAFolder) || (self == Script::FileReadOnly && cfg!(windows))
    }
}

/// The script as a clean home gets it, which is what every state must come to.
fn the_script() -> Vec<u8> {
    let scratch = Scratch::new("agent-files-script-reference");
    let home = scratch.create().to_path_buf();
    let told = install(&home);
    assert!(told.1.is_none(), "{told:?}");
    std::fs::read(plan_in(&home).file).unwrap()
}

fn exercise_script(state: Script, reference: &[u8]) -> Broken {
    let scratch = Scratch::new("agent-files-script");
    let home = scratch.create().to_path_buf();
    let file = plan_in(&home).file;
    let dir = file.parent().unwrap().to_path_buf();
    let mut real = file.clone();
    let mut link = false;
    match state {
        Script::NoFolder => {}
        Script::FolderThere => std::fs::create_dir_all(&dir).unwrap(),
        Script::Older => {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&file, "#compdef cursio\n# an older script\n").unwrap();
        }
        Script::Same => {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&file, reference).unwrap();
        }
        Script::Link => {
            let theirs = home.join("dotfiles").join("_cursio");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
            std::fs::write(&theirs, "#compdef cursio\n# an older script\n").unwrap();
            symlink(&theirs, &file).unwrap();
            real = theirs;
            link = true;
        }
        Script::LinkToNowhere => {
            let nowhere = home.join("dotfiles").join("gone").join("_cursio");
            std::fs::create_dir_all(&dir).unwrap();
            symlink(&nowhere, &file).unwrap();
            real = nowhere;
            link = true;
        }
        Script::FileReadOnly => {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&file, "#compdef cursio\n# an older script\n").unwrap();
            crate::os_fs::set_mode(&file, 0o444).unwrap();
        }
        Script::FolderReadOnly => {
            std::fs::create_dir_all(&dir).unwrap();
            crate::os_fs::set_mode(&dir, 0o555).unwrap();
        }
        Script::FolderIsAFile => {
            std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
            std::fs::write(&dir, "not a folder\n").unwrap();
        }
        Script::ParentIsAFile => std::fs::write(dir.parent().unwrap(), "not a folder\n").unwrap(),
        Script::PathIsAFolder => std::fs::create_dir_all(&file).unwrap(),
    }
    let mut broken = Broken::default();
    let start = snapshot(&home);
    let inst1 = install(&home);
    let after1 = snapshot(&home);
    let script1 = std::fs::read(&file).ok();
    let inst2 = install(&home);
    let after2 = snapshot(&home);
    broken.words("install", &inst1);
    broken.words("install again", &inst2);
    let installed = inst1.1.is_none();
    let rc = home.join(".zshrc");

    // a read-only folder that the test made is set free again, so that the scratch folder can be taken away
    if state == Script::FolderReadOnly {
        crate::os_fs::set_mode(&dir, 0o755).unwrap();
    }
    if state.is_refused() {
        broken.ask("f", !installed, || "said it wrote a script where nothing can be written".into());
        broken.ask("f", !rc.exists(), || "the rc file was added to though the script was not written".into());
        broken.ask("f", after1 == start, || "a refused install changed what was there".into());
    } else {
        broken.ask("f", installed, || format!("refused a script that it can write: {:?}", inst1.1));
    }
    if state == Script::LinkToNowhere {
        // `atomic_file::write` goes through a link to where it points, and makes the file there (the writers of the settings refuse such a link)
        let made = real.exists();
        let still = std::fs::symlink_metadata(&file).is_ok_and(|meta| meta.file_type().is_symlink());
        broken.note("n-dangling", "f", installed && made && still, || {
            format!("a link to nowhere is not refused: install went on (still a link: {still}, the script is where the link points: {made})")
        });
    }
    if installed {
        broken.ask("k", script1.as_deref() == Some(reference), || "the script is not the one that a clean home gets".into());
        broken.ask("b", inst2.1.is_none() && after2 == after1, || "a second install changed something".into());
        if link {
            let still = std::fs::symlink_metadata(&file).is_ok_and(|meta| meta.file_type().is_symlink());
            broken.ask("e", still, || "the link was replaced by a file".into());
            broken.ask("e", std::fs::read(&real).ok().as_deref() == Some(reference), || "the target of the link has not the script".into());
        }
        let names: Vec<String> = [file.parent(), real.parent()]
            .into_iter()
            .flatten()
            .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>())
            .filter(|name| name.contains(".cursio-new") || name.ends_with(".tmp") || name.ends_with(".part"))
            .collect();
        broken.ask("h", names.is_empty(), || format!("left {names:?}"));
    }
    broken
}

#[test]
fn zsh_completion_script_against_every_state() {
    let reference = the_script();
    let mut matrix = Matrix::new("completions script");
    for state in SCRIPTS {
        if matches!(state, Script::Link | Script::LinkToNowhere) && !links_allowed() {
            eprintln!("CELL completions-script | {} | NOT RUN: no right to make a symbolic link here", state.name());
            continue;
        }
        if state == Script::FolderReadOnly && cfg!(windows) {
            // The read-only attribute of a folder is not kept by Windows as a bar to making files in it: there is no such state there.
            eprintln!("CELL completions-script | {} | NOT RUN: a folder cannot be made read-only on Windows", state.name());
            continue;
        }
        matrix.cell_costing(state.name(), 4_000, 1, 3, || {
            exercise_script(state, &reference).verdict("completions-script", state.name(), "")
        });
    }
    matrix.end();
}
