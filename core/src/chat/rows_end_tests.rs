//! Where the rows end and whether the agent's words are the last of them (`rows_end`), and that a Thread whose rows went to their file says which answer is being written (`ChatLog::writing_item`,
//! asked when a Thread's view is made) without being read back. Logic only: no window, no real agent.

use super::filed_rows::{MIN_ROWS, TAIL};
use super::{rows_end, ChatLog, Event, Item, Rows};

fn message(queued: bool) -> Item {
    Item::User { text: "and then the list".into(), files: Vec::new(), queued }
}

fn words() -> Item {
    Item::Said("I will read them".into())
}

#[test]
fn the_end_of_the_rows_is_before_the_messages_that_wait_and_says_whether_the_words_before_it_are_the_agents() {
    assert_eq!(rows_end(&[]), (0, false), "nothing in it");
    assert_eq!(rows_end(&[words()]), (1, true));
    assert_eq!(rows_end(&[words(), message(true), message(true)]), (1, true), "two messages wait behind the words");
    assert_eq!(rows_end(&[message(false)]), (1, false), "a message that does not wait is the end, and not the agent's words");
    assert_eq!(rows_end(&[message(true)]), (0, false), "only a message that waits");
    assert_eq!(rows_end(&[message(false), words(), message(false)]), (3, false), "the person spoke last");
}

#[test]
fn a_thread_that_went_to_its_file_says_which_answer_is_being_written_and_is_not_read_back_for_it() {
    let mut log = ChatLog::default();
    log.apply(Event::Started);
    let rows: Vec<Item> = (0..MIN_ROWS).map(|_| message(false)).chain([words(), message(true)]).collect();
    log.items = Rows::new(rows);
    let answer = log.items.len() - 2;
    assert!(log.items.look_asking(true, true, |held| {
        assert!(!held.is_filed(), "asked while the rows are still in memory");
        held.memo(TAIL, rows_end);
    }));
    assert!(log.items.is_filed());
    assert_eq!(log.writing_item(), Some(answer), "the words before the message that waits are the answer that is being said");
    assert!(log.items.is_filed(), "and nothing was read back to say so");
    log.over = true;
    assert_eq!(log.writing_item(), None, "a Thread that is over writes nothing");
}
