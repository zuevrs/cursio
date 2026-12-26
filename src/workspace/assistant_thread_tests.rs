//! The Thread of an assistant, as a person finds it after making one or coming back (his A1592): it says whose it is and where it works, and an assistant that is made from a window whose only
//! tab was made for nothing yet takes that tab's place and leaves no empty one beside it; a tab with words written in it is never taken, and neither is another assistant's Thread. A real window of GPUI's test platform with stand-in
//! panes: no agent is started (`NoProgramsOnPath`), and what is read is what the window decides and keeps.

use super::assistants_tests::{changed, counts, found_agents, claude_thread, pane_says, project_folder, scene, tie, with};
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistants::record::Draft;
use crate::open_door::Said;
use crate::projects::Recents;
use crate::testkit::assistants::{of_project, personal, seat};
use crate::wire::AgentState;
use gpui_kit::TestAppContext;

// Numbers that no other test gives a pane.
const BLANK: PaneId = 9771;
const HELD: PaneId = 9772;
const TALKED: PaneId = 9773;
const PLAIN: PaneId = 9774;

/// The pane `pane` is a Thread of an agent that is ready and has said nothing, in the folder `cwd`: what a tab that was made for nothing yet is.
fn begin_blank_thread(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, cwd: &std::path::Path) {
    let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
    let cwd = cwd.to_path_buf();
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(cwd.clone());
            terminal.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "Claude".into(), cwd: cwd.to_string_lossy().into_owned(), ready: true, session: Some(format!("blank-{pane}")) },
                ],
                cx,
            );
        })
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_thread_tied_to_an_assistant_names_it_and_its_project_and_no_other_thread_does(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "addressee", &[(BLANK, "one"), (HELD, "two")]);
    let (_guard, _handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("addressee");
    let root_text = root.to_string_lossy().to_string();
    let id = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root_text) }).expect("made");
    tie(&store, &id, &root, "claude", "conv-addressee");
    claude_thread(cx, &ws, HELD, &root, "conv-addressee", AgentState::Done);
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&HELD].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone()));
    });
    changed(cx, &ws);
    let told = ws.read_with(cx, |ws, cx| ws.addressee_of(HELD, cx));
    let one = told.expect("the Thread that holds Mira's conversation is hers");
    assert_eq!(one.name, "Mira", "it says whose it is");
    assert_eq!(one.role.as_deref(), Some("reviews diffs"), "and what it is for, as its person wrote it");
    assert!(one.project.is_some(), "and where it works");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.addressee_of(BLANK, cx)), None, "a Thread that holds no assistant's conversation is nobody's");
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = Some("far".to_string())));
    assert_eq!(ws.read_with(cx, |ws, cx| ws.addressee_of(HELD, cx)), None, "and a window of another Computer has no assistants to be with");
}

#[gpui_kit::test]
fn two_assistants_of_one_agent_with_two_roles_are_each_told_their_own_name_and_role_in_their_own_thread(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "standing", &[(BLANK, "one"), (HELD, "two"), (TALKED, "three")]);
    let (_guard, _handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("standing");
    let root_text = root.to_string_lossy().to_string();
    let mira = store.create(Draft { talks: seat("claude"), role: "reviews diffs".into(), ..of_project("Mira", &root_text) }).expect("made");
    let wren = store.create(Draft { talks: seat("claude"), role: "writes the changelog".into(), ..of_project("Wren", &root_text) }).expect("made");
    tie(&store, &mira, &root, "claude", "conv-standing-mira");
    tie(&store, &wren, &root, "claude", "conv-standing-wren");
    claude_thread(cx, &ws, HELD, &root, "conv-standing-mira", AgentState::Done);
    claude_thread(cx, &ws, TALKED, &root, "conv-standing-wren", AgentState::Done);
    for pane in [HELD, TALKED] {
        let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone())));
    }
    changed(cx, &ws);
    let told = |cx: &mut TestAppContext, pane: PaneId| ws.read_with(cx, |ws, cx| ws.standing_of(pane, cx).map(|made| made.note));
    assert_eq!(told(cx, HELD), Some(crate::acp::standing_note_with("Mira", "reviews diffs", "")), "the Thread of Mira is told hers");
    assert_eq!(told(cx, TALKED), Some(crate::acp::standing_note_with("Wren", "writes the changelog", "")), "and the Thread of the other assistant of the same agent is told its own");
    assert_eq!(told(cx, BLANK), None, "a Thread that holds no assistant's conversation is told nothing");
    for (pane, expected) in [(HELD, "Mira"), (TALKED, "Wren")] {
        let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.seed_chat_meta("Claude Code".into(), root_text.clone(), cx)));
        // The shared tab fixture assigns a manual title. Remove it to exercise the provider fallback.
        cx.update(|cx| ws.update(cx, |ws, _| {
            let ix = ws.tab_of_pane(pane).unwrap();
            ws.tabs[ix].name = None;
            let _ = ws.assistants_seen();
        }));
        let label = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.tab_label(ws.tab_of_pane(pane).unwrap(), cx).0);
        assert_eq!(label(cx), expected);
        cx.update(|cx| ws.update(cx, |ws, _| {
            let ix = ws.tab_of_pane(pane).unwrap();
            ws.tabs[ix].name = Some("Review".into());
        }));
        assert_eq!(label(cx), "Review");
    }
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = Some("far".to_string())));
    assert_eq!(told(cx, HELD), None, "and a window of another Computer has no assistants to be with");
}

#[gpui_kit::test]
fn an_assistant_made_from_the_only_empty_tab_takes_its_place_and_a_tab_with_a_draft_stays(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "blank-tab", &[(BLANK, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("assistants-blank-tab");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&root))));
    begin_blank_thread(cx, &ws, BLANK, &root);
    assert_eq!(counts(cx, &ws), (1, 1), "one tab that nobody has used");

    let make = |cx: &mut TestAppContext, name: &str| {
        with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
        let name = name.to_string();
        with(cx, handle, &ws, |ws, window, cx| {
            let field = ws.assistants.sheet.as_ref().expect("the sheet is open").name.clone();
            field.update(cx, |field, cx| field.type_text(&name, window, cx));
        });
        cx.run_until_parked();
        with(cx, handle, &ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    };
    make(cx, "Mira");
    assert!(store.read().active().any(|one| one.name == "Mira"), "Mira is made");
    assert_eq!(counts(cx, &ws), (1, 1), "its Thread opened in the place of the empty tab: no second tab is left beside it");
    let (named, in_front) = ws.read_with(cx, |ws, cx| (ws.tabs.first().and_then(|tab| tab.name.clone()), ws.assistant_in_front(cx)));
    // MENDED TO THE NEW FACT: the tab was called `Mira`, which said the assistant twice (her row above the list and the tab under it). It is called as any Thread is, and what says that it is hers is
    // that the Thread in front is hers.
    assert_eq!(named, None, "the tab that is left has no name of its own");
    assert!(in_front.is_some(), "and its Thread, which is hers, has the keyboard");

    // The Thread of an assistant was opened on purpose, even before a word is said in it: the next assistant's Thread opens beside it.
    let before = counts(cx, &ws);
    make(cx, "Kit");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "an assistant's Thread that has said nothing is not taken: the new Thread has a tab of its own");

    // A Thread of any other kind in which something was written is somebody's too.
    let plain = [
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude Code".into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some("plain-draft".to_string()) },
    ];
    with(cx, handle, &ws, |ws, window, cx| {
        ws.thread_for_test(PLAIN, &plain, window, cx);
        let last = ws.tabs.len() - 1;
        ws.select_tab_at(last, window, cx);
    });
    let chat = ws.read_with(cx, |ws, _| ws.panes[&PLAIN].chat.clone()).expect("the pane is a Thread");
    with(cx, handle, &ws, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx)));
    let before = counts(cx, &ws);
    make(cx, "Lee");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "a tab with words in it is not taken: the new Thread has a tab of its own");
}

#[gpui_kit::test]
fn the_page_of_a_thread_that_has_not_said_its_conversation_lists_that_thread_and_a_press_on_the_row_goes_on_into_it(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "open-row", &[(BLANK, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let mira = store.create(personal("Mira")).expect("made");
    // A personal assistant without a folder asks for one before it opens. Start with the folder the creation sheet gives it.
    assert_eq!(crate::assistants::sheet::settle_home(&store, &mira), Ok(true));
    changed(cx, &ws);
    let said = with(cx, handle, &ws, |ws, window, cx| ws.talk_to_assistant(mira.as_str(), window, cx));
    assert!(matches!(said, Said::Opened), "its Thread opens: {said:?}");
    let pane = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("its Thread is in front");

    // Its agent has said nothing, so no tie names its conversation: the Thread that is open is the one row of the page, and the page does not say that there is none.
    let space = ws.read_with(cx, |ws, cx| ws.space_of(pane, true, cx)).and_then(|given| given.space).expect("the Thread of an assistant has a page");
    assert_eq!(space.chats.len(), 1, "{:?}", space.chats);
    assert!(space.chats[0].here && space.chats[0].binding.is_empty() && !space.chats[0].retired, "it is this Thread, and it has no tie yet: {:?}", space.chats[0]);

    // A press on that row is the way into the Thread, where the person was on the page.
    with(cx, handle, &ws, |ws, window, cx| ws.assistant_space_acted(pane, crate::chat_ui::SpaceAct::Open(crate::assistant_space::Go::Conversation(String::new())), window, cx));
    let kept = ws.read_with(cx, |ws, _| ws.assistants.views.borrow().get(&mira));
    assert!(kept.is_some_and(|view| view.away), "the person went on into the Thread: {kept:?}");
}

#[gpui_kit::test]
fn a_conversation_with_the_thread_of_an_assistant_is_with_the_assistant_by_name(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "voice-name", &[(BLANK, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("voice-name");
    let root_text = root.to_string_lossy().to_string();
    let id = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root_text) }).expect("made");
    tie(&store, &id, &root, "claude", "conv-voice");
    let hello = |session: &str| {
        [
            crate::chat::Event::Reset,
            crate::chat::Event::Hello { who: "Claude Code".into(), cwd: root_text.clone(), ready: true, session: Some(session.to_string()) },
        ]
    };
    let (hers, nobodys) = (hello("conv-voice"), hello("conv-plain"));
    with(cx, handle, &ws, |ws, window, cx| ws.thread_for_test(TALKED, &hers, window, cx));
    with(cx, handle, &ws, |ws, window, cx| ws.thread_for_test(PLAIN, &nobodys, window, cx));
    pane_says(cx, &ws, TALKED, "conv-voice", AgentState::Done);
    pane_says(cx, &ws, PLAIN, "conv-plain", AgentState::Done);
    changed(cx, &ws);
    let hers = ws.read_with(cx, |ws, cx| ws.voice_target(TALKED, cx)).expect("a conversation can be held with it");
    assert_eq!(hers.agent, "Mira", "the conversation is with the assistant, and the strip says its name");
    assert!(hers.thread.is_empty(), "the Thread has no name of its own beside it: {:?}", hers.thread);
    let plain = ws.read_with(cx, |ws, cx| ws.voice_target(PLAIN, cx)).expect("and with the Thread that is nobody's");
    assert_eq!(plain.agent, "Claude Code", "a Thread that is no assistant's is the agent's, as it always was");
    assert!(!plain.thread.is_empty(), "and has the name that tells it from another");
}

#[gpui_kit::test]
fn the_thread_of_an_assistant_is_told_whose_work_it_is_before_it_reads_its_words_and_no_other_thread_is(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "draft-scope", &[(BLANK, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("draft-scope");
    let root_text = root.to_string_lossy().to_string();
    let id = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root_text) }).expect("made");
    tie(&store, &id, &root, "claude", "conv-scope");
    changed(cx, &ws);
    let hello = |session: &str| {
        [
            crate::chat::Event::Reset,
            crate::chat::Event::Hello { who: "Claude Code".into(), cwd: root_text.clone(), ready: true, session: Some(session.to_string()) },
        ]
    };
    let (hers, nobodys) = (hello("conv-scope"), hello("conv-plain"));
    with(cx, handle, &ws, |ws, window, cx| ws.thread_for_test(TALKED, &hers, window, cx));
    with(cx, handle, &ws, |ws, window, cx| ws.thread_for_test(PLAIN, &nobodys, window, cx));
    cx.run_until_parked();
    // The window makes each Thread over its pane, and says whose work the pane is as it does.
    with(cx, handle, &ws, |ws, window, cx| {
        ws.chat_told(TALKED, window, cx);
        ws.chat_told(PLAIN, window, cx);
    });
    let scope = |cx: &mut TestAppContext, pane: PaneId| ws.read_with(cx, |ws, cx| ws.panes[&pane].terminal.read(cx).draft_scope().map(str::to_string));
    let hers = scope(cx, TALKED).expect("the Thread of an assistant is told whose work it is");
    assert!(hers.starts_with(id.as_str()), "it names the assistant: {hers}");
    assert!(hers.len() > id.as_str().len() + 1, "and the Project it works in: {hers}");
    assert_eq!(scope(cx, PLAIN), None, "a Thread that is nobody's is told nothing, and keeps its words as it always did");
}

#[gpui_kit::test]
fn the_thread_that_is_begun_for_an_assistant_never_looks_or_writes_under_the_bare_number_of_its_pane(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "begin-scope", &[(BLANK, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("assistants-begin-scope");
    cx.update(|cx| ws.update(cx, |ws, _| ws.projects.recents = Recents::new(std::slice::from_ref(&root))));
    begin_blank_thread(cx, &ws, BLANK, &root);
    with(cx, handle, &ws, |ws, window, cx| ws.open_assistant_sheet(None, window, cx));
    with(cx, handle, &ws, |ws, window, cx| {
        let field = ws.assistants.sheet.as_ref().expect("the sheet is open").name.clone();
        field.update(cx, |field, cx| field.type_text("Mira", window, cx));
    });
    cx.run_until_parked();
    with(cx, handle, &ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    let id = store.read().active().find(|one| one.name == "Mira").map(|one| one.id.clone()).expect("Mira is made");
    let pane = ws.read_with(cx, |ws, _| ws.front_pane_for_test()).expect("her Thread has the keyboard");

    // The Thread is made as its pane is started, before any tie says whose it is: the pane was told whose work it is by then, and every key that the Thread has looked under or writes by names her and
    // the Project. The bare number of the pane is none of them: the next Thread that a restart gives the same number would read it.
    let (scope, keys) = ws.read_with(cx, |ws, cx| {
        let held = &ws.panes[&pane];
        let keys = held.chat.as_ref().map(|chat| chat.read(cx).draft_keys_all(cx)).unwrap_or_default();
        (held.terminal.read(cx).draft_scope().map(str::to_string), keys)
    });
    let scope = scope.expect("the pane was told whose work it is");
    assert!(scope.starts_with(id.as_str()), "it names the assistant: {scope}");
    assert!(!keys.is_empty() && keys.iter().all(|key| key.contains(&scope)), "every key that holds its words names the assistant and the Project: {keys:?}");
}

#[gpui_kit::test]
fn the_thread_of_a_helper_in_its_own_folder_says_the_name_it_has_now_and_what_the_folder_is_and_not_the_name_the_folder_has_on_the_disk(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "addressee-own", &[(BLANK, "one"), (HELD, "two")]);
    let (_guard, _handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let id = store.create(personal("Mira")).expect("made");
    assert_eq!(crate::assistants::sheet::settle_home(&store, &id), Ok(true), "its folder of its own is made");
    let home = store.read().get(&id).expect("kept").allowed[0].root.clone();
    tie(&store, &id, std::path::Path::new(&home), "claude", "conv-addressee-own");
    claude_thread(cx, &ws, HELD, std::path::Path::new(&home), "conv-addressee-own", AgentState::Done);
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&HELD].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.cwd = Some(std::path::PathBuf::from(&home)));
    });
    changed(cx, &ws);
    let told = ws.read_with(cx, |ws, cx| ws.addressee_of(HELD, cx)).expect("the Thread that holds its conversation is its own");
    assert_eq!((told.name.as_str(), told.project.as_deref()), ("Mira", Some(tr!("Its own folder"))), "it says what its folder is, as the chip over the Thread does, and not the name on the disk");
    // The word that a tab says of its folder, where the strip tells two tabs of one title apart: the folder's last part for any folder, and for this one what the assistant is called.
    let word = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.folder_word_of(ws.panes[&HELD].terminal.read(cx)));
    assert_eq!(word(cx).as_deref(), Some("Mira"), "as the folder was made");

    // Renamed: the folder is where it was and ends in the old name, and the line says the new one for the assistant and still no name for the folder.
    store.rename(&id, "Robin", store.read().get(&id).expect("kept").revision).expect("renamed");
    changed(cx, &ws);
    let told = ws.read_with(cx, |ws, cx| ws.addressee_of(HELD, cx)).expect("the Thread is still its own");
    assert_eq!((told.name.as_str(), told.project.as_deref()), ("Robin", Some(tr!("Its own folder"))), "the name that it has now");
    assert_eq!(word(cx).as_deref(), Some("Robin"), "the tab says the name that the assistant has now, and not the last part of its folder");
    assert!(std::path::Path::new(&home).ends_with("Mira"), "the folder itself is as it was");
    // Where no Project holds the Thread, the first line of a banner about it begins with its folder, and the quick-entry bar says where a new chat starts: both say the name it has now.
    cx.update(|cx| ws.update(cx, |ws, _| ws.panes.get_mut(&HELD).expect("its pane").project = None));
    let lead = ws.read_with(cx, |ws, cx| ws.banner_lead(HELD, cx));
    assert!(lead.starts_with("Robin") && !lead.contains("Mira"), "the banner of the Thread begins with the name that the assistant has now: {lead}");
    cx.update(|cx| ws.update(cx, |ws, _| ws.active = ws.tab_of_pane(HELD).expect("the tab of its Thread")));
    assert_eq!(ws.read_with(cx, |ws, cx| ws.quick_project(cx)).as_deref(), Some("Robin"), "and the quick-entry bar says the same of the folder it starts in");
    // A pane with no Thread in it that stands in the folder is told by the folder when nothing else names it: no part of what its tab says is the name that the folder was made with.
    cx.update(|cx| {
        ws.read(cx).panes[&BLANK].terminal.clone().update(cx, |terminal, _| {
            terminal.cwd = Some(std::path::PathBuf::from(&home));
            terminal.title = None;
            terminal.process = None;
        })
    });
    let called = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.heading_of(ws.panes[&BLANK].terminal.read(cx)));
    assert_eq!(called(cx), "Robin", "a pane that nothing else names is called by the assistant whose folder it is in");
    cx.update(|cx| {
        ws.update(cx, |ws, _| {
            let ix = ws.tab_of_pane(BLANK).expect("its tab");
            ws.tabs[ix].name = None;
        })
    });
    let (name, folder) = ws.read_with(cx, |ws, cx| ws.tab_label_plain(ws.tab_of_pane(BLANK).expect("its tab"), cx));
    assert!(name != "Mira" && folder.as_deref() != Some("Mira"), "the tab of a shell in the folder says {name:?} and {folder:?}");
    // The card that asks whether the assistant may hand work out keeps the folder as text, and says it in the same words: the name for this one, the last part for any other.
    let leaf = |cx: &mut TestAppContext, folder: &str| ws.read_with(cx, |ws, _| ws.folder_leaf_named(folder));
    assert_eq!(leaf(cx, &home).as_deref(), Some("Robin"), "the grant's folder is called by the assistant that has it");
    assert_eq!(leaf(cx, "/work/api").as_deref(), Some("api"), "any other folder by its last part");
    assert_eq!(leaf(cx, "/").as_deref(), None, "a path with no last part says nothing, and the card keeps the whole path");

    // Any other folder is told by its last part, as it was; so is this one when its assistant is let go of.
    cx.update(|cx| ws.read(cx).panes[&HELD].terminal.clone().update(cx, |terminal, _| terminal.cwd = Some(std::path::PathBuf::from("/work/api"))));
    assert_eq!(word(cx).as_deref(), Some("api"));
    cx.update(|cx| ws.read(cx).panes[&HELD].terminal.clone().update(cx, |terminal, _| terminal.cwd = Some(std::path::PathBuf::from(&home))));
    let revision = store.read().get(&id).expect("kept").revision;
    store.archive(&id, revision).expect("put away");
    let revision = store.read().get(&id).expect("kept").revision;
    store.let_go(&id, revision).expect("let go of");
    changed(cx, &ws);
    assert_eq!(word(cx).as_deref(), Some("Mira"), "nobody is left to ask: the folder says what the disk says");
    assert_eq!(leaf(cx, &home).as_deref(), Some("Mira"), "and so does the card of a grant that was given in it");
    cx.update(|cx| ws.read(cx).panes[&BLANK].terminal.clone().update(cx, |terminal, _| terminal.cwd = Some(std::path::PathBuf::from(&home))));
    assert_eq!(called(cx), "Mira", "and the pane that nothing else names");
}

#[gpui_kit::test]
fn a_launch_recovers_in_its_project_without_claiming_an_older_chat(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "launch-return", &[(HELD, "source"), (PLAIN, "other")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("launch-return");
    let other = project_folder("launch-away");
    let id = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root.to_string_lossy()) }).unwrap();
    tie(&store, &id, &root, "claude", "saved");
    claude_thread(cx, &ws, HELD, &root, "saved", AgentState::Done);
    changed(cx, &ws);
    let launch = |cx: &mut TestAppContext| {
        with(cx, handle, &ws, |ws, window, cx| ws.assistant_add_chat(HELD, &id, window, cx));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| ws.front_pane_for_test()).unwrap()
    };
    let child = launch(cx);
    assert_ne!(child, HELD);
    let before = counts(cx, &ws);
    assert_eq!(launch(cx), child);
    assert_eq!(counts(cx, &ws), before);
    // The provider first echoes the source, then corrects its folder without changing the new id.
    for (folder, session) in [(&root, "saved"), (&other, "new"), (&root, "new"), (&root, "new")] {
        claude_thread(cx, &ws, child, folder, session, AgentState::Done);
        with(cx, handle, &ws, |ws, _, cx| {
            ws.assistant_thread_told(child, cx);
            let snapshot = store.read();
            let attached = folder == &root && session == "new";
            assert_eq!(ws.assistant_waits_for_tie(child), !attached);
            assert_eq!(ws.assistant_of_pane(child, &snapshot, cx), attached.then(|| id.clone()));
            assert_eq!(snapshot.get(&id).unwrap().bindings.len(), if attached { 2 } else { 1 });
            assert_eq!(snapshot.sole_holder_of("saved").unwrap().0.id, id);
        });
    }
    claude_thread(cx, &ws, PLAIN, &root, "new", AgentState::Done);
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_holder("new", "claude", cx)), Err(()));
    claude_thread(cx, &ws, PLAIN, &root, "ordinary", AgentState::Done);
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.assistant_holder("new", "claude", cx), Ok(Some(child)));
        assert!(ws.tie_of_pane(PLAIN, &store.read(), cx).is_none());
    });
}
