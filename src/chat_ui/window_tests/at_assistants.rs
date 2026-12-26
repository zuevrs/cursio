//! `@` and the assistants (`Offer::Assistant`, `hand_over.rs`): the rows that the window gives for a word, what choosing one tells the window and what it leaves alone. The window is given the
//! assistants by hand (`set_assistants_source`): no assistant is kept, no agent is started, and nothing is sent. What the window does with what it is told is the business of
//! `workspace/handover_card_tests.rs`.

use super::*;
use crate::chat_offer::AssistantRow;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

fn row(id: &str, name: &str, about: &str, cannot: Option<&str>) -> AssistantRow {
    AssistantRow { destination: None, id: id.to_string(), name: name.to_string(), about: about.to_string(), whose: None, cannot: cannot.map(str::to_string) }
}

/// The name of two assistants that begin alike for a long way: a name that the list cuts, as a person makes one.
const TWIN_NAME: &str = "Reviewer of the long running migrations";

/// A window over a project of this run's own, given two assistants of ONE name as the window gives twins (the person's own and this Project's own, each saying whose it is), and Kit, whose name
/// is his alone.
fn window_with_twins(cx: &mut TestAppContext, name: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let made = chat_window(cx, true, Vec::new());
    made.2.update(cx, |terminal, _| terminal.cwd = Some(a_project(name)));
    made.3.update(cx, |view, _| {
        view.set_threads_source(Arc::new(|_| Vec::new()));
        view.set_assistants_source(Rc::new(|typed: &str, _| {
            let typed = typed.to_lowercase();
            let mut rows = Vec::new();
            if TWIN_NAME.to_lowercase().starts_with(&typed) {
                rows.push(AssistantRow { whose: Some("Personal".to_string()), ..row("a-own", TWIN_NAME, "Claude Code", None) });
                rows.push(AssistantRow { whose: Some("alpha".to_string()), ..row("a-project", TWIN_NAME, "Claude Code", None) });
            }
            if "kit".starts_with(&typed) {
                rows.push(row("a-kit", "Kit", "Codex", None));
            }
            rows
        }));
    });
    made
}

/// The row at `at` is chosen, as a press on it or the Return on it does.
fn choose_at(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, at: usize) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx))).unwrap();
    cx.run_until_parked();
}

/// A window over a project of this run's own, given two assistants as the window would give them: Mira, who can be chosen here, and Kit, who is listed only where his name is typed in full and
/// cannot be chosen.
fn window_with_assistants(cx: &mut TestAppContext, name: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let made = chat_window(cx, true, Vec::new());
    made.2.update(cx, |terminal, _| terminal.cwd = Some(a_project(name)));
    made.3.update(cx, |view, _| {
        view.set_threads_source(Arc::new(|_| Vec::new()));
        view.set_assistants_source(Rc::new(|typed: &str, _| {
            let typed = typed.to_lowercase();
            let mut rows = Vec::new();
            if "mira".starts_with(&typed) {
                rows.push(row("a-mira", "Mira", "Claude Code", None));
            }
            if typed == "kit" {
                rows.push(row("a-kit", "Kit", "Codex", Some("Not allowed in this folder")));
            }
            rows
        }));
    });
    made
}

fn type_all(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.insert(text.to_string(), window, cx);
            })
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn offered(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows).unwrap_or_default())
}

fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, title: &str) {
    let at = offered(cx, view).iter().position(|row| row == title).unwrap_or_else(|| panic!("{title} is offered"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx))).unwrap();
    cx.run_until_parked();
}

/// What the Thread tells the window, as the window would hear it.
fn told(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<RefCell<Vec<Handing>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let hear = heard.clone();
    let subscription = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::HandOver(handing) = event {
                hear.borrow_mut().push((**handing).clone());
            }
        })
    });
    (heard, subscription)
}

#[gpui_kit::test]
fn the_assistants_stand_after_the_hints_and_before_the_files_and_a_name_narrows_them(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_assistants(cx, "at-assistant-list");
    type_all(cx, handle, &view, "see @");
    assert_eq!(offered(cx, &view), ["@folder:", "@symbol:", "@url:", "Mira", "README.md", "lib.rs"], "after what names a kind of thing and before the files");
    cx.update(|cx| {
        let rows = &view.read(cx).offering.as_ref().unwrap().rows;
        let mira = rows.iter().find(|offer| matches!(offer, Offer::Assistant(_))).unwrap();
        assert_eq!((mira.text().as_str(), mira.note().as_str()), ("", "Claude Code"), "no word of it goes into the field, and its row says its agent");
        assert!(mira.badge().is_some(), "and it is told from a file by its small tag");
    });
    type_all(cx, handle, &view, "see @mi");
    assert_eq!(offered(cx, &view), ["Mira"]);
    // The words that ask for another kind of thing name no assistant.
    type_all(cx, handle, &view, "see @folder:mi");
    assert!(!offered(cx, &view).iter().any(|title| title == "Mira"));
    type_all(cx, handle, &view, "see @thread:");
    assert!(offered(cx, &view).is_empty());
}

#[gpui_kit::test]
fn a_thread_that_is_given_no_assistants_offers_none(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    terminal.update(cx, |terminal, _| terminal.cwd = Some(a_project("at-assistant-none")));
    view.update(cx, |view, _| view.set_threads_source(Arc::new(|_| Vec::new())));
    type_all(cx, handle, &view, "see @");
    assert_eq!(offered(cx, &view), ["@folder:", "@symbol:", "@url:", "README.md", "lib.rs"], "the list is what it was where nothing gives assistants");
}

#[gpui_kit::test]
fn choosing_an_assistant_tells_the_window_what_would_go_and_changes_the_field_not_at_all(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_assistants(cx, "at-assistant-choose");
    let (heard, _subscription) = told(cx, &view);
    let file = crate::testkit::scratch::fresh("at-assistant-file").join("notes.txt");
    std::fs::write(&file, "notes").unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.attach(std::slice::from_ref(&file), cx)));
    type_all(cx, handle, &view, "check this @mir");
    choose(cx, handle, &view, "Mira");

    let heard = heard.borrow().clone();
    assert_eq!(heard.len(), 1, "the window is told once");
    let handing = &heard[0];
    assert_eq!((handing.assistant.as_str(), handing.words.as_str(), handing.typed.as_str()), ("a-mira", "check this", "@mir"), "the words without the one that named it");
    assert_eq!((handing.at, handing.draft.as_str(), handing.selection.as_str()), ("check this ".len(), "check this @mir", ""), "where it stood and what the field said");
    assert_eq!(handing.files, [file.to_string_lossy().to_string()], "the files that are attached, and no other");
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.draft(cx), "check this @mir", "the field says what it said: nothing was written over the word");
        assert_eq!(view.attached(), [file.to_string_lossy().to_string()], "no file was added or taken away");
        assert!(view.offering.is_none(), "the list is let go");
    });
}

#[gpui_kit::test]
fn two_assistants_of_one_name_are_told_apart_by_the_small_tag_and_a_name_that_is_alone_keeps_the_common_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_twins(cx, "at-assistant-twins");
    type_all(cx, handle, &view, "see @Rev");
    assert_eq!(offered(cx, &view), [TWIN_NAME, TWIN_NAME], "the two have one name, which the list cuts alike");
    cx.update(|cx| {
        let rows = &view.read(cx).offering.as_ref().unwrap().rows;
        assert_eq!(rows.iter().map(Offer::badge).collect::<Vec<_>>(), [Some("Personal"), Some("alpha")], "what tells them apart is the tag after the name, which the cut of the name does not reach");
        assert!(rows.iter().all(|offer| offer.note() == "Claude Code"), "and the line after it is the agent, for both");
    });
    type_all(cx, handle, &view, "see @ki");
    cx.update(|cx| {
        let rows = &view.read(cx).offering.as_ref().unwrap().rows;
        assert_eq!(rows.iter().map(Offer::badge).collect::<Vec<_>>(), [Some("Assistant")], "a name that is one assistant's alone has the tag that every assistant had");
    });
}

#[gpui_kit::test]
fn choosing_one_of_two_assistants_of_one_name_tells_the_window_that_one_and_the_files_that_are_attached(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_twins(cx, "at-assistant-twin-choose");
    let (heard, _subscription) = told(cx, &view);
    let file = crate::testkit::scratch::fresh("at-assistant-twin-file").join("notes.txt");
    std::fs::write(&file, "twelve bytes").unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.attach(std::slice::from_ref(&file), cx)));
    // The second row first, then the first, each from the list as it is drawn: the row that is taken is the row that was chosen, whichever of the two has the name.
    for at in [1, 0] {
        type_all(cx, handle, &view, "check the failing build @Rev");
        choose_at(cx, handle, &view, at);
    }
    let heard = heard.borrow().clone();
    assert_eq!(heard.iter().map(|handing| handing.assistant.as_str()).collect::<Vec<_>>(), ["a-project", "a-own"], "each choice names its own row's assistant");
    let path = file.to_string_lossy().to_string();
    assert!(heard.iter().all(|handing| handing.files == [path.clone()] && handing.words == "check the failing build"), "with the words and the one file that was attached: {heard:?}");
    cx.update(|cx| assert_eq!(view.read(cx).attached(), [path.clone()], "and the file is still attached"));
}

#[gpui_kit::test]
fn a_row_that_cannot_be_chosen_says_why_and_tells_the_window_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_assistants(cx, "at-assistant-cannot");
    let (heard, _subscription) = told(cx, &view);
    type_all(cx, handle, &view, "ask @kit");
    assert_eq!(offered(cx, &view), ["Kit"], "named in full, it is listed");
    cx.update(|cx| {
        let rows = &view.read(cx).offering.as_ref().unwrap().rows;
        assert_eq!(rows[0].note(), "Not allowed in this folder", "with the reason where its agent would stand");
    });
    choose(cx, handle, &view, "Kit");
    assert!(heard.borrow().is_empty(), "choosing it hands nothing over");
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "ask @kit", "and the words are as they were"));
}

#[gpui_kit::test]
fn a_name_alone_asks_for_the_conversation_where_the_assistant_cannot_be_handed_to_and_a_name_with_words_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_assistants(cx, "at-assistant-alone");
    let (heard, _subscription) = told(cx, &view);
    // Nothing would go: the folder of this Thread is no reason to refuse the conversation, which is held in the assistant's own Project. The window is told, and it says what is the matter, if any.
    type_all(cx, handle, &view, "@kit");
    choose(cx, handle, &view, "Kit");
    let alone = heard.borrow().clone();
    assert_eq!(alone.len(), 1, "the window is asked for the conversation");
    assert_eq!((alone[0].assistant.as_str(), alone[0].words.as_str(), alone[0].selection.as_str(), alone[0].files.len()), ("a-kit", "", "", 0), "and nothing is handed over");
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "@kit", "the field is as it was until the conversation is open"));
    // Where words go with the name, the refusal stands.
    type_all(cx, handle, &view, "ask @kit");
    choose(cx, handle, &view, "Kit");
    assert_eq!(heard.borrow().len(), 1, "words that would go to an assistant that cannot be handed to from here still hand nothing over");
}

#[gpui_kit::test]
fn the_word_that_named_the_assistant_leaves_only_where_the_field_still_says_what_it_said(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_assistants(cx, "at-assistant-done");
    let (heard, _subscription) = told(cx, &view);
    type_all(cx, handle, &view, "check this @mir");
    choose(cx, handle, &view, "Mira");
    let handing = heard.borrow()[0].clone();

    // The person went on writing before the hand-over was done: what they wrote is theirs, and the word stays.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("and more", window, cx))).unwrap();
    let written = cx.update(|cx| view.read(cx).draft(cx));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.hand_over_done(&handing, window, cx))).unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), written, "a field that changed since is not touched"));

    // The field as it was: the word and nothing else goes.
    type_all(cx, handle, &view, "check this @mir");
    choose(cx, handle, &view, "Mira");
    let handing = heard.borrow()[1].clone();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.hand_over_done(&handing, window, cx))).unwrap();
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx).trim(), "check this", "the words stay and the name that addressed the assistant is gone"));
}

#[gpui_kit::test]
fn words_said_aloud_in_a_thread_that_can_be_spoken_with_name_no_assistant_and_leave_the_field_alone(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    crate::chat_ui::forget_spoken();
    let (_guard, handle, _terminal, view) = window_with_assistants(cx, "at-assistant-voice");
    assert!(cx.update(|cx| view.read(cx).voice_agent(cx)).is_some(), "the Thread is one that a conversation can be held with");
    let (heard, _subscription) = told(cx, &view);
    type_all(cx, handle, &view, "check this @mi");
    assert_eq!(offered(cx, &view), ["Mira"]);

    // A conversation hands words over as a message of the person: a name in them is words, not a choice from the list, and the field and its list are not touched.
    let went = cx.update(|cx| view.update(cx, |view, cx| view.say_by_voice("@Mira look at this", false, cx)));
    cx.run_until_parked();
    assert!(went.is_ok(), "the words went to the agent as they were said");
    assert_eq!(crate::chat_ui::spoken(), ["@Mira look at this"], "as one message");
    assert!(heard.borrow().is_empty(), "no assistant was named by the voice: nothing was handed over");
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), "check this @mi", "the half-written name is still in the field"));
    assert_eq!(offered(cx, &view), ["Mira"], "and its list is as it was");
}

#[gpui_kit::test]
fn repeated_address_reviews_one_recipient_and_preserves_literal_text(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_assistants(cx, "at-assistant-repeat");
    let (heard, _subscription) = told(cx, &view);
    let draft = "@MIRA @mira check `use @Kit here` me@Kit @Mi";
    type_all(cx, handle, &view, draft);
    choose(cx, handle, &view, "Mira");
    let events = heard.borrow();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].assistant, "a-mira");
    assert_eq!(events[0].words, "check `use @Kit here` me@Kit");
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), draft));
}

#[gpui_kit::test]
fn spaced_names_can_be_completed_and_ambiguity_can_be_resolved_without_losing_the_group(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_twins(cx, "at-spaced-choice");
    let (heard, _subscription) = told(cx, &view);
    let draft = format!("@Kit @\"{TWIN_NAME}\" check");
    type_all(cx, handle, &view, &draft);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.update(cx, |view, cx| view.review_mentions(window, cx)));
        assert_eq!(view.read(cx).draft(cx), draft);
    }).unwrap();
    assert!(heard.borrow().is_empty());
    for typed in [format!("@\"{TWIN_NAME}"), format!("@\"{TWIN_NAME}\"")] {
        type_all(cx, handle, &view, &format!("check {typed}"));
        choose_at(cx, handle, &view, 1);
    }
    let events = heard.borrow();
    assert_eq!(events.len(), 2);
    assert!(events.iter().all(|event| event.assistant == "a-project" && event.words == "check"));
}
