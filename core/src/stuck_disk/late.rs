//! What a look that comes at every frame learns from a folder that is slow and not silent. `within` gives a folder a blink and lets go of it: the answer that comes after that is thrown away,
//! and a share that answers in a tenth of a second was asked again at the next frame, waited for again, and never told a thing. The look that the Thread makes of the files that it draws (the chips
//! of the files it offers, the chips of the files that its answers name) is `files_among`: every folder it asks is asked together and ALL of them are waited for until one moment (`quick`),
//! however many they are. What a folder says after that moment is kept, and the look that comes next has it: while it is fresh nothing is asked, and when it is old it is told as the folder said
//! it while the folder is asked again, so that what is drawn does not go back and forth with the disk. What was turned away, or did not answer in time, goes in the next question to the same
//! folder, so that an answer that names twenty files is two round trips to a slow share and not twenty.
//!
//! A folder that is well is asked at every look and is never shown as it was: an answer that came in time is told, and kept only for the look that finds the folder out or silent, to be told as it
//! was said while the folder is not heard (a chip that was drawn is not code for the time a share takes to answer, and is not a chip again when it has).
//!
//! The words of an answer are read one file after the other, and a folder that answers each of them a little late (a share across a slow line) is no folder that is out: every look is in time, and twenty
//! of them are twenty times that. So the looks at one folder are waited for one moment in all, in every `BURST_SPAN` (`left_to_wait`): the looks after that are told what is kept and go on, and the
//! answers they did not wait for are kept when they come.

use super::*;

mod ears;
pub use ears::{Hearing, hear_late};

/// How long the look at the files that the Thread draws waits for the folders it asks, all of them together: a sixth of a blink (`PATIENCE`). It comes at every frame and at every
/// parse of the words of an answer, and a disk that is well answers in a small part of it.
pub const PATIENCE_QUICK: Duration = Duration::from_millis(16);

/// How long what a folder said, after the look that asked it had gone on, is told as it is without asking the folder again.
const KEPT_FRESH: Duration = Duration::from_secs(2);

/// How long what a folder said is told while it is asked again, when it does not answer in time: after that it is not known.
const KEPT_STALE: Duration = Duration::from_secs(120);

/// How many answers are kept at the most, over all places.
const KEPT_MOST: usize = 512;

/// How many paths are held for the next question of a place at the most.
const WANTED_MOST: usize = 48;

/// How many places have a count of late answers and a list of what is wanted of them, at the most.
const PLACES_MOST: usize = 128;

/// The span in which the looks at one folder are waited for `quick` in all (`left_to_wait`): longer than a frame, so that the looks of one frame and of the frames that follow it are one burst, and short
/// enough for a folder that is well to have its whole moment again at the next burst.
const BURST_SPAN: Duration = Duration::from_millis(100);

/// What a folder said of a path, and when.
struct Said {
    there: bool,
    /// When the question that this answers was handed over: of two answers for one path, the one that was asked later is the newer, whichever of them came back last.
    asked: Instant,
    /// When it came back.
    came: Instant,
    /// Whether it came after the look that asked it had gone on. Only such an answer is told in the place of a question while it is fresh; one that came in time is told, when the folder is not
    /// heard, as the last it said, and the folder is asked at every look.
    late: bool,
}

/// How long the looks at a place have waited for it since a burst of looks began.
struct Burst {
    began: Instant,
    spent: Duration,
}

#[derive(Default)]
struct Shelf {
    /// What places said after the look that asked them had gone on, for each path.
    said: HashMap<PathBuf, HashMap<PathBuf, Said>>,
    /// The paths that a place was asked about and did not answer in time, or was turned away for: its next question carries them too.
    wanted: HashMap<PathBuf, Vec<PathBuf>>,
    /// How many times each place has said something late: what a drawing that depends on it reads, to know that it is to be drawn again.
    late: HashMap<PathBuf, u64>,
    /// How long the looks at each place have waited for it in the burst that is on (`left_to_wait`).
    bursts: HashMap<PathBuf, Burst>,
}

fn shelf() -> MutexGuard<'static, Shelf> {
    static SHELF: OnceLock<Mutex<Shelf>> = OnceLock::new();
    SHELF.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

/// How long the look waits for all the folders it asks: `PATIENCE_QUICK`. A test waits longer, because a thread that is late on a busy machine is no folder that is slow; the stand-in for
/// a slow folder is `slow_disk`, and a test that holds the wait to a time sets it (`QUICK_HERE`).
pub fn quick() -> Duration {
    #[cfg(any(test, test_support))]
    {
        QUICK_HERE.with(std::cell::Cell::get)
    }
    #[cfg(not(any(test, test_support)))]
    {
        PATIENCE_QUICK
    }
}

/// How long an answer that came late is told without asking again.
fn fresh() -> Duration {
    #[cfg(any(test, test_support))]
    {
        FRESH_HERE.with(std::cell::Cell::get)
    }
    #[cfg(not(any(test, test_support)))]
    {
        KEPT_FRESH
    }
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How long a look waits for all its folders on the thread that runs a test (`quick`).
    pub static QUICK_HERE: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::from_secs(5)) };
    /// How long an answer that came late is told without asking again, on the thread that runs a test (`fresh`).
    pub static FRESH_HERE: std::cell::Cell<Duration> = const { std::cell::Cell::new(KEPT_FRESH) };
    /// How long the looks of this module (`look_among`) have waited for folders on the thread that runs a test, in all: what the files that a Thread names cost the thread that draws it, with none of
    /// the other looks that the Thread makes at the same folder (`WAITED_HERE` has those too).
    pub static WAITED_LATE_HERE: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
    /// How many questions the looks of this module have handed to a thread on the thread that runs a test: a look that was turned away because one was out is none.
    pub static ASKED_LATE_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Keeps what `place` said of the paths of the question that was handed over at `asked`: after the look that asked it had gone on (`late`), or in time. An answer of a question that was asked before the
/// one that is kept already is a stale reply: it is let go, whichever came back last.
fn keep(place: &Path, asked: Instant, answers: Vec<(PathBuf, bool)>, late: bool) {
    let mut guard = shelf();
    let state = &mut *guard;
    let came = Instant::now();
    let told: Vec<PathBuf> = answers.iter().map(|(path, _)| path.clone()).collect();
    let kept = state.said.entry(place.to_path_buf()).or_default();
    for (path, there) in answers {
        if kept.get(&path).is_some_and(|older| older.asked > asked) {
            continue;
        }
        kept.insert(path, Said { there, asked, came, late });
    }
    if let Some(wanted) = state.wanted.get_mut(place) {
        wanted.retain(|path| !told.contains(path));
    }
    if state.said.values().map(HashMap::len).sum::<usize>() > KEPT_MOST {
        state.said.values_mut().for_each(|paths| paths.retain(|_, said| said.came.elapsed() < KEPT_STALE));
        state.said.retain(|_, paths| !paths.is_empty());
        if state.said.values().map(HashMap::len).sum::<usize>() > KEPT_MOST {
            state.said.clear();
        }
    }
    if late {
        if state.late.len() >= PLACES_MOST && !state.late.contains_key(place) {
            state.late.clear();
        }
        *state.late.entry(place.to_path_buf()).or_insert(0) += 1;
    }
    drop(guard);
    // Those who draw what the place says are told once the count is there and the shelf is free: a drawing that is idle has no frame to find it (`hear_late`).
    if late {
        ears::tell_ears(place);
    }
}

/// What `place` last said of `path`, how long ago it came back, and whether it came late; none when it said nothing or it is too old to be told.
fn recall(place: &Path, path: &Path) -> Option<(bool, Duration, bool)> {
    let state = shelf();
    let said = state.said.get(place)?.get(path)?;
    let age = said.came.elapsed();
    (age < KEPT_STALE).then_some((said.there, age, said.late))
}

/// What the looks at `place` may still wait for it in the burst that is on: `quick` in all in every `BURST_SPAN`, however many looks there are. A folder that answers each look a little late is in time for
/// every one of them, and a message that names twenty files makes twenty looks, one after the other.
fn left_to_wait(place: &Path) -> Duration {
    let state = shelf();
    match state.bursts.get(place) {
        Some(burst) if burst.began.elapsed() < BURST_SPAN => quick().saturating_sub(burst.spent),
        _ => quick(),
    }
}

/// Notes that a look has waited `spent` for `place` (`left_to_wait`), in the burst that is on or in one that begins with it.
fn waited_for(place: &Path, spent: Duration) {
    let mut guard = shelf();
    let state = &mut *guard;
    if state.bursts.len() >= PLACES_MOST && !state.bursts.contains_key(place) {
        state.bursts.clear();
    }
    let now = Instant::now();
    let burst = state.bursts.entry(place.to_path_buf()).or_insert(Burst { began: now, spent: Duration::ZERO });
    if burst.began.elapsed() >= BURST_SPAN {
        *burst = Burst { began: now, spent: Duration::ZERO };
    }
    burst.spent += spent;
}

/// Holds `paths` for the next question of `place`: the look that asked about them did not hear of them in time, or was turned away.
fn want(place: &Path, paths: &[PathBuf]) {
    let mut guard = shelf();
    let state = &mut *guard;
    if state.wanted.len() >= PLACES_MOST && !state.wanted.contains_key(place) {
        state.wanted.clear();
    }
    let wanted = state.wanted.entry(place.to_path_buf()).or_default();
    for path in paths {
        if !wanted.contains(path) {
            wanted.push(path.clone());
        }
    }
    if wanted.len() > WANTED_MOST {
        let over = wanted.len() - WANTED_MOST;
        wanted.drain(..over);
    }
}

/// What is held for the next question of `place`.
fn wanted_of(place: &Path) -> Vec<PathBuf> {
    shelf().wanted.get(place).cloned().unwrap_or_default()
}

/// What a look keeps of what a folder says, to tell it while the folder is not heard.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keeps {
    /// What it said after the look had gone on: a look that is not to show what is no more there (the files that the field offers, which a press puts along with the message).
    Late,
    /// What it said last, in time or late: a look that has drawn what is there must not draw it back and forth with the disk (the chips of the files that an answer names).
    Last,
}

/// Whether each path of each group is a file, as the folder of the group says it, for the look of `kind`: `groups` are the places of a look (a folder and what is asked of it), and the answer is one
/// for each path of each group, in their order. Every group is one question, and the questions are all handed over before any is waited for, and all waited for until the one moment of `quick`, which the
/// looks that follow at the same folder share (`left_to_wait`).
/// None for a path whose folder said nothing in that time and said nothing late before it, which is not known to be a file; and, in the place of an answer that is not in time, what the folder last
/// said late (`KEPT_STALE`), while it is asked again. What was said late and is fresh is told without a question.
pub fn files_among(kind: &str, groups: &[(PathBuf, Vec<PathBuf>)], read: fn(&Path) -> bool) -> Vec<Vec<Option<bool>>> {
    look_among(kind, groups, read, Keeps::Late)
}

/// `files_among`, and in the place of an answer that is not in time what the folder last said, in time or late, within `KEPT_STALE`: for the look of what was drawn already.
pub fn files_among_as_last_said(kind: &str, groups: &[(PathBuf, Vec<PathBuf>)], read: fn(&Path) -> bool) -> Vec<Vec<Option<bool>>> {
    look_among(kind, groups, read, Keeps::Last)
}

fn look_among(kind: &str, groups: &[(PathBuf, Vec<PathBuf>)], read: fn(&Path) -> bool, keeps: Keeps) -> Vec<Vec<Option<bool>>> {
    let mut told: Vec<Vec<Option<bool>>> = groups.iter().map(|(_, paths)| vec![None; paths.len()]).collect();
    let mut waiting = Vec::new();
    for (at, (folder, paths)) in groups.iter().enumerate() {
        let place = place_of(kind, folder);
        let mut to_ask: Vec<PathBuf> = Vec::new();
        for (ix, path) in paths.iter().enumerate() {
            match recall(&place, path) {
                Some((there, age, true)) if age < fresh() => told[at][ix] = Some(there),
                kept => {
                    told[at][ix] = kept.filter(|(.., late)| *late || keeps == Keeps::Last).map(|(there, ..)| there);
                    if !to_ask.contains(path) {
                        to_ask.push(path.clone());
                    }
                }
            }
        }
        if to_ask.is_empty() {
            continue;
        }
        let mut asked = to_ask.clone();
        asked.extend(wanted_of(&place).into_iter().filter(|path| !to_ask.contains(path)));
        let (owner, began) = (place.clone(), Instant::now());
        // A test that holds a disk of its own on this thread has what is asked answered there and written down, and the system is asked of none (`testkit::fake_disk`).
        #[cfg(any(test, test_support))]
        let stand_in = crate::testkit::fake_disk::here();
        let hear = begin(
            &place,
            move || {
                asked
                    .iter()
                    .map(|path| {
                        #[cfg(any(test, test_support))]
                        let there = stand_in.as_ref().map_or_else(|| read(path), |stand_in| stand_in.is_file(path));
                        #[cfg(not(any(test, test_support)))]
                        let there = read(path);
                        (path.clone(), there)
                    })
                    .collect::<Vec<_>>()
            },
            move |said| keep(&owner, began, said, true),
        );
        match hear {
            Some(hear) => {
                #[cfg(any(test, test_support))]
                ASKED_LATE_HERE.with(|asked| asked.set(asked.get() + 1));
                waiting.push((at, place, began, to_ask, hear));
            }
            None => want(&place, &to_ask),
        }
    }
    // Every folder is waited for until the one moment that the looks at it have left (`left_to_wait`), counted from here: the folders are waited for together, and not one after the other.
    let start = Instant::now();
    for (at, place, began, to_ask, hear) in waiting {
        let from = Instant::now();
        let heard = hear.wait((start + left_to_wait(&place)).saturating_duration_since(from));
        waited_for(&place, from.elapsed());
        #[cfg(any(test, test_support))]
        WAITED_LATE_HERE.with(|waited| waited.set(waited.get() + from.elapsed()));
        let Some(said) = heard else {
            want(&place, &to_ask);
            continue;
        };
        // What was asked for the look is told, and kept as what the folder last said (a look that keeps what came late only does not tell it, and it takes the place of what the folder said late
        // before); what was held from the looks before it was asked in the same breath, and no one is waiting for it now: it is kept, as if it had come late, for the look that asks about it.
        let (own, others): (Vec<_>, Vec<_>) = said.into_iter().partition(|(path, _)| to_ask.contains(path));
        for (path, there) in &own {
            for (ix, asked) in groups[at].1.iter().enumerate() {
                if asked == path {
                    told[at][ix] = Some(*there);
                }
            }
        }
        keep(&place, began, own, false);
        if !others.is_empty() {
            keep(&place, began, others, true);
        }
    }
    told
}

/// Whether a question of the look of `kind` is out for `folder` and has not come back: what the window that draws the look waits for, to draw it again when it has.
pub fn is_out(kind: &str, folder: &Path) -> bool {
    out().contains_key(&place_of(kind, folder))
}

/// How many times the look of `kind` at `folder` has been told something late: it changes when there is more to draw than there was.
pub fn late_answers(kind: &str, folder: &Path) -> u64 {
    shelf().late.get(&place_of(kind, folder)).copied().unwrap_or(0)
}

/// The paths that the look of `kind` at `folder` was asked about and has an answer for, in order: a test reads it to say that the disk was asked about no path that nothing names.
#[cfg(any(test, test_support))]
pub fn said_of(kind: &str, folder: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = shelf().said.get(&place_of(kind, folder)).map(|said| said.keys().cloned().collect()).unwrap_or_default();
    paths.sort();
    paths
}

/// How a folder of a test holds back what it says.
#[cfg(any(test, test_support))]
#[derive(Clone)]
enum Slow {
    /// Every question takes this long (`slow_disk`).
    For(Duration),
    /// Every question waits until the flag is set (`held_disk`).
    Until(Arc<AtomicBool>),
}

#[cfg(any(test, test_support))]
fn slow_places() -> MutexGuard<'static, Vec<(PathBuf, Slow)>> {
    static SLOW: OnceLock<Mutex<Vec<(PathBuf, Slow)>>> = OnceLock::new();
    SLOW.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

/// The stand-in for a folder on a share that answers, late: every question under `folder` takes `delay` to come back, and the question is out for its place all that time. The folder itself is a
/// real one that could be read at once, so a look that waited for the answer is the one that is held.
#[cfg(any(test, test_support))]
pub fn slow_disk(folder: &Path, delay: Duration) -> SlowDisk {
    slow_places().push((folder.to_path_buf(), Slow::For(delay)));
    SlowDisk(folder.to_path_buf())
}

/// A folder that is slow (`slow_disk`) until this is dropped.
#[cfg(any(test, test_support))]
pub struct SlowDisk(PathBuf);

#[cfg(any(test, test_support))]
impl Drop for SlowDisk {
    fn drop(&mut self) {
        slow_places().retain(|(folder, _)| *folder != self.0);
    }
}

/// The stand-in for a share that answers when the test says so, and not after a time that a clock can be set against: every question of the look of `kind` at `folder` is read at once and then held until
/// `let_go`, however long the test takes to get there (the clock of a window test is a made one, and a share that answers in two seconds is no way to be later than half a minute of it). Only that look is
/// held: the other looks that a frame makes at the same folder (its rules, its repository) wait for a folder of a test as long as a test waits, and they are no work of the links.
#[cfg(any(test, test_support))]
pub fn held_disk(kind: &str, folder: &Path) -> HeldDisk {
    let open = Arc::new(AtomicBool::new(false));
    let place = place_of(kind, folder);
    slow_places().push((place.clone(), Slow::Until(open.clone())));
    HeldDisk { place, open }
}

/// A look at a folder that holds what it says (`held_disk`) until `let_go` or until this is dropped.
#[cfg(any(test, test_support))]
pub struct HeldDisk {
    place: PathBuf,
    open: Arc<AtomicBool>,
}

#[cfg(any(test, test_support))]
impl HeldDisk {
    /// The share says what it has: the questions that wait for it go on, and the look is as well as any other from now.
    pub fn let_go(&self) {
        self.open.store(true, Ordering::SeqCst);
        slow_places().retain(|(place, _)| *place != self.place);
    }
}

#[cfg(any(test, test_support))]
impl Drop for HeldDisk {
    fn drop(&mut self) {
        self.let_go();
    }
}

/// How long a question that a test holds (`held_disk`) waits for its folder to be let go at the most: a test that fails before it lets the folder go leaves no thread that waits for ever.
#[cfg(any(test, test_support))]
const HELD_AT_MOST: Duration = Duration::from_secs(60);

/// Where a question of a test is held back by a slow folder: after it has read what it was asked and before it is let go.
#[cfg(any(test, test_support))]
pub(super) fn slowed(place: &Path) {
    let slow = slow_places().iter().find(|(folder, _)| place.starts_with(folder)).map(|(_, slow)| slow.clone());
    match slow {
        Some(Slow::For(delay)) => std::thread::sleep(delay),
        Some(Slow::Until(open)) => {
            let until = Instant::now() + HELD_AT_MOST;
            while !open.load(Ordering::SeqCst) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        None => {}
    }
}

/// Waits, for at most ten seconds (longer on a slow runner), until the place of `kind` at `folder` has said something late `count` times and nothing is out for it: nothing is asked for it.
#[cfg(any(test, test_support))]
pub fn until_said(kind: &str, folder: &Path, count: u64) {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while (late_answers(kind, folder) < count || is_out(kind, folder)) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_folder(name: &str) -> PathBuf {
        crate::testkit::scratch::fresh(name)
    }

    fn a_file_in(folder: &Path, name: &str) -> PathBuf {
        let file = folder.join(name);
        std::fs::write(&file, "x").unwrap();
        file
    }

    fn quick_for(time: Duration) {
        QUICK_HERE.with(|quick| quick.set(time));
    }

    fn asked_so_far() -> usize {
        ASKED_HERE.with(std::cell::Cell::get)
    }

    #[test]
    fn a_look_at_many_slow_folders_waits_one_moment_for_all_of_them_and_not_one_for_each() {
        let moment = Duration::from_millis(40);
        quick_for(moment);
        let folders: Vec<PathBuf> = (0..12).map(|n| a_folder(&format!("late-together-{n}"))).collect();
        let slow: Vec<SlowDisk> = folders.iter().map(|folder| slow_disk(folder, Duration::from_millis(800))).collect();
        let groups: Vec<(PathBuf, Vec<PathBuf>)> = folders.iter().map(|folder| (folder.clone(), vec![a_file_in(folder, "a.rs")])).collect();
        let began = Instant::now();
        let told = files_among("late-together", &groups, Path::is_file);
        let took = began.elapsed();
        assert!(told.iter().all(|group| group == &[None]), "no folder had answered yet, and none was known to hold the file: {told:?}");
        assert!(
            took < crate::testkit::slack_below(moment * 6, moment * 12),
            "twelve folders were waited for one after the other ({took:?} for a moment of {moment:?}): a look waits for all of them until the one moment"
        );
        for folder in &folders {
            until_said("late-together", folder, 1);
        }
        drop(slow);
        let before = asked_so_far();
        let again = files_among("late-together", &groups, Path::is_file);
        assert!(again.iter().all(|group| group == &[Some(true)]), "what the folders said late is told to the look that comes next: {again:?}");
        assert_eq!(asked_so_far(), before, "and while it is fresh no folder is asked again");
    }

    #[test]
    fn a_folder_that_said_it_late_is_asked_again_when_it_is_old_and_told_as_it_was_in_the_meantime() {
        quick_for(Duration::from_millis(30));
        FRESH_HERE.with(|fresh| fresh.set(Duration::ZERO));
        let folder = a_folder("late-old");
        let file = a_file_in(&folder, "a.rs");
        let groups = vec![(folder.clone(), vec![file.clone()])];
        let slow = slow_disk(&folder, Duration::from_millis(300));
        assert_eq!(files_among("late-old", &groups, Path::is_file), vec![vec![None]], "the first look hears nothing");
        until_said("late-old", &folder, 1);
        std::fs::remove_file(&file).unwrap();
        let before = asked_so_far();
        assert_eq!(files_among("late-old", &groups, Path::is_file), vec![vec![Some(true)]], "the file is told as the folder said it, while the folder is asked again");
        assert_eq!(asked_so_far() - before, 1, "an answer that is old is asked again");
        until_said("late-old", &folder, 2);
        drop(slow);
        assert_eq!(files_among("late-old", &groups, Path::is_file), vec![vec![Some(false)]], "and the file that is gone is told gone when the folder has said so");
    }

    #[test]
    fn a_reply_of_a_question_that_was_asked_before_does_not_take_the_place_of_a_later_one() {
        let folder = a_folder("late-stale");
        let file = folder.join("a.rs");
        let place = place_of("late-stale", &folder);
        let earlier = Instant::now();
        let (later, latest) = (earlier + Duration::from_millis(5), earlier + Duration::from_millis(10));
        keep(&place, later, vec![(file.clone(), false)], true);
        keep(&place, earlier, vec![(file.clone(), true)], true);
        assert_eq!(recall(&place, &file).map(|(there, ..)| there), Some(false), "the answer of the later question stands, though the other came back last");
        keep(&place, latest, vec![(file.clone(), true)], false);
        assert_eq!(recall(&place, &file).map(|(there, ..)| there), Some(true), "and a still later one takes its place, in time or late");
    }

    #[test]
    fn a_folder_that_answers_in_time_replaces_what_it_said_late_before_and_that_is_what_is_told_when_it_stops_answering() {
        quick_for(Duration::from_millis(20));
        FRESH_HERE.with(|fresh| fresh.set(Duration::ZERO));
        let folder = a_folder("late-then-well");
        let file = a_file_in(&folder, "a.rs");
        let groups = vec![(folder.clone(), vec![file.clone()])];
        let slow = slow_disk(&folder, Duration::from_millis(200));
        assert_eq!(files_among_as_last_said("late-then-well", &groups, Path::is_file), vec![vec![None]]);
        until_said("late-then-well", &folder, 1);
        drop(slow);
        quick_for(Duration::from_secs(5));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(files_among_as_last_said("late-then-well", &groups, Path::is_file), vec![vec![Some(false)]], "the folder is well now and says that the file is gone");
        let release = hold_out(&place_of("late-then-well", &folder));
        assert_eq!(files_among_as_last_said("late-then-well", &groups, Path::is_file), vec![vec![Some(false)]], "and that is what is told when it stops answering, and not what it said late before");
        assert_eq!(files_among("late-then-well", &groups, Path::is_file), vec![vec![None]], "a look that keeps what came late only is told nothing of what was said in time, nor the old late word");
        release.send(()).unwrap();
    }

    #[test]
    fn what_a_folder_said_in_time_is_told_as_it_was_said_to_the_look_of_what_was_drawn_and_to_no_other_while_it_is_not_heard() {
        let folder = a_folder("late-kept-in-time");
        let (seen, unseen) = (a_file_in(&folder, "a.rs"), a_file_in(&folder, "b.rs"));
        let ask = |file: &Path| files_among_as_last_said("late-kept-in-time", &[(folder.clone(), vec![file.to_path_buf()])], Path::is_file);
        quick_for(Duration::from_secs(5));
        assert_eq!(ask(&seen), vec![vec![Some(true)]], "a folder that is well is asked and says so");
        quick_for(Duration::from_millis(20));
        let release = hold_out(&place_of("late-kept-in-time", &folder));
        assert_eq!(ask(&seen), vec![vec![Some(true)]], "a folder that does not answer is told as it said, so that what was drawn is drawn as it was");
        assert_eq!(ask(&unseen), vec![vec![None]], "and what it never said is not known");
        let strict = files_among("late-kept-in-time", &[(folder.clone(), vec![seen.clone()])], Path::is_file);
        assert_eq!(strict, vec![vec![None]], "the look that is not to show what may be gone is not told it");
        release.send(()).unwrap();
    }

    #[test]
    fn what_was_turned_away_goes_in_the_next_question_of_the_folder() {
        quick_for(Duration::from_millis(20));
        let folder = a_folder("late-wanted");
        let (first, second, third) = (a_file_in(&folder, "a.rs"), a_file_in(&folder, "b.rs"), a_file_in(&folder, "c.rs"));
        let place = place_of("late-wanted", &folder);
        let slow = slow_disk(&folder, Duration::from_millis(200));
        let ask = |file: &Path| files_among("late-wanted", &[(folder.clone(), vec![file.to_path_buf()])], Path::is_file);
        assert_eq!(ask(&first), vec![vec![None]]);
        assert_eq!(ask(&second), vec![vec![None]], "the folder is out for the first: the second is turned away");
        until_said("late-wanted", &folder, 1);
        assert_eq!(recall(&place, &second), None, "the second was not in the first question");
        assert_eq!(ask(&third), vec![vec![None]]);
        until_said("late-wanted", &folder, 2);
        drop(slow);
        assert_eq!(recall(&place, &second).map(|(there, ..)| there), Some(true), "it was held, and went in the question that came next");
        assert_eq!(recall(&place, &third).map(|(there, ..)| there), Some(true));
    }

    #[test]
    fn the_same_path_named_twice_is_asked_once_and_a_far_folder_does_not_hold_the_others() {
        quick_for(Duration::from_secs(5));
        let (near, far) = (a_folder("late-near"), a_folder("late-far"));
        let (here, there) = (a_file_in(&near, "a.rs"), a_file_in(&far, "b.rs"));
        let release = hold_out(&place_of("late-far", &far));
        let before = asked_so_far();
        let told = files_among(
            "late-far",
            &[(near.clone(), vec![here.clone(), here.clone(), near.join("gone.rs")]), (far.clone(), vec![there])],
            Path::is_file,
        );
        assert_eq!(told, vec![vec![Some(true), Some(true), Some(false)], vec![None]], "a folder that does not answer holds none of the others");
        assert_eq!(asked_so_far() - before, 2, "the file that was named twice is one question, and the folder that is out is turned away");
        release.send(()).unwrap();
    }

    #[test]
    fn the_looks_that_follow_each_other_at_a_folder_that_answers_a_little_late_are_waited_for_one_moment_in_all() {
        let moment = Duration::from_millis(40);
        quick_for(moment);
        let folder = a_folder("late-burst");
        let files: Vec<PathBuf> = (0..8).map(|n| a_file_in(&folder, &format!("f{n}.rs"))).collect();
        let slow = slow_disk(&folder, Duration::from_millis(25));
        let before = WAITED_HERE.with(std::cell::Cell::get);
        for file in &files {
            files_among_as_last_said("late-burst", &[(folder.clone(), vec![file.clone()])], Path::is_file);
        }
        let took = WAITED_HERE.with(std::cell::Cell::get) - before;
        assert!(
            took < crate::testkit::slack_below(Duration::from_millis(110), Duration::from_millis(190)),
            "eight looks at a folder that answers each in 25 ms waited {took:?} in all: one moment of {moment:?} is what they are given between them, and not 25 ms for each of them"
        );
        until_said("late-burst", &folder, 1);
        quick_for(Duration::from_secs(5));
        drop(slow);
        let told = files_among_as_last_said("late-burst", &[(folder.clone(), files.clone())], Path::is_file);
        assert_eq!(told, vec![vec![Some(true); 8]], "what was not waited for is heard when it comes, and every file is told");
    }
}
