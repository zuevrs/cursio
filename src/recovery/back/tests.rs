//! The way back: what makes it a yes or a no, and what going back does on scratch folders of a Mac's and of a Windows' own. Nothing of the person's is read, no app is replaced and no program is started: the
//! programs that are asked are scripts that are never run, since the way of asking is the test's, and the two ways of opening the earlier build (`open_again`, `beside::start`) are recorded and not made.

use super::*;
use crate::testkit::scratch::Scratch;
use std::cell::Cell;

const US: &str = "0.1.0-alpha.14";
const BEFORE: &str = "0.1.0-alpha.13";

fn said(version: &str, wire: u32, layout: Option<u32>) -> Formats {
    Formats { version: version.to_string(), wire, layout }
}

fn ours() -> Formats {
    said(US, 7, Some(1))
}

fn facts(layout: Layout, held: Held) -> Facts {
    Facts { ours: ours(), layout, held }
}

/// What a build says to `--resume-formats`, as a line.
fn line(version: &str, wire: u32, layout: Option<u32>) -> String {
    serde_json::json!({ "format": 1, "wire": wire, "version": version, "build": "a build of the test", "state_version": layout }).to_string()
}

#[test]
fn an_earlier_build_that_reads_the_saved_tabs_and_speaks_to_the_server_is_a_yes() {
    let before = said(BEFORE, 7, Some(1));
    for layout in [Layout::Absent, Layout::Version(1)] {
        for held in [Held::Nothing, Held::Maybe] {
            assert_eq!(verdict(&ours(), &before, layout, held), Ok(()), "{layout:?}, {held:?}");
        }
    }
    // Another language of the wire matters only where a server may hold programs that it would have to speak to.
    let other_wire = said(BEFORE, 6, Some(1));
    assert_eq!(verdict(&ours(), &other_wire, Layout::Version(1), Held::Nothing), Ok(()));
    assert!(verdict(&ours(), &other_wire, Layout::Version(1), Held::Maybe).is_err());
    // A build that reads a newer layout than the one that is saved reads the saved one as well.
    assert_eq!(verdict(&ours(), &said(BEFORE, 7, Some(2)), Layout::Version(1), Held::Nothing), Ok(()));
}

#[test]
fn whatever_cannot_be_told_or_is_not_safe_is_a_no() {
    let no = |theirs: Formats, layout: Layout, held: Held| verdict(&ours(), &theirs, layout, held).expect_err("a no");
    assert!(no(said(US, 7, Some(1)), Layout::Version(1), Held::Nothing).contains("not an earlier version"), "the same build is not an earlier one");
    assert!(no(said("0.1.0-alpha.15", 7, Some(1)), Layout::Version(1), Held::Nothing).contains("not an earlier version"), "a newer build is not a way back");
    assert!(no(said("some build", 7, Some(1)), Layout::Version(1), Held::Nothing).contains("not an earlier version"), "a version that cannot be read is no version");
    assert!(no(said("", 7, Some(1)), Layout::Version(1), Held::Nothing).contains("not an earlier version"));
    assert!(no(said(BEFORE, 7, None), Layout::Version(1), Held::Nothing).contains("does not say which layout"), "a build that does not say what it reads is not trusted with it");
    assert!(no(said(BEFORE, 7, Some(1)), Layout::Version(2), Held::Nothing).contains("layout 2 and it reads 1"), "tabs that a newer layout wrote are not read by an older build");
    assert!(no(said(BEFORE, 7, Some(1)), Layout::Unreadable, Held::Nothing).contains("cannot be told apart"));
    assert!(no(said(BEFORE, 6, Some(1)), Layout::Absent, Held::Maybe).contains("server"));
}

#[test]
fn what_a_program_says_is_one_object_and_nothing_else_says_anything() {
    let got = Formats::of_line(&format!("{}\n", line(BEFORE, 7, Some(1)))).expect("understood");
    assert_eq!(got, said(BEFORE, 7, Some(1)));
    // A build from before it was said says none.
    let old = Formats::of_line(r#"{"format":1,"wire":7,"version":"0.1.0-alpha.9","build":"x"}"#).expect("understood");
    assert_eq!(old.layout, None);
    for text in ["", "hello", "[]", "7", r#"{"wire":"seven"}"#, r#"{"state_version":-1}"#] {
        assert!(Formats::of_line(text).is_err(), "{text:?}");
    }
}

#[test]
fn the_layout_that_the_saved_tabs_are_in_is_the_one_named_or_the_one_of_the_build_that_wrote_them() {
    let at = |text: &str| layout_of(text, Some(3));
    assert_eq!(at(r#"{"tabs": []}"#), Layout::Version(3), "a file that names none is in the layout that this build writes");
    assert_eq!(at(r#"{"version": 0, "tabs": []}"#), Layout::Version(3));
    assert_eq!(at(r#"{"version": 2}"#), Layout::Version(2));
    assert_eq!(layout_of(r#"{"tabs": []}"#, None), Layout::Unreadable, "and where this build does not say its own, it cannot be told");
    for text in ["", "not json", "[]", r#""text""#, r#"{"version": "two"}"#, r#"{"version": -1}"#, r#"{"version": 4294967296}"#, r#"{"version": 1.5}"#] {
        assert_eq!(at(text), Layout::Unreadable, "{text:?}");
    }
}

#[test]
fn the_saved_tabs_and_the_socket_are_looked_at_where_they_are() {
    let dir = Scratch::new("back-facts");
    dir.create();
    let tabs = dir.path().join("state.json");
    assert_eq!(layout_at(&tabs, Some(1)), Layout::Absent);
    std::fs::write(&tabs, r#"{"version": 2}"#).unwrap();
    assert_eq!(layout_at(&tabs, Some(1)), Layout::Version(2));
    std::fs::remove_file(&tabs).unwrap();
    std::fs::create_dir(&tabs).unwrap();
    assert_eq!(layout_at(&tabs, Some(1)), Layout::Unreadable, "something that is no file is not read");
    let socket = dir.path().join("cursio.sock");
    assert_eq!(held_by(&socket), Held::Nothing);
    std::fs::write(&socket, "").unwrap();
    assert_eq!(held_by(&socket), Held::Maybe, "a socket that is there is taken for a server that runs");
}

#[cfg(unix)]
mod disk {
    use super::*;
    use std::cell::RefCell;
    use std::os::unix::fs::PermissionsExt as _;

    #[test]
    fn an_unreachable_socket_keeps_the_wire_check_when_going_back() {
        let dir = Scratch::new("back-unreachable-socket");
        dir.create();
        let parent = dir.path().join("runtime");
        std::os::unix::fs::symlink("runtime", &parent).unwrap();
        let held = held_by(&parent.join("cursio.sock"));
        assert!(verdict(&ours(), &said(BEFORE, 6, Some(1)), Layout::Version(1), held).is_err());
        assert!(verdict(&ours(), &said(BEFORE, 7, Some(1)), Layout::Version(1), held).is_ok());
    }

    /// A file that is a program for the test's purpose: `mode` is what the person's disk would say of it.
    fn program(path: &Path, mode: u32) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    fn read(path: PathBuf) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    /// The apps of a Mac, each with a marker that says which it is: the one that runs, and the one that the last update kept.
    struct Mac {
        _dir: Scratch,
        root: PathBuf,
        app: PathBuf,
        running: PathBuf,
        previous: PathBuf,
    }

    fn mac(name: &str) -> Mac {
        let dir = Scratch::new(name);
        dir.create();
        let root = dir.path().join("data");
        let app = dir.path().join("apps").join("Cursio.app");
        let running = app.join("Contents").join("MacOS").join("cursio");
        program(&running, 0o755);
        std::fs::write(app.join("Contents").join("marker"), "this").unwrap();
        let previous = mac_install::previous_of(&root, &app).unwrap();
        program(&previous.join("Contents").join("MacOS").join("cursio"), 0o755);
        std::fs::write(previous.join("Contents").join("marker"), "earlier").unwrap();
        Mac { _dir: dir, root, app, running, previous }
    }

    #[test]
    fn the_app_that_the_last_update_kept_is_offered_when_it_says_it_reads_what_is_saved() {
        let m = mac("back-app-yes");
        let asked = RefCell::new(Vec::new());
        let ask = |program: &Path| {
            asked.borrow_mut().push(program.to_path_buf());
            Ok(line(BEFORE, 7, Some(1)))
        };
        let back = find_app(&m.root, &m.app, &m.running, &facts(Layout::Version(1), Held::Maybe), &ask).expect("a way back");
        assert_eq!(back.version, BEFORE);
        assert_eq!(asked.into_inner(), vec![m.previous.join("Contents").join("MacOS").join("cursio")], "the one program that is asked is the earlier app's");
    }

    #[test]
    fn nothing_is_offered_where_the_earlier_app_is_not_there_or_is_not_one_to_run() {
        let nothing = |m: &Mac| find_app(&m.root, &m.app, &m.running, &facts(Layout::Absent, Held::Nothing), &|_: &Path| Ok(line(BEFORE, 7, Some(1)))).err();
        let m = mac("back-app-gone");
        std::fs::remove_dir_all(&m.previous).unwrap();
        assert!(nothing(&m).is_some_and(|why| why.contains("no earlier app")), "an update that kept none");
        let m = mac("back-app-file");
        std::fs::remove_dir_all(&m.previous).unwrap();
        std::fs::write(&m.previous, "").unwrap();
        assert!(nothing(&m).is_some_and(|why| why.contains("not a folder")));
        let m = mac("back-app-noprogram");
        std::fs::remove_file(m.previous.join("Contents").join("MacOS").join("cursio")).unwrap();
        assert!(nothing(&m).is_some());
        let m = mac("back-app-group");
        std::fs::set_permissions(m.previous.join("Contents").join("MacOS").join("cursio"), std::fs::Permissions::from_mode(0o775)).unwrap();
        assert!(nothing(&m).is_some_and(|why| why.contains("other accounts")), "a program that the group can write");
        let m = mac("back-app-plain");
        std::fs::set_permissions(m.previous.join("Contents").join("MacOS").join("cursio"), std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(nothing(&m).is_some_and(|why| why.contains("not one that can be run")), "a file that is no program");
    }

    #[test]
    fn rollback_never_probes_an_executable_through_a_link_inside_the_kept_app() {
        for part in ["Contents", "Contents/MacOS"] {
            let m = mac("back-linked-folder");
            let folder = m.previous.join(part);
            let outside = m.root.join("elsewhere");
            std::fs::rename(&folder, &outside).unwrap();
            std::os::unix::fs::symlink(&outside, &folder).unwrap();
            let result = find_app(&m.root, &m.app, &m.running, &facts(Layout::Absent, Held::Nothing), &|_| panic!("outside program was asked"));
            assert!(result.is_err());
        }
    }

    #[test]
    fn rollback_refuses_an_executable_replaced_in_the_same_bundle_during_or_after_the_probe() {
        for during in [true, false] {
            let m = mac("back-replaced-program");
            let replace = || {
                let path = m.previous.join("Contents/MacOS/cursio");
                std::fs::rename(&path, path.with_extension("before")).unwrap();
                program(&path, 0o755);
            };
            let result = find_app(&m.root, &m.app, &m.running, &facts(Layout::Absent, Held::Nothing), &|_| {
                if during {
                    replace();
                }
                Ok(line(BEFORE, 7, Some(1)))
            });
            if during {
                assert!(result.is_err());
            } else {
                let back = result.unwrap();
                replace();
                assert!(go_with(&back, &|_| panic!("opened a changed app"), &|_| unreachable!()).is_err());
            }
            assert_eq!(read(m.app.join("Contents/marker")), "this");
            assert_eq!(read(m.previous.join("Contents/marker")), "earlier");
        }
    }

    #[test]
    fn nothing_is_offered_where_the_earlier_app_does_not_answer_or_answers_what_is_no() {
        let m = mac("back-app-answers");
        let ask_with = |answer: Result<String, String>| find_app(&m.root, &m.app, &m.running, &facts(Layout::Version(1), Held::Maybe), &|_: &Path| answer.clone()).err();
        assert_eq!(ask_with(Err("it did not answer".to_string())).as_deref(), Some("it did not answer"));
        assert!(ask_with(Ok("hello".to_string())).is_some_and(|why| why.contains("not understood")));
        assert!(ask_with(Ok(line(BEFORE, 7, None))).is_some_and(|why| why.contains("does not say which layout")), "a build from before the layout was named is not gone back to");
        assert!(ask_with(Ok(line(US, 7, Some(1)))).is_some_and(|why| why.contains("not an earlier version")));
        assert!(ask_with(Ok(line(BEFORE, 6, Some(1)))).is_some_and(|why| why.contains("server")));
    }

    #[test]
    fn going_back_puts_the_earlier_app_in_place_keeps_this_one_and_opens_the_earlier_one() {
        let m = mac("back-app-go");
        let back = find_app(&m.root, &m.app, &m.running, &facts(Layout::Absent, Held::Nothing), &|_: &Path| Ok(line(BEFORE, 7, Some(1)))).expect("a way back");
        let opened = Cell::new(0);
        let reopen = |app: &Path| {
            assert_eq!(app, m.app, "the app that is opened is the one at the place of the app that ran");
            opened.set(opened.get() + 1);
            Ok(())
        };
        go_with(&back, &reopen, &|_: &Install| panic!("a Mac starts no folder of builds")).expect("gone back");
        assert_eq!(read(m.app.join("Contents").join("marker")), "earlier", "the earlier app is where the app was");
        let kept = [mac_install::staged(&m.root, &m.app, US).unwrap(), m.previous.clone()].into_iter().find(|place| place.join("Contents").join("marker").is_file()).expect("this build is kept, in its stage or beside it");
        assert_eq!(read(kept.join("Contents").join("marker")), "this", "this build is kept whole, and not deleted");
        assert_eq!(opened.get(), 1);
    }

    #[test]
    fn where_the_places_cannot_change_nothing_changes_and_nothing_is_opened() {
        let m = mac("back-app-stuck");
        let back = find_app(&m.root, &m.app, &m.running, &facts(Layout::Absent, Held::Nothing), &|_: &Path| Ok(line(BEFORE, 7, Some(1)))).expect("a way back");
        // The earlier app is taken away between the look and the press: the places cannot change.
        std::fs::remove_dir_all(&m.previous).unwrap();
        let opened = Cell::new(false);
        let why = go_with(&back, &|_: &Path| { opened.set(true); Ok(()) }, &|_: &Install| Ok(())).expect_err("stuck");
        assert!(!why.is_empty());
        assert_eq!(read(m.app.join("Contents").join("marker")), "this", "this build is still the app");
        assert!(!opened.get());
    }

    #[test]
    fn an_earlier_app_that_cannot_be_opened_is_in_place_all_the_same() {
        let m = mac("back-app-closed");
        let back = find_app(&m.root, &m.app, &m.running, &facts(Layout::Absent, Held::Nothing), &|_: &Path| Ok(line(BEFORE, 7, Some(1)))).expect("a way back");
        go_with(&back, &|_: &Path| Err("sh did not start".to_string()), &|_: &Install| Ok(())).expect("it is done, and the next open is the earlier app");
        assert_eq!(read(m.app.join("Contents").join("marker")), "earlier");
    }

    /// The folders of the builds of a Windows, each with a program, and the two pointers: this build current, the earlier one before it.
    struct Win {
        _dir: Scratch,
        install: Install,
        running: PathBuf,
    }

    fn windows(name: &str, current: &str, previous: Option<&str>) -> Win {
        let dir = Scratch::new(name);
        dir.create();
        let root = dir.path().join("Cursio");
        for version in [US, BEFORE] {
            program(&root.join(version).join("cursio.exe"), 0o755);
        }
        std::fs::write(root.join(win_install::CURRENT), format!("{current}\r\n")).unwrap();
        if let Some(previous) = previous {
            std::fs::write(root.join(win_install::PREVIOUS), format!("{previous}\r\n")).unwrap();
        }
        Win { running: root.join(US).join("cursio.exe"), install: Install::at(root), _dir: dir }
    }

    fn ask_before(_: &Path) -> Result<String, String> {
        Ok(line(BEFORE, 7, Some(1)))
    }

    #[test]
    fn the_build_that_previous_names_is_offered_when_this_one_is_current_and_it_says_it_reads_what_is_saved() {
        let w = windows("back-win-yes", US, Some(BEFORE));
        let back = find_folders(&w.install, &w.running, &facts(Layout::Version(1), Held::Maybe), &ask_before).expect("a way back");
        assert_eq!(back.version, BEFORE);
    }

    #[test]
    fn nothing_is_offered_where_this_is_not_the_current_build_or_no_earlier_build_is_kept() {
        let look = |w: &Win| find_folders(&w.install, &w.running, &facts(Layout::Absent, Held::Nothing), &ask_before).err();
        let w = windows("back-win-other", BEFORE, Some(US));
        assert!(look(&w).is_some_and(|why| why.contains("not the build that is current")), "a start of a build that the pointer does not name");
        let w = windows("back-win-none", US, None);
        assert!(look(&w).is_some_and(|why| why.contains("no earlier build")));
        let w = windows("back-win-same", US, Some(US));
        assert!(look(&w).is_some_and(|why| why.contains("no earlier build")), "going back to this very build is no way back");
        let w = windows("back-win-gone", US, Some(BEFORE));
        std::fs::remove_file(w.install.root().join(BEFORE).join("cursio.exe")).unwrap();
        assert!(look(&w).is_some(), "a build whose program is gone");
        let w = windows("back-win-elsewhere", US, Some(BEFORE));
        let stray = w.install.root().join("elsewhere").join("cursio.exe");
        program(&stray, 0o755);
        assert!(find_folders(&w.install, &stray, &facts(Layout::Absent, Held::Nothing), &ask_before).is_err(), "a program that is in none of the folders of the builds");
        let w = windows("back-win-says", US, Some(BEFORE));
        assert!(find_folders(&w.install, &w.running, &facts(Layout::Absent, Held::Nothing), &|_: &Path| Ok(line("0.1.0-alpha.12", 7, Some(1)))).is_err(), "a folder whose program says it is another build");
        assert!(find_folders(&w.install, &w.running, &facts(Layout::Version(2), Held::Nothing), &ask_before).is_err(), "tabs in a newer layout");
    }

    #[test]
    fn going_back_makes_the_earlier_build_current_keeps_both_folders_and_starts_the_small_program_once() {
        let w = windows("back-win-go", US, Some(BEFORE));
        let back = find_folders(&w.install, &w.running, &facts(Layout::Absent, Held::Nothing), &ask_before).expect("a way back");
        let started = Cell::new(0);
        let start = |install: &Install| {
            assert_eq!(install.current().as_deref(), Some(BEFORE), "the pointer is written before the build is started");
            started.set(started.get() + 1);
            Ok(())
        };
        go_with(&back, &|_: &Path| panic!("a Windows opens no app"), &start).expect("gone back");
        assert_eq!((w.install.current().as_deref(), w.install.previous().as_deref()), (Some(BEFORE), Some(US)), "going back twice is going forward");
        assert!(w.install.exe(US).unwrap().is_file() && w.install.exe(BEFORE).unwrap().is_file(), "no folder is touched");
        assert_eq!(started.get(), 1);
    }

    #[test]
    fn where_the_earlier_build_cannot_be_started_the_pointers_are_as_they_were() {
        let w = windows("back-win-start", US, Some(BEFORE));
        let back = find_folders(&w.install, &w.running, &facts(Layout::Absent, Held::Nothing), &ask_before).expect("a way back");
        let why = go_with(&back, &|_: &Path| Ok(()), &|_: &Install| Err("cursio-launch.exe is not beside the builds".to_string())).expect_err("not started");
        assert!(why.contains("cursio-launch.exe is not beside the builds") && why.contains("earlier version was not started"), "{why}");
        assert_eq!((w.install.current().as_deref(), w.install.previous().as_deref()), (Some(US), Some(BEFORE)), "nothing is left changed behind a card that says it was not");
    }

    #[test]
    fn where_the_pointer_cannot_be_written_nothing_changes_and_nothing_is_started() {
        let w = windows("back-win-write", US, Some(BEFORE));
        let back = find_folders(&w.install, &w.running, &facts(Layout::Absent, Held::Nothing), &ask_before).expect("a way back");
        // A folder where the pointer should be: the write is refused (`atomic_file::write`), and it is the first of the two.
        std::fs::remove_file(w.install.root().join(win_install::CURRENT)).unwrap();
        std::fs::create_dir(w.install.root().join(win_install::CURRENT)).unwrap();
        let started = Cell::new(false);
        let why = go_with(&back, &|_: &Path| Ok(()), &|_: &Install| { started.set(true); Ok(()) }).expect_err("not written");
        assert!(why.contains("could not be made current"), "{why}");
        assert!(!started.get());
        assert_eq!(w.install.previous().as_deref(), Some(BEFORE), "the second pointer is written only after the first");
    }
}
