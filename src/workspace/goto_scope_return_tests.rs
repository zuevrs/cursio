//! The one search over the words of the Threads when two Threads of other projects and other agents say the same thing and the person has narrowed the list by the author, the period and the archive: the words, the chips and
//! the row that was lit are as they were when Back brings the search again from the Thread that Return, or a click, went to; the messages that stand next to the lit one are those of its own Thread and move nothing in the
//! Thread that is in front; the Threads being read again while the person is away does not take the light to a row of another project; and a row that the window may not go to any more opens nothing and moves nobody.
//! The Threads are stand-ins: no agent runs and no file of an agent is read, the words are indexed by the test, and the folders are of the test's own. What is said together at the end of a scene is every step that did not hold.

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::float_window_tests::run;
use super::super::popover_kit::{click, drawn, spots, window};
use super::goto_return_tests::{Held, Scene, Standing, at, standing, writes_in};
use super::goto_search_tests::{goes_back, here_of, press, said_by_the_search, tabs_of, tell_lines};
use super::*;
use crate::chat::{Event, How, Item};
use crate::session_index::{Index, Record, Said as Spoken, Scope, Who};
use crate::sessions::Product;
use crate::testkit::steps::settle;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, MouseMoveEvent, PlatformInput, TestAppContext};
use std::num::NonZeroU32;

/// Unusual numbers: a pane's number is the key of stores that every test of the binary shares.
const API: PaneId = 7521;
const WEB: PaneId = 7522;
/// The Thread of Claude Code in the project `api` and the Thread of Codex in the project `web`: each is in a pane, and in each the person asked the same of the agent.
const API_IN: &str = "scope-claude-api";
const WEB_IN: &str = "scope-codex-web";
/// Threads that are in no pane and that say it too: one a month and more old, and one that the person put away.
const OLD_IN: &str = "scope-claude-old";
const AWAY_IN: &str = "scope-claude-away";
/// What the person asked in both of the Threads of the panes, and in the others.
const SAID: &str = "please clear the cache before the release";
const TURNS: usize = 20;
const SAYS: usize = 4;

fn said_in(turn: usize) -> String {
    if turn == SAYS { SAID.to_string() } else { format!("message {turn}") }
}

fn answered(turn: usize) -> String {
    format!("Answer {turn}: what was found in the files, in a few words.")
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// What an agent tells when the Thread `session` of `agent` in `cwd` begins: the turns that the index has of it, which the person asked the same in at the turn `SAYS`.
fn thread_in(session: &str, agent: &str, cwd: &Path) -> Vec<Event> {
    let mut told = vec![Event::Reset, Event::Hello { who: agent.into(), cwd: cwd.to_string_lossy().into_owned(), ready: true, session: Some(session.to_string()) }];
    for turn in 0..TURNS {
        told.push(Event::User { text: said_in(turn), queued: false, files: Vec::new() });
        told.push(Event::Said { text: answered(turn), fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told
}

/// The Thread `id` as the index of the words has it: the turns that `thread_in` tells, the message of the person that says the sentence said `ago` seconds ago, each turn a minute after the one before it, and the file
/// of the Thread as it was when it had `stamp` (a Thread that was written to has another).
fn record_of(id: &str, product: Product, cwd: &Path, ago: u64, stamp: u64) -> Arc<Record> {
    record_in(id, product, cwd, ago, stamp, std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/bin/sh")))
}

/// `record_of`, where the file of the Thread is `file` (a throwaway file of the test, which the test may take away).
fn record_in(id: &str, product: Product, cwd: &Path, ago: u64, stamp: u64, file: PathBuf) -> Arc<Record> {
    let first = now() - ago - SAYS as u64 * 60;
    let mut messages = Vec::new();
    for turn in 0..TURNS {
        let at = NonZeroU32::new((first + turn as u64 * 60) as u32);
        messages.push(Spoken { who: Who::You, at, text: said_in(turn).into() });
        messages.push(Spoken { who: Who::Agent, at, text: answered(turn).into() });
    }
    Arc::new(Record {
        product,
        id: id.to_string(),
        cwd: cwd.to_string_lossy().into_owned(),
        title: format!("Thread {id}"),
        at: first + TURNS as u64 * 60,
        file,
        len: 1,
        stamp,
        messages,
    })
}

/// The four Threads that say the sentence, the one of Codex as it was when it had `stamp_of_web`.
fn all_threads(api: &Path, web: &Path, stamp_of_web: u64) -> Arc<Index> {
    Arc::new(Index::build(vec![
        record_of(API_IN, Product::Claude, api, 9_000, 1),
        record_of(WEB_IN, Product::Codex, web, 19_800, stamp_of_web),
        record_of(OLD_IN, Product::Claude, api, 3_456_000, 1),
        record_of(AWAY_IN, Product::Claude, web, 3_600, 1),
    ]))
}

/// The folders of the two projects, made.
fn projects() -> (PathBuf, PathBuf) {
    let root = crate::testkit::scratch::dir("search-scope-projects");
    let (api, web) = (root.join("api"), root.join("web"));
    std::fs::create_dir_all(&api).expect("a folder");
    std::fs::create_dir_all(&web).expect("a folder");
    (api, web)
}

/// A window of one tab of two panes with the keyboard in the first: the Thread of Claude Code in `api`, which the person writes in, and the Thread of Codex in `web` beside it.
fn stand(cx: &mut TestAppContext) -> (Scene, PathBuf, PathBuf) {
    let (api, web) = projects();
    let places = [(API, API_IN, "Claude Code", api.clone()), (WEB, WEB_IN, "Codex", web.clone())];
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[API, WEB], "tab 0", window, cx);
        ws.active = 0;
        for (id, session, agent, cwd) in places {
            ws.panes[&id].terminal.update(cx, |terminal, cx| {
                terminal.cwd = Some(cwd.clone());
                terminal.hears(&thread_in(session, agent, &cwd), cx);
            });
        }
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1280.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_current(window, cx));
    ((guard, handle, workspace), api, web)
}

/// What the window looks through: the words as `index` has them, and the projects `folders` (each by its folder), the Thread `AWAY_IN` being one that the person put away.
fn looks_through(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, index: Arc<Index>, folders: &[&Path]) {
    let folders: Vec<(PathBuf, Vec<PathBuf>)> = folders.iter().map(|folder| (folder.to_path_buf(), vec![folder.to_path_buf()])).collect();
    run(cx, handle, workspace, move |ws, _, _| {
        ws.goto.set_test_words(index);
        ws.goto.set_here(here_of(Vec::new(), folders.clone()));
        let scope = Arc::new(Scope { projects: folders, fenced: true, archived: Some(Arc::new(|_: Product, id: &str, _: u64| id == AWAY_IN)), ..Scope::default() });
        ws.goto.scope = Some((ws.goto.here_made, ws.files.card.marks_version, scope));
    });
}

/// The search of the words is opened over what was said of the cache.
fn opens_the_search(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    run(cx, handle, workspace, |ws, window, cx| ws.open_one("\"cache", window, cx));
    drawn(cx, handle, "palette-");
}

/// The chips of a person who looks for what they asked in the past week, in Threads that are not put away: the author (the person), the period (a day, and the next, a week) and the archive.
fn turns_the_chips_on(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for keys in ["alt-3", "alt-4", "alt-4", "alt-5"] {
        press(cx, handle, keys);
    }
}

/// The row that is lit, as the search says it.
fn lit_line(told: &str) -> String {
    told.lines().find(|line| line.starts_with("  > ")).unwrap_or("(no row is lit)").to_string()
}

/// What a person can tell of the search from where it stands: what it was asked, which chips are on, what stands next to the message that is lit, and the lit row with whose it is, how long ago, in which project and Thread.
fn facts_of(told: &str) -> Vec<String> {
    let of_the_search = |line: &&str| line.starts_with("palette:") || line.trim_start().starts_with("filters:") || line.trim_start().starts_with("preview:") || line.starts_with("  > ");
    told.lines().filter(of_the_search).map(str::to_string).collect()
}

/// The light is put on the row that says `wanted`, by the keys: a step down and back up first, so that the row is one that a hand chose and not the best one, which the list lights by itself.
fn light_on(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, wanted: &str) -> String {
    press(cx, handle, "down");
    press(cx, handle, "up");
    for _ in 0..6 {
        let told = said_by_the_search(cx, workspace).expect("the search is open");
        if lit_line(&told).contains(wanted) {
            return told;
        }
        press(cx, handle, "down");
    }
    panic!("the light is not on the row of {wanted}:\n{}", said_by_the_search(cx, workspace).unwrap_or_default());
}

/// The pointer rests on the middle of the row of this name.
fn rests_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let mut at = None;
    for _ in 0..6 {
        spots(cx, handle, "palette-");
        at = crate::probe::centre(name);
        if at.is_some() {
            break;
        }
    }
    let (x, y) = at.unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", drawn(cx, handle, "palette-")));
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y));
        let _ = window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::default() }), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// The item of pane `pane` that is lit as the message that was found.
fn lit_at(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<usize> {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.as_ref()?.read(cx).lit_item())
}

/// The item of pane `pane` that is the message of the person that says the sentence.
fn the_said(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> usize {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.read(cx).chat().and_then(|log| log.items.iter().position(|item| matches!(item, Item::User { text, .. } if text == SAID))).expect("the Thread says it")
    })
}

/// What going to a message of the Thread in `pane` must have done: that Thread is in front with the keyboard in it and its message is lit, the Thread of the other of the two alike messages lit nothing, no Thread
/// was opened a second time, and what was written in the first pane (the words, the files, where it is read) is as it was.
fn the_thread_is_in_front(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, other: PaneId, written: &Standing, held: &mut Held) {
    let place = at(cx, workspace);
    held.that(place == (0, pane), || format!("the Thread of the message that was lit came to the front, and not the other of the two alike: {place:?} (wanted {:?})", (0, pane)));
    let (lit, wanted) = (lit_at(cx, workspace, pane), the_said(cx, workspace, pane));
    held.that(lit == Some(wanted), || format!("its message is lit: {lit:?} (wanted {wanted})"));
    let elsewhere = lit_at(cx, workspace, other);
    held.that(elsewhere.is_none(), || format!("the other of the two alike messages is not lit: {elsewhere:?}"));
    held.that(tabs_of(cx, workspace) == 1, || "a Thread that a pane holds is not opened a second time".to_string());
    let kept = standing(cx, handle, workspace, API);
    held.that(kept == *written, || format!("the words, the files and the place of the Thread that was written in are as they were: {kept:?} (were {written:?})"));
}

#[gpui_kit::test]
fn the_chips_and_the_lit_row_are_as_they_were_when_back_comes_from_the_one_of_two_alike_messages_that_return_went_to(cx: &mut TestAppContext) {
    let ((_guard, handle, workspace), api, web) = stand(cx);
    let written = writes_in(cx, handle, &workspace, API);
    let mut held = Held::default();
    looks_through(cx, handle, &workspace, all_threads(&api, &web, 1), &[&api, &web]);

    opens_the_search(cx, handle, &workspace);
    turns_the_chips_on(cx, handle);
    let wanted = format!("Thread {WEB_IN}");
    let told = light_on(cx, handle, &workspace, &wanted);
    held.that(told.contains("filters: author=you period=week archive=hidden"), || format!("the three chips are on:\n{told}"));
    held.that(told.lines().next().is_some_and(|line| line.ends_with(", 2 results")), || format!("the two alike messages are listed, and no other:\n{told}"));
    held.that(!told.contains(OLD_IN) && !told.contains(AWAY_IN), || format!("the Thread of a month ago and the one that was put away are not listed:\n{told}"));
    let lit = lit_line(&told);
    held.that(lit.contains("You") && lit.contains(&wanted) && !lit.contains("time unknown"), || format!("the lit row says whose the message is, how long ago it was said, and which Thread: {lit}"));
    held.that(told.contains("preview: 2 before, 2 after"), || format!("the two messages before the lit one and the two after it stand next to it:\n{told}"));
    // The light moved over the rows with the keys: nothing of the Thread in front moved, and no Thread lit a message for it.
    let kept = standing(cx, handle, &workspace, API);
    held.that(kept == written, || format!("what was written is as it was while the light moved: {kept:?} (was {written:?})"));
    held.that(lit_at(cx, &workspace, WEB).is_none() && lit_at(cx, &workspace, API).is_none(), || "a preview of the neighbours lit no message in any Thread".to_string());

    let before = facts_of(&told);
    press(cx, handle, "enter");
    held.that(said_by_the_search(cx, &workspace).is_none(), || "Return put the search away".to_string());
    the_thread_is_in_front(cx, handle, &workspace, WEB, API, &written, &mut held);

    // Back is the search as it was left: its words, its chips, its lit row and what stands next to the message that is lit.
    goes_back(cx, handle, &workspace);
    let after = said_by_the_search(cx, &workspace);
    held.that(after.is_some(), || "Back brought the search in front".to_string());
    let after = after.unwrap_or_default();
    held.that(facts_of(&after) == before, || format!("the search is as it was left:\n{before:#?}\nnot\n{:#?}", facts_of(&after)));
    // Escape puts it away, and the next Back is the place that the person came from.
    press(cx, handle, "escape");
    goes_back(cx, handle, &workspace);
    let place = at(cx, &workspace);
    held.that(place == (0, API), || format!("Back came to the pane that was written in: {place:?}"));
    let now = standing(cx, handle, &workspace, API);
    held.that(now.written_as(&written), || format!("the words and the files are as they were: {now:?} (were {written:?})"));
    held.all();
}

#[gpui_kit::test]
fn the_row_that_the_pointer_rests_on_is_the_one_that_a_click_goes_to_and_back_brings_the_search_as_it_was_left(cx: &mut TestAppContext) {
    let ((_guard, handle, workspace), api, web) = stand(cx);
    let written = writes_in(cx, handle, &workspace, API);
    let mut held = Held::default();
    looks_through(cx, handle, &workspace, all_threads(&api, &web, 1), &[&api, &web]);

    opens_the_search(cx, handle, &workspace);
    turns_the_chips_on(cx, handle);
    let rows = drawn(cx, handle, "palette-words-");
    held.that(rows.len() == 2, || format!("the two alike messages are drawn as rows: {rows:?}"));
    // The pointer goes over each row: the row is lit with the messages that stand next to its own, and nothing of the Thread in front moves.
    let wanted = format!("Thread {WEB_IN}");
    let mut web_row = None;
    for name in &rows {
        rests_on(cx, handle, name);
        let told = said_by_the_search(cx, &workspace).unwrap_or_default();
        held.that(told.contains("preview: 2 before, 2 after"), || format!("the row under the pointer has the messages that stand next to it: {name}\n{told}"));
        if lit_line(&told).contains(&wanted) {
            web_row = Some(name.clone());
        }
        let kept = standing(cx, handle, &workspace, API);
        held.that(kept == written, || format!("what was written is as it was while the pointer was on {name}: {kept:?} (was {written:?})"));
        held.that(lit_at(cx, &workspace, WEB).is_none() && lit_at(cx, &workspace, API).is_none(), || format!("no Thread lit a message for the pointer on {name}"));
    }
    let Some(name) = web_row else {
        held.that(false, || format!("the pointer lit the row of {wanted} on none of {rows:?}"));
        return held.all();
    };
    rests_on(cx, handle, &name);
    let told = said_by_the_search(cx, &workspace).unwrap_or_default();
    held.that(told.contains("filters: author=you period=week archive=hidden"), || format!("the three chips are on:\n{told}"));
    held.that(lit_line(&told).contains("You") && lit_line(&told).contains(&wanted), || format!("the row under the pointer is the lit one: {}", lit_line(&told)));
    let before = facts_of(&told);

    click(cx, handle, "palette-", &name);
    held.that(said_by_the_search(cx, &workspace).is_none(), || "the click put the search away".to_string());
    the_thread_is_in_front(cx, handle, &workspace, WEB, API, &written, &mut held);

    goes_back(cx, handle, &workspace);
    let after = said_by_the_search(cx, &workspace);
    held.that(after.is_some(), || "Back brought the search in front".to_string());
    let after = after.unwrap_or_default();
    held.that(facts_of(&after) == before, || format!("the search is as it was left:\n{before:#?}\nnot\n{:#?}", facts_of(&after)));
    held.all();
}

#[gpui_kit::test]
fn the_row_that_was_chosen_is_still_lit_when_back_comes_after_the_threads_were_read_again_and_the_thread_gone_to_was_written_to(cx: &mut TestAppContext) {
    let ((_guard, handle, workspace), api, web) = stand(cx);
    let written = writes_in(cx, handle, &workspace, API);
    let mut held = Held::default();
    looks_through(cx, handle, &workspace, all_threads(&api, &web, 1), &[&api, &web]);

    opens_the_search(cx, handle, &workspace);
    turns_the_chips_on(cx, handle);
    let wanted = format!("Thread {WEB_IN}");
    let told = light_on(cx, handle, &workspace, &wanted);
    let before = facts_of(&told);
    press(cx, handle, "enter");
    the_thread_is_in_front(cx, handle, &workspace, WEB, API, &written, &mut held);

    // While the person is in the Thread, the agent answers in it and the Threads are read again: the file of that Thread is not as the search saw it.
    let again = all_threads(&api, &web, 2);
    run(cx, handle, &workspace, move |ws, _, _| ws.goto.set_test_words(again));
    goes_back(cx, handle, &workspace);
    let after = said_by_the_search(cx, &workspace);
    held.that(after.is_some(), || "Back brought the search in front".to_string());
    let after = after.unwrap_or_default();
    held.that(lit_line(&after).contains(&wanted), || format!("the row that was chosen is the one that is lit, and not the other of the two alike messages: {}", lit_line(&after)));
    held.that(facts_of(&after) == before, || format!("the search is as it was left:\n{before:#?}\nnot\n{:#?}", facts_of(&after)));
    held.all();
}

#[gpui_kit::test]
fn the_row_that_was_chosen_is_still_lit_when_the_threads_are_read_again_while_the_search_stands_open(cx: &mut TestAppContext) {
    let ((_guard, handle, workspace), api, web) = stand(cx);
    let mut held = Held::default();
    looks_through(cx, handle, &workspace, all_threads(&api, &web, 1), &[&api, &web]);

    opens_the_search(cx, handle, &workspace);
    turns_the_chips_on(cx, handle);
    let wanted = format!("Thread {WEB_IN}");
    let told = light_on(cx, handle, &workspace, &wanted);
    let before = facts_of(&told);

    // The read of the Threads comes in with a Thread that was written to: the search is made again over it, and the light is where the hand put it.
    let again = all_threads(&api, &web, 2);
    run(cx, handle, &workspace, move |ws, _, cx| {
        ws.goto.set_test_words(again);
        ws.refresh_palette(cx);
    });
    let after = said_by_the_search(cx, &workspace).unwrap_or_default();
    held.that(lit_line(&after).contains(&wanted), || format!("the light stayed on the row that the hand put it on: {}", lit_line(&after)));
    held.that(facts_of(&after) == before, || format!("the search is as it was:\n{before:#?}\nnot\n{:#?}", facts_of(&after)));
    held.all();
}

#[gpui_kit::test]
fn a_thread_that_is_gone_when_back_brings_the_search_is_not_replaced_on_return_by_the_row_that_the_light_went_to_and_the_search_stays(cx: &mut TestAppContext) {
    let ((_guard, handle, workspace), api, web) = stand(cx);
    let written = writes_in(cx, handle, &workspace, API);
    let (heard, _listening) = tell_lines(cx, &workspace);
    let mut held = Held::default();
    // The file of the Thread of Codex is a throwaway one, which goes while the person is in the Thread.
    let file = web.join("codex-thread.jsonl");
    std::fs::write(&file, "{}\n").expect("a file of the test");
    let others = || vec![record_of(API_IN, Product::Claude, &api, 9_000, 1), record_of(OLD_IN, Product::Claude, &api, 3_456_000, 1), record_of(AWAY_IN, Product::Claude, &web, 3_600, 1)];
    let mut threads = others();
    threads.push(record_in(WEB_IN, Product::Codex, &web, 19_800, 1, file.clone()));
    looks_through(cx, handle, &workspace, Arc::new(Index::build(threads)), &[&api, &web]);

    opens_the_search(cx, handle, &workspace);
    turns_the_chips_on(cx, handle);
    light_on(cx, handle, &workspace, &format!("Thread {WEB_IN}"));
    press(cx, handle, "enter");
    the_thread_is_in_front(cx, handle, &workspace, WEB, API, &written, &mut held);
    let lit_before = lit_at(cx, &workspace, WEB);

    // The Thread that was gone to is gone while the person is in it: its file is, and so is its place among the Threads that the next read has. Back brings the search with what is there.
    std::fs::remove_file(&file).expect("the file goes");
    let without = Arc::new(Index::build(others()));
    run(cx, handle, &workspace, move |ws, _, _| ws.goto.set_test_words(without));
    goes_back(cx, handle, &workspace);
    let after = said_by_the_search(cx, &workspace);
    held.that(after.is_some(), || "Back brought the search in front".to_string());
    let after = after.unwrap_or_default();
    held.that(after.contains("filters: author=you period=week archive=hidden"), || format!("the chips are on:\n{after}"));
    held.that(after.lines().next().is_some_and(|line| line.ends_with(", 1 result")) && !after.contains(WEB_IN), || format!("the Thread that is gone is not listed:\n{after}"));
    held.that(lit_line(&after).contains(&format!("Thread {API_IN}")), || format!("the light is on the row that is left: {}", lit_line(&after)));
    let before_return = facts_of(&after);

    // Return is the pick of the message that was chosen, which cannot be gone to: nothing is opened in its place and nobody moves, a line says why, and the search is not put away, with its words and its chips.
    press(cx, handle, "enter");
    let still = said_by_the_search(cx, &workspace);
    held.that(still.is_some(), || "the search is still in front".to_string());
    let facts = facts_of(&still.unwrap_or_default());
    held.that(facts == before_return, || format!("the words, the chips and the row are as they were:\n{before_return:#?}\nnot\n{facts:#?}"));
    let place = at(cx, &workspace);
    held.that(place == (0, WEB), || format!("nobody moved: the keyboard is in the pane that had it: {place:?}"));
    held.that(lit_at(cx, &workspace, API).is_none(), || "the message of the other Thread is not lit: it is not the one that was chosen".to_string());
    let kept = lit_at(cx, &workspace, WEB);
    held.that(kept == lit_before, || format!("the Thread that is gone was not touched: {kept:?} (was {lit_before:?})"));
    held.that(tabs_of(cx, &workspace) == 1, || "no Thread was opened".to_string());
    let lines = heard.borrow().clone();
    held.that(lines.len() == 1 && !lines[0].is_empty(), || format!("one line says that the Thread is not there any more: {lines:?}"));

    // A new pick: Return on the row that is lit now is the pick of that row, and Back brings the search as it was left.
    press(cx, handle, "enter");
    let place = at(cx, &workspace);
    held.that(place == (0, API), || format!("the Thread that is lit came to the front: {place:?}"));
    let (lit, wanted) = (lit_at(cx, &workspace, API), the_said(cx, &workspace, API));
    held.that(lit == Some(wanted), || format!("its message is lit: {lit:?} (wanted {wanted})"));
    held.that(tabs_of(cx, &workspace) == 1, || "no Thread was opened a second time".to_string());
    goes_back(cx, handle, &workspace);
    let again = said_by_the_search(cx, &workspace).unwrap_or_default();
    held.that(again.contains("filters: author=you period=week archive=hidden") && again.lines().next().is_some_and(|line| line.ends_with(", 1 result")), || format!("Back brings the search again, with its chips:\n{again}"));
    held.all();
}

#[gpui_kit::test]
fn a_row_of_a_project_that_the_window_stopped_listing_opens_nothing_and_moves_nobody(cx: &mut TestAppContext) {
    let ((_guard, handle, workspace), api, web) = stand(cx);
    let written = writes_in(cx, handle, &workspace, API);
    let (heard, _listening) = tell_lines(cx, &workspace);
    let mut held = Held::default();
    looks_through(cx, handle, &workspace, all_threads(&api, &web, 1), &[&api, &web]);

    opens_the_search(cx, handle, &workspace);
    turns_the_chips_on(cx, handle);
    let told = light_on(cx, handle, &workspace, &format!("Thread {WEB_IN}"));
    held.that(told.lines().next().is_some_and(|line| line.ends_with(", 2 results")), || format!("both alike messages are listed:\n{told}"));

    // The project of the Codex Thread is taken out of the lists while the search stands open (what the search lists is made again when the Threads are read, and not before): Return on its row opens nothing and says why.
    looks_through(cx, handle, &workspace, all_threads(&api, &web, 1), &[&api]);
    press(cx, handle, "enter");
    // The search is not put away by a pick that went nowhere: it is in front as it was left, with its words and its chips, and lists what is looked through now.
    let after = said_by_the_search(cx, &workspace);
    held.that(after.is_some(), || "the pick that went nowhere did not put the search away".to_string());
    let after = after.unwrap_or_default();
    held.that(after.contains("filters: author=you period=week archive=hidden"), || format!("the chips are on:\n{after}"));
    held.that(after.lines().next().is_some_and(|line| line.contains("cache") && line.ends_with(", 1 result")) && !after.contains(WEB_IN), || format!("the words are as they were, and the project that is not looked through is not listed:\n{after}"));
    held.that(lit_line(&after).contains(&format!("Thread {API_IN}")), || format!("the light is on the row that is listed: {}", lit_line(&after)));
    let place = at(cx, &workspace);
    held.that(place == (0, API), || format!("nobody moved: the keyboard is in the pane that had it: {place:?}"));
    held.that(lit_at(cx, &workspace, WEB).is_none() && lit_at(cx, &workspace, API).is_none(), || "no Thread lit a message: the Thread of a project that is not listed was not gone to, though a pane holds it".to_string());
    held.that(tabs_of(cx, &workspace) == 1, || "no Thread was opened".to_string());
    let kept = standing(cx, handle, &workspace, API);
    held.that(kept == written, || format!("what was written is as it was: {kept:?} (was {written:?})"));
    let lines = heard.borrow().clone();
    held.that(lines.len() == 1 && !lines[0].is_empty(), || format!("one line says that nothing was opened: {lines:?}"));
    // Escape puts the search away, and it is not in front again by itself.
    press(cx, handle, "escape");
    held.that(said_by_the_search(cx, &workspace).is_none(), || "Escape put the search away".to_string());
    held.all();
}
