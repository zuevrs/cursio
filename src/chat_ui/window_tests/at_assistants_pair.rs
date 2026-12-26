//! Two assistants named in one field (`hand_over.rs`): choosing one from the list while another is already written in full tells the window both, in the order that their words stand, with what each
//! of them would be handed and neither name in it; where no other assistant is named in full, everything is as it is for one. The window is given the assistants by hand (`set_assistants_source`):
//! no assistant is kept, no agent is started, and nothing is sent. What the window does with what it is told is the business of `workspace/handover_pair_tests.rs`.

use super::*;
use crate::chat_offer::AssistantRow;
use crate::chat_ui::hand_over::namings;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

fn row(id: &str, name: &str, about: &str, cannot: Option<&str>) -> AssistantRow {
    AssistantRow { destination: None, id: id.to_string(), name: name.to_string(), about: about.to_string(), whose: None, cannot: cannot.map(str::to_string) }
}

/// A window over a project of this run's own, given the assistants as the window would give them for a word that is typed: Mira, Kit, Wren, Helper two (a name with a space in it), Kat, who cannot be
/// chosen here, and two assistants of the one name Twin.
fn window_with_helpers(cx: &mut TestAppContext, name: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let made = chat_window(cx, true, Vec::new());
    made.2.update(cx, |terminal, _| terminal.cwd = Some(a_project(name)));
    made.3.update(cx, |view, _| {
        view.set_threads_source(Arc::new(|_| Vec::new()));
        view.set_assistants_source(Rc::new(|typed: &str, _| {
            let typed = typed.to_lowercase();
            let mut rows = Vec::new();
            for (id, name, about, cannot) in [
                ("a-mira", "Mira", "Claude Code", None),
                ("a-kit", "Kit", "Codex", None),
                ("a-wren", "Wren", "Claude Code", None),
                ("a-helper", "Helper two", "Codex", None),
                ("a-kat", "Kat", "Codex", Some("Not allowed in this folder")),
                ("a-twin-own", "Twin", "Codex", None),
                ("a-twin-project", "Twin", "Codex", None),
            ] {
                if name.to_lowercase().starts_with(&typed) {
                    rows.push(row(id, name, about, cannot));
                }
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

/// What the Thread tells the window, as the window would hear it: for each time, the handings that it holds (one for an assistant, two for two).
fn told(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Rc<RefCell<Vec<Vec<Handing>>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let hear = heard.clone();
    let subscription = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::HandOver(handing) => hear.borrow_mut().push(vec![(**handing).clone()]),
            ChatEvent::HandOverPair(both) => hear.borrow_mut().push(both.to_vec()),
            _ => {}
        })
    });
    (heard, subscription)
}

#[test]
fn the_words_that_name_something_in_full_are_found_where_they_stand_and_nothing_inside_a_word_is() {
    let found = |draft: &str| namings(draft).into_iter().map(|naming| (naming.at, naming.word, naming.name)).collect::<Vec<_>>();
    let one = |at: usize, word: &str, name: &str| (at, word.to_string(), name.to_string());
    let none = |draft: &str| assert!(found(draft).is_empty(), "{draft:?} names nothing in full");

    assert_eq!(found("@Mira @Kit check"), [one(0, "@Mira", "Mira"), one(6, "@Kit", "Kit")], "each word where it begins");
    assert_eq!(found("@\"Helper two\" and @Kit"), [one(0, "@\"Helper two\"", "Helper two"), one(18, "@Kit", "Kit")], "a name with a space in it is named in quotes");
    assert_eq!(found("see\n@Mira\t@Kit"), [one(4, "@Mira", "Mira"), one(10, "@Kit", "Kit")], "a line and a tab end a word as a space does");
    assert_eq!(found("\u{e9} @Zo\u{eb} ok"), [one(3, "@Zo\u{eb}", "Zo\u{eb}")], "where a word begins is counted in bytes");
    assert_eq!(found("or @kit, please"), [one(3, "@kit,", "kit,")], "a mark that goes on after a name is part of what is named, and no assistant has that name");
    none("");
    none("mail me@home");
    none("@");
    none("@ Kit");
    none("@\"unclosed name");
    none("@\"\" and @\"Kit\"x");
}

#[gpui_kit::test]
fn choosing_an_assistant_where_another_is_named_in_full_tells_the_window_of_both_in_the_order_they_stand(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_helpers(cx, "at-pair-choose");
    let (heard, _subscription) = told(cx, &view);
    let file = crate::testkit::scratch::fresh("at-pair-file").join("notes.txt");
    std::fs::write(&file, "notes").unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.attach(std::slice::from_ref(&file), cx)));
    type_all(cx, handle, &view, "@Kit check this @mir");
    choose(cx, handle, &view, "Mira");

    let heard = heard.borrow().clone();
    assert_eq!(heard.len(), 1, "the window is told once, and of both");
    let both = &heard[0];
    assert_eq!(
        both.iter().map(|one| (one.assistant.as_str(), one.typed.as_str(), one.at)).collect::<Vec<_>>(),
        [("a-kit", "@Kit", 0), ("a-mira", "@mir", "@Kit check this ".len())],
        "each with its own word, in the order that the words stand and not in the order of the choice"
    );
    let path = file.to_string_lossy().to_string();
    assert!(
        both.iter().all(|one| one.words == "check this" && one.draft == "@Kit check this @mir" && one.selection.is_empty() && one.files == [path.clone()]),
        "each has the same words without either name, the files that are attached and what the field said: {both:?}"
    );
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.draft(cx), "@Kit check this @mir", "the field says what it said: nothing was written over either word");
        assert_eq!(view.attached(), [path.clone()], "no file was added or taken away");
        assert!(view.offering.is_none(), "the list is let go");
    });
}

#[gpui_kit::test]
fn a_name_with_spaces_is_named_in_quotes_and_leaves_the_words_with_its_quotes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_helpers(cx, "at-pair-quoted");
    let (heard, _subscription) = told(cx, &view);
    type_all(cx, handle, &view, "@\"Helper two\" look at @mir");
    choose(cx, handle, &view, "Mira");

    let heard = heard.borrow().clone();
    assert_eq!(heard.len(), 1);
    assert_eq!(
        heard[0].iter().map(|one| (one.assistant.as_str(), one.typed.as_str(), one.words.as_str())).collect::<Vec<_>>(),
        [("a-helper", "@\"Helper two\"", "look at"), ("a-mira", "@mir", "look at")]
    );
}

#[gpui_kit::test]
fn a_name_that_cannot_be_used_and_the_names_alone_tell_the_window_nothing_and_leave_the_field_as_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_helpers(cx, "at-pair-refused");
    let (heard, _subscription) = told(cx, &view);
    for draft in ["@Kat check @mir", "@Kit @mir"] {
        type_all(cx, handle, &view, draft);
        choose(cx, handle, &view, "Mira");
        assert!(heard.borrow().is_empty(), "{draft:?} hands nothing over, and the draft is retained");
        cx.update(|cx| assert_eq!(view.read(cx).draft(cx), draft, "and the words are as they were"));
    }
}

#[gpui_kit::test]
fn where_no_other_assistant_is_named_in_full_the_window_is_told_of_one_as_it_always_was(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_helpers(cx, "at-pair-single");
    let (heard, _subscription) = told(cx, &view);
    // Repeated addresses are removed once per occurrence. Unrelated text stays as written, and an ambiguous address needs a choice below.
    for (draft, words) in [
        ("check @mir", "check"),
        ("@Mira check @mir", "check"),
        ("@nobody check @mir", "@nobody check"),
        ("see @README.md @mir", "see @README.md"),
        ("mail me@kit @mir", "mail me@kit"),
        ("@kit, check @mir", "@kit, check"),
    ] {
        let before = heard.borrow().len();
        type_all(cx, handle, &view, draft);
        choose(cx, handle, &view, "Mira");
        let now = heard.borrow();
        assert_eq!(now.len(), before + 1, "{draft:?}: the window is told once");
        let last = now.last().unwrap();
        assert_eq!(last.len(), 1, "{draft:?}: of one assistant");
        assert_eq!((last[0].assistant.as_str(), last[0].words.as_str()), ("a-mira", words), "{draft:?}: with the words as they were, every other word among them");
    }
}

#[gpui_kit::test]
fn each_name_leaves_the_field_when_its_own_message_is_in_place_in_whatever_order_and_only_where_the_field_is_still_the_persons_own(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_helpers(cx, "at-pair-done");
    let (heard, _subscription) = told(cx, &view);
    let pair = |cx: &mut TestAppContext| {
        type_all(cx, handle, &view, "@Kit check this @mir");
        choose(cx, handle, &view, "Mira");
        let both = heard.borrow().last().cloned().expect("the window was told");
        (both[0].clone(), both[1].clone())
    };
    let done = |cx: &mut TestAppContext, mine: &Handing, other: &Handing| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.hand_over_done_beside(mine, other, window, cx))).unwrap();
        cx.update(|cx| view.read(cx).draft(cx))
    };

    // The one that stands first arrives first, and then the other: the second word has moved up by the first, and goes all the same.
    let (kit, mira) = pair(cx);
    assert_eq!(done(cx, &kit, &mira), "check this @mir", "the name of the one that arrived is gone, and the other's stays until its message is in place");
    assert_eq!(done(cx, &mira, &kit), "check this ", "and then the other's");
    // The one that stands last arrives first.
    let (kit, mira) = pair(cx);
    assert_eq!(done(cx, &mira, &kit), "@Kit check this ");
    assert_eq!(done(cx, &kit, &mira), "check this ");
    // One of them never arrives: its name stays where it stood, to be named again.
    let (kit, mira) = pair(cx);
    assert_eq!(done(cx, &kit, &mira), "check this @mir");
    // The person went on writing: what they wrote is theirs, and no word goes.
    let (kit, mira) = pair(cx);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("and more", window, cx))).unwrap();
    let written = cx.update(|cx| view.read(cx).draft(cx));
    assert_eq!(done(cx, &kit, &mira), written, "a field that changed since is not touched");
    assert_eq!(done(cx, &mira, &kit), written);
}

#[gpui_kit::test]
fn three_names_review_once_from_the_menu_or_return(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_helpers(cx, "at-group");
    let (heard, _subscription) = told(cx, &view);
    type_all(cx, handle, &view, "@Kit @Wren check @mir");
    choose(cx, handle, &view, "Mira");
    let draft = "check @Kit @Wren @Mira now";
    type_all(cx, handle, &view, draft);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.run_until_parked();
    let groups = heard.borrow();
    assert_eq!(groups.len(), 2);
    for (group, words) in groups.iter().zip(["check", "check now"]) {
        assert_eq!(group.iter().map(|row| row.assistant.as_str()).collect::<Vec<_>>(), ["a-kit", "a-wren", "a-mira"]);
        assert!(group.iter().all(|row| row.words == words));
    }
    cx.update(|cx| assert_eq!(view.read(cx).draft(cx), draft));
}

#[gpui_kit::test]
fn repeated_names_are_one_recipient_and_ambiguous_names_stop_group_review(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_helpers(cx, "at-group-repeat");
    let (heard, _subscription) = told(cx, &view);
    for draft in ["@Twin check @mir", "@Twin @Kit @Wren check @mir", "@Kat @Kit @Wren check @mir", "@Kit @Wren @mir"] {
        type_all(cx, handle, &view, draft);
        choose(cx, handle, &view, "Mira");
        assert!(heard.borrow().is_empty());
        cx.update(|cx| assert_eq!(view.read(cx).draft(cx), draft));
    }
    type_all(cx, handle, &view, "@Kit @Wren @Kit check @mir");
    choose(cx, handle, &view, "Mira");
    let groups = heard.borrow();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].len(), 3);
    assert!(groups[0].iter().all(|one| one.words == "check"));
}

#[gpui_kit::test]
fn each_delivery_removes_all_its_addresses_and_keeps_unfinished_recipients(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_helpers(cx, "at-repeat-done");
    let (heard, _subscription) = told(cx, &view);
    let draft = "@Kit @Mira @Kit check `@Kit`";
    type_all(cx, handle, &view, draft);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.run_until_parked();
    let pair = heard.borrow()[0].clone();
    assert_eq!(pair.len(), 2);
    let mut removed = Vec::new();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| {
        view.hand_over_group_done(&pair[0], &mut removed, window, cx);
        assert_eq!(view.draft(cx), "@Mira check `@Kit`");
        view.hand_over_group_done(&pair[1], &mut removed, window, cx);
        assert_eq!(view.draft(cx), "check `@Kit`");
    })).unwrap();
}

#[gpui_kit::test]
fn submit_and_completion_agree_on_spaced_group_recipients(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = window_with_helpers(cx, "at-spaced-submit");
    let (heard, _subscription) = told(cx, &view);
    let draft = "@Mira @\"Helper two\" check";
    type_all(cx, handle, &view, draft);
    cx.update_window(handle, |_, window, cx| {
        assert!(view.update(cx, |view, cx| view.review_mentions(window, cx)));
    }).unwrap();
    for tail in ["@\"Helper tw", "@\"Helper two\""] {
        type_all(cx, handle, &view, &format!("@Mira check {tail}"));
        choose(cx, handle, &view, "Helper two");
    }
    let events = heard.borrow();
    assert_eq!(events.len(), 3);
    for group in events.iter() {
        assert_eq!(group.iter().map(|one| (one.assistant.as_str(), one.words.as_str())).collect::<Vec<_>>(),
            [("a-mira", "check"), ("a-helper", "check")]);
    }
}
