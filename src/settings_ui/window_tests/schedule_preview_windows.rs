//! The form of an Automation on Windows: what the card says a run would start, and in which folder, when the folder is a path of Windows (a drive, `\`, letters that are not English, the long `\\?\`
//! spelling), and the chips of the projects that the form puts into the field, where a folder may be spelled in more than one way. Nothing is saved, armed or run, and no disk is asked.

#![cfg(windows)]

use super::project_choice::front;
use super::*;
use std::path::PathBuf;

/// The line that the card of the form says of what a run would start.
fn starts_line(told: &str) -> String {
    told.lines().find(|line| line.starts_with("    starts: ")).unwrap_or_else(|| panic!("what a run would start is said: {told}")).to_string()
}

/// The window knows these folders of projects, as the Projects page found them.
fn found(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, roots: &[&str]) {
    let roots: Vec<PathBuf> = roots.iter().map(PathBuf::from).collect();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.roots_found = Some(roots))).expect("the window is open");
}

#[gpui_kit::test]
fn the_card_says_the_folder_of_a_windows_path_as_it_is_typed_and_saves_and_runs_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    type_schedule(cx, handle, &view, "name", "tidy");
    type_schedule(cx, handle, &view, "agent", "claude");
    type_schedule(cx, handle, &view, "when", "every 30m");
    let named = crate::vendors::by_name("claude").expect("a card names claude").spec().display_name;
    let folders = [r"C:\Users\me\app", "C:/work/app", r"D:\Проекты\Тест", r"\\?\C:\work\app", r"~\app"];
    for folder in folders {
        type_schedule(cx, handle, &view, "project", folder);
        drawn(cx, handle);
        let starts = starts_line(&said(cx, &view));
        assert!(starts.contains(named) && starts.contains(folder), "the agent as its card calls it and the folder as it was typed: {folder}: {starts}");
    }
    // No folder is made up for a run that has none: none of the folders that were typed is left on the line, and the agent still is.
    type_schedule(cx, handle, &view, "project", "");
    drawn(cx, handle);
    let starts = starts_line(&said(cx, &view));
    assert!(starts.contains(named) && folders.iter().all(|folder| !starts.contains(folder)), "{starts}");
    assert!(picked.borrow().is_empty(), "nothing is saved for a preview: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn two_folders_of_windows_called_alike_are_two_chips_that_say_where_they_are_and_put_the_folder_as_a_person_writes_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    found(cx, handle, &view, &[r"C:\one\app", r"C:\two\app", r"C:\one\beta", r"D:\Проекты\Тест\app"]);
    let chips = cx.update(|cx| view.read(cx).schedule_projects());
    assert_eq!(chips.len(), 4, "{chips:?}");
    let labels: std::collections::BTreeSet<&str> = chips.iter().map(|chip| chip.0.as_str()).collect();
    assert_eq!(labels.len(), 4, "three folders called `app` are told apart: {chips:?}");
    assert!(chips[0].0.contains("one") && chips[1].0.contains("two") && chips[3].0.contains("Тест"), "by the folder they are in: {chips:?}");
    assert_eq!((chips[2].0.as_str(), chips[0].1.as_str(), chips[3].1.as_str()), ("beta", r"C:\one\app", r"D:\Проекты\Тест\app"), "a chip puts its own folder: {chips:?}");
}

#[gpui_kit::test]
fn the_front_project_and_a_folder_that_was_found_in_other_letters_are_one_chip(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    front(cx, handle, &view, true);
    found(cx, handle, &view, &[r"C:\PROJECTS\ALPHA", r"C:\projects\beta"]);
    let chips = cx.update(|cx| view.read(cx).schedule_projects());
    assert_eq!(chips.iter().map(|chip| chip.0.as_str()).collect::<Vec<_>>(), ["alpha", "beta"], "alpha of the front tab and ALPHA that was found are one folder: {chips:?}");
}
