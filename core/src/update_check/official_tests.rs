//! Whether the build that runs is the one that was published (`official.rs`): each rule with a test. What runs is the stand-in for `curl` of `download_signed_tests` (it stands for GitHub and writes
//! down how it was asked) and the lists that it serves, which were signed by OpenSSH with a throwaway key whose private half was deleted. The program that is checked is a file of the test's own whose
//! bytes are `abc`, the very bytes whose SHA-256 the lists give the program, so no sum in here is made by the code under test. No test in here starts the real `curl`, reaches a network or reads the environment.

use super::download::{self, Failure, System, Tools};
use super::download_signed_tests::net::Release;
use super::download_signed_tests::{REPO, VERSION};
use super::official::{self, Standing, Verdict};
use super::signed::fixtures::*;
use super::{DAY, Record};
use std::path::{Path, PathBuf};

const NOW: u64 = 1_800_000_000;
/// What a verdict is made for, as `official::stamp` writes it: the version, the size and the time of the program file.
const STAMP: &str = "9.9.9 3 1799000000";

fn record(newest: &str) -> Record {
    Record { newest: newest.to_string(), ..Record::default() }
}

fn all_verdicts() -> [Verdict; 5] {
    [Verdict::Verified, Verdict::Different, Verdict::NotCovered, Verdict::Unsigned, Verdict::Refused]
}

// ---- what is decided with no program ----------------------------------------------------------------------------------------------------

#[test]
fn a_verdict_is_kept_as_a_word_and_a_word_that_is_none_of_them_is_no_verdict() {
    let words: Vec<&str> = all_verdicts().iter().map(|verdict| verdict.word()).collect();
    for verdict in all_verdicts() {
        assert_eq!(Verdict::from_word(verdict.word()), Some(verdict));
    }
    assert_eq!(words.iter().collect::<std::collections::HashSet<_>>().len(), words.len(), "no two verdicts share a word: {words:?}");
    for junk in ["", "Verified", "verified ", "signed", "ok", "verified\nverified", "not covered"] {
        assert_eq!(Verdict::from_word(junk), None, "{junk:?}");
    }
}

#[test]
fn a_program_has_the_name_that_it_has_in_the_file_of_the_release() {
    // These names are what the tool that signs a release writes into its list, so a signed list that is already out names them: a change here is a change of what every release says.
    assert_eq!(official::program_name(System::Mac, "9.9.9"), "Cursio.app/Contents/MacOS/cursio", "the program inside the app of the disk image");
    assert_eq!(official::program_name(System::MacIntel, "9.9.9"), "Cursio.app/Contents/MacOS/cursio", "an Intel release has a list of its own");
    assert_eq!(official::program_name(System::Windows, "9.9.9"), "9.9.9/cursio.exe", "the zip holds one folder named like the version");
    for name in [System::Mac, System::MacIntel, System::Windows].map(|system| official::program_name(system, "9.9.9")) {
        assert!(!name.starts_with('/') && !name.contains(".."), "a name in a list is relative to the folder that held the file: {name}");
    }
}

#[test]
fn the_stamp_of_a_program_follows_its_version_its_size_and_its_time_and_a_file_that_is_not_there_has_none() {
    let dir = crate::testkit::scratch::fresh("official-stamp");
    let exe = dir.join("cursio");
    std::fs::write(&exe, b"abc").unwrap();
    let first = official::stamp("1.0.0", &exe).expect("a file that is there has a stamp");
    assert!(first.starts_with("1.0.0 3 "), "the version and the size come first: {first}");
    assert_eq!(official::stamp("1.0.0", &exe).as_deref(), Some(first.as_str()), "the same file says the same");
    assert_ne!(official::stamp("1.0.1", &exe).as_deref(), Some(first.as_str()), "another version");
    // The same size, put there at another time: a program that was put in its place.
    let file = std::fs::OpenOptions::new().write(true).open(&exe).unwrap();
    file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000)).unwrap();
    drop(file);
    let later = official::stamp("1.0.0", &exe).unwrap();
    assert_ne!(later, first, "another time");
    assert!(later.ends_with(" 1000"), "{later}");
    std::fs::write(&exe, b"abcd").unwrap();
    assert!(official::stamp("1.0.0", &exe).unwrap().starts_with("1.0.0 4 "), "another size");
    assert_eq!(official::stamp("1.0.0", &dir.join("none")), None);
}

#[test]
fn a_verdict_is_asked_for_only_when_the_version_that_runs_is_the_newest_the_look_found() {
    assert!(official::due(&record("9.9.9"), "9.9.9", STAMP, NOW), "the one that runs is the newest: GitHub is asked for the files that everyone who takes it asks for");
    assert!(!official::due(&record("9.9.10"), "9.9.9", STAMP, NOW), "an older one that runs asks GitHub nothing");
    assert!(!official::due(&record(""), "9.9.9", STAMP, NOW), "no look has found the newest yet");
    assert!(!official::due(&record("9.9.8"), "9.9.9", STAMP, NOW), "a build newer than the newest release is none that was published");
    assert!(official::due(&record(" 9.9.9\n"), "9.9.9", STAMP, NOW), "a space in what was kept does not change which version it is");
}

#[test]
fn a_verdict_made_for_this_very_file_is_not_asked_for_again_and_one_made_for_another_file_is() {
    let made = official::learn(record("9.9.9"), STAMP, &Ok(Some(Verdict::Verified)), NOW);
    assert!(!official::due(&made, "9.9.9", STAMP, NOW + 30 * DAY), "kept for as long as the file is the one");
    assert!(official::due(&made, "9.9.9", "9.9.9 4 1799000000", NOW), "the file has another size");
    assert!(official::due(&made, "9.9.9", "9.9.9 3 1799000001", NOW), "the file was put in its place again");
    assert!(official::due(&made, "9.9.9", "9.9.8 3 1799000000", NOW), "another version");
}

#[test]
fn a_try_that_ended_in_no_verdict_is_made_again_after_a_day_and_not_at_each_start() {
    let tried = official::learn(record("9.9.9"), STAMP, &Err(Failure::Net("curl did not reach the host".into())), NOW);
    assert_eq!((tried.official.as_str(), tried.official_for.as_str(), tried.official_at), ("", STAMP, NOW));
    assert!(!official::due(&tried, "9.9.9", STAMP, NOW + 60), "a minute later");
    assert!(!official::due(&tried, "9.9.9", STAMP, NOW + DAY - 1));
    assert!(official::due(&tried, "9.9.9", STAMP, NOW + DAY), "a day later");
    assert!(official::due(&tried, "9.9.9", STAMP, NOW - 5), "a time that is in the future cannot be waited for: it asks again");
}

#[test]
fn a_try_is_kept_with_the_file_it_was_made_for_and_another_window_at_it_changes_nothing() {
    let before = record("9.9.9");
    assert_eq!(official::learn(before.clone(), STAMP, &Ok(None), NOW), before, "another window was at it: it will say");
    for verdict in all_verdicts() {
        let made = official::learn(before.clone(), STAMP, &Ok(Some(verdict)), NOW);
        assert_eq!((made.official.as_str(), made.official_for.as_str(), made.official_at), (verdict.word(), STAMP, NOW));
        assert_eq!(made.newest, "9.9.9", "nothing else of the record changes");
    }
    // A program that was put in its place and could not be asked about has no verdict: the one of the old file is not its.
    let made = official::learn(before, STAMP, &Ok(Some(Verdict::Different)), NOW);
    let failed = official::learn(made, "9.9.9 9 9", &Err(Failure::Refused), NOW + 5);
    assert_eq!((failed.official.as_str(), failed.official_for.as_str(), failed.official_at), ("", "9.9.9 9 9", NOW + 5));
}

#[test]
fn the_standing_says_what_is_known_in_the_order_of_what_matters() {
    let said = |record: &Record, stamp: Option<&str>, check: bool, key: bool| official::standing(record, "9.9.9", stamp, check, key);
    let fresh = record("9.9.9");
    let verified = official::learn(fresh.clone(), STAMP, &Ok(Some(Verdict::Verified)), NOW);
    // Look for updates off: nothing is asked, whatever the record holds.
    assert_eq!(said(&verified, Some(STAMP), false, true), Standing::Off);
    // A build with no key cannot check, whatever the record holds.
    assert_eq!(said(&verified, Some(STAMP), true, false), Standing::NoKey);
    assert_eq!(said(&fresh, Some(STAMP), true, true), Standing::Waiting, "nothing was asked yet");
    assert_eq!(said(&fresh, None, true, true), Standing::Waiting, "the program file cannot be looked at");
    for verdict in all_verdicts() {
        let made = official::learn(fresh.clone(), STAMP, &Ok(Some(verdict)), NOW);
        assert_eq!(said(&made, Some(STAMP), true, true), Standing::Is(verdict));
        assert_eq!(said(&made, Some("9.9.9 4 1799000000"), true, true), Standing::Waiting, "the verdict was for another file: it says nothing of this one");
        assert_eq!(said(&made, None, true, true), Standing::Waiting);
    }
    // A verdict that was made when this version was the newest stays true when a newer release is out.
    let mut newer_out = verified.clone();
    newer_out.newest = "9.9.10".to_string();
    assert_eq!(said(&newer_out, Some(STAMP), true, true), Standing::Is(Verdict::Verified));
    // With no verdict for this file, an older version that runs is told that only the newest is looked at, and a try that came to nothing is trouble.
    let mut older = fresh.clone();
    older.newest = "9.9.10".to_string();
    assert_eq!(said(&older, Some(STAMP), true, true), Standing::NotNewest);
    let tried = official::learn(fresh.clone(), STAMP, &Err(Failure::Net("no road".into())), NOW);
    assert_eq!(said(&tried, Some(STAMP), true, true), Standing::Trouble);
    assert_eq!(said(&tried, Some("9.9.9 4 1799000000"), true, true), Standing::Waiting, "a try for another file is not this file's trouble");
    assert_eq!(said(&record(""), Some(STAMP), true, true), Standing::Waiting, "the look has found no newest yet");
}

#[test]
fn a_file_that_someone_filled_cannot_make_the_record_say_a_verdict_in_other_words() {
    let root = crate::testkit::scratch::fresh("official-record");
    let path = root.join("update.json");
    for verdict in all_verdicts() {
        Record { official: verdict.word().into(), ..Record::default() }.save(&path);
        assert_eq!(Record::load(&path).official, verdict.word());
    }
    for junk in ["Verified", "verified by Apple", "verified\nverified", "", "x".repeat(300).as_str()] {
        Record { official: junk.into(), ..Record::default() }.save(&path);
        assert_eq!(Record::load(&path).official, "", "{junk:?}");
    }
    // The stamp is text that is shown nowhere and compared to the file's own: a control letter is taken out of it and its length is bounded.
    Record { official_for: "9.9.9 3\n17\u{7}99".into(), ..Record::default() }.save(&path);
    assert_eq!(Record::load(&path).official_for, "9.9.9 31799");
    Record { official_for: "y".repeat(5_000), ..Record::default() }.save(&path);
    assert_eq!(Record::load(&path).official_for.chars().count(), 200);
    // A record of an earlier Cursio has none of the three keys.
    std::fs::write(&path, br#"{"answered": 5, "newest": "9.9.9"}"#).unwrap();
    let old = Record::load(&path);
    assert_eq!((old.answered, old.newest.as_str(), old.official.as_str(), old.official_for.as_str(), old.official_at), (5, "9.9.9", "", "", 0));
}

// ---- what is decided with the stand-in for GitHub ---------------------------------------------------------------------------------------

#[cfg(unix)]
mod net {
    use super::*;

    /// The program of the test: three bytes whose SHA-256 is the one that `DL_LIST` gives `Cursio.app/Contents/MacOS/cursio`.
    fn program(release: &Release, bytes: &[u8]) -> PathBuf {
        let exe = release.dir.join("cursio");
        std::fs::write(&exe, bytes).unwrap();
        exe
    }

    fn folder(release: &Release) -> PathBuf {
        release.root.join("official")
    }

    fn check_as(release: &Release, system: System, exe: &Path) -> Result<Option<Verdict>, Failure> {
        let tools = Tools { key: Some(&release.key), ..Tools::new(release.curl.as_os_str()) };
        official::check(&tools, REPO, VERSION, system, exe, &folder(release))
    }

    fn check(release: &Release, exe: &Path) -> Result<Option<Verdict>, Failure> {
        check_as(release, System::Mac, exe)
    }

    /// What is left in the folder of the check, and in the folder of the downloads: nothing in either.
    fn nothing_left(release: &Release) {
        let left = std::fs::read_dir(folder(release)).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>()).unwrap_or_default();
        assert!(left.is_empty(), "the check leaves nothing in its folder: {left:?}");
        assert!(!release.root.join("updates").exists(), "and takes no download");
    }

    #[test]
    fn a_program_with_the_signed_checksum_is_verified_and_only_the_signature_and_the_list_are_asked_for() {
        let release = Release::signed("official-verified");
        let exe = program(&release, b"abc");
        assert_eq!(check(&release, &exe), Ok(Some(Verdict::Verified)));
        // The dmg and its sum are never asked for: a person who runs a build is not made to download the next one to find out.
        let asked = ["SHA256SUMS.sig".to_string(), "SHA256SUMS".to_string()];
        assert_eq!(release.asked(true), asked, "the heads");
        assert_eq!(release.asked(false), asked, "the files");
        nothing_left(&release);
    }

    #[test]
    fn a_program_with_another_checksum_is_told_so_and_one_the_list_does_not_name_is_not_called_different() {
        let release = Release::signed("official-different");
        assert_eq!(check(&release, &program(&release, b"abd")), Ok(Some(Verdict::Different)), "one byte more or less than what was published");
        assert_eq!(check(&release, &program(&release, b"")), Ok(Some(Verdict::Different)), "a file that is empty");
        nothing_left(&release);
        // A list that names the program with another checksum is `Different` for the very bytes that `DL_LIST` vouches for.
        release.serve_list(DL_LIST_OTHER_PROGRAM, DL_LIST_OTHER_PROGRAM_SIG);
        assert_eq!(check(&release, &program(&release, b"abc")), Ok(Some(Verdict::Different)));
        // A list of a release that did not publish a line for the program says nothing of it either way.
        release.serve_list(DL_LIST_NO_PROGRAM, DL_LIST_NO_PROGRAM_SIG);
        assert_eq!(check(&release, &program(&release, b"abc")), Ok(Some(Verdict::NotCovered)));
        assert_eq!(check(&release, &program(&release, b"anything")), Ok(Some(Verdict::NotCovered)), "no line, no verdict, whatever the file is");
        nothing_left(&release);
    }

    #[test]
    fn a_system_is_checked_against_the_line_of_its_own_program_and_no_other() {
        let release = Release::signed("official-systems");
        let exe = program(&release, b"abc");
        assert_eq!(check_as(&release, System::Mac, &exe), Ok(Some(Verdict::Verified)));
        // The list of the fixtures names the program inside the app and no other: the line of a Windows program is not looked for in its place, nor the Mac's for a Windows one.
        assert_eq!(check_as(&release, System::MacIntel, &exe), Ok(Some(Verdict::Verified)), "an Intel release has its own list, with the same name for its program");
        assert_eq!(check_as(&release, System::Windows, &exe), Ok(Some(Verdict::NotCovered)));
    }

    #[test]
    fn a_release_with_no_signature_gives_no_verdict_of_a_program_and_asks_for_nothing_else() {
        let release = Release::unsigned("official-unsigned");
        assert_eq!(check(&release, &program(&release, b"abc")), Ok(Some(Verdict::Unsigned)), "the alphas that are out carry no signature");
        assert_eq!(release.asked(true), ["SHA256SUMS.sig".to_string()], "one request, the 404 that says there is none");
        assert!(release.asked(false).is_empty());
        nothing_left(&release);
    }

    #[test]
    fn a_signature_that_does_not_hold_or_has_no_list_is_refused_and_never_taken_for_a_verdict_of_the_program() {
        let release = Release::signed("official-refused");
        let exe = program(&release, b"abc");
        // Made by another key than the build holds: the list is what a replaced release would carry, and it names the very checksum of the program.
        release.serve_list(DL_LIST, DL_LIST_SIG_BY_OTHER_KEY);
        assert_eq!(check(&release, &exe), Ok(Some(Verdict::Refused)));
        // The signature of one list laid over another.
        release.serve_list(DL_LIST, DL_LIST_WRONG_SUM_SIG);
        assert_eq!(check(&release, &exe), Ok(Some(Verdict::Refused)));
        // A signature with no list to hold it to.
        release.serve_list(DL_LIST, DL_LIST_SIG);
        release.only(&["SHA256SUMS.sig"]);
        assert_eq!(check(&release, &exe), Ok(Some(Verdict::Refused)));
        nothing_left(&release);
    }

    #[test]
    fn a_road_that_failed_is_no_verdict_and_the_asks_that_are_wrong_ask_nothing() {
        let release = Release::signed("official-road");
        let exe = program(&release, b"abc");
        release.put("head-sig", "HTTP/2 503 \r\n\r\n");
        assert!(matches!(check(&release, &exe), Err(Failure::Net(_))), "a 503 for the signature is not the 404 of a release that has none");
        nothing_left(&release);
        std::fs::remove_file(release.dir.join("head-sig")).unwrap();
        release.put("exit-list", "28");
        assert!(matches!(check(&release, &exe), Err(Failure::Net(_))), "the list did not come");
        nothing_left(&release);
        std::fs::remove_file(release.dir.join("exit-list")).unwrap();
        assert_eq!(check(&release, &exe), Ok(Some(Verdict::Verified)), "with the road back it is told");

        // A build that holds no key asks for nothing, and a version that is no name for a release is not put in an address.
        release.forget_calls();
        let keyless = Tools::new(release.curl.as_os_str());
        assert_eq!(official::check(&keyless, REPO, VERSION, System::Mac, &exe, &folder(&release)), Err(Failure::Refused));
        let tools = Tools { key: Some(&release.key), ..Tools::new(release.curl.as_os_str()) };
        for version in ["../9.9.9", "9.9.9/x", "", "nine"] {
            assert_eq!(official::check(&tools, REPO, version, System::Mac, &exe, &folder(&release)), Err(Failure::Refused), "{version:?}");
        }
        assert!(release.asked(true).is_empty() && release.asked(false).is_empty(), "nothing was asked: {:?}", release.asked(true));
    }

    #[test]
    fn a_second_window_at_the_same_check_asks_nothing_and_a_program_that_cannot_be_read_is_no_verdict() {
        let release = Release::signed("official-busy");
        let exe = program(&release, b"abc");
        let lock = download::take(&folder(&release)).unwrap().expect("the folder is free");
        assert_eq!(check(&release, &exe), Ok(None), "another window is at it");
        assert!(release.asked(true).is_empty(), "and nothing was asked");
        drop(lock);
        assert_eq!(check(&release, &exe), Ok(Some(Verdict::Verified)), "the lock was let go of");
        // The list names the program, the program is not there to be summed: the words of the disk, and no verdict.
        let gone = release.dir.join("gone");
        assert!(matches!(check(&release, &gone), Err(Failure::Unchecked(_))));
        nothing_left(&release);
    }
}
