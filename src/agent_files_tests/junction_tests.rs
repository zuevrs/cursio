//! Tests only (Windows): an agent's folder, or the whole home, that is a link to another folder. A dotfile manager, a synced folder or a profile moved to another disk
//! leaves `%USERPROFILE%\.claude` (or the home itself) as a junction, which an account makes with no right at all where a symbolic link asks for Developer Mode
//! (`os_fs::link_folder`). The tests of `states` skip every link on a machine that refuses a symbolic link, so a link of a FOLDER was never in the matrix here.
//! What is asked, against what the same writer does in a plain home: the same words and the same files after an install, a second install and an uninstall; nothing
//! left beside the file; the link still a link; and two writers that name one folder by two names (the link and the real place) take the same turn.

use super::concurrent_tests::{Case, Place, bytes_of, cases, leftovers_beside};
use crate::testkit::scratch::Scratch;
use std::path::{Path, PathBuf};

/// What one step of a writer leaves: the words it said, the files after it, and what was left beside them.
type Step = (Option<String>, Vec<Option<String>>, Vec<String>);

/// What `case` says and leaves in `home`, step by step: for an install, a second one and an uninstall, the words (with the home written as `<home>`), the files
/// after it, and what was left beside them.
fn steps(case: &Case, home: &Path, place: &Place) -> Vec<Step> {
    let mut spellings = vec![home.display().to_string()];
    spellings.extend(crate::os_fs::canonical(home).map(|real| real.display().to_string()));
    spellings.sort_by_key(|spelling| std::cmp::Reverse(spelling.len()));
    ["install", "install", "uninstall"]
        .into_iter()
        .map(|verb| {
            let said = (case.ask)(place, verb).map(|words| spellings.iter().fold(words, |words, spelling| words.replace(spelling.as_str(), "<home>")));
            (said, bytes_of(place, home), leftovers_beside(place))
        })
        .collect()
}

/// The steps of `case` in a plain home of its own: what a writer is to do wherever it is.
fn in_a_plain_home(case: &Case) -> Vec<Step> {
    let scratch = Scratch::new("agent-files-link-plain");
    let home = scratch.create().to_path_buf();
    let place = (case.make)(&home);
    steps(case, &home, &place)
}

/// The places where `got` is not `wanted`, in words.
fn differences(case: &Case, what: &str, wanted: &[Step], got: &[Step], faults: &mut Vec<String>) {
    for (index, (want, have)) in wanted.iter().zip(got).enumerate() {
        let step = ["the install", "the second install", "the uninstall"][index];
        if want.0 != have.0 {
            faults.push(format!("{} in {what}: {step} said {:?} where a plain home gets {:?}", case.name, have.0, want.0));
        }
        if want.1 != have.1 {
            faults.push(format!("{} in {what}: after {step} the files are not the ones of a plain home", case.name));
        }
        if !have.2.is_empty() {
            faults.push(format!("{} in {what}: after {step} {:?} is left beside the file", case.name, have.2));
        }
    }
}

fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

/// Moves each folder that holds a file of `place` below `home` to a folder of its own in `outside`, and puts a link in its place: the folders as a person with a
/// dotfile manager has them. The links that were made, or the words of what could not be.
fn link_the_folders(place: &Place, home: &Path, outside: &Path) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let mut linked: Vec<(PathBuf, PathBuf)> = Vec::new();
    for file in &place.files {
        let Some(dir) = file.parent() else { continue };
        if dir == home || !dir.starts_with(home) || linked.iter().any(|(done, _)| dir.starts_with(done)) {
            continue;
        }
        let target = outside.join(format!("folder-{}", linked.len()));
        // A folder that an install makes is not there yet, and a person who has it as a link has it there: it is made (empty) to be moved.
        std::fs::create_dir_all(dir).map_err(|error| format!("a folder cannot be made: {error}"))?;
        std::fs::rename(dir, &target).map_err(|error| format!("a folder cannot be moved: {error}"))?;
        crate::os_fs::link_folder(&target, dir).map_err(|error| format!("no link can be made: {error}"))?;
        linked.push((dir.to_path_buf(), target));
    }
    Ok(linked)
}

#[test]
fn a_home_that_is_a_link_to_another_folder_gets_what_a_plain_home_gets() {
    let mut faults = Vec::new();
    for case in cases() {
        let wanted = in_a_plain_home(&case);
        let scratch = Scratch::new("agent-files-link-home");
        let root = scratch.create().to_path_buf();
        let (real, link) = (root.join("real-home"), root.join("home"));
        std::fs::create_dir_all(&real).unwrap();
        if let Err(error) = crate::os_fs::link_folder(&real, &link) {
            eprintln!("CELL link-home | {} | NOT RUN: no link can be made here: {error}", case.name);
            continue;
        }
        let place = (case.make)(&link);
        let got = steps(&case, &link, &place);
        differences(&case, "a home that is a link", &wanted, &got, &mut faults);
        if !is_link(&link) {
            faults.push(format!("{}: the home is not a link after the writes", case.name));
        }
        eprintln!("CELL link-home | {} | done", case.name);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_agent_folder_that_is_a_link_to_another_folder_gets_what_a_plain_one_gets_and_stays_a_link() {
    let mut faults = Vec::new();
    for case in cases() {
        let wanted = in_a_plain_home(&case);
        let scratch = Scratch::new("agent-files-link-folder");
        let root = scratch.create().to_path_buf();
        let (home, outside) = (root.join("home"), root.join("synced"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let place = (case.make)(&home);
        let linked = match link_the_folders(&place, &home, &outside) {
            Ok(linked) => linked,
            Err(words) => {
                eprintln!("CELL link-folder | {} | NOT RUN: {words}", case.name);
                continue;
            }
        };
        let got = steps(&case, &home, &place);
        differences(&case, "a folder that is a link", &wanted, &got, &mut faults);
        for (link, target) in &linked {
            if !is_link(link) {
                faults.push(format!("{}: a folder of the agent is not a link after the writes", case.name));
            }
            let names = |dir: &Path| {
                let mut names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
                names.sort();
                names
            };
            if names(link) != names(target) {
                faults.push(format!("{}: the link and the place it leads to do not hold the same names ({:?} and {:?})", case.name, names(link), names(target)));
            }
        }
        eprintln!("CELL link-folder | {} | {} folders linked", case.name, linked.len());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The names under `root` that a writer leaves when it is cut short (a staging piece, a part, a lock): looked for in every folder, and no link is followed.
fn pieces_under(root: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.contains(".cursio-new") || name.ends_with(".part") || name.ends_with(".tmp") || name.ends_with(".lock") {
            found.push(name);
        }
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            pieces_under(&entry.path(), found);
        }
    }
}

#[test]
fn an_agent_folder_that_is_a_link_to_a_folder_that_is_gone_is_told_in_one_line_and_nothing_is_made_anywhere() {
    let mut faults = Vec::new();
    for case in cases() {
        let scratch = Scratch::new("agent-files-link-gone");
        let root = scratch.create().to_path_buf();
        let (home, outside) = (root.join("home"), root.join("synced"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let place = (case.make)(&home);
        let linked = match link_the_folders(&place, &home, &outside) {
            Ok(linked) => linked,
            Err(words) => {
                eprintln!("CELL link-gone | {} | NOT RUN: {words}", case.name);
                continue;
            }
        };
        // What the links lead to is gone: a disk that is not there, a synced folder that was taken away.
        for (_, target) in &linked {
            std::fs::remove_dir_all(target).unwrap();
        }
        let mut told = Vec::new();
        for verb in ["install", "uninstall"] {
            let said = (case.ask)(&place, verb);
            if let Some(words) = &said
                && words.trim().lines().count() > 1
            {
                faults.push(format!("{}: {verb} into a link that leads nowhere said more than one line: {words:?}", case.name));
            }
            told.push(format!("{verb}: {}", said.as_deref().map_or("nothing to say", |words| words.lines().next().unwrap_or(""))));
        }
        for (link, _) in &linked {
            if !is_link(link) {
                faults.push(format!("{}: a folder of the agent that was a link is none after the writes", case.name));
            }
        }
        let mut found = Vec::new();
        pieces_under(&root, &mut found);
        if !found.is_empty() {
            faults.push(format!("{}: {found:?} is left", case.name));
        }
        if std::fs::read_dir(&outside).is_ok_and(|mut entries| entries.next().is_some()) {
            faults.push(format!("{}: something was made in the place that the links led to", case.name));
        }
        eprintln!("CELL link-gone | {} | {}", case.name, told.join(" | "));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The files as a writer leaves them, but for the trust tables of Codex (`[hooks.state."<path of hooks.json>:event:entry:hook"]`): each spelling of a place that an install is
/// given has a set of its own, because the key is the path as it was spelt, and a Codex that runs with one name of the place asks for the keys of that name. What is left
/// is what two spellings must agree on. (Which spelling a Codex on Windows asks for is a question for the one check with it: `real_shapes.md`.)
fn without_trust(files: Vec<Option<String>>) -> Vec<Option<String>> {
    let kept = |line: &&str| !line.trim().is_empty() && !line.starts_with("[hooks.state.") && !line.trim_start().starts_with("trusted_hash");
    files.into_iter().map(|file| file.map(|text| text.lines().filter(kept).collect::<Vec<_>>().join("\n"))).collect()
}

/// How many trust keys a writer left in its files.
fn trust_keys(files: &[Option<String>]) -> usize {
    files.iter().flatten().map(|text| text.lines().filter(|line| line.starts_with("[hooks.state.")).count()).sum()
}

#[test]
fn a_turn_held_by_the_real_name_of_a_folder_is_waited_for_by_whoever_names_it_by_a_link() {
    const HELD: std::time::Duration = std::time::Duration::from_millis(300);
    let scratch = Scratch::new("agent-files-link-turn");
    let root = scratch.create().to_path_buf();
    let (real, link) = (root.join("real-home"), root.join("home"));
    std::fs::create_dir_all(real.join(".claude")).unwrap();
    if let Err(error) = crate::os_fs::link_folder(&real, &link) {
        eprintln!("CELL link-turn | NOT RUN: no link can be made here: {error}");
        return;
    }
    let (by_real, by_link) = (real.join(".claude").join("settings.json"), link.join(".claude").join("settings.json"));
    let (told, heard) = std::sync::mpsc::channel::<()>();
    let turn = crate::install::hold(&by_real);
    let waited = std::thread::scope(|scope| {
        let other = scope.spawn(|| {
            let began = std::time::Instant::now();
            told.send(()).unwrap();
            let _turn = crate::install::hold(&by_link);
            began.elapsed()
        });
        heard.recv().unwrap();
        std::thread::sleep(HELD);
        drop(turn);
        other.join().expect("the second thread panicked")
    });
    // The other one was let in only when the first let go: it began before the sleep, which was all of HELD, so it waited at least that.
    assert!(waited >= HELD, "the turn of the folder was given to the one that names it by a link after only {waited:?}, with the real name's turn still held for {HELD:?}");
    eprintln!("CELL link-turn | one turn for the two names | waited {waited:?}");
}

#[test]
fn two_installs_that_name_one_folder_by_the_link_and_by_the_real_place_leave_what_one_install_leaves() {
    const ROUNDS: usize = 3;
    let mut faults = Vec::new();
    for case in cases() {
        let reference = {
            let scratch = Scratch::new("agent-files-link-race-ref");
            let home = scratch.create().to_path_buf();
            let place = (case.make)(&home);
            assert_eq!((case.ask)(&place, "install"), None, "{}: the install that is the reference", case.name);
            bytes_of(&place, &home)
        };
        let mut broke = Vec::new();
        for round in 0..ROUNDS {
            let scratch = Scratch::new("agent-files-link-race");
            let root = scratch.create().to_path_buf();
            let (real, link) = (root.join("real-home"), root.join("home"));
            std::fs::create_dir_all(&real).unwrap();
            if crate::os_fs::link_folder(&real, &link).is_err() {
                eprintln!("CELL link-race | {} | NOT RUN: no link can be made here", case.name);
                break;
            }
            let by_real = (case.make)(&real);
            let by_link = Place {
                folder: link.join(by_real.folder.strip_prefix(&real).unwrap()),
                files: by_real.files.iter().map(|file| link.join(file.strip_prefix(&real).unwrap())).collect(),
            };
            let gate = std::sync::Barrier::new(2);
            let (first, second) = std::thread::scope(|scope| {
                let a = scope.spawn(|| {
                    gate.wait();
                    (case.ask)(&by_real, "install")
                });
                let b = scope.spawn(|| {
                    gate.wait();
                    (case.ask)(&by_link, "install")
                });
                (a.join().expect("the first thread panicked"), b.join().expect("the second thread panicked"))
            });
            if let Some(problem) = first.or(second) {
                broke.push(format!("round {round}: one of the two said: {problem}"));
                continue;
            }
            let left = leftovers_beside(&by_real);
            let got = bytes_of(&by_link, &link);
            if !left.is_empty() {
                broke.push(format!("round {round}: left {left:?}"));
            } else if without_trust(got.clone()) != without_trust(reference.clone()) {
                broke.push(format!("round {round}: the files after are not the ones that one install makes"));
            } else if trust_keys(&got) != 2 * trust_keys(&reference) {
                broke.push(format!("round {round}: {} trust keys where each of the two spellings has {}", trust_keys(&got), trust_keys(&reference)));
            }
        }
        eprintln!("CELL link-race | {} | {}", case.name, if broke.is_empty() { "ok".to_string() } else { format!("{} of {ROUNDS} rounds: {}", broke.len(), broke[0]) });
        if !broke.is_empty() {
            faults.push(format!("{}: {}", case.name, broke[0]));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
