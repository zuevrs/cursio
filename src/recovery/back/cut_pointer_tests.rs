//! The way back on a Windows where an update or a Setup was cut between its two writes (`previous` first, the pointer after it): `previous` then names the build that is current, and the build that it named until
//! then is on its second line (`win_install::way_back_text`). What is offered after the cut and after a restart, what going back does from it, a start that fails and a pointer that cannot be written. The folders
//! are the test's own, the programs are bytes and nothing is started; a pointer that cannot be written is a folder at its place.

use super::*;
use crate::testkit::scratch::Scratch;
use std::cell::Cell;

const US: &str = "0.1.0-alpha.14";
const BEFORE: &str = "0.1.0-alpha.13";
const OLDEST: &str = "0.1.0-alpha.12";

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

/// The folders of three builds, each with a program, and the two pointers as the texts that are given: what the disk holds after a cut.
struct Win {
    _dir: Scratch,
    install: Install,
    running: PathBuf,
}

fn cut(name: &str, current: &str, previous: Option<String>) -> Win {
    let dir = Scratch::new(name);
    dir.create();
    let root = dir.path().join("Cursio");
    for version in [OLDEST, BEFORE, US] {
        let program = root.join(version).join(win_install::EXE);
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, format!("program {version}")).unwrap();
        runnable(&program);
    }
    std::fs::write(root.join(win_install::CURRENT), current).unwrap();
    if let Some(previous) = previous {
        std::fs::write(root.join(win_install::PREVIOUS), previous).unwrap();
    }
    Win { running: root.join(US).join(win_install::EXE), install: Install::at(root), _dir: dir }
}

/// A switch from this build to a later one that was cut after `previous` and before `current`: both name this build, and the build before it, which was the way back, is on the second line.
fn cut_switch(name: &str) -> Win {
    cut(name, &lines(&[US]), Some(lines(&[US, BEFORE])))
}

fn look(w: &Win) -> Result<Back, String> {
    find_folders(&w.install, &w.running, &facts(), &ask)
}

fn bytes(w: &Win, pointer: &str) -> Option<Vec<u8>> {
    std::fs::read(w.install.root().join(pointer)).ok()
}

fn pointers(w: &Win) -> (Option<String>, Option<String>) {
    (w.install.current(), w.install.previous())
}

#[test]
fn a_cut_between_the_two_writes_still_offers_the_build_before_and_a_restart_offers_it_again() {
    let w = cut_switch("back-cut-offer");
    let back = look(&w).expect("a way back");
    assert_eq!(back.version, BEFORE, "the way back that was kept before the cut");
    assert!(matches!(&back.place, Place::Folders { here, before, .. } if here == US && before == BEFORE), "this build is current and the one before it is gone back to");
    // A restart is a new look at the disk, by an install that has read nothing yet.
    let again = find_folders(&Install::at(w.install.root()), &w.running, &facts(), &ask).expect("the same way back");
    assert_eq!(again.version, BEFORE);
}

#[test]
fn a_new_choice_during_the_probe_before_switching_or_on_a_failed_start_is_never_overwritten() {
    let w = cut_switch("back-cut-changed");
    let previous = w.install.root().join(win_install::PREVIOUS);
    let current = w.install.root().join(win_install::CURRENT);
    // Setup changes only the second line of a cut switch while the program reports its formats.
    let changed = find_folders(&w.install, &w.running, &facts(), &|program| {
        std::fs::write(&previous, lines(&[US, OLDEST])).unwrap();
        ask(program)
    });
    assert!(changed.is_err());
    assert_eq!(pointers(&w), (Some(US.into()), Some(OLDEST.into())));

    let back = look(&w).expect("a new look finds the other build");
    std::fs::write(&current, lines(&[BEFORE])).unwrap();
    let seen = (bytes(&w, win_install::CURRENT), bytes(&w, win_install::PREVIOUS));
    assert!(go_with(&back, &|_| panic!("no app"), &|_| panic!("no start")).is_err());
    assert_eq!((bytes(&w, win_install::CURRENT), bytes(&w, win_install::PREVIOUS)), seen);

    std::fs::write(&current, lines(&[US])).unwrap();
    let back = look(&w).expect("a way back");
    let result = go_with(&back, &|_| panic!("no app"), &|_| {
        std::fs::write(&previous, lines(&[OLDEST])).unwrap();
        std::fs::write(&current, lines(&[BEFORE])).unwrap();
        Err("the launcher could not start".into())
    });
    assert!(result.is_err());
    assert_eq!(pointers(&w), (Some(BEFORE.into()), Some(OLDEST.into())), "keep the new choice after a failed start");
}

#[test]
fn going_back_from_a_cut_goes_to_the_build_before_and_a_start_that_fails_leaves_the_way_back_in_place() {
    let w = cut_switch("back-cut-go");
    let back = look(&w).expect("a way back");
    let why = go_with(&back, &|_: &Path| panic!("a Windows opens no app"), &|_: &Install| Err("cursio-launch.exe is not beside the builds".to_string())).expect_err("not started");
    assert!(why.contains("earlier version was not started"), "{why}");
    assert_eq!(pointers(&w), (Some(US.to_string()), Some(BEFORE.to_string())), "the two pointers are put back with the way back in place");

    // The press that comes again finds the same way back, and is made.
    let again = look(&w).expect("the way back is offered again");
    let started = Cell::new(0);
    let start = |install: &Install| {
        assert_eq!(install.current().as_deref(), Some(BEFORE), "the pointer is written before the build is started");
        started.set(started.get() + 1);
        Ok(())
    };
    go_with(&again, &|_: &Path| panic!("a Windows opens no app"), &start).expect("gone back");
    assert_eq!(pointers(&w), (Some(BEFORE.to_string()), Some(US.to_string())), "going back twice is going forward");
    assert_eq!(started.get(), 1);
}

#[test]
fn where_the_pointer_cannot_be_written_the_cut_keeps_its_way_back_and_it_is_offered_again_once_it_can() {
    let w = cut_switch("back-cut-write");
    let back = look(&w).expect("a way back");
    let before = bytes(&w, win_install::PREVIOUS);
    // A folder where the pointer should be: the write is refused (`atomic_file::write`), and it is the first of the two.
    let pointer = w.install.root().join(win_install::CURRENT);
    std::fs::remove_file(&pointer).unwrap();
    std::fs::create_dir(&pointer).unwrap();
    let started = Cell::new(false);
    let why = go_with(&back, &|_: &Path| Ok(()), &|_: &Install| {
        started.set(true);
        Ok(())
    })
    .expect_err("not written");
    assert!(why.contains("could not be made current"), "{why}");
    assert!(!started.get());
    assert_eq!(bytes(&w, win_install::PREVIOUS), before, "the way back that the cut kept is not touched by a try that fails");

    std::fs::remove_dir(&pointer).unwrap();
    std::fs::write(&pointer, lines(&[US])).unwrap();
    assert_eq!(look(&w).expect("offered again once the pointer can be written").version, BEFORE);
}

#[test]
fn no_way_back_is_made_up_where_the_cut_kept_none_and_a_second_line_is_not_read_beside_another_build() {
    let why = |w: &Win| look(w).err().unwrap_or_default();
    // Nothing on a second line, this build again, no build, or a build that has no folder: the first line is read, and it is this build.
    for (name, previous) in [("none", lines(&[US])), ("same", lines(&[US, US])), ("path", format!("{US}\r\n..\\{BEFORE}\r\n")), ("gone", lines(&[US, "0.1.0-alpha.9"]))] {
        let w = cut(&format!("back-cut-{name}"), &lines(&[US]), Some(previous));
        assert!(why(&w).contains("no earlier build"), "{name}: {}", why(&w));
    }
    // One step back, as always: where the first line is another build than the one that is current, that build is the way back, and nothing before it is offered.
    let w = cut("back-cut-first", &lines(&[US]), Some(lines(&[BEFORE, OLDEST])));
    assert_eq!(look(&w).expect("one step back").version, BEFORE);
    let w = cut("back-cut-other", &lines(&[BEFORE]), Some(lines(&[OLDEST, BEFORE])));
    assert!(why(&w).contains("not the build that is current"), "a start of a build that the pointer does not name: {}", why(&w));
}
