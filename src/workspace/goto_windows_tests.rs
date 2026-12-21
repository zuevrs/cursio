//! The one search on Windows, from the window's side: a message of a Thread that was said in a home and a project with spaces and Cyrillic letters in their names goes back to its own Thread whichever way
//! the system spells the folder (small letters or capitals, a small drive letter, `/` for `\`, the `\\?\` in front, a `\` at the end), whether the agent wrote it so or the window lists the place so; the field of
//! each pane keeps its words and its files, whatever key picks the message; a message of a project that the window no longer lists opens nothing; and a read of the Threads that comes in after the search was
//! closed changes no pane and is what the next search lists and goes to. The panes are stand-ins, no agent runs, every file is in a folder of the test's own (`testkit::odd`), and a Unix has one spelling of a
//! place, so there the same walk goes through the one.

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::float_window_tests::run;
use super::super::popover_kit::{drawn, window};
use super::goto_search_tests::{here_of, press, results_of_the_search, tell_lines, thread_at};
use super::*;
use crate::chat::Event as Said;
use crate::session_index::{Hit, Refreshed};
use crate::sessions::Product;
use crate::testkit::odd::Odd;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::{cell::RefCell, rc::Rc};

/// The numbers of the two panes. A pane that the window makes is given the next number that its session counts up to, from the first (`Session::new_pane_id`), and the tab that the window begins with has
/// taken the first. Stand-ins that were numbered 1 and 2 were met by the pane of a Thread that a message opened in a tab of its own: that pane took the place of the stand-in with its number, and the
/// Thread of the stand-in, with its field, was gone from the window. These are numbers that the panes that the window makes do not come to and that no other test has: a pane's number is the key of stores
/// that every test of the binary shares.
const FIRST: PaneId = 8481;
const SECOND: PaneId = 8482;
/// The sessions of the Threads that the two panes show, and the names of the files in which Claude keeps them.
const FIRST_SESSION: &str = "agent-door-1";
const SECOND_SESSION: &str = "agent-door-2";

/// What the field of a pane holds: the words written in it, and the files that go along.
type Field = (String, Vec<String>);

/// The ways of writing a folder that the system reads as one place, each with its name, besides the way it is written: on Windows small letters, capitals (the Cyrillic ones too), a small drive letter, `/`
/// between the folders, the `\\?\` in front, and a `\` at the end. A Unix has one way to write a place.
fn ways(path: &Path) -> Vec<(&'static str, String)> {
    let text = path.to_string_lossy().into_owned();
    let mut all = vec![("as written", text.clone())];
    if cfg!(windows) {
        let mut small_drive = text.clone();
        small_drive[..1].make_ascii_lowercase();
        all.extend([
            ("small letters", text.to_lowercase()),
            ("capitals", text.to_uppercase()),
            ("a small drive letter", small_drive),
            ("slashes", text.replace('\\', "/")),
            ("the long prefix", format!(r"\\?\{text}")),
            ("a separator at the end", format!(r"{text}\")),
        ]);
    }
    all
}

/// What the field of pane `id` holds.
fn held_by(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Field {
    cx.update(|cx| {
        let chat = workspace.read(cx).panes.get(&id).and_then(|pane| pane.chat.clone()).unwrap_or_else(|| panic!("pane {id} shows no Thread: it is gone from the window, or a pane that the window made since took its number"));
        let chat = chat.read(cx);
        (chat.draft(cx), chat.attached())
    })
}

/// A file goes along with the next message of pane `id`, as it does when the person drops it on the field.
fn attaches(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId, file: &Path) {
    let files = vec![file.to_path_buf()];
    cx.update(|cx| {
        let chat = workspace.read(cx).panes[&id].chat.clone().expect("a Thread");
        chat.update(cx, |chat, cx| chat.attach(&files, cx));
    });
    cx.run_until_parked();
}

/// Words are typed in the field of pane `id`.
fn writes_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        let chat = workspace.read(cx).panes[&id].chat.clone().expect("a Thread");
        chat.update(cx, |chat, cx| chat.typed_apart(words, window, cx));
    })
    .expect("the window is open");
}

/// A window of the test's own: two panes that are Threads of Claude Code in the project of an odd home, whose files are kept in the folder of the account of that home. The person wrote in the field of each and
/// attached a file to each, and has the keyboard in the second. The fields are let go of in the order that they were made in, so the window goes last.
struct Scene {
    _listening: gpui_kit::Subscription,
    heard: Rc<RefCell<Vec<String>>>,
    workspace: Entity<Workspace>,
    handle: AnyWindowHandle,
    _guard: crate::probe::WindowGuard,
    project: PathBuf,
    /// Where Claude keeps what it writes (`.claude`), the folder of the account.
    account: PathBuf,
    /// The files in which Claude keeps the Threads of the two panes.
    kept: [PathBuf; 2],
    /// What the fields held when the person left them.
    written: [Field; 2],
}

impl Scene {
    fn new(cx: &mut TestAppContext, odd: &Odd) -> Scene {
        let (project, account) = (odd.project(), odd.home().join(".claude"));
        let folder = account.join("projects").join("Проект");
        std::fs::create_dir_all(&folder).unwrap();
        let kept = [FIRST_SESSION, SECOND_SESSION].map(|session| odd.file(&folder, &format!("{session}.jsonl"), "x"));
        let (place, panes) = (project.clone(), [FIRST, SECOND]);
        let (guard, handle, workspace) = window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            tab_of(&mut ws, &panes, "main", window, cx);
            for id in &panes {
                let place = place.clone();
                ws.panes[id].terminal.update(cx, |terminal, _| {
                    terminal.process = Some("claude".to_string());
                    terminal.cwd = Some(place);
                });
            }
            ws
        });
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(1200.0), gpui_kit::px(700.0)));
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        // Each pane shows a Thread of Claude Code, with the session that it has.
        for (id, session) in [(FIRST, FIRST_SESSION), (SECOND, SECOND_SESSION)] {
            let (cwd, place) = (project.to_string_lossy().into_owned(), project.clone());
            cx.update(|cx| {
                let terminal = workspace.read(cx).panes[&id].terminal.clone();
                terminal.update(cx, |terminal, cx| {
                    terminal.cwd = Some(place);
                    terminal.hears(&[Said::Reset, Said::Hello { who: "Claude Code".to_string(), cwd, ready: true, session: Some(session.to_string()) }], cx);
                });
            });
            cx.run_until_parked();
        }
        let (heard, listening) = tell_lines(cx, &workspace);
        let files = [
            odd.file(&project, "Отчёт за квартал №1.txt", "numbers\n"),
            odd.file(&project, "plans & notes (draft) #2.md", "plans\n"),
        ];
        for (id, file, words) in [(FIRST, &files[0], "the first draft, not sent"), (SECOND, &files[1], "a second one, half a sentence")] {
            attaches(cx, &workspace, id, file);
            writes_in(cx, handle, &workspace, id, words);
        }
        run(cx, handle, &workspace, |ws, window, cx| ws.focus_pane(SECOND, window, cx));
        let written = [held_by(cx, &workspace, FIRST), held_by(cx, &workspace, SECOND)];
        assert!(written.iter().all(|(words, files)| !words.is_empty() && files.len() == 1), "something is written in each field and a file goes along: {written:?}");
        Scene { _listening: listening, heard, workspace, handle, _guard: guard, project, account, kept, written }
    }

    /// The window is told that the Threads were read a moment ago: where the account keeps them, and the places of the projects that it lists.
    fn reads_in(&self, cx: &mut TestAppContext, home: &str, places: &[&str]) {
        let accounts = vec![(Product::Claude, PathBuf::from(home))];
        let projects = places.iter().map(|place| (PathBuf::from(place), vec![PathBuf::from(place)])).collect();
        run(cx, self.handle, &self.workspace, move |ws, _, _| {
            ws.goto.set_here(here_of(accounts, projects));
            ws.goto.words_at = Some(std::time::Instant::now());
            ws.goto.accounts_read = Some(accounts_in_use());
        });
    }

    /// The window as it was told of the Threads: the account as written, and the project as written.
    fn reads_as_written(&self, cx: &mut TestAppContext) {
        let (home, project) = (self.account.to_string_lossy().into_owned(), self.project.to_string_lossy().into_owned());
        self.reads_in(cx, &home, &[&project]);
    }

    /// A key on the message `hit` (`open_found_words`): the pane that it went to, and none where nothing was opened.
    fn picks(&self, cx: &mut TestAppContext, hit: &Hit, own_screen: bool, beside: bool) -> Option<PaneId> {
        let hit = hit.clone();
        run(cx, self.handle, &self.workspace, move |ws, window, cx| {
            ws.open_found_words(&hit, own_screen, beside, window, cx);
            ws.goto.found_in
        })
    }

    fn focuses(&self, cx: &mut TestAppContext, id: PaneId) {
        run(cx, self.handle, &self.workspace, move |ws, window, cx| ws.focus_pane(id, window, cx));
    }

    /// The pane that has the keyboard in the tab in front, the tabs there are and the one in front, and what the fields hold.
    fn state(&self, cx: &mut TestAppContext) -> (PaneId, (usize, usize), [Field; 2]) {
        let (focused, tabs) = cx.update(|cx| {
            let ws = self.workspace.read(cx);
            (ws.tabs[ws.active].focused, (ws.tabs.len(), ws.active))
        });
        (focused, tabs, [held_by(cx, &self.workspace, FIRST), held_by(cx, &self.workspace, SECOND)])
    }

    fn said(&self) -> Vec<String> {
        self.heard.borrow().clone()
    }
}

/// A message that was found in the Thread of a pane goes back to that pane, whichever key picks it, whichever way the agent wrote the folder that it worked in and whichever way the window lists the project and the
/// folder of the account: the keyboard goes to the pane that holds the Thread, no tab is opened, no line is said, and the words in the fields and the files that go along are as they were.
#[gpui_kit::test]
fn a_message_goes_back_to_the_pane_of_its_thread_whichever_way_the_folder_is_spelled_and_the_fields_keep_their_words_and_files(cx: &mut TestAppContext) {
    let odd = Odd::new("win-return");
    let accounts = odd.path().join("accounts");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&accounts);
    let scene = Scene::new(cx, &odd);
    assert_eq!(scene.state(cx), (SECOND, (1, 0), scene.written.clone()));
    // The agent wrote the folder of its Thread so, and the window has the project and the account as written.
    scene.reads_as_written(cx);
    for (way, folder) in ways(&scene.project) {
        let (_, hit) = thread_at(&scene.kept[0], FIRST_SESSION, &folder);
        for (own_screen, key) in [(false, "Return"), (true, "Option Return")] {
            scene.focuses(cx, SECOND);
            assert_eq!(scene.picks(cx, &hit, own_screen, false), Some(FIRST), "{key}, the agent wrote the folder with {way}: {folder}");
            assert_eq!(scene.state(cx), (FIRST, (1, 0), scene.written.clone()), "{key}, the agent wrote the folder with {way}");
            assert!(scene.said().is_empty(), "{key}, {way}: {:?}", scene.said());
        }
    }
    // The window lists the project and the folder of the account so, and the agent wrote them as they are.
    let as_written = scene.project.to_string_lossy().into_owned();
    for ((way, place), (_, home)) in ways(&scene.project).into_iter().zip(ways(&scene.account)) {
        scene.reads_in(cx, &home, &[&place]);
        let (_, hit) = thread_at(&scene.kept[1], SECOND_SESSION, &as_written);
        scene.focuses(cx, FIRST);
        assert_eq!(scene.picks(cx, &hit, false, false), Some(SECOND), "the window lists the project with {way}: {place}");
        assert_eq!(scene.state(cx), (SECOND, (1, 0), scene.written.clone()), "the window lists the project with {way}");
        assert!(scene.said().is_empty(), "{way}: {:?}", scene.said());
    }
}

/// The window switched to another project since the search listed the message: the project of the message is no longer one that it lists, so nothing is opened, whichever key picks it, and a line says so; no pane
/// comes to the front and no field is touched. The project is listed again (as the system may spell it otherwise) and the same message goes back to its pane.
#[gpui_kit::test]
fn a_message_of_a_project_that_the_window_no_longer_lists_opens_nothing_and_goes_back_once_it_is_listed_again(cx: &mut TestAppContext) {
    let odd = Odd::new("win-switch");
    let accounts = odd.path().join("accounts");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&accounts);
    let scene = Scene::new(cx, &odd);
    let (home, project) = (scene.account.to_string_lossy().into_owned(), scene.project.to_string_lossy().into_owned());
    let other = odd.path().join("Другой проект с пробелом");
    std::fs::create_dir_all(&other).unwrap();
    let other = other.to_string_lossy().into_owned();
    let (_, hit) = thread_at(&scene.kept[0], FIRST_SESSION, &project);
    // Both projects are listed: the message goes to its pane.
    scene.reads_in(cx, &home, &[&project, &other]);
    assert_eq!(scene.picks(cx, &hit, false, false), Some(FIRST));
    // The window switched to the other project, and the Threads were read for it: the project of the message is not listed.
    scene.reads_in(cx, &home, &[&other]);
    scene.focuses(cx, SECOND);
    for (told, (own_screen, beside)) in [(false, false), (true, false), (false, true)].into_iter().enumerate() {
        assert_eq!(scene.picks(cx, &hit, own_screen, beside), None, "own screen {own_screen}, beside {beside}: nothing was opened");
        assert_eq!(scene.state(cx), (SECOND, (1, 0), scene.written.clone()), "own screen {own_screen}, beside {beside}");
        assert_eq!(scene.said().len(), told + 1, "one line said so for each key");
        assert_eq!(scene.said()[told], not_looked_through());
    }
    // The project is listed again, the way the system may spell it, and the message goes where it went before.
    for (way, place) in ways(&scene.project) {
        scene.reads_in(cx, &home, &[&other, &place]);
        scene.focuses(cx, SECOND);
        assert_eq!(scene.picks(cx, &hit, false, false), Some(FIRST), "the project is listed again with {way}: {place}");
        assert_eq!(scene.state(cx), (FIRST, (1, 0), scene.written.clone()), "{way}");
    }
    assert_eq!(scene.said().len(), 3, "no other line was said");
}

/// A Thread that no pane holds is gone to in a tab of its own, in the folder that the agent wrote however it spelled it, and what is written in the fields of the panes that are there and the files that go along
/// are as they were; the new pane is none of them.
#[gpui_kit::test]
fn a_message_of_a_thread_that_no_pane_holds_opens_a_tab_of_its_own_whichever_way_its_folder_is_spelled_and_no_field_is_touched(cx: &mut TestAppContext) {
    let odd = Odd::new("win-newtab");
    let accounts = odd.path().join("accounts");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&accounts);
    let scene = Scene::new(cx, &odd);
    scene.reads_as_written(cx);
    let mut opened = 1;
    for (number, (way, folder)) in ways(&scene.project).into_iter().enumerate() {
        // Each message is of a Thread of its own: the pane that the one before it opened holds that Thread, and the Thread of this one is held by no pane.
        let (_, hit) = thread_at(&scene.kept[0], &format!("a-thread-that-no-pane-holds-{number}"), &folder);
        let went = scene.picks(cx, &hit, true, false);
        opened += 1;
        let (_, (tabs, _), written) = scene.state(cx);
        assert!(went.is_some_and(|pane| pane != FIRST && pane != SECOND), "{way}: {folder}: the Thread was gone to in a pane of its own, not in {went:?}");
        assert_eq!((tabs, written), (opened, scene.written.clone()), "{way}: a tab of its own, and the fields as they were");
        assert!(scene.said().is_empty(), "{way}: {:?}", scene.said());
    }
}

/// The search was opened before the Threads were read, and put away; the read comes in after that, and the search is opened again. What came in changes no pane, is held for the next search, which lists the message,
/// and the key on it goes to the pane that holds the Thread, with the fields as they were. The folder of the Thread is spelled as the agent wrote it, or the window lists its places so.
#[gpui_kit::test]
fn a_read_that_comes_in_after_the_search_was_closed_changes_no_pane_and_is_what_the_next_search_lists_and_goes_to(cx: &mut TestAppContext) {
    let odd = Odd::new("win-stale");
    let accounts = odd.path().join("accounts");
    let _store = crate::testkit::accounts::accounts_dir_for_test(&accounts);
    let scene = Scene::new(cx, &odd);
    let (home, project) = (scene.account.to_string_lossy().into_owned(), scene.project.to_string_lossy().into_owned());
    let spelled: Vec<(&str, String, String, String)> = ways(&scene.project)
        .into_iter()
        .zip(ways(&scene.account))
        // The folder of the Thread, the place of the project that the window lists and the folder of the account that it lists, for the agent that wrote it so and for the window that lists it so.
        .flat_map(|((way, place), (_, kept))| [(way, place.clone(), project.clone(), home.clone()), (way, project.clone(), place, kept)])
        .collect();
    let search = |cx: &mut TestAppContext| {
        run(cx, scene.handle, &scene.workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
        drawn(cx, scene.handle, "palette-");
        results_of_the_search(cx, &scene.workspace)
    };
    for (way, cwd, place, kept) in spelled {
        run(cx, scene.handle, &scene.workspace, |ws, _, _| ws.forget_thread_words());
        scene.focuses(cx, SECOND);
        // The search is opened and nothing has been read: it lists nothing. It is put away before the read that it waits for comes in.
        assert_eq!(search(cx), Some(0), "{way}: nothing was read yet");
        press(cx, scene.handle, "escape");
        assert_eq!(results_of_the_search(cx, &scene.workspace), None, "{way}: the search is put away");
        // The read comes in: the window is told, there is no search to look again, and no pane is changed.
        let (index, _) = thread_at(&scene.kept[0], FIRST_SESSION, &cwd);
        let here = here_of(vec![(Product::Claude, PathBuf::from(&kept))], vec![(PathBuf::from(&place), vec![PathBuf::from(&place)])]);
        let told = run(cx, scene.handle, &scene.workspace, move |ws, _, cx| {
            let told = ws.goto.words_came(accounts_in_use(), Some((Refreshed::New(index), here)), None);
            if told {
                ws.refresh_palette(cx);
            }
            told
        });
        assert!(told, "{way}: what came in is looked at again");
        assert_eq!((results_of_the_search(cx, &scene.workspace), scene.state(cx)), (None, (SECOND, (1, 0), scene.written.clone())), "{way}: no search, and no pane changed");
        // The search is opened again: the message is listed, and Return goes to the pane that holds its Thread.
        assert_eq!(search(cx), Some(1), "{way}: the folder {cwd}, the place {place}");
        press(cx, scene.handle, "enter");
        assert_eq!(scene.state(cx), (FIRST, (1, 0), scene.written.clone()), "{way}: the folder {cwd}, the place {place}");
        assert!(scene.said().is_empty(), "{way}: {:?}", scene.said());
    }
}
