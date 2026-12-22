//! What the uninstaller of the setup program does with the `Path` of the person (`HKCU\Environment`), told over a PC in memory (`setup_model`, with the text of `release/windows/cursio.iss` itself as what
//! is run: its `[Code]` through `pascal_script`). The folder of the install is taken out of a value that holds it, and nothing is written where it is not: a setup that was run with the task of the PATH
//! off put nothing there, and a value of the person's that has an empty piece (a semicolon at its end is how many programs leave one) or is a plain string is the person's setting, which the uninstaller
//! has no reason to write again in another form. Where the folder is on the value, it is taken out and nothing else is: every empty piece stays where the person left it, so that what the setup put on
//! the value comes off it exactly. No setup, registry or installation is run: the PC is a map in memory. That `RegQueryStringValue` and `RegWriteExpandStringValue` do what the model says
//! is the passes P2 and P10 of `release/windows/SETUP_TEST.md`.

use super::pascal_script::Val;
use super::setup_model::{ENVIRONMENT, Ended, Iss, Machine, Setup};
use super::{read, unix};

const SCRIPT: &str = "release/windows/cursio.iss";
const V1: &str = "0.1.0-alpha.1";
const PROFILE: &str = r"C:\Users\Ann Lee";
/// The folder that a setup of the person above chooses for itself.
const APP: &str = r"C:\Users\Ann Lee\AppData\Local\Programs\Cursio";

fn iss() -> Iss {
    Iss::read(&unix(&read(SCRIPT)), V1)
}

#[test]
fn a_path_that_does_not_hold_the_folder_is_left_as_the_person_wrote_it_whatever_its_kind_and_its_empty_pieces() {
    let iss = iss();
    // (the value, whether Windows holds it as an expandable string): each one is a value that the uninstaller finds with no folder of Cursio's in it, and so has nothing to take out of.
    let values = [
        (r"C:\Tools;", true),
        (r"C:\Tools;", false),
        (r"C:\a;;C:\b", false),
        (r";C:\a", false),
        (";", false),
        (r"%USERPROFILE%\bin;C:\Tools", false),
        // A folder that only begins with the letters of ours, and the folder of another account, are not ours.
        (r"C:\Users\Ann Lee\AppData\Local\Programs\Cursio-old;C:\Tools;", false),
        (r"C:\Users\Bob\AppData\Local\Programs\Cursio;", true),
    ];
    for (text, expandable) in values {
        let mut pc = Machine::of(PROFILE);
        pc.set(ENVIRONMENT, "Path", text, expandable);
        let before = pc.lines();
        iss.call(&mut pc, APP, "RemoveFromUserPath", vec![Val::Text(APP.to_string())]);
        assert_eq!(pc.lines(), before, "a Path of {text:?} (expandable: {expandable}) has no folder of ours to take out, and is not written");
    }
}

#[test]
fn a_setup_with_the_path_task_off_and_its_uninstaller_leave_a_path_with_empty_pieces_exactly_as_it_was() {
    let iss = iss();
    for (text, expandable) in [(r"%USERPROFILE%\bin;C:\Tools;", true), (r"C:\Tools;;C:\Other;", false)] {
        let mut pc = Machine::person(PROFILE);
        pc.set(ENVIRONMENT, "Path", text, expandable);
        let before = pc.lines();
        assert_eq!(Setup::new(&iss, &pc).without("path").run(&mut pc, None), Ended::Whole);
        let kept = pc.value(ENVIRONMENT, "Path").map(|value| (value.text.as_str(), value.expandable));
        assert_eq!(kept, Some((text, expandable)), "a setup with the task off does not write the Path");
        iss.uninstall_from_the_list_of_apps(&mut pc);
        assert_eq!(pc.lines(), before, "{text:?}: the uninstaller leaves the PC as it was, the Path with it");
    }
}

#[test]
fn a_path_with_empty_pieces_has_every_one_of_them_back_after_the_folder_is_put_on_it_and_taken_off() {
    let iss = iss();
    // (the value before, and what it is with the folder put on it: before the semicolon that ends it, with one after the folder, so that the removal gives back what was there)
    let cases = [
        (";", format!(";{APP};")),
        (";;", format!(";;{APP};")),
        (r"C:\a;", format!(r"C:\a;{APP};")),
        (r"C:\a;;", format!(r"C:\a;;{APP};")),
        (r";C:\a", format!(r";C:\a;{APP}")),
        (r";C:\a;;C:\b;", format!(r";C:\a;;C:\b;{APP};")),
        (r"C:\a;;C:\b", format!(r"C:\a;;C:\b;{APP}")),
        (r"%USERPROFILE%\bin;;C:\Tools;", format!(r"%USERPROFILE%\bin;;C:\Tools;{APP};")),
    ];
    for (before, with) in cases {
        let mut pc = Machine::of(PROFILE);
        pc.set(ENVIRONMENT, "Path", before, false);
        iss.call(&mut pc, APP, "AddToUserPath", vec![Val::Text(APP.to_string())]);
        assert_eq!(pc.value(ENVIRONMENT, "Path").map(|value| value.text.as_str()), Some(with.as_str()), "put on {before:?}");
        iss.call(&mut pc, APP, "RemoveFromUserPath", vec![Val::Text(APP.to_string())]);
        assert_eq!(pc.value(ENVIRONMENT, "Path").map(|value| value.text.as_str()), Some(before), "taken off {with:?}");
    }
}

#[test]
fn a_path_that_the_person_took_the_folder_out_of_by_hand_is_not_written_again_by_the_uninstaller() {
    let iss = iss();
    let mut pc = Machine::person(PROFILE);
    assert_eq!(Setup::new(&iss, &pc).run(&mut pc, None), Ended::Whole);
    let app = pc.app();
    assert!(pc.value(ENVIRONMENT, "Path").is_some_and(|value| value.text.ends_with(&app)), "a setup with the task on puts the folder at the end of the Path");
    // The person edits it afterwards: the folder is gone, and the value has an empty piece and is a plain string.
    pc.set(ENVIRONMENT, "Path", r"%USERPROFILE%\bin;;C:\Tools;", false);
    let edited = pc.value(ENVIRONMENT, "Path").cloned().expect("a Path");
    iss.uninstall_from_the_list_of_apps(&mut pc);
    assert_eq!(pc.value(ENVIRONMENT, "Path"), Some(&edited), "the uninstaller finds no folder of ours in it and leaves it");
}
