//! Tests only: dsh, the one agent whose Cursio is half in a file of the person's (a block between two comments in `cordis.patch.yml`, which is a
//! YAML list of the person's own rows) and half in a file of Cursio's (`cursio-status.mjs`), against the states that the patch file can be
//! found in. The block is what makes the way back exact, so the ask of the cell is byte for byte where the file is a plain list.

use crate::os_fs::symlink;
use std::path::PathBuf;

use super::states::*;
use crate::install::Hooked;
use crate::plugins::dsh::{PATCH_FILE, PLUGIN, PLUGIN_FILE};
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Patch {
    NoFolder,
    NoFile,
    Empty,
    Spaces,
    CommentsOnly,
    Rows,
    RowsIndented,
    EmptyList,
    FlowList,
    Mapping,
    Crlf,
    NoFinalNewline,
    Bom,
    Tabs,
    TwoDocuments,
    OursCurrent,
    OursOlderPlugin,
    OursTwice,
    BeginWithoutEnd,
    ForeignPlugin,
    PluginOnly,
    FiveMegabytes,
    NotUtf8,
    Link,
    LinkToNowhere,
    ReadOnly,
    IsAFolder,
}

const PATCHES: [Patch; 27] = [
    Patch::NoFolder,
    Patch::NoFile,
    Patch::Empty,
    Patch::Spaces,
    Patch::CommentsOnly,
    Patch::Rows,
    Patch::RowsIndented,
    Patch::EmptyList,
    Patch::FlowList,
    Patch::Mapping,
    Patch::Crlf,
    Patch::NoFinalNewline,
    Patch::Bom,
    Patch::Tabs,
    Patch::TwoDocuments,
    Patch::OursCurrent,
    Patch::OursOlderPlugin,
    Patch::OursTwice,
    Patch::BeginWithoutEnd,
    Patch::ForeignPlugin,
    Patch::PluginOnly,
    Patch::FiveMegabytes,
    Patch::NotUtf8,
    Patch::Link,
    Patch::LinkToNowhere,
    Patch::ReadOnly,
    Patch::IsAFolder,
];

impl Patch {
    fn name(self) -> &'static str {
        match self {
            Patch::NoFolder => "folder absent",
            Patch::NoFile => "patch file absent",
            Patch::Empty => "empty",
            Patch::Spaces => "spaces and newlines only",
            Patch::CommentsOnly => "comments only",
            Patch::Rows => "a list of rows",
            Patch::RowsIndented => "a list, indented",
            Patch::EmptyList => "[]",
            Patch::FlowList => "a list in flow style",
            Patch::Mapping => "a mapping, not a list",
            Patch::Crlf => "CRLF",
            Patch::NoFinalNewline => "no final newline",
            Patch::Bom => "BOM",
            Patch::Tabs => "indent with tabs",
            Patch::TwoDocuments => "two YAML documents",
            Patch::OursCurrent => "ours, current",
            Patch::OursOlderPlugin => "ours, the plugin is an older one",
            Patch::OursTwice => "ours, the block twice",
            Patch::BeginWithoutEnd => "the block begins and does not end",
            Patch::ForeignPlugin => "the plugin's name is somebody else's file",
            Patch::PluginOnly => "the plugin only, no block",
            Patch::FiveMegabytes => "5 MB",
            Patch::NotUtf8 => "bytes not UTF-8",
            Patch::Link => "link to a list in another folder",
            Patch::LinkToNowhere => "link to nowhere",
            Patch::ReadOnly => "read-only",
            Patch::IsAFolder => "path is a folder",
        }
    }

    /// The patch file cannot be added to without rewriting it, or cannot be read: it is left alone, with words.
    fn is_refused(self) -> bool {
        // A Windows reads the mark in front of the text off (`os_fs::read_text`): a patch file that has one is read, added to, and written without it.
        (self == Patch::Bom && !cfg!(windows))
            || matches!(
                self,
                Patch::FlowList | Patch::Mapping | Patch::Tabs | Patch::TwoDocuments | Patch::OursTwice | Patch::BeginWithoutEnd | Patch::ForeignPlugin | Patch::NotUtf8 | Patch::IsAFolder
            )
    }
}

fn rows() -> String {
    format!(
        "# my dsh patches, key {SECRET}\n\
         - set:\n\
         \x20   model: \"deepseek-chat\"\n\
         \n\
         # a second row\n\
         - insert:\n\
         \x20   - id: mine\n\
         \x20     name: ./mine.mjs\n"
    )
}

struct Dsh {
    folder: PathBuf,
    patch: PathBuf,
    real: PathBuf,
    link: bool,
    /// What the person's patch file was: the way back is this, to the byte, where the file is a plain list.
    wanted: Option<String>,
}

fn place(state: Patch, home: &std::path::Path) -> Dsh {
    let folder = home.join(".dsh");
    let patch = folder.join(PATCH_FILE);
    let plugin = folder.join(PLUGIN_FILE);
    let mut real = patch.clone();
    let mut link = false;
    let base = rows();
    let put = |bytes: &[u8]| {
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&patch, bytes).unwrap();
    };
    let mut wanted = Some(base.clone());
    let ours_block = |text: &str| crate::plugins::dsh::add(Some(text)).unwrap().unwrap();
    match state {
        Patch::NoFolder => wanted = None,
        Patch::NoFile => {
            std::fs::create_dir_all(&folder).unwrap();
            wanted = None;
        }
        Patch::Empty => {
            put(b"");
            wanted = Some(String::new());
        }
        Patch::Spaces => {
            put(b"\n  \n");
            wanted = Some("\n  \n".into());
        }
        Patch::CommentsOnly => {
            put(b"# nothing yet\n");
            wanted = Some("# nothing yet\n".into());
        }
        Patch::Rows => put(base.as_bytes()),
        Patch::RowsIndented => {
            let text = base.lines().map(|line| if line.is_empty() { String::new() } else { format!("  {line}") }).collect::<Vec<_>>().join("\n") + "\n";
            put(text.as_bytes());
            wanted = Some(text);
        }
        Patch::EmptyList => {
            put(b"[]\n");
            wanted = Some("[]\n".into());
        }
        Patch::FlowList => {
            let text = "[ { set: { model: x } } ]\n".to_string();
            put(text.as_bytes());
            wanted = Some(text);
        }
        Patch::Mapping => {
            let text = "model: x\n".to_string();
            put(text.as_bytes());
            wanted = Some(text);
        }
        Patch::Crlf => {
            let text = base.replace('\n', "\r\n");
            put(text.as_bytes());
            wanted = Some(text);
        }
        Patch::NoFinalNewline => {
            let text = base.trim_end().to_string();
            put(text.as_bytes());
            wanted = Some(text);
        }
        Patch::Bom => {
            let text = format!("\u{feff}{base}");
            put(text.as_bytes());
            wanted = Some(if cfg!(windows) { base.clone() } else { text });
        }
        Patch::Tabs => {
            let text = "-\tset: x\n".to_string();
            put(text.as_bytes());
            wanted = Some(text);
        }
        Patch::TwoDocuments => {
            let text = format!("---\n{base}---\n{base}");
            put(text.as_bytes());
            wanted = Some(text);
        }
        Patch::OursCurrent => {
            put(ours_block(&base).as_bytes());
            std::fs::write(&plugin, PLUGIN).unwrap();
        }
        Patch::OursOlderPlugin => {
            put(ours_block(&base).as_bytes());
            std::fs::write(&plugin, "// cursio-extension: 0\nold\n").unwrap();
        }
        Patch::OursTwice => {
            let once = ours_block(&base);
            let twice = format!("{once}\n{}", crate::plugins::dsh::block());
            put(twice.as_bytes());
            wanted = None;
        }
        Patch::BeginWithoutEnd => {
            let text = format!("{base}\n# cursio-dsh begin: stays\n");
            put(text.as_bytes());
            wanted = None;
        }
        Patch::ForeignPlugin => {
            put(base.as_bytes());
            std::fs::write(&plugin, "export default function () { /* somebody's */ }\n").unwrap();
        }
        Patch::PluginOnly => {
            put(base.as_bytes());
            std::fs::write(&plugin, PLUGIN).unwrap();
        }
        Patch::FiveMegabytes => {
            let text = format!("{base}# {}\n", "x".repeat(5_000_000));
            put(text.as_bytes());
            wanted = Some(text);
        }
        Patch::NotUtf8 => {
            let mut bytes = base.clone().into_bytes();
            bytes.extend_from_slice(&[b'#', b' ', 0xe9, 0xff, b'\n']);
            put(&bytes);
            wanted = None;
        }
        Patch::Link => {
            let theirs = home.join("dotfiles").join("cordis.patch.yml");
            std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
            std::fs::write(&theirs, base.as_bytes()).unwrap();
            std::fs::create_dir_all(&folder).unwrap();
            symlink(&theirs, &patch).unwrap();
            real = theirs;
            link = true;
        }
        Patch::LinkToNowhere => {
            let nowhere = home.join("dotfiles").join("gone").join("cordis.patch.yml");
            std::fs::create_dir_all(&folder).unwrap();
            symlink(&nowhere, &patch).unwrap();
            real = nowhere;
            link = true;
            wanted = None;
        }
        Patch::ReadOnly => {
            put(base.as_bytes());
            crate::os_fs::set_mode(&patch, 0o444).unwrap();
        }
        Patch::IsAFolder => {
            std::fs::create_dir_all(&patch).unwrap();
            wanted = None;
        }
    }
    if matches!(state, Patch::OursCurrent | Patch::OursOlderPlugin) {
        wanted = Some(base);
    }
    Dsh { folder, patch, real, link, wanted }
}

fn exercise(state: Patch) -> (Broken, String) {
    let scratch = Scratch::new("agent-files-dsh");
    let home = scratch.create().to_path_buf();
    let dsh = place(state, &home);
    let writer = vendor("dsh");
    let plugin = dsh.folder.join(PLUGIN_FILE);
    let mut broken = Broken::default();

    let start = snapshot(&home);
    let hooked0 = writer.is_installed_in(&dsh.folder);
    let status0 = writer.install_or_remove_in(&dsh.folder, "status", false, false);
    let dry = writer.install_or_remove_in(&dsh.folder, "install", true, false);
    let after_dry = snapshot(&home);
    let inst1 = writer.install_or_remove_in(&dsh.folder, "install", false, false);
    let after1 = snapshot(&home);
    let patch1 = std::fs::read(&dsh.patch).ok();
    // what is true of the files right after the first install, asked now: a later verb takes the plugin away again
    let plugin1 = std::fs::read_to_string(&plugin).ok();
    let link1 = link_facts(&dsh.patch, &dsh.real);
    let left1 = leftovers(&dsh.folder, &dsh.real);
    let hooked1 = writer.is_installed_in(&dsh.folder);
    let inst2 = writer.install_or_remove_in(&dsh.folder, "install", false, false);
    let after2 = snapshot(&home);
    let uninst = writer.install_or_remove_in(&dsh.folder, "uninstall", false, false);
    let after3 = snapshot(&home);
    let patch3 = std::fs::read(&dsh.patch).ok();
    let link3 = link_facts(&dsh.patch, &dsh.real);
    let plugin3 = plugin.exists();
    let hooked3 = writer.is_installed_in(&dsh.folder);
    let uninst2 = writer.install_or_remove_in(&dsh.folder, "uninstall", false, false);
    let after4 = snapshot(&home);

    for (what, told) in [("status", &status0), ("dry run", &dry), ("install", &inst1), ("install again", &inst2), ("uninstall", &uninst), ("uninstall again", &uninst2)] {
        broken.words(what, told);
    }
    broken.ask("j", after_dry == start, || "a dry run changed something".into());
    if dry.1.is_some() != inst1.1.is_some() {
        broken.ask("j", false, || format!("dry run said {:?}, the real install said {:?}", dry.1, inst1.1));
    }
    if state == Patch::Bom && cfg!(windows) {
        broken.note("n-mark", "f", true, || "a patch file that begins with a byte-order mark is read without it, and written without it, on Windows (`os_fs::read_text`)".into());
    }
    let installed = inst1.1.is_none();
    let outcome = if installed { "installed".to_string() } else { format!("refused: {}", inst1.1.clone().unwrap_or_default().replace(&home.display().to_string(), "~")) };

    if state.is_refused() {
        broken.ask("f", !installed, || "installed into a file it cannot add to whole".into());
        broken.ask("f", after1 == start, || "a refused install changed something (nothing is to be written at all)".into());
        if !matches!(hooked0.0, Hooked::Unreadable(_)) {
            // status looks for Cursio's block and says `No` where there is none; install also asks whether it could add one. A pinned fact
            // (`dsh_leaves_a_patch_file_it_cannot_add_to...` in `vendors/dsh.rs`), and what a person is told: it waits for the owner.
            broken.note("n-status", "f", state.status_is_quiet(), || format!("status says {:?} of a patch file that install refuses", hooked0.0));
        }
        broken.ask("f", uninst.1.is_some() || after3 == start, || "uninstall changed what it could not read".into());
    } else if matches!(state, Patch::ReadOnly | Patch::LinkToNowhere) {
        broken.ask("f", !installed, || "installed into a patch file that cannot be written".into());
        broken.ask("f", after1 == start, || "a refused install left something behind (nothing is to be written at all)".into());
    } else {
        broken.ask("f", installed, || format!("refused a patch file it can add to: {:?}", inst1.1));
        broken.ask("f", !matches!(hooked0.0, Hooked::Unreadable(_)), || format!("status says {:?} of a file that can be read", hooked0.0));
    }
    if installed {
        broken.ask("k", matches!(hooked1.0, Hooked::Yes), || format!("status after install says {:?}", hooked1.0));
        broken.ask("b", inst2.1.is_none() && after2 == after1, || "a second install changed something".into());
        broken.ask("h", left1.is_empty(), || format!("left {:?}", left1));
        broken.ask("k", plugin1.as_deref() == Some(PLUGIN), || "the plugin is not there whole".into());
        if let (Some(wanted), Some(after)) = (&dsh.wanted, &patch1) {
            // (d) what the person had is the first part of the file, to the byte (a `[]` is the one row that is replaced, and a text of nothing
            // but spaces is not kept: the block is the whole file)
            if state != Patch::EmptyList {
                let after = String::from_utf8_lossy(after).into_owned();
                let kept = after.starts_with(wanted.as_str()) || state.has_block_already();
                if !kept {
                    broken.note("n-style", "d", state == Patch::Spaces, || "a patch file of nothing but spaces and blank lines is not kept: the block is the whole file".into());
                }
            }
        }
        if dsh.link {
            broken.ask("e", link1.still_a_link, || "the link was replaced by a file".into());
            broken.ask("e", link1.target == patch1, || "the target of the link has not the block".into());
        }
        if state == Patch::OursOlderPlugin {
            // (g)
            broken.ask("g", matches!(hooked0.0, Hooked::Old), || format!("status says {:?} of an older plugin", hooked0.0));
        }
        if uninst.1.is_none() {
            match (&dsh.wanted, &patch3) {
                (Some(wanted), Some(back)) => {
                    if wanted.as_bytes() != back.as_slice() {
                        // a file with only comments left is not a list, which dsh does not start with: `[]` is put in (`plugins::dsh::remove`);
                        // a file that had no final newline is given one, because the block begins on a line of its own and what was there
                        // before it cannot be told afterwards
                        let text = format!("the way back is not the file: {} bytes against {}", back.len(), wanted.len());
                        broken.note("n-style", "c", matches!(state, Patch::CommentsOnly | Patch::NoFinalNewline), || text);
                    }
                }
                (Some(wanted), None) if wanted.trim().is_empty() => {}
                (Some(_), None) => {
                    // `[]` is replaced by the block and the file is taken away with it: a list of nothing is nothing
                    broken.note("n-style", "c", state == Patch::EmptyList, || "uninstall took the person's patch file away (it had `[]` only)".into());
                }
                (None, Some(back)) => broken.0.push(("c", format!("uninstall left {} bytes of a file that was not there", back.len()))),
                (None, None) => {}
            }
            broken.ask("c", !plugin3, || "the plugin is still there after uninstall".into());
            broken.ask("k", matches!(hooked3.0, Hooked::No | Hooked::NotHere), || format!("status after uninstall says {:?}", hooked3.0));
            broken.ask("b", uninst2.1.is_none() && after4 == after3, || "a second uninstall changed something".into());
            if dsh.link {
                broken.ask("e", link3.still_a_link || patch3.is_none(), || "uninstall replaced the link by a file".into());
            }
        } else {
            broken.ask("c", false, || format!("uninstall after install: {:?}", uninst.1));
        }
    }
    (broken, outcome)
}

impl Patch {
    /// The states whose patch file has no block and that install cannot add one to: `status` does not look at whether it could.
    fn status_is_quiet(self) -> bool {
        matches!(self, Patch::FlowList | Patch::Mapping | Patch::Bom | Patch::Tabs | Patch::TwoDocuments)
    }

    fn has_block_already(self) -> bool {
        matches!(self, Patch::OursCurrent | Patch::OursOlderPlugin)
    }
}

fn leftovers(folder: &std::path::Path, real: &std::path::Path) -> Vec<String> {
    let mut names = Vec::new();
    for dir in [Some(folder), real.parent()].into_iter().flatten() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.contains(".cursio-new") || name.ends_with(".tmp") || name.ends_with(".part") || name.ends_with(".new") {
                names.push(name);
            }
        }
    }
    names
}

#[test]
fn dsh_patch_file_and_plugin_against_every_state() {
    let mut matrix = Matrix::new("dsh patch");
    for state in PATCHES {
        if matches!(state, Patch::Link | Patch::LinkToNowhere) && !links_allowed() {
            eprintln!("CELL dsh | {} | NOT RUN: no right to make a symbolic link here |", state.name());
            continue;
        }
        let size = if state == Patch::FiveMegabytes { 5_000_000 } else { 4_000 };
        let times = if state == Patch::FiveMegabytes { 14 } else { 3 };
        matrix.cell_costing(state.name(), size, 1, times, || {
            let (broken, outcome) = exercise(state);
            broken.verdict("dsh", state.name(), &outcome)
        });
    }
    matrix.end();
}

#[test]
fn an_install_that_cannot_write_the_patch_file_puts_no_plugin_in_either() {
    // The plugin file goes in first so that the patch never names a file that is not there, and the doc of `dsh_install` says that nothing is
    // written at all when the patch file cannot be added to. A patch file that is read only or a link to nowhere is refused by the change
    // itself, and by then the plugin was in: an inert file that no one asked for.
    for what in ["read-only", "a link to nowhere"] {
        if what != "read-only" && !links_allowed() {
            eprintln!("NOT RUN: {what}: no right to make a symbolic link here");
            continue;
        }
        let scratch = Scratch::new("agent-files-dsh-nothing-written");
        let dir = scratch.create().to_path_buf();
        let (patch, plugin) = (dir.join(crate::plugins::dsh::PATCH_FILE), dir.join(crate::plugins::dsh::PLUGIN_FILE));
        if what == "read-only" {
            std::fs::write(&patch, rows()).unwrap();
            crate::os_fs::set_mode(&patch, 0o444).unwrap();
        } else {
            symlink(dir.join("gone").join("patch.yml"), &patch).unwrap();
        }
        let start = snapshot(&dir);
        for dry in [true, false] {
            let (lines, problem) = crate::vendors::dsh::dsh_install(&patch, &plugin, dry);
            assert!(lines.is_empty(), "{what}, dry {dry}: said {lines:?}");
            let problem = problem.unwrap_or_default();
            assert!(problem.contains("read only") || problem.contains("link to a file that is not there"), "{what}, dry {dry}: {problem}");
            assert_eq!(words_fault(&problem), None, "{what}, dry {dry}");
            assert!(!plugin.exists(), "{what}, dry {dry}: the plugin was put in though the patch file cannot be written");
            assert_eq!(snapshot(&dir), start, "{what}, dry {dry}: something was changed");
        }
    }
}
