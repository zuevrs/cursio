//! A line that a plugin added to the bar over selected words stays tied to the message that the words are in (`plugin_acts.rs`). The steps of a list that a person chooses reach the plugin through the bar's
//! `More` and its small menu as those steps and nothing of the rows beside them; what the plugin makes of them is a card for that request alone; and a message that was changed, told over or gone while the
//! menu stood open or the plugin worked, a Thread that went on with another agent, a second asking and a Cancel leave nothing that a late answer, a yes or a clock could take: no card, no new Thread, no
//! asking that waits. The plugin's side is the stand-in of the file above; one test runs the example `plan-to-task` in the VM that a plugin check uses. No agent runs and nothing of the person's is touched.

use super::super::message_time::{boxes, settle};
use super::*;
use crate::chat_ui::plugin_acts::{ANSWER_WITHIN, message_changed_words};
use crate::plugin_action::bind::Stale;

/// The first answer: a line before the list, three steps and a line after it.
const PLAN: &str = "Here is the plan:\n\n1. Read the config\n2. Write the parser\n3. Run the tests\n\nNothing else is needed.";
/// The second answer: the same three steps with other lines round them, so that the steps lie in both answers and the lines round them in one only.
const AGAIN: &str = "The same plan, shorter:\n\n1. Read the config\n2. Write the parser\n3. Run the tests\n\nThat is all.";
/// The first answer told over with another second step.
const REVISED: &str = "Here is the plan:\n\n1. Read the config\n2. Write the lexer\n3. Run the tests\n\nNothing else is needed.";
/// The steps that a hand chooses in a plan: the second and the third, as a drawn list gives them back (its markers are not words).
const STEPS: &str = "Write the parser\nRun the tests";
/// What the example `plan-to-task` makes of those steps.
const TASK: &str = "Task: Write the parser\n\nSteps:\n- [ ] Write the parser\n- [ ] Run the tests";
/// What a script presses the line of the stand-in plugin by in the small menu of the bar.
const LINE: &str = "chat-selection-acts-planner-task";

fn said(words: &str) -> Event {
    Event::Said { text: words.into(), fresh: true }
}

/// Two turns whose answers are plans: the rows are 0 his message, 1 the plan, 2 the end of the turn, and 3, 4 and 5 the same for the second turn.
fn plans() -> Vec<Event> {
    let mut told = Vec::new();
    for (words, plan) in [("plan it", PLAN), ("plan it again", AGAIN)] {
        told.push(Event::User { text: words.into(), queued: false, files: Vec::new() });
        told.push(said(plan));
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told
}

/// The Thread hears `told` from the agent, as the session's reader tells it (the Thread is notified after the batch and its list is told), and what that started is run.
fn tell(cx: &mut TestAppContext, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update(|cx| {
        let terminal = view.read(cx).terminal.clone();
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&told, cx);
            cx.notify();
        });
        view.update(cx, |view, cx| view.sync(cx));
    });
    cx.run_until_parked();
}

/// The agent tells the Thread over from the row `keep` on: the rows after it are gone and `then` comes in their place.
fn tell_again(cx: &mut TestAppContext, view: &Entity<ChatView>, keep: usize, then: Vec<Event>) {
    let mut told = vec![Event::Truncated { keep }];
    told.extend(then);
    tell(cx, view, told);
}

/// The bar is up over `words`, chosen in the answer that is the item `ix` (the drag began and ended in it), as `look_at_selection` leaves it where a plugin that runs offers a line: with `More`.
fn bar_over(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ix: usize, words: &str) {
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        let (top, bottom) = view.read(cx).spans.borrow().span_of(ix).expect("the row of the answer was drawn");
        let at = gpui_kit::point(px(300.0), px((top + bottom) / 2.0));
        let mut actions = selection::bar_actions(&Item::Said(String::new()));
        actions.push(selection::BarAction::More);
        view.update(cx, |view, cx| {
            view.picked = Some(cursor::Picked { actions, one: Some((ix, Role::Agent)), ..cursor::Picked::new(words, at) });
            cx.notify();
        });
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
    })
    .unwrap();
}

/// What a hand does to choose `words` of the answer `ix` and open the small menu of the plugins' lines: the bar's `More`.
fn open_menu(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ix: usize, words: &str) {
    bar_over(cx, handle, view, ix, words);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-selection-more")).unwrap();
    settle(cx, handle);
}

/// The line of the plugin is pressed in the small menu.
fn press_line(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, LINE)).unwrap();
    cx.run_until_parked();
}

/// The whole way in: the words are chosen, `More` is pressed and the line is picked.
fn pick_line(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, ix: usize, words: &str) {
    open_menu(cx, handle, view, ix, words);
    press_line(cx, handle);
}

/// The ticket of the last asking that the Thread told the window of.
fn last_ticket(heard: &Rc<RefCell<Heard>>) -> u64 {
    heard.borrow().asked.last().expect("an asking").ticket
}

#[gpui_kit::test]
fn steps_chosen_in_a_list_reach_the_plugin_through_the_bar_as_those_steps_alone_and_its_task_is_delivered_once_after_the_yes(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window_over(cx, &on, Target::NewThread, plans());
    open_menu(cx, handle, &view, 1, STEPS);
    let drawn = boxes(cx, handle);
    assert!(drawn.contains_key(LINE), "the menu of `More` has the line of the plugin: {:?}", drawn.keys().collect::<Vec<_>>());
    assert!(heard.borrow().asked.is_empty(), "a menu that is only open has asked nothing");

    press_line(cx, handle);
    let asked = heard.borrow().asked.clone();
    assert_eq!(asked.len(), 1, "the pick asks the plugin once");
    let ask = &asked[0];
    assert_eq!(ask.what, ActWhat::Message(OnMessage::Selection, Role::Agent), "a line for words that were chosen in an answer");
    assert_eq!(ask.argument["text"], STEPS, "the steps as they were chosen");
    assert_eq!((ask.argument["on"].as_str(), ask.argument["role"].as_str(), ask.argument["action"].as_str()), (Some("selection"), Some("agent"), Some("task")));
    let mut keys: Vec<&str> = ask.argument.as_object().expect("a table").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["action", "api", "cut", "on", "role", "text"], "nothing else of the Thread is in what the plugin is given");
    let all = ask.argument.to_string();
    for near in ["Read the config", "Here is the plan", "Nothing else is needed", "The same plan", "That is all", "plan it"] {
        assert!(!all.contains(near), "{near:?} is of a row near the steps, and the plugin is not given it: {all}");
    }

    // The window is looked away from while the plugin works: the answer is the Thread's and not the keyboard's.
    cx.update_window(handle, |_, window, cx| window.blur(cx)).unwrap();
    assert!(describe(cx, &view).iter().any(|line| line.starts_with("plugin act waiting")), "the asking waits: {:?}", describe(cx, &view));
    assert!(hear(cx, &view, ask.ticket, Ok(json!({ "text": TASK, "note": "2 steps" }))), "the answer is this Thread's");
    draw(cx, handle);
    let card = describe(cx, &view);
    assert!(
        card.iter().any(|line| line.starts_with("plugin act card") && line.contains("target=new_thread") && line.contains(&format!("words={TASK:?}"))),
        "the card has the task as the plugin made it and says where it would go: {card:?}"
    );
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "nothing is made or sent before the yes");

    say_yes(cx, handle);
    assert_eq!(heard.borrow().new_threads, [TASK], "the task that was shown goes to a new Thread's field, once");
    assert!(said_so().is_empty(), "and nothing is sent to any agent: the person does that");
    assert!(describe(cx, &view).is_empty(), "the card is gone");
    assert!(!hear(cx, &view, ask.ticket, Ok(json!({ "text": TASK }))), "the same answer again finds nobody waiting");
    assert_eq!(heard.borrow().new_threads.len(), 1, "so that nothing is delivered twice");
}

#[cfg(feature = "luau")]
#[gpui_kit::test]
fn the_steps_that_the_window_gives_make_the_task_that_the_card_shows_in_the_example_plugin(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window_over(cx, &on, Target::NewThread, plans());
    // The steps as a drawn list gives them, as a copy that kept the numbers gives them and as the bullets that the window draws.
    for chosen in [STEPS, "2. Write the parser\n3. Run the tests", "\u{2022} Write the parser\n\u{2022} Run the tests"] {
        pick_line(cx, handle, &view, 1, chosen);
        let ask = heard.borrow().asked.last().cloned().expect("the pick asks the plugin");
        assert_eq!(ask.argument["text"], chosen, "the window gives the plugin the words as they were chosen");
        // What the window made is what the example is called with, as a plugin check calls a function: nothing else of the Thread is there to read.
        let called = crate::plugin_check::Ask { function: "act_task".into(), with: ask.argument.clone() };
        let report = crate::plugin_check::check_folder(&crate::testkit::tree::root().join("plugins").join("plan-to-task"), Some(&called));
        assert!(report.problems.is_empty(), "the example does not load: {:?}", report.problems);
        let gave = report.answer.expect("the function answered").gave;
        assert_eq!(gave["text"], TASK, "{chosen:?}: the steps chosen, and no other words, make the task");
        assert_eq!(gave["note"], "2 steps");
        assert!(hear(cx, &view, ask.ticket, Ok(gave)), "the answer is this Thread's");
        draw(cx, handle);
        let card = describe(cx, &view);
        assert!(card.iter().any(|line| line.starts_with("plugin act card") && line.contains(&format!("words={TASK:?}"))), "the card shows what the plugin made: {card:?}");
        say_yes(cx, handle);
    }
    assert_eq!(heard.borrow().new_threads, [TASK, TASK, TASK], "each yes delivered its own task, once");
}

#[gpui_kit::test]
fn words_that_reach_into_the_rows_beside_the_answer_get_no_line_and_nothing_is_asked(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window_over(cx, &on, Target::NewThread, plans());
    // The drag began in the plan and went on to the next message of his.
    let across = "Run the tests\n\nNothing else is needed.\n\nplan it again";
    bar_over(cx, handle, &view, 1, across);
    let drawn = boxes(cx, handle);
    assert!(drawn.contains_key("chat-selection-quote"), "the bar is up: {:?}", drawn.keys().filter(|name| name.starts_with("chat-selection")).collect::<Vec<_>>());
    assert!(!drawn.contains_key("chat-selection-more"), "and has no `More`: the words are of more than one message");
    // A way in that the bar does not give is no way either: no menu opens over such words.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_selection_acts(across.to_string(), window, cx))).unwrap();
    settle(cx, handle);
    assert!(cx.update(|cx| view.read(cx).small_menu.is_none()), "no menu opens over words of more than one message");
    assert!(heard.borrow().asked.is_empty(), "and nothing is asked");

    // The same steps stand in both plans, and a line that only one plan has is of that plan alone.
    let lies = |ix: usize, words: &str, cx: &mut TestAppContext| cx.update(|cx| view.read(cx).selection_lies_in(ix, words, cx));
    assert!(lies(1, STEPS, cx) && lies(4, STEPS, cx), "the steps are in both plans");
    assert!(lies(1, "Nothing else is needed.", cx) && !lies(4, "Nothing else is needed.", cx), "a line of the first plan is not of the second");
    assert!(!lies(1, "That is all", cx) && lies(4, "That is all", cx), "and a line of the second is not of the first");
}

#[gpui_kit::test]
fn a_menu_that_stood_open_while_the_message_changed_asks_the_plugin_nothing(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window_over(cx, &on, Target::NewThread, plans());
    let last_note = |cx: &mut TestAppContext| quiet_notes(cx, &view).last().cloned();

    // The answer is told over with another second step: the row is the same and the words are not.
    open_menu(cx, handle, &view, 1, STEPS);
    tell_again(cx, &view, 1, vec![said(REVISED)]);
    settle(cx, handle);
    assert!(boxes(cx, handle).contains_key(LINE), "the menu stands as it stood: only a press, Escape or a change of look puts it away");
    press_line(cx, handle);
    assert!(heard.borrow().asked.is_empty(), "the message under the row is not the one that the steps were chosen in: the plugin is asked nothing");
    assert_eq!(last_note(cx), Some(message_changed_words()), "and the Thread says so");
    assert!(describe(cx, &view).is_empty(), "no asking waits and no card stands");

    // The steps are still in the message, which was told over with a paragraph more: it is not the very message that the menu was opened over.
    let longer = format!("{REVISED}\n\nOne more thing.");
    open_menu(cx, handle, &view, 1, "Write the lexer\nRun the tests");
    tell_again(cx, &view, 1, vec![said(&longer)]);
    press_line(cx, handle);
    assert!(heard.borrow().asked.is_empty(), "a message with more words is another message: nothing is asked");
    assert_eq!(last_note(cx), Some(message_changed_words()));

    // The message is cut away altogether.
    open_menu(cx, handle, &view, 1, "Write the lexer\nRun the tests");
    tell_again(cx, &view, 1, Vec::new());
    press_line(cx, handle);
    assert!(heard.borrow().asked.is_empty(), "a row that holds no message gives the plugin nothing");
    assert_eq!(last_note(cx), Some(message_changed_words()));
    assert!(describe(cx, &view).is_empty());

    // The same answer told over with the very same words is the same message: the line asks, as it always did.
    tell_again(cx, &view, 1, vec![said(PLAN)]);
    open_menu(cx, handle, &view, 1, STEPS);
    tell_again(cx, &view, 1, vec![said(PLAN)]);
    press_line(cx, handle);
    let asked = heard.borrow().asked.clone();
    assert_eq!(asked.len(), 1, "a message that is as it was is asked about");
    assert_eq!(asked[0].argument["text"], STEPS);
}

#[gpui_kit::test]
fn the_line_in_the_menu_of_a_message_is_tied_to_that_message_too(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window_over(cx, &on, Target::NewThread, plans());
    let name = "msg-menu-plugin-planner-task-4";
    let open = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.open_msg_menu(4, gpui_kit::point(px(80.0), px(80.0)), window, cx));
            for _ in 0..3 {
                window.render_frame(cx);
            }
        })
        .unwrap();
    };
    let press = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).unwrap();
        cx.run_until_parked();
    };

    open(cx);
    assert!(boxes(cx, handle).contains_key(name), "the menu of the answer has the line of the plugin");
    tell_again(cx, &view, 4, vec![said(REVISED)]);
    press(cx);
    assert!(heard.borrow().asked.is_empty(), "the answer that stands at the row is not the one that the menu was opened over: nothing is asked");
    assert_eq!(quiet_notes(cx, &view).last().cloned(), Some(message_changed_words()), "and the Thread says so");

    // A menu that is opened over the message as it stands asks about it, all of its words.
    open(cx);
    press(cx);
    let asked = heard.borrow().asked.clone();
    assert_eq!(asked.len(), 1, "the line asks once");
    assert_eq!((asked[0].argument["on"].as_str(), asked[0].argument["text"].as_str()), (Some("message"), Some(REVISED)));
}

#[gpui_kit::test]
fn an_answer_for_steps_is_dropped_when_the_message_changed_while_the_plugin_worked_and_a_yes_when_it_changed_under_the_card(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window_over(cx, &on, Target::NewThread, plans());
    let last_note = |cx: &mut TestAppContext| quiet_notes(cx, &view).last().cloned();

    // The message is told over with another step while the plugin works.
    pick_line(cx, handle, &view, 1, STEPS);
    let ticket = last_ticket(&heard);
    tell_again(cx, &view, 1, vec![said(REVISED)]);
    assert!(hear(cx, &view, ticket, Ok(json!({ "text": TASK }))), "the asking was this Thread's");
    draw(cx, handle);
    assert!(describe(cx, &view).is_empty(), "the steps that the plugin was given are not of the message that stands there now: no card");
    assert_eq!(last_note(cx), Some(Stale::Words.words()), "and the Thread says that the answer was dropped");

    // The plan is back as it was and the plugin answers; then the message changes under the card, before the yes.
    tell_again(cx, &view, 1, vec![said(PLAN)]);
    pick_line(cx, handle, &view, 1, STEPS);
    let ticket = last_ticket(&heard);
    assert!(hear(cx, &view, ticket, Ok(json!({ "text": TASK }))));
    draw(cx, handle);
    assert_eq!(describe(cx, &view).iter().filter(|line| line.starts_with("plugin act card")).count(), 1, "a card stands");
    tell_again(cx, &view, 1, vec![said(REVISED)]);
    say_yes(cx, handle);
    assert!(heard.borrow().new_threads.is_empty(), "the yes finds that the message is not the one that the card was made for: no task is made");
    assert_eq!(last_note(cx), Some(Stale::Words.words()));
    assert!(describe(cx, &view).is_empty(), "and the card is gone");
    assert!(said_so().is_empty());
}

#[gpui_kit::test]
fn an_answer_for_steps_is_dropped_when_the_thread_went_on_with_another_session_or_agent(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window_over(cx, &on, Target::NewThread, plans());
    for (who, session) in [("Claude", "another"), ("Codex", "another")] {
        pick_line(cx, handle, &view, 1, STEPS);
        let ticket = last_ticket(&heard);
        tell(cx, &view, vec![Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(session.into()) }]);
        assert!(hear(cx, &view, ticket, Ok(json!({ "text": TASK }))), "{who}, {session}: the asking was this Thread's");
        draw(cx, handle);
        assert!(describe(cx, &view).is_empty(), "{who}, {session}: the Thread is not the one that was asked: no card");
        assert_eq!(quiet_notes(cx, &view).last().cloned(), Some(Stale::Thread.words()), "{who}, {session}");
    }
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "nothing was made or sent");
}

#[gpui_kit::test]
fn a_late_answer_cannot_be_taken_for_another_request_even_over_the_very_same_steps(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window_over(cx, &on, Target::NewThread, plans());
    pick_line(cx, handle, &view, 1, STEPS);
    let first = last_ticket(&heard);
    // Before it answers, the same steps are chosen in the other plan.
    cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Selection), 4, Some(STEPS.to_string()), cx)));
    let second = last_ticket(&heard);
    assert_ne!(first, second, "each asking has a ticket of its own");
    assert_eq!(heard.borrow().asked[1].argument["text"], STEPS);

    assert!(!hear(cx, &view, first, Ok(json!({ "text": "THE TASK OF THE FIRST" }))), "the first asking was put away by the second: its answer is not taken");
    assert!(describe(cx, &view).iter().all(|line| !line.starts_with("plugin act card")), "and makes no card");
    assert!(hear(cx, &view, second, Ok(json!({ "text": TASK }))), "the second is waited for still");
    draw(cx, handle);
    assert!(!hear(cx, &view, first, Ok(json!({ "text": "THE TASK OF THE FIRST" }))), "the first one's answer again, over the card of the second, is not taken");
    let card = describe(cx, &view);
    assert!(card.len() == 1 && card[0].contains(&format!("words={TASK:?}")), "the card is the second one's, as it was: {card:?}");

    say_yes(cx, handle);
    assert_eq!(heard.borrow().new_threads, [TASK], "only the task of the request that was said yes to is delivered");
    assert!(!hear(cx, &view, second, Ok(json!({ "text": TASK }))), "an answer is taken once");
}

#[gpui_kit::test]
fn cancel_gives_up_the_asking_and_the_card_and_leaves_nothing_that_a_late_answer_or_the_clock_could_use(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window_over(cx, &on, Target::NewThread, plans());
    let cancel = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-plugin-act-cancel")).unwrap();
        cx.run_until_parked();
    };
    let took_too_long = |cx: &mut TestAppContext| quiet_notes(cx, &view).contains(&Stale::Slow.words());

    // While the plugin works.
    pick_line(cx, handle, &view, 1, STEPS);
    let first = last_ticket(&heard);
    draw(cx, handle);
    cancel(cx);
    assert!(describe(cx, &view).is_empty(), "Cancel gave the asking up");
    cx.executor().advance_clock(ANSWER_WITHIN + Duration::from_secs(1));
    cx.run_until_parked();
    assert!(!took_too_long(cx), "the clock of the asking went with it: nothing says later that the plugin took too long");
    assert!(!hear(cx, &view, first, Ok(json!({ "text": TASK }))), "an answer that comes after the Cancel has nobody waiting for it");
    assert!(describe(cx, &view).is_empty(), "and makes no card");
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "nothing was made or sent");

    // After it answered, with the card up.
    pick_line(cx, handle, &view, 1, STEPS);
    let second = last_ticket(&heard);
    assert!(hear(cx, &view, second, Ok(json!({ "text": TASK }))));
    draw(cx, handle);
    assert_eq!(describe(cx, &view).len(), 1, "a card stands");
    cancel(cx);
    assert!(describe(cx, &view).is_empty(), "Cancel gave the card up");
    cx.update_window(handle, |_, window, cx| {
        let _ = frames_of(window, cx);
        assert!(crate::probe::centre("chat-plugin-act-go").is_none(), "there is no button left to say yes to");
    })
    .unwrap();
    assert!(heard.borrow().new_threads.is_empty(), "no task was made");
    assert!(!hear(cx, &view, second, Ok(json!({ "text": TASK }))), "and the answer is not taken again");

    // What Cancel did not break: an asking that is left alone is given up after its time.
    pick_line(cx, handle, &view, 1, STEPS);
    cx.executor().advance_clock(ANSWER_WITHIN + Duration::from_secs(1));
    cx.run_until_parked();
    assert!(took_too_long(cx), "an asking that nobody answers is given up with a line");
    assert!(describe(cx, &view).is_empty());
}
