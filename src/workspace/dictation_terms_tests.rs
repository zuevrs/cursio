//! The corrected words of a person at the window's level (`dictation_target.rs`): which entries a Thread is given by the project and the computer it is in, what the program of a terminal is never given,
//! what a press on the offer to keep a word writes, and a word that was kept and is used again after a restart, in the project it was kept for and in no other. The window is GPUI's test window over
//! panes that no server knows, the speech is the test's own words, nothing is heard and no agent runs, and the config file is a scratch file.

use super::dictation_target::Arrival;
use super::dictation_target_tests::{Scene, another_tab, arrive, begin, bytes_of, draft_of, go_to, say, say_and_send, scene};
use super::limit_continue_window_tests::no_accounts;
use super::*;
use crate::config::voice_terms::{TermEdit, VoiceTerm};
use crate::config_edit::{Pick, save_in};
use crate::dictation::terms::Here;
use crate::dictation::terms::learn::{self, Correction, Scope};
use gpui_kit::{Subscription, TestAppContext};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

/// A project that is on this computer, and a project of a computer that is called `box`.
const APP: &str = "/w/app";
const OTHER: &str = "/w/other";

fn here_in(project: &str) -> Here<'_> {
    Here { project: Some(project), ..Here::default() }
}

/// The Thread of `pane` is in the project at `folder`. The window finds the project of a pane by the pane's folder on the disk (`follow_projects`, in every frame), and the folders of these
/// projects are not on this computer, so a pane that kept its folder would have the project given here taken off again by the first frame that follows. A pane that has no folder is not
/// looked at, and keeps the project that it was given.
fn in_project(cx: &mut TestAppContext, s: &Scene, pane: PaneId, folder: &str) {
    let found = crate::projects::Found::new(folder.into(), None);
    cx.update(|cx| {
        s.workspace.update(cx, |ws, cx| {
            let pane = ws.panes.get_mut(&pane).expect("the pane");
            pane.project = Some(found);
            pane.terminal.update(cx, |terminal, _| terminal.cwd = None);
        })
    });
}

/// The settings of the person are these words of the file.
fn settings(cx: &mut TestAppContext, s: &Scene, text: &str) {
    let config = crate::config::Config::parse(text).expect("a file that reads");
    cx.update(|cx| s.workspace.update(cx, |ws, _| ws.config = config));
}

/// What was asked of the file, as the edits of the list: the offers that were kept, and nothing else.
fn listen(cx: &mut TestAppContext, s: &Scene) -> (Rc<RefCell<Vec<TermEdit>>>, Subscription) {
    let asked: Rc<RefCell<Vec<TermEdit>>> = Rc::default();
    let into = asked.clone();
    let sub = cx.update(|cx| {
        cx.subscribe(&s.workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(Pick::VoiceTerm(edit)) = event {
                into.borrow_mut().push(edit.clone());
            }
        })
    });
    (asked, sub)
}

/// The words of the person's last talk in `pane`, said as they were said, with the talk number `talk`: the keyboard is in the Thread, at the end of its field.
fn said_in(cx: &mut TestAppContext, s: &Scene, pane: PaneId, talk: u64, words: &str) -> (Arrival, String) {
    go_to(cx, s, pane);
    let end = cx.update(|cx| s.workspace.read(cx).panes[&pane].chat.as_ref().expect("the Thread").read(cx).draft(cx).len());
    select(cx, s, pane, end..end);
    let seat = begin(cx, s, talk);
    let arrival = arrive(cx, s, &seat, true, &say(words));
    (arrival, draft_of(cx, s, pane))
}

/// The person selects `range` of the field of the Thread of `pane`.
fn select(cx: &mut TestAppContext, s: &Scene, pane: PaneId, range: Range<usize>) {
    cx.update_window(s.handle, |_, window, cx| {
        let composer = s.workspace.read(cx).panes[&pane].chat.as_ref().expect("the Thread").read(cx).composer.clone();
        composer.update(cx, |input, cx| {
            input.set_selected_range(range, cx);
            input.focus(window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
}

/// The person types `text`, over what is selected.
fn type_over(cx: &mut TestAppContext, s: &Scene, text: &str) {
    cx.simulate_input(s.handle, text);
    cx.run_until_parked();
}

/// The words stand as they are for longer than a difference in them takes to be read as a correction.
fn stand_still(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_millis(1500));
    cx.run_until_parked();
}

/// The press of `All projects` or `This project` on the offer over the field of the Thread of `pane`.
fn keep(cx: &mut TestAppContext, s: &Scene, pane: PaneId, everywhere: bool) {
    cx.update_window(s.handle, |_, window, cx| {
        let chat = s.workspace.read(cx).panes[&pane].chat.clone().expect("the Thread");
        chat.update(cx, |chat, cx| chat.keep_term_for_test(everywhere, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

const ENTRIES: &str = r#"
[[voice_term]]
heard = "аппа"
text = "App"
project = "/w/app"

[[voice_term]]
heard = "курсио"
text = "Cursio"

[[voice_term]]
heard = "курсио"
text = "Other"
project = "/w/other"
"#;

#[gpui_kit::test]
fn the_entries_of_a_project_are_given_to_its_threads_the_ones_for_every_project_to_all_and_the_project_comes_first(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-terms-scopes");
    let s = scene(cx, 72000);
    let [_, other] = another_tab(cx, &s, 72010, "two");
    let [_, none] = another_tab(cx, &s, 72020, "three");
    in_project(cx, &s, s.thread, APP);
    in_project(cx, &s, other, OTHER);
    settings(cx, &s, ENTRIES);
    assert_eq!(said_in(cx, &s, s.thread, 1, "аппа и курсио"), (Arrival::Typed, "App и Cursio ".to_string()), "the project has its entry and the one for all of them");
    assert_eq!(said_in(cx, &s, other, 2, "аппа и курсио"), (Arrival::Typed, "аппа и Other ".to_string()), "another project has not the first, and its own entry is used before the one for all");
    assert_eq!(said_in(cx, &s, none, 3, "аппа и курсио"), (Arrival::Typed, "аппа и Cursio ".to_string()), "a Thread with no project has the ones for all of them only");
}

#[gpui_kit::test]
fn an_entry_of_another_computer_or_of_a_project_that_was_taken_out_is_not_used_and_the_ones_for_all_projects_still_are(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-terms-places");
    let s = scene(cx, 72100);
    in_project(cx, &s, s.thread, APP);
    let text = format!(
        "{ENTRIES}\n[[voice_term]]\nheard = \"бокс\"\ntext = \"Box\"\nproject = \"/w/app\"\nmachine = \"box\"\n\n[[voice_term]]\nheard = \"вместе\"\ntext = \"Together\"\n\n[projects.\"/w/app\"]\nremoved = true\n"
    );
    settings(cx, &s, &text);
    assert_eq!(said_in(cx, &s, s.thread, 1, "бокс и аппа и вместе"), (Arrival::Typed, "бокс и аппа и Together ".to_string()), "the project was taken out of the list: its entries wait, the ones for all do not");
    // The same folder is another place on another computer: this window is the computer `box`, and the entry of that project there is used, and no entry of the same folder here.
    settings(cx, &s, "[[voice_term]]\nheard = \"аппа\"\ntext = \"Here\"\nproject = \"/w/app\"\n\n[[voice_term]]\nheard = \"бокс\"\ntext = \"Box\"\nproject = \"/w/app\"\nmachine = \"box\"\n");
    cx.update(|cx| s.workspace.update(cx, |ws, _| ws.machine = Some("box".to_string())));
    assert_eq!(said_in(cx, &s, s.thread, 2, "аппа бокс"), (Arrival::Typed, "бокс и аппа и Together аппа Box ".to_string()), "on that computer the entry of the folder here is not used, and the one of that computer is");
}

#[gpui_kit::test]
fn the_program_of_a_terminal_is_given_the_words_that_were_said_and_a_send_word_still_presses_return(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-terms-terminal");
    let s = scene(cx, 72200);
    settings(cx, &s, "[[voice_term]]\nheard = \"tests\"\ntext = \"Tests\"\n");
    go_to(cx, &s, s.shell);
    let seat = begin(cx, &s, 1);
    let before = bytes_of(cx, &s, s.shell);
    assert_eq!(arrive(cx, &s, &seat, true, &say_and_send("run the tests")), Arrival::Sent);
    let after = bytes_of(cx, &s, s.shell);
    let typed: String = after[before.len()..].iter().map(|bytes| String::from_utf8_lossy(bytes).into_owned()).collect();
    assert!(typed.contains("run the tests") && !typed.contains("Tests"), "what a program reads is what was said: {typed:?}");
    assert!(typed.ends_with('\r'), "and the send word pressed Return, as it did: {typed:?}");
}

#[gpui_kit::test]
fn a_press_on_the_offer_asks_for_the_entry_of_the_place_it_was_made_for_and_for_nothing_that_the_entries_have_outgrown(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-terms-keep");
    let s = scene(cx, 72300);
    in_project(cx, &s, s.thread, APP);
    let (asked, _sub) = listen(cx, &s);
    let one = Correction { heard: "курсио".into(), text: "Cursio".into() };
    let made = |terms: &[VoiceTerm], scope| learn::offer(&one, scope, terms, here_in(APP), &[]).expect("an offer");
    let keep_it = |cx: &mut TestAppContext, offer: &learn::Offer| {
        cx.update(|cx| s.workspace.update(cx, |ws, cx| ws.keep_term(s.thread, offer, None, Some(APP.to_string()), cx)));
        cx.run_until_parked();
    };
    // For the project: one entry, for that folder.
    let for_project = made(&[], Scope::Project);
    keep_it(cx, &for_project);
    assert_eq!(*asked.borrow(), [TermEdit::Add(VoiceTerm { heard: "курсио".into(), text: "Cursio".into(), project: Some(APP.into()), machine: None })]);
    // For every project: the entry has no folder.
    asked.borrow_mut().clear();
    let for_all = made(&[], Scope::AllProjects);
    keep_it(cx, &for_all);
    assert_eq!(*asked.borrow(), [TermEdit::Add(VoiceTerm { heard: "курсио".into(), text: "Cursio".into(), project: None, machine: None })]);
    // The entries of the file changed while the offer stood: the offer was made for a list that is not the list, and nothing is asked of the file.
    asked.borrow_mut().clear();
    settings(cx, &s, "[[voice_term]]\nheard = \"курсио\"\ntext = \"Курсио\"\nproject = \"/w/app\"\n");
    keep_it(cx, &for_project);
    assert!(asked.borrow().is_empty(), "the project has other words for these words now than when the offer was made");
    // An offer that was made against the entry that is there is kept as a change of it, and says which words it was.
    let changes = made(&cx.update(|cx| s.workspace.read(cx).config.voice_terms.clone()), Scope::Project);
    keep_it(cx, &changes);
    let was = VoiceTerm { heard: "курсио".into(), text: "Курсио".into(), project: Some(APP.into()), machine: None };
    assert_eq!(*asked.borrow(), [TermEdit::Replace { was: was.clone(), now: VoiceTerm { text: "Cursio".into(), ..was } }]);
}

#[gpui_kit::test]
fn a_word_put_right_by_hand_is_kept_through_the_file_and_used_after_a_restart_in_its_project_and_in_all_when_it_was_kept_for_all(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-terms-restart");
    let s = scene(cx, 72400);
    let [_, other] = another_tab(cx, &s, 72410, "two");
    in_project(cx, &s, s.thread, APP);
    in_project(cx, &s, other, OTHER);
    let (asked, _sub) = listen(cx, &s);
    let dir = crate::testkit::scratch::fresh("dictation-terms-restart-file");
    let path = dir.join("config.toml");
    std::fs::write(&path, "# my settings\n").unwrap();
    // What the settings do with the entries that the window asks to be kept, and a start of the window after it: the file is written by the same door, and read again.
    let restart = |cx: &mut TestAppContext, asked: &Rc<RefCell<Vec<TermEdit>>>| {
        for edit in asked.borrow_mut().drain(..) {
            save_in(&path, &Pick::VoiceTerm(edit).changes()).unwrap();
        }
        settings(cx, &s, &std::fs::read_to_string(&path).unwrap());
    };
    // Russian: the name is put right in the project's Thread and kept for the project.
    assert_eq!(said_in(cx, &s, s.thread, 1, "открой курсио"), (Arrival::Typed, "открой курсио ".to_string()), "nothing is kept yet, so nothing is changed");
    select(cx, &s, s.thread, 13..25);
    type_over(cx, &s, "Cursio");
    assert_eq!(draft_of(cx, &s, s.thread), "открой Cursio ");
    assert!(asked.borrow().is_empty(), "a correction that was made is not saved by itself");
    stand_still(cx);
    keep(cx, &s, s.thread, false);
    assert_eq!(asked.borrow().len(), 1);
    restart(cx, &asked);
    let written = std::fs::read_to_string(&path).unwrap();
    assert!(written.starts_with("# my settings\n") && written.contains("heard = \"курсио\"") && written.contains("project = \"/w/app\""), "{written}");
    assert_eq!(said_in(cx, &s, s.thread, 2, "и запусти курсио"), (Arrival::Typed, "открой Cursio и запусти Cursio ".to_string()), "after the restart the project has the word");
    assert_eq!(said_in(cx, &s, other, 3, "открой курсио"), (Arrival::Typed, "открой курсио ".to_string()), "and another project has not");
    // English: the other project's Thread puts a name right and keeps it for all of them.
    assert_eq!(said_in(cx, &s, other, 4, "ask open ai now").1, "открой курсио ask open ai now ");
    let at = "открой курсио ask ".len();
    select(cx, &s, other, at..at + "open ai".len());
    type_over(cx, &s, "OpenAI");
    stand_still(cx);
    keep(cx, &s, other, true);
    assert_eq!(asked.borrow().len(), 1);
    restart(cx, &asked);
    assert_eq!(said_in(cx, &s, other, 5, "open ai").1, "открой курсио ask OpenAI now OpenAI ", "where it was kept for");
    assert_eq!(said_in(cx, &s, s.thread, 6, "и open ai").1, "открой Cursio и запусти Cursio и OpenAI ", "and in the project that the word was not put right in");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_thread_that_moves_to_another_project_keeps_the_offer_for_the_project_the_words_were_typed_in_and_the_next_talk_uses_the_new_project(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-terms-switch");
    let s = scene(cx, 72500);
    in_project(cx, &s, s.thread, APP);
    let (asked, _sub) = listen(cx, &s);
    settings(cx, &s, "[[voice_term]]\nheard = \"аппа\"\ntext = \"App\"\nproject = \"/w/app\"\n\n[[voice_term]]\nheard = \"аппа\"\ntext = \"Other\"\nproject = \"/w/other\"\n");
    assert_eq!(said_in(cx, &s, s.thread, 1, "открой курсио").1, "открой курсио ");
    select(cx, &s, s.thread, 13..25);
    type_over(cx, &s, "Cursio");
    stand_still(cx);
    // The Thread is moved to the other project while the offer stands: the words were typed in the first one, and the entry is for it.
    in_project(cx, &s, s.thread, OTHER);
    keep(cx, &s, s.thread, false);
    assert_eq!(*asked.borrow(), [TermEdit::Add(VoiceTerm { heard: "курсио".into(), text: "Cursio".into(), project: Some(APP.into()), machine: None })]);
    // The next talk is in the new project, and that project's entries are the ones it is given.
    assert_eq!(said_in(cx, &s, s.thread, 2, "аппа").1, "открой Cursio Other ");
}
