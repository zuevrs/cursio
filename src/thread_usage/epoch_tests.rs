//! A record of Thread usage whose time is a number that no clock holds (a file edited by hand or damaged): `UNIX_EPOCH +
//! Duration::from_secs(u64::MAX)` panics in the addition, and the Sessions panel reads these records on every refresh, so such a record
//! would have stopped the window at every start until the file was found and thrown away.

use super::*;

#[test]
fn a_record_with_a_time_that_no_clock_holds_is_read_as_1970_and_is_not_a_panic() {
    let dir = std::env::temp_dir().join(format!("cursio-thread-usage-epoch-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let kept = r#"{"records": [
        {"product": "cursor", "session": "s-max", "cwd": "/work", "day": 20000, "at": 18446744073709551615, "usage": {"fresh": 5, "out": 1, "cached": 0}},
        {"product": "cursor", "session": "s-half", "cwd": "/work", "day": 20000, "at": 9223372036854775808, "usage": {"fresh": 5, "out": 1, "cached": 0}}
    ]}"#;
    fs::write(dir.join(FILE_NAME), kept).unwrap();
    let used = used_in_dir(&dir, &[PathBuf::from("/work")], &HashSet::new(), SystemTime::now());
    assert_eq!(used.len(), 2, "both records are listed: {used:?}");
    assert!(used.iter().all(|one| one.at == UNIX_EPOCH), "a time that no clock holds is 1970: {used:?}");
    let _ = fs::remove_dir_all(&dir);
}
