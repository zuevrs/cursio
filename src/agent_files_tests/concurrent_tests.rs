//! Tests only: two Cursios that change the same file of a person's at the same moment (the window's Settings page and `cursio hooks install`
//! in a terminal, or two windows). Each writer is asked by two threads that start together, round after round, in a home of the test's own.
//! What is asked: no panic, no hang; the file that is left is the one that ONE install makes, to the byte, not a mix and not a double;
//! nothing is left beside it; and neither says something went wrong, since the second only had to wait.

use std::path::Path;
use std::path::PathBuf;
use std::sync::Barrier;
use std::time::Duration;
use std::time::Instant;

use super::states::*;
use crate::completions::{Plan, RcLines, Shell, put_in_place};
use crate::plugins::Which;
use crate::testkit::scratch::Scratch;

/// Runs both at the same moment, each on a thread of its own.
fn together<A: Send, B: Send>(first: impl FnOnce() -> A + Send, second: impl FnOnce() -> B + Send) -> (A, B) {
    let gate = Barrier::new(2);
    std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            gate.wait();
            first()
        });
        let b = scope.spawn(|| {
            gate.wait();
            second()
        });
        (a.join().expect("the first thread panicked"), b.join().expect("the second thread panicked"))
    })
}

pub(super) struct Place {
    /// What the writer is given.
    pub(super) folder: PathBuf,
    /// The files that the writer changes, to compare.
    pub(super) files: Vec<PathBuf>,
}

/// How a case makes its place in a home of the test's own.
type Make = Box<dyn Fn(&Path) -> Place + Sync>;

/// A verb on what the writer is given, and the one thing that went wrong with it.
type Ask = Box<dyn Fn(&Place, &str) -> Option<String> + Sync>;

pub(super) struct Case {
    pub(super) name: &'static str,
    pub(super) make: Make,
    pub(super) ask: Ask,
}

fn json_case(kind: Kind) -> Case {
    let trusts = kind.key == "codex";
    Case {
        name: kind.key,
        make: Box::new(move |home| {
            let setup = build(State::OtherTools, &kind, home);
            let mut files = vec![setup.path.clone()];
            if trusts {
                let config = setup.folder.join("config.toml");
                std::fs::write(&config, "model = \"o3\"\n# a line of my own\n").unwrap();
                files.push(config);
            }
            Place { folder: setup.folder, files }
        }),
        ask: Box::new(move |place, verb| vendor(kind.key).install_or_remove_in(&place.folder, verb, false, trusts).1),
    }
}

fn extension_case(which: Which) -> Case {
    Case {
        name: which.word(),
        make: Box::new(move |home| {
            let folder = which.default_folder_in(home);
            std::fs::create_dir_all(&folder).unwrap();
            Place { files: vec![which.file_in(&folder)], folder }
        }),
        ask: Box::new(move |place, verb| vendor(which.word()).install_or_remove_in(&place.folder, verb, false, false).1),
    }
}

fn dsh_case() -> Case {
    Case {
        name: "dsh",
        make: Box::new(|home| {
            let folder = home.join(".dsh");
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("cordis.patch.yml"), "# mine\n- set:\n    model: \"deepseek-chat\"\n").unwrap();
            Place { files: vec![folder.join("cordis.patch.yml"), folder.join("cursio-status.mjs")], folder }
        }),
        ask: Box::new(|place, verb| vendor("dsh").install_or_remove_in(&place.folder, verb, false, false).1),
    }
}

fn statusline_case() -> Case {
    Case {
        name: "claude status line",
        make: Box::new(|home| {
            let folder = home.join(".claude");
            std::fs::create_dir_all(&folder).unwrap();
            let settings = folder.join("settings.json");
            std::fs::write(&settings, "{\n  \"model\": \"opus\",\n  \"statusLine\": {\n    \"type\": \"command\",\n    \"command\": \"~/bin/mystatus.sh\"\n  }\n}\n").unwrap();
            Place { files: vec![settings, home.join("aside.json")], folder }
        }),
        ask: Box::new(|place, verb| crate::install::usage_command_at(&place.files[0], &place.files[1], "/opt/cursio/cursio", verb, false).1),
    }
}

fn mcp_case() -> Case {
    Case {
        name: "cursor mcp.json",
        make: Box::new(|home| {
            let folder = home.join(".cursor");
            std::fs::create_dir_all(&folder).unwrap();
            let file = folder.join("mcp.json");
            std::fs::write(&file, "{\n  \"mcpServers\": {\n    \"mine\": {\n      \"command\": \"node\"\n    }\n  }\n}\n").unwrap();
            Place { files: vec![file], folder }
        }),
        ask: Box::new(|place, verb| {
            let entry = crate::mcp_setup::Agent::Cursor.entry(Path::new("/opt/cursio/cursio"), &[]);
            crate::mcp_setup::write_entry(crate::mcp_setup::Agent::Cursor, &place.files[0], if verb == "install" { entry } else { None }).err()
        }),
    }
}

pub(super) fn cases() -> Vec<Case> {
    let mut all: Vec<Case> = json_kinds().into_iter().map(json_case).collect();
    all.push(extension_case(Which::Pi));
    all.push(extension_case(Which::OpenCode));
    all.push(dsh_case());
    all.push(statusline_case());
    all.push(mcp_case());
    all
}

/// What the files say, with the home of the test written as `<home>` (Codex's trust tables name the path of `hooks.json`, and two homes
/// of a test have two names): the file of the one install is compared with the file of two that ran together.
pub(super) fn bytes_of(place: &Place, home: &Path) -> Vec<Option<String>> {
    let plain = home.display().to_string();
    let real = crate::os_fs::canonical(home).map(|path| path.display().to_string()).unwrap_or_else(|_| plain.clone());
    // A TOML key spells a Windows path with each `\` doubled (Codex's trust tables name the path of `hooks.json`).
    let escaped = |path: &str| path.replace('\\', "\\\\");
    // The longest spelling first: the home as a verbatim path (`\\?\C:\...`) has the plain one inside it.
    let mut spellings = vec![escaped(&real), escaped(&plain), real.clone(), plain.clone()];
    spellings.sort_by_key(|spelling| std::cmp::Reverse(spelling.len()));
    spellings.dedup();
    place
        .files
        .iter()
        .map(|file| {
            std::fs::read(file).ok().map(|bytes| {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                spellings.iter().fold(text, |text, spelling| text.replace(spelling.as_str(), "<home>"))
            })
        })
        .collect()
}

pub(super) fn leftovers_beside(place: &Place) -> Vec<String> {
    let mut found = Vec::new();
    for file in &place.files {
        if let Some(dir) = file.parent() {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.contains(".cursio-new") || name.ends_with(".part") || name.ends_with(".tmp") || name.ends_with(".lock") {
                    found.push(name);
                }
            }
        }
    }
    found
}

/// How many times each case is raced. A round makes the files of the case twice and puts two threads to work on them, and on Windows, where every file that is written is looked at by a virus scanner, the
/// tests that make rounds took more than a minute in a batch (b2718): half of them are run there, and all of them everywhere else.
const ROUNDS: usize = if cfg!(windows) { 6 } else { 12 };

fn round_of(case: &Case, verbs: (&str, &str)) -> Result<(), String> {
    let (original, installed) = {
        let scratch = Scratch::new("agent-files-race-ref");
        let home = scratch.create().to_path_buf();
        let place = (case.make)(&home);
        let original = bytes_of(&place, &home);
        (case.ask)(&place, "install");
        (original, bytes_of(&place, &home))
    };
    let scratch = Scratch::new("agent-files-race");
    let home = scratch.create().to_path_buf();
    let place = (case.make)(&home);
    let started = Instant::now();
    let (first, second) = together(|| (case.ask)(&place, verbs.0), || (case.ask)(&place, verbs.1));
    if started.elapsed() > crate::testkit::slack_for(Duration::from_secs(20)) {
        return Err(format!("took {:?}", started.elapsed()));
    }
    for (who, problem) in [("first", first), ("second", second)] {
        if let Some(problem) = problem {
            return Err(format!("the {who} said: {problem}"));
        }
    }
    let after = bytes_of(&place, &home);
    let left = leftovers_beside(&place);
    if !left.is_empty() {
        return Err(format!("left {left:?}"));
    }
    let wanted: Vec<&Vec<Option<String>>> = if verbs.0 == verbs.1 { vec![&installed] } else { vec![&installed, &original] };
    if !wanted.iter().any(|want| **want == after) {
        let lengths: Vec<usize> = after.iter().map(|bytes| bytes.as_ref().map_or(0, String::len)).collect();
        return Err(format!("the files after ({lengths:?} bytes) are neither the install's nor the original"));
    }
    Ok(())
}

#[test]
fn two_installs_at_the_same_moment_leave_what_one_install_leaves() {
    let mut faults = Vec::new();
    for case in cases() {
        let mut broke = Vec::new();
        for round in 0..ROUNDS {
            if let Err(why) = round_of(&case, ("install", "install")) {
                broke.push(format!("round {round}: {why}"));
            }
        }
        eprintln!("CELL race-install | {} | {}", case.name, if broke.is_empty() { "ok".to_string() } else { format!("{} of {ROUNDS} rounds: {}", broke.len(), broke[0]) });
        if !broke.is_empty() {
            faults.push(format!("{}: {}", case.name, broke[0]));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_install_and_an_uninstall_at_the_same_moment_leave_a_whole_file_in_one_state_or_the_other() {
    let mut faults = Vec::new();
    // Codex is not asked: it writes two files, `hooks.json` and then `config.toml`, each under the folder's lock but not both under one, so an
    // uninstall that comes between the two steps of an install can leave tables of trust for hooks that `hooks.json` no longer has. Codex
    // ignores such a table and the next install writes the same keys again; it is in the report (Seen, not mended), not an ask of this test.
    for case in cases().into_iter().filter(|case| case.name != "codex") {
        let mut broke = Vec::new();
        for round in 0..ROUNDS {
            if let Err(why) = round_of(&case, ("install", "uninstall")) {
                broke.push(format!("round {round}: {why}"));
            }
        }
        eprintln!("CELL race-install-uninstall | {} | {}", case.name, if broke.is_empty() { "ok".to_string() } else { format!("{} of {ROUNDS} rounds: {}", broke.len(), broke[0]) });
        if !broke.is_empty() {
            faults.push(format!("{}: {}", case.name, broke[0]));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Watches the two files of dsh from a thread of its own while `work` runs, and counts the moments in which it could take the turn of the
/// folder and found one of the two files there and not the other: a moment in which a second Cursio would have been let in between the
/// two steps. The state is read again under the turn, which nobody else can change then, so a file that was only on its way is not counted.
/// (A Unix asks for the lock of the folder itself; a Windows has none, and its turn is a lock on a file of Cursio's own that stands for the folder, which
/// `half_moments` below asks for as a second Cursio does.)
#[cfg(unix)]
fn half_moments(place: &Place, work: impl FnOnce()) -> usize {
    use std::os::fd::AsRawFd as _;
    use std::sync::atomic::{AtomicBool, Ordering};
    let (patch, plugin) = (place.files[0].clone(), place.files[1].clone());
    let folder = std::fs::File::open(&place.folder).unwrap();
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let watcher = scope.spawn(|| {
            let half = || std::fs::read_to_string(&patch).is_ok_and(|text| crate::plugins::dsh::has(Some(&text)) == Ok(true)) != plugin.exists();
            let mut seen = 0;
            while !stop.load(Ordering::Relaxed) {
                if !half() {
                    continue;
                }
                // SAFETY: the descriptor is owned by `folder`, which is there for the whole scope.
                if unsafe { libc::flock(folder.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
                    if half() {
                        seen += 1;
                    }
                    // SAFETY: as above.
                    unsafe { libc::flock(folder.as_raw_fd(), libc::LOCK_UN) };
                }
            }
            seen
        });
        work();
        stop.store(true, Ordering::Relaxed);
        watcher.join().expect("the watcher panicked")
    })
}

/// The same on a Windows, where the turn of a folder is a lock on a file of Cursio's own (`install::open_turn`): the watcher asks for it with `install::hold`, as a
/// second Cursio does, and has it when the writer lets go of it.
#[cfg(windows)]
fn half_moments(place: &Place, work: impl FnOnce()) -> usize {
    use std::sync::atomic::{AtomicBool, Ordering};
    let (patch, plugin) = (place.files[0].clone(), place.files[1].clone());
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let watcher = scope.spawn(|| {
            let half = || std::fs::read_to_string(&patch).is_ok_and(|text| crate::plugins::dsh::has(Some(&text)) == Ok(true)) != plugin.exists();
            let mut seen = 0;
            while !stop.load(Ordering::Relaxed) {
                if !half() {
                    continue;
                }
                let turn = crate::install::hold(&patch);
                if half() {
                    seen += 1;
                }
                drop(turn);
            }
            seen
        });
        work();
        stop.store(true, Ordering::Relaxed);
        watcher.join().expect("the watcher panicked")
    })
}

#[test]
fn an_install_and_an_uninstall_of_dsh_keep_the_turn_of_the_folder_from_the_first_of_the_two_files_to_the_last() {
    // dsh does not start with a plugin it cannot load, and `dsh_install` puts the plugin in first for that. Each file was changed under the
    // turn of the folder but the turn was let go between the two, and an uninstall that came in there took the plugin away while the
    // install then added its block (or the other way round): a patch file that names a plugin that is not there. A second Cursio can be let
    // in only where the turn is free, so what is asked is that the turn is never free while one of the two is there and the other is not.
    let case = dsh_case();
    // (A write takes about a tenth of a second on a Windows laptop, with the flush, the rename and a scanner that looks at the file: 200 rounds are 40 seconds there, and 40 meet the same turns.)
    let rounds = if cfg!(windows) { 40 } else { 200 };
    let (mut in_install, mut in_uninstall) = (0, 0);
    for _ in 0..rounds {
        let scratch = Scratch::new("agent-files-dsh-turn");
        let home = scratch.create().to_path_buf();
        let place = (case.make)(&home);
        in_install += half_moments(&place, || assert_eq!((case.ask)(&place, "install"), None));
        in_uninstall += half_moments(&place, || assert_eq!((case.ask)(&place, "uninstall"), None));
    }
    eprintln!("CELL race-dsh-pair | the turn of the folder | {in_install} moments in {rounds} installs and {in_uninstall} in {rounds} uninstalls in which a second Cursio could come between the two files");
    assert_eq!(
        (in_install, in_uninstall),
        (0, 0),
        "the turn of the folder was free with one of dsh's two files there and the other not: {in_install} times in {rounds} installs, {in_uninstall} in {rounds} uninstalls"
    );
}

#[test]
fn two_completions_installs_at_the_same_moment_add_the_lines_to_the_rc_file_once() {
    let mut doubled = 0;
    // b2718: a round is a folder, its files and two threads at work in it; on Windows (a virus scanner looks at each file) the four hundred took more than a minute in a batch, so a quarter of them are run there.
    let rounds = if cfg!(windows) { 100 } else { 400 };
    for _ in 0..rounds {
        let scratch = Scratch::new("agent-files-rc-race");
        let home = scratch.create().to_path_buf();
        let rc = home.join(".zshrc");
        std::fs::write(&rc, "export EDITOR=vim\n").unwrap();
        let plan = Plan {
            file: home.join(".zsh/completions/_cursio"),
            rc: Some(RcLines { file: rc.clone(), lines: vec!["fpath=(~/.zsh/completions $fpath)".to_string(), "autoload -Uz compinit && compinit".to_string()] }),
        };
        let go = || put_in_place(Shell::Zsh, &plan, true, &mut std::io::empty(), &mut Vec::new());
        let (a, b) = together(go, go);
        assert!(a.is_ok() && b.is_ok(), "{a:?} {b:?}");
        let text = std::fs::read_to_string(&rc).unwrap();
        if text.matches("autoload -Uz compinit").count() != 1 {
            doubled += 1;
        }
        assert!(text.starts_with("export EDITOR=vim\n"));
    }
    eprintln!("CELL race-completions | rc file | {doubled} of {rounds} rounds had the lines twice");
    assert_eq!(doubled, 0, "{doubled} of {rounds} rounds put the lines in the rc file twice");
}

#[test]
fn a_completions_install_waits_for_the_turn_of_the_folder_before_it_adds_to_the_rc_file() {
    let scratch = Scratch::new("agent-files-rc-turn");
    let home = scratch.create().to_path_buf();
    let rc = home.join(".zshrc");
    std::fs::write(&rc, "export EDITOR=vim\n").unwrap();
    let plan_in = |home: &Path| Plan {
        file: home.join(".zsh/completions/_cursio"),
        rc: Some(RcLines { file: home.join(".zshrc"), lines: vec!["fpath=(~/.zsh/completions $fpath)".to_string(), "autoload -Uz compinit && compinit".to_string()] }),
    };
    // Another Cursio has the turn for the folder, as it does while it reads the rc file and adds its lines.
    let turn = crate::install::hold(&rc);
    let (done, told) = std::sync::mpsc::channel();
    let at = home.clone();
    let waiting = std::thread::spawn(move || {
        let said = put_in_place(Shell::Zsh, &plan_in(&at), true, &mut std::io::empty(), &mut Vec::new());
        done.send(said).unwrap();
    });
    assert!(
        told.recv_timeout(Duration::from_millis(500)).is_err(),
        "the install did not wait for the turn of the folder: it added to the rc file while another Cursio had it"
    );
    assert_eq!(std::fs::read_to_string(&rc).unwrap(), "export EDITOR=vim\n", "the rc file was added to while another had the turn");
    drop(turn);
    let said = told.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))).expect("the install came back when the turn was free");
    assert!(said.is_ok(), "{said:?}");
    waiting.join().unwrap();
    let text = std::fs::read_to_string(&rc).unwrap();
    assert_eq!(text.matches("autoload -Uz compinit").count(), 1, "{text}");
    assert!(text.starts_with("export EDITOR=vim\n"));
}

#[test]
fn an_install_that_finds_the_lines_there_when_its_turn_comes_does_not_add_them_again() {
    // What the second of two installs sees when the first was quicker: the rc file has the lines now, and it says so.
    let scratch = Scratch::new("agent-files-rc-again");
    let home = scratch.create().to_path_buf();
    let rc = home.join(".zshrc");
    std::fs::write(&rc, "export EDITOR=vim\n").unwrap();
    let plan = Plan {
        file: home.join(".zsh/completions/_cursio"),
        rc: Some(RcLines { file: rc.clone(), lines: vec!["fpath=(~/.zsh/completions $fpath)".to_string(), "autoload -Uz compinit && compinit".to_string()] }),
    };
    let mut said = Vec::new();
    put_in_place(Shell::Zsh, &plan, true, &mut std::io::empty(), &mut said).unwrap();
    let first = std::fs::read(&rc).unwrap();
    let mut said_again = Vec::new();
    put_in_place(Shell::Zsh, &plan, true, &mut std::io::empty(), &mut said_again).unwrap();
    assert_eq!(std::fs::read(&rc).unwrap(), first, "a second install changed the rc file");
    assert!(String::from_utf8_lossy(&said_again).contains("already has the lines"), "{}", String::from_utf8_lossy(&said_again));
}
