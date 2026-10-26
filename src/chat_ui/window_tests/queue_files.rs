//! A Stop gives back the messages that waited, and with each of them the files that went along (b221): the words came back into the field and the files
//! were dropped on the way.

use super::*;

fn paths(files: &[&PathBuf]) -> Vec<String> {
    files.iter().map(|file| file.to_str().unwrap().to_string()).collect()
}

/// A conversation with a turn at work and these messages waiting behind it, a window over it, and `typed` already written in the field.
fn waiting_window(
    cx: &mut TestAppContext,
    waiting: Vec<(&str, Vec<String>)>,
    typed: &str,
) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut said = vec![
        Event::User { text: "running turn".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ];
    said.extend(waiting.into_iter().map(|(text, files)| Event::User { text: text.into(), queued: true, files }));
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    let typed = typed.to_string();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(typed.clone(), window, cx));
            view.empty = typed.trim().is_empty();
        });
    })
    .unwrap();
    (guard, handle, terminal, view)
}

/// What a server tells at a Stop that dropped `waiting` messages, as the wire has it: the same JSON as an older server tells, and the files beside the
/// words where there are some.
fn stop(terminal: &Entity<Terminal>, texts: &[&str], files: &[Vec<String>], places: usize, cx: &mut App) {
    let mut wire = serde_json::json!({"t": "queue_dropped", "texts": texts});
    if files.iter().any(|list| !list.is_empty()) {
        wire["files"] = serde_json::json!(files);
    }
    let dropped: Event = serde_json::from_value(wire).expect("an event of the wire");
    let mut told: Vec<Event> = (0..places).map(|_| Event::Unqueued { at: 0 }).collect();
    told.extend([dropped, Event::Working { doing: None, secs: 0 }]);
    terminal.update(cx, |terminal, cx| {
        terminal.hears(&told, cx);
        cx.notify();
    });
}

#[gpui_kit::test]
fn stop_returns_the_files_of_the_waiting_messages_after_the_words_and_the_files_that_were_there(cx: &mut TestAppContext) {
    let (shot, note, own) = (a_file("queue-shot.png"), a_file("queue-note.md"), a_file("queue-own.txt"));
    let waiting = vec![("first waiting", vec![]), ("second waiting", paths(&[&shot, &note]))];
    let (_guard, handle, terminal, view) = waiting_window(cx, waiting, "already typed");
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&own), cx));
        stop(&terminal, &["first waiting", "second waiting"], &[vec![], paths(&[&shot, &note])], 2, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        view.read_with(cx, |view, cx| {
            assert_eq!(view.draft(cx), "already typed\n\nfirst waiting\n\nsecond waiting");
            assert_eq!(view.attached(), paths(&[&own, &shot, &note]), "the file of the field stays and the files that waited come after it");
        });
        terminal.read_with(cx, |terminal, _| {
            let queued = terminal.chat().unwrap().items.iter().filter(|item| matches!(item, crate::chat::Item::User { queued: true, .. })).count();
            assert_eq!(queued, 0, "nothing waits any more");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_of_files_alone_that_waited_comes_back_as_its_files(cx: &mut TestAppContext) {
    let alone = a_file("queue-alone.png");
    let waiting = vec![("", paths(&[&alone]))];
    let (_guard, handle, terminal, view) = waiting_window(cx, waiting, "");
    cx.update_window(handle, |_, _, cx| stop(&terminal, &[""], &[paths(&[&alone])], 1, cx)).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        view.read_with(cx, |view, cx| {
            assert_eq!(view.draft(cx), "", "there were no words to bring back");
            assert_eq!(view.attached(), paths(&[&alone]), "and the file is on the field");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_an_older_server_tells_of_a_stop_brings_back_the_words_alone(cx: &mut TestAppContext) {
    // No `files` in what it tells: the words come back, as they did, and nothing is attached.
    let waiting = vec![("first waiting", vec![]), ("second waiting", vec![])];
    let (_guard, handle, terminal, view) = waiting_window(cx, waiting, "");
    cx.update_window(handle, |_, _, cx| stop(&terminal, &["first waiting", "second waiting"], &[], 2, cx)).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        view.read_with(cx, |view, cx| {
            assert_eq!(view.draft(cx), "first waiting\n\nsecond waiting");
            assert!(view.attached().is_empty());
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_file_of_a_message_that_waited_and_is_gone_is_left_out_and_the_words_still_come_back(cx: &mut TestAppContext) {
    // A file that is not there to be attached is left out, as for any file.
    let gone = a_file("queue-gone.txt");
    let waiting = vec![("lost its file", paths(&[&gone]))];
    let (_guard, handle, terminal, view) = waiting_window(cx, waiting, "");
    std::fs::remove_file(&gone).unwrap();
    cx.update_window(handle, |_, _, cx| stop(&terminal, &["lost its file"], &[paths(&[&gone])], 1, cx)).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        view.read_with(cx, |view, cx| {
            assert_eq!(view.draft(cx), "lost its file");
            assert!(view.attached().is_empty());
        });
    })
    .unwrap();
}
