//! The entry of the Start menu in the setup and at the removal, told over a PC in memory (`setup_model`, with the text of `release/windows/cursio.iss` itself as what is run: its rows, and its `[Code]`
//! through `pascal_script`). The name of the entry does not say whose it is: another install of Cursio of the person's, or the person, may have written an entry of that name, and one that leads nowhere, has
//! arguments that somebody added or cannot be read is not shown to be this setup's. What is asked of the script:
//!
//! - the setup keeps its entry out of the log of the uninstaller (`uninsneveruninstall`), writes it where there is none or where the one that is there is its own (an update), and leaves one that is not
//!   as it is (the `Check` of the row);
//! - the uninstaller takes the entry by code, only while it is the setup's and after it has read it once more, and it stops before it runs or changes anything while an entry that is not shown to be the
//!   setup's stands under the name, whatever the log of the folder holds (a script can neither read a log nor take a record out of it): nothing is renamed, moved or made, and no name or file beside the
//!   entry is looked at or trusted;
//! - the log of an install that an earlier script made, or that a setup of an earlier script was run over, holds a record that takes the entry by its name, and the uninstaller that such an install has when
//!   the earlier script's setup was the last is the earlier script's: the one case where the name decides, and the script as it was is run to show it.
//!
//! No setup, registry, installation or shell is run: the PC is a map in memory. That Inno Setup keeps an icon with `uninsneveruninstall` out of the log, asks the `Check` of an icon where the model does, adds
//! a setup to the log that is there, asks `InitializeUninstall` first and ends the uninstaller where it says no, and that `WScript.Shell` reads a shortcut inside the uninstaller as the model does, is owed to
//! the pass P9 of `release/windows/SETUP_TEST.md`.

use super::installer::{param, params, section};
use super::pascal_script::Val;
use super::setup_model::{Ended, Iss, Logged, Machine, Removal, Setup, Uninstaller};
use super::{read, unix};

const SCRIPT: &str = "release/windows/cursio.iss";
const V1: &str = "0.1.0-alpha.1";
const V2: &str = "0.1.0-alpha.2";
const V3: &str = "0.1.0-alpha.3";
const PROFILE: &str = r"C:\Users\Ann Lee";
/// A profile with a space and letters of the Cyrillic alphabet in its name.
const CYRILLIC_PROFILE: &str = "C:\\Users\\\u{410}\u{43d}\u{43d}\u{430} \u{41b}\u{438}";
/// A folder of the person's own, with a space and Cyrillic letters in its name, that a setup is told with `/DIR`.
const CUSTOM: &str = "D:\\\u{41c}\u{43e}\u{438} \u{43f}\u{440}\u{43e}\u{433}\u{440}\u{430}\u{43c}\u{43c}\u{44b}\\Cursio";
/// The program of an install of the person's own in another folder, which an entry of another install leads to.
const OTHER: &str = r"D:\Apps\Cursio\cursio-launch.exe";
/// The name of a file that a setup once wrote beside its program to say something about its log. A file of that name proves nothing: nothing of the script writes, reads or deletes one, so it is any file.
const STALE: &str = "entry-not-in-log.txt";

fn script() -> String {
    unix(&read(SCRIPT))
}

/// The script as the setups that made the installs of the person had it before the entry was kept out of the log: the row of the entry has no flag and no check (so the log of the uninstaller takes the
/// entry by its name), and nothing asks at the start of the uninstaller or takes the entry at `usUninstall`.
fn earlier(text: &str) -> String {
    let mut old = text.to_string();
    for (from, to) in [
        ("; Flags: uninsneveruninstall; Check: EntryMayBeWritten", ""),
        ("function InitializeUninstall(): Boolean;", "function NotAnEventOfTheUninstaller(): Boolean;"),
        // MENDED to the new fact: the step holds the registrations as well now, so the entry is the one call that is taken out of it.
        ("    RemoveOwnEntry;\n    RemoveOwnRegistrations;\n", "    RemoveOwnRegistrations;\n"),
    ] {
        assert!(old.contains(from), "the text of the script as it was is made of the one that is: it has no `{from}`");
        old = old.replace(from, to);
    }
    old
}

/// A setup of `version` of the script `text` run whole over the PC with no switch.
fn setup(pc: &mut Machine, text: &str, version: &str) {
    let iss = Iss::read(text, version);
    let ended = Setup::new(&iss, pc).run(pc, None);
    assert_eq!(ended, Ended::Whole);
}

/// The uninstaller of the script `text` as the list of apps starts it, for the setup of `version`.
fn uninstall(pc: &mut Machine, text: &str, version: &str) -> Removal {
    Iss::read(text, version).uninstall_from_the_list_of_apps(pc)
}

/// The path of the entry of the Start menu that the setup writes (the row of `[Icons]`, and `.lnk`).
fn entry_of(pc: &Machine) -> String {
    format!(r"{}\Cursio.lnk", pc.menu())
}

/// The text that the model keeps an entry in, as `Setup::actions` writes it from the row of `[Icons]`: what the entry runs, the folder it runs in, the file of its icon and the id of its program.
fn entry_to(pc: &Machine, target: &str) -> String {
    format!("{target}\n{}\n{target}\ndev.cursio.terminal", pc.profile())
}

/// The same with arguments after the program: a fifth line, which only a shortcut that a person made has.
fn entry_with(pc: &Machine, target: &str, arguments: &str) -> String {
    format!("{}\n{arguments}", entry_to(pc, target))
}

/// Whether the log of the folder `app` takes the entry by its name.
fn log_takes_the_entry(pc: &Machine, app: &str) -> bool {
    let entry = entry_of(pc);
    pc.logged(app).iter().any(|item| matches!(item, Logged::File(path) if path.eq_ignore_ascii_case(&entry)))
}

/// The PC of the person as it is after an uninstaller that took all that the setup made, with `text` under the name of the entry where that is given.
fn person_with(text: Option<&str>) -> Machine {
    let mut pc = Machine::person(PROFILE);
    if let Some(text) = text {
        let entry = entry_of(&pc);
        pc.put(&entry, text).expect("nothing is held");
    }
    pc
}

/// What may stand under the name of the entry and is not the setup's of the folder `app`, as the model keeps an entry: (what it is, its text).
fn foreign(pc: &Machine, app: &str) -> Vec<(&'static str, String)> {
    let launcher = format!(r"{app}\cursio-launch.exe");
    vec![
        ("an entry of another install", entry_to(pc, OTHER)),
        ("an entry for the other program of this folder", entry_to(pc, &format!(r"{app}\cursio.cmd"))),
        ("an entry that leads to the folder itself", entry_to(pc, app)),
        ("an entry of a folder that only begins with the letters of this one", entry_to(pc, &format!(r"{app}-old\cursio-launch.exe"))),
        ("an entry for a build in this folder", entry_to(pc, &format!(r"{app}\{V1}\cursio.exe"))),
        ("an entry with a backslash after the program", entry_to(pc, &format!(r"{launcher}\"))),
        ("an entry with the path written with slashes", entry_to(pc, &launcher.replace('\\', "/"))),
        ("an entry with the path written with a short name", entry_to(pc, &launcher.replace("Ann Lee", "ANNLEE~1"))),
        ("an entry for the program of this folder with arguments that somebody added", entry_with(pc, &launcher, "--new-window")),
        ("an entry for the program of this folder with a space as its arguments", entry_with(pc, &launcher, " ")),
        ("an entry that leads nowhere", entry_to(pc, "")),
        ("a file that is no shortcut", "not a shortcut".to_string()),
        ("a file with nothing in it", String::new()),
    ]
}

/// What may stand under the name of the entry and is the setup's of the folder `app`: (what it is, its text).
fn ours(pc: &Machine, app: &str) -> Vec<(&'static str, String)> {
    let launcher = format!(r"{app}\cursio-launch.exe");
    vec![
        ("the entry as the setup wrote it", entry_to(pc, &launcher)),
        ("the entry with its arguments written as nothing", entry_with(pc, &launcher, "")),
        ("the entry with its path in capital letters", entry_to(pc, &launcher.to_uppercase())),
        ("the entry with its path in small letters", entry_to(pc, &launcher.to_lowercase())),
        ("the entry with spaces around its path", entry_to(pc, &format!("  {launcher} "))),
    ]
}

/// The names that a script that set the entry aside gave it (`.kept`, `.kept2`, and so on): nobody's now.
fn kept(entry: &str, number: u32) -> String {
    if number == 1 { format!("{entry}.kept") } else { format!("{entry}.kept{number}") }
}

/// The installs that an uninstaller of this script `now` is run over, each with how it came to be and whether the log of its folder holds a record that takes the entry by its name: the setup of this script
/// alone; a setup of an earlier script that this script's setup updated (a log is added to by the next setup, so the record of the first is still in it); and a setup of this script that a setup of an earlier
/// script was run over (a downgrade, which adds the record) and a setup of this script after that (which does not take the record out). The last setup of each is this script's, so its uninstaller is.
fn installs(now: &str) -> Vec<(&'static str, Machine, bool)> {
    let before = earlier(now);
    let mut alone = Machine::person(PROFILE);
    setup(&mut alone, now, V1);
    let mut updated = Machine::person(PROFILE);
    setup(&mut updated, &before, V1);
    setup(&mut updated, now, V2);
    let mut downgraded = Machine::person(PROFILE);
    setup(&mut downgraded, now, V1);
    setup(&mut downgraded, &before, V2);
    setup(&mut downgraded, now, V3);
    vec![
        ("an install of this script", alone, false),
        ("an install that an earlier script made and this script updated", updated, true),
        ("an install that a setup of an earlier script was run over and a setup of this script after it", downgraded, true),
    ]
}

// ---- the setup -------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_setup_writes_its_entry_as_before_keeps_it_out_of_the_log_of_the_uninstaller_and_writes_no_file_beside_it() {
    let now = script();
    let mut pc = Machine::person(PROFILE);
    setup(&mut pc, &now, V1);
    let (app, entry) = (pc.app(), entry_of(&pc));
    let launcher = format!(r"{app}\cursio-launch.exe");
    assert_eq!(pc.text(&entry), Some(entry_to(&pc, &launcher)), "the entry runs the small program of the folder, in the folder of the person");
    assert!(pc.logged(&app).contains(&Logged::File(launcher)), "the files of the setup are in the log: {:?}", pc.logged(&app));
    assert!(!log_takes_the_entry(&pc, &app), "the entry is not: nothing takes it by its name: {:?}", pc.logged(&app));
    assert!(!pc.has(&format!(r"{app}\{STALE}")), "no file is written beside the program to say something of the log");
    // The script that made the installs before this one has the entry in the log by its name, and writes the same entry and the same names.
    let mut before = Machine::person(PROFILE);
    setup(&mut before, &earlier(&now), V1);
    assert!(log_takes_the_entry(&before, &app), "the log of the earlier script takes the entry by its name: {:?}", before.logged(&app));
    assert_eq!(before.text(&entry), pc.text(&entry), "and the entry is the same");
    let (mut one, mut other) = (before.names_in(&app), pc.names_in(&app));
    one.sort();
    other.sort();
    assert_eq!(one, other, "and the folder has the same names");
}

/// A setup over an entry that is not its own does not write over it, on a first install and on an update, and says so in its log. Whatever stands there, the rest of the setup is done and the setup ends. Its
/// uninstaller stops, with nothing changed and the person told, until the entry is moved out of the way.
#[test]
fn a_setup_does_not_write_over_an_entry_that_is_not_its_own_and_the_uninstaller_after_it_stops_until_that_entry_is_moved() {
    let now = script();
    let base = Machine::person(PROFILE);
    let (app, entry) = (base.app(), entry_of(&base));
    for (what, text) in foreign(&base, &app) {
        let mut pc = base.clone();
        pc.put(&entry, text.clone()).expect("nothing is held");
        setup(&mut pc, &now, V1);
        assert_eq!(pc.text(&entry).as_deref(), Some(text.as_str()), "{what}: the entry is as it was");
        assert!(!log_takes_the_entry(&pc, &app), "{what}: and the log does not take it");
        assert!(pc.has(&format!(r"{app}\cursio-launch.exe")) && pc.has(&format!(r"{app}\current")), "{what}: all else of the setup is done");
        assert!(pc.said.iter().any(|line| line.starts_with("log: ") && line.contains("leaves it as it is")), "{what}: the log of the setup says that it left the entry: {:?}", pc.said);
        let (lines, said) = (pc.lines(), pc.said.len());
        assert_eq!(uninstall(&mut pc, &now, V1), Removal::Refused, "{what}");
        assert_eq!(pc.lines(), lines, "{what}: nothing is changed");
        let told = &pc.said[said..];
        assert!(told.iter().any(|line| line.starts_with("box: Cursio was not removed, and nothing was changed.") && line.contains("Cursio.lnk")), "{what}: the person is told, with the name: {told:?}");
        // The person moves the entry out of the way, and the uninstaller goes through, with nothing of the person's taken.
        pc.delete(&entry);
        assert_eq!(uninstall(&mut pc, &now, V1), Removal::Done, "{what}: with the entry out of the way");
        assert_eq!(pc.lines(), Machine::person(PROFILE).lines(), "{what}: all that the setup made is gone, and nothing is made under the name");
    }
    // An update: the entry that the earlier setup wrote was replaced by another install's, and the later setup leaves that one too.
    let mut pc = Machine::person(PROFILE);
    setup(&mut pc, &now, V1);
    let other = entry_to(&pc, OTHER);
    pc.put(&entry, other.clone()).expect("nothing is held");
    setup(&mut pc, &now, V2);
    assert_eq!(pc.text(&entry), Some(other.clone()), "an update leaves the entry of another install as well");
    assert!(pc.has(&format!(r"{app}\{V2}\cursio.exe")), "and is done with the rest");
    assert_eq!(uninstall(&mut pc, &now, V2), Removal::Refused);
    pc.delete(&entry);
    assert_eq!(uninstall(&mut pc, &now, V2), Removal::Done);
    assert_eq!(pc.lines(), Machine::person(PROFILE).lines());
    // The script as it was wrote over it, which is what the check is for.
    let mut pc = base.clone();
    pc.put(&entry, other).expect("nothing is held");
    setup(&mut pc, &earlier(&now), V1);
    assert_eq!(pc.text(&entry), Some(entry_to(&pc, &format!(r"{app}\cursio-launch.exe"))), "the earlier script wrote its entry over the other one");
}

/// A second install of the person's, in a folder of its own (`/DIR`), does not take the entry of the first, and its uninstaller stops while that entry stands under the name, which leads to the program of
/// the first; the first install and its entry are as they were.
#[test]
fn a_second_install_in_another_folder_leaves_the_entry_of_the_first_and_its_uninstaller_stops_until_that_entry_is_moved() {
    let now = script();
    let mut pc = Machine::person(PROFILE);
    setup(&mut pc, &now, V1);
    let (app, entry) = (pc.app(), entry_of(&pc));
    let first = entry_to(&pc, &format!(r"{app}\cursio-launch.exe"));
    let iss = Iss::read(&now, V1);
    assert_eq!(Setup::new(&iss, &pc).in_folder(CUSTOM).run(&mut pc, None), Ended::Whole);
    assert_eq!(pc.text(&entry), Some(first), "the entry of the first install is where it was, and leads to the first");
    assert!(!log_takes_the_entry(&pc, CUSTOM), "and the second does not have it in its log");
    assert!(pc.has(&format!(r"{CUSTOM}\cursio-launch.exe")), "the second install is there");
    // The list of apps names the second install now: its uninstaller stops, and nothing of either install is changed.
    let lines = pc.lines();
    assert_eq!(uninstall(&mut pc, &now, V1), Removal::Refused);
    assert_eq!(pc.lines(), lines, "the entry of the first install, and both installs, are as they were");
    // The person moves the entry, and the second install is removed; the first is there, and no entry is made under the name.
    pc.delete(&entry);
    assert_eq!(uninstall(&mut pc, &now, V1), Removal::Done);
    assert!(pc.has(&format!(r"{app}\cursio-launch.exe")), "the first install is there");
    assert!(!pc.has(&format!(r"{CUSTOM}\cursio-launch.exe")) && !pc.has(&entry), "the second is gone, and nothing is made under the name");
}

/// An update does not change whose the entry is, and writes the entry of the setup again where it is the setup's (one that leads to the program of the folder with no arguments, whatever else was changed in
/// it): the uninstaller after it takes that one as it takes any entry of the setup. An entry that somebody added arguments to is that person's, and the update leaves it.
#[test]
fn an_update_writes_the_entry_of_the_setup_again_where_it_is_the_setups_and_leaves_one_that_has_arguments_that_somebody_added() {
    let now = script();
    for (what, first) in [("an install that this script made", now.clone()), ("an install that an earlier script made", earlier(&now))] {
        let mut pc = Machine::person(PROFILE);
        setup(&mut pc, &first, V1);
        let (app, entry) = (pc.app(), entry_of(&pc));
        let launcher = format!(r"{app}\cursio-launch.exe");
        // The folder that the entry runs in was changed: it leads to the program of the folder still, with no arguments, so it is the setup's.
        pc.put(&entry, format!("{launcher}\nC:\\Elsewhere\n{launcher}\ndev.cursio.terminal")).expect("nothing is held");
        let mut owned = pc.clone();
        setup(&mut owned, &now, V2);
        assert_eq!(owned.text(&entry), Some(entry_to(&owned, &launcher)), "{what}: the update writes the entry of the setup again, as a first setup writes it");
        assert_eq!(uninstall(&mut owned, &now, V2), Removal::Done, "{what}");
        assert_eq!(owned.lines(), Machine::person(PROFILE).lines(), "{what}: the uninstaller takes the entry of the update, and nothing is left beside it");
        // Somebody added arguments to it: it is theirs now. The update leaves it as it is, and the uninstaller stops until it is moved.
        let added = entry_with(&pc, &launcher, "--new-window");
        pc.put(&entry, added.clone()).expect("nothing is held");
        setup(&mut pc, &now, V2);
        assert_eq!(pc.text(&entry), Some(added), "{what}: the update leaves the entry that has arguments");
        assert_eq!(uninstall(&mut pc, &now, V2), Removal::Refused, "{what}");
        pc.delete(&entry);
        assert_eq!(uninstall(&mut pc, &now, V2), Removal::Done, "{what}");
        assert_eq!(pc.lines(), Machine::person(PROFILE).lines(), "{what}");
    }
}

// ---- the uninstaller of this script ----------------------------------------------------------------------------------------------------

#[test]
fn the_uninstaller_takes_the_entry_that_is_the_setups_by_its_own_code_whatever_the_letters_of_its_path_and_whether_its_program_is_there() {
    let now = script();
    for (kind, installed, _) in installs(&now) {
        let (app, entry) = (installed.app(), entry_of(&installed));
        for (what, text) in ours(&installed, &app) {
            let mut pc = installed.clone();
            pc.put(&entry, text).expect("nothing is held");
            assert_eq!(uninstall(&mut pc, &now, V3), Removal::Done, "{kind}: {what}");
            assert_eq!(pc.lines(), Machine::person(PROFILE).lines(), "{kind}: {what}: the entry is gone with all that the setup made, and nothing of the person's differs");
        }
        // The program that it leads to is gone already: what is read is where the entry leads, and not whether that is there.
        let mut pc = installed.clone();
        pc.delete(&format!(r"{app}\cursio-launch.exe"));
        assert_eq!(uninstall(&mut pc, &now, V3), Removal::Done, "{kind}");
        assert_eq!(pc.lines(), Machine::person(PROFILE).lines(), "{kind}: the entry goes also when its program is already gone");
        // A person who took the entry away leaves nothing to look at: nothing is made under the name, and the uninstaller does not stop.
        let mut pc = installed.clone();
        pc.delete(&entry);
        assert_eq!(uninstall(&mut pc, &now, V3), Removal::Done, "{kind}");
        assert_eq!(pc.lines(), Machine::person(PROFILE).lines(), "{kind}: nothing is left, and nothing is made");
    }
}

/// Whatever stands under the name and is not shown to be the setup's stops the uninstaller at its start, with nothing run, taken or changed, and the person is told with the name. It does not depend on what
/// the log of the folder holds (which the script cannot read): an install of this script, one that an earlier script made, and one that an earlier script's setup was run over all stop, and all go through once
/// the entry is out of the way. The record that takes the entry by its name is in the logs of the last two, before the uninstaller and after it.
#[test]
fn an_entry_that_is_not_the_setups_stops_the_uninstaller_with_nothing_changed_whatever_the_log_of_the_folder_holds() {
    let now = script();
    for (kind, installed, takes) in installs(&now) {
        let (app, entry) = (installed.app(), entry_of(&installed));
        assert_eq!(log_takes_the_entry(&installed, &app), takes, "{kind}: whether the log has a record that takes the entry by its name: {:?}", installed.logged(&app));
        for (what, text) in foreign(&installed, &app) {
            let mut pc = installed.clone();
            pc.put(&entry, text.clone()).expect("nothing is held");
            let (lines, said) = (pc.lines(), pc.said.len());
            assert_eq!(uninstall(&mut pc, &now, V3), Removal::Refused, "{kind}: {what}");
            assert_eq!(pc.lines(), lines, "{kind}: {what}: nothing is changed, not a file, a key, the entry or what is beside it");
            let told = &pc.said[said..];
            assert!(told.iter().any(|line| line.starts_with("box: Cursio was not removed, and nothing was changed.") && line.contains("Cursio.lnk")), "{kind}: {what}: the person is told, with the name: {told:?}");
            assert!(told.iter().any(|line| line.starts_with("log: ") && line.contains("may take it away by its name")), "{kind}: {what}: the log of the uninstaller says why: {told:?}");
            assert!(!told.iter().any(|line| line.starts_with("ran ")), "{kind}: {what}: no program was run, so the session server was not asked to end: {told:?}");
            // The person moves the entry out of the way, and the uninstaller goes through, with nothing of the person's taken.
            pc.delete(&entry);
            assert_eq!(uninstall(&mut pc, &now, V3), Removal::Done, "{kind}: {what}: with the entry out of the way");
            assert_eq!(pc.lines(), Machine::person(PROFILE).lines(), "{kind}: {what}: the PC is the person's own");
        }
    }
}

// ---- the uninstaller of an earlier script ----------------------------------------------------------------------------------------------

/// An install whose uninstaller is the earlier script's (no update reached it, or a setup of the earlier script was the last one run over it) has nothing in this script that reaches it: its log takes the
/// entry by its name, whoever wrote it last (the script as it was is run, and shows it). This is what the earlier script did, and it is written down as that; the next setup of this script is what puts
/// the uninstaller that asks in its place.
#[test]
fn an_install_whose_uninstaller_is_the_earlier_scripts_takes_the_entry_by_its_name() {
    let now = script();
    let before = earlier(&now);
    let mut never = Machine::person(PROFILE);
    setup(&mut never, &before, V1);
    let mut downgraded = Machine::person(PROFILE);
    setup(&mut downgraded, &now, V1);
    setup(&mut downgraded, &before, V2);
    for (what, installed) in [("an install that no update reached", never), ("an install that a setup of this script made and a setup of the earlier script was run over", downgraded)] {
        let entry = entry_of(&installed);
        let mut pc = installed.clone();
        let other = entry_to(&pc, OTHER);
        pc.put(&entry, other).expect("nothing is held");
        assert_eq!(uninstall(&mut pc, &before, V2), Removal::Done, "{what}");
        assert_eq!(pc.lines(), Machine::person(PROFILE).lines(), "{what}: the log takes the entry that stands under the name, which is the one of another install: that is the earlier script");
    }
}

// ---- a file with the name of an old note -----------------------------------------------------------------------------------------------

/// A file called `entry-not-in-log.txt` in the folder of an install (a setup once wrote one; anyone may make one) proves nothing: no part of the script writes, reads or deletes it. Over an entry that is not the
/// setup's the uninstaller stops, with the file there as it stops without it, and the setup leaves the entry and the file; over the entry of the setup the uninstaller goes through; in a folder that was told
/// with `/DIR` the file is somebody's own and is the one thing that is left.
#[test]
fn a_file_that_is_called_like_an_old_note_proves_nothing_and_is_not_touched() {
    let now = script();
    for (kind, installed, _) in installs(&now) {
        let (app, entry) = (installed.app(), entry_of(&installed));
        let marker = format!(r"{app}\{STALE}");
        for (what, text) in [("what a setup once wrote", "The entry of the Start menu is not in the log of the uninstaller of this folder.\r\n"), ("nothing", ""), ("another thing", "somebody's own words")] {
            // Over an entry of another install the uninstaller stops, as it does where the file is not there; a setup leaves both.
            let mut pc = installed.clone();
            pc.put(&marker, text).expect("nothing is held");
            let other = entry_to(&pc, OTHER);
            pc.put(&entry, other.clone()).expect("nothing is held");
            let lines = pc.lines();
            assert_eq!(uninstall(&mut pc, &now, V3), Removal::Refused, "{kind}, {what}");
            assert_eq!(pc.lines(), lines, "{kind}, {what}: nothing is changed, the file included");
            let mut again = pc.clone();
            setup(&mut again, &now, V3);
            assert_eq!(again.text(&entry), Some(other), "{kind}, {what}: a setup leaves the entry of another install");
            assert_eq!(again.text(&marker).as_deref(), Some(text), "{kind}, {what}: and the file, which it did not write, as it was");
            // Over the entry of the setup the uninstaller goes through, and a file outside its log now survives even in the default folder.
            let mut pc = installed.clone();
            pc.put(&marker, text).expect("nothing is held");
            assert_eq!(uninstall(&mut pc, &now, V3), Removal::Done, "{kind}, {what}");
            let mut expected = Machine::person(PROFILE);
            expected.put(&marker, text).expect("the old note is the person's file");
            assert_eq!(pc.lines(), expected.lines(), "{kind}, {what}: the entry is taken and only the unowned note remains in the folder");
        }
    }
    // A folder that was told with `/DIR` and has such a file of somebody's own: the setup does not write it, change it or ask about it, and the uninstaller leaves it.
    let mut pc = Machine::person(PROFILE);
    let marker = format!(r"{CUSTOM}\{STALE}");
    pc.put(&marker, "somebody's own file").expect("nothing is held");
    let iss = Iss::read(&now, V1);
    assert_eq!(Setup::new(&iss, &pc).in_folder(CUSTOM).run(&mut pc, None), Ended::Whole);
    assert_eq!(pc.text(&marker).as_deref(), Some("somebody's own file"), "the setup leaves the file as it was");
    assert_eq!(uninstall(&mut pc, &now, V1), Removal::Done);
    assert_eq!(pc.names_in(CUSTOM), [STALE], "the file that is not the setup's is the one thing that is left in the folder");
    assert_eq!(pc.text(&marker).as_deref(), Some("somebody's own file"), "and it is as it was");
}

// ---- the names beside the entry --------------------------------------------------------------------------------------------------------

/// Names beside the entry (`Cursio.lnk.kept` and the ones after it) are there, whatever put them there (a script that moved the entry aside, a person, another program): with a real link in them or with
/// nothing of one, under every one of the nine that a script that moved things used, and with the entry under the name or not. The uninstaller does not look at them, take them, give one back under the name or
/// move anything to one: each is on the PC after it as it was before, and the entry is taken, or left with the uninstaller stopped, as its owner says.
#[test]
fn names_beside_the_entry_are_neither_taken_nor_given_back_and_nothing_is_moved_to_them() {
    let now = script();
    for (kind, installed, _) in installs(&now) {
        let (app, entry) = (installed.app(), entry_of(&installed));
        let real = entry_to(&installed, OTHER);
        // (what stands under the name, the text of it, what the uninstaller does)
        let under_the_name = [("the entry of the setup", Some(entry_to(&installed, &format!(r"{app}\cursio-launch.exe"))), Removal::Done), ("an entry of another install", Some(real.clone()), Removal::Refused), ("nothing", None, Removal::Done)];
        for (what, under, removal) in under_the_name {
            for (shape, stale) in [("a real link", real.clone()), ("something that is no link", "not a link".to_string())] {
                for count in [1, 2, 9] {
                    let mut pc = installed.clone();
                    match &under {
                        Some(text) => pc.put(&entry, text.clone()).expect("nothing is held"),
                        None => {
                            pc.delete(&entry);
                        }
                    }
                    let mut expected = Machine::person(PROFILE);
                    for number in 1..=count {
                        pc.put(&kept(&entry, number), stale.clone()).expect("nothing is held");
                        expected.put(&kept(&entry, number), stale.clone()).expect("nothing is held");
                    }
                    let lines = pc.lines();
                    let why = format!("{kind}: {what}, {count} names with {shape}");
                    assert_eq!(uninstall(&mut pc, &now, V3), removal, "{why}");
                    let wanted = if removal == Removal::Refused { lines } else { expected.lines() };
                    assert_eq!(pc.lines(), wanted, "{why}: each of the names is as it was, nothing is under the name that was not, and the entry is taken or left as its owner says");
                }
            }
        }
    }
}

// ---- an entry that a program holds -----------------------------------------------------------------------------------------------------

/// A program that holds a file (the shell, a scanner) lets no one write or delete it. The setup does not try to write over an entry of another install, and the uninstaller stops for one: the entry that a
/// program holds is as it was, whole. The entry of the setup that a program holds is not taken (it cannot be) and is left, with the rest gone.
#[test]
fn an_entry_that_a_program_holds_is_left_as_it_is_by_the_setup_and_by_the_uninstaller() {
    let now = script();
    let base = Machine::person(PROFILE);
    let (app, entry) = (base.app(), entry_of(&base));
    let other = entry_to(&base, OTHER);
    let own = entry_to(&base, &format!(r"{app}\cursio-launch.exe"));
    // A setup over an entry of another install that a program holds: nothing is written, and the setup goes to its end.
    let mut pc = base.clone();
    pc.put(&entry, other.clone()).expect("nothing is held");
    pc.hold(&entry);
    setup(&mut pc, &now, V1);
    assert_eq!(pc.text(&entry), Some(other.clone()), "the entry that is held is whole, and not the setup's");
    // Its uninstaller stops, as it does where nothing is held; the program lets go and the person moves the entry, and the uninstaller goes through.
    let lines = pc.lines();
    assert_eq!(uninstall(&mut pc, &now, V1), Removal::Refused);
    assert_eq!(pc.lines(), lines);
    pc.release(&entry);
    pc.delete(&entry);
    assert_eq!(uninstall(&mut pc, &now, V1), Removal::Done);
    assert_eq!(pc.lines(), Machine::person(PROFILE).lines(), "and the rest is the person's own");
    for (kind, installed, _) in installs(&now) {
        // An entry of another install that is held stops the uninstaller, and is as it was.
        let mut pc = installed.clone();
        pc.put(&entry, other.clone()).expect("nothing is held");
        pc.hold(&entry);
        let lines = pc.lines();
        assert_eq!(uninstall(&mut pc, &now, V3), Removal::Refused, "{kind}");
        assert_eq!(pc.lines(), lines, "{kind}");
        assert_eq!(pc.text(&entry), Some(other.clone()), "{kind}");
        // The entry of the setup that a program holds cannot be taken, by the code or by a record of the log: it is left, and all the rest goes.
        let mut pc = installed.clone();
        pc.hold(&entry);
        assert_eq!(uninstall(&mut pc, &now, V3), Removal::Done, "{kind}");
        assert_eq!(pc.text(&entry), Some(own.clone()), "{kind}: the entry of the setup that a program holds stays, whole");
        pc.release(&entry);
        assert_eq!(pc.lines(), person_with(Some(own.as_str())).lines(), "{kind}: and nothing else of the setup is left");
    }
}

// ---- the paths -------------------------------------------------------------------------------------------------------------------------

/// What the script reads out of an entry: whether it is the setup's, which is where it leads (as it was written) being the small program of the folder of the setup with no arguments after it, in a folder that
/// the setup chose and in one that it was told, in a profile with a space and with Cyrillic letters; nothing for an entry that is not there, and a no for one that leads nowhere or that Windows cannot open
/// (which the `except` of the script takes). The letters of a path count as one; a path that is written in another way (a slash, a short name, a dot, a backslash after it) is not shown to be the same, and one
/// with any argument, a space included, is a person's.
#[test]
fn the_script_takes_an_entry_for_the_setups_only_where_it_leads_to_the_program_of_the_folder_with_no_arguments() {
    let iss = Iss::read(&script(), V1);
    for (profile, folder) in [(PROFILE, None), (CYRILLIC_PROFILE, None), (PROFILE, Some(CUSTOM))] {
        let mut pc = Machine::person(profile);
        let app = folder.map_or_else(|| pc.app(), str::to_string);
        let entry = entry_of(&pc);
        let launcher = format!(r"{app}\cursio-launch.exe");
        // (where the entry is written to lead, its arguments, whether it is the setup's)
        let cases = [
            (launcher.clone(), "", true),
            (launcher.to_uppercase(), "", true),
            (launcher.to_lowercase(), "", true),
            (format!("  {launcher} "), "", true),
            (launcher.clone(), "--new-window", false),
            (launcher.clone(), " ", false),
            (launcher.clone(), r#""C:\My Projects""#, false),
            (format!(r"{launcher}\"), "", false),
            (launcher.replace('\\', "/"), "", false),
            (format!(r"{app}\.\cursio-launch.exe"), "", false),
            (format!(r"{app}-old\cursio-launch.exe"), "", false),
            (format!(r"{app}\cursio-launch.exe.old"), "", false),
            (format!(r"{app}\cursio.cmd"), "", false),
            (format!(r"{app}\{V1}\cursio.exe"), "", false),
            (app.clone(), "", false),
            (OTHER.to_string(), "", false),
            (String::new(), "", false),
        ];
        for (leads_to, arguments, is_ours) in cases {
            let written = entry_with(&pc, &leads_to, arguments);
            pc.put(&entry, written).expect("nothing is held");
            let asked = vec![Val::Text(entry.clone())];
            assert_eq!(iss.call(&mut pc, &app, "IsOurEntry", asked), Val::Flag(is_ours), "{profile}, {app}: an entry that leads to {leads_to:?} with {arguments:?}");
            assert_eq!(iss.call(&mut pc, &app, "EntryIsInTheWay", Vec::new()), Val::Flag(!is_ours), "{profile}, {app}: whether an entry that leads to {leads_to:?} with {arguments:?} is in the way");
        }
        // What cannot be read is not shown to be anyone's, and is in the way; what is not there is neither.
        for text in [Some("not a shortcut"), Some(""), None] {
            match text {
                Some(written) => pc.put(&entry, written).expect("nothing is held"),
                None => {
                    pc.delete(&entry);
                }
            }
            let asked = vec![Val::Text(entry.clone())];
            assert_eq!(iss.call(&mut pc, &app, "IsOurEntry", asked), Val::Flag(false), "whether {text:?} is the setup's");
            assert_eq!(iss.call(&mut pc, &app, "EntryIsInTheWay", Vec::new()), Val::Flag(text.is_some()), "whether {text:?} is in the way");
        }
    }
}

/// A setup into a folder with a space and Cyrillic letters in its name that the person told it with `/DIR` writes the entry that leads to the program of that folder, and its uninstaller takes that entry, and
/// the folder is empty after it.
#[test]
fn a_setup_into_a_folder_that_it_was_told_writes_an_entry_that_leads_there_and_its_uninstaller_takes_that_one() {
    let now = script();
    let mut pc = Machine::person(PROFILE);
    let iss = Iss::read(&now, V1);
    assert_eq!(Setup::new(&iss, &pc).in_folder(CUSTOM).run(&mut pc, None), Ended::Whole);
    let entry = entry_of(&pc);
    assert_eq!(pc.text(&entry), Some(entry_to(&pc, &format!(r"{CUSTOM}\cursio-launch.exe"))), "the entry leads to the program of the folder that the setup was told");
    assert_eq!(uninstall(&mut pc, &now, V1), Removal::Done);
    assert!(!pc.has(&entry), "the entry is gone");
    assert!(pc.names_in(CUSTOM).is_empty(), "and nothing of the setup is left in the folder: {:?}", pc.names_in(CUSTOM));
}

// ---- a setup that is cut off -----------------------------------------------------------------------------------------------------------

/// A setup that is killed at any step, over an entry of another install, leaves that entry as it was; run again it ends where a whole setup does. The model tells both orders of the log.
#[test]
fn a_setup_that_is_cut_off_at_any_step_over_an_entry_of_another_install_leaves_that_entry_and_run_again_ends_where_a_whole_one_does() {
    let iss = Iss::read(&script(), V1);
    for when in [Uninstaller::AfterRegistry, Uninstaller::First] {
        let mut before = Machine::person(PROFILE);
        let (entry, other) = (entry_of(&before), entry_to(&before, OTHER));
        before.put(&entry, other.clone()).expect("nothing is held");
        let mut whole = before.clone();
        assert_eq!(Setup::new(&iss, &whole).writing_the_uninstaller(when).run(&mut whole, None), Ended::Whole);
        let reference = whole.lines();
        assert_eq!(whole.text(&entry), Some(other.clone()), "{when:?}: a whole setup leaves the entry");
        for stop in 0..Setup::new(&iss, &before).writing_the_uninstaller(when).steps() {
            let mut cut = before.clone();
            assert_eq!(Setup::new(&iss, &cut).writing_the_uninstaller(when).run(&mut cut, Some(stop)), Ended::Killed(stop));
            assert_eq!(cut.text(&entry), Some(other.clone()), "{when:?}, killed after {stop} steps: the entry of the other install is as it was");
            assert_eq!(Setup::new(&iss, &cut).writing_the_uninstaller(when).run(&mut cut, None), Ended::Whole);
            assert_eq!(cut.lines(), reference, "{when:?}, killed after {stop} steps and run again");
        }
    }
}

// ---- the script as text ----------------------------------------------------------------------------------------------------------------

/// A fault of the script itself is not taken by the `except` of the script: where it reads a name that it does not have inside the `try` (where the program is read, and where the arguments are), the model stops and
/// says the name, and does not go on as if the PC had raised an error.
#[test]
fn an_except_takes_what_the_pc_raises_and_hides_no_fault_of_the_script() {
    for (broken, instead) in [("    Target := Link.TargetPath;", "    Target := Nowhere;"), ("    Arguments := Link.Arguments;", "    Arguments := Nowhere;")] {
        let text = script().replace(broken, instead);
        assert!(text.contains(instead), "the text of the script with a fault in it is made of the one that is: it has no `{broken}`");
        let iss = Iss::read(&text, V1);
        assert!(iss.unknown_words().iter().any(|word| word.contains("`nowhere`")), "the reading of the code names the word that it lacks: {:?}", iss.unknown_words());
        let mut pc = Machine::person(PROFILE);
        let (app, entry) = (pc.app(), entry_of(&pc));
        let other = entry_to(&pc, OTHER);
        pc.put(&entry, other).expect("nothing is held");
        let stopped = iss.try_call(&mut pc, &app, "IsOurEntry", vec![Val::Text(entry)]);
        let why = stopped.expect_err("a name that the script does not have stops it");
        assert!(why.contains("nowhere") && !why.starts_with("an error of the PC"), "{why}");
    }
}

/// The script as text: the row of the entry keeps it out of the log and asks before it is written, no file is written for the uninstaller to find, the uninstaller asks at its start and always, takes the entry in
/// one place and only after it has read the entry again, and moves, renames and looks at nothing beside the entry; and the entry is read inside a `try`, with its arguments.
#[test]
fn the_script_keeps_the_entry_out_of_the_log_asks_before_it_writes_and_before_it_takes_and_reads_the_entry_inside_a_try() {
    let text = script();
    let iss = Iss::read(&text, V1);
    let unknown = iss.unknown_words();
    assert!(unknown.is_empty(), "what a compiler would refuse, or the model lacks: {unknown:#?}");
    for routine in ["IsOurEntry", "EntryName", "EntryIsInTheWay", "EntryMayBeWritten", "RemoveOwnEntry", "InitializeUninstall"] {
        assert!(iss.has_routine(routine), "{SCRIPT} has no {routine}");
    }
    // The row of the entry: out of the log (the flag that Inno Setup has for it), and a check that the script has.
    let rows: Vec<Vec<(String, String)>> = section(&text, "Icons").iter().map(|line| line.trim()).filter(|line| !line.is_empty() && !line.starts_with(';')).map(params).collect();
    assert_eq!(rows.len(), 1, "one entry of the Start menu: {rows:?}");
    let flags: Vec<&str> = param(&rows[0], "Flags").unwrap_or_default().split_whitespace().collect();
    assert!(flags.contains(&"uninsneveruninstall"), "the uninstaller of Inno Setup takes an icon by its name, whoever wrote it, unless the row says that it never does: {flags:?}");
    assert_eq!(param(&rows[0], "Check"), Some("EntryMayBeWritten"), "the entry is written over nothing that is not the setup's");
    assert!(param(&rows[0], "Parameters").is_none(), "the entry has no arguments, which is what the code asks of the entry that is the setup's");
    let (name, program) = (param(&rows[0], "Name").expect("a name"), param(&rows[0], "Filename").expect("a program"));
    assert!(text.contains(&format!("ExpandConstant('{name}.lnk')")), "the entry that the code looks at is the one of the row: {name}");
    assert!(text.contains(&format!("CompareText(Trim(Target), ExpandConstant('{program}')) = 0")), "the program that the code asks for is the one that the row runs: {program}");
    // The only post-copy operation publishes the pointer. No shortcut note is installed.
    for row in section(&text, "Files").iter().map(|line| line.trim()).filter(|line| line.starts_with("Source:")).map(params) {
        let publish = param(&row, "Source") == Some(r"{#Source}\current");
        assert_eq!(param(&row, "AfterInstall"), publish.then_some("CommitCurrent"), "{row:?}");
    }
    // The uninstaller asks at its start, always: the entry alone decides, and what asks changes nothing.
    let initialize = text.split("function InitializeUninstall(): Boolean;").nth(1).and_then(|rest| rest.split("\nend;\n").next()).expect("the script has `function InitializeUninstall(): Boolean;`");
    assert!(initialize.contains("if EntryIsInTheWay then") && initialize.contains("Result := False;"), "{initialize}");
    for word in ["FileExists", "DeleteFile", "SaveStringToFile", "DelTree"] {
        assert!(!initialize.contains(word), "what asks at the start is the entry and nothing else, and changes nothing (`{word}`): {initialize}");
    }
    // It takes the entry in one place, after it has read the entry again, at the step before the log is taken.
    let take = text.split("procedure RemoveOwnEntry;").nth(1).and_then(|rest| rest.split("\nend;\n").next()).expect("the script has `procedure RemoveOwnEntry;`");
    let (asked, deleted) = (take.find("IsOurEntry(EntryName)").expect("the entry is read again before it is taken"), take.find("DeleteFile(EntryName)").expect("and taken"));
    assert!(asked < deleted, "{take}");
    // CommitCurrent publishes outside the log. Check ownership before the log removes the executable that proves the pointer belongs here.
    assert_eq!(text.matches("DeleteFile(").count(), 3);
    let current = text.split("procedure RemoveOwnCurrent(Folder: String);").nth(1).and_then(|rest| rest.split("\nend;\n").next()).unwrap();
    let mut rest = current;
    for guard in [
        r"Path := Folder + '\current';",
        "if not LoadStringFromFile(Path, Contents) then\n    exit;",
        "if not LoadStringsFromFile(Path, Lines) then\n    exit;",
        "if GetArrayLength(Lines) <> 1 then\n    exit;",
        "if Contents <> Lines[0] + #13#10 then\n    exit;",
        "if Lines[0] <> '{#Version}' then",
        r"if CompareText(Folder, Plain(ExpandConstant('{localappdata}\Programs\Cursio'))) <> 0 then",
        "if not IsBuildName(Lines[0]) then\n    exit;",
        "if FileExists(Folder + '\\' + Lines[0] + '\\cursio.exe') then\n    DeleteFile(Path);",
    ] {
        rest = rest.split_once(guard).unwrap_or_else(|| panic!("missing or out of order: {guard}")).1;
    }
    assert!(text.contains("if IsPointer(Folder + '\\previous') then\n    DeleteFile(Folder + '\\previous');"), "the pointer is read before it is deleted");
    assert!(text.contains("  if CurUninstallStep = usUninstall then\n  begin\n    RemoveOwnEntry;\n    RemoveOwnRegistrations;\n    RemoveOwnCurrent(Plain(ExpandConstant('{app}')));\n  end;\n"), "the entry and pointer are taken before the log");
    let check = text.split("function EntryMayBeWritten: Boolean;").nth(1).and_then(|rest| rest.split("\nend;\n").next()).expect("the script has `function EntryMayBeWritten: Boolean;`");
    assert!(!check.contains("DeleteFile") && !check.contains("SaveStringToFile"), "what is asked before the entry is written changes nothing: {check}");
    assert_eq!(text.matches("AfterInstall").count(), 1);
    assert!(text.contains("BeforeInstall: KeepPrevious; AfterInstall: CommitCurrent"));
    // Nothing is moved, renamed or looked for beside the entry, and no note is written, read or deleted.
    for word in ["RenameFile", "FileCopy", ".kept", "SetAside", "PutBack", "entry-not-in-log", "NoteName"] {
        assert!(!text.contains(word), "{SCRIPT} has `{word}`: a name beside the entry is nobody's to look at, and a file beside the program proves nothing");
    }
    // MENDED to the new fact: a search of a folder is in the script now, in ONE place and not beside the entry: the folder of the install, for the builds that the window put there (`RemoveLeftBuilds`;
    // `setup_model_foreign_tests` holds what it takes and what it leaves). Nothing else of the script looks for a name.
    let (before, after) = text.split_once("procedure RemoveLeftBuilds(Folder: String);").expect("the script has `RemoveLeftBuilds`");
    let outside = format!("{before}{}", after.split_once("\nend;\n").expect("the routine ends").1);
    for word in ["FindFirst", "FindNext"] {
        assert!(text.contains(word) && !outside.contains(word), "{SCRIPT}: `{word}` is for the folder of the install in RemoveLeftBuilds alone, and no name beside the entry is looked for");
    }
    // The reading of the entry stays inside a `try`, the program and the arguments both, and the arguments are asked about before the program is compared.
    let body = text.split("function IsOurEntry(Entry: String): Boolean;").nth(1).and_then(|rest| rest.split("\nend;\n").next()).expect("the script has `function IsOurEntry`");
    let places = ["\n  try\n", "CreateOleObject('WScript.Shell')", "Link.TargetPath", "Link.Arguments", "if Arguments = '' then", "\n  except\n"].map(|needle| body.find(needle).unwrap_or_else(|| panic!("`IsOurEntry` has no `{needle}`")));
    assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "the entry is read between `try` and `except`, and the arguments are asked about before the program is compared: {body}");
}
