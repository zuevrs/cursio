//! The setup program of Windows told as stories over a PC in memory (`setup_model`), with the text of `release/windows/cursio.iss` itself as what is run (its rows, and its `[Code]` through
//! `pascal_script`): a first setup on a PC where nobody has signed in to anything, the same setup run again over an install, a later version over an earlier one, an upgrade that is cut off at every
//! place where a kill can come, a first start of the window and then the uninstaller that leaves the person's own files, keys and entries as they were, a folder that is somebody's own, and a program
//! that runs while the setup or the uninstaller comes. No setup, registry, installation or shell is run: the PC is a map in memory, and what a window of Cursio would be told of it (`win_install::Install`,
//! `recovery::back::find_folders`, `launch_record`, `uninstall::pc::leaving`) is the real code, asked of a copy of the folder of the install.
//!
//! What the model takes from Inno Setup's manual without being able to check it is at the head of `setup_model`. The pass that owes the real answers is `release/windows/SETUP_TEST.md`.

use super::pascal_script::Val;
use super::setup_model::{ENVIRONMENT, Ended, Iss, Machine, RUN_KEY, Setup, Uninstaller, leaving, named_by, record_of, stage, start, works};
use super::{read, unix};
use crate::launch_record::Step;
use crate::os_process::Pid;
use crate::recovery::back::{Facts, Formats, Held, Layout, find_folders};
use crate::testkit::scratch::Scratch;
use crate::uninstall::pc::Leaving;
use crate::win_install::{CURRENT, Install, PREVIOUS, STAMP};
use std::path::Path;

const SCRIPT: &str = "release/windows/cursio.iss";
const V1: &str = "0.1.0-alpha.1";
const V2: &str = "0.1.0-alpha.2";
const V3: &str = "0.1.0-alpha.3";

/// The accounts of the PCs of the stories: one with a space in its name, one with a space and letters of the Cyrillic alphabet.
const PROFILES: [&str; 2] = [r"C:\Users\Ann Lee", "C:\\Users\\\u{410}\u{43d}\u{43d}\u{430} \u{41b}\u{438}"];
const PROFILE: &str = PROFILES[0];

/// The window's own process, which asks to be counted.
const WINDOW: Pid = 4242;

fn script() -> String {
    unix(&read(SCRIPT))
}

fn iss(version: &str) -> Iss {
    Iss::read(&script(), version)
}

/// A setup of `version` run whole over the PC, with no switch.
fn setup(pc: &mut Machine, version: &str) {
    let iss = iss(version);
    let ended = Setup::new(&iss, pc).run(pc, None);
    assert_eq!(ended, Ended::Whole);
}

#[test]
fn a_busy_way_back_aborts_before_activation_and_retry_recovers() {
    let mut pc = Machine::person(PROFILE);
    let app = pc.app();
    setup(&mut pc, V1);
    setup(&mut pc, V2);
    let previous = format!(r"{app}\previous");
    pc.hold(&previous);
    let next = iss(V3);
    assert!(matches!(Setup::new(&next, &pc).run(&mut pc, None), Ended::Failed { .. }));
    assert_eq!(named_by(&pc, &app, CURRENT).as_deref(), Some(V2));
    assert_eq!(named_by(&pc, &app, PREVIOUS).as_deref(), Some(V1));
    pc.release(&previous);
    setup(&mut pc, V3);
    setup(&mut pc, V3);
    assert_eq!(named_by(&pc, &app, CURRENT).as_deref(), Some(V3));
    assert_eq!(named_by(&pc, &app, PREVIOUS).as_deref(), Some(V2));
}

/// A setup of `version` run whole over the PC, with the uninstaller written at `when`.
fn setup_with(pc: &mut Machine, version: &str, when: Uninstaller) {
    let iss = iss(version);
    assert_eq!(setup_of(&iss, pc, when, false).run(pc, None), Ended::Whole);
}

/// What a build says to `--resume-formats`, as a line: the version of its folder (a program that is bytes is never run).
fn ask(program: &Path) -> Result<String, String> {
    let folder = program.parent().and_then(Path::file_name).and_then(std::ffi::OsStr::to_str).unwrap_or_default();
    Ok(format!(r#"{{"format":1,"wire":7,"version":"{folder}","build":"a build of the test","state_version":1}}"#))
}

fn facts_of(version: &str) -> Facts {
    Facts { ours: Formats { version: version.to_string(), wire: 7, layout: Some(1) }, layout: Layout::Version(1), held: Held::Nothing }
}

/// A program that can be run, as the disk of a person says of one where a disk has modes: what `find_folders` asks of the program that it offers.
#[cfg(unix)]
fn runnable(program: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755)).expect("a mode for a program of the copy");
}

#[cfg(not(unix))]
fn runnable(_program: &Path) {}

/// What the window of the build that is current on this PC is told when it looks for a build to go back to (`recovery::back::find_folders`, the rule of the program, over a copy of the pointers and the
/// programs of the install on a real disk): the version of that build, or the words of the refusal.
fn way_back(pc: &Machine, app: &str) -> Result<String, String> {
    let scratch = Scratch::new("setup-model");
    let root = scratch.create().join("Cursio");
    pc.write_under(app, &root, |relative| relative == CURRENT || relative == PREVIOUS || relative.ends_with(r"\cursio.exe"));
    for entry in std::fs::read_dir(&root).expect("the copy of the install").flatten() {
        let program = entry.path().join(crate::win_install::EXE);
        if program.is_file() {
            runnable(&program);
        }
    }
    let install = Install::at(root);
    let here = install.current().ok_or_else(|| "no build is current".to_string())?;
    let running = install.exe(&here).expect("a build is a name for a folder");
    find_folders(&install, &running, &facts_of(&here), &ask).map(|back| back.version)
}

/// The lines of the PC that are not in the folder of the install.
fn outside(pc: &Machine, app: &str) -> Vec<String> {
    pc.lines().into_iter().filter(|line| !line.starts_with(&format!("folder {app}")) && !line.starts_with(&format!("file {app}\\"))).collect()
}

// ---- the script ------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_code_of_the_script_reads_whole_and_names_only_what_it_declares_or_the_model_knows() {
    let iss = iss(V1);
    let unknown = iss.unknown_words();
    assert!(unknown.is_empty(), "what a compiler would refuse, or the model lacks: {unknown:#?}");
    for routine in ["Plain", "KeepPrevious", "AddToUserPath", "RemoveFromUserPath", "RemoveLoginItem", "GitIsHere", "CurStepChanged", "CurUninstallStepChanged"] {
        assert!(iss.has_routine(routine), "{SCRIPT} has no {routine}");
    }
    // The folder that the setup chooses is the one that win_install keeps the builds in, and a setup never chooses the folder of an earlier one.
    assert_eq!(iss.setup_value("DefaultDirName"), Some(r"{localappdata}\Programs\Cursio"));
    assert_eq!(iss.setup_value("UsePreviousAppDir"), Some("no"));
    let pc = Machine::person(PROFILE);
    assert_eq!(Setup::new(&iss, &pc).app(), pc.app());
}

// ---- a first setup ---------------------------------------------------------------------------------------------------------------------

#[test]
fn a_first_setup_lays_out_the_builds_the_entry_the_commands_and_the_path_and_leaves_an_uninstaller_that_the_window_finds() {
    let mut pc = Machine::person(PROFILE);
    let before = pc.lines();
    let iss = iss(V1);
    let setup = Setup::new(&iss, &pc);
    let app = pc.app();
    // The pointer is the last file that is written, and the build is the first.
    let order = setup.order_of_files();
    assert_eq!(order.first().map(String::as_str), Some(format!(r"{app}\{V1}\cursio.exe").as_str()));
    assert_eq!(order.last().map(String::as_str), Some(format!(r"{app}\current").as_str()));
    assert_eq!(setup.run(&mut pc, None), Ended::Whole);
    for path in [format!(r"{V1}\cursio.exe"), format!(r"{V1}\licenses\NOTICE.txt"), "Read me first.txt".to_string(), "cursio.cmd".to_string(), "cursio-launch.exe".to_string(), "unins000.exe".to_string(), "unins000.dat".to_string()] {
        assert!(pc.has(&format!(r"{app}\{path}")), "{path} is installed");
    }
    // The pointer names the build, in the line end of Windows; no earlier build is kept, and the window sees the build as current.
    assert_eq!(pc.text(&format!(r"{app}\current")).as_deref(), Some("0.1.0-alpha.1\r\n"));
    assert!(!pc.has(&format!(r"{app}\previous")));
    assert_eq!(named_by(&pc, &app, CURRENT).as_deref(), Some(V1));
    assert_eq!(way_back(&pc, &app), Err("no earlier build is kept".to_string()));
    // The entry of the Start menu runs the small program, with the id that the window gives itself; the commands of the folder menu and of the address cursio:// run it with one word.
    let launcher = format!(r"{app}\cursio-launch.exe");
    assert_eq!(pc.text(&format!(r"{}\Cursio.lnk", pc.menu())), Some(format!("{launcher}\n{}\n{launcher}\ndev.cursio.terminal", pc.profile())));
    let command = |key: &str| pc.value(key, "").map(|value| value.text.clone());
    assert_eq!(command(r"HKCU\Software\Classes\Directory\shell\Cursio\command"), Some(format!(r#""{launcher}" "%1\.""#)));
    assert_eq!(command(r"HKCU\Software\Classes\Directory\Background\shell\Cursio\command"), Some(format!(r#""{launcher}" "%V\.""#)));
    assert_eq!(command(r"HKCU\Software\Classes\cursio\shell\open\command"), Some(format!(r#""{launcher}" "%1""#)));
    // The folder is at the end of the Path of the person, which keeps the name that has a variable in it; the box about Git is shown, as no git is on this PC.
    let path = pc.value(ENVIRONMENT, "Path").expect("a Path");
    assert_eq!((path.text.as_str(), path.expandable), (format!(r"%USERPROFILE%\bin;C:\Tools;{app}").as_str(), true));
    assert!(pc.said.iter().any(|said| said.starts_with("box: Cursio needs Git for Windows")), "{:?}", pc.said);
    // The list of apps has one Cursio with this version, and the window's button for removing finds the uninstaller. A copy of the zip beside it is another thing: its button moves the folder.
    assert_eq!(pc.value(&iss.uninstall_key(), "DisplayVersion").map(|value| value.text.as_str()), Some(V1));
    assert!(matches!(leaving(&pc, &app), Leaving::Setup(uninstaller) if uninstaller.ends_with("unins000.exe")));
    let zip = format!(r"{}\Cursio-zip", pc.profile());
    assert_eq!(leaving(&pc, &zip), Leaving::Folder(zip.clone().into()));
    assert_eq!(leaving(&pc, &format!(r"{}\Work\Cursio", pc.profile())), Leaving::Nothing, "a folder that is called Cursio and holds a project is no install");
    // Nothing of the person's was written to, but the Path.
    let after = pc.lines();
    let changed: Vec<&String> = before.iter().filter(|line| !after.contains(line)).collect();
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(changed[0].starts_with(r"value HKCU\Environment | Path"), "{changed:?}");
}

#[test]
fn a_setup_with_the_path_task_off_leaves_the_path_of_the_person_alone_and_the_uninstaller_leaves_the_pc_as_it_was() {
    let mut pc = Machine::person(PROFILE);
    let before = pc.lines();
    let iss = iss(V1);
    assert_eq!(Setup::new(&iss, &pc).without("path").run(&mut pc, None), Ended::Whole);
    assert_eq!(pc.value(ENVIRONMENT, "Path").map(|value| value.text.as_str()), Some(r"%USERPROFILE%\bin;C:\Tools"));
    assert_eq!(pc.said.len(), 1, "the box about Git is shown whichever tasks are on: {:?}", pc.said);
    iss.uninstall_from_the_list_of_apps(&mut pc);
    assert_eq!(pc.lines(), before);
}

// ---- a setup run again, and a later one --------------------------------------------------------------------------------------------------

#[test]
fn a_setup_run_again_over_the_same_version_changes_nothing_and_puts_back_what_the_person_took_away() {
    let mut pc = Machine::person(PROFILE);
    let app = pc.app();
    setup(&mut pc, V1);
    let once = pc.lines();
    setup(&mut pc, V1);
    assert_eq!(pc.lines(), once, "a setup that is run again over itself leaves the PC as it was");
    assert_eq!(pc.value(ENVIRONMENT, "Path").expect("a Path").text.matches(&app).count(), 1, "the folder is on the Path once");
    assert!(!pc.has(&format!(r"{app}\previous")), "the build that is installed again is not its own predecessor");
    // What was taken away is put back: the entry, a key of the address, the pointer and the program of the build.
    let entry = format!(r"{}\Cursio.lnk", pc.menu());
    pc.delete(&entry);
    pc.drop_key(r"HKCU\Software\Classes\cursio");
    pc.delete(&format!(r"{app}\current"));
    pc.delete(&format!(r"{app}\{V1}\cursio.exe"));
    setup(&mut pc, V1);
    assert_eq!(pc.lines(), once);
}

#[test]
fn a_setup_of_a_later_version_keeps_the_one_that_was_current_as_previous_and_running_it_again_keeps_it() {
    let mut pc = Machine::person(PROFILE);
    let app = pc.app();
    setup(&mut pc, V1);
    setup(&mut pc, V2);
    assert_eq!((named_by(&pc, &app, CURRENT).as_deref(), named_by(&pc, &app, PREVIOUS).as_deref()), (Some(V2), Some(V1)));
    assert_eq!(pc.text(&format!(r"{app}\previous")).as_deref(), Some("0.1.0-alpha.1\r\n"), "written as win_install writes it");
    assert_eq!(way_back(&pc, &app), Ok(V1.to_string()), "the window of the later build is offered the earlier one");
    // The list of apps still has one Cursio, and it says the later version.
    let list = iss(V2).uninstall_key();
    assert_eq!(iss(V1).uninstall_key(), list, "one id for every version, so a later setup is an update of this one");
    assert_eq!(pc.value(&list, "DisplayVersion").map(|value| value.text.as_str()), Some(V2));
    assert_eq!(pc.lines().iter().filter(|line| line.starts_with("key ") && line.contains(r"\Uninstall\")).count(), 1);
    let two = pc.lines();
    setup(&mut pc, V2);
    assert_eq!(pc.lines(), two);
    setup(&mut pc, V3);
    assert_eq!((named_by(&pc, &app, CURRENT).as_deref(), named_by(&pc, &app, PREVIOUS).as_deref()), (Some(V3), Some(V2)));
    // A setup takes no build away: the window's updater keeps three and says which.
    for version in [V1, V2, V3] {
        assert!(pc.has(&format!(r"{app}\{version}\cursio.exe")), "{version}");
    }
}

// ---- an upgrade that is cut off --------------------------------------------------------------------------------------------------------

fn setup_of<'a>(iss: &'a Iss, pc: &Machine, when: Uninstaller, apart: bool) -> Setup<'a> {
    let setup = Setup::new(iss, pc).writing_the_uninstaller(when);
    if apart { setup.with_the_calls_apart() } else { setup }
}

/// An upgrade from V2 (which a setup put over V1) to V3, cut off after any number of its steps, told of the script `text`: for each place at which a kill can come, what is wrong. What is asked of each
/// place: what ran still runs (the pointer names a build that is whole), the window of that build is told by the rule of the program that an earlier build is kept (the one that was before, or, once the
/// pointer has changed, the one that was current), and a setup run again ends in the PC that a whole one makes.
fn cut_upgrade(text: &str, when: Uninstaller, apart: bool) -> Vec<String> {
    let mut before = Machine::person(PROFILE);
    for version in [V1, V2] {
        let iss = Iss::read(text, version);
        assert_eq!(setup_of(&iss, &before, when, false).run(&mut before, None), Ended::Whole);
    }
    let app = before.app();
    let iss = Iss::read(text, V3);
    let mut whole = before.clone();
    assert_eq!(setup_of(&iss, &whole, when, apart).run(&mut whole, None), Ended::Whole);
    let reference = whole.lines();
    let (steps, labels) = (setup_of(&iss, &before, when, apart).steps(), setup_of(&iss, &before, when, apart).labels());
    let mut wrong = Vec::new();
    for stop in 0..=steps {
        let mut cut = before.clone();
        let ended = setup_of(&iss, &cut, when, apart).run(&mut cut, Some(stop));
        assert_eq!(ended == Ended::Whole, stop == steps);
        let place = if stop == 0 { "before its first step".to_string() } else { format!("after step {stop} ({})", labels[stop - 1]) };
        let current = named_by(&cut, &app, CURRENT);
        let (here, expected) = match current.as_deref() {
            Some(V2) => (V2, V1),
            Some(V3) => (V3, V2),
            other => {
                wrong.push(format!("{place}: the pointer names {other:?}, and the window that ran must still run"));
                continue;
            }
        };
        for (path, bytes) in stage(here).iter().filter(|(path, _)| path.starts_with(&format!("{here}\\"))) {
            if cut.bytes(&format!(r"{app}\{path}")) != Some(bytes.as_slice()) {
                wrong.push(format!("{place}: the pointer names {here} and {path} of it is not whole"));
            }
        }
        let back = way_back(&cut, &app);
        if back != Ok(expected.to_string()) {
            wrong.push(format!("{place}: the window of {here} is told {back:?}, and the build to go back to is {expected}"));
        }
        let mut again = cut.clone();
        match setup_of(&iss, &again, when, apart).run(&mut again, None) {
            Ended::Whole => {}
            other => wrong.push(format!("{place}: run again, the setup ends as {other:?}")),
        }
        if again.lines() != reference {
            wrong.push(format!("{place}: run again, the setup does not end in the PC that a whole one makes"));
        }
    }
    wrong
}

/// A kill can come after each step of a setup, and in none of them may what ran stop running, the way back be lost, or a setup that is run again end somewhere else than a whole one does. (The
/// uninstaller is written after the registry rows or at the start: the manual does not say which, so both are told. A kill can also come between the call that keeps the way back and the write of the pointer
/// that follows it, which is a place of its own where the calls are told apart from the files: `apart`.) The run with the calls apart was a pin of the one place that lost the way back; the script
/// keeps the build that `previous` named on a second line now, so that place leaves the way back too, and what is asked of it is what is asked of every place.
#[test]
fn an_upgrade_that_is_cut_off_at_any_step_leaves_the_build_that_ran_and_the_way_back_and_run_again_ends_where_a_whole_one_does() {
    for when in [Uninstaller::AfterRegistry, Uninstaller::First] {
        for apart in [false, true] {
            let wrong = cut_upgrade(&script(), when, apart);
            assert!(wrong.is_empty(), "{when:?}, calls apart: {apart}:\n{}", wrong.join("\n"));
        }
    }
}

/// The script as it was before the build that `previous` named was kept on a second line: `KeepPrevious` wrote only the build that was current, which a kill between that write and the write of the
/// pointer leaves as the one that is current, with no way back.
fn with_the_one_line_way_back(text: &str) -> String {
    let two = "  if Older = '' then\n    WritePointer(ExpandConstant('{app}\\previous'), Old + #13#10)\n  else\n    WritePointer(ExpandConstant('{app}\\previous'), Old + #13#10 + Older + #13#10);\n";
    let one = "  WritePointer(ExpandConstant('{app}\\previous'), Old + #13#10);\n";
    let old = text.replace(two, one);
    assert_ne!(old, text, "the text of the script as it was is made of the one that is");
    old
}

/// The reproduction of what the script did before: it kept the build that was current as `previous` at `ssInstall`, before any file was written, so a setup that stopped at the first file (a scanner that
/// takes the program, a disk that is full) left `previous` naming the build that runs, and the window was told that no earlier build is kept, with the folder of the build before it still there. (Mended
/// to the new fact that the way back is kept on a second line: the text of the script as it was has the one line too, so that this still shows that the model sees a way back that is lost.)
#[test]
fn the_order_that_the_script_had_before_is_seen_by_the_model_as_a_way_back_that_a_cut_off_upgrade_loses() {
    let now = script();
    let old = now.replace("; BeforeInstall: KeepPrevious", "").replace("  if CurStep = ssPostInstall then", "  if CurStep = ssInstall then\n    KeepPrevious;\n  if CurStep = ssPostInstall then");
    assert_ne!(old, now, "the text of the script as it was is made of the one that is");
    let old = with_the_one_line_way_back(&old);
    let wrong = cut_upgrade(&old, Uninstaller::AfterRegistry, false);
    let first = wrong.first().expect("a setup that keeps the way back before it writes a file loses it when it is cut off");
    assert!(first.starts_with("after step 1 (CurStepChanged(ssinstall)):") && first.contains("no earlier build is kept"), "{first}");
    assert!(wrong.iter().all(|line| line.contains("no earlier build is kept")), "only the way back is lost: {wrong:#?}");
    // It is lost after every step from the first up to the one that writes the pointer, which is the one that ends it, and after no other.
    let labels = Setup::new(&Iss::read(&old, V3), &Machine::person(PROFILE)).labels();
    let pointer = labels.iter().position(|label| label.ends_with(r"\current")).expect("a step that writes the pointer");
    assert_eq!(wrong.len(), pointer, "the places from the first step up to the one before the pointer is written: {wrong:#?}");
}

/// The pointer and `previous` are two files, so a kill between writing them leaves one that was not written: the script keeps the way back right before it writes the pointer (`BeforeInstall` of the
/// pointer's row), which leaves the one place where a kill finds the pointer not yet changed and `previous` already the build that is current. With the one line that the script wrote, that place lost the way
/// back and a setup run again could not find it (this was a pin of that fault, and is mended to the new fact: the script as it was still shows the place, and the script as it is keeps the way back there).
#[test]
fn a_kill_between_the_call_that_keeps_the_way_back_and_the_write_of_the_pointer_is_the_one_place_that_loses_it_with_one_line_and_none_with_two() {
    let wrong = cut_upgrade(&with_the_one_line_way_back(&script()), Uninstaller::AfterRegistry, true);
    assert_eq!(wrong.len(), 1, "{wrong:#?}");
    assert!(wrong[0].contains("call KeepPrevious") && wrong[0].contains("no earlier build is kept"), "{}", wrong[0]);
    for when in [Uninstaller::AfterRegistry, Uninstaller::First] {
        let mended = cut_upgrade(&script(), when, true);
        assert!(mended.is_empty(), "{when:?}: {mended:#?}");
    }
}

/// A setup of a later version that is killed between the call that keeps the way back and the write of the pointer, on a PC where the build before has been kept since the first setup: the window that
/// runs is told the build before, at once and in a start that comes later, a setup that is run again and killed at the same place leaves the same, one that fails at the pointer leaves the same, and
/// one that is run whole ends in the PC that a whole upgrade makes. The way back that is kept is the one that was kept before, not a guess from what is on the disk.
#[test]
fn a_later_setup_that_is_killed_between_its_two_files_keeps_the_last_good_way_back_through_a_restart_and_through_a_retry_that_is_killed_again_or_fails() {
    for when in [Uninstaller::AfterRegistry, Uninstaller::First] {
        let mut pc = Machine::person(PROFILE);
        let app = pc.app();
        for version in [V1, V2] {
            setup_with(&mut pc, version, when);
        }
        assert_eq!(way_back(&pc, &app), Ok(V1.to_string()), "{when:?}: the window of the build that is current is told the build before");
        let (current, previous) = (format!(r"{app}\current"), format!(r"{app}\previous"));
        let iss = iss(V3);
        let mut whole = pc.clone();
        assert_eq!(setup_of(&iss, &whole, when, true).run(&mut whole, None), Ended::Whole);
        let at = setup_of(&iss, &pc, when, true).labels().iter().position(|label| label == "call KeepPrevious").expect("a step that keeps the way back") + 1;

        // The kill: the pointer still names the build that ran, `previous` names it too, and keeps the build before on its second line. Every look at the way back reads the disk anew, as a start that comes later does.
        let mut cut = pc.clone();
        assert_eq!(setup_of(&iss, &cut, when, true).run(&mut cut, Some(at)), Ended::Killed(at));
        assert_eq!(named_by(&cut, &app, CURRENT).as_deref(), Some(V2), "{when:?}");
        assert_eq!(cut.text(&previous), Some(format!("{V2}\r\n{V1}\r\n")), "{when:?}");
        assert_eq!(way_back(&cut, &app), Ok(V1.to_string()), "{when:?}: the build before is still the way back");

        // A setup that is run again and killed at the same place leaves what the first kill left.
        let mut again = cut.clone();
        assert_eq!(setup_of(&iss, &again, when, true).run(&mut again, Some(at)), Ended::Killed(at));
        assert_eq!((again.text(&current), again.text(&previous)), (cut.text(&current), cut.text(&previous)), "{when:?}: the same place leaves the same two pointers");
        assert_eq!(way_back(&again, &app), Ok(V1.to_string()), "{when:?}");

        // A setup that is run again and cannot write the pointer (a program holds it) fails after it has kept the way back, which is what the first one kept.
        let mut failed = cut.clone();
        failed.hold(&current);
        assert!(matches!(setup_of(&iss, &failed, when, true).run(&mut failed, None), Ended::Failed { .. }), "{when:?}: the pointer is held");
        assert_eq!(named_by(&failed, &app, CURRENT).as_deref(), Some(V2), "{when:?}");
        assert_eq!(failed.text(&previous), cut.text(&previous), "{when:?}: a try that fails leaves the way back as the kill left it");
        assert_eq!(way_back(&failed, &app), Ok(V1.to_string()), "{when:?}");

        // The press that comes after all of it, once the program has let go, makes the upgrade whole: the same pointers as a setup that was never cut, and one step back from the build that is current now.
        failed.release(&current);
        assert_eq!(setup_of(&iss, &failed, when, true).run(&mut failed, None), Ended::Whole);
        assert_eq!((failed.text(&current), failed.text(&previous)), (whole.text(&current), whole.text(&previous)), "{when:?}");
        assert_eq!((named_by(&failed, &app, CURRENT).as_deref(), way_back(&failed, &app)), (Some(V3), Ok(V2.to_string())), "{when:?}");
    }
}

/// The build that a second line keeps is read only where a cut left both pointers on the build that is current: after a whole upgrade the second line names the build before the one that is offered and is
/// never offered, no earlier build is made up for a first upgrade that was cut where there was none, and the one step that the rule of the way back has stays one step.
#[test]
fn the_build_kept_on_a_second_line_is_not_a_second_way_back_after_a_whole_upgrade_and_none_is_made_up_for_a_first_one() {
    let mut pc = Machine::person(PROFILE);
    let app = pc.app();
    setup(&mut pc, V1);
    setup(&mut pc, V2);
    setup(&mut pc, V3);
    assert_eq!(pc.text(&format!(r"{app}\previous")), Some(format!("{V2}\r\n{V1}\r\n")), "the build that was current, and the one that was kept before it");
    assert_eq!(way_back(&pc, &app), Ok(V2.to_string()), "one step back, whatever else is written");

    // A first upgrade (V1 to V2) that is killed between its two files: no build was kept before V1, and none is made up.
    for when in [Uninstaller::AfterRegistry, Uninstaller::First] {
        let mut first = Machine::person(PROFILE);
        setup_with(&mut first, V1, when);
        let iss = iss(V2);
        let at = setup_of(&iss, &first, when, true).labels().iter().position(|label| label == "call KeepPrevious").expect("a step that keeps the way back") + 1;
        let mut cut = first.clone();
        assert_eq!(setup_of(&iss, &cut, when, true).run(&mut cut, Some(at)), Ended::Killed(at));
        assert_eq!(named_by(&cut, &app, CURRENT).as_deref(), Some(V1), "{when:?}");
        assert_eq!(way_back(&cut, &app), Err("no earlier build is kept".to_string()), "{when:?}: there was none");
        assert_eq!(setup_of(&iss, &cut, when, true).run(&mut cut, None), Ended::Whole);
        assert_eq!(way_back(&cut, &app), Ok(V1.to_string()), "{when:?}: a setup run again after the kill ends as a whole one does");
    }
}

// ---- a first start without a sign-in, and the uninstaller --------------------------------------------------------------------------------

#[test]
fn a_first_start_with_no_agent_signed_in_and_then_the_uninstaller_leave_the_person_with_what_the_start_made_and_nothing_of_the_setup() {
    for profile in PROFILES {
        for when in [Uninstaller::AfterRegistry, Uninstaller::First] {
            let mut pc = Machine::person(profile);
            // What the window makes at its first start (its data folders and the record of its starts), and, where the person pressed Continue on the first sheet, the hooks that it writes for an agent:
            // the PC that the uninstaller has to leave.
            let mut expected = pc.clone();
            let hooks = format!(r"{profile}\.cursor\hooks.json");
            start(&mut expected, V1, WINDOW);
            works(&mut expected, V1);
            expected.put(&hooks, "the hooks that the first sheet wrote").expect("nothing is held");

            let iss = iss(V1);
            let app = pc.app();
            assert_eq!(setup_of(&iss, &pc, when, false).run(&mut pc, None), Ended::Whole);
            assert!(matches!(start(&mut pc, V1, WINDOW), Step::Count(_)), "the first start is counted");
            works(&mut pc, V1);
            assert_eq!(record_of(&pc).healthy.as_deref(), Some(V1));
            pc.put(&hooks, "the hooks that the first sheet wrote").expect("nothing is held");
            // The person turns the login item on in the Settings, which writes the one value that the setup never wrote.
            pc.set(RUN_KEY, "Cursio", &format!(r#""{app}\cursio-launch.exe""#), false);

            iss.uninstall_from_the_list_of_apps(&mut pc);
            assert_eq!(pc.lines(), expected.lines(), "{profile}, {when:?}: the PC is what it was before the setup, with what the window made");
            assert!(pc.said.iter().any(|said| said.starts_with("ran ") && said.ends_with("cursio.cmd --kill-server")), "the session server is ended first: {:?}", pc.said);
            let zip = format!(r"{profile}\Cursio-zip");
            assert_eq!(leaving(&pc, &zip), Leaving::Folder(zip.into()), "the copy from the zip is still the zip's");
        }
    }
}

#[test]
fn a_setup_into_a_folder_that_is_somebodys_own_and_its_uninstaller_take_only_the_files_that_the_setup_put_there() {
    let mut pc = Machine::person(PROFILE);
    let named = format!(r"{}\Work\Cursio", pc.profile());
    let default = pc.app();
    for version in [V1, V2] {
        let iss = iss(version);
        assert_eq!(Setup::new(&iss, &pc).in_folder(&named).run(&mut pc, None), Ended::Whole);
    }
    // A build that the window put there itself when it updated.
    pc.put(&format!(r"{named}\0.0.9\cursio.exe"), "a build of the updater").expect("nothing is held");
    assert!(!pc.is_folder(&default), "the folder that the setup chooses is not made when it is told another");
    assert_eq!(pc.text(&format!(r"{named}\project.txt")).as_deref(), Some("my work"));
    assert!(matches!(leaving(&pc, &named), Leaving::Setup(_)), "the button of the window starts the uninstaller, which takes only its own");
    assert_eq!(pc.value(ENVIRONMENT, "Path").expect("a Path").text.matches(&named).count(), 1);

    iss(V2).uninstall_from_the_list_of_apps(&mut pc);
    let mut left = pc.names_in(&named);
    left.sort();
    assert_eq!(left, ["0.0.9", "previous", "project.txt"], "the folder stays with what is not the setup's: the build of the window, `previous` (written by code, so no list of files has it) and the project");
    assert_eq!(pc.text(&format!(r"{named}\project.txt")).as_deref(), Some("my work"));
    assert_eq!(pc.value(ENVIRONMENT, "Path").expect("a Path").text, r"%USERPROFILE%\bin;C:\Tools");
    assert!(!pc.has_key(r"HKCU\Software\Classes\cursio") && !pc.has(&format!(r"{}\Cursio.lnk", pc.menu())));
}

#[test]
fn the_uninstaller_of_the_folder_that_the_setup_chooses_takes_the_builds_the_pointers_and_what_the_window_put_there_and_a_setup_after_it_is_a_first_one() {
    let mut pc = Machine::person(PROFILE);
    let mut expected = pc.clone();
    start(&mut expected, V2, WINDOW);
    let app = pc.app();
    setup(&mut pc, V1);
    setup(&mut pc, V2);
    start(&mut pc, V2, WINDOW);
    // What the window itself puts there when it updates: a build of its own, and the stamp that keeps one.
    pc.put(&format!(r"{app}\0.1.0-alpha.3\cursio.exe"), "a build of the updater").expect("nothing is held");
    pc.put(&format!(r"{app}\0.1.0-alpha.3\{STAMP}"), "").expect("nothing is held");
    iss(V2).uninstall_from_the_list_of_apps(&mut pc);
    assert_eq!(pc.lines(), expected.lines(), "all of the folder goes, with `previous` and the builds, and nothing else of the PC");
    assert!(!pc.is_folder(&app));
    // A setup that comes after is a first one, and its uninstaller takes what it put and no more: nothing of the log of the one before is left to take what has become the person's.
    setup(&mut pc, V1);
    let mut fresh = expected.clone();
    setup(&mut fresh, V1);
    assert_eq!(pc.lines(), fresh.lines());
    iss(V1).uninstall_from_the_list_of_apps(&mut pc);
    assert_eq!(pc.lines(), expected.lines());
}

#[test]
fn a_first_setup_that_is_cut_off_at_any_step_leaves_what_the_person_had_and_run_again_ends_where_a_whole_one_does() {
    for when in [Uninstaller::AfterRegistry, Uninstaller::First] {
        let before = Machine::person(PROFILE);
        let iss = iss(V1);
        let mut whole = before.clone();
        assert_eq!(setup_of(&iss, &whole, when, false).run(&mut whole, None), Ended::Whole);
        let reference = whole.lines();
        for stop in 0..setup_of(&iss, &before, when, false).steps() {
            let mut cut = before.clone();
            assert_eq!(setup_of(&iss, &cut, when, false).run(&mut cut, Some(stop)), Ended::Killed(stop));
            let now = cut.lines();
            let gone: Vec<String> = before.lines().into_iter().filter(|line| !now.contains(line)).collect();
            assert!(gone.is_empty(), "{when:?}, killed after {stop} steps: {gone:?}");
            assert_eq!(setup_of(&iss, &cut, when, false).run(&mut cut, None), Ended::Whole);
            assert_eq!(cut.lines(), reference, "{when:?}, killed after {stop} steps and run again");
        }
    }
}

// ---- the code of the script, run on a PC -------------------------------------------------------------------------------------------------

#[test]
fn the_folder_goes_at_the_end_of_the_path_once_and_comes_out_with_nothing_else_as_a_person_wrote_the_rest() {
    let iss = iss(V1);
    let app = r"C:\Users\Ann Lee\AppData\Local\Programs\Cursio";
    // (the Path before, whether it was an expandable string, what it is after the folder is put on it, and after it is taken off again)
    let cases: [(Option<&str>, bool, String, &str); 8] = [
        (None, true, app.to_string(), ""),
        (Some(""), true, app.to_string(), ""),
        (Some(r"C:\a;C:\b"), true, format!(r"C:\a;C:\b;{app}"), r"C:\a;C:\b"),
        // MENDED to the new fact (the two lines that follow): the folder is put before the semicolon that ends a value and is followed by one, and what is taken out of it is the folder and nothing else, so
        // the empty pieces that a person left in the value (a semicolon at its end, two in a row) are there again after the removal as they were before the setup, where they were dropped.
        (Some(r"C:\a;"), true, format!(r"C:\a;{app};"), r"C:\a;"),
        (Some(r"%USERPROFILE%\bin;C:\Tools"), true, format!(r"%USERPROFILE%\bin;C:\Tools;{app}"), r"%USERPROFILE%\bin;C:\Tools"),
        (Some(r"c:\users\ann lee\appdata\local\programs\cursio\"), true, r"c:\users\ann lee\appdata\local\programs\cursio\".to_string(), ""),
        (Some(r"C:\a;;C:\b"), true, format!(r"C:\a;;C:\b;{app}"), r"C:\a;;C:\b"),
        (Some(r"C:\a"), false, format!(r"C:\a;{app}"), r"C:\a"),
    ];
    for (before, expandable, added, removed) in cases {
        let mut pc = Machine::of(PROFILE);
        if let Some(text) = before {
            pc.set(ENVIRONMENT, "Path", text, expandable);
        }
        iss.call(&mut pc, app, "AddToUserPath", vec![Val::Text(app.to_string())]);
        let value = pc.value(ENVIRONMENT, "Path").expect("a Path");
        assert_eq!((value.text.as_str(), value.expandable), (added.as_str(), true), "put on {before:?}");
        iss.call(&mut pc, app, "RemoveFromUserPath", vec![Val::Text(app.to_string())]);
        assert_eq!(pc.value(ENVIRONMENT, "Path").map(|value| value.text.as_str()), Some(removed), "taken off {added:?}");
    }
}

#[test]
fn the_login_item_goes_when_it_starts_a_program_of_the_folder_and_no_other_and_the_note_of_windows_goes_with_it() {
    let iss = iss(V1);
    let app = r"C:\Users\Ann Lee\AppData\Local\Programs\Cursio";
    let approved = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    let cases = [
        (format!(r#""{app}\cursio-launch.exe""#), true),
        (format!(r"{app}\cursio-launch.exe"), true),
        (format!(r#""{}\cursio-launch.exe""#, app.to_uppercase()), true),
        (r#""C:\Other\Cursio\cursio-launch.exe""#.to_string(), false),
        (format!(r"{app}-old\cursio-launch.exe"), false),
        (String::new(), false),
    ];
    for (command, goes) in cases {
        let mut pc = Machine::person(PROFILE);
        pc.set(RUN_KEY, "Cursio", &command, false);
        pc.set(approved, "Cursio", "02 00 00 00", false);
        let others = pc.lines().into_iter().filter(|line| line.contains("OneDrive")).collect::<Vec<_>>();
        iss.call(&mut pc, app, "RemoveLoginItem", Vec::new());
        assert_eq!(pc.value(RUN_KEY, "Cursio").is_none(), goes, "{command:?}");
        assert_eq!(pc.value(approved, "Cursio").is_none(), goes, "the note goes with the item, and stays with one that is not ours: {command:?}");
        assert_eq!(pc.lines().into_iter().filter(|line| line.contains("OneDrive")).collect::<Vec<_>>(), others, "the entry of another program stays");
    }
}

#[test]
fn the_script_reads_a_letter_of_a_string_only_where_one_is_there_so_it_is_right_if_an_and_reads_both_of_its_sides() {
    // The two checks as one line each, with the letter read on the right of an `and`: where the left side is false the right one reads a letter that is not there, if an engine reads both.
    let (nested_folder, one_line_folder) = (
        ["  if Length(Result) > 3 then", "    if Result[Length(Result)] = '\\' then", "      Delete(Result, Length(Result), 1);"].join("\n"),
        ["  if (Length(Result) > 3) and (Result[Length(Result)] = '\\') then", "    Delete(Result, Length(Result), 1);"].join("\n"),
    );
    let (nested_item, one_line_item) = (
        ["  if Command <> '' then", "    if Command[1] = '\"' then", "      Delete(Command, 1, 1);"].join("\n"),
        ["  if (Command <> '') and (Command[1] = '\"') then", "    Delete(Command, 1, 1);"].join("\n"),
    );
    let text = script();
    assert!(text.contains(&nested_folder) && text.contains(&nested_item), "the script asks in an if of its own before it reads a letter");
    let one_line = Iss::read(&text.replace(&nested_folder, &one_line_folder).replace(&nested_item, &one_line_item), V1);
    let nested = iss(V1);
    let app = r"C:\Users\Ann Lee\AppData\Local\Programs\Cursio";
    for (reading, right) in [(&one_line, false), (&nested, true)] {
        // A Path with a piece that is empty, and a login item with no command: the two that put no letter where the check looks for one.
        let mut pc = Machine::of(PROFILE);
        pc.set(ENVIRONMENT, "Path", r"C:\a;;C:\b", true);
        let put = reading.try_call(&mut pc, app, "AddToUserPath", vec![Val::Text(app.to_string())]);
        assert_eq!(put.is_ok(), right, "a piece of the Path that is empty: {put:?}");
        let mut pc = Machine::person(PROFILE);
        pc.set(RUN_KEY, "Cursio", "", false);
        let item = reading.try_call(&mut pc, app, "RemoveLoginItem", Vec::new());
        assert_eq!(item.is_ok(), right, "a login item with no command: {item:?}");
        if !right {
            let stops = [put.expect_err("the one-line check stops on an empty piece"), item.expect_err("the one-line check stops on an empty command")];
            assert!(stops.iter().all(|why| why.contains("Out of string range")), "{stops:?}");
        }
    }
}

// ---- a program that runs ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_setup_of_a_later_version_needs_no_program_closed_and_over_the_same_version_it_stops_at_the_program_and_leaves_the_install_as_it_was() {
    let mut pc = Machine::person(PROFILE);
    let app = pc.app();
    setup(&mut pc, V1);
    pc.hold(&format!(r"{app}\{V1}\cursio.exe"));
    // The window of V1 runs: a later version is a folder of its own, and the window goes on.
    setup(&mut pc, V2);
    assert_eq!(named_by(&pc, &app, CURRENT).as_deref(), Some(V2));
    // The same version again is the one case where a file of a program that runs is written over; what Windows and Setup say to it is what the pass P5.3 of SETUP_TEST.md writes down. Here the
    // write is refused, the setup stops, and the install (the pointers, the builds, the entries) is exactly what it was.
    pc.hold(&format!(r"{app}\{V2}\cursio.exe"));
    let before = pc.lines();
    let iss = iss(V2);
    let ended = Setup::new(&iss, &pc).run(&mut pc, None);
    assert!(matches!(&ended, Ended::Failed { why, .. } if why.contains("is in use")), "{ended:?}");
    assert_eq!(pc.lines(), before);
    assert_eq!(way_back(&pc, &app), Ok(V1.to_string()));
}

#[test]
fn the_uninstaller_with_the_window_open_leaves_the_person_everything_and_what_is_left_of_the_program_is_the_one_folder_that_runs() {
    let mut pc = Machine::person(PROFILE);
    let mut expected = pc.clone();
    start(&mut expected, V1, WINDOW);
    let app = pc.app();
    setup(&mut pc, V1);
    start(&mut pc, V1, WINDOW);
    pc.hold(&format!(r"{app}\{V1}\cursio.exe"));
    iss(V1).uninstall_from_the_list_of_apps(&mut pc);
    assert_eq!(outside(&pc, &app), outside(&expected, &app), "nothing that is the person's differs, and the entries, the keys and the Path of Cursio are gone");
    assert_eq!(pc.names_in(&app), [V1], "what is left is the folder of the build that runs");
    assert_eq!(pc.lines().iter().filter(|line| line.starts_with(&format!("file {app}"))).count(), 1, "and in it the program that runs");
}

// ---- the build that does not start -----------------------------------------------------------------------------------------------------

#[test]
fn after_a_setup_of_a_later_version_a_build_that_fails_to_start_twice_is_offered_the_build_before_it() {
    let mut pc = Machine::person(PROFILE);
    let app = pc.app();
    setup(&mut pc, V1);
    start(&mut pc, V1, WINDOW);
    works(&mut pc, V1);
    setup(&mut pc, V2);
    // Two starts of V2 do not get to a working window (the record counts them, and the processes are gone): the third is not a start, and the card that it offers goes to the build before it, which
    // the pointer that the setup wrote names.
    assert!(matches!(start(&mut pc, V2, 201), Step::Count(_)));
    assert!(matches!(start(&mut pc, V2, 202), Step::Count(_)));
    assert_eq!(start(&mut pc, V2, 203), Step::Offer { failed: 2 });
    assert_eq!(way_back(&pc, &app), Ok(V1.to_string()));
}
