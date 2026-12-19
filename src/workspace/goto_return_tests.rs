//! The one search for a person who was in the middle of writing: what stands in the field of a Thread (the words, and the files that go with them) and where that Thread is read are not
//! touched by opening the search, by leaving it, or by going to a result; Back is the way to them from a result, and a window that begins again finds them. The Threads are stand-ins (no agent runs
//! and no file of an agent is read) and the index of the words is made by the test. Every step of a scene is checked, and what did not hold is said together at its end, so one run tells which
//! steps failed and not only the first.

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::float_window_tests::run;
use super::super::popover_kit::{drawn, window};
use super::goto_search_tests::{goes_back, press, said_by_the_search};
use super::*;
use crate::chat::{Event, How, Item};
use crate::palette::Choice;
use crate::session_index::{Hit, Index, Record, Said as Spoken, Who, Words};
use crate::sessions::{Past, Product};
use crate::testkit::steps::settle;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Unusual numbers: a pane's number is the key of stores that every test of the binary shares.
pub(super) const WRITING: PaneId = 7411;
pub(super) const BESIDE: PaneId = 7412;
pub(super) const ELSEWHERE: PaneId = 7413;
const WRITING_IN: &str = "return-writing";
pub(super) const BESIDE_IN: &str = "return-beside";
pub(super) const ELSEWHERE_IN: &str = "return-elsewhere";

/// The word that the search looks for, and the turn of each Thread whose message of the person says it.
const MARK: &str = "lighthouse";
const TURNS: usize = 20;
const SAYS: usize = 4;
/// The item that the reader stands at after reading a Thread away from its end: well after the message that the search finds.
const READ_AT: usize = 45;
/// What the person has written in the field of the Thread.
const WORDS: &str = "check the tide tables before the evening run";

pub(super) type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The project folder of every Thread of these tests: a folder that is there, which a Thread that the search opens goes back to.
fn folder() -> String {
    crate::testkit::scratch::dir("search-return-project").to_string_lossy().into_owned()
}

fn said_in(turn: usize, says: usize) -> String {
    if turn == says { format!("message {turn} about the {MARK}") } else { format!("message {turn}") }
}

fn answer(turn: usize) -> String {
    format!("Answer {turn}: what was found in the files, in a few words.")
}

/// What an agent tells when a Thread of `session` begins: twenty turns, and the person's message of the turn `SAYS` names the lighthouse.
fn thread(session: &str) -> Vec<Event> {
    let mut told = vec![Event::Reset, Event::Hello { who: "Claude Code".into(), cwd: folder(), ready: true, session: Some(session.to_string()) }];
    for turn in 0..TURNS {
        told.push(Event::User { text: said_in(turn, SAYS), queued: false, files: Vec::new() });
        told.push(Event::Said { text: answer(turn), fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told
}

/// The same Thread as the record of its session tells it to a window that begins again: the ends of the turns are not in it.
fn record_of(session: &str) -> Vec<Event> {
    thread(session).into_iter().filter(|event| !matches!(event, Event::Done { .. })).collect()
}

/// The Threads `threads` as the index of the words has them: the same turns as `thread` tells.
pub(super) fn index_of(threads: &[&str]) -> Arc<Index> {
    let records = threads
        .iter()
        .map(|id| {
            let mut messages = Vec::new();
            for turn in 0..TURNS {
                messages.push(Spoken { who: Who::You, at: None, text: said_in(turn, SAYS).into() });
                messages.push(Spoken { who: Who::Agent, at: None, text: answer(turn).into() });
            }
            Arc::new(Record {
                product: Product::Claude,
                id: (*id).to_string(),
                cwd: folder(),
                title: format!("Thread {id}"),
                at: 1_700_000_000,
                file: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/bin/sh")),
                len: 1,
                stamp: 1,
                messages,
            })
        })
        .collect();
    Arc::new(Index::build(records))
}

/// The message of the Thread `id` that says the word, as the search gives it.
pub(super) fn hit_in(index: &Index, id: &str) -> Hit {
    index.search(&Words::parse(MARK).unwrap(), 8).hits.into_iter().find(|hit| hit.id == id).expect("the Thread says the word")
}

/// A window of the tabs `tabs`, each a row of panes with the Thread of a session in it; the first tab is in front, drawn, with the keyboard in its first pane.
fn scene_of(cx: &mut TestAppContext, tabs: &[&[(PaneId, &'static str)]]) -> Scene {
    scene_told(cx, tabs, thread)
}

/// `scene_of`, where what each Thread is told is `told` of its session.
fn scene_told(cx: &mut TestAppContext, tabs: &[&[(PaneId, &'static str)]], told: fn(&str) -> Vec<Event>) -> Scene {
    let tabs: Vec<Vec<(PaneId, &'static str)>> = tabs.iter().map(|panes| panes.to_vec()).collect();
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, panes) in tabs.iter().enumerate() {
            let ids: Vec<PaneId> = panes.iter().map(|(id, _)| *id).collect();
            tab_of(&mut ws, &ids, &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        for panes in &tabs {
            for (id, session) in panes {
                ws.panes[id].terminal.update(cx, |terminal, cx| {
                    terminal.cwd = Some(PathBuf::from(folder()));
                    terminal.hears(&told(session), cx);
                });
            }
        }
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1280.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    // The first place is noted as the first click of a person would note it.
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_current(window, cx));
    (guard, handle, workspace)
}

/// The scene of most of the tests: two panes in the first tab (the person writes in the first, the second is beside it) and a pane in a tab of its own.
pub(super) fn scene(cx: &mut TestAppContext) -> Scene {
    scene_of(cx, &[&[(WRITING, WRITING_IN), (BESIDE, BESIDE_IN)], &[(ELSEWHERE, ELSEWHERE_IN)]])
}

/// What the person has in a Thread: the words in the field, the files that go with them, the item at the top of the list where it is read away from its end, and what that item says (a
/// window that begins again lists the same Thread with other numbers).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Standing {
    words: String,
    files: Vec<String>,
    read_at: Option<usize>,
    says: Option<String>,
}

impl Standing {
    /// The words and the files are the same.
    pub(super) fn written_as(&self, other: &Standing) -> bool {
        self.words == other.words && self.files == other.files
    }

    /// The list stands at the same message, give or take the one above it that a row's edge may show.
    fn read_near(&self, other: &Standing) -> bool {
        match (self.read_at, other.read_at) {
            (Some(now), Some(then)) => now.abs_diff(then) <= 1,
            (None, None) => true,
            _ => false,
        }
    }
}

/// What the Thread of `pane` holds, as a frame that is drawn now shows it.
pub(super) fn standing(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> Standing {
    settle(cx, handle);
    cx.update(|cx| {
        let held = &workspace.read(cx).panes[&pane];
        let chat = held.chat.clone().expect("the pane shows a Thread");
        let chat = chat.read(cx);
        let read_at = chat.reading_place(cx);
        let says = read_at.and_then(|item| held.terminal.read(cx).chat().and_then(|log| log.describe().get(item).cloned()));
        Standing { words: chat.draft(cx), files: chat.attached(), read_at, says }
    })
}

/// The tab in front and the pane that has the keyboard in it.
pub(super) fn at(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (usize, PaneId) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.active, ws.tabs[ws.active].focused)
    })
}

/// The item of pane `pane` that is lit as the message that was found.
fn lit_at(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<usize> {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.as_ref()?.read(cx).lit_item())
}

/// The item of pane `pane` that is the message of the person that names the lighthouse.
fn item_that_says_the_word(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> usize {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.read(cx).chat().and_then(|log| log.items.iter().position(|item| matches!(item, Item::User { text, .. } if text.contains(MARK)))).expect("the Thread says the word")
    })
}

/// The person writes in the Thread of `pane`: some words, a file that goes with them, and the Thread is read away from its end.
pub(super) fn writes_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> Standing {
    let file = crate::testkit::scratch::dir("search-return-files").join("notes.txt");
    std::fs::write(&file, "the notes that go along").expect("a file to attach");
    cx.update_window(handle, |_, window, cx| {
        let chat = workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |chat, cx| {
            chat.attach(std::slice::from_ref(&file), cx);
            chat.typed_apart(WORDS, window, cx);
            chat.read_at_for_test(READ_AT, cx);
        });
    })
    .expect("the window is open");
    settle(cx, handle);
    let written = standing(cx, handle, workspace, pane);
    assert_eq!(written.words, WORDS, "the words are in the field");
    assert_eq!(written.files.len(), 1, "the file goes along: {written:?}");
    assert!(written.read_at.is_some_and(|item| item > TURNS), "the Thread is read away from its end: {written:?}");
    written
}

/// What did not hold, said together at the end of a scene.
#[derive(Default)]
pub(super) struct Held(Vec<String>);

impl Held {
    pub(super) fn that(&mut self, held: bool, what: impl FnOnce() -> String) {
        if !held {
            self.0.push(what());
        }
    }

    pub(super) fn all(self) {
        assert!(self.0.is_empty(), "\n{}", self.0.join("\n"));
    }
}

/// The search of the words opened over `index` and its first message picked, as a person does it.
fn picks_the_message_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, index: Arc<Index>) {
    run(cx, handle, workspace, move |ws, _, _| ws.goto.set_test_words(index));
    run(cx, handle, workspace, |ws, window, cx| ws.open_one(&format!("\"{MARK}"), window, cx));
    drawn(cx, handle, "palette-");
    press(cx, handle, "alt-enter");
}

/// A session as the one search lists it, in the folder of the project.
fn session(id: &str) -> Past {
    Past { product: Product::Claude, id: id.to_string(), title: "Sweep the cache".to_string(), cwd: PathBuf::from(folder()), at: std::time::SystemTime::now(), file: None, archived: false, named: false }
}

/// The draft that the disk holds for the Thread of `pane`, under every key that the Thread writes it by.
fn kept_draft(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, state: &Path) -> Option<crate::scrollsave::ChatDraft> {
    cx.update(|cx| {
        let chat = workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread");
        let keys = chat.read(cx).draft_keys_all(cx);
        crate::scrollsave::read_chat_draft_in(state, &keys)
    })
}

/// Goes back, and says whether the search is in front after it.
fn back_and_the_search_is_in_front(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> bool {
    goes_back(cx, handle, workspace);
    said_by_the_search(cx, workspace).is_some()
}

#[gpui_kit::test]
fn the_search_opened_and_left_with_escape_leaves_the_words_the_files_and_the_place_as_they_were(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("search-return-open");
    let (_guard, handle, workspace) = scene(cx);
    let written = writes_in(cx, handle, &workspace, WRITING);
    let mut held = Held::default();

    // The search takes the keyboard from the field: what stands in the field is on the disk by then, so that a window that ends while the search is open loses none of it.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.open_one("", window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    let on_disk = kept_draft(cx, &workspace, WRITING, drafts.path());
    held.that(on_disk.as_ref().is_some_and(|draft| draft.text == written.words && draft.files == written.files), || {
        format!("the draft was on the disk when the search opened: {on_disk:?} (wanted {written:?})")
    });
    drawn(cx, handle, "palette-");
    press(cx, handle, "escape");
    let now = standing(cx, handle, &workspace, WRITING);
    held.that(now == written, || format!("what the person had is as it was after Escape: {now:?} (was {written:?})"));
    let place = at(cx, &workspace);
    held.that(place == (0, WRITING), || format!("the keyboard is in the pane that had it: {place:?}"));
    held.all();
}

#[gpui_kit::test]
fn a_message_found_in_another_tab_leaves_what_was_written_and_back_comes_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let written = writes_in(cx, handle, &workspace, WRITING);
    let mut held = Held::default();

    picks_the_message_in(cx, handle, &workspace, index_of(&[ELSEWHERE_IN]));
    let place = at(cx, &workspace);
    held.that(place == (1, ELSEWHERE), || format!("the pane of the message came to the front: {place:?}"));
    let wanted = item_that_says_the_word(cx, &workspace, ELSEWHERE);
    let lit = lit_at(cx, &workspace, ELSEWHERE);
    held.that(lit == Some(wanted), || format!("the message is lit: {lit:?} (wanted {wanted})"));
    let hidden = standing(cx, handle, &workspace, WRITING);
    held.that(hidden.written_as(&written), || format!("the words and the files stay while the other tab is shown: {hidden:?}"));

    // Back is the search as it was left, once; Escape puts it away; the next Back is the place the person came from.
    held.that(back_and_the_search_is_in_front(cx, handle, &workspace), || "Back brought the search in front".to_string());
    press(cx, handle, "escape");
    goes_back(cx, handle, &workspace);
    let place = at(cx, &workspace);
    held.that(place == (0, WRITING), || format!("Back came to the pane that was written in: {place:?}"));
    let now = standing(cx, handle, &workspace, WRITING);
    held.that(now.written_as(&written) && now.read_near(&written), || format!("the words, the files and the place are as they were: {now:?} (was {written:?})"));
    held.all();
}

#[gpui_kit::test]
fn a_message_found_in_another_pane_of_the_same_tab_leaves_what_was_written_and_back_comes_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let written = writes_in(cx, handle, &workspace, WRITING);
    let mut held = Held::default();

    picks_the_message_in(cx, handle, &workspace, index_of(&[BESIDE_IN]));
    let place = at(cx, &workspace);
    held.that(place == (0, BESIDE), || format!("the pane of the message has the keyboard: {place:?}"));
    let wanted = item_that_says_the_word(cx, &workspace, BESIDE);
    let lit = lit_at(cx, &workspace, BESIDE);
    held.that(lit == Some(wanted), || format!("the message is lit: {lit:?} (wanted {wanted})"));
    let kept = standing(cx, handle, &workspace, WRITING);
    held.that(kept == written, || format!("the words, the files and the place stay in the pane that was written in: {kept:?} (was {written:?})"));

    held.that(back_and_the_search_is_in_front(cx, handle, &workspace), || "Back brought the search in front".to_string());
    press(cx, handle, "escape");
    goes_back(cx, handle, &workspace);
    let place = at(cx, &workspace);
    held.that(place == (0, WRITING), || format!("Back came to the pane that was written in: {place:?}"));
    let now = standing(cx, handle, &workspace, WRITING);
    held.that(now.written_as(&written) && now.read_near(&written), || format!("the words, the files and the place are as they were: {now:?} (was {written:?})"));
    held.all();
}

#[gpui_kit::test]
fn a_message_found_in_the_thread_that_is_written_in_leaves_the_words_and_back_comes_to_the_place_it_was_read_at(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let written = writes_in(cx, handle, &workspace, WRITING);
    let mut held = Held::default();

    picks_the_message_in(cx, handle, &workspace, index_of(&[WRITING_IN]));
    let place = at(cx, &workspace);
    held.that(place == (0, WRITING), || format!("the keyboard is in the pane of the Thread: {place:?}"));
    let wanted = item_that_says_the_word(cx, &workspace, WRITING);
    let lit = lit_at(cx, &workspace, WRITING);
    held.that(lit == Some(wanted), || format!("the message is lit: {lit:?} (wanted {wanted})"));
    let gone_to = standing(cx, handle, &workspace, WRITING);
    held.that(gone_to.written_as(&written), || format!("the words and the files stay when the list goes to the message: {gone_to:?}"));
    held.that(gone_to.read_at != written.read_at, || format!("the list went to the message: {gone_to:?} (was {written:?})"));

    held.that(back_and_the_search_is_in_front(cx, handle, &workspace), || "Back brought the search in front".to_string());
    press(cx, handle, "escape");
    goes_back(cx, handle, &workspace);
    let now = standing(cx, handle, &workspace, WRITING);
    held.that(now.written_as(&written) && now.read_near(&written), || format!("Back put the list where it was read, and the words and the files are as they were: {now:?} (was {written:?})"));
    let place = at(cx, &workspace);
    held.that(place == (0, WRITING), || format!("the keyboard is in the pane that was written in: {place:?}"));
    held.all();
}

#[gpui_kit::test]
fn a_session_picked_in_the_search_that_another_pane_of_the_tab_holds_is_come_back_from_with_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx);
    let written = writes_in(cx, handle, &workspace, WRITING);
    let mut held = Held::default();

    let past = session(BESIDE_IN);
    run(cx, handle, &workspace, move |ws, window, cx| ws.run_choice(Choice::Session(past), false, false, window, cx));
    let place = at(cx, &workspace);
    held.that(place == (0, BESIDE), || format!("the pane that holds the session has the keyboard: {place:?}"));
    goes_back(cx, handle, &workspace);
    let place = at(cx, &workspace);
    held.that(place == (0, WRITING), || format!("Back came to the pane that was written in: {place:?}"));
    let now = standing(cx, handle, &workspace, WRITING);
    held.that(now.written_as(&written) && now.read_near(&written), || format!("the words, the files and the place are as they were: {now:?} (was {written:?})"));
    held.all();
}

#[gpui_kit::test]
fn a_window_that_begins_again_finds_the_words_and_the_files_after_the_search_was_used(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("search-return-restart");
    let written = {
        let (_guard, handle, workspace) = scene(cx);
        let written = writes_in(cx, handle, &workspace, WRITING);
        // The search is opened and left, a message of the pane beside is gone to, and Back and Escape and Back come to the pane again.
        run(cx, handle, &workspace, |ws, window, cx| ws.open_one("", window, cx));
        drawn(cx, handle, "palette-");
        press(cx, handle, "escape");
        picks_the_message_in(cx, handle, &workspace, index_of(&[BESIDE_IN]));
        goes_back(cx, handle, &workspace);
        press(cx, handle, "escape");
        goes_back(cx, handle, &workspace);
        // What the window does as it ends: the words and the files are written down.
        cx.update(|cx| {
            let chat = workspace.read(cx).panes[&WRITING].chat.clone().expect("the pane shows a Thread");
            chat.update(cx, |chat, cx| chat.draft_save_now(cx));
        });
        written
    };
    // The next window is told the record of the session, in which the Threads are as they were said and the turns have no ends.
    let (_guard, handle, workspace) = scene_told(cx, &[&[(WRITING, WRITING_IN), (BESIDE, BESIDE_IN)], &[(ELSEWHERE, ELSEWHERE_IN)]], record_of);
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&WRITING].terminal.clone();
        terminal.update(cx, |_, cx| cx.notify());
    });
    let now = standing(cx, handle, &workspace, WRITING);
    let mut held = Held::default();
    held.that(now.written_as(&written), || format!("the words and the files came back: {now:?} (were {written:?})"));
    held.all();
}
