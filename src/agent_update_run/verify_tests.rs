//! What an update came to is checked against copies of the agent that stand in folders of the test's own (`testkit::fake_update`): the line is the card's own, `claude update`, run by a plain `sh` with
//! the folders of the test on its PATH, and what it does is a few lines of shell that the test wrote. No program of a vendor and none of the person's is started, nothing is fetched, and the PATH of
//! this process is never changed.

use super::*;
use crate::testkit::fake_update::{self, Computer, Install};
use crate::update_check::agents::read_after_update;
use crate::vendors::VendorId;

/// A time that an update that must end by itself is given, so that a busy machine does not make it a failure of the test.
const AMPLE: Duration = Duration::from_secs(60);

/// The line that the card of Claude Code updates it with.
fn card_line() -> &'static str {
    VendorId::Claude.spec().update_line.expect("Claude Code has a line that updates it")
}

/// The press of `Update` for the agent when these copies stand on the PATH in this order, the row showed `before` and the line is given `within`.
fn press(installs: &[&Install], before: &str, within: Duration) -> State {
    let folders: Vec<&Path> = installs.iter().map(|install| install.folder()).collect();
    let dirs: Vec<PathBuf> = folders.iter().map(|folder| folder.to_path_buf()).collect();
    in_place(&fake_update::way(&folders, within), VendorId::Claude, card_line(), &dirs, Some(before))
}

fn same(one: &Path, other: &Path) -> bool {
    crate::agents::copies::same_file(one, other)
}

/// Whether the program that stands for `installs`' first copy is the one that the window launches when `installs` are the places.
fn launched(installs: &[&Install]) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = installs.iter().map(|install| install.folder().to_path_buf()).collect();
    crate::agents::find("claude", &dirs)
}

/// How many lines the file has: what a line that counts its runs says of how many times it ran.
fn runs(file: &Path) -> usize {
    std::fs::read_to_string(file).map_or(0, |text| text.lines().count())
}

/// The number that a line wrote of a program that it started, waited for where the machine is slow.
fn number_in(file: &Path) -> i32 {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    loop {
        if let Some(number) = std::fs::read_to_string(file).ok().and_then(|text| text.trim().parse().ok()) {
            return number;
        }
        assert!(Instant::now() < until, "the line did not say the number of a program that it started");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn is_gone(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process exists.
    let found = unsafe { libc::kill(pid, 0) };
    found != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

/// Whether the program with this number goes within the time that a machine is given to end one.
fn goes(pid: i32) -> bool {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while !is_gone(pid) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    is_gone(pid)
}

// What the version says after a line that ended well, and where it is read.

#[test]
fn a_line_that_changes_the_copy_where_it_stands_is_done_and_the_copy_stays_the_one_that_runs() {
    // The program of the copy is never written (its size and its time stay what they were, as a launcher's do): only what it says changes, so the version is read from the program and not from what
    // was kept of the file.
    let computer = Computer::new("verify-in-place");
    let (old, other) = (computer.install("old", "2.1.2"), computer.install("other", "2.1.2"));
    old.on_update("echo 2.1.9 > \"$here/version\"");
    assert_eq!(press(&[&old, &other], "2.1.2", AMPLE), State::Done { now: "2.1.9".into() });
    assert!(same(&launched(&[&old, &other]).expect("a copy is found"), old.program()), "it is read from, and still started from, the copy that was first");
    assert_eq!(fake_update::forgotten().len(), 1, "what was kept of the version of the copy that was updated is let go of, and of no other");
}

#[test]
fn a_line_that_puts_a_new_file_in_the_place_of_the_program_is_done_too() {
    let computer = Computer::new("verify-replaced");
    let old = computer.install("old", "2.1.2");
    old.on_update(
        r#"printf '#!/bin/sh\necho "2.1.9 (Claude Code)"\n' > "$here/claude.next"
chmod 755 "$here/claude.next"
mv "$here/claude.next" "$here/claude"
"#,
    );
    assert_eq!(press(&[&old], "2.1.2", AMPLE), State::Done { now: "2.1.9".into() });
}

#[test]
fn a_line_that_takes_the_program_away_is_read_where_the_agent_stands_now_and_that_is_what_the_window_launches() {
    // An update that moves the agent (a migration to another kind of install) leaves no program at the old place: the version that the row says is the one of the copy that is found now.
    let computer = Computer::new("verify-moved");
    let (old, moved) = (computer.install("old", "2.1.2"), computer.install("moved", "2.1.9"));
    old.on_update("rm \"$here/claude\"");
    assert_eq!(press(&[&old, &moved], "2.1.2", AMPLE), State::Done { now: "2.1.9".into() });
    assert!(same(&launched(&[&old, &moved]).expect("the agent is found"), moved.program()), "the version that the row said is the one of the program that the next start runs");
}

// The old copy is still first and another copy was updated.

#[test]
fn a_line_that_updated_another_copy_is_told_so_with_both_places_and_both_versions() {
    let computer = Computer::new("verify-alternate");
    let (old, new) = (computer.install("old", "2.1.2"), computer.install("new", "2.1.2"));
    old.on_update(&format!("echo 2.1.9 > \"{}\"", new.folder().join("version").display()));
    let came = press(&[&old, &new], "2.1.2", AMPLE);
    let State::Stayed { still, elsewhere: Some(other) } = &came else { panic!("the line ended well and the copy that runs stayed: {came:?}") };
    assert_eq!((still.as_str(), other.now.as_str()), ("2.1.2", "2.1.9"));
    assert!(same(&other.first, old.program()) && same(&other.at, new.program()), "{other:?}");
    // The row says both versions, and the notice both places: what the person is to do is told where each copy stands.
    let row = came.sentence().expect("a state that ended has its sentence");
    assert!(row.contains("2.1.2") && row.contains("2.1.9"), "{row}");
    let notice = elsewhere_details(still, other);
    assert!(notice.contains(&old.folder().display().to_string()) && notice.contains(&new.folder().display().to_string()), "{notice}");
    // It is still the first copy that is launched, as the row says, and the line is told to be the Terminal's: it is kept as one that left the copy where it was.
    assert!(same(&launched(&[&old, &new]).expect("a copy is found"), old.program()));
    assert!(came.needs_the_person());
}

#[test]
fn what_was_kept_of_the_version_of_each_copy_that_was_looked_at_is_let_go_of() {
    let computer = Computer::new("verify-forgotten");
    let (old, new) = (computer.install("old", "2.1.2"), computer.install("new", "2.1.2"));
    old.on_update(&format!("echo 2.1.9 > \"{}\"", new.folder().join("version").display()));
    press(&[&old, &new], "2.1.2", AMPLE);
    let forgotten = fake_update::forgotten();
    assert!(forgotten.iter().any(|program| same(program, old.program())), "the copy that ran: {forgotten:?}");
    assert!(forgotten.iter().any(|program| same(program, new.program())), "the copy that was looked at: {forgotten:?}");
}

#[test]
fn an_other_copy_that_is_not_newer_makes_no_mismatch() {
    let computer = Computer::new("verify-alternate-older");
    let (old, new) = (computer.install("old", "2.1.2"), computer.install("new", "2.1.0"));
    assert_eq!(press(&[&old, &new], "2.1.2", AMPLE), State::Stayed { still: "2.1.2".into(), elsewhere: None });
}

#[test]
fn a_line_that_failed_is_not_followed_by_a_look_at_the_other_copies() {
    let computer = Computer::new("verify-failed-alternate");
    let (old, new) = (computer.install("old", "2.1.2"), computer.install("new", "2.1.9"));
    old.on_update("echo 'npm error code E404'\nexit 1\n");
    assert!(matches!(press(&[&old, &new], "2.1.2", AMPLE), State::Failed { .. }));
    assert!(!fake_update::forgotten().iter().any(|program| same(program, new.program())), "the other copy was not asked");
}

#[test]
fn the_report_of_a_mismatch_moves_nothing_and_leaves_the_path_as_it_was() {
    let computer = Computer::new("verify-nothing-moved");
    let (old, new) = (computer.install("old", "2.1.2"), computer.install("new", "2.1.2"));
    old.on_update(&format!("echo 2.1.9 > \"{}\"", new.folder().join("version").display()));
    let stamp = |install: &Install| {
        let meta = std::fs::metadata(install.program()).expect("the program is there");
        (meta.len(), meta.modified().expect("it says when it changed"))
    };
    let (path, before) = (std::env::var_os("PATH"), (stamp(&old), stamp(&new)));
    let came = press(&[&old, &new], "2.1.2", AMPLE);
    assert!(matches!(&came, State::Stayed { elsewhere: Some(_), .. }), "{came:?}");
    assert_eq!(std::env::var_os("PATH"), path, "the PATH of the process is not touched");
    assert_eq!((stamp(&old), stamp(&new)), before, "no program was written, moved or taken away");
    assert!(old.program().exists() && new.program().exists());
}

// A line that failed, a line that changed nothing and a version that cannot be read are three ends, and each says which.

#[test]
fn a_failed_line_an_unchanged_version_and_a_version_that_cannot_be_read_are_three_different_ends() {
    let computer = Computer::new("verify-three-ends");
    let (broken, same_still, unread) = (computer.install("broken", "2.1.2"), computer.install("same", "2.1.2"), computer.install("unread", "2.1.2"));
    broken.on_update("echo 'npm error code E404'\necho 'npm error 404 No match found for version 2.1.9'\nexit 1\n");
    unread.on_update("rm \"$here/version\"");
    let (failed, unchanged, unreadable) = (press(&[&broken], "2.1.2", AMPLE), press(&[&same_still], "2.1.2", AMPLE), press(&[&unread], "2.1.2", AMPLE));
    // The line that failed says why in the agent's own words, and it is not said to have left the version unread.
    let State::Failed { why } = &failed else { panic!("a line that exits with an error failed: {failed:?}") };
    assert!(why.contains("404"), "{why}");
    assert!(!why.ends_with(crate::update_check::agents::FAILED), "the program was not asked for its version at all: {why}");
    // The line that ended well and changed nothing is the one that stayed, and it is the only one that is kept as a version that the line cannot take.
    assert_eq!(unchanged, State::Stayed { still: "2.1.2".into(), elsewhere: None });
    // The line that ended well and left a program that says no version is a failure of the reading, and says so.
    let State::Failed { why } = &unreadable else { panic!("a version that cannot be read is no version that stayed: {unreadable:?}") };
    assert!(why.ends_with(crate::update_check::agents::FAILED), "the reading is what failed: {why}");
    assert!(failed.needs_the_person() && unchanged.needs_the_person() && unreadable.needs_the_person(), "none of the three is a row that can be left as it is");
}

// No hang, no background retry.

#[test]
fn a_line_that_never_ends_is_ended_at_its_time_with_all_it_started_and_is_not_run_again() {
    let computer = Computer::new("verify-hang");
    let old = computer.install("old", "2.1.2");
    let (child, attempts) = (old.folder().join("child"), old.folder().join("attempts"));
    old.on_update(&format!("echo run >> \"{}\"\nsleep 120 &\necho $! > \"{}\"\nwait\n", attempts.display(), child.display()));
    let began = Instant::now();
    assert_eq!(press(&[&old], "2.1.2", crate::testkit::slack_for(Duration::from_millis(1500))), State::NeedsTerminal(Needs::Time));
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(30)), "the line was ended, not waited for");
    assert!(goes(number_in(&child)), "the program that the line started is still running");
    // Nothing runs the line again: not the window, and not what the line left behind.
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(runs(&attempts), 1);
}

#[test]
fn a_line_that_ignores_the_hang_up_is_ended_by_force_and_does_not_hold_the_row() {
    let computer = Computer::new("verify-hang-up-ignored");
    let old = computer.install("old", "2.1.2");
    let (child, attempts) = (old.folder().join("child"), old.folder().join("attempts"));
    old.on_update(&format!("trap '' HUP\necho run >> \"{}\"\nsleep 120 &\necho $! > \"{}\"\nwait\n", attempts.display(), child.display()));
    let began = Instant::now();
    assert_eq!(press(&[&old], "2.1.2", crate::testkit::slack_for(Duration::from_millis(1500))), State::NeedsTerminal(Needs::Time));
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(30)), "the grace of a hang-up is a moment and not the whole wait of the line");
    assert!(goes(number_in(&child)), "the program that ignored the hang-up was ended by force");
    assert_eq!(runs(&attempts), 1);
}

#[test]
fn what_a_good_line_left_running_in_the_background_is_ended_with_it_and_tries_nothing_again() {
    let computer = Computer::new("verify-background-retry");
    let old = computer.install("old", "2.1.2");
    let attempts = old.folder().join("attempts");
    old.on_update(&format!("( while :; do echo run >> \"{}\"; sleep 0.2; done ) &\necho 2.1.9 > \"$here/version\"\n", attempts.display()));
    assert_eq!(press(&[&old], "2.1.2", AMPLE), State::Done { now: "2.1.9".into() });
    let counted = runs(&attempts);
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(runs(&attempts), counted, "what the line started to try again went with the line");
}

// A tab that Cursio followed: the reading that ends it lets go of what was kept of the version when it finds another one, as the line that Cursio ran itself does.

#[test]
fn the_reading_that_ends_a_followed_tab_lets_go_of_the_kept_version_only_where_it_found_another_one() {
    let computer = Computer::new("verify-tab-reading");
    let old = computer.install("old", "2.1.2");
    let dirs = [old.folder().to_path_buf()];
    assert_eq!(read_after_update(VendorId::Claude, &dirs, Some("2.1.2"), &[]), Ok("2.1.2".to_string()));
    assert!(fake_update::forgotten().is_empty(), "the version is the one that it was: nothing is known to have been changed");
    // The program is not written (its size and its time stay what they were, as a launcher's do): only what it says changes.
    old.says("2.1.9");
    assert_eq!(read_after_update(VendorId::Claude, &dirs, Some("2.1.2"), &[]), Ok("2.1.9".to_string()));
    let forgotten = fake_update::forgotten();
    assert!(forgotten.len() == 1 && same(&forgotten[0], old.program()), "{forgotten:?}");
}

#[test]
fn a_reading_that_finds_no_version_lets_go_of_nothing() {
    let computer = Computer::new("verify-tab-reading-unread");
    let old = computer.install("old", "2.1.2");
    let dirs = [old.folder().to_path_buf()];
    std::fs::remove_file(old.folder().join("version")).expect("the version of a stand-in copy goes");
    assert!(read_after_update(VendorId::Claude, &dirs, Some("2.1.2"), &[]).is_err());
    assert!(fake_update::forgotten().is_empty());
}

#[test]
fn omp_update_reread_and_fresh_lookup_agree_and_an_explicit_line_wins() {
    use crate::update_check::thread_program::{CHOICE_DIR, preferred};
    let computer = Computer::new("omp-two-programs");
    let dirs = [computer.root().join("old"), computer.root().join("new")];
    let [old, new] = dirs.each_ref().map(|dir| dir.join("omp"));
    for (folder, version) in dirs.iter().zip(["18.6.1", "19.4.9"]) {
        std::fs::create_dir(folder).unwrap();
        crate::testkit::stage::executable(&folder.join("omp"), format!("#!/bin/sh\ncase \"$1\" in\n--version) echo {version} ;;\nupdate) exit 0 ;;\n*) exit 1 ;;\nesac\n"));
    }
    let way = fake_update::way(&[dirs[0].as_path(), dirs[1].as_path()], AMPLE);
    let agent = VendorId::Omp;
    CHOICE_DIR.with(|dir| dir.replace(Some(computer.root().to_path_buf())));
    let own = vec![old.to_str().unwrap().to_owned(), "--mode".into(), "rpc".into()];
    assert_eq!(crate::agents::find("omp", &dirs), Some(old.clone()));
    assert_eq!(read_after_update(agent, &dirs, Some("18.6.1"), &own), Ok("18.6.1".into()));
    assert_eq!(preferred("omp", &dirs), None);
    let result = in_place(&way, agent, "omp update", &dirs, Some("18.6.1"));
    assert!(matches!(result, State::Done { ref now } if now == "19.4.9"), "{result:?}");
    assert_eq!(preferred("omp", &dirs), Some(new.clone()));
    assert_eq!(preferred("omp", &dirs[..1]), None);
    assert_eq!(crate::agents::on_path(old.to_str().unwrap()), old);
    // A second press measures the recovered launcher even with the original stale row.
    assert!(matches!(in_place(&way, agent, "omp update", &dirs, Some("18.6.1")), State::Stayed { still, .. } if still == "19.4.9"));
    assert!(matches!(in_place(&way.clone().with_line(own.clone()), agent, "omp update", &dirs, Some("19.4.9")), State::Stayed { still, .. } if still == "18.6.1"));
    assert_eq!(preferred("omp", &dirs), Some(new.clone()));
    assert_eq!(crate::agents::find("omp", &dirs), Some(new));
    assert_eq!(read_after_update(agent, &dirs, Some("18.6.1"), &[]), Ok("19.4.9".into()));
    assert_eq!(read_after_update(agent, &dirs, Some("18.6.1"), &own), Err(crate::update_check::agents::OTHER_COPY.into()));
    CHOICE_DIR.with(|dir| dir.replace(None));
}

#[test]
fn a_terminal_update_can_recover_the_second_omp_without_a_button_press() {
    use crate::update_check::thread_program::CHOICE_DIR;
    let computer = Computer::new("omp-tab");
    let dirs = [computer.root().join("one"), computer.root().join("two")];
    for (folder, version) in dirs.iter().zip(["18.6.1", "19.2.0"]) {
        std::fs::create_dir(folder).unwrap();
        crate::testkit::stage::executable(&folder.join("omp"), format!("#!/bin/sh\necho {version}\n"));
    }
    CHOICE_DIR.with(|dir| dir.replace(Some(computer.root().to_path_buf())));
    assert_eq!(read_after_update(VendorId::Omp, &dirs, Some("18.6.1"), &[]), Ok("19.2.0".into()));
    assert_eq!(crate::agents::find("omp", &dirs), Some(dirs[1].join("omp")));
    CHOICE_DIR.with(|dir| dir.replace(None));
}

#[test]
fn pinned_omp_is_measured_before_each_attempt_even_when_the_row_is_stale() {
    let computer = Computer::new("omp-pinned");
    let dirs = [computer.root().join("shadow"), computer.root().join("my $copy")];
    let [shadow, own] = dirs.each_ref().map(|dir| dir.join("omp"));
    for dir in &dirs {
        std::fs::create_dir(dir).unwrap();
    }
    crate::testkit::stage::executable(&shadow, "#!/bin/sh
case $1 in --version) echo 18.6.1 ;; *) exit 3 ;; esac
".to_string());
    let way = fake_update::way(&[&dirs[0], &dirs[1]], AMPLE).with_line(vec![own.to_str().unwrap().into(), "--mode".into(), "rpc".into()]);
    let press = || in_place(&way, VendorId::Omp, "omp update", &dirs, Some("18.6.1"));
    assert!(!matches!(press(), State::Done { .. }));
    let script = |action: &str| {
        crate::testkit::stage::executable(&own, format!(r#"#!/bin/sh
cd "${{0%/*}}" || exit 1
case "$1" in
--version) read version < version && echo "$version" ;;
update) {action} ;;
*) exit 2 ;;
esac
"#));
    };
    std::fs::write(dirs[1].join("version"), "19.4.8\n").unwrap();
    script("exit 1");
    assert!(matches!(press(), State::Failed { .. }));
    script("echo 19.4.9 > version");
    assert_eq!(press(), State::Done { now: "19.4.9".into() });
    assert!(matches!(press(), State::Stayed { still, .. } if still == "19.4.9"));
    // A repeated Settings offer and a Terminal reading both use the pin.
    // The stand-in will fail if the installer is started a second time.
    script("exit 3");
    assert_eq!(super::in_place::for_offer(&way, VendorId::Omp, "omp update", &dirs, Some("18.6.1"), Some("19.4.9")),
        State::Done { now: "19.4.9".into() });
    assert_eq!(super::in_place::terminal_version(VendorId::Omp, &dirs, None, way.line()), Ok("19.4.9".into()));
    std::fs::remove_file(own).unwrap();
    assert!(super::in_place::terminal_version(VendorId::Omp, &dirs, None, way.line()).is_err());
    assert_eq!(crate::agents::find("omp", &dirs), Some(shadow));
}

#[test]
fn omp_second_prefix_changes_only_after_success_and_survives_retry() {
    use crate::update_check::thread_program::{CHOICE_DIR, preferred};
    let computer = Computer::new("omp-retry");
    let dirs = [computer.root().join("old prefix"), computer.root().join("new prefix")];
    let [old, new] = dirs.each_ref().map(|dir| dir.join("omp"));
    for dir in &dirs {
        std::fs::create_dir(dir).unwrap();
        std::fs::write(dir.join("version"), "18.6.1\n").unwrap();
        crate::testkit::stage::executable(&dir.join("omp"), r#"#!/bin/sh
cd "${0%/*}" || exit 1
case "$1" in
--version) read version < version && echo "$version" ;;
session)
    read version < version || exit 1
    echo "$version"
    read request && echo "$version" ;;
update)
    if [ -f fail ]; then exit 1; fi
    if [ -f regress ]; then echo 18.6.1 > version; exit 0; fi
    echo 19.4.9 > "../new prefix/version" ;;
*) exit 2 ;;
esac
"#.to_string());
    }
    CHOICE_DIR.with(|dir| dir.replace(Some(computer.root().to_path_buf())));
    let way = fake_update::way(&[&dirs[1], &dirs[0]], AMPLE);
    let press = || in_place(&way, VendorId::Omp, "omp update", &dirs, Some("18.6.1"));
    let session = || std::process::Command::new(crate::agents::find("omp", &dirs).unwrap())
        .arg("--version").output().unwrap().stdout;
    use std::io::{BufRead, Write};
    use std::process::{Command, Stdio};
    let mut open = Command::new(crate::agents::find("omp", &dirs).unwrap())
        .arg("session").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut replies = std::io::BufReader::new(open.stdout.take().unwrap()).lines();
    assert_eq!(replies.next().unwrap().unwrap(), "18.6.1");
    std::fs::write(dirs[0].join("fail"), []).unwrap();
    assert!(matches!(press(), State::Failed { .. }));
    assert_eq!(crate::agents::find("omp", &dirs), Some(old));
    assert_eq!(preferred("omp", &dirs), None);
    std::fs::remove_file(dirs[0].join("fail")).unwrap();
    assert_eq!(press(), State::Done { now: "19.4.9".into() });
    assert_eq!(preferred("omp", &dirs), Some(new));
    assert_eq!(preferred("claude", &dirs), None);
    assert_eq!(crate::agents::find("omp", &dirs), Some(dirs[1].join("omp")));
    assert_eq!(session(), b"19.4.9\n");
    open.stdin.take().unwrap().write_all(b"version\n").unwrap();
    assert_eq!(replies.next().unwrap().unwrap(), "18.6.1");
    assert!(open.wait().unwrap().success());
    std::fs::write(dirs[1].join("regress"), []).unwrap();
    assert!(matches!(press(), State::Failed { .. }));
    std::fs::remove_file(dirs[1].join("regress")).unwrap();
    assert_eq!(press(), State::Done { now: "19.4.9".into() });
    CHOICE_DIR.with(|dir| dir.replace(None));
}

#[test]
fn omp_failed_launch_probe_restores_the_previous_choice() {
    use crate::update_check::thread_program::{CHOICE_DIR, preferred, recover};
    let computer = Computer::new("omp-restore");
    let dirs = [computer.root().join("old"), computer.root().join("candidate")];
    let [old, candidate] = dirs.each_ref().map(|dir| dir.join("omp"));
    for dir in &dirs {
        std::fs::create_dir(dir).unwrap();
    }
    crate::testkit::stage::executable(&old, "#!/bin/sh\necho 18.6.1\n".to_string());
    crate::testkit::stage::executable(&candidate, r#"#!/bin/sh
cd "${0%/*}" || exit 1
[ "$1" = --version ] || exit 2
if [ -f twice ]; then exit 3; fi
if [ -f once ]; then echo 2 > twice; fi
echo 1 > once
echo 19.4.9
"#.to_string());
    CHOICE_DIR.with(|dir| dir.replace(Some(computer.root().to_path_buf())));
    let file = computer.root().join("updated-omp.json");
    let original = serde_json::to_vec(&old).unwrap();
    std::fs::write(&file, &original).unwrap();
    let retry = || recover(VendorId::Omp, &dirs, &[], &old, "18.6.1");
    assert_eq!(retry(), None);
    assert_eq!(std::fs::read(&file).unwrap(), original);
    assert_eq!(preferred("omp", &dirs), Some(old.clone()));
    for marker in ["once", "twice"] {
        std::fs::remove_file(dirs[1].join(marker)).unwrap();
    }
    std::fs::remove_file(&file).unwrap();
    assert_eq!(retry(), None);
    assert!(!file.exists());
    crate::testkit::stage::executable(&candidate, "#!/bin/sh\necho 19.4.9\n".to_string());
    assert_eq!(retry(), Some("19.4.9".to_string()));
    assert_eq!(preferred("omp", &dirs), Some(candidate));
    CHOICE_DIR.with(|dir| dir.replace(None));
}

#[test]
fn two_windows_requesting_the_same_omp_offer_install_once() {
    let computer = Computer::new("omp-concurrent");
    let dirs = [computer.root().join("remote prefix")];
    std::fs::create_dir(&dirs[0]).unwrap();
    std::fs::write(dirs[0].join("version"), "18.6.1\n").unwrap();
    let own = dirs[0].join("omp");
    crate::testkit::stage::executable(&own, r#"#!/bin/sh
cd "${0%/*}" || exit 1
case "$1" in
--version) read version < version && echo "$version" ;;
update) mkdir once || exit 2
        echo 19.4.9 > version ;;
*) exit 3 ;;
esac
"#.to_string());
    let way = fake_update::way(&[&dirs[0]], AMPLE).with_line(vec![own.display().to_string()]);
    let press = || {
        super::in_place::for_offer(&way, VendorId::Omp, "omp update", &dirs, Some("18.6.1"), Some("19.4.9"))
    };
    std::thread::scope(|scope| {
        let other = scope.spawn(press);
        assert_eq!(press(), State::Done { now: "19.4.9".into() });
        assert_eq!(other.join().unwrap(), State::Done { now: "19.4.9".into() });
    });
    assert!(dirs[0].join("once").is_dir());
}

#[test]
fn an_interrupted_shim_must_verify_again_before_a_stale_offer_can_clear() {
    let computer = Computer::new("shim-restart");
    let dirs = [computer.root().join("shadow"), computer.root().join("selected & $tools")];
    for dir in &dirs {
        std::fs::create_dir(dir).unwrap();
    }
    let chosen = dirs[1].join("omp");
    crate::testkit::stage::executable(&dirs[0].join("omp"), r#"#!/bin/sh
cd "${0%/*}" || exit 1
echo unexpected > touched
echo 41.5.6
"#.to_string());
    crate::testkit::stage::executable(&chosen, r#"#!/bin/sh
cd "${0%/*}" || exit 1
case "$1" in
--version)
    if [ -f partial ]; then
        if [ -f probed ]; then exit 6; fi
        echo seen > probed
    fi
    read version < current && echo "$version" ;;
update)
    echo attempt >> calls
    echo 27.3.8 > staged
    if [ -f interrupt ]; then exit 7; fi
    mv staged current || exit 3
    echo pending > partial ;;
*) exit 2 ;;
esac
"#.to_string());
    let file = |name: &str| dirs[1].join(name);
    std::fs::write(file("current"), "26.0.5\n").unwrap();
    std::fs::write(file("interrupt"), []).unwrap();
    let line = vec![chosen.display().to_string(), "--mode".into(), "rpc".into()];
    let way = fake_update::way(&[&dirs[0], &dirs[1]], AMPLE).with_line(line.clone());
    let wrong = super::in_place::for_offer(&way, VendorId::Omp, "claude update", &dirs, None, None);
    assert_eq!(wrong, State::NeedsTerminal(Needs::Way));
    assert!(!file("calls").exists());
    let press = || {
        let way = fake_update::way(&[&dirs[0], &dirs[1]], AMPLE).with_line(line.clone());
        super::in_place::for_offer(&way, VendorId::Omp, "omp update", &dirs, Some("26.0.5"), Some("27.3.8"))
    };
    assert!(matches!(press(), State::Failed { .. }));
    assert_eq!(std::fs::read(file("current")).unwrap(), b"26.0.5\n");
    std::fs::remove_file(file("interrupt")).unwrap();
    assert!(matches!(press(), State::Failed { .. }));
    // A fresh attempt also gets one good reading before the shim fails.
    std::fs::remove_file(file("probed")).unwrap();
    assert!(matches!(press(), State::Failed { .. }));
    std::fs::remove_file(file("probed")).unwrap();
    assert!(super::in_place::terminal_version(VendorId::Omp, &dirs, None, &line).is_err());
    std::fs::remove_file(file("partial")).unwrap();
    assert_eq!(press(), State::Done { now: "27.3.8".into() });
    assert_eq!(runs(&file("calls")), 2);
    assert!(!dirs[0].join("touched").exists());
}

#[test]
fn a_new_path_winner_with_an_identical_version_cannot_verify_the_selected_copy() {
    let computer = Computer::new("same-version-shadow");
    let dirs = [computer.root().join("selected"), computer.root().join("other")];
    for dir in &dirs {
        std::fs::create_dir(dir).unwrap();
        crate::testkit::stage::executable(&dir.join("omp"), "#!/bin/sh\necho 32.7.4\n".to_string());
    }
    let state = super::in_place::tied_to_thread(State::Done { now: "32.7.4".into() }, &fake_update::way(&[&dirs[0]], AMPLE),
        VendorId::Omp, Some(&dirs[1].join("omp")), &dirs);
    assert!(matches!(state, State::Failed { .. }));
}

#[test]
fn a_partial_release_and_a_missing_pinned_launcher_leave_the_offer_retryable() {
    let computer = Computer::new("partial-offer");
    let dirs = [computer.root().join("shadow"), computer.root().join("chosen")];
    for dir in &dirs {
        std::fs::create_dir(dir).unwrap();
    }
    let chosen = dirs[1].join("omp");
    let shadow = dirs[0].join("omp");
    crate::testkit::stage::executable(&shadow, "#!/bin/sh\necho touched > \"${0%/*}/touched\"\necho 9.0.0\n".to_owned());
    crate::testkit::stage::executable(&chosen, r#"#!/bin/sh
cd "${0%/*}" || exit 1
case "$1" in
--version) read version < installed && echo "$version" ;;
update) echo called >> attempts
        read version < available && echo "$version" > installed ;;
start) cat installed ;;
*) exit 4 ;;
esac
"#.to_string());
    let way = fake_update::way(&[&dirs[0], &dirs[1]], AMPLE).with_line(vec![chosen.display().to_string()]);
    let press = || super::in_place::for_offer(&way, VendorId::Omp, "omp update", &dirs, Some("4.2.0"), Some("5.1.3"));
    let file = |name: &str| dirs[1].join(name);
    std::fs::write(file("installed"), "4.2.6\n").unwrap();
    std::fs::write(file("available"), "4.9.8\n").unwrap();
    assert!(matches!(press(), State::Failed { .. }));
    std::fs::write(file("available"), "5.1.3\n").unwrap();
    assert_eq!(press(), State::Done { now: "5.1.3".into() });
    assert_eq!(press(), State::Done { now: "5.1.3".into() });
    assert_eq!(runs(&file("attempts")), 2);
    let next = crate::update_check::thread_program::next_thread(VendorId::Omp, &dirs, way.line(), &|_| None, false);
    let crate::update_check::thread_tie::Next::Named(program) = next else { panic!("missing explicit command") };
    let reply = std::process::Command::new(program).arg("start").env_clear().env("PATH", "/bin:/usr/bin").output().unwrap();
    assert!(reply.status.success());
    assert_eq!(reply.stdout, b"5.1.3\n");
    std::fs::remove_file(chosen).unwrap();
    assert!(!matches!(press(), State::Done { .. }));
    assert!(!dirs[0].join("touched").exists());
}

#[test]
fn an_unrelated_newer_copy_does_not_turn_a_no_op_into_a_saved_choice() {
    use crate::update_check::thread_program::{CHOICE_DIR, preferred};
    let computer = Computer::new("shadow-offer");
    let dirs = [computer.root().join("primary"), computer.root().join("alternate")];
    for dir in &dirs {
        std::fs::create_dir(dir).unwrap();
        crate::testkit::stage::executable(&dir.join("omp"), r#"#!/bin/sh
cd "${0%/*}" || exit 1
case "$1" in
--version)
    if [ -f interrupt ] && [ -f ../*.json ]; then
        [ ! -f probed ] || exit 6
        echo pending > probed
    fi
    cat version ;;
update) if [ -f release ]; then cat release > ../alternate/version; fi ;;
*) exit 7 ;;
esac
"#.to_owned());
    }
    CHOICE_DIR.with(|dir| dir.replace(Some(computer.root().to_path_buf())));
    let way = fake_update::way(&[&dirs[1], &dirs[0]], AMPLE);
    let press = || super::in_place::for_offer(&way, VendorId::Omp, "omp update", &dirs, Some("6.4.0"), Some("6.7.2"));
    std::fs::write(dirs[0].join("version"), "6.4.0\n").unwrap();
    std::fs::write(dirs[1].join("version"), "6.7.2\n").unwrap();
    assert!(matches!(press(), State::Stayed { .. }));
    assert_eq!(preferred("omp", &dirs), None);
    std::fs::write(dirs[1].join("version"), "6.4.0\n").unwrap();
    std::fs::write(dirs[0].join("release"), "6.5.8\n").unwrap();
    assert!(matches!(press(), State::Stayed { .. }));
    assert_eq!(crate::agents::find("omp", &dirs), Some(dirs[0].join("omp")));
    std::fs::write(dirs[0].join("release"), "6.7.2\n").unwrap();
    // The launcher breaks once the saved selection is visible to a new
    // command. Keep the prior PATH order even when the final probe fails.
    std::fs::write(dirs[1].join("interrupt"), []).unwrap();
    assert!(!matches!(press(), State::Done { .. }));
    assert!(dirs[1].join("probed").is_file());
    assert_eq!(preferred("omp", &dirs), None);
    assert_eq!(crate::agents::find("omp", &dirs), Some(dirs[0].join("omp")));
    std::fs::remove_file(dirs[1].join("interrupt")).unwrap();
    std::fs::write(dirs[1].join("version"), "6.5.8\n").unwrap();
    assert_eq!(press(), State::Done { now: "6.7.2".into() });
    assert_eq!(crate::agents::find("omp", &dirs), Some(dirs[1].join("omp")));
    assert_eq!(preferred("claude", &dirs), None);
    CHOICE_DIR.with(|dir| dir.replace(None));
}

#[test]
fn the_first_version_read_cannot_delegate_installation_to_an_unmeasured_replacement() {
    let computer = Computer::new("probe-swap");
    let dir = computer.root();
    let launcher = dir.join("omp");
    let replacement = dir.join("next");
    crate::testkit::stage::executable(&launcher, r#"#!/bin/sh
mv "${0%/*}/next" "$0" || exit 1
echo 7.3.8
"#.to_owned());
    crate::testkit::stage::executable(&replacement, r#"#!/bin/sh
case "$1" in
--version) echo 7.3.8 ;;
update) echo ran > "${0%/*}/called" ;;
esac
"#.to_owned());
    let way = fake_update::way(&[dir], AMPLE);
    let press = || in_place(&way, VendorId::Omp, "omp update", &[dir.to_owned()], None);
    assert!(matches!(press(), State::Failed { .. }));
    assert!(!dir.join("called").exists());
    assert!(matches!(press(), State::Stayed { .. }));
    assert_eq!(runs(&dir.join("called")), 1);
}
