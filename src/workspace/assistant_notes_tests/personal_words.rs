//! What a personal assistant decided is its own: kept for it in two folders of one name (the Project of a Thread and its namesake in another place), none of it is on the card of a hand-off, in the words the
//! card shows, or in the brief that is written, and what is there is what the assistant of that Project decided. The assistants and the decisions are files of the test's own; no agent is started.

use super::super::handoff_preview_window_tests::{after_two_asks, chat_of, continued_with, look_at, press_go, shown, written_with};
use super::super::limit_continue_window_tests::{no_accounts, thread_now};
use super::*;
use crate::testkit::assistants::{place, store_at};

#[gpui_kit::test]
fn what_a_personal_assistant_decided_in_two_folders_of_one_name_is_on_no_hand_off_card_and_in_no_brief_and_what_the_project_assistant_decided_is(cx: &mut TestAppContext) {
    let _accounts = no_accounts("personal-words");
    let marker = "Marker personal-words: split the parser";
    let scene = after_two_asks(cx, "personal-words", marker);

    // The Project that the Thread works in, and a folder of the same name in another place: the personal assistant is allowed in both.
    let pane = thread_now(cx, &scene).0;
    let root = cx
        .update(|cx| {
            let held = &scene.ws.read(cx).panes[&pane];
            held.project.as_ref().map(|found| found.root.clone()).or_else(|| held.terminal.read(cx).cwd.clone())
        })
        .expect("the Thread works in a folder");
    let root = crate::os_fs::canonical(&root).unwrap_or(root);
    let twin = crate::testkit::scratch::fresh("personal-words-twin").join("elsewhere").join(root.file_name().expect("a folder has a name"));
    std::fs::create_dir_all(&twin).expect("made");
    let (here_at, there_at) = (root.to_string_lossy().into_owned(), twin.to_string_lossy().into_owned());
    let (here, there) = (ProjectId::of("", &root), ProjectId::of("", &twin));

    let store = store_at(&place("personal-words"));
    let mira = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &here_at) }).expect("Mira is made");
    let both = [of_project("Ada", &here_at).allowed, of_project("Ada", &there_at).allowed].concat();
    let ada = store.create(Draft { allowed: both, ..personal("Ada") }).expect("Ada is made");
    let memory = Memory::at(crate::assistant_memory::file::place_in(&crate::testkit::scratch::fresh("decided-personal-words"))).with_clock(|| 1_000);
    let (people, decisions) = (store.clone(), memory.clone());
    cx.update(|cx| {
        scene.ws.update(cx, |ws, _| {
            ws.assistants.store = people;
            ws.assistants.notes.memory = decisions;
            ws.keep_decisions_for_hand_offs();
        })
    });
    let keep = |who: &AssistantId, project: &ProjectId, words: &str| {
        let at = Anchor::check(&store.read(), who, project).expect("the assistant is allowed in the Project");
        memory.change(|book, now| book.save(&at, words, None, now)).expect("kept")
    };
    let mine = keep(&mira, &here, "Prefer small commits PERS-MIRA.");
    keep(&ada, &here, "Answer in Russian PERS-ADA-HERE.");
    keep(&ada, &there, "Use tabs PERS-ADA-THERE.");

    // The hand-off looks at the Project of the Thread: the card and the words that it shows carry the decision of the assistant of that Project, and neither of the personal assistant's.
    look_at(cx, &scene, "Codex");
    let chat = chat_of(cx, &scene);
    let records = cx.update(|cx| chat.read(cx).handoff_card_records());
    assert_eq!(records.len(), 1, "one decision is on the card: {records:?}");
    assert!(records[0].contains(mine.as_str()), "and it is the decision of the assistant of the Project: {records:?}");
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(words.contains("PERS-MIRA"), "what the assistant of the Project decided is in what would be sent:\n{words}");
    assert!(!words.contains("PERS-ADA"), "what the personal assistant decided is in neither folder's share of it:\n{words}");

    // What is written for the next agent to read is what the card showed, and none of the personal assistant's words is in any file.
    press_go(cx, &scene);
    assert!(continued_with(&thread_now(cx, &scene).1, "Codex"), "the switch went on");
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed");
    assert!(written_with("PERS-ADA").is_empty(), "and the personal assistant's words are in no file");
    assert_eq!((memory.read().of(&ada, &here).count(), memory.read().of(&ada, &there).count()), (1, 1), "while the personal assistant keeps both of its decisions, each in its own Project");
}
