//! Tests only: the two agents that load a file of their own, which is Cursio's WHOLE (pi's `extensions/cursio.ts` and OpenCode's
//! `plugins/cursio.js`, known for Cursio's by `cursio-extension:` in the first three lines), against the states a file at that place can be
//! found in. Nothing in it is parsed and written again, so the asks are about whose the file is: Cursio's own is replaced and taken away,
//! and any other is left where it is.

use crate::os_fs::symlink;
use std::path::PathBuf;

use super::states::*;
use crate::install::Hooked;
use crate::plugins::Which;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ext {
    NoFolder,
    NoFile,
    Empty,
    Spaces,
    OursCurrent,
    OursOlder,
    OursEdited,
    /// Somebody else's file of that name.
    Foreign,
    /// Cursio's line is the fourth: a licence header of someone's before it.
    MarkerOnFourthLine,
    Crlf,
    Bom,
    FiveMegabytes,
    NotUtf8,
    LinkToOlder,
    LinkToNowhere,
    ReadOnlyOlder,
    IsAFolder,
}

const EXTS: [Ext; 17] = [
    Ext::NoFolder,
    Ext::NoFile,
    Ext::Empty,
    Ext::Spaces,
    Ext::OursCurrent,
    Ext::OursOlder,
    Ext::OursEdited,
    Ext::Foreign,
    Ext::MarkerOnFourthLine,
    Ext::Crlf,
    Ext::Bom,
    Ext::FiveMegabytes,
    Ext::NotUtf8,
    Ext::LinkToOlder,
    Ext::LinkToNowhere,
    Ext::ReadOnlyOlder,
    Ext::IsAFolder,
];

impl Ext {
    fn name(self) -> &'static str {
        match self {
            Ext::NoFolder => "folder absent",
            Ext::NoFile => "file absent",
            Ext::Empty => "empty",
            Ext::Spaces => "spaces and newlines only",
            Ext::OursCurrent => "ours, current",
            Ext::OursOlder => "ours, an older Cursio's",
            Ext::OursEdited => "ours, edited by hand",
            Ext::Foreign => "somebody else's file",
            Ext::MarkerOnFourthLine => "somebody else's header, ours on line 4",
            Ext::Crlf => "ours, CRLF",
            Ext::Bom => "ours, BOM",
            Ext::FiveMegabytes => "ours, 5 MB",
            Ext::NotUtf8 => "bytes not UTF-8",
            Ext::LinkToOlder => "link to an older one in another folder",
            Ext::LinkToNowhere => "link to nowhere",
            Ext::ReadOnlyOlder => "ours, older, read-only",
            Ext::IsAFolder => "path is a folder",
        }
    }
}

const OLDER: &str = "// cursio-extension: 0\nexport default function () {}\n";
const SOMEBODY_ELSES: &str = "export default function () { /* mine */ }\n";

struct Placed {
    folder: PathBuf,
    path: PathBuf,
    real: PathBuf,
    link: bool,
    before: Option<Vec<u8>>,
}

fn place(which: Which, state: Ext, home: &std::path::Path) -> Placed {
    let folder = which.default_folder_in(home);
    let path = which.file_in(&folder);
    let mut real = path.clone();
    let mut link = false;
    let source = which.source();
    let put = |bytes: &[u8]| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
    };
    match state {
        Ext::NoFolder => {}
        Ext::NoFile => std::fs::create_dir_all(&folder).unwrap(),
        Ext::Empty => put(b""),
        Ext::Spaces => put(b"  \n\n"),
        Ext::OursCurrent => put(source.as_bytes()),
        Ext::OursOlder => put(OLDER.as_bytes()),
        Ext::OursEdited => put(format!("{source}\n// a line of my own, key {SECRET}\n").as_bytes()),
        Ext::Foreign => put(format!("{SOMEBODY_ELSES}// {SECRET}\n").as_bytes()),
        Ext::MarkerOnFourthLine => put(format!("// licence\n// of\n// somebody\n{OLDER}").as_bytes()),
        Ext::Crlf => put(source.replace('\n', "\r\n").as_bytes()),
        Ext::Bom => put(format!("\u{feff}{source}").as_bytes()),
        Ext::FiveMegabytes => put(format!("{OLDER}// {}\n", "x".repeat(5_000_000)).as_bytes()),
        Ext::NotUtf8 => {
            let mut bytes = OLDER.as_bytes().to_vec();
            bytes.extend_from_slice(&[b'/', b'/', b' ', 0xe9, 0xff, b'\n']);
            put(&bytes);
        }
        Ext::LinkToOlder => {
            let theirs = home.join("dotfiles").join(format!("{}-cursio-extension", which.word()));
            std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
            std::fs::write(&theirs, OLDER).unwrap();
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            symlink(&theirs, &path).unwrap();
            real = theirs;
            link = true;
        }
        Ext::LinkToNowhere => {
            let nowhere = home.join("dotfiles").join("gone").join("cursio-extension");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            symlink(&nowhere, &path).unwrap();
            real = nowhere;
            link = true;
        }
        Ext::ReadOnlyOlder => {
            put(OLDER.as_bytes());
            crate::os_fs::set_mode(&path, 0o444).unwrap();
        }
        Ext::IsAFolder => std::fs::create_dir_all(&path).unwrap(),
    }
    let before = std::fs::read(&path).ok();
    Placed { folder, path, real, link, before }
}

fn exercise(which: Which, state: Ext) -> (Broken, String) {
    let scratch = Scratch::new("agent-files-ext");
    let home = scratch.create().to_path_buf();
    let placed = place(which, state, &home);
    let writer = vendor(which.word());
    let mut broken = Broken::default();

    let start = snapshot(&home);
    let hooked0 = writer.is_installed_in(&placed.folder);
    let status0 = writer.install_or_remove_in(&placed.folder, "status", false, false);
    let dry = writer.install_or_remove_in(&placed.folder, "install", true, false);
    let after_dry = snapshot(&home);
    let inst1 = writer.install_or_remove_in(&placed.folder, "install", false, false);
    let after1 = snapshot(&home);
    let bytes1 = std::fs::read(&placed.path).ok();
    // what is true of the files right after the first install, asked now: a later verb takes the file away
    let link1 = link_facts(&placed.path, &placed.real);
    let left1 = leftovers_in(&placed.path);
    let hooked1 = writer.is_installed_in(&placed.folder);
    let inst2 = writer.install_or_remove_in(&placed.folder, "install", false, false);
    let after2 = snapshot(&home);
    let uninst = writer.install_or_remove_in(&placed.folder, "uninstall", false, false);
    let after3 = snapshot(&home);
    let target3 = std::fs::read(&placed.real).ok();
    let hooked3 = writer.is_installed_in(&placed.folder);
    let uninst2 = writer.install_or_remove_in(&placed.folder, "uninstall", false, false);
    let after4 = snapshot(&home);

    for (what, told) in [("status", &status0), ("dry run", &dry), ("install", &inst1), ("install again", &inst2), ("uninstall", &uninst), ("uninstall again", &uninst2)] {
        broken.words(what, told);
    }
    broken.ask("j", after_dry == start, || "a dry run changed something".into());
    if dry.1.is_some() != inst1.1.is_some() {
        broken.note("n-dry", "j", matches!(state, Ext::LinkToNowhere) || (cfg!(windows) && state == Ext::ReadOnlyOlder), || {
            format!("dry run said {:?}, the real install said {:?}", dry.1, inst1.1.as_ref().map(|words| words.replace(&home.display().to_string(), "~")))
        });
    }

    let installed = inst1.1.is_none();
    let outcome = if installed { "installed".to_string() } else { format!("refused: {}", inst1.1.clone().unwrap_or_default().replace(&home.display().to_string(), "~")) };
    let theirs = matches!(state, Ext::Foreign | Ext::MarkerOnFourthLine | Ext::Empty | Ext::Spaces);
    let unreadable = matches!(state, Ext::NotUtf8 | Ext::IsAFolder);
    if theirs || unreadable {
        // (d), (f): not Cursio's, or not readable: it is where it was, and the three ways of asking say the same
        broken.ask("f", !installed, || "install put its extension over a file that is not its own".into());
        broken.ask("f", after1 == start && after3 == start, || "a refused change changed something".into());
        broken.ask("f", matches!(hooked0.0, Hooked::Unreadable(_)), || format!("status says {:?} of a file that install refuses", hooked0.0));
        broken.ask("f", uninst.1.is_some(), || "uninstall said nothing was wrong with a file that is not its own".into());
    } else if state == Ext::LinkToNowhere {
        // a link to nowhere reads as no file (the same way as it does for a settings file, which refuses to write it)
        broken.ask("f", installed || after1 == start, || "a refused install changed something".into());
    } else if state == Ext::ReadOnlyOlder && cfg!(windows) {
        // A rename over a file with the read-only attribute is refused by Windows (a Unix puts the new file over it): it is told in words
        // after a second of trying, and nothing is changed.
        broken.ask("f", installed || after1 == start, || "a refused install changed something".into());
        broken.note("n-readonly", "f", true, || "an extension of its own that is read-only is refused on Windows, in words, after a second of trying".into());
    } else {
        broken.ask("f", installed, || format!("refused its own file: {:?}", inst1.1));
        broken.ask("f", !matches!(hooked0.0, Hooked::Unreadable(_)), || format!("status says {:?} of what is its own", hooked0.0));
    }
    if installed {
        broken.ask("k", matches!(hooked1.0, Hooked::Yes), || format!("status after install says {:?}", hooked1.0));
        broken.ask("k", bytes1.as_deref() == Some(which.source().as_bytes()), || "the file is not the extension after install".into());
        broken.ask("b", inst2.1.is_none() && after2 == after1, || "a second install changed something".into());
        broken.ask("h", left1.is_empty(), || format!("left {:?}", left1));
        if placed.link && state != Ext::LinkToNowhere {
            broken.ask("e", link1.still_a_link, || "the link was replaced by a file".into());
            broken.ask("e", link1.target == bytes1, || "the target of the link has not the extension".into());
        }
        if state == Ext::LinkToNowhere {
            // a link to nowhere is a place that nothing is at; a settings file at such a link is refused ("is a link to a file that is not there")
            broken.ask("e", link1.still_a_link || bytes1.as_deref() == Some(which.source().as_bytes()), || "the extension is nowhere after install".into());
            broken.note("n-dangling", "e", true, || {
                format!(
                    "a link to nowhere is not refused: install went on (still a link: {}, the extension is where the link points: {})",
                    link1.still_a_link,
                    link1.target.as_deref() == Some(which.source().as_bytes())
                )
            });
        }
        if state == Ext::OursOlder || state == Ext::LinkToOlder || state == Ext::ReadOnlyOlder {
            broken.ask("g", matches!(hooked0.0, Hooked::Old), || format!("status says {:?} of an older extension", hooked0.0));
            broken.ask("g", status0.0.iter().any(|line| line.contains("older")), || format!("the status verb says {:?} of an older extension", status0.0));
        }
        if state == Ext::ReadOnlyOlder {
            // the settings writers refuse a file that is read-only ("make it writable"); this one is Cursio's own whole file and is put over
            broken.note("n-readonly", "d", true, || "an older extension that its owner made read-only was replaced; a settings file in the same state is refused".into());
        }
        if state == Ext::OursEdited && bytes1.as_deref() != placed.before.as_deref() {
            broken.note("n-edit", "d", true, || format!("a file with Cursio's marker and a line of a person's own in it is put back to the plain extension, and taken away whole by uninstall, with no copy kept (status says {:?})", hooked0.0));
        }
        if uninst.1.is_none() {
            // (c) the way back: the file is gone (a link: the link is gone and the target is left where it was)
            broken.ask("c", std::fs::symlink_metadata(&placed.path).is_err(), || "uninstall left the file".into());
            broken.ask("k", matches!(hooked3.0, Hooked::No | Hooked::NotHere), || format!("status after uninstall says {:?}", hooked3.0));
            broken.ask("b", uninst2.1.is_none() && after4 == after3, || {
                format!("a second uninstall changed something (it said {:?}; the files {})", uninst2.1, if after4 == after3 { "are as they were" } else { "are not" })
            });
            if placed.link && state != Ext::LinkToNowhere {
                broken.ask("e", target3.is_some(), || "the target of the link was taken away".into());
            }
        } else {
            broken.ask("c", false, || format!("uninstall after install: {:?}", uninst.1));
        }
    }
    (broken, outcome)
}

fn leftovers_in(path: &std::path::Path) -> Vec<String> {
    let mut names = Vec::new();
    for dir in [path.parent()].into_iter().flatten() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.contains(".cursio-new") || name.ends_with(".tmp") || name.ends_with(".part") || name.ends_with(".new") {
                names.push(name);
            }
        }
    }
    names
}

fn run_matrix(which: Which) {
    let mut matrix = Matrix::new(&format!("extension {}", which.word()));
    for state in EXTS {
        if matches!(state, Ext::LinkToOlder | Ext::LinkToNowhere) && !links_allowed() {
            eprintln!("CELL extension {} | {} | NOT RUN: no right to make a symbolic link here |", which.word(), state.name());
            continue;
        }
        let size = if state == Ext::FiveMegabytes { 5_000_000 } else { 4_000 };
        let times = if state == Ext::FiveMegabytes { 14 } else { 3 };
        matrix.cell_costing(state.name(), size, 1, times, || {
            let (broken, outcome) = exercise(which, state);
            broken.verdict(which.word(), state.name(), &outcome)
        });
    }
    matrix.end();
}

#[test]
fn pi_extension_against_every_state() {
    run_matrix(Which::Pi);
}

#[test]
fn opencode_plugin_against_every_state() {
    run_matrix(Which::OpenCode);
}

#[test]
fn an_older_extension_of_pi_is_brought_up_to_date_by_a_thread_that_starts_and_a_file_that_is_not_cursios_is_left_alone() {
    // `plugins::refresh_if_old` is what the start of a Thread of pi with tools does (`acp/cli.rs`), and the one place where Cursio brings an
    // extension up to date by itself: nothing else does, and OpenCode's is not asked at all. It finds the folder from the home of the
    // process, so it is run in a child with a home of its own.
    if let Some(folder) = child_folder() {
        let pi = Which::Pi;
        let file = pi.path();
        assert!(file.starts_with(folder.join("home")), "{file:?}");
        crate::plugins::refresh_if_old(pi);
        assert!(!pi.folder().exists(), "a folder that was not there was made");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        crate::plugins::refresh_if_old(pi);
        assert!(!file.exists(), "a file that was not there was made");
        std::fs::write(&file, "// my own extension\n").unwrap();
        crate::plugins::refresh_if_old(pi);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "// my own extension\n", "somebody else's file was changed");
        std::fs::write(&file, OLDER).unwrap();
        crate::plugins::refresh_if_old(pi);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), pi.source(), "an older extension of Cursio's was not replaced");
        assert!(matches!(crate::plugins::hooked(pi).0, Hooked::Yes), "{:?}", crate::plugins::hooked(pi));
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();
        crate::plugins::refresh_if_old(pi);
        assert_eq!(std::fs::metadata(&file).unwrap().modified().unwrap(), before, "the current extension was written again");
        return;
    }
    let scratch = Scratch::new("agent-files-refresh");
    let folder = scratch.create().to_path_buf();
    std::fs::create_dir_all(folder.join("home")).unwrap();
    run_child_with("agent_files_tests::extension_files_tests::an_older_extension_of_pi_is_brought_up_to_date_by_a_thread_that_starts_and_a_file_that_is_not_cursios_is_left_alone", &folder, &folder.join("home"), &[]);
}
