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

// ---- the place of a file in the store, part by part -----------------------------------------------------------------------------

/// How the rows stand in a store that is named (`stands` has the one of a person's home).
fn stands_in_store(store: &Path, snoozes: &Snoozes, rows: Vec<sessions::Past>) -> Vec<Sleep> {
    let rows: Vec<Seen> = rows.into_iter().map(Seen::File).collect();
    let items: Vec<Item> = rows.iter().map(Item::of).collect();
    stands_of(snoozes, None, store, &rows, &items, T0)
}

/// The account that `account_in` tells for the file of a row: what the window asks when a snooze is made (`snooze_session`).
fn account_of_row(store: &Path, row: &sessions::Past) -> Option<String> {
    row.file.as_deref().and_then(|file| account_in(store, file))
}

/// How the rows stand when only the row `made` has been snoozed, under the account that its file has.
fn stands_after_snoozing(store: &Path, rows: &[sessions::Past], made: usize) -> Vec<bool> {
    let item = Item::of(&Seen::File(rows[made].clone()));
    let account = account_of_row(store, &rows[made]);
    let mut snoozes = Snoozes::default();
    snoozes.snooze(&Whose { computer: None, account: account.as_deref(), project: &item.cwd, session: &item.key }, Some(T0 + HOUR), T0).unwrap();
    stands_in_store(store, &snoozes, rows.to_vec()).iter().map(is_asleep).collect()
}

/// Each row is asleep when it is the one that was snoozed, and none of the others is.
fn assert_each_keeps_its_own(store: &Path, rows: &[sessions::Past]) {
    for made in 0..rows.len() {
        let want: Vec<bool> = (0..rows.len()).map(|at| at == made).collect();
        assert_eq!(stands_after_snoozing(store, rows, made), want, "only row {made} is asleep when it is the one that was snoozed");
    }
}

/// Those of `files` for which `account_in` does not tell `want` (an account, or none): a failed test shows which of the spellings it is about.
fn told_other_than<'a>(store: &Path, files: &[&'a str], want: Option<&str>) -> Vec<&'a str> {
    files.iter().copied().filter(|file| account_in(store, Path::new(file)).as_deref() != want).collect()
}

#[test]
fn the_two_accounts_and_the_agents_own_folder_keep_a_snooze_each() {
    let store = Path::new("/home/me/.config/cursio/accounts");
    let rows = [
        past("s1", "Fix the tests", "/work/api", Some("/home/me/.config/cursio/accounts/claude/A/projects/api/s1.jsonl")),
        past("s1", "Fix the tests", "/work/api", Some("/home/me/.config/cursio/accounts/claude/B/projects/api/s1.jsonl")),
        past("s1", "Fix the tests", "/work/api", Some("/home/me/.claude/projects/api/s1.jsonl")),
    ];
    assert_eq!(rows.iter().map(|row| account_of_row(store, row)).collect::<Vec<_>>(), [Some("A".to_string()), Some("B".to_string()), None]);
    assert_each_keeps_its_own(store, &rows);
}

#[test]
fn the_name_of_an_account_is_the_files_own_and_names_that_differ_in_their_letters_are_two_accounts() {
    let store = Path::new("/home/me/.config/cursio/accounts");
    let rows = [
        past("s1", "Fix the tests", "/work/api", Some("/home/me/.config/cursio/accounts/claude/Work/projects/api/s1.jsonl")),
        past("s1", "Fix the tests", "/work/api", Some("/home/me/.config/cursio/accounts/claude/work/projects/api/s1.jsonl")),
    ];
    assert_eq!(rows.iter().map(|row| account_of_row(store, row)).collect::<Vec<_>>(), [Some("Work".to_string()), Some("work".to_string())], "a name is not lowered");
    assert_each_keeps_its_own(store, &rows);
}

#[test]
fn a_file_is_in_the_store_by_whole_parts_and_a_place_that_is_not_told_to_be_the_stores_has_no_account() {
    let store = Path::new("/home/me/.config/cursio/accounts");
    let files = [
        "/home/me/.config/cursio/accounts-old/claude/work/projects/api/s1.jsonl",
        "/home/me/.config/cursio/accounts2/claude/work/projects/api/s1.jsonl",
        "/home/me/.config/cursio/account/claude/work/projects/api/s1.jsonl",
        "/home/me/.config/cursio/claude/work/projects/api/s1.jsonl",
        "/home/me/.config/claude/work/projects/api/s1.jsonl",
    ];
    assert_eq!(told_other_than(store, &files, None), Vec::<&str>::new(), "these are given an account");
}

#[test]
fn a_letter_that_is_not_ascii_is_told_apart_by_its_case_wherever_the_store_is() {
    // The system's own table for the letters beyond ASCII is not guessed at: a name that is not told to be the same is not.
    let cafe = Path::new("/home/me/caf\u{e9}/accounts");
    assert_eq!(account_in(cafe, Path::new("/home/me/caf\u{e9}/accounts/claude/work/projects/api/s1.jsonl")).as_deref(), Some("work"));
    assert_eq!(account_in(cafe, Path::new("/home/me/CAF\u{c9}/accounts/claude/work/projects/api/s1.jsonl")), None);
}

#[test]
fn a_place_that_steps_back_has_no_account_for_where_it_ends_is_not_what_it_says() {
    let store = Path::new("/home/me/.config/cursio/accounts");
    let files = [
        "/home/me/.config/cursio/accounts/claude/A/../B/projects/api/s1.jsonl",
        "/home/me/.config/cursio/accounts/claude/../claude/A/projects/api/s1.jsonl",
        "/home/me/.config/cursio/accounts/../accounts/claude/A/projects/api/s1.jsonl",
        "/home/me/.config/cursio/accounts/claude/A/projects/api/../s1.jsonl",
    ];
    assert_eq!(told_other_than(store, &files, None), Vec::<&str>::new(), "these are given an account");
}

#[test]
fn separators_that_make_no_name_change_nothing_and_the_root_of_a_disk_is_a_store() {
    let store = Path::new("/home/me/.config/cursio/accounts/");
    let files = [
        "/home/me/.config/cursio/accounts/claude/work/projects/api/s1.jsonl",
        "/home/me/.config/cursio/accounts//claude//work/projects//api/s1.jsonl",
        "/home/me/.config/cursio//accounts/claude/work/projects/api/s1.jsonl",
        "/home/me/.config/cursio/./accounts/claude/./work/projects/api/s1.jsonl",
    ];
    assert_eq!(told_other_than(store, &files, Some("work")), Vec::<&str>::new(), "these are not given the account `work`");
    // A store that is the root of the disk is its root part and nothing else, and the root part of a file is matched with it.
    assert_eq!(account_in(Path::new("/"), Path::new("/claude/work/projects/api/s1.jsonl")).as_deref(), Some("work"));
    assert_eq!(account_in(Path::new("/"), Path::new("/claude/work")), None, "a place that is no file of an account");
}

#[cfg(windows)]
#[test]
fn one_folder_of_the_store_spelled_in_other_letters_or_with_the_verbatim_prefix_has_the_account_of_its_name() {
    let store = Path::new(r"C:\Users\me\AppData\Roaming\Cursio\accounts");
    let files = [
        r"C:\Users\me\AppData\Roaming\Cursio\accounts\claude\work\projects\api\s1.jsonl",
        r"c:\Users\me\AppData\Roaming\Cursio\accounts\claude\work\projects\api\s1.jsonl",
        r"C:/Users/me/AppData/Roaming/Cursio/accounts/claude/work/projects/api/s1.jsonl",
        r"\\?\C:\Users\me\AppData\Roaming\Cursio\accounts\claude\work\projects\api\s1.jsonl",
        r"\\?\c:\Users\me\AppData\Roaming\Cursio\accounts\claude\work\projects\api\s1.jsonl",
        r"C:\USERS\me\appdata\ROAMING\cursio\ACCOUNTS\claude\work\projects\api\s1.jsonl",
        r"\\?\C:\USERS\ME\AppData\Roaming\CURSIO\Accounts\CLAUDE\work\projects\api\s1.jsonl",
    ];
    assert_eq!(told_other_than(store, &files, Some("work")), Vec::<&str>::new(), "these are not given the account `work`");
}

#[cfg(windows)]
#[test]
fn the_store_itself_may_be_spelled_with_the_verbatim_prefix_and_a_share_is_one_with_or_without_it() {
    let verbatim = Path::new(r"\\?\C:\Users\me\AppData\Roaming\Cursio\accounts");
    assert_eq!(account_in(verbatim, Path::new(r"C:\Users\me\AppData\Roaming\Cursio\accounts\claude\work\projects\api\s1.jsonl")).as_deref(), Some("work"));
    let share = Path::new(r"\\srv\share\Cursio\accounts");
    assert_eq!(account_in(share, Path::new(r"\\?\UNC\SRV\Share\cursio\ACCOUNTS\claude\work\projects\api\s1.jsonl")).as_deref(), Some("work"));
    assert_eq!(account_in(share, Path::new(r"\\srv\other\Cursio\accounts\claude\work\projects\api\s1.jsonl")), None);
}

#[cfg(windows)]
#[test]
fn a_store_that_is_a_share_by_itself_holds_the_files_of_the_share_in_every_spelling_of_the_share() {
    // The root of a share is `\\srv\share` and `\\srv\share\`; in the long spelling the root part is there only where a `\` follows the name of the share, and the files of the share have it.
    let stores = [r"\\srv\share", r"\\srv\share\", r"\\SRV\Share", "//srv/share", r"\\?\UNC\srv\share", r"\\?\UNC\SRV\Share", r"\\?\UNC\srv\share\"];
    let files = [
        r"\\srv\share\claude\work\projects\api\s1.jsonl",
        r"\\?\UNC\srv\share\claude\work\projects\api\s1.jsonl",
        r"\\?\UNC\SRV\SHARE\claude\work\projects\api\s1.jsonl",
        "//srv/share/claude/work/projects/api/s1.jsonl",
    ];
    let others = [
        r"\\srv\share2\claude\work\projects\api\s1.jsonl",
        r"\\srv2\share\claude\work\projects\api\s1.jsonl",
        r"\\?\UNC\srv\sharex\claude\work\projects\api\s1.jsonl",
        r"\\srv\share\claude\work",
        r"\\srv\share",
    ];
    for store in stores {
        assert_eq!(told_other_than(Path::new(store), &files, Some("work")), Vec::<&str>::new(), "these are not given the account `work` by the store {store}");
        assert_eq!(told_other_than(Path::new(store), &others, None), Vec::<&str>::new(), "these are given an account by the store {store}");
    }
}

#[cfg(windows)]
#[test]
fn the_root_part_is_left_over_for_a_share_by_itself_in_the_long_spelling_and_for_no_other_store() {
    // A drive in the long spelling by itself is the device of the volume, and one with no `\` is the folder that a program stands in on that drive: neither is the root of a disk, and a file of the drive is not in them.
    for store in [r"\\?\C:", "C:"] {
        assert_eq!(told_other_than(Path::new(store), &[r"C:\claude\work\projects\api\s1.jsonl"], None), Vec::<&str>::new(), "this is given an account by the store {store}");
    }
    // The root of a drive has its root part in the store, and the file's is matched with it in both spellings.
    let drive_root = [r"D:\claude\work\projects\api\s1.jsonl", r"\\?\d:\claude\work\projects\api\s1.jsonl"];
    assert_eq!(told_other_than(Path::new(r"D:\"), &drive_root, Some("work")), Vec::<&str>::new(), "these are not given the account `work` by the root of a drive");
    // What follows the root part that is left over is read as it always was: a doubled `\` makes no name, and a step back leads somewhere that the text does not say.
    let share = Path::new(r"\\?\UNC\srv\share");
    assert_eq!(told_other_than(share, &[r"\\?\UNC\srv\share\\claude\\work\projects\api\s1.jsonl"], Some("work")), Vec::<&str>::new(), "this is not given the account `work`");
    let steps = [r"\\?\UNC\srv\share\..\claude\work\projects\api\s1.jsonl", r"\\srv\share\claude\work\.."];
    assert_eq!(told_other_than(share, &steps, None), Vec::<&str>::new(), "these are given an account");
}

#[cfg(windows)]
#[test]
fn the_two_accounts_and_the_agents_own_folder_keep_a_snooze_each_when_the_store_is_a_share_by_itself() {
    // `CURSIO_ACCOUNTS_DIR` may name the root of a share in the long spelling. With no account for the files of the share the two accounts and the agent's own folder were one identity.
    let store = Path::new(r"\\?\UNC\srv\share");
    let rows = [
        past("s1", "Fix the tests", r"D:\work\api", Some(r"\\?\UNC\srv\share\claude\A\projects\D--work-api\s1.jsonl")),
        past("s1", "Fix the tests", r"D:\work\api", Some(r"\\srv\SHARE\claude\B\projects\D--work-api\s1.jsonl")),
        past("s1", "Fix the tests", r"D:\work\api", Some(r"C:\Users\me\.claude\projects\D--work-api\s1.jsonl")),
    ];
    assert_eq!(rows.iter().map(|row| account_of_row(store, row)).collect::<Vec<_>>(), [Some("A".to_string()), Some("B".to_string()), None]);
    assert_each_keeps_its_own(store, &rows);
}

#[cfg(windows)]
#[test]
fn the_letters_of_a_name_that_are_ascii_are_folded_on_windows_and_the_others_are_not() {
    let cafe = Path::new("C:\\Caf\u{e9}\\accounts");
    assert_eq!(account_in(cafe, Path::new("c:\\CAF\u{e9}\\ACCOUNTS\\claude\\work\\projects\\api\\s1.jsonl")).as_deref(), Some("work"));
    assert_eq!(account_in(cafe, Path::new("C:\\CAF\u{c9}\\accounts\\claude\\work\\projects\\api\\s1.jsonl")), None);
}

#[cfg(windows)]
#[test]
fn a_place_that_is_not_the_store_has_no_account_in_any_spelling() {
    let store = Path::new(r"C:\Users\me\AppData\Roaming\Cursio\accounts");
    let files = [
        r"C:\Users\me\AppData\Roaming\Cursio\accounts-old\claude\work\projects\api\s1.jsonl",
        r"\\?\C:\Users\me\AppData\Roaming\Cursio\accounts2\claude\work\projects\api\s1.jsonl",
        r"D:\Users\me\AppData\Roaming\Cursio\accounts\claude\work\projects\api\s1.jsonl",
        r"\\?\D:\Users\me\AppData\Roaming\Cursio\accounts\claude\work\projects\api\s1.jsonl",
        r"\\?\UNC\srv\share\Users\me\AppData\Roaming\Cursio\accounts\claude\work\projects\api\s1.jsonl",
        r"\\.\C:\Users\me\AppData\Roaming\Cursio\accounts\claude\work\projects\api\s1.jsonl",
        r"\\?\Volume{00000000-0000-0000-0000-000000000000}\Users\me\AppData\Roaming\Cursio\accounts\claude\work\projects\api\s1.jsonl",
        r"C:\Users\me\.claude\projects\api\s1.jsonl",
        r"\\?\C:\Users\me\AppData\Roaming\Cursio\accounts\claude\work",
        r"\\?\C:\Users\me\AppData\Roaming\Cursio\accounts",
        r"\\?\C:\Users\me\AppData\Roaming\Cursio\accounts\claude\A\..\B\projects\api\s1.jsonl",
    ];
    assert_eq!(told_other_than(store, &files, None), Vec::<&str>::new(), "these are given an account");
}

#[cfg(windows)]
#[test]
fn the_two_accounts_and_the_agents_own_folder_keep_a_snooze_each_whatever_the_spelling_of_the_folder_a_variable_names() {
    // `CLAUDE_CONFIG_DIR` and the variables of the other agents are the person's own text for a folder, and the files of the folder are listed under that text.
    let store = Path::new(r"C:\Users\me\AppData\Roaming\Cursio\accounts");
    let rows = [
        past("s1", "Fix the tests", r"D:\work\api", Some(r"\\?\C:\Users\me\AppData\Roaming\Cursio\accounts\claude\A\projects\D--work-api\s1.jsonl")),
        past("s1", "Fix the tests", r"D:\work\api", Some(r"C:\USERS\ME\APPDATA\ROAMING\CURSIO\ACCOUNTS\claude\B\projects\D--work-api\s1.jsonl")),
        past("s1", "Fix the tests", r"D:\work\api", Some(r"C:\Users\me\.claude\projects\D--work-api\s1.jsonl")),
    ];
    assert_eq!(rows.iter().map(|row| account_of_row(store, row)).collect::<Vec<_>>(), [Some("A".to_string()), Some("B".to_string()), None]);
    assert_each_keeps_its_own(store, &rows);
}
