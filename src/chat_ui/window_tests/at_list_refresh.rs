//! The files that an `@` names: the list is read again when it is old (the files that an agent made after the first `@` are in the next one), and it holds what the ignore files and the package
//! folders leave in, by a word of a name with a space in it and by a letter typed as one that the name writes with a letter and its mark. No agent runs.

use super::*;
use std::time::Duration;

/// The words are written into the field as a hand writes them, from the first letter.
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
fn a_file_that_the_agent_made_after_the_first_at_is_named_by_a_later_one_once_the_list_is_old(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("at-refresh");
    std::fs::write(dir.join("first.rs"), "").unwrap();
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    write(cx, handle, &view, "@fir");
    assert_eq!(offered(cx, &view), ["first.rs"]);
    // The agent makes a file; the list that was read at the first `@` has not got it.
    std::fs::write(dir.join("brand_new.rs"), "").unwrap();
    // A list that is old is read again at the next `@`, and the one that stands serves until the new one is there.
    view.update(cx, |view, _| view.indexed_at = std::time::Instant::now().checked_sub(crate::chat_ui::view_offers::INDEX_FRESH + Duration::from_secs(1)));
    write(cx, handle, &view, "@fir");
    write(cx, handle, &view, "@brand");
    assert_eq!(offered(cx, &view), ["brand_new.rs"], "the file that was made since is named");
    assert!(cx.update(|cx| view.read(cx).indexed_at.is_some_and(|at| at.elapsed() < crate::chat_ui::view_offers::INDEX_FRESH)), "and the list is fresh again");
}

#[gpui_kit::test]
fn a_list_that_took_long_to_read_is_not_read_again_as_soon_as_a_quick_one(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("at-refresh-long");
    std::fs::write(dir.join("first.rs"), "").unwrap();
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    write(cx, handle, &view, "@fir");
    assert_eq!(offered(cx, &view), ["first.rs"]);
    std::fs::write(dir.join("brand_new.rs"), "").unwrap();
    // The read took ten seconds, so it is not made again for eighty: a list twenty seconds old is old for a quick read and young for this one.
    let aged = |seconds| std::time::Instant::now().checked_sub(Duration::from_secs(seconds));
    view.update(cx, |view, _| {
        view.index_took = Duration::from_secs(10);
        view.indexed_at = aged(20);
    });
    write(cx, handle, &view, "@brand");
    assert_eq!(offered(cx, &view), Vec::<String>::new(), "the list that stands is used, and it has not the file that was made since");
    assert!(cx.update(|cx| view.read(cx).indexing_for.is_none()), "no read was begun");
    view.update(cx, |view, _| view.indexed_at = aged(100));
    write(cx, handle, &view, "@fir");
    write(cx, handle, &view, "@brand");
    assert_eq!(offered(cx, &view), ["brand_new.rs"], "a list older than eight times the read is read again");
}

#[gpui_kit::test]
fn the_files_an_at_names_are_the_ones_that_the_ignore_files_and_the_package_folders_leave_in(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("at-ignore");
    for folder in ["src", "target/debug", "node_modules/pkg/lib", "docs"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    std::fs::write(dir.join(".gitignore"), "target/\n*.log\n").unwrap();
    // The first three are named; the last three are what the ignore file leaves out, what it leaves out by its pattern, and a package folder that no ignore file names.
    for name in [
        "src/main.rs",
        "src/my file.txt",
        // A name with a letter and its mark apart, as a download or an older disk makes it; the person types the letter as one character.
        "docs/\u{43c}\u{43e}\u{438}\u{306} \u{444}\u{430}\u{439}\u{43b}.txt",
        "target/debug/skipped_by_the_ignore_file.rs",
        "build.log",
        "node_modules/pkg/lib/skipped_with_no_ignore_file.js",
    ] {
        std::fs::write(dir.join(name), "").unwrap();
    }
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    write(cx, handle, &view, "@skipped");
    assert_eq!(offered(cx, &view), Vec::<String>::new(), "nothing that the ignore file or the package folder leaves out is named");
    write(cx, handle, &view, "@file");
    let rows = offered(cx, &view);
    assert!(rows.iter().any(|row| row == "my file.txt"), "a name with a space in it is named by a word of it: {rows:?}");
    write(cx, handle, &view, "@\u{43c}\u{43e}\u{439}");
    let rows = offered(cx, &view);
    assert!(
        rows.iter().any(|row| crate::fold::form(row) == "\u{43c}\u{43e}\u{439} \u{444}\u{430}\u{439}\u{43b}.txt"),
        "a name written with a letter and its mark apart is named by the letter typed as one: {rows:?}"
    );
}

#[gpui_kit::test]
fn a_file_that_the_agent_just_read_is_named_before_the_others_that_go_with_the_letters(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("at-recent");
    for name in ["a_lib.rs", "b_lib.rs", "c_lib.rs"] {
        std::fs::write(dir.join(name), "").unwrap();
    }
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    write(cx, handle, &view, "@lib");
    assert_eq!(offered(cx, &view), ["a_lib.rs", "b_lib.rs", "c_lib.rs"], "with nothing worked on the files go by their names");
    let read = dir.join("c_lib.rs").display().to_string();
    let told = vec![
        crate::chat::Event::ToolBegan { id: "r1".into(), title: "Read c_lib.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        crate::chat::Event::ToolEnded { id: "r1".into(), title: "Read c_lib.rs".into(), ok: true, details: vec![crate::chat::Detail::File(read)], stopped: false },
    ];
    terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    cx.run_until_parked();
    write(cx, handle, &view, "@lib");
    assert_eq!(offered(cx, &view), ["c_lib.rs", "a_lib.rs", "b_lib.rs"], "the file that was read stands first, and the others after it in their order");
    write(cx, handle, &view, "@a_l");
    assert_eq!(offered(cx, &view), ["a_lib.rs"], "a file that was read is no file that goes with every letter");
}
