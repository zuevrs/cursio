//! What the chips of an answer ask of the disk, told by a disk that is none (`testkit::fake_disk`): it writes down every path it is asked about and gives none to the system. The disk is asked about a path only where a
//! folder of the Thread holds it, however an agent spells it, and a share or a drive that the Thread has no part in is never asked, whether the words are read once or again with each piece of an answer that comes. A folder
//! that does not answer holds the reading of the words for one moment and no more, and what it says after that is for the Thread that asked, not for the one that was switched to or let go meanwhile. The computers, shares
//! and drives are made up, and the system is asked of none: a drive letter of a test may be one that this computer has, and nothing is read from it.

use super::*;
use crate::stuck_disk::{hear_late, late_answers};
use crate::testkit::fake_disk::FakeDisk;
use crate::testkit::stuck_disk::{ASKED_LATE_HERE, PATIENCE_QUICK, QUICK_HERE, WAITED_LATE_HERE, held_disk, until_said};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

thread_local! {
    /// The number of the test that runs on this thread (`scene`).
    static SCENE: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Begins a test: the folders and the computers that it makes up have a name that no other test has. A place that the disk is asked about is one for the whole program, so that two tests that run together and
/// ask about one folder would answer, hold and be told for each other.
fn scene() {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    SCENE.with(|scene| scene.set(Some(NEXT.fetch_add(1, Ordering::Relaxed))));
}

/// The name of the made-up computer, and of the made-up folder that every folder of the test is in.
fn host() -> String {
    format!("probe-scope-{}-{}", std::process::id(), SCENE.with(Cell::get).expect("a test begins with `scene()`"))
}

/// A folder of a project that is made up, in the spelling of this system: on a drive that this computer may have, and in a folder that it does not.
fn made_up(tail: &str) -> PathBuf {
    let host = host();
    if cfg!(windows) { PathBuf::from(format!(r"C:\{host}\{}", tail.replace('/', r"\"))) } else { PathBuf::from(format!("/{host}/{tail}")) }
}

/// The text of a path, as an agent writes it into code.
fn said(path: &Path) -> String {
    path.to_str().expect("a path of text").to_string()
}

/// Waits until the disk has been asked about `count` paths: a question is read on a thread of the disk's own, which may not have begun when the look that handed it over has gone on without it.
fn until_asked(disk: &FakeDisk, count: usize) {
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while disk.asked().len() < count && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn the_disk_is_asked_about_a_file_below_a_folder_of_the_thread_and_about_no_other() {
    scene();
    let (own, beside) = (made_up("work/alpha"), made_up("work/beta"));
    let (mine, theirs, near) = (own.join("src").join("a.rs"), beside.join("src").join("a.rs"), made_up("work/alpha-old/src/a.rs"));
    // Every one of them is there, so that a path that was asked about would be a chip as well as a line of the record.
    let disk = FakeDisk::with_files([&mine, &theirs, &near]);
    for code in ["src/a.rs", "./src/a.rs", said(&mine).as_str()] {
        let chip = chip_of_in(&own, &[], code).unwrap_or_else(|| panic!("{code}: a file below the folder of the Thread that is there is a chip"));
        assert_eq!(chip.path, mine, "{code}");
        assert_eq!(disk.take(), [mine.clone()], "{code}: the disk was asked about the file and no other");
    }
    for code in [said(&theirs).as_str(), said(&near).as_str(), "../beta/src/a.rs", "src/../../beta/src/a.rs"] {
        assert!(chip_of_in(&own, &[], code).is_none(), "{code}: a file that no folder of the Thread holds stays code");
    }
    let asked = disk.take();
    assert!(asked.is_empty(), "and the disk was asked about none of them: {asked:?}");
}

#[test]
fn a_folder_that_the_agent_has_besides_its_own_is_asked_for_its_files_and_one_that_it_was_not_given_is_not() {
    scene();
    let (own, web, other) = (made_up("work/alpha"), made_up("work/web"), made_up("notes"));
    let (in_web, in_other) = (web.join("src").join("index.ts"), other.join("src").join("index.ts"));
    let disk = FakeDisk::with_files([&in_web, &in_other]);
    let also = std::slice::from_ref(&web);
    let chip = chip_of_in(&own, also, &said(&in_web)).expect("a file of a folder that the agent has is a chip");
    assert_eq!((chip.path.clone(), chip.repo.as_deref()), (in_web.clone(), Some("web")));
    assert_eq!(disk.take(), [in_web], "and it is asked about under its own folder");
    assert!(chip_of_in(&own, also, &said(&in_other)).is_none(), "a folder that no one gave the Thread holds no file of it");
    assert!(chip_of_in(&PathBuf::new(), also, &said(&in_other)).is_none(), "nor does a Thread that has no folder of its own take everything for its own");
    let asked = disk.take();
    assert!(asked.is_empty(), "and none of them was asked of the disk: {asked:?}");
}

/// The Thread has no folder of its own (the pane did not say one): everything is below an empty folder by the words, and none of it is the Thread's.
#[test]
fn a_thread_with_an_empty_folder_asks_the_disk_about_no_whole_path() {
    scene();
    let someone = made_up("anywhere/src/a.rs");
    let disk = FakeDisk::with_files([&someone]);
    assert!(chip_of_in(Path::new(""), &[], &said(&someone)).is_none());
    assert!(chip_of_in(Path::new(""), &[], "src/a.rs").is_none(), "a path that is not whole is read against no folder");
    let asked = disk.take();
    assert!(asked.is_empty(), "{asked:?}");
}

/// What a share, a device or a drive that no folder of the Thread is on is: none of it is asked about, in any spelling that a person or a program writes.
#[cfg(windows)]
#[test]
fn a_share_a_device_or_a_drive_that_the_thread_has_no_part_in_is_not_asked_about_however_the_answer_spells_it() {
    scene();
    let host = host();
    let own = made_up("work/alpha");
    let leaving = [
        // Another computer's: a share that has the name of the project is not the project, and a long form is no other.
        format!(r"\\{host}\share\work\alpha\src\a.rs"),
        format!("//{host}/share/a.rs"),
        format!(r"\\?\UNC\{host}\share\a.rs"),
        format!(r"\\{host}.example.com\share\a.rs"),
        r"\\wsl$\Ubuntu\home\me\a.rs".to_string(),
        r"\\wsl.localhost\Ubuntu\home\me\a.rs".to_string(),
        r"\\.\pipe\probe-scope.rs".to_string(),
        r"\\.\C:\work\alpha\src\a.rs".to_string(),
        // A drive that the Thread's folder is not on: a mapped drive is one of these, and no word of a path tells it from a disk of this computer.
        r"Z:\data\a.rs".to_string(),
        "z:/data/a.rs".to_string(),
        r"\\?\Z:\data\a.rs".to_string(),
        "Z:a.rs".to_string(),
        r"D:\work\alpha\src\a.rs".to_string(),
        // The drive of the Thread, and below no folder of it.
        said(&made_up("work/alpha-old/src/a.rs")),
        said(&made_up("work/alphabet/src/a.rs")),
        format!(r"{}\..\beta\a.rs", own.display()),
        r"..\beta\a.rs".to_string(),
        r"..\..\..\..\..\Windows\win.ini".to_string(),
    ];
    let disk = FakeDisk::with_files(leaving.iter());
    for code in &leaving {
        assert!(chip_of_in(&own, &[], code).is_none(), "{code}: no folder of the Thread holds it, and it is code");
    }
    let asked = disk.take();
    assert!(asked.is_empty(), "the disk was asked about none of them: {asked:?}");
}

/// A file of the Thread's own folder is asked about however the folder and the file are spelled: Windows does not tell the spellings apart, and `Path::starts_with` does.
#[cfg(windows)]
#[test]
fn a_file_of_the_thread_is_asked_about_in_every_spelling_of_its_drive_and_folder() {
    scene();
    let own = made_up("work/alpha");
    let whole = own.join("src").join("a.rs");
    let text = said(&whole);
    let disk = FakeDisk::with_files([&whole]);
    let spellings = [
        r"src\a.rs".to_string(),
        "src/a.rs".to_string(),
        r".\src\a.rs".to_string(),
        text.clone(),
        text.replace('\\', "/"),
        text.to_lowercase(),
        text.to_uppercase(),
        format!(r"\\?\{text}"),
        format!("{text}:12"),
    ];
    for code in &spellings {
        let chip = chip_of_in(&own, &[], code).unwrap_or_else(|| panic!("{code}: a file of the Thread's folder is a chip, whatever way the folder is written"));
        assert!(crate::os_fs::same_place(&chip.path, &whole), "{code}: {:?}", chip.path);
        let asked = disk.take();
        assert!(matches!(asked.as_slice(), [one] if crate::os_fs::same_place(one, &whole)), "{code}: the disk was asked about the file and no other: {asked:?}");
    }
}

/// The folder that a Thread was given is told by its program in the long form (`canonicalize`), and an agent writes the short one; or the folder is a share, and the agent writes it in capitals.
#[cfg(windows)]
#[test]
fn a_folder_that_was_given_in_the_long_form_or_on_a_share_holds_the_files_that_are_written_in_the_other_spellings() {
    scene();
    let host = host();
    let (own, long_own) = (made_up("work/alpha"), PathBuf::from(format!(r"\\?\{}", made_up("work/alpha").display())));
    let (share, long_share) = (PathBuf::from(format!(r"\\{host}\Share\Proj")), PathBuf::from(format!(r"\\?\UNC\{host}\Share\Proj")));
    let (in_own, in_share) = (own.join("src").join("a.rs"), share.join("src").join("a.rs"));
    let disk = FakeDisk::with_files([&in_own, &in_share]);
    let words = [
        (&long_own, r"src\a.rs".to_string(), &in_own),
        (&long_own, said(&in_own), &in_own),
        (&long_own, said(&in_own).to_lowercase().replace('\\', "/"), &in_own),
        (&long_share, r"src\a.rs".to_string(), &in_share),
        (&share, format!("//{}/share/proj/src/a.rs", host.to_uppercase()), &in_share),
        (&long_share, said(&in_share), &in_share),
    ];
    for (folder, code, file) in words {
        let chip = chip_of_in(folder, &[], &code).unwrap_or_else(|| panic!("{code} in {}: the folder holds the file", folder.display()));
        assert!(crate::os_fs::same_place(&chip.path, file), "{code}: {:?}", chip.path);
        let asked = disk.take();
        assert!(matches!(asked.as_slice(), [one] if crate::os_fs::same_place(one, file)), "{code}: asked about the file and no other: {asked:?}");
    }
    // What lies beside either of them, on the same drive or on the same computer, and on a drive that is mapped, is held by neither.
    for (folder, code) in [
        (&long_own, said(&made_up("work/beta/src/a.rs"))),
        (&long_own, r"Z:\work\alpha\src\a.rs".to_string()),
        (&share, format!(r"\\{host}\Share\Other\src\a.rs")),
        (&share, format!(r"\\{host}\Other\Proj\src\a.rs")),
        (&share, format!(r"\\{host}-two\Share\Proj\src\a.rs")),
        (&long_share, r"Z:\Proj\src\a.rs".to_string()),
    ] {
        assert!(chip_of_in(folder, &[], &code).is_none(), "{code} beside {}", folder.display());
    }
    let asked = disk.take();
    assert!(asked.is_empty(), "and none of them was asked of the disk: {asked:?}");
}

/// The agent has a folder on a drive that is mapped to a share (no word tells it from a disk of this computer) and a share of its own: each is asked about for its own files, and the drive and the share that were not given are not.
#[cfg(windows)]
#[test]
fn a_folder_on_a_mapped_drive_that_the_agent_was_given_is_asked_for_its_files_and_the_rest_of_the_drive_is_not() {
    scene();
    let own = made_up("work/alpha");
    let (given, in_given, elsewhere) = (PathBuf::from(r"Z:\Shared"), PathBuf::from(r"Z:\Shared\docs\a.md"), PathBuf::from(r"Z:\Other\docs\a.md"));
    let disk = FakeDisk::with_files([&in_given, &elsewhere]);
    let also = std::slice::from_ref(&given);
    let chip = chip_of_in(&own, also, r"z:/shared/docs/a.md").expect("a file of the folder that the agent has");
    assert_eq!(chip.repo.as_deref(), Some("Shared"));
    assert_eq!(disk.take().len(), 1);
    for code in [said(&elsewhere), r"Z:\SharedToo\docs\a.md".to_string(), r"Y:\Shared\docs\a.md".to_string()] {
        assert!(chip_of_in(&own, also, &code).is_none(), "{code}");
    }
    let asked = disk.take();
    assert!(asked.is_empty(), "the rest of the drive was asked about by none of them: {asked:?}");
}

/// The Thread's own folder is on a share: the files of that share, below the folder, are the Thread's, and the other shares of the computer, the other computers and the drives are not.
#[cfg(windows)]
#[test]
fn a_thread_on_a_share_asks_about_the_files_below_its_folder_and_about_no_other_share_or_computer() {
    scene();
    let host = host();
    let own = PathBuf::from(format!(r"\\{host}\share\proj"));
    let mine = own.join("src").join("a.rs");
    let disk = FakeDisk::with_files([&mine]);
    for code in [r"src\a.rs".to_string(), said(&mine), said(&mine).to_uppercase().replace('\\', "/")] {
        assert!(chip_of_in(&own, &[], &code).is_some(), "{code}");
        let asked = disk.take();
        assert!(matches!(asked.as_slice(), [one] if crate::os_fs::same_place(one, &mine)), "{code}: {asked:?}");
    }
    for code in [
        format!(r"\\{host}\share\other\src\a.rs"),
        format!(r"\\{host}\share\proj-old\src\a.rs"),
        format!(r"\\{host}\other\proj\src\a.rs"),
        format!(r"\\{host}-two\share\proj\src\a.rs"),
        r"Z:\proj\src\a.rs".to_string(),
        said(&made_up("work/alpha/src/a.rs")),
        r"..\other\src\a.rs".to_string(),
    ] {
        assert!(chip_of_in(&own, &[], &code).is_none(), "{code}");
    }
    let asked = disk.take();
    assert!(asked.is_empty(), "and none of them was asked of the disk: {asked:?}");
}

/// What the files that an agent's calls named (the chips over the field) ask: a path outside the Thread's folder is asked about under its own folder, so that a drive that is gone holds up the look at its own files and no other; a
/// share that the folder is not on is not asked about at all.
#[cfg(windows)]
#[test]
fn the_offers_ask_about_no_share_of_another_computer_and_ask_a_drive_that_is_not_the_projects_under_its_own_place() {
    scene();
    let host = host();
    let own = made_up("work/alpha");
    let (mine, mapped) = (own.join("src").join("a.rs"), PathBuf::from(r"Z:\data\b.md"));
    let disk = FakeDisk::with_files([&mine, &mapped]);
    let share = [format!(r"\\{host}\share\a.rs"), format!("//{host}/share/work/alpha/src/a.rs"), format!(r"\\?\UNC\{host}\share\a.rs"), r"\\.\pipe\x".to_string(), r"\\wsl$\Ubuntu\a.rs".to_string()];
    let shared: Vec<&str> = share.iter().map(String::as_str).collect();
    assert_eq!(super::super::cards::files_there(&shared, Some(own.as_path())), vec![false; shared.len()], "a share is no file of this computer");
    let asked = disk.take();
    assert!(asked.is_empty(), "and none of them was asked of the disk: {asked:?}");
    let said_mapped = said(&mapped);
    assert_eq!(super::super::cards::files_there(&["src/a.rs", said_mapped.as_str()], Some(own.as_path())), [true, true], "the project's file and the file of a drive that is another folder's are both asked about");
    // The two folders are two questions on two threads of the disk, so the order that they were read in is not the order that they were asked in.
    let mut asked = disk.take();
    asked.sort();
    assert_eq!(asked, [mine.clone(), mapped.clone()]);
    assert_eq!(crate::testkit::stuck_disk::said_of("suggest", Path::new(r"Z:\data")), [mapped], "the drive was asked about under the place of its own folder");
    assert_eq!(crate::testkit::stuck_disk::said_of("suggest", &own), [mine], "and the place of the project was asked about its own file and nothing of the drive");
}

/// A Thread whose agent is slow to answer: the first reading of the words is not held by it beyond the moment, and a project that the Thread is switched to before the folder has said anything is a place of its own: it is not
/// held by the folder that is out, and it is not told what that folder says when it comes late.
#[test]
fn a_project_that_is_switched_to_before_a_slow_folder_has_answered_is_held_by_none_of_it_and_is_told_none_of_its_answer() {
    scene();
    let (alpha, beta) = (made_up("work/alpha"), made_up("work/beta"));
    let (in_alpha, in_beta) = (alpha.join("src").join("lib.rs"), beta.join("src").join("lib.rs"));
    let disk = FakeDisk::with_files([&in_alpha, &in_beta]);
    let held = held_disk("chip", &alpha);
    let waited = || WAITED_LATE_HERE.with(Cell::get);
    // The words that name the file come while alpha is the folder of the Thread, and alpha says nothing in the moment: the words stay code, and the reading went on after the moment, as it is for a share.
    QUICK_HERE.with(|quick| quick.set(PATIENCE_QUICK));
    let (began, handed) = (waited(), ASKED_LATE_HERE.with(Cell::get));
    assert!(chip_of_in(&alpha, &[], "src/lib.rs").is_none(), "a folder that has not said is not known to hold the file");
    assert!(waited() - began < crate::testkit::slack_for(Duration::from_millis(500)), "the words were held {:?} by a folder that does not answer", waited() - began);
    assert_eq!(ASKED_LATE_HERE.with(Cell::get) - handed, 1, "the file went to the disk as one question");
    until_asked(&disk, 1);
    assert_eq!(disk.asked(), [in_alpha.clone()], "alpha was asked about the file, and about no other");
    // The Thread is switched to beta before alpha has said anything: beta is a place of its own, and what alpha is out for holds nothing of it.
    QUICK_HERE.with(|quick| quick.set(crate::testkit::slack_for(Duration::from_secs(2))));
    let chip = chip_of_in(&beta, &[], "src/lib.rs").expect("beta says at once");
    assert_eq!(chip.path, in_beta);
    assert_eq!(disk.asked(), [in_alpha.clone(), in_beta.clone()], "and only the files of the folder that the Thread is in are asked about");
    // Alpha says it late: that is alpha's word. The same words in beta are the other file, and nothing is asked for the answer that came.
    held.let_go();
    until_said("chip", &alpha, 1);
    assert_eq!(chip_of_in(&beta, &[], "src/lib.rs").map(|chip| chip.path), Some(in_beta.clone()), "the words are beta's file still");
    assert_eq!(disk.asked(), [in_alpha.clone(), in_beta.clone(), in_beta], "beta is asked about its own file, as it is at each reading, and alpha about nothing more");
    // Switched back, the Thread is told what alpha said, without asking again while it is fresh.
    assert_eq!(chip_of_in(&alpha, &[], "src/lib.rs").map(|chip| chip.path), Some(in_alpha.clone()));
    assert_eq!(disk.asked().iter().filter(|path| **path == in_alpha).count(), 1, "alpha answered once, and what it said late is told");
}

/// The answer is stopped, or its Thread is closed, while a folder is out: nothing listens for it any more, and what the folder says after that is kept for the Thread that asks next.
#[test]
fn a_thread_that_is_let_go_while_a_folder_is_out_is_not_woken_by_it_and_what_the_folder_says_is_kept_for_the_next() {
    scene();
    let alpha = made_up("work/alpha");
    let in_alpha = alpha.join("src").join("lib.rs");
    let disk = FakeDisk::with_files([&in_alpha]);
    let held = held_disk("chip", &alpha);
    QUICK_HERE.with(|quick| quick.set(PATIENCE_QUICK));
    let (closed, open) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (for_closed, for_open) = (closed.clone(), open.clone());
    let closing = hear_late(&[("chip", alpha.clone())], move || {
        for_closed.fetch_add(1, Ordering::SeqCst);
    });
    let _open = hear_late(&[("chip", alpha.clone())], move || {
        for_open.fetch_add(1, Ordering::SeqCst);
    });
    // The words are read again with each piece of the answer that comes while the folder is out: the file is asked about once, and none of the readings waits for it.
    let handed = ASKED_LATE_HERE.with(Cell::get);
    for _piece in 0..5 {
        assert!(chip_of_in(&alpha, &[], "src/lib.rs").is_none());
    }
    assert_eq!(ASKED_LATE_HERE.with(Cell::get) - handed, 1, "the folder that is out is not asked again at each reading");
    until_asked(&disk, 1);
    assert_eq!(disk.asked(), [in_alpha.clone()], "and the disk was asked about the file once");
    // The answer is stopped and its Thread is let go.
    drop(closing);
    held.let_go();
    until_said("chip", &alpha, 1);
    assert_eq!(late_answers("chip", &alpha), 1, "the folder said it once, late");
    assert_eq!(closed.load(Ordering::SeqCst), 0, "a Thread that is let go is not woken by it");
    assert_eq!(open.load(Ordering::SeqCst), 1, "and one that listens is, once");
    assert_eq!(disk.asked(), [in_alpha.clone()], "nothing was asked for what the folder said after");
    // What it said is there for the Thread that asks next, with no question.
    assert_eq!(chip_of_in(&alpha, &[], "src/lib.rs").map(|chip| chip.path), Some(in_alpha));
    assert_eq!(disk.asked().len(), 1);
}
