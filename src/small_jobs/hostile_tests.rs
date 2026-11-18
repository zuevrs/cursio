//! The lists of models that a file of Cursio's own keeps for the run after, with a time that no clock holds (a file that was edited by hand or damaged): `UNIX_EPOCH +
//! Duration::from_secs(u64::MAX)` panics in the addition, and a Windows clock (100 ns from 1601, the year 30828 its last) panics for any number past 922,337,203,685 seconds. The first
//! menu's tab of another agent asks `kept_ago` and `age_of` each time it is drawn, so such a file would have stopped the window at every start until it was found and thrown away.

use super::*;

/// The time of a list that no clock holds is 1970 itself, as it is for the other files that keep a time as seconds (`asked::time_of`): the list is as old as can be, and is read again
/// by the next read of the agent, which puts a time that is right in its place.
#[test]
fn a_list_on_disk_with_a_time_that_no_clock_holds_is_as_old_as_1970_and_is_not_a_panic() {
    let dir = crate::testkit::scratch::dir("small-jobs-epoch");
    let _disk = keep_in(&dir);
    let kept = r#"{
        "small-jobs-epoch-max": {"at": 18446744073709551615, "models": [["a", "A"]]},
        "small-jobs-epoch-half": {"at": 9223372036854775808, "models": [["a", "A"]]},
        "small-jobs-epoch-last": {"at": 9223372036854775807, "models": [["a", "A"]]},
        "small-jobs-epoch-win": {"at": 922337203686, "models": [["a", "A"]]}
    }"#;
    std::fs::write(dir.join(KEPT_FILE), kept).unwrap();
    let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    for agent in ["small-jobs-epoch-max", "small-jobs-epoch-half", "small-jobs-epoch-last", "small-jobs-epoch-win"] {
        assert_eq!(listed(agent), vec![("a".to_string(), "A".to_string())], "{agent}: the list is still the list");
        assert_eq!(age_of(agent, now), Some(Duration::from_secs(1_800_000_000)), "{agent}");
        assert_eq!(kept_ago(agent, now), Some(crate::elapsed::ago(1_800_000_000u64)), "{agent}");
    }
}
