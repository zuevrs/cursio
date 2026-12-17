//! The `cursio` of a pane (`command_link::panes`, `build115_new_tab_starts_calm`, t5): the folder, the link that is made whole at a pane's start and
//! mended when the app is replaced, what is never touched, and that a real login shell of each kind finds the command at the end of it. The disk is a
//! scratch home's (the real disk, as `command_link/tests.rs` has it); the shells are the Mac's own `zsh` and `bash` (and `fish` where it is), asked to
//! print what they find, never a real agent.

use super::panes::*;
use super::*;
#[cfg(unix)]
use crate::testkit::hostile;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
#[cfg(unix)]
use crate::os_fs::symlink;
#[cfg(unix)]
use crate::atomic_file::kit::is_root;

/// A scratch home with, in it, a program of Cursio's: a script that says who it is, under a name with spaces and an emoji in it.
#[cfg(unix)]
struct Home {
    _root: Scratch,
    home: PathBuf,
    exe: PathBuf,
}

#[cfg(unix)]
impl Home {
    #[cfg(unix)]
    fn new(name: &str) -> Home {
        let root = Scratch::new(name);
        let home = crate::os_fs::canonical(root.create()).unwrap();
        let exe = home.join("Cursio \u{1f642}.app/Contents/MacOS/cursio");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        stage::executable(&exe, "#!/bin/sh\nprintf 'cursio-of-the-pane\\n'\n");
        Home { _root: root, home, exe }
    }

    /// The folder of the panes of this home, which is not there until a pane's start makes it.
    fn bin(&self) -> PathBuf {
        self.home.join(".cursio/bin")
    }

    /// Another program of Cursio's, as an older build or a lane's copy would be.
    #[cfg(unix)]
    fn another(&self, name: &str) -> PathBuf {
        let program = self.home.join(name);
        stage::executable(&program, "#!/bin/sh\nprintf 'another\\n'\n");
        program
    }
}

#[cfg(unix)]
fn target(bin: &Path) -> Option<PathBuf> {
    std::fs::read_link(bin.join(COMMAND)).ok()
}

/// On Windows no link is made (a link asks for a privilege there), so no folder of Cursio's own is put in front of the PATH of a pane, whatever home is said:
/// a pane there has the folder of `cursio.exe` in front instead (`exe_folder_in_front`, held in `pty/windows_tests.rs`).
#[cfg(windows)]
#[test]
fn no_folder_of_its_own_is_put_in_front_of_the_path_of_a_pane_on_windows() {
    let me = PathBuf::from(crate::testkit::whole("/Users/me"));
    assert_eq!(bin_in(Some(OsStr::new(&crate::testkit::whole("/tmp/trial"))), Some(&me)), None, "a trial window's own home has no link either");
    assert_eq!(bin_in(None, Some(&me)), None);
    assert_eq!(bin_in(None, None), None);
}

#[cfg(unix)]
#[test]
fn the_folder_is_bin_of_the_home_that_is_said_and_of_dot_cursio_where_none_is() {
    let me = Some(Path::new("/Users/me"));
    assert_eq!(bin_in(Some(OsStr::new("/tmp/trial")), me), Some(PathBuf::from("/tmp/trial/bin")), "a trial window's own home");
    assert_eq!(bin_in(None, me), Some(PathBuf::from("/Users/me/.cursio/bin")));
    assert_eq!(bin_in(Some(OsStr::new("")), me), Some(PathBuf::from("/Users/me/.cursio/bin")), "a variable that says nothing says nothing");
    assert_eq!(bin_in(None, None), None, "no home, no folder");
    assert_eq!(bin_in(Some(OsStr::new("relative/home")), me), None, "a relative folder is another place at every prompt");
    assert_eq!(bin_in(Some(OsStr::new("/tmp/a:b")), me), None, "a colon is where a PATH is cut");
    assert_eq!(bin_in(None, Some(Path::new("/Users/a:b"))), None);
    for (name, text) in hostile::texts() {
        let folder: String = text.chars().filter(|letter| !matches!(letter, '/' | ':' | '\0')).collect();
        if folder.is_empty() {
            continue;
        }
        let home = PathBuf::from(format!("/Users/{folder}"));
        assert_eq!(bin_in(None, Some(&home)), Some(home.join(".cursio/bin")), "{name}: the name of a home is whatever the person called it");
    }
}

#[test]
fn a_test_binary_is_told_by_its_name_and_a_program_that_only_looks_like_one_is_not() {
    for yes in ["/w/target/release/deps/cursio-0123456789abcdef", "/w/target/debug/deps/cursio-9d8b40f12a7c3e55", "/x y/target/\u{1f642}/deps/cursio-0123456789abcdef"] {
        assert!(is_test_binary(Path::new(yes)), "{yes}");
    }
    for no in [
        "/w/target/release/cursio",
        "/w/target/release/deps/cursio",
        "/w/target/release/deps/cursio-notahashatall",
        "/w/target/release/deps/cursio-123",
        "/w/target/release/other/cursio-0123456789abcdef",
        "/Applications/Cursio.app/Contents/MacOS/cursio",
        "/w/target/release/deps/other-0123456789abcdef",
        "",
        "/",
    ] {
        assert!(!is_test_binary(Path::new(no)), "{no}");
    }
}

#[test]
fn what_is_a_program_of_cursios_is_told_by_the_names_that_cursio_gives_its_programs() {
    for yes in [
        "/Applications/Cursio.app/Contents/MacOS/cursio",
        "/Users/me/Applications/Cursio Beta.app/Contents/MacOS/cursio",
        "/w/target/release/cursio",
        "/home/me/.cursio/bin/cursio-9d8b40f12",
        "/home/me/.cursio/bin/cursio-9d8b40f12+0f0f0f0",
        "/Users/me/.cursio/bin/current",
        "/w/lane/cursio_offscreen_a1b2",
    ] {
        assert!(is_a_cursio_program(Path::new(yes)), "{yes}");
    }
    for no in ["/usr/bin/true", "/opt/homebrew/bin/tern", "/usr/local/bin/current", "/w/cursiox", "/w/mycursio", "", "/"] {
        assert!(!is_a_cursio_program(Path::new(no)), "{no}");
    }
}

#[cfg(unix)]
#[test]
fn the_link_is_made_where_there_is_none_and_the_folder_with_it_for_a_program_whose_name_has_spaces_and_an_emoji() {
    let home = Home::new("pane-made");
    let bin = home.bin();
    assert!(!bin.exists());
    assert_eq!(make(&bin, &home.exe, &RealDisk), Ok(Linked::Made));
    assert_eq!(target(&bin), Some(home.exe.clone()), "it goes to the program that runs, spelled as it is");
    assert_eq!(standing(&bin, &home.exe, &RealDisk), Standing::Here(home.exe.clone()));
    assert_eq!(standing(&home.home.join("nowhere"), &home.exe, &RealDisk), Standing::NotYet);
}

#[cfg(unix)]
#[test]
fn a_link_that_goes_to_this_program_is_left_as_it_is_and_nothing_is_written() {
    let home = Home::new("pane-fresh");
    let bin = home.bin();
    assert_eq!(make(&bin, &home.exe, &RealDisk), Ok(Linked::Made));
    let before = std::fs::symlink_metadata(bin.join(COMMAND)).unwrap().ino();
    for _ in 0..3 {
        assert_eq!(make(&bin, &home.exe, &RealDisk), Ok(Linked::Fresh));
    }
    assert_eq!(std::fs::symlink_metadata(bin.join(COMMAND)).unwrap().ino(), before, "the same link: it was not made again");
}

#[cfg(unix)]
#[test]
fn a_link_left_by_an_older_build_or_by_an_app_that_is_gone_is_put_over_whole() {
    let home = Home::new("pane-mended");
    let bin = home.bin();
    std::fs::create_dir_all(&bin).unwrap();
    // An older build that is still on the disk, and one that is gone: both are links of Cursio's own folder that go to a program of Cursio's.
    let old = home.another("cursio-0000000000000000");
    symlink(&old, bin.join(COMMAND)).unwrap();
    assert_eq!(standing(&bin, &home.exe, &RealDisk), Standing::Elsewhere(old.clone()));
    assert_eq!(make(&bin, &home.exe, &RealDisk), Ok(Linked::Mended));
    assert_eq!(target(&bin), Some(home.exe.clone()));
    let gone = home.home.join("Gone.app/Contents/MacOS/cursio");
    std::fs::remove_file(bin.join(COMMAND)).unwrap();
    symlink(&gone, bin.join(COMMAND)).unwrap();
    assert_eq!(make(&bin, &home.exe, &RealDisk), Ok(Linked::Mended), "a link to an app that is gone goes to this one");
    assert_eq!(target(&bin), Some(home.exe.clone()));
    assert!(!std::fs::read_dir(&bin).unwrap().flatten().any(|entry| entry.file_name().to_string_lossy().starts_with('.')), "no scratch link is left beside it");
}

/// What a reader that spins on the name finds while the link is put over: the name is never gone and the link is never anything but one of the two
/// programs (so never a half-made link, a scratch name, or a file); the kernel's own sliver, that `stat` through a link that is being replaced
/// says `EINVAL` for a hair on APFS (about one look in a hundred of a spinning reader on macOS 15.6, none for a file that is replaced), is
/// counted apart and bounded, because no program can close it and a person's shell that starts in that hair finds the command at the next prompt.
#[cfg(unix)]
#[test]
fn a_reader_that_looks_while_the_link_is_put_over_never_finds_the_name_gone_or_a_link_that_is_not_one_of_the_two() {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    let home = Home::new("pane-whole");
    let bin = home.bin();
    let (one, two) = (home.another("cursio-aaaaaaaaaaaaaaaa"), home.another("cursio-bbbbbbbbbbbbbbbb"));
    assert_eq!(make(&bin, &one, &RealDisk), Ok(Linked::Made));
    let at = bin.join(COMMAND);
    let looking = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let (looks, gone, strange, sliver) = (std::sync::Arc::new(AtomicU32::new(0)), std::sync::Arc::new(AtomicU32::new(0)), std::sync::Arc::new(AtomicU32::new(0)), std::sync::Arc::new(AtomicU32::new(0)));
    let reader = {
        let (at, looking, looks, gone, strange, sliver) = (at.clone(), looking.clone(), looks.clone(), gone.clone(), strange.clone(), sliver.clone());
        let (one, two) = (one.clone(), two.clone());
        std::thread::spawn(move || {
            while looking.load(Relaxed) {
                looks.fetch_add(1, Relaxed);
                // The name itself is what is looked at, as a shell that walks its PATH looks at it.
                if std::fs::symlink_metadata(&at).is_err() {
                    gone.fetch_add(1, Relaxed);
                    continue;
                }
                match std::fs::read_link(&at) {
                    Ok(to) if to != one && to != two => {
                        strange.fetch_add(1, Relaxed);
                    }
                    Ok(_) if std::fs::metadata(&at).is_ok() => {}
                    // Reading the link says the same `EINVAL` in the same hair as following it does.
                    Ok(_) | Err(_) => {
                        sliver.fetch_add(1, Relaxed);
                    }
                }
            }
        })
    };
    for round in 0..300 {
        let exe = if round % 2 == 0 { &two } else { &one };
        assert!(matches!(make(&bin, exe, &RealDisk), Ok(Linked::Mended)), "round {round}");
    }
    looking.store(false, Relaxed);
    reader.join().unwrap();
    let (looks, sliver) = (looks.load(Relaxed), sliver.load(Relaxed));
    assert_eq!(gone.load(Relaxed), 0, "the name was never without a link, in {looks} looks");
    assert_eq!(strange.load(Relaxed), 0, "the link was never anything but one of the two programs, in {looks} looks");
    assert!(sliver * 10 <= looks, "the kernel's sliver is a hair and no more: {sliver} of {looks} looks");
    assert!(std::fs::metadata(&at).is_ok(), "and at rest it works");
}

#[cfg(unix)]
#[test]
fn two_windows_that_start_a_pane_at_once_leave_one_link_that_works_and_nothing_beside_it() {
    let home = Home::new("pane-twice");
    let bin = home.bin();
    let programs: Vec<PathBuf> = (0..8).map(|at| home.another(&format!("cursio-{at:016x}"))).collect();
    let begin = std::sync::Arc::new(std::sync::Barrier::new(programs.len()));
    let handles: Vec<_> = programs
        .iter()
        .cloned()
        .map(|exe| {
            let (bin, begin) = (bin.clone(), begin.clone());
            std::thread::spawn(move || {
                begin.wait();
                make(&bin, &exe, &RealDisk)
            })
        })
        .collect();
    for handle in handles {
        let made = handle.join().unwrap();
        assert!(matches!(made, Ok(Linked::Made | Linked::Mended | Linked::Fresh)), "{made:?}: a window that is second is not refused");
    }
    let to = target(&bin).expect("one link is there");
    assert!(programs.contains(&to), "it goes to one of the programs that asked: {to:?}");
    assert!(std::fs::metadata(bin.join(COMMAND)).is_ok(), "and it works");
    let names: Vec<String> = std::fs::read_dir(&bin).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, [COMMAND], "no scratch link is left beside it: {names:?}");
}

/// b1398: the test above failed now and then on a loaded Mac with `Err(Stranger)`. A second window looked at the link in the hair that `readlink` of a link that is being put over
/// says `EINVAL` for (the test before it counts it), and `entry` made an empty target of that answer: a link that goes nowhere is not Cursio's own, and `make` never touches what is
/// not. The look is taken again until the link reads, and a link that never reads is a link with no target once a wait that ends is over.
#[cfg(unix)]
#[test]
fn a_link_that_cannot_be_read_for_a_hair_is_read_again_and_one_that_never_can_be_is_told_so_when_the_wait_is_over() {
    use std::cell::Cell;
    let home = Home::new("pane-hair");
    let bin = home.bin();
    std::fs::create_dir_all(&bin).unwrap();
    let at = bin.join(COMMAND);
    let program = home.another("cursio-0000000000000001");
    symlink(&program, &at).unwrap();
    let einval = || io::Error::from_raw_os_error(libc::EINVAL);
    // The kernel's hair: three looks that fail, and then the link as it is.
    let failing = Cell::new(3u32);
    let hair = |at: &Path| -> io::Result<PathBuf> {
        if failing.get() > 0 {
            failing.set(failing.get() - 1);
            return Err(einval());
        }
        std::fs::read_link(at)
    };
    match entry_with(&at, &hair, Duration::from_secs(5)) {
        Entry::Link { to, .. } => assert_eq!(to, program, "the link was read at the look after the hair"),
        other => panic!("{other:?}"),
    }
    assert_eq!(failing.get(), 0, "it was looked at again for each look that failed");
    // A link that cannot be read at all is what it looks like once the wait is over, and the wait is over soon.
    let began = std::time::Instant::now();
    match entry_with(&at, &|_| Err(einval()), Duration::from_millis(30)) {
        Entry::Link { to, .. } => assert_eq!(to, PathBuf::new(), "no target"),
        other => panic!("{other:?}"),
    }
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(2)), "the wait has an end: {:?}", began.elapsed());
}

#[cfg(unix)]
#[test]
fn a_cursio_that_is_not_a_link_of_cursios_own_is_never_replaced_moved_or_removed() {
    let home = Home::new("pane-stranger");
    let bin = home.bin();
    std::fs::create_dir_all(&bin).unwrap();
    // A file.
    let file = bin.join(COMMAND);
    std::fs::write(&file, "mine, not Cursio's").unwrap();
    assert_eq!(make(&bin, &home.exe, &RealDisk), Err(Left::Stranger));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine, not Cursio's");
    assert_eq!(path_for(&bin, &home.exe, &RealDisk, Some(OsStr::new("/usr/bin:/bin"))), None, "the folder is not put on the PATH, so the file is never run");
    // A folder.
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert_eq!(make(&bin, &home.exe, &RealDisk), Err(Left::Stranger));
    assert!(file.is_dir());
    std::fs::remove_dir(&file).unwrap();
    // A link to a program that is somebody else's.
    symlink("/usr/bin/true", &file).unwrap();
    assert_eq!(make(&bin, &home.exe, &RealDisk), Err(Left::Stranger));
    assert_eq!(target(&bin), Some(PathBuf::from("/usr/bin/true")));
    assert_eq!(standing(&bin, &home.exe, &RealDisk), Standing::Elsewhere(PathBuf::from("/usr/bin/true")));
}

#[cfg(unix)]
#[test]
fn a_home_that_cannot_be_written_gets_no_link_and_no_error_and_the_pane_starts_as_it_always_did() {
    if is_root() {
        return;
    }
    let home = Home::new("pane-closed");
    let shut = home.home.join("shut");
    std::fs::create_dir_all(&shut).unwrap();
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o555)).unwrap();
    let bin = shut.join(".cursio/bin");
    assert_eq!(make(&bin, &home.exe, &RealDisk), Err(Left::Closed));
    assert_eq!(path_for(&bin, &home.exe, &RealDisk, Some(OsStr::new("/usr/bin:/bin"))), None, "no PATH is changed where no link stands");
    assert!(!bin.exists());
    // A home that was open, got its link, and is shut now: the link that is there and right still counts, and nothing is written.
    let open = home.home.join("open");
    let bin = open.join(".cursio/bin");
    assert_eq!(make(&bin, &home.exe, &RealDisk), Ok(Linked::Made));
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o555)).unwrap();
    assert_eq!(make(&bin, &home.exe, &RealDisk), Ok(Linked::Fresh));
    let other = home.another("cursio-cccccccccccccccc");
    assert_eq!(make(&bin, &other, &RealDisk), Err(Left::Closed), "a link that has to change cannot, and says nothing but the reason");
    assert_eq!(target(&bin), Some(home.exe.clone()), "what was there is there");
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_home_of_another_user_is_not_written_to() {
    let disk = world::MemoryDisk::default().folder("/Users/other/.cursio/bin", true);
    assert_eq!(make(Path::new("/Users/other/.cursio/bin"), Path::new("/Applications/Cursio.app/Contents/MacOS/cursio"), &disk), Err(Left::NotMine));
    // On the real disk the folder that is there and is ours counts, and one that is not there counts by the nearest that is.
    let home = Home::new("pane-mine");
    assert!(RealDisk.mine(&home.home.join("not/there/yet")));
    assert!(!RealDisk.mine(Path::new("/usr/bin")) || is_root(), "the folder of the system is not the user's");
}

#[cfg(unix)]
#[test]
fn a_test_binary_makes_no_link_and_touches_no_disk() {
    let home = Home::new("pane-test-binary");
    let bin = home.bin();
    let binary = home.home.join("target/release/deps/cursio-0123456789abcdef");
    std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
    stage::executable(&binary, "#!/bin/sh\n");
    assert_eq!(make(&bin, &binary, &RealDisk), Err(Left::TestBinary));
    assert!(!bin.exists() && !home.home.join(".cursio").exists(), "not even the folder is made");
    assert_eq!(path_of_panes(), None, "this binary is a test binary: the real home of whoever runs the tests is never looked at");
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_stand_on_a_path_is_given_none() {
    let home = Home::new("pane-colon");
    let bin = home.home.join("a:b/bin");
    assert_eq!(make(&bin, &home.exe, &RealDisk), Err(Left::NotOnAPath));
    assert_eq!(make(Path::new("relative/bin"), &home.exe, &RealDisk), Err(Left::NotOnAPath));
    assert!(!home.home.join("a:b").exists());
}

#[cfg(unix)]
#[test]
fn the_folder_goes_in_front_of_the_path_once_and_a_path_that_cannot_be_put_in_front_of_is_left() {
    let bin = Path::new("/Users/me/.cursio/bin");
    assert_eq!(in_front(bin, Some(OsStr::new("/usr/bin:/bin"))).as_deref(), Some("/Users/me/.cursio/bin:/usr/bin:/bin"));
    assert_eq!(in_front(bin, Some(OsStr::new("/Users/me/.cursio/bin:/usr/bin"))), None, "it is in front already");
    assert_eq!(in_front(bin, Some(OsStr::new("/usr/bin:/Users/me/.cursio/bin"))).as_deref(), Some("/Users/me/.cursio/bin:/usr/bin:/Users/me/.cursio/bin"), "behind is not in front");
    assert_eq!(in_front(bin, None), None, "a shell with no PATH finds its own");
    assert_eq!(in_front(bin, Some(OsStr::new(""))), None);
    let spaced = Path::new("/Users/my name/\u{1f642} home/.cursio/bin");
    assert_eq!(in_front(spaced, Some(OsStr::new("/bin"))).as_deref(), Some("/Users/my name/\u{1f642} home/.cursio/bin:/bin"));
    #[cfg(unix)]
    use std::os::unix::ffi::OsStrExt as _;
    assert_eq!(in_front(bin, Some(OsStr::from_bytes(b"/usr/bin:/\xff\xfe"))), None, "a PATH that is not text is not rewritten");
}

/// Windows paths are text here and not `Path`s, so that a Mac or a Linux holds the rule too: there a `\` is no separator to a `Path`.
#[test]
fn a_pane_on_windows_has_the_folder_of_cursio_exe_first_on_its_path_once_and_no_link_is_made() {
    let exe = r"C:\Users\me\AppData\Local\Programs\Cursio\cursio.exe";
    let folder = r"C:\Users\me\AppData\Local\Programs\Cursio";
    let path = r"C:\Windows\system32;C:\Windows;C:\Program Files\Git\cmd";
    assert_eq!(exe_folder_in_front(exe, path), Some(format!("{folder};{path}")), "the PATH of Windows is cut at the semicolon");
    assert_eq!(exe_folder_in_front(r"C:\Program Files\Cursio Beta\cursio.EXE", "C:\\a").as_deref(), Some(r"C:\Program Files\Cursio Beta;C:\a"), "a name with a space and a name in capitals");
    // In front already: Windows does not tell `C:\X` from `c:\x\` or from `"C:\X"` (a PATH may quote an entry).
    for first in [folder.to_string(), folder.to_lowercase() + r"\", format!("\"{folder}\""), folder.replace('\\', "/")] {
        assert_eq!(exe_folder_in_front(exe, &format!("{first};{path}")), None, "{first}");
    }
    assert!(exe_folder_in_front(exe, &format!("{path};{folder}")).is_some(), "behind is not in front");
    // Something that is not the program, or a folder that no PATH can hold, or a PATH that is not there, puts nothing on it.
    for not_it in [
        r"C:\w\target\release\deps\cursio-0123456789abcdef.exe",
        r"C:\Windows\System32\cmd.exe",
        r"C:\Tools\cursio.cmd",
        r"cursio.exe",
        r"relative\cursio.exe",
        r"C:\a;b\cursio.exe",
        r#"C:\a"b\cursio.exe"#,
        "",
    ] {
        assert_eq!(exe_folder_in_front(not_it, path), None, "{not_it}");
    }
    assert_eq!(exe_folder_in_front(exe, ""), None, "a shell with no PATH finds its own");
    // What `std::env::current_exe` can say of a program that was started by its long name.
    assert_eq!(exe_folder_in_front(r"\\?\C:\Apps\Cursio\cursio.exe", "C:\\a").as_deref(), Some(r"C:\Apps\Cursio;C:\a"));
    assert_eq!(exe_folder_in_front(r"\\server\share\Cursio\cursio.exe", "C:\\a").as_deref(), Some(r"\\server\share\Cursio;C:\a"));
}

/// The folders where Cursio found the programs of its agents, put behind a PATH that lacks them (`agent_folders_behind`), as text like the test above: each once, after what the PATH has, so that no program of the PATH is
/// shadowed and a Terminal finds by its bare name the program that a Thread of the same agent starts.
#[test]
fn the_folders_of_the_agents_that_a_path_lacks_stand_behind_it_each_once_and_what_it_has_is_not_put_again() {
    let path = r"C:\Windows\system32;C:\Windows;C:\Program Files\Git\cmd";
    let (local, npm) = (r"C:\Users\Ann Lee\.local\bin", r"C:\Users\Ann Lee\AppData\Roaming\npm");
    let behind = |path: &str, folders: &[&str]| agent_folders_behind(path, &folders.iter().map(|folder| folder.to_string()).collect::<Vec<_>>());
    assert_eq!(behind(path, &[local, npm, local]), Some(format!("{path};{local};{npm}")), "in the order that they were found, each once");
    // Windows does not tell `C:\X` from `c:\x\`, from `"C:\X"` or from `C:/X`: a folder that the PATH has in any of them is not put again, and one that it lacks is.
    for have in [local.to_string(), local.to_lowercase() + r"\", format!("\"{local}\""), local.replace('\\', "/")] {
        assert_eq!(behind(&format!("{path};{have}"), &[local]), None, "{have}");
        assert_eq!(behind(&format!("{path};{have}"), &[local, npm]), Some(format!("{path};{have};{npm}")), "{have}");
    }
    assert_eq!(behind(&format!("{path};"), &[npm]), Some(format!("{path};{npm}")), "a PATH that ends with a semicolon gets no empty entry");
    // Nothing to give, or a PATH that is not there, changes nothing: a shell with no PATH finds its own.
    assert_eq!(behind(path, &[]), None);
    assert_eq!(behind("", &[npm]), None);
    assert_eq!(behind("  ", &[npm]), None);
    // A folder that no PATH can hold is not put on one: no whole place (a name, a way from nowhere, a drive with no root), or two entries in one (a semicolon), or a quote in it.
    for not_a_place in ["", "npm", r"relative\npm", r"C:npm", r"C:\a;b", r#"C:\a"b"#] {
        assert_eq!(behind(path, &[not_a_place]), None, "{not_a_place:?}");
    }
    assert_eq!(behind(path, &[r"\\server\tools\bin"]), Some(format!(r"{path};\\server\tools\bin")), "a share is a place");
    // A PATH that the change would make longer than a process may have is left as it is, and what it has is not cut.
    let long = format!(r"C:\{}", "a".repeat(31_990));
    assert_eq!(behind(&long, &[npm]), None);
}

/// The PATH of a pane on Windows as a whole (`path_on_windows`): the folder of `cursio.exe` in front, the folders of the agents behind, and nothing where neither changes it.
#[test]
fn a_pane_on_windows_has_the_folder_of_cursio_in_front_of_its_path_and_the_folders_of_its_agents_behind_it() {
    let exe = r"C:\Users\me\AppData\Local\Programs\Cursio\cursio.exe";
    let folder = r"C:\Users\me\AppData\Local\Programs\Cursio";
    let path = r"C:\Windows\system32;C:\Windows";
    let agents = [r"C:\Users\me\.local\bin".to_string()];
    let last = &agents[0];
    let not_cursio = r"C:\Windows\System32\cmd.exe";
    assert_eq!(path_on_windows(exe, path, &agents), Some(format!("{folder};{path};{last}")), "both");
    assert_eq!(path_on_windows(not_cursio, path, &agents), Some(format!("{path};{last}")), "what is not cursio.exe puts nothing in front");
    assert_eq!(path_on_windows(exe, path, &[]), Some(format!("{folder};{path}")), "in front alone");
    assert_eq!(path_on_windows(exe, &format!("{folder};{path};{last}"), &agents), None, "both are there already");
    assert_eq!(path_on_windows(not_cursio, path, &[]), None, "neither");
    assert_eq!(path_on_windows(exe, "", &agents), None, "a shell with no PATH finds its own");
    // A folder that stands in front already is not put behind as well.
    assert_eq!(path_on_windows(exe, path, &[folder.to_string()]), Some(format!("{folder};{path}")));
}

/// What the shell `shell`, started as a login shell that runs `line`, says: the PATH it has, and where it finds `cursio`.
#[cfg(unix)]
fn asked_of(shell: &str, path: &str, line: &str) -> (Vec<PathBuf>, Option<String>) {
    let output = std::process::Command::new(shell)
        .args(["-l", "-c", line])
        .env("PATH", path)
        .env("HOME", "/nonexistent-home-of-the-test")
        .env_remove("ZDOTDIR")
        .output()
        .expect("the shell starts");
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    let on = said.lines().rev().find_map(|line| line.strip_prefix("path:")).map(|path| std::env::split_paths(path).collect()).unwrap_or_default();
    let found = said.lines().find(|line| line.starts_with('/') && line.ends_with("/cursio")).map(str::to_string);
    (on, found)
}

#[cfg(unix)]
#[test]
fn a_login_shell_of_each_kind_that_the_mac_has_finds_the_command_through_the_folder_even_with_a_name_that_has_spaces_and_an_emoji() {
    let home = Home::new("pane-shells");
    // The folder of the panes lives in a home with a space and an emoji in its name too.
    let spaced = home.home.join("my \u{1f642} home/.cursio/bin");
    assert_eq!(make(&spaced, &home.exe, &RealDisk), Ok(Linked::Made));
    let path = path_for(&spaced, &home.exe, &RealDisk, Some(OsStr::new("/usr/bin:/bin"))).expect("the folder goes in front");
    let wanted = spaced.join(COMMAND).display().to_string();
    // A Mac that has a cursio in one of the folders of `/etc/paths` (a link that a person made by hand, say) finds that one first, as `path_helper`
    // puts those folders in front of the rest: that is the person's and no fault, so the strict half is asked of a Mac that has none.
    let other = ["/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin", "/System/Cryptexes/App/usr/bin", "/opt/homebrew/bin"].iter().any(|dir| Path::new(dir).join(COMMAND).exists());
    let mut tried = 0;
    for (shell, line) in [
        ("/bin/zsh", "printf 'path:%s\\n' \"$PATH\"; command -v cursio; cursio"),
        ("/bin/bash", "printf 'path:%s\\n' \"$PATH\"; command -v cursio; cursio"),
        ("/opt/homebrew/bin/fish", "printf 'path:%s\\n' (string join : $PATH); command -s cursio; cursio"),
        ("/usr/local/bin/fish", "printf 'path:%s\\n' (string join : $PATH); command -s cursio; cursio"),
    ] {
        if !Path::new(shell).exists() {
            continue;
        }
        tried += 1;
        let (on, found) = asked_of(shell, &path, line);
        assert!(on.contains(&spaced), "{shell}: the folder of the panes is on the PATH of the shell: {on:?}");
        if !other {
            assert_eq!(found.as_deref(), Some(wanted.as_str()), "{shell}: the cursio that a login shell finds is the one in the folder of the panes");
        }
    }
    assert!(tried >= 1, "the Mac has a zsh or a bash");
    // The program that was found runs, through the link, with the name that has a space and an emoji in it.
    let ran = std::process::Command::new(spaced.join(COMMAND)).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&ran.stdout).trim(), "cursio-of-the-pane");
}
