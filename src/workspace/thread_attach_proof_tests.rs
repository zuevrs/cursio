//! The move of a Thread into a project (`thread_attach.rs`), looked at where Windows is not the system the first tests were written on. The folder that the new program is asked to work in is
//! the folder that the server is asked for (a whole path, with no `\\?\` in front of it, in the letters the disk has for it), three folders may hold a file of one name, a folder has more than
//! one spelling, a drive's own folder and a share are no folders to ask the disk about, and what the person has in the field (the words and the files beside them) goes on as one draft. What
//! is said of a move is what the window sent to the programs and what the disk holds: a title on a tab says nothing. No window is drawn for the proof, and no key or click is made by
//! the system: what a person does with a mouse or a keyboard is not shown here.

use super::*;
use crate::chat::{AskKind, Event, Input};
use crate::chat_ui::ChatView;
use crate::testkit::steps::with;
use crate::wire::Request;
use crate::workspace::thread_attach_kit_tests::MARKER;
use std::collections::BTreeMap;

/// What a person has half written in the field of a Thread, and the file that stands beside it.
const WORDS: &str = "and then the tests";
const PLAN: &str = "notes/plan.txt";

/// A project that is called as a person may call one: blanks, Cyrillic letters, a dash, an accent and Japanese letters.
const APP_NAME: &str = "Мой проект \u{2014} app é 日本";

fn terminal_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Entity<Terminal> {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone())
}

fn chat_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Entity<ChatView> {
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| ws.panes[&pane].chat.clone()).expect("the Thread shows its conversation")
}

/// What the field of a Thread holds: the words, and the files that stand beside them.
fn field_of(cx: &mut TestAppContext, chat: &Entity<ChatView>) -> (String, Vec<String>) {
    cx.update(|cx| {
        let chat = chat.read(cx);
        (chat.draft(cx), chat.attached())
    })
}

/// What the window sent to the program of `terminal`, as the program reads it, in the order it was sent. Only what the engine takes as input is told: a key or a resize is no part of it.
fn said_to(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<Input> {
    let opening = format!("\x1b]{};", chat::INPUT_CODE);
    cx.update(|cx| {
        terminal
            .read(cx)
            .written_bytes()
            .iter()
            .filter_map(|bytes| {
                let text = String::from_utf8_lossy(bytes).into_owned();
                chat::input_of(text.strip_prefix(opening.as_str())?.strip_suffix('\x07')?)
            })
            .collect()
    })
}

/// What was said to `terminal` as a message or as the answer to a question: what a move must never send by itself, and never send to the wrong program.
fn spoken_to(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<Input> {
    said_to(cx, terminal).into_iter().filter(|input| matches!(input, Input::Say { .. } | Input::Answer { .. } | Input::Pick { .. } | Input::Reply { .. } | Input::Placed { .. })).collect()
}

/// The messages of the person in the Thread of `pane`, each with the files that went along with it.
fn user_rows(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<(String, Vec<String>)> {
    cx.update(|cx| {
        workspace.read(cx).panes[&pane]
            .terminal
            .read(cx)
            .chat()
            .map(|log| {
                log.items
                    .iter()
                    .filter_map(|item| match item {
                        chat::Item::User { text, files, .. } => Some((text.clone(), files.clone())),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn tab_ix(cx: &mut TestAppContext, workspace: &Entity<Workspace>, tab: u64) -> usize {
    workspace.read_with(cx, |ws, _| ws.tabs.iter().position(|candidate| candidate.id == tab).expect("the tab is there"))
}

fn shown_of(path: &Path) -> String {
    crate::projects::shown(path, crate::procinfo::home().as_deref())
}

/// Every file below `dir` with its words, and every folder, by its name from `dir`.
fn tree_of(dir: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, base: &Path, into: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
            let path = entry.path();
            let name = path.strip_prefix(base).expect("below the base").to_string_lossy().replace('\\', "/");
            if path.is_dir() {
                into.insert(format!("{name}/"), String::new());
                walk(&path, base, into);
            } else {
                into.insert(name, std::fs::read_to_string(&path).unwrap_or_default());
            }
        }
    }
    let mut all = BTreeMap::new();
    walk(dir, dir, &mut all);
    all
}

/// The pick of `target` for the Thread of another tab than the scene's: the program that was begun for it.
fn pick_for(cx: &mut TestAppContext, scene: &Scene, tab: u64, pane: PaneId, target: &Path) -> Option<(PaneId, Entity<Terminal>)> {
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.continue_in_project(tab, target.to_path_buf(), window, cx))).expect("the window is open");
    cx.run_until_parked();
    if candidate_of(cx, &scene.workspace, pane).is_some() {
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.run_until_parked();
    }
    candidate_of(cx, &scene.workspace, pane)
}

/// The line of the menu is chosen: the page of projects opens, as it does where nothing is wrong with the Thread.
fn open_page(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.begin_continue_in_project(scene.tab, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn page_is_open(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    workspace.read_with(cx, |ws, _| ws.palette.is_some())
}

fn close_page(cx: &mut TestAppContext, scene: &Scene) {
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.close_palette(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// A row of the page is chosen, as it is by a click or by Return.
fn choose(cx: &mut TestAppContext, scene: &Scene, root: &Path) {
    let choice = crate::palette::Choice::ContinueIn { tab: scene.tab, root: root.to_path_buf() };
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.run_choice(choice, false, false, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// A draft as the disk holds it: the words and the files that stand beside them.
type Kept = Option<(String, Vec<String>)>;

/// What the disk holds under each of `keys` of the Thread's drafts, as (words, files); none where nothing is kept under the key.
fn kept_under(drafts: &Path, keys: &[String]) -> Vec<(String, Kept)> {
    keys.iter().map(|key| (key.clone(), crate::scrollsave::read_chat_draft_in(drafts, std::slice::from_ref(key)).map(|draft| (draft.text, draft.files)))).collect()
}

#[gpui_kit::test]
fn the_agent_that_goes_on_works_in_the_folder_the_server_was_asked_for_among_three_folders_that_hold_a_file_of_one_name_and_nothing_is_moved_or_sent(cx: &mut TestAppContext) {
    let scene = scene_in(cx, "attach-three", "Codex", APP_NAME);
    // The same file in the folder of the Thread, in the project that is chosen and in the one beside it: only the words in it say whose it is.
    std::fs::create_dir_all(scene.folder.join("notes")).unwrap();
    std::fs::write(scene.folder.join(PLAN), "GAMMA plan").unwrap();
    let folders = [scene.folder.clone(), scene.project.clone(), scene.other.clone()];
    let before: Vec<_> = folders.iter().map(|dir| tree_of(dir)).collect();
    let old = terminal_of(cx, &scene.workspace, scene.pane);
    asked_since_last();

    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    // What the window asks of the server for the new pane is what a program of the system is started with: the folder it works in, a whole path in the letters the disk has for it, and the
    // line that asks the agent for the session of the Thread.
    let spawns: Vec<_> = crate::session::Session::take_said_for_test().into_iter().filter_map(|request| if let Request::Spawn(spawn) = request { Some(spawn) } else { None }).collect();
    assert_eq!(spawns.len(), 1, "one program was asked of the server");
    assert_eq!(spawns[0].pane, begun);
    assert_eq!(spawns[0].cwd.as_deref(), scene.project.to_str(), "it is asked to work in the project by the name the disk has for it, and not in the folder of the Thread");
    assert!(!spawns[0].cwd.as_deref().unwrap_or_default().starts_with("\\\\"), "with no long spelling and no share in front of it: {:?}", spawns[0].cwd);
    assert!(spawns[0].input.as_deref().is_some_and(|line| line.contains("--resume codex-session-")), "and its line asks for the session of the Thread: {:?}", spawns[0].input);

    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "the Thread went on");
    let reached = scene.stand_in.receives(begun, NEXT).expect("up");
    assert_eq!(reached.folder, scene.project, "the next message is the agent's work in the project");
    for (dir, words) in [(&scene.folder, "GAMMA plan"), (&scene.project, "ALPHA plan"), (&scene.other, "BETA plan")] {
        assert_eq!(std::fs::read_to_string(dir.join(PLAN)).unwrap(), words, "{dir:?}");
    }
    assert_eq!(std::fs::read_to_string(reached.folder.join(PLAN)).unwrap(), "ALPHA plan", "what the agent reads by that name where it works is the file of the project");
    let after: Vec<_> = folders.iter().map(|dir| tree_of(dir)).collect();
    assert_eq!(after[0], before[0], "the folder of the Thread is as it was: nothing of it was moved or copied");
    assert_eq!(after[2], before[2], "and so is the project beside it");
    let mut wanted = before[1].clone();
    wanted.insert(MARKER.to_string(), format!("{}: {NEXT}\n", reached.session));
    assert_eq!(after[1], wanted, "the project holds what it held and the one line that the message to the agent left");
    assert!(spoken_to(cx, &old).is_empty() && spoken_to(cx, &terminal).is_empty(), "no message was sent by the window: the one that reached the agent was written by the person");
}

#[gpui_kit::test]
fn a_project_that_is_chosen_in_another_spelling_is_gone_on_in_by_the_name_the_disk_has_for_it(cx: &mut TestAppContext) {
    let hows: &[&str] = if cfg!(windows) {
        &["a separator at its end", "a dot in it", "slashes", "capitals", "the drive in the other case", "the long spelling"]
    } else {
        &["a separator at its end", "a dot in it"]
    };
    for (n, how) in hows.iter().enumerate() {
        let scene = scene_in(cx, &format!("attach-spelt-{n}"), "Codex", APP_NAME);
        let text = scene.project.to_string_lossy().into_owned();
        let picked = match *how {
            "a separator at its end" => PathBuf::from(format!("{text}{}", std::path::MAIN_SEPARATOR)),
            "a dot in it" => scene.project.parent().expect("a parent").join(".").join(scene.project.file_name().expect("a name")),
            "slashes" => PathBuf::from(text.replace('\\', "/")),
            "capitals" => PathBuf::from(text.to_uppercase()),
            "the drive in the other case" => PathBuf::from(format!("{}{}", text[..1].to_lowercase(), &text[1..])),
            _ => PathBuf::from(format!(r"\\?\{text}")),
        };
        asked_since_last();
        let (begun, terminal) = pick(cx, &scene, &picked).unwrap_or_else(|| panic!("{how}: no program was begun for {picked:?}"));
        let launch = scene.stand_in.launch_in(cx, &terminal, begun);
        assert_eq!(launch.folder, Some(scene.project.clone()), "{how}: the program is begun in the folder as the disk names it, whichever way it was picked");
        scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
        look(cx, 3);
        assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "{how}: the Thread went on");
        assert_eq!(folder_of(cx, &scene.workspace, begun), Some(scene.project.clone()), "{how}");
    }
}

#[gpui_kit::test]
fn a_folder_inside_a_project_is_a_folder_to_go_on_in_and_the_project_around_it_is_left_alone(cx: &mut TestAppContext) {
    let scene = scene_in(cx, "attach-inside", "Codex", APP_NAME);
    let inside = scene.project.join("notes");
    let before = tree_of(&scene.project);
    let (begun, terminal) = pick(cx, &scene, &inside).expect("a program was begun");
    assert_eq!(scene.stand_in.launch_in(cx, &terminal, begun).folder, Some(inside.clone()), "it is begun in the folder that was chosen, and not in the project around it");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "the Thread went on");
    assert_eq!(folder_of(cx, &scene.workspace, begun), Some(inside.clone()));
    let reached = scene.stand_in.receives(begun, NEXT).expect("up");
    assert_eq!(reached.folder, inside);
    let mut wanted = before;
    wanted.insert(format!("notes/{MARKER}"), format!("{}: {NEXT}\n", reached.session));
    assert_eq!(tree_of(&scene.project), wanted, "the only change in the project is the line that the agent's message left where it works");
}

#[gpui_kit::test]
fn a_pick_that_names_no_whole_path_is_refused_before_anything_is_begun_whatever_the_system_would_make_of_it(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-not-whole", "Codex");
    let spoke = words_of(cx, &scene.workspace, scene.pane);
    let mut picks = vec![PathBuf::from("."), PathBuf::from("src"), PathBuf::new()];
    if cfg!(windows) {
        // A drive's own folder, a name on a drive that has no root, the root of the drive that the program is on and a folder from that root: each is a place of the program for the system.
        let here = std::env::current_dir().expect("the folder of the test");
        let drive = here.components().next().expect("a path of Windows begins with its drive").as_os_str().to_string_lossy().into_owned();
        picks.extend([drive.clone(), format!("{drive}src"), r"\".to_string(), r"\Windows".to_string()].map(PathBuf::from));
    }
    asked_since_last();
    for target in picks {
        assert!(pick(cx, &scene, &target).is_none(), "{target:?}: no program was begun");
        assert_eq!(asked_since_last(), Asked::default(), "{target:?}: the server was asked for nothing");
        assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((Refusal::NotAFolder.words("Codex", &shown_of(&target)), true)), "{target:?}");
        assert_eq!(words_of(cx, &scene.workspace, scene.pane), spoke, "{target:?}");
        assert!(scene.workspace.read_with(cx, |ws, _| ws.panes[&scene.pane].attaching.is_none()), "{target:?}: the pane is free for another try");
    }
    assert_eq!(folder_of(cx, &scene.workspace, scene.pane), Some(scene.folder.clone()), "the Thread is where it was");
    assert!(StandIn::marked_in(&scene.project).is_empty() && StandIn::marked_in(&scene.folder).is_empty());
}

#[gpui_kit::test]
fn a_project_under_the_home_folder_is_gone_on_in_when_the_program_tells_its_folder_with_a_tilde(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-tilde", "Codex");
    // The window is made first: the home of this test is the one that the window's own goes under.
    let home = crate::testkit::home::ThrowawayHome::new("attach-tilde-home");
    let under = home.path().join("Мой проект").join("app");
    std::fs::create_dir_all(under.join("notes")).unwrap();
    std::fs::write(under.join(PLAN), "DELTA plan").unwrap();
    let place = crate::os_fs::canonical(&under).expect("the project is there");
    let (begun, terminal) = pick(cx, &scene, &under).expect("a program was begun");
    assert_eq!(scene.stand_in.launch_in(cx, &terminal, begun).folder, Some(place.clone()), "it is begun in the folder as the disk names it");
    // The engine tells the home as `~` and the names below it with `/`, on every system: that is the folder that was chosen.
    let told = PathBuf::from("~/Мой проект/app");
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Ignores(told)).expect("up");
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "the Thread went on: the folder it told is the folder that was chosen");
    // The chip says the folder as the program told it, and this home lies under the temporary folder, which a Mac keeps behind a link (`/tmp`): it is the project where the disk names both alike.
    let chip = folder_of(cx, &scene.workspace, begun).map(|folder| crate::os_fs::canonical(&folder).unwrap_or(folder));
    assert_eq!(chip, Some(place), "and the Thread works in the project, as the chip of its Thread says it");
}

#[gpui_kit::test]
fn a_program_that_says_it_works_on_a_device_instead_of_the_folder_is_refused_and_the_thread_stays(cx: &mut TestAppContext) {
    // A Unix has no such path: a folder that a program names is a folder of this computer there, and the proof asks the disk about it as it did.
    if !cfg!(windows) {
        return;
    }
    let scene = scene(cx, "attach-device", "Codex");
    let spoke = words_of(cx, &scene.workspace, scene.pane);
    asked_since_last();
    let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    // The folder of the project in the spelling of a device (`\\.\C:\...`): the disk answers for it with no network, so a Thread that goes on shows that the disk was asked about a path that leaves
    // the disks of this computer in its words. It is not asked: the program said a place that was not chosen.
    let by_device = PathBuf::from(format!(r"\\.\{}", scene.project.display()));
    scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Ignores(by_device)).expect("up");
    look(cx, 4);
    let asked = asked_since_last();
    assert_stays(cx, &scene, &spoke, &asked, Some(begun));
    let shown = shown_of(&scene.project);
    assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((Refusal::OtherFolder.words("Codex", &shown), true)));
}

#[gpui_kit::test]
fn a_page_that_is_closed_changes_nothing_and_a_pick_from_a_page_that_went_stale_is_judged_again_by_what_the_thread_is_then(cx: &mut TestAppContext) {
    let sheet = Scratch::new("attach-page-sheet");
    let file = sheet.create().join("Таблица за декабрь.csv");
    std::fs::write(&file, "a,b\n1,2\n").unwrap();
    // Closed with no pick: the Thread, the words in its field and the file beside them are as they were, and no program was begun.
    {
        let scene = scene(cx, "attach-page-closed", "Codex");
        let chat = chat_of(cx, &scene.workspace, scene.pane);
        cx.update_window(scene.handle, |_, window, cx| {
            chat.update(cx, |chat, cx| {
                chat.type_text(WORDS, window, cx);
                chat.attach(std::slice::from_ref(&file), cx);
            })
        })
        .expect("the window is open");
        let held = field_of(cx, &chat);
        assert_eq!(held, (WORDS.to_string(), vec![file.to_string_lossy().into_owned()]), "the field holds the words and the file");
        let spoke = words_of(cx, &scene.workspace, scene.pane);
        asked_since_last();
        open_page(cx, &scene);
        assert!(page_is_open(cx, &scene.workspace), "the page of projects is open");
        close_page(cx, &scene);
        assert!(!page_is_open(cx, &scene.workspace), "and it is closed");
        assert_eq!(asked_since_last(), Asked::default(), "nothing was begun");
        assert!(candidate_of(cx, &scene.workspace, scene.pane).is_none());
        assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane);
        assert_eq!(folder_of(cx, &scene.workspace, scene.pane), Some(scene.folder.clone()));
        assert_eq!(words_of(cx, &scene.workspace, scene.pane), spoke);
        assert_eq!(field_of(cx, &chat), held, "the words and the file are as they were");
    }
    // The agent began a turn while the page stood open.
    {
        let scene = scene(cx, "attach-page-turn", "Codex");
        let shown = shown_of(&scene.project);
        open_page(cx, &scene);
        scene.stand_in.begins_turn(cx, &scene.workspace, scene.pane, "One more thing");
        asked_since_last();
        choose(cx, &scene, &scene.project);
        assert!(candidate_of(cx, &scene.workspace, scene.pane).is_none(), "no program was begun for a pick from a page that was opened before the turn");
        assert_eq!(asked_since_last(), Asked::default());
        assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((Refusal::AtWork.words("Codex", &shown), true)));
        assert!(StandIn::marked_in(&scene.project).is_empty());
    }
    // The folder that the page offered was taken away while it stood open.
    {
        let scene = scene(cx, "attach-page-gone", "Codex");
        let soon_gone = scene.project.parent().expect("a parent").join("soon-gone");
        std::fs::create_dir_all(&soon_gone).unwrap();
        open_page(cx, &scene);
        std::fs::remove_dir_all(&soon_gone).unwrap();
        asked_since_last();
        choose(cx, &scene, &soon_gone);
        assert!(candidate_of(cx, &scene.workspace, scene.pane).is_none(), "no program was begun for a folder that is gone");
        assert_eq!(asked_since_last(), Asked::default());
        assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((Refusal::TargetGone.words("Codex", &shown_of(&soon_gone)), true)));
        assert_eq!(folder_of(cx, &scene.workspace, scene.pane), Some(scene.folder.clone()));
    }
    // The tab of the Thread was closed while the page stood open: the pick is for a Thread that is not there, and begins nothing.
    {
        let scene = scene(cx, "attach-page-closed-tab", "Codex");
        open_page(cx, &scene);
        let ix = tab_ix(cx, &scene.workspace, scene.tab);
        cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.close_tab_at(ix, window, cx))).expect("the window is open");
        cx.run_until_parked();
        asked_since_last();
        choose(cx, &scene, &scene.project);
        let asked = asked_since_last();
        assert!(asked.started.is_empty() && asked.replaced.is_empty(), "no program was begun for a Thread that is gone: {asked:?}");
        assert!(StandIn::marked_in(&scene.project).is_empty());
    }
}

#[gpui_kit::test]
fn two_threads_go_on_each_in_its_own_project_and_the_move_of_one_never_touches_the_other(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-two", "Codex");
    // A second Thread of no project, in a tab of its own, with an agent of its own whose sessions are numbered apart.
    let second = thread_in(cx, scene.handle, &scene.workspace, Some(home()));
    let second_folder = folder_of(cx, &scene.workspace, second).expect("a folder of its own");
    let second_tab = tab_of_pane(cx, &scene.workspace, second);
    let second_agent = StandIn::numbered_from("Codex", 20);
    second_agent.comes_up(cx, &scene.workspace, second, &Way::Follows).expect("up");
    second_agent.talks(cx, &scene.workspace, second, "A different matter", "Noted.");
    second_agent.talks(cx, &scene.workspace, second, "Another thing", "Done.");
    let (spoke_first, spoke_second) = (words_of(cx, &scene.workspace, scene.pane), words_of(cx, &scene.workspace, second));
    asked_since_last();

    // Both are chosen before either program is up.
    let (first_pane, first_terminal) = pick(cx, &scene, &scene.project).expect("a program was begun for the first Thread");
    let (second_pane, second_terminal) = pick_for(cx, &scene, second_tab, second, &scene.other).expect("a program was begun for the second Thread");
    assert_ne!(first_pane, second_pane);
    let asked = asked_since_last();
    assert_eq!(asked.started.len(), 2, "one program for each: {asked:?}");
    // The second comes up first: it goes on, and the first is still as it was, waiting for its own program.
    second_agent.comes_up_in(cx, &second_terminal, second_pane, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, second_tab), second_pane, "the second Thread went on in its project");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane, "the first is the pane it was");
    assert!(candidate_of(cx, &scene.workspace, scene.pane).is_some(), "and its program is still waited for");
    scene.stand_in.comes_up_in(cx, &first_terminal, first_pane, &Way::Follows).expect("up");
    look(cx, 3);
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), first_pane, "the first Thread went on in its project");
    assert_eq!(folder_of(cx, &scene.workspace, first_pane), Some(scene.project.clone()));
    assert_eq!(folder_of(cx, &scene.workspace, second_pane), Some(scene.other.clone()));
    assert_eq!(words_of(cx, &scene.workspace, first_pane), spoke_first, "each has its own talk, once");
    assert_eq!(words_of(cx, &scene.workspace, second_pane), spoke_second);

    let first_reached = scene.stand_in.receives(first_pane, NEXT).expect("up");
    let second_reached = second_agent.receives(second_pane, "Go on with the other matter").expect("up");
    assert_eq!((first_reached.folder.clone(), second_reached.folder.clone()), (scene.project.clone(), scene.other.clone()));
    assert_ne!(first_reached.session, second_reached.session, "two Threads, two sessions");
    assert!(first_reached.heard.iter().any(|said| said == IDEAS) && !first_reached.heard.iter().any(|said| said == "A different matter"), "{:?}", first_reached.heard);
    assert!(second_reached.heard.iter().any(|said| said == "A different matter") && !second_reached.heard.iter().any(|said| said == IDEAS), "{:?}", second_reached.heard);
    assert_eq!((StandIn::marked_in(&scene.project).len(), StandIn::marked_in(&scene.other).len()), (1, 1), "each message went to its own project");
    assert!(StandIn::marked_in(&scene.folder).is_empty() && StandIn::marked_in(&second_folder).is_empty(), "and none to a folder of the Threads");
}

#[gpui_kit::test]
fn a_question_or_a_queued_message_that_comes_while_the_program_comes_up_ends_the_move_and_stays_with_the_thread_that_was_asked(cx: &mut TestAppContext) {
    for (name, asks) in [("attach-ask-midway", true), ("attach-queue-midway", false)] {
        let scene = scene(cx, name, "Codex");
        let shown = shown_of(&scene.project);
        let spoke = words_of(cx, &scene.workspace, scene.pane);
        let old = terminal_of(cx, &scene.workspace, scene.pane);
        asked_since_last();
        let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
        if asks {
            let ask = Event::Ask { id: 7, what: AskKind::Question, title: "Which folder?".into(), details: Vec::new(), offers: vec!["This one".into(), "That one".into()], shape: chat::Shape::default() };
            cx.update(|cx| old.update(cx, |old, cx| old.hears(&[ask], cx)));
        } else {
            scene.stand_in.queues(cx, &scene.workspace, scene.pane, "and this too");
        }
        scene.stand_in.comes_up_in(cx, &terminal, begun, &Way::Follows).expect("up");
        look(cx, 4);
        let asked = asked_since_last();
        assert!(asked.replaced.is_empty(), "{name}: nothing took the place of the Thread: {asked:?}");
        assert!(asked.closed.contains(&begun) && !asked.closed.contains(&scene.pane), "{name}: the program that was begun is ended and the Thread's own is not: {asked:?}");
        assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane, "{name}");
        assert_eq!(folder_of(cx, &scene.workspace, scene.pane), Some(scene.folder.clone()), "{name}");
        let why = if asks { Refusal::Asking } else { Refusal::Waiting };
        assert_eq!(note_of(cx, &scene.workspace, scene.pane), Some((why.words("Codex", &shown), true)), "{name}: the pane says why");
        let mut kept = spoke.clone();
        if !asks {
            kept.push("you: and this too".to_string());
        }
        assert_eq!(words_of(cx, &scene.workspace, scene.pane), kept, "{name}: what was said is there, once");
        // What the agent asked, or what waits for it, is still the old Thread's, and was told to no other program.
        let waiting = cx.update(|cx| old.read(cx).chat().map(|log| (log.asked().map(|ask| (ask.id, ask.answer.is_none())), log.items.queued_users())));
        assert_eq!(waiting, Some((asks.then_some((7, true)), usize::from(!asks))), "{name}");
        assert!(spoken_to(cx, &old).is_empty() && spoken_to(cx, &terminal).is_empty(), "{name}: no answer or message went to either program");
        assert!(StandIn::marked_in(&scene.project).is_empty(), "{name}: nothing was done in the project");
    }
}

#[gpui_kit::test]
fn a_program_of_a_try_that_was_given_up_and_comes_up_late_takes_no_part_in_the_try_after_it(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-late", "Codex");
    let spoke = words_of(cx, &scene.workspace, scene.pane);
    asked_since_last();
    let (first, first_terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
    look(cx, 2);
    crate::widgets::advance_clock(Duration::from_secs(91));
    look(cx, 2);
    let asked = asked_since_last();
    assert_stays(cx, &scene, &spoke, &asked, Some(first));
    // The person chooses again, and then the first program (which was ended) is told to be up.
    let (second, second_terminal) = pick(cx, &scene, &scene.project).expect("another program was begun");
    assert_ne!(first, second);
    scene.stand_in.comes_up_in(cx, &first_terminal, first, &Way::Follows).expect("up late");
    look(cx, 3);
    let asked = asked_since_last();
    assert!(asked.replaced.is_empty(), "a program that was given up is no proof for the next try: {asked:?}");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane);
    assert!(!panes_of(cx, &scene.workspace).contains(&first), "it never became a pane");
    assert!(candidate_of(cx, &scene.workspace, scene.pane).is_some_and(|(pane, _)| pane == second), "the second program is the one that is waited for");
    scene.stand_in.comes_up_in(cx, &second_terminal, second, &Way::Follows).expect("up");
    look(cx, 3);
    let asked = asked_since_last();
    assert_eq!(asked.replaced, vec![(scene.pane, Some(second))], "the move is the second program's: {asked:?}");
    assert_eq!(front_of(cx, &scene.workspace, scene.tab), second);
    assert_eq!(words_of(cx, &scene.workspace, second), spoke, "with what was said before, once");
}

#[gpui_kit::test]
fn the_words_in_the_field_and_the_file_beside_them_stay_one_draft_when_the_move_fails_and_when_it_goes_on_and_nothing_is_sent(cx: &mut TestAppContext) {
    for goes_on in [false, true] {
        let name = if goes_on { "attach-pair-on" } else { "attach-pair-off" };
        // Each of the two has a folder of drafts of its own: what a Thread that stayed leaves there is found by the next window that has a Thread of the same session and the same number.
        let drafts = crate::testkit::scrollsave::use_test_draft_dir(name);
        let scene = scene(cx, name, "Codex");
        let sheet = Scratch::new("attach-pair-sheet");
        let file = sheet.create().join("Отчёт за декабрь.csv");
        std::fs::write(&file, "a,b\n1,2\n").unwrap();
        let old = terminal_of(cx, &scene.workspace, scene.pane);
        let chat = chat_of(cx, &scene.workspace, scene.pane);
        cx.update_window(scene.handle, |_, window, cx| {
            chat.update(cx, |chat, cx| {
                chat.type_text(WORDS, window, cx);
                chat.attach(std::slice::from_ref(&file), cx);
            })
        })
        .expect("the window is open");
        let pair = (WORDS.to_string(), vec![file.to_string_lossy().into_owned()]);
        assert_eq!(field_of(cx, &chat), pair, "{name}: the field holds the words and the file");
        let old_keys = cx.update(|cx| chat.read(cx).draft_keys_all(cx));
        let on_disk = kept_under(drafts.path(), &old_keys);
        assert!(on_disk.iter().all(|(_, kept)| kept.as_ref() == Some(&pair)), "{name}: the disk holds the pair under every key of the Thread before the move: {on_disk:?}");

        asked_since_last();
        let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
        let way = if goes_on { Way::Follows } else { Way::Ends };
        scene.stand_in.comes_up_in(cx, &terminal, begun, &way);
        look(cx, 4);
        assert!(spoken_to(cx, &old).is_empty() && spoken_to(cx, &terminal).is_empty(), "{name}: nothing was sent");
        if goes_on {
            assert_eq!(front_of(cx, &scene.workspace, scene.tab), begun, "{name}: the Thread went on");
            let moved = chat_of(cx, &scene.workspace, begun);
            assert_eq!(field_of(cx, &moved), pair, "{name}: the Thread that went on has the same words and the same file in its field");
            assert!(file.is_file() && std::fs::read_to_string(&file).unwrap() == "a,b\n1,2\n", "{name}: the file is where it was, as it was");
            // The window let go of what the old pane kept under its number. What the Thread keeps is the pair, under every key it has, or nothing: never the words without the file or the file
            // without its words (the crash that comes next finds what the disk has).
            let new_keys = cx.update(|cx| moved.read(cx).draft_keys_all(cx));
            let kept = kept_under(drafts.path(), &new_keys);
            assert!(kept.iter().all(|(_, kept)| kept.as_ref().is_none_or(|draft| *draft == pair)), "{name}: nothing of the pair is kept apart: {kept:?}");
            assert!(kept.iter().any(|(_, kept)| kept.is_some()), "{name}: the draft of the Thread was not lost by the move: {kept:?}");
        } else {
            assert_eq!(front_of(cx, &scene.workspace, scene.tab), scene.pane, "{name}: the Thread stayed");
            assert_eq!(field_of(cx, &chat), pair, "{name}: the Thread that stayed has the words and the file as they were");
            let kept = kept_under(drafts.path(), &old_keys);
            assert!(kept.iter().all(|(_, kept)| kept.as_ref() == Some(&pair)), "{name}: and so has the disk: {kept:?}");
        }
    }
}

#[gpui_kit::test]
fn the_first_message_after_the_move_reaches_the_agent_once_in_the_project_with_the_talk_and_its_files_behind_it(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-follow-up", "Codex");
    let sheet = Scratch::new("attach-follow-sheet");
    let file = sheet.create().join("Таблица за декабрь.csv");
    std::fs::write(&file, "a,b\n1,2\n").unwrap();
    let file_text = file.to_string_lossy().into_owned();
    // A message of the talk that had a file with it, and a file that the agent wrote in the folder of the Thread.
    scene.stand_in.talks_with(cx, &scene.workspace, scene.pane, "Look at the sheet", "It has two columns.", std::slice::from_ref(&file_text));
    std::fs::write(scene.folder.join("idea.md"), "idea 3").unwrap();
    let rows = user_rows(cx, &scene.workspace, scene.pane);
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert_eq!(rows[2], ("Look at the sheet".to_string(), vec![file_text.clone()]));
    let (begun, session) = gone_on(cx, &scene);
    assert_eq!(user_rows(cx, &scene.workspace, begun), rows, "the messages of the talk and the files that went with them stand as they stood");

    // The first message that the person writes goes to the agent once, in the project, with the whole talk behind it (the message that had a file with it too).
    let reached = scene.stand_in.receives(begun, NEXT).expect("the stand-in is up");
    assert_eq!((reached.folder.clone(), reached.session.clone()), (scene.project.clone(), session.clone()), "the agent works in the project, in the session of the Thread");
    for earlier in [IDEAS, CHOICE, "Look at the sheet"] {
        assert!(reached.heard.iter().any(|said| said == earlier), "the session has heard {earlier:?}: {:?}", reached.heard);
    }
    assert_eq!(StandIn::marked_in(&scene.project).len(), 1, "the message left one line in the project");
    assert!(StandIn::marked_in(&scene.folder).is_empty(), "and none in the first folder");
    assert_eq!(std::fs::read_to_string(scene.folder.join("idea.md")).unwrap(), "idea 3", "what the agent wrote before is where it was written");
    assert!(file.is_file(), "and the file that went along with a message of the talk is where it was");
}

#[gpui_kit::test]
fn after_the_move_the_tab_stands_with_its_project_and_the_ordinary_ways_with_the_other_threads_go_on_as_before(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-ordinary", "Codex");
    // Another Thread of no project that was talked in, with a file of the agent's in its folder, and one that nothing was said in.
    let spoken = thread_in(cx, scene.handle, &scene.workspace, Some(home()));
    let spoken_folder = folder_of(cx, &scene.workspace, spoken).expect("a folder of its own");
    let spoken_tab = tab_of_pane(cx, &scene.workspace, spoken);
    let spoken_agent = StandIn::numbered_from("Codex", 20);
    spoken_agent.comes_up(cx, &scene.workspace, spoken, &Way::Follows).expect("up");
    spoken_agent.talks(cx, &scene.workspace, spoken, "A different matter", "Noted.");
    std::fs::write(spoken_folder.join("kept.md"), "kept").unwrap();
    let silent = thread_in(cx, scene.handle, &scene.workspace, Some(home()));
    let silent_folder = folder_of(cx, &scene.workspace, silent).expect("a folder of its own");
    let silent_tab = tab_of_pane(cx, &scene.workspace, silent);
    let silent_agent = StandIn::numbered_from("Codex", 40);
    silent_agent.comes_up(cx, &scene.workspace, silent, &Way::Follows).expect("up");
    assert!(silent_folder.is_dir());
    std::fs::write(scene.folder.join("idea.md"), "idea 3").unwrap();

    let (begun, _) = gone_on(cx, &scene);
    // The tab of the Thread stands with its project, and it is a Thread of a project now: neither of the two lines of its menu is for it.
    drawn(cx, scene.handle, "side-tab-");
    let ix = tab_ix(cx, &scene.workspace, scene.tab);
    assert_eq!(scene.workspace.read_with(cx, |ws, _| ws.tab_root_at(ix)), Some(scene.project.clone()), "the tab is grouped with its project");
    assert!(!scene.workspace.read_with(cx, |ws, cx| ws.can_continue_in_a_project(scene.tab, cx)), "it is not offered the move again");
    assert!(scene.workspace.read_with(cx, |ws, cx| ws.tabs.iter().find(|tab| tab.id == scene.tab).and_then(|tab| ws.scratch_folder_of_tab(tab, cx))).is_none(), "and its folder is no folder of a Thread of no project");
    right_press(cx, scene.handle, &format!("side-tab-{ix}"));
    let lines = drawn(cx, scene.handle, "tab-menu-");
    for line in ["tab-menu-continue-in-project", "tab-menu-turn-into-project"] {
        assert!(!lines.iter().any(|name| name == line), "{line} is no line of the menu of a Thread that has its project: {lines:?}");
    }
    // A tab that is opened in the same project stands with it.
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.open_tab(Some(scene.project.clone()), None, window, cx))).expect("the window is open");
    let together = scene.workspace.read_with(cx, |ws, _| (0..ws.tabs.len()).filter(|ix| ws.tab_root_at(*ix).as_ref() == Some(&scene.project)).count());
    assert_eq!(together, 2, "two tabs of the project stand together");

    // A Thread of no project that was talked in is turned into a project, as it always could be: nothing moves, and the folder is a project's.
    scene.workspace.update(cx, |ws, cx| ws.turn_into_project(spoken_tab, cx));
    cx.run_until_parked();
    assert!(scene.workspace.read_with(cx, |ws, cx| ws.tabs.iter().find(|tab| tab.id == spoken_tab).and_then(|tab| ws.scratch_folder_of_tab(tab, cx))).is_none(), "the Thread that was turned into a project has no folder of a Thread of no project");
    assert_eq!(std::fs::read_to_string(spoken_folder.join("kept.md")).unwrap(), "kept");

    // The tab of a Thread that nothing was said in is closed: its empty folder goes with it, as it always did. The moved Thread's tab is closed after: what was written in the folder it
    // began in, and the project, stay.
    let ix = tab_ix(cx, &scene.workspace, silent_tab);
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.close_tab_at(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(!silent_folder.exists(), "the folder of a Thread that nothing was said in goes with its tab");
    let ix = tab_ix(cx, &scene.workspace, scene.tab);
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.close_tab_at(ix, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(scene.folder.join("idea.md")).unwrap(), "idea 3", "what the agent wrote before the move stays where it was written");
    assert_eq!(std::fs::read_to_string(scene.project.join(PLAN)).unwrap(), "ALPHA plan", "and the project is as it was");
    assert!(!panes_of(cx, &scene.workspace).contains(&begun), "the Thread's pane went with its tab");
}

/// The panes of `workspace` that were asked of the server to work in `folder`, in the order of their numbers.
fn panes_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, folder: &Path) -> Vec<PaneId> {
    workspace.read_with(cx, |ws, cx| {
        let mut found: Vec<PaneId> = ws.panes.iter().filter(|(_, pane)| pane.terminal.read(cx).asked_in.as_deref() == Some(folder)).map(|(id, _)| *id).collect();
        found.sort_unstable();
        found
    })
}

/// The person presses Send in the Thread whose field is `chat`: what is written there is said to the agent, as Return says it.
fn press_send(cx: &mut TestAppContext, scene: &Scene, chat: &Entity<ChatView>) {
    cx.update_window(scene.handle, |_, window, cx| chat.update(cx, |chat, cx| chat.send_written(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The messages among what was said to a program, each as its words and the number of files that went along with it.
fn messages_of(said: &[Input]) -> Vec<(String, usize)> {
    said.iter().filter_map(|input| if let Input::Say { text, files } = input { Some((text.clone(), files.len())) } else { None }).collect()
}

/// What the layout `state` says of the agent that stood in the pane `pane`: its record, and the words of the tab that holds it.
fn record_in(state: &serde_json::Value, pane: PaneId) -> Option<(serde_json::Value, String)> {
    let tab = state["tabs"].as_array()?.iter().find(|tab| tab["agents"].get(pane.to_string()).is_some())?;
    Some((tab["agents"][pane.to_string()].clone(), tab.to_string()))
}

#[gpui_kit::test]
fn what_is_in_the_field_is_said_to_the_agent_once_when_it_is_sent_after_a_move_that_failed_and_after_one_that_went_on(cx: &mut TestAppContext) {
    for goes_on in [false, true] {
        let name = if goes_on { "attach-said-on" } else { "attach-said-off" };
        let _drafts = crate::testkit::scrollsave::use_test_draft_dir(name);
        // No server is there to take what a Thread says: the link is counted as up, so that what the person sends is sent (`Terminal::send_chat`) and leaves the field.
        let _link = crate::terminal::pretend_link_up();
        let scene = scene(cx, name, "Codex");
        let sheet = Scratch::new("attach-said-sheet");
        let file = sheet.create().join("Отчёт за декабрь.csv");
        std::fs::write(&file, "a,b\n1,2\n").unwrap();
        let file_text = file.to_string_lossy().into_owned();
        let old = terminal_of(cx, &scene.workspace, scene.pane);
        let chat = chat_of(cx, &scene.workspace, scene.pane);
        cx.update_window(scene.handle, |_, window, cx| {
            chat.update(cx, |chat, cx| {
                chat.type_text(WORDS, window, cx);
                chat.attach(std::slice::from_ref(&file), cx);
            })
        })
        .expect("the window is open");

        let (begun, terminal) = pick(cx, &scene, &scene.project).expect("a program was begun");
        let way = if goes_on { Way::Follows } else { Way::Ends };
        scene.stand_in.comes_up_in(cx, &terminal, begun, &way);
        look(cx, 4);
        // The Thread that is in front now is the one that the person sends from; the program that is not its own is the one that must hear nothing.
        let here = if goes_on { begun } else { scene.pane };
        assert_eq!(front_of(cx, &scene.workspace, scene.tab), here, "{name}");
        let (program, other) = if goes_on { (terminal_of(cx, &scene.workspace, begun), old.clone()) } else { (old.clone(), terminal.clone()) };
        let field = chat_of(cx, &scene.workspace, here);
        assert_eq!(field_of(cx, &field), (WORDS.to_string(), vec![file_text.clone()]), "{name}: the words and the file are in the field, to be sent");
        assert!(spoken_to(cx, &program).is_empty() && spoken_to(cx, &other).is_empty(), "{name}: the move said nothing to either program");

        press_send(cx, &scene, &field);
        assert_eq!(messages_of(&spoken_to(cx, &program)), vec![(WORDS.to_string(), 1)], "{name}: the message went to the agent of the Thread once, with its file");
        assert!(spoken_to(cx, &other).is_empty(), "{name}: and to no other program");
        assert_eq!(field_of(cx, &field), (String::new(), Vec::new()), "{name}: the field is empty once the message is sent");
        // A second press has nothing in the field to send.
        press_send(cx, &scene, &field);
        assert_eq!(spoken_to(cx, &program).len(), 1, "{name}: a second press said nothing more: {:?}", spoken_to(cx, &program));
        assert!(spoken_to(cx, &other).is_empty(), "{name}");
        assert!(file.is_file(), "{name}: the file that went along is where it was");
    }
}

#[gpui_kit::test]
fn a_window_that_restores_the_moved_thread_with_its_agent_found_begins_it_in_the_project_at_its_session_and_the_talk_and_the_message_after_the_move_are_there_once(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-restore-known", "Codex");
    let sheet = Scratch::new("attach-restore-sheet");
    let file = sheet.create().join("Таблица за декабрь.csv");
    std::fs::write(&file, "a,b\n1,2\n").unwrap();
    let file_text = file.to_string_lossy().into_owned();
    scene.stand_in.talks_with(cx, &scene.workspace, scene.pane, "Look at the sheet", "It has two columns.", std::slice::from_ref(&file_text));
    std::fs::write(scene.folder.join("idea.md"), "idea 3").unwrap();
    let rows = user_rows(cx, &scene.workspace, scene.pane);
    let (begun, session) = gone_on(cx, &scene);
    scene.stand_in.receives(begun, NEXT).expect("the stand-in is up");
    cx.run_until_parked();
    let mut state = layout_of(cx, &scene.workspace);
    state["server_id"] = serde_json::json!(4_000_000_042_u64);
    let state: State = serde_json::from_value(state).expect("a layout this build reads");
    let Scene { _no_path, _guard, workspace: _, project, folder, stand_in, .. } = scene;
    // The window that is restored takes the window lock of its own: the first window's is given back before.
    drop(_guard);
    let (_guard2, _handle2, restored_window) = restored_with(cx, state, &["codex", "npx"]);
    cx.run_until_parked();

    let panes = panes_in(cx, &restored_window, &project);
    assert_eq!(panes.len(), 1, "one pane of the restored window was started in the project: {panes:?}");
    assert!(panes_in(cx, &restored_window, &folder).is_empty(), "and none in the first folder");
    let pane = panes[0];
    let launch = stand_in.launch_of(cx, &restored_window, pane);
    assert_eq!(launch.folder, Some(project.clone()), "it is begun in the project");
    assert_eq!(launch.resumes.as_deref(), Some(session.as_str()), "and its line asks for the session of the Thread: {}", launch.line);
    assert!(!launch.line.contains("--held"), "with no hold in it: {}", launch.line);

    // The agent comes up in the project and tells the session again, as one does that has the session on its disk.
    stand_in.comes_up(cx, &restored_window, pane, &Way::Follows).expect("the stand-in came up in the restored pane");
    look(cx, 3);
    let mut told = rows.clone();
    told.push((NEXT.to_string(), Vec::new()));
    assert_eq!(user_rows(cx, &restored_window, pane), told, "the talk is back as it stood, with the files that went with its messages, and the message that was sent after the move is in it once");
    let program = terminal_of(cx, &restored_window, pane);
    assert!(spoken_to(cx, &program).is_empty(), "the window said nothing to the agent by itself");
    assert_eq!(StandIn::marked_in(&project).len(), 1, "the project holds the one line that the message after the move left, and no other");
    assert!(StandIn::marked_in(&folder).is_empty(), "and the first folder none");
    assert_eq!(std::fs::read_to_string(folder.join("idea.md")).unwrap(), "idea 3", "what the agent wrote in the first folder is where it was written");
    assert!(file.is_file(), "and so is the file that went along with a message");

    // The layout that this window writes in its turn names the project and the session, with no hold in the line, and not the first folder.
    let state = layout_of(cx, &restored_window);
    let (agent, text) = record_in(&state, pane).unwrap_or_else(|| panic!("the layout has the record of the Thread: {state}"));
    assert_eq!(agent["session"], session.as_str(), "{agent}");
    assert_eq!(agent["chat"], true, "{agent}");
    assert!(!agent["command"].as_str().unwrap_or_default().contains("--held"), "{agent}");
    assert!(text.contains(&in_layout(&project)), "the project is the folder of the tab: {text}");
    assert!(!text.contains(&in_layout(&folder)), "and the first folder is named nowhere in it: {text}");
}

#[gpui_kit::test]
fn a_window_that_restores_the_moved_thread_with_its_agent_missing_starts_no_program_and_keeps_the_record_in_the_project(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-restore-missing", "Codex");
    std::fs::write(scene.folder.join("idea.md"), "idea 3").unwrap();
    let (_begun, session) = gone_on(cx, &scene);
    cx.run_until_parked();
    let mut state = layout_of(cx, &scene.workspace);
    state["server_id"] = serde_json::json!(4_000_000_043_u64);
    let state: State = serde_json::from_value(state).expect("a layout this build reads");
    let Scene { _no_path, _guard, workspace: _, project, folder, .. } = scene;
    drop(_guard);
    // Nothing of the agent is on the computer that restores the layout: the lookups of this test look in a folder of their own that is empty (`programs_first::alone`), and the window has heard
    // of no program, whatever the computer under the test has.
    let _alone = crate::testkit::programs_first::alone();
    let (_guard2, _handle2, restored_window) = restored_with(cx, state, &[]);
    cx.run_until_parked();

    let panes = panes_in(cx, &restored_window, &project);
    assert_eq!(panes.len(), 1, "one pane of the restored window was made in the project: {panes:?}");
    assert!(panes_in(cx, &restored_window, &folder).is_empty(), "and none in the first folder");
    let pane = panes[0];
    let program = terminal_of(cx, &restored_window, pane);
    let (line, ended_unopened) = cx.update(|cx| {
        let terminal = program.read(cx);
        (terminal.initial_command().map(str::to_string), terminal.chat().is_some_and(|log| log.over && !log.ready))
    });
    assert_eq!(line, None, "no program was begun for it: the agent is not there to be run");
    assert!(ended_unopened, "the Thread stands as the one of an agent that could not be opened");
    assert!(spoken_to(cx, &program).is_empty(), "nothing was said to any program");
    assert_eq!(std::fs::read_to_string(folder.join("idea.md")).unwrap(), "idea 3", "the first folder is as the agent left it");
    assert!(StandIn::marked_in(&project).is_empty() && StandIn::marked_in(&folder).is_empty(), "and nothing was done in either folder");

    // The card keeps the record, so that the next layout still says what stood here until the person answers it: the project and the session, and not the first folder.
    let state = layout_of(cx, &restored_window);
    let (agent, text) = record_in(&state, pane).unwrap_or_else(|| panic!("the layout still has the record of the Thread: {state}"));
    assert_eq!(agent["session"], session.as_str(), "{agent}");
    assert_eq!(agent["chat"], true, "{agent}");
    assert!(text.contains(&in_layout(&project)), "the project is the folder of the tab: {text}");
    assert!(!text.contains(&in_layout(&folder)), "and the first folder is named nowhere in it: {text}");
}

#[gpui_kit::test]
fn a_thread_that_went_back_to_an_agent_is_begun_again_by_a_window_that_restores_it_at_its_session_and_with_no_hold(cx: &mut TestAppContext) {
    let scene = scene(cx, "attach-restore-returned", "Codex");
    let session = scene.workspace.read_with(cx, |ws, cx| ws.thread_standing(scene.tab, cx)).unwrap().session.expect("the agent said its session");
    // The Thread goes back to the agent that was in it, as a switch back to that agent does it: the pane that takes the place of the old one is begun by the line that says the hold.
    let (old, first) = (scene.pane, scene.folder.clone());
    let back = with(cx, scene.handle, &scene.workspace, |ws, window, cx| {
        let (kept, base) = {
            let terminal = ws.panes[&old].terminal.read(cx);
            let rows: Vec<(chat::Item, String)> = terminal.chat().map(|log| log.items.iter().map(|item| (item.clone(), "Codex".to_string())).collect()).unwrap_or_default();
            (rows, terminal.chat_command().expect("the Thread was begun as a Thread").to_string())
        };
        let go = super::super::return_trip::line_back(&base, "Codex", &session).expect("a line that goes back to the session");
        let new = ws.replace_chat_in_pane(old, &go, Some(first), "Codex".to_string(), &kept, String::new(), None, None, window, cx).expect("the pane is replaced");
        ws.panes[&new].terminal.update(cx, |terminal, _| terminal.goes_back_to(&session));
        new
    });
    let up = scene.stand_in.comes_up(cx, &scene.workspace, back, &Way::Silent).expect("the agent came up");
    assert_eq!(up.session, session, "in the session that it was asked to go back to");
    scene.stand_in.talks(cx, &scene.workspace, back, "Go with idea 3 after all", "Decided.");
    let begun_with = terminal_of(cx, &scene.workspace, back).read_with(cx, |terminal, _| terminal.initial_command().map(str::to_string));
    assert!(begun_with.as_deref().is_some_and(|line| line.contains("--held")), "the pane of the return was begun by the line that says the hold: {begun_with:?}");
    cx.run_until_parked();
    let mut state = layout_of(cx, &scene.workspace);
    state["server_id"] = serde_json::json!(4_000_000_044_u64);
    let state: State = serde_json::from_value(state).expect("a layout this build reads");
    let Scene { _no_path, _guard, workspace: _, folder, stand_in, .. } = scene;
    drop(_guard);
    let (_guard2, _handle2, restored_window) = restored_with(cx, state, &["codex", "npx"]);
    cx.run_until_parked();

    let panes = panes_in(cx, &restored_window, &folder);
    assert_eq!(panes.len(), 1, "one pane of the restored window was started where the Thread was: {panes:?}");
    let launch = stand_in.launch_of(cx, &restored_window, panes[0]);
    assert_eq!(launch.resumes.as_deref(), Some(session.as_str()), "its line asks for the session of the Thread: {}", launch.line);
    assert!(!launch.line.contains("--held"), "and no later start is given the hold: {}", launch.line);
}
