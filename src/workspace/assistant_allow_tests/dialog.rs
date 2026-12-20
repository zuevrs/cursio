//! The system's dialog for a folder that the window does not list, in the card that asks which Project an assistant may work in (`assistant_allow.rs`), reached by the pointer and by the keys: the way to it is
//! the last stop of the walk and Return there asks the dialog and allows nothing; what the dialog answers is one more row of the card, picked, and `Allow & open` allows that folder and no other and opens
//! the Thread once; a dialog that is closed with no folder gives the pick and the keyboard back and changes nothing; a folder that is gone by then is said in one line and is not left as a row to press
//! again; and the answer of a dialog that was asked for another assistant's card, or for a card that is gone, changes nothing. The dialog is the test platform's own and the tests answer it as the system
//! would. The assistants are kept in a file of the test's own and no agent is started.

use super::*;

/// A folder that no list of the window has, called as a repository is.
fn outside(tag: &str) -> PathBuf {
    let base = crate::testkit::scratch::fresh(tag);
    let folder = base.join("elsewhere").join("repo");
    std::fs::create_dir_all(&folder).expect("made");
    std::fs::canonicalize(folder).expect("there")
}

/// The dialog was asked for, and it is closed with no folder, as Esc or Cancel of the system's own does.
fn close_dialog(cx: &mut TestAppContext) {
    assert!(cx.did_prompt_for_paths(), "the system's dialog was asked for");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.directories && !options.files && !options.multiple, "one folder: {options:?}");
        None
    });
    cx.run_until_parked();
}

/// The dialog was asked for, and it answers with `folder`.
fn answer_dialog(cx: &mut TestAppContext, folder: &Path) {
    assert!(cx.did_prompt_for_paths(), "the system's dialog was asked for");
    let given = folder.to_path_buf();
    cx.simulate_path_prompt_response(move |_| Some(vec![given.clone()]));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_keys_reach_another_folder_last_and_a_dialog_closed_with_no_folder_gives_the_pick_and_the_keyboard_back(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "allow-dialog-closed", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (_one, _two, wren) = twins(cx, "allow-dialog-closed-twins", &store, &ws);
    let before = counts(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    arrived(cx, handle, "assistant-allow");
    let seen = spots(cx, handle, "assistant-allow");
    assert!(seen.contains_key("assistant-allow-another"), "the way to another folder is drawn: {:?}", seen.keys().collect::<Vec<_>>());

    // The keys walk to the last Project, and one Down more rests them on the way to another folder: the Project that was picked stays picked, and nothing is asked of the system yet.
    for _ in 0..3 {
        press_key(cx, handle, "down");
    }
    let picked = ws.read_with(cx, |ws, _| ws.assistants.allow.as_ref().and_then(|card| card.picked_folder().cloned())).expect("a Project is picked");
    press_key(cx, handle, "down");
    assert_eq!(picks(cx, &ws), Some((true, false, Some(1))), "the pick that there was is kept");
    assert_eq!(keys(cx, handle, &ws).map(|(on_another, _)| on_another), Some(true), "and the keys rest on the way to another folder");
    assert!(!cx.did_prompt_for_paths(), "resting there asks nothing");

    // Return there asks the dialog, and allows nothing.
    press_key(cx, handle, "enter");
    assert!(cx.did_prompt_for_paths(), "Return on the way to another folder asks the system's dialog");
    assert!(card(cx, &ws).is_some() && allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "and that allows and opens nothing");

    // The keyboard is somewhere else when the dialog is closed with no folder, as it is when the dialog's own window had it: the card has it again, the pick is the one that there was, and nothing is said.
    with(cx, handle, &ws, |ws, window, cx| ws.focus_current(window, cx));
    assert_eq!(keys(cx, handle, &ws).map(|(_, has)| has), Some(false), "the card does not have the keyboard while the dialog is open");
    close_dialog(cx);
    let (_, _, fault) = card(cx, &ws).expect("the card stays");
    assert_eq!(fault, None, "nothing is said");
    assert_eq!(picks(cx, &ws), Some((true, false, Some(1))), "the pick is the one that there was");
    assert_eq!(keys(cx, handle, &ws), Some((false, true)), "the keys are off the way to another folder, and the card has the keyboard");
    assert!(allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "nothing was allowed or opened by a dialog that was closed");

    // Return is the button again, for the pick that there was: that folder and no other, and the Thread opens once.
    press_key(cx, handle, "enter");
    assert!(card(cx, &ws).is_none(), "the card is gone");
    assert_eq!(allowed_in(&store, &wren), [picked.to_string_lossy().to_string()], "only the Project that was picked is allowed");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and the assistant's Thread is opened, once");
}

#[gpui_kit::test]
fn a_folder_of_the_dialog_is_one_more_row_that_is_picked_and_allows_nothing_until_return_and_the_thread_opens_once(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "allow-dialog", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (one, two, wren) = twins(cx, "allow-dialog-twins", &store, &ws);
    let before = counts(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    arrived(cx, handle, "assistant-allow");
    assert!(allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "nothing was allowed or opened by asking");

    // By the keys to the way to another folder (the folder of its own, the two Projects, and it), and Return: the dialog answers with a folder that none of the rows is.
    for _ in 0..4 {
        press_key(cx, handle, "down");
    }
    press_key(cx, handle, "enter");
    let folder = outside("allow-dialog-outside");
    answer_dialog(cx, &folder);
    let (listed, picked, fault) = card(cx, &ws).expect("the card stays");
    assert_eq!(listed.last(), Some(&folder), "the folder is the last row");
    assert!(listed.contains(&one) && listed.contains(&two), "and the Projects of the window are as they were");
    assert_eq!((picked, fault), (Some(listed.len() - 1), None), "the folder is the pick, and nothing is wrong");
    assert_eq!(keys(cx, handle, &ws), Some((false, true)), "the keys are off the way to another folder, and the card has the keyboard");
    assert!(allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "the answer of a dialog allows nothing and opens nothing");

    // Return is the button now: that folder and no other, and the Thread opens once.
    press_key(cx, handle, "enter");
    assert!(card(cx, &ws).is_none(), "the card is gone");
    assert_eq!(allowed_in(&store, &wren), [folder.to_string_lossy().to_string()], "only the folder of the dialog is allowed");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and the assistant's Thread is opened, once");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(wren), "in front");
}

#[gpui_kit::test]
fn a_folder_of_the_dialog_that_is_gone_is_said_in_one_line_and_asked_for_again_and_an_answer_for_another_card_or_for_none_changes_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "allow-dialog-gone", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (_one, _two, wren) = twins(cx, "allow-dialog-gone-twins", &store, &ws);
    let nora = store.create(personal("Nora")).expect("made");
    changed(cx, &ws);
    let before = counts(cx, &ws);
    let folder = outside("allow-dialog-gone-outside");

    // The dialog is asked from Wren's card by a press, and the card is put away before the dialog answers: the answer finds no card, and allows nothing.
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    click(cx, handle, "assistant-allow", "assistant-allow-another");
    with(cx, handle, &ws, |ws, window, cx| ws.leave_assistant_allow(window, cx));
    answer_dialog(cx, &folder);
    assert!(card(cx, &ws).is_none(), "an answer makes no card");
    assert!(allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "and allows and opens nothing");

    // An answer that was asked for Wren's card finds Nora's open: it is not taken. What was chosen for one assistant is never allowed to another.
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(nora.as_str(), window, cx);
    });
    with(cx, handle, &ws, |ws, window, cx| ws.assistant_allow_take_folder(&wren, folder.clone(), window, cx));
    let (listed, picked, _) = card(cx, &ws).expect("Nora's card is open");
    assert!(!listed.contains(&folder) && picked.is_none(), "no row was made and none is picked");

    // The folder of the dialog is gone by the time the button is pressed: one line, the card stays, nothing is allowed, and the folder is no row to press again.
    click(cx, handle, "assistant-allow", "assistant-allow-another");
    answer_dialog(cx, &folder);
    assert_eq!(card(cx, &ws).and_then(|(listed, _, _)| listed.last().cloned()), Some(folder.clone()), "the folder is the last row of Nora's card");
    std::fs::remove_dir_all(&folder).expect("gone");
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    let (listed, picked, fault) = card(cx, &ws).expect("the card stays, so that another folder is asked for");
    assert!(fault.is_some_and(|words| !words.contains('\n')), "said in one line");
    assert!(!listed.contains(&folder) && picked.is_none(), "the folder is not left to be pressed again, and none is picked");
    assert!(allowed_in(&store, &wren).is_empty() && allowed_in(&store, &nora).is_empty() && counts(cx, &ws) == before, "nothing is allowed to anyone and no Thread is opened");

    // Another folder is asked for: it goes through, with no second form, and one Thread is opened.
    let again = outside("allow-dialog-again");
    click(cx, handle, "assistant-allow", "assistant-allow-another");
    answer_dialog(cx, &again);
    assert_eq!(card(cx, &ws).and_then(|(_, _, fault)| fault), None, "a new pick clears the line");
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    assert_eq!(allowed_in(&store, &nora), [again.to_string_lossy().to_string()], "the second folder is allowed to Nora");
    assert!(allowed_in(&store, &wren).is_empty(), "and nothing is allowed to Wren");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and Nora's Thread is opened once");
}
