//! A reading that is dated ahead of the clock, within the ten minutes that the feed allows a clock (`fresh::AHEAD`), is one reading wherever it is said: the bars of the Accounts page and the ring of a Thread
//! (which the card of the plan draws as well, from the same `said`) say the same source, amount, zero and end of it, with an older reading of the same account that is still valid beside it, and the time that
//! orders them keeps a reading of one account out of the place of another's when the account moves. The files, the rollouts, the accounts and the times are made up (the clock is a time that each test says to
//! the function it calls), every test has a store and folders of its own, and nothing is asked of an agent: no account is read and no window is open.

use super::*;
use crate::accounts;

/// 2026-10-12T10:00:00Z: what the clock says when it is right, in the story of these tests (the minutes after it are the times of the reads).
const NOW: i64 = 1_791_799_200;
const MINUTE: i64 = 60;
const HOUR: i64 = 3600;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-ahead-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A store with the accounts `names` of `product`, none of them in use.
fn store_of(name: &str, product: Product, names: &[&str]) -> PathBuf {
    let store = folder(name);
    for account in names {
        accounts::add_in_a_click(&store, product, account, NOW).unwrap();
    }
    store
}

/// What an agent told at `seen_at`: the 5 hours and the week, each as `(used, resets_at)`.
fn told(five: Option<(f32, i64)>, week: Option<(f32, i64)>, seen_at: i64) -> Limits {
    let window = |(used, resets_at): (f32, i64)| Window { used, resets_at };
    Limits { pools: Vec::new(), five_hour: five.map(window), week: week.map(window), month: None, seen_at, plan: None }
}

/// What Claude Code keeps in the folder of an account: `told`, whole, as its status line writes it, in the place of what was there.
fn keep(home: &Path, told: &Limits) {
    fs::write(home.join(CLAUDE_FILE), saved_text(told, None)).unwrap();
}

/// What a Thread of Codex tells in the rollout `name` in the sessions of `home`, as one more line at its end: one window of 300 minutes, `used` of it, resetting at `resets_at`, told at `at`
/// (`YYYY-MM-DDThh:mm:ssZ`). A file that is not there yet is made, and what a file says last is its last line.
fn rollout(home: &Path, name: &str, used: f32, resets_at: i64, at: &str) {
    let day = home.join("sessions/2026/10/12");
    fs::create_dir_all(&day).unwrap();
    let rates = format!(r#"{{"primary":{{"used_percent":{used},"window_minutes":300,"resets_at":{resets_at}}},"secondary":null}}"#);
    let line = format!(r#"{{"timestamp":"{at}","ordinal":7,"type":"event_msg","payload":{{"type":"token_count","info":null,"rate_limits":{rates}}}}}"#);
    let mut file = fs::OpenOptions::new().create(true).append(true).open(day.join(name)).unwrap();
    std::io::Write::write_all(&mut file, (line + "\n").as_bytes()).unwrap();
}

/// The row that the page of the accounts has for `account` of `product`, by the clock `now`.
fn row(store: &Path, product: Product, account: &str, now: i64) -> accounts::standing::Standing {
    accounts::standing::standings_in(store, product, now, 0)
        .into_iter()
        .find(|row| row.info.profile == account)
        .unwrap_or_else(|| panic!("{account} is on the page"))
}

/// What the ring of a Thread that runs on `account` says of Claude Code by the clock `now`: a feed of its own is looked at with that account in use, and holds what is read of it (the file of the shared
/// folder `usage`, where it is that account's, and the folder of the account in the store).
fn ring_of(usage: &Path, store: &Path, account: &str, now: i64) -> Option<Said> {
    let feed = Mutex::new(Feed::empty());
    let logins = Logins::none().with(Product::Claude.name(), account);
    let shown = poll_at(&feed, true, &logins, now, || Shown { claude: read_claude_in(usage, Some(store), now, Some(account)), ..Shown::default() }).expect("it was due");
    shown.claude.and_then(|told| said(&told, now, 0))
}

/// The same for a Thread on Codex, on the account `account`, whose rollouts are in `home`.
fn ring_of_codex(home: &Path, account: &str, now: i64) -> Option<Said> {
    let feed = Mutex::new(Feed::empty());
    let logins = Logins::none().with(Product::Codex.name(), account);
    let shown = poll_at(&feed, true, &logins, now, || Shown { codex: newest_codex(&home.join("sessions"), now), ..Shown::default() }).expect("it was due");
    shown.codex.and_then(|told| said(&told, now, 0))
}

/// How much of each period a card says is used, in the order of the card (the 5 hours, the week, the month): none for a period that it has no bar for.
fn figures(card: Option<&Said>) -> [Option<u32>; 3] {
    let Some(card) = card else { return [None; 3] };
    [&card.five, &card.week, &card.month].map(|part| part.as_ref().map(|part| part.percent))
}

#[test]
fn of_two_readings_of_claude_code_one_account_one_told_ahead_of_the_clock_stands_alike_on_the_page_and_in_the_ring_with_its_zero_and_its_end() {
    let store = store_of("claude", Product::Claude, &["work"]);
    let usage = folder("claude-usage");
    let right = NOW + 25 * MINUTE;
    let own = accounts::profile_dir_in(&store, Product::Claude, "work");
    // The shared file has what Claude Code told on `work` twenty minutes ago: 40 of the 5 hours, 20 of the week. The folder of the account has what it told five minutes after the clock, which is within the ten
    // that a clock is allowed: nothing of the 5 hours used, 8 of the week.
    save_claude_as(&usage, &told(Some((40.0, right + 3 * HOUR)), Some((20.0, right + 72 * HOUR)), right - 20 * MINUTE), Some("work"), right - 20 * MINUTE).unwrap();
    keep(&own, &told(Some((0.0, right + 5 * HOUR)), Some((8.0, right + 72 * HOUR)), right + 5 * MINUTE));
    let page = row(&store, Product::Claude, "work", right);
    assert_eq!(figures(page.said.as_ref()), [Some(0), Some(8), None], "the later stamp stands, its zero is a figure, and the 40 and the 20 of the older reading are not in its place");
    assert_eq!(page.said.as_ref().map(|said| said.old.clone()), Some(None), "and a time that the clock has not reached says no age");
    assert_eq!(page.said, ring_of(&usage, &store, "work", right), "the page says what the ring says");
    // The 5 hours of that reading reset after five hours: from then on both say the week, and of the 5 hours nothing, which is no zero and not the 40 of the older reading, whose own 5 hours were over before.
    let after = right + 5 * HOUR + MINUTE;
    let page = row(&store, Product::Claude, "work", after);
    assert_eq!(figures(page.said.as_ref()), [None, Some(8), None]);
    assert_eq!(page.said, ring_of(&usage, &store, "work", after));
    // The time of the reading is within reach until the clock has passed it, and then it is old by its own time, as every reading is: both say so.
    assert!(page.said.as_ref().unwrap().old.is_some());
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn of_two_rollouts_of_codex_one_account_one_told_ahead_of_the_clock_stands_alike_on_the_page_and_in_the_ring_and_when_it_is_over_the_older_one_stands() {
    let store = store_of("codex", Product::Codex, &["free"]);
    let home = accounts::profile_dir_in(&store, Product::Codex, "free");
    let now = NOW + 25 * MINUTE;
    // One Thread told 40 of the 5 hours at 10:20, which reset in four hours; another told nothing used at 10:30, five minutes after the clock, which reset in one.
    rollout(&home, "rollout-2026-10-12T10-20-00-a.jsonl", 40.0, now + 4 * HOUR, "2026-10-12T10:20:00Z");
    rollout(&home, "rollout-2026-10-12T10-30-00-b.jsonl", 0.0, now + HOUR, "2026-10-12T10:30:00Z");
    let page = row(&store, Product::Codex, "free", now);
    assert_eq!(figures(page.said.as_ref()), [Some(0), None, None], "the later stamp stands, and its zero is a figure and not the 40 of the older one");
    assert_eq!(page.said, ring_of_codex(&home, "free", now), "the page says what the ring says");
    // The 5 hours of the later one have reset, and the older one, which is still valid, is the reading that stands, on both.
    let after = now + HOUR + MINUTE;
    let page = row(&store, Product::Codex, "free", after);
    assert_eq!(figures(page.said.as_ref()), [Some(40), None, None]);
    assert_eq!(page.said, ring_of_codex(&home, "free", after));
    let _ = fs::remove_dir_all(&store);
}

/// What an agent told at `seen_at`: `used` of its 5 hours, which reset a week after `NOW`, so that no time of the test is past the reset. The figure says which reading it is.
fn five_at(used: f32, seen_at: i64) -> Limits {
    Limits { pools: Vec::new(), five_hour: Some(Window { used, resets_at: NOW + WEEK }), week: None, month: None, seen_at, plan: None }
}

/// How much of its 5 hours a reading says is used.
fn used(told: Option<&Limits>) -> Option<f32> {
    told?.five_hour.map(|window| window.used)
}

/// One look at `feed` by the clock `now` with the login of Codex `login`, where the read finds what Codex told, if it did: the feed is due again, and what it holds afterwards is what the look says.
fn look_at(feed: &Mutex<Feed>, login: &str, now: i64, found: Option<Limits>) -> Option<f32> {
    lock(feed).last = None;
    let logins = Logins::none().with(Product::Codex.name(), login);
    let shown = poll_at(feed, true, &logins, now, || Shown { codex: found, ..Shown::default() }).expect("it was due");
    used(shown.codex.as_ref())
}

#[test]
fn a_reading_told_ahead_of_the_clock_stays_with_its_account_and_is_not_kept_in_the_place_of_the_reading_of_the_account_that_the_person_turns_to() {
    let feed = Mutex::new(Feed::empty());
    let right = NOW + 25 * MINUTE;
    // `work` is in use, and what Codex told on it is stamped five minutes ahead of the clock: the later stamp stands over a read that was told before it.
    assert_eq!(look_at(&feed, "work", right, Some(five_at(40.0, right + 5 * MINUTE))), Some(40.0));
    assert_eq!(look_at(&feed, "work", right + MINUTE, Some(five_at(35.0, right))), Some(40.0), "an older read does not take the place of the later stamp");
    // The person turns to `team`. What the first look on it finds is stamped before the reading of `work`, and the reading of `work` is let go of with its login, so it cannot keep the other's out.
    assert_eq!(look_at(&feed, "team", right + 2 * MINUTE, Some(five_at(10.0, right + MINUTE))), Some(10.0), "team's own reading, and not the 40 of work that the later stamp would keep");
    // Where `team` has told nothing yet it shows nothing, and so does `work` when the person turns back: not the other's usage, and not a zero.
    assert_eq!(look_at(&feed, "work", right + 3 * MINUTE, None), None);
    assert_eq!(look_at(&feed, "team", right + 4 * MINUTE, None), None);
}

#[test]
fn a_reading_of_codex_told_ahead_of_the_clock_that_has_run_out_does_not_keep_what_its_file_says_now_out_of_the_ring() {
    let store = store_of("codex-ran-out", Product::Codex, &["free"]);
    let home = accounts::profile_dir_in(&store, Product::Codex, "free");
    let feed = Mutex::new(Feed::empty());
    let logins = Logins::none().with(Product::Codex.name(), "free");
    // What the ring says of Codex by the clock `now` after a look at the rollouts of the account: the feed is due again, and holds what it held before beside what the files say.
    let look = |now: i64| {
        lock(&feed).last = None;
        let shown = poll_at(&feed, true, &logins, now, || Shown { codex: newest_codex(&home.join("sessions"), now), ..Shown::default() }).expect("it was due");
        shown.codex.and_then(|told| said(&told, now, 0))
    };
    let file = "rollout-2026-10-12T10-20-00-a.jsonl";
    let first = NOW + 25 * MINUTE;
    // A Thread told 40 of the 5 hours at 10:30, five minutes after the clock (which was ahead of the right one then), and that window resets two minutes on.
    rollout(&home, file, 40.0, first + 2 * MINUTE, "2026-10-12T10:30:00Z");
    assert_eq!(figures(look(first).as_ref()), [Some(40), None, None], "it is within the reach of the clock, so it is taken as it is");
    // The window resets, and the same Thread tells the next one at 10:27:30 by the clock that is right: 55 used, the 5 hours resetting five hours on. The first reading is the later by its time and has no
    // window left, so it says nothing on any card, and the file says the next one last.
    rollout(&home, file, 55.0, first + 5 * HOUR, "2026-10-12T10:27:30Z");
    let now = first + 3 * MINUTE;
    let page = row(&store, Product::Codex, "free", now);
    assert_eq!(figures(page.said.as_ref()), [Some(55), None, None], "what the file says last, which is live");
    assert_eq!(look(now), page.said, "the ring says it as well: a reading that has run out keeps nothing that is live out of its place");
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn an_answer_takes_the_place_of_a_held_reading_that_was_told_ahead_of_the_clock_and_has_run_out_and_never_of_a_live_one_that_was_told_later() {
    let right = NOW + 25 * MINUTE;
    let now = right + 3 * MINUTE;
    let mut feed = Feed::empty();
    // Held: 40 of the 5 hours, told five minutes after the clock, which reset two minutes after `right`: by `now` it has none left.
    feed.shown.codex = Some(Limits { pools: Vec::new(), five_hour: Some(Window { used: 40.0, resets_at: right + 2 * MINUTE }), week: None, month: None, seen_at: right + 5 * MINUTE, plan: None });
    feed.answered(Product::Codex.name(), five_at(55.0, now), now);
    assert_eq!(used(feed.shown.codex.as_ref()), Some(55.0), "the answer that was asked for stands over a reading that has nothing left to say");
    // A reading that is live and was told later stays, as it did: the pin of the later stamp is for readings that have windows.
    feed.shown.codex = Some(five_at(60.0, now + 5 * MINUTE));
    feed.answered(Product::Codex.name(), five_at(55.0, now), now);
    assert_eq!(used(feed.shown.codex.as_ref()), Some(60.0), "a live reading that was told later stays");
}
