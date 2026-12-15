//! The press of `Try again` on a Thread whose adapter could not be put in place (`forget_failure`) takes two files away from the folder of the adapters, which is in the person's own profile and may be on a share
//! that does not answer: a plain `remove_file` of a file there holds the press for half a minute. The press asks the folder for a blink and no more, and a question that is out for it is not asked a second time.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;

fn codex() -> Adapter {
    known().into_iter().find(|adapter| adapter.name == "codex").unwrap()
}

#[test]
fn try_again_leaves_a_folder_that_does_not_answer_alone_and_takes_the_files_away_at_the_next_press_where_it_does() {
    let folder = Scratch::new("adapters-forget-stuck");
    let w = Where { home: folder.create().to_path_buf(), path: OsString::new() };
    let adapter = codex();
    let stamps = [w.home.join("codex.failed"), w.home.join("codex.said")];
    for file in &stamps {
        fs::write(file, "1\n").unwrap();
    }
    // The folder holds the question that is asked of it, as a share that is gone does. The files are real and could be taken away at once: a press that takes them away all the same is the one that fails.
    let place = crate::stuck_disk::place_of(&forgetting(&adapter), &w.home);
    let release = crate::stuck_disk::hold_out(&place);
    let began = Instant::now();
    forget_failure(&w, &adapter);
    forget_failure(&w, &adapter);
    let took = began.elapsed();
    let left: Vec<bool> = stamps.iter().map(|file| file.exists()).collect();
    drop(release);
    crate::stuck_disk::until_back(&place);
    assert!(took < slack_for(Duration::from_secs(2)), "two presses took {took:?} while the folder did not answer");
    assert_eq!(left, [true, true], "the press left the folder that does not answer alone");
    // The folder answers again: the next press takes both away.
    forget_failure(&w, &adapter);
    assert!(stamps.iter().all(|file| !file.exists()), "{stamps:?}");
}

#[test]
fn try_again_takes_the_stamp_and_the_note_of_the_adapter_away_and_leaves_those_of_the_others() {
    let folder = Scratch::new("adapters-forget-both");
    let w = Where { home: folder.create().to_path_buf(), path: OsString::new() };
    let adapters = known();
    let (one, other) = (&adapters[0], &adapters[1]);
    for adapter in [one, other] {
        for kind in ["failed", "said"] {
            fs::write(pointer(&w.home, adapter.name, kind), "1\n").unwrap();
        }
    }
    forget_failure(&w, one);
    assert!(!pointer(&w.home, one.name, "failed").exists() && !pointer(&w.home, one.name, "said").exists(), "both of the adapter that was pressed are gone");
    assert!(pointer(&w.home, other.name, "failed").exists() && pointer(&w.home, other.name, "said").exists(), "those of another adapter are not touched");
}
