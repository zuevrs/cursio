//! Send through the composer, then let the stand-in tell the window the actual turn, including its end.
use super::*;
use crate::assistant_memory::record::State;
use crate::assistant_memory::source::{Way, way};
use crate::chat::How;

const QUESTION: &str = "Which rule should we remember for this folder?";
const ANSWER: &str = "Use short labels for every garden path.";

fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, helper: &Helper) {
    let (id, pane) = (helper.id.clone(), helper.pane);
    with(cx, handle, ws, move |ws, window, cx| {
        ws.open_assistant_notes(id, View::Decisions, window, cx);
        let press = ws.assistants.notes.turns[&pane].request.choice().unwrap();
        ws.choose_answer(pane, &press, true, cx);
        ws.choose_answer(pane, &press, true, cx);
        ws.leave_assistant_notes(window, cx);
    });
    cx.run_until_parked();
}

fn answer(cx: &mut TestAppContext, ws: &Entity<Workspace>, helper: &Helper, events: Vec<Event>) {
    let terminal = cx.update(|cx| ws.read(cx).panes[&helper.pane].terminal.clone());
    let frames = events.iter().map(|event| serde_json::to_string(event).unwrap()).collect();
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears_batch(frames, cx)));
    cx.run_until_parked();
}

fn asked(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn done(how: How) -> Event {
    Event::Done { how, words: String::new(), secs: 1 }
}

#[gpui_kit::test]
fn the_live_title_follows_its_binding_from_the_overview_into_history(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory: _ } = stage(cx, "named-thread", &[(TAB, "one")]);
    let ada = begun(cx, handle, &ws, &store, "Ada");
    let bo = begun(cx, handle, &ws, &store, "Bo");
    names_the_conversation(cx, &ws, &ada, "conv-ada-title");
    names_the_conversation(cx, &ws, &bo, "conv-bo-title");
    let title = "Garden paths and labels";
    answer(cx, &ws, &ada, vec![Event::Titled { title: Some(title.into()) }]);
    changed(cx, &ws);
    let mut page = |pane| ws.read_with(cx, |ws, cx| ws.space_of(pane, true, cx)).and_then(|given| given.space).unwrap();
    let space = page(ada.pane);
    let here = space.chats.iter().find(|chat| chat.here).unwrap();
    assert_eq!(here.title, title);
    let target = crate::assistant_space::Go::Conversation(here.binding.clone());
    assert!(space.events.iter().any(|item| item.go == target && item.what == title));
    let other = page(bo.pane);
    assert!(!other.chats.iter().any(|chat| chat.title == title));
    assert!(!other.events.iter().any(|item| item.what == title));
}

#[gpui_kit::test]
fn an_answer_under_the_home_folder_rechecks_the_project_before_proposing(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "suggest-home", &[(TAB, "one")]);
    let mut ada = begun(cx, handle, &ws, &store, "Ada");
    let root = std::path::PathBuf::from(&ada.root);
    let _home = crate::testkit::procinfo::pin_home_in_test(root.parent().unwrap().to_path_buf());
    ada.root = format!("~/{}", root.file_name().unwrap().to_str().unwrap());
    names_the_conversation(cx, &ws, &ada, "conv-ada");
    changed(cx, &ws);
    let reply = "Группировать примеры по дате.";
    let asked_once = says(cx, handle, &ws, &ada, "Как группировать примеры?");
    answer(cx, &ws, &ada, vec![
        asked(&asked_once[0]),
        Event::Note { text: "Model metadata unavailable".into(), bad: false },
        Event::Thought { text: "Checking the rule".into() },
        said(reply),
        done(How::Fine),
    ]);
    assert!(memory.read().all().is_empty());
    choose(cx, handle, &ws, &ada);
    let book = memory.read();
    assert_eq!(book.all().len(), 1);
    let one = &book.all()[0];
    assert_eq!((&one.owner, &one.project, one.state), (&ada.id, &ada.project, State::Accepted));
    assert_eq!(one.text, "Группировать примеры по дате.");
    assert!(matches!(way(&store.read(), one, ""), Way::Open { session, message: Some(1), .. } if session == "conv-ada"));

    let next = says(cx, handle, &ws, &ada, QUESTION);
    let _moved = crate::testkit::procinfo::pin_home_in_test(project_folder("suggest-elsewhere"));
    answer(cx, &ws, &ada, vec![asked(&next[0]), said(ANSWER), done(How::Fine)]);
    assert_eq!(memory.read().all(), book.all(), "the same shortened name outside the grant is refused");
}

#[gpui_kit::test]
fn an_answer_waits_for_a_press_and_keeps_its_source_once(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "suggest", &[(TAB, "one")]);
    let vera = begun(cx, handle, &ws, &store, "Vera");
    let bo = begun(cx, handle, &ws, &store, "Bo");
    names_the_conversation(cx, &ws, &vera, "conv-vera");
    names_the_conversation(cx, &ws, &bo, "conv-bo");
    changed(cx, &ws);
    let first = says(cx, handle, &ws, &vera, QUESTION);
    assert_eq!(first.len(), 1);
    assert_eq!(crate::acp::after_the_note(&first[0]), Some(QUESTION));
    assert!(ws.read_with(cx, |ws, _| ws.assistants.notes.turns.contains_key(&vera.pane)), "a live prompt started a watch");
    // Codex can send a model notice between the user row and the proposal.
    answer(cx, &ws, &vera, vec![asked(&first[0]), Event::Note { text: "Model metadata unavailable".into(), bad: false }, said(ANSWER)]);
    assert!(memory.read().all().is_empty(), "a partial reply is not a decision");
    in_front(cx, handle, &ws, &bo);
    assert!(ws.read_with(cx, |ws, _| ws.assistants.notes.turns.contains_key(&vera.pane)), "a tab switch keeps the watch on Vera");
    answer(cx, &ws, &vera, vec![done(How::Fine)]);
    assert!(memory.read().all().is_empty());
    choose(cx, handle, &ws, &vera);
    let book = memory.read();
    assert_eq!(book.all().len(), 1);
    let one = &book.all()[0];
    assert_eq!((&one.owner, &one.project, one.state), (&vera.id, &vera.project, State::Accepted));
    assert_eq!(one.text, "Use short labels for every garden path.");
    assert!(matches!(way(&store.read(), one, ""), Way::Open { session, message: Some(1), .. } if session == "conv-vera"));
    assert_eq!(words_for(&store, &memory, &vera, "another").items.len(), 1);
    assert!(words_for(&store, &memory, &bo, "another").items.is_empty());

    assert_eq!(says(cx, handle, &ws, &vera, QUESTION).len(), 1);
    answer(cx, &ws, &vera, vec![asked(QUESTION), said(ANSWER), done(How::Fine)]);
    assert_eq!(memory.read().all(), book.all(), "the original source survives the same proposal");
    memory.change(|book, _| book.remove(&one.id, one.revision)).unwrap();
    answer(cx, &ws, &vera, vec![Event::Reset, asked(QUESTION), said(ANSWER), done(How::Fine)]);
    assert!(memory.read().all().is_empty(), "a replay cannot recreate a dismissed decision");
}

#[gpui_kit::test]
fn a_failed_turn_a_different_session_and_revoked_access_cannot_propose(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "suggest-denied", &[(TAB, "one")]);
    let vera = begun(cx, handle, &ws, &store, "Vera");
    names_the_conversation(cx, &ws, &vera, "conv-vera");
    changed(cx, &ws);
    let first = says(cx, handle, &ws, &vera, QUESTION);
    answer(cx, &ws, &vera, vec![asked(&first[0]), said(ANSWER), done(How::Failed)]);
    assert!(memory.read().all().is_empty());
    assert!(ws.read_with(cx, |ws, _| ws.assistants.notes.turns.is_empty()));
    assert_eq!(says(cx, handle, &ws, &vera, QUESTION).len(), 1);
    answer(cx, &ws, &vera, vec![asked(QUESTION), said(ANSWER)]);
    let seen = store.read().get(&vera.id).unwrap().revision;
    store.revoke_project(&vera.id, seen, &vera.project).unwrap();
    answer(cx, &ws, &vera, vec![done(How::Fine)]);
    assert!(memory.read().all().is_empty());
    assert!(ws.read_with(cx, |ws, _| ws.assistants.notes.turns.is_empty()));

    let bo = begun(cx, handle, &ws, &store, "Bo");
    names_the_conversation(cx, &ws, &bo, "conv-bo");
    changed(cx, &ws);
    let next = says(cx, handle, &ws, &bo, QUESTION);
    let switched = Event::Hello { who: "Claude Code".into(), cwd: bo.root.clone(), ready: true, session: Some("different".into()) };
    answer(cx, &ws, &bo, vec![switched, asked(&next[0]), said(ANSWER), done(How::Fine)]);
    assert!(memory.read().all().is_empty());
    assert!(ws.read_with(cx, |ws, _| ws.assistants.notes.turns.is_empty()));
}

#[gpui_kit::test]
fn a_delayed_end_cannot_claim_an_earlier_suggestion_from_a_batch(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "suggest-batch", &[(TAB, "one")]);
    let vera = begun(cx, handle, &ws, &store, "Vera");
    names_the_conversation(cx, &ws, &vera, "conv-batch");
    changed(cx, &ws);
    let first = says(cx, handle, &ws, &vera, QUESTION);
    answer(cx, &ws, &vera, vec![asked(&first[0]), said(ANSWER), done(How::Fine), asked(QUESTION), said(ANSWER), done(How::Fine)]);
    assert!(memory.read().all().is_empty());
    assert!(words_for(&store, &memory, &vera, "later").items.is_empty());
}
