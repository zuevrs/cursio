//! What a viewer is given is the file that the person chose, by both of the ways in: the line `Open with TITLE` in the menu of a row of the Files tree, and the same line in the menu of a file chip of a Thread
//! (`ChatEvent::OpenFileWith`). Each test changes what stands behind the menu while it is open, as a hand and the disk can: the place of the file put to a link or a folder, the window gone to another project, a
//! read that comes back late, another Thread that has the keys. It says what the viewer is given (the text, or nothing), what the peek and the pane in front still are, and that the file as it was is given
//! when it is asked for again. The panes are stand-ins and a pane is a Thread when it has heard a conversation; no plugin's code runs, so what the viewer would draw is not asked of anybody.

use super::*;
use crate::chat::{Event, How};
use crate::plugin_proto::{PluginFileViewerSpec, PluginKind, PluginSummary};
use crate::testkit::scratch::Scratch;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{click, drawn, window};
use gpui_kit::TestAppContext;

type Made = super::super::at_revision_tests::Opened;
use super::super::at_revision_tests::{settle, with};

/// The words of the table that the viewer is asked for, as the file has them.
const PEOPLE: &str = "name,city\nAnn,Paris\n";

/// A folder with two projects of this run's own, each with a table that a viewer is for, and one more folder that no project holds, with a table in it.
#[cfg_attr(not(unix), allow(dead_code))]
struct Folders {
    _scratch: Scratch,
    one: PathBuf,
    two: PathBuf,
    elsewhere: PathBuf,
}

fn folders(name: &str) -> Folders {
    let scratch = Scratch::new(name);
    let base = scratch.create().to_path_buf();
    let (one, two, elsewhere) = (base.join("one"), base.join("two"), base.join("elsewhere"));
    for folder in [&one, &two, &elsewhere] {
        std::fs::create_dir_all(folder).unwrap();
    }
    std::fs::write(one.join("people.csv"), PEOPLE).unwrap();
    std::fs::write(one.join("more.csv"), "name,city\nBob,Rome\n").unwrap();
    std::fs::write(two.join("notes.txt"), "Notes of the other project\n").unwrap();
    std::fs::write(elsewhere.join("secret.csv"), "key,value\nk,v\n").unwrap();
    Folders { _scratch: scratch, one, two, elsewhere }
}

/// A plugin of Luau code that runs, and whose viewer `table` is for the files that end in `csv`.
fn table_plugin() -> PluginSummary {
    PluginSummary {
        id: "demo".into(),
        name: "Demo".into(),
        kind: PluginKind::Luau,
        status: crate::plugin_proto::PluginStatus::Running,
        capabilities: vec![crate::plugin_host::file_viewers::PERMISSION.to_string()],
        file_viewers: vec![PluginFileViewerSpec { id: "table".into(), title: "Table".into(), extensions: vec!["csv".into()], filenames: Vec::new() }],
        ..PluginSummary::default()
    }
}

fn provider() -> Provider {
    Provider { plugin: "demo".into(), viewer: "table".into() }
}

/// What a program that began a conversation in `folder` would have told: pane `pane` is a Thread once it has heard it.
fn conversation(pane: PaneId, folder: &Path) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: folder.display().to_string(), ready: true, session: Some(format!("identity-{pane}")) },
        Event::User { text: "show me the table".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: "Here it is.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A window of one tab with the panes `ids` in a row, the ones in `threads` showing a Thread, each pane in `root` with the tree of that folder, and the plugin in the list of plugins.
fn opened(cx: &mut TestAppContext, root: &Path, ids: &[PaneId], threads: &[PaneId]) -> Made {
    let (ids, folder) = (ids.to_vec(), root.to_path_buf());
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &ids, "one", window, cx);
        ws.active = 0;
        for id in &ids {
            if let Some(pane) = ws.panes.get(id) {
                pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.clone()));
            }
        }
        ws.files.tree = Some(crate::files::Tree::new(folder));
        ws.plugins = vec![table_plugin()];
        ws
    });
    let folder = root.to_path_buf();
    cx.update(|cx| {
        for id in threads {
            let terminal = view.read(cx).panes[id].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&conversation(*id, &folder), cx));
        }
    });
    cx.run_until_parked();
    settle(cx, handle);
    (guard, handle, view)
}

/// What the peek says of the file and of the asking, as a script reads it.
fn peek(ws: &Workspace) -> String {
    let mut out = String::new();
    ws.preview_describe(&mut out);
    out
}

/// The line that says how the asking of the plugin stands (none while nothing was asked).
fn asking_line(ws: &Workspace) -> String {
    peek(ws).lines().find(|line| line.starts_with("preview plugin:")).unwrap_or("none").to_string()
}

/// The asking that the peek holds: what the viewer was given of the file (none until it was read for it, and none when it was refused), and the number of the asking. None while no viewer is asked.
fn asking(ws: &Workspace) -> Option<(Option<String>, u64)> {
    let ask = ws.files.card.preview.as_ref().and_then(Preview::opened).and_then(|open| open.viewer.as_ref())?;
    Some((ask.given.as_ref().map(|given| given.text.clone()), ask.ticket))
}

/// What the window holds as chosen: the file of the peek and the project it is read in, the pane that has the keys, and the project that the tree shows.
fn chosen(ws: &Workspace) -> (Option<PathBuf>, Option<PathBuf>, PaneId, Option<PathBuf>) {
    (ws.preview_path(), ws.preview_project_root().map(Path::to_path_buf), ws.tabs[0].focused, ws.files.tree.as_ref().map(|tree| tree.root().to_path_buf()))
}

/// The menu of the row of the file `path`, as the right button opens it.
fn open_the_menu(cx: &mut TestAppContext, opened: &Made, path: &Path) {
    let path = path.to_path_buf();
    with(cx, opened, move |ws, window, cx| ws.open_files_menu(path, false, gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(200.0)), window, cx));
}

const LINE: &str = "files-view-with-demo-table";

/// A press on the line `Open with Table` of the menu that stands open.
fn press_the_line(cx: &mut TestAppContext, opened: &Made) {
    assert!(drawn(cx, opened.1, "files-view-with-").contains(&LINE.to_string()), "the menu offers the viewer: {:?}", drawn(cx, opened.1, "files-"));
    click(cx, opened.1, "files-view-with-", LINE);
    settle(cx, opened.1);
}

/// The place of `file` put to a link to `target`, as a program that runs beside the window could.
#[cfg(unix)]
fn to_a_link(file: &Path, target: &Path) {
    std::fs::remove_file(file).unwrap();
    std::os::unix::fs::symlink(target, file).unwrap();
}

/// The place of the file `file` put to a folder.
#[cfg(unix)]
fn to_a_folder(file: &Path) {
    std::fs::remove_file(file).unwrap();
    std::fs::create_dir(file).unwrap();
}

/// What `file` was, written back in the place of whatever is there.
#[cfg(unix)]
fn put_back(file: &Path) {
    match std::fs::symlink_metadata(file) {
        Ok(meta) if meta.is_dir() => std::fs::remove_dir(file).unwrap(),
        Ok(_) => std::fs::remove_file(file).unwrap(),
        Err(_) => {}
    }
    std::fs::write(file, PEOPLE).unwrap();
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_file_put_to_a_link_out_of_the_project_or_to_a_folder_after_its_menu_drew_is_not_given_and_as_it_was_it_is(cx: &mut TestAppContext) {
    let folders = folders("identity-menu");
    let people = folders.one.join("people.csv");
    let opened = opened(cx, &folders.one, &[1], &[]);
    // The panel is open on the project, as it is where a row's menu comes from.
    with(cx, &opened, |ws, window, cx| ws.toggle_files(window, cx));
    for (what, swap) in [("a link out of the project", 0), ("a folder", 1)] {
        open_the_menu(cx, &opened, &people);
        // The menu drew with the file as it was; its place is put to something else before the press.
        match swap {
            0 => to_a_link(&people, &folders.elsewhere.join("secret.csv")),
            _ => to_a_folder(&people),
        }
        press_the_line(cx, &opened);
        let (given, line, path) = opened.2.read_with(cx, |ws, _| (asking(ws).map(|(given, _)| given), asking_line(ws), ws.preview_path()));
        assert_eq!(given, Some(None), "{what}: the viewer was asked for and was given nothing: {line}");
        assert!(line.starts_with("preview plugin: demo/view:table no document: "), "{what}: the peek says that there is no document: {line}");
        assert_eq!(path, Some(people.clone()), "{what}: the peek stands on the file that was chosen");
        put_back(&people);
    }
    // Asked again once the file is as it was, the file is given, and it is the file that was chosen.
    open_the_menu(cx, &opened, &people);
    press_the_line(cx, &opened);
    let given = opened.2.read_with(cx, |ws, _| asking(ws).map(|(given, _)| given));
    assert_eq!(given, Some(Some(PEOPLE.to_string())), "the file as it was is given when it is asked for again");
}

#[gpui_kit::test]
fn a_menu_of_one_project_pressed_after_the_window_went_to_another_reads_nothing_and_leaves_what_was_chosen(cx: &mut TestAppContext) {
    let folders = folders("identity-switch");
    let (people, notes) = (folders.one.join("people.csv"), folders.two.join("notes.txt"));
    let opened = opened(cx, &folders.one, &[1], &[]);
    with(cx, &opened, |ws, window, cx| ws.toggle_files(window, cx));
    open_the_menu(cx, &opened, &people);
    // The window goes to the other project: its pane is there, the panel shows its tree, and a file of it is the one that is chosen now.
    let (two, chosen_there) = (folders.two.clone(), notes.clone());
    with(cx, &opened, move |ws, window, cx| {
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(two.clone()));
        }
        ws.files.tree = Some(crate::files::Tree::new(two));
        ws.file_clicked(&chosen_there, false, window, cx);
    });
    let before = opened.2.read_with(cx, |ws, _| chosen(ws));
    assert_eq!(before.0, Some(notes.clone()), "the file of the other project is what was chosen: {before:?}");
    // The line of the menu of the first project is pressed (the line asks the window as this does, with the path that the menu was drawn for).
    with(cx, &opened, move |ws, window, cx| ws.plugin_view_file(&provider(), &people, window, cx));
    let (after, asked) = opened.2.read_with(cx, |ws, _| (chosen(ws), asking(ws)));
    assert_eq!(after, before, "nothing that was chosen is lost, and the file of the first project is not read in the place of it");
    assert_eq!(asked, None, "no viewer was asked, so nothing of the first project's file was read for one");
}

#[gpui_kit::test]
fn a_read_that_comes_back_for_an_asking_that_was_given_up_is_left_alone_and_the_file_asked_last_is_what_is_given(cx: &mut TestAppContext) {
    let folders = folders("identity-stale");
    let (first, second) = (folders.one.join("people.csv"), folders.one.join("more.csv"));
    let opened = opened(cx, &folders.one, &[1, 2, 3], &[2, 3]);
    with(cx, &opened, move |ws, window, cx| {
        // Thread 2 asks for the first file and, before what was read for it has come back, Thread 3 asks for another.
        ws.tabs[0].focused = 2;
        ws.preview_ask_viewer(&provider(), "Demo", &first, window, cx);
        let (_, old) = asking(ws).expect("the first asking");
        ws.tabs[0].focused = 3;
        ws.preview_ask_viewer(&provider(), "Demo", &second, window, cx);
        let (_, new) = asking(ws).expect("the second asking");
        assert!(new > old, "the second asking has a number of its own: {old}, {new}");
        // The first read comes back now. It is for an asking that another has taken the place of, and the Thread that has the keys is not given its file.
        let stale = Granted { name: "people.csv".into(), ending: "csv".into(), size: 5, cut: false, text: "FIRST".into() };
        ws.preview_viewer_read(old, Ok(stale), cx);
        assert_eq!(asking(ws), Some((None, new)), "the late read is not taken for the asking that is waited for");
        assert_eq!(ws.preview_path(), Some(second.clone()), "the peek is on the file asked last");
        assert_eq!(ws.preview_asker(), Some(3), "and its Thread is the one that asked last");
    });
    // What the disk gave for the second file comes back, and the viewer is given that.
    let given = opened.2.read_with(cx, |ws, _| asking(ws).and_then(|(given, _)| given));
    assert_eq!(given.as_deref(), Some("name,city\nBob,Rome\n"), "the text of the file asked last, and never of the first");
}

#[gpui_kit::test]
fn a_file_that_the_peek_is_already_on_is_asked_for_by_the_thread_that_has_the_keys_now(cx: &mut TestAppContext) {
    let folders = folders("identity-asker");
    let people = folders.one.join("people.csv");
    let opened = opened(cx, &folders.one, &[1, 2, 3], &[2, 3]);
    for thread in [2, 3, 2] {
        let file = people.clone();
        with(cx, &opened, move |ws, window, cx| {
            ws.tabs[0].focused = thread;
            ws.preview_ask_viewer(&provider(), "Demo", &file, window, cx);
        });
        let (asker, path) = opened.2.read_with(cx, |ws, _| (ws.preview_asker(), ws.preview_path()));
        assert_eq!(path, Some(people.clone()), "the peek stays on the file");
        assert_eq!(asker, Some(thread), "`Add to prompt` writes to the Thread that asked last");
    }
}

#[gpui_kit::test]
fn a_line_pressed_in_a_thread_asks_for_the_file_it_named_for_that_thread_and_a_changed_place_is_not_read(cx: &mut TestAppContext) {
    let folders = folders("identity-thread");
    let people = folders.one.join("people.csv");
    let opened = opened(cx, &folders.one, &[1, 2, 3], &[2, 3]);
    let chat = opened.2.read_with(cx, |ws, _| ws.panes[&3].chat.as_ref().expect("a Thread").clone());
    let press = |cx: &mut TestAppContext| {
        let event = crate::chat_ui::ChatEvent::OpenFileWith { path: people.clone(), plugin: "demo".into(), viewer: "table".into() };
        cx.update(|cx| chat.update(cx, |_, cx| cx.emit(event)));
        settle(cx, opened.1);
    };
    // Thread 2 has the keys, and the press is in Thread 3: the window goes to it, and the file is asked for by it.
    with(cx, &opened, |ws, _, _| ws.tabs[0].focused = 2);
    press(cx);
    let (given, path, asker, focused) = opened.2.read_with(cx, |ws, _| (asking(ws).and_then(|(given, _)| given), ws.preview_path(), ws.preview_asker(), ws.tabs[0].focused));
    assert_eq!((path, asker, focused), (Some(people.clone()), Some(3), 3), "the pane that pressed is in front and asked for the file");
    assert_eq!(given.as_deref(), Some(PEOPLE), "the file that the line was pressed for is the one that the viewer is given");
    // The place of the file is put to a link out of the project before another press: nothing of the file outside is given.
    #[cfg(unix)]
    {
        to_a_link(&people, &folders.elsewhere.join("secret.csv"));
        press(cx);
        let (given, line) = opened.2.read_with(cx, |ws, _| (asking(ws).map(|(given, _)| given), asking_line(ws)));
        assert_eq!(given, Some(None), "the file of the other folder is not given: {line}");
        put_back(&people);
    }
    // And once the file is as it was, a press gives it again.
    press(cx);
    let given = opened.2.read_with(cx, |ws, _| asking(ws).and_then(|(given, _)| given));
    assert_eq!(given.as_deref(), Some(PEOPLE), "the file as it was is given when it is asked for again");
}
