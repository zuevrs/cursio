//! The first run (`command_link::first_run`, `build115_new_tab_starts_calm`, t6): the command is linked once, by itself, the first time a Cursio that stands in
//! Applications runs, and never again by itself after the person removes it; a copy that stands elsewhere, a shell that did not answer and a `cursio` of
//! somebody else's leave nothing of their own behind. The Mac is a made-up one in memory (`MemoryDisk`) and the mark is a scratch folder's, so no test
//! writes where the person's own command would go.

use super::first_run::*;
use super::world::MemoryDisk;
use super::*;
use crate::testkit::scratch::Scratch;

const APP: &str = "/Applications/Cursio.app/Contents/MacOS/cursio";
const HOME: &str = "/Users/me";
const LOCAL: &str = "/Users/me/.local/bin";

/// A Mac with `~/.local/bin` open to Cursio and `/opt/homebrew/bin` closed to it.
fn mac() -> MemoryDisk {
    MemoryDisk::default().folder(LOCAL, false).folder("/opt/homebrew/bin", true)
}

fn search() -> Vec<PathBuf> {
    vec![PathBuf::from(LOCAL), PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/bin")]
}

fn know<'a>(binary: Option<&'a PathBuf>, path: Option<&'a Vec<PathBuf>>, home: &'a PathBuf) -> Know<'a> {
    Know { binary: binary.map(PathBuf::as_path), path: path.map(Vec::as_slice), home }
}

fn folder(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let dir = crate::os_fs::canonical(scratch.create()).unwrap();
    (scratch, dir)
}

#[test]
fn the_first_run_in_applications_links_the_command_once_and_leaves_one_word_in_the_data_folder() {
    let (_keep, data) = folder("first-run-once");
    let (app, path, home, disk) = (PathBuf::from(APP), search(), PathBuf::from(HOME), mac());
    let know = know(Some(&app), Some(&path), &home);
    assert_eq!(read(&data), None);
    assert_eq!(at_first_run(&know, &disk, &data), FirstRun::Linked(PathBuf::from(LOCAL).join(LINK_FILE)));
    assert_eq!(read(&data), Some(Marker::Linked));
    assert_eq!(std::fs::read_to_string(file(&data)).unwrap(), "linked\n", "one word and a line end");
    assert_eq!(state(&know, &disk), State::Linked { at: PathBuf::from(LOCAL).join(LINK_FILE) });
    // The second start does nothing: the mark is there.
    assert_eq!(at_first_run(&know, &disk, &data), FirstRun::NotDue);
}

#[test]
fn a_person_who_removes_the_link_is_never_given_one_again_by_cursio_itself() {
    let (_keep, data) = folder("first-run-removed");
    let (app, path, home, disk) = (PathBuf::from(APP), search(), PathBuf::from(HOME), mac());
    let know = know(Some(&app), Some(&path), &home);
    assert!(matches!(at_first_run(&know, &disk, &data), FirstRun::Linked(_)));
    // What the Remove of Settings does: the link goes and the mark says why.
    assert_eq!(remove(&know, &disk), Ok(vec![PathBuf::from(LOCAL).join(LINK_FILE)]));
    write(&data, Marker::Removed);
    assert_eq!(state(&know, &disk), State::Missing { place: Some(PathBuf::from(LOCAL)) });
    for _ in 0..3 {
        assert_eq!(at_first_run(&know, &disk, &data), FirstRun::NotDue, "a start after a Remove never links by itself");
    }
    assert_eq!(state(&know, &disk), State::Missing { place: Some(PathBuf::from(LOCAL)) }, "and nothing came back");
    assert_eq!(read(&data), Some(Marker::Removed));
}

#[test]
fn a_copy_that_is_not_in_applications_is_left_alone_and_the_first_run_is_still_to_come() {
    let (_keep, data) = folder("first-run-outside");
    let (path, home, disk) = (search(), PathBuf::from(HOME), mac());
    // This copy has no program that a link can last for: it is in Downloads, in a build folder or on a disk image.
    assert_eq!(at_first_run(&know(None, Some(&path), &home), &disk, &data), FirstRun::NotDue);
    assert_eq!(read(&data), None, "no mark: the first run in Applications is still the first");
    assert_eq!(disk.entry(Path::new(LOCAL)), Entry::Nothing, "nothing was linked");
    let app = PathBuf::from(APP);
    assert!(matches!(at_first_run(&know(Some(&app), Some(&path), &home), &disk, &data), FirstRun::Linked(_)), "the copy in Applications links it");
}

#[test]
fn a_shell_that_did_not_answer_leaves_no_mark_and_the_next_start_asks_again() {
    let (_keep, data) = folder("first-run-unknown");
    let (app, home, disk) = (PathBuf::from(APP), PathBuf::from(HOME), mac());
    assert_eq!(at_first_run(&know(Some(&app), None, &home), &disk, &data), FirstRun::NotDue);
    assert_eq!(read(&data), None);
    let path = search();
    assert!(matches!(at_first_run(&know(Some(&app), Some(&path), &home), &disk, &data), FirstRun::Linked(_)));
}

#[test]
fn a_cursio_of_somebody_elses_is_never_replaced_and_the_mark_says_it_was_left() {
    let (_keep, data) = folder("first-run-elsewhere");
    let (app, path, home) = (PathBuf::from(APP), search(), PathBuf::from(HOME));
    let disk = mac().entry_in(LOCAL, Entry::Other);
    assert_eq!(at_first_run(&know(Some(&app), Some(&path), &home), &disk, &data), FirstRun::Looked);
    assert_eq!(read(&data), Some(Marker::Left));
    assert_eq!(disk.entry(Path::new(LOCAL)), Entry::Other, "what stood there stands there");
    // A link that is somebody else's and goes somewhere is left alone just the same.
    let (_keep2, data2) = folder("first-run-elsewhere-link");
    let disk = mac().entry_in(LOCAL, Entry::Link { to: PathBuf::from("/opt/homebrew/Cellar/cursio/bin/cursio"), works: true });
    assert_eq!(at_first_run(&know(Some(&app), Some(&path), &home), &disk, &data2), FirstRun::Looked);
    assert_eq!(disk.entry(Path::new(LOCAL)), Entry::Link { to: PathBuf::from("/opt/homebrew/Cellar/cursio/bin/cursio"), works: true });
}

#[test]
fn a_link_that_is_there_and_right_is_the_persons_own_and_one_that_goes_to_another_copy_is_left() {
    let (app, path, home) = (PathBuf::from(APP), search(), PathBuf::from(HOME));
    let (_keep, data1) = folder("first-run-right");
    let disk = mac().entry_in(LOCAL, Entry::Link { to: app.clone(), works: true });
    assert_eq!(at_first_run(&know(Some(&app), Some(&path), &home), &disk, &data1), FirstRun::Looked);
    assert_eq!(read(&data1), Some(Marker::Asked), "it was there: the person made it, and the row does not say that Cursio did");
    let (_keep2, data2) = folder("first-run-stale");
    let old = PathBuf::from("/Applications/Cursio Old.app/Contents/MacOS/cursio");
    let disk = mac().entry_in(LOCAL, Entry::Link { to: old.clone(), works: false });
    assert_eq!(at_first_run(&know(Some(&app), Some(&path), &home), &disk, &data2), FirstRun::Looked);
    assert_eq!(read(&data2), Some(Marker::Left));
    assert_eq!(disk.entry(Path::new(LOCAL)), Entry::Link { to: old, works: false }, "a link to another copy is the person's to repair, in Settings");
}

#[test]
fn no_folder_that_is_open_to_cursio_means_no_link_and_a_mark_that_it_was_left() {
    let (_keep, data) = folder("first-run-no-place");
    let (app, home) = (PathBuf::from(APP), PathBuf::from(HOME));
    let path = vec![PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/bin")];
    let disk = mac();
    assert_eq!(at_first_run(&know(Some(&app), Some(&path), &home), &disk, &data), FirstRun::Looked);
    assert_eq!(read(&data), Some(Marker::Left));
    assert_eq!(disk.entry(Path::new("/opt/homebrew/bin")), Entry::Nothing, "no password was asked and nothing was written in a folder that is closed");
}

#[test]
fn a_mark_that_cannot_be_read_is_read_as_none_and_one_that_cannot_be_written_is_no_fault() {
    let (app, path, home) = (PathBuf::from(APP), search(), PathBuf::from(HOME));
    // A file that says a word that is not one of ours (changed by hand, or by a later Cursio) is read as not there.
    let (_keep, data1) = folder("first-run-garbage");
    std::fs::write(file(&data1), "something else\n").unwrap();
    assert_eq!(read(&data1), None);
    std::fs::write(file(&data1), vec![b'x'; 1 << 20]).unwrap();
    assert_eq!(read(&data1), None, "a megabyte of nothing is nothing");
    // A folder where the file should be: the link is made, and the mark is not, and nothing panics.
    let (_keep2, data2) = folder("first-run-folder");
    std::fs::create_dir(file(&data2)).unwrap();
    let disk = mac();
    assert!(matches!(at_first_run(&know(Some(&app), Some(&path), &home), &disk, &data2), FirstRun::Linked(_)));
    assert_eq!(read(&data2), None);
    // A data folder that is not there at all is made for the mark (as `atomic_file` makes a folder for a file), and one that cannot be is let be.
    let (_keep3, data3) = folder("first-run-missing-folder");
    let deeper = data3.join("not/yet");
    write(&deeper, Marker::Left);
    assert_eq!(read(&deeper), Some(Marker::Left));
    let blocked = data3.join("file-not-folder");
    std::fs::write(&blocked, "x").unwrap();
    write(&blocked.join("inside"), Marker::Left);
    assert_eq!(read(&blocked.join("inside")), None);
}

#[test]
fn every_marker_is_read_back_as_it_was_written_and_nothing_else_is_a_marker() {
    let (_keep, data) = folder("first-run-words");
    for marker in [Marker::Linked, Marker::Asked, Marker::Removed, Marker::Left] {
        write(&data, marker);
        assert_eq!(read(&data), Some(marker));
    }
    for word in ["", "Linked", " ", "linked asked", "\u{1f642}", "linked\u{0}"] {
        std::fs::write(file(&data), word).unwrap();
        assert_eq!(read(&data), None, "{word:?}");
    }
}

#[test]
fn a_copy_outside_applications_is_told_apart_by_where_it_stands_and_only_an_ordinary_folder_is_offered_a_line() {
    for (program, kind) in [
        ("/Volumes/Cursio/Cursio.app/Contents/MacOS/cursio", Outside::Image),
        ("/Volumes/Cursio \u{1f642}/Cursio.app/Contents/MacOS/cursio", Outside::Image),
        ("/private/var/folders/xx/T/AppTranslocation/6E2A-1/d/Cursio.app/Contents/MacOS/cursio", Outside::Moved),
        ("/Users/me/Downloads/Cursio.app/Contents/MacOS/cursio", Outside::Elsewhere),
        ("/Users/me/cursio/target/release/cursio", Outside::Elsewhere),
        ("/Volumes", Outside::Elsewhere),
        ("cursio", Outside::Elsewhere),
        ("", Outside::Elsewhere),
    ] {
        assert_eq!(outside_of(Path::new(program)), kind, "{program}");
    }
    let (path, home, disk) = (search(), PathBuf::from(HOME), mac());
    let know = know(None, Some(&path), &home);
    let running = Path::new("/Users/me/Downloads/It's \u{1f642} Cursio.app/Contents/MacOS/cursio");
    let line = by_hand_outside(running, &know, &disk);
    // The link is in the first of the places that the shell searches and Cursio can write to, and its name is joined with the separator of the system.
    let link = Path::new(HOME).join(".local").join("bin").join(LINK_FILE).display().to_string();
    let wanted = if cfg!(windows) {
        format!("New-Item -ItemType SymbolicLink -Force -Path '{link}' -Target '/Users/me/Downloads/It''s \u{1f642} Cursio.app/Contents/MacOS/cursio'")
    } else {
        format!("ln -sf '/Users/me/Downloads/It'\\''s \u{1f642} Cursio.app/Contents/MacOS/cursio' '{link}'")
    };
    assert_eq!(line, wanted, "quoted for the shell of the system, into the first folder that the shell searches and Cursio can write to");
    let words = outside_words(Outside::Elsewhere, Some(&line));
    assert!(words.starts_with("This copy is not in Applications, so Cursio left the command alone"), "{words}");
    assert!(words.ends_with(&format!("To link it yourself, run: {line}")), "{words}");
    for kind in [Outside::Image, Outside::Moved] {
        let words = outside_words(kind, None);
        assert!(words.contains("Applications") && !words.contains("ln -s"), "a copy that a link would not last for is never offered one: {words}");
    }
    assert!(!outside_words(Outside::Elsewhere, None).contains("run:"));
}

#[test]
fn the_made_up_mac_of_a_copy_that_is_outside_says_where_it_stands_and_the_one_in_applications_says_nothing() {
    let outside = world::World::made_up(world::Made::Outside);
    let (kind, line) = outside.outside().expect("a copy outside says where it stands");
    assert_eq!(kind, Outside::Elsewhere);
    // A Unix links with `ln -sf` and names the program first, Windows with PowerShell's `New-Item`, which names the link first.
    let begins = if cfg!(windows) { "New-Item -ItemType SymbolicLink -Force -Path " } else { "ln -sf '/Users/demo/Downloads/Cursio.app/Contents/MacOS/cursio'" };
    assert!(line.as_deref().is_some_and(|line| line.starts_with(begins) && line.contains("/Users/demo/Downloads/Cursio.app/Contents/MacOS/cursio'")), "{line:?}");
    assert_eq!(outside.by_hand(), line, "the button that copies the line copies this one");
    for made in [world::Made::Missing, world::Made::Linked, world::Made::Stale, world::Made::Another, world::Made::Elsewhere, world::Made::NoPlace, world::Made::Unknown] {
        assert_eq!(world::World::made_up(made).outside(), None, "{made:?}: a copy in Applications is linked, not left");
    }
}
