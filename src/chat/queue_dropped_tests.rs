//! What a Stop gives back from the queue, on the wire (b221): `files` rides beside `texts`, one list for each message of them, and is left out where no
//! message has a file. A window on another computer talks to the server of that computer, and the two are not always of one build: a window must read the
//! words of an older server that knows no files, and an older window must read what a new server tells of messages that had none.

use super::*;

fn read(json: &str) -> Event {
    serde_json::from_str(json).expect("an event of the wire")
}

fn told(event: &Event) -> String {
    serde_json::to_string(event).expect("an event is JSON")
}

#[test]
fn what_an_older_server_tells_is_read_and_what_is_told_with_no_file_is_what_an_older_window_reads() {
    let old = r#"{"t":"queue_dropped","texts":["first","second"]}"#;
    let event = read(old);
    assert!(matches!(&event, Event::QueueDropped { texts, .. } if texts == &["first", "second"]), "{event:?}");
    assert_eq!(told(&event), old, "no message had a file: it is told as it always was, byte for byte");
    // What was told before the words had a field of their own is not a fault of this one either.
    assert!(matches!(read(r#"{"t":"queue_dropped"}"#), Event::QueueDropped { texts, .. } if texts.is_empty()));
}

#[test]
fn the_files_ride_beside_the_words_one_list_for_each_message() {
    let new = r#"{"t":"queue_dropped","texts":["first","","third"],"files":[[],["/p/shot.png","/p/note.md"],[]]}"#;
    let event = read(new);
    assert_eq!(told(&event), new, "what a window reads of it is told again as it was");
}

#[test]
fn a_window_of_an_older_build_reads_what_a_new_server_tells_with_files() {
    // The files are one more field of a message that an older window does not know: it takes the words and leaves the rest.
    #[derive(serde::Deserialize, Debug)]
    #[serde(tag = "t", rename_all = "snake_case")]
    enum Older {
        QueueDropped {
            #[serde(default)]
            texts: Vec<String>,
        },
    }
    let Older::QueueDropped { texts } = serde_json::from_str(r#"{"t":"queue_dropped","texts":["first"],"files":[["/p/shot.png"]]}"#).unwrap();
    assert_eq!(texts, ["first"]);
    let Older::QueueDropped { texts } = serde_json::from_str(r#"{"t":"queue_dropped","texts":["piece"],"part":[0,32]}"#).unwrap();
    assert_eq!(texts, ["piece"]);
}

#[test]
fn a_stop_told_in_several_events_gives_each_of_them_to_the_field_once_in_order() {
    use crate::testkit::small::{log_of, user};
    let mut log = log_of(vec![user("first"), user("second"), user("third")]);
    log.apply(Event::QueueDropped { part: None, texts: vec!["a".into(), "b".into()], files: Vec::new() });
    log.apply(Event::QueueDropped { part: None, texts: vec!["c".into()], files: Vec::new() });
    let words: Vec<Vec<&str>> = log.dropped_queue.iter().map(|(_, held)| held.iter().map(|message| message.text.as_str()).collect()).collect();
    assert_eq!(words, [vec!["a", "b"], vec!["c"]], "none replaces another, and they stay in the order they came");
    let seqs: Vec<u64> = log.dropped_queue.iter().map(|(seq, _)| *seq).collect();
    assert!(seqs[0] < seqs[1], "each has a number of its own, which is how the field takes each once: {seqs:?}");
    // What a new message of the person begins puts them away: they were taken to the field before it was written.
    log.apply(user("fourth"));
    assert!(log.dropped_queue.is_empty());
}

#[test]
fn fragments_reach_the_field_as_one_message_between_independent_drafts() {
    let mut log = ChatLog::default();
    log.apply(read(r#"{"t":"queue_dropped","texts":["before"]}"#));
    log.apply(read(r#"{"t":"queue_dropped","texts":["сло"],"files":[["/p/note.md"]],"part":[0,10]}"#));
    assert_eq!(log.dropped_queue.len(), 1);
    log.apply(read(r#"{"t":"queue_dropped","texts":["во"],"part":[6,10]}"#));
    log.apply(read(r#"{"t":"queue_dropped","texts":["after"]}"#));
    let returned: Vec<_> = log.dropped_queue.iter().flat_map(|(_, messages)| messages).collect();
    assert_eq!(returned.iter().map(|message| message.text.as_str()).collect::<Vec<_>>(), ["before", "слово", "after"]);
    assert_eq!(returned[1].files, ["/p/note.md"]);
}

#[test]
fn an_interrupted_fragment_never_takes_the_next_draft_as_its_tail() {
    let mut log = ChatLog::default();
    log.apply(read(r#"{"t":"queue_dropped","texts":["ab"],"part":[0,5]}"#));
    log.apply(read(r#"{"t":"queue_dropped","texts":["next"]}"#));
    let returned: Vec<_> = log.dropped_queue.iter().flat_map(|(_, messages)| messages).map(|message| message.text.as_str()).collect();
    assert_eq!(returned, ["ab", "next"]);
}
