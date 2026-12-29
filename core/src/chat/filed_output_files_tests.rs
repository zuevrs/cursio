//! What a Thread that is told again does to the files of its filed outputs (`filed_output`): which files it makes and which it only asks for again, how often it looks through the
//! folder to do it, what the next restore does with the leftovers of one that was cut short, and that what is read back is always the text of the call that was filed, whoever else
//! files into the folder at the same moment. Every folder is the test's own.

use super::filed_output::{file_into, sweep, sweep_to, touched, whole_in};
use super::*;
use crate::atomic_file::kit::looks_here;
use crate::testkit::scratch::Scratch;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, SystemTime};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn out(text: impl Into<String>) -> Detail {
    Detail::Output(text.into())
}

/// What call number `at` of the Thread called `tag` printed: no two calls print the same, and no other test's lines are these.
fn printed(tag: &str, at: usize) -> Vec<Detail> {
    (0..8).map(|line| out(format!("{tag} call {at} line {line} {}", "x".repeat(40)))).collect()
}

/// The names that `folder` lists.
fn names_in(folder: &Path) -> BTreeSet<String> {
    std::fs::read_dir(folder).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
}

/// The first `count` calls of the Thread `tag`, filed into `folder`, as the engine does for each call that printed a lot.
fn file_calls(folder: &Path, tag: &str, count: usize) -> Vec<(String, usize)> {
    (0..count).map(|at| file_into(folder, &printed(tag, at)).expect("it is filed")).collect()
}

/// Every call of `filed` reads back as what it printed.
fn assert_all_read_back(folder: &Path, tag: &str, filed: &[(String, usize)]) {
    for (at, (name, held)) in filed.iter().enumerate() {
        assert_eq!(whole_in(folder, name, *held), Some(printed(tag, at)), "call {at}");
    }
}

fn set_used(path: &Path, when: SystemTime) {
    std::fs::OpenOptions::new().write(true).open(path).unwrap().set_modified(when).unwrap();
}

fn used(path: &Path) -> SystemTime {
    std::fs::metadata(path).unwrap().modified().unwrap()
}

/// Which file each name is, as the disk numbers them: a file that is written again is another one.
#[cfg(unix)]
fn which_files(folder: &Path, filed: &[(String, usize)]) -> Vec<u64> {
    use std::os::unix::fs::MetadataExt as _;
    filed.iter().map(|(name, _)| std::fs::metadata(folder.join(name)).unwrap().ino()).collect()
}

#[test]
fn a_thread_that_files_hundreds_of_new_outputs_looks_through_the_folder_once() {
    let scratch = Scratch::new("filed-once");
    let folder = scratch.path();
    let before = looks_here();
    let filed = file_calls(folder, "once", 300);
    assert_eq!(looks_here() - before, 1, "the folder is looked through at the first file that is made in it, and not at each");
    assert_eq!(filed.iter().map(|(name, _)| name).collect::<BTreeSet<_>>().len(), 300, "each call has a file of its own");
    assert_all_read_back(folder, "once", &filed);
    assert_eq!(names_in(folder).len(), 300, "nothing is in the folder but the files: no piece of a write is left beside them");
}

#[test]
fn what_is_held_already_is_asked_for_again_and_neither_written_nor_looked_for() {
    let scratch = Scratch::new("filed-held");
    let folder = scratch.path();
    let first = file_calls(folder, "held", 40);
    let stale = SystemTime::now() - 3 * DAY;
    for (name, _) in &first {
        set_used(&folder.join(name), stale);
    }
    #[cfg(unix)]
    let files = which_files(folder, &first);
    let looks = looks_here();
    let again = file_calls(folder, "held", 40);
    assert_eq!(again, first, "told again, each call is the file that was made for it");
    assert_eq!(looks_here(), looks, "where every file is there, no folder is looked through");
    for (name, _) in &first {
        assert!(used(&folder.join(name)) > stale + DAY, "asked for again, a file is as young as the telling, so that the sweep keeps it");
    }
    #[cfg(unix)]
    assert_eq!(which_files(folder, &first), files, "a file that is held is not written again");
    assert_all_read_back(folder, "held", &first);
}

#[test]
fn new_and_changed_and_held_files_are_each_made_whole_or_left_as_they_are() {
    let scratch = Scratch::new("filed-mix");
    let folder = scratch.path();
    let first = file_calls(folder, "mix", 12);
    // Calls 0 to 3 are new to this telling, 4 and 5 are cut by a byte and 6 and 7 are longer than the text (they are no longer what the name is made of), 8 to 11 are as they were.
    for (name, _) in &first[..4] {
        std::fs::remove_file(folder.join(name)).unwrap();
    }
    for (name, _) in &first[4..6] {
        let length = std::fs::metadata(folder.join(name)).unwrap().len();
        std::fs::OpenOptions::new().write(true).open(folder.join(name)).unwrap().set_len(length - 1).unwrap();
    }
    for (name, _) in &first[6..8] {
        let mut file = std::fs::OpenOptions::new().append(true).open(folder.join(name)).unwrap();
        std::io::Write::write_all(&mut file, b"more\n").unwrap();
    }
    #[cfg(unix)]
    let held = which_files(folder, &first[8..]);
    let looks = looks_here();
    let again = file_calls(folder, "mix", 12);
    assert_eq!(again, first, "the same names, whatever stood at them");
    assert_all_read_back(folder, "mix", &again);
    #[cfg(unix)]
    assert_eq!(which_files(folder, &first[8..]), held, "the files that were whole were not written again");
    assert_eq!(looks_here(), looks, "this process looked through the folder when it made its first file, and a file that is new later makes no second look");
    assert_eq!(names_in(folder).len(), 12, "no file and no piece but the twelve");
}

#[test]
fn the_same_text_twice_is_one_file() {
    let scratch = Scratch::new("filed-twice");
    let folder = scratch.path();
    let lines = printed("twice", 0);
    let first = file_into(folder, &lines).expect("it is filed");
    let second = file_into(folder, &lines).expect("it is filed");
    assert_eq!(first, second);
    assert_eq!(names_in(folder), BTreeSet::from([first.0.clone()]), "one file, and no piece beside it");
    assert_eq!(whole_in(folder, &first.0, first.1), Some(lines));
}

/// Two writers that make the same file at the same moment are two windows (or the engines of two Threads that ran the same command): threads stand for them here. It runs where a rename
/// over a name that another writer holds always goes through; where it may be refused, that is `atomic_file`'s own matter and not what this tests.
#[cfg(unix)]
#[test]
fn writers_that_file_the_same_text_at_the_same_moment_leave_one_whole_file() {
    let scratch = Scratch::new("filed-same-moment");
    let folder = scratch.path().to_path_buf();
    let lines = printed("same-moment", 0);
    let named: Vec<(String, usize)> = std::thread::scope(|scope| {
        let each: Vec<_> = (0..8).map(|_| scope.spawn(|| file_into(&folder, &lines).expect("it is filed"))).collect();
        each.into_iter().map(|filing| filing.join().unwrap()).collect()
    });
    assert_eq!(named.iter().collect::<BTreeSet<_>>().len(), 1, "one text is one name");
    assert_eq!(names_in(&folder), BTreeSet::from([named[0].0.clone()]), "one file, and no piece of the writes that lost");
    assert_eq!(whole_in(&folder, &named[0].0, named[0].1), Some(lines));
}

#[test]
fn a_restore_that_was_cut_short_is_finished_by_the_next_one_and_the_dead_leave_nothing_behind() {
    // What the first open of a Thread of twenty calls got to before its process was killed: eight files are whole, and the ninth was being written.
    let earlier = Scratch::new("filed-cut-earlier");
    let all = file_calls(earlier.path(), "cut", 20);
    let scratch = Scratch::new("filed-cut");
    let folder = scratch.create();
    for (name, _) in &all[..8] {
        std::fs::copy(earlier.join(name), folder.join(name)).unwrap();
    }
    let ninth = &all[8].0;
    let dead = folder.join(format!("{ninth}.3999999-1.part"));
    let own = folder.join(format!("{ninth}.{}-9999.part", std::process::id()));
    let running = folder.join(format!("{ninth}.1-1.part"));
    // What no crash made, in a folder that is Cursio's own and so holds nothing else, is not a piece to take: the names that only have the shape of one.
    let others = [
        folder.join("report.2019-12.part"),
        folder.join(format!("{ninth}x.3999999-1.part")),
        folder.join(format!("{ninth}.3999999-1.keep")),
        folder.join("notes.3999999-1.part"),
    ];
    for path in [&dead, &own, &running].into_iter().chain(&others) {
        std::fs::write(path, b"half").unwrap();
    }
    #[cfg(unix)]
    let whole = which_files(folder, &all[..8]);
    // The next open files all twenty: it is a process that has made no look at the folder yet.
    let before = looks_here();
    let again = file_calls(folder, "cut", 20);
    assert_eq!(again, all);
    assert_eq!(looks_here() - before, 1, "one look at the folder, for the first file that is new to it");
    assert_all_read_back(folder, "cut", &again);
    #[cfg(unix)]
    assert_eq!(which_files(folder, &all[..8]), whole, "the files that were whole are not written again");
    assert!(!dead.exists(), "the piece of a write that was cut off with its process is taken away");
    for stays in [&own, &running].into_iter().chain(&others) {
        assert!(stays.exists(), "{stays:?} is no piece of a process that is gone");
    }
}

#[test]
fn a_file_that_is_asked_for_again_outlives_the_sweep_that_takes_the_files_that_are_not() {
    let scratch = Scratch::new("filed-asked");
    let folder = scratch.path();
    let first = file_calls(folder, "asked", 6);
    for (name, _) in &first {
        set_used(&folder.join(name), SystemTime::now() - 8 * DAY);
    }
    // The Thread is told again as far as its third call: those are young again, and the rest are a week and a day old.
    for at in 0..3 {
        file_into(folder, &printed("asked", at)).expect("it is filed");
    }
    sweep(folder, SystemTime::now());
    for (at, (name, _)) in first.iter().enumerate() {
        assert_eq!(folder.join(name).exists(), at < 3, "call {at}");
    }
}

#[test]
fn a_file_that_the_sweep_took_is_made_again_and_never_reads_as_another() {
    let scratch = Scratch::new("filed-swept");
    let folder = scratch.path();
    let first = file_calls(folder, "swept", 5);
    // A folder that may hold nothing takes them all.
    sweep_to(folder, SystemTime::now(), 0);
    assert!(names_in(folder).is_empty());
    for (name, held) in &first {
        assert_eq!(whole_in(folder, name, *held), None, "a file that went is not found, and no other stands at its name");
    }
    let again = file_calls(folder, "swept", 5);
    assert_eq!(again, first);
    assert_all_read_back(folder, "swept", &again);
}

#[test]
fn a_file_that_is_gone_is_not_touched_and_one_that_cannot_be_written_is_there_still() {
    let scratch = Scratch::new("filed-touch");
    let folder = scratch.create();
    assert!(!touched(&folder.join("0123456789abcdef.out")), "what the sweep of another window took between the look and the touch is to be made again");
    let filed = file_calls(folder, "touch", 1);
    assert!(touched(&folder.join(&filed[0].0)));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let path = folder.join(&filed[0].0);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o400)).unwrap();
        assert!(touched(&path), "a file that is there and is read as it is, is held");
        let files = which_files(folder, &filed);
        assert_eq!(file_calls(folder, "touch", 1), filed);
        assert_eq!(which_files(folder, &filed), files, "and it is not written over");
    }
}

#[cfg(unix)]
#[test]
fn what_one_thread_reads_back_is_never_the_text_of_another_whatever_the_sweep_takes() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let scratch = Scratch::new("filed-threads");
    let folder = scratch.path().to_path_buf();
    let per_thread = 60;
    let done = AtomicBool::new(false);
    let filed: Vec<(String, Vec<(String, usize)>)> = std::thread::scope(|scope| {
        // A sweep that keeps a few files only and runs for as long as the others file: a file is gone at any moment between the filing and the reading of it.
        let sweeping = scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                sweep_to(&folder, SystemTime::now(), 3_000);
                std::thread::yield_now();
            }
        });
        let threads: Vec<_> = (0..6)
            .map(|thread| {
                let (folder, tag) = (&folder, format!("thread-{thread}"));
                scope.spawn(move || {
                    let mut filed = Vec::new();
                    for at in 0..per_thread {
                        let (name, held) = file_into(folder, &printed(&tag, at)).expect("it is filed");
                        // A file that is there is the call's own, whole; one that the sweep took is not there, and nothing else is read in its place.
                        if let Some(rows) = whole_in(folder, &name, held) {
                            assert_eq!(rows, printed(&tag, at), "{tag} call {at}");
                        }
                        filed.push((name, held));
                    }
                    (tag, filed)
                })
            })
            .collect();
        // The sweep is stopped before a thread that failed is reported, or the test would wait for it for good.
        let ended: Vec<_> = threads.into_iter().map(|thread| thread.join()).collect();
        done.store(true, Ordering::Relaxed);
        sweeping.join().unwrap();
        ended.into_iter().map(|result| result.unwrap()).collect()
    });
    let names: BTreeSet<&String> = filed.iter().flat_map(|(_, calls)| calls.iter().map(|(name, _)| name)).collect();
    assert_eq!(names.len(), 6 * per_thread, "no two calls of any Thread share a name");
    // With the sweep over, every Thread's calls are made again where they went and read back as their own.
    for (tag, calls) in &filed {
        let again = file_calls(&folder, tag, calls.len());
        assert_eq!(&again, calls);
        assert_all_read_back(&folder, tag, &again);
    }
}

#[cfg(unix)]
#[test]
fn the_folder_and_its_files_are_the_users_alone() {
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("filed-private");
    let (name, _) = file_into(scratch.path(), &printed("private", 0)).expect("it is filed");
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(scratch.path()), 0o700);
    assert_eq!(mode(&scratch.join(name)), 0o600);
}
