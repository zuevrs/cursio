//! The folders that the fixture of the session picks makes (`session_picks_fixture`) belong to the test that asks for them: they are gone when its thread ends (b2560).

use super::session_picks_fixture::place;

#[test]
fn the_folder_that_a_picks_test_asks_for_is_gone_when_the_test_is_over_and_not_left_in_the_temporary_folder() {
    // b2560: `place` made `cursio-session-picks-NAME-PID` under the temporary folder and nothing took it away: each run of the tests left a folder for every name that they asked for. The
    // system does not clean that folder (a Windows keeps what is there until a person clears it, and a Mac until a boot).
    let made = std::thread::spawn(|| {
        let made = place("goes-with-its-test");
        assert!(made.is_dir() && std::fs::read_dir(&made).unwrap().next().is_none(), "a new empty folder is given");
        made
    })
    .join()
    .unwrap();
    assert!(!made.exists(), "{} is left in the temporary folder when the test is over", made.display());
}
