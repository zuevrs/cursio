//! The link of `cursio` into the PATH (`command_link`): every folder case, on a scratch home and with the real disk, so that what is
//! tested is what a Mac does. The PATH, the app and the home are said by each test; the shell is a program of the test's own.

use super::*;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use crate::os_fs::symlink;
#[cfg(unix)]
use crate::atomic_file::kit::is_root;

/// A scratch home with Cursio in its `Applications` folder, and folders to put the link in (a Windows has the same things to put in its home, and the same program to link, as a file).
struct Mac {
    _root: Scratch,
    home: PathBuf,
    binary: PathBuf,
}

impl Mac {
    fn new(name: &str) -> Mac {
        let root = Scratch::new(name);
        // The home is the path with its links followed, as the program of an app is, so that what the tests compare is one spelling.
        let home = crate::os_fs::canonical(root.create()).unwrap();
        let binary = home.join("Applications/Cursio.app/Contents/MacOS/cursio");
        std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
        #[cfg(unix)]
        stage::executable(&binary, "#!/bin/sh\n");
        #[cfg(windows)]
        std::fs::write(&binary, "").unwrap();
        Mac { _root: root, home, binary }
    }

    /// A folder of the home, made.
    fn dir(&self, name: &str) -> PathBuf {
        let dir = self.home.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn know<'a>(&'a self, path: &'a [PathBuf]) -> Know<'a> {
        Know { binary: Some(&self.binary), path: Some(path), home: &self.home }
    }

    /// Where the link points, when there is one.
    fn target(dir: &Path) -> Option<PathBuf> {
        std::fs::read_link(dir.join(COMMAND)).ok()
    }
}

#[cfg(unix)]
#[test]
fn repairing_the_command_preserves_an_occupied_staging_name_and_a_new_regular_command() {
    let mac = Mac::new("link-occupied");
    let dir = mac.dir("bin");
    let at = dir.join(LINK_FILE);
    let occupied = dir.join(format!(".{COMMAND}-link-{}-0", std::process::id()));
    std::fs::write(&occupied, "other file").unwrap();
    let serial = std::sync::atomic::AtomicU64::new(0);
    let staged = stage_link(&mac.binary, &at, &serial).unwrap();
    assert_eq!(std::fs::read_link(staged).unwrap(), mac.binary);
    assert_eq!(std::fs::read_to_string(&occupied).unwrap(), "other file");

    // Another program took the command name after the settings row checked it.
    std::fs::write(&at, "new command").unwrap();
    assert!(RealDisk.link(&mac.binary, &at).is_err());
    assert_eq!(std::fs::read_to_string(&at).unwrap(), "new command");
    std::fs::remove_file(&at).unwrap();
    symlink(&occupied, &at).unwrap();
    assert!(RealDisk.link(&mac.binary, &at).is_err());
    assert_eq!(std::fs::read_link(&at).unwrap(), occupied);
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn the_first_place_that_the_shell_searches_and_cursio_can_write_to_gets_the_link() {
    let mac = Mac::new("link-first");
    let (local, bin) = (mac.dir(".local/bin"), mac.dir("bin"));
    let path = [bin.clone(), local.clone(), PathBuf::from("/usr/bin")];
    // `~/.local/bin` comes first of the four whatever the order of the shell's PATH.
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Missing { place: Some(local.clone()) });
    assert_eq!(install(&mac.know(&path), &RealDisk), Ok(Done::Linked(local.join(COMMAND))));
    assert_eq!(Mac::target(&local), Some(mac.binary.clone()));
    assert_eq!(Mac::target(&bin), None, "one link is enough");
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Linked { at: local.join(COMMAND) });
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn a_place_that_the_shell_does_not_search_is_skipped() {
    let mac = Mac::new("link-not-searched");
    let (local, bin) = (mac.dir(".local/bin"), mac.dir("bin"));
    let path = [bin.clone(), PathBuf::from("/usr/bin")];
    assert_eq!(install(&mac.know(&path), &RealDisk), Ok(Done::Linked(bin.join(COMMAND))));
    assert_eq!(Mac::target(&local), None);
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn a_folder_that_does_not_exist_is_not_made() {
    let mac = Mac::new("link-not-made");
    let local = mac.home.join(".local/bin");
    let bin = mac.dir("bin");
    let path = [local.clone(), bin.clone()];
    assert_eq!(install(&mac.know(&path), &RealDisk), Ok(Done::Linked(bin.join(COMMAND))));
    assert!(!local.exists(), "the folder that was not there is still not there");
}

// Stays on Unix: a folder is shut by its mode bits and a password is asked for, which a Windows has neither of.
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_is_skipped_and_no_password_is_asked() {
    if is_root() {
        return;
    }
    let mac = Mac::new("link-closed");
    let (local, bin) = (mac.dir(".local/bin"), mac.dir("bin"));
    std::fs::set_permissions(&local, std::fs::Permissions::from_mode(0o555)).unwrap();
    assert!(!RealDisk.writable(&local));
    let path = [local.clone(), bin.clone()];
    assert_eq!(install(&mac.know(&path), &RealDisk), Ok(Done::Linked(bin.join(COMMAND))));
    assert_eq!(Mac::target(&local), None);

    // With nothing else to go to, it says so and gives the command that needs the password for the person to run: it never runs it.
    let only = [local.clone()];
    let Err(words) = install(&mac.know(&only), &RealDisk) else { panic!("a closed folder cannot be linked into") };
    assert!(words.contains("without a password"), "{words}");
    assert!(words.contains("sudo ln -sf '"), "{words}");
    assert!(words.contains(&mac.binary.display().to_string()), "{words}");
    assert_eq!(Mac::target(&local), None);
    std::fs::set_permissions(&local, std::fs::Permissions::from_mode(0o755)).unwrap();
}

// Stays on Unix: it ends with the `/usr/local/bin` of a Unix; the twin `with_no_place_on_the_path_a_windows_is_told_the_places_and_the_line_of_powershell_for_the_usual_one` is made with what a Windows names.
#[cfg(unix)]
#[test]
fn a_path_with_none_of_the_four_places_says_so_and_gives_the_command() {
    let mac = Mac::new("link-no-place");
    let (local, bin) = (mac.dir(".local/bin"), mac.dir("bin"));
    let path = [PathBuf::from("/usr/bin"), PathBuf::from("/bin")];
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Missing { place: None });
    let Err(words) = install(&mac.know(&path), &RealDisk) else { panic!("there is no place") };
    assert!(words.contains(PLACES_WORDS), "{words}");
    assert!(words.contains("ln -sf '"), "{words}");
    assert!(words.ends_with("/usr/local/bin/cursio'"), "with none of them on the PATH the usual one is named: {words}");
    assert_eq!((Mac::target(&local), Mac::target(&bin)), (None, None), "nothing was made");
}

#[cfg(windows)]
#[test]
fn the_command_for_the_person_is_the_line_of_powershell_that_makes_the_link_to_the_file_windows_runs() {
    let by = |password| by_hand(Path::new(r"C:\Program Files\Cursio\cursio.exe"), Path::new(r"C:\Users\me\.local\bin"), password);
    let line = r"New-Item -ItemType SymbolicLink -Force -Path 'C:\Users\me\.local\bin\cursio.exe' -Target 'C:\Program Files\Cursio\cursio.exe'";
    assert_eq!(by(false), line);
    assert_eq!(by(true), line, "there is no sudo: what the folder asks of the person is in the words round the line");
    // A quote in a name is written twice, and so is each of the typographic ones, which PowerShell reads as a quote.
    let odd = by_hand(Path::new("C:\\Users\\O\u{2019}Brien's\\cursio.exe"), Path::new(r"C:\bin"), false);
    assert!(odd.ends_with("-Target 'C:\\Users\\O\u{2019}\u{2019}Brien''s\\cursio.exe'"), "{odd}");
    assert!(!odd.contains("ln -sf"), "{odd}");
}

/// A Windows that Cursio runs on has no `.app` to stand in: its program is `cursio.exe`, which is not the name of the program of an app, so none is found to link
/// (`linkable_binary`), and what `install` and `remove` are asked is refused with nothing made.
#[cfg(windows)]
#[test]
fn a_windows_finds_no_program_of_cursios_to_link_and_install_makes_nothing() {
    let mac = Mac::new("link-windows-none");
    let local = mac.dir(".local/bin");
    let home = Some(mac.home.as_path());
    for program in [r"C:\Users\me\AppData\Local\Programs\Cursio\cursio.exe", r"C:\Program Files\Cursio\cursio.exe"] {
        assert_eq!(linkable_binary(Path::new(program), home), None, "{program}");
    }
    assert_eq!(Gathered::of_this_app().binary, None, "this program is no program of an app");
    let path = [local.clone()];
    let know = Know { binary: None, path: Some(&path), home: &mac.home };
    assert_eq!(state(&know, &RealDisk), State::NotInApplications);
    assert!(install(&know, &RealDisk).is_err());
    assert_eq!(remove(&know, &RealDisk), Ok(Vec::new()));
    assert!(std::fs::read_dir(&local).unwrap().next().is_none(), "nothing was made in the folder");
}

/// With none of the two places on the PATH nothing is made, and the person is told the places and given the line of PowerShell that links the program into the usual one.
#[cfg(windows)]
#[test]
fn with_no_place_on_the_path_a_windows_is_told_the_places_and_the_line_of_powershell_for_the_usual_one() {
    let mac = Mac::new("link-windows-no-place");
    let (local, bin) = (mac.dir(".local/bin"), mac.dir("bin"));
    let path = [PathBuf::from(r"C:\Windows\System32"), PathBuf::from(r"C:\Windows")];
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Missing { place: None });
    let Err(words) = install(&mac.know(&path), &RealDisk) else { panic!("there is no place") };
    assert!(words.contains(PLACES_WORDS), "{words}");
    let line = by_hand(&mac.binary, &usual_place(&mac.home), false);
    assert!(words.ends_with(&line), "{words}");
    assert!(line.contains("New-Item -ItemType SymbolicLink") && line.contains(LINK_FILE), "{line}");
    assert_eq!(std::fs::read_dir(&local).unwrap().count() + std::fs::read_dir(&bin).unwrap().count(), 0, "nothing was made");
}

/// Whether this account may make a symbolic link in `dir`: Windows refuses one to an account that has no Developer Mode and is no administrator.
#[cfg(windows)]
fn may_link_in(dir: &Path) -> bool {
    let (probe, link) = (dir.join("probe"), dir.join("probe-link"));
    std::fs::write(&probe, "x").unwrap();
    let made = crate::os_fs::symlink(&probe, &link);
    let _ = std::fs::remove_file(&link);
    let _ = std::fs::remove_file(&probe);
    !made.is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied)
}

/// What `install` does on a Windows depends on the account: where a link may be made it is made, as `cursio.exe`, to the program, and where it may not the person is told where
/// and is given the line that links it by hand, and nothing is left in the folder. Each branch is told apart by what the account may do, not by what happened.
#[cfg(windows)]
#[test]
fn a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand() {
    let mac = Mac::new("link-windows-may-not");
    let local = mac.dir(".local/bin");
    let path = [local.clone()];
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Missing { place: Some(local.clone()) });
    let may = may_link_in(&local);
    let made = install(&mac.know(&path), &RealDisk);
    assert_eq!(made.is_ok(), may, "an account that may make a link is given one and one that may not is refused: {made:?}");
    match made {
        Ok(done) => {
            assert_eq!(done, Done::Linked(local.join(LINK_FILE)));
            assert_eq!(crate::os_fs::canonical(local.join(LINK_FILE)).ok(), Some(mac.binary.clone()), "the link goes to the program");
            assert_eq!(state(&mac.know(&path), &RealDisk), State::Linked { at: local.join(LINK_FILE) });
        }
        Err(words) => {
            assert!(words.starts_with("Cursio could not link cursio at "), "{words}");
            assert!(words.ends_with(&by_hand(&mac.binary, &usual_place(&mac.home), true)), "{words}");
            assert!(std::fs::read_dir(&local).unwrap().next().is_none(), "nothing is left in the folder");
        }
    }
}

/// A file that stands where the link would (`cursio.exe`) is the person's own: it is the command that the shell finds, so it is left as it is, no second one is made beside it,
/// and `remove` does not take it away.
#[cfg(windows)]
#[test]
fn a_file_named_as_the_link_is_never_replaced_on_a_windows_either() {
    let mac = Mac::new("link-windows-file");
    let (local, bin) = (mac.dir(".local/bin"), mac.dir("bin"));
    std::fs::write(local.join(LINK_FILE), "echo mine\r\n").unwrap();
    let path = [local.clone(), bin.clone()];
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Elsewhere { at: local.join(LINK_FILE) });
    let Err(words) = install(&mac.know(&path), &RealDisk) else { panic!("a file of someone else's is not replaced") };
    assert!(words.contains("leaves it as it is"), "{words}");
    assert_eq!(std::fs::read_to_string(local.join(LINK_FILE)).unwrap(), "echo mine\r\n");
    assert!(!bin.join(LINK_FILE).exists(), "a second one beside it would be shadowed by it or shadow it: none is made");
    assert_eq!(remove(&mac.know(&path), &RealDisk), Ok(Vec::new()), "and it is not taken away either");
    assert!(local.join(LINK_FILE).is_file());
}

// Stays on Unix: the line is `sudo ln -sf` quoted for a Unix shell; the line of a Windows is the test above.
#[cfg(unix)]
#[test]
fn the_command_for_the_person_is_quoted_for_a_shell_and_wears_sudo_only_where_it_must() {
    let by = |password| by_hand(Path::new("/Applications/Cursio's/Cursio.app/Contents/MacOS/cursio"), Path::new("/usr/local/bin"), password);
    assert_eq!(by(true), "sudo ln -sf '/Applications/Cursio'\\''s/Cursio.app/Contents/MacOS/cursio' '/usr/local/bin/cursio'");
    assert_eq!(by(false), "ln -sf '/Applications/Cursio'\\''s/Cursio.app/Contents/MacOS/cursio' '/usr/local/bin/cursio'");
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn a_link_that_is_already_right_is_left_alone() {
    let mac = Mac::new("link-already");
    let local = mac.dir(".local/bin");
    symlink(&mac.binary, local.join(COMMAND)).unwrap();
    let path = [local.clone()];
    assert_eq!(install(&mac.know(&path), &RealDisk), Ok(Done::Already(local.join(COMMAND))));
    assert_eq!(Mac::target(&local), Some(mac.binary.clone()));
    let names: Vec<_> = std::fs::read_dir(&local).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(names.len(), 1, "nothing else was made beside it: {names:?}");
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn a_link_that_goes_through_another_name_of_the_same_app_is_right_too() {
    let mac = Mac::new("link-other-name");
    let local = mac.dir(".local/bin");
    // The app is reached by a link of its folder: the program is the same file.
    let alias = mac.home.join("Alias.app");
    symlink(mac.home.join("Applications/Cursio.app"), &alias).unwrap();
    symlink(alias.join("Contents/MacOS/cursio"), local.join(COMMAND)).unwrap();
    assert_eq!(state(&mac.know(std::slice::from_ref(&local)), &RealDisk), State::Linked { at: local.join(COMMAND) });
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn a_link_of_cursios_to_an_app_that_is_gone_is_mended_whole() {
    let mac = Mac::new("link-gone");
    let local = mac.dir(".local/bin");
    let gone = PathBuf::from("/Applications/Cursio Old.app/Contents/MacOS/cursio");
    symlink(&gone, local.join(COMMAND)).unwrap();
    let path = [local.clone()];
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Stale { at: local.join(COMMAND), to: gone, another: false });
    assert_eq!(install(&mac.know(&path), &RealDisk), Ok(Done::Repaired(local.join(COMMAND))));
    assert_eq!(Mac::target(&local), Some(mac.binary.clone()));
    let names: Vec<_> = std::fs::read_dir(&local).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(names.len(), 1, "the link that was made beside it to be moved onto it is not left: {names:?}");
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Linked { at: local.join(COMMAND) });
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn a_link_to_another_copy_of_cursio_is_stale_and_is_mended_to_this_one() {
    let mac = Mac::new("link-other-copy");
    let local = mac.dir(".local/bin");
    let other = mac.home.join("Applications/Cursio Beta.app/Contents/MacOS/cursio");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    stage::executable(&other, "#!/bin/sh\n");
    symlink(&other, local.join(COMMAND)).unwrap();
    let path = [local.clone()];
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Stale { at: local.join(COMMAND), to: other.clone(), another: true });
    assert_eq!(install(&mac.know(&path), &RealDisk), Ok(Done::Repaired(local.join(COMMAND))));
    assert_eq!(Mac::target(&local), Some(mac.binary.clone()));
    assert!(other.exists(), "the other copy is not touched");
}

// Stays on Unix: it writes a file named `cursio`, which is not the name that a Windows looks for (`cursio.exe`); the twin `a_file_named_as_the_link_is_never_replaced_on_a_windows_either` is made with that name.
#[cfg(unix)]
#[test]
fn a_file_that_is_not_cursios_is_never_replaced() {
    let mac = Mac::new("link-file");
    let local = mac.dir(".local/bin");
    let bin = mac.dir("bin");
    stage::executable(&local.join(COMMAND), "#!/bin/sh\necho mine\n");
    let path = [local.clone(), bin.clone()];
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Elsewhere { at: local.join(COMMAND) });
    let Err(words) = install(&mac.know(&path), &RealDisk) else { panic!("a file of someone else's is not replaced") };
    assert!(words.contains("leaves it as it is"), "{words}");
    assert_eq!(std::fs::read_to_string(local.join(COMMAND)).unwrap(), "#!/bin/sh\necho mine\n");
    assert_eq!(Mac::target(&bin), None, "a second one beside it would be shadowed by it or shadow it: none is made");
    assert_eq!(remove(&mac.know(&path), &RealDisk), Ok(Vec::new()), "and it is not taken away either");
    assert!(local.join(COMMAND).is_file());
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn somebody_elses_link_that_works_is_never_replaced() {
    let mac = Mac::new("link-theirs");
    let local = mac.dir(".local/bin");
    let theirs = stage::executable(&mac.dir("build").join("cursio"), "#!/bin/sh\n");
    symlink(&theirs, local.join(COMMAND)).unwrap();
    let path = [local.clone()];
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Elsewhere { at: local.join(COMMAND) });
    assert!(install(&mac.know(&path), &RealDisk).is_err());
    assert_eq!(Mac::target(&local), Some(theirs));
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn a_dangling_link_that_is_not_cursios_is_not_what_the_shell_finds_and_is_not_written_over() {
    let mac = Mac::new("link-dangling");
    let (local, bin) = (mac.dir(".local/bin"), mac.dir("bin"));
    let nowhere = mac.home.join("build/gone/cursio");
    symlink(&nowhere, local.join(COMMAND)).unwrap();
    let path = [local.clone(), bin.clone()];
    // The shell skips it (it runs nothing), so the command is missing; and the folder that has it is no place for the link.
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Missing { place: Some(bin.clone()) });
    assert_eq!(install(&mac.know(&path), &RealDisk), Ok(Done::Linked(bin.join(COMMAND))));
    assert_eq!(Mac::target(&local), Some(nowhere), "it is as it was");
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn a_dangling_link_alone_leaves_no_place() {
    let mac = Mac::new("link-dangling-alone");
    let local = mac.dir(".local/bin");
    symlink(mac.home.join("build/gone/cursio"), local.join(COMMAND)).unwrap();
    let path = [local.clone()];
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Missing { place: None });
    assert!(install(&mac.know(&path), &RealDisk).is_err());
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn a_relative_link_is_read_from_the_folder_it_is_in() {
    let mac = Mac::new("link-relative");
    let local = mac.dir(".local/bin");
    symlink("../../Applications/Cursio.app/Contents/MacOS/cursio", local.join(COMMAND)).unwrap();
    assert_eq!(state(&mac.know(std::slice::from_ref(&local)), &RealDisk), State::Linked { at: local.join(COMMAND) });
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn the_shell_finds_the_first_cursio_in_its_own_order() {
    let mac = Mac::new("link-order");
    let (local, bin) = (mac.dir(".local/bin"), mac.dir("bin"));
    symlink(&mac.binary, local.join(COMMAND)).unwrap();
    stage::executable(&bin.join(COMMAND), "#!/bin/sh\n");
    assert_eq!(state(&mac.know(&[local.clone(), bin.clone()]), &RealDisk), State::Linked { at: local.join(COMMAND) });
    // The other way round, the file in front is what runs, and the link behind it is not what is found.
    assert_eq!(state(&mac.know(&[bin.clone(), local.clone()]), &RealDisk), State::Elsewhere { at: bin.join(COMMAND) });
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn remove_takes_the_links_of_cursios_and_nothing_else() {
    let mac = Mac::new("link-remove");
    let (local, bin, usr) = (mac.dir(".local/bin"), mac.dir("bin"), mac.dir("usr/bin"));
    symlink(&mac.binary, local.join(COMMAND)).unwrap();
    // A stale link of Cursio's in a place that the shell does not even search is taken too: it is Cursio's.
    symlink("/Applications/Cursio.app/Contents/MacOS/cursio", bin.join(COMMAND)).unwrap();
    stage::executable(&usr.join(COMMAND), "#!/bin/sh\n");
    let path = [local.clone(), usr.clone()];
    let Ok(mut gone) = remove(&mac.know(&path), &RealDisk) else { panic!("remove") };
    let mut wanted = vec![bin.join(COMMAND), local.join(COMMAND)];
    gone.sort();
    wanted.sort();
    assert_eq!(gone, wanted);
    assert!(usr.join(COMMAND).is_file(), "the file of someone else's stays");
    assert_eq!(remove(&mac.know(&path), &RealDisk), Ok(Vec::new()), "a second time there is nothing to take");
    assert_eq!(state(&mac.know(&path), &RealDisk), State::Elsewhere { at: usr.join(COMMAND) });
}

/// The real disk inside a scratch home and nothing outside it, but for one link that it will not take away: `remove` always looks in `/usr/local/bin` and
/// `/opt/homebrew/bin`, which are the real ones, and a test must never take a link of whoever runs it.
#[cfg(unix)]
struct OnlyHere {
    home: PathBuf,
    refuse: PathBuf,
}

#[cfg(unix)]
impl Disk for OnlyHere {
    fn entry(&self, dir: &Path) -> Entry {
        if dir.starts_with(&self.home) { RealDisk.entry(dir) } else { Entry::Nothing }
    }

    fn writable(&self, dir: &Path) -> bool {
        dir.starts_with(&self.home) && RealDisk.writable(dir)
    }

    fn link(&self, to: &Path, at: &Path) -> io::Result<()> {
        RealDisk.link(to, at)
    }

    fn unlink(&self, at: &Path) -> io::Result<()> {
        if at == self.refuse { Err(io::ErrorKind::PermissionDenied.into()) } else { RealDisk.unlink(at) }
    }

    fn make_dir(&self, dir: &Path) -> io::Result<()> {
        RealDisk.make_dir(dir)
    }

    fn mine(&self, dir: &Path) -> bool {
        RealDisk.mine(dir)
    }
}

/// The real disk, but for one link that it will not take away (a folder that is not the person's to write in).
#[cfg(unix)]
struct Refusing(PathBuf);

#[cfg(unix)]
impl Disk for Refusing {
    fn entry(&self, dir: &Path) -> Entry {
        RealDisk.entry(dir)
    }

    fn writable(&self, dir: &Path) -> bool {
        RealDisk.writable(dir)
    }

    fn link(&self, to: &Path, at: &Path) -> io::Result<()> {
        RealDisk.link(to, at)
    }

    fn unlink(&self, at: &Path) -> io::Result<()> {
        if at == self.0 { Err(io::ErrorKind::PermissionDenied.into()) } else { RealDisk.unlink(at) }
    }

    fn make_dir(&self, dir: &Path) -> io::Result<()> {
        RealDisk.make_dir(dir)
    }

    fn mine(&self, dir: &Path) -> bool {
        RealDisk.mine(dir)
    }
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn a_link_that_is_refused_does_not_keep_the_links_behind_it_from_being_taken() {
    let mac = Mac::new("link-remove-refused");
    let (system, local) = (mac.dir("usr/local/bin"), mac.dir(".local/bin"));
    symlink(&mac.binary, system.join(COMMAND)).unwrap();
    symlink(&mac.binary, local.join(COMMAND)).unwrap();
    // The folder in front is the one that is refused, as `/usr/local/bin` is to a person who is not an administrator.
    let path = [system.clone(), local.clone()];
    let Err(words) = remove(&mac.know(&path), &Refusing(system.join(COMMAND))) else { panic!("one link was refused, and the answer was that all went") };
    let named = |dir: &Path| shown(&dir.join(COMMAND), Some(mac.home.as_path()));
    assert!(words.contains("could not remove the link at") && words.contains(&named(&system)), "the refused link is named: {words}");
    assert!(words.contains(&named(&local)), "and the one that was taken is named too, so that nobody has to look: {words}");
    assert!(std::fs::symlink_metadata(system.join(COMMAND)).is_ok(), "the refused link is as it was");
    assert!(std::fs::symlink_metadata(local.join(COMMAND)).is_err(), "the link behind it is taken away all the same");
}

// Stays on Unix for the reason of the test above: a symbolic link is made.
#[cfg(unix)]
#[test]
fn the_three_sentences_of_a_refused_link_are_said_in_the_language_of_the_window() {
    use crate::i18n::{self, Lang};
    let mac = Mac::new("link-remove-refused-words");
    let (system, local, bin) = (mac.dir("usr/local/bin"), mac.dir(".local/bin"), mac.dir("bin"));
    for dir in [&system, &local] {
        symlink(&mac.binary, dir.join(COMMAND)).unwrap();
    }
    let _speaking = i18n::forced::speak(Lang::Ru);
    let disk = OnlyHere { home: mac.home.clone(), refuse: system.join(COMMAND) };
    let Err(one) = remove(&mac.know(std::slice::from_ref(&system)), &disk) else { panic!("one link was refused") };
    assert!(one.contains("Cursio не смог убрать ссылку в"), "the refusal is said in Russian: {one}");
    assert!(one.contains("Ссылка в") && one.contains("убрана"), "and so is the one link that was taken: {one}");
    // Two links behind the refused one are the plural.
    for dir in [&local, &bin] {
        symlink(&mac.binary, dir.join(COMMAND)).unwrap();
    }
    let Err(many) = remove(&mac.know(std::slice::from_ref(&system)), &disk) else { panic!("one link was refused") };
    assert!(many.contains("Ссылки в") && many.contains("убраны"), "two links that were taken are said in the plural: {many}");
    for words in [&one, &many] {
        assert!(!words.contains("could not remove") && !words.contains("taken away"), "no English is left in the sentence: {words}");
    }
}

// Stays on Unix: a symbolic link is made, which Windows allows only with Developer Mode or to an administrator (the twin `a_link_that_a_windows_may_not_make_is_said_with_its_reason_and_the_line_to_run_it_by_hand` says what a Windows does).
#[cfg(unix)]
#[test]
fn remove_works_when_the_shell_could_not_be_asked() {
    let mac = Mac::new("link-remove-unknown");
    let local = mac.dir(".local/bin");
    symlink(&mac.binary, local.join(COMMAND)).unwrap();
    let know = Know { binary: Some(&mac.binary), path: None, home: &mac.home };
    assert_eq!(remove(&know, &RealDisk), Ok(vec![local.join(COMMAND)]));
}

#[test]
fn a_program_that_is_not_in_applications_is_not_linked() {
    let mac = Mac::new("link-outside");
    let local = mac.dir(".local/bin");
    let path = [local.clone()];
    let know = Know { binary: None, path: Some(&path), home: &mac.home };
    assert_eq!(state(&know, &RealDisk), State::NotInApplications);
    let Err(words) = install(&know, &RealDisk) else { panic!("nothing to link") };
    assert!(words.contains("once it is in Applications"), "{words}");
    assert_eq!(Mac::target(&local), None);

    let home = Some(mac.home.as_path());
    // The program of this app, found where an app may be; and not found in a build folder, on a disk image, in the system's temporary
    // place for a downloaded app, nor under another name than Cursio's.
    assert_eq!(linkable_binary(&mac.binary, home), Some(mac.binary.clone()));
    assert_eq!(linkable_binary(Path::new("/Applications/Cursio.app/Contents/MacOS/cursio"), home), Some(PathBuf::from("/Applications/Cursio.app/Contents/MacOS/cursio")));
    for outside in [
        "/Users/someone/code/cursio/target/Cursio.app/Contents/MacOS/cursio",
        "/Volumes/Cursio 0.1.0/Cursio.app/Contents/MacOS/cursio",
        "/private/var/folders/xx/T/AppTranslocation/ABC/d/Cursio.app/Contents/MacOS/cursio",
        "/Applications/Other.app/Contents/MacOS/cursio",
        "/Applications/Cursio.app/Contents/MacOS/other",
        "/Applications/Cursio.app/Contents/Helpers/cursio",
        "/Applications/Utilities/Cursio.app/Contents/MacOS/cursio",
        "/usr/local/bin/cursio",
        "target/release/cursio",
    ] {
        assert_eq!(linkable_binary(Path::new(outside), home), None, "{outside}");
    }
}

#[test]
fn a_shell_that_could_not_be_asked_means_nothing_is_done() {
    let mac = Mac::new("link-unknown");
    let local = mac.dir(".local/bin");
    let know = Know { binary: Some(&mac.binary), path: None, home: &mac.home };
    assert_eq!(state(&know, &RealDisk), State::Unknown);
    let Err(words) = install(&know, &RealDisk) else { panic!("nothing is done without the PATH") };
    assert!(words.contains("could not ask your shell"), "{words}");
    assert_eq!(Mac::target(&local), None);
}

#[test]
fn a_cursio_binary_is_told_by_its_four_last_names() {
    for yes in [
        "/Applications/Cursio.app/Contents/MacOS/cursio",
        "/Users/a/Applications/Cursio Beta.app/Contents/MacOS/cursio",
        "Cursio.app/Contents/MacOS/cursio",
        "/x/Cursio r112.app/Contents/MacOS/cursio",
    ] {
        assert!(is_cursio_binary(Path::new(yes)), "{yes}");
    }
    for no in [
        "/usr/local/bin/cursio",
        "/Applications/Other.app/Contents/MacOS/cursio",
        "/Applications/cursio.app/Contents/MacOS/cursio",
        "/Applications/Cursio.app/Contents/MacOS/cursio2",
        "/Applications/Cursio/Contents/MacOS/cursio",
        "/Applications/Cursio.app/MacOS/cursio",
        "",
    ] {
        assert!(!is_cursio_binary(Path::new(no)), "{no}");
    }
}

#[test]
fn the_shells_answer_is_read_from_its_marked_line_and_nothing_else() {
    // A PATH is cut where the system cuts one (`:` on a Unix, `;` on Windows), and a folder of it is a whole path there (a drive on Windows).
    let whole = |text: &str| PathBuf::from(crate::testkit::whole(text));
    let (usr_bin, bin, a, b) = (whole("/usr/bin"), whole("/bin"), whole("/a"), whole("/b"));
    let joined = |dirs: &[&Path]| std::env::join_paths(dirs).unwrap().to_string_lossy().into_owned();
    let shown = |dirs: &[&Path]| dirs.iter().map(|dir| dir.display().to_string()).collect::<Vec<_>>();
    let dirs = |text: &str| path_from(text).map(|dirs| dirs.iter().map(|dir| dir.display().to_string()).collect::<Vec<_>>());
    assert_eq!(dirs(&format!("cursio-path:{}\n", joined(&[&usr_bin, &bin]))), Some(shown(&[&usr_bin, &bin])));
    // A startup file may print before and after, and may not end its line with the PATH alone.
    assert_eq!(dirs(&format!("welcome back\nlast login: today\ncursio-path:{}\n", joined(&[&a, &b]))), Some(shown(&[&a, &b])));
    assert_eq!(dirs(&format!("some noise cursio-path:{}\r\n", joined(&[&a, &b]))), Some(shown(&[&a, &b])));
    // The last marked line is the answer.
    let (old, new) = (whole("/old"), whole("/new"));
    assert_eq!(dirs(&format!("cursio-path:{}\ncursio-path:{}\n", old.display(), new.display())), Some(shown(&[&new])));
    // A relative folder is another place at each prompt, and an empty one is the folder the shell is in: neither is a place.
    let mixed = joined(&[Path::new("."), &a, Path::new(""), Path::new("bin"), &b, Path::new("")]);
    assert_eq!(dirs(&format!("cursio-path:{mixed}\n")), Some(shown(&[&a, &b])));
    for nothing in ["", "no mark here /usr/bin\n", "cursio-path:\n", "cursio-path:.:relative\n"] {
        assert_eq!(dirs(nothing), None, "{nothing:?}");
    }
}

#[test]
fn only_the_shells_whose_words_are_known_are_asked_and_only_for_the_path() {
    for shell in ["zsh", "bash", "sh", "ksh", "dash", "fish"] {
        let script = path_script(shell).unwrap_or_else(|| panic!("{shell} is asked"));
        assert!(script.contains(MARK) && script.contains("PATH"), "{shell}: {script}");
        assert!(!script.contains("env") && !script.contains("export"), "nothing but the PATH is printed: {script}");
    }
    assert!(path_script("fish").unwrap().contains("string join"), "fish says it its own way");
    for shell in ["nu", "tcsh", "csh", "xonsh", "elvish", ""] {
        assert_eq!(path_script(shell), None, "{shell} is left alone");
    }
}

/// A shell of the test's own: it ignores what it is given and runs `body`. (Stays on Unix with the two tests that use it: a Windows has no login shell to ask.)
#[cfg(unix)]
fn stand_in_shell(mac: &Mac, body: &str) -> PathBuf {
    stage::executable(&mac.home.join("shell"), format!("#!/bin/sh\n{body}\n"))
}

// Stays on Unix: a login shell is asked, and a Windows has none (`os_paths::login_shell_path` is none there, so none is ever asked).
#[cfg(unix)]
#[test]
fn what_a_login_shell_prints_is_read_for_the_path_alone() {
    let mac = Mac::new("link-shell-answers");
    let shell = stand_in_shell(&mac, "echo 'a startup file says hello'\necho \"SECRET_TOKEN=do-not-keep\"\necho 'cursio-path:/Users/x/.local/bin:/usr/bin'");
    let text = crate::agents::login_shell_output(&shell, "ignored", Duration::from_secs(10));
    assert_eq!(path_from(&text), Some(vec![PathBuf::from("/Users/x/.local/bin"), PathBuf::from("/usr/bin")]));
    let kept = format!("{:?}", path_from(&text));
    assert!(!kept.contains("SECRET"), "{kept}");
}

// Stays on Unix: a login shell is asked, and a Windows has none (`os_paths::login_shell_path` is none there, so none is ever asked).
#[cfg(unix)]
#[test]
fn a_shell_that_does_not_answer_in_time_is_left_alone() {
    let mac = Mac::new("link-shell-hangs");
    let shell = stand_in_shell(&mac, "exec sleep 30");
    let started = std::time::Instant::now();
    let text = crate::agents::login_shell_output(&shell, "ignored", Duration::from_millis(400));
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "it is not waited for");
    assert_eq!(path_from(&text), None);
}

// Stays on Unix: a login shell is asked, and a Windows has none (`os_paths::login_shell_path` is none there, so none is ever asked).
#[cfg(unix)]
#[test]
fn a_startup_file_whose_own_program_does_not_end_is_cut_with_the_shell() {
    // The hang of a real startup file is a program that the shell started (`sleep` here, a `curl` with no network there): it holds the shell's output when the shell is ended.
    let mac = Mac::new("link-shell-program-hangs");
    let shell = stand_in_shell(&mac, "sleep 30\necho 'cursio-path:/never/said'");
    let started = std::time::Instant::now();
    let text = crate::agents::login_shell_output(&shell, "ignored", Duration::from_millis(400));
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "the program is not waited for: {:?}", started.elapsed());
    assert_eq!(path_from(&text), None);
}

// Stays on Unix: a login shell is asked, and a Windows has none (`os_paths::login_shell_path` is none there, so none is ever asked).
#[cfg(unix)]
#[test]
fn a_program_that_a_startup_file_left_in_the_background_does_not_hold_back_the_answer() {
    let mac = Mac::new("link-shell-background-job");
    let shell = stand_in_shell(&mac, "sleep 30 &\necho 'cursio-path:/Users/x/.local/bin:/usr/bin'");
    let started = std::time::Instant::now();
    let text = crate::agents::login_shell_output(&shell, "ignored", Duration::from_secs(20));
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)), "the job is not waited for: {:?}", started.elapsed());
    assert_eq!(path_from(&text), Some(vec![PathBuf::from("/Users/x/.local/bin"), PathBuf::from("/usr/bin")]), "what the shell said before it ended is kept");
}

#[test]
fn what_gathered_knows_is_lent_as_it_is() {
    let gathered = Gathered { binary: Some(PathBuf::from("/Applications/Cursio.app/Contents/MacOS/cursio")), path: Some(vec![PathBuf::from("/usr/bin")]), home: PathBuf::from("/Users/x") };
    let know = gathered.know();
    assert_eq!(know.binary, Some(Path::new("/Applications/Cursio.app/Contents/MacOS/cursio")));
    assert_eq!(know.path, Some([PathBuf::from("/usr/bin")].as_slice()));
    assert_eq!(know.home, Path::new("/Users/x"));
}

#[test]
fn the_words_of_what_was_done_name_the_place_in_the_persons_own_spelling() {
    let home = Some(Path::new("/Users/x"));
    assert_eq!(Done::Linked(PathBuf::from("/Users/x/.local/bin/cursio")).says(home), "Linked cursio at ~/.local/bin/cursio: type cursio in a terminal.");
    assert_eq!(Done::Repaired(PathBuf::from("/usr/local/bin/cursio")).says(home), "Mended the link at /usr/local/bin/cursio: it goes to this Cursio again.");
    assert_eq!(Done::Already(PathBuf::from("/Users/x/bin/cursio")).says(home), "cursio is already linked at ~/bin/cursio.");
}
