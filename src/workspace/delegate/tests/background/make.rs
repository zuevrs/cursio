//! How a person adds background work on the card of an assistant, as a real window carries it: the lines and `Add` stand under the list only where the assistant has had its own Thread in the Project;
//! what is typed there is made SWITCHED OFF, from that Thread and no other, and is listed with the one press that tries it; a refusal says why and keeps what was typed; and nothing is tried, said yes
//! to, turned on or woken by adding. The way on from there (a try, the yes on the Thread, turn on, pause, put back) is the same as for any other, and is followed here from the work that was added.
//! The triggers, the tasks and the yes's are files of the test's own; the agent that does the work is a sample that writes down what it was asked (`Wires`), so that no agent is started.

use super::*;
use crate::assistant_triggers::event::{WHEN_FILES, WHEN_HOURLY, WHEN_WEEKDAYS};
use crate::assistant_triggers::record::State;

/// The names that the card drew under `prefix` in its last frame.
pub(super) fn drawn_under(cx: &mut TestAppContext, world: &World, prefix: &str) -> Vec<String> {
    spots(cx, world.handle, prefix).into_keys().collect()
}

/// The window's own `Wake` over triggers of this test's own, with none made: the files they will be kept in are returned, for a window that comes up later.
fn quiet(cx: &mut TestAppContext, world: &World) -> (Triggers, PathBuf) {
    resize(cx, world.handle, (1000.0, 1700.0));
    let folder = crate::testkit::scratch::fresh(&format!("wake-{}", world.tag));
    let triggers = Triggers::at(crate::assistant_triggers::file::place_in(&folder));
    install(cx, world, &triggers);
    (triggers, folder)
}

/// The window is given the triggers that it reads and writes, as it is when it comes up.
fn install(cx: &mut TestAppContext, world: &World, triggers: &Triggers) {
    cx.update(|cx| {
        world.ws.update(cx, |ws, _| {
            ws.assistants.notes.wake = Rc::new(Engine::at(world.stores.clone(), triggers.clone(), ws.assistants.notes.look.clone()));
        })
    });
}

/// Mira, and the Thread of hers that is open and tied to her: what her work has to be made from.
fn mira_of(cx: &mut TestAppContext, world: &World) -> (AssistantId, Caller) {
    let seed = world.ws.read_with(cx, |ws, cx| ws.seed_for_script("Mira", cx)).expect("Mira has a Thread that is open and tied to her");
    (seed.owner, seed.source)
}

/// The card of the assistant is opened on what wakes it, as the menu of its row opens it.
fn open_for(cx: &mut TestAppContext, world: &World, who: &AssistantId) {
    let who = who.clone();
    with(cx, world.handle, &world.ws, move |ws, window, cx| ws.open_assistant_notes(who, View::Background, window, cx));
    cx.run_until_parked();
}

/// What a person types in the two lines of the card: when it wakes, and what it should do.
pub(super) fn type_lines(cx: &mut TestAppContext, world: &World, when: &str, what: &str) {
    let (when, what) = (when.to_string(), what.to_string());
    with(cx, world.handle, &world.ws, move |ws, window, cx| {
        let card = ws.assistants.notes.card.as_ref().expect("the card is open");
        let (line_when, line_what) = (card.when.clone(), card.what.clone());
        line_when.update(cx, |field, cx| field.type_text(&when, window, cx));
        line_what.update(cx, |field, cx| field.type_text(&what, window, cx));
    });
    cx.run_until_parked();
}

/// What stands in the two lines of the card now.
pub(super) fn lines(cx: &mut TestAppContext, world: &World) -> (String, String) {
    world.ws.read_with(cx, |ws, cx| {
        let card = ws.assistants.notes.card.as_ref().expect("the card is open");
        (card.when.read(cx).text().to_string(), card.what.read(cx).text().to_string())
    })
}

/// How many pieces of background work are kept, and in what state.
pub(super) fn kept(triggers: &Triggers) -> Vec<(State, String, String)> {
    triggers.read().all().iter().map(|one| (one.state.clone(), one.when.clone(), one.brief.clone())).collect()
}

#[gpui_kit::test]
fn the_lines_stand_only_where_the_assistant_has_had_its_own_thread_and_where_it_has_not_nothing_is_guessed(cx: &mut TestAppContext) {
    let world = world(cx, "make-first");
    let (triggers, _) = quiet(cx, &world);
    let (mira, _) = mira_of(cx, &world);
    let nora = world.stores.people.create(Draft { talks: seat("claude"), works: Some(seat("codex")), ..of_project("Nora", &world.root.to_string_lossy()) }).expect("Nora is made");
    let zed = world.stores.people.create(crate::testkit::assistants::personal("Zed")).expect("Zed is made");

    // Nora is of the same Project as Mira, and has not talked here: there is nothing to make her work from, and the card says so and draws nothing to type in.
    open_for(cx, &world, &nora);
    assert_eq!(drawn_under(cx, &world, "assistant-notes-wake-"), ["assistant-notes-wake-first"], "only the note that says why");
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.notes_make_wake(window, cx));
    assert!(kept(&triggers).is_empty(), "and Mira's Thread, in the same Project, was not taken in her place");
    assert_eq!(tasks_kept(&world), 0);

    // An assistant that may work in no Project has no Project to make anything in.
    open_for(cx, &world, &zed);
    assert_eq!(drawn_under(cx, &world, "assistant-notes-wake-"), ["assistant-notes-wake-no-project"]);

    // Mira has talked in the Project: the lines, the three times that are asked for most and `Add` are there, and nothing yet is kept.
    open_for(cx, &world, &mira);
    let seen = drawn_under(cx, &world, "assistant-notes-wake-");
    for name in [
        "assistant-notes-wake-new",
        "assistant-notes-wake-when",
        "assistant-notes-wake-what",
        "assistant-notes-wake-add",
        "assistant-notes-wake-when-weekdays",
        "assistant-notes-wake-when-hourly",
        "assistant-notes-wake-when-files",
    ] {
        assert!(seen.iter().any(|one| one == name), "{name} is drawn: {seen:?}");
    }
    assert!(!seen.iter().any(|one| one == "assistant-notes-wake-first" || one == "assistant-notes-wake-0"), "no note of why not, and nothing is kept yet: {seen:?}");
    assert!(kept(&triggers).is_empty(), "looking made nothing");
    assert_eq!((tasks_kept(&world), world.wires.begun().len()), (0, 0), "and wrote no task and began no Thread");
}

#[gpui_kit::test]
fn a_press_on_add_makes_one_piece_switched_off_from_the_assistants_own_thread_and_the_lines_are_empty_again(cx: &mut TestAppContext) {
    let world = world(cx, "make-add");
    let (triggers, _) = quiet(cx, &world);
    let (mira, source) = mira_of(cx, &world);
    start_clock(cx, &world);
    open_for(cx, &world, &mira);

    type_lines(cx, &world, "weekdays 09:00", BRIEF);
    assert!(kept(&triggers).is_empty(), "typing keeps nothing");
    press_on_card(cx, &world, "assistant-notes-wake-add");
    assert_eq!(said(cx, &world), None, "nothing was refused");
    assert_eq!(kept(&triggers), [(State::Disabled, "weekdays 09:00".to_string(), BRIEF.to_string())], "one piece, switched off, as it was typed");
    {
        let book = triggers.read();
        let one = &book.all()[0];
        assert_eq!(one.source, source, "it is made from the Thread of the assistant that the card is of");
        assert_eq!(one.assistant, mira);
        assert!(one.approved.is_none() && one.trial.is_none(), "neither allowed nor tried");
    }
    assert_eq!(lines(cx, &world), (String::new(), String::new()), "what was typed is taken out of the lines");
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-try"], "it is listed, with the press that tries it, and nothing to turn on");
    assert_eq!((tasks_kept(&world), world.wires.begun().len()), (0, 0), "adding wrote no task and began no Thread");
    assert_eq!(world.stores.grants.read().grants().len(), 0, "and asked for no yes");
    assert!(!stepping(cx, &world), "nothing is on, so the window waits for nothing");

    // A second press with the lines empty makes nothing more, and says what is missing.
    press_on_card(cx, &world, "assistant-notes-wake-add");
    assert!(said(cx, &world).is_some(), "it says what is missing");
    assert_eq!(kept(&triggers).len(), 1, "and made nothing");
}

#[gpui_kit::test]
fn what_was_added_is_tried_on_the_thread_that_made_it_and_only_then_turned_on_paused_and_put_back(cx: &mut TestAppContext) {
    let world = world(cx, "make-way");
    let (triggers, _) = quiet(cx, &world);
    let (mira, source) = mira_of(cx, &world);
    open_for(cx, &world, &mira);
    type_lines(cx, &world, "every 1h", BRIEF);
    press_on_card(cx, &world, "assistant-notes-wake-add");
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-try"]);

    // The try is a preview that waits for the person's yes, over the field of the Thread that made it, and what it finds is owed to that Thread.
    press_on_card(cx, &world, "assistant-notes-wake-0-try");
    assert_eq!(tasks_kept(&world), 1, "the try is one task, written down");
    assert!(world.wires.begun().is_empty(), "and not begun");
    leave(cx, &world);
    let offer = card(cx, &world).expect("the preview stands over the field of the Thread that made it");
    let task = task_of(&world, &offer.op);
    assert_eq!((task.phase, task.caller), (Phase::Proposed, source), "it waits, and its result is owed to the Thread of the assistant");
    assert!(world.wires.begun().is_empty(), "nothing begins until the person says yes");

    yes(cx, &world);
    assert_eq!(world.wires.begun().len(), 1, "the yes begins the trial, once");
    open_for(cx, &world, &mira);
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-on"], "a trial that began its Thread is a trial: it can be turned on");
    assert!(triggers.read().all().iter().all(|one| !one.is_enabled()), "and it is still off until that press");
    press_on_card(cx, &world, "assistant-notes-wake-0-on");
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-pause"], "on");
    press_on_card(cx, &world, "assistant-notes-wake-0-pause");
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-resume"], "paused");
    press_on_card(cx, &world, "assistant-notes-wake-0-resume");
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-pause"], "put back");
    assert_eq!((tasks_kept(&world), world.wires.begun().len()), (1, 1), "nothing else was made or begun on the way");
}

#[gpui_kit::test]
fn what_cannot_be_kept_is_refused_in_words_the_lines_keep_what_was_typed_and_nothing_is_written(cx: &mut TestAppContext) {
    let world = world(cx, "make-refused");
    let (triggers, _) = quiet(cx, &world);
    let (mira, _) = mira_of(cx, &world);
    open_for(cx, &world, &mira);

    // Nothing typed: it says what is missing.
    press_on_card(cx, &world, "assistant-notes-wake-add");
    assert!(said(cx, &world).is_some(), "an empty press says what it lacks");

    // A time that cannot be read, news of GitHub that nothing in the window delivers, and a brief with no words: each is refused and kept in the lines.
    for (when, what) in [("whenever it suits", BRIEF), ("on github pr_opened", BRIEF), ("every 1h", "   ")] {
        let (before_when, before_what) = (when.to_string(), what.trim().to_string());
        type_lines(cx, &world, when, what);
        press_on_card(cx, &world, "assistant-notes-wake-add");
        assert!(said(cx, &world).is_some(), "{when:?} with {what:?} is refused in words");
        assert!(kept(&triggers).is_empty(), "and nothing was kept");
        let (now_when, now_what) = lines(cx, &world);
        assert_eq!((now_when, now_what.trim().to_string()), (before_when, before_what), "the lines keep what was typed, to be mended");
        with(cx, world.handle, &world.ws, |ws, window, cx| {
            let card = ws.assistants.notes.card.as_ref().expect("the card is open");
            let (line_when, line_what) = (card.when.clone(), card.what.clone());
            line_when.update(cx, |field, cx| field.clear(window, cx));
            line_what.update(cx, |field, cx| field.clear(window, cx));
        });
        cx.run_until_parked();
    }
    assert_eq!((tasks_kept(&world), world.wires.begun().len()), (0, 0), "no task, no Thread");

    // A refusal stays until something is typed, and what is typed beside what was kept in the lines is what is made.
    type_lines(cx, &world, "every 1h", "");
    press_on_card(cx, &world, "assistant-notes-wake-add");
    assert!(said(cx, &world).is_some(), "the line of what to do is empty: it is said");
    type_lines(cx, &world, "", BRIEF);
    assert_eq!(said(cx, &world), None, "typing takes the refusal away");
    press_on_card(cx, &world, "assistant-notes-wake-add");
    assert_eq!(kept(&triggers), [(State::Disabled, "every 1h".to_string(), BRIEF.to_string())], "mended, it is made, once");
    assert_eq!(said(cx, &world), None);
}

#[gpui_kit::test]
fn a_time_that_is_asked_for_most_is_put_in_the_line_to_be_read_and_nothing_is_made_by_it(cx: &mut TestAppContext) {
    let world = world(cx, "make-preset");
    let (triggers, _) = quiet(cx, &world);
    let (mira, _) = mira_of(cx, &world);
    open_for(cx, &world, &mira);

    for (button, words) in [("assistant-notes-wake-when-weekdays", WHEN_WEEKDAYS), ("assistant-notes-wake-when-hourly", WHEN_HOURLY), ("assistant-notes-wake-when-files", WHEN_FILES)] {
        press_on_card(cx, &world, button);
        assert_eq!(lines(cx, &world).0, words, "{button} puts its words in the line");
    }
    assert!(kept(&triggers).is_empty(), "a press on a time makes nothing");

    // With what to do typed beside it, `Add` makes exactly what stands in the lines.
    type_lines(cx, &world, "", BRIEF);
    press_on_card(cx, &world, "assistant-notes-wake-add");
    assert_eq!(kept(&triggers), [(State::Disabled, WHEN_FILES.to_string(), BRIEF.to_string())]);
}

#[gpui_kit::test]
fn return_in_a_line_adds_what_the_lines_say_and_a_window_that_comes_up_later_finds_it_still_off(cx: &mut TestAppContext) {
    let world = world(cx, "make-return");
    let (triggers, folder) = quiet(cx, &world);
    let (mira, _) = mira_of(cx, &world);
    open_for(cx, &world, &mira);
    type_lines(cx, &world, "every 1h", BRIEF);
    with(cx, world.handle, &world.ws, |ws, window, cx| {
        let focus = ws.assistants.notes.card.as_ref().expect("the card is open").what.read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    cx.simulate_keystrokes(world.handle, "enter");
    cx.run_until_parked();
    assert_eq!(kept(&triggers), [(State::Disabled, "every 1h".to_string(), BRIEF.to_string())], "Return in the line of what to do adds it, switched off");
    assert_eq!(lines(cx, &world), (String::new(), String::new()));

    // The window is closed and another comes up over the same files, and the card of Mira offers what it offered: a try by hand, and nothing on.
    let later = Triggers::at(crate::assistant_triggers::file::place_in(&folder));
    install(cx, &world, &later);
    open_for(cx, &world, &mira);
    assert_eq!(kept(&later), kept(&triggers), "it is where it was kept");
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-try"], "still to be tried, and not on");
    start_clock(cx, &world);
    assert!(!stepping(cx, &world), "the window waits for nothing that is off");
    assert_eq!((tasks_kept(&world), world.wires.begun().len()), (0, 0));
}

#[gpui_kit::test]
fn lines_that_waited_through_a_card_made_over_again_are_added_switched_off_and_nothing_is_tried_or_turned_on(cx: &mut TestAppContext) {
    let world = world(cx, "make-waited");
    let (triggers, _) = quiet(cx, &world);
    let (mira, source) = mira_of(cx, &world);
    open_for(cx, &world, &mira);
    type_lines(cx, &world, "every 1h", BRIEF);

    // The card is made over again, as the menu of her row makes it: what was typed stands in the lines as it was, and waiting made nothing.
    open_for(cx, &world, &mira);
    assert_eq!(lines(cx, &world), ("every 1h".to_string(), BRIEF.to_string()), "the same words stand in the same lines");
    assert!(kept(&triggers).is_empty(), "and waiting made nothing");

    press_on_card(cx, &world, "assistant-notes-wake-add");
    assert_eq!(said(cx, &world), None, "nothing was refused");
    assert_eq!(kept(&triggers), [(State::Disabled, "every 1h".to_string(), BRIEF.to_string())], "one piece, switched off, as it was typed");
    {
        let book = triggers.read();
        let one = &book.all()[0];
        assert_eq!(one.source, source, "it is made from the Thread of the assistant that the card is of");
        assert!(one.approved.is_none() && one.trial.is_none(), "neither allowed nor tried");
    }
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-try"], "it is listed with the press that tries it, and nothing to turn on");
    assert_eq!((tasks_kept(&world), world.wires.begun().len()), (0, 0), "adding wrote no task and began no Thread");
    assert_eq!(world.stores.grants.read().grants().len(), 0, "and asked for no yes");

    // What was added is not put back in the lines when the card is made over again.
    open_for(cx, &world, &mira);
    assert_eq!(lines(cx, &world), (String::new(), String::new()), "the lines are empty");
}
