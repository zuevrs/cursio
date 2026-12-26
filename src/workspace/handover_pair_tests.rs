//! Handing one message to two assistants that were named in the same field (`handover_card.rs`, `show_handover_pair`): one card says what each would be handed, a press asks again for each of the two on
//! its own, each message is put on the line of the Thread of its own assistant, once, and nothing of the one reaches the other. A real window of GPUI's test platform with stand-in panes; the Thread of
//! each assistant is open, so no agent is started, and nothing is sent: the words stand in the field of each Thread for the person to send.

use super::assistants_tests::{changed, counts, found_agents, pane_says, project_folder, scene, tie, with};
use super::popover_kit::{arrived, spots};
use super::profile_tab::NoProgramsOnPath;
use super::sidebar_hide_tests::settle;
use super::tab_list_rows_tests::Opened;
use super::*;
use crate::assistants::id::AssistantId;
use crate::assistants::record::Draft;
use crate::assistants::store::Store;
use crate::chat::Event;
use crate::chat_ui::Handing;
use crate::testkit::assistants::{of_project, seat};
use crate::testkit::steps;
use crate::wire::AgentState;
use gpui_kit::TestAppContext;

mod send_tests;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const SOURCE: PaneId = 7741;
const MIRA: PaneId = 7742;
const KIT: PaneId = 7743;

/// The words of the message in every test.
const WORDS: &str = "compare these two";

/// What the Thread holds when two assistants are named in it as `@Mira @Kit WORDS`: the same words for both, and the word of each where it stood.
fn named(mira: &AssistantId, kit: &AssistantId, words: &str) -> [Handing; 2] {
    let draft = format!("@Mira @Kit {words}");
    let make = |id: &AssistantId, typed: &str, at: usize| Handing {
        assistant: id.as_str().to_string(),
        words: words.to_string(),
        selection: String::new(),
        files: Vec::new(),
        repeats: Vec::new(),
        typed: typed.to_string(),
        at,
        draft: draft.clone(),
    };
    [make(mira, "@Mira", 0), make(kit, "@Kit", "@Mira ".len())]
}

/// What the Thread holds when only Kit is named in it, as `@Kit WORDS`.
fn alone(kit: &AssistantId, words: &str) -> Handing {
    Handing { assistant: kit.as_str().to_string(), words: words.to_string(), selection: String::new(), files: Vec::new(), repeats: Vec::new(), typed: "@Kit".to_string(), at: 0, draft: format!("@Kit {words}") }
}

/// A window with a Thread (`SOURCE`) in which Mira and Kit are named, and the Thread of each (`MIRA` for Mira, `KIT` for Kit) open and up in a tab of its own: what a session of the conversation tells a
/// pane makes it one, so that no agent is started. The Thread of the words is in front.
fn world(cx: &mut TestAppContext, tag: &str) -> (Opened, Store, AssistantId, AssistantId) {
    let (opened, store, [mira, kit]) = recipients(cx, tag, [("Mira", "claude", "Claude Code", MIRA), ("Kit", "codex", "Codex", KIT)]);
    (opened, store, mira, kit)
}

fn recipients<const N: usize>(cx: &mut TestAppContext, tag: &str, members: [(&str, &str, &str, PaneId); N]) -> (Opened, Store, [AssistantId; N]) {
    let mut tabs = vec![(SOURCE, "one")];
    tabs.extend(members.iter().map(|&(name, _, _, pane)| (pane, name)));
    let (opened, store) = scene(cx, tag, &tabs);
    let ws = opened.2.clone();
    found_agents(cx, &ws, &members.iter().map(|member| member.1).collect::<Vec<_>>());
    let root = project_folder(&format!("handover-pair-{tag}"));
    for &(pane, _) in &tabs {
        let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
        let folder = root.clone();
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(folder)));
    }
    let mut ids = Vec::new();
    for (name, key, who, pane) in members {
        // Project assistants cannot lose their own folder. Give the middle recipient
        // a revocable grant so the test exercises the change between review and send.
        let mut draft = of_project(name, &root.to_string_lossy());
        if N > 2 && pane == KIT {
            draft.scope = crate::assistants::record::Scope::Personal;
        }
        let id = store.create(Draft { talks: seat(key), ..draft }).expect("made");
        let conversation = format!("conv-{key}");
        tie(&store, &id, &root, key, &conversation);
        let hello = Event::Hello { who: who.into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(conversation.clone()) };
        let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, hello], cx)));
        pane_says(cx, &ws, pane, &conversation, AgentState::Done);
        ids.push(id);
    }
    // The Thread of the words has a field too, which no conversation is tied to.
    let hello = Event::Hello { who: "Claude Code".into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: None };
    let terminal = cx.update(|cx| ws.read(cx).panes[&SOURCE].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, hello], cx)));
    changed(cx, &ws);
    steps::settle(cx, opened.1);
    for &(pane, _) in &tabs {
        assert!(cx.update(|cx| ws.read(cx).panes[&pane].shows_chat()), "the Thread of pane {pane} is up");
    }
    with(cx, opened.1, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    (opened, store, ids.try_into().ok().unwrap())
}

/// What is written in the field of the Thread of `pane`.
fn draft_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId) -> String {
    let chat = ws.read_with(cx, |ws, _| ws.panes[&pane].chat.clone()).expect("the pane has a Thread");
    cx.update(|cx| chat.read(cx).draft(cx))
}

/// Whether the card is open.
fn card_is_open(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> bool {
    ws.read_with(cx, |ws, _| ws.assistants.handing.is_some())
}

/// What the file keeps of each of the two: its revision and how many conversations are tied to it.
fn kept(store: &Store, ids: [&AssistantId; 2]) -> [Option<(u64, usize)>; 2] {
    ids.map(|id| store.read().get(id).map(|one| (one.revision, one.bindings.len())))
}

/// The card is opened for the two, in the order that they were named.
fn show_both(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>, mira: &AssistantId, kit: &AssistantId) {
    let both = named(mira, kit, WORDS);
    with(cx, handle, ws, |ws, window, cx| ws.show_handover_pair(SOURCE, both, window, cx));
}

/// Each Thread has the message once or not at all, and the one that has it has no word of the other.
fn assert_has(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, other: &str, times: usize) {
    let field = draft_of(cx, ws, pane);
    assert_eq!(field.matches(WORDS).count(), times, "the field of pane {pane} says {field:?}");
    assert!(!field.contains('@') && !field.contains(other), "and the field of pane {pane} knows nothing of {other}: {field:?}");
}

#[gpui_kit::test]
fn two_named_assistants_get_one_card_of_what_each_would_be_handed_and_nothing_moves(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, mira, kit) = world(cx, "card");
    let (_guard, handle, ws, _clock) = opened;
    let before = (counts(cx, &ws), kept(&store, [&mira, &kit]));

    show_both(cx, handle, &ws, &mira, &kit);
    let (first, second) = ws.read_with(cx, |ws, _| {
        let card = ws.assistants.handing.as_ref().expect("the card is open");
        (card.preview.clone(), card.also.as_ref().map(|also| also.preview.clone()))
    });
    let second = second.expect("the card is for two");
    assert_eq!((first.cover.name.as_str(), second.cover.name.as_str()), ("Mira", "Kit"), "who gets it, in the order that they were named");
    assert_ne!(first.cover.agent, second.cover.agent, "each says the agent that it talks with");
    assert_eq!(first.parcel, second.parcel, "what goes is one parcel");
    assert_eq!(first.parcel.message(), WORDS, "and it has the name of neither in it");

    arrived(cx, handle, "handover-card");
    let seen = spots(cx, handle, "handover");
    for name in ["handover-card", "handover-words", "handover-cancel", "handover-confirm"] {
        assert!(seen.contains_key(name), "{name} is drawn: {:?}", seen.keys().collect::<Vec<_>>());
    }
    assert_eq!(counts(cx, &ws), before.0, "no Thread was opened and no agent was started to show it");
    assert_eq!(kept(&store, [&mira, &kit]), before.1, "neither assistant was touched and no conversation was tied to either");
    assert_has(cx, &ws, MIRA, "Kit", 0);
    assert_has(cx, &ws, KIT, "Mira", 0);
}

#[gpui_kit::test]
fn a_press_puts_each_message_on_the_line_of_its_own_thread_once_and_a_second_press_does_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, mira, kit) = world(cx, "press");
    let (_guard, handle, ws, _clock) = opened;
    let before = (counts(cx, &ws), kept(&store, [&mira, &kit]));

    show_both(cx, handle, &ws, &mira, &kit);
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    // A second press, or a key that is held down, finds no card.
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();

    assert!(!card_is_open(cx, &ws), "the card is done with");
    assert_has(cx, &ws, MIRA, "Kit", 1);
    assert_has(cx, &ws, KIT, "Mira", 1);
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 1, "the Thread of the one that was named first is in front");
    assert_eq!(counts(cx, &ws), before.0, "both Threads were open: none was begun and no agent was started");
    assert_eq!(kept(&store, [&mira, &kit]), before.1, "no tie was made or changed");
    // Nothing was sent: the words wait in the fields, and a press that comes late puts nothing more there.
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    assert_has(cx, &ws, MIRA, "Kit", 1);
    assert_has(cx, &ws, KIT, "Mira", 1);
}

/// The person writes `text` in the field of the Thread of the words, which is empty; what the field says then is read back.
fn write_in_source(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, ws: &Entity<Workspace>, text: &str) -> String {
    let chat = ws.read_with(cx, |ws, _| ws.panes[&SOURCE].chat.clone()).expect("the Thread of the words has a field");
    with(cx, handle, ws, |_, window, cx| chat.update(cx, |chat, cx| chat.add_text(text, window, cx)));
    draft_of(cx, ws, SOURCE)
}

/// What the Thread tells the window when Mira and Kit are both named in the field `draft`: each word where it stands.
fn named_in(draft: &str, mira: &AssistantId, kit: &AssistantId) -> [Handing; 2] {
    let make = |id: &AssistantId, typed: &str| Handing {
        assistant: id.as_str().to_string(),
        words: WORDS.to_string(),
        selection: String::new(),
        files: Vec::new(),
        repeats: Vec::new(),
        typed: typed.to_string(),
        at: draft.find(typed).expect("the name is in the field"),
        draft: draft.to_string(),
    };
    [make(mira, "@Mira"), make(kit, "@Kit")]
}

#[gpui_kit::test]
fn each_name_leaves_the_field_of_the_words_when_its_own_message_is_in_place_and_the_words_stay(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, _store, mira, kit) = world(cx, "field");
    let (_guard, handle, ws, _clock) = opened;
    let written = write_in_source(cx, handle, &ws, &format!("@Mira @Kit {WORDS}"));
    assert_eq!(written, format!("@Mira @Kit {WORDS}"), "the field says what the person wrote");

    let both = named_in(&written, &mira, &kit);
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover_pair(SOURCE, both, window, cx));
    assert_eq!(draft_of(cx, &ws, SOURCE), written, "looking at the card changes nothing in the field");
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();

    assert_eq!(draft_of(cx, &ws, SOURCE).trim(), WORDS, "both names left the field and the words stayed, to be sent or not as the person likes");
    assert_has(cx, &ws, MIRA, "Kit", 1);
    assert_has(cx, &ws, KIT, "Mira", 1);
}

#[gpui_kit::test]
fn the_name_of_the_one_that_got_nothing_stays_in_the_field_and_the_name_of_the_other_goes(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, _store, mira, kit) = world(cx, "field-kept");
    let (_guard, handle, ws, _clock) = opened;
    let written = write_in_source(cx, handle, &ws, &format!("@Mira @Kit {WORDS}"));

    let both = named_in(&written, &mira, &kit);
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover_pair(SOURCE, both, window, cx));
    // Kit's agent is not there any more when the press comes: the program that it talks with was taken off the path.
    found_agents(cx, &ws, &["claude"]);
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();

    assert_eq!(draft_of(cx, &ws, SOURCE), format!("@Kit {WORDS}"), "Mira's name left with her message and Kit's stands where it did, so that it can be named again");
    assert_has(cx, &ws, MIRA, "Kit", 1);
    assert_has(cx, &ws, KIT, "Mira", 0);
}

#[gpui_kit::test]
fn the_return_key_on_the_card_hands_over_to_both_once_and_a_return_on_cancel_to_neither(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, _store, mira, kit) = world(cx, "keys");
    let (_guard, handle, ws, _clock) = opened;

    show_both(cx, handle, &ws, &mira, &kit);
    arrived(cx, handle, "handover-card");
    cx.simulate_keystrokes(handle, "tab");
    cx.simulate_keystrokes(handle, "enter");
    assert!(!card_is_open(cx, &ws), "Return on Cancel leaves the card");
    assert_has(cx, &ws, MIRA, "Kit", 0);
    assert_has(cx, &ws, KIT, "Mira", 0);

    show_both(cx, handle, &ws, &mira, &kit);
    arrived(cx, handle, "handover-card");
    cx.simulate_keystrokes(handle, "enter");
    settle(cx);
    cx.run_until_parked();
    assert!(!card_is_open(cx, &ws));
    assert_has(cx, &ws, MIRA, "Kit", 1);
    assert_has(cx, &ws, KIT, "Mira", 1);
}

#[gpui_kit::test]
fn a_second_that_became_unavailable_is_refused_alone_and_the_first_still_gets_its_message(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, mira, kit) = world(cx, "unavailable");
    let (_guard, handle, ws, _clock) = opened;
    let before = (counts(cx, &ws), kept(&store, [&mira, &kit]));

    show_both(cx, handle, &ws, &mira, &kit);
    // Kit's agent is not there any more when the press comes: the program that it talks with was taken off the path.
    found_agents(cx, &ws, &["claude"]);
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();

    assert!(!card_is_open(cx, &ws), "the card is done with: what could not go is said and is not shown again");
    assert_has(cx, &ws, MIRA, "Kit", 1);
    assert_has(cx, &ws, KIT, "Mira", 0);
    assert_eq!(ws.read_with(cx, |ws, _| ws.active), 1, "the Thread of the one that took it is in front");
    assert_eq!(counts(cx, &ws), before.0, "and no Thread was begun for the one that did not");
    assert_eq!(kept(&store, [&mira, &kit])[0], before.1[0], "the one that took it was not changed by the other's refusal");

    // Recovery: the agent is back and Kit is named again, alone, with the same words: Kit gets them once, and Mira is not handed them a second time.
    found_agents(cx, &ws, &["claude", "codex"]);
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    settle(cx);
    let said = alone(&kit, WORDS);
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(SOURCE, said.clone(), window, cx));
    assert!(card_is_open(cx, &ws), "Kit is shown on a card of its own");
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();
    assert_has(cx, &ws, KIT, "Mira", 1);
    assert_has(cx, &ws, MIRA, "Kit", 1);
}

#[gpui_kit::test]
fn a_second_that_cannot_take_it_when_the_card_is_made_gets_no_card_and_neither_gets_anything(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, mira, kit) = world(cx, "no-card");
    let (_guard, handle, ws, _clock) = opened;
    let before = (counts(cx, &ws), kept(&store, [&mira, &kit]));

    store.archive(&kit, store.read().get(&kit).unwrap().revision).unwrap();
    show_both(cx, handle, &ws, &mira, &kit);
    assert!(!card_is_open(cx, &ws), "no card is made for two where one of them cannot be handed this");
    settle(cx);
    assert_has(cx, &ws, MIRA, "Kit", 0);
    assert_has(cx, &ws, KIT, "Mira", 0);
    assert_eq!(counts(cx, &ws), before.0);
    assert_eq!(kept(&store, [&mira, &kit])[0], before.1[0]);

    // The same assistant twice is one recipient and not two, and a card of two is for one parcel: neither is a card.
    let [first, second] = named(&mira, &kit, WORDS);
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover_pair(SOURCE, [first.clone(), first.clone()], window, cx));
    assert!(!card_is_open(cx, &ws), "one assistant named twice is no pair");
    store.restore(&kit, store.read().get(&kit).unwrap().revision, None).unwrap();
    let other_words = Handing { words: "something else".to_string(), ..second.clone() };
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover_pair(SOURCE, [first.clone(), other_words.clone()], window, cx));
    assert!(!card_is_open(cx, &ws), "two parcels that differ are no card of one");
    with(cx, handle, &ws, |ws, window, cx| ws.show_handover_pair(SOURCE, [first.clone(), second.clone()], window, cx));
    assert!(card_is_open(cx, &ws), "and what is as it should be shows the card");
}

#[gpui_kit::test]
fn a_second_that_was_changed_meanwhile_is_shown_again_alone_while_the_first_gets_its_message(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, mira, kit) = world(cx, "changed");
    let (_guard, handle, ws, _clock) = opened;

    show_both(cx, handle, &ws, &mira, &kit);
    store.rename(&kit, "Kat", store.read().get(&kit).unwrap().revision).unwrap();
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();

    assert_has(cx, &ws, MIRA, "Kit", 1);
    assert_has(cx, &ws, KIT, "Mira", 0);
    let now = ws.read_with(cx, |ws, _| ws.assistants.handing.as_ref().map(|card| (card.changed, card.also.is_some(), card.preview.cover.name.clone())));
    assert_eq!(now, Some((true, false, "Kat".to_string())), "the card is back for the one that changed, alone, as it is now, and says that it changed");
    // Looked at again, a press hands it over, and the first is not handed anything a second time.
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();
    assert!(!card_is_open(cx, &ws));
    assert_has(cx, &ws, KIT, "Mira", 1);
    assert_has(cx, &ws, MIRA, "Kit", 1);
}

#[gpui_kit::test]
fn leaving_the_card_hands_nothing_to_either_and_what_interrupts_it_is_recovered_from(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store, mira, kit) = world(cx, "leave");
    let (_guard, handle, ws, _clock) = opened;
    let before = (counts(cx, &ws), ws.read_with(cx, |ws, _| ws.active), kept(&store, [&mira, &kit]));

    // Cancel, a click away and Escape all come to `leave_handover_card`: the window is as it was.
    show_both(cx, handle, &ws, &mira, &kit);
    with(cx, handle, &ws, |ws, window, cx| ws.leave_handover_card(window, cx));
    assert!(!card_is_open(cx, &ws));
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    assert_has(cx, &ws, MIRA, "Kit", 0);
    assert_has(cx, &ws, KIT, "Mira", 0);
    assert_eq!((counts(cx, &ws), ws.read_with(cx, |ws, _| ws.active), kept(&store, [&mira, &kit])), before, "nothing moved");

    // The window was turned to another Computer while the card stood: the press finds neither assistant's Project and hands nothing over.
    show_both(cx, handle, &ws, &mira, &kit);
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = Some("far".to_string())));
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();
    assert!(!card_is_open(cx, &ws), "the card is gone and is not left half-handed");
    assert_has(cx, &ws, MIRA, "Kit", 0);
    assert_has(cx, &ws, KIT, "Mira", 0);
    assert_eq!((counts(cx, &ws), kept(&store, [&mira, &kit])), (before.0, before.2), "and nothing was handed or tied");

    // Back where it was, the same names show the card again and a press hands each its message once.
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = None));
    show_both(cx, handle, &ws, &mira, &kit);
    assert!(card_is_open(cx, &ws));
    with(cx, handle, &ws, |ws, window, cx| ws.confirm_handover(window, cx));
    settle(cx);
    cx.run_until_parked();
    assert_has(cx, &ws, MIRA, "Kit", 1);
    assert_has(cx, &ws, KIT, "Mira", 1);
}
