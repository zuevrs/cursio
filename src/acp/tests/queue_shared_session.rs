//! The messages that wait for their turn are kept for a SESSION, as one list for a folder, session, agent and managed profile (`Engine::queue_keys`: no Thread or pane is in the key), so that
//! what a person said while the agent was busy is there again when a Thread goes back to the session after a crash or a closed tab, and is shown waiting and sent by no one (`restore_queue`).
//! Two Threads of one session therefore have ONE list between them. These tests give the Threads of one session one folder, as two programs have it (`Talk::new` gives every Thread a folder
//! of its own, so that the Threads of different tests, which all say `s1` in `/work/project`, do not read one another's), and tell what that comes to: a Thread that goes back is given
//! the list that was changed last, with the files of each message beside its words; reading it takes nothing from it, so the order in which Threads go back changes nothing; a Thread that is
//! closed leaves the list as it was; and a list that the person emptied (a Stop, a message taken back) is not kept, so that it is not given again.

use super::dialect_helpers::ends_turn;
use super::hostile::thread_of;
use super::*;
use crate::scrollsave::read_queue_in;
use crate::testkit::scratch::Scratch;

/// What a message that waits is: its words and the files that went along with it.
type Waiting = Vec<(String, Vec<String>)>;

fn waiting(messages: &[(&str, &[&str])]) -> Waiting {
    messages.iter().map(|(words, files)| (words.to_string(), files.iter().map(|file| file.to_string()).collect())).collect()
}

fn said(words: &str, files: &[&str]) -> chat::Input {
    chat::Input::Say { text: words.into(), files: files.iter().map(|file| file.to_string()).collect() }
}

/// A Thread at work on the session `s1` that keeps what waits in the folder `state`, with `messages` said behind its turn.
fn at_work(state: &Scratch, messages: &[(&str, &[&str])]) -> Talk {
    let mut talk = Talk::new(chatty());
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    talk.up();
    talk.says(said("the turn", &[]));
    for (words, files) in messages {
        talk.says(said(words, files));
    }
    talk
}

/// A Thread that goes back to the session `s1`, of an agent that can, with the folder `state` for what waits: the request that goes back is sent, and the agent has not answered it yet.
fn is_going_back(state: &Scratch) -> Talk {
    let mut talk = Talk::new(Options { resume: Some("s1".into()), ..chatty() });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    up_with(&mut talk, json!({"loadSession": true, "sessionCapabilities": {"resume": {}}}));
    talk
}

/// The agent opens the session that the Thread asked to go back to: the list that was kept is read.
fn opens_session(talk: &mut Talk) {
    let begins = talk
        .sent
        .iter()
        .find(|line| line["method"].as_str().is_some_and(|method| method.starts_with("session/") && method != "session/prompt"))
        .expect("a request that goes back to the session")
        .clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": begins["id"], "result": {"sessionId": "s1"}}));
}

/// A Thread that goes back to the session `s1` and is given it.
fn goes_back(state: &Scratch) -> Talk {
    let mut talk = is_going_back(state);
    opens_session(&mut talk);
    talk
}

/// A helper of the Thread says that it is done: what it reports is told to the Thread as a message of its own, which waits like the ones that are said (and is kept in no list).
fn helper_done() -> chat::Input {
    report_of(5)
}

/// The report that the helper of pane `pane` makes when it is done. Each pane is one report, which waits in the queue of a Thread that is at work with no row of its own in the Thread.
fn report_of(pane: u32) -> chat::Input {
    chat::Input::SubagentWake(crate::wire::SubagentWake {
        background: 0,
        parent_pane: 1,
        child_pane: pane,
        child_name: Some(format!("helper-{pane}")),
        state: crate::wire::AgentState::Done,
        message: Some("all done".into()),
        ask: None,
        report: Some(format!("[cursio] pane {pane} (helper-{pane}) finished in 3s. Its last answer: \"all done\"")),
        waited: false,
    })
}

/// How many prompts went to the agent with the report of the helper in them.
fn reports_told(talk: &Talk) -> usize {
    talk.sent.iter().filter(|line| line["method"] == "session/prompt" && line.to_string().contains("pane 5")).count()
}

/// What the Thread told its window waits, in the order of the strip, with the files of each.
fn told_waiting(talk: &Talk) -> Waiting {
    talk.chat
        .iter()
        .filter_map(|event| match event {
            chat::Event::User { text, queued: true, files } => Some((text.clone(), files.clone())),
            _ => None,
        })
        .collect()
}

/// What is kept in the folder `state` for the session of `talk`.
fn kept(state: &Scratch, talk: &Talk) -> Waiting {
    read_queue_in(state.path(), &talk.engine.queue_keys()).into_iter().map(|line| (line.text, line.files)).collect()
}

#[test]
fn a_thread_that_goes_back_to_a_session_is_given_what_waited_in_it_with_the_files_of_each_and_sends_none_of_it() {
    let state = Scratch::new("queue-one-thread");
    let messages: &[(&str, &[&str])] = &[("look at this", &["/work/project/shot.png"]), ("", &["/work/project/only.png"]), ("then this", &[])];
    let before = at_work(&state, messages);
    assert_eq!(before.engine.queued_words(), ["look at this", "", "then this"], "{:?}", before.sent_methods());
    drop(before);
    let after = goes_back(&state);
    assert_eq!(told_waiting(&after), waiting(messages), "each message comes back with its own files, in the order they were said");
    assert_eq!(after.engine.queued_words(), ["look at this", "", "then this"]);
    assert!(prompts_sent(&after).is_empty(), "nothing is sent on the person's behalf: {:?}", after.sent_methods());
}

#[test]
fn two_threads_that_go_back_to_one_session_are_given_the_same_messages_and_the_first_takes_none_from_the_second() {
    let state = Scratch::new("queue-two-go-back");
    let messages: &[(&str, &[&str])] = &[("one", &["/work/project/one.png"]), ("two", &[])];
    drop(at_work(&state, messages));
    let first = goes_back(&state);
    assert_eq!(kept(&state, &first), waiting(messages), "going back reads what is kept and does not change it");
    let second = goes_back(&state);
    assert_eq!(told_waiting(&first), waiting(messages));
    assert_eq!(told_waiting(&second), waiting(messages), "the Thread that goes back second has the same, whichever of the two it is");
    assert!(prompts_sent(&first).is_empty() && prompts_sent(&second).is_empty(), "{:?} {:?}", first.sent_methods(), second.sent_methods());
    let third = goes_back(&state);
    assert_eq!(told_waiting(&third), waiting(messages), "and so has one that goes back after both");
}

#[test]
fn the_session_has_one_list_and_a_thread_that_goes_back_is_given_the_one_that_was_changed_last() {
    let state = Scratch::new("queue-one-list");
    let older = at_work(&state, &[("older one", &["/work/project/older.png"])]);
    let newer_messages: &[(&str, &[&str])] = &[("newer one", &[]), ("newer two", &["/work/project/newer.png"])];
    let newer = at_work(&state, newer_messages);
    // Two Threads in one session share the file, and the newer wrote it last: the folder and the session are all that is in the key.
    assert_eq!(kept(&state, &older), waiting(newer_messages));
    // The older tab is closed. That changes nothing that is kept, and the Thread that stays has the list that it wrote.
    drop(older);
    assert_eq!(kept(&state, &newer), waiting(newer_messages));
    // A Thread that goes back to the session is given that list, and the message of the older Thread is not in it.
    let back = goes_back(&state);
    assert_eq!(told_waiting(&back), waiting(newer_messages));
    assert!(back.engine.queued_words().iter().all(|words| words != "older one"), "{:?}", back.engine.queued_words());
}

#[test]
fn what_the_person_emptied_is_not_kept_to_be_given_again() {
    let state = Scratch::new("queue-emptied");
    let messages: &[(&str, &[&str])] = &[("a", &["/work/project/a.png"]), ("b", &[])];
    // A Stop gives the messages that waited back to the field, and keeps none of them.
    let mut stopped = at_work(&state, messages);
    stopped.says(chat::Input::Cancel);
    assert!(kept(&state, &stopped).is_empty(), "{:?}", kept(&state, &stopped));
    assert!(goes_back(&state).engine.queued_words().is_empty(), "a Thread that goes back to the session is given nothing");
    // A message that is taken back leaves the others where they are, and itself is not given again.
    drop(at_work(&state, messages));
    let mut back = goes_back(&state);
    assert_eq!(told_waiting(&back), waiting(messages));
    back.says(chat::Input::Unqueue { at: 0, text: "a".into() });
    assert_eq!(kept(&state, &back), waiting(&[("b", &[])]));
    assert_eq!(told_waiting(&goes_back(&state)), waiting(&[("b", &[])]), "the message that was taken back does not come again, with its file");
}

// ---- what comes while the session is being gone back to: nothing is written over the list before it is read

#[test]
fn a_helper_that_reports_while_the_session_loads_takes_nothing_from_what_waited_in_it_and_each_goes_once() {
    let state = Scratch::new("queue-report-while-loading");
    let messages: &[(&str, &[&str])] = &[("one", &[]), ("two", &[])];
    drop(at_work(&state, messages));
    let mut talk = is_going_back(&state);
    talk.says(helper_done());
    assert_eq!(kept(&state, &talk), waiting(messages), "a report that waits is no reason to write the list before it is read: that would have taken it away");
    opens_session(&mut talk);
    assert_eq!(told_waiting(&talk), waiting(messages), "each message comes back, once");
    let words = talk.engine.queued_words();
    assert_eq!(words.len(), 3, "the report waits with them: {words:?}");
    assert_eq!(words[..2], ["one", "two"], "and behind them: what was kept was said first");
    assert_eq!(kept(&state, &talk), waiting(messages), "the report is kept in no list");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
    // The person presses Send now on the first: it goes, and what waits follows it, each once.
    talk.says(chat::Input::SendNow { at: 0, text: "one".into() });
    assert_eq!(prompts_sent(&talk), ["one"]);
    assert_eq!(kept(&state, &talk), waiting(&[("two", &[])]));
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk)[..2], ["one", "two"]);
    ends_turn(&mut talk, "end_turn");
    assert_eq!(reports_told(&talk), 1, "the report goes once, after the messages: {:?}", prompts_sent(&talk));
    ends_turn(&mut talk, "end_turn");
    assert_eq!(prompts_sent(&talk).len(), 3, "and nothing goes twice: {:?}", prompts_sent(&talk));
}

#[test]
fn an_append_while_loading_counts_the_queue_on_disk_before_accepting_text_and_files() {
    let state = Scratch::new("queue-full-while-loading");
    let body = "a".repeat(16_000);
    let lines: Vec<(&str, &[&str])> = vec![(body.as_str(), &[]); 16];
    drop(at_work(&state, &lines));
    let mut talk = is_going_back(&state);
    let text = "b".repeat(9000);
    talk.says(said(&text, &["/work/project/later.txt"]));
    let back = talk.heard().into_iter().filter_map(|event| match event {
        chat::Event::QueueDropped { texts, files, .. } => Some((texts, files)),
        _ => None,
    }).collect::<Vec<_>>();
    assert_eq!(back, [(vec![text], vec![vec![String::from("/work/project/later.txt")]])]);
    opens_session(&mut talk);
    assert_eq!(kept(&state, &talk), waiting(&lines));
    assert_eq!(talk.engine.queued_words().len(), lines.len());
    assert!(prompts_sent(&talk).is_empty());
}

#[test]
fn what_is_said_while_the_session_loads_stands_behind_what_waited_in_it_in_the_queue_the_rows_and_the_list() {
    let state = Scratch::new("queue-said-while-loading");
    let kept_before: &[(&str, &[&str])] = &[("old one", &[]), ("old two", &["/work/project/old.png"])];
    drop(at_work(&state, kept_before));
    let mut talk = is_going_back(&state);
    talk.says(said("new", &[]));
    assert_eq!(kept(&state, &talk), waiting(kept_before), "what is said now does not take the list away");
    opens_session(&mut talk);
    assert_eq!(talk.engine.queued_words(), ["old one", "old two", "new"], "what waited in the session was said first, and goes first");
    let log = crate::testkit::small::log_of(talk.heard());
    let rows: Vec<&str> = log
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued: true, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(rows, ["old one", "old two", "new"], "the rows stand in the order of the queue, each once");
    assert_eq!(kept(&state, &talk), waiting(&[("old one", &[]), ("old two", &["/work/project/old.png"]), ("new", &[])]), "the list holds all of it, with the files of each");
    assert!(prompts_sent(&talk).is_empty(), "nothing is sent on the person's behalf: {:?}", talk.sent_methods());
}

#[test]
fn a_return_that_is_lost_after_a_report_came_leaves_the_list_as_it_was_and_the_next_return_is_given_it_once() {
    let state = Scratch::new("queue-lost-return");
    let messages: &[(&str, &[&str])] = &[("one", &["/work/project/one.png"]), ("two", &[])];
    drop(at_work(&state, messages));
    // The first return is lost before the agent opens the session: its Thread is gone with a report that waited and was written nowhere.
    let mut lost = is_going_back(&state);
    lost.says(helper_done());
    assert_eq!(kept(&state, &lost), waiting(messages));
    drop(lost);
    let again = goes_back(&state);
    assert_eq!(told_waiting(&again), waiting(messages), "the next return is given each message once, with its files");
    assert_eq!(again.engine.queued_words(), ["one", "two"]);
    assert!(prompts_sent(&again).is_empty(), "{:?}", again.sent_methods());
}

#[test]
fn messages_with_the_same_words_and_other_files_come_back_each_with_its_own_and_the_one_pressed_is_the_one_that_goes() {
    let state = Scratch::new("queue-same-words");
    let messages: &[(&str, &[&str])] = &[("same", &["/work/project/a.png"]), ("same", &["/work/project/b.png"])];
    drop(at_work(&state, messages));
    let mut talk = is_going_back(&state);
    talk.says(said("same", &[]));
    opens_session(&mut talk);
    let all: &[(&str, &[&str])] = &[("same", &["/work/project/a.png"]), ("same", &["/work/project/b.png"]), ("same", &[])];
    assert_eq!(kept(&state, &talk), waiting(all), "the three are kept, in the order they were said, each with its own files");
    assert_eq!(talk.engine.queued_words(), ["same", "same", "same"]);
    // The second is the one that the person pressed: it goes, and the other two stay with their own files.
    talk.says(chat::Input::SendNow { at: 1, text: "same".into() });
    assert_eq!(kept(&state, &talk), waiting(&[("same", &["/work/project/a.png"]), ("same", &[])]), "the one with b.png went, and no other");
}

// ---- the rows of a queue that holds the report of a helper

#[test]
fn messages_with_the_same_words_behind_a_report_are_named_by_their_rows_and_the_one_taken_back_is_the_one_that_goes() {
    let state = Scratch::new("queue-same-words-behind-report");
    let mut talk = at_work(&state, &[]);
    talk.says(helper_done());
    talk.says(said("same", &["/work/project/a.png"]));
    talk.says(said("same", &["/work/project/b.png"]));
    assert_eq!(talk.engine.queued_words().len(), 3, "the report waits in front of them: {:?}", talk.engine.queued_words());
    // The window counts the rows of what waits, and the second is the one with b.png, whatever place the report has in the queue.
    talk.says(chat::Input::Unqueue { at: 1, text: "same".into() });
    assert_eq!(kept(&state, &talk), waiting(&[("same", &["/work/project/a.png"])]), "the message that was named is the one that left, and the other keeps its file");
    let log = crate::testkit::small::log_of(talk.heard());
    let rows: Vec<Vec<String>> = log
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { queued: true, files, .. } => Some(files.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(rows, vec![vec!["/work/project/a.png".to_string()]], "and the window drops the row that was named, not the one at the place of the queue");
}

// ---- a move, a press or a steer that a window names by rows, where the reports of helpers wait among the messages

/// What is said behind the turn that is at work, in this order: `R` is the report of a helper (the panes are 5, 6, ...), and a letter is a message. With `same_words` each message says `same` and
/// carries a file named by its letter (`a.png`), so that only the file tells them apart; without, it says its letter and carries nothing.
fn say_among_reports(talk: &mut Talk, layout: &str, same_words: bool) {
    let mut pane = 5;
    for symbol in layout.chars() {
        if symbol == 'R' {
            talk.says(report_of(pane));
            pane += 1;
        } else if same_words {
            let file = format!("/work/project/{symbol}.png");
            talk.says(said("same", &[file.as_str()]));
        } else {
            talk.says(said(&symbol.to_string(), &[]));
        }
    }
}

/// The rows that the window of the Thread shows as waiting once it is told what the Thread has told since it last looked: the words and the files of each, in the order of the strip.
fn window_rows(talk: &mut Talk, log: &mut chat::ChatLog) -> Waiting {
    thread_of(talk, log);
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::User { text, queued: true, files, .. } => Some((text.clone(), files.clone())),
            _ => None,
        })
        .collect()
}

/// The letters of the files that the messages carry, in the order of the rows: which message stands where, when the words of all of them are the same.
fn order(rows: &Waiting) -> String {
    rows.iter().map(|(_, files)| files.first().and_then(|file| file.rsplit('/').next()).map_or("-", |name| name.trim_end_matches(".png"))).collect()
}

#[test]
fn a_move_swaps_the_rows_that_are_named_up_and_down_whatever_reports_stand_among_them_and_the_window_agrees() {
    // `R` is the report of a helper, which waits in the queue and has no row; a, b and c say the same words and carry a file each.
    for layout in ["Rabc", "aRbc", "abRc", "abcR", "RaRbRc", "aRRbcR"] {
        for words in [Some("same"), None] {
            let state = Scratch::new("queue-move-rows");
            let mut talk = at_work(&state, &[]);
            say_among_reports(&mut talk, layout, true);
            let mut log = chat::ChatLog::default();
            assert_eq!(order(&window_rows(&mut talk, &mut log)), "abc", "{layout}: the rows as they were said");
            // As a window moves a row: it swaps the two at once and asks the Thread for the same, by the places of the rows (and the words, where it says them).
            for (from, to, then) in [(1, 0, "bac"), (0, 1, "abc"), (1, 2, "acb"), (2, 1, "abc"), (0, 2, "cba"), (2, 0, "abc")] {
                log.spent(chat::ChatLog::QUEUE_SWAP_TAG + (from << 12) + to);
                talk.says(chat::Input::QueueMove { from, to, text: words.map(str::to_string) });
                let shown = window_rows(&mut talk, &mut log);
                assert_eq!(order(&shown), then, "{layout} {words:?}: the rows of the window after the move of {from} to {to}");
                assert_eq!(order(&kept(&state, &talk)), then, "{layout} {words:?}: the messages that wait, in order, after the move of {from} to {to}");
                assert_eq!(shown, kept(&state, &talk), "{layout} {words:?}: the window and the Thread agree on every row");
            }
        }
    }
}

#[test]
fn a_move_that_finds_the_queue_changed_is_told_to_the_window_as_the_rows_it_swapped_with_a_report_in_front() {
    let state = Scratch::new("queue-move-moved-on");
    let mut talk = at_work(&state, &[]);
    talk.says(said("one", &[]));
    talk.says(report_of(5));
    talk.says(said("two", &[]));
    talk.says(said("three", &[]));
    let mut log = chat::ChatLog::default();
    window_rows(&mut talk, &mut log);
    // The turn ends and `one` is taken up while the hand is on its way to move `three` up a row: the report then stands in front of the two that wait.
    ends_turn(&mut talk, "end_turn");
    let two_and_three = waiting(&[("two", &[]), ("three", &[])]);
    assert_eq!(window_rows(&mut talk, &mut log), two_and_three, "`one` was taken up");
    talk.says(chat::Input::QueueMove { from: 2, to: 1, text: Some("three".into()) });
    let told = talk.heard();
    assert!(told.contains(&chat::Event::QueueMoved { from: 1, to: 0 }), "the rows of the two that were swapped, not their places in the queue: {told:?}");
    for event in told {
        log.apply(event);
    }
    let three_and_two = waiting(&[("three", &[]), ("two", &[])]);
    assert_eq!(window_rows(&mut talk, &mut log), three_and_two);
    assert_eq!(kept(&state, &talk), three_and_two);
    assert_eq!(talk.engine.queued_words()[1..], ["three", "two"], "the report stays where it was: it has no row to move");
}

#[test]
fn send_now_moves_the_row_that_is_named_to_the_front_and_the_window_is_told_the_rows_it_passed() {
    for layout in ["Rabc", "aRbc", "abRc", "RaRbRc"] {
        let state = Scratch::new("queue-send-now-rows");
        let mut talk = at_work(&state, &[]);
        say_among_reports(&mut talk, layout, true);
        let mut log = chat::ChatLog::default();
        assert_eq!(order(&window_rows(&mut talk, &mut log)), "abc", "{layout}: the rows as they were said");
        // The second row is pressed: it goes first, and the window is told the rows that it passed by the places that it counts them in.
        talk.says(chat::Input::SendNow { at: 1, text: "same".into() });
        let shown = window_rows(&mut talk, &mut log);
        assert_eq!(order(&shown), "bac", "{layout}: the rows of the window");
        assert_eq!(shown, kept(&state, &talk), "{layout}: the window and the Thread agree on every row");
        // The third is pressed after it: it goes behind the one that was pressed first, and in front of the one that was not.
        talk.says(chat::Input::SendNow { at: 2, text: "same".into() });
        let shown = window_rows(&mut talk, &mut log);
        assert_eq!(order(&shown), "bca", "{layout}: the rows of the window after the second press");
        assert_eq!(shown, kept(&state, &talk), "{layout}: the window and the Thread agree after the second press");
    }
}

#[test]
fn a_message_that_omp_is_given_into_the_turn_is_the_row_that_was_named_with_reports_in_front_and_between() {
    for layout in ["Rabc", "aRbc", "abRc", "RaRbRc"] {
        let mut talk = Talk::new(Options { omp_rpc: true, prompt: Some("go".into()), ..chatty() });
        talk.up();
        say_among_reports(&mut talk, layout, false);
        let mut log = chat::ChatLog::default();
        let words = |rows: Waiting| rows.into_iter().map(|(words, _)| words).collect::<Vec<_>>();
        assert_eq!(words(window_rows(&mut talk, &mut log)), ["a", "b", "c"], "{layout}: the rows as they were said");
        let from = talk.sent.len();
        talk.says(chat::Input::SendNow { at: 1, text: "b".into() });
        // The Thread gave omp the second row, and that is the one that the window shows as begun: what is left to wait is the first and the third.
        let steered: Vec<&Value> = talk.sent[from..].iter().filter(|line| line["method"] == "omp/promote_queued_message").collect();
        assert_eq!(steered.len(), 1, "{layout}: {:?}", talk.sent_methods());
        assert_eq!(steered[0]["params"]["message"], "b", "{layout}");
        assert_eq!(words(window_rows(&mut talk, &mut log)), ["a", "c"], "{layout}: the rows that wait");
        let begun: Vec<&str> = log
            .items
            .iter()
            .filter_map(|item| match item {
                chat::Item::User { text, queued: false, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(begun.contains(&"b") && !begun.contains(&"a") && !begun.contains(&"c"), "{layout}: the window shows `b` as begun, and no other: {begun:?}");
        let kept_waiting: Vec<String> = talk.engine.queued_words().into_iter().filter(|words| !words.starts_with("[cursio]")).collect();
        assert_eq!(kept_waiting, ["a", "c"], "{layout}: the Thread has the same rows");
    }
}

#[test]
fn a_report_that_waits_is_named_by_no_place_and_no_words_and_a_row_that_is_not_there_is_nothing_to_move_or_press() {
    let state = Scratch::new("queue-report-not-named");
    let mut talk = at_work(&state, &[]);
    say_among_reports(&mut talk, "RabR", false);
    let mut log = chat::ChatLog::default();
    window_rows(&mut talk, &mut log);
    let before = talk.engine.queued_words();
    let reports: Vec<String> = before.iter().filter(|words| words.starts_with("[cursio]")).cloned().collect();
    assert_eq!(reports.len(), 2, "a report in front and one behind: {before:?}");
    let asks = vec![
        // The words of a report, at the place where it stands in the queue or at any other.
        chat::Input::Unqueue { at: 0, text: reports[0].clone() },
        chat::Input::Unqueue { at: 3, text: reports[1].clone() },
        chat::Input::SendNow { at: 0, text: reports[0].clone() },
        chat::Input::SendNowStopping { at: 1, text: reports[1].clone() },
        chat::Input::QueueMove { from: 0, to: 1, text: Some(reports[0].clone()) },
        // Two rows wait: a place that is no row's is the place of a report, and no row is swapped with it.
        chat::Input::QueueMove { from: 1, to: 2, text: None },
        chat::Input::QueueMove { from: 2, to: 1, text: None },
        chat::Input::QueueMove { from: 1, to: 3, text: Some("b".into()) },
    ];
    for (n, ask) in asks.into_iter().enumerate() {
        talk.says(ask);
        let told = talk.heard();
        assert!(!told.iter().any(|event| matches!(event, chat::Event::Unqueued { .. } | chat::Event::QueueMoved { .. } | chat::Event::Started)), "ask {n} told the window of a move: {told:?}");
        for event in told {
            log.apply(event);
        }
        assert_eq!(talk.engine.queued_words(), before, "ask {n} changed the queue");
    }
    assert_eq!(kept(&state, &talk), waiting(&[("a", &[]), ("b", &[])]));
    // The words still find a message that is not at the place that was named, among the rows and nowhere else.
    talk.says(chat::Input::Unqueue { at: 7, text: "b".into() });
    assert_eq!(window_rows(&mut talk, &mut log), waiting(&[("a", &[])]), "the window drops the row of `b`");
    assert_eq!(talk.engine.queued_words(), [reports[0].clone(), "a".to_string(), reports[1].clone()], "and the Thread drops `b`, and no report");
}

#[test]
fn the_same_session_id_belongs_to_one_agent_and_profile_at_a_time() {
    let state = Scratch::new("waiting-agent");
    let lines: &[(&str, &[&str])] = &[("for one", &["answer.txt"])];
    let account = state.path().join("first");
    let mut before = Talk::new(Options { name: Some("Codex".into()), ..chatty() });
    before.engine.queue_folder = Some(state.path().into());
    before.engine.watch_account(state.path().into(), crate::sessions::Product::Codex, Some(account.clone()));
    before.up();
    before.says(said("the turn", &[]));
    before.says(said(lines[0].0, lines[0].1));
    assert_eq!(kept(&state, &before), waiting(lines));
    drop(before);
    for (name, profile, expected) in [
        ("Claude Code", Some(account.clone()), false),
        ("Codex", Some(state.path().join("second")), false),
        ("Codex", None, false),
        ("Codex", Some(account.clone()), true),
        ("Codex", Some(account), true),
    ] {
        let mut talk = Talk::new(Options { name: Some(name.into()), resume: Some("s1".into()), ..chatty() });
        talk.engine.queue_folder = Some(state.path().into());
        talk.engine.watch_account(state.path().into(), crate::sessions::Product::Codex, profile);
        up_with(&mut talk, json!({"loadSession": true, "sessionCapabilities": {"resume": {}}}));
        opens_session(&mut talk);
        assert!(talk.sent.iter().all(|line| line["method"] != "session/prompt"));
        assert_eq!(told_waiting(&talk), if expected { waiting(lines) } else { Vec::new() });
    }
}

#[test]
fn an_unidentified_queue_is_available_locally_but_never_inserted_or_sent() {
    use crate::scrollsave::{QueuedLine, write_queue_in, queue_path};
    let state = Scratch::new("waiting-legacy");
    let old = "queue-session:/work/project:s1".to_string();
    let lines = [QueuedLine { text: "private earlier words".into(), files: vec!["first.txt".into()], parts: Vec::new() }];
    write_queue_in(state.path(), std::slice::from_ref(&old), &lines).expect("an earlier file");
    let path = queue_path(state.path(), &old);
    let bytes = std::fs::read(&path).unwrap();
    let mut after = goes_back(&state);
    assert!(told_waiting(&after).is_empty() && after.engine.queued_words().is_empty());
    assert!(after.sent.iter().all(|line| line["method"] != "session/prompt"));
    let number = after.chat.iter().find_map(|event| match event {
        chat::Event::Note { text, bad: false } => chat::queue_join::earlier_file(text),
        _ => None,
    }).expect("a local way back to the file");
    assert_eq!(path.file_name().unwrap().to_string_lossy(), format!("{number}.queue.json"));
    after.says(said("new turn", &[]));
    after.says(said("new line", &[]));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(told_waiting(&goes_back(&state)), waiting(&[("new line", &[])]));
}
