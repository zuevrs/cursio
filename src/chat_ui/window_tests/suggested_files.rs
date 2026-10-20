use super::*;
use crate::chat::{Detail, How};

#[gpui_kit::test]
fn undo_all_drops_new_files_of_the_turn_from_suggestion_chips_and_pressing_a_vanished_file_does_not_attach_empty(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("cursio-suggest-undo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success());

    let scope = "chat-suggest-undo";
    let existing = dir.join("existing.rs");
    let created = dir.join("created.rs");
    std::fs::write(&existing, "pub fn one() {}\n").unwrap();

    crate::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&existing, "pub fn one() {}\npub fn two() {}\n").unwrap();
    std::fs::write(&created, "pub fn made() {}\n").unwrap();
    crate::checkpoint::on_turn_end(scope, &dir).unwrap();

    let events = vec![
        Event::Hello {
            who: "Codex".into(),
            cwd: dir.to_string_lossy().into_owned(),
            ready: true,
            session: Some("s-suggest".into()),
        },
        Event::User { text: "make created.rs and update existing.rs".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: "t1".into(), title: "Edit existing.rs".into(), kind: "edit".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t1".into(),
            title: "Edit existing.rs".into(),
            ok: true,
            details: vec![
                Detail::File(existing.to_string_lossy().into_owned()),
                Detail::Removed("pub fn one() {}".into()),
                Detail::Added("pub fn one() {}\npub fn two() {}".into()),
            ],
            stopped: false,
        },
        Event::ToolBegan { id: "t2".into(), title: "Write created.rs".into(), kind: "write".into(), parent: None, agent: None, args: None },
        Event::ToolEnded {
            id: "t2".into(),
            title: "Write created.rs".into(),
            ok: true,
            details: vec![
                Detail::File(created.to_string_lossy().into_owned()),
                Detail::Added("pub fn made() {}".into()),
            ],
            stopped: false,
        },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Checkpoint {
            turn: 1,
            scope: scope.into(),
            root: dir.to_string_lossy().into_owned(),
            files: 2,
        },
    ];

    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    let footer = cx.update(|cx| view.read(cx).terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::Footer { .. })).unwrap());
    let revert = format!("turn-revert-{footer}");

    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let before = frames_of(window, cx);
        // Before Undo all, both `created.rs` and `existing.rs` are on disk and offered as chips.
        assert!(before.contains_key("chat-suggest-file-0"), "missing chat-suggest-file-0 before Undo all");
        assert!(before.contains_key("chat-suggest-file-1"), "missing chat-suggest-file-1 before Undo all");
        assert_eq!(
            view.read(cx).active_suggestions(cx).0,
            vec![created.to_string_lossy().into_owned(), existing.to_string_lossy().into_owned()]
        );

        // Undo all removes `created.rs` from disk and restores `existing.rs`.
        click_named(window, cx, &revert);
        let after = frames_of(window, cx);
        assert!(!created.exists(), "created.rs was removed by Undo all");
        assert!(existing.exists(), "existing.rs stays on disk");
        assert_eq!(
            view.read(cx).active_suggestions(cx).0,
            vec![existing.to_string_lossy().into_owned()],
            "the file removed by Undo all is gone from the offer"
        );
        assert!(after.contains_key("chat-suggest-file-0"), "existing.rs is still offered");
        assert!(!after.contains_key("chat-suggest-file-1"), "second chip is gone once created.rs is removed");

        // If `existing.rs` disappears from disk after the chips were built and before the press,
        // pressing the chip does nothing and must not attach a 0-byte file.
        let (x, y) = crate::probe::centre("chat-suggest-file-0").expect("chat-suggest-file-0 is drawn");
        std::fs::remove_file(&existing).unwrap();
        let position = gpui_kit::point(px(x), px(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: gpui_kit::Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
        let after_press = frames_of(window, cx);
        assert!(view.read(cx).files.is_empty(), "pressing a chip whose file vanished must not attach an empty file: {:?}", view.read(cx).attached());
        assert!(!after_press.contains_key("chat-file-0"), "no attached file pill was created");
    })
    .unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}
