//! A time that a file of Cursio's own keeps as seconds since 1970 (`Cache::when`, `Said::at`) and that no clock holds: `UNIX_EPOCH +
//! Duration::from_secs(u64::MAX)` panics in the addition, and the Sessions panel drew it on every frame, so a cache that was edited by hand
//! or damaged to such a number would have stopped the window at every start until the file was found and thrown away.

use super::*;
use crate::sessions::Product;

fn a_session(at: Option<u64>) -> Said {
    Said { agent: "Cursor Agent".into(), id: "s1".into(), cwd: "/work/app".into(), title: Some("Fix the parser".into()), at }
}

#[test]
fn a_time_that_no_clock_holds_is_1970_and_not_a_panic() {
    assert_eq!(time_of(0), UNIX_EPOCH);
    assert_eq!(time_of(1_700_000_000), UNIX_EPOCH + Duration::from_secs(1_700_000_000));
    // Mended to the new fact (b147): the last second that a time may be is the last of the year 9999 (see the next test), not the last that
    // a clock holds, which was `i64::MAX` seconds and which the days of `sessions::spend` are not made for.
    let most = i64::MAX as u64;
    for secs in [most, most + 1, u64::MAX / 2 + 1, u64::MAX - 1, u64::MAX] {
        assert_eq!(time_of(secs), UNIX_EPOCH, "{secs}");
    }
}

#[test]
fn a_time_is_none_past_the_last_second_of_the_year_9999_as_the_reader_of_dates_is() {
    // The same ceiling as `acp::seconds_of`, which reads the years 0 to 9999 and no more.
    assert_eq!(crate::acp::seconds_of("9999-12-31T23:59:59Z"), i64::try_from(LAST_SECOND).ok());
    assert_eq!(crate::acp::seconds_of("10000-01-01T00:00:00Z"), None);
    assert_eq!(time_of(LAST_SECOND), UNIX_EPOCH + Duration::from_secs(LAST_SECOND), "the last second of the last year is still itself");
    for secs in [LAST_SECOND + 1, LAST_SECOND + 86_400, 1 << 40, 1 << 50, i64::MAX as u64 - 1] {
        assert_eq!(time_of(secs), UNIX_EPOCH, "{secs}");
    }
}

#[test]
fn a_time_in_milliseconds_is_none_past_the_last_second_of_the_year_9999_and_never_a_panic() {
    assert_eq!(time_of_millis(0), Some(UNIX_EPOCH));
    assert_eq!(time_of_millis(1_700_000_000_123), Some(UNIX_EPOCH + Duration::from_millis(1_700_000_000_123)));
    let last = LAST_SECOND * 1000 + 999;
    assert_eq!(time_of_millis(last), Some(UNIX_EPOCH + Duration::from_millis(last)), "the last millisecond of the last year is still itself");
    // Microseconds that were counted as milliseconds, nanoseconds, and the numbers that no counter reaches. Windows ends its time in the year
    // 30828, about 9.1e14 milliseconds from 1970, and `UNIX_EPOCH + Duration::from_millis(..)` panics past it.
    for millis in [last + 1, 920_000_000_000_000, 1_700_000_000_000_000, 1_700_000_000_000_000_000, i64::MAX as u64, u64::MAX] {
        assert_eq!(time_of_millis(millis), None, "{millis}");
    }
}

#[test]
fn what_the_days_of_the_spend_are_counted_on_cannot_wrap_for_a_time_that_time_of_gives() {
    use crate::sessions::{Usage, Used, spend};
    let now = UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
    let row = |secs: u64| Used {
        product: Product::Cursor,
        root: PathBuf::from("/work/app"),
        at: time_of(secs),
        usage: Usage { fresh: 5, out: 1, cached: 0, ..Default::default() },
        models: Vec::new(),
        cost_nanos: 0,
    };
    // A clock a day ahead of UTC at its widest, and one as far behind: the sum of the seconds and the offset has room in a number of 64 bits.
    for offset in [14 * 3600, -12 * 3600] {
        // The last second of the year 9999 is a day that is ahead of this one, which is counted today, as a clock that is a little ahead is.
        let last = spend(&[row(LAST_SECOND)], now, offset, 7);
        assert_eq!((last.sessions, last.days[0].cursor.total()), (1, 6), "offset {offset}");
        // What is past it is 1970: long ago, and out of the days that are shown.
        for secs in [LAST_SECOND + 1, i64::MAX as u64, u64::MAX] {
            assert_eq!(spend(&[row(secs)], now, offset, 7).sessions, 0, "offset {offset}, {secs}");
        }
    }
}

#[test]
fn a_cache_that_was_kept_with_such_a_time_is_read_and_listed_and_does_not_stop_the_window() {
    let dir = std::env::temp_dir().join(format!("cursio-asked-epoch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let root = Path::new("/work/app");
    let kept = Cache { agent: "Cursor Agent".into(), root: "/work/app".into(), machine: None, when: u64::MAX, sessions: vec![a_session(Some(u64::MAX)), a_session(None)] };
    save(&dir, &kept).expect("saved");
    let read = load(&dir, None, "Cursor Agent", root).expect("read back");
    assert_eq!((read.when, read.sessions[0].at), (u64::MAX, Some(u64::MAX)), "the file says what it says");
    // What the panel does with them: the time of a line, and the session as a row of the list.
    assert_eq!(read.sessions[0].when(), Some(UNIX_EPOCH));
    assert_eq!(read.sessions[0].past(Product::Cursor).at, UNIX_EPOCH);
    assert_eq!(time_of(read.when), UNIX_EPOCH);
    assert!(due(Some(&read), unix_now()), "an answer dated in the far future is not believed, and the agent is asked again");
    let _ = std::fs::remove_dir_all(&dir);
}
