//! The page of an assistant (`workspace/assistant_space.rs`) as the window gives it from the records that the hand-over keeps, and where a press on a line of it leads: a question to the Thread of the task, a
//! result to the line that told it in the Thread that handed the task out, and nowhere where the record is no longer this assistant's. A real window of GPUI's test platform; the agents are stand-ins
//! (`Wires`), so that no agent is started, no account is read and nothing is sent anywhere.

use super::*;
use crate::assistant_space::{Go, Need, Space, Stand, Tab, View};
use crate::assistants::id::AssistantId;
use crate::chat_ui::SpaceAct;

/// What the window gives the Thread in `pane` for its page, with the page asked for: none for a Thread that has none.
fn page(cx: &mut TestAppContext, world: &World, pane: PaneId) -> Option<Rc<Space>> {
    cx.update(|cx| world.ws.read(cx).space_of(pane, true, cx)).and_then(|given| given.space)
}

/// A press on a line of the page of Mira's Thread, as the Thread tells the window.
fn pressed(cx: &mut TestAppContext, world: &World, go: Go) {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.assistant_space_acted(MINE, SpaceAct::Open(go), window, cx));
    settle(cx, world.handle);
}

/// The pane that has the keyboard in the tab in front.
fn in_front(cx: &mut TestAppContext, world: &World) -> PaneId {
    cx.update(|cx| {
        let ws = world.ws.read(cx);
        ws.tabs[ws.active].focused
    })
}

/// Which tab of the page Mira's Thread shows, and whether the person is in the Thread instead.
fn view_of(cx: &mut TestAppContext, world: &World) -> View {
    let chat = chat_of(cx, world, MINE);
    cx.update(|cx| chat.read(cx).space_view())
}

fn looks(cx: &mut TestAppContext, world: &World) {
    for _ in 0..4 {
        settle(cx, world.handle);
    }
}

#[gpui_kit::test]
fn the_page_of_an_assistant_lists_the_tasks_it_handed_out_in_its_project_and_a_thread_that_is_no_assistants_has_none(cx: &mut TestAppContext) {
    let world = world(cx, "space-lists");
    // The first frame can already have cached an empty page before the handoff.
    assert!(page(cx, &world, MINE).expect("a page").tasks.is_empty());
    let op = begin_by_press(cx, &world, "Check the parser");
    let space = page(cx, &world, MINE).expect("the Thread of Mira has a page");
    assert_eq!(space.name, "Mira", "it is Mira's page");
    assert_eq!(space.tasks.iter().map(|task| task.key.clone()).collect::<Vec<_>>(), vec![op.clone()], "the task that it handed out, and no other");
    assert_eq!(space.task_count(), 1, "the count that the Tasks tab says is the count of the tasks that it lists");
    assert!(page(cx, &world, OTHER).is_none(), "a Thread that is no assistant's has no page");
    let not_asked = cx.update(|cx| world.ws.read(cx).space_of(MINE, false, cx)).expect("it is Mira's Thread still");
    assert!(not_asked.space.is_none(), "what the page shows is not read while the Thread is not drawing it");
}

#[gpui_kit::test]
fn a_question_that_a_task_asks_stands_on_the_page_as_needing_the_person_and_leads_to_the_thread_that_asks_it(cx: &mut TestAppContext) {
    let world = world(cx, "space-question");
    let op = begin_by_press(cx, &world, "Check the parser");
    let ask = Event::Ask {
        id: 1,
        what: crate::chat::AskKind::Question,
        title: "Which parser?".into(),
        details: Vec::new(),
        offers: vec!["The first".into(), "The second".into()],
        shape: crate::chat::Shape::default(),
    };
    hears(cx, &world, CHILD, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started, ask]);
    looks(cx, &world);
    let space = page(cx, &world, MINE).expect("a page");
    let line = space.tasks.iter().find(|task| task.key == op).expect("the task is on the page").clone();
    assert_eq!(line.stand, Stand::NeedsYou(Need::Answer), "the question waits for the person");
    assert_eq!(space.today.items.first().map(|item| item.key.clone()), Some(op.clone()), "and it is the first thing that Today says");
    assert_eq!(in_front(cx, &world), MINE);
    pressed(cx, &world, line.go.clone());
    assert_eq!(in_front(cx, &world), CHILD, "the press goes to the Thread that asks, which is where the question is answered");
}

#[gpui_kit::test]
fn a_result_that_was_told_in_the_thread_is_what_the_done_line_of_the_page_leads_to(cx: &mut TestAppContext) {
    let world = world(cx, "space-result");
    let op = begin_by_press(cx, &world, "Check the parser");
    hears(cx, &world, CHILD, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]);
    looks(cx, &world);
    hears(cx, &world, CHILD, &[Event::Said { text: "Three inputs fail.".into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 2 }]);
    looks(cx, &world);
    // The door of the stand-ins only writes the result down, so the line is put in the Thread where the window's own door puts it.
    let told = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_row_for_test(&op, cx));
    assert!(told.is_ok(), "the result is told in the Thread that handed the task out");
    looks(cx, &world);
    let space = page(cx, &world, MINE).expect("a page");
    let line = space.tasks.iter().find(|task| task.key == op).expect("the task is on the page").clone();
    assert_eq!(line.stand, Stand::Done, "the work ended well");
    assert!(!view_of(cx, &world).away, "the page is what the Thread shows");
    pressed(cx, &world, line.go.clone());
    assert!(view_of(cx, &world).away, "the page gave way to the Thread, at the line that told the result");
    assert_eq!(in_front(cx, &world), MINE);
}

#[gpui_kit::test]
fn a_stale_result_cannot_take_focus_and_retry_reaches_only_the_worker(cx: &mut TestAppContext) {
    let world = world(cx, "result-route");
    let id = begin_by_press(cx, &world, "Validate the grammar");
    hears(cx, &world, CHILD, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]);
    looks(cx, &world);
    hears(cx, &world, CHILD, &[Event::Said { text: "Finished.".into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 3 }]);
    looks(cx, &world);
    let stamp = page(cx, &world, MINE).unwrap().receipts[&id].clone();
    let result = |stamp| Go::TaskThread { key: id.clone(), stamp, source: false };
    pressed(cx, &world, result(String::new()));
    assert_eq!(in_front(cx, &world), MINE);
    assert!(!view_of(cx, &world).away);
    pressed(cx, &world, result(stamp));
    assert_eq!(in_front(cx, &world), CHILD);
    assert!(!view_of(cx, &world).away);
}

#[gpui_kit::test]
fn a_task_that_a_person_said_no_to_is_a_stopped_line_and_a_preview_changed_before_it_is_not_a_second_one(cx: &mut TestAppContext) {
    let world = world(cx, "space-no");
    // Said no to as it was made: nothing replaced it, so it stands on the page as what became of it.
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    let alone = card(cx, &world).expect("a card stands");
    press(cx, &world, DelegateAct::Decline { key: alone.key.clone(), op: alone.op.clone() });
    looks(cx, &world);
    let space = page(cx, &world, MINE).expect("a page");
    assert_eq!(space.tasks.iter().map(|task| (task.key.clone(), task.stand)).collect::<Vec<_>>(), vec![(alone.op.clone(), Stand::Stopped)], "a task that was taken back with nothing in its place is a stopped line");
    assert_eq!(space.task_count(), 1);

    // Changed first and then said no to: the preview that was changed is no second line, and the one that was said no to is a stopped line of its own.
    propose(cx, &world, proposal("Check the lexer", &[])).expect("another proposal is taken");
    settle(cx, world.handle);
    let first = card(cx, &world).expect("a card stands");
    press(cx, &world, DelegateAct::Choose { key: first.key.clone(), piece: "p0".to_string(), out: true });
    let second = card(cx, &world).expect("the card stands again");
    assert_ne!(second.op, first.op, "the preview was made again");
    press(cx, &world, DelegateAct::Decline { key: second.key.clone(), op: second.op.clone() });
    looks(cx, &world);
    let space = page(cx, &world, MINE).expect("a page");
    let lines: Vec<(String, Stand)> = space.tasks.iter().map(|task| (task.key.clone(), task.stand)).collect();
    assert_eq!(space.task_count(), 2, "two pieces of work that came to nothing: {lines:?}");
    assert!(lines.contains(&(alone.op.clone(), Stand::Stopped)) && lines.contains(&(second.op.clone(), Stand::Stopped)), "each is a stopped line: {lines:?}");
    assert!(lines.iter().all(|(key, _)| *key != first.op), "the preview that was changed first is not a line: {lines:?}");
    assert_eq!(tasks_kept(&world), 3, "and all three records are kept");
}

#[gpui_kit::test]
fn a_line_whose_task_is_gone_leads_nowhere_and_the_page_stays(cx: &mut TestAppContext) {
    let world = world(cx, "space-gone");
    begin_by_press(cx, &world, "Check the parser");
    looks(cx, &world);
    pressed(cx, &world, Go::Task(format!("task-{:032x}", 99)));
    assert_eq!(in_front(cx, &world), MINE, "nothing opened");
    assert!(!view_of(cx, &world).away, "and the person is where they were: on the page");
}

#[gpui_kit::test]
fn a_line_of_the_threads_leads_to_the_thread_that_it_names_and_to_no_other(cx: &mut TestAppContext) {
    let world = world(cx, "space-threads");
    looks(cx, &world);
    let space = page(cx, &world, MINE).expect("a page");
    assert_eq!(space.chats.len(), 1, "Mira has one conversation in this Project: the one that this Thread is in");
    assert!(space.chats[0].here, "and it is marked as this one");
    let own = space.chats[0].binding.clone();
    pressed(cx, &world, Go::Conversation(format!("bind-{:032x}", 5)));
    assert!(!view_of(cx, &world).away, "a Thread that is not one of Mira's in this Project is not opened: the page stays");
    pressed(cx, &world, Go::Conversation(own));
    assert!(view_of(cx, &world).away, "the Thread that the line names is the one that this Thread is in: it is shown");
}

#[gpui_kit::test]
fn the_page_stays_on_the_tab_it_was_left_on_and_the_row_of_the_assistant_brings_it_back_from_the_thread(cx: &mut TestAppContext) {
    let world = world(cx, "space-back");
    let chat = chat_of(cx, &world, MINE);
    let mira = world.stores.people.read().active().next().map(|one| one.id.clone()).expect("Mira is kept");
    looks(cx, &world);
    click(cx, world.handle, "assistant-space-tab-", "assistant-space-tab-memory");
    assert_eq!(view_of(cx, &world), View { tab: Tab::Memory, away: false }, "the Memory tab is open");
    cx.update(|cx| chat.update(cx, |chat, cx| chat.leave_space(cx)));
    looks(cx, &world);
    assert_eq!(view_of(cx, &world), View { tab: Tab::Memory, away: true }, "the person went on into the Thread");
    let kept = cx.update(|cx| world.ws.read(cx).assistants.views.borrow().get(&mira));
    assert_eq!(kept, Some(View { tab: Tab::Memory, away: true }), "the window keeps how it was left, for the next time and the next run");
    let said = with(cx, world.handle, &world.ws, |ws, window, cx| ws.talk_to_assistant(mira.as_str(), window, cx));
    assert!(matches!(said, Said::Went), "the press on the row of the assistant whose Thread is in front is spent on the page: {said:?}");
    assert_eq!(view_of(cx, &world), View { tab: Tab::Memory, away: false }, "the page is back, on the tab it was left on");
    let again = AssistantId::parse(mira.as_str()).expect("an id");
    assert_eq!(cx.update(|cx| world.ws.read(cx).assistants.views.borrow().get(&again)), Some(View { tab: Tab::Memory, away: false }));
}

#[gpui_kit::test]
fn returning_spends_one_press_and_home_starts_over_after_each_round_trip(cx: &mut TestAppContext) {
    let world = world(cx, "space-round-trip");
    let mira = world.stores.people.read().active().next().unwrap().id.clone();
    looks(cx, &world);
    for tab in [Tab::Tasks, Tab::Memory, Tab::History] {
        click(cx, world.handle, "assistant-space-tab-", &format!("assistant-space-tab-{}", tab.key()));
        open_mira(cx, &world);
        with(cx, world.handle, &world.ws, |ws, window, cx| {
            ws.note_place(false);
            assert!(matches!(ws.go_to_pane(OTHER, window, cx), Said::Went));
        });
        looks(cx, &world);
        assert_eq!(in_front(cx, &world), OTHER);
        assert!(!with(cx, world.handle, &world.ws, |ws, _, cx| ws.space_brought_back(cx)));
        with(cx, world.handle, &world.ws, |ws, window, cx| ws.nav_go(false, window, cx));
        looks(cx, &world);
        assert_eq!(in_front(cx, &world), MINE);
        assert_eq!(view_of(cx, &world), View { tab, away: true });
        let said = with(cx, world.handle, &world.ws, |ws, window, cx| ws.talk_to_assistant(mira.as_str(), window, cx));
        assert!(matches!(said, Said::Went));
        looks(cx, &world);
        assert_eq!(in_front(cx, &world), MINE);
        assert_eq!(view_of(cx, &world), View { tab, away: false });
        for (forward, expected) in [(true, OTHER), (false, MINE)] {
            with(cx, world.handle, &world.ws, |ws, window, cx| ws.nav_go(forward, window, cx));
            looks(cx, &world);
            assert_eq!(in_front(cx, &world), expected);
        }
        assert_eq!(view_of(cx, &world), View { tab, away: false });
        open_mira(cx, &world);
        assert!(with(cx, world.handle, &world.ws, |ws, window, cx| ws.show_current_home(&mira, window, cx)));
        looks(cx, &world);
        assert_eq!(view_of(cx, &world), View::default());
        assert_eq!(cx.update(|cx| world.ws.read(cx).assistants.views.borrow().get(&mira)), Some(View::default()));
    }
    assert!(world.wires.begun().is_empty());
}

#[gpui_kit::test]
fn a_rebound_pane_rejects_the_previous_page_then_recovers_each_assistants_own_tab(cx: &mut TestAppContext) {
    let world = world(cx, "space-rebound");
    let people = &world.stores.people;
    let mira = people.read().active().next().unwrap().id.clone();
    let other = people.create(Draft { talks: seat("claude"), ..of_project("Kai", &world.root.to_string_lossy()) }).unwrap();
    tie(people, &other, &world.root, "claude", "space-rebound-kai");
    let switch = |cx: &mut TestAppContext, session: String| {
        let hello = Event::Hello { who: "Claude Code".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some(session) };
        hears(cx, &world, MINE, &[Event::Reset, hello]);
        looks(cx, &world);
    };
    looks(cx, &world);
    click(cx, world.handle, "assistant-space-tab-", "assistant-space-tab-memory");
    open_mira(cx, &world);
    let left = View { tab: Tab::Memory, away: true };
    switch(cx, "space-rebound-kai".into());
    assert_eq!(page(cx, &world, MINE).unwrap().assistant, other.as_str());
    assert_eq!(view_of(cx, &world), View::default());
    // A delayed notification from the previous Thread must not write into the new owner's record.
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.assistant_space_acted(MINE, SpaceAct::Viewed(left), window, cx));
    assert_ne!(cx.update(|cx| world.ws.read(cx).assistants.views.borrow().get(&other)), Some(left));
    assert!(!with(cx, world.handle, &world.ws, |ws, window, cx| ws.show_current_home(&mira, window, cx)));
    click(cx, world.handle, "assistant-space-tab-", "assistant-space-tab-tasks");
    switch(cx, "space-rebound-unknown".into());
    assert!(page(cx, &world, MINE).is_none());
    switch(cx, world.session());
    assert_eq!(view_of(cx, &world), left);
    assert!(with(cx, world.handle, &world.ws, |ws, _, cx| ws.space_brought_back(cx)));
    looks(cx, &world);
    assert_eq!(view_of(cx, &world), View { tab: Tab::Memory, away: false });
    switch(cx, "space-rebound-kai".into());
    assert_eq!(view_of(cx, &world), View { tab: Tab::Tasks, away: false });
    assert!(world.wires.begun().is_empty());
}

/// The names of the controls of the page that the last frames drew.
fn page_names(cx: &mut TestAppContext, world: &World) -> Vec<String> {
    spots(cx, world.handle, "assistant-space-").into_keys().collect()
}

/// The words that stand in the field of Mira's Thread.
fn field_of(cx: &mut TestAppContext, world: &World) -> String {
    let chat = chat_of(cx, world, MINE);
    cx.update(|cx| chat.read(cx).draft(cx))
}

#[gpui_kit::test]
fn the_empty_memory_tab_makes_a_first_decision_through_the_card_and_escape_comes_back_to_the_tab_with_the_field_as_it_was(cx: &mut TestAppContext) {
    let world = world(cx, "space-memory-add");
    // The decisions of this window are a file of this test's own.
    let kept = crate::assistant_memory::file::place_in(&crate::testkit::scratch::fresh("space-memory-add-decisions"));
    let memory = crate::assistant_memory::store::Memory::at(kept).with_clock(|| 1_000);
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.assistants.notes.memory = memory.clone()));
    let (mira, project) = {
        let people = world.stores.people.read();
        let one = people.active().next().expect("Mira is kept");
        (one.id.clone(), one.allowed[0].project.clone())
    };
    looks(cx, &world);

    // The person has begun a message in the field of the Thread, and is on the Memory tab, where nothing is kept yet and the way to the first decision is drawn.
    let chat = chat_of(cx, &world, MINE);
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.focus_pane(MINE, window, cx));
    with(cx, world.handle, &world.ws, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("Look at the lexer next", window, cx)));
    settle(cx, world.handle);
    click(cx, world.handle, "assistant-space-tab-", "assistant-space-tab-memory");
    assert_eq!(view_of(cx, &world), View { tab: Tab::Memory, away: false }, "the Memory tab is open");
    let seen = page_names(cx, &world);
    assert!(!seen.iter().any(|name| name.starts_with("assistant-space-note-")), "nothing is kept yet: {seen:?}");
    assert!(seen.iter().any(|name| name == "assistant-space-memory-add"), "the way to the first decision is drawn where nothing is kept: {seen:?}");

    // The press opens the card of the decisions, with the keyboard in the line of a new one, and keeps nothing by itself.
    click(cx, world.handle, "assistant-space-", "assistant-space-memory-add");
    settle(cx, world.handle);
    let opened = with(cx, world.handle, &world.ws, |ws, window, cx| {
        let card = ws.assistants.notes.card.as_ref().expect("the card of the decisions is open");
        (card.view == crate::workspace::assistant_notes::View::Decisions, card.draft.read(cx).focus.is_focused(window), card.project() == Some(&project))
    });
    assert_eq!(opened, (true, true, true), "the card is the decisions', the keyboard is where a decision is typed, and the Project is the one that Mira is in here");
    assert_eq!(memory.read().of(&mira, &project).count(), 0, "opening it kept nothing");

    // What is typed there and said yes to by Return is kept for Mira in this Project, once.
    with(cx, world.handle, &world.ws, |ws, window, cx| {
        let draft = ws.assistants.notes.card.as_ref().expect("the card is open").draft.clone();
        draft.update(cx, |field, cx| field.type_text("Never touch the lockfile.", window, cx));
    });
    cx.simulate_keystrokes(world.handle, "enter");
    cx.run_until_parked();
    let saved: Vec<String> = memory.read().of(&mira, &project).map(|decision| decision.text.clone()).collect();
    assert_eq!(saved, ["Never touch the lockfile."], "one decision, kept by that press");

    // Escape leaves from the line. The person is on the tab that the press was made on, the decision is a line of it, and the field of the Thread is as it was left.
    cx.simulate_keystrokes(world.handle, "escape");
    cx.run_until_parked();
    assert!(with(cx, world.handle, &world.ws, |ws, _, _| ws.assistants.notes.card.is_none()), "Escape leaves the card");
    looks(cx, &world);
    assert_eq!(view_of(cx, &world), View { tab: Tab::Memory, away: false }, "back on the tab that the press was made on");
    assert_eq!(field_of(cx, &world), "Look at the lexer next", "and the words that were being written in the Thread are as they were");
    assert!(with(cx, world.handle, &world.ws, |ws, window, cx| ws.panes[&MINE].holds_keyboard(window, cx)), "with the keyboard in that Thread again");
    let seen = page_names(cx, &world);
    assert!(seen.iter().any(|name| name == "assistant-space-note-0"), "the decision is a line of the tab: {seen:?}");
    assert!(seen.iter().any(|name| name == "assistant-space-memory-add"), "and the way to add the next one stays: {seen:?}");
    assert_eq!(memory.read().of(&mira, &project).count(), 1, "leaving kept nothing more");
}
