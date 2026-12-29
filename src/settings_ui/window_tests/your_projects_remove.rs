//! The end of the list of projects (a project taken out of the list, and put back; `removed` of `[projects."/folder"]`): `Remove` asks first and the question names the folder and the Worktrees that
//! stay on the disk; `Keep it` picks nothing and `Take it out` picks the removal of the open project and no other; the projects that were taken out are listed behind `More` with `Put back`,
//! which picks the key out again; and `More` is open by itself while one is out. Nothing here pins a size, a colour or a word.

use super::your_projects::{known, opened, scrolled_press, show};
use crate::settings_ui::roots::MORE_ID;
use super::*;
use crate::testkit::atomic_file::kit;

#[gpui_kit::test]
fn remove_asks_first_and_names_what_stays_and_only_the_second_press_takes_the_project_out_and_put_back_brings_it_back(cx: &mut TestAppContext) {
    let (alpha, beta) = (kit::folder("remove-alpha"), kit::folder("remove-beta"));
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    known(cx, handle, &view, &[alpha.clone(), beta.clone()]);
    opened(cx, handle, &view);
    let key = alpha.display().to_string();

    // The first press asks and picks nothing; what it asks names the folder and where its Worktrees are, which stay.
    scrolled_press(cx, handle, &view, "your-project-remove");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    let boxes = drawn(cx, handle);
    for name in ["your-project-remove-yes", "your-project-remove-no"] {
        assert!(boxes.has(name), "{name} answers the question: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let (folder, holder) = cx.update(|cx| view.read(cx).project_places(&alpha));
    let question = cx.update(|cx| view.read(cx).remove_question(&alpha));
    assert!(question.contains(&folder), "the question names the folder that stays: {question}");
    assert!(holder.as_deref().is_some_and(|holder| question.contains(holder)), "and the folder of its Worktrees: {question}");

    // `Keep it`: the question goes and nothing is picked.
    scrolled_press(cx, handle, &view, "your-project-remove-no");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    assert!(!drawn(cx, handle).has("your-project-remove-yes"), "the question went");

    // Asked again, `Take it out` picks the removal of the project of the form and no other one.
    scrolled_press(cx, handle, &view, "your-project-remove");
    scrolled_press(cx, handle, &view, "your-project-remove-yes");
    assert_eq!(*picked.borrow(), [Pick::ProjectRemoved(key.clone(), true)]);
    // The pick is written and read back: the project is out of the form and among those that were taken out; the folders are where they were.
    let written = crate::config_edit::apply("", &picked.borrow()[0].changes()).unwrap();
    show(cx, handle, &view, &Config::parse(&written).unwrap());
    let text = said(cx, &view);
    assert!(text.contains("  your projects: 1 listed, 0 given words\n"), "{text}");
    assert!(text.contains("  taken out: 1\n"), "{text}");
    assert!(text.contains(&format!("drawn as {:?}\n", crate::projects::name_of(&beta))), "the form went to the project that is left: {text}");
    assert!(alpha.is_dir() && beta.is_dir(), "the folders are where they were");
    fold_open(cx, handle, &view, MORE_ID);
    assert!(drawn(cx, handle).has("your-project-back-1"), "the project that was taken out has its way back");

    // `Put back` takes the key out of the file again, and the project is listed again.
    scrolled_press(cx, handle, &view, "your-project-back-1");
    assert_eq!(picked.borrow()[1..], [Pick::ProjectRemoved(key, false)]);
    let written = crate::config_edit::apply(&written, &picked.borrow()[1].changes()).unwrap();
    show(cx, handle, &view, &Config::parse(&written).unwrap());
    let text = said(cx, &view);
    assert!(text.contains("  your projects: 2 listed, 0 given words\n"), "{text}");
    assert!(text.contains("  taken out: 0\n"), "{text}");
}

#[gpui_kit::test]
fn a_project_that_is_out_is_listed_under_the_projects_with_its_way_back_and_opens_no_fold(cx: &mut TestAppContext) {
    let (alpha, beta) = (kit::folder("out-alpha"), kit::folder("out-beta"));
    let config = Config::parse(&format!("[projects.\"{}\"]\nremoved = true\n", crate::testkit::in_toml(&alpha))).unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &config);
    known(cx, handle, &view, &[alpha, beta]);
    let items = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.items(Page::Projects, window, cx))).expect("the window is open");
    // MENDED to the new fact: the projects that were taken out stand under the list they came from, in sight, and the fold of the Worktrees has nothing of theirs to open for.
    assert!(!items.iter().any(|item| matches!(item, Item::Advanced(group) if group.id == MORE_ID && group.open)), "the fold of the Worktrees stays shut: a project that is out is no reason to open it");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("your-project-back-1"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("  your projects: 1 listed, 0 given words\n"), "a project that is out is not one of those the form is about: {}", said(cx, &view));
}

#[test]
fn the_reference_names_the_list_of_the_key_that_takes_a_project_out() {
    let reference = crate::testkit::tree::read("docs/REFERENCE.md");
    let row = reference.lines().find(|line| line.starts_with("| `[projects.\"/folder\"]` |")).expect("REFERENCE.md has a row for the table of a project");
    assert!(row.contains("`removed`"), "the row of the table of a project does not name the key removed: {row}");
    assert!(row.contains("Your projects"), "the row of the table says where the key is set in Settings: {row}");
}
