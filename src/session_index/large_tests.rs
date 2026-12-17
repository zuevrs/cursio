//! What a query that a person narrowed costs on an index as large as a heavy user's keeps (twelve thousand Threads): the answer is what a plain walk over the Threads says, the work is counted in
//! messages and never timed, the chips are offered what the walk counts, an empty answer costs no message, the file that the index is saved as is no bigger than the size that was counted for it,
//! and the messages next to a hit and the place of a phrase said again are asked of one Thread, however long, among all the others.

use super::*;
use crate::sessions::Product;

const THREADS: usize = 12_000;
const NOW: u64 = 1_800_000_000;
const DAY: u64 = 86_400;

/// Thread `n`: the project is one of fifty and the agent one of two; it was last written to `n` ten-minute steps before `NOW`. The person asks, the agent says that the cache is stale and the
/// person thanks it; that third message has no time of its own for every fifth Thread.
fn thread(n: usize) -> Arc<Record> {
    let written = NOW - n as u64 * 600;
    let said = |who: Who, ago: u64, text: String, timed: bool| Said { who, at: timed.then(|| NonZeroU32::new((written - ago) as u32)).flatten(), text: text.into() };
    Arc::new(Record {
        product: if n % 2 == 0 { Product::Claude } else { Product::Codex },
        id: format!("t{n:05}"),
        cwd: format!("/work/p{:02}", n % 50),
        title: String::new(),
        at: written,
        // A hit is shown only while its file is there.
        file: std::env::current_exe().unwrap(),
        len: 1,
        stamp: 1,
        messages: vec![
            said(Who::You, 120, format!("please check the cache number {n}"), true),
            said(Who::Agent, 60, format!("the cache of number {n} is stale"), true),
            said(Who::You, 0, "thanks, the cache looks fine".to_string(), n % 5 != 0),
        ],
    })
}

fn big() -> Index {
    Index::build((0..THREADS).map(thread).collect())
}

fn ask<'a>(words: &'a Words, narrowing: &'a Narrowing, scope: &'a Scope, most: usize) -> Ask<'a> {
    Ask { words, most, titled: &[], carried: &[], narrowing, scope: Some(scope) }
}

/// The ids of the Threads that a walk over all of them finds to say `cache` in a message that every part of `narrowing` lets through (a message with no time is judged by its Thread's).
fn walked(index: &Index, narrowing: &Narrowing) -> Vec<String> {
    let words = Words::parse("cache").unwrap();
    let reach = match narrowing.period {
        Period::Any => 0,
        Period::Day => NOW - DAY,
        Period::Week => NOW - 7 * DAY,
        Period::Month => NOW - 30 * DAY,
        Period::Year => NOW - 365 * DAY,
    };
    let mut ids: Vec<String> = index
        .records
        .iter()
        .filter(|record| narrowing.project.as_deref().is_none_or(|project| Path::new(&record.cwd) == project))
        .filter(|record| narrowing.agent.is_none_or(|agent| agent == record.product))
        .filter(|record| {
            record.messages.iter().any(|said| words.say(&said.text) && narrowing.author.is_none_or(|who| who == said.who) && said.at.map_or(record.at, |at| u64::from(at.get())) >= reach)
        })
        .map(|record| record.id.clone())
        .collect();
    ids.sort();
    ids
}

#[test]
fn a_narrowed_query_on_twelve_thousand_threads_finds_what_a_walk_over_them_finds_and_looks_at_no_message_twice() {
    let index = big();
    assert_eq!((index.threads(), index.messages()), (THREADS, THREADS * 3));
    let words = Words::parse("cache").unwrap();
    let scope = Scope { now: NOW, ..Scope::default() };
    let narrowings = [
        Narrowing::default(),
        Narrowing { author: Some(Who::Agent), ..Narrowing::default() },
        Narrowing { period: Period::Week, ..Narrowing::default() },
        Narrowing { period: Period::Day, author: Some(Who::You), ..Narrowing::default() },
        Narrowing { project: Some(PathBuf::from("/work/p07")), period: Period::Month, ..Narrowing::default() },
        Narrowing { agent: Some(Product::Codex), author: Some(Who::You), period: Period::Year, project: Some(PathBuf::from("/work/p13")), archive: Archive::Included },
    ];
    for narrowing in narrowings {
        let mut looked = 0;
        let found = index.search_asked_counted(&ask(&words, &narrowing, &scope, THREADS), &mut looked);
        let mut ids: Vec<String> = found.hits.iter().map(|hit| hit.id.clone()).collect();
        ids.sort();
        assert_eq!(ids, walked(&index, &narrowing), "{narrowing:?}");
        assert_eq!(found.more, 0, "{narrowing:?}");
        // Every message is looked at once to settle its Thread, and the messages before the found one once more to tell which of those that say the words it is.
        let before_found: usize = found.hits.iter().map(|hit| hit.place).sum();
        assert!(looked <= index.messages() + before_found, "{looked} messages looked at, of {} and {before_found} before the found ones: {narrowing:?}", index.messages());
    }
}

#[test]
fn the_chips_are_offered_what_a_walk_counts_without_the_narrowing_of_each_chips_own() {
    let index = big();
    let words = Words::parse("cache").unwrap();
    let scope = Scope { now: NOW, ..Scope::default() };
    let narrowing = Narrowing { project: Some(PathBuf::from("/work/p07")), agent: Some(Product::Codex), author: Some(Who::You), ..Narrowing::default() };
    let found = index.search_asked(&ask(&words, &narrowing, &scope, 8));
    assert_eq!(found.hits.len(), 8, "the Threads of that project and that agent that the person said it in: more than are shown");
    // The projects are counted with the agent and the author that were chosen: the odd Threads are Codex's, and a project is odd or even all through, so twenty-five projects of two hundred and forty.
    assert_eq!(found.facets.projects.len(), 25);
    assert!(found.facets.projects.iter().all(|(_, count)| *count == THREADS / 50), "{:?}", found.facets.projects);
    assert!(found.facets.projects.contains(&(PathBuf::from("/work/p07"), THREADS / 50)));
    // The agents are counted with the project that was chosen, whose Threads are all Codex's.
    assert_eq!(found.facets.agents, vec![(Product::Codex, THREADS / 50)]);
}

#[test]
fn words_nobody_said_and_a_narrowing_nothing_fits_give_nothing_and_the_first_costs_no_message() {
    let index = big();
    let scope = Scope { now: NOW, ..Scope::default() };
    let none = Narrowing::default();
    let nobody = Words::parse("zebrafish").unwrap();
    let mut looked = 0;
    let found = index.search_asked_counted(&ask(&nobody, &none, &scope, 8), &mut looked);
    assert!(found.hits.is_empty() && found.more == 0 && found.facets == Facets::default());
    assert_eq!(looked, 0, "no Thread holds the word: no message was looked at");

    let words = Words::parse("cache").unwrap();
    let nowhere = Narrowing { project: Some(PathBuf::from("/work/none")), ..Narrowing::default() };
    let found = index.search_asked(&ask(&words, &nowhere, &scope, 8));
    assert!(found.hits.is_empty() && found.more == 0);
    assert_eq!(found.facets.projects.len(), 50, "the chip of the project still offers the others, to be turned to");
    assert!(found.facets.agents.is_empty(), "and the agents of the project that has no Thread are none");
}

#[test]
fn the_file_of_the_index_is_no_bigger_than_the_size_that_was_counted_for_it_and_gives_back_each_time_and_each_lack_of_one() {
    let index = big();
    let bytes = index.to_bytes();
    assert!(bytes.len() as u64 <= index.cost() + 64, "{} bytes for a cost of {}", bytes.len(), index.cost());
    let back = Index::from_bytes(&bytes).expect("the file reads");
    assert_eq!((back.threads(), back.messages()), (index.threads(), index.messages()));
    let times = |index: &Index| -> Vec<Option<NonZeroU32>> { index.records.iter().flat_map(|record| record.messages.iter().map(|said| said.at)).collect() };
    let (saved, read) = (times(&index), times(&back));
    assert_eq!(saved, read, "the time of each message, and the lack of one, is what was saved");
    assert_eq!(saved.iter().filter(|at| at.is_none()).count(), THREADS / 5, "one Thread in five says no time for its last message");
}

#[test]
fn the_messages_next_to_a_hit_and_the_place_of_a_phrase_said_again_are_asked_of_one_very_long_thread_among_many() {
    const LONG: usize = 30_000;
    let ask_again = "continue the cache work";
    let messages: Vec<Said> = (0..LONG)
        .map(|at| if at % 3 == 0 { Said { who: Who::You, at: None, text: ask_again.into() } } else { Said { who: Who::Agent, at: None, text: format!("reply {at}").into() } })
        .collect();
    let long = Arc::new(Record { id: "long".to_string(), messages, ..Arc::unwrap_or_clone(thread(1)) });
    let mut threads: Vec<Arc<Record>> = (0..2_000).map(thread).collect();
    threads.push(long);
    let index = Index::build(threads);
    let words = Words::parse("continue cache").unwrap();
    let found = index.search(&words, 8);
    let mut hit = found.hits.into_iter().find(|hit| hit.id == "long").expect("the long Thread says the words");
    // The last time that it was asked, said by the agent's reply before and after it.
    (hit.place, hit.nth) = (LONG - 3, LONG / 3 - 1);
    assert_eq!(index.occurrence(&hit), Some(LONG / 3 - 1), "as many asks come before it as the Thread has said before its place");
    let around = index.around(&hit, None, 2).expect("the Thread is held as the hit saw it");
    let said = |near: &[Near]| near.iter().map(|near| near.text.clone()).collect::<Vec<_>>();
    assert_eq!(said(&around.before), [format!("reply {}", LONG - 5), format!("reply {}", LONG - 4)]);
    assert_eq!(said(&around.after), [format!("reply {}", LONG - 2), format!("reply {}", LONG - 1)]);
    assert_eq!(around.found.text, ask_again);
}
