//! The tasks that assistants gave to other agents, in the one search (`=`, `task_find`): the words typed after the prefix are looked for once they have rested, each row says who gave the task, to which agent,
//! in which project and which part of it said the words, what may be looked at is judged again while rows are shown, and a pick goes to the message that said them, or says why it cannot, and opens no other Thread.
//! A window of GPUI's test platform holds the one search with a door that has no store behind it (`stand_in`); nothing real is run and no agent is started. The last tests give the window
//! the way in that it will be given for real (`assistant_find::Library`), over the files of a scratch place, with stand-in accounts and Threads.

use super::super::agent_door_tests::{begins_a_thread, window_of};
use super::super::float_window_tests::run;
use crate::chat::{Event as Heard, Item};
use crate::fuzzy::Narrow;
use crate::palette::{Go, Palette, Sources};
use crate::session_index::{Hit as MessageHit, Index, Record, Said as Spoken, Who, Words};
use crate::sessions::Product;
use crate::task_find::hit::{Found, Gone, Part, Said, Skipped, Source};
use crate::task_find::port::Tasks;
use crate::assistants::id::AssistantId;
use crate::testkit::assistant_find::fixtures::{Spec, World, index, thread};
use crate::testkit::task_find::stand_in::{StandIn, hit};
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::theme::{Appearance, Theme};
use crate::workspace::popover_kit::{drawn, window};
use crate::layout::PaneId;
use crate::workspace::{Workspace, WorkspaceEvent};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};
use std::sync::Arc;
use std::time::Duration;
use std::{cell::RefCell, rc::Rc};

/// What a look found: `hits`, and nothing else to say.
fn found_in(hits: Vec<crate::task_find::hit::Hit>) -> Found {
    Found { hits, ..Found::default() }
}

fn deploy_and_reply() -> Vec<crate::task_find::hit::Hit> {
    vec![hit("task-1", "deploy the api to staging", Part::Assignment), hit("task-1", "the deploy failed on step 3", Part::Reply)]
}

/// The one search with `query` typed, over a door that has no store behind it, before the words have rested.
fn open(cx: &mut TestAppContext, door: &Arc<StandIn>, query: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Palette>) {
    let door: Arc<dyn Tasks> = door.clone();
    let query = query.to_string();
    window(cx, move |window, cx| {
        let sources = Sources { tasks: Some(door), ..Sources::default() };
        Palette::new(Go { entries: Vec::new(), sources, recent: Vec::new(), query, mono: "Menlo".into() }, Theme::new(Appearance::Dark), window, cx)
    })
}

/// The words have rested and the tasks were looked through.
fn rested(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
}

/// The first line of the dump that has `words` in it (a row is a line).
fn line_with<'a>(dump: &'a str, words: &str) -> &'a str {
    dump.lines().find(|line| line.contains(words)).unwrap_or_else(|| panic!("no line says {words:?}:\n{dump}"))
}

/// What a row says at its right: the part of the task that said the words (the last of what stands in the brackets).
fn part_of(line: &str) -> &str {
    line.trim_end().trim_end_matches(']').rsplit(", ").next().unwrap_or_default()
}

/// The clock goes on in small steps until the dump that `said` gives no longer says `still`: how the list stands the moment after what it showed went (the door's stamp is asked every little
/// while, the rows go, and the words are looked for again after a rest, which the steps do not wait for). What the list said at that moment is what is given back.
fn until_it_is_gone(cx: &mut TestAppContext, said: impl Fn(&mut TestAppContext) -> String, still: &str) -> String {
    for _ in 0..120 {
        cx.executor().advance_clock(Duration::from_millis(25));
        cx.run_until_parked();
        let now = said(cx);
        if !now.contains(still) {
            return now;
        }
    }
    panic!("what the list showed stayed in it for three seconds: {}", said(cx));
}

fn told(cx: &mut TestAppContext, view: &Entity<Palette>) -> String {
    view.read_with(cx, |palette, cx| palette.describe(cx))
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Palette>, words: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |palette, cx| palette.type_text(words, window, cx))).unwrap();
}

#[gpui_kit::test]
fn the_tasks_come_when_the_words_have_rested_and_each_row_says_who_gave_it_to_whom_where_and_which_part(cx: &mut TestAppContext) {
    let door = StandIn::new(deploy_and_reply());
    let (_guard, handle, view) = open(cx, &door, "=deploy");
    let before = told(cx, &view);
    assert!(before.contains(&format!("narrowed: {}\n", Narrow::Tasks.name())) && before.contains("0 results"), "{before}");
    assert!(door.asked().is_empty(), "the tasks are not looked through for a word that has just been typed");

    rested(cx);
    assert_eq!(door.asked(), ["deploy"], "asked once, with what stands after the prefix");
    let after = told(cx, &view);
    assert!(after.starts_with("palette: everything, query \"=deploy\", 2 results\n"), "{after}");
    let (first, second) = (line_with(&after, "deploy the api to staging"), line_with(&after, "the deploy failed on step 3"));
    for said in ["Helper", "Claude Code", "api"] {
        assert!(first.contains(said) && second.contains(said), "who gave it, to which agent and in which project: {said}:\n{after}");
    }
    assert_ne!(part_of(first), part_of(second), "which part of the task said the words:\n{after}");
    let names = drawn(cx, handle, "palette-");
    for wanted in ["palette-task-0", "palette-task-1"] {
        assert!(names.iter().any(|name| name == wanted), "{wanted}: {names:?}");
    }
    assert!(!names.iter().any(|name| name == "palette-prefix-tasks"), "the prefix has no chip under the field: {names:?}");
}

#[gpui_kit::test]
fn the_prefix_alone_asks_for_words_and_a_search_without_the_prefix_never_asks_the_door(cx: &mut TestAppContext) {
    let door = StandIn::new(deploy_and_reply());
    {
        let (_guard, _handle, view) = open(cx, &door, "=");
        rested(cx);
        let said = told(cx, &view);
        assert!(said.contains(&format!("narrowed: {}\n", Narrow::Tasks.name())) && said.contains("nothing:") && said.contains("hint:"), "{said}");
    }
    {
        let (_guard, _handle, view) = open(cx, &door, "deploy");
        rested(cx);
        let said = told(cx, &view);
        assert!(!said.contains("narrowed:") && !said.contains("Helper"), "the ordinary search is as it was: {said}");
    }
    assert!(door.asked().is_empty(), "nothing is asked of the tasks unless the prefix and words were typed");
}

#[gpui_kit::test]
fn the_same_words_are_asked_once_other_words_ask_again_and_the_rows_of_old_words_do_not_stay(cx: &mut TestAppContext) {
    let door = StandIn::new(deploy_and_reply());
    let (_guard, handle, view) = open(cx, &door, "=deploy");
    rested(cx);
    typed(cx, handle, &view, " ");
    rested(cx);
    assert_eq!(door.asked(), ["deploy"], "a blank after the words is not other words");
    typed(cx, handle, &view, "api");
    let typing = told(cx, &view);
    assert!(typing.contains("query \"=deploy api\", 0 results"), "the rows of the words before are not shown for the words that stand now:\n{typing}");
    assert_eq!(door.asked(), ["deploy"], "and the words that stand now were not asked yet");
    rested(cx);
    assert_eq!(door.asked(), ["deploy", "deploy api"]);
    assert!(told(cx, &view).contains("query \"=deploy api\", 2 results"), "{}", told(cx, &view));
}

#[gpui_kit::test]
fn what_the_look_has_to_say_stands_where_there_are_no_rows(cx: &mut TestAppContext) {
    let door = StandIn::new(Vec::new());
    door.finds(Found { said: Said::NoSuchAssistant("zed".to_string()), ..Found::default() });
    {
        let (_guard, _handle, view) = open(cx, &door, "=@zed deploy");
        rested(cx);
        let said = told(cx, &view);
        assert!(said.contains("query \"=@zed deploy\", 0 results") && line_with(&said, "nothing:").contains("zed"), "{said}");
        assert_eq!(door.asked(), ["@zed deploy"], "the names are for the door to find in what it has");
    }
    let skipped = Skipped { elsewhere: vec!["pi".to_string()], ..Skipped::default() };
    door.finds(Found { skipped, ..Found::default() });
    let (_guard, _handle, view) = open(cx, &door, "=staging");
    rested(cx);
    let said = told(cx, &view);
    assert!(said.contains("nothing:") && said.contains("hint:"), "what was not looked through is said where nothing was found:\n{said}");
}

#[gpui_kit::test]
fn the_rows_go_at_once_when_what_may_be_looked_at_changes_and_the_words_are_looked_for_again_with_the_rights_as_they_are(cx: &mut TestAppContext) {
    let door = StandIn::new(deploy_and_reply());
    let (_guard, _handle, view) = open(cx, &door, "=deploy");
    rested(cx);
    assert!(told(cx, &view).contains("query \"=deploy\", 2 results"), "{}", told(cx, &view));

    // An assistant is let go of: its tasks may not be looked at. The next time the door's stamp is asked the rows are gone, before the words are looked for again.
    door.changes_to(found_in(vec![hit("task-2", "deploy the docs", Part::Assignment)]));
    let gone = until_it_is_gone(cx, |cx| told(cx, &view), "2 results");
    assert!(gone.contains("query \"=deploy\", 0 results"), "{gone}");
    assert!(!gone.contains("deploy the api") && !gone.contains("failed on step 3") && !gone.contains("deploy the docs"), "no snippet stays on the screen:\n{gone}");
    assert_eq!(door.asked(), ["deploy"], "the words were not looked for again yet: the rows went first");

    rested(cx);
    let again = told(cx, &view);
    assert_eq!(door.asked(), ["deploy", "deploy"]);
    assert!(again.contains("query \"=deploy\", 1 result\n") && again.contains("deploy the docs"), "{again}");
    assert!(!again.contains("deploy the api") && !again.contains("failed on step 3"), "what may not be looked at is not found again:\n{again}");
}

#[gpui_kit::test]
fn a_look_during_which_the_rights_changed_shows_nothing_of_what_it_found(cx: &mut TestAppContext) {
    let door = StandIn::new(vec![hit("task-1", "the secret deploy key", Part::Assignment)]);
    door.changes_during_the_next_look(found_in(vec![hit("task-2", "deploy the docs", Part::Assignment)]));
    let (_guard, _handle, view) = open(cx, &door, "=deploy");
    cx.executor().advance_clock(Duration::from_millis(250));
    cx.run_until_parked();
    let first = told(cx, &view);
    assert_eq!(door.asked(), ["deploy"]);
    assert!(!first.contains("secret") && first.contains("0 results"), "the look that the change came in the middle of is not shown:\n{first}");

    rested(cx);
    let second = told(cx, &view);
    assert_eq!(door.asked(), ["deploy", "deploy"], "it is made again with the rights as they are now");
    assert!(second.contains("deploy the docs") && !second.contains("secret"), "{second}");
}

/// The rights were another's for a moment in the middle of a look and are as they were when it ends (an account turned and turned back): the stamp is the same on both sides of it, so that it cannot say
/// anything of the middle, and what the look found is of the other rights. The look says which rights it judged by, and it is not shown for that; the words are looked for again with the rights as they are.
#[gpui_kit::test]
fn a_look_that_was_judged_by_other_rights_than_those_it_ends_under_shows_nothing_of_what_it_found(cx: &mut TestAppContext) {
    let door = StandIn::new(vec![hit("task-1", "deploy the api to staging", Part::Assignment)]);
    door.flickers_during_the_next_look(found_in(vec![hit("task-2", "deploy the key of the other account", Part::Assignment)]));
    let (_guard, _handle, view) = open(cx, &door, "=deploy");
    cx.executor().advance_clock(Duration::from_millis(250));
    cx.run_until_parked();
    let first = told(cx, &view);
    assert_eq!(door.asked(), ["deploy"]);
    assert!(!first.contains("other account") && first.contains("0 results"), "the look that was made by other rights is not shown, though the stamp is the one it was before:\n{first}");

    rested(cx);
    let second = told(cx, &view);
    assert_eq!(door.asked(), ["deploy", "deploy"], "it is made again with the rights as they are");
    assert!(second.contains("deploy the api to staging") && !second.contains("other account"), "{second}");
}

#[gpui_kit::test]
fn the_prefix_is_in_the_help_and_nothing_else_of_the_help_changed(cx: &mut TestAppContext) {
    let door = StandIn::new(Vec::new());
    let (_guard, handle, view) = open(cx, &door, "?");
    let names = drawn(cx, handle, "palette-");
    assert!(names.iter().any(|name| name == "palette-prefix-tasks"), "the help lists it: {names:?}");
    for kept in ["files", "history", "words", "text"] {
        assert!(names.iter().any(|name| name == &format!("palette-prefix-{kept}")), "{kept}: {names:?}");
    }
    assert!(told(cx, &view).contains(Narrow::Tasks.name()), "{}", told(cx, &view));
}

// ---- going to what was found ----------------------------------------------------------------------------------------------------

/// What the Thread of pane 1 says: the person's words, then the agent's.
const SAID: [(bool, &str); 3] = [(true, "Why does login fail?\n\nIt worked on Monday."), (false, "The token is old."), (false, "I renewed it.")];

/// The session of pane 1, as the Thread says it began (`begins_a_thread`).
const SESSION: &str = "agent-door-1";

/// Two Threads in one tab, the first of which has said `SAID`, with the keyboard in the second and a door that finds nothing yet.
fn two_threads(cx: &mut TestAppContext, home: &TestHome) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Arc<StandIn>) {
    let (guard, handle, workspace) = window_of(cx, home, &[(1, "claude"), (2, "claude")], false);
    begins_a_thread(&workspace, 1, "Claude Code", home, cx);
    begins_a_thread(&workspace, 2, "Claude Code", home, cx);
    let events: Vec<Heard> = SAID
        .iter()
        .map(|(by_person, text)| if *by_person { Heard::User { text: text.to_string(), queued: false, files: Vec::new() } } else { Heard::Said { text: text.to_string(), fresh: true } })
        .collect();
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    cx.run_until_parked();
    let door = StandIn::new(Vec::new());
    let given: Arc<dyn Tasks> = door.clone();
    run(cx, handle, &workspace, move |ws, window, cx| {
        ws.goto.set_test_tasks(Some(given));
        ws.focus_pane(2, window, cx);
    });
    (guard, handle, workspace, door)
}

/// The hit that the index of the words gives for `word` in the Thread of pane 1, as the one search of words goes to it.
fn message_that_says(word: &str) -> MessageHit {
    let record = Arc::new(Record {
        product: Product::Claude,
        id: SESSION.to_string(),
        cwd: std::env::temp_dir().to_string_lossy().into_owned(),
        title: "Fix the login bug".to_string(),
        at: 1_700_000_000,
        file: std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("/bin/sh")),
        len: 1,
        stamp: 1,
        messages: SAID.iter().map(|(by_person, text)| Spoken { who: if *by_person { Who::You } else { Who::Agent }, at: None, text: (*text).into() }).collect(),
    });
    Index::build(vec![record]).search(&Words::parse(word).unwrap(), 8).hits.into_iter().next().expect("the Thread says the word")
}

fn focused(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> PaneId {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// The item of pane `id` that is lit, with the words of it.
fn lit_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> Option<String> {
    cx.update(|cx| {
        let pane = &workspace.read(cx).panes[&id];
        let at = pane.chat.as_ref()?.read(cx).lit_item()?;
        match pane.terminal.read(cx).chat()?.items.get(at)? {
            Item::User { text, .. } | Item::Said(text) => Some(text.clone()),
            _ => None,
        }
    })
}

fn draft_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> String {
    cx.update(|cx| workspace.read(cx).panes[&id].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())
}

fn write_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        let chat = workspace.read(cx).panes[&id].chat.clone().expect("a Thread");
        chat.update(cx, |chat, cx| chat.typed_apart(words, window, cx));
    })
    .expect("the window is open");
}

/// What is selected in the field of pane `id`, as bytes of its words.
fn selection_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, id: PaneId) -> std::ops::Range<usize> {
    cx.update(|cx| {
        let chat = workspace.read(cx).panes[&id].chat.clone().expect("a Thread");
        chat.read(cx).composer.read(cx).selected_range()
    })
}

fn select_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, id: PaneId, range: std::ops::Range<usize>) {
    cx.update_window(handle, |_, _, cx| {
        let chat = workspace.read(cx).panes[&id].chat.clone().expect("a Thread");
        let composer = chat.read(cx).composer.clone();
        composer.update(cx, |field, cx| field.set_selected_range(range, cx));
    })
    .expect("the window is open");
}

fn heard_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<String>::new()));
    let ears = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Tell(words) = event {
                ears.borrow_mut().push(words.clone());
            }
        })
    });
    (heard, listening)
}

fn a_task_in_the_thread(sentence: &str) -> crate::task_find::hit::Hit {
    crate::task_find::hit::Hit { source: Source::Message(Box::new(message_that_says("token"))), ..hit("task-1", sentence, Part::Reply) }
}

/// Back after a task was picked in the one search: the search is in front again as it was left, as it is after a message that was picked in it. Escape puts it away, and the next Back is the place that the person came
/// from.
fn back_through_the_search(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    run(cx, handle, workspace, |ws, window, cx| ws.nav_go(false, window, cx));
    assert!(cx.update(|cx| workspace.read(cx).palette.is_some()), "the first Back brings the search in front");
    handle.update(cx, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("escape").expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
    run(cx, handle, workspace, |ws, window, cx| ws.nav_go(false, window, cx));
}

#[gpui_kit::test]
fn a_pick_goes_to_the_message_that_said_the_words_in_the_pane_that_holds_the_thread_and_back_returns_with_the_drafts_as_they_were(cx: &mut TestAppContext) {
    let home = TestHome::new("tasks-jump");
    let (_guard, handle, workspace, door) = two_threads(cx, &home);
    let task = a_task_in_the_thread("The token is old.");
    door.finds(found_in(vec![task.clone()]));
    door.opens_as(Ok(task.source.clone()));
    write_in(cx, handle, &workspace, 2, "half a sentence");
    write_in(cx, handle, &workspace, 1, "another draft");
    assert_eq!(focused(cx, &workspace), 2);

    // The one search is opened over the window with the words typed after the prefix, and Return goes to the row: the door judges the task again before anything opens.
    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("=token", window, cx));
    rested(cx);
    assert!(cx.update(|cx| workspace.read(cx).palette.is_some()));
    let names = drawn(cx, handle, "palette-");
    assert!(names.iter().any(|name| name == "palette-task-0"), "{names:?}");
    handle.update(cx, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();

    assert_eq!(door.opens(), ["task-1"], "the door was asked where it goes, at the pick");
    assert_eq!(focused(cx, &workspace), 1, "the Thread that did the task is in front");
    assert_eq!(lit_in(cx, &workspace, 1).as_deref(), Some("The token is old."), "at the message that said the words");
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs.len()), 1, "a pane that holds the Thread is brought to the front, and no second one is opened");
    assert!(cx.update(|cx| workspace.read(cx).nav_can(false)), "there is a way back");
    // Mended to the new fact: a task that is picked keeps its search for Back as a message does, so the first Back brings the search in front and the place before comes with the next one (it was the first).
    back_through_the_search(cx, handle, &workspace);
    assert_eq!(focused(cx, &workspace), 2, "Back is where the person was");
    assert_eq!((draft_of(cx, &workspace, 2), draft_of(cx, &workspace, 1)), ("half a sentence".to_string(), "another draft".to_string()), "what was written is as it was");
}

#[gpui_kit::test]
fn a_jump_to_a_task_and_the_way_back_leave_what_is_selected_in_the_fields_as_it_was(cx: &mut TestAppContext) {
    let home = TestHome::new("tasks-selection");
    let (_guard, handle, workspace, door) = two_threads(cx, &home);
    let task = a_task_in_the_thread("The token is old.");
    door.finds(found_in(vec![task.clone()]));
    door.opens_as(Ok(task.source.clone()));
    write_in(cx, handle, &workspace, 2, "half a sentence");
    write_in(cx, handle, &workspace, 1, "another draft");
    select_in(cx, handle, &workspace, 2, 5..6);
    select_in(cx, handle, &workspace, 1, 8..13);

    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("=token", window, cx));
    rested(cx);
    handle.update(cx, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(focused(cx, &workspace), 1);
    assert_eq!(selection_in(cx, &workspace, 1), 8..13, "the field of the Thread that was gone to keeps what was selected in it");

    // Mended to the new fact: the first Back brings the search that the row was picked in in front, and the place before comes with the next one (it was the first).
    back_through_the_search(cx, handle, &workspace);
    assert_eq!(focused(cx, &workspace), 2);
    assert_eq!((selection_in(cx, &workspace, 2), selection_in(cx, &workspace, 1)), (5..6, 8..13), "and so does the one that the person was in");
}

#[gpui_kit::test]
fn a_task_whose_thread_no_pane_holds_opens_a_tab_for_it_and_the_screen_of_the_agent_is_what_alt_asks_for(cx: &mut TestAppContext) {
    let home = TestHome::new("tasks-tab");
    let (_guard, handle, workspace, door) = two_threads(cx, &home);
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let elsewhere = "e0000007-bbbb-4ccc-8ddd-000000000007";
    door.opens_as(Ok(Source::Thread { product: Product::Claude, id: elsewhere.to_string(), cwd, title: "Release chores".to_string() }));
    let task = crate::task_find::hit::Hit { source: Source::Nowhere, ..hit("task-9", "ship the release", Part::Assignment) };
    let tabs = cx.update(|cx| workspace.read(cx).tabs.len());
    run(cx, handle, &workspace, move |ws, window, cx| ws.open_found_task(&task, true, false, window, cx));
    let (count, typed) = cx.update(|cx| {
        let ws = workspace.read(cx);
        let pane = ws.tabs[ws.active].focused;
        (ws.tabs.len(), ws.panes[&pane].terminal.read(cx).initial_command().unwrap_or_default().to_string())
    });
    assert_eq!(count, tabs + 1, "a tab was opened for the Thread");
    assert!(typed.contains(elsewhere), "the session is what is typed into the tab: {typed}");
}

#[gpui_kit::test]
fn a_task_that_only_its_record_said_goes_to_the_pane_that_holds_its_thread_and_opens_no_second_one(cx: &mut TestAppContext) {
    let home = TestHome::new("tasks-held");
    let (_guard, handle, workspace, door) = two_threads(cx, &home);
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    door.opens_as(Ok(Source::Thread { product: Product::Claude, id: SESSION.to_string(), cwd, title: "Fix the login bug".to_string() }));
    let task = crate::task_find::hit::Hit { source: Source::Nowhere, ..hit("task-3", "fix the login bug", Part::Assignment) };
    write_in(cx, handle, &workspace, 2, "half a sentence");
    write_in(cx, handle, &workspace, 1, "another draft");

    run(cx, handle, &workspace, move |ws, window, cx| ws.open_found_task(&task, false, false, window, cx));
    assert_eq!(focused(cx, &workspace), 1, "the pane that holds the Thread comes to the front");
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs.len()), 1, "a Thread that a pane holds is not opened a second time");
    assert_eq!(lit_in(cx, &workspace, 1), None, "no message is lit: it is the record of the task that said the words");
    assert!(cx.update(|cx| workspace.read(cx).nav_can(false)), "there is a way back");
    run(cx, handle, &workspace, |ws, window, cx| ws.nav_go(false, window, cx));
    assert_eq!(focused(cx, &workspace), 2, "Back is where the person was");
    assert_eq!((draft_of(cx, &workspace, 2), draft_of(cx, &workspace, 1)), ("half a sentence".to_string(), "another draft".to_string()), "what was written is as it was");
}

#[gpui_kit::test]
fn a_task_that_cannot_be_gone_to_opens_nothing_in_its_place_and_a_line_says_why_without_saying_the_task(cx: &mut TestAppContext) {
    let home = TestHome::new("tasks-gone");
    let (_guard, handle, workspace, door) = two_threads(cx, &home);
    let task = a_task_in_the_thread("The token is old.");
    let (heard, _listening) = heard_in(cx, &workspace);
    // What the door says of a pick: a reason, or a Thread that has nothing to go to. A line says each, in the words of `words::gone`.
    let table: [(Result<Source, Gone>, Gone); 6] = [
        (Err(Gone::Closed), Gone::Closed),
        (Err(Gone::Elsewhere("pi".to_string())), Gone::Elsewhere("pi".to_string())),
        (Err(Gone::NoThread), Gone::NoThread),
        (Ok(Source::Nowhere), Gone::NoThread),
        (Err(Gone::Unreadable("it is locked".to_string())), Gone::Unreadable("it is locked".to_string())),
        (Err(Gone::Closed), Gone::Closed),
    ];
    for (nth, (opened, why)) in table.into_iter().enumerate() {
        door.opens_as(opened);
        let task = task.clone();
        run(cx, handle, &workspace, move |ws, window, cx| ws.open_found_task(&task, false, false, window, cx));
        assert_eq!(heard.borrow().len(), nth + 1, "one line each time");
        assert_eq!(heard.borrow()[nth], crate::task_find::words::gone(&why));
        assert!(!heard.borrow()[nth].contains("token"), "nothing of what the task said is told: {:?}", heard.borrow()[nth]);
        // The Thread of pane 1 says the words that the task said: it is not opened in the place of one that cannot be.
        assert_eq!(focused(cx, &workspace), 2, "{why:?}");
        assert_eq!(lit_in(cx, &workspace, 1), None, "{why:?}");
        assert_eq!(cx.update(|cx| workspace.read(cx).tabs.len()), 1, "{why:?}");
        assert!(!cx.update(|cx| workspace.read(cx).nav_can(false)), "there is no way back from a place that was not gone to");
    }
    // Each reason is told on its own, and what names something names it.
    let lines = heard.borrow().clone();
    assert_eq!(lines.iter().collect::<std::collections::HashSet<_>>().len(), 4, "four reasons, four lines: {lines:?}");
    assert!(lines[1].contains("pi") && lines[4].contains("it is locked"), "{lines:?}");
    assert_eq!(door.opens().len(), 6, "each pick was judged again by the door");
}

#[gpui_kit::test]
fn a_window_that_was_given_no_door_says_there_is_none_and_opens_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("tasks-nodoor");
    let (_guard, handle, workspace, _door) = two_threads(cx, &home);
    run(cx, handle, &workspace, |ws, _, _| ws.goto.set_test_tasks(None));
    let (heard, _listening) = heard_in(cx, &workspace);
    let task = a_task_in_the_thread("The token is old.");
    run(cx, handle, &workspace, move |ws, window, cx| ws.open_found_task(&task, false, false, window, cx));
    assert_eq!(*heard.borrow(), [crate::task_find::words::no_door()]);
    assert_eq!(focused(cx, &workspace), 2);
}

// ---- the same over the way in that the window will be given, with files of a scratch place ----------------------------------------

/// The Thread of Noor's task: a Thread that no pane holds.
const NOOR: &str = "thr-noor";

/// What the one search of the window says now.
fn said_by_the_search(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx)).unwrap_or_default())
}

/// Two assistants of one Project, each with a task that a Thread did, and both Threads said "token": Mira's is the Thread of pane 1, Noor's is one that no pane holds. The window is given the
/// way in over the files of this world, and the index of the words has both Threads. What is said of the world is what the files say, as it is after a restart.
fn two_helpers(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, tag: &str) -> (World, AssistantId, Arc<Index>) {
    let mut world = World::new(tag);
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let noor = world.personal("Noor", &[&app]);
    world.add(Spec::new(&mira, &app).title("Fix the login bug").child(SESSION));
    world.add(Spec::new(&noor, &app).title("Check the cache").child(NOOR).made(2_000));
    let said: Vec<(Who, &str)> = SAID.iter().map(|(by_person, text)| (if *by_person { Who::You } else { Who::Agent }, *text)).collect();
    let threads = Arc::new(index(vec![
        thread(Product::Claude, SESSION, &said),
        thread(Product::Claude, NOOR, &[(Who::You, "Check the cache."), (Who::Agent, "The token cache is stale.")]),
    ]));
    let door: Arc<dyn Tasks> = Arc::new(world.library());
    let words = threads.clone();
    run(cx, handle, workspace, move |ws, _, _| {
        ws.goto.set_test_tasks(Some(door));
        ws.goto.set_test_words(words);
    });
    (world, mira, threads)
}

#[gpui_kit::test]
fn over_the_real_way_in_a_name_typed_after_the_words_narrows_them_to_the_tasks_of_that_assistant(cx: &mut TestAppContext) {
    let home = TestHome::new("tasks-real-filter");
    let (_guard, handle, workspace, _stand_in) = two_threads(cx, &home);
    let (_world, _mira, _threads) = two_helpers(cx, handle, &workspace, "window-filter");

    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("=token", window, cx));
    rested(cx);
    let both = said_by_the_search(cx, &workspace);
    assert!(both.contains("query \"=token\", 2 results"), "{both}");
    for (said, by) in [("The token is old.", "Mira"), ("The token cache is stale.", "Noor")] {
        let line = line_with(&both, said);
        assert!(line.contains(by) && line.contains("Claude Code") && line.contains("app"), "who gave it, to which agent and in which project:\n{both}");
    }
    assert_eq!(part_of(line_with(&both, "The token is old.")), part_of(line_with(&both, "The token cache is stale.")), "both were said by a Thread");

    let view = cx.update(|cx| workspace.read(cx).palette.clone()).expect("the search is open");
    typed(cx, handle, &view, " @Noor");
    rested(cx);
    let one = said_by_the_search(cx, &workspace);
    assert!(one.contains("query \"=token @Noor\", 1 result\n") && one.contains("The token cache is stale."), "{one}");
    assert!(!one.contains("The token is old.") && !one.contains("Mira"), "the other assistant's task is not among them:\n{one}");
}

#[gpui_kit::test]
fn over_the_real_way_in_a_pick_goes_to_the_message_in_the_pane_of_the_thread_and_back_returns_with_the_drafts(cx: &mut TestAppContext) {
    let home = TestHome::new("tasks-real-jump");
    let (_guard, handle, workspace, _stand_in) = two_threads(cx, &home);
    let (_world, _mira, _threads) = two_helpers(cx, handle, &workspace, "window-jump");
    write_in(cx, handle, &workspace, 2, "half a sentence");
    write_in(cx, handle, &workspace, 1, "another draft");

    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("=token @Mira", window, cx));
    rested(cx);
    let said = said_by_the_search(cx, &workspace);
    assert!(said.contains("query \"=token @Mira\", 1 result\n") && said.contains("The token is old."), "{said}");
    handle.update(cx, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();

    assert_eq!(focused(cx, &workspace), 1, "the Thread that did the task is in front");
    assert_eq!(lit_in(cx, &workspace, 1).as_deref(), Some("The token is old."), "at the message that said the words");
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs.len()), 1, "no second Thread was opened");
    // Mended to the new fact: the first Back brings the search that the row was picked in in front, and the place before comes with the next one (it was the first).
    back_through_the_search(cx, handle, &workspace);
    assert_eq!(focused(cx, &workspace), 2, "Back is where the person was");
    assert_eq!((draft_of(cx, &workspace, 2), draft_of(cx, &workspace, 1)), ("half a sentence".to_string(), "another draft".to_string()), "what was written is as it was");
}

#[gpui_kit::test]
fn over_the_real_way_in_an_assistant_that_is_put_away_leaves_the_list_and_a_row_that_was_kept_opens_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("tasks-real-revoked");
    let (_guard, handle, workspace, _stand_in) = two_threads(cx, &home);
    let (world, mira, threads) = two_helpers(cx, handle, &workspace, "window-revoked");
    // A row that a person had in front of them before the leave was taken back.
    let kept = world.library_find("token @Mira", Some(&threads)).hits.remove(0);

    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("=token", window, cx));
    rested(cx);
    let before = said_by_the_search(cx, &workspace);
    assert!(before.contains("query \"=token\", 2 results") && before.contains("The token is old.") && before.contains("The token cache is stale."), "{before}");

    let seen = world.assistant(&mira).revision;
    world.people().archive(&mira, seen).unwrap();
    let gone = until_it_is_gone(cx, |cx| said_by_the_search(cx, &workspace), "2 results");
    assert!(gone.contains("query \"=token\", 0 results"), "{gone}");
    assert!(!gone.contains("The token is old.") && !gone.contains("The token cache is stale.") && !gone.contains("Mira"), "no snippet stays on the screen:\n{gone}");

    rested(cx);
    let after = said_by_the_search(cx, &workspace);
    assert!(after.contains("query \"=token\", 1 result\n") && line_with(&after, "The token cache is stale.").contains("Noor"), "{after}");
    assert!(!after.contains("The token is old.") && !after.contains("Mira"), "what may not be looked at is not found again:\n{after}");

    let (heard, _listening) = heard_in(cx, &workspace);
    run(cx, handle, &workspace, move |ws, window, cx| ws.open_found_task(&kept, false, false, window, cx));
    assert_eq!(*heard.borrow(), [crate::task_find::words::gone(&Gone::Closed)]);
    assert_eq!(focused(cx, &workspace), 2, "nothing was opened in its place");
    assert_eq!(lit_in(cx, &workspace, 1), None);
}

/// Mira's preview of "Fix the token bug" that was changed before it was said yes to: the first was taken back, and the one that stands in its place is the task that the Thread of pane 1 did. The window
/// is given the way in over the files of this world, with that Thread in the index of the words.
fn preview_made_again(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, tag: &str) -> World {
    let mut world = World::new(tag);
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    world.add(Spec::new(&mira, &app).title("Fix the token bug").made(1_000));
    let second = world.add(Spec::new(&mira, &app).title("Fix the token bug").child(SESSION).made(1_100));
    world.edit(|rows| {
        rows[0]["phase"] = serde_json::json!("ended");
        rows[0]["outcome"] = serde_json::json!("withdrawn");
        rows[0]["replaced_by"] = serde_json::json!(second.as_str());
    });
    let messages: Vec<(Who, &str)> = SAID.iter().map(|(by_person, text)| (if *by_person { Who::You } else { Who::Agent }, *text)).collect();
    let words = Arc::new(index(vec![thread(Product::Claude, SESSION, &messages)]));
    let door: Arc<dyn Tasks> = Arc::new(world.library());
    run(cx, handle, workspace, move |ws, _, _| {
        ws.goto.set_test_tasks(Some(door));
        ws.goto.set_test_words(words);
    });
    world
}

#[gpui_kit::test]
fn over_the_real_way_in_a_preview_that_was_made_again_is_one_row_and_a_pick_goes_to_the_thread_that_did_the_task(cx: &mut TestAppContext) {
    let home = TestHome::new("tasks-real-replaced");
    let (_guard, handle, workspace, _stand_in) = two_threads(cx, &home);
    let _world = preview_made_again(cx, handle, &workspace, "window-replaced");

    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("=token", window, cx));
    rested(cx);
    let said = said_by_the_search(cx, &workspace);
    assert!(said.contains("query \"=token\", 1 result\n") && said.contains("The token is old."), "one row for the work, and it is the one that the Thread did:\n{said}");
    handle.update(cx, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(focused(cx, &workspace), 1, "the Thread of the task that stands is in front");
    assert_eq!(lit_in(cx, &workspace, 1).as_deref(), Some("The token is old."), "at the message that said the words");
    assert_eq!(cx.update(|cx| workspace.read(cx).tabs.len()), 1, "no second Thread was opened");
}

#[gpui_kit::test]
fn over_the_real_way_in_an_account_that_is_another_now_takes_the_rows_away_and_a_row_that_was_kept_opens_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("tasks-real-account");
    let (_guard, handle, workspace, _stand_in) = two_threads(cx, &home);
    let (world, _mira, threads) = two_helpers(cx, handle, &workspace, "window-account");
    let kept = world.library_find("token @Mira", Some(&threads)).hits.remove(0);

    run(cx, handle, &workspace, |ws, window, cx| ws.open_one("=token", window, cx));
    rested(cx);
    let before = said_by_the_search(cx, &workspace);
    assert!(before.contains("query \"=token\", 2 results") && before.contains("The token is old.") && before.contains("The token cache is stale."), "{before}");

    // The agent that did both tasks is signed in as another account now: what it did as the first is not shown to the second.
    world.ground.sign_in("claude", "private");
    let gone = until_it_is_gone(cx, |cx| said_by_the_search(cx, &workspace), "2 results");
    assert!(gone.contains("query \"=token\", 0 results"), "{gone}");
    assert!(!gone.contains("The token is old.") && !gone.contains("The token cache is stale.") && !gone.contains("Mira") && !gone.contains("Noor"), "no snippet stays on the screen:\n{gone}");

    rested(cx);
    let after = said_by_the_search(cx, &workspace);
    assert!(after.contains("query \"=token\", 0 results") && !after.contains("The token") && !after.contains("Mira") && !after.contains("Noor"), "nothing of the first account is found again:\n{after}");

    let (heard, _listening) = heard_in(cx, &workspace);
    run(cx, handle, &workspace, move |ws, window, cx| ws.open_found_task(&kept, false, false, window, cx));
    assert_eq!(*heard.borrow(), [crate::task_find::words::gone(&Gone::Closed)]);
    assert_eq!(focused(cx, &workspace), 2, "nothing was opened in its place");
    assert_eq!(lit_in(cx, &workspace, 1), None);
}
