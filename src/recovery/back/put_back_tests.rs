//! The way back on a Windows that is refused a second time: the earlier build cannot be started, and a pointer that a program holds refuses a write while the two pointers are put back as they were. Whichever
//! write is refused, and whether the program lets go at once or holds the pointer on, the two pointers that stand name both builds, so that the build that ran is still named (and is not taken away by the
//! update that comes later) and the way back is still found. It is told from an install that a cut left with the way back on the second line of `previous` (`win_install::way_back_text`) and from one that
//! no cut touched. The folders are the test's own, below a folder with letters of the Cyrillic alphabet in its name; the programs are bytes and nothing is started. A pointer that a program holds is a write
//! that the writer of the test refuses (`back_folders_with`), one write after the other, as a lock of the system would at each of them.

use super::*;
use crate::testkit::scratch::Scratch;
use std::cell::Cell;
use std::collections::BTreeSet;

const US: &str = "0.1.0-alpha.14";
const BEFORE: &str = "0.1.0-alpha.13";
/// The build that a setup was bringing when it was cut: its folder is whole, and no pointer names it.
const NEXT: &str = "0.1.0-alpha.15";
/// A person's folder with the letters of a Cyrillic name in it, which the install stands in (u+041f.. spells it).
const PERSON: &str = "\u{41f}\u{43e}\u{43b}\u{44c}\u{437}\u{43e}\u{432}\u{430}\u{442}\u{435}\u{43b}\u{44c} \u{410}\u{43d}\u{43d}\u{430}";

/// What a build says to `--resume-formats`, as a line.
fn line(version: &str) -> String {
    serde_json::json!({ "format": 1, "wire": 7, "version": version, "build": "a build of the test", "state_version": 1 }).to_string()
}

/// What the program in the folder of a build says: the build of its folder (a program that is bytes is never run).
fn ask(program: &Path) -> Result<String, String> {
    let folder = program.parent().and_then(Path::file_name).and_then(std::ffi::OsStr::to_str).unwrap_or_default();
    Ok(line(folder))
}

fn facts() -> Facts {
    Facts { ours: Formats { version: US.to_string(), wire: 7, layout: Some(1) }, layout: Layout::Absent, held: Held::Nothing }
}

/// A program that can be run, as the disk of a person says of one where a disk has modes: what `find_folders` asks of the program that it offers.
#[cfg(unix)]
fn runnable(program: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755)).expect("a mode for a program of the test");
}

#[cfg(not(unix))]
fn runnable(_program: &Path) {}

/// The text of a pointer that has these builds on its lines.
fn lines(builds: &[&str]) -> String {
    builds.iter().map(|build| format!("{build}\r\n")).collect()
}

/// The folders of three builds, each with a program, and `current` naming the build that runs; `previous` is the text that is given.
struct Win {
    _dir: Scratch,
    install: Install,
    running: PathBuf,
}

fn win(name: &str, previous: &str) -> Win {
    let dir = Scratch::new(name);
    dir.create();
    let root = dir.path().join(PERSON).join("AppData").join("Local").join("Programs").join("Cursio");
    for version in [BEFORE, US, NEXT] {
        let program = root.join(version).join(win_install::EXE);
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, format!("program {version}")).unwrap();
        runnable(&program);
    }
    std::fs::write(root.join(win_install::CURRENT), lines(&[US])).unwrap();
    std::fs::write(root.join(win_install::PREVIOUS), previous).unwrap();
    Win { running: root.join(US).join(win_install::EXE), install: Install::at(root), _dir: dir }
}

fn both(w: &Win) -> (Option<String>, Option<String>) {
    (w.install.current(), w.install.previous())
}

fn named(current: &str, previous: &str) -> (Option<String>, Option<String>) {
    (Some(current.to_string()), Some(previous.to_string()))
}

fn bytes(w: &Win, pointer: &str) -> Option<Vec<u8>> {
    std::fs::read(w.install.root().join(pointer)).ok()
}

fn text(w: &Win, pointer: &str) -> String {
    bytes(w, pointer).map_or_else(|| "none".to_string(), |bytes| String::from_utf8_lossy(&bytes).escape_debug().to_string())
}

/// Whether the two pointers, as the install reads them, name two builds of the three, one of them the one that starts: a pointer that names one build twice forgets the other, which nothing then keeps from being
/// taken away by an update.
fn names_both(pointers: &(Option<String>, Option<String>)) -> bool {
    let (Some(current), Some(previous)) = pointers else { return false };
    BTreeSet::from([current.as_str(), previous.as_str()]) == BTreeSet::from([BEFORE, US])
}

/// What a program that holds a pointer does to the writes that come after the start of the earlier build failed: none is refused, every one from the n-th on is (the program holds it on), or only the n-th is
/// (it lets go at once).
#[derive(Clone, Copy, Debug)]
enum Refused {
    Nothing,
    From(usize),
    Once(usize),
}

/// A way back as `back_folders_with` is given it: the install, the build that runs, the build that is gone back to, the start of that build, and the write of a pointer.
type Goes = dyn Fn(&Install, &str, &str, &dyn Fn(&Install) -> Result<(), String>, &dyn Fn(&Path, &[u8]) -> std::io::Result<()>) -> Result<(), String>;

/// The way back as it was before the pointers were put back in an order of their own: `current` and then `previous`, each as one line, and a write that is refused let go. It is kept here to show what the
/// sweep sees in it (the test of that name below).
fn back_folders_as_it_was(
    install: &Install,
    here: &str,
    before: &str,
    start: &dyn Fn(&Install) -> Result<(), String>,
    write: &dyn Fn(&Path, &[u8]) -> std::io::Result<()>,
) -> Result<(), String> {
    let point = |name: &str, version: &str| write(&install.root().join(name), win_install::pointer_text(version).expect("the name of a build's folder").as_bytes());
    point(win_install::CURRENT, before).map_err(|error| error.to_string())?;
    let _ = point(win_install::PREVIOUS, here);
    start(install).inspect_err(|_| {
        let _ = point(win_install::CURRENT, here);
        let _ = point(win_install::PREVIOUS, before);
    })
}

/// The way back from this build to the earlier one (`goes`), where the small program cannot be started and the writes after that are refused as `refused` says. What the call said, and whether a write was refused.
fn go_and_fail(w: &Win, refused: Refused, goes: &Goes) -> (Result<(), String>, bool) {
    let (started, made, said_no) = (Cell::new(false), Cell::new(0usize), Cell::new(false));
    let start = |_: &Install| -> Result<(), String> {
        started.set(true);
        Err("cursio-launch.exe is not beside the builds".to_string())
    };
    let write = |path: &Path, bytes: &[u8]| -> std::io::Result<()> {
        if started.get() {
            made.set(made.get() + 1);
            let no = match refused {
                Refused::Nothing => false,
                Refused::From(n) => made.get() >= n,
                Refused::Once(n) => made.get() == n,
            };
            if no {
                said_no.set(true);
                return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "another program holds it"));
            }
        }
        crate::atomic_file::write(path, bytes, crate::atomic_file::Mode::Usual)
    };
    let back = find_folders(&w.install, &w.running, &facts(), &ask).expect("a way back");
    assert_eq!(back.version, BEFORE);
    let Place::Folders { here, before, .. } = &back.place else { panic!("a Windows keeps its builds in folders") };
    (goes(&w.install, here.as_str(), before.as_str(), &start, &write), said_no.get())
}

#[test]
fn what_the_put_back_that_took_the_way_back_away_left_is_told_from_the_pointers_that_keep_it() {
    // The two pointers as an order that wrote `current` and then `previous` left them when the second write was refused, and when the first was and the second was not: one build twice.
    for (current, previous) in [(US, lines(&[US])), (BEFORE, lines(&[BEFORE]))] {
        let w = win("put-back-old-order", &previous);
        std::fs::write(w.install.root().join(win_install::CURRENT), lines(&[current])).unwrap();
        assert!(!names_both(&both(&w)), "current {current}, previous {previous:?}");
    }
    // The pointers that the put back leaves where it stops: the earlier build current and this one the way forward, or this one current and the earlier one on the second line of `previous`.
    for (current, previous) in [(BEFORE, lines(&[US])), (BEFORE, lines(&[US, BEFORE])), (US, lines(&[US, BEFORE])), (US, lines(&[BEFORE]))] {
        let w = win("put-back-kept", &previous);
        std::fs::write(w.install.root().join(win_install::CURRENT), lines(&[current])).unwrap();
        assert!(names_both(&both(&w)), "current {current}, previous {previous:?}: {:?}", both(&w));
    }
}

#[test]
fn a_start_that_fails_and_a_write_that_is_refused_while_the_pointers_are_put_back_leave_both_builds_named_and_none_taken_away() {
    for (state, previous) in [("whole", lines(&[BEFORE])), ("cut", lines(&[US, BEFORE]))] {
        for refused in [Refused::Nothing, Refused::From(1), Refused::From(2), Refused::From(3), Refused::Once(1), Refused::Once(2), Refused::Once(3)] {
            let w = win(&format!("put-back-{state}"), &previous);
            let (said, no) = go_and_fail(&w, refused, &back_folders_with);
            let said = said.expect_err("the earlier build was not started");
            assert!(said.contains("earlier version was not started") && said.contains("cursio-launch.exe is not beside the builds"), "{state}, {refused:?}: {said}");
            assert!(names_both(&both(&w)), "{state}, {refused:?}: {:?} (current: {}, previous: {})", both(&w), text(&w, win_install::CURRENT), text(&w, win_install::PREVIOUS));
            assert_eq!(w.install.versions().len(), 3, "{state}, {refused:?}: every folder of a build is whole, and none is taken away");
            if !no {
                // No write was refused: what was put back is what stood, as one line in each pointer, whether or not a cut had left the way back on a second line.
                assert_eq!(both(&w), named(US, BEFORE), "{state}, {refused:?}");
                assert_eq!((bytes(&w, win_install::CURRENT), bytes(&w, win_install::PREVIOUS)), (Some(lines(&[US]).into_bytes()), Some(lines(&[BEFORE]).into_bytes())), "{state}, {refused:?}");
            }
        }
    }
}

/// The same sweep over the order that put the pointers back before (`back_folders_as_it_was`): a refused write at the second of its two writes leaves the build that ran named twice, and a refused write at the
/// first leaves the earlier build named twice, from a whole install and from a cut one alike. It shows that the sweep sees what the order did, and that what is asked of it above is not asked of nothing.
#[test]
fn the_order_that_put_the_pointers_back_before_is_seen_by_the_sweep_as_one_build_named_twice_and_the_other_forgotten() {
    for (state, previous) in [("whole", lines(&[BEFORE])), ("cut", lines(&[US, BEFORE]))] {
        for refused in [Refused::From(1), Refused::From(2), Refused::From(3), Refused::Once(1), Refused::Once(2), Refused::Once(3)] {
            let w = win(&format!("put-back-as-it-was-{state}"), &previous);
            go_and_fail(&w, refused, &back_folders_as_it_was).0.expect_err("the earlier build was not started");
            let (expected, names_both_builds) = match refused {
                // Neither write went through: the pointer stands on the earlier build and `previous` names this one.
                Refused::From(1) => (named(BEFORE, US), true),
                // The first went through and the second was refused: this build is current, and `previous` names it as well.
                Refused::From(2) | Refused::Once(2) => (named(US, US), false),
                // The first was refused and the second went through: the earlier build is current, and `previous` names it as well.
                Refused::Once(1) => (named(BEFORE, BEFORE), false),
                // The order has two writes only: the third is never asked for, and what stood is put back.
                Refused::From(3) | Refused::Once(3) | Refused::Nothing => (named(US, BEFORE), true),
                Refused::From(_) | Refused::Once(_) => panic!("the sweep asks for the first three writes: {refused:?}"),
            };
            assert_eq!(both(&w), expected, "{state}, {refused:?}");
            assert_eq!(names_both(&both(&w)), names_both_builds, "{state}, {refused:?}");
        }
    }
}

/// A file that another program has open: it may be read, and not be written, replaced, renamed or taken away. It is let go when this is dropped.
#[cfg(windows)]
fn held(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new().read(true).share_mode(1).open(path).unwrap()
}

#[cfg(windows)]
#[test]
fn a_pointer_that_a_program_holds_while_the_pointers_are_put_back_is_refused_by_the_system_and_leaves_both_builds_named() {
    for (state, previous) in [("whole", lines(&[BEFORE])), ("cut", lines(&[US, BEFORE]))] {
        let w = win(&format!("put-back-held-{state}"), &previous);
        let back = find_folders(&w.install, &w.running, &facts(), &ask).expect("a way back");
        let lock = std::cell::RefCell::new(None);
        let said = go_with(&back, &|_: &Path| panic!("a Windows opens no app"), &|install: &Install| {
            // The earlier build is current, and `previous` names this one; the program that holds `previous` comes while the start fails.
            assert_eq!(install.current().as_deref(), Some(BEFORE), "{state}: the pointer is written before the build is started");
            *lock.borrow_mut() = Some(held(&install.root().join(win_install::PREVIOUS)));
            Err("cursio-launch.exe is not beside the builds".to_string())
        })
        .expect_err("not started");
        assert!(said.contains("earlier version was not started"), "{state}: {said}");
        // The system refused the put back at the first pointer it wrote, and what stands names both builds, as it reads while the program holds it and once it lets go.
        assert_eq!(both(&w), named(BEFORE, US), "{state}: held");
        drop(lock.take());
        assert_eq!(both(&w), named(BEFORE, US), "{state}: let go");
        assert_eq!(w.install.versions().len(), 3, "{state}: no build was taken away");
        // The card that comes after it is told that this build is not current: the way back from the earlier build is not the way to this one.
        assert!(find_folders(&w.install, &w.running, &facts(), &ask).err().is_some_and(|why| why.contains("not the build that is current")), "{state}");
    }
}

#[cfg(windows)]
#[test]
fn a_press_that_the_system_refuses_because_a_program_holds_the_pointer_is_refused_again_on_the_retry_and_goes_through_once_it_lets_go() {
    for (state, previous) in [("whole", lines(&[BEFORE])), ("cut", lines(&[US, BEFORE]))] {
        let w = win(&format!("put-back-retry-{state}"), &previous);
        let (current, kept) = (bytes(&w, win_install::CURRENT), bytes(&w, win_install::PREVIOUS));
        let lock = held(&w.install.root().join(win_install::CURRENT));
        // The card offers the way back each time it is looked for (the pointer may be read while it is held), and each press is refused before anything is written or started.
        for press in 1..=2 {
            let back = find_folders(&w.install, &w.running, &facts(), &ask).unwrap_or_else(|why| panic!("{state}, press {press}: {why}"));
            let why = go_with(&back, &|_: &Path| panic!("a Windows opens no app"), &|_: &Install| panic!("a build is not started where its pointer was not written")).expect_err("refused");
            assert!(why.contains("could not be made current"), "{state}, press {press}: {why}");
        }
        assert_eq!((bytes(&w, win_install::CURRENT), bytes(&w, win_install::PREVIOUS)), (current, kept), "{state}: nothing was written");
        assert_eq!(w.install.current().as_deref(), Some(US), "{state}: the build that ran still starts");
        drop(lock);
        let back = find_folders(&w.install, &w.running, &facts(), &ask).expect("offered once the program lets go");
        let started = Cell::new(0);
        go_with(&back, &|_: &Path| panic!("a Windows opens no app"), &|install: &Install| {
            assert_eq!(install.current().as_deref(), Some(BEFORE), "{state}: the pointer is written before the build is started");
            started.set(started.get() + 1);
            Ok(())
        })
        .expect("gone back");
        assert_eq!((both(&w), started.get()), (named(BEFORE, US), 1), "{state}");
    }
}

#[test]
fn a_try_that_comes_again_after_the_refusals_finds_the_way_back_where_the_pointer_still_names_this_build_and_the_earlier_build_current_where_it_does_not() {
    for (state, previous) in [("whole", lines(&[BEFORE])), ("cut", lines(&[US, BEFORE]))] {
        for refused in [Refused::From(1), Refused::From(2), Refused::From(3), Refused::Once(1), Refused::Once(2), Refused::Once(3)] {
            let w = win(&format!("put-back-again-{state}"), &previous);
            let (_, no) = go_and_fail(&w, refused, &back_folders_with);
            assert!(no, "{state}, {refused:?}: a write was refused");
            let started = Cell::new(0);
            match find_folders(&w.install, &w.running, &facts(), &ask) {
                // This build is current still, and the way back is the earlier build, which the second line of `previous` kept where `previous` had been written over: the press goes through.
                Ok(back) => {
                    assert_eq!(w.install.current().as_deref(), Some(US), "{state}, {refused:?}");
                    go_with(&back, &|_: &Path| panic!("a Windows opens no app"), &|install: &Install| {
                        assert_eq!(install.current().as_deref(), Some(BEFORE), "the pointer is written before the build is started");
                        started.set(started.get() + 1);
                        Ok(())
                    })
                    .expect("gone back");
                    assert_eq!((both(&w), started.get()), (named(BEFORE, US), 1), "{state}, {refused:?}: going back twice is going forward");
                }
                // The pointer names the earlier build, as the refusal left it: no way back from this build is offered, and the next start is the earlier build, which has its program.
                Err(why) => {
                    assert!(why.contains("not the build that is current"), "{state}, {refused:?}: {why}");
                    assert_eq!(both(&w), named(BEFORE, US), "{state}, {refused:?}");
                }
            }
        }
    }
}
