//! The Manager rows of a computer in Settings, Computers (`computer_work_rows.rs`, `Pick::ComputerForWork`): no computer is listed until a folder is typed for it and `Allow` is pressed; `Cancel` and Escape
//! write nothing; a write that fails keeps the folder for another press; the switch takes a computer back and allows it again with the number it had; and what the file says after each choice is what the rows
//! draw. The file is a string here: a choice is written with `config_edit::apply` and the window is told what the file says now (`show`), as the app does, so nothing is read from or written to a disk.

use super::keyboard_page::{hit, touch};
use super::*;
use crate::config_edit;
use crate::dispatch::real::allowances;
use crate::settings_ui::computer_work_rows::work_folder_to_add;

const FILE: &str = "remote_control = true\n\n[orchestration]\nenabled = true\n\n[[machine]]\nname = \"box\"\nhost = \"me@box.example\"\n\n[[machine]]\nname = \"studio\"\nhost = \"me@studio.local\"\n";

/// A file with a computer that was taken back (it keeps its folder) and one that is allowed and lists no folder.
const LISTED: &str = "remote_control = true\n\n[orchestration]\nenabled = true\n\n[[orchestration.computer]]\nname = \"box\"\nworkers = 0\nfolders = [\"/srv/app\"]\n\n[[orchestration.computer]]\nname = \"studio\"\nworkers = 2\n\n[[machine]]\nname = \"box\"\nhost = \"me@box.example\"\n\n[[machine]]\nname = \"studio\"\nhost = \"me@studio.local\"\n";

fn read(file: &str) -> Config {
    Config::parse(file).expect("the file reads")
}

fn type_folder(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_field("work-folder", text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn in_the_box(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).computers.allow.read(cx).text().to_string())
}

fn note(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    cx.update(|cx| view.read(cx).computers.allow_note.clone())
}

/// What the app does with a choice: the file takes it, and the window is told what the file says now.
fn written(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, file: &mut String, pick: &Pick) {
    *file = config_edit::apply(file, &pick.changes()).expect("the file takes the choice");
    let config = read(file);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
}

fn listed(file: &str) -> Vec<(String, u32, Vec<String>)> {
    read(file).orchestration.computers.into_iter().map(|one| (one.name, one.workers, one.folders)).collect()
}

#[gpui_kit::test]
fn a_computer_is_allowed_only_by_a_folder_that_is_typed_and_the_file_keeps_what_was_chosen(cx: &mut TestAppContext) {
    let mut file = FILE.to_string();
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &read(&file));
    let (picks, _listening) = listen(cx, &view);
    // A computer that no entry lists has the one button that allows it and one sentence: no switch, no folder, no form. Only the line that is pressed open has them.
    touch(cx, handle, &view, "machine-row-0");
    let first = drawn(cx, handle);
    for there in ["machine-work-allow-0", "machine-work-note-0"] {
        assert!(first.has(there), "{there}: {:?}", first.0.keys().collect::<Vec<_>>());
    }
    for gone in ["machine-work-0", "machine-work-folder", "machine-work-add-open-0", "machine-work-allow-1"] {
        assert!(!first.has(gone), "{gone} is not drawn before the button is pressed, nor for a line that is not open");
    }
    assert!(picks.borrow().is_empty(), "drawing the rows lists no computer: {:?}", picks.borrow());
    // The button opens the form and chooses nothing; Return with nothing typed says why under the box and writes nothing.
    touch(cx, handle, &view, "machine-work-allow-0");
    let form = drawn(cx, handle);
    for there in ["machine-work-folder", "machine-work-add", "machine-work-cancel", "machine-work-folder-note"] {
        assert!(form.has(there), "{there}: {:?}", form.0.keys().collect::<Vec<_>>());
    }
    assert!(!form.has("machine-work-allow-0"), "the form stands where the button was");
    hit(cx, handle, "enter");
    assert!(picks.borrow().is_empty(), "a folder is needed: {:?}", picks.borrow());
    assert_eq!(note(cx, &view).as_deref(), Some("Type a folder on that computer"));
    // The folder, with room round it, allows the computer for one worker as it stands.
    type_folder(cx, handle, &view, "  /srv/app  ");
    hit(cx, handle, "enter");
    let allowed = Pick::ComputerForWork { name: "box".into(), workers: Some(1), folders: Some(vec!["/srv/app".into()]) };
    assert_eq!(*picks.borrow(), [allowed.clone()]);
    assert!(!drawn(cx, handle).has("machine-work-folder"), "the form is put away with the press");
    written(cx, handle, &view, &mut file, &allowed);
    assert_eq!(listed(&file), [("box".to_string(), 1, vec!["/srv/app".to_string()])], "{file}");
    assert_eq!(allowances(&read(&file)).iter().map(|one| (one.name.as_str(), one.workers)).collect::<Vec<_>>(), [("box", 1)], "the dispatch reads it");
    // What the file says is what the rows draw: the switch, the number of workers, the folder.
    let shown = drawn(cx, handle);
    for there in ["machine-work-0", "machine-work-workers-0-down", "machine-work-workers-0-up", "machine-work-folder-0-0", "machine-work-add-open-0"] {
        assert!(shown.has(there), "{there}: {:?}", shown.0.keys().collect::<Vec<_>>());
    }
    assert!(!shown.has("machine-work-allow-0") && !shown.has("machine-work-allow-1"), "the other computer is not listed by it, and the button is gone for the one that is");
    // One more worker is one choice that writes the number and nothing else of the entry.
    picks.borrow_mut().clear();
    touch(cx, handle, &view, "machine-work-workers-0-up");
    let more = Pick::ComputerForWork { name: "box".into(), workers: Some(2), folders: None };
    assert_eq!(*picks.borrow(), [more.clone()]);
    written(cx, handle, &view, &mut file, &more);
    assert_eq!(listed(&file), [("box".to_string(), 2, vec!["/srv/app".to_string()])], "{file}");
    // The switch takes it back: the entry and its folder stay written with no workers, and nothing is allowed.
    picks.borrow_mut().clear();
    touch(cx, handle, &view, "machine-work-0");
    let back = Pick::ComputerForWork { name: "box".into(), workers: Some(0), folders: None };
    assert_eq!(*picks.borrow(), [back.clone()]);
    written(cx, handle, &view, &mut file, &back);
    assert_eq!(listed(&file), [("box".to_string(), 0, vec!["/srv/app".to_string()])], "{file}");
    assert!(allowances(&read(&file)).iter().all(|one| one.workers == 0), "no computer is allowed by what was taken back");
    let off = drawn(cx, handle);
    assert!(off.has("machine-work-0") && off.has("machine-work-note-0") && off.has("machine-work-folder-0-0"), "it stays listed with its folder: {:?}", off.0.keys().collect::<Vec<_>>());
    assert!(!off.has("machine-work-workers-0-up"), "and has no number of workers while it is taken back");
    // Allowed again, it has the number it had.
    picks.borrow_mut().clear();
    touch(cx, handle, &view, "machine-work-0");
    let again = Pick::ComputerForWork { name: "box".into(), workers: Some(2), folders: None };
    assert_eq!(*picks.borrow(), [again.clone()], "two workers it had, two it has");
    written(cx, handle, &view, &mut file, &again);
    assert_eq!(listed(&file), [("box".to_string(), 2, vec!["/srv/app".to_string()])], "{file}");
}

#[gpui_kit::test]
fn cancel_and_escape_write_nothing_and_a_write_that_fails_leaves_the_folder_for_another_press(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &read(FILE));
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "machine-row-0");
    touch(cx, handle, &view, "machine-work-allow-0");
    type_folder(cx, handle, &view, "/srv/app");
    touch(cx, handle, &view, "machine-work-cancel");
    assert!(picks.borrow().is_empty(), "Cancel writes nothing: {:?}", picks.borrow());
    let put_away = drawn(cx, handle);
    assert!(!put_away.has("machine-work-folder") && put_away.has("machine-work-allow-0"), "the button is back: {:?}", put_away.0.keys().collect::<Vec<_>>());
    assert_eq!(in_the_box(cx, &view), "", "and the box is empty");
    touch(cx, handle, &view, "machine-work-allow-0");
    type_folder(cx, handle, &view, "/srv/app");
    hit(cx, handle, "escape");
    assert!(picks.borrow().is_empty(), "Escape writes nothing either: {:?}", picks.borrow());
    assert!(!drawn(cx, handle).has("machine-work-folder"));
    // A folder is pressed in, and the file cannot be written: the page says why and the computer is not listed.
    touch(cx, handle, &view, "machine-work-allow-0");
    assert_eq!(in_the_box(cx, &view), "", "what was put away is not put back");
    type_folder(cx, handle, &view, "/srv/app");
    hit(cx, handle, "enter");
    let sent = Pick::ComputerForWork { name: "box".into(), workers: Some(1), folders: Some(vec!["/srv/app".into()]) };
    assert_eq!(*picks.borrow(), [sent.clone()]);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.fail("the file cannot be written".into(), cx))).expect("the window is open");
    let failed = drawn(cx, handle);
    assert!(failed.has("settings-problem") && failed.has("machine-work-allow-0") && !failed.has("machine-work-0"), "the problem is said and the computer is not listed: {:?}", failed.0.keys().collect::<Vec<_>>());
    // The same computer is one press from another try, with the folder that was typed.
    touch(cx, handle, &view, "machine-work-allow-0");
    assert_eq!(in_the_box(cx, &view), "/srv/app", "the folder that did not get written is put back");
    hit(cx, handle, "enter");
    assert_eq!(*picks.borrow(), [sent.clone(), sent], "the second press is the same choice");
}

#[gpui_kit::test]
fn a_computer_that_the_file_lists_is_drawn_as_the_file_says_and_a_folder_is_taken_out_by_the_list_without_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &read(LISTED));
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "machine-row-0");
    touch(cx, handle, &view, "machine-row-1");
    let boxes = drawn(cx, handle);
    // `box` was taken back: its switch is off, its folder is listed, and it has no number of workers.
    assert!(boxes.has("machine-work-0") && boxes.has("machine-work-note-0") && boxes.has("machine-work-folder-0-0"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("machine-work-workers-0-up"));
    // `studio` is allowed and lists no folder: it says so, as the reason that no project is found there.
    assert!(boxes.has("machine-work-workers-1-up") && boxes.has("machine-work-none-1") && !boxes.has("machine-work-folder-1-0"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    touch(cx, handle, &view, "machine-work-folder-drop-0-0");
    assert_eq!(*picks.borrow(), [Pick::ComputerForWork { name: "box".into(), workers: None, folders: Some(Vec::new()) }], "the list without it is written, and the limit is not touched");
}

#[gpui_kit::test]
fn a_folder_is_added_to_a_computer_that_has_an_entry_without_allowing_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &read(LISTED));
    let (picks, _listening) = listen(cx, &view);
    touch(cx, handle, &view, "machine-row-0");
    touch(cx, handle, &view, "machine-work-add-open-0");
    type_folder(cx, handle, &view, "/srv/app/");
    hit(cx, handle, "enter");
    assert!(picks.borrow().is_empty(), "a folder that is listed already is refused, with or without its slash: {:?}", picks.borrow());
    assert_eq!(note(cx, &view).as_deref(), Some("That folder is listed already"));
    type_folder(cx, handle, &view, "/srv/tools");
    hit(cx, handle, "enter");
    assert_eq!(
        *picks.borrow(),
        [Pick::ComputerForWork { name: "box".into(), workers: None, folders: Some(vec!["/srv/app".into(), "/srv/tools".into()]) }],
        "the folder is the last of the list, and a computer that was taken back stays taken back: the switch allows it"
    );
}

#[gpui_kit::test]
fn the_rows_are_drawn_only_while_the_workers_are_on(cx: &mut TestAppContext) {
    let mut config = read(FILE);
    config.orchestration.enabled = false;
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    touch(cx, handle, &view, "machine-row-0");
    let off = drawn(cx, handle);
    assert!(off.has("forget-machine-0") && !off.has("machine-work-allow-0") && !off.has("machine-work-note-0"), "the line is open and the rows of a switch that is off are not drawn: {:?}", off.0.keys().collect::<Vec<_>>());
    config.orchestration.enabled = true;
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx))).expect("the window is open");
    assert!(drawn(cx, handle).has("machine-work-allow-0"), "they are there once the workers are on");
}

#[gpui_kit::test]
fn what_the_window_keeps_for_a_computer_goes_with_its_name_and_with_the_computer(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &read(LISTED));
    touch(cx, handle, &view, "machine-row-1");
    touch(cx, handle, &view, "machine-work-1");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.work_form_open("studio", window, cx))).expect("the window is open");
    cx.update(|cx| {
        view.update(cx, |view, _| {
            assert_eq!(view.computers.work_before.get("studio"), Some(&2), "the number it had is kept while it is taken back");
            assert_eq!(view.computers.allowing.as_deref(), Some("studio"));
            view.machine_renamed("studio", "tower");
            assert_eq!((view.computers.allowing.as_deref(), view.computers.work_before.get("tower")), (Some("tower"), Some(&2)), "both follow the name");
            view.computers.forget("tower");
            assert!(view.computers.allowing.is_none() && view.computers.work_before.is_empty(), "and both go with the computer");
        })
    });
}

#[test]
fn a_folder_that_is_typed_is_taken_as_it_stands_or_refused_with_one_sentence() {
    let listed = vec!["/srv/app".to_string(), String::new()];
    assert_eq!(work_folder_to_add("  /srv/tools ", &listed), Ok("/srv/tools".to_string()), "the folder is as it was typed, without the room round it");
    assert_eq!(work_folder_to_add("C:\\work\\app", &listed), Ok("C:\\work\\app".to_string()), "a computer may keep its projects under any kind of path");
    for (typed, why) in [
        ("", "Type a folder on that computer"),
        ("   ", "Type a folder on that computer"),
        ("~/work", "Type the whole path: a leading ~ is not looked up there"),
        ("/srv/app", "That folder is listed already"),
        (" /srv/app/ ", "That folder is listed already"),
    ] {
        assert_eq!(work_folder_to_add(typed, &listed), Err(why.to_string()), "{typed:?}");
    }
    let full: Vec<String> = (0..16).map(|n| format!("/srv/p{n}")).collect();
    assert_eq!(work_folder_to_add("/srv/more", &full), Err("Sixteen folders are the most that are used".to_string()), "the dispatch reads sixteen, so no more are taken");
}

/// Dispatch must see exactly the Computers the person allowed in Settings, including a change made after a start.
#[gpui_kit::test]
fn the_two_computers_allowed_in_settings_take_new_work_only_where_it_fits(cx: &mut TestAppContext) {
    use crate::dispatch::drive::request;
    use crate::dispatch::ledger::State;
    use crate::testkit::dispatch_sim::{FOLDER, Sim, ask, store};

    let mut file = FILE.to_string();
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &read(&file));
    let (picks, _listening) = listen(cx, &view);
    for index in 0..2 {
        touch(cx, handle, &view, &format!("machine-row-{index}"));
        touch(cx, handle, &view, &format!("machine-work-allow-{index}"));
        type_folder(cx, handle, &view, FOLDER);
        hit(cx, handle, "enter");
        let pick = picks.borrow_mut().pop().expect("the folder allows this Computer");
        written(cx, handle, &view, &mut file, &pick);
    }
    let sim = Sim::new();
    sim.add("box", 0).add("studio", 0);
    *sim.allowed.lock().unwrap() = allowances(&read(&file));
    for name in [None, Some("box")] {
        sim.with(name, |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
    let book = store(&sim, "settings-two");
    let (first, fresh) = request(&book, &sim, ask("first")).unwrap();
    assert!(fresh && matches!(&first.state, State::Started { computer: Some(name), .. } if name == "studio"), "{first:?}");
    touch(cx, handle, &view, "machine-work-1");
    let pick = picks.borrow_mut().pop().expect("take back new work on studio");
    written(cx, handle, &view, &mut file, &pick);
    *sim.allowed.lock().unwrap() = allowances(&read(&file));
    sim.with(Some("box"), |host| host.working = Some(0));
    let (same, fresh) = request(&book, &sim, ask("first")).unwrap();
    assert!(!fresh && same.id == first.id && same.state == first.state);
    let (next, fresh) = request(&book, &sim, ask("second")).unwrap();
    assert!(fresh && matches!(&next.state, State::Started { computer: Some(name), .. } if name == "box"), "{next:?}");
    assert_eq!(sim.began(), 2);
}
