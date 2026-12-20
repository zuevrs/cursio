//! The system's dialog for a folder that the window does not list, in the card that asks which Project an assistant may work in (`assistant_allow.rs`): what the dialog answers is one more row of the card,
//! picked, and allows nothing; `Allow & open` allows that folder and no other and opens the Thread once; a folder that is gone by then is said in one line and is not left as a row to press again; and
//! the answer of a dialog that was asked for another assistant's card, or for a card that is gone, changes nothing. The dialog itself is the system's: the tests give its answer to the one place that takes
//! it (`assistant_allow_take_folder`). The assistants are kept in a file of the test's own and no agent is started.

use super::*;

/// A folder that no list of the window has, called as a repository is.
fn outside(tag: &str) -> PathBuf {
    let base = crate::testkit::scratch::fresh(tag);
    let folder = base.join("elsewhere").join("repo");
    std::fs::create_dir_all(&folder).expect("made");
    std::fs::canonicalize(folder).expect("there")
}

#[gpui_kit::test]
fn a_folder_of_the_dialog_is_one_more_row_that_is_picked_and_allows_nothing_until_allow_and_open_and_the_thread_opens_once(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "allow-dialog", &[(TAB, "one"), (OTHER, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (one, two, wren) = twins(cx, "allow-dialog-twins", &store, &ws);
    with(cx, handle, &ws, |ws, window, cx| ws.select_tab_at(0, window, cx));
    let before = counts(cx, &ws);

    // The press asks: the way to a folder that the window does not list is drawn with the Projects, and nothing is allowed or opened by asking.
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });
    arrived(cx, handle, "assistant-allow");
    let seen = spots(cx, handle, "assistant-allow");
    assert!(seen.contains_key("assistant-allow-another"), "the way to another folder is drawn: {:?}", seen.keys().collect::<Vec<_>>());
    assert!(allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "nothing was allowed or opened by asking");

    // The dialog answers with a folder that none of the rows is: one more row, and the pick, and nothing is allowed or opened by it.
    let folder = outside("allow-dialog-outside");
    with(cx, handle, &ws, |ws, _, cx| ws.assistant_allow_take_folder(&wren, folder.clone(), cx));
    let (listed, picked, fault) = card(cx, &ws).expect("the card stays");
    assert_eq!(listed.last(), Some(&folder), "the folder is the last row");
    assert!(listed.contains(&one) && listed.contains(&two), "and the Projects of the window are as they were");
    assert_eq!((picked, fault), (Some(listed.len() - 1), None), "the folder is the pick, and nothing is wrong");
    assert!(allowed_in(&store, &wren).is_empty() && counts(cx, &ws) == before, "the answer of a dialog allows nothing and opens nothing");

    // `Allow & open` allows that folder and no other, and the Thread opens once.
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    assert!(card(cx, &ws).is_none(), "the card is gone");
    assert_eq!(allowed_in(&store, &wren), [folder.to_string_lossy().to_string()], "only the folder of the dialog is allowed");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and the assistant's Thread is opened, once");
    assert_eq!(ws.read_with(cx, |ws, cx| ws.assistant_in_front(cx)), Some(wren), "in front");
}

#[gpui_kit::test]
fn a_folder_of_the_dialog_that_is_gone_is_said_in_one_line_and_asked_for_again_and_an_answer_for_another_card_changes_nothing(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "allow-dialog-gone", &[(TAB, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let (_one, _two, wren) = twins(cx, "allow-dialog-gone-twins", &store, &ws);
    let nora = store.create(personal("Nora")).expect("made");
    changed(cx, &ws);
    let before = counts(cx, &ws);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.talk_to_assistant(wren.as_str(), window, cx);
    });

    // The answer of a dialog that was asked for another assistant's card is not taken: what was chosen for one assistant is never allowed to another.
    let folder = outside("allow-dialog-gone-outside");
    with(cx, handle, &ws, |ws, _, cx| ws.assistant_allow_take_folder(&nora, folder.clone(), cx));
    let (listed, picked, _) = card(cx, &ws).expect("the card is open");
    assert!(!listed.contains(&folder) && picked.is_none(), "no row was made and none is picked");

    // The folder of the dialog is gone by the time the button is pressed: one line, the card stays, nothing is allowed, and the folder is no row to press again.
    with(cx, handle, &ws, |ws, _, cx| ws.assistant_allow_take_folder(&wren, folder.clone(), cx));
    std::fs::remove_dir_all(&folder).expect("gone");
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    let (listed, picked, fault) = card(cx, &ws).expect("the card stays, so that another folder is asked for");
    assert!(fault.is_some_and(|words| !words.contains('\n')), "said in one line");
    assert!(!listed.contains(&folder) && picked.is_none(), "the folder is not left to be pressed again, and none is picked");
    assert!(allowed_in(&store, &wren).is_empty() && allowed_in(&store, &nora).is_empty() && counts(cx, &ws) == before, "nothing is allowed to anyone and no Thread is opened");

    // Another folder is asked for: it goes through, with no second form, and one Thread is opened.
    let again = outside("allow-dialog-again");
    with(cx, handle, &ws, |ws, _, cx| ws.assistant_allow_take_folder(&wren, again.clone(), cx));
    assert_eq!(card(cx, &ws).and_then(|(_, _, fault)| fault), None, "a new pick clears the line");
    click(cx, handle, "assistant-allow", "assistant-allow-go");
    assert_eq!(allowed_in(&store, &wren), [again.to_string_lossy().to_string()], "the second folder is allowed");
    assert_eq!(counts(cx, &ws), (before.0 + 1, before.1 + 1), "and the Thread is opened once");

    // An answer that comes when no card is open changes nothing.
    let late = outside("allow-dialog-late");
    with(cx, handle, &ws, |ws, _, cx| ws.assistant_allow_take_folder(&nora, late.clone(), cx));
    assert!(card(cx, &ws).is_none() && allowed_in(&store, &nora).is_empty(), "no card was made and nothing was allowed");
}
