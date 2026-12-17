//! One file is one file, however its path is written. On Windows a path is one place whatever the case of its letters, whichever of `\` and `/` stands between its folders, and with or without the
//! `\\?\` that a program puts in front of a path it has made whole (`os_fs::same_place`): a file dropped from a folder window, picked in a dialog, and offered as a chip by the words that an agent
//! wrote for it (`src/a.rs`, with the slash that agents write) goes along with the message once, with a name that has a space and Cyrillic letters in it as a person's own files do.

use super::*;
use crate::chat::{Detail, How};

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A project folder with a space, a bracket and Cyrillic letters in its name, and a file in it under `src`, as a person's disk has them.
fn project_with_a_file() -> (PathBuf, PathBuf) {
    let project = crate::testkit::scratch::fresh("spelled").join("Мой проект (2)");
    let folder = project.join("src");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("Отчёт за декабрь.rs");
    std::fs::write(&file, "fn december() {}\n").unwrap();
    (project, file)
}

/// The other ways that a person or a program writes the path of `file`, all of them one place on Windows.
#[cfg(windows)]
fn other_spellings(file: &Path) -> Vec<PathBuf> {
    let plain = text(file);
    vec![
        PathBuf::from(plain.to_uppercase()),
        PathBuf::from(plain.to_lowercase()),
        PathBuf::from(plain.replace('\\', "/")),
        PathBuf::from(format!(r"\\?\{plain}")),
    ]
}

#[cfg(windows)]
#[gpui_kit::test]
fn a_file_that_is_attached_goes_along_once_whichever_way_its_path_is_written_on_the_second_drop(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let (_, file) = project_with_a_file();
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&file), cx));
        assert_eq!(view.read(cx).attached(), vec![text(&file)], "the file goes along");
        for again in other_spellings(&file) {
            assert!(std::fs::metadata(&again).is_ok_and(|meta| meta.is_file()), "the disk knows the spelling {again:?} as the same file");
            view.update(cx, |view, cx| view.attach(std::slice::from_ref(&again), cx));
            assert_eq!(view.read(cx).attached(), vec![text(&file)], "{again:?} is the file that goes along already, and it goes once");
        }
        let said = notes_of_any_kind(&terminal, cx);
        assert!(said.is_empty(), "a file that goes along already is no refusal and is not told of: {said:?}");
    })
    .unwrap();
}

/// What the Thread says as notes of its own, of any kind.
#[cfg(windows)]
fn notes_of_any_kind(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.clone()) } else { None }).collect()
}

#[cfg(windows)]
#[gpui_kit::test]
fn a_file_goes_along_once_whichever_spelling_of_its_path_was_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let (_, file) = project_with_a_file();
    for first in other_spellings(&file) {
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, _| view.files.clear());
            // Both in one drop, and then the file as the dialog says it.
            view.update(cx, |view, cx| view.attach(&[first.clone(), file.clone()], cx));
            assert_eq!(view.read(cx).attached(), vec![text(&first)], "{first:?} and {file:?} dropped together are one file");
            view.update(cx, |view, cx| view.attach(std::slice::from_ref(&file), cx));
            assert_eq!(view.read(cx).attached(), vec![text(&first)], "and the file dropped again after it is no second one");
        })
        .unwrap();
    }
}

/// The Thread of `project` in which an agent read the file that it wrote `said` for: the chip of that file is among those offered over the field.
fn read_by_words(project: &Path, said: &str) -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude".into(), cwd: text(project), ready: true, session: Some("s-spelled".into()) },
        Event::User { text: "look at the december file".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: format!("Read {said}"), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "t1".into(), title: format!("Read {said}"), ok: true, details: vec![Detail::File(said.into())], stopped: false },
        Event::Said { text: "Read it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The chips that are offered over the field. The disk is asked on a thread of its own and waited for a blink (`stuck_disk`): a call that comes before it has answered is told that the file is not
/// known to be there, and the next call has the answer, so a call is made again, a few times, until the file is offered.
fn offered_when_there(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Vec<String> {
    let until = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(10));
    loop {
        let chips = cx.update_window(handle, |_, _, cx| view.read(cx).active_suggestions(cx).0).unwrap();
        if !chips.is_empty() || std::time::Instant::now() >= until {
            return chips;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[gpui_kit::test]
fn a_file_that_is_attached_is_not_offered_again_by_the_words_that_an_agent_wrote_for_it(cx: &mut TestAppContext) {
    let (project, file) = project_with_a_file();
    // The agent writes the folders of a path with `/`, wherever it runs.
    let said = "src/Отчёт за декабрь.rs";
    let (_guard, handle, _terminal, view) = chat_window(cx, true, read_by_words(&project, said));
    assert_eq!(offered_when_there(cx, handle, &view), vec![said.to_string()], "the file that the agent read is offered, before it is attached");
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&file), cx));
        assert_eq!(view.read(cx).attached(), vec![text(&file)]);
        let chips = view.read(cx).active_suggestions(cx).0;
        assert!(chips.is_empty(), "and it is not offered once it goes along: {chips:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_chip_of_the_words_that_an_agent_wrote_attaches_the_file_that_is_attached_already_no_second_time(cx: &mut TestAppContext) {
    let (project, file) = project_with_a_file();
    let said = "src/Отчёт за декабрь.rs";
    let (_guard, handle, _terminal, view) = chat_window(cx, true, read_by_words(&project, said));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&file), cx));
        // A press on a chip that was drawn before the file went along (the chip is read again at the next frame) says the words of the agent.
        view.update(cx, |view, cx| view.accept_suggested_file(said.to_string(), cx));
        assert_eq!(view.read(cx).attached(), vec![text(&file)], "the file is in the field once: {:?}", view.read(cx).attached());
        // The other way round: the chip first, and then the file as the person drops it.
        view.update(cx, |view, cx| view.detach(0, cx));
        view.update(cx, |view, cx| view.accept_suggested_file(said.to_string(), cx));
        assert_eq!(view.read(cx).attached().len(), 1, "the chip attached the file: {:?}", view.read(cx).attached());
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&file), cx));
        assert_eq!(view.read(cx).attached().len(), 1, "and the drop of the file after it is no second one: {:?}", view.read(cx).attached());
    })
    .unwrap();
}
