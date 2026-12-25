//! Confirming a pair sends once per conversation through stand-in links. Replies stay in their own Threads.

use super::*;
use crate::assistant_memory::scope::Anchor;
use crate::assistant_memory::store::Memory;
use crate::chat::{How, Input, Item};
use crate::chat_ui::ChatView;

/// What is kept for Mira and what is kept for Kit: each is told with the first message of the conversation of that assistant, and of no other.
const MIRA_RULE: &str = "Keep the answers under ten lines";
const KIT_RULE: &str = "Answer in French";

/// The stand-in for the agent behind one Thread. It lives in memory and knows the Thread of `pane` and no other: what it hears is what that Thread told it, and each message is answered once, in the words of
/// its own `voice`.
struct Adapter {
    pane: PaneId,
    voice: &'static str,
    heard: Vec<String>,
}

impl Adapter {
    fn new(pane: PaneId, voice: &'static str) -> Adapter {
        Adapter { pane, voice, heard: Vec::new() }
    }

    /// The agent was told `told` and does what an agent does: the person's words come back as a row, the turn begins, the answer comes and the turn ends.
    fn answers(&mut self, cx: &mut TestAppContext, ws: &Entity<Workspace>, told: &str) {
        self.heard.push(told.to_string());
        let words = told.trim().rsplit("\n\n").next().unwrap_or_default().to_string();
        let (voice, number) = (self.voice, self.heard.len());
        let answer = format!("{voice} answers {words:?}, message number {number}");
        let said = [
            Event::User { text: words, queued: false, files: Vec::new() },
            Event::Started,
            Event::Working { doing: None, secs: 0 },
            Event::Said { text: answer, fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ];
        let terminal = cx.update(|cx| ws.read(cx).panes[&self.pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&said, cx)));
        cx.run_until_parked();
    }
}

/// What the conversation of a Thread holds: the words of the person's messages, what the agent said, and how many notes the window made in it.
#[derive(Debug)]
struct Rows {
    person: Vec<String>,
    agent: Vec<String>,
    notes: usize,
}

fn rows_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> Rows {
    let items = cx.update(|cx| ws.read(cx).panes[&pane].terminal.read(cx).chat().map(|log| log.items.clone())).expect("the Thread holds a conversation");
    let mut rows = Rows { person: Vec::new(), agent: Vec::new(), notes: 0 };
    for item in items {
        match item {
            Item::User { text, .. } => rows.person.push(text),
            Item::Said(text) => rows.agent.push(text),
            Item::Note { .. } => rows.notes += 1,
            _ => {}
        }
    }
    rows
}

/// What the Threads asked their links to carry since the test began: the conversation that said it and the words, in order. A press that the link refuses is in it too (see `Pressed`).
fn said_all() -> Vec<(Option<String>, String)> {
    ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(session, said)| match said {
            Input::Say { text, .. } => Some((session, text)),
            _ => None,
        })
        .collect()
}

/// Whether any Thread answered a question of its agent. No agent here asks one, and nothing may answer for a person.
fn answered_a_question() -> bool {
    ChatView::said_by_threads().iter().any(|(_, said)| matches!(said, Input::Answer { .. } | Input::Pick { .. } | Input::Reply { .. }))
}

/// What one press on Send in a Thread came to.
struct Pressed {
    /// What the Thread asked its link to carry in that press: the conversation that said it, and the words as its agent is given them. The link took it where `went`.
    told: Vec<(Option<String>, String)>,
    /// The field gave the message up, which is what a message that was taken does; one that the link refused stays in it.
    went: bool,
}

/// The person brings the Thread of `pane` to the front and presses Send in it, as Return does.
fn press_send(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId) -> Pressed {
    let at = ws.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.root.leaves().contains(&pane))).expect("the Thread has its tab");
    with(cx, handle, ws, |ws, window, cx| ws.select_tab_at(at, window, cx));
    steps::settle(cx, handle);
    let chat = ws.read_with(cx, |ws, _| ws.panes[&pane].chat.clone()).expect("the pane has a Thread");
    let before = said_all().len();
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.send_written(window, cx))).expect("the window is open");
    cx.run_until_parked();
    steps::settle(cx, handle);
    let told = said_all().split_off(before);
    let went = draft_of(cx, ws, pane).trim().is_empty();
    Pressed { told, went }
}

/// The conversations that an assistant is tied to, as the file of the assistants keeps them.
fn ties_of(store: &Store, id: &AssistantId) -> Vec<Option<String>> {
    store.read().get(id).map(|one| one.bindings.iter().map(|binding| binding.conversation.clone()).collect::<Vec<_>>()).unwrap_or_default()
}

/// The decisions of this test are kept in a file of its own that the window is told to use, with the rule of each of the two assistants said yes to for it in its Project.
fn rules_kept(cx: &mut TestAppContext, ws: &Entity<Workspace>, store: &Store, tag: &str, each: [(&AssistantId, &str); 2]) {
    let dir = crate::testkit::scratch::fresh(&format!("pair-send-memory-{tag}"));
    let memory = Memory::at(crate::assistant_memory::file::place_in(&dir)).with_clock(|| 1_000);
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.memory = memory.clone()));
    for (id, words) in each {
        let one = store.read().get(id).cloned().expect("kept");
        let at = Anchor::check(&store.read(), id, &one.allowed[0].project).expect("the assistant is allowed in its folder");
        memory.change(|book, moment| book.save(&at, words, None, moment)).expect("kept");
    }
}

fn delivery_for(session: &str) -> Vec<(Option<String>, String)> {
    said_all().into_iter().filter(|(id, _)| id.as_deref() == Some(session)).collect()
}

#[gpui_kit::test]
fn one_confirmation_sends_once_per_assistant_without_forwarding_replies(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let _link = crate::terminal::pretend_link_up();
    let (opened, store, mira, kit) = world(cx, "send-both");
    let (_guard, handle, ws, _clock) = opened;
    rules_kept(cx, &ws, &store, "send-both", [(&mira, MIRA_RULE), (&kit, KIT_RULE)]);
    let ties = (ties_of(&store, &mira), ties_of(&store, &kit));
    ChatView::forget_told();
    let (mut one, mut two) = (Adapter::new(MIRA, "Mira"), Adapter::new(KIT, "Kit"));

    show_both(cx, handle, &ws, &mira, &kit);
    assert!(said_all().is_empty());
    crate::workspace::popover_kit::click(cx, handle, "handover-", "handover-confirm");
    steps::settle(cx, handle);
    assert_eq!(said_all().len(), 2);
    assert_has(cx, &ws, MIRA, "Kit", 0);
    assert_has(cx, &ws, KIT, "Mira", 0);
    let first = delivery_for("conv-claude");
    assert_eq!(first.len(), 1, "one message went: {:?}", first);
    let (session, told) = &first[0];
    assert_eq!(session.as_deref(), Some("conv-claude"), "to the conversation of Mira's Thread and to no other");
    assert_eq!(told.matches(WORDS).count(), 1, "with the words once: {told:?}");
    assert!(told.contains(MIRA_RULE), "and the rule that is kept for Mira: {told:?}");
    assert!(!told.contains("Kit") && !told.contains(KIT_RULE), "and nothing of Kit's: {told:?}");
    one.answers(cx, &ws, told);

    let (a, b) = (rows_of(cx, &ws, MIRA), rows_of(cx, &ws, KIT));
    assert_eq!(a.person, [WORDS]);
    assert_eq!(a.agent.len(), 1);
    // The test adapter emits the user row only when it receives the dispatch below.
    assert!(b.person.is_empty());
    assert!(b.agent.is_empty());
    assert_eq!(said_all().len(), 2, "an answer cannot dispatch another request");
    assert!(two.heard.is_empty(), "Kit's agent heard nothing");

    // A second press in Mira's Thread, or a key that is held down, finds the field empty and sends nothing.
    let again = press_send(cx, handle, &ws, MIRA);
    assert!(again.told.is_empty(), "a second Send in Mira's Thread sent nothing: {:?}", again.told);

    let second = delivery_for("conv-codex");
    assert_eq!(second.len(), 1, "one message went: {:?}", second);
    let (session, told) = &second[0];
    assert_eq!(session.as_deref(), Some("conv-codex"), "to the conversation of Kit's Thread and to no other");
    assert_eq!(told.matches(WORDS).count(), 1, "with the words once: {told:?}");
    assert!(told.contains(KIT_RULE), "and the rule that is kept for Kit: {told:?}");
    assert!(!told.contains("Mira") && !told.contains(MIRA_RULE), "and nothing of Mira's: {told:?}");
    two.answers(cx, &ws, told);

    // Each Thread holds its own answer and the other's is nowhere in it; each agent heard one message; nothing was said by itself, and no tie was moved.
    let (a, b) = (rows_of(cx, &ws, MIRA), rows_of(cx, &ws, KIT));
    assert_eq!(b.person, [WORDS], "Kit's Thread shows the message once, as the person's own");
    assert!(b.agent.len() == 1 && b.agent[0].starts_with("Kit"), "and one answer, which is Kit's: {:?}", b.agent);
    assert!(a.agent.len() == 1 && a.agent[0].starts_with("Mira"), "Mira's answer was not repeated or added to: {:?}", a.agent);
    assert_ne!(a.agent, b.agent, "the two answers are distinct");
    assert!(!a.agent[0].contains("Kit") && !b.agent[0].contains("Mira"), "and neither says anything of the other: {:?} {:?}", a.agent, b.agent);
    assert_eq!((one.heard.len(), two.heard.len()), (1, 1), "each agent heard one message");
    assert_eq!(said_all().len(), 2, "two messages in all, one for each Thread: {:?}", said_all());
    assert!(!answered_a_question(), "nothing answered a question for the person");
    assert!(draft_of(cx, &ws, MIRA).trim().is_empty() && draft_of(cx, &ws, KIT).trim().is_empty(), "both fields are empty: the messages were sent, and by the person");
    assert_eq!((ties_of(&store, &mira), ties_of(&store, &kit)), ties, "no conversation was tied to the other assistant, and none was let go of");
}

/// The two adapters replay their own histories on request. The new window knows only the assistants file,
/// so the choice of which history to load must come from the conversation that Cursio asks to resume.
#[gpui_kit::test]
fn two_mentions_reopen_with_one_reply_each_in_reverse_order_without_another_send(cx: &mut TestAppContext) {
    use crate::workspace::{popover_kit::click, tab_list_rows_tests::open, thread_attach_kit_tests::word_after};

    let _no_path = NoProgramsOnPath::new();
    let _link = crate::terminal::pretend_link_up();
    let mut histories = std::collections::BTreeMap::new();
    let (store, mira, kit) = {
        let (opened, store, mira, kit) = world(cx, "send-restart");
        let (_guard, handle, ws, _clock) = opened;
        rules_kept(cx, &ws, &store, "send-restart", [(&mira, MIRA_RULE), (&kit, KIT_RULE)]);
        ChatView::forget_told();
        write_in_source(cx, handle, &ws, &format!("@Mira {WORDS} @Kit"));
        steps::settle(cx, handle);
        let chat = ws.read_with(cx, |ws, _| ws.panes[&SOURCE].chat.clone().unwrap());
        let (rows, _) = cx.update(|cx| chat.read(cx).offers()).expect("the list at @Kit");
        let at = rows.iter().position(|name| name == "Kit").expect("Kit is offered");
        click(cx, handle, "offer-", &format!("offer-{at}"));
        assert!(card_is_open(cx, &ws));
        with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
        steps::settle(cx, handle);
        assert_eq!(said_all().len(), 2);
        assert_eq!(draft_of(cx, &ws, SOURCE).trim(), WORDS);
        for (pane, voice, own, other) in [(MIRA, "Mira", MIRA_RULE, KIT_RULE), (KIT, "Kit", KIT_RULE, MIRA_RULE)] {
            let press = delivery_for(if pane == MIRA { "conv-claude" } else { "conv-codex" });
            let [(Some(session), message)] = press.as_slice() else { panic!("one delivery per specialist") };
            assert!(message.contains(own) && !message.contains(other), "{voice} must receive only its rule: {message:?}");
            assert!(!message.contains("@Mira") && !message.contains("@Kit"));
            let mut adapter = Adapter::new(pane, voice);
            adapter.answers(cx, &ws, message);
            let rows = rows_of(cx, &ws, pane);
            assert_eq!(rows.person, [WORDS]);
            assert_eq!(rows.agent.len(), 1);
            assert!(histories.insert(session.clone(), rows).is_none());
        }
        assert_eq!(said_all().len(), 2);
        assert!(rows_of(cx, &ws, SOURCE).agent.is_empty());
        (store, mira, kit)
    };

    // The test server is closed. No process starts when the new workspace requests its two panes.
    let (_guard, handle, ws, _clock) = open(cx, &[(SOURCE, "home")], false);
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.store = store.clone()));
    found_agents(cx, &ws, &["claude", "codex"]);
    changed(cx, &ws);
    ChatView::forget_told();
    let mut restored = Vec::new();
    for (id, who, voice) in [(&kit, "Codex", "Kit"), (&mira, "Claude Code", "Mira")] {
        let pane = with(cx, handle, &ws, |ws, window, cx| {
            assert!(matches!(ws.talk_to_assistant(id.as_str(), window, cx), crate::open_door::Said::Opened));
            ws.front_pane_for_test().unwrap()
        });
        let terminal = ws.read_with(cx, |ws, _| ws.panes[&pane].terminal.clone());
        let (session, cwd) = cx.update(|cx| {
            let terminal = terminal.read(cx);
            let session = word_after(terminal.initial_command().unwrap(), "--resume").expect("resume a saved conversation");
            (session.to_string(), terminal.asked_in.clone().unwrap().to_string_lossy().into_owned())
        });
        let history = histories.remove(&session).expect("a different saved session for each request");
        assert!(history.agent[0].starts_with(voice));
        let replay = [
            Event::Reset,
            Event::Hello { who: who.into(), cwd: cwd.clone(), ready: false, session: None },
            Event::User { text: history.person[0].clone(), queued: false, files: Vec::new() },
            Event::Said { text: history.agent[0].clone(), fresh: false },
            Event::Hello { who: who.into(), cwd, ready: true, session: Some(session) },
        ];
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&replay, cx)));
        steps::settle(cx, handle);
        restored.push((pane, id, history));
    }
    for (pane, id, expected) in restored {
        assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_of_pane(pane, &store.read(), cx)), Some(id.clone()));
        let rows = rows_of(cx, &ws, pane);
        assert_eq!(rows.person, expected.person);
        assert_eq!(rows.agent, expected.agent);
        assert!(draft_of(cx, &ws, pane).trim().is_empty());
    }
    assert!(histories.is_empty() && said_all().is_empty() && !answered_a_question());
}

#[gpui_kit::test]
fn a_send_that_the_link_refuses_in_the_second_thread_stays_in_its_field_and_an_explicit_retry_there_does_not_send_the_first_again(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let link = crate::terminal::pretend_link_up();
    let (opened, store, mira, kit) = world(cx, "send-refused");
    let (_guard, handle, ws, _clock) = opened;
    let ties = (ties_of(&store, &mira), ties_of(&store, &kit));
    ChatView::forget_told();
    let (mut one, mut two) = (Adapter::new(MIRA, "Mira"), Adapter::new(KIT, "Kit"));
    // Stage separately to disconnect the link between the two explicit sends.
    for id in [&mira, &kit] {
        with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, alone(id, WORDS), window, cx));
        with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
        steps::settle(cx, handle);
    }

    // Mira's Send goes, and her agent answers.
    let first = press_send(cx, handle, &ws, MIRA);
    assert!(first.went && first.told.len() == 1, "Mira's message went once: {:?}", first.told);
    one.answers(cx, &ws, &first.told[0].1);

    // The link refuses the Send in Kit's Thread: the message stays in the field, the Thread says that it was not sent, Kit's agent heard nothing, and nothing is sent later by itself.
    drop(link);
    let notes = rows_of(cx, &ws, KIT).notes;
    let refused = press_send(cx, handle, &ws, KIT);
    assert!(!refused.went, "the message stays in the field of the Thread that the link refused");
    assert_eq!(refused.told.len(), 1, "one attempt was made: {:?}", refused.told);
    assert_has(cx, &ws, KIT, "Mira", 1);
    assert!(rows_of(cx, &ws, KIT).notes > notes, "and the Thread says that it was not sent");
    cx.run_until_parked();
    steps::settle(cx, handle);
    assert_eq!(said_all().len(), 2, "no attempt was made by itself afterwards: {:?}", said_all());
    let kit_rows = rows_of(cx, &ws, KIT);
    assert!(kit_rows.person.is_empty() && kit_rows.agent.is_empty(), "Kit's conversation holds nothing: {kit_rows:?}");
    assert!(two.heard.is_empty() && one.heard.len() == 1, "Kit's agent heard nothing, and Mira's heard her message once");

    // The person presses Send in Kit's Thread again, with the link back: the same words go, once, and Kit's agent answers. Mira's message is not sent again.
    let _link = crate::terminal::pretend_link_up();
    let retry = press_send(cx, handle, &ws, KIT);
    assert!(retry.went && retry.told.len() == 1, "the message went: {:?}", retry.told);
    assert_eq!(retry.told[0].0.as_deref(), Some("conv-codex"), "to Kit's conversation");
    assert_eq!(retry.told[0].1, refused.told[0].1, "the same words that the link refused");
    two.answers(cx, &ws, &retry.told[0].1);

    let all = said_all();
    assert_eq!(all.iter().filter(|(session, _)| session.as_deref() == Some("conv-claude")).count(), 1, "Mira's message was told once and never again: {all:?}");
    assert_eq!(all.iter().filter(|(session, _)| session.as_deref() == Some("conv-codex")).count(), 2, "Kit's was asked twice, once refused and once by the retry: {all:?}");
    assert_eq!((one.heard.len(), two.heard.len()), (1, 1), "each agent heard one message");
    let (a, b) = (rows_of(cx, &ws, MIRA), rows_of(cx, &ws, KIT));
    assert!(a.agent.len() == 1 && a.agent[0].starts_with("Mira"), "Mira has her one answer: {:?}", a.agent);
    assert!(b.agent.len() == 1 && b.agent[0].starts_with("Kit"), "Kit has his one answer: {:?}", b.agent);
    assert_eq!(b.person, [WORDS], "and the message once, as the person's own");
    assert!(!answered_a_question(), "nothing answered a question for the person");
    assert_eq!((ties_of(&store, &mira), ties_of(&store, &kit)), ties, "no tie was moved");
}

#[gpui_kit::test]
fn a_second_that_was_refused_at_the_card_is_sent_nothing_and_naming_it_again_alone_does_not_hand_the_first_anything_again(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let _link = crate::terminal::pretend_link_up();
    let (opened, store, mira, kit) = world(cx, "send-retry");
    let (_guard, handle, ws, _clock) = opened;
    let ties = (ties_of(&store, &mira), ties_of(&store, &kit));
    ChatView::forget_told();
    let (mut one, mut two) = (Adapter::new(MIRA, "Mira"), Adapter::new(KIT, "Kit"));

    // Kit's agent is not there any more when the card is pressed: Mira's message is put in her Thread, Kit gets nothing, and the person sends hers.
    show_both(cx, handle, &ws, &mira, &kit);
    found_agents(cx, &ws, &["claude"]);
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();
    assert_has(cx, &ws, MIRA, "Kit", 1);
    assert_has(cx, &ws, KIT, "Mira", 0);
    assert!(said_all().is_empty(), "the card sent nothing: {:?}", said_all());
    let first = press_send(cx, handle, &ws, MIRA);
    assert!(first.went && first.told.len() == 1, "Mira's message went once: {:?}", first.told);
    one.answers(cx, &ws, &first.told[0].1);

    // Send in Kit's Thread has nothing to send: its field is empty.
    let idle = press_send(cx, handle, &ws, KIT);
    assert!(idle.told.is_empty(), "nothing is sent from the Thread of the one that was refused: {:?}", idle.told);

    // The agent is back and the person names Kit again, alone, with the same words: Kit's message is put in his Thread, nothing more is put in Mira's, and the person sends it.
    found_agents(cx, &ws, &["claude", "codex"]);
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    let said = alone(&kit, WORDS);
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, said, window, cx));
    assert!(card_is_open(cx, &ws), "Kit is shown on a card of his own");
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();
    assert_has(cx, &ws, KIT, "Mira", 1);
    assert_has(cx, &ws, MIRA, "Kit", 0);
    assert_eq!(said_all().len(), 1, "the retry at the card sent nothing: {:?}", said_all());
    let second = press_send(cx, handle, &ws, KIT);
    assert!(second.went && second.told.len() == 1, "Kit's message went once: {:?}", second.told);
    assert_eq!(second.told[0].0.as_deref(), Some("conv-codex"), "to Kit's conversation");
    two.answers(cx, &ws, &second.told[0].1);

    let all = said_all();
    assert_eq!(all.iter().filter(|(session, _)| session.as_deref() == Some("conv-claude")).count(), 1, "Mira's message was told once and never again: {all:?}");
    assert_eq!(all.iter().filter(|(session, _)| session.as_deref() == Some("conv-codex")).count(), 1, "and Kit's once: {all:?}");
    assert_eq!((one.heard.len(), two.heard.len()), (1, 1), "each agent heard one message");
    let (a, b) = (rows_of(cx, &ws, MIRA), rows_of(cx, &ws, KIT));
    assert!(a.agent.len() == 1 && a.agent[0].starts_with("Mira"), "Mira has her one answer: {:?}", a.agent);
    assert!(b.agent.len() == 1 && b.agent[0].starts_with("Kit"), "Kit has his one answer: {:?}", b.agent);
    assert!(!answered_a_question(), "nothing answered a question for the person");
    assert_eq!((ties_of(&store, &mira), ties_of(&store, &kit)), ties, "no tie was moved");
}

#[gpui_kit::test]
fn pair_confirmation_preserves_an_unrelated_draft(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let _link = crate::terminal::pretend_link_up();
    let (opened, _store, mira, kit) = world(cx, "occupied");
    let (_guard, handle, ws, _clock) = opened;
    ChatView::forget_told();
    let chat = ws.read_with(cx, |ws, _| ws.panes[&KIT].chat.clone().unwrap());
    with(cx, handle, &ws, |_, window, cx| chat.update(cx, |chat, cx| chat.add_text_apart("private draft", window, cx)));
    show_both(cx, handle, &ws, &mira, &kit);
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    steps::settle(cx, handle);
    assert_eq!(draft_of(cx, &ws, KIT), "private draft");
    assert_eq!(said_all().len(), 1);
    assert_eq!(said_all()[0].0.as_deref(), Some("conv-claude"));
}

#[gpui_kit::test]
fn three_threads_cancel_then_answer_once_in_reverse_order(cx: &mut TestAppContext) {
    exercise_three(cx, "send-three", false);
}

#[gpui_kit::test]
fn revoked_middle_recipient_does_not_stop_its_neighbors(cx: &mut TestAppContext) {
    exercise_three(cx, "send-revoked", true);
}

fn exercise_three(cx: &mut TestAppContext, tag: &str, revoke: bool) {
    let _no_path = NoProgramsOnPath::new();
    let _link = crate::terminal::pretend_link_up();
    const WREN: PaneId = 7744;
    let (opened, store, [mira, kit, wren]) = recipients(cx, tag, [
        ("Mira", "claude", "Claude Code", MIRA),
        ("Kit", "codex", "Codex", KIT),
        ("Wren", "gemini", "Gemini CLI", WREN),
    ]);
    let (_guard, handle, ws, _clock) = opened;
    ChatView::forget_told();
    let [mut first, mut second] = named(&mira, &kit, WORDS);
    let draft = format!("@Mira @Kit @Wren {WORDS}");
    first.draft = draft.clone();
    second.draft = draft.clone();
    let third = Handing { assistant: wren.as_str().to_string(), typed: "@Wren".into(), at: 11, ..first.clone() };
    let show = |cx: &mut TestAppContext| {
        with(cx, handle, &ws, |ws, window, cx| ws.show_handover_pair(SOURCE, [first.clone(), second.clone(), third.clone()], window, cx));
        assert!(card_is_open(cx, &ws));
        assert!(said_all().is_empty());
    };
    show(cx);
    with(cx, handle, &ws, |ws, window, cx| ws.leave_handover_card(window, cx));
    assert!(!card_is_open(cx, &ws));
    show(cx);
    if revoke {
        let snapshot = store.read();
        let current = snapshot.get(&kit).unwrap();
        store.revoke_project(&kit, current.revision, &current.allowed[0].project).unwrap();
    }
    with(cx, handle, &ws, |ws, window, cx| {
        ws.confirm_handover(window, cx);
        ws.confirm_handover(window, cx);
    });
    steps::settle(cx, handle);
    let expected = if revoke { 2 } else { 3 };
    assert_eq!(said_all().len(), expected);
    for (pane, name, session) in [(WREN, "Wren", "conv-gemini"), (KIT, "Kit", "conv-codex"), (MIRA, "Mira", "conv-claude")] {
        let messages = delivery_for(session);
        if revoke && pane == KIT {
            assert!(messages.is_empty());
            assert!(draft_of(cx, &ws, pane).is_empty());
            continue;
        }
        assert_eq!(messages.len(), 1);
        Adapter::new(pane, name).answers(cx, &ws, &messages[0].1);
        assert_eq!(rows_of(cx, &ws, pane).agent.len(), 1);
        assert_eq!(said_all().len(), expected);
    }
}
