//! `Always allow` and a banner of the system for a read that the agent worded as a phrase (`Read File`, as Cursor Agent does, `acp/tests/ask_paths.rs`): the question names no file, so the file
//! stands in the dim line under it (`Shape::path`, b628) and nowhere else, and what is private is looked for there as it is in a title that names the file.

use super::mentions_and_drafts::permission;
use super::*;

/// What the agent says when it asks leave to read a file that its question does not name: the file is the dim line of the ask.
fn read_of(id: u64, file: &str) -> Vec<Event> {
    let mut said = permission(id, "Read File", "read", Vec::new());
    for event in &mut said {
        if let Event::Ask { shape, .. } = event {
            shape.path = Some(file.to_string());
        }
    }
    said
}

#[gpui_kit::test]
fn always_allow_is_not_given_for_a_read_of_a_private_file_that_only_the_dim_line_names(cx: &mut TestAppContext) {
    let private = ["/Users/me/.ssh/id_rsa", "C:\\Users\\me\\.aws\\config", "/w/.env.local", "/w/.git/hooks/pre-commit"];
    let mut said = vec![Event::User { text: "look around".into(), queued: false, files: Vec::new() }];
    said.extend(read_of(1, "/w/src/main.rs"));
    for (at, file) in private.iter().enumerate() {
        said.extend(read_of(2 + at as u64, file));
    }
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, _window, cx| {
        let place = |id: u64, cx: &App| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().position(|item| matches!(item, Item::Ask(ask) if ask.id == id)).unwrap();
        assert_eq!(view.read(cx).allowance(place(1, cx), cx), Some(("read".to_string(), 0)), "a read of a file of the project is safe to give for a session");
        for (at, file) in private.iter().enumerate() {
            assert_eq!(view.read(cx).allowance(place(2 + at as u64, cx), cx), None, "a read of {file} is asked about every time, whichever way the agent words it");
        }
        // What was allowed for reads is never answered for the user where the file is private, whatever else is.
        view.update(cx, |view, cx| {
            view.session_allowed_tools.insert("read".to_string());
            view.auto_allow(cx);
        });
        let view = view.read(cx);
        assert!(view.govern.answered.contains(&1), "the read of the file of the project is answered for the user");
        for (at, file) in private.iter().enumerate() {
            assert!(!view.govern.answered.contains(&(2 + at as u64)), "the read of {file} is not answered for the user");
        }
    })
    .unwrap();
}

/// A banner of the system has the question and its block and no dim line (`notify_actions::allows_line`), so for a call whose file only that line names it says no file,
/// and a yes is never pressed for what the banner does not show.
#[gpui_kit::test]
fn a_banner_has_no_yes_for_a_read_whose_file_only_the_dim_line_names(cx: &mut TestAppContext) {
    use crate::workspace::notify_actions::Declined;
    let mut said = vec![Event::User { text: "look around".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    said.extend(read_of(1, "/w/src/main.rs"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        assert_eq!(view.read(cx).banner_line(1, cx), None, "the banner would say `Read File` with an Allow, and not which file");
        assert_eq!(view.update(cx, |view, cx| view.answer_from_banner(1, "Read File", true, window, cx)), Err(Declined::Changed), "a yes from a banner that could not say the file is not given");
        assert!(!view.read(cx).ask.draft.sent, "and the card was not shut");
        // The same read, worded so that the question names the file, is a line that a banner can say whole.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Answered { id: 1, label: Some("Allowed".into()), ok: true }], cx));
        terminal.update(cx, |terminal, cx| terminal.hears(&permission(2, "Read /w/src/main.rs", "read", Vec::new()), cx));
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        assert!(view.read(cx).banner_line(2, cx).is_some_and(|line| line.contains("/w/src/main.rs")), "a question that names the file is told with its file");
    })
    .unwrap();
}
