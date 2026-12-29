//! A refresh for sources that are only some of the Threads (`refresh_keeping`, the default scope of the lists): what the index had of the others stays in it as it was, is not read
//! again, and goes when its file is gone. A refresh that says it has every Thread (`refresh`) drops what it does not name, as it always did.

use super::*;
use crate::testkit::scratch::fresh;
use serde_json::json;
use std::time::Duration;

/// A Thread of one message in a file of its own in `dir`, last written `at` seconds after the start of time.
fn source(dir: &Path, id: &str, at: u64) -> Source {
    let file = dir.join(format!("{id}.jsonl"));
    let line = json!({"type": "user", "message": {"content": format!("{id} lockfile")}});
    std::fs::write(&file, format!("{line}\n")).unwrap();
    Source { product: Product::Claude, id: id.to_string(), cwd: "/w".into(), title: format!("Thread {id}"), at: UNIX_EPOCH + Duration::from_secs(at), file }
}

/// The ids that the index holds, newest first (every Thread here says `lockfile`).
fn held(index: &Index) -> Vec<String> {
    index.search(&Words::parse("lockfile").expect("a word"), 8).hits.into_iter().map(|hit| hit.id).collect()
}

#[test]
fn what_the_index_had_of_a_thread_that_is_not_named_stays_and_is_not_read_again() {
    let dir = fresh("keeping-stays");
    let (a, b, c) = (source(&dir, "a", 300), source(&dir, "b", 200), source(&dir, "c", 100));
    let path = dir.join("home").join(FILE);
    let Refreshed::New(all) = refresh(&path, &[a.clone(), b.clone(), c.clone()], 1 << 20, None) else { panic!("not new") };
    assert_eq!(held(&all), ["a", "b", "c"]);
    // The file of `a` is written over, and `a` is not named: nothing of it is read, so nothing changes.
    std::fs::write(&a.file, format!("{}\n", json!({"type": "user", "message": {"content": "rewritten about zebras"}}))).unwrap();
    assert!(matches!(refresh_keeping(&path, std::slice::from_ref(&b), 1 << 20, Some(&*all)), Refreshed::Same));
    assert!(all.search(&Words::parse("zebras").expect("a word"), 8).hits.is_empty(), "the words of the Thread that was not named are the ones that were read before");
    // A refresh that has every Thread drops the ones it does not name.
    let Refreshed::New(only) = refresh(&path, std::slice::from_ref(&b), 1 << 20, Some(&*all)) else { panic!("not new") };
    assert_eq!(held(&only), ["b"]);
}

#[test]
fn a_thread_that_is_not_named_goes_when_its_file_is_gone() {
    let dir = fresh("keeping-gone");
    let (a, b, c) = (source(&dir, "a", 300), source(&dir, "b", 200), source(&dir, "c", 100));
    let path = dir.join("home").join(FILE);
    let Refreshed::New(all) = refresh(&path, &[a.clone(), b.clone(), c.clone()], 1 << 20, None) else { panic!("not new") };
    std::fs::remove_file(&c.file).unwrap();
    let Refreshed::New(left) = refresh_keeping(&path, std::slice::from_ref(&b), 1 << 20, Some(&*all)) else { panic!("not new") };
    assert_eq!(held(&left), ["a", "b"], "the Thread whose file is gone is dropped, the one that was not named stays");
    assert_eq!(Index::load(&path, 1 << 20).unwrap().threads(), 2, "and the index on the disk is what the window has");
}

#[test]
fn a_thread_that_is_named_is_the_one_that_is_read_and_the_others_are_counted_in_the_size() {
    let dir = fresh("keeping-size");
    let (a, b) = (source(&dir, "a", 300), source(&dir, "b", 200));
    let path = dir.join("home").join(FILE);
    let Refreshed::New(all) = refresh(&path, &[a.clone(), b.clone()], 1 << 20, None) else { panic!("not new") };
    // A size that holds one Thread only: the one that is named comes first, and what was kept of the other does not fit.
    let one = all.records.iter().map(|record| record.cost()).max().expect("two records");
    let Refreshed::New(small) = refresh_keeping(&path, std::slice::from_ref(&b), one, Some(&*all)) else { panic!("not new") };
    assert_eq!(held(&small), ["b"]);
}
