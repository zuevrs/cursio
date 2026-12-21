//! A session that sleeps until its agent needs the person is taken up by a Thread in one of two stacks (tabs that hold two panes each), and the agent's question brings it back while the two stacks are
//! shown side by side (`compare_panes.rs`). The person goes back to the Thread that asks (the Answer of the Board, and a press on the row of its session from another tab), a screen is lost, the comparison
//! ends and the person goes back again. What is looked at is that the question and the words in the field are those of the same Thread, that every Thread is in the stack it came from (and would be written
//! there for a window that is closed meanwhile), that no session is held by two panes, that no pane or tab was made or lost, and that the snoozes are as the questions left them: the session that asked is
//! back once, for its question, and the one that did not ask still sleeps. Stand-in panes in windows of GPUI's test platform: no agent is run and no program is started, and the screen going is what the
//! test platform says of it. A real screen, a real notification and a real agent are what a run of the app on a Mac exercises, and none of that is here. No test here pins a word, a size or a colour.

use super::*;
use crate::chat::{AskKind, Event, Input, Shape};
use crate::chat_ui::ChatView;
use crate::config::NodeState;
use crate::testkit::steps::settle as quiet;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::run as act;
use crate::workspace::popover_kit::window;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The number of the ask that two of the Threads put to the person: the same in both, as two agents that began alike would.
const ASK: u64 = 61;

/// The sessions of the four panes, one to a pane in the order of the panes, newest first as the list holds them.
fn the_sessions() -> Vec<sessions::Past> {
    vec![past("snz-stack-1", "Fix the loader", 30), past("snz-stack-2", "Write the changelog", 60), past("snz-stack-3", "Tune the build", 90), past("snz-stack-4", "Review the diff", 120)]
}

/// A window with two stacks (`solo` and `pair`, two panes each) and a tab of one pane (`docs`), the first stack in front, and the list of earlier sessions `list` for the folder of the test.
fn window_of_stacks(cx: &mut TestAppContext, list: Vec<sessions::Past>) -> Scene {
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.found.clear();
        for (name, panes) in [("solo", vec![1, 2]), ("pair", vec![3, 4]), ("docs", vec![5])] {
            tab_of(&mut ws, &panes, name, window, cx);
        }
        ws.active = 0;
        ws.files.following = ws.current_directory(cx);
        let root = PathBuf::from(ROOT);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.ask_for_the_sessions();
        ws.files.card.set_test_earlier(root, list);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
    })
    .expect("the window is open");
    quiet(cx, handle);
    (guard, handle, view)
}

// ---- where the panes and the tabs are ---------------------------------------------------------------------------------------------------------

/// The tabs in the order of the row, each with its name and its panes.
fn stack_rows(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<(Option<String>, Vec<PaneId>)> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| (tab.name.clone(), tab.root.leaves())).collect())
}

fn named_rows(list: &[(&str, &[PaneId])]) -> Vec<(Option<String>, Vec<PaneId>)> {
    list.iter().map(|(name, panes)| (Some(name.to_string()), panes.to_vec())).collect()
}

/// The numbers of the tabs, in the order of the row.
fn tab_numbers(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<u64> {
    cx.update(|cx| view.read(cx).tabs.iter().map(|tab| tab.id).collect())
}

/// Each pane of the window with the number of its terminal: a pane that was closed, started or made again is another line, so what stays the same is the same programs.
fn terminals(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<(PaneId, u64)> {
    cx.update(|cx| {
        let mut all: Vec<(PaneId, u64)> = view.read(cx).panes.iter().map(|(id, pane)| (*id, pane.terminal.entity_id().as_u64())).collect();
        all.sort_unstable();
        all
    })
}

/// The place in the row of the tab in front, and the pane that has the keyboard in it.
fn in_front_now(cx: &mut TestAppContext, view: &Entity<Workspace>) -> (usize, PaneId) {
    cx.update(|cx| {
        let ws = view.read(cx);
        (ws.active, ws.tabs[ws.active].focused)
    })
}

/// The place in the row of the tab that holds `pane`.
fn place_of_pane(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> usize {
    stack_rows(cx, view).iter().position(|(_, panes)| panes.contains(&pane)).unwrap_or_else(|| panic!("no tab holds the pane {pane}"))
}

fn comparing(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| view.read(cx).compare_on().is_some())
}

/// The session that the window would write for each of its panes, as a switch of layouts finds a Thread by it.
fn sessions_by_pane(cx: &mut TestAppContext, view: &Entity<Workspace>) -> std::collections::BTreeMap<PaneId, String> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let places: Vec<usize> = (0..ws.tabs.len()).collect();
        ws.layout_live(&places, cx).sessions
    })
}

/// Whether every pane that the window has is in one tab, tiled or floating, and in no more than one.
fn each_pane_in_one_tab(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| {
        let ws = view.read(cx);
        let mut seen: Vec<PaneId> = ws.tabs.iter().flat_map(|tab| ws.float.panes(tab)).collect();
        seen.sort_unstable();
        let mut open: Vec<PaneId> = ws.panes.keys().copied().collect();
        open.sort_unstable();
        seen == open
    })
}

fn leaves_saved(node: &NodeState) -> Vec<u32> {
    match node {
        NodeState::Leaf { pane, .. } => vec![*pane],
        NodeState::Split { first, second, .. } => leaves_saved(first).into_iter().chain(leaves_saved(second)).collect(),
    }
}

/// What the window would write for next time now, for the tabs `named`: each with the panes of its arrangement and the session that the agent of each of its panes holds.
fn saved_now(cx: &mut TestAppContext, view: &Entity<Workspace>, named: &[&str]) -> Vec<(Option<String>, Vec<u32>, Vec<(u32, Option<String>)>)> {
    let state = cx.update(|cx| view.read(cx).state(cx));
    state
        .tabs
        .iter()
        .filter(|tab| tab.name.as_deref().is_some_and(|name| named.contains(&name)))
        .map(|tab| (tab.name.clone(), leaves_saved(&tab.root), tab.agents.iter().map(|(pane, agent)| (*pane, agent.session.clone())).collect()))
        .collect()
}

// ---- the Threads and what their agents say ------------------------------------------------------------------------------------------------------

/// The pane shows a Thread in `session`, as a program that began the conversation tells it.
fn thread_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId, session: &str) {
    let events = [Event::Reset, Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(session.to_string()) }];
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    quiet(cx, handle);
    act(cx, handle, view, |ws, window, cx| {
        if ws.panes[&pane].chat.is_none() {
            let terminal = ws.panes[&pane].terminal.clone();
            let theme = ws.theme;
            let chat = cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), true, window, cx));
            ws.panes.get_mut(&pane).expect("the pane is open").chat = Some(chat);
        }
    });
}

/// The person has asked something in the Thread of `pane` and its agent is at work, as the server tells the window.
fn at_work(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId, session: &str) {
    let events = [Event::User { text: "choose".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }];
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            terminal.status = Some(PaneStatus {
                state: AgentState::Working,
                message: None,
                serial: 1,
                task: None,
                activity: None,
                agent: Some("Claude".to_string()),
                subagents: Vec::new(),
                session: Some(session.to_string()),
                doing: None,
            });
        });
    });
}

/// Words are typed in the field of the Thread in `pane` and not sent.
fn type_words(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId, words: &str) {
    let chat = cx.update(|cx| view.read(cx).panes[&pane].chat.clone()).expect("the pane shows a Thread");
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(words, window, cx))).expect("the window is open");
    quiet(cx, handle);
}

/// The words in the fields of the Threads of the panes 1 to 4, in that order.
fn fields(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<String> {
    (1..=4).map(|pane| cx.update(|cx| view.read(cx).panes[&pane].chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default())).collect()
}

/// The session that each of the panes 1 to 4 holds, as its Thread says it.
fn sessions_held(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<Option<String>> {
    (1..=4).map(|pane| cx.update(|cx| view.read(cx).panes[&pane].terminal.read(cx).session().map(str::to_string))).collect()
}

/// The Thread in `pane` asks a question with two rows (ask `ASK`) and its agent stops for the person, as the server tells the window.
fn asks(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    let events = [Event::Ask { id: ASK, what: AskKind::Question, title: "Which screenshot?".into(), details: Vec::new(), offers: vec!["Left".into(), "Right".into()], shape: Shape::default() }];
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
    });
    becomes(cx, handle, view, pane, AgentState::Working, AgentState::Waiting);
}

/// The agent of the pane says it is in `state`, after it was in `was`, as the server tells the window (`status_changed`).
fn becomes(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId, was: AgentState, state: AgentState) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            let terminal = ws.panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, _| {
                if let Some(status) = terminal.status.as_mut() {
                    status.state = state;
                }
            });
            ws.status_changed(pane, Some(was), window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The number of the ask that the Thread in `pane` waits on, if it waits on one.
fn waiting_on(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Option<u64> {
    cx.update(|cx| view.read(cx).panes[&pane].terminal.read(cx).chat().and_then(|log| log.asked()).map(|ask| ask.id))
}

/// The rows that a card of the rail would draw of the question that the Thread in `pane` waits on: the question is still one that a press can answer.
fn rows_offered(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) -> Option<Vec<String>> {
    cx.update(|cx| view.read(cx).rail_offers(pane, ASK, cx).map(|offers| offers.rows))
}

/// What the Threads said to their agents in answer to an ask since the test began: the conversation that said it, the ask and the row.
fn answers_said() -> Vec<(String, u64, Option<usize>)> {
    ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(thread, said)| match said {
            Input::Answer { ask, choice } => Some((thread.unwrap_or_default(), ask, choice)),
            _ => None,
        })
        .collect()
}

/// The program of the Thread in `pane` is over.
fn ends(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.exited = Some(0);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

// ---- what the person does -----------------------------------------------------------------------------------------------------------------------

/// The person goes to the Thread of `pane` that asks, as the Answer of a card of the Board does.
fn goes_to_answer(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) -> bool {
    act(cx, handle, view, |ws, window, cx| ws.reveal_to_answer(pane, window, cx))
}

/// The person is in the tab of `pane`, as a press on a tab puts them.
fn goes_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, pane: PaneId) {
    assert!(act(cx, handle, view, |ws, window, cx| ws.reveal(pane, window, cx)), "the pane {pane} is in a tab");
}

/// A press on the row of the session, where the lists, the one search and the Board offer it: the pane that holds the session is brought in front, and no second program is started on it.
fn presses_the_row(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, session: &sessions::Past) {
    let session = session.clone();
    act(cx, handle, view, |ws, window, cx| ws.resume_session(&session, true, window, cx));
}

/// The screen that the window was on is lost: the system tells it a thing at a time, and the window is drawn after each.
fn screen_is_lost(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.simulate_display_added(gpui_kit::DisplayId::new(2), None);
    quiet(cx, handle);
    cx.simulate_display_removed(gpui_kit::DisplayId::new(2));
    cx.simulate_window_scale_factor_change(handle, 1.0);
    quiet(cx, handle);
    cx.simulate_window_resize(handle, gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
    cx.simulate_display_added(gpui_kit::DisplayId::new(3), None);
    let own = cx.update_window(handle, |_, window, cx| window.display(cx).map(|display| display.id())).expect("the window is open").expect("the window is on a screen");
    cx.simulate_display_removed(own);
    quiet(cx, handle);
}

// ---- what must hold --------------------------------------------------------------------------------------------------------------------------

/// What holds at every step of the story: each Thread is the Thread it was (the same terminal, the same session) with its words and, where it asked, its question; no session is in two panes; and
/// each pane is in one tab.
fn whole(cx: &mut TestAppContext, view: &Entity<Workspace>, panes: &[(PaneId, u64)], held: &[Option<String>], words: &[String], asking: &[PaneId], stage: &str) {
    assert_eq!(terminals(cx, view), panes, "{stage}: the same panes with the same terminals: none was started, closed or made again");
    assert_eq!(sessions_held(cx, view), held, "{stage}: every Thread holds the session it held");
    let by_pane = sessions_by_pane(cx, view);
    let each_once: std::collections::BTreeMap<PaneId, String> = (1..).zip(held).filter_map(|(pane, session)| session.clone().map(|session| (pane, session))).collect();
    assert_eq!(by_pane, each_once, "{stage}: the window has each session once, in the pane that holds it");
    assert!(each_pane_in_one_tab(cx, view), "{stage}: each pane is in one tab and in no other");
    assert_eq!(fields(cx, view), words, "{stage}: the words in every field are where they were");
    for pane in 1..=4 {
        let asks = asking.contains(&pane);
        assert_eq!(waiting_on(cx, view, pane), asks.then_some(ASK), "{stage}: the Thread in pane {pane} {} a question", if asks { "still waits on" } else { "has no" });
        assert_eq!(rows_offered(cx, view, pane).is_some(), asks, "{stage}: and a press can answer it where it asks (pane {pane})");
    }
}

/// What the snoozes say once the questions of the sessions at `asked` came: those are back, each for its question and the first time (`woke`), and every other session still sleeps.
fn only_the_askers_are_back(list: &[sessions::Past], asked: &[usize], woke: &[Stand], stage: &str) {
    let mut next = 0;
    for (ix, session) in list.iter().enumerate() {
        let stands = stand(session);
        if asked.contains(&ix) {
            assert!(matches!(&stands, Stand::Woke(back) if back.why == Why::Asked), "{stage}: {} is back for its question: {stands:?}", session.title);
            assert_eq!(&stands, &woke[next], "{stage}: and it was marked once, the first time: it is as it was");
            next += 1;
        } else {
            assert!(matches!(stands, Stand::Asleep { until: None }), "{stage}: {} still sleeps until its agent needs the person: {stands:?}", session.title);
        }
    }
}

/// The agents of the panes 2 and 3 ask, and the agent of pane 1 ends a turn: the two that ask are back from their snoozes, and the two that did not still sleep.
fn the_questions_come(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, list: &[sessions::Past]) -> Vec<Stand> {
    becomes(cx, handle, view, 1, AgentState::Working, AgentState::Done);
    assert!(list.iter().all(asleep), "a turn that ends wakes nobody");
    asks(cx, handle, view, 2);
    asks(cx, handle, view, 3);
    let woke = vec![stand(&list[1]), stand(&list[2])];
    only_the_askers_are_back(list, &[1, 2], &woke, "after the questions");
    woke
}

/// The person goes back to the Thread of pane 3: from the tab of pane 2 by a press on the row of its session, and from there to answer it. The pane that holds the session is brought in front wherever it is, with no tab
/// and no pane made for it.
fn goes_back(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, list: &[sessions::Past], stage: &str) {
    let (tabs, panes) = (tab_numbers(cx, view), terminals(cx, view));
    goes_to(cx, handle, view, 2);
    assert_ne!(in_front_now(cx, view).1, 3, "{stage}: the person is in another tab");
    presses_the_row(cx, handle, view, &list[2]);
    let place = place_of_pane(cx, view, 3);
    assert_eq!(in_front_now(cx, view), (place, 3), "{stage}: a press on the row of the session brings the pane that holds it in front, with the keyboard in it");
    goes_to(cx, handle, view, 2);
    assert!(goes_to_answer(cx, handle, view, 3), "{stage}: the Answer finds the Thread");
    assert_eq!(in_front_now(cx, view), (place, 3), "{stage}: and brings the same pane in front");
    assert_eq!(tab_numbers(cx, view), tabs, "{stage}: no tab was made for the return");
    assert_eq!(terminals(cx, view), panes, "{stage}: no pane was made for the return");
}

/// The three moments at which the questions may come, in the story of `the_story`.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Arrives {
    /// While the two stacks are side by side.
    WhileCompared,
    /// While they are side by side and the screen that the window was on is lost.
    WhileTheScreenIsGone,
    /// Once the comparison has ended.
    AfterTheComparison,
}

/// Four sessions sleep until their agents need the person, and each is taken up by a Thread in a pane of one of two stacks, with words in its field. The first pane of each stack is compared with the other
/// (the two stacks stand side by side), the questions of panes 2 and 3 come at `when`, the person goes back to them, a screen is lost and the comparison ends.
fn the_story(cx: &mut TestAppContext, when: Arrives) {
    let _noon = at_noon();
    let list = the_sessions();
    let (_guard, handle, view) = window_of_stacks(cx, list.clone());
    let _fresh = Fresh::file();
    let _looking = Looking::now();
    // No server is there: a word that a Thread says counts as sent when the link is pretended up, so that the answer goes out as a press of the person's does.
    let _link = crate::terminal::pretend_link_up();
    ChatView::forget_told();
    look(cx, &view);

    for session in &list {
        put_to_sleep(cx, handle, &view, session, None);
    }
    assert!(list.iter().all(asleep), "all four sleep until they need the person");
    for (pane, session) in (1..).zip(&list) {
        thread_in(cx, handle, &view, pane, &session.id);
        at_work(cx, &view, pane, &session.id);
        type_words(cx, handle, &view, pane, &format!("words {pane}"));
    }
    assert!(list.iter().all(asleep), "taking a session up does not wake it");
    let home = named_rows(&[("solo", &[1, 2]), ("pair", &[3, 4]), ("docs", &[5])]);
    assert_eq!(stack_rows(cx, &view), home);
    let (numbers, panes) = (tab_numbers(cx, &view), terminals(cx, &view));
    let held: Vec<Option<String>> = list.iter().map(|session| Some(session.id.clone())).collect();
    let mut words: Vec<String> = (1..=4).map(|pane| format!("words {pane}")).collect();
    // What the agents say has to be later than the snoozes.
    wait(cx, Duration::from_secs(60));

    // The first pane of the stack in front is shown beside the first pane of the other stack.
    act(cx, handle, &view, |ws, window, cx| ws.begin_compare(1, 3, window, cx));
    assert!(comparing(cx, &view), "the two panes are side by side");
    assert!(stack_rows(cx, &view).iter().any(|(_, panes)| *panes == vec![1, 3]), "in a tab of their own: {:?}", stack_rows(cx, &view));
    whole(cx, &view, &panes, &held, &words, &[], "compared");

    let (mut asking, mut woke): (Vec<PaneId>, Vec<Stand>) = (Vec::new(), Vec::new());
    if when == Arrives::WhileCompared {
        woke = the_questions_come(cx, handle, &view, &list);
        asking = vec![2, 3];
        whole(cx, &view, &panes, &held, &words, &asking, "the questions came while compared");
        goes_back(cx, handle, &view, &list, "while compared");
        assert!(stack_rows(cx, &view)[place_of_pane(cx, &view, 3)].1.contains(&1), "the Thread that asks is in the tab that holds the comparison");
    }

    // The screen that the window was on is lost.
    screen_is_lost(cx, handle);
    assert!(comparing(cx, &view), "the comparison goes on");
    if when == Arrives::WhileTheScreenIsGone {
        woke = the_questions_come(cx, handle, &view, &list);
        asking = vec![2, 3];
        goes_back(cx, handle, &view, &list, "while the screen is gone");
    }
    whole(cx, &view, &panes, &held, &words, &asking, "the screen is gone");
    // The words go on being typed in the Thread that was compared, wherever it asks or not.
    type_words(cx, handle, &view, 3, " more");
    words[2] = "words 3 more".to_string();
    whole(cx, &view, &panes, &held, &words, &asking, "typed after the screen was lost");

    // A window that is closed now comes back with every Thread in the stack it came from, in the session it held.
    let both = |a: u32, b: u32| vec![(a, Some(format!("snz-stack-{a}"))), (b, Some(format!("snz-stack-{b}")))];
    let written = vec![(Some("solo".to_string()), vec![1, 2], both(1, 2)), (Some("pair".to_string()), vec![3, 4], both(3, 4))];
    assert_eq!(saved_now(cx, &view, &["solo", "pair"]), written, "what is written in the middle of the comparison has each Thread in its own stack, with its session");

    // The comparison ends: every pane is in the tab it came from.
    assert!(act(cx, handle, &view, |ws, window, cx| ws.end_compare(window, cx)), "a comparison was on");
    assert!(!comparing(cx, &view));
    assert_eq!(stack_rows(cx, &view), home, "each pane is in the stack it came from");
    assert_eq!(tab_numbers(cx, &view), numbers, "with the numbers the tabs had: none was made or lost");
    assert_eq!(in_front_now(cx, &view), (0, 1), "and the tab that was in front is in front again, with the keyboard in the pane that had it");
    if when == Arrives::AfterTheComparison {
        woke = the_questions_come(cx, handle, &view, &list);
        asking = vec![2, 3];
    }
    whole(cx, &view, &panes, &held, &words, &asking, "the comparison ended");
    only_the_askers_are_back(&list, &[1, 2], &woke, "the comparison ended");

    // The person goes back once more, to the stack the Thread is in, and answers: the answer is said once, by the Thread that was asked, and the words in its field are not touched by it.
    goes_back(cx, handle, &view, &list, "after the comparison");
    assert_eq!(in_front_now(cx, &view), (1, 3), "the Thread that asked is in its own stack");
    assert!(answers_said().is_empty(), "nothing was answered by the way");
    let rows = rows_offered(cx, &view, 3).expect("the question can be answered by a press");
    assert_eq!(rows.len(), 2, "with the two rows that the agent offered");
    let told = act(cx, handle, &view, |ws, _, cx| ws.answer_from_rail(3, ASK, 0, &rows[0], cx));
    assert_eq!(told.ok(), Some(0), "the press is the answer");
    assert_eq!(answers_said(), [("snz-stack-3".to_string(), ASK, Some(0))], "one answer, said by the Thread of the third session and not by the other that asked the same");
    assert_eq!(waiting_on(cx, &view, 2), Some(ASK), "the other Thread still waits on its own question");
    assert_eq!(fields(cx, &view), words, "the words in the fields are where they were");
    only_the_askers_are_back(&list, &[1, 2], &woke, "after the answer");

    // The programs are over: the two sessions that came back are in the list once each, and the two that still sleep are not.
    for pane in 1..=4 {
        ends(cx, &view, pane);
    }
    look(cx, &view);
    let mut shown = listed(cx, &view);
    shown.sort();
    assert_eq!(shown, ["Tune the build", "Write the changelog"], "the sessions that asked are listed once each and the others sleep on");
    assert!(line_of(&described(cx, &view), "Tune the build").contains("woke "), "and the list says that the row came back");
}

#[gpui_kit::test]
fn a_snoozed_session_that_asks_while_two_stacks_are_compared_keeps_its_pane_words_and_question_through_a_lost_screen_and_the_end_of_the_comparison(cx: &mut TestAppContext) {
    the_story(cx, Arrives::WhileCompared);
}

#[gpui_kit::test]
fn a_snoozed_session_that_asks_while_the_screen_is_gone_and_two_stacks_are_compared_is_back_once_and_goes_home_with_its_stack(cx: &mut TestAppContext) {
    the_story(cx, Arrives::WhileTheScreenIsGone);
}

#[gpui_kit::test]
fn a_snoozed_session_that_asks_after_a_comparison_of_two_stacks_and_a_lost_screen_is_back_once_in_the_stack_that_it_is_in(cx: &mut TestAppContext) {
    the_story(cx, Arrives::AfterTheComparison);
}

// The same story with the window closed in the middle of the comparison and opened again over what it wrote: the new window is opened under the window lock that the first one holds.
#[path = "session_sleep_restart_tests.rs"]
mod restart;
