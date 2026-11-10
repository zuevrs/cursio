//! The index of the person's messages in a Thread that is drawn (`prompt_index.rs`): the row that it holds for each message is the row the list has for it
//! (`ChatView::list_row_of`), and it is made again only when the Thread changed, so that frames at rest and the asks of a key read no item.

use super::follow_and_line::drawn;
use super::*;
use crate::chat::{Event, How};

/// `count` turns: a message, a short answer and the line that ends the turn.
fn turns(count: usize) -> Vec<Event> {
    (0..count)
        .flat_map(|n| {
            [
                Event::User { text: format!("message {n}"), queued: false, files: Vec::new() },
                Event::Started,
                Event::Said { text: format!("Answer {n}.\n\nWhat the answer goes on to say."), fresh: true },
                Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
            ]
        })
        .collect()
}

/// The index as it is now: each message's item and the row the index holds for it, and the row that the list itself has for the item.
fn index(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(usize, Option<usize>, Option<usize>)> {
    cx.update(|cx| {
        let chat = view.read(cx);
        chat.prompts(cx).all().iter().map(|prompt| (prompt.item, prompt.row, chat.list_row_of(prompt.item))).collect()
    })
}

fn makes(cx: &mut TestAppContext, view: &Entity<ChatView>) -> usize {
    cx.update(|cx| view.read(cx).prompt_makes())
}

#[gpui_kit::test]
fn the_index_holds_the_rows_of_the_list_and_is_made_again_only_when_the_thread_changes(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns(6));
    drawn(cx, handle, &view);
    let first = index(cx, &view);
    assert_eq!(first.len(), 6, "a message for each of the six turns: {first:?}");
    assert!(first.iter().all(|(_, row, list)| row.is_some() && row == list), "the row of the index is the list's own: {first:?}");
    assert!(first.windows(2).all(|pair| pair[0].0 < pair[1].0 && pair[0].1 < pair[1].1), "in the order they were written, each lower in the list: {first:?}");

    // Frames at rest, and the asks of a key between them, make nothing again.
    let made = makes(cx, &view);
    for _ in 0..4 {
        drawn(cx, handle, &view);
        assert_eq!(index(cx, &view), first);
    }
    assert_eq!(makes(cx, &view), made, "nothing changed, so nothing was made again");

    // A message comes: the index is made again with it in, after the others.
    terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "one more".into(), queued: false, files: Vec::new() }], cx));
    drawn(cx, handle, &view);
    let after = index(cx, &view);
    assert_eq!(after.len(), 7, "the new message is in: {after:?}");
    assert_eq!(&after[..6], &first[..], "the others stay where they were");
    assert!(after.iter().all(|(_, row, list)| row.is_some() && row == list), "the row of each is still the list's own: {after:?}");
    assert_eq!(makes(cx, &view), made + 1, "made again once for it");
}
