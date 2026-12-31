//! The bars of the Accounts page and the ring of a Thread are two views of one reading, and they say the same of it: the same windows in the same periods, a window that used nothing as a figure of 0, and a
//! time that is put in order by one rule. They did not where a clock had stepped back (a limit that the old clock stored kept out the reading that the clock told next, and a week that is far off by the clock
//! that was put back was the month's), where a window of a month had a week or less left, and where one of two accounts was told a new reading. The accounts, their folders and the times are made up (the
//! clock is a time that each test says to the function it calls), every test has a store and folders of its own, and nothing is asked of an agent: no account is read and no window is open.

use super::*;
use crate::accounts::{self, QuotaStatus};

/// 2026-10-12T10:00:00Z: what the clock says when it is right, in the story of these tests (the minutes after it are the times of the reads).
const NOW: i64 = 1_791_799_200;
const MINUTE: i64 = 60;
const HOUR: i64 = 3600;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-bars-{}-{name}", std::process::id()));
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

/// The folder that Claude Code keeps its files in for the account `account` of the store.
fn home_of(store: &Path, account: &str) -> PathBuf {
    accounts::profile_dir_in(store, Product::Claude, account)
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

/// A rollout of Codex in the sessions of `home` that tells one window of `minutes` minutes, `used` of it, resetting at `resets_at`, at `at` (`YYYY-MM-DDThh:mm:ssZ`).
fn rollout_of(home: &Path, minutes: u32, used: f32, resets_at: i64, at: &str) {
    let day = home.join("sessions/2026/10/12");
    fs::create_dir_all(&day).unwrap();
    let rates = format!(r#"{{"primary":{{"used_percent":{used},"window_minutes":{minutes},"resets_at":{resets_at}}},"secondary":null}}"#);
    let line = format!(r#"{{"timestamp":"{at}","ordinal":7,"type":"event_msg","payload":{{"type":"token_count","info":null,"rate_limits":{rates}}}}}"#);
    fs::write(day.join("rollout-2026-10-12T10-00-00-a.jsonl"), line + "\n").unwrap();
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

/// How much of each period a card says is used, in the order of the card (the 5 hours, the week, the month): none for a period that it has no bar for.
fn figures(card: Option<&Said>) -> [Option<u32>; 3] {
    let Some(card) = card else { return [None; 3] };
    [&card.five, &card.week, &card.month].map(|part| part.as_ref().map(|part| part.percent))
}

#[test]
fn two_times_are_put_in_order_by_one_rule_wherever_they_are_asked() {
    assert!(told_no_earlier(NOW, NOW, NOW), "told at one time, the second stands: the order in which they are put does not change it");
    assert!(told_no_earlier(NOW + 1, NOW, NOW) && !told_no_earlier(NOW, NOW + 1, NOW), "within the reach of the clock the later is the later");
    assert!(told_no_earlier(NOW - 3 * HOUR, NOW + 3 * HOUR, NOW), "a time that no clock could have told yet is before every one that could, however old");
    assert!(!told_no_earlier(NOW + 3 * HOUR, NOW - 3 * HOUR, NOW));
    assert!(told_no_earlier(NOW + 4 * HOUR, NOW + 3 * HOUR, NOW) && !told_no_earlier(NOW + 3 * HOUR, NOW + 4 * HOUR, NOW), "and of two such, the later is the later");
    assert!(!told_no_earlier(0, 1, NOW), "a reading with no time is older than any that has one");
    // It is the question that the feed asks of two readings (`newer`), asked of two plain times.
    let (earlier, later) = (told(Some((10.0, NOW + HOUR)), None, NOW - HOUR), told(Some((20.0, NOW + HOUR)), None, NOW));
    assert_eq!(newer(Some(earlier.clone()), Some(later.clone()), NOW), Some(later.clone()));
    assert_eq!(newer(Some(later.clone()), Some(earlier), NOW), Some(later));
}

#[test]
fn a_reading_told_after_the_clock_was_put_back_is_on_the_page_as_it_is_in_the_ring_and_the_limit_that_the_old_clock_stored_does_not_keep_it_out() {
    let store = store_of("put-back", Product::Claude, &["work", "team"]);
    let usage = folder("put-back-usage");
    let wrong = NOW + 3 * HOUR;
    let right = NOW + 25 * MINUTE;
    // `work` ran into its limit when the clock was three hours ahead, and the store kept it with that time.
    accounts::set_status_in(&store, Product::Claude, "work", QuotaStatus::Exhausted { reset_at: Some(NOW + 4 * HOUR) }, wrong).unwrap();
    assert!(row(&store, Product::Claude, "work", right).info.status.is_exhausted(right), "nothing has been told since: the limit stands");
    // The clock was put right, and Claude Code told its windows again on the account: nothing of the 5 hours is used, and nothing of the week.
    keep(&home_of(&store, "work"), &told(Some((0.0, NOW + 5 * HOUR)), Some((0.0, NOW + 72 * HOUR)), NOW + 20 * MINUTE));
    let on_page = row(&store, Product::Claude, "work", right);
    assert_eq!(figures(on_page.said.as_ref()), [Some(0), Some(0), None], "what it told, and a window that used nothing is a figure");
    assert!(!on_page.info.status.is_exhausted(right), "the limit that the clock stamped before it was put right does not stand over what is told since");
    assert_eq!((on_page.info.five_hour_pct, on_page.info.seven_day_pct), (Some(0), Some(0)));
    assert_eq!(on_page.said, ring_of(&usage, &store, "work", right), "the page says what the ring says");
    // An account that was told nothing says nothing on either.
    assert_eq!(row(&store, Product::Claude, "team", right).said, None);
    assert_eq!(ring_of(&usage, &store, "team", right), None);
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_clock_that_was_put_back_a_little_keeps_the_later_stamp_until_the_clock_has_passed_it_and_then_the_next_reading_stands() {
    let store = store_of("put-back-a-little", Product::Claude, &["work"]);
    let usage = folder("put-back-a-little-usage");
    let right = NOW + 25 * MINUTE;
    // The limit was stored five minutes ahead of the clock, which is within its reach (ten minutes): the reading that was told a little before it is the earlier, as it always was.
    accounts::set_status_in(&store, Product::Claude, "work", QuotaStatus::Exhausted { reset_at: Some(NOW + 2 * HOUR) }, right + 5 * MINUTE).unwrap();
    keep(&home_of(&store, "work"), &told(Some((10.0, NOW + 4 * HOUR)), None, right - 5 * MINUTE));
    let page = row(&store, Product::Claude, "work", right);
    assert_eq!((page.said.is_none(), page.info.status.is_exhausted(right)), (true, true), "the later stamp stands");
    // Once the clock has passed the time of the limit, the reading that is told next is the later, in the page and in the ring.
    let later = right + 10 * MINUTE;
    keep(&home_of(&store, "work"), &told(Some((12.0, NOW + 4 * HOUR)), None, right + 8 * MINUTE));
    let page = row(&store, Product::Claude, "work", later);
    assert_eq!(figures(page.said.as_ref()), [Some(12), None, None]);
    assert!(!page.info.status.is_exhausted(later));
    assert_eq!(page.said, ring_of(&usage, &store, "work", later));
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_clock_that_steps_forward_leaves_the_reading_old_by_its_own_time_on_the_page_and_in_the_ring_and_a_reading_told_since_stands() {
    let store = store_of("forward", Product::Claude, &["work"]);
    let usage = folder("forward-usage");
    keep(&home_of(&store, "work"), &told(Some((30.0, NOW + 4 * HOUR)), Some((8.0, NOW + 72 * HOUR)), NOW));
    // The clock is set two hours on and nothing new is told: both say what was told, with the age that it has.
    let jumped = NOW + 2 * HOUR;
    let page = row(&store, Product::Claude, "work", jumped);
    assert_eq!(figures(page.said.as_ref()), [Some(30), Some(8), None]);
    assert!(page.said.as_ref().unwrap().old.is_some(), "old, as it was");
    assert_eq!(page.said, ring_of(&usage, &store, "work", jumped));
    // What is told by the clock that was set stands over it, in both, and says no age.
    keep(&home_of(&store, "work"), &told(Some((35.0, NOW + 4 * HOUR)), Some((8.0, NOW + 72 * HOUR)), jumped + MINUTE));
    let page = row(&store, Product::Claude, "work", jumped + 2 * MINUTE);
    assert_eq!((figures(page.said.as_ref()), page.said.as_ref().unwrap().old.clone()), ([Some(35), Some(8), None], None));
    assert_eq!(page.said, ring_of(&usage, &store, "work", jumped + 2 * MINUTE));
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn a_window_that_used_nothing_is_a_zero_on_the_page_and_in_the_ring_and_an_account_that_told_none_or_told_windows_that_are_over_says_nothing_in_either() {
    let store = store_of("zero", Product::Claude, &["fresh", "none", "over"]);
    let usage = folder("zero-usage");
    let now = NOW + HOUR;
    keep(&home_of(&store, "fresh"), &told(Some((0.0, now + 4 * HOUR)), Some((0.0, now + 72 * HOUR)), now - MINUTE));
    keep(&home_of(&store, "over"), &told(Some((40.0, now - MINUTE)), Some((12.0, now - HOUR)), now - 2 * HOUR));
    let fresh = row(&store, Product::Claude, "fresh", now);
    assert_eq!(figures(fresh.said.as_ref()), [Some(0), Some(0), None]);
    assert_eq!((fresh.info.five_hour_pct, fresh.info.seven_day_pct), (Some(0), Some(0)), "the figures that the command says are the same");
    assert_eq!(fresh.said, ring_of(&usage, &store, "fresh", now));
    for account in ["none", "over"] {
        let page = row(&store, Product::Claude, account, now);
        assert_eq!((page.said, page.info.five_hour_pct, page.info.seven_day_pct), (None, None, None), "{account}: nothing is known of what it has used, and that is not a zero");
        assert_eq!(ring_of(&usage, &store, account, now), None, "{account}");
    }
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn the_week_that_claude_code_told_is_the_week_on_the_page_as_in_the_ring_however_far_off_the_clock_puts_its_reset() {
    let store = store_of("far-week", Product::Claude, &["work"]);
    let usage = folder("far-week-usage");
    // The clock was put back two days: Claude Code, which stands on the right time, tells a week that resets in six and a half days by its clock, and the clock here says eight and a half.
    let (agent, now) = (NOW + 48 * HOUR, NOW);
    keep(&home_of(&store, "work"), &told(Some((30.0, agent + 3 * HOUR)), Some((35.0, agent + 156 * HOUR)), agent - MINUTE));
    let page = row(&store, Product::Claude, "work", now);
    assert_eq!(figures(page.said.as_ref()), [Some(30), Some(35), None], "the file names the week, and the page keeps it there");
    assert_eq!(figures(ring_of(&usage, &store, "work", now).as_ref()), figures(page.said.as_ref()));
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&usage);
}

#[test]
fn the_month_of_a_plan_is_the_month_on_the_page_as_in_the_ring_also_in_the_days_that_a_week_could_reach() {
    let store = store_of("month", Product::Codex, &["free"]);
    let home = accounts::profile_dir_in(&store, Product::Codex, "free");
    let now = NOW + 25 * MINUTE;
    // Codex on Free tells one window of 43,200 minutes, which has three days left: its length says what it is, and its reset says nothing against it.
    rollout_of(&home, 43_200, 30.0, now + 72 * HOUR, "2026-10-12T10:20:00Z");
    let page = row(&store, Product::Codex, "free", now);
    let in_ring = newest_codex(&home.join("sessions"), now).and_then(|told| said(&told, now, 0));
    assert_eq!(figures(page.said.as_ref()), [None, None, Some(30)], "the month, with a week or less left");
    assert_eq!(page.said, in_ring);
    assert_eq!(page.info.seven_day_pct, Some(30), "the figure that the command says for the long window is the month's");
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn a_window_that_the_store_kept_says_no_length_and_is_put_by_its_reset_as_every_window_that_says_none_is() {
    let now = NOW;
    let store = store_of("kept", Product::Claude, &["three-days", "week-and-a-day", "a-second-more", "twenty-days"]);
    let week = |resets_in: i64| Limits { pools: Vec::new(), five_hour: None, week: Some(Window { used: 40.0, resets_at: now + resets_in }), month: None, seen_at: now, plan: None };
    for (account, resets_in, is_month) in [("three-days", 72 * HOUR, false), ("week-and-a-day", WEEK + DAY, false), ("a-second-more", WEEK + DAY + 1, true), ("twenty-days", 480 * HOUR, true)] {
        accounts::record_limits_in(&store, Product::Claude, account, &week(resets_in), now).unwrap();
        let page = row(&store, Product::Claude, account, now);
        let expected = if is_month { [None, None, Some(40)] } else { [None, Some(40), None] };
        assert_eq!(figures(page.said.as_ref()), expected, "{account}: the same rule as for a window of an agent that says no length (`Period::by_reach`)");
        assert_eq!(page.info.seven_day_pct, Some(40), "{account}: the long window, as the command says it, whichever period it is");
    }
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn a_reading_told_to_one_of_two_accounts_moves_that_account_on_the_page_and_in_the_ring_and_leaves_the_other_as_it_was() {
    let store = store_of("two", Product::Claude, &["work", "team"]);
    accounts::use_profile_in(&store, Product::Claude, "work", NOW).unwrap();
    let usage = folder("two-usage");
    let wrong = NOW + 3 * HOUR;
    keep(&home_of(&store, "work"), &told(Some((40.0, NOW + 3 * HOUR)), Some((20.0, NOW + 72 * HOUR)), NOW - 10 * MINUTE));
    // `team` ran into its limit when the clock was three hours ahead; `work` has what it told, and the Thread is on it.
    accounts::set_status_in(&store, Product::Claude, "team", QuotaStatus::Exhausted { reset_at: Some(NOW + 6 * HOUR) }, wrong).unwrap();
    assert_eq!(row(&store, Product::Claude, "work", NOW).said, ring_of(&usage, &store, "work", NOW));
    assert_eq!(figures(row(&store, Product::Claude, "work", NOW).said.as_ref()), [Some(40), Some(20), None]);
    let team = row(&store, Product::Claude, "team", NOW);
    assert!(team.info.status.is_exhausted(NOW) && team.said.is_none(), "`team` is out, and nothing is known of its windows");
    // The clock is put right, and `team` is told a reading that says nothing of its 5 hours is used.
    let right = NOW + 30 * MINUTE;
    keep(&home_of(&store, "team"), &told(Some((0.0, NOW + 5 * HOUR)), Some((5.0, NOW + 48 * HOUR)), right));
    let team = row(&store, Product::Claude, "team", right);
    assert_eq!(figures(team.said.as_ref()), [Some(0), Some(5), None], "what it was told, and not the limit that the old clock stamped");
    assert!(!team.info.status.is_exhausted(right));
    // `work` is as it was, on the page and in the ring of the Thread that is on it.
    let work = row(&store, Product::Claude, "work", right);
    assert_eq!(figures(work.said.as_ref()), [Some(40), Some(20), None]);
    assert_eq!(work.said, ring_of(&usage, &store, "work", right));
    // The Thread moves to `team`: its ring says what the page says of `team`.
    assert_eq!(team.said, ring_of(&usage, &store, "team", right));
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&usage);
}
