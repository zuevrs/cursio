//! A file that is there and cannot be opened (no leave to read it) is told with why and does not go along: the agent would be sent a path that it cannot read either. No agent runs.

use super::*;

/// What the Thread has said as quiet or red notes, in order.
fn notes(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| {
        terminal
            .read(cx)
            .chat()
            .map(|log| {
                log.items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Note { text, .. } => Some(text.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_file_that_is_there_and_cannot_be_opened_is_told_with_why_and_does_not_go_along(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("attach-locked");
    let (locked, fine) = (dir.join("locked.txt"), dir.join("fine.txt"));
    std::fs::write(&locked, "text\n").unwrap();
    std::fs::write(&fine, "text\n").unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    // Whoever may read any file (root) has no such file to try.
    if std::fs::File::open(&locked).is_ok() {
        return;
    }
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.attach(&[locked.clone(), fine.clone()], cx))).unwrap();
    let _ = std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o600));
    assert_eq!(cx.update(|cx| view.read(cx).attached()), [fine.to_string_lossy().to_string()], "the file that can be read goes along, and the one that cannot does not");
    let told = notes(cx, &terminal);
    assert!(told.iter().any(|note| note.contains("locked.txt") && note.contains("was not attached") && note.contains("permission was denied")), "the file is named, with why: {told:?}");
    assert!(told.iter().all(|note| !note.contains("os error")), "the reason is the Thread's words, not the system's: {told:?}");
}
