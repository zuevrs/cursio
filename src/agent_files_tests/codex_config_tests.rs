//! Tests only: Codex's `config.toml`, the file that Cursio writes a table into for each of its hooks (`[hooks.state."..."]` with a
//! `trusted_hash`) so that Codex runs them, against the states a config can be found in. It is a TOML file that a person keeps by hand, with
//! comments and tables in an order of their own, and what Cursio does to it is to put lines at its end and take them away again.

use crate::os_fs::symlink;
use std::path::Path;
use std::path::PathBuf;

use super::states::*;
use crate::install::Hooked;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Toml {
    NoFile,
    Empty,
    Spaces,
    Plain,
    Crlf,
    NoFinalNewline,
    BlankTail,
    Bom,
    Invalid,
    /// `hooks` is an inline table of the person's, which a `[hooks.state."..."]` of Cursio's would name a second time.
    InlineHooks,
    OursCurrent,
    OursStale,
    OursTwice,
    OursEdited,
    FiveMegabytes,
    NotUtf8,
    Link,
    LinkToNowhere,
    ReadOnly,
    IsAFolder,
}

const TOMLS: [Toml; 20] = [
    Toml::NoFile,
    Toml::Empty,
    Toml::Spaces,
    Toml::Plain,
    Toml::Crlf,
    Toml::NoFinalNewline,
    Toml::BlankTail,
    Toml::Bom,
    Toml::Invalid,
    Toml::InlineHooks,
    Toml::OursCurrent,
    Toml::OursStale,
    Toml::OursTwice,
    Toml::OursEdited,
    Toml::FiveMegabytes,
    Toml::NotUtf8,
    Toml::Link,
    Toml::LinkToNowhere,
    Toml::ReadOnly,
    Toml::IsAFolder,
];

impl Toml {
    fn name(self) -> &'static str {
        match self {
            Toml::NoFile => "file absent",
            Toml::Empty => "empty",
            Toml::Spaces => "spaces and newlines only",
            Toml::Plain => "comments, tables, an inline table",
            Toml::Crlf => "CRLF",
            Toml::NoFinalNewline => "no final newline",
            Toml::BlankTail => "blank lines at the end",
            Toml::Bom => "BOM",
            Toml::Invalid => "not valid TOML",
            Toml::InlineHooks => "hooks is an inline table",
            Toml::OursCurrent => "ours, current",
            Toml::OursStale => "ours, the hash is an older one",
            Toml::OursTwice => "ours, the same table twice",
            Toml::OursEdited => "ours, edited by hand",
            Toml::FiveMegabytes => "5 MB",
            Toml::NotUtf8 => "bytes not UTF-8",
            Toml::Link => "link to a file in another folder",
            Toml::LinkToNowhere => "link to nowhere",
            Toml::ReadOnly => "read-only",
            Toml::IsAFolder => "path is a folder",
        }
    }

    /// What a strict reader of TOML cannot read, or what is not a file: Cursio must leave it alone and say so.
    fn is_unreadable(self) -> bool {
        matches!(self, Toml::Invalid | Toml::OursTwice | Toml::NotUtf8 | Toml::IsAFolder)
    }

    /// A config that is valid TOML and that a table of Cursio's cannot be added to: install refuses it whole, the `status` verb has no way
    /// to know it without making the change, and says `No` (the hooks are not in), which is also true.
    fn is_refused_by_the_change(self) -> bool {
        self == Toml::InlineHooks
    }
}

/// What a person keeps in Codex's config: comments, a key with a trailing comment, tables, an inline table, a quoted table name, and a secret.
fn person_text() -> String {
    format!(
        "# my codex settings, key {SECRET}\n\
         model = \"gpt-5\"   # the one I like\n\
         approval_policy = \"on-request\"\n\
         \n\
         [features]\n\
         rmcp_client = true\n\
         \n\
         [mcp_servers.docs]\n\
         command = \"npx\"\n\
         args = [\"-y\", \"docs-mcp\"]\n\
         env = {{ TOKEN = \"{SECRET}\" }}\n\
         \n\
         [projects.\"/Users/me/work\"]\n\
         trust_level = \"trusted\"\n"
    )
}

struct Config {
    folder: PathBuf,
    path: PathBuf,
    real: PathBuf,
    link: bool,
    /// What the file says now.
    before: Option<Vec<u8>>,
    /// What the person had in it (without anything of Cursio's): the way back must give this, where it is known.
    wanted: Option<String>,
}

/// The states that a config is tidied in on its way back, and why: a line of nothing but spaces is the blank line that Cursio's table is set
/// apart by (it is taken with the table), a file with no final newline is given one (a table cannot follow a line that has none, and what
/// was there cannot be told afterwards), and one blank line at the end of a file is the blank line that set the table apart.
fn is_tidied(state: Toml) -> bool {
    matches!(state, Toml::Spaces | Toml::NoFinalNewline | Toml::BlankTail)
}

fn build(state: Toml, home: &Path) -> Config {
    let codex = &json_kinds()[1];
    // hooks.json: the person's own, with a hook of another tool in it: what the install adds Cursio's to.
    let hooks_setup = super::states::build(State::OtherTools, codex, home);
    let folder = hooks_setup.folder.clone();
    let path = folder.join("config.toml");
    let mut real = path.clone();
    let mut link = false;
    let person = person_text();
    let put = |bytes: &[u8]| std::fs::write(&path, bytes).unwrap();
    let mut wanted = Some(person.clone());
    // Cursio's own install, as a person has it: the hooks in hooks.json and the tables in config.toml. What a state is made of is this text, changed.
    let installed = |text: &str| -> String {
        put(text.as_bytes());
        let told = vendor("codex").install_or_remove_in(&folder, "install", false, true);
        assert!(told.1.is_none(), "the install that makes the state is refused: {:?}", told.1);
        String::from_utf8(std::fs::read(&path).unwrap()).unwrap()
    };
    match state {
        Toml::NoFile => wanted = None,
        Toml::Empty => {
            put(b"");
            wanted = Some(String::new());
        }
        Toml::Spaces => {
            put(b"\n\n  \n");
            wanted = Some("\n\n  \n".into());
        }
        Toml::Plain => put(person.as_bytes()),
        Toml::Crlf => {
            put(person.replace('\n', "\r\n").as_bytes());
            wanted = Some(person.replace('\n', "\r\n"));
        }
        Toml::NoFinalNewline => {
            put(person.trim_end().as_bytes());
            wanted = Some(person.trim_end().to_string());
        }
        Toml::BlankTail => {
            let text = format!("{person}\n\n");
            put(text.as_bytes());
            wanted = Some(text);
        }
        Toml::Bom => {
            let text = format!("\u{feff}{person}");
            put(text.as_bytes());
            // A Windows reads the mark off (`os_fs::read_text`), so what the person had is, to the change, the text without it.
            wanted = Some(if cfg!(windows) { person.clone() } else { text });
        }
        Toml::Invalid => {
            let text = format!("{person}\nmodel = \n");
            put(text.as_bytes());
            wanted = Some(text);
        }
        Toml::InlineHooks => {
            // at the top, before the first table: `hooks` is the person's inline table, which a `[hooks.state."..."]` would name a second time
            let text = format!("hooks = {{ other = 1 }}\n{person}");
            put(text.as_bytes());
            wanted = Some(text);
        }
        Toml::OursCurrent => {
            installed(&person);
        }
        Toml::OursStale => {
            let text = installed(&person);
            let stale = text.lines().map(|line| if line.starts_with("trusted_hash") { format!("trusted_hash = \"sha256:{}\"", "0".repeat(64)) } else { line.to_string() }).collect::<Vec<_>>().join("\n");
            put(format!("{stale}\n").as_bytes());
        }
        Toml::OursTwice => {
            let text = installed(&person);
            let table: String = text.strip_prefix(&person).unwrap().to_string();
            put(format!("{text}{table}").as_bytes());
            wanted = None;
        }
        Toml::OursEdited => {
            let text = installed(&person);
            let edited = text.lines().flat_map(|line| if line.starts_with("trusted_hash") { vec![line.to_string(), "# checked by hand".to_string()] } else { vec![line.to_string()] }).collect::<Vec<_>>().join("\n");
            put(format!("{edited}\n").as_bytes());
        }
        Toml::FiveMegabytes => {
            let text = format!("{person}# {}\n", "x".repeat(5_000_000));
            put(text.as_bytes());
            wanted = Some(text);
        }
        Toml::NotUtf8 => {
            let mut bytes = person.clone().into_bytes();
            let at = person.find("gpt-5").unwrap();
            bytes.splice(at..at + 5, [b'c', b'a', b'f', 0xe9, b'!']);
            put(&bytes);
            wanted = None;
        }
        Toml::Link => {
            let theirs = home.join("dotfiles").join("codex-config.toml");
            std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
            std::fs::write(&theirs, person.as_bytes()).unwrap();
            symlink(&theirs, &path).unwrap();
            real = theirs;
            link = true;
        }
        Toml::LinkToNowhere => {
            let nowhere = home.join("dotfiles").join("gone").join("config.toml");
            symlink(&nowhere, &path).unwrap();
            real = nowhere;
            link = true;
            wanted = None;
        }
        Toml::ReadOnly => {
            put(person.as_bytes());
            crate::os_fs::set_mode(&path, 0o444).unwrap();
        }
        Toml::IsAFolder => {
            std::fs::create_dir_all(&path).unwrap();
            wanted = None;
        }
    }
    let before = std::fs::read(&path).ok();
    Config { folder, path, real, link, before, wanted }
}

fn read(config: &Config) -> Option<Vec<u8>> {
    std::fs::read(&config.path).ok()
}

fn leftovers_of(config: &Config) -> Vec<String> {
    let mut names = Vec::new();
    for dir in [config.path.parent(), config.real.parent()].into_iter().flatten() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.contains(".cursio-new") || name.ends_with(".tmp") || name.ends_with(".part") {
                names.push(name);
            }
        }
    }
    names
}

fn exercise(state: Toml) -> (Broken, String) {
    let scratch = Scratch::new("agent-files-toml");
    let home = scratch.create().to_path_buf();
    let here = home.display().to_string();
    let config = build(state, &home);
    let codex = vendor("codex");
    let mut broken = Broken::default();

    let hooked0 = codex.is_installed_in(&config.folder);
    let status0 = codex.install_or_remove_in(&config.folder, "status", false, true);
    let dry = codex.install_or_remove_in(&config.folder, "install", true, true);
    let after_dry = read(&config);
    let inst1 = codex.install_or_remove_in(&config.folder, "install", false, true);
    let bytes1 = read(&config);
    // what is true of the files right after the first install, asked now: a later verb may take them away again
    let link1 = link_facts(&config.path, &config.real);
    let left1 = leftovers_of(&config);
    let hooked1 = codex.is_installed_in(&config.folder);
    let inst2 = codex.install_or_remove_in(&config.folder, "install", false, true);
    let bytes2 = read(&config);
    let uninst = codex.install_or_remove_in(&config.folder, "uninstall", false, true);
    let bytes3 = read(&config);
    let link3 = link_facts(&config.path, &config.real);
    let left3 = leftovers_of(&config);
    let hooked3 = codex.is_installed_in(&config.folder);
    let uninst2 = codex.install_or_remove_in(&config.folder, "uninstall", false, true);
    let bytes4 = read(&config);

    for (what, told) in [("status", &status0), ("dry run", &dry), ("install", &inst1), ("install again", &inst2), ("uninstall", &uninst), ("uninstall again", &uninst2)] {
        broken.words(what, told);
    }
    if let Hooked::Unreadable(why) = &hooked0.0
        && let Some(fault) = words_fault(why) {
            broken.0.push(("i", format!("the words of the status: {fault}")));
        }
    broken.ask("j", after_dry == config.before, || "a dry run changed the config".into());
    if state == Toml::Bom && cfg!(windows) {
        broken.note("n-mark", "f", true, || "a config that begins with a byte-order mark is read without it, and written without it, on Windows (`os_fs::read_text`)".into());
    }
    if dry.1.is_some() != inst1.1.is_some() {
        broken.ask("j", false, || format!("dry run said {:?} and the real install said {:?}", dry.1, inst1.1));
    }
    let trusted_in = inst1.1.is_none();
    let outcome;
    if state.is_refused_by_the_change() {
        broken.ask("f", bytes1 == config.before, || "the config was changed though the change would not be valid".into());
        broken.ask("f", inst1.1.is_some(), || "install said nothing was wrong".into());
        broken.ask("f", bytes3 == config.before, || "uninstall changed a config that install refused".into());
        if !matches!(hooked0.0, Hooked::Unreadable(_)) {
            broken.note("n-status", "f", true, || format!("status says {:?} of a config that install refuses ({:?})", hooked0.0, inst1.1.as_deref().map(|why| why.replace(&here, "~"))));
        }
        outcome = format!("refused: {}", inst1.1.clone().unwrap_or_default().replace(&here, "~"));
    } else if state.is_unreadable() {
        broken.ask("f", bytes1 == config.before, || "the config was changed though it could not be read".into());
        broken.ask("f", inst1.1.is_some(), || "install said nothing was wrong".into());
        broken.ask("f", matches!(hooked0.0, Hooked::Unreadable(_)) && status0.1.is_some(), || format!("status says {:?} {:?}", hooked0.0, status0));
        broken.ask("f", bytes3 == config.before, || "uninstall changed a config that it could not read".into());
        outcome = format!("refused: {}", inst1.1.clone().unwrap_or_default().replace(&here, "~"));
    } else {
        broken.ask("f", trusted_in || matches!(state, Toml::ReadOnly | Toml::LinkToNowhere), || format!("refused a config it can read: {:?}", inst1.1));
        outcome = if trusted_in { "installed".into() } else { format!("refused: {}", inst1.1.clone().unwrap_or_default().replace(&here, "~")) };
        if trusted_in {
            broken.ask("k", matches!(hooked1.0, Hooked::Yes), || format!("status after install says {:?}", hooked1.0));
            broken.ask("b", inst2.1.is_none() && bytes2 == bytes1, || "a second install changed the config".into());
            if let (Some(wanted), Some(after)) = (&config.wanted, &bytes1) {
                let after = String::from_utf8_lossy(after).into_owned();
                // what the person had is the first part of what is there now, as it was
                broken.ask("d", after.starts_with(wanted.as_str()), || "what the person had is not the first part of the config any more".into());
            }
            broken.ask("h", left1.is_empty(), || format!("left {:?}", left1));
            if config.link {
                broken.ask("e", link1.still_a_link, || "the link was replaced by a file".into());
                broken.ask("e", link1.target == bytes1, || "the target of the link has not the change".into());
            }
            if uninst.1.is_none() {
                match (&config.wanted, &bytes3) {
                    (Some(wanted), Some(back))
                        if wanted.as_bytes() != back.as_slice() => {
                            // the same content, the same keys, the same comments; the layout is not
                            let same_text = String::from_utf8_lossy(back).replace("\r\n", "\n").trim_end() == wanted.replace("\r\n", "\n").trim_end();
                            let text = format!("the way back is not the file: {} bytes against {}", back.len(), wanted.len());
                            if same_text {
                                broken.note("n-style", "c", is_tidied(state), || text);
                            } else {
                                broken.0.push(("c", text));
                            }
                        }
                    (None, Some(back)) => {
                        let nothing = String::from_utf8_lossy(back).trim().is_empty();
                        broken.ask("c", nothing, || format!("the way back leaves {} bytes where there was no file", back.len()));
                        broken.note("n-made", "c", state == Toml::NoFile && nothing, || "a config that Cursio made stays as an empty file after uninstall".into());
                    }
                    _ => {}
                }
                broken.ask("k", matches!(hooked3.0, Hooked::No | Hooked::NotHere), || format!("status after uninstall says {:?}", hooked3.0));
                broken.ask("b", uninst2.1.is_none() && bytes4 == bytes3, || "a second uninstall changed the config".into());
                broken.ask("h", left3.is_empty(), || format!("left {:?}", left3));
                if config.link {
                    broken.ask("e", link3.still_a_link, || "uninstall replaced the link by a file".into());
                }
            } else {
                broken.ask("c", false, || format!("uninstall after install: {:?}", uninst.1));
            }
        }
    }
    if state == Toml::OursStale {
        broken.ask("g", matches!(hooked0.0, Hooked::Untrusted(_)), || format!("status says {:?} when the hash that Codex was told is not the hook's", hooked0.0));
    }
    if state == Toml::OursCurrent {
        broken.ask("g", matches!(hooked0.0, Hooked::Yes), || format!("status says {:?} of the hooks that Codex was told to trust", hooked0.0));
    }
    (broken, outcome)
}

#[test]
fn codex_config_toml_against_every_state() {
    let mut matrix = Matrix::new("hooks-toml codex");
    for state in TOMLS {
        if matches!(state, Toml::Link | Toml::LinkToNowhere) && !links_allowed() {
            eprintln!("CELL codex-config | {} | NOT RUN: no right to make a symbolic link here", state.name());
            continue;
        }
        let size = if state == Toml::FiveMegabytes { 5_000_000 } else { 4_000 };
        let times = if state == Toml::FiveMegabytes { 14 } else { 3 };
        matrix.cell_costing(state.name(), size, 1, times, || {
            let (broken, outcome) = exercise(state);
            broken.verdict("codex-config", state.name(), &outcome)
        });
    }
    matrix.end();
}

#[test]
fn a_config_with_crlf_line_breaks_keeps_them_in_every_line_when_the_trust_comes_and_goes() {
    let codex = &json_kinds()[1];
    let hooks_json = (codex.add)(None).unwrap().unwrap().0;
    let found = crate::codex_hooks::mine(Path::new("/home/me/.codex/hooks.json"), Some(&hooks_json)).unwrap();
    let person = person_text().replace('\n', "\r\n");
    let trusted = crate::codex_hooks::trust(Some(&person), &found).unwrap().expect("there is something to trust");
    assert!(trusted.starts_with(&person), "what the person had is not the first part of the config any more");
    assert_eq!(trusted.matches('\n').count(), trusted.matches("\r\n").count(), "a line of the config now ends in LF alone");
    let keys: Vec<String> = found.iter().map(|one| one.key.clone()).collect();
    let back = crate::codex_hooks::forget(Some(&trusted), &keys).unwrap().expect("there is something to forget");
    assert_eq!(back, person, "the way back is not the config as it was");
}

#[test]
fn a_config_with_lf_line_breaks_keeps_them_and_gets_no_cr() {
    let codex = &json_kinds()[1];
    let hooks_json = (codex.add)(None).unwrap().unwrap().0;
    let found = crate::codex_hooks::mine(Path::new("/home/me/.codex/hooks.json"), Some(&hooks_json)).unwrap();
    let person = person_text();
    let trusted = crate::codex_hooks::trust(Some(&person), &found).unwrap().unwrap();
    assert!(!trusted.contains('\r'), "a CR came into a config that had none");
    let keys: Vec<String> = found.iter().map(|one| one.key.clone()).collect();
    assert_eq!(crate::codex_hooks::forget(Some(&trusted), &keys).unwrap().unwrap(), person);
}

#[test]
fn the_trust_tables_of_hooks_that_moved_after_the_install_stay_in_a_config_that_is_still_whole_toml() {
    // Codex names a hook by its place in hooks.json (`<path>:<event>:<entry>:<hook>`). A person who puts a hook of their own in front of
    // Cursio's in a list moves Cursio's to the next place, and `uninstall` forgets the tables of the places that the hooks are in NOW: the
    // tables of the old places stay, and Codex has no hook for them. They are Cursio's own lines, so they are the report's, not a fault of
    // this test: what is asked is that the person's own text is whole and the file still TOML.
    let scratch = Scratch::new("agent-files-toml-orphan");
    let home = scratch.create().to_path_buf();
    let config = build(Toml::Plain, &home);
    let codex = vendor("codex");
    let told = codex.install_or_remove_in(&config.folder, "install", false, true);
    assert!(told.1.is_none(), "{told:?}");
    let tables_of = |config: &Config| String::from_utf8(read(config).unwrap()).unwrap().matches("[hooks.state.").count();
    let installed = tables_of(&config);
    assert_eq!(installed, crate::vendors::codex::CODEX_EVENTS.len(), "one trust table for each hook of Cursio's");

    let hooks_path = config.folder.join("hooks.json");
    let mut value: serde_json::Value = serde_json::from_slice(&std::fs::read(&hooks_path).unwrap()).unwrap();
    for list in value["hooks"].as_object_mut().unwrap().values_mut().filter_map(serde_json::Value::as_array_mut) {
        list.insert(0, serde_json::json!({ "hooks": [{ "type": "command", "command": "/usr/local/bin/another-tool" }] }));
    }
    std::fs::write(&hooks_path, plain(&value)).unwrap();

    let told = codex.install_or_remove_in(&config.folder, "uninstall", false, true);
    assert!(told.1.is_none(), "{told:?}");
    let after = String::from_utf8(read(&config).unwrap()).unwrap();
    assert!(after.starts_with(&person_text()), "what the person had is not the first part of the config any more");
    toml::from_str::<toml::Table>(&after).expect("the config is still TOML");
    let left = after.matches("[hooks.state.").count();
    let note = if left > 0 { format!("NOTE n-orphan: {left} of the {installed} trust tables are left in config.toml for hooks that are no longer where they were") } else { String::new() };
    eprintln!("CELL codex-orphan | hooks.json changed between install and uninstall | uninstalled | {note}");
}
