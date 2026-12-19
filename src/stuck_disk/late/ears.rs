//! Who is told when a place says something late. A drawing that waited a moment for a folder and went on is drawn again when the folder has said what it has (`late_answers` counts it), and it
//! cannot look at that count forever: a Thread that is idle is no frame, and a share that answers after the last look that a timer made would show its answer at the next key. So the drawing
//! gives the shelf a wake (`hear_late`), and the thread of the disk that keeps a late answer calls it, with no lock held, the moment the count has changed.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

/// What a drawing gives the shelf to be told by: it is called on a thread of the disk, so it sends a message and does no more.
type Wake = Arc<dyn Fn() + Send + Sync + 'static>;

#[derive(Default)]
struct Ears {
    next: u64,
    /// For each place, who hears it: a number for the one that is let go, and its wake.
    of: HashMap<PathBuf, Vec<(u64, Wake)>>,
}

fn ears() -> MutexGuard<'static, Ears> {
    static EARS: OnceLock<Mutex<Ears>> = OnceLock::new();
    EARS.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

/// The places that a wake listens to, until this is let go.
pub struct Hearing(Vec<(PathBuf, u64)>);

impl Drop for Hearing {
    fn drop(&mut self) {
        let mut ears = ears();
        for (place, id) in &self.0 {
            if let Some(heard) = ears.of.get_mut(place) {
                heard.retain(|(taken, _)| taken != id);
                if heard.is_empty() {
                    ears.of.remove(place);
                }
            }
        }
    }
}

/// Has `wake` called each time that the look of `kind` at one of the `places` (its kind and its folder) keeps an answer after the look that asked it had gone on, once `late_answers` has counted it. A
/// drawing that listens sets the ear BEFORE it reads the count, so that an answer that comes between the two is heard by one of them. It goes on until the returned ear is let go; a place that is named
/// twice is one ear. `wake` runs on the thread that asked the disk, and must wait for nothing: a window sends a message to its own thread.
pub fn hear_late(places: &[(&str, PathBuf)], wake: impl Fn() + Send + Sync + 'static) -> Hearing {
    let wake: Wake = Arc::new(wake);
    let mut ears = ears();
    let mut held: Vec<(PathBuf, u64)> = Vec::with_capacity(places.len());
    for (kind, folder) in places {
        let place = super::super::place_of(kind, folder);
        if held.iter().any(|(taken, _)| *taken == place) {
            continue;
        }
        ears.next += 1;
        let id = ears.next;
        ears.of.entry(place.clone()).or_default().push((id, wake.clone()));
        held.push((place, id));
    }
    Hearing(held)
}

/// Tells those who hear `place` that it has kept something late. The wakes are taken under the lock and called after it, so that one that is let go while it is called is no deadlock.
pub(super) fn tell_ears(place: &Path) {
    let wakes: Vec<Wake> = ears().of.get(place).map(|heard| heard.iter().map(|(_, wake)| wake.clone()).collect()).unwrap_or_default();
    for wake in wakes {
        wake();
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn a_folder(name: &str) -> PathBuf {
        crate::testkit::scratch::fresh(name)
    }

    /// A wake that counts how many times it was called.
    fn counting() -> (Arc<AtomicUsize>, impl Fn() + Send + Sync + 'static) {
        let calls = Arc::new(AtomicUsize::new(0));
        let counted = calls.clone();
        (calls, move || {
            counted.fetch_add(1, Ordering::SeqCst);
        })
    }

    #[test]
    fn an_answer_that_a_place_keeps_late_is_told_to_those_who_hear_it_and_to_no_one_of_another_place() {
        let (here, there) = (a_folder("ears-here"), a_folder("ears-there"));
        let (heard, wake) = counting();
        let (other, other_wake) = counting();
        let _ear = hear_late(&[("ears", here.clone())], wake);
        let _other_ear = hear_late(&[("ears", there.clone())], other_wake);
        let began = Instant::now();
        keep(&place_of("ears", &here), began, vec![(here.join("a.rs"), true)], true);
        assert_eq!(heard.load(Ordering::SeqCst), 1, "the place said something late, and its ear was told once");
        assert_eq!(other.load(Ordering::SeqCst), 0, "and the ear of the other folder was told nothing");
        assert_eq!(late_answers("ears", &here), 1, "the count has changed by the time that the ear is told");
    }

    #[test]
    fn the_count_that_an_ear_is_told_of_is_already_there_when_it_is_called() {
        let folder = a_folder("ears-count");
        let seen = Arc::new(AtomicUsize::new(usize::MAX));
        let reads = seen.clone();
        let at = folder.clone();
        let _ear = hear_late(&[("ears-count", folder.clone())], move || {
            reads.store(late_answers("ears-count", &at) as usize, Ordering::SeqCst);
        });
        keep(&place_of("ears-count", &folder), Instant::now(), vec![(folder.join("a.rs"), true)], true);
        assert_eq!(seen.load(Ordering::SeqCst), 1, "a wake that reads the count finds the answer in it, and the lock of the shelf is not held while it runs");
    }

    #[test]
    fn an_answer_that_came_in_time_tells_no_one() {
        let folder = a_folder("ears-in-time");
        let (heard, wake) = counting();
        let _ear = hear_late(&[("ears", folder.clone())], wake);
        keep(&place_of("ears", &folder), Instant::now(), vec![(folder.join("a.rs"), true)], false);
        assert_eq!(heard.load(Ordering::SeqCst), 0, "a look that waited for it has drawn what it said: nothing is to be drawn again");
    }

    #[test]
    fn an_ear_that_is_let_go_is_told_nothing_more_and_leaves_nothing_behind() {
        let folder = a_folder("ears-let-go");
        let place = place_of("ears", &folder);
        let (heard, wake) = counting();
        let ear = hear_late(&[("ears", folder.clone()), ("ears", folder.clone())], wake);
        assert_eq!(super::ears().of.get(&place).map(Vec::len), Some(1), "a place that is named twice is one ear");
        keep(&place, Instant::now(), vec![(folder.join("a.rs"), true)], true);
        assert_eq!(heard.load(Ordering::SeqCst), 1);
        drop(ear);
        assert!(!super::ears().of.contains_key(&place), "the place has no one who hears it, and no entry");
        keep(&place, Instant::now(), vec![(folder.join("b.rs"), true)], true);
        assert_eq!(heard.load(Ordering::SeqCst), 1, "an ear that was let go is not told");
    }

    #[test]
    fn two_ears_on_one_place_are_told_each_and_one_that_is_let_go_leaves_the_other() {
        let folder = a_folder("ears-two");
        let place = place_of("ears", &folder);
        let (first, first_wake) = counting();
        let (second, second_wake) = counting();
        let one = hear_late(&[("ears", folder.clone())], first_wake);
        let _two = hear_late(&[("ears", folder.clone())], second_wake);
        keep(&place, Instant::now(), vec![(folder.join("a.rs"), true)], true);
        drop(one);
        keep(&place, Instant::now(), vec![(folder.join("b.rs"), true)], true);
        assert_eq!((first.load(Ordering::SeqCst), second.load(Ordering::SeqCst)), (1, 2));
    }

    #[test]
    fn a_newer_message_turned_away_while_an_older_question_was_out_goes_in_the_next_question_and_no_path_is_asked_that_no_look_named() {
        let folder = a_folder("ears-newer");
        let (older, newer) = (folder.join("older.rs"), folder.join("newer.rs"));
        std::fs::write(&older, "x").unwrap();
        std::fs::write(&newer, "x").unwrap();
        let (heard, wake) = counting();
        let _ear = hear_late(&[("ears-newer", folder.clone())], wake);
        QUICK_HERE.with(|quick| quick.set(Duration::from_millis(20)));
        let held = held_disk("ears-newer", &folder);
        let asked = || ASKED_LATE_HERE.with(std::cell::Cell::get);
        assert_eq!(files_among("ears-newer", &[(folder.clone(), vec![older.clone()])], Path::is_file), vec![vec![None]], "the older message names a file and the share does not say in the moment");
        let out = asked();
        assert_eq!(files_among("ears-newer", &[(folder.clone(), vec![newer.clone()])], Path::is_file), vec![vec![None]], "the newer message names another, and the question that is out turns it away");
        assert_eq!(asked(), out, "a share that is out is asked nothing more");
        held.let_go();
        until_said("ears-newer", &folder, 1);
        assert_eq!(heard.load(Ordering::SeqCst), 1, "the answer for the older message came late, and its ear was told once");
        assert_eq!(said_of("ears-newer", &folder), vec![older.clone()], "and it is all that the share has said: the newer file was not asked about yet");
        QUICK_HERE.with(|quick| quick.set(crate::testkit::slack_for(Duration::from_secs(2))));
        assert_eq!(files_among("ears-newer", &[(folder.clone(), vec![newer.clone()])], Path::is_file), vec![vec![Some(true)]], "the next look asks for what was turned away, and the share is well now");
        assert_eq!(asked(), out + 1, "in one question");
        assert_eq!(said_of("ears-newer", &folder), vec![newer, older], "the share was asked about the two files that the looks named, and no other path");
        assert_eq!(heard.load(Ordering::SeqCst), 1, "an answer that is in time tells no one");
    }

    #[test]
    fn a_folder_that_answers_after_the_look_has_gone_on_tells_its_ear_from_the_thread_of_the_disk_and_no_look_is_waited_for() {
        let folder = a_folder("ears-slow");
        let file = std::fs::write(folder.join("a.rs"), "x").map(|()| folder.join("a.rs")).unwrap();
        let (heard, wake) = counting();
        let _ear = hear_late(&[("ears-slow", folder.clone())], wake);
        QUICK_HERE.with(|quick| quick.set(Duration::from_millis(20)));
        let held = held_disk("ears-slow", &folder);
        let began = Instant::now();
        let told = files_among("ears-slow", &[(folder.clone(), vec![file.clone()])], Path::is_file);
        assert_eq!(told, vec![vec![None]], "the share has not answered in the moment");
        assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_millis(500), Duration::from_secs(2)), "the look went on without it");
        assert_eq!(heard.load(Ordering::SeqCst), 0, "nothing has been said yet");
        held.let_go();
        until_said("ears-slow", &folder, 1);
        assert_eq!(heard.load(Ordering::SeqCst), 1, "the share said it long after the look, and the ear was told, with no look to find it");
        assert_eq!(files_among("ears-slow", &[(folder.clone(), vec![file])], Path::is_file), vec![vec![Some(true)]], "and what it said is what the next look is told");
    }
}
