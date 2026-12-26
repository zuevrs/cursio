//! What the setup and the uninstaller of Windows do to what is not theirs, told over a PC in memory (`setup_model`, with the text of `release/windows/cursio.iss` itself as what is run: its rows, and its
//! `[Code]` through `pascal_script`). Two things are asked of the script:
//!
//! - the registrations of the folder menu of Explorer and of the address `cursio://` are written only where no command of another program stands under the same name, are taken at the removal only while the
//!   command is still this setup's (read again right then), and of a key only the values that the rows write go, and the key when nothing is left in it: what a person or another program added stays;
//! - the folder of the install loses, at the removal, only what Cursio put there itself and no list of files has (the builds that the window put there when it updated, the folders of its tries that stopped,
//!   and the pointer `previous`), each after a look at it: a file or a folder of the person's own, whatever its name, stays, with the folder that holds it.
//!
//! No setup, registry, installation or shell is run: the PC is a map in memory. That Inno Setup asks the `Check` of a row of `[Registry]` where the model does, that `RegDeleteKeyIfEmpty`, `RegDeleteValue` of
//! the default value, `FindFirst` and `DirExists` do what the model says, and what `DelTree` does with a link that a person put in a folder, is owed to the passes P1 to P10 of
//! `release/windows/SETUP_TEST.md` and to `release/windows/verify_lifecycle.ps1`, which runs the same story on a disposable Windows.

use super::pascal_script::Val;
use super::setup_model::{ENVIRONMENT, Ended, Iss, Machine, Removal, Setup, Uninstaller};
use super::{read, unix};

const SCRIPT: &str = "release/windows/cursio.iss";
const V1: &str = "0.1.0-alpha.1";
const V2: &str = "0.1.0-alpha.2";
const PROFILE: &str = r"C:\Users\Ann Lee";
/// The place of the registrations that the setup makes: the classes of the person.
const CLASSES: &str = r"HKCU\Software\Classes";

fn iss(version: &str) -> Iss {
    Iss::read(&unix(&read(SCRIPT)), version)
}

/// A setup of `version` run whole over the PC with no switch.
fn setup(pc: &mut Machine, version: &str) {
    let iss = iss(version);
    assert_eq!(Setup::new(&iss, pc).run(pc, None), Ended::Whole);
}

fn text_of(pc: &Machine, key: &str, name: &str) -> Option<String> {
    pc.value(key, name).map(|value| value.text.clone())
}

/// The lines of the PC that are about the classes of the person, which only the setup and the people and programs of the tests write.
fn registrations(pc: &Machine) -> Vec<String> {
    pc.lines().into_iter().filter(|line| line.contains(r"\Software\Classes")).collect()
}

/// What another program, or the person, registered under the very names that the setup writes: a verb of the folder menu with a command of its own, a command alone on the background of a folder, and
/// a program that handles the address `cursio://`.
fn plant_foreign_registrations(pc: &mut Machine) {
    for (key, name, text) in [
        (r"Directory\shell\Cursio", "", "Open with My Tool"),
        (r"Directory\shell\Cursio", "Icon", r"C:\Tools\mytool.exe"),
        (r"Directory\shell\Cursio\command", "", r#""C:\Tools\mytool.exe" "%1""#),
        (r"Directory\Background\shell\Cursio\command", "", r#""C:\Tools\mytool.exe" --here "%V""#),
        (r"cursio", "", "URL:Another handler"),
        (r"cursio", "URL Protocol", ""),
        (r"cursio\shell\open\command", "", r#""C:\Tools\handler.exe" "%1""#),
    ] {
        pc.set(&format!(r"{CLASSES}\{key}"), name, text, false);
    }
}

#[test]
fn a_verb_of_the_folder_menu_and_an_address_that_another_program_registered_are_not_written_over_by_the_setup_and_are_left_as_they_were_by_its_uninstaller() {
    let mut pc = Machine::person(PROFILE);
    plant_foreign_registrations(&mut pc);
    let (before, planted) = (pc.lines(), registrations(&pc));
    assert!(planted.len() >= 7, "{planted:?}");

    setup(&mut pc, V1);
    assert_eq!(registrations(&pc), planted, "no row of the setup is written where the command that stands there is another program's: not its label, not its icon, not its command");
    for what in ["folder menu entry", "folder background menu entry", "address cursio://"] {
        assert!(pc.said.iter().any(|said| said.contains(what) && said.contains("leaves it as it is")), "the log of the setup says that it left the {what}: {:?}", pc.said);
    }
    // The rest of the setup is whole: the entry of the Start menu, the files and the PATH are there as they are with no foreign registration.
    assert!(pc.has(&format!(r"{}\Cursio.lnk", pc.menu())) && pc.has(&format!(r"{}\cursio-launch.exe", pc.app())), "the setup goes on to write what is its own");
    assert!(text_of(&pc, ENVIRONMENT, "Path").is_some_and(|path| path.ends_with(&pc.app())));

    assert_eq!(iss(V1).uninstall_from_the_list_of_apps(&mut pc), Removal::Done);
    assert_eq!(pc.lines(), before, "a setup and its uninstaller over a PC that has registrations of another program under the same names end in the PC that they began with");
}

#[test]
fn what_somebody_added_under_a_key_of_the_setup_stays_through_an_update_and_through_the_removal_with_the_key_that_holds_it() {
    let mut pc = Machine::person(PROFILE);
    setup(&mut pc, V1);
    let app = pc.app();
    let (menu, address) = (format!(r"{CLASSES}\Directory\shell\Cursio"), format!(r"{CLASSES}\cursio"));
    // Somebody adds a value to each of two keys of the setup, and a key under the first. A command of the shape that an earlier build wrote (no dot after the folder) is still this setup's.
    pc.set(&menu, "Position", "Top", false);
    pc.set(&format!(r"{menu}\Other"), "", "another thing", false);
    pc.set(&address, "Custom", "kept", false);
    pc.set(&format!(r"{menu}\command"), "", &format!("\"{app}\\cursio-launch.exe\" \"%1\""), false);

    setup(&mut pc, V2);
    assert_eq!(text_of(&pc, &format!(r"{menu}\command"), "").as_deref(), Some(format!("\"{app}\\cursio-launch.exe\" \"%1\\.\"").as_str()), "an update writes its command again where the command is its own");
    for (key, name, text) in [(&menu, "Position", "Top"), (&address, "Custom", "kept")] {
        assert_eq!(text_of(&pc, key, name).as_deref(), Some(text), "an update does not touch {name} of {key}");
    }

    assert_eq!(iss(V2).uninstall_from_the_list_of_apps(&mut pc), Removal::Done);
    // What the setup wrote is gone, and the keys that it left empty; what was added stays and the key that holds it stays too.
    assert_eq!(text_of(&pc, &menu, "Position").as_deref(), Some("Top"));
    assert_eq!(text_of(&pc, &format!(r"{menu}\Other"), "").as_deref(), Some("another thing"));
    assert_eq!(text_of(&pc, &address, "Custom").as_deref(), Some("kept"));
    for (key, name) in [(&menu, ""), (&menu, "Icon"), (&address, ""), (&address, "URL Protocol")] {
        assert!(pc.value(key, name).is_none(), "{name:?} of {key} is the setup's and goes");
    }
    for gone in [
        format!(r"{menu}\command"),
        format!(r"{address}\DefaultIcon"),
        format!(r"{address}\shell\open\command"),
        format!(r"{CLASSES}\Directory\Background\shell\Cursio"),
        format!(r"{CLASSES}\Directory\Background\shell\Cursio\command"),
    ] {
        assert!(!pc.has_key(&gone) && pc.value(&gone, "").is_none(), "{gone} had nothing but what the setup wrote");
    }
}

#[test]
fn a_registration_that_another_install_pointed_at_itself_after_this_setup_is_left_whole_by_the_uninstaller_and_the_others_go() {
    let mut pc = Machine::person(PROFILE);
    setup(&mut pc, V1);
    let menu = format!(r"{CLASSES}\Directory\shell\Cursio");
    let other = r#""D:\Apps\Cursio\cursio-launch.exe" "%1\.""#;
    pc.set(&format!(r"{menu}\command"), "", other, false);

    assert_eq!(iss(V1).uninstall_from_the_list_of_apps(&mut pc), Removal::Done);
    assert_eq!(text_of(&pc, &format!(r"{menu}\command"), "").as_deref(), Some(other), "a command that starts another install is not this setup's to take");
    assert_eq!(text_of(&pc, &menu, "").as_deref(), Some("Open in Cursio"), "the registration is left whole, its label with its command, for the other install to have");
    assert!(text_of(&pc, &menu, "Icon").is_some());
    // The verb on the background and the address are this setup's own, and go.
    for key in [format!(r"{CLASSES}\Directory\Background\shell\Cursio"), format!(r"{CLASSES}\cursio")] {
        assert!(!pc.has_key(&key), "{key}");
    }
}

#[test]
fn a_setup_that_is_cut_off_at_any_step_over_registrations_of_another_program_leaves_them_and_run_again_ends_where_a_whole_one_does() {
    let iss = iss(V1);
    for when in [Uninstaller::AfterRegistry, Uninstaller::First] {
        let mut before = Machine::person(PROFILE);
        plant_foreign_registrations(&mut before);
        let planted = registrations(&before);
        let mut whole = before.clone();
        assert_eq!(Setup::new(&iss, &whole).writing_the_uninstaller(when).run(&mut whole, None), Ended::Whole);
        let reference = whole.lines();
        assert_eq!(registrations(&whole), planted);
        for stop in 0..Setup::new(&iss, &before).writing_the_uninstaller(when).steps() {
            let mut cut = before.clone();
            assert_eq!(Setup::new(&iss, &cut).writing_the_uninstaller(when).run(&mut cut, Some(stop)), Ended::Killed(stop));
            assert_eq!(registrations(&cut), planted, "{when:?}, killed after {stop} steps: the registrations of the other program are as they were");
            assert_eq!(Setup::new(&iss, &cut).writing_the_uninstaller(when).run(&mut cut, None), Ended::Whole);
            assert_eq!(cut.lines(), reference, "{when:?}, killed after {stop} steps and run again");
        }
    }
}

#[test]
fn a_setup_that_is_cut_off_inside_its_own_registrations_finishes_them_when_it_is_run_again_and_does_not_take_them_for_another_program_s() {
    let iss = iss(V1);
    let before = Machine::person(PROFILE);
    let mut whole = before.clone();
    assert_eq!(Setup::new(&iss, &whole).run(&mut whole, None), Ended::Whole);
    let reference = whole.lines();
    let labels = Setup::new(&iss, &before).labels();
    let rows: Vec<usize> = labels.iter().enumerate().filter(|(_, label)| label.starts_with(r"set HKCU\Software\Classes")).map(|(at, _)| at).collect();
    assert!(rows.len() >= 10, "the rows of the registrations are steps: {labels:?}");
    for stop in rows {
        let mut cut = before.clone();
        assert_eq!(Setup::new(&iss, &cut).run(&mut cut, Some(stop)), Ended::Killed(stop));
        assert_eq!(Setup::new(&iss, &cut).run(&mut cut, None), Ended::Whole);
        assert_eq!(cut.lines(), reference, "killed after {stop} steps ({}) and run again", labels[stop]);
    }
}

/// The names of what is directly in the folder of the install, sorted.
fn names_in(pc: &Machine, folder: &str) -> Vec<String> {
    let mut names = pc.names_in(folder);
    names.sort();
    names
}

#[test]
fn the_uninstaller_takes_the_builds_the_window_put_there_and_what_it_found_to_be_one_and_leaves_every_other_file_and_folder_of_the_person_with_the_folder_that_holds_them() {
    let mut pc = Machine::person(PROFILE);
    let mut expected = pc.clone();
    setup(&mut pc, V1);
    setup(&mut pc, V2);
    let app = pc.app();
    assert!(pc.has(&format!(r"{app}\previous")), "an update keeps the build before it as `previous`");
    // What the window put there when it updated, and what a try that stopped left.
    for path in [r"0.1.0-alpha.3\cursio.exe", r"0.1.0-alpha.3\.kept", r".stage-0.1.0-alpha.4\cursio.exe", r".stage-gone-0.1.0-alpha.1\cursio.exe", r"9d8b40f12\cursio.exe"] {
        pc.put(&format!(r"{app}\{path}"), "from the window").expect("nothing is held");
    }
    // What is the person's own: files and folders of any name, a folder with a space in its name that holds a copy of the program, a folder with a build's name and no program in it, and a file with the
    // name of a build and one with the name of a try.
    let mine = [r"notes.txt", r"My Backup\cursio.exe", r"Docs\readme.txt", "0.9.9", ".stage-1", r"Keep.me\a.txt", r".stage-0.1.0-alpha.5\part.bin"];
    for path in mine {
        pc.put(&format!(r"{app}\{path}"), "mine").expect("nothing is held");
        expected.put(&format!(r"{app}\{path}"), "mine").expect("nothing is held");
    }

    assert_eq!(iss(V2).uninstall_from_the_list_of_apps(&mut pc), Removal::Done);
    assert_eq!(names_in(&pc, &app), [".stage-0.1.0-alpha.5", ".stage-1", "0.9.9", "Docs", "Keep.me", "My Backup", "notes.txt"], "only what is the person's is left in the folder");
    for path in mine {
        assert_eq!(pc.text(&format!(r"{app}\{path}")).as_deref(), Some("mine"), "{path}");
    }
    assert_eq!(pc.lines(), expected.lines(), "the PC is the one of the person with what they put in the folder, and nothing of Cursio's is left in it or beside it");
}

#[test]
fn uninstall_keeps_a_replaced_current_even_when_its_first_line_names_the_installed_build() {
    for app in [Machine::person(PROFILE).app(), r"D:\Work\Cursio".to_string()] {
        for contents in ["notes", V1, &format!("{V1}\r\nmy work"), &format!("{V2}\r\n")] {
            let mut pc = Machine::person(PROFILE);
            let installer = iss(V1);
            assert_eq!(Setup::new(&installer, &pc).in_folder(&app).run(&mut pc, None), Ended::Whole);
            let pointer = format!(r"{app}\current");
            pc.put(&pointer, contents).unwrap();
            assert_eq!(installer.uninstall_from_the_list_of_apps(&mut pc), Removal::Done);
            assert_eq!(pc.text(&pointer).as_deref(), Some(contents));
        }
    }
}

#[test]
fn a_custom_upgrade_cut_on_either_side_of_publication_can_be_retried_and_removed() {
    let app = r"D:\Work\Cursio";
    let pointer = format!(r"{app}\current");
    let mut before = Machine::person(PROFILE);
    let first = iss(V1);
    let next = iss(V2);
    assert_eq!(Setup::new(&first, &before).in_folder(app).run(&mut before, None), Ended::Whole);
    let upgrade = Setup::new(&next, &before).in_folder(app).with_the_calls_apart();
    let publish = upgrade.labels().iter().position(|label| label == &format!("write {pointer}")).unwrap();
    for stop in [publish, publish + 1] {
        let mut pc = before.clone();
        assert_eq!(upgrade.run(&mut pc, Some(stop)), Ended::Killed(stop));
        let active = if stop == publish { V1 } else { V2 };
        assert_eq!(pc.text(&pointer), Some(format!("{active}\r\n")));
        assert_eq!(upgrade.run(&mut pc, None), Ended::Whole);
        assert_eq!(next.uninstall_from_the_list_of_apps(&mut pc), Removal::Done);
        assert!(!pc.has(&pointer));
    }
}

#[test]
fn only_the_default_folder_owns_the_pointer_published_by_the_updater() {
    for custom in [false, true] {
        let mut pc = Machine::person(PROFILE);
        let app = if custom { r"D:\Work\Cursio".to_string() } else { pc.app() };
        let installer = iss(V1);
        assert_eq!(Setup::new(&installer, &pc).in_folder(&app).run(&mut pc, None), Ended::Whole);
        let pointer = format!(r"{app}\current");
        let program = format!(r"{app}\{V2}\cursio.exe");
        pc.put(&program, "updated").unwrap();
        pc.put(&pointer, format!("{V2}\r\n")).unwrap();
        assert_eq!(installer.uninstall_from_the_list_of_apps(&mut pc), Removal::Done);
        assert_eq!(pc.has(&pointer), custom);
        assert_eq!(pc.has(&program), custom);
    }
}

#[test]
fn a_file_called_previous_that_names_no_build_is_not_taken_and_the_folder_stays_with_it() {
    let mut pc = Machine::person(PROFILE);
    setup(&mut pc, V1);
    let app = pc.app();
    assert!(!pc.has(&format!(r"{app}\previous")), "a first setup writes none");
    pc.put(&format!(r"{app}\previous"), "what I did before the last release\r\n").expect("nothing is held");
    assert_eq!(iss(V1).uninstall_from_the_list_of_apps(&mut pc), Removal::Done);
    assert_eq!(pc.text(&format!(r"{app}\previous")).as_deref(), Some("what I did before the last release\r\n"));
    assert_eq!(names_in(&pc, &app), ["previous"]);
}

#[test]
fn only_a_name_that_a_build_has_is_looked_at_by_the_uninstaller() {
    let iss = iss(V1);
    let mut pc = Machine::of(PROFILE);
    let (forty, forty_one) = ("x".repeat(40), "x".repeat(41));
    for (name, build) in [
        ("0.1.0-alpha.3", true),
        ("9d8b40f12", true),
        ("v1", true),
        ("a_b+c", true),
        (forty.as_str(), true),
        (forty_one.as_str(), false),
        ("", false),
        (".", false),
        ("..", false),
        (".hidden", false),
        ("-x", false),
        ("My Backup", false),
        ("a;b", false),
        ("a\\b", false),
        ("caf\u{e9}", false),
    ] {
        assert_eq!(iss.call(&mut pc, r"C:\x", "IsBuildName", vec![Val::Text(name.to_string())]), Val::Flag(build), "{name:?}");
    }
}
