//! What follows a folder in a path (`inside_text`, which is `os_paths::inside` on Windows) when the path is a text that an agent wrote and that no disk holds:
//! the work is that of the folder's length and not the path's, and the answer is the one that the search of every separator gave. And which paths leave the disks of this computer (`is_far`).

use super::*;
use crate::testkit::mutate::{Rng, thread_cpu_time};
use std::time::Duration;

/// What `inside_text` was before its search was bounded: the key of the whole front at every separator of the path in turn, so that a path of a hundred thousand
/// separators was cut a hundred thousand times, each cut as long as the front (17 s for 100 KB of `/`, and about half an hour for a megabyte).
fn at_every_separator<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    let folder = place_key(folder);
    path.match_indices(['\\', '/']).find(|&(at, _)| place_key(&path[..=at]) == folder || place_key(&path[..at]) == folder).map(|(at, _)| &path[at + 1..])
}

/// Runs `work` and fails when it took two seconds of this thread's CPU time: what is asked of a text that no disk holds is a look at the first bytes of it, which is
/// a matter of microseconds. The bound is a DEADLINE that is a hang and not a stall (`wall_clock_bound_tests` refuses a bound of a few hundred milliseconds in a new
/// assertion, a machine that swaps can add that to any one run): the search that cut the path at every separator took 17 s for 100 KB of `/` and four times the
/// size took sixteen times as long, so the sizes from 64,000 units up (7 s and more) still fail it, and the words of the shape and the size say which one.
fn quick<T>(what: &str, work: impl FnOnce() -> T) -> T {
    let begun = thread_cpu_time();
    let out = work();
    let took = thread_cpu_time().saturating_sub(begun);
    assert!(took < Duration::from_secs(2), "{what} took {took:?} of CPU time");
    out
}

#[test]
fn a_path_of_many_separators_is_looked_at_in_the_time_of_a_short_one_whatever_its_length_and_is_not_inside_the_folder() {
    let folder = r"C:\Users\me\proj";
    // The shapes that the cut at each separator was longest for: only separators, and a name between each two of them (that is no part of the folder's).
    for (shape, unit) in [("only slashes", "/"), ("only backslashes", "\\"), ("a name and a slash", "a/"), ("a drive's name and a backslash", "C:\\")] {
        // Each size is four times the one before: the search that cut the path at every separator took sixteen times as long for it (17 s at 100,000 slashes).
        for units in [1_000, 4_000, 16_000, 64_000, 256_000] {
            let path = unit.repeat(units);
            quick(&format!("inside_text of {shape}, {} bytes", path.len()), || {
                assert_eq!(inside_text(&path, folder), None, "{shape}");
                // Windows says it through this one: `os_paths::inside` is `inside_text` there, and what a Unix does is as short.
                assert_eq!(crate::os_paths::inside(&path, folder), None, "{shape}");
            });
        }
    }
    // The root of a drive keeps its separator in its key, so a run of separators is the one text whose key grows with the run.
    for units in [4_000, 64_000, 256_000] {
        let path = "/".repeat(units);
        quick(&format!("inside_text of {units} slashes in the root of a drive"), || assert_eq!(inside_text(&path, r"C:\"), None));
    }
}

#[test]
fn a_path_that_is_long_after_the_folder_is_found_in_it_and_one_that_is_long_before_it_is_not() {
    let folder = r"c:\work\app";
    let tail = "x\\".repeat(100_000);
    let path = format!(r"C:\Work\App\{tail}");
    quick("inside_text of a long path under the folder", || {
        assert_eq!(inside_text(&path, folder), Some(tail.as_str()), "a long way under the folder is the way after it, whole");
    });
    // The same folder after more than it can be reached from: no front is it, whatever follows.
    let lost = format!("{}{folder}\\a.rs", "x\\".repeat(2_000));
    assert_eq!(inside_text(&lost, folder), None);
    assert_eq!(at_every_separator(&lost, folder), None);
    // A folder that is long itself is found by its own length: the last separator of it is as far as the search goes.
    let long = "dir/".repeat(500);
    let under = format!("{long}a.rs");
    assert_eq!(inside_text(&under, &long), Some("a.rs"));
    assert_eq!(inside_text(&under.to_uppercase(), &long), Some("A.RS"));
    assert_eq!(inside_text(&under, &long.replace('/', "\\")), Some("a.rs"), "the folder in the other kind of separator is the same place");
}

/// A report of a hook gives the folder and the path both, and each can be as long as the report is (a megabyte). The reach of the search is four times the key of the folder, so a folder that is long made the
/// search long however it was bounded: the key of each front was made, and each as long as the front (a second for 80 KB of each, and the square of it as they grow).
#[test]
fn a_folder_and_a_path_that_are_both_long_are_looked_at_in_the_time_of_their_length() {
    for units in [1_000, 4_000, 16_000, 64_000] {
        let folder = "a\\".repeat(units);
        let under = format!("{folder}tail\\x");
        quick(&format!("inside_text of a path under a folder, {units} names each"), || assert_eq!(inside_text(&under, &folder), Some("tail\\x")));
        // The names of another place, twice as many: no front of it is the folder, and the key of none is made to know it.
        let other = "b\\".repeat(units * 2);
        quick(&format!("inside_text of {} names of another place in a folder of {units}", units * 2), || assert_eq!(inside_text(&other, &folder), None));
        // A path that is as long as the folder and leaves it at its last name: the one front of the folder's length, and it is not the folder.
        let leaving = format!("{}b\\x", "a\\".repeat(units - 1));
        quick(&format!("inside_text of a path that leaves a folder of {units} names at the last"), || assert_eq!(inside_text(&leaving, &folder), None));
        // The same in the long spelling and in the other kind of separator, and with the folder in capitals: one place.
        let spelled = format!("//?/UNC/{}", under.replace('\\', "/").to_uppercase());
        let unc_folder = format!(r"\\{}", folder.to_uppercase());
        quick(&format!("inside_text of a path in the long spelling of a share, {units} names each"), || {
            assert_eq!(inside_text(&spelled, &unc_folder), Some("TAIL/X"));
        });
    }
    // The answers are those of the search of every separator, where that can be asked.
    let folder = "a\\".repeat(300);
    for path in [format!("{folder}tail\\x"), format!("{}b\\x", "a\\".repeat(299)), "b\\".repeat(600), format!("{}\\\\?\\UNC\\x", "a\\".repeat(150))] {
        assert_eq!(inside_text(&path, &folder), at_every_separator(&path, &folder), "{}", &path[path.len().saturating_sub(12)..]);
    }
}

/// The pieces that paths and folders are made of for the comparison: the names that make the key of a place unlike its text (capitals, the letters that change
/// the length of the text when they are made small, the sigma that has two small letters), the drive, the long spellings and every kind of separator.
const PIECES: [&str; 30] = [
    "a", "B", "work", "C:", "c:", "D:", "\\", "/", "\\", "/", "\\", "/", "\\\\?\\", "\\\\?\\UNC\\", "UNC", "?", ":", ".", "..", "\u{212a}", "k", "K", "\u{3a3}", "\u{3c3}", "\u{130}", "i",
    "\u{2126}", "\u{3c9}", " ", "\u{e9}",
];

fn drawn(rng: &mut Rng, most: usize) -> Vec<&'static str> {
    (0..rng.below(most + 1)).map(|_| PIECES[rng.below(PIECES.len())]).collect()
}

#[test]
fn the_bounded_search_gives_the_answer_of_the_search_of_every_separator_for_any_path_and_folder() {
    let mut rng = Rng::new(0x1ed_f01d);
    let (mut found, mut cases) = (0, 0);
    for round in 0..300_000 {
        let path_parts = drawn(&mut rng, 14);
        let path: String = path_parts.concat();
        // Half of the folders are the front of the path in other letters, so that the search has something to find; the others are drawn.
        let folder: String = if round % 2 == 0 {
            let front = path_parts[..rng.below(path_parts.len() + 1)].concat();
            match rng.below(4) {
                0 => front.to_uppercase(),
                1 => front.to_lowercase(),
                2 => format!("{front}\\"),
                _ => front.replace('\\', "/"),
            }
        } else {
            drawn(&mut rng, 6).concat()
        };
        let slow = at_every_separator(&path, &folder);
        assert_eq!(inside_text(&path, &folder), slow, "path {path:?} in folder {folder:?}");
        cases += 1;
        found += usize::from(slow.is_some());
    }
    assert!(found > cases / 20, "the comparison is of answers that are something: {found} of {cases}");
}

/// Which paths leave the disks of this computer (`is_far`): a share in its three spellings, and a device or a volume by its number; and no path with a drive, in the short spelling or the long one,
/// nor one with no drive at all. A Unix has no share and no device in a path, and says no to every one of them.
#[test]
fn a_share_and_a_device_are_far_and_a_drive_is_not() {
    let far = [
        r"\\host\share\a",
        "//host/share/a",
        r"\\HOST\Share",
        r"\\?\UNC\host\share\a",
        r"\\.\pipe\a",
        r"\\.\C:\a",
        r"\\?\GLOBALROOT\Device\a",
        r"\\?\Volume{0a1b2c3d-0000-0000-0000-100000000000}\a",
    ];
    for path in far {
        assert_eq!(is_far(Path::new(path)), cfg!(windows), "{path}");
    }
    for path in [r"C:\a", "c:/a", "C:", "C:a", r"\\?\C:\a", r"\a", r"a\b", "/a", "a", "", "src/a.rs"] {
        assert!(!is_far(Path::new(path)), "{path}");
    }
}

/// A share or a device is far from the folder of a Thread unless it is below it: a Thread that works on a share asks about the files of that share and of no other, and one that has no folder, or an empty one,
/// about none. A Unix has no share: nothing is far from anything.
#[test]
fn a_share_is_far_from_a_folder_that_is_not_on_it_and_is_not_far_from_one_that_is() {
    let share = Some(Path::new(r"\\server\share\proj"));
    let work = Some(Path::new(r"C:\work"));
    let cases = [
        (r"\\server\share\proj\a.rs", share, false),
        (r"\\SERVER\Share\proj\src\a.rs", share, false),
        ("//server/share/proj/a.rs", share, false),
        (r"\\server\share\proj", share, false),
        (r"\\server\share\other\a.rs", share, true),
        (r"\\server\share\projx\a.rs", share, true),
        (r"\\evil.example\share\a.rs", work, true),
        (r"\\evil.example\share\a.rs", None, true),
        (r"\\evil.example\share\a.rs", Some(Path::new("")), true),
        (r"\\.\pipe\a", work, true),
        (r"C:\work\a.rs", None, false),
        (r"C:\work\a.rs", share, false),
    ];
    for (path, base, far) in cases {
        assert_eq!(is_far_from(Path::new(path), base), far && cfg!(windows), "{path} from {base:?}");
    }
}
