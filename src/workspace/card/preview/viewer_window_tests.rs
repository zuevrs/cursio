//! A file that a viewer of a plugin is asked to draw (`viewer.rs`, `Open with TITLE`), through a window made for the test: a file that is not given to a plugin says why in one line and the peek stays on it,
//! a plugin that does not run or is not for the file is asked nothing, a viewer that cannot be asked leaves the file as it was, Escape gives the asking up and an answer that comes after is left alone, and a file
//! that is asked again is a new asking whose answer is the one that is taken. No plugin's code runs here: what a viewer would answer is told to the window as the half tells it (`preview_viewer_answer`).
//! Nothing here pins a size, a colour or a look: what is read is which line the peek says and which state it is in.

use super::at_revision_tests::{Opened, described, open, settle, with};
use super::*;
use crate::plugin_host::file_viewers::Provider;
use crate::plugin_proto::{PluginFileViewerSpec, PluginKind, PluginStatus, PluginSummary};
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// A project with a table that a viewer is for, a table with a NUL in it, a text that no viewer is for and, where links are, a link named like a table that leads out of the project to a file beside it.
fn project(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let base = scratch.create().to_path_buf();
    let (root, elsewhere) = (base.join("project"), base.join("elsewhere"));
    std::fs::create_dir_all(&root).unwrap_or_default();
    std::fs::create_dir_all(&elsewhere).unwrap_or_default();
    std::fs::write(root.join("people.csv"), "name,city\nAnn,Paris\n").unwrap_or_default();
    std::fs::write(root.join("binary.csv"), b"a,b\0c\n1,2\n").unwrap_or_default();
    std::fs::write(root.join("notes.txt"), "Notes that no viewer is for\n").unwrap_or_default();
    std::fs::write(elsewhere.join("secret.csv"), "key,value\nk,v\n").unwrap_or_default();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(elsewhere.join("secret.csv"), root.join("leak.csv")).unwrap_or_default();
    }
    (scratch, root)
}

/// A plugin of Luau code, in the state `status`, whose viewer `table` is for the files that end in `csv`.
fn table_plugin(status: PluginStatus) -> PluginSummary {
    PluginSummary {
        id: "demo".into(),
        name: "Demo".into(),
        kind: PluginKind::Luau,
        status,
        capabilities: vec![crate::plugin_host::file_viewers::PERMISSION.to_string()],
        file_viewers: vec![PluginFileViewerSpec { id: "table".into(), title: "Table".into(), extensions: vec!["csv".into()], filenames: Vec::new() }],
        ..PluginSummary::default()
    }
}

fn provider() -> Provider {
    Provider { plugin: "demo".into(), viewer: "table".into() }
}

/// What the peek says of the file and of the asking, as a script reads it.
fn peek(ws: &Workspace) -> String {
    let mut out = String::new();
    ws.preview_describe(&mut out);
    out
}

/// The line that says how the asking of the plugin stands (none while nothing was asked).
fn asking_line(text: &str) -> String {
    text.lines().find(|line| line.starts_with("preview plugin:")).unwrap_or("none").to_string()
}

/// The number of the asking that the peek waits an answer for.
fn ticket(ws: &Workspace) -> u64 {
    ws.files.card.preview.as_ref().and_then(Preview::opened).and_then(|asked| asked.viewer.as_ref()).map(|ask| ask.ticket).expect("a viewer was asked")
}

/// Whether the peek has the file as it shows any file (a table, its lines, or what is said of a file that is none), and not still reading it: what stands in front when no plugin draws.
fn file_is_in_front(cx: &mut TestAppContext, opened: &Opened) -> bool {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().is_some_and(|preview| !matches!(preview.file(), Shown::Reading)))
}

/// The window, with the plugin `plugin` in its list.
fn opened_with(cx: &mut TestAppContext, root: &Path, plugin: PluginSummary) -> Opened {
    let opened = open(cx, root, &[]);
    with(cx, &opened, move |ws, _, _| ws.plugins = vec![plugin]);
    opened
}

/// Asks the viewer to draw `path`, as the line `Open with Table` does, and lets what comes back arrive.
fn ask(cx: &mut TestAppContext, opened: &Opened, path: &Path) {
    let path = path.to_path_buf();
    with(cx, opened, move |ws, window, cx| ws.preview_ask_viewer(&provider(), "Demo", &path, window, cx));
}

#[gpui_kit::test]
fn a_file_that_is_not_text_or_that_a_link_leads_out_of_the_project_is_not_given_and_the_peek_says_why_in_one_line(cx: &mut TestAppContext) {
    let (_keep, root) = project("viewer-refused");
    let opened = opened_with(cx, &root, table_plugin(PluginStatus::Running));
    let mut cases = vec![("binary.csv", "this file is not text")];
    if cfg!(unix) {
        cases.push(("leak.csv", "outside the project"));
    }
    for (file, why) in cases {
        ask(cx, &opened, &root.join(file));
        let text = described(cx, &opened);
        let line = asking_line(&text);
        assert!(line.starts_with("preview plugin: demo/view:table no document: ") && line.contains(why), "{file}: {text}");
        assert!(text.contains(&format!("preview: {file}")), "the peek stands on the file that was asked for: {text}");
    }
}

#[gpui_kit::test]
fn a_plugin_that_does_not_run_or_is_not_for_the_file_is_asked_nothing_and_the_peek_says_so_in_one_line(cx: &mut TestAppContext) {
    let (_keep, root) = project("viewer-not-asked");
    let opened = open(cx, &root, &[]);
    for (status, file, why) in [
        // A plugin that was turned off, or that must be approved again, while the menu stood open.
        (PluginStatus::Off, "people.csv", "is not running"),
        (PluginStatus::NeedsApproval, "people.csv", "is not running"),
        // A plugin that runs, and a file that its viewer is not for.
        (PluginStatus::Running, "notes.txt", "does not open this file"),
    ] {
        with(cx, &opened, move |ws, _, _| ws.plugins = vec![table_plugin(status)]);
        ask(cx, &opened, &root.join(file));
        let text = described(cx, &opened);
        let line = asking_line(&text);
        assert!(line.starts_with("preview plugin: demo/view:table no document: ") && line.contains(why), "{file}: {text}");
        assert!(text.contains(&format!("preview: {file}")) && file_is_in_front(cx, &opened), "the peek is on the file as it had it: {text}");
    }
}

#[gpui_kit::test]
fn a_viewer_whose_code_is_not_running_in_the_window_falls_back_to_the_file_with_a_line_that_says_why(cx: &mut TestAppContext) {
    let (_keep, root) = project("viewer-fallback");
    // The plugin runs by the list, and no half of the window runs its code: the file is read for it, it cannot be asked, and the file stays.
    let opened = opened_with(cx, &root, table_plugin(PluginStatus::Running));
    ask(cx, &opened, &root.join("people.csv"));
    let text = described(cx, &opened);
    let line = asking_line(&text);
    assert!(line.starts_with("preview plugin: demo/view:table no document: ") && line.contains("is not running"), "{text}");
    assert!(text.contains("preview: people.csv") && file_is_in_front(cx, &opened), "the file is what the peek shows: {text}");
    assert!(opened.2.read_with(cx, |ws, _| ws.previewing()), "and the peek stays open for the person to read it");
}

#[gpui_kit::test]
fn escape_gives_the_asking_up_and_an_answer_that_comes_after_is_left_alone(cx: &mut TestAppContext) {
    let (_keep, root) = project("viewer-escape");
    let opened = opened_with(cx, &root, table_plugin(PluginStatus::Running));
    let path = root.join("people.csv");
    // Asked, and nothing has come back yet: the peek is on the file with a line that says the plugin was asked.
    let (number, text) = cx
        .update_window(opened.1, |_, window, cx| {
            opened.2.update(cx, |ws, cx| {
                ws.preview_ask_viewer(&provider(), "Demo", &path, window, cx);
                (ticket(ws), peek(ws))
            })
        })
        .expect("the window is open");
    assert_eq!(asking_line(&text), "preview plugin: demo/view:table asked, no answer yet", "{text}");
    // The window draws the peek (the file is read for the viewer meanwhile, and the viewer cannot be asked: no half runs its code here), and then the key is the person's.
    settle(cx, opened.1);
    assert!(opened.2.read_with(cx, |ws, _| ws.previewing()), "the peek stands until it is put away");
    cx.simulate_keystrokes(opened.1, "escape");
    settle(cx, opened.1);
    assert!(!opened.2.read_with(cx, |ws, _| ws.previewing()), "Escape puts the peek away, and the asking with it");
    // What the plugin says after that is for an asking that is not there: nothing is opened by it.
    with(cx, &opened, move |ws, window, cx| {
        ws.preview_viewer_answer("demo", number, Err("the code failed".into()), window, cx);
        assert!(ws.files.card.preview.is_none(), "an answer that nobody waits for opens nothing");
    });
}

#[gpui_kit::test]
fn a_file_that_is_asked_again_is_a_new_asking_and_only_the_answer_of_the_new_one_is_taken(cx: &mut TestAppContext) {
    let (_keep, root) = project("viewer-again");
    let opened = opened_with(cx, &root, table_plugin(PluginStatus::Running));
    let path = root.join("people.csv");
    with(cx, &opened, move |ws, window, cx| {
        ws.preview_ask_viewer(&provider(), "Demo", &path, window, cx);
        let first = ticket(ws);
        // The peek is put away and the file is asked for again: the numbers of the askings only go up.
        ws.preview_close(window, cx);
        ws.preview_ask_viewer(&provider(), "Demo", &path, window, cx);
        let second = ticket(ws);
        assert!(second > first, "the second asking has a number of its own: {first}, {second}");
        // The answer of the first is for an asking that was given up: the line that says the second was asked stands.
        ws.preview_viewer_answer("demo", first, Err("the old one".into()), window, cx);
        assert_eq!(asking_line(&peek(ws)), "preview plugin: demo/view:table asked, no answer yet", "{}", peek(ws));
        // The answer of the second is taken, and says why there is no document.
        ws.preview_viewer_answer("demo", second, Err("the new one".into()), window, cx);
        let line = asking_line(&peek(ws));
        assert!(line.starts_with("preview plugin: demo/view:table no document: ") && line.contains("the new one"), "{line}");
        // And an answer that comes once the line is said is late: it changes nothing.
        ws.preview_viewer_answer("demo", second, Err("one more".into()), window, cx);
        assert!(asking_line(&peek(ws)).contains("the new one") && !peek(ws).contains("one more"), "{}", peek(ws));
    });
}
