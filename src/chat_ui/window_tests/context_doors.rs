//! The doors by which a file, a path or a failed command comes to the field of a Thread (design7_context_chips): none of them says anything
//! to the agent. Being offered is not being attached, a press attaches (or puts words in the field), and only Send says the message, with
//! the files that were attached and not one that was only offered. A suggestion that was turned away by its cross goes nowhere.
use super::*;
use crate::chat::{Detail, Input};

fn read_of(id: &str, path: &str) -> [Event; 2] {
    [
        Event::ToolBegan { id: id.into(), title: format!("Read {path}"), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: format!("Read {path}"), ok: true, details: vec![Detail::File(path.into())], stopped: false },
    ]
}

/// A Thread that read `README.md` and `src/lib.rs` of a project of this run's own and then ran `cargo test`, which failed.
fn read_two_files_and_failed(dir: &Path) -> Vec<Event> {
    let mut said = vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-chips-door".into()) },
        Event::User { text: "look at them".into(), queued: false, files: Vec::new() },
        Event::Started,
    ];
    said.extend(read_of("t1", "src/lib.rs"));
    said.extend(read_of("t2", "README.md"));
    said.push(Event::ToolBegan { id: "t3".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    said.push(Event::ToolEnded { id: "t3".into(), title: "cargo test".into(), ok: false, details: vec![Detail::Exit(101)], stopped: false });
    said
}

#[gpui_kit::test]
fn what_the_field_offers_is_neither_attached_nor_said_until_it_is_pressed_and_only_send_says_the_message(cx: &mut TestAppContext) {
    let dir = a_project("chips-door");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, read_two_files_and_failed(&dir));
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        // What is offered is the card of the chip `Files` (build125): it is opened to see the chips.
        let drawn = frames_with_card(window, cx, &view, "chat-foot-chip-files");
        // Offered: the two files that were read and the command that failed (a failed command takes a place, so two files and not three).
        let (offered, error) = view.read(cx).active_suggestions(cx);
        assert_eq!(offered, vec!["README.md".to_string(), "src/lib.rs".to_string()], "the newest read comes first");
        assert_eq!(error, Some(("cargo test".to_string(), Some(101))));
        for name in ["chat-suggest-file-0", "chat-suggest-file-1", "chat-suggest-error"] {
            assert!(drawn.contains_key(name), "{name} is drawn: {:?}", drawn.keys().collect::<Vec<_>>());
        }
        // Being offered attaches nothing, writes nothing and says nothing.
        assert!(view.read(cx).attached().is_empty(), "attached: {:?}", view.read(cx).attached());
        assert!(view.read(cx).draft(cx).is_empty());
        assert!(said_so().is_empty(), "said: {:?}", said_so());

        // A press on the first chip attaches that file and only it, as a card, and still says nothing.
        click_named(window, cx, "chat-suggest-file-0");
        let readme = dir.join("README.md").to_string_lossy().into_owned();
        assert_eq!(view.read(cx).attached(), vec![readme.clone()]);
        assert!(view.read(cx).draft(cx).is_empty());
        assert!(said_so().is_empty(), "said: {:?}", said_so());

        // The cross of the other chip turns it away: nothing is attached for it, and nothing is said.
        let after = frames_of(window, cx);
        assert!(after.contains_key("chat-file-0"), "the attached file is a card of its own");
        assert!(after.contains_key("chat-suggest-file-0-dismiss"), "the chip that is left has its cross");
        click_named(window, cx, "chat-suggest-file-0-dismiss");
        assert_eq!(view.read(cx).attached(), vec![readme.clone()], "the cross attaches nothing");
        assert!(view.read(cx).active_suggestions(cx).0.is_empty(), "the file that was turned away is not offered again");
        assert!(said_so().is_empty(), "said: {:?}", said_so());

        // The failed command's chip puts words in the field: they are for the person to read, and are not said either.
        click_named(window, cx, "chat-suggest-error");
        assert_eq!(view.read(cx).draft(cx), "Fix `cargo test` (exit 101)");
        assert!(said_so().is_empty(), "said: {:?}", said_so());

        // Only Send says the message, and it takes the file that was attached, not the one that was only offered.
        view.update(cx, |view, cx| view.send(window, cx));
        match said_so().as_slice() {
            [Input::Say { text, files }] => {
                assert!(text.contains("cargo test"), "{text}");
                assert_eq!(files, &vec![readme.clone()], "one file goes, the one that was pressed");
            }
            other => panic!("one message was said: {other:?}"),
        }
        assert!(view.read(cx).attached().is_empty(), "what went is not attached any more");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_file_that_is_only_offered_is_not_in_the_message_when_it_is_sent_with_no_press_on_its_chip(cx: &mut TestAppContext) {
    let dir = a_project("chips-door-send");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, read_two_files_and_failed(&dir));
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        let _ = frames_of(window, cx);
        assert_eq!(view.read(cx).active_suggestions(cx).0.len(), 2, "two files are offered");
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("just this", window, cx));
            view.send(window, cx);
        });
        match said_so().as_slice() {
            [Input::Say { text, files }] => {
                assert_eq!(text, "just this");
                assert!(files.is_empty(), "no chip was pressed, so no file goes: {files:?}");
            }
            other => panic!("one message was said: {other:?}"),
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_doors_of_the_field_put_cards_and_words_there_and_only_send_says_them(cx: &mut TestAppContext) {
    let dir = a_project("chips-all-doors");
    let said = vec![
        Event::Hello { who: "Cursor Agent".into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-all-doors".into()) },
        Event::Takes { image: false },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    let text = |path: &std::path::Path| path.to_string_lossy().into_owned();
    let (chosen, dropped, shot, folder) = (dir.join("chosen.txt"), dir.join("dropped.txt"), dir.join("shot.png"), dir.join("src"));
    std::fs::write(&chosen, "one").unwrap();
    std::fs::write(&dropped, "two").unwrap();
    std::fs::write(&shot, [0x89, b'P', b'N', b'G']).unwrap();
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        // The + button: the sheet of the Finder ends in `attach`; the file becomes a card, and nothing is said.
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&chosen), cx));
        assert_eq!(view.read(cx).attached(), vec![text(&chosen)]);
        assert!(said_so().is_empty(), "said: {:?}", said_so());
        // A drop: a file is a card and a folder is its path in the words.
        view.update(cx, |view, cx| view.drop_paths(&[dropped.clone(), folder.clone()], window, cx));
        assert_eq!(view.read(cx).attached(), vec![text(&chosen), text(&dropped)]);
        assert!(view.read(cx).draft(cx).contains("src"), "the folder is in the words: {:?}", view.read(cx).draft(cx));
        assert!(said_so().is_empty(), "said: {:?}", said_so());
        // A picture for an agent that takes none is offered as its path: it is not attached and it is not in the words until it is pressed.
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&shot), cx));
        assert_eq!(view.read(cx).attached().len(), 2, "the picture is not attached");
        assert_eq!(view.read(cx).path_offers, vec![text(&shot)]);
        assert!(!view.read(cx).draft(cx).contains("shot.png"));
        assert!(said_so().is_empty(), "said: {:?}", said_so());
        // The doors that put things on the line (the viewer's head, a piece of a diff, the Files tree, the bar over a selection, the
        // Manager's brief) all end in `add_text`: words, at the end of what is written, and not said.
        view.update(cx, |view, cx| view.add_text("@Cargo.toml ", window, cx));
        assert!(view.read(cx).draft(cx).contains("@Cargo.toml"));
        assert!(said_so().is_empty(), "said: {:?}", said_so());
        // Only Send says it: one message, the words, and the two cards that were attached (not the folder, not the picture).
        view.update(cx, |view, cx| view.send(window, cx));
        match said_so().as_slice() {
            [Input::Say { text: words, files }] => {
                assert!(words.contains("@Cargo.toml") && words.contains("src"), "{words}");
                assert_eq!(files, &vec![text(&chosen), text(&dropped)]);
            }
            other => panic!("one message was said: {other:?}"),
        }
    })
    .unwrap();
}
