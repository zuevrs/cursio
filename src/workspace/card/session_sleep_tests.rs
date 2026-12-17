//! What snoozing a session does to the list, as pure rules: which rows `arrange_with_sleep` lists, and whose a snooze is (`stands_of`, `account_in`). That the window does what they say,
//! at the time they say, is `session_sleep_window_tests`.

use super::super::session_marks::{Edit, Marks};
use super::super::session_sleep::{account_in, stands_of};
use super::super::session_stands::Posture;
use super::*;
use crate::session_notes::Notes;
use crate::session_snooze::{Snoozes, Stand as Sleep, Whose, Why, Woke};
use std::time::UNIX_EPOCH;

/// A moment of the test, in milliseconds since 1970: nothing here reads the clock.
const T0: i64 = 1_800_000_000_000;
const HOUR: i64 = 3_600_000;
const MADE_AT: u64 = 1_000_000_000;

fn item(id: &str, title: &str, cwd: &str, secs: u64) -> Item {
    Item {
        key: format!("claude:{id}"),
        agent: "Claude Code".to_string(),
        title: title.to_string(),
        cwd: PathBuf::from(cwd),
        at: Some(UNIX_EPOCH + Duration::from_secs(secs)),
        untitled: false,
        pr: None,
    }
}

fn asleep() -> Sleep {
    Sleep::Asleep { until: Some(T0 + HOUR) }
}

fn back() -> Sleep {
    Sleep::Woke(Woke { at: T0, why: Why::Time })
}

/// The titles of the rows that are listed, pinned first, in the order they are drawn.
fn listed(items: &[Item], arranged: &Arranged) -> Vec<String> {
    arranged.pinned.iter().chain(&arranged.rest).map(|&at| items[at].title.clone()).collect()
}

fn arrange_sleeping(items: &[Item], marks: &Marks, filter: &Filter, sleeping: &[Sleep]) -> Arranged {
    arrange_with_sleep(items, marks, &Notes::default(), None, filter, None, sleeping)
}

fn chosen(posture: &[Posture]) -> Filter {
    Filter { states: posture.iter().copied().collect(), ..Filter::default() }
}

fn three() -> Vec<Item> {
    vec![item("a", "newest", "/work/api", 300), item("b", "middle", "/work/api", 200), item("c", "oldest", "/work/web", 100)]
}

#[test]
fn a_snoozed_session_is_no_row_of_the_list_until_the_funnel_asks_for_the_snoozed_ones() {
    let items = three();
    let sleeping = [Sleep::Awake, asleep(), Sleep::Awake];
    let plain = arrange_sleeping(&items, &Marks::default(), &Filter::default(), &sleeping);
    assert_eq!(listed(&items, &plain), ["newest", "oldest"], "the row that sleeps is not there");
    assert_eq!(plain.snoozed, 1, "and the funnel's line counts it");
    // The line is chosen: only the snoozed ones, in the place their time gives them.
    let only = arrange_sleeping(&items, &Marks::default(), &chosen(&[Posture::Snoozed]), &sleeping);
    assert_eq!(listed(&items, &only), ["middle"]);
    // Chosen with the rest: all of them.
    let both = arrange_sleeping(&items, &Marks::default(), &chosen(&[Posture::Snoozed, Posture::Rest]), &sleeping);
    assert_eq!(listed(&items, &both), ["newest", "middle", "oldest"]);
    // Another way chosen leaves the snoozed ones where they were.
    let other = arrange_sleeping(&items, &Marks::default(), &chosen(&[Posture::Rest]), &sleeping);
    assert_eq!(listed(&items, &other), ["newest", "oldest"]);
}

#[test]
fn no_snooze_is_the_list_that_it_always_was() {
    let items = three();
    let marks = {
        let mut marks = Marks::default();
        marks.apply(&items[1].key, &Edit::Pin(true), MADE_AT);
        marks
    };
    let with = arrange_sleeping(&items, &marks, &Filter::default(), &[]);
    let without = arrange(&items, &marks, &Filter::default(), None);
    assert_eq!(with, without);
    assert_eq!(with.snoozed, 0);
    // A list that says every row is awake is the same list.
    let awake = arrange_sleeping(&items, &marks, &Filter::default(), &[Sleep::Awake, Sleep::Awake, Sleep::Awake]);
    assert_eq!(awake, without);
}

#[test]
fn a_row_that_came_back_is_a_row_like_the_others_and_is_not_counted_as_snoozed() {
    let items = three();
    let sleeping = [Sleep::Awake, back(), Sleep::Awake];
    let arranged = arrange_sleeping(&items, &Marks::default(), &Filter::default(), &sleeping);
    assert_eq!(listed(&items, &arranged), ["newest", "middle", "oldest"]);
    assert_eq!(arranged.snoozed, 0);
    // Nor is it among the snoozed ones when that line is chosen.
    let only = arrange_sleeping(&items, &Marks::default(), &chosen(&[Posture::Snoozed]), &sleeping);
    assert!(listed(&items, &only).is_empty());
}

#[test]
fn a_pin_does_not_keep_a_session_in_the_list_that_was_put_out_of_it_on_purpose() {
    let items = three();
    let mut marks = Marks::default();
    marks.apply(&items[1].key, &Edit::Pin(true), MADE_AT);
    let sleeping = [Sleep::Awake, asleep(), Sleep::Awake];
    let plain = arrange_sleeping(&items, &marks, &Filter::default(), &sleeping);
    assert_eq!(listed(&items, &plain), ["newest", "oldest"], "pinned, and still out of the list while it sleeps");
    let only = arrange_sleeping(&items, &marks, &chosen(&[Posture::Snoozed]), &sleeping);
    assert_eq!(listed(&items, &only), ["middle"]);
    assert_eq!(only.pinned.len(), 1, "it keeps its pin: the snooze is no mark of the session");
    // Awake again, it is the first row, as its pin says.
    let awake = arrange_sleeping(&items, &marks, &Filter::default(), &[]);
    assert_eq!(listed(&items, &awake), ["middle", "newest", "oldest"]);
}

#[test]
fn an_archived_session_is_in_the_fold_whatever_its_snooze_says() {
    let items = three();
    let mut marks = Marks::default();
    marks.apply(&items[1].key, &Edit::Archive(true), MADE_AT);
    let sleeping = [Sleep::Awake, asleep(), Sleep::Awake];
    let arranged = arrange_sleeping(&items, &marks, &Filter::default(), &sleeping);
    assert_eq!(listed(&items, &arranged), ["newest", "oldest"]);
    assert_eq!(arranged.archived, 1, "it is counted by the fold");
    assert_eq!(arranged.snoozed, 0, "and not by the snoozed ones");
}

#[test]
fn a_snoozed_session_with_no_title_is_found_among_the_snoozed_and_not_behind_the_fold_of_the_ones_with_none() {
    let mut items = three();
    items[1].untitled = true;
    let sleeping = [Sleep::Awake, asleep(), Sleep::Awake];
    let plain = arrange_sleeping(&items, &Marks::default(), &Filter::default(), &sleeping);
    assert_eq!(plain.untitled, 0, "it is not one of the rows behind `No title`");
    let only = arrange_sleeping(&items, &Marks::default(), &chosen(&[Posture::Snoozed]), &sleeping);
    assert_eq!(listed(&items, &only), ["middle"]);
}

#[test]
fn the_words_typed_look_through_the_snoozed_ones_and_the_count_is_of_what_they_find() {
    let items = three();
    let sleeping = [asleep(), asleep(), Sleep::Awake];
    let words = Filter { text: "newest".to_string(), ..Filter::default() };
    let found = arrange_sleeping(&items, &Marks::default(), &words, &sleeping);
    assert!(listed(&items, &found).is_empty(), "it sleeps, so it is not in the list");
    assert_eq!(found.snoozed, 1, "and the words found one of the two that sleep");
    let both = Filter { text: "newest".to_string(), states: [Posture::Snoozed].into(), ..Filter::default() };
    assert_eq!(listed(&items, &arrange_sleeping(&items, &Marks::default(), &both, &sleeping)), ["newest"]);
    // An agent that is chosen narrows the snoozed ones too.
    let other = Filter { agents: ["codex".to_string()].into(), states: [Posture::Snoozed].into(), ..Filter::default() };
    let none = arrange_sleeping(&items, &Marks::default(), &other, &sleeping);
    assert!(listed(&items, &none).is_empty());
    assert_eq!(none.snoozed, 0);
}

// ---- whose a snooze is -------------------------------------------------------------------------------------------------------

fn past(id: &str, title: &str, cwd: &str, file: Option<&str>) -> sessions::Past {
    sessions::Past {
        product: sessions::Product::Claude,
        id: id.to_string(),
        title: title.to_string(),
        cwd: PathBuf::from(cwd),
        at: UNIX_EPOCH + Duration::from_secs(100),
        file: file.map(PathBuf::from),
        archived: false,
        named: false,
    }
}

fn stands(snoozes: &Snoozes, machine: Option<&str>, rows: Vec<sessions::Past>) -> Vec<Sleep> {
    let rows: Vec<Seen> = rows.into_iter().map(Seen::File).collect();
    let items: Vec<Item> = rows.iter().map(Item::of).collect();
    stands_of(snoozes, machine, Path::new("/home/me/.config/cursio/accounts"), &rows, &items, T0)
}

fn is_asleep(stand: &Sleep) -> bool {
    matches!(stand, Sleep::Asleep { .. })
}

#[test]
fn two_threads_with_one_title_in_two_projects_are_snoozed_one_at_a_time() {
    let (api, web) = (past("s1", "Fix the tests", "/work/api", None), past("s2", "Fix the tests", "/work/web", None));
    let (api_item, _web_item) = (Item::of(&Seen::File(api.clone())), Item::of(&Seen::File(web.clone())));
    let mut snoozes = Snoozes::default();
    snoozes.snooze(&Whose { computer: None, account: None, project: &api_item.cwd, session: &api_item.key }, Some(T0 + HOUR), T0).unwrap();
    let said = stands(&snoozes, None, vec![api, web]);
    assert!(is_asleep(&said[0]));
    assert_eq!(said[1], Sleep::Awake, "the same words in the other project are another Thread");
}

#[test]
fn one_session_id_in_two_projects_is_two_snoozes() {
    // The id is the agent's and a copy of a project keeps it: a snooze is of the folder as well.
    let (api, web) = (past("s1", "Fix the tests", "/work/api", None), past("s1", "Fix the tests", "/work/web", None));
    let api_item = Item::of(&Seen::File(api.clone()));
    let mut snoozes = Snoozes::default();
    snoozes.snooze(&Whose { computer: None, account: None, project: &api_item.cwd, session: &api_item.key }, None, T0).unwrap();
    let said = stands(&snoozes, None, vec![api, web]);
    assert!(is_asleep(&said[0]));
    assert_eq!(said[1], Sleep::Awake);
}

#[test]
fn the_same_session_on_two_computers_is_two_snoozes() {
    let here = past("s1", "Fix the tests", "/work/api", None);
    let item = Item::of(&Seen::File(here.clone()));
    let mut snoozes = Snoozes::default();
    snoozes.snooze(&Whose { computer: Some("mini"), account: None, project: &item.cwd, session: &item.key }, Some(T0 + HOUR), T0).unwrap();
    assert!(is_asleep(&stands(&snoozes, Some("mini"), vec![here.clone()])[0]), "on the Computer it was made on");
    assert_eq!(stands(&snoozes, None, vec![here.clone()])[0], Sleep::Awake, "this Mac has none for it");
    assert_eq!(stands(&snoozes, Some("studio"), vec![here])[0], Sleep::Awake, "nor has another Computer");
}

#[test]
fn two_accounts_with_one_name_keep_a_snooze_each() {
    let store = "/home/me/.config/cursio/accounts";
    let work = past("s1", "Fix the tests", "/work/api", Some(&format!("{store}/claude/work/projects/api/s1.jsonl")));
    let home = past("s1", "Fix the tests", "/work/api", Some(&format!("{store}/claude/home/projects/api/s1.jsonl")));
    let item = Item::of(&Seen::File(work.clone()));
    let mut snoozes = Snoozes::default();
    snoozes.snooze(&Whose { computer: None, account: Some("work"), project: &item.cwd, session: &item.key }, Some(T0 + HOUR), T0).unwrap();
    let said = stands(&snoozes, None, vec![work, home]);
    assert!(is_asleep(&said[0]));
    assert_eq!(said[1], Sleep::Awake);
}

#[test]
fn the_account_is_where_the_file_lies_in_the_store_and_the_agents_own_folder_has_none() {
    let store = Path::new("/home/me/.config/cursio/accounts");
    assert_eq!(account_in(store, Path::new("/home/me/.config/cursio/accounts/claude/work/projects/api/s1.jsonl")).as_deref(), Some("work"));
    assert_eq!(account_in(store, Path::new("/home/me/.claude/projects/api/s1.jsonl")), None, "the agent's own folder is no account");
    assert_eq!(account_in(store, Path::new("/home/me/.config/cursio/accounts/claude/work")), None, "a place that is no file of an account");
    assert_eq!(account_in(store, Path::new("/home/me/.config/cursio/accounts")), None);
}

#[test]
fn a_session_an_agent_said_it_has_belongs_to_no_account() {
    let said = crate::asked::Said { agent: "Claude Code".into(), id: "s1".into(), cwd: "/work/api".into(), title: Some("Fix".into()), at: Some(100) };
    let rows = [Seen::Said(said)];
    let items: Vec<Item> = rows.iter().map(Item::of).collect();
    let mut snoozes = Snoozes::default();
    snoozes.snooze(&Whose { computer: None, account: None, project: &items[0].cwd, session: &items[0].key }, Some(T0 + HOUR), T0).unwrap();
    let said = stands_of(&snoozes, None, Path::new("/store"), &rows, &items, T0);
    assert!(is_asleep(&said[0]));
}

#[test]
fn nothing_snoozed_costs_the_list_nothing() {
    let rows = [Seen::File(past("s1", "Fix", "/work/api", None))];
    let items: Vec<Item> = rows.iter().map(Item::of).collect();
    assert!(stands_of(&Snoozes::default(), None, Path::new("/store"), &rows, &items, T0).is_empty());
}
