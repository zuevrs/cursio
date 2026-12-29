//! The message that a row of the tasks of assistants goes to is the message that the one search finds in the same Thread, made by the same code (`session_index::Hit::new`): the window opens either
//! the same way, by the place of the message, how many say the same before it and what it begins with, and there is no second engine that says where a message is.

use super::fixtures::*;
use crate::session_index::{Words, Who};
use crate::sessions::Product;
use crate::task_find::hit::Source;

#[test]
fn a_row_of_the_tasks_names_the_message_by_what_the_one_search_names_it_by() {
    let mut world = World::new("same-hit");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    world.add(Spec::new(&mira, &app).title("Review the parser").child("thr-1"));
    let said = [(Who::You, "Review the parser."), (Who::Agent, "A race in the tokenizer cache."), (Who::You, "Thanks, go on.")];
    let threads = index(vec![thread(Product::Claude, "thr-1", &said)]);

    let ours = threads.search(&Words::parse("tokenizer").unwrap(), 8).hits.into_iter().next().expect("the one search finds the message");
    let Source::Message(theirs) = world.library_find("tokenizer", Some(&threads)).hits.remove(0).source else { panic!("a message") };
    let names = |hit: &crate::session_index::Hit| (hit.product, hit.id.clone(), hit.place, hit.nth, hit.who, hit.anchor, hit.seen, hit.said_at, hit.file.clone());
    assert_eq!(names(&theirs), names(&ours));
    assert_eq!(threads.occurrence(&theirs), threads.occurrence(&ours), "so the window goes to the same one of those that say the same");
    assert_eq!(threads.occurrence(&ours), Some(0));
}
