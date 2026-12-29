//! What a person narrows the words to (project, agent, author, period, archive) and what a window may look through at all (`Narrowing`, `Scope`, `Index::search_asked`): each narrowing alone,
//! all of them together, the search with none as it always was, what the chips are offered (`Facets`), and that a Thread that is not this window's is no hit.

use super::*;
use std::num::NonZeroU32;

const NOW: u64 = 1_800_000_000;
const DAY: u64 = 86_400;

/// A message at `age` seconds before `NOW`, said by `who`; an age of `None` is a line that has no time that reads.
fn said(who: Who, age: Option<u64>, text: &str) -> Said {
    Said { who, at: age.and_then(|age| NonZeroU32::new((NOW - age) as u32)), text: text.into() }
}

fn thread(product: Product, id: &str, cwd: &str, at_age: u64, messages: Vec<Said>) -> Arc<Record> {
    Arc::new(Record {
        product,
        id: id.to_string(),
        cwd: cwd.to_string(),
        title: format!("Title of {id}"),
        at: NOW - at_age,
        // A hit is shown only while its file is there.
        file: std::env::current_exe().unwrap(),
        len: 7,
        stamp: 9,
        messages,
    })
}

fn ids(found: &Found) -> Vec<&str> {
    found.hits.iter().map(|hit| hit.id.as_str()).collect()
}

fn ask<'a>(words: &'a Words, narrowing: &'a Narrowing, scope: Option<&'a Scope>) -> Ask<'a> {
    Ask { words, most: 20, titled: &[], carried: &[], narrowing, scope }
}

fn scope() -> Scope {
    Scope { now: NOW, ..Scope::default() }
}

/// Four Threads that all say `cache`, in two projects and three agents.
fn index() -> Index {
    Index::build(vec![
        thread(
            Product::Claude,
            "claude-app",
            "/work/app",
            DAY,
            vec![said(Who::You, Some(3 * DAY), "warm the cache"), said(Who::Agent, Some(DAY), "The cache is warm now.")],
        ),
        thread(Product::Codex, "codex-app", "/work/app/src", 2 * DAY, vec![said(Who::Agent, Some(2 * DAY), "I cleared the cache"), said(Who::You, Some(2 * DAY), "thanks")]),
        thread(Product::Claude, "claude-api", "/work/api", 20 * DAY, vec![said(Who::You, Some(20 * DAY), "why is the cache cold")]),
        thread(Product::Omp, "omp-api", "/work/api", 400 * DAY, vec![said(Who::Agent, Some(400 * DAY), "the cache layer is in api.rs")]),
    ])
}

fn projects() -> Scope {
    Scope { projects: vec![(PathBuf::from("/work/app"), vec![PathBuf::from("/work/app")]), (PathBuf::from("/work/api"), vec![PathBuf::from("/work/api")])], ..scope() }
}

#[test]
fn with_nothing_asked_the_search_is_the_search_it_always_was() {
    let index = index();
    let words = Words::parse("cache").unwrap();
    let open = Narrowing::default();
    assert!(open.is_open());
    let before = index.search_beyond(&words, 20, &[], &[]);
    for scope in [None, Some(&scope()), Some(&projects())] {
        let asked = index.search_asked(&ask(&words, &open, scope));
        assert_eq!((ids(&asked), asked.more), (ids(&before), before.more), "{scope:?}");
        assert_eq!(asked.hits.iter().map(|hit| (hit.place, hit.nth, hit.who)).collect::<Vec<_>>(), before.hits.iter().map(|hit| (hit.place, hit.nth, hit.who)).collect::<Vec<_>>());
    }
}

#[test]
fn an_agent_narrows_to_its_threads_and_the_chips_still_offer_the_others() {
    let index = index();
    let words = Words::parse("cache").unwrap();
    let narrowing = Narrowing { agent: Some(Product::Claude), ..Narrowing::default() };
    let found = index.search_asked(&ask(&words, &narrowing, None));
    assert_eq!(ids(&found), ["claude-app", "claude-api"]);
    // Counted without the agent that was chosen: the person can change it for another one.
    let agents: Vec<(&str, usize)> = found.facets.agents.iter().map(|(product, count)| (product.key(), *count)).collect();
    assert_eq!(agents.iter().map(|(_, count)| count).sum::<usize>(), 4);
    assert_eq!(agents[0], (Product::Claude.key(), 2), "the most Threads first");
    assert!(agents.contains(&(Product::Codex.key(), 1)) && agents.contains(&(Product::Omp.key(), 1)), "{agents:?}");
}

#[test]
fn a_project_is_every_place_it_holds_and_the_chips_still_offer_the_other_projects() {
    let index = index();
    let words = Words::parse("cache").unwrap();
    let scope = projects();
    // `/work/app/src` is a place of the project `/work/app`.
    assert_eq!(scope.project_of("/work/app/src"), PathBuf::from("/work/app"));
    assert_eq!(scope.project_of("/elsewhere"), PathBuf::from("/elsewhere"), "a folder that no project holds is its own project");
    let narrowing = Narrowing { project: Some(PathBuf::from("/work/app")), ..Narrowing::default() };
    let found = index.search_asked(&ask(&words, &narrowing, Some(&scope)));
    assert_eq!(ids(&found), ["claude-app", "codex-app"]);
    assert_eq!(found.facets.projects, vec![(PathBuf::from("/work/api"), 2), (PathBuf::from("/work/app"), 2)], "both are offered, with what each holds, the name first where they tie");
    // The agent chip is counted under the project that was chosen, and the project chip under the agent.
    assert_eq!(found.facets.agents.iter().map(|(_, count)| count).sum::<usize>(), 2);
}

#[test]
fn an_author_narrows_to_the_message_that_that_one_said_and_not_to_the_threads_that_say_it_best() {
    let index = Index::build(vec![
        thread(
            Product::Claude,
            "both",
            "/work/app",
            DAY,
            vec![said(Who::You, Some(DAY), "hello"), said(Who::Agent, Some(DAY), "the cache is warm"), said(Who::You, Some(DAY), "warm the cache again")],
        ),
        thread(Product::Claude, "agent-only", "/work/app", 2 * DAY, vec![said(Who::You, Some(2 * DAY), "hello"), said(Who::Agent, Some(2 * DAY), "I fixed the cache")]),
    ]);
    let words = Words::parse("cache").unwrap();
    let anyone = index.search_asked(&ask(&words, &Narrowing::default(), None));
    assert_eq!(ids(&anyone), ["both", "agent-only"]);
    assert_eq!((anyone.hits[0].who, anyone.hits[0].place), (Who::Agent, 1), "without a narrowing the first message that says the words best is shown");
    let you = Narrowing { author: Some(Who::You), ..Narrowing::default() };
    let found = index.search_asked(&ask(&words, &you, None));
    assert_eq!(ids(&found), ["both"], "a Thread whose person never said it is no hit of the person's words");
    assert_eq!((found.hits[0].who, found.hits[0].place, found.hits[0].nth), (Who::You, 2, 1), "the person's message, with the agent's that says it too before it");
    let agent = Narrowing { author: Some(Who::Agent), ..Narrowing::default() };
    let found = index.search_asked(&ask(&words, &agent, None));
    assert_eq!(ids(&found), ["both", "agent-only"]);
    assert!(found.hits.iter().all(|hit| hit.who == Who::Agent));
}

#[test]
fn a_period_is_asked_of_the_time_of_the_message_and_not_of_the_thread() {
    // The Thread was written to a day ago; its first message was said a month ago and its last one a day ago.
    let index = Index::build(vec![thread(
        Product::Claude,
        "long",
        "/work/app",
        DAY,
        vec![said(Who::You, Some(30 * DAY), "warm the cache"), said(Who::Agent, Some(DAY), "the cache is warm")],
    )]);
    let words = Words::parse("cache").unwrap();
    let scope = scope();
    let week = Narrowing { period: Period::Week, ..Narrowing::default() };
    let found = index.search_asked(&ask(&words, &week, Some(&scope)));
    assert_eq!((ids(&found), found.hits[0].place, found.hits[0].said_at), (vec!["long"], 1, Some(NOW - DAY)));
    // Said by the person, and that was a month ago: not inside a week, though the Thread was written to inside it.
    let you = Narrowing { period: Period::Week, author: Some(Who::You), ..Narrowing::default() };
    assert!(index.search_asked(&ask(&words, &you, Some(&scope))).hits.is_empty());
    let year = Narrowing { period: Period::Year, author: Some(Who::You), ..Narrowing::default() };
    assert_eq!(ids(&index.search_asked(&ask(&words, &year, Some(&scope)))), ["long"]);
}

#[test]
fn a_message_with_no_time_is_judged_by_its_thread_and_says_that_its_time_is_not_known() {
    let index = Index::build(vec![
        thread(Product::Claude, "recent", "/work/app", DAY / 2, vec![said(Who::You, None, "warm the cache")]),
        thread(Product::Claude, "old", "/work/app", 40 * DAY, vec![said(Who::You, None, "warm the cache")]),
    ]);
    let words = Words::parse("cache").unwrap();
    let scope = scope();
    let found = index.search_asked(&ask(&words, &Narrowing { period: Period::Month, ..Narrowing::default() }, Some(&scope)));
    assert_eq!(ids(&found), ["recent"], "a Thread written to before the period began has no message inside it");
    assert_eq!(found.hits[0].said_at, None, "and the time of the Thread is not given to the message");
    let all = index.search_asked(&ask(&words, &Narrowing::default(), Some(&scope)));
    assert!(all.hits.iter().all(|hit| hit.said_at.is_none()));
}

#[test]
fn the_archive_is_included_hidden_or_all_there_is() {
    let index = index();
    let words = Words::parse("cache").unwrap();
    let put_away: Arc<dyn Fn(Product, &str, u64) -> bool + Send + Sync> = Arc::new(|_, id, _| id == "claude-api");
    let scope = Scope { archived: Some(put_away), ..scope() };
    let by = |archive| {
        let narrowing = Narrowing { archive, ..Narrowing::default() };
        let found = index.search_asked(&ask(&words, &narrowing, Some(&scope)));
        ids(&found).into_iter().map(str::to_string).collect::<Vec<_>>()
    };
    assert_eq!(by(Archive::Included), ["claude-app", "codex-app", "claude-api", "omp-api"], "what the search always did");
    assert_eq!(by(Archive::Hidden), ["claude-app", "codex-app", "omp-api"]);
    assert_eq!(by(Archive::Only), ["claude-api"]);
    // With nothing that says which are put away, none is: `Only` has nothing to show and `Hidden` hides nothing.
    let narrowing = Narrowing { archive: Archive::Only, ..Narrowing::default() };
    assert!(index.search_asked(&ask(&words, &narrowing, None)).hits.is_empty());
}

#[test]
fn every_narrowing_is_asked_at_once_and_taking_them_off_gives_everything_back() {
    let index = index();
    let words = Words::parse("cache").unwrap();
    let scope = projects();
    let narrowing = Narrowing { project: Some(PathBuf::from("/work/app")), agent: Some(Product::Codex), author: Some(Who::Agent), period: Period::Week, archive: Archive::Hidden };
    assert!(!narrowing.is_open());
    let found = index.search_asked(&ask(&words, &narrowing, Some(&scope)));
    assert_eq!(ids(&found), ["codex-app"]);
    assert_eq!((found.hits[0].who, found.hits[0].place), (Who::Agent, 0));
    let wrong_agent = Narrowing { agent: Some(Product::Omp), ..narrowing.clone() };
    assert!(index.search_asked(&ask(&words, &wrong_agent, Some(&scope))).hits.is_empty(), "one that does not agree leaves nothing");
    assert_eq!(index.search_asked(&ask(&words, &Narrowing::default(), Some(&scope))).hits.len(), 4);
    assert_eq!(Period::Any.step(true), Period::Day);
    assert_eq!(Period::Any.step(false), Period::Year);
    assert_eq!(Archive::Only.step(true), Archive::Included);
}

#[test]
fn a_thread_kept_by_another_account_is_no_hit_in_this_window() {
    let index = index();
    let words = Words::parse("cache").unwrap();
    let exe = std::env::current_exe().unwrap();
    let home = exe.parent().unwrap().to_path_buf();
    let elsewhere = PathBuf::from("/another/account");
    let mine = Scope { accounts: vec![(Product::Claude, home.clone()), (Product::Codex, home.clone()), (Product::Omp, elsewhere.clone())], ..scope() };
    let found = index.search_asked(&ask(&words, &Narrowing::default(), Some(&mine)));
    assert_eq!(ids(&found), ["claude-app", "codex-app", "claude-api"], "the Thread of an agent whose account keeps its files elsewhere is of another account");
    // No account named: none is left out (a server that has no window).
    assert_eq!(index.search_asked(&ask(&words, &Narrowing::default(), Some(&scope()))).hits.len(), 4);
    // What the chips offer is of what may be looked through, and no more.
    assert_eq!(found.facets.agents.len(), 2);
}

#[test]
fn where_the_lists_are_fenced_only_the_threads_of_a_project_or_begun_here_are_looked_through() {
    let index = index();
    let words = Words::parse("cache").unwrap();
    let mut fenced = Scope { fenced: true, ..projects() };
    fenced.projects.truncate(1);
    let found = index.search_asked(&ask(&words, &Narrowing::default(), Some(&fenced)));
    assert_eq!(ids(&found), ["claude-app", "codex-app"], "the project that was taken out of the lists leaves its Threads out of the search");
    fenced.begun.insert((Product::Omp.key().to_string(), "omp-api".to_string()));
    let found = index.search_asked(&ask(&words, &Narrowing::default(), Some(&fenced)));
    assert_eq!(ids(&found), ["claude-app", "codex-app", "omp-api"], "and one that Cursio began here is in");
    assert!(fenced.lets(&found.hits[0]) && fenced.lets(&found.hits[2]), "a hit that was found is asked again of the scope");
    fenced.begun.clear();
    assert!(fenced.lets(&found.hits[0]) && !fenced.lets(&found.hits[2]), "and is none once the Thread is no longer one that this window shows");
}

#[test]
fn a_hit_whose_account_was_judged_just_now_is_asked_of_the_projects_and_not_of_the_account_of_the_last_read() {
    let index = index();
    let words = Words::parse("cache").unwrap();
    let mut fenced = Scope { fenced: true, ..projects() };
    fenced.projects.truncate(1);
    let found = index.search_asked(&ask(&words, &Narrowing::default(), Some(&fenced)));
    assert_eq!(ids(&found), ["claude-app", "codex-app"]);
    let (claude, codex) = (&found.hits[0], &found.hits[1]);
    // The scope was made while another account was in use: no agent keeps its Threads where these were found.
    let elsewhere = PathBuf::from("/another/account");
    let moved = Scope { accounts: vec![(Product::Claude, elsewhere.clone()), (Product::Codex, elsewhere)], ..fenced.clone() };
    assert!(!moved.lets(claude) && !moved.lets(codex), "as the scope was read, these are of an account that is not in use");
    assert!(moved.lets_apart_from_the_account(claude) && moved.lets_apart_from_the_account(codex), "a door that judged the account just now leaves it out of the question");
    // What is left to ask is the projects: a Thread of one that was taken out of the lists is still turned away, and one that Cursio began here is still let in.
    let mut put_away = moved.clone();
    put_away.projects.clear();
    assert!(!put_away.lets_apart_from_the_account(claude) && !put_away.lets_apart_from_the_account(codex));
    put_away.begun.insert((Product::Claude.key().to_string(), claude.id.clone()));
    assert!(put_away.lets_apart_from_the_account(claude) && !put_away.lets_apart_from_the_account(codex));
    // Where the account is the one of the scope, the two ways of asking say the same.
    let mine = Scope { accounts: vec![(Product::Claude, claude.file.parent().unwrap().to_path_buf())], ..fenced.clone() };
    assert!(mine.lets(claude) && mine.lets_apart_from_the_account(claude));
}

#[test]
fn a_narrowing_by_message_looks_at_messages_only_of_the_threads_that_say_the_words() {
    // Two thousand Threads that say nothing of the word and one that does: the author and the period are asked of the messages of the one.
    let mut records: Vec<Arc<Record>> = (0..2_000).map(|at| thread(Product::Claude, &format!("t{at}"), "/work/app", DAY + at, vec![said(Who::You, Some(DAY), "nothing to see")])).collect();
    records.push(thread(Product::Claude, "the-one", "/work/app", DAY, vec![said(Who::You, Some(DAY), "warm the cache"), said(Who::Agent, Some(DAY), "ok")]));
    let index = Index::build(records);
    let words = Words::parse("cache").unwrap();
    let narrowing = Narrowing { author: Some(Who::You), period: Period::Week, ..Narrowing::default() };
    let mut looked = 0;
    let found = index.search_asked_counted(&ask(&words, &narrowing, Some(&scope())), &mut looked);
    assert_eq!(ids(&found), ["the-one"]);
    assert!(looked <= 2, "{looked} messages looked at");
}
