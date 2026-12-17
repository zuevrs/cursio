//! A query of one word costs a look at the messages of the Threads that it shows, whatever the number of Threads that say the word (`Index::search_counted`): twenty thousand Threads
//! that all say `con` are no more messages looked at than ten. The work is counted in messages, never timed.

use super::*;
use crate::sessions::Product;

const THREADS: usize = 20_000;

/// A Thread of three messages: `context` in the second and, in the third, the word `con` itself for one Thread in seven and `config` for the rest.
fn thread(at: usize) -> Arc<Record> {
    let itself = at.is_multiple_of(7);
    let texts = [
        "please look at the project".to_string(),
        format!("the context of number {at}"),
        if itself { "what does con mean here".to_string() } else { format!("the config of number {at}") },
    ];
    Arc::new(Record {
        product: Product::Claude,
        id: format!("t{at:05}"),
        cwd: "/work/app".to_string(),
        title: String::new(),
        at: 1_000 + at as u64,
        // A hit is shown only while its file is there.
        file: std::env::current_exe().unwrap(),
        len: 1,
        stamp: 1,
        messages: texts
            .iter()
            .enumerate()
            .map(|(place, text)| Said { who: if place % 2 == 0 { Who::You } else { Who::Agent }, at: None, text: text.as_str().into() })
            .collect(),
    })
}

#[test]
fn a_beginning_that_every_thread_says_looks_at_the_messages_of_the_threads_it_shows_and_no_others() {
    let index = Index::build((0..THREADS).map(thread).collect());
    let words = Words::parse("con").expect("a beginning to look for");
    let (most, mut looked) = (8, 0);
    let found = index.search_counted(&words, most, &[], &[], &mut looked);
    assert_eq!((found.hits.len(), found.more), (most, THREADS - most), "eight are shown and the others are counted");
    // The word itself ranks above the words that begin with it, and the newer Thread above the older: the newest eight of those that say `con`.
    let shown: Vec<&str> = found.hits.iter().map(|hit| hit.id.as_str()).collect();
    let expected: Vec<String> = (0..THREADS).rev().filter(|at| at % 7 == 0).take(most).map(|at| format!("t{at:05}")).collect();
    assert_eq!(shown, expected);
    assert!(found.hits.iter().all(|hit| hit.nth == 1), "`context`, said before it in the Thread, says the beginning too");
    assert!(looked <= most * 2 * 3, "{looked} messages looked at for {THREADS} Threads: three for each Thread that is shown, and the ones before its message for the place of it");
}

#[test]
fn a_query_of_one_word_finds_what_it_found_before_it_was_settled_by_the_words_of_a_thread() {
    let index = Index::build((0..300).map(thread).collect());
    let words = Words::parse("config").expect("a word to look for");
    let found = index.search(&words, 1000);
    let mut ids: Vec<String> = found.hits.iter().map(|hit| hit.id.clone()).collect();
    ids.sort();
    let expected: Vec<String> = (0..300).filter(|at| at % 7 != 0).map(|at| format!("t{at:05}")).collect();
    assert_eq!(ids, expected, "the Threads that say `config`, and no other");
    assert!(found.hits.iter().all(|hit| hit.nth == 0 && hit.who == Who::You), "the message shown is the third, the only one that says it");
    assert!(found.hits.iter().all(|hit| hit.sentence.contains("config")), "and its sentence has the word");
}
