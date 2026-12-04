use super::*;
use crate::chat::{Detail, How};

#[gpui_kit::test]
fn undo_all_drops_new_files_of_the_turn_from_suggestion_chips_and_pressing_a_vanished_file_does_not_attach_empty(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("suggest-undo");
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&dir).status().unwrap().success());

    let scope = "chat-suggest-undo";
    let existing = dir.join("existing.rs");
    let created = dir.join("created.rs");
    std::fs::write(&existing, "pub fn one() {}\n").unwrap();

    crate::testkit::checkpoint::on_turn_start(scope, &dir).unwrap();
    std::fs::write(&existing, "pub fn one() {}\npub fn two() {}\n").unwrap();
    std::fs::write(&created, "pub fn made() {}\n").unwrap();
    crate::testkit::checkpoint::on_turn_end(scope, &dir).unwrap();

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
        // The offers are the card of the chip `Files` (build125): it is opened to see them.
        let before = frames_with_card(window, cx, &view, "chat-foot-chip-files");
        // Before Undo all, both `created.rs` and `existing.rs` are on disk and offered as chips.
        assert!(before.contains_key("chat-suggest-file-0"), "missing chat-suggest-file-0 before Undo all");
        assert!(before.contains_key("chat-suggest-file-1"), "missing chat-suggest-file-1 before Undo all");
        assert_eq!(
            view.read(cx).active_suggestions(cx).0,
            vec![created.to_string_lossy().into_owned(), existing.to_string_lossy().into_owned()]
        );

        // Undo all removes `created.rs` from disk and restores `existing.rs`.
        // The press is away from the card, so it shuts it: the chip is still in the row, with one file now, and its card is opened again.
        click_named(window, cx, &revert);
    })
    .unwrap();
    // The files go back off the thread of the window (b4843): the press only begins it.
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let after = frames_with_card(window, cx, &view, "chat-foot-chip-files");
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
}

#[gpui_kit::test]
fn home_folder_thread_draws_and_attaches_relative_suggested_file_chip(cx: &mut TestAppContext) {
    let fake_home = crate::testkit::scratch::fresh("suggest-tilde");
    let project = fake_home.join("work").join("app");
    std::fs::create_dir_all(project.join("src")).unwrap();
    let rel_path = "src/home_widget.rs";
    let full_path = project.join(rel_path);
    let content = "pub fn home_widget() -> usize {\n    42\n}\n";
    std::fs::write(&full_path, content).unwrap();

    // Mended to the new fact (fix181, t1): the `~` of a Thread is read from `procinfo::home()` (`ChatLog::folder`), the one place that turns the
    // words of a Thread's folder into a path, and a window test's home is the one it pinned BEFORE its window was opened. The test used to set the
    // process's HOME after the window was open, which a Thread no longer reads (and a test must not set HOME).
    let _home = crate::testkit::procinfo::pin_home_in_test(fake_home.clone());
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            terminal.update(cx, |term, cx| {
                term.hears(
                    &[
                        Event::Reset,
                        Event::Hello {
                            who: "Claude".into(),
                            cwd: "~/work/app".into(),
                            ready: true,
                            session: Some("s-home".into()),
                        },
                        Event::User {
                            text: "inspect home_widget.rs".into(),
                            queued: false,
                            files: Vec::new(),
                        },
                        Event::ToolBegan {
                            id: "t-read-rel".into(),
                            title: format!("Read {rel_path}"),
                            kind: "read".into(),
                            parent: None,
                            agent: None,
                            args: None,
                        },
                        Event::ToolEnded {
                            id: "t-read-rel".into(),
                            title: format!("Read {rel_path}"),
                            ok: true,
                            details: vec![Detail::File(rel_path.into())],
                            stopped: false,
                        },
                        Event::Said { text: "Read it.".into(), fresh: true },
                        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
                    ],
                    cx,
                );
            });

            let drawn = frames_with_card(window, cx, &view, "chat-foot-chip-files");
            assert_eq!(
                view.read(cx).active_suggestions(cx).0,
                vec![rel_path.to_string()],
                "a relative tool file in a `~/...` Thread must be in active_suggestions"
            );
            assert!(
                drawn.contains_key("chat-suggest-file-0"),
                "chat-suggest-file-0 must be drawn for a relative tool file in a `~/...` Thread: {drawn:?}"
            );

            // Pressing the chip attaches the file from the expanded folder under HOME.
            click_named(window, cx, "chat-suggest-file-0");
            let after = frames_of(window, cx);
            assert!(
                !after.contains_key("chat-suggest-file-0"),
                "the suggestion chip is gone once accepted"
            );
            assert!(
                after.contains_key("chat-file-0"),
                "pressing the suggestion chip must draw the attached file card chat-file-0: {after:?}"
            );
            assert_eq!(
                view.read(cx).attached(),
                vec![full_path.to_string_lossy().into_owned()],
                "pressing the suggestion chip must attach the expanded path under HOME"
            );
            assert_eq!(view.read(cx).files[0].size, content.len() as u64);
            assert_eq!(view.read(cx).files[0].lines, Some(3));
        })
        .unwrap();
    }));

    let _ = std::fs::remove_dir_all(&fake_home);
    if let Err(payload) = result {
        std::panic::resume_unwind(payload);
    }
}


/// What the agent read in its last turn, newest last: a Thread of an agent that takes no pictures (`Event::Takes`), in `dir`.
fn read_events(who: &str, dir: &Path, takes_pictures: bool, read: &[&Path]) -> Vec<Event> {
    let mut events = vec![
        Event::Hello { who: who.into(), cwd: dir.to_string_lossy().into_owned(), ready: true, session: Some("s-suggest-refused".into()) },
        Event::Takes { image: takes_pictures },
        Event::User { text: "read these".into(), queued: false, files: Vec::new() },
    ];
    for (n, path) in read.iter().enumerate() {
        let (id, title) = (format!("t{n}"), format!("Read {}", path.file_name().unwrap().to_string_lossy()));
        events.push(Event::ToolBegan { id: id.clone(), title: title.clone(), kind: "read".into(), parent: None, agent: None, args: None });
        events.push(Event::ToolEnded { id, title, ok: true, details: vec![Detail::File(path.to_string_lossy().into_owned())], stopped: false });
    }
    events.push(Event::Said { text: "Read them.".into(), fresh: true });
    events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    events
}

#[gpui_kit::test]
fn pressing_a_suggested_file_is_attaching_it_a_file_over_the_most_and_a_picture_for_an_agent_that_takes_none_are_refused(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("suggest-refused");
    let (note, shot, huge) = (dir.join("note.txt"), dir.join("shot.png"), dir.join("huge.log"));
    std::fs::write(&note, "hello\n").unwrap();
    std::fs::write(&shot, [0x89, b'P', b'N', b'G']).unwrap();
    // A sparse file: over the most that goes with a message, and no room on the disk.
    std::fs::File::create(&huge).unwrap().set_len(crate::chat::MOST_FILE + 1).unwrap();
    let text = |path: &Path| path.to_string_lossy().into_owned();

    // The newest read stands first among the chips: the large file, then the picture, then the note.
    let (_guard, handle, terminal, view) = chat_window(cx, true, read_events("Cursor Agent", &dir, false, &[&note, &shot, &huge]));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let drawn = frames_with_card(window, cx, &view, "chat-foot-chip-files");
        assert!(drawn.contains_key("chat-suggest-file-2"), "the three files are offered: {:?}", view.read(cx).active_suggestions(cx).0);

        click_named(window, cx, "chat-suggest-file-0");
        assert!(view.read(cx).attached().is_empty(), "a file over the most is not attached: {:?}", view.read(cx).attached());

        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-files");
        click_named(window, cx, "chat-suggest-file-0");
        assert!(view.read(cx).attached().is_empty(), "a picture is not attached for an agent that takes none: {:?}", view.read(cx).attached());
        assert_eq!(view.read(cx).path_offers, vec![text(&shot)], "the picture is offered as its path instead, as an attached one is");

        let _ = frames_with_card(window, cx, &view, "chat-foot-chip-files");
        click_named(window, cx, "chat-suggest-file-0");
        assert_eq!(view.read(cx).attached(), vec![text(&note)], "a file that may go along goes");

        let log = terminal.read(cx).chat().unwrap();
        let said: Vec<&str> = log.items.iter().filter_map(|item| if let Item::Note { text, .. } = item { Some(text.as_str()) } else { None }).collect();
        assert!(said.iter().any(|line| line.contains("huge.log")), "the refusal of the large file is said: {said:?}");
        assert!(said.iter().any(|line| line.contains("shot.png")), "the refusal of the picture is said: {said:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_suggested_file_of_a_thread_on_another_computer_is_not_attached_from_this_one(cx: &mut TestAppContext) {
    let dir = crate::testkit::scratch::fresh("suggest-remote");
    let same_name = dir.join("config.toml");
    std::fs::write(&same_name, "[local]\n").unwrap();
    // The agent's computer has a file of the same path: what it read is not the file that this disk has under that name.
    let (_guard, handle, _terminal, view) = chat_window(cx, true, read_events("Claude", &dir, true, &[&same_name]));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.local = false;
            view.accept_suggested_file(same_name.to_string_lossy().into_owned(), cx);
            assert!(view.attached().is_empty(), "the files of this Thread are on another computer: {:?}", view.attached());
        });
    })
    .unwrap();
}
