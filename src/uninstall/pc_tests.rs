//! What the last button of `Remove Cursio` does on a PC (`pc.rs`): which of the two things it is told from the folder alone, the folders that it never moves, and the helper that waits
//! for the program to end before it moves one. Nothing here puts a folder in a real bin or starts an uninstaller: the move is a stand-in that records what it was asked.

use super::*;
use crate::os_process::Pid;
use crate::testkit::scratch::Scratch;
use std::cell::{Cell, RefCell};
use std::ffi::OsString;

/// Something in the folder that is no folder of a build, whatever its name looks like.
fn other(name: &str) -> Entry {
    Entry { name: name.to_string(), build: false, plain: true }
}

/// Model complete builds and stages alongside ordinary files.
fn entries(list: &[&str]) -> Vec<Entry> {
    list.iter().map(|name| {
        let build = name.starts_with(|first: char| first.is_ascii_digit()) || name.to_ascii_lowercase().starts_with(install::STAGE);
        Entry { name: (*name).to_string(), build, plain: !build }
    }).collect()
}

/// What the zip of a release holds at its top, beside the folder of the build.
const ZIP: [&str; 5] = ["cursio.cmd", "cursio-launch.exe", "current", "Read me first.txt", "0.1.0-alpha.2"];

/// What Windows Setup keeps in its folder beside the builds.
const SETUP: [&str; 3] = ["unins000.exe", "unins000.dat", "unins000.msg"];

/// The folder of an install that a test names without making it: a path with a drive on Windows, and a folder of a home anywhere else.
fn root() -> PathBuf {
    PathBuf::from(if cfg!(windows) { r"C:\Users\anna\AppData\Local\Programs\Cursio" } else { "/home/anna/Programs/Cursio" })
}

/// A folder as a zip leaves it, made in a folder of the test's own: a build with its program in it, the launcher and the pointer.
fn zip_folder(scratch: &Scratch) -> PathBuf {
    let folder = scratch.create().join("Cursio");
    std::fs::create_dir_all(folder.join("0.1.0")).unwrap();
    std::fs::write(folder.join("0.1.0").join(crate::win_install::EXE), "x").unwrap();
    for file in ["cursio.cmd", "current"] {
        std::fs::write(folder.join(file), "x").unwrap();
    }
    folder
}

/// What the helper is asked: the number of the program to wait for, and the folder.
fn asked(pid: &str, folder: &Path) -> Vec<String> {
    vec![pid.to_string(), folder.display().to_string()]
}

/// A pace that a test can wait for.
fn quick() -> Pace {
    Pace { most: Duration::from_millis(80), step: Duration::from_millis(1), tries: 3, pause: Duration::from_millis(1) }
}

// ---- which of the two --------------------------------------------------------------------------------------------------------------------

#[test]
fn a_zip_that_was_unpacked_into_a_folder_of_its_own_goes_to_the_bin_as_that_folder() {
    let root = root();
    assert_eq!(leaving(Some(&root), &entries(&ZIP)), Leaving::Folder(root.clone()));
    // A second build and the pointer back, as an update leaves them, and the folder that an update that was cut off leaves, are Cursio's own too.
    let mut after_an_update = entries(&ZIP);
    after_an_update.extend(entries(&["0.1.0-alpha.3", "previous", ".stage-0.1.0-alpha.3"]));
    assert_eq!(leaving(Some(&root), &after_an_update), Leaving::Folder(root));
}

#[test]
fn an_install_of_setup_is_taken_away_by_the_uninstaller_that_setup_left_beside_the_builds() {
    let root = root();
    let mut all = entries(&ZIP);
    all.extend(entries(&SETUP));
    assert_eq!(leaving(Some(&root), &all), Leaving::Setup(root.join("unins000.exe")));
    // What else the folder holds is no matter to it: the uninstaller takes away what Setup put there and nothing else.
    all.push(other("my notes.txt"));
    assert_eq!(leaving(Some(&root), &all), Leaving::Setup(root.join("unins000.exe")));
}

#[test]
fn a_folder_that_holds_more_than_an_install_is_shown_and_never_moved() {
    let root = root();
    // `Downloads`, `holiday.jpg` and `2024-taxes.pdf` are spelt as well as the name of a build is (letters, digits, dots and dashes): what makes a build is the program in its folder.
    for extra in ["Downloads", "holiday.jpg", "2024-taxes.pdf", "desktop.ini", "my notes.txt", "cursio.exe", "unins00.exe", "unins000.txt", "unins0000.exe", ".stage"] {
        let mut all = entries(&ZIP);
        all.push(other(extra));
        assert_eq!(leaving(Some(&root), &all), Leaving::Shared(root.clone()), "{extra} beside the install");
    }
    // The root of a drive is no folder of a program, however plainly the names say that it is one.
    let drive = Path::new(if cfg!(windows) { r"C:\" } else { "/" });
    assert_eq!(leaving(Some(drive), &entries(&ZIP)), Leaving::Shared(drive.to_path_buf()));
}

#[test]
fn a_build_that_runs_where_it_was_made_is_no_install_and_no_uninstaller_of_another_program_is_started() {
    let root = PathBuf::from("target");
    // `target\release\cursio.exe`: the folder above the folder of the build holds builds, and neither a pointer nor a launcher.
    assert_eq!(leaving(Some(&root), &entries(&["release", "debug", ".rustc_info.json", "CACHEDIR.TAG"])), Leaving::Nothing);
    // An uninstaller of another program beside them is not Cursio's to start.
    assert_eq!(leaving(Some(&root), &entries(&["release", "unins000.exe", "unins000.dat"])), Leaving::Nothing);
    assert_eq!(leaving(Some(&root), &[]), Leaving::Nothing);
    assert_eq!(leaving(None, &entries(&ZIP)), Leaving::Nothing);
}

#[test]
fn names_are_read_as_windows_reads_them_with_no_regard_to_case() {
    let root = root();
    let setup = entries(&["CURSIO.CMD", "Cursio-Launch.EXE", "CURRENT", "READ ME FIRST.TXT", "0.1.0", "UNINS000.EXE"]);
    assert_eq!(leaving(Some(&root), &setup), Leaving::Setup(root.join("UNINS000.EXE")));
    let zip = entries(&["CURSIO.CMD", "CURRENT", "0.1.0", ".STAGE-0.1.0", "Previous"]);
    assert_eq!(leaving(Some(&root), &zip), Leaving::Folder(root));
}

#[test]
fn the_folder_of_an_install_is_the_one_above_the_folder_of_the_build_that_runs() {
    let (root, build) = (root(), root().join("0.1.0-alpha.2"));
    assert_eq!(install_root(&build.join("cursio.exe")), Some(root.clone()));
    assert_eq!(install_root(&build.join("CURSIO.EXE")), Some(root), "the name of the program is read with no regard to case");
    assert_eq!(install_root(&build.join("other.exe")), None, "another program in the folder of a build is not it");
    assert_eq!(install_root(&self::root().join("not a build").join("cursio.exe")), None, "a folder with a name that no build has");
    assert_eq!(install_root(Path::new("cursio.exe")), None);
}

#[test]
fn the_names_of_a_folder_are_read_from_the_disk_and_a_folder_that_is_not_there_has_none() {
    let scratch = Scratch::new("pc-names");
    let folder = zip_folder(&scratch);
    let mut found = entries_in(&folder);
    found.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(found, [Entry { name: "0.1.0".to_string(), build: true, plain: false }, other("current"), other("cursio.cmd")]);
    assert_eq!(leaving(Some(&folder), &entries_in(&folder)), Leaving::Folder(folder.clone()), "a folder as the zip leaves it is the one that goes to the bin");
    assert!(entries_in(&scratch.join("nowhere")).is_empty());
}

#[test]
fn a_name_that_a_build_could_have_is_a_build_only_where_the_folder_holds_the_program() {
    let scratch = Scratch::new("pc-builds");
    let folder = zip_folder(&scratch);
    // A file and a folder with no program in it, each spelt as well as the name of a build is.
    std::fs::write(folder.join("2024-taxes.pdf"), "x").unwrap();
    std::fs::create_dir_all(folder.join("Downloads").join("old")).unwrap();
    let found = entries_in(&folder);
    let build = |name: &str| found.iter().find(|entry| entry.name == name).map(|entry| entry.build);
    assert_eq!(build("0.1.0"), Some(true));
    assert_eq!(build("2024-taxes.pdf"), Some(false));
    assert_eq!(build("Downloads"), Some(false));
    assert_eq!(leaving(Some(&folder), &found), Leaving::Shared(folder.clone()), "with them in it the folder is no folder of an install");
}

#[test]
fn the_zip_helper_checks_the_contents_of_stages_and_the_kind_of_known_files() {
    for name in [".stage-notes", ".STAGE-0.1.1", "Read me first.txt", "unins000.exe"] {
        let scratch = Scratch::new("pc-stage-personal");
        let folder = zip_folder(&scratch);
        let extra = folder.join(name);
        std::fs::create_dir(&extra).unwrap();
        if name == ".STAGE-0.1.1" {
            std::fs::write(extra.join(install::EXE), "x").unwrap();
            assert!(is_still_alone(&folder));
        }
        std::fs::write(extra.join("notes.txt"), "keep").unwrap();
        assert_eq!(leaving(Some(&folder), &entries_in(&folder)), Leaving::Shared(folder.clone()), "{name}");
        assert!(!is_still_alone(&folder));
    }
}

#[test]
fn the_zip_helper_leaves_personal_files_inside_a_build_or_its_remote_folder() {
    let scratch = Scratch::new("pc-nested-personal");
    let folder = zip_folder(&scratch);
    let build = folder.join("0.1.0");
    let remote = build.join("remote");
    std::fs::create_dir(&remote).unwrap();
    for file in ["LICENSE", "NOTICES.md", "THIRD-PARTY-LICENSES.txt", install::STAMP] {
        std::fs::File::create(build.join(file)).unwrap();
    }
    for file in ["cursio-linux-x86_64", "cursio-linux-aarch64"] {
        std::fs::File::create(remote.join(file)).unwrap();
    }
    assert!(is_alone(&folder));
    for path in [build.join("notes.txt"), remote.join("notes.txt")] {
        let attempts = Cell::new(0);
        let held = |_: &Path| -> Result<(), Refused> {
            attempts.set(attempts.get() + 1);
            std::fs::File::create(&path).unwrap();
            Err(Refused::Stopped("busy".into()))
        };
        assert_eq!(recycle_with(&asked("1", &folder), &|_: Pid| false, &held, quick()), 3);
        assert_eq!(attempts.get(), 1);
        assert_eq!(leaving(Some(&folder), &entries_in(&folder)), Leaving::Shared(folder.clone()));
        assert!(path.is_file());
        std::fs::remove_file(path).unwrap();
    }
}

#[test]
fn a_link_in_place_of_the_remote_folder_keeps_the_build_out_of_the_bin() {
    let scratch = Scratch::new("pc-remote-link");
    let folder = zip_folder(&scratch);
    let outside = scratch.join("other");
    std::fs::create_dir(&outside).unwrap();
    let link = folder.join("0.1.0").join("remote");
    lead_to(&outside, &link);
    assert!(!is_alone(&folder));
    assert!(!is_still_alone(&folder));
    crate::os_fs::remove_link(&link).unwrap();
}

// ---- the helper --------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_helper_waits_until_the_program_has_ended_and_then_moves_the_folder_once() {
    let scratch = Scratch::new("pc-helper-moves");
    let folder = zip_folder(&scratch);
    let looks = Cell::new(0);
    let moved = RefCell::new(Vec::new());
    let alive = |pid: Pid| -> bool {
        assert_eq!(pid, 4242, "it waits for the program that it was given");
        looks.set(looks.get() + 1);
        looks.get() < 4
    };
    let mover = |what: &Path| -> Result<(), Refused> {
        assert_eq!(looks.get(), 4, "the folder is not moved while the window is there");
        moved.borrow_mut().push(what.to_path_buf());
        Ok(())
    };
    assert_eq!(recycle_with(&asked("4242", &folder), &alive, &mover, quick()), 0);
    assert_eq!(*moved.borrow(), [folder]);
}

#[test]
fn the_helper_moves_nothing_that_is_not_the_folder_of_an_install_and_does_not_wait_for_it() {
    let scratch = Scratch::new("pc-helper-shared");
    let folder = zip_folder(&scratch);
    std::fs::write(folder.join("holiday.jpg"), "x").unwrap();
    let never_moves = |_: &Path| -> Result<(), Refused> { panic!("a folder with a file of someone's own in it was moved") };
    let never_waits = |_: Pid| -> bool { panic!("the helper waited for a folder that it will not move") };
    assert_eq!(recycle_with(&asked("1", &folder), &never_waits, &never_moves, quick()), 3);
    // The folder of the person, and one that is not there, are not installs either.
    let home = scratch.create().to_path_buf();
    assert_eq!(recycle_with(&asked("1", &home), &never_waits, &never_moves, quick()), 3);
    assert_eq!(recycle_with(&asked("1", &scratch.join("nowhere")), &never_waits, &never_moves, quick()), 3);
    assert!(folder.is_dir() && folder.join("holiday.jpg").is_file());
}

#[test]
fn a_file_that_comes_into_the_folder_while_the_helper_waits_keeps_the_folder_where_it_is() {
    let scratch = Scratch::new("pc-helper-late");
    let folder = zip_folder(&scratch);
    let looks = Cell::new(0);
    let alive = |_: Pid| -> bool {
        looks.set(looks.get() + 1);
        if looks.get() == 2 {
            std::fs::write(folder.join("holiday.jpg"), "x").unwrap();
        }
        looks.get() < 4
    };
    let never_moves = |_: &Path| -> Result<(), Refused> { panic!("a folder that a file of someone's own came into was moved") };
    // The most that the helper waits is long, as in the test of the uninstaller below: a disk that is slow to take the file (the scan of a file that was just written, on a machine that has one) is no window that went on,
    // and a pace of 80 ms ended this test with the 4 of a program that did not end on a machine under load.
    let pace = Pace { most: Duration::from_secs(10), ..quick() };
    assert_eq!(recycle_with(&asked("1", &folder), &alive, &never_moves, pace), 3);
    assert!(folder.join("holiday.jpg").is_file() && folder.is_dir());
}

#[test]
fn an_uninstaller_that_comes_into_the_folder_while_the_helper_waits_makes_it_setups_and_the_folder_stays_where_it_is() {
    let scratch = Scratch::new("pc-helper-setup-late");
    let folder = zip_folder(&scratch);
    // What the sheet showed: a folder that a zip made, which goes to the bin as it stands once the program has ended.
    assert_eq!(leaving(Some(&folder), &entries_in(&folder)), Leaving::Folder(folder.clone()));
    let looks = Cell::new(0);
    let alive = |_: Pid| -> bool {
        looks.set(looks.get() + 1);
        if looks.get() == 2 {
            // Windows Setup is run over the folder while the window ends: the folder is Setup's now,
            // and the uninstaller that it left is what takes the folder away.
            std::fs::write(folder.join(UNINSTALLER), "x").unwrap();
        }
        looks.get() < 4
    };
    let never_moves = |_: &Path| -> Result<(), Refused> { panic!("a folder that Setup came into was moved") };
    // The helper waits for as long as the program is there, and the most it would wait is long: a disk that is slow to take the file is no window that went on.
    let pace = Pace { most: Duration::from_secs(10), ..quick() };
    assert_eq!(recycle_with(&asked("1", &folder), &alive, &never_moves, pace), 3);
    let setups = Leaving::Setup(folder.join(UNINSTALLER));
    assert_eq!(leaving(Some(&folder), &entries_in(&folder)), setups, "the button of the next sheet starts the uninstaller");
    assert!(folder.join("0.1.0").join(crate::win_install::EXE).is_file() && folder.join("current").is_file(), "the build and the pointer stay");
}

#[test]
fn the_helper_that_is_asked_in_another_way_does_nothing() {
    let scratch = Scratch::new("pc-helper-asked");
    let folder = zip_folder(&scratch);
    let never_moves = |_: &Path| -> Result<(), Refused> { panic!("a helper that was asked wrongly moved a folder") };
    let never_waits = |_: Pid| -> bool { panic!("a helper that was asked wrongly waited") };
    let folder_only = vec![folder.display().to_string()];
    let not_a_number = asked("soon", &folder);
    let too_many = vec!["1".to_string(), folder.display().to_string(), "more".to_string()];
    for words in [Vec::new(), folder_only, not_a_number, too_many] {
        assert_eq!(recycle_with(&words, &never_waits, &never_moves, quick()), 2, "{words:?}");
    }
}

#[test]
fn the_helper_leaves_the_folder_when_the_program_does_not_end() {
    let scratch = Scratch::new("pc-helper-stays");
    let folder = zip_folder(&scratch);
    let never_moves = |_: &Path| -> Result<(), Refused> { panic!("the folder was moved with the window still there") };
    assert_eq!(recycle_with(&asked("7", &folder), &|_: Pid| true, &never_moves, quick()), 4);
    assert!(folder.is_dir());
}

#[test]
fn a_move_that_fails_is_tried_again_and_a_folder_that_cannot_be_moved_is_left_where_it_was() {
    let scratch = Scratch::new("pc-helper-tries");
    let folder = zip_folder(&scratch);
    let tries = Cell::new(0);
    let held_once = |_: &Path| -> Result<(), Refused> {
        tries.set(tries.get() + 1);
        if tries.get() < 2 { Err(Refused::Stopped("held by another program".to_string())) } else { Ok(()) }
    };
    assert_eq!(recycle_with(&asked("1", &folder), &|_: Pid| false, &held_once, quick()), 0);
    assert_eq!(tries.get(), 2);
    tries.set(0);
    let held = |_: &Path| -> Result<(), Refused> {
        tries.set(tries.get() + 1);
        Err(Refused::Stopped("held by another program".to_string()))
    };
    assert_eq!(recycle_with(&asked("1", &folder), &|_: Pid| false, &held, quick()), 1);
    assert_eq!(tries.get(), quick().tries, "as many tries as the pace says, and no more");
    assert!(folder.is_dir(), "a folder that could not be moved stays where it was");
}

#[test]
fn a_file_that_comes_into_the_folder_after_a_try_that_was_held_is_not_moved_by_the_next_try() {
    let scratch = Scratch::new("pc-helper-late-after-try");
    let folder = zip_folder(&scratch);
    let tries = Cell::new(0);
    // The first try is held by another program for a moment, and in that moment the person puts a file of their own into the folder: a second try would take it to the bin with the rest.
    let held = |_: &Path| -> Result<(), Refused> {
        tries.set(tries.get() + 1);
        assert_eq!(tries.get(), 1, "a folder that a file of someone's own came into was tried again");
        std::fs::write(folder.join("holiday.jpg"), "x").unwrap();
        Err(Refused::Stopped("held by another program".to_string()))
    };
    assert!(quick().tries > 1, "a pace that tries again, or the test says nothing");
    assert_eq!(recycle_with(&asked("1", &folder), &|_: Pid| false, &held, quick()), 3);
    assert_eq!(tries.get(), 1, "one try, and no other");
    assert!(folder.is_dir() && folder.join("holiday.jpg").is_file() && folder.join("current").is_file(), "the folder and what is in it stay where they were");
}

#[test]
fn setup_files_that_appear_after_a_failed_zip_move_stop_the_retry() {
    for name in ["UNINS000.EXE", "unins000.dat", "unins001.msg"] {
        let scratch = Scratch::new("pc-setup-during-retry");
        let folder = zip_folder(&scratch);
        let attempts = Cell::new(0);
        let held = |root: &Path| -> Result<(), Refused> {
            attempts.set(attempts.get() + 1);
            std::fs::File::create(root.join(name)).unwrap();
            Err(Refused::Stopped("busy".into()))
        };
        assert_eq!(recycle_with(&asked("1", &folder), &|_: Pid| false, &held, quick()), 3, "{name}");
        assert_eq!(attempts.get(), 1);
        assert!(folder.join(name).is_file());
        assert!(!is_alone(&folder));
    }
}

#[test]
fn an_interrupted_unpack_with_an_unverified_partial_program_keeps_the_folder_in_place() {
    let scratch = Scratch::new("pc-incomplete-stage");
    let folder = zip_folder(&scratch);
    let partial = folder.join(".stage-0.1.1").join("0.1.1");
    std::fs::create_dir_all(&partial).unwrap();
    std::fs::File::create(partial.join("cursio.exe.part")).unwrap();
    assert_eq!(leaving(Some(&folder), &entries_in(&folder)), Leaving::Shared(folder.clone()));
    assert!(!is_still_alone(&folder));
}

#[test]
fn a_try_that_moved_part_of_the_folder_is_finished_by_the_next_and_not_given_up() {
    let scratch = Scratch::new("pc-helper-part-moved");
    let folder = zip_folder(&scratch);
    let tries = Cell::new(0);
    // The shell goes item by item where it cannot take a folder whole: the first try has taken the pointer and the launcher to the bin and is held by the program in the build. What stands there is
    // still Cursio's own, though a pointer and a launcher no longer stand beside the build, so the next try finishes the move.
    let part = |what: &Path| -> Result<(), Refused> {
        tries.set(tries.get() + 1);
        if tries.get() > 1 {
            return Ok(());
        }
        for file in ["cursio.cmd", "current"] {
            std::fs::remove_file(what.join(file)).unwrap();
        }
        Err(Refused::Stopped("held by another program".to_string()))
    };
    assert_eq!(recycle_with(&asked("1", &folder), &|_: Pid| false, &part, quick()), 0);
    assert_eq!(tries.get(), 2, "the second try was made");
    assert!(!is_alone(&folder), "what is left has no pointer and no launcher, which the look before the first try asks for");
    assert!(is_still_alone(&folder), "and the look before a later try does not");
}

#[test]
fn a_no_to_the_question_of_the_shell_is_not_asked_again() {
    // The shell asks before it deletes for good a folder that is too big for the bin; the person says No. The helper that asked again would put the same question to them, as often as it has tries.
    let scratch = Scratch::new("pc-helper-declined");
    let folder = zip_folder(&scratch);
    let tries = Cell::new(0);
    let said_no = |_: &Path| -> Result<(), Refused> {
        tries.set(tries.get() + 1);
        Err(Refused::Declined("could not put the folder in the Recycle Bin: it was canceled".to_string()))
    };
    assert!(quick().tries > 1, "a pace that tries again, or the test says nothing");
    assert_eq!(recycle_with(&asked("1", &folder), &|_: Pid| false, &said_no, quick()), 1, "nothing was moved");
    assert_eq!(tries.get(), 1, "the shell was asked once, and the answer of the person was taken for the answer");
    assert!(folder.is_dir(), "a folder that the person kept out of the bin stays where it was");
}

#[test]
fn the_helper_asked_through_its_one_door_leaves_what_is_no_install_alone() {
    let scratch = Scratch::new("pc-helper-door");
    let home = scratch.create().to_path_buf();
    assert_eq!(recycle_after(&asked("1", &home)), 3);
    assert_eq!(recycle_after(&[]), 2);
    assert!(home.is_dir());
}

#[test]
fn the_helper_is_started_with_the_words_that_it_reads_and_a_folder_with_spaces_is_one_word() {
    let folder = root().join("with a space");
    assert_eq!(helper_args(4242, &folder), [OsString::from("uninstall"), OsString::from(RECYCLE_AFTER), OsString::from("4242"), folder.clone().into_os_string()]);
}

// ---- what leads out of the folder -------------------------------------------------------------------------------------------------------

/// Makes `link` lead to the folder `to`, as this machine may: a symbolic link, and where Windows makes none for want of a right, a junction, which needs none. Both are links to `std`.
fn lead_to(to: &Path, link: &Path) {
    crate::os_fs::link_folder(to, link).unwrap_or_else(|error| panic!("this machine makes no link to a folder: {error}"));
}

/// A folder that looks like the folder of a build (the program is in it) with a file of the person's own beside the program, made beside the install in the folder of the test, for a link to lead to.
fn tools_build(scratch: &Scratch) -> PathBuf {
    let build = scratch.create().join("Tools").join("0.1.0");
    std::fs::create_dir_all(&build).unwrap();
    std::fs::write(build.join(crate::win_install::EXE), "x").unwrap();
    std::fs::write(build.join("notes.txt"), "the person's own").unwrap();
    build
}

#[test]
fn a_folder_that_is_a_link_is_not_an_install_to_move_in_what_the_button_shows_and_in_what_the_helper_does() {
    let scratch = Scratch::new("pc-root-link");
    let real = zip_folder(&scratch);
    let link = scratch.create().join("Cursio-link");
    lead_to(&real, &link);
    // Seen through the link, the folder holds Cursio's own and nothing else: what stands at the name is no folder of Cursio's, though, and where it leads is not known to be Cursio's to take.
    assert_eq!(leaving(Some(&real), &entries_in(&real)), Leaving::Folder(real.clone()), "the folder that the link leads to is an install, where it stands");
    assert_eq!(leaving(Some(&link), &entries_in(&link)), Leaving::Shared(link.clone()), "a link is shown, and never moved");
    let never_moves = |_: &Path| -> Result<(), Refused> { panic!("a folder that is a link was moved") };
    let never_waits = |_: Pid| -> bool { panic!("the helper waited for a folder that it will not move") };
    assert_eq!(recycle_with(&asked("1", &link), &never_waits, &never_moves, quick()), 3);
    assert!(real.join("0.1.0").join(crate::win_install::EXE).is_file() && real.join("current").is_file(), "what the link leads to is as it was");
    crate::os_fs::remove_link(&link).unwrap();
    assert!(real.is_dir(), "taking the link away took nothing of what it leads to");
}

#[test]
fn a_build_that_is_a_link_to_a_folder_of_the_person_is_no_build_of_this_install_and_the_folder_is_left() {
    let scratch = Scratch::new("pc-build-link");
    let folder = zip_folder(&scratch);
    let elsewhere = tools_build(&scratch);
    std::fs::remove_dir_all(folder.join("0.1.0")).unwrap();
    lead_to(&elsewhere, &folder.join("0.1.0"));
    // The name is a build's and the program is where a build's is, through the link: it is the person's folder all the same.
    assert_eq!(entries_in(&folder).iter().find(|entry| entry.name == "0.1.0"), Some(&Entry { plain: false, ..other("0.1.0") }), "a link is no build");
    assert_eq!(leaving(Some(&folder), &entries_in(&folder)), Leaving::Shared(folder.clone()));
    let never_moves = |_: &Path| -> Result<(), Refused> { panic!("a folder with a link to the person's own folder in it was moved") };
    let never_waits = |_: Pid| -> bool { panic!("the helper waited for a folder that it will not move") };
    assert_eq!(recycle_with(&asked("1", &folder), &never_waits, &never_moves, quick()), 3);
    assert_eq!(std::fs::read_to_string(elsewhere.join("notes.txt")).unwrap(), "the person's own");
}

#[test]
fn a_build_that_becomes_a_link_while_the_helper_waits_keeps_the_folder_where_it_is() {
    let scratch = Scratch::new("pc-build-link-late");
    let folder = zip_folder(&scratch);
    let elsewhere = tools_build(&scratch);
    assert_eq!(leaving(Some(&folder), &entries_in(&folder)), Leaving::Folder(folder.clone()), "what the sheet showed");
    let looks = Cell::new(0);
    let alive = |_: Pid| -> bool {
        looks.set(looks.get() + 1);
        if looks.get() == 2 {
            // While the window ends, the build is taken out and a link to a folder of the person's own is put in its place: it is looked at again before the move.
            std::fs::remove_dir_all(folder.join("0.1.0")).unwrap();
            lead_to(&elsewhere, &folder.join("0.1.0"));
        }
        looks.get() < 4
    };
    let never_moves = |_: &Path| -> Result<(), Refused> { panic!("a folder that a link came into was moved") };
    // A junction is made by a program of the system that is started for it, which takes longer than the 80 ms of `quick`.
    let pace = Pace { most: Duration::from_secs(30), ..quick() };
    assert_eq!(recycle_with(&asked("1", &folder), &alive, &never_moves, pace), 3);
    assert_eq!(std::fs::read_to_string(elsewhere.join("notes.txt")).unwrap(), "the person's own");
    assert!(folder.join("current").is_file(), "the folder is as it is");
}

#[test]
fn what_the_press_asks_again_is_what_the_sheet_asked_and_nothing_else_goes() {
    let scratch = Scratch::new("pc-asked-again");
    let folder = zip_folder(&scratch);
    // A folder as a zip leaves it is the one that goes to the bin; nothing else is, and a name that is not there is none.
    assert!(is_alone(&folder));
    assert!(!is_alone(&scratch.join("nowhere")) && !is_alone(scratch.path()));
    std::fs::write(folder.join("holiday.jpg"), "x").unwrap();
    assert!(!is_alone(&folder), "a file of someone's own came in");
    std::fs::remove_file(folder.join("holiday.jpg")).unwrap();
    assert!(is_alone(&folder), "and it went");
    // An uninstaller of Setup is the uninstaller of the folder that holds it, whatever else is in the folder, and no other name is.
    let uninstaller = folder.join(UNINSTALLER);
    assert!(!is_setups(&uninstaller), "the folder holds none");
    std::fs::write(&uninstaller, "x").unwrap();
    assert!(is_setups(&uninstaller) && !is_alone(&folder), "a folder that Setup left is the uninstaller's to take away, and not the bin's");
    assert!(!is_setups(&folder.join("unins001.exe")) && !is_setups(&scratch.join("nowhere").join(UNINSTALLER)) && !is_setups(Path::new(UNINSTALLER)));
    std::fs::write(folder.join("holiday.jpg"), "x").unwrap();
    assert!(is_setups(&uninstaller), "Setup takes away what it put there and nothing else, so what else is in the folder is no matter to it");
}

#[test]
fn an_uninstaller_that_stands_behind_a_link_is_not_the_one_that_was_shown() {
    let scratch = Scratch::new("pc-setup-behind-link");
    let real = zip_folder(&scratch);
    std::fs::write(real.join(UNINSTALLER), "x").unwrap();
    let link = scratch.create().join("Cursio-link");
    lead_to(&real, &link);
    assert!(is_setups(&real.join(UNINSTALLER)));
    assert!(!is_setups(&link.join(UNINSTALLER)), "the folder is a link");
    assert!(!is_alone(&link));
    crate::os_fs::remove_link(&link).unwrap();
}

#[test]
fn a_folder_that_is_a_link_to_an_install_is_not_followed_by_the_uninstaller_either() {
    // The check that a Setup install has is the same one: a folder that is a link is shown, and the uninstaller that stands behind it is not what the button starts.
    let scratch = Scratch::new("pc-setup-link");
    let real = zip_folder(&scratch);
    std::fs::write(real.join(UNINSTALLER), "x").unwrap();
    let link = scratch.create().join("Cursio-link");
    lead_to(&real, &link);
    assert_eq!(leaving(Some(&real), &entries_in(&real)), Leaving::Setup(real.join(UNINSTALLER)));
    assert_eq!(leaving(Some(&link), &entries_in(&link)), Leaving::Shared(link.clone()));
    crate::os_fs::remove_link(&link).unwrap();
}

// ---- starting a program --------------------------------------------------------------------------------------------------------------

#[cfg(windows)]
#[test]
fn a_program_that_is_started_apart_is_not_waited_for_and_one_that_is_not_there_says_why() {
    // The shell of Windows reads nothing from a closed input and ends at once: a program that really starts, with no window of its own.
    let shell = std::env::var_os("ComSpec").map(PathBuf::from).expect("Windows names its command shell");
    assert_eq!(run_apart(&shell, &[]), Ok(()), "a program that runs is started and not waited for");
    let nowhere = std::env::temp_dir().join("cursio-no-such-folder").join("unins000.exe");
    let said = run_apart(&nowhere, &[]).unwrap_err();
    assert!(said.starts_with("cannot run ") && said.contains("unins000.exe") && said.ends_with(": it is not there"), "{said}");
}

/// What the press of the button does is what the sheet said and no more: what stands in the folder is asked again when the button is pressed, as the helper asks it again before it moves. The file that
/// stands in for the uninstaller here is no program, so that a press that is let through could start nothing, and the words of a refusal tell it from a start that failed.
#[cfg(windows)]
#[test]
fn the_press_starts_no_uninstaller_that_stands_behind_a_link_or_is_not_the_one_the_folder_holds() {
    let scratch = Scratch::new("pc-press-uninstaller");
    let setup = zip_folder(&scratch);
    std::fs::write(setup.join(UNINSTALLER), "not a program").unwrap();
    assert_eq!(leaving(Some(&setup), &entries_in(&setup)), Leaving::Setup(setup.join(UNINSTALLER)), "what the sheet showed");
    // The install is behind a link now: the name leads somewhere that the sheet did not show.
    let link = scratch.create().join("Cursio-link");
    lead_to(&setup, &link);
    let said = start_uninstaller(&link.join(UNINSTALLER)).unwrap_err();
    assert!(said.contains("is no longer the one that Setup left"), "{said}");
    // The name is one that the folder does not hold (the uninstaller that was shown went, or the folder is another).
    let said = start_uninstaller(&setup.join("unins001.exe")).unwrap_err();
    assert!(said.contains("is no longer the one that Setup left"), "{said}");
    crate::os_fs::remove_link(&link).unwrap();
}

#[cfg(windows)]
#[test]
fn the_press_moves_no_folder_that_is_not_an_install_of_cursios_alone_now_and_starts_no_helper_for_it() {
    let scratch = Scratch::new("pc-press-recycle");
    let folder = zip_folder(&scratch);
    // Something of the person's own came into the folder while the sheet was read.
    std::fs::write(folder.join("holiday.jpg"), "x").unwrap();
    let said = recycle_after_quit(&folder).unwrap_err();
    assert!(said.contains("is no longer just Cursio's own files"), "{said}");
    // The folder is a link to one that is an install of Cursio's alone.
    let apart = Scratch::new("pc-press-recycle-real");
    let real = zip_folder(&apart);
    let link = scratch.create().join("Cursio-link");
    lead_to(&real, &link);
    let said = recycle_after_quit(&link).unwrap_err();
    assert!(said.contains("is no longer just Cursio's own files"), "{said}");
    crate::os_fs::remove_link(&link).unwrap();
    assert!(folder.join("holiday.jpg").is_file() && real.join("current").is_file());
}

/// The fact that the helper stands on: it is a second run of the program, which stands in the folder that it moves, and Windows moves a folder that a program stands in while that program runs.
#[cfg(windows)]
#[test]
fn a_folder_that_a_program_stands_in_is_moved_while_it_runs_so_the_helper_may_run_from_the_folder_that_it_moves() {
    use std::process::Stdio;
    let scratch = Scratch::new("pc-folder-moves");
    let folder = zip_folder(&scratch);
    // The program of the build is the shell of the system, copied, which waits for a line that is never typed.
    let program = folder.join("0.1.0").join(crate::win_install::EXE);
    std::fs::copy(crate::os_shell::cmd_program(), &program).unwrap();
    let mut running = crate::os_exec::command(&program).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("the copy of the shell starts");
    let moved = scratch.create().join("Moved");
    // A program that has only just been written is looked at by a scanner for a moment, and a folder with a file that is being read in it is not moved till the scanner has done.
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    let result = loop {
        match crate::os_fs::rename_over(&folder, &moved) {
            Err(_) if Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
            other => break other.map_err(|error| error.to_string()),
        }
    };
    let still_runs = running.try_wait().unwrap().is_none();
    running.kill().unwrap();
    running.wait().unwrap();
    assert_eq!(result, Ok(()), "the folder of a program that runs was not moved");
    assert!(still_runs, "the program that stood in the folder ended with the move");
    assert!(moved.join("0.1.0").join(crate::win_install::EXE).is_file() && !folder.exists());
}

#[cfg(not(windows))]
#[test]
fn only_a_pc_has_an_uninstaller_to_start_and_a_bin_to_move_a_folder_to() {
    assert!(start_uninstaller(Path::new("/x/unins000.exe")).is_err());
    assert!(recycle_after_quit(Path::new("/x")).is_err());
}
