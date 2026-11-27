//! What the window does for the words and the files that another program's Services menu hands over (b2582, `deeplink::selection`, `deeplink::files`,
//! `Workspace::open_link`): a Thread of its own opens, as it does for a link's words, so that what the person was writing in another one is not touched; and what cannot be
//! taken says why in the corner of the pane, in a sentence that quotes nothing of what was handed over, and opens nothing. Nothing is sent either way.

use super::open_link_window_tests::{give, note_of, open, tabs};
use super::*;
use crate::deeplink::{Handed, Link, Refusal, files, selection};
use gpui_kit::TestAppContext;
use std::collections::BTreeSet;

/// What the corner of the pane in front says, and whether it is a trouble.
fn note_in_front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<(String, bool)> {
    cx.update(|cx| view.read(cx).focused_pane().and_then(|pane| pane.note.as_ref().map(|note| (note.text.clone(), note.bad))))
}

#[gpui_kit::test]
fn selected_words_open_a_thread_of_their_own_with_the_default_agent_and_leave_the_tab_they_came_from_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    assert_eq!(tabs(cx, &view), 1);
    give(cx, handle, &view, selection("why does this fail?\nat main.rs:3"));
    assert_eq!(tabs(cx, &view), 2, "the selection opened a tab");
    let (active, typed) = cx.update(|cx| {
        let ws = view.read(cx);
        (ws.active, ws.focused_pane().and_then(|pane| pane.terminal.read(cx).initial_command().map(str::to_string)))
    });
    assert_eq!(active, 1, "the new Thread is the one in front");
    assert!(typed.as_deref().is_some_and(|line| line.contains("acp") && line.contains("Stand In")), "the Thread is the default agent's: {typed:?}");
    assert_eq!(note_of(cx, &view, 1), None, "the tab the words came from is not spoken in");
}

/// What the Thread in front has to go along with its next message.
fn attached_in_front(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| view.read(cx).focused_pane().and_then(|pane| pane.chat.as_ref().map(|chat| chat.read(cx).attached())).unwrap_or_default())
}

/// The `file:` address of a path, as Finder writes it.
fn url_of(path: &std::path::Path) -> String {
    format!("file://{}", path.to_string_lossy().replace(' ', "%20"))
}

/// What the Services menu hands over for these files: their `file:` addresses, as Finder writes them. A path of Windows has no such address (`file://C:\...` names a host that is
/// none, and the paths of the Mac begin with a `/`), so there the files are handed over as they are.
fn handed(paths: &[&std::path::Path]) -> Handed {
    if cfg!(windows) {
        Ok(Link::Files(paths.iter().map(|path| path.to_path_buf()).collect()))
    } else {
        files(&paths.iter().map(|path| url_of(path)).collect::<Vec<_>>())
    }
}

#[gpui_kit::test]
fn picked_files_open_a_thread_of_their_own_and_go_along_with_its_next_message_and_the_corner_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let folder = crate::testkit::scratch::fresh("services-picked");
    let (one, two) = (folder.join("log one.txt"), folder.join("two.md"));
    std::fs::write(&one, "first\n").expect("a file");
    std::fs::write(&two, "second\n").expect("a file");
    give(cx, handle, &view, handed(&[&one, &two]));
    assert_eq!(tabs(cx, &view), 2, "the files opened a tab");
    assert_eq!(note_of(cx, &view, 1), None, "the tab the files came from is not spoken in");
    assert_eq!(attached_in_front(cx, &view), [one.to_string_lossy().to_string(), two.to_string_lossy().to_string()], "both go along, in the order they were picked");
    let (text, bad) = note_in_front(cx, &view).expect("the corner says what was done");
    assert!(!bad, "{text:?} is no trouble");
    assert_eq!(text, "Files added to the prompt: say what about them, then send");
}

#[gpui_kit::test]
fn files_that_are_not_there_when_the_thread_is_up_are_not_said_to_be_added(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let folder = crate::testkit::scratch::fresh("services-gone");
    give(cx, handle, &view, handed(&[&folder.join("gone.txt")]));
    assert_eq!(tabs(cx, &view), 2, "the Thread opened");
    assert!(attached_in_front(cx, &view).is_empty(), "nothing was there to attach");
    assert_eq!(note_in_front(cx, &view), None, "the corner does not say that files were added when none were");
}

#[gpui_kit::test]
fn a_selection_or_files_that_cannot_be_taken_say_why_in_the_corner_of_the_pane_and_open_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    let all = [Refusal::NoSelection, Refusal::TooMuchSelection, Refusal::HiddenSelection, Refusal::NoFiles];
    let mut sentences = BTreeSet::new();
    for refusal in all {
        give(cx, handle, &view, Err(refusal));
        assert_eq!(tabs(cx, &view), 1, "{refusal:?} opened nothing");
        let (text, bad) = note_of(cx, &view, 1).unwrap_or_else(|| panic!("{refusal:?} was not told"));
        assert!(bad, "{refusal:?} is a trouble");
        assert!(text.ends_with('.') && text.contains("so nothing was opened"), "{refusal:?} is a sentence that says nothing was opened: {text:?}");
        assert!(!text.starts_with("That link"), "{refusal:?} is not about a link: {text:?}");
        sentences.insert(text);
    }
    assert_eq!(sentences.len(), all.len(), "each reason has words of its own: {sentences:?}");
}

#[gpui_kit::test]
fn what_the_reads_refuse_reaches_the_corner_without_a_word_of_what_was_selected(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx);
    for (words, said) in [
        ("   \n  ", "Nothing but blanks was selected, so nothing was opened."),
        ("my secret\u{202E}words", "That selection hides something in its words, so nothing was opened."),
        (&"x".repeat(crate::deeplink::MOST_TEXT + 1), "That selection has more words than Cursio takes from another program, so nothing was opened."),
    ] {
        give(cx, handle, &view, selection(words));
        assert_eq!(tabs(cx, &view), 1, "{said:?}: nothing opened");
        let (text, bad) = note_of(cx, &view, 1).unwrap_or_else(|| panic!("{said:?} was not told"));
        assert!(bad);
        assert_eq!(text, said);
        assert!(!text.contains("secret"), "the sentence quotes what was selected: {text:?}");
    }
    give(cx, handle, &view, files(&["https://example.com/a.txt".to_string()]));
    assert_eq!(tabs(cx, &view), 1, "an address that is no file of this Mac opened nothing");
    assert_eq!(note_of(cx, &view, 1).map(|(text, _)| text).as_deref(), Some("Nothing that Cursio can attach was handed over, so nothing was opened."));
}
