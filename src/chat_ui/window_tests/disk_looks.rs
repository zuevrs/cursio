//! What a Thread looks at on the disk to draw itself and to make its `@` list, in a window: the chips of the files that it offers at each frame, the question whether its folder is a clone, the texts that name the
//! folder, and the strip's question on the side. Each is asked of the folder on a thread of its own and waited for only a blink (`stuck_disk`), so a folder on a mount that does not answer holds no window. The stand-in for
//! such a folder is a question that is out for the place that the look asks under and does not come back; the folder is a real one that could be read at once, so a look that read it all the same (as it did) is the one
//! that fails. No agent runs.

use super::*;
use crate::chat::{Detail, Event};
use crate::stuck_disk::place_of;
use crate::testkit::stuck_disk::{hold_out, until_back};
use std::sync::Arc;

/// A folder of this test's own with a project in it, so that the look at the project is asked under a place that no other test asks under.
fn a_project(name: &str) -> (PathBuf, PathBuf) {
    let outer = crate::testkit::scratch::fresh(name);
    let project = outer.join("proj");
    std::fs::create_dir_all(&project).unwrap();
    (outer, project)
}

/// What the agent says of where it works.
fn said_in(folder: &Path) -> Vec<Event> {
    vec![Event::Hello { who: "Claude".into(), cwd: folder.to_string_lossy().into_owned(), ready: true, session: Some("s1".into()) }]
}

/// The words written into the field as a hand writes them, from the first letter.
fn write(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.clear_field(window, cx);
            view.add_text(text, window, cx)
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn offered(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows).unwrap_or_default())
}

#[gpui_kit::test]
fn the_chips_of_the_files_are_asked_of_a_folder_that_does_not_answer_without_waiting_for_it(cx: &mut TestAppContext) {
    let (_outer, project) = a_project("look-chips");
    std::fs::write(project.join("a.rs"), "x").unwrap();
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, said_in(&project));
    view.update(cx, |view, cx| view.set_suggested_files(vec!["a.rs".into()], cx));
    let chips = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).active_suggestions(cx).0);
    assert_eq!(chips(cx), ["a.rs"], "the file is there, and it is offered");
    let place = place_of("suggest", &project);
    let release = hold_out(&place);
    assert!(chips(cx).is_empty(), "a folder that does not answer is not known to have the file: no chip, and nothing waits for it");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(chips(cx), ["a.rs"], "the chip is offered again once the folder has answered");
}

#[gpui_kit::test]
fn the_side_asks_about_the_threads_folder_without_waiting_for_one_that_does_not_answer(cx: &mut TestAppContext) {
    let (outer, project) = a_project("look-side");
    let (_guard, _handle, _terminal, view, _standing) = super::side::thread_in(cx, true, &project.to_string_lossy());
    let offer = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).side_offer(cx).err());
    assert_eq!(offer(cx), None, "the folder is there, so the Thread may have a side");
    let place = place_of("side", &outer);
    let release = hold_out(&place);
    assert_eq!(offer(cx), Some(crate::chat_ui::side::Why::NoFolder), "a folder that does not answer is none for now, and nothing waits for it");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(offer(cx), None, "the side is offered again once the folder has answered");
}

#[gpui_kit::test]
fn whether_the_folder_is_a_clone_is_asked_on_a_thread_of_its_own_and_not_kept_when_the_folder_did_not_answer(cx: &mut TestAppContext) {
    let (_outer, project) = a_project("look-repo");
    std::fs::create_dir_all(project.join(".git")).unwrap();
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let place = place_of("repo", &project);
    let release = hold_out(&place);
    assert!(!view.update(cx, |view, _| view.is_repo(&project)), "a folder that does not answer is no clone for now");
    assert!(cx.update(|cx| view.read(cx).mentions.repo.is_none()), "and that is not kept as an answer");
    release.send(()).unwrap();
    until_back(&place);
    assert!(view.update(cx, |view, _| view.is_repo(&project)), "it is a clone once the folder has answered");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_real_text_of_the_threads_folder_is_asked_on_a_thread_of_its_own_and_made_again_when_the_folder_has_answered(cx: &mut TestAppContext) {
    let outer = crate::testkit::scratch::fresh("look-forms");
    let real = outer.join("real");
    std::fs::create_dir_all(&real).unwrap();
    let link = outer.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let (_guard, _handle, terminal, view) = chat_window(cx, true, said_in(&link));
    let spelled = format!("{}/a.rs", std::fs::canonicalize(&real).unwrap().display());
    let place = place_of("real", &link);
    let release = hold_out(&place);
    // The pane's folder is the link, which the Thread's forms were not made for: they are made again, and the folder that does not answer has its window's text and no other.
    terminal.update(cx, |terminal, _| terminal.cwd = Some(link.clone()));
    view.update(cx, |view, cx| view.folder_forms_sync(cx));
    let cut = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).folder_forms.under(&spelled).to_string());
    assert_eq!(cut(cx), spelled, "the real text of a folder that does not answer is not known: a path through it is not cut");
    release.send(()).unwrap();
    until_back(&place);
    view.update(cx, |view, cx| view.folder_forms_sync(cx));
    assert_eq!(cut(cx), "a.rs", "the folder answered: the forms are made again, and the path through the real text is cut");
}

#[gpui_kit::test]
fn a_letter_added_after_an_at_looks_at_the_paths_that_went_with_the_words_before_and_finds_what_the_whole_list_does(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("at-narrow");
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    let names = ["alpha", "beta", "gamma", "delta"];
    let paths: Vec<String> = (0..3000).map(|n| format!("src/part{n:04}/{}{n:04}.rs", names[n % 4])).collect();
    // The files of the folder as the walk gives them, young enough to be used as they are.
    view.update(cx, |view, _| {
        view.index = Some(Arc::new(paths.clone()));
        view.mentions.folders = Some(Arc::new(Vec::new()));
        view.indexed_for = Some(dir.clone());
        view.indexed_at = Some(std::time::Instant::now());
    });
    write(cx, handle, &view, "@gam");
    write(cx, handle, &view, "@gamma");
    let scans = view.read_with(cx, |view, _| view.found_files.borrow().scans().to_vec());
    assert_eq!(scans.iter().max(), Some(&paths.len()), "the first words were looked for in the whole list: {scans:?}");
    assert!(scans.iter().any(|scored| *scored > 0 && *scored < paths.len() / 2), "a word that went on was looked for among the paths that the one before it went with: {scans:?}");
    // A row of the list is named by the file's own name, which is the one of each path here.
    let whole: Vec<String> = crate::file_find::find(&paths, "gamma", 40).into_iter().map(|at| paths[at].rsplit('/').next().unwrap().to_string()).collect();
    assert_eq!(whole.len(), 40, "the list has more files than the rows that are offered");
    assert_eq!(offered(cx, &view), whole, "and what it offers is what the whole list gives");
}

#[gpui_kit::test]
fn the_files_that_the_thread_worked_on_stand_first_and_are_not_asked_of_a_folder_that_does_not_answer(cx: &mut TestAppContext) {
    let (_outer, project) = a_project("look-first");
    std::fs::write(project.join("a.rs"), "x").unwrap();
    std::fs::write(project.join("b.rs"), "x").unwrap();
    let mut said = said_in(&project);
    said.push(Event::ToolBegan { id: "t1".into(), title: "Read b.rs".into(), kind: "read".into(), parent: None, agent: None, args: None });
    said.push(Event::ToolEnded { id: "t1".into(), title: "Read b.rs".into(), ok: true, details: vec![Detail::File("b.rs".into())], stopped: false });
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    terminal.update(cx, |terminal, _| terminal.cwd = Some(project.clone()));
    let files = |rows: Vec<String>| rows.into_iter().filter(|row| row.ends_with(".rs")).collect::<Vec<_>>();
    write(cx, handle, &view, "@rs");
    assert_eq!(files(offered(cx, &view)), ["b.rs", "a.rs"], "the file that the Thread worked on stands before the other that goes as well");
    let place = place_of("recent", &project);
    let release = hold_out(&place);
    write(cx, handle, &view, "@rs");
    assert_eq!(files(offered(cx, &view)), ["a.rs", "b.rs"], "a folder that does not answer names none of its files first for now, and nothing waits for it");
    release.send(()).unwrap();
    until_back(&place);
}
