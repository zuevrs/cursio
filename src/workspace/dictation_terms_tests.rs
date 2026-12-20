//! The corrected words of a person at the window's level (`dictation_target.rs`): which entries a Thread is given by the project and the computer it is in, what the program of a terminal is never given,
//! what a press on the offer to keep a word writes (and never writes: an offer that the settings have outgrown, a project of another computer that has the path of one taken out here), and a word that was
//! kept and is used again after a restart, after Settings changed it or took it out, in the project it was kept for and in no other. The window is GPUI's test window over panes that no server knows,
//! the speech is the test's own words, nothing is heard and no agent runs, and the config file is a scratch file.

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

/// The words that a talk of `pane` wrote, and none of what stood in the field before them.
fn written_in(cx: &mut TestAppContext, s: &Scene, pane: PaneId, talk: u64, words: &str) -> String {
    let before = draft_of(cx, s, pane);
    let (_, after) = said_in(cx, s, pane, talk, words);
    after.strip_prefix(before.as_str()).expect("the words are written after what stood there").to_string()
}

/// What the offer over the field of the Thread of `pane` says: the words heard, the words to type, and whether it can keep them for the project and for all projects.
fn offered_in(cx: &mut TestAppContext, s: &Scene, pane: PaneId) -> Option<(String, String, bool, bool)> {
    cx.update(|cx| s.workspace.read(cx).panes[&pane].chat.as_ref().expect("the Thread").read(cx).term_offer_for_test())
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

/// What the Thread of `pane` waits for after a press on its offer: the words that the answer is for. They are the whole of what the talk wrote, as it stands (`открой Cursio`), and not only the word that
/// was put right.
fn held_in(cx: &mut TestAppContext, s: &Scene, pane: PaneId) -> Option<String> {
    cx.update(|cx| s.workspace.read(cx).panes[&pane].chat.as_ref().expect("the Thread").read(cx).term_asked_for_test())
}

/// Why the offer over the field of the Thread of `pane` stands again after an entry was not kept.
fn trouble_in(cx: &mut TestAppContext, s: &Scene, pane: PaneId) -> Option<String> {
    cx.update(|cx| s.workspace.read(cx).panes[&pane].chat.as_ref().expect("the Thread").read(cx).term_trouble_for_test())
}

/// The shell wrote the file for `edit`, or could not and says why in `problem`.
fn written(cx: &mut TestAppContext, s: &Scene, edit: &TermEdit, problem: Option<&str>) {
    cx.update(|cx| s.workspace.update(cx, |ws, cx| ws.term_written(edit, problem, cx)));
    cx.run_until_parked();
}

/// The Thread of `pane` has a correction of its last talk over the field, and the offer to keep it, for the project it is in.
fn corrected_in(cx: &mut TestAppContext, s: &Scene, pane: PaneId) {
    assert_eq!(said_in(cx, s, pane, 1, "открой курсио").1, "открой курсио ");
    select(cx, s, pane, 13..25);
    type_over(cx, s, "Cursio");
    stand_still(cx);
    assert!(offered_in(cx, s, pane).is_some(), "the correction is offered");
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

#[gpui_kit::test]
fn the_same_folder_on_another_computer_is_not_taken_out_of_the_list_by_what_the_file_says_of_the_folder_here(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-terms-far");
    let s = scene(cx, 72700);
    in_project(cx, &s, s.thread, APP);
    let (asked, _sub) = listen(cx, &s);
    // The folder here is taken out of the list. The computer `box` has a project at that path too, which this file never lists and so never takes out: its entry stands.
    settings(
        cx,
        &s,
        "[projects.\"/w/app\"]\nremoved = true\n\n[[voice_term]]\nheard = \"бокс\"\ntext = \"Box\"\nproject = \"/w/app\"\nmachine = \"box\"\n",
    );
    cx.update(|cx| s.workspace.update(cx, |ws, _| ws.machine = Some("box".to_string())));
    assert_eq!(written_in(cx, &s, s.thread, 1, "открой бокс"), "открой Box ", "the entry of the project on that computer is used");
    assert_eq!(written_in(cx, &s, s.thread, 2, "и курсио"), "и курсио ");
    let at = draft_of(cx, &s, s.thread).rfind("курсио").expect("the name");
    select(cx, &s, s.thread, at..at + "курсио".len());
    type_over(cx, &s, "Cursio");
    stand_still(cx);
    assert_eq!(offered_in(cx, &s, s.thread), Some(("курсио".into(), "Cursio".into(), true, true)), "that project can be offered the word, as well as every project");
    keep(cx, &s, s.thread, false);
    assert_eq!(
        *asked.borrow(),
        [TermEdit::Add(VoiceTerm { heard: "курсио".into(), text: "Cursio".into(), project: Some(APP.into()), machine: Some("box".into()) })],
        "it is kept for that folder on that computer, and for no folder here"
    );
    // On this computer the same word is in a project that is taken out: only every project is offered it.
    asked.borrow_mut().clear();
    cx.update(|cx| s.workspace.update(cx, |ws, _| ws.machine = None));
    assert_eq!(written_in(cx, &s, s.thread, 3, "и курсио"), "и курсио ", "the entry of the computer `box` is not one of this computer");
    let at = draft_of(cx, &s, s.thread).rfind("курсио").expect("the name");
    select(cx, &s, s.thread, at..at + "курсио".len());
    type_over(cx, &s, "Cursio");
    stand_still(cx);
    assert_eq!(offered_in(cx, &s, s.thread), Some(("курсио".into(), "Cursio".into(), false, true)), "a project that is taken out of the list here has none for itself");
    assert!(asked.borrow().is_empty(), "and nothing is kept until it is pressed");
}

#[gpui_kit::test]
fn words_kept_for_a_project_and_for_all_follow_a_change_and_a_removal_in_settings_through_a_restart_and_never_leave_their_place(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-terms-settings");
    let s = scene(cx, 72600);
    let [_, other] = another_tab(cx, &s, 72610, "two");
    in_project(cx, &s, s.thread, APP);
    in_project(cx, &s, other, OTHER);
    let (asked, _sub) = listen(cx, &s);
    let dir = crate::testkit::scratch::fresh("dictation-terms-settings-file");
    let path = dir.join("config.toml");
    std::fs::write(&path, "# my settings\n").unwrap();
    // What Settings does with an edit of the list, and a start of the window after it: the file is written by the same door, and read again.
    let restart = |cx: &mut TestAppContext, edits: Vec<TermEdit>| {
        for edit in edits {
            save_in(&path, &Pick::VoiceTerm(edit).changes()).unwrap();
        }
        settings(cx, &s, &std::fs::read_to_string(&path).unwrap());
    };
    // Two corrections are put right in the Thread of the first project: one is kept for that project, the other for all of them.
    assert_eq!(written_in(cx, &s, s.thread, 1, "ask open ai now"), "ask open ai now ", "nothing is kept yet");
    select(cx, &s, s.thread, 4..4 + "open ai".len());
    type_over(cx, &s, "OpenAI");
    stand_still(cx);
    keep(cx, &s, s.thread, false);
    assert_eq!(written_in(cx, &s, s.thread, 2, "see git hub"), "see git hub ");
    let at = draft_of(cx, &s, s.thread).rfind("git hub").expect("the name");
    select(cx, &s, s.thread, at..at + "git hub".len());
    type_over(cx, &s, "GitHub");
    stand_still(cx);
    keep(cx, &s, s.thread, true);
    let project_term = VoiceTerm { heard: "open ai".into(), text: "OpenAI".into(), project: Some(APP.into()), machine: None };
    let global_term = VoiceTerm { heard: "git hub".into(), text: "GitHub".into(), project: None, machine: None };
    assert_eq!(*asked.borrow(), [TermEdit::Add(project_term.clone()), TermEdit::Add(global_term.clone())], "one entry with the folder, one with none");
    let kept: Vec<TermEdit> = asked.borrow_mut().drain(..).collect();
    restart(cx, kept);
    assert_eq!(written_in(cx, &s, s.thread, 3, "open ai and git hub"), "OpenAI and GitHub ", "after the restart the project has both");
    assert_eq!(written_in(cx, &s, other, 4, "open ai and git hub"), "open ai and GitHub ", "another project has the one for all, and not the one that was kept for the first");
    // Settings puts other words in the entry of the project: after the next start they are the ones used there, and no other project is given them.
    let changed = VoiceTerm { text: "Open AI".into(), ..project_term.clone() };
    restart(cx, vec![TermEdit::Replace { was: project_term, now: changed.clone() }]);
    assert_eq!(written_in(cx, &s, s.thread, 5, "open ai"), "Open AI ");
    assert_eq!(written_in(cx, &s, other, 6, "open ai"), "open ai ");
    // Settings takes the entry for all projects out: no project has it, and the one of the first stays where it was.
    restart(cx, vec![TermEdit::Remove(global_term)]);
    assert_eq!(written_in(cx, &s, other, 7, "git hub"), "git hub ");
    assert_eq!(written_in(cx, &s, s.thread, 8, "git hub and open ai"), "git hub and Open AI ");
    // And the entry of the project: the last one takes the list with it, and what else the file says stays.
    restart(cx, vec![TermEdit::Remove(changed)]);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("# my settings\n") && !text.contains("voice_term"), "{text}");
    assert_eq!(written_in(cx, &s, s.thread, 9, "open ai"), "open ai ");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn an_offer_that_the_settings_have_outgrown_is_never_kept_in_a_wider_place_nor_over_an_entry_that_is_gone(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-terms-outgrown");
    let s = scene(cx, 72800);
    in_project(cx, &s, s.thread, APP);
    let (asked, _sub) = listen(cx, &s);
    let one = Correction { heard: "курсио".into(), text: "Cursio".into() };
    let made = |terms: &[VoiceTerm], scope| learn::offer(&one, scope, terms, here_in(APP), &[]).expect("an offer");
    let press = |cx: &mut TestAppContext, offer: &learn::Offer, project: Option<&str>| {
        cx.update(|cx| s.workspace.update(cx, |ws, cx| ws.keep_term(s.thread, offer, None, project.map(str::to_string), cx)));
        cx.run_until_parked();
    };
    let for_project = made(&[], Scope::Project);
    let for_all = made(&[], Scope::AllProjects);
    // The project is taken out of the list while its offer stands: nothing is kept, and the offer for the project is not turned into one for all of them.
    settings(cx, &s, "[projects.\"/w/app\"]\nremoved = true\n");
    press(cx, &for_project, Some(APP));
    assert!(asked.borrow().is_empty(), "a project that is taken out of the list has no entries of its own to be kept");
    // A press that carries no project is no press for a project either.
    settings(cx, &s, "# no words\n");
    press(cx, &for_project, None);
    assert!(asked.borrow().is_empty(), "the offer for the project is not the one for all of them when the place it was made in is not known");
    // The project got other words for these words while the offer for all projects stood: that offer said that it had none.
    settings(cx, &s, "[[voice_term]]\nheard = \"курсио\"\ntext = \"Курсио\"\nproject = \"/w/app\"\n");
    press(cx, &for_all, Some(APP));
    assert!(asked.borrow().is_empty(), "the offer for all projects said nothing of the words of this project, which the project uses before it");
    // An offer to change an entry does not put the entry back when Settings took it out meanwhile.
    let changes = made(&cx.update(|cx| s.workspace.read(cx).config.voice_terms.clone()), Scope::Project);
    settings(cx, &s, "# no words\n");
    press(cx, &changes, Some(APP));
    assert!(asked.borrow().is_empty(), "the entry that the offer was to change is gone, and what it says is a new one");
    // None of that refuses everything: the offer that still says what is kept is kept, once.
    press(cx, &for_project, Some(APP));
    assert_eq!(*asked.borrow(), [TermEdit::Add(VoiceTerm { heard: "курсио".into(), text: "Cursio".into(), project: Some(APP.into()), machine: None })]);
}

#[gpui_kit::test]
fn a_press_on_an_offer_whose_entry_is_kept_already_writes_nothing_and_the_offer_goes(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-terms-kept-already");
    let s = scene(cx, 73100);
    in_project(cx, &s, s.thread, APP);
    let (asked, _sub) = listen(cx, &s);
    corrected_in(cx, &s, s.thread);
    // Settings kept the very same entry while the offer stood (in another window, or by hand).
    settings(cx, &s, "[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\nproject = \"/w/app\"\n");
    keep(cx, &s, s.thread, false);
    assert!(asked.borrow().is_empty(), "the entry is kept already, and a second one is not written beside it");
    assert_eq!((offered_in(cx, &s, s.thread), held_in(cx, &s, s.thread), trouble_in(cx, &s, s.thread)), (None, None, None), "what was asked for is so, and the Thread has nothing more to hold");
}

#[gpui_kit::test]
fn a_press_that_the_list_refuses_gives_the_offer_back_with_the_reason_and_the_same_press_keeps_it_when_there_is_room(cx: &mut TestAppContext) {
    use crate::config::voice_terms::{MOST_TERMS, Refusal};
    let _store = no_accounts("dictation-terms-refused");
    let s = scene(cx, 73200);
    in_project(cx, &s, s.thread, APP);
    let (asked, _sub) = listen(cx, &s);
    corrected_in(cx, &s, s.thread);
    let offered = offered_in(cx, &s, s.thread);
    // The list is full when the offer is pressed: nothing is written, and the offer is back with the reason where it was.
    let full: String = (0..MOST_TERMS).map(|n| format!("[[voice_term]]\nheard = \"слово{n}\"\ntext = \"w{n}\"\n\n")).collect();
    settings(cx, &s, &full);
    keep(cx, &s, s.thread, false);
    assert!(asked.borrow().is_empty());
    assert_eq!(offered_in(cx, &s, s.thread), offered, "the same offer, for the same words");
    assert_eq!(trouble_in(cx, &s, s.thread), Some(learn::refusal_words(Refusal::Full).to_string()));
    assert_eq!(draft_of(cx, &s, s.thread), "открой Cursio ", "the words are as the person left them");
    // Room is made, and the same press asks for the entry of the project once.
    settings(cx, &s, "# room\n");
    keep(cx, &s, s.thread, false);
    let entry = VoiceTerm { heard: "курсио".into(), text: "Cursio".into(), project: Some(APP.into()), machine: None };
    assert_eq!(*asked.borrow(), [TermEdit::Add(entry.clone())]);
    assert_eq!((offered_in(cx, &s, s.thread), held_in(cx, &s, s.thread).as_deref()), (None, Some("открой Cursio")), "the Thread waits for the file, for the words as they stand");
    written(cx, &s, &TermEdit::Add(entry), None);
    assert_eq!((held_in(cx, &s, s.thread), offered_in(cx, &s, s.thread), trouble_in(cx, &s, s.thread)), (None, None, None));
}

#[gpui_kit::test]
fn a_write_that_failed_gives_the_offer_back_for_the_project_it_was_made_in_and_is_applied_once_when_it_goes_through(cx: &mut TestAppContext) {
    let _store = no_accounts("dictation-terms-write-fails");
    let s = scene(cx, 73300);
    in_project(cx, &s, s.thread, APP);
    let (asked, _sub) = listen(cx, &s);
    corrected_in(cx, &s, s.thread);
    let offered = offered_in(cx, &s, s.thread);
    keep(cx, &s, s.thread, false);
    let edit = TermEdit::Add(VoiceTerm { heard: "курсио".into(), text: "Cursio".into(), project: Some(APP.into()), machine: None });
    assert_eq!(*asked.borrow(), [edit.clone()]);
    assert_eq!((offered_in(cx, &s, s.thread), held_in(cx, &s, s.thread).as_deref()), (None, Some("открой Cursio")));
    // The file could not be written: the card is back over the field with what the shell says, and nothing else about the Thread has changed.
    written(cx, &s, &edit, Some("cannot write the settings file; nothing was changed"));
    assert_eq!(offered_in(cx, &s, s.thread), offered);
    assert_eq!(trouble_in(cx, &s, s.thread).as_deref(), Some("cannot write the settings file; nothing was changed"));
    assert_eq!(draft_of(cx, &s, s.thread), "открой Cursio ");
    // The Thread is taken to the other project meanwhile: the same press is still for the project that the words were typed in, and asks for that entry again, once.
    in_project(cx, &s, s.thread, OTHER);
    keep(cx, &s, s.thread, false);
    assert_eq!(*asked.borrow(), [edit.clone(), edit.clone()], "the same entry, for the same project");
    written(cx, &s, &edit, None);
    assert_eq!((offered_in(cx, &s, s.thread), held_in(cx, &s, s.thread), trouble_in(cx, &s, s.thread)), (None, None, None), "kept: the card is gone");
    // What the shell says of a write that is over cannot bring the card back, and an answer for another entry is nobody's.
    written(cx, &s, &edit, Some("late"));
    written(cx, &s, &TermEdit::Remove(VoiceTerm { heard: "x".into(), text: "y".into(), project: None, machine: None }), Some("other"));
    assert_eq!((offered_in(cx, &s, s.thread), trouble_in(cx, &s, s.thread)), (None, None));
    assert_eq!(asked.borrow().len(), 2, "nothing was asked a third time");
}
