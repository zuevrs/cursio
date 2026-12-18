//! `Changed in this Thread`: which files are a Thread's. The names are read out of what its calls wrote, and a file that nothing names is nobody's.
//!
//! What these tests do not cover, and the funnel says nothing of either: a file that the Thread wrote and that a person or another Thread changed after it is listed as the Thread's (the
//! fact is about paths, not lines), and a Thread that is read back from its file after a restart has the calls that were kept in it and no more.

use super::*;
use crate::acp::Detail;
use crate::chat::{Item, Tool};

const ROOT: &str = "/cursio/thread-files/app";

fn call(state: ToolState, files: &[&str]) -> Item {
    let details = files.iter().flat_map(|file| [Detail::File((*file).to_string()), Detail::Added("x".to_string())]).collect();
    Item::Tool(Tool { id: "t".into(), title: "Edit".into(), kind: "edit".into(), state, details, whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

/// A call of this kind that ended well and names these files.
fn call_of_kind(kind: &str, files: &[&str]) -> Item {
    let Item::Tool(tool) = call(ToolState::Done, files) else { unreachable!("`call` makes a call") };
    Item::Tool(Tool { kind: kind.into(), ..tool })
}

fn wrote(items: &[Item], folder: Option<&str>, root: &str) -> Attributed {
    written_by(items, folder.map(Path::new), Path::new(root))
}

#[test]
fn a_file_that_a_call_of_the_thread_wrote_is_its_by_its_path_from_the_project() {
    let items = [call(ToolState::Done, &["src/a.rs", "/cursio/thread-files/app/lib/b.rs"])];
    let wrote = wrote(&items, Some(ROOT), ROOT);
    assert!(wrote.has("src/a.rs") && wrote.has("lib/b.rs"), "a name that is not whole is read against the Thread's folder, a whole one is itself: {wrote:?}");
    assert_eq!(wrote.len(), 2);
    assert!(!wrote.has("src/other.rs") && !wrote.has("a.rs"), "a file with another path is not the Thread's, whatever its name");
}

#[test]
fn a_row_that_is_a_folder_is_the_threads_when_a_file_of_it_is() {
    let items = [call(ToolState::Done, &["src/deep/a.rs"])];
    let wrote = wrote(&items, Some(ROOT), ROOT);
    assert!(wrote.has("src/") && wrote.has("src/deep/"), "git lists a folder that is all new as one row ending with a slash");
    assert!(!wrote.has("lib/") && !wrote.has("src/deeper/"));
    assert!(!wrote.has("src") && !wrote.has("src/deep"), "a name with no slash at its end is a file, not that folder");
}

#[test]
fn a_call_that_did_not_end_well_wrote_nothing_that_can_be_told() {
    let items = [call(ToolState::Running, &["running.rs"]), call(ToolState::Failed, &["failed.rs"]), call(ToolState::Stopped, &["stopped.rs"]), call(ToolState::Done, &["done.rs"])];
    let wrote = wrote(&items, Some(ROOT), ROOT);
    assert!(wrote.has("done.rs"));
    assert_eq!((wrote.has("running.rs"), wrote.has("failed.rs"), wrote.has("stopped.rs")), (false, false, false));
}

#[test]
fn a_call_that_only_read_a_file_names_it_and_does_not_make_it_the_threads() {
    let kinds = ["read", "search", "fetch", "execute", "think", "other", "edit", "write", "delete", "move"];
    let items: Vec<Item> = kinds
        .iter()
        .map(|kind| {
            let file = format!("{kind}.rs");
            call_of_kind(kind, &[file.as_str()])
        })
        .collect();
    let wrote = wrote(&items, Some(ROOT), ROOT);
    let told: Vec<&str> = kinds.iter().copied().filter(|kind| wrote.has(&format!("{kind}.rs"))).collect();
    assert_eq!(told, ["edit", "write", "delete", "move"], "only a call that changes files says which files are the Thread's: {wrote:?}");
}

#[test]
fn a_name_that_cannot_be_placed_in_the_project_is_nobodys() {
    let items = [call(
        ToolState::Done,
        &[
            "../elsewhere/x.rs",
            "/cursio/thread-files/app-two/y.rs",
            "/cursio/thread-files/app/../app-two/z.rs",
            "/cursio/thread-files/app",
            "",
            "  ",
            "~/notes.md",
            "src/../../up.rs",
            "kept/../src/ok.rs",
        ],
    )];
    let wrote = wrote(&items, Some(ROOT), ROOT);
    assert_eq!(wrote.len(), 1, "only the one that lies in the project is a file of it: {wrote:?}");
    assert!(wrote.has("src/ok.rs"), "its `..` is read out first");
}

#[test]
fn a_name_that_is_not_whole_has_no_owner_where_the_thread_has_no_folder() {
    let items = [call(ToolState::Done, &["a.rs", "/cursio/thread-files/app/b.rs"])];
    let wrote = wrote(&items, None, ROOT);
    assert!(!wrote.has("a.rs"), "read against nothing, it would be a guess");
    assert!(wrote.has("b.rs"), "a whole name needs no folder");
}

#[test]
fn a_thread_that_works_in_another_project_wrote_nothing_in_this_one() {
    let items = [call(ToolState::Done, &["a.rs", "src/b.rs"])];
    let here = wrote(&items, Some(ROOT), ROOT);
    assert_eq!(here.len(), 2);
    let there = wrote(&items, Some(ROOT), "/cursio/thread-files/another");
    assert_eq!(there, Attributed::default(), "the same Thread, asked of the project that the panel switched to");
    let inside = wrote(&items, Some("/cursio/thread-files/app/src"), ROOT);
    assert!(inside.has("src/a.rs") && inside.has("src/src/b.rs"), "a Thread that works in a folder of the project reads its names against that folder");
}

#[test]
fn two_threads_that_wrote_in_one_project_each_have_only_their_own_files() {
    let one = [call(ToolState::Done, &["a.rs", "shared.rs"])];
    let two = [call(ToolState::Done, &["b.rs"]), call(ToolState::Done, &["shared.rs"])];
    let (one, two) = (wrote(&one, Some(ROOT), ROOT), wrote(&two, Some(ROOT), ROOT));
    assert!((one.has("a.rs"), one.has("b.rs"), one.has("shared.rs")) == (true, false, true));
    assert!((two.has("a.rs"), two.has("b.rs"), two.has("shared.rs")) == (false, true, true));
    assert!(!one.has("manual.rs") && !two.has("manual.rs"), "a file that nobody named is no Thread's: it is a person's, or a tool's, or another program's");
}

#[test]
fn the_calls_that_are_not_edits_of_a_file_say_nothing_of_one() {
    let said = Item::Tool(Tool {
        id: "t".into(),
        title: "cargo build".into(),
        kind: "execute".into(),
        state: ToolState::Done,
        details: vec![Detail::Output("Compiling a.rs".into())],
        whole: Vec::new(),
        parent: None,
        agent: None,
        args: None,
        purpose: None,
    });
    assert_eq!(wrote(&[said], Some(ROOT), ROOT), Attributed::default());
}

#[cfg(feature = "offscreen")]
mod window {
    use super::*;
    use crate::chat::{Event, How};
    use crate::gitops::{File, Kind};
    use crate::workspace::door_tests::{quiet_workspace, tab_of};
    use crate::workspace::popover_kit::window;
    use crate::workspace::ship::{Group, Row};
    use gpui_kit::{AnyWindowHandle, Context, Entity, TestAppContext};
    use std::path::PathBuf;

    const ANOTHER: &str = "/cursio/thread-files/another";

    /// What a Thread's engine says when it begins a turn in `ROOT` and edits the files, one call for each.
    fn thread_that_wrote(session: &str, files: &[&str]) -> Vec<Event> {
        let mut said = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: ROOT.into(), ready: true, session: Some(session.into()) }];
        said.extend(a_turn_that_wrote(session, files));
        said
    }

    /// A turn of a Thread that is going on, in which it edits the files.
    fn a_turn_that_wrote(session: &str, files: &[&str]) -> Vec<Event> {
        let mut said = vec![Event::User { text: format!("change the files ({session})"), queued: false, files: Vec::new() }, Event::Started];
        for (ix, file) in files.iter().enumerate() {
            let id = format!("{session}-{}-{ix}", file.replace('.', "-"));
            said.push(Event::ToolBegan { id: id.clone(), title: format!("Edit {file}"), kind: "edit".into(), parent: None, agent: None, args: None });
            said.push(Event::ToolEnded { id, title: format!("Edit {file}"), ok: true, details: vec![Detail::File((*file).into()), Detail::Added("x".into())], stopped: false });
        }
        said.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
        said
    }

    /// The panes are in the project and the panel shows it, and stays on it: a frame that is drawn takes the panel to the folder of the pane in front when that is not the folder it follows, and
    /// the stand-in panes of a test are in a folder of their own.
    fn in_the_project(ws: &mut Workspace, cx: &mut Context<Workspace>) {
        let panes: Vec<PaneId> = ws.panes.keys().copied().collect();
        for id in panes {
            ws.panes[&id].terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from(ROOT)));
        }
        ws.active = 0;
        ws.files.open = true;
        ws.files.following = Some(PathBuf::from(ROOT));
        ws.files.tree = Some(crate::files::Tree::far(PathBuf::from(ROOT)));
    }

    fn hear(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, said: &[Event]) {
        cx.update(|cx| {
            let terminal = view.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(said, cx));
        });
        cx.run_until_parked();
    }

    fn rows(paths: &[&str]) -> Vec<Row> {
        paths.iter().map(|path| Row { group: Group::Changes, file: File { path: (*path).to_string(), worktree: Some(Kind::Modified), ..File::default() }, settled: false }).collect()
    }

    /// What the list shows with the funnel as it stands, and how many files it left out.
    fn listed(ws: &Workspace) -> (Vec<String>, usize) {
        let (kept, hidden) = ws.changes_filtered(rows(&["a.rs", "b.rs", "manual.rs", "shared.rs"]), ReviewScope::Uncommitted);
        (kept.into_iter().map(|row| row.file.path).collect(), hidden)
    }

    /// Where the panel and the Threads stand, for the words of a check that failed.
    fn state(ws: &Workspace, cx: &gpui_kit::App) -> String {
        let mut threads: Vec<String> =
            ws.panes.iter().filter_map(|(id, pane)| pane.terminal.read(cx).chat().map(|log| format!("pane {id} has {} rows and works in {:?}", log.items.len(), log.folder()))).collect();
        threads.sort();
        format!(
            "the panel shows {:?}, the front tab is {} with the keyboard in {:?}, the Thread in front is {:?}, the Threads are [{}], and the funnel holds {:?}",
            ws.files.tree.as_ref().map(|tree| tree.root().to_path_buf()),
            ws.active,
            ws.tabs.get(ws.active).map(|tab| tab.focused),
            ws.thread_in_front(cx),
            threads.join("; "),
            ws.files.card.changes_filter.thread
        )
    }

    /// What the list showed, and where things stood.
    struct Seen {
        listed: (Vec<String>, usize),
        state: String,
    }

    /// `act` is done to the window, the funnel is asked what the Thread in front wrote, and the list is read: all in one turn, so that no frame comes between them.
    fn after(cx: &mut TestAppContext, view: &Entity<Workspace>, act: impl FnOnce(&mut Workspace, &mut Context<Workspace>)) -> Seen {
        view.update(cx, |ws, cx| {
            act(ws, cx);
            ws.thread_files_follow(cx);
            Seen { listed: listed(ws), state: state(ws, cx) }
        })
    }

    fn is(seen: &Seen, kept: &[&str], hidden: usize, why: &str) {
        let want: (Vec<String>, usize) = (kept.iter().map(|path| (*path).to_string()).collect(), hidden);
        assert_eq!(seen.listed, want, "{why}: {}", seen.state);
    }

    const EVERY_CHANGE: [&str; 4] = ["a.rs", "b.rs", "manual.rs", "shared.rs"];

    /// The line `Changed in this Thread` is pressed: says whether the funnel asks for the Thread's files now.
    fn flip(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
        view.update(cx, |ws, cx| {
            ws.changes_filter_flip_thread(cx);
            ws.files.card.changes_filter.only_thread
        })
    }

    /// The window keeps what is asked of the lists for the project that the panel shows, as every frame does.
    fn keep(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
        cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.ship_keep(window, cx))).unwrap();
    }

    #[gpui_kit::test]
    fn the_funnel_keeps_what_the_thread_in_front_wrote_and_follows_the_thread_that_is_in_front(cx: &mut TestAppContext) {
        let (_guard, _handle, view) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[71, 72], "main", window, cx);
            in_the_project(&mut ws, cx);
            ws
        });
        // Two Threads at work in the same project at the same time: one edits a.rs and shared.rs, the other b.rs and shared.rs. Nobody edits manual.rs: a person did.
        hear(cx, &view, 71, &thread_that_wrote("one", &["a.rs", "shared.rs"]));
        hear(cx, &view, 72, &thread_that_wrote("two", &["b.rs", "shared.rs"]));
        // What each Thread wrote is read out of its own rows, before the funnel has a say in it.
        view.read_with(cx, |ws, cx| {
            let threads: [(PaneId, &str, &str); 2] = [(71, "a.rs", "b.rs"), (72, "b.rs", "a.rs")];
            for (pane, has, has_not) in threads {
                let log = ws.panes[&pane].terminal.read(cx).chat().expect("the pane holds a Thread");
                let held = written_by(&log.items, log.folder().as_deref(), Path::new(ROOT));
                assert!(held.has(has) && held.has("shared.rs") && !held.has(has_not), "what the Thread of pane {pane} wrote, read from its rows: {held:?} ({})", state(ws, cx));
            }
        });
        let seen = after(cx, &view, |ws, _| ws.tabs[0].focused = 71);
        is(&seen, &EVERY_CHANGE, 0, "nothing is asked: every change is listed");

        assert!(flip(cx, &view), "the line asks for the Thread's files");
        let seen = after(cx, &view, |ws, _| ws.tabs[0].focused = 71);
        is(&seen, &["a.rs", "shared.rs"], 2, "the first Thread's files, and not the other's or the person's");
        let seen = after(cx, &view, |ws, _| ws.tabs[0].focused = 72);
        is(&seen, &["b.rs", "shared.rs"], 2, "the keyboard moved to the other Thread, and so did the list");

        // The first Thread goes on and edits manual.rs: from then it is its file too, and the other's list is as it was.
        hear(cx, &view, 71, &a_turn_that_wrote("one", &["manual.rs"]));
        let seen = after(cx, &view, |ws, _| ws.tabs[0].focused = 71);
        is(&seen, &["a.rs", "manual.rs", "shared.rs"], 1, "the file that the Thread went on to write is its own now");
        let seen = after(cx, &view, |ws, _| ws.tabs[0].focused = 72);
        is(&seen, &["b.rs", "shared.rs"], 2, "the other Thread's list is as it was");

        // Asked no more, every change is listed again.
        assert!(!flip(cx, &view), "the line asks for the Thread's files no more");
        let seen = after(cx, &view, |_, _| {});
        is(&seen, &EVERY_CHANGE, 0, "every change is listed again");
    }

    #[gpui_kit::test]
    fn with_no_thread_to_say_the_funnel_lists_nothing_rather_than_everything(cx: &mut TestAppContext) {
        let (_guard, _handle, view) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            // Two Threads and a shell in one tab: with the keyboard in the shell it is not said which of the Threads is meant. Another tab has a shell only, and a third a Thread with a shell beside it.
            tab_of(&mut ws, &[71, 72, 73], "main", window, cx);
            tab_of(&mut ws, &[74], "shell", window, cx);
            tab_of(&mut ws, &[75, 76], "pair", window, cx);
            in_the_project(&mut ws, cx);
            ws
        });
        hear(cx, &view, 71, &thread_that_wrote("one", &["a.rs"]));
        hear(cx, &view, 72, &thread_that_wrote("two", &["b.rs"]));
        hear(cx, &view, 75, &thread_that_wrote("pair", &["shared.rs"]));
        assert!(flip(cx, &view), "the line asks for the Thread's files");
        let seen = after(cx, &view, |ws, _| ws.tabs[0].focused = 73);
        is(&seen, &[], 4, "two Threads beside the shell: neither is taken for the one that was meant");
        let seen = after(cx, &view, |ws, _| ws.active = 1);
        is(&seen, &[], 4, "a tab with no Thread has none to say");
        // The tab with one Thread and a shell beside it: the Thread is the one in front even while the keyboard is in the shell.
        let seen = after(cx, &view, |ws, _| {
            ws.active = 2;
            ws.tabs[2].focused = 76;
        });
        is(&seen, &["shared.rs"], 3, "the one Thread of the tab, with the keyboard in the shell beside it");
    }

    #[gpui_kit::test]
    fn a_project_that_the_panel_switches_to_starts_whole_and_the_one_that_was_left_comes_back_as_it_was_asked(cx: &mut TestAppContext) {
        let (_guard, handle, view) = window(cx, |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &[71], "main", window, cx);
            in_the_project(&mut ws, cx);
            ws
        });
        hear(cx, &view, 71, &thread_that_wrote("one", &["a.rs"]));
        // The lists are kept for the project that the panel shows, as the first frame does.
        keep(cx, handle, &view);
        assert!(flip(cx, &view), "the line asks for the Thread's files");
        let seen = after(cx, &view, |ws, _| ws.tabs[0].focused = 71);
        is(&seen, &["a.rs"], 3, "the Thread's file");

        // The panel shows another project: what was asked of the first is not asked of this one, whose list starts whole.
        view.update(cx, |ws, _| ws.files.tree = Some(crate::files::Tree::far(PathBuf::from(ANOTHER))));
        keep(cx, handle, &view);
        let seen = after(cx, &view, |_, _| {});
        is(&seen, &EVERY_CHANGE, 0, "the other project starts whole");
        // Asked there, the Thread wrote nothing under that project: no file of it is the Thread's, and none is taken for it.
        assert!(flip(cx, &view), "the line asks for the Thread's files");
        let seen = after(cx, &view, |_, _| {});
        is(&seen, &[], 4, "the Thread wrote nothing in this project");

        // And back: what was asked of the first project is asked again, and the Thread's files are the Thread's again.
        view.update(cx, |ws, _| ws.files.tree = Some(crate::files::Tree::far(PathBuf::from(ROOT))));
        keep(cx, handle, &view);
        let seen = after(cx, &view, |_, _| {});
        is(&seen, &["a.rs"], 3, "the project that was left is as it was left");
        // Put back, the funnel asks nothing of the Thread.
        view.update(cx, |ws, _| ws.files.card.changes_filter.put_back());
        let seen = after(cx, &view, |_, _| {});
        is(&seen, &EVERY_CHANGE, 0, "put back, every change is listed");
    }
}
