//! Messages that wait, combined into one and split again, as the program of a Thread does it. A stand-in agent is spoken to and a window's log is fed what the program tells (`Window`), so that
//! what is proved is what a person's window would show next to what the agent would be sent: the names that the program tells match the rows, a combination is one row and one request, a
//! split gives back the messages in their place, and a refusal leaves everything as it was. The agent is never a real one.

use super::*;
use crate::acp::tests::{chatty, prompt_ends, Talk};
use crate::chat::queue_join::{line_sum, QueueFact, Why, Words};
use crate::chat::{ChatLog, Item};
use crate::scrollsave::read_queue_in;
use crate::testkit::scratch::Scratch;

/// What a window of the Thread keeps: the log, fed with what the program tells it, in order.
struct Window {
    log: ChatLog,
    told: Vec<chat::Event>,
}

impl Window {
    fn new() -> Window {
        Window { log: ChatLog::default(), told: Vec::new() }
    }

    /// Takes in what the program told since it was last heard.
    fn hears(&mut self, talk: &mut Talk) -> &mut Window {
        for event in talk.heard() {
            self.told.push(event.clone());
            self.log.apply(event);
        }
        self
    }

    /// The rows that wait, with their files.
    fn waiting(&self) -> Vec<(String, Vec<String>)> {
        self.log
            .items
            .iter()
            .filter_map(|item| match item {
                Item::User { text, files, queued: true } => Some((text.clone(), files.clone())),
                _ => None,
            })
            .collect()
    }

    fn words(&self) -> Vec<String> {
        self.waiting().into_iter().map(|(text, _)| text).collect()
    }

    /// The messages that were sent (the rows of the person that wait no more).
    fn sent(&self) -> Vec<String> {
        self.log.items.iter().filter_map(|item| if let Item::User { text, queued: false, .. } = item { Some(text.clone()) } else { None }).collect()
    }

    /// The name of each row that waits, as the window would pick it: none where the facts are not those of the rows.
    fn names(&self) -> Vec<Option<u64>> {
        self.log.queue_facts_by_row().into_iter().map(|fact| fact.map(|fact| fact.id)).collect()
    }

    fn facts(&self) -> Vec<QueueFact> {
        self.log.queue_facts_by_row().into_iter().flatten().cloned().collect()
    }

    fn replaced(&self) -> Vec<(usize, usize, Vec<Words>)> {
        self.told
            .iter()
            .filter_map(|event| match event {
                chat::Event::QueueReplaced { at, count, with } => Some((*at, *count, with.clone())),
                _ => None,
            })
            .collect()
    }

    fn refusals(&self) -> Vec<(bool, Why, u64)> {
        self.told
            .iter()
            .filter_map(|event| match event {
                chat::Event::QueueRefused { split, why, id } => Some((*split, *why, *id)),
                _ => None,
            })
            .collect()
    }
}

fn say(text: &str, files: &[&str]) -> chat::Input {
    chat::Input::Say { text: text.into(), files: files.iter().map(|file| file.to_string()).collect() }
}

/// A Thread whose agent works on a turn ("the turn"), with `messages` said behind it, and a window that heard all of it.
fn at_work(messages: &[(&str, &[&str])]) -> (Talk, Window) {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.says(say("the turn", &[]));
    for (words, files) in messages {
        talk.says(say(words, files));
    }
    let mut window = Window::new();
    window.hears(&mut talk);
    (talk, window)
}

fn ids(window: &Window) -> Vec<u64> {
    window.names().into_iter().map(|name| name.expect("every row of this window has a name")).collect()
}

fn join(talk: &mut Talk, window: &mut Window, ids: &[u64]) {
    talk.says(chat::Input::QueueJoin { ids: ids.to_vec() });
    window.hears(talk);
}

/// The prompts that went to the agent, as the lists of blocks they were.
fn prompts(talk: &Talk) -> Vec<Vec<Value>> {
    talk.sent.iter().filter(|line| line["method"] == "session/prompt").map(|line| line["params"]["prompt"].as_array().cloned().unwrap_or_default()).collect()
}

/// The words of a block, or its whole JSON where it has none: what a test reads of what went to the agent.
fn shown(block: &Value) -> String {
    block["text"].as_str().map_or_else(|| block.to_string(), str::to_string)
}

/// A folder with these files in it (each says its own name), and their paths.
fn files_in(scratch: &Scratch, names: &[&str]) -> Vec<String> {
    scratch.create();
    names
        .iter()
        .map(|name| {
            let path = scratch.path().join(name);
            std::fs::write(&path, format!("{name}\n")).unwrap();
            path.to_string_lossy().into_owned()
        })
        .collect()
}

#[test]
fn each_waiting_message_has_a_name_of_its_own_that_the_window_can_pick_it_by_and_that_stays_through_a_move() {
    let (mut talk, mut window) = at_work(&[("same", &[]), ("same", &[]), ("other", &[])]);
    let before = ids(&window);
    assert_eq!(before.len(), 3, "a name for each row of the window");
    assert!(before.iter().all(|id| *id != 0) && before[0] != before[1] && before[1] != before[2] && before[0] != before[2], "three names, and the same words are no reason for one");
    assert_eq!(window.facts()[0].sum, line_sum("same", &[]));
    talk.says(chat::Input::QueueMove { from: 0, to: 1, text: None });
    window.hears(&mut talk);
    assert_eq!(ids(&window), [before[1], before[0], before[2]], "a name goes with its message when it moves");
    talk.says(chat::Input::Unqueue { at: 0, text: "same".into() });
    window.hears(&mut talk);
    assert_eq!(ids(&window), [before[0], before[2]], "and the names of the others are the same after one is taken back");
}

#[test]
fn two_waiting_messages_become_one_in_the_place_of_the_first_and_nothing_is_sent_or_stopped() {
    let (mut talk, mut window) = at_work(&[("first", &[]), ("second", &[]), ("third", &[])]);
    let before = ids(&window);
    let sent_before = talk.sent.len();
    join(&mut talk, &mut window, &[before[0], before[1]]);
    assert_eq!(talk.engine.queued_words(), ["first\n\nsecond", "third"]);
    assert_eq!(window.words(), ["first\n\nsecond", "third"], "the rows of the window are the queue of the program");
    assert_eq!(window.replaced(), [(0, 2, vec![Words { text: "first\n\nsecond".into(), files: Vec::new() }])], "one change, told once");
    assert_eq!(talk.sent.len(), sent_before, "no message goes to the agent and the turn is not asked to stop: {:?}", talk.sent_methods());
    let after = window.facts();
    assert_eq!(after.len(), 2);
    assert_eq!(after[0].parts, 2, "the combination says how many it holds");
    assert!(after[0].id != before[0] && after[0].id != before[1] && after[0].id > before[2], "it has a name that no message of the queue had");
    assert_eq!(after[1].id, before[2], "the message after it keeps its name");
    assert_eq!(window.names().len(), 2);
    assert!(window.names().iter().all(Option::is_some), "the facts are those of the rows after the change");
}

#[test]
fn the_combination_keeps_its_place_among_the_others_and_the_agents_turn_is_not_touched() {
    let (mut talk, mut window) = at_work(&[("one", &[]), ("two", &[]), ("three", &[]), ("four", &[])]);
    let before = ids(&window);
    join(&mut talk, &mut window, &[before[1], before[2]]);
    assert_eq!(window.words(), ["one", "two\n\nthree", "four"]);
    assert_eq!(cancel_count(&talk), 0, "the turn runs on");
    assert!(window.sent().iter().all(|words| words == "the turn"));
}

fn cancel_count(talk: &Talk) -> usize {
    talk.sent_methods().iter().filter(|method| *method == "session/cancel").count()
}

#[test]
fn a_message_with_no_words_and_a_file_is_combined_with_its_neighbour_without_an_empty_line() {
    let scratch = Scratch::new("join-file-only");
    let files = files_in(&scratch, &["only.png.txt"]);
    let (mut talk, mut window) = at_work(&[("", &[files[0].as_str()]), ("then this", &[])]);
    let before = ids(&window);
    join(&mut talk, &mut window, &[before[0], before[1]]);
    assert_eq!(window.waiting(), [("then this".to_string(), files.clone())], "the file stays with the combination and no blank line is made");
}

#[test]
fn the_combination_goes_to_the_agent_as_one_request_with_each_message_and_its_files_in_its_own_place() {
    let scratch = Scratch::new("join-files");
    let files = files_in(&scratch, &["a.txt", "b.txt"]);
    let (mut talk, mut window) = at_work(&[("look at A", &[files[0].as_str()]), ("and at B", &[files[1].as_str()]), ("then C", &[])]);
    let before = ids(&window);
    join(&mut talk, &mut window, &[before[0], before[1]]);
    prompt_ends(&mut talk);
    window.hears(&mut talk);
    let sent = prompts(&talk);
    assert_eq!(sent.len(), 2, "the turn, and ONE request for the combination while the third still waits: {:?}", talk.sent_methods());
    let blocks: Vec<String> = sent[1].iter().map(shown).collect();
    assert_eq!(blocks.len(), 4, "{blocks:?}");
    assert_eq!(blocks[0], "look at A");
    assert!(blocks[1].contains("a.txt") && !blocks[1].contains("b.txt"), "the file of the first message comes after its words: {blocks:?}");
    assert_eq!(blocks[2], "and at B");
    assert!(blocks[3].contains("b.txt") && !blocks[3].contains("a.txt"), "and the file of the second after its words: {blocks:?}");
    assert_eq!(window.sent(), ["the turn", "look at A\n\nand at B"], "the window shows the combination once, as one message that was said");
    assert_eq!(window.words(), ["then C"], "what was not combined still waits");
    assert_eq!(talk.engine.queued_words(), ["then C"]);
}

#[test]
fn a_split_gives_back_the_messages_in_their_place_with_their_names_their_files_and_no_other_change() {
    let scratch = Scratch::new("split-files");
    let files = files_in(&scratch, &["a.txt", "b.txt"]);
    let (mut talk, mut window) = at_work(&[("before", &[]), ("look at A", &[files[0].as_str()]), ("and at B", &[files[1].as_str()]), ("after", &[])]);
    let before = ids(&window);
    join(&mut talk, &mut window, &[before[1], before[2]]);
    let combined = window.facts()[1].id;
    talk.says(chat::Input::QueueSplit { id: combined, discard: false });
    window.hears(&mut talk);
    assert_eq!(window.waiting(), [("before".to_string(), vec![]), ("look at A".to_string(), vec![files[0].clone()]), ("and at B".to_string(), vec![files[1].clone()]), ("after".to_string(), vec![])]);
    assert_eq!(ids(&window), before, "each message has the name it had");
    assert_eq!(talk.engine.queued_words(), ["before", "look at A", "and at B", "after"]);
    assert_eq!(prompts(&talk).len(), 1, "a split sends nothing");
    assert!(window.refusals().is_empty());
}

#[test]
fn messages_that_were_split_go_one_request_each_when_their_turns_come() {
    let (mut talk, mut window) = at_work(&[("one", &[]), ("two", &[])]);
    let before = ids(&window);
    join(&mut talk, &mut window, &[before[0], before[1]]);
    let combined = window.facts()[0].id;
    talk.says(chat::Input::QueueSplit { id: combined, discard: false });
    window.hears(&mut talk);
    prompt_ends(&mut talk);
    window.hears(&mut talk);
    prompt_ends(&mut talk);
    window.hears(&mut talk);
    let words: Vec<String> = prompts(&talk).iter().map(|blocks| blocks.iter().map(shown).collect::<Vec<_>>().join("|")).collect();
    assert_eq!(words, ["the turn", "one", "two"], "one request for each, in their order");
}

#[test]
fn a_combination_can_be_combined_again_with_its_neighbour_and_split_once_into_all_of_its_messages() {
    let (mut talk, mut window) = at_work(&[("a", &[]), ("b", &[]), ("c", &[])]);
    let before = ids(&window);
    join(&mut talk, &mut window, &[before[0], before[1]]);
    let ab = window.facts()[0].id;
    let c = window.facts()[1].id;
    join(&mut talk, &mut window, &[ab, c]);
    assert_eq!(window.words(), ["a\n\nb\n\nc"]);
    assert_eq!(window.facts()[0].parts, 3, "three messages, not a combination and one message");
    let abc = window.facts()[0].id;
    talk.says(chat::Input::QueueSplit { id: abc, discard: false });
    window.hears(&mut talk);
    assert_eq!(window.words(), ["a", "b", "c"]);
    assert_eq!(ids(&window), before);
}

#[test]
fn what_cannot_be_combined_is_refused_whole_with_the_queue_as_it_was() {
    // Each case: the words that wait, what is asked, and why it is refused.
    let (mut talk, mut window) = at_work(&[("one", &[]), ("two", &[]), ("three", &[])]);
    let ids = ids(&window);
    let queue = talk.engine.queued_words();
    for (asked, why) in [
        (vec![ids[0]], Why::Few),
        (vec![], Why::Few),
        (vec![ids[0], 99_999], Why::Gone),
        (vec![ids[0], 0], Why::Gone),
        (vec![ids[0], ids[2]], Why::Apart),
        (vec![ids[1], ids[0]], Why::Apart),
        (vec![ids[0], ids[0]], Why::Apart),
    ] {
        let told = window.refusals().len();
        join(&mut talk, &mut window, &asked);
        assert_eq!(window.refusals().len(), told + 1, "{asked:?} is answered");
        assert_eq!(window.refusals().last(), Some(&(false, why, 0)), "{asked:?}");
        assert_eq!(talk.engine.queued_words(), queue, "{asked:?} changed nothing");
        assert!(window.replaced().is_empty());
    }
    assert_eq!(window.words(), queue);
    assert_eq!(window.names(), ids.iter().map(|id| Some(*id)).collect::<Vec<_>>(), "and the window's names are the same");
}

#[test]
fn a_command_is_not_combined_with_other_words() {
    let (mut talk, mut window) = at_work(&[("look", &[]), ("/status now", &[]), ("!ls", &[])]);
    let ids = ids(&window);
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    assert_eq!(window.refusals(), [(false, Why::Command, 0)]);
    join(&mut talk, &mut window, &[ids[1], ids[2]]);
    assert_eq!(window.refusals().last(), Some(&(false, Why::Command, 0)));
    assert_eq!(talk.engine.queued_words(), ["look", "/status now", "!ls"]);
}

#[test]
fn words_that_together_are_too_long_or_files_that_are_too_many_are_refused_and_each_message_stays() {
    let long = "x".repeat(9000);
    let scratch = Scratch::new("join-many-files");
    let files = files_in(&scratch, &["1.txt", "2.txt", "3.txt", "4.txt", "5.txt", "6.txt", "7.txt", "8.txt", "9.txt", "10.txt"]);
    let first: Vec<&str> = files[..5].iter().map(String::as_str).collect();
    let second: Vec<&str> = files[5..].iter().map(String::as_str).collect();
    let (mut talk, mut window) = at_work(&[(&long, &[]), (&long, &[]), ("with files", &first), ("and more files", &second)]);
    let ids = ids(&window);
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    assert_eq!(window.refusals(), [(false, Why::TooLong, 0)], "each is a message of its own and both are too long for one");
    join(&mut talk, &mut window, &[ids[2], ids[3]]);
    assert_eq!(window.refusals().last(), Some(&(false, Why::TooManyFiles, 0)), "five and five files are more than one message takes");
    assert_eq!(talk.engine.queued_words().len(), 4);
    assert_eq!(window.waiting()[2].1.len(), 5, "no file was left out of the message that keeps them");
    assert!(window.replaced().is_empty());
}

#[test]
fn a_file_that_was_taken_away_after_the_message_was_said_makes_the_combination_refused() {
    let scratch = Scratch::new("join-file-gone");
    let files = files_in(&scratch, &["here.txt", "gone.txt"]);
    let (mut talk, mut window) = at_work(&[("one", &[files[0].as_str()]), ("two", &[files[1].as_str()])]);
    let ids = ids(&window);
    std::fs::remove_file(&files[1]).unwrap();
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    assert_eq!(window.refusals(), [(false, Why::FileGone, 0)]);
    assert_eq!(window.waiting(), [("one".to_string(), vec![files[0].clone()]), ("two".to_string(), vec![files[1].clone()])], "both stay with their files, none is dropped or changed");
}

#[test]
fn a_message_that_is_on_its_way_is_not_combined() {
    let (mut talk, mut window) = at_work(&[("first", &[]), ("second", &[]), ("third", &[])]);
    let ids = ids(&window);
    // `Send now` on the first: the turn is asked to stop and the message goes first; until it does the message still stands at the head of the queue.
    talk.says(chat::Input::SendNow { at: 0, text: "first".into() });
    window.hears(&mut talk);
    assert!(talk.engine.queued_words().first().is_some_and(|words| words == "first"), "{:?}", talk.engine.queued_words());
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    assert_eq!(window.refusals().last(), Some(&(false, Why::Sending, 0)));
    join(&mut talk, &mut window, &[ids[1], ids[2]]);
    assert!(window.refusals().iter().filter(|refused| refused.1 == Why::Sending).count() == 1, "the two that wait behind it are combined as they are: {:?}", window.refusals());
    assert_eq!(talk.engine.queued_words(), ["first", "second\n\nthird"]);
}

#[test]
fn a_wake_of_the_agents_own_between_two_messages_stops_them_being_combined() {
    let (mut talk, mut window) = at_work(&[("first", &[]), ("second", &[])]);
    let ids = ids(&window);
    talk.engine.queue.insert(1, Saying::wake("a background job ended".into()));
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    assert_eq!(window.refusals(), [(false, Why::Wake, 0)]);
    assert_eq!(talk.engine.queued_words(), ["first", "a background job ended", "second"]);
}

#[test]
fn a_copy_that_the_agent_keeps_in_its_own_queue_is_not_combined() {
    let command = ["omp", "--mode", "rpc"].iter().map(|word| word.to_string()).collect();
    let mut talk = Talk::new(crate::acp::Options { command, omp_rpc: true, prompt: Some("first".into()), ..chatty() });
    talk.up();
    talk.says(say("one", &[]));
    talk.says(say("two", &[]));
    assert!(talk.sent.iter().any(|line| line["method"] == "omp/follow_up"), "omp holds the words of each: {:?}", talk.sent_methods());
    let mut window = Window::new();
    window.hears(&mut talk);
    let ids = ids(&window);
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    assert_eq!(window.refusals(), [(false, Why::Provider, 0)]);
    assert_eq!(talk.engine.queued_words(), ["one", "two"]);
}

#[test]
fn a_name_that_is_no_longer_in_the_queue_is_never_taken_for_another_message_with_the_same_words() {
    let (mut talk, mut window) = at_work(&[("same", &[]), ("same", &[]), ("same", &[])]);
    let ids = ids(&window);
    // The turn ends and the first message begins its own turn: its name is gone from the queue, though two lines with the same words are in it.
    prompt_ends(&mut talk);
    window.hears(&mut talk);
    assert_eq!(talk.engine.queued_words(), ["same", "same"]);
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    assert_eq!(window.refusals(), [(false, Why::Gone, 0)], "the name of the one that began is gone, whatever the words say");
    assert_eq!(talk.engine.queued_words(), ["same", "same"]);
    join(&mut talk, &mut window, &[ids[1], ids[2]]);
    assert_eq!(talk.engine.queued_words(), ["same\n\nsame"], "the names are of the two that are left, in the order that they stand in");
}

#[test]
fn lines_that_were_moved_after_the_pick_are_combined_in_no_order_but_the_queues() {
    let (mut talk, mut window) = at_work(&[("a", &[]), ("b", &[]), ("c", &[])]);
    let ids = ids(&window);
    talk.says(chat::Input::QueueMove { from: 0, to: 1, text: None });
    window.hears(&mut talk);
    // The window picked a then b, by name; the queue is now b, a, c.
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    assert_eq!(window.refusals(), [(false, Why::Apart, 0)], "asked in an order that is not the queue's");
    join(&mut talk, &mut window, &[ids[1], ids[0]]);
    assert_eq!(talk.engine.queued_words(), ["b\n\na", "c"], "in the order of the queue, which is the order of the words");
}

#[test]
fn words_of_any_script_are_combined_as_they_are_and_split_back_to_the_same_bytes() {
    let (mut talk, mut window) = at_work(&[("привет \u{1f600}", &[]), ("日本語 e\u{301}", &[]), ("", &[])]);
    let ids = ids(&window);
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    assert_eq!(window.words()[0], "привет \u{1f600}\n\n日本語 e\u{301}");
    let combined = window.facts()[0].id;
    talk.says(chat::Input::QueueSplit { id: combined, discard: false });
    window.hears(&mut talk);
    assert_eq!(&window.words()[..2], ["привет \u{1f600}", "日本語 e\u{301}"]);
}

#[test]
fn a_combination_taken_back_and_said_again_unchanged_is_the_same_combination_and_split_gives_back_its_messages() {
    let (mut talk, mut window) = at_work(&[("a", &[]), ("b", &[]), ("c", &[])]);
    let before = ids(&window);
    join(&mut talk, &mut window, &[before[0], before[1]]);
    let combined = window.facts()[0].id;
    talk.says(chat::Input::Unqueue { at: 0, text: "a\n\nb".into() });
    window.hears(&mut talk);
    assert_eq!(window.words(), ["c"]);
    // Cancel of the edit: the words and files come back under the name that it was taken back by, and are moved to the place that they had.
    talk.says(chat::Input::SayAgain { text: "a\n\nb".into(), files: Vec::new(), was: combined });
    talk.says(chat::Input::QueueMove { from: 1, to: 0, text: None });
    window.hears(&mut talk);
    assert_eq!(window.words(), ["a\n\nb", "c"]);
    assert_eq!(window.facts()[0].parts, 2, "what it was made of came back with it");
    assert!(!window.facts()[0].edited);
    let again = window.facts()[0].id;
    talk.says(chat::Input::QueueSplit { id: again, discard: false });
    window.hears(&mut talk);
    assert_eq!(window.words(), ["a", "b", "c"]);
    assert_eq!(ids(&window)[..2], before[..2], "its messages have the names that they had");
}

#[test]
fn a_combination_whose_words_were_changed_asks_before_it_is_split_and_goes_to_the_agent_as_the_words_it_has() {
    let (mut talk, mut window) = at_work(&[("a", &[]), ("b", &[])]);
    let before = ids(&window);
    join(&mut talk, &mut window, &[before[0], before[1]]);
    let combined = window.facts()[0].id;
    talk.says(chat::Input::Unqueue { at: 0, text: "a\n\nb".into() });
    talk.says(chat::Input::SayAgain { text: "a and b, changed".into(), files: Vec::new(), was: combined });
    window.hears(&mut talk);
    assert_eq!(window.words(), ["a and b, changed"]);
    let fact = window.facts()[0].clone();
    assert!(fact.edited && fact.parts == 2, "{fact:?}");
    talk.says(chat::Input::QueueSplit { id: fact.id, discard: false });
    window.hears(&mut talk);
    assert_eq!(window.refusals(), [(true, Why::Edited, fact.id)], "the change is not put away silently");
    assert_eq!(window.words(), ["a and b, changed"]);
    // Combining it with another message is refused as well: it is split first.
    talk.says(say("c", &[]));
    window.hears(&mut talk);
    let (changed, c) = (window.facts()[0].id, window.facts()[1].id);
    join(&mut talk, &mut window, &[changed, c]);
    assert_eq!(window.refusals().last(), Some(&(false, Why::Edited, 0)));
    // It goes to the agent as the words it has now.
    prompt_ends(&mut talk);
    window.hears(&mut talk);
    let sent = prompts(&talk);
    assert_eq!(sent[1].iter().map(shown).collect::<Vec<_>>(), ["a and b, changed"]);
    // The split that is asked to let the change go does it.
    let (mut talk, mut window) = at_work(&[("a", &[]), ("b", &[])]);
    let before = ids(&window);
    join(&mut talk, &mut window, &[before[0], before[1]]);
    let combined = window.facts()[0].id;
    talk.says(chat::Input::Unqueue { at: 0, text: "a\n\nb".into() });
    talk.says(chat::Input::SayAgain { text: "changed".into(), files: Vec::new(), was: combined });
    window.hears(&mut talk);
    let edited = window.facts()[0].id;
    talk.says(chat::Input::QueueSplit { id: edited, discard: true });
    window.hears(&mut talk);
    assert_eq!(window.words(), ["a", "b"], "the change is let go where the person said so");
}

#[test]
fn a_split_of_what_is_no_combination_or_is_gone_is_refused() {
    let (mut talk, mut window) = at_work(&[("a", &[]), ("b", &[])]);
    let ids = ids(&window);
    talk.says(chat::Input::QueueSplit { id: ids[0], discard: false });
    window.hears(&mut talk);
    talk.says(chat::Input::QueueSplit { id: 99_999, discard: false });
    window.hears(&mut talk);
    talk.says(chat::Input::QueueSplit { id: 0, discard: false });
    window.hears(&mut talk);
    assert_eq!(window.refusals(), [(true, Why::Gone, ids[0]), (true, Why::Gone, 99_999), (true, Why::Gone, 0)]);
    assert_eq!(window.words(), ["a", "b"]);
}

#[test]
fn send_now_on_a_combination_asks_the_turn_to_stop_and_sends_the_combination_as_one_request() {
    let (mut talk, mut window) = at_work(&[("a", &[]), ("b", &[]), ("c", &[])]);
    let ids = ids(&window);
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    talk.says(chat::Input::SendNow { at: 0, text: "a\n\nb".into() });
    window.hears(&mut talk);
    assert_eq!(cancel_count(&talk), 1);
    let id = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "cancelled"}}));
    window.hears(&mut talk);
    let sent = prompts(&talk);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1].iter().map(shown).collect::<Vec<_>>(), ["a", "b"], "each message in its own block, once");
    assert_eq!(window.sent().last().map(String::as_str), Some("a\n\nb"));
    assert_eq!(window.words(), ["c"]);
}

#[test]
fn combining_cannot_evict_a_later_draft_and_its_file_on_restart() {
    let state = Scratch::new("join-room");
    let files = files_in(&state, &["заметка.txt"]);
    let mut talk = Talk::new(chatty());
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    talk.up();
    talk.says(say("the turn", &[]));
    // The pair is under a single prompt's cap. Its extra copy for Split would push the last row off disk.
    talk.says(say(&"a".repeat(7800), &[]));
    talk.says(say(&"b".repeat(7800), &[]));
    for _ in 0..15 {
        talk.says(say(&"c".repeat(16_000), &[]));
    }
    talk.says(say("keep this", &[&files[0]]));
    let keys = talk.engine.queue_keys();
    let before = read_queue_in(state.path(), &keys);
    assert_eq!(before.len(), 18);
    assert_eq!(before.last().unwrap().files, files);
    let mut window = Window::new();
    window.hears(&mut talk);
    let picked = ids(&window);
    join(&mut talk, &mut window, &picked[..2]);
    assert_eq!(window.refusals(), [(false, Why::TooLong, 0)]);
    assert_eq!(ids(&window), picked);
    assert_eq!(read_queue_in(state.path(), &keys), before);
}

#[test]
fn a_write_failure_during_a_join_or_split_keeps_the_same_rows_in_the_thread_and_on_disk() {
    let state = Scratch::new("waiting-replace");
    let files = files_in(&state, &["first.txt", "second.txt"]);
    let mut talk = Talk::new(chatty());
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    talk.up();
    talk.says(say("working", &[]));
    talk.says(say("first", &[&files[0]]));
    talk.says(say("second", &[&files[1]]));
    let keys = talk.engine.queue_keys();
    let mut window = Window::new();
    window.hears(&mut talk);
    let first = ids(&window);
    let before = read_queue_in(state.path(), &keys);
    crate::testkit::atomic_file::kit::fail_next_rename(libc::EXDEV);
    join(&mut talk, &mut window, &first);
    assert_eq!(ids(&window), first);
    assert_eq!(talk.engine.queued_words(), ["first", "second"]);
    assert_eq!(read_queue_in(state.path(), &keys), before);
    join(&mut talk, &mut window, &first);
    let combined = ids(&window);
    assert_eq!(combined.len(), 1);
    let saved = read_queue_in(state.path(), &keys);
    assert_eq!(saved[0].parts, before);
    crate::testkit::atomic_file::kit::fail_next_rename(libc::EXDEV);
    talk.says(chat::Input::QueueSplit { id: combined[0], discard: false });
    window.hears(&mut talk);
    assert_eq!(ids(&window), combined);
    assert_eq!(talk.engine.queued_words(), ["first\n\nsecond"]);
    assert_eq!(read_queue_in(state.path(), &keys), saved);
    talk.says(chat::Input::QueueSplit { id: combined[0], discard: false });
    window.hears(&mut talk);
    assert_eq!(ids(&window), first);
    assert_eq!(read_queue_in(state.path(), &keys), before);
    assert_eq!(prompts(&talk).len(), 1);
}

#[test]
fn a_failed_queue_write_returns_the_unsaved_message_and_file_without_touching_earlier_rows() {
    let state = Scratch::new("waiting-write");
    let files = files_in(&state, &["first.txt", "second.txt"]);
    let mut talk = Talk::new(chatty());
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    talk.up();
    talk.says(say("working", &[]));
    talk.says(say("first", &[&files[0]]));
    let keys = talk.engine.queue_keys();
    let before = read_queue_in(state.path(), &keys);
    assert_eq!(before.len(), 1);
    let mut window = Window::new();
    window.hears(&mut talk);
    let waiting = window.waiting();
    crate::testkit::atomic_file::kit::fail_next_rename(libc::EXDEV);
    talk.says(say("second", &[&files[1]]));
    window.hears(&mut talk);
    assert_eq!(read_queue_in(state.path(), &keys), before);
    assert_eq!(window.waiting(), waiting);
    assert_eq!(talk.engine.queued_words(), ["first"]);
    assert!(window.told.iter().any(|e| matches!(e, chat::Event::Note { bad: true, .. })));
    assert!(window.told.iter().any(|e| matches!(e, chat::Event::QueueDropped { texts, files: back, .. }
        if texts == &["second"] && back == &[files[1..].to_vec()])));
    talk.says(say("second", &[&files[1]]));
    window.hears(&mut talk);
    assert_eq!(window.words(), ["first", "second"]);
    let saved = read_queue_in(state.path(), &keys);
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0], before[0]);
    assert_eq!(saved[1].files, files[1..]);
    assert_eq!(prompts(&talk).len(), 1);
}

#[test]
fn split_then_append_or_edit_never_accepts_a_message_that_will_not_survive_restart() {
    let state = Scratch::new("join-room-edit");
    let files = files_in(&state, &["last.txt", "new.txt"]);
    let mut talk = Talk::new(chatty());
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    talk.up();
    talk.says(say("the turn", &[]));
    talk.says(say("a", &[]));
    talk.says(say("b", &[]));
    for _ in 0..15 {
        talk.says(say(&"c".repeat(16_000), &[]));
    }
    talk.says(say(&"d".repeat(15_000), &[&files[0]]));
    let keys = talk.engine.queue_keys();
    let mut window = Window::new();
    window.hears(&mut talk);
    let first = ids(&window);
    join(&mut talk, &mut window, &first[..2]);
    let combined = window.facts()[0].id;
    talk.says(chat::Input::QueueSplit { id: combined, discard: false });
    window.hears(&mut talk);
    assert_eq!(ids(&window), first);
    let before = read_queue_in(state.path(), &keys);
    assert_eq!(before.len(), 18);
    assert_eq!(before.last().unwrap().files, files[..1]);
    let extra = "д".repeat(6000);
    talk.says(say(&extra, &[&files[1]]));
    window.hears(&mut talk);
    assert_eq!(ids(&window), first);
    assert_eq!(read_queue_in(state.path(), &keys), before);
    join(&mut talk, &mut window, &first[..2]);
    let was = window.facts()[0].id;
    talk.says(chat::Input::Unqueue { at: 0, text: "a\n\nb".into() });
    talk.says(chat::Input::SayAgain { text: extra.clone(), files: files[1..].to_vec(), was });
    window.hears(&mut talk);
    assert_eq!(ids(&window), first[2..]);
    assert_eq!(read_queue_in(state.path(), &keys), before[2..]);
    let back = window.told.iter().filter_map(|event| match event {
        chat::Event::QueueDropped { texts, files, .. } => Some((texts, files)),
        _ => None,
    }).collect::<Vec<_>>();
    assert_eq!(back.len(), 2);
    for (texts, attached) in back {
        assert_eq!(texts, std::slice::from_ref(&extra));
        assert_eq!(attached, &[files[1..].to_vec()]);
    }
    talk.says(say("small", &[&files[1]]));
    let saved = read_queue_in(state.path(), &keys);
    assert_eq!(saved[..16], before[2..]);
    assert_eq!(saved[16].files, files[1..]);
    assert_eq!(prompts(&talk).len(), 1);
}

#[test]
fn a_combination_is_kept_with_what_it_was_made_of_and_is_still_a_combination_after_a_restart_that_sends_nothing() {
    let state = Scratch::new("join-restart");
    let first = {
        let mut talk = Talk::new(chatty());
        talk.engine.queue_folder = Some(state.path().to_path_buf());
        talk.up();
        talk.says(say("the turn", &[]));
        talk.says(say("one", &[]));
        talk.says(say("two", &[]));
        talk.says(say("three", &[]));
        let mut window = Window::new();
        window.hears(&mut talk);
        let ids = ids(&window);
        join(&mut talk, &mut window, &[ids[0], ids[1]]);
        assert_eq!(window.words(), ["one\n\ntwo", "three"]);
        read_queue_in(state.path(), &talk.engine.queue_keys())
    };
    assert_eq!(first.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), ["one\n\ntwo", "three"]);
    assert_eq!(first[0].parts.iter().map(|part| part.text.as_str()).collect::<Vec<_>>(), ["one", "two"], "what it was made of is saved with it");
    assert!(first[1].parts.is_empty());

    let mut talk = Talk::new(crate::acp::Options { resume: Some("s1".into()), ..chatty() });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    crate::acp::tests::up_with(&mut talk, json!({"loadSession": true, "sessionCapabilities": {"resume": {}}}));
    let begins = talk
        .sent
        .iter()
        .find(|line| line["method"].as_str().is_some_and(|method| method.starts_with("session/") && method != "session/prompt"))
        .expect("a request that goes back to the session")
        .clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": begins["id"], "result": {"sessionId": "s1"}}));
    assert!(prompts(&talk).is_empty(), "nothing is sent on the person's behalf after a restart, and nothing is tried again: {:?}", talk.sent_methods());
    assert_eq!(talk.engine.queued_words(), ["one\n\ntwo", "three"]);
    let mut window = Window::new();
    window.hears(&mut talk);
    assert_eq!(window.words(), ["one\n\ntwo", "three"]);
    let facts = window.facts();
    assert_eq!(facts.len(), 2, "the window is told the names after a restart too: {:?}", window.told);
    assert_eq!(facts[0].parts, 2);
    assert!(facts[0].id != 0 && facts[1].id != 0 && facts[0].id != facts[1].id);
    // And it is split into the messages it was made of, after the restart.
    talk.says(chat::Input::QueueSplit { id: facts[0].id, discard: false });
    window.hears(&mut talk);
    assert_eq!(window.words(), ["one", "two", "three"]);
    assert!(prompts(&talk).is_empty());
}

#[test]
fn a_paused_queue_stays_paused_when_its_lines_are_combined_or_split() {
    let state = Scratch::new("join-paused");
    {
        let mut talk = Talk::new(chatty());
        talk.engine.queue_folder = Some(state.path().to_path_buf());
        talk.up();
        talk.says(say("the turn", &[]));
        talk.says(say("one", &[]));
        talk.says(say("two", &[]));
    }
    let mut talk = Talk::new(crate::acp::Options { resume: Some("s1".into()), ..chatty() });
    talk.engine.queue_folder = Some(state.path().to_path_buf());
    crate::acp::tests::up_with(&mut talk, json!({"loadSession": true, "sessionCapabilities": {"resume": {}}}));
    let begins = talk
        .sent
        .iter()
        .find(|line| line["method"].as_str().is_some_and(|method| method.starts_with("session/") && method != "session/prompt"))
        .expect("a request that goes back to the session")
        .clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": begins["id"], "result": {"sessionId": "s1"}}));
    assert!(talk.engine.queue_paused, "a queue that came back waits for the person");
    let mut window = Window::new();
    window.hears(&mut talk);
    let ids = ids(&window);
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    assert_eq!(window.words(), ["one\n\ntwo"]);
    assert!(talk.engine.queue_paused, "combining is not a press of send");
    let combined = window.facts()[0].id;
    talk.says(chat::Input::QueueSplit { id: combined, discard: false });
    window.hears(&mut talk);
    assert_eq!(window.words(), ["one", "two"]);
    assert!(talk.engine.queue_paused, "nor is splitting");
    assert!(prompts(&talk).is_empty(), "{:?}", talk.sent_methods());
}

#[test]
fn a_window_that_comes_later_is_told_the_rows_and_the_names_of_the_queue_as_it_is() {
    let (mut talk, mut window) = at_work(&[("a", &[]), ("b", &[]), ("c", &[])]);
    let ids = ids(&window);
    join(&mut talk, &mut window, &[ids[0], ids[1]]);
    // A second window asks for the Thread again.
    talk.says(chat::Input::Resend);
    let mut later = Window::new();
    later.hears(&mut talk);
    assert_eq!(later.words(), ["a\n\nb", "c"], "the combination is one row for a window that comes later");
    assert_eq!(later.names().len(), 2);
    assert!(later.names().iter().all(Option::is_some), "and it has the names: {:?}", later.told);
    assert_eq!(later.facts()[0].parts, 2);
}

#[test]
fn a_part_of_the_prompt_never_carries_the_note_of_the_person_twice() {
    // The person's instructions go before the words of the first turn, once: at the head of the first part.
    let (talk, _) = at_work(&[("a", &[]), ("b", &[])]);
    let engine = &talk.engine;
    let message = Saying { text: "a\n\nb".into(), note: "NOTE".into(), parts: vec![Part { id: 1, text: "a".into(), files: vec![] }, Part { id: 2, text: "b".into(), files: vec![] }], ..Saying::default() };
    let blocks: Vec<String> = engine.prompt_of(&message).as_array().unwrap().iter().map(shown).collect();
    assert_eq!(blocks, ["NOTE", "a", "b"]);
}

#[test]
fn the_text_of_a_combination_leaves_out_the_parts_that_have_no_words() {
    let part = |text: &str| Part { id: 0, text: text.into(), files: vec![] };
    assert_eq!(joined_text(&[part("a"), part(""), part("  "), part("b")]), "a\n\nb");
    assert_eq!(joined_text(&[part("")]), "");
    let with_files = vec![Part { id: 1, text: "a".into(), files: vec!["/x/1".into(), "/x/2".into()] }, Part { id: 2, text: "b".into(), files: vec!["/x/1".into()] }];
    assert_eq!(joined_files(&with_files), ["/x/1", "/x/2", "/x/1"], "no file is dropped or said once that was said twice");
}

#[test]
fn the_labels_of_a_part_count_on_from_the_files_of_the_parts_before_it() {
    let part = |text: &str, files: &[&str]| Part { id: 0, text: text.into(), files: files.iter().map(|file| file.to_string()).collect() };
    let parts = vec![part("look [Attachment 1]", &["/x/1"]), part("a file alone", &["/x/9"]), part("and [Attachment 1] then [Attachment 2]", &["/x/2", "/x/3"])];
    // The third part's files come after the two files before it, so its labels name its own pictures in the list of the combination.
    assert_eq!(joined_text(&parts), "look [Attachment 1]\n\na file alone\n\nand [Attachment 3] then [Attachment 4]");
    assert_eq!(joined_files(&parts), ["/x/1", "/x/9", "/x/2", "/x/3"]);
    // Words that have no labels that make sense are left as they are.
    let plain = vec![part("see [Attachment 7]", &["/x/1"]), part("and [Attachment 1]", &["/x/2"])];
    assert_eq!(joined_text(&plain), "see [Attachment 7]\n\nand [Attachment 2]");
}

#[test]
fn only_a_line_that_begins_with_a_slash_or_a_bang_is_a_command() {
    assert!(is_command("/compact"));
    assert!(is_command("  /model x"));
    assert!(is_command("!ls -la"));
    assert!(!is_command("see /etc/hosts"));
    assert!(!is_command("really!"));
    assert!(!is_command(""));
}
