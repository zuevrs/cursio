//! The words that were said in a Thread that a tab of the window carries above its own session (`Workspace::sessions_carried`) are not found again as a Thread of their own:
//! the tab says them already. The search is told which Threads they are (`search_beyond`), and leaves them out of the hits and out of what is more.

use super::*;
use crate::sessions::Product;

fn thread(id: &str, at: u64, messages: &[(Who, &str)]) -> Arc<Record> {
    Arc::new(Record {
        product: Product::Omp,
        id: id.to_string(),
        cwd: "/work/app".to_string(),
        title: String::new(),
        at,
        // A hit is shown only while its file is there.
        file: std::env::current_exe().unwrap(),
        len: 1,
        stamp: 1,
        messages: messages.iter().map(|(who, text)| Said { who: *who, at: None, text: (*text).into() }).collect(),
    })
}

fn ids(found: &Found) -> Vec<&str> {
    found.hits.iter().map(|hit| hit.id.as_str()).collect()
}

fn index() -> Index {
    Index::build(vec![
        thread("carried-old", 1_800_000_900, &[(Who::You, "warm the cache"), (Who::Agent, "The cache is warm.")]),
        thread("carried-other", 1_800_000_800, &[(Who::You, "clear the cache")]),
        thread("carried-third", 1_800_000_700, &[(Who::You, "why is the cache cold")]),
    ])
}

#[test]
fn a_thread_that_a_tab_carries_is_no_hit_and_is_not_counted_in_what_is_more() {
    let words = Words::parse("cache").expect("words to look for");
    let index = index();
    let all = index.search_beyond(&words, 8, &[], &[]);
    assert_eq!(ids(&all), ["carried-old", "carried-other", "carried-third"], "nothing is carried: every Thread that says it, as before");

    let carried = vec!["carried-old".to_string()];
    let left = index.search_beyond(&words, 8, &[], &carried);
    assert_eq!(ids(&left), ["carried-other", "carried-third"], "the Thread the tab carries is not found again");

    let few = index.search_beyond(&words, 1, &[], &carried);
    assert_eq!((ids(&few), few.more), (vec!["carried-other"], 1), "and it is not one of what is more");
}

#[test]
fn a_word_that_names_no_thread_leaves_every_hit_where_it_was() {
    let words = Words::parse("cache").expect("words to look for");
    let stray = vec!["not-a-thread".to_string(), String::new()];
    assert_eq!(ids(&index().search_beyond(&words, 8, &[], &stray)).len(), 3);
}
