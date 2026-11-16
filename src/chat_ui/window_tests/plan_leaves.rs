//! The doors out of a plan besides a new Thread of the same agent (b2078, N23): `Save to file…` and the arrow beside `Implement in a new Thread`. The row of buttons has the three
//! side by side (and the arrow, where the window gave the Thread a list of agents); the arrow lists the other agents and a choice asks the window for a new Thread of that agent with
//! the plan as its draft, and nothing is said to any agent; `Save to file…` opens a small card under the row with the name that the plan's title gives, and Save writes the plan into
//! the folder of the Thread, never over a file that is there. The rules of a name are `plan_door::leaves`' own tests; the window that opens the Thread is `workspace::plan_door_tests`.

use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use std::rc::Rc;

const PLAN: &str = "# Tidy the parser\n\n1. Read `src/parse.rs`\n2. Split `parse` in two\n";
const APPROVE: &str = "Yes, and manually approve edits";

/// A plan that was approved and whose turn is over, in a Thread whose folder is `folder` (a folder of this computer).
fn decided(folder: &std::path::Path) -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude Code".into(), cwd: folder.to_string_lossy().into_owned(), ready: true, session: Some("s-plan".into()) },
        Event::User { text: "plan it".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "plan-1".into(), title: "Approve Plan".into(), kind: "switch_mode".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "Approve Plan".into(),
            details: vec![Detail::Output(PLAN.into())],
            offers: vec![APPROVE.into(), "No, keep planning".into()],
            shape: chat::Shape { call: Some("plan-1".into()), ways: vec!["allow_once".into(), "reject_once".into()], plan: Some(PLAN.into()), ..Default::default() },
        },
        Event::Answered { id: 1, label: Some(APPROVE.into()), ok: true },
        Event::ToolEnded { id: "plan-1".into(), title: "Approve Plan".into(), ok: true, details: vec![Detail::Output(PLAN.into())], stopped: false },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

fn a_folder(name: &str) -> std::path::PathBuf {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let folder = base.join(format!("cursio-plan-leaves-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

/// The list that the window gives a Thread: Claude Code (the agent of this Thread, in use), Codex and omp.
fn some_agents() -> AgentList {
    let row = |id: &str, name: &str, in_use: bool| AgentRow { id: id.into(), name: name.into(), word: String::new(), command: String::new(), note: String::new(), lacks: String::new(), in_use, open: 0 };
    AgentList { rows: vec![row("claude-code", "Claude Code", true), row("codex", "Codex", false), row("omp", "omp", false)], current: "Claude Code".into(), ..AgentList::default() }
}

fn with_agents(cx: &mut TestAppContext, view: &Entity<ChatView>) {
    cx.update(|cx| view.update(cx, |view, _| view.set_agents_source(Rc::new(|_: &gpui_kit::App| Some(some_agents())))));
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, width)).unwrap()
}

/// What the Thread asked the window for: a Thread of a given agent with a draft, as a list of the pairs (the agent's id in the catalogue, the draft).
fn asked_with(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Rc<std::cell::RefCell<Vec<(String, String)>>> {
    let asked = Rc::new(std::cell::RefCell::new(Vec::<(String, String)>::new()));
    let listening = asked.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ImplementPlanWith { agent, draft } = event {
                listening.borrow_mut().push((agent.clone(), draft.clone()));
            }
        })
        .detach()
    });
    asked
}

fn card_text(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    cx.update(|cx| view.read(cx).leaves_field_text(cx))
}

#[gpui_kit::test]
fn the_row_under_a_decided_plan_has_save_to_file_between_copy_and_implement_and_an_arrow_after_it_where_agents_are_listed(cx: &mut TestAppContext) {
    let folder = a_folder("row");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, decided(&folder));
    with_agents(cx, &view);
    for width in [860.0, 520.0] {
        let boxes = drawn(cx, handle, width);
        let at = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn at {width}: {:?}", names_with(&boxes, "chat-plan-")));
        let (copy, save, implement, more) = (at("chat-plan-copy-ask-1"), at("chat-plan-save-ask-1"), at("chat-plan-implement-ask-1"), at("chat-plan-implement-more-ask-1"));
        assert!(copy.0 + copy.2 <= save.0 + 0.5 && save.0 + save.2 <= implement.0 + 0.5, "at {width}: Copy plan, Save to file…, Implement in a new Thread, side by side: {copy:?} {save:?} {implement:?}");
        assert!(implement.0 + implement.2 <= more.0 + 8.0, "at {width}: the arrow is beside Implement, after it: {implement:?} {more:?}");
        assert!((copy.1 - save.1).abs() < 1.0 && (save.1 - implement.1).abs() < 1.0, "at {width}: one row: {copy:?} {save:?} {implement:?}");
        assert!(more.0 + more.2 <= width + 0.5, "at {width}: inside the pane: {more:?}");
        let door = at("chat-plan-door-ask-1");
        assert!(door.3 <= PILL + 8.0, "at {width}: the row is no taller than its buttons: {} high", door.3);
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn a_thread_with_no_list_of_agents_has_no_arrow_and_a_plan_that_waits_for_its_answer_has_none_of_the_three(cx: &mut TestAppContext) {
    let folder = a_folder("none");
    // The first window is a block of its own: its lock is let go before the second window asks for one.
    {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, decided(&folder));
        let boxes = drawn(cx, handle, 860.0);
        assert!(boxes.contains_key("chat-plan-save-ask-1"), "Save to file… needs no list: {:?}", names_with(&boxes, "chat-plan-"));
        assert!(!boxes.contains_key("chat-plan-implement-more-ask-1"), "no list of agents, no arrow: {:?}", names_with(&boxes, "chat-plan-"));
    }
    let (_guard2, handle2, _t, _v) = chat_window(cx, true, vec![
        Event::User { text: "plan it".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "Approve Plan".into(),
            details: vec![Detail::Output(PLAN.into())],
            offers: vec![APPROVE.into(), "No, keep planning".into()],
            shape: chat::Shape { call: Some("plan-1".into()), ways: vec!["allow_once".into(), "reject_once".into()], plan: Some(PLAN.into()), ..Default::default() },
        },
    ]);
    let waiting = drawn(cx, handle2, 860.0);
    assert!(names_with(&waiting, "chat-plan-save-").is_empty() && names_with(&waiting, "chat-plan-implement-").is_empty(), "the card over the field is the place of the question: {:?}", names_with(&waiting, "chat-plan-"));
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn the_arrow_lists_the_agents_that_are_here_and_a_choice_asks_for_a_thread_of_that_agent_with_the_plan_and_says_nothing_to_any_agent(cx: &mut TestAppContext) {
    let folder = a_folder("with");
    let (_guard, handle, terminal, view) = chat_window(cx, true, decided(&folder));
    with_agents(cx, &view);
    let asked = asked_with(cx, &view);
    let rows = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    drawn(cx, handle, 860.0);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-implement-more-ask-1")).unwrap();
    cx.run_until_parked();
    let menu = drawn(cx, handle, 860.0);
    for name in ["chat-plan-with-ask-1", "chat-plan-with-claude-code", "chat-plan-with-codex", "chat-plan-with-omp", "chat-plan-with-foot-ask-1"] {
        assert!(menu.contains_key(name), "{name} is in the list: {:?}", names_with(&menu, "chat-plan-with-"));
    }
    forget_told();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-with-codex")).unwrap();
    cx.run_until_parked();
    let asked = asked.borrow();
    assert_eq!(asked.len(), 1, "the window is asked once: {asked:?}");
    assert_eq!(asked[0].0, "codex", "for the agent that was chosen, by its id in the catalogue");
    assert_eq!(asked[0].1, format!("Implement this plan:\n\n{}", PLAN.trim_end()), "with the plan under its lead, whole");
    assert!(said_so().is_empty(), "nothing is said to any agent: {:?}", said_so());
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len())), rows, "and nothing is added to this Thread");
    assert!(cx.update(|cx| view.read(cx).draft(cx)).is_empty(), "its field is as it was");
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn save_to_file_opens_a_card_under_the_row_with_the_title_of_the_plan_as_the_name_and_save_writes_the_plan_into_the_folder(cx: &mut TestAppContext) {
    let folder = a_folder("save");
    let (_guard, handle, terminal, view) = chat_window(cx, true, decided(&folder));
    let rows = cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len()));
    let before = drawn(cx, handle, 860.0);
    assert!(!before.contains_key("chat-plan-save-card-ask-1"), "no card before it is asked for");
    forget_told();
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-save-ask-1")).unwrap();
    let opened = drawn(cx, handle, 860.0);
    let (door, card) = (opened["chat-plan-door-ask-1"], *opened.get("chat-plan-save-card-ask-1").unwrap_or_else(|| panic!("the card is drawn: {:?}", names_with(&opened, "chat-plan-save"))));
    assert!(card.1 >= door.1 + door.3 - 0.5, "the card stands under the row of buttons: {door:?} then {card:?}");
    assert!(opened.contains_key("chat-plan-save-field-ask-1") && opened.contains_key("chat-plan-save-cancel-ask-1") && opened.contains_key("chat-plan-save-ok-ask-1"), "{:?}", names_with(&opened, "chat-plan-save"));
    assert_eq!(card_text(cx, &view).as_deref(), Some("plans/tidy-the-parser.md"), "the name is the plan's title, in the plans folder");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-save-ok-ask-1")).unwrap();
    cx.run_until_parked();
    let written = std::fs::read_to_string(folder.join("plans/tidy-the-parser.md")).expect("the file is written");
    assert_eq!(written, format!("{}\n", PLAN.trim_end()), "the plan as the agent wrote it, whole");
    let after = drawn(cx, handle, 860.0);
    assert!(!after.contains_key("chat-plan-save-card-ask-1"), "the card is put away: {:?}", names_with(&after, "chat-plan-save"));
    assert!(said_so().is_empty(), "nothing is said to the agent: {:?}", said_so());
    assert_eq!(cx.update(|cx| terminal.read(cx).chat().map_or(0, |log| log.items.len())), rows, "and nothing is added to the Thread");
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn a_name_that_is_taken_is_said_under_the_field_and_the_file_that_is_there_is_left_as_it_is(cx: &mut TestAppContext) {
    let folder = a_folder("taken");
    std::fs::create_dir_all(folder.join("plans")).unwrap();
    std::fs::write(folder.join("plans/tidy-the-parser.md"), "mine\n").unwrap();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, decided(&folder));
    drawn(cx, handle, 860.0);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-save-ask-1")).unwrap();
    drawn(cx, handle, 860.0);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-save-ok-ask-1")).unwrap();
    cx.run_until_parked();
    let boxes = drawn(cx, handle, 860.0);
    assert!(boxes.contains_key("chat-plan-save-card-ask-1"), "the card stays: {:?}", names_with(&boxes, "chat-plan-save"));
    assert!(boxes.contains_key("chat-plan-save-said-ask-1"), "and says why, under the field: {:?}", names_with(&boxes, "chat-plan-save"));
    assert_eq!(std::fs::read_to_string(folder.join("plans/tidy-the-parser.md")).unwrap(), "mine\n", "what a person had there is not written over");
    // A new name goes through, and the words are gone with the change.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_in_leaves_field("plans/second.md", window, cx))).unwrap();
    let changed = drawn(cx, handle, 860.0);
    assert!(!changed.contains_key("chat-plan-save-said-ask-1"), "the words are gone with the change of the name: {:?}", names_with(&changed, "chat-plan-save"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-save-ok-ask-1")).unwrap();
    cx.run_until_parked();
    assert!(folder.join("plans/second.md").exists(), "the second name is written");
    let _ = std::fs::remove_dir_all(&folder);
}

#[gpui_kit::test]
fn cancel_puts_the_card_away_and_writes_nothing_and_a_second_press_of_the_button_does_the_same(cx: &mut TestAppContext) {
    let folder = a_folder("cancel");
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, decided(&folder));
    drawn(cx, handle, 860.0);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-save-ask-1")).unwrap();
    assert!(drawn(cx, handle, 860.0).contains_key("chat-plan-save-card-ask-1"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-save-cancel-ask-1")).unwrap();
    assert!(!drawn(cx, handle, 860.0).contains_key("chat-plan-save-card-ask-1"), "Cancel puts it away");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-save-ask-1")).unwrap();
    assert!(drawn(cx, handle, 860.0).contains_key("chat-plan-save-card-ask-1"), "it opens again");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-save-ask-1")).unwrap();
    assert!(!drawn(cx, handle, 860.0).contains_key("chat-plan-save-card-ask-1"), "and the button puts it away too");
    assert!(!folder.join("plans").exists(), "nothing was written, not even the folder");
    let _ = std::fs::remove_dir_all(&folder);
}
