//! A Thread is passed over by the words that all its messages hold together (`Index::held`) before its messages are looked at. That must never leave out a
//! Thread that has a message that says the words, wherever in the list that message stands, and must never make a Thread of words said apart a hit.

use super::*;
use crate::sessions::Product;

fn thread(id: &str, at: u64, messages: &[&str]) -> Arc<Record> {
    Arc::new(Record {
        product: Product::Claude,
        id: id.to_string(),
        cwd: "/work/app".to_string(),
        title: String::new(),
        at,
        // A hit is shown only while its file is there.
        file: std::env::current_exe().unwrap(),
        len: 1,
        stamp: 1,
        messages: messages
            .iter()
            .enumerate()
            .map(|(place, text)| Said { who: if place % 2 == 0 { Who::You } else { Who::Agent }, at: None, text: (*text).into() })
            .collect(),
    })
}

fn ids(index: &Index, query: &str) -> Vec<String> {
    index.search(&Words::parse(query).expect("words to look for"), 50).hits.into_iter().map(|hit| hit.id).collect()
}

struct Lcg(u64);

impl Lcg {
    fn below(&mut self, count: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % count as u64) as usize
    }
}

#[test]
fn a_thread_is_found_by_a_message_wherever_in_its_list_the_message_stands() {
    let index = Index::build(vec![
        thread("t-last", 300, &["first words", "middle", "the zebra is last"]),
        thread("t-first", 200, &["zebra crossing first", "something else", "and more"]),
        thread("t-empty", 150, &[]),
        thread("t-none", 100, &["nothing here", "still nothing"]),
        thread("t-one", 50, &["zebra"]),
    ]);
    assert_eq!(ids(&index, "zebra"), ["t-last", "t-first", "t-one"], "the Threads that say it, the newer first, whatever stands beside them");
    let found = index.search(&Words::parse("zebra").unwrap(), 1);
    assert_eq!((found.hits.len(), found.more), (1, 2), "one is shown and the others are counted");
    assert!(ids(&index, "nothing").contains(&"t-none".to_string()), "the Thread after one with no message is found by its own messages");
}

#[test]
fn words_said_apart_in_one_thread_are_no_hit_and_words_said_together_are() {
    let index = Index::build(vec![
        thread("apart", 300, &["the lockfile broke", "the cache was warm"]),
        thread("together", 200, &["lockfile and cache both"]),
        thread("only-one", 100, &["lockfile only", "nothing else"]),
    ]);
    assert_eq!(ids(&index, "lockfile cache"), ["together"]);
    assert_eq!(ids(&index, "lockfile"), ["apart", "together", "only-one"]);
    assert!(ids(&index, "lockfile cache zebra").is_empty(), "a word that no Thread has leaves nothing");
}

#[test]
fn the_threads_found_are_those_that_have_a_message_that_says_the_words() {
    let vocabulary = ["cache", "cached", "cachet", "lock", "lockfile", "file", "filed", "zebra", "alpha", "beta", "the", "and"];
    let mut rng = Lcg(0x2545_f491_4f6c_dd1d);
    let mut texts: Vec<Vec<String>> = Vec::new();
    for _ in 0..40 {
        let mut messages = Vec::new();
        for _ in 0..rng.below(6) {
            let words: Vec<&str> = (0..1 + rng.below(5)).map(|_| vocabulary[rng.below(vocabulary.len())]).collect();
            messages.push(words.join(" "));
        }
        texts.push(messages);
    }
    let records: Vec<Arc<Record>> = texts
        .iter()
        .enumerate()
        .map(|(at, messages)| {
            let said: Vec<&str> = messages.iter().map(String::as_str).collect();
            thread(&format!("t{at:02}"), 1_000 + at as u64, &said)
        })
        .collect();
    let index = Index::build(records);
    for query in ["cache", "cach", "cached", "lock", "lockfile", "file", "zebra", "alpha beta", "cache lockfile", "lock file zebra", "the and", "zeb alp", "filed cachet"] {
        let words = Words::parse(query).expect("words to look for");
        let mut found = ids(&index, query);
        found.sort();
        let mut expected: Vec<String> =
            texts.iter().enumerate().filter(|(_, messages)| messages.iter().any(|text| words.say(text))).map(|(at, _)| format!("t{at:02}")).collect();
        expected.sort();
        assert_eq!(found, expected, "{query:?}");
    }
}
