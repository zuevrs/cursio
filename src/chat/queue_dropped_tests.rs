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
}
