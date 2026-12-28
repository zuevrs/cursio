//! What the first message of a new conversation with a helper tells it of what its person decided for it (`assistant_told.rs`), as a window does it from the press on the helper to the words said in
//! its Thread. A helper that works with no Project works in a folder of its own that Cursio made for it (`assistants::store::is_home`): the rules kept for that folder are told with the first message
//! of a conversation with THAT helper, in THAT folder, once, and not after they were taken away; the card that keeps them does not name the folder by its leaf. Every Thread is a stand-in pane
//! whose program was told what an agent tells: no agent runs, the decisions and the helpers are kept in files of the test's own, and what the Thread told the agent is read from `ChatView::said_so`.
//! What the words are is what `Book::context` says of the decisions, and the marks are what `Memory::given` writes; the wording of neither is pinned here.

use super::assistant_notes::View;
use super::assistants_tests::{changed, found_agents, project_folder, scene, tie, with};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistant_memory::context::{Context as Words, Use};
use crate::assistant_memory::id::DecisionId;
use crate::assistant_memory::scope::Anchor;
use crate::assistant_memory::store::Memory;
use crate::assistants::id::{AssistantId, BindingId, ProjectId};
use crate::assistants::store::{Store, is_home};
use crate::chat::{Event, Input};
use crate::chat_ui::ChatView;
use crate::open_door::Said;
use crate::projects::Recents;
use crate::testkit::assistants::{of_project, personal};
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

mod persona_injection;
mod proposals;
mod twice_held;

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const TAB: PaneId = 9795;
const OTHER: PaneId = 9796;

/// A helper that works in a folder of its own, and the Thread that its press opened.
struct Helper {
    id: AssistantId,
    name: String,
    root: String,
    project: ProjectId,
    pane: PaneId,
}

/// The decisions of this test, kept in a file of its own that the window is told to use.
fn kept_in(cx: &mut TestAppContext, ws: &Entity<Workspace>, tag: &str) -> Memory {
    let dir = crate::testkit::scratch::fresh(&format!("told-memory-{tag}"));
    let memory = Memory::at(crate::assistant_memory::file::place_in(&dir)).with_clock(|| 1_000);
    cx.update(|cx| ws.update(cx, |ws, _| ws.assistants.notes.memory = memory.clone()));
    memory
}

/// The helper `name`, made with no Project and pressed where the window lists none: Cursio makes a folder of its own for it, allows it there alone and opens its Thread. Its agent has not said
/// which conversation it is yet.
fn begun(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, store: &Store, name: &str) -> Helper {
    let id = store.create(personal(name)).expect("made");
    changed(cx, ws);
    let said = with(cx, handle, ws, |ws, window, cx| ws.talk_to_assistant(id.as_str(), window, cx));
    assert!(matches!(said, Said::Opened), "its Thread opens");
    let pane = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("a tab is in front");
    let one = store.read().get(&id).cloned().expect("kept");
    assert_eq!(one.allowed.len(), 1, "allowed in one place: {:?}", one.allowed);
    let own = one.allowed[0].clone();
    assert!(is_home(&own.root), "and that is a folder of its own, no Project of the person's: {}", own.root);
    Helper { id, name: name.to_string(), root: own.root, project: own.project, pane }
}

/// The agent of the Thread says which conversation it is: the helper is tied to it, as the window ties it.
fn names_the_conversation(cx: &mut TestAppContext, ws: &Entity<Workspace>, helper: &Helper, session: &str) {
    let terminal = cx.update(|cx| ws.read(cx).panes[&helper.pane].terminal.clone());
    let events = [Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: helper.root.clone(), ready: true, session: Some(session.to_string()) }];
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&events, cx)));
    cx.run_until_parked();
}

/// A decision that the person said yes to for the helper in its folder, as the card keeps it.
fn keep(store: &Store, memory: &Memory, helper: &Helper, words: &str) -> DecisionId {
    let at = Anchor::check(&store.read(), &helper.id, &helper.project).expect("the helper is allowed in its folder");
    memory.change(|book, moment| book.save(&at, words, None, moment)).expect("kept")
}

/// What the decisions come to as words for this helper's work in its folder with Claude, for the conversation `key`: what `Book::context` says, and nothing else is told.
fn words_for(store: &Store, memory: &Memory, helper: &Helper, key: &str) -> Words {
    let using = Use { assistant: &helper.id, project: &helper.project, host: "", agent: "claude", account: "", key, binding: None };
    memory.read().context(&store.read(), &using)
}

/// The tie of the conversation `session` of the helper, as the file of the helpers keeps it.
fn tie_of(store: &Store, helper: &Helper, session: &str) -> BindingId {
    let kept = store.read();
    let one = kept.get(&helper.id).expect("kept");
    one.bindings.iter().find(|binding| binding.is_active() && binding.conversation.as_deref() == Some(session)).map(|binding| binding.id.clone()).expect("tied to that conversation")
}

/// The same helper, in the Thread `pane`.
fn in_pane(helper: &Helper, pane: PaneId) -> Helper {
    Helper { id: helper.id.clone(), name: helper.name.clone(), root: helper.root.clone(), project: helper.project.clone(), pane }
}

/// The Thread of the helper is in front and drawn, as it is when a person says something in it.
fn in_front(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, helper: &Helper) {
    let at = ws.read_with(cx, |ws, _| ws.tabs.iter().position(|tab| tab.root.leaves().contains(&helper.pane))).expect("the Thread has its tab");
    with(cx, handle, ws, |ws, window, cx| ws.select_tab_at(at, window, cx));
    settle(cx, handle);
}

/// What the Thread of the helper tells its agent when the person says `words` in it: the words of each message that went. Frames are drawn after, as they are in the window.
fn says(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, helper: &Helper, words: &str) -> Vec<String> {
    in_front(cx, handle, ws, helper);
    let chat = cx.update(|cx| {
        let ws = ws.read(cx);
        let chat = ws.panes[&helper.pane].chat.clone().expect("the Thread's view");
        let store = ws.assistants.store.clone();
        chat.update(cx, |chat, _| chat.use_assistant_store(store));
        chat
    });
    ChatView::forget_told();
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text(words, window, cx))).expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| chat.update(cx, |chat, cx| chat.send_written(window, cx))).expect("the window is open");
    // The stand-in link has no transcript producer. Model the matching
    // user row explicitly, separately from enqueueing the request.
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&helper.pane].terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.sends_mut().confirm_standing_for_test();
            cx.notify();
        });
    });
    cx.run_until_parked();
    settle(cx, handle);
    settle(cx, handle);
    ChatView::said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// The note of the helper `name` with `rules` in it, in front of `words`, as the agent is given it.
fn told(name: &str, rules: &str, words: &str) -> String {
    format!("{}\n\n{words}", crate::acp::standing_note_with(name, "reviews diffs", rules))
}

/// The helper's card is open, and the person takes the decision `id` away from it.
fn removes(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, memory: &Memory, helper: &Helper, id: &DecisionId) {
    let revision = memory.read().get(id).map(|one| one.revision).expect("the decision is kept");
    let (card, id) = (helper.id.clone(), id.clone());
    with(cx, handle, ws, move |ws, window, cx| {
        ws.open_assistant_notes(card, View::Decisions, window, cx);
        ws.notes_remove(id, revision, cx);
    });
    cx.run_until_parked();
}

/// The window has no Project to list, the agent that a person would have is there, nothing is started, and the stand-ins send what they are given.
struct Stage {
    handle: AnyWindowHandle,
    ws: Entity<Workspace>,
    store: Store,
    memory: Memory,
    /// What the test holds while it runs, put away in the order in which a test puts away its own, after the window's model and last of the test's own: the clock first, the program lookup last.
    _holds: Vec<Box<dyn std::any::Any>>,
}

fn stage(cx: &mut TestAppContext, tag: &str, tabs: &[(PaneId, &str)]) -> Stage {
    let no_path = NoProgramsOnPath::new();
    let link = crate::terminal::pretend_link_up();
    let drafts = crate::testkit::scrollsave::use_test_draft_dir(&format!("told-{tag}"));
    let (opened, store) = scene(cx, &format!("told-{tag}"), tabs);
    let (guard, handle, ws, clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(&[])));
    let memory = kept_in(cx, &ws, tag);
    let holds: Vec<Box<dyn std::any::Any>> = vec![Box::new(clock), Box::new(guard), Box::new(drafts), Box::new(link), Box::new(no_path)];
    Stage { handle, ws, store, memory, _holds: holds }
}

#[gpui_kit::test]
fn the_first_message_in_a_helpers_folder_of_its_own_carries_the_rules_kept_there_for_that_helper_alone_and_goes_once(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "first", &[(TAB, "one")]);
    let mira = begun(cx, handle, &ws, &store, "Mira");
    let wren = begun(cx, handle, &ws, &store, "Wren");
    keep(&store, &memory, &mira, "Keep the answers under ten lines");
    keep(&store, &memory, &mira, "Name the file in every answer");
    keep(&store, &memory, &wren, "Answer in French");

    // Before its agent has said which conversation it is, the Thread already knows what it would be told: the rules of its helper and of the folder it was begun in.
    let waiting = ws.read_with(cx, |ws, cx| ws.standing_of(mira.pane, cx)).expect("the Thread that was begun for Mira is hers");
    let rules = words_for(&store, &memory, &mira, "");
    assert_eq!(rules.items.len(), 2, "both of Mira's rules are to be told to a conversation that was told nothing: {rules:?}");
    assert_eq!(waiting.note, crate::acp::standing_note_with("Mira", "reviews diffs", &rules.text), "and the note says them, as `Book::context` words them");
    assert!(!waiting.note.contains("French"), "and none of the other helper's");

    names_the_conversation(cx, &ws, &mira, "conv-told-mira");
    names_the_conversation(cx, &ws, &wren, "conv-told-wren");
    changed(cx, &ws);

    let first = says(cx, handle, &ws, &mira, "check the parser");
    assert_eq!(first, [told("Mira", &rules.text, "check the parser")], "the first message is the note with her rules, and the person's words after it");
    assert_eq!(crate::acp::after_the_note(&first[0]), Some("check the parser"));
    let next = says(cx, handle, &ws, &mira, "and the lexer");
    assert_eq!(next, ["and the lexer"], "the next one goes as it is: they were told once");

    // The other helper's Thread is told its own, and none of Mira's.
    let wren_rules = words_for(&store, &memory, &wren, "");
    assert_eq!(wren_rules.items.len(), 1);
    let said = says(cx, handle, &ws, &wren, "traduis");
    assert_eq!(said, [told("Wren", &wren_rules.text, "traduis")]);
    assert!(said[0].contains("French") && !said[0].contains("ten lines") && !said[0].contains("Name the file"), "{said:?}");
    assert!(!first[0].contains("French"), "and Mira's was not told Wren's: {first:?}");
}

#[gpui_kit::test]
fn a_late_receipt_cannot_mark_rules_as_read_by_a_replacement_conversation(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "late-receipt", &[(TAB, "one")]);
    let mira = begun(cx, handle, &ws, &store, "Mira");
    keep(&store, &memory, &mira, "Keep the answers under ten lines");
    names_the_conversation(cx, &ws, &mira, "conv-before");
    changed(cx, &ws);
    let receipt = ws.read_with(cx, |ws, cx| ws.standing_of(mira.pane, cx)).unwrap().told.unwrap();

    store.close_binding(&mira.id, &tie_of(&store, &mira, "conv-before")).expect("closed");
    tie(&store, &mira.id, std::path::Path::new(&mira.root), "claude", "conv-after");
    names_the_conversation(cx, &ws, &mira, "conv-after");
    changed(cx, &ws);
    let next = tie_of(&store, &mira, "conv-after");
    ws.read_with(cx, |ws, cx| ws.standing_sent(mira.pane, &receipt, cx));
    assert_eq!(words_for(&store, &memory, &mira, next.as_str()).items.len(), 1, "the new conversation still needs the rule");

    let current = ws.read_with(cx, |ws, cx| ws.standing_of(mira.pane, cx)).unwrap().told.unwrap();
    ws.read_with(cx, |ws, cx| ws.standing_sent(mira.pane, &current, cx));
    assert!(words_for(&store, &memory, &mira, next.as_str()).items.is_empty(), "its own receipt counts");
}

#[gpui_kit::test]
fn what_a_message_told_is_marked_for_its_conversation_alone_and_a_changed_rule_is_the_one_told_next(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "marks", &[(TAB, "one")]);
    let mira = begun(cx, handle, &ws, &store, "Mira");
    let rule = keep(&store, &memory, &mira, "Keep the answers under ten lines");
    names_the_conversation(cx, &ws, &mira, "conv-marks-a");
    changed(cx, &ws);
    let binding = tie_of(&store, &mira, "conv-marks-a").as_str().to_string();
    assert_eq!(words_for(&store, &memory, &mira, &binding).items.len(), 1, "nothing was told to this conversation yet");

    let first = says(cx, handle, &ws, &mira, "check the parser");
    assert_eq!(first.len(), 1, "{first:?}");
    let after = words_for(&store, &memory, &mira, &binding);
    assert_eq!((after.items.len(), after.already), (0, 1), "the message took the rule: it is marked as told to this conversation");
    assert_eq!(words_for(&store, &memory, &mira, "another-conversation").items.len(), 1, "and to no other");

    // The person rewords it. The conversation that was told the old words is told the new ones, and only those, when it is told again.
    let revision = memory.read().get(&rule).map(|one| one.revision).expect("kept");
    memory.change(|book, moment| book.edit(&Anchor::check(&store.read(), &mira.id, &mira.project).expect("allowed"), &rule, revision, "Keep the answers under five lines", moment)).expect("reworded");
    let again = words_for(&store, &memory, &mira, &binding);
    assert_eq!(again.items.len(), 1, "the new words are not what it was told: {again:?}");
    assert!(again.text.contains("five lines") && !again.text.contains("ten lines"));
}

#[gpui_kit::test]
fn a_rule_taken_away_before_the_first_message_is_not_in_it_whether_one_is_removed_or_all_are_cleared(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "away", &[(TAB, "one")]);
    let wren = begun(cx, handle, &ws, &store, "Wren");
    let ines = begun(cx, handle, &ws, &store, "Ines");
    let french = keep(&store, &memory, &wren, "Answer in French");
    keep(&store, &memory, &wren, "Sign every answer with a W");
    keep(&store, &memory, &ines, "Reply in a haiku");
    names_the_conversation(cx, &ws, &wren, "conv-away-wren");
    names_the_conversation(cx, &ws, &ines, "conv-away-ines");
    changed(cx, &ws);
    // The Threads were drawn once with the rules in them: what is taken away now was seen by the Thread already.
    in_front(cx, handle, &ws, &wren);
    in_front(cx, handle, &ws, &ines);

    // One rule of Wren's is removed on the card, and all of Ines's are cleared with the second press of `Clear all`.
    removes(cx, handle, &ws, &memory, &wren, &french);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.open_assistant_notes(ines.id.clone(), View::Decisions, window, cx);
        ws.notes_clear(cx);
        ws.notes_clear(cx);
    });
    cx.run_until_parked();
    assert!(memory.read().of(&ines.id, &ines.project).next().is_none(), "nothing is kept for Ines now");

    let left = words_for(&store, &memory, &wren, "");
    assert_eq!(left.items.len(), 1, "one rule of Wren's is left: {left:?}");
    let said = says(cx, handle, &ws, &wren, "traduis");
    assert_eq!(said, [told("Wren", &left.text, "traduis")], "the Thread that looked before the removal tells what is kept now");
    assert!(!said[0].contains("French") && said[0].contains("Sign every answer"), "{said:?}");

    let said = says(cx, handle, &ws, &ines, "write a poem");
    assert_eq!(said, [told("Ines", "", "write a poem")], "with none kept, the note says who she is and nothing is added to it");
}

#[gpui_kit::test]
fn a_new_conversation_with_the_helper_is_told_the_rules_kept_by_then_and_not_one_taken_away_since_the_last(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "again", &[(TAB, "one")]);
    let mira = begun(cx, handle, &ws, &store, "Mira");
    keep(&store, &memory, &mira, "Keep the answers under ten lines");
    let file = keep(&store, &memory, &mira, "Name the file in every answer");
    names_the_conversation(cx, &ws, &mira, "conv-again-a");
    changed(cx, &ws);
    let both = words_for(&store, &memory, &mira, "");
    let first = says(cx, handle, &ws, &mira, "check the parser");
    assert_eq!(first, [told("Mira", &both.text, "check the parser")], "the first conversation is told both rules with its first message");
    let old = tie_of(&store, &mira, "conv-again-a").as_str().to_string();

    // That conversation is over, its tie is closed, and the person takes one rule away. Pressing the helper begins a new conversation.
    store.close_binding(&mira.id, &tie_of(&store, &mira, "conv-again-a")).expect("closed");
    changed(cx, &ws);
    removes(cx, handle, &ws, &memory, &mira, &file);
    let said = with(cx, handle, &ws, |ws, window, cx| ws.talk_to_assistant(mira.id.as_str(), window, cx));
    assert!(matches!(said, Said::Opened), "its Thread opens");
    let pane = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("a tab is in front");
    assert_ne!(pane, mira.pane, "a Thread of its own, not the old one");
    let again = in_pane(&mira, pane);
    names_the_conversation(cx, &ws, &again, "conv-again-b");
    changed(cx, &ws);

    let left = words_for(&store, &memory, &mira, "");
    assert_eq!(left.items.len(), 1, "one rule is kept now: {left:?}");
    let second = says(cx, handle, &ws, &again, "now the lexer");
    assert_eq!(second, [told("Mira", &left.text, "now the lexer")], "the new conversation is told the rule that is kept, with its first message");
    assert!(second[0].contains("ten lines") && !second[0].contains("Name the file"), "and not the one that was taken away: {second:?}");

    // What each was told is marked for it alone.
    let new = tie_of(&store, &mira, "conv-again-b").as_str().to_string();
    assert_ne!(old, new);
    assert_eq!(words_for(&store, &memory, &mira, &old).already, 1, "the first conversation keeps its mark of the rule that is still kept");
    assert_eq!(words_for(&store, &memory, &mira, &new).already, 1, "and the new one has its own mark of the rule that it was told");
}

#[gpui_kit::test]
fn the_rules_of_a_folder_are_told_to_the_helpers_thread_in_that_folder_and_in_no_other_of_hers(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "folders", &[(TAB, "one"), (OTHER, "two")]);
    let mira = begun(cx, handle, &ws, &store, "Mira");
    // She is allowed in a Project of the person's as well.
    let project = project_folder("told-folders");
    let revision = store.read().get(&mira.id).map(|one| one.revision).expect("kept");
    let allowed = store.allow_folder(&mira.id, revision, &project).expect("allowed in the Project");
    let there = Helper { id: mira.id.clone(), name: mira.name.clone(), root: allowed.root.clone(), project: allowed.project.clone(), pane: OTHER };
    keep(&store, &memory, &mira, "Keep the answers under ten lines");
    keep(&store, &memory, &there, "Use the linter of the Project");
    names_the_conversation(cx, &ws, &mira, "conv-folders-home");
    // The other Thread is her conversation in the Project, as the window ties it.
    tie(&store, &mira.id, &project, "claude", "conv-folders-project");
    super::assistants_tests::claude_thread(cx, &ws, OTHER, &project, "conv-folders-project", crate::wire::AgentState::Done);
    changed(cx, &ws);

    let in_home = ws.read_with(cx, |ws, cx| ws.standing_of(mira.pane, cx)).expect("her Thread in her folder of its own").note;
    let in_project = ws.read_with(cx, |ws, cx| ws.standing_of(OTHER, cx)).expect("her Thread in the Project").note;
    assert!(in_home.contains("ten lines") && !in_home.contains("linter"), "{in_home}");
    assert!(in_project.contains("linter") && !in_project.contains("ten lines"), "{in_project}");
}

#[gpui_kit::test]
fn a_helper_that_was_put_away_is_told_nothing_and_a_thread_that_is_no_helpers_is_told_nothing(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory } = stage(cx, "away-helper", &[(TAB, "one")]);
    let mira = begun(cx, handle, &ws, &store, "Mira");
    keep(&store, &memory, &mira, "Keep the answers under ten lines");
    names_the_conversation(cx, &ws, &mira, "conv-put-away");
    changed(cx, &ws);
    assert!(ws.read_with(cx, |ws, cx| ws.standing_of(mira.pane, cx)).is_some_and(|made| made.told.is_some()), "her Thread is told her rule");
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = Some("far".to_string())));
    assert!(ws.read_with(cx, |ws, cx| ws.standing_of(mira.pane, cx)).is_none(), "a window of another Computer has no helpers to be with");
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = None));
    let revision = store.read().get(&mira.id).map(|one| one.revision).expect("kept");
    store.archive(&mira.id, revision).expect("put away");
    changed(cx, &ws);
    assert!(ws.read_with(cx, |ws, cx| ws.standing_of(mira.pane, cx)).is_none(), "a helper that is put away is nobody's Thread: nothing of it is told");
    assert!(words_for(&store, &memory, &mira, "").text.is_empty(), "and the words that the decisions make for it are none");
}

#[gpui_kit::test]
fn the_card_of_a_helper_in_its_own_folder_does_not_name_it_by_its_folder_and_a_project_is_named_as_before(cx: &mut TestAppContext) {
    let Stage { _holds, handle, ws, store, memory: _memory } = stage(cx, "card", &[(TAB, "one")]);
    let mira = begun(cx, handle, &ws, &store, "Mira");
    let root = project_folder("told-card");
    let ada = store.create(of_project("Ada", &root.to_string_lossy())).expect("made");
    changed(cx, &ws);

    let look = |cx: &mut TestAppContext, id: &AssistantId| {
        let id = id.clone();
        with(cx, handle, &ws, move |ws, window, cx| ws.open_assistant_notes(id, View::Decisions, window, cx));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref().map(|card| (card.in_its_own_folder(), card.place_names())))
    };
    let (own, names) = look(cx, &mira.id).expect("the card is open");
    assert!(own, "the place it shows is the folder of its own");
    assert_eq!(names.len(), 1);
    let leaf = std::path::Path::new(&mira.root).file_name().map(|leaf| leaf.to_string_lossy().to_string()).expect("a leaf");
    assert_eq!(leaf, "Mira", "the folder of its own is called by the helper's name");
    assert_ne!(names[0], leaf, "and the chip does not call it by that name, which is no Project's");

    let (own, names) = look(cx, &ada).expect("the card is open");
    assert!(!own, "a Project of the person's is not the folder of its own");
    let label = ws.read_with(cx, |ws, _| ws.config.project_label(&root));
    assert_eq!(names, [label], "and it is named by its folder, as it was");
}
