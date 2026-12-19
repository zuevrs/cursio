//! What a kept answer is believed by when the clock that stamped it was not the right one (`catalogue_versions.rs`). The words of the file are made up here
//! for a file of the test's own, and no program is run.

use super::*;
use crate::testkit::scratch;

/// The file as `save` writes it, for `program` as it is now, said to have been asked at `asked_at`.
fn written_for(program: &Path, version: &str, asked_at: u64) -> String {
    let meta = std::fs::metadata(program).unwrap();
    let changed = meta.modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    // An answer is filed under the place of the program as `os_fs::place_text` spells it: the place itself on a Unix, and on a PC the one spelling that every case and separator of it has.
    let (key, said) = (serde_json::to_string(&crate::os_fs::place_text(program)).unwrap(), serde_json::to_string(version).unwrap());
    format!("{{\"programs\":{{{key}:{{\"size\":{},\"changed\":{changed},\"asked_at\":{asked_at},\"version\":{said}}}}}}}", meta.len())
}

/// What a Cursio that has just read `file` says of `program`, and how many times it had to ask the program (the program says `pi 1.0`).
fn wanted(file: &Path, program: &Path) -> (Option<String>, usize) {
    let (kept, mut asked) = (Versions::open(file), 0);
    let said = kept.version_of(program, || {
        asked += 1;
        Some("pi 1.0".to_string())
    });
    (said, asked)
}

#[test]
fn an_answer_that_a_clock_that_was_ahead_stamped_is_asked_again_and_not_believed_until_the_clock_catches_up() {
    let dir = scratch::fresh("versions-clock-ahead");
    let (program, file) = (dir.join("pi"), dir.join("versions.json"));
    std::fs::write(&program, "a program").unwrap();
    let now = seconds_now();
    // What a shim does: the program under it is another one, and the file that says its name is the same one. An answer is believed for a day.
    std::fs::write(&file, written_for(&program, "pi 0.1", now - 60)).unwrap();
    assert_eq!(wanted(&file, &program), (Some("pi 0.1".to_string()), 0), "an answer from a minute ago is the answer");
    // An answer that says it was asked after now was stamped by a clock that was ahead and has been put right since: it is not a day old by any count
    // that the clock now gives, and believing it would be believing it for as long as the clock takes to catch up, which may be years.
    for ahead in [60, 10 * 24 * 60 * 60, 400 * 365 * 24 * 60 * 60, u64::MAX - now] {
        std::fs::write(&file, written_for(&program, "pi 0.1", now + ahead)).unwrap();
        assert_eq!(wanted(&file, &program), (Some("pi 1.0".to_string()), 1), "an answer stamped {ahead} seconds from now is asked again");
    }
    // What it says then is kept like any answer: the next list does not ask.
    let kept = Versions::open(&file);
    assert_eq!(kept.version_of(&program, || Some("pi 1.0".to_string())).as_deref(), Some("pi 1.0"));
    kept.save();
    assert_eq!(wanted(&file, &program), (Some("pi 1.0".to_string()), 0), "what was asked again is kept");
}

#[test]
fn an_answer_is_believed_for_a_day_by_the_clock_and_is_asked_again_after_it() {
    let dir = scratch::fresh("versions-a-day");
    let (program, file) = (dir.join("pi"), dir.join("versions.json"));
    std::fs::write(&program, "a program").unwrap();
    let (now, day) = (seconds_now(), 24 * 60 * 60);
    // A minute either side of the day: the time that the test takes is not what is tried.
    for (age, asks) in [(60, 0), (day - 60, 0), (day + 60, 1), (25 * 60 * 60, 1), (400 * day, 1), (now, 1)] {
        std::fs::write(&file, written_for(&program, "pi 0.1", now - age)).unwrap();
        let (said, asked) = wanted(&file, &program);
        assert_eq!(asked, asks, "an answer {age} seconds old");
        assert_eq!(said.as_deref(), Some(if asks == 0 { "pi 0.1" } else { "pi 1.0" }), "an answer {age} seconds old");
    }
}
