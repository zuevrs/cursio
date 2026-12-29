//! Cursor Agent's two forms keep one conversation in two stores (`cursor_store` says how), and this is what the window asks of them: whether
//! a Thread has said anything yet, so that the agent's own screen has something to go on from, and the job of bringing a session over from
//! the store of one form to the store of the other, once the program of the form that is left has ended and before the other form opens.
//! Cursor Agent and OpenCode keep no session files that Cursio reads, so `written_of` took them as written without looking; for Cursor Agent
//! the Thread's store is looked at here, and OpenCode is still taken as written (its own screen does see a Thread's session). The unified program
//! that `cursor-agent` can be keeps one store for both forms, so none of this is asked of it (`one_store`).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::Product;
use crate::cursor_store::{self, Bases, Has, Outcome, Way};

/// How long the program that was in a pane is waited for to end before its files are taken. The session server hangs it up at once and
/// kills it after two seconds, so a program that is still there after this is one that no longer answers, and the files are looked at as
/// they are (`cursor_store::carry` takes nothing that is still written to).
const END_WITHIN: Duration = Duration::from_millis(2_500);
/// How often it is looked at.
const POLL: Duration = Duration::from_millis(25);
/// What is waited where the number of the program is not known (the window never asked after it): longer than a hang-up takes.
const BLIND: Duration = Duration::from_millis(400);

/// Whether the program on this computer is the unified one (`vendors::cursor::kind`). It keeps a session in ONE place for its Thread and for its screen
/// (`~/.grok/agent-host/sessions/<id>/`, seen on 2.0.9), so there is nothing to bring from one form to the other, and what Cursor's own program left in
/// `acp-sessions/` and `chats/` is no store of this program's sessions: looked in, it holds nothing for a session that has a whole conversation, and the
/// screen was begun anew over it. A program that is not known yet is read as Cursor's own, as everywhere (`ProgramKind::Unknown`).
fn one_store() -> bool {
    crate::vendors::cursor::kind::here().is_unified()
}

/// Whether the Thread's session `id` of `product` has anything said in it, so that the agent's own screen can go on from it. True for every
/// agent but Cursor Agent, and for Cursor Agent wherever its files cannot be looked at (no home folder, or no folder of Thread sessions in it:
/// `cursor_store::layout_there`), so that what was done before is still done there; false only where the Thread's store was looked at and has
/// no session in it, or one in which nothing says that anything was asked. A store with no title is not taken for empty: losing a conversation
/// is worse than resuming an empty one, which the screen opens as an empty chat.
pub fn thread_written(product: Product, id: &str) -> bool {
    if product != Product::Cursor {
        return true;
    }
    match bases_here() {
        Some(bases) if !one_store() && cursor_store::layout_there(Way::ToScreen, &bases) => cursor_store::thread_holds(&bases.thread, id) != Has::No,
        _ => true,
    }
}

/// One session to be brought over: the way it goes, the folder the screen runs in (none where it is not known: a chat that comes back to a
/// Thread is found by its id and needs none), its id, where each form keeps its files, and the number of the program that was in the pane
/// (what is waited for to end).
#[derive(Clone, Debug)]
pub struct Job {
    pub way: Way,
    pub folder: Option<PathBuf>,
    pub id: String,
    bases: Bases,
    old_pid: Option<u32>,
}

impl Job {
    /// The job, where there are files to look in: a window of this computer with a home folder, in which Cursor Agent has filed what `way`
    /// brings over (`cursor_store::layout_there`). Elsewhere there is no job, and the pane is not held for one.
    pub fn new(way: Way, folder: Option<PathBuf>, id: String, old_pid: Option<u32>) -> Option<Job> {
        let bases = bases_here().filter(|bases| !one_store() && cursor_store::layout_there(way, bases))?;
        Some(Job { way, folder, id, bases, old_pid })
    }

    /// Waits for the program that was in the pane to end, then brings the session over. It sleeps, so it is for a thread of its own.
    pub fn run(&self) -> Outcome {
        wait_for_end(self.old_pid, END_WITHIN);
        cursor_store::carry_in(self.way, &self.bases, self.folder.as_deref(), &self.id)
    }
}

/// Whether there is something to bring a session of `way` from: no home folder, and no folder that Cursor Agent has filed it in, no bridge.
pub fn can_bridge(way: Way) -> bool {
    !one_store() && bases_here().is_some_and(|bases| cursor_store::layout_there(way, &bases))
}

/// Waits until the program `pid` is gone, for `within` at most. Where the number is not known, a short while that is longer than the hang-up
/// of a pane takes, since there is nothing to ask after.
pub fn wait_for_end(pid: Option<u32>, within: Duration) {
    let began = Instant::now();
    let Some(pid) = pid.and_then(|pid| i32::try_from(pid).ok()).filter(|pid| *pid > 0) else {
        std::thread::sleep(BLIND.min(within));
        return;
    };
    while crate::os_process::exists(pid) && began.elapsed() < within {
        std::thread::sleep(POLL);
    }
}

#[cfg(not(any(test, test_support)))]
fn bases_here() -> Option<Bases> {
    Bases::here()
}

/// Where the agent's own screen keeps its files, for the reader of what a person set on that screen (`vendors::session_picks`): the folder `cursor_store::base` says, and in a test the
/// one it names (`bases_for_test`), none where it names none.
#[cfg(not(any(test, test_support)))]
pub fn screen_base() -> Option<PathBuf> {
    cursor_store::base()
}

#[cfg(any(test, test_support))]
pub fn screen_base() -> Option<PathBuf> {
    bases_here().map(|bases| bases.screen)
}

/// A test that names no place has none to look in, so that no test looks at the files of the person who runs it (`sessions::live` does the
/// same with `TEST_HOMES`).
#[cfg(any(test, test_support))]
fn bases_here() -> Option<Bases> {
    TEST_BASES.with(|bases| bases.borrow().clone())
}

#[cfg(any(test, test_support))]
std::thread_local! {
    static TEST_BASES: std::cell::RefCell<Option<Bases>> = const { std::cell::RefCell::new(None) };
}

/// Puts the places a test says in the place of the person's own, until the guard is dropped.
#[cfg(any(test, test_support))]
pub fn bases_for_test(bases: Bases) -> BasesGuard {
    BasesGuard(TEST_BASES.with(|slot| slot.replace(Some(bases))))
}

#[cfg(any(test, test_support))]
pub struct BasesGuard(Option<Bases>);

#[cfg(any(test, test_support))]
impl Drop for BasesGuard {
    fn drop(&mut self) {
        let before = self.0.take();
        TEST_BASES.with(|slot| *slot.borrow_mut() = before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cursor_store::{chat_dir, thread_dir};
    use crate::testkit::scratch::fresh;
    use crate::testkit::{slack_below, slack_for};
    use std::fs;

    const ID: &str = "7a1d9b3c-0e5f-4c2a-8d41-5b6c7d8e9f01";

    fn thread_with(base: &std::path::Path, title: Option<&str>) {
        let dir = thread_dir(base, ID);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("store.db"), "SQLite format 3").unwrap();
        let meta = match title {
            Some(title) => format!("{{\"schemaVersion\":1,\"cwd\":\"/p\",\"title\":\"{title}\"}}"),
            None => "{\"schemaVersion\":1,\"cwd\":\"/p\"}".to_string(),
        };
        fs::write(dir.join("meta.json"), meta).unwrap();
    }

    #[test]
    fn a_cursor_thread_is_written_when_its_store_holds_something_and_nothing_else_is_asked() {
        let base = fresh("cursor-live").join(".cursor");
        // No place named: nothing to look in, so it is taken as written, as every agent that keeps no files was.
        assert!(thread_written(Product::Cursor, ID));
        let _places = bases_for_test(Bases::one(&base));
        assert!(thread_written(Product::Cursor, ID), "no folder of Thread sessions at all: an agent that files them elsewhere cannot be looked at");
        fs::create_dir_all(base.join("acp-sessions")).unwrap();
        assert!(!thread_written(Product::Cursor, ID), "the folder is there and the session is not in it: the agent never filed it, nothing to go back to");
        thread_with(&base, None);
        assert!(thread_written(Product::Cursor, ID), "a store with no title is not taken for empty");
        thread_with(&base, Some("Code Word Remembered"));
        assert!(thread_written(Product::Cursor, ID));
        assert!(!thread_written(Product::Cursor, "../nowhere"), "an id that is a path is looked up nowhere");
        for other in [Product::OpenCode, Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
            assert!(thread_written(other, "no-such-session"), "{other:?} is not Cursor Agent: what it said before stands");
        }
    }

    #[test]
    fn the_question_whether_a_session_was_written_is_asked_of_the_store_for_cursor_agent_and_of_no_other_that_keeps_no_files() {
        let base = fresh("cursor-live-written").join(".cursor");
        let cwd = std::path::Path::new("/p");
        let _places = bases_for_test(Bases::one(&base));
        fs::create_dir_all(base.join("acp-sessions")).unwrap();
        assert!(!crate::sessions::live::written_of(Product::Cursor, None, cwd, ID), "a Thread that never filed its session has nothing to go back to");
        thread_with(&base, Some("Code Word Remembered"));
        assert!(crate::sessions::live::written_of(Product::Cursor, None, cwd, ID));
        // OpenCode is still taken as written: its own screen does see a Thread's session (a check in the window said so).
        assert!(crate::sessions::live::written_of(Product::OpenCode, None, cwd, "no-such-session"));
    }

    #[test]
    fn a_job_exists_only_where_there_is_somewhere_to_look_and_brings_a_session_both_ways() {
        let root = fresh("cursor-live-job");
        let folder = crate::os_fs::canonical(&root).unwrap();
        assert!(Job::new(Way::ToScreen, Some(folder.clone()), ID.into(), None).is_none(), "no place named, no job");
        let base = root.join(".cursor");
        let _places = bases_for_test(Bases::one(&base));
        for way in [Way::ToScreen, Way::ToThread] {
            assert!(Job::new(way, Some(folder.clone()), ID.into(), None).is_none(), "{way:?}: a place with none of Cursor Agent's folders, no job");
            assert!(!can_bridge(way));
        }
        thread_with(&base, Some("T"));
        assert!(can_bridge(Way::ToScreen), "the Thread's sessions are filed here");
        assert!(!can_bridge(Way::ToThread), "no chat of the screen is filed here: nothing is brought from it");
        let job = Job::new(Way::ToScreen, Some(folder.clone()), ID.into(), None).expect("a place is named");
        assert_eq!(job.run(), Outcome::Copied);
        let chat = chat_dir(&base, &cursor_store::chat_hash(&base, &folder), ID);
        assert_eq!(fs::read_to_string(chat.join("store.db")).unwrap(), "SQLite format 3");
        let back = Job::new(Way::ToThread, Some(folder), ID.into(), None).unwrap();
        assert_eq!(back.run(), Outcome::AlreadyThere, "the thread has what the screen has");
    }

    #[test]
    fn a_job_for_a_thread_and_a_screen_in_two_bases_goes_between_them() {
        let root = fresh("cursor-live-two");
        let folder = crate::os_fs::canonical(&root).unwrap();
        let (account, screen) = (root.join("account"), root.join(".cursor"));
        let _places = bases_for_test(Bases { thread: account.clone(), screen: screen.clone() });
        thread_with(&account, Some("T"));
        assert!(!thread_written(Product::Cursor, "another-id-not-filed"));
        assert_eq!(Job::new(Way::ToScreen, Some(folder.clone()), ID.into(), None).unwrap().run(), Outcome::Copied);
        let hash = cursor_store::chat_hash(&screen, &folder);
        assert!(chat_dir(&screen, &hash, ID).join("store.db").exists());
        assert!(!account.join("chats").exists());
    }

    #[test]
    fn the_program_of_a_pane_is_waited_for_until_it_is_gone_and_no_longer_than_asked() {
        // A number that no process has: nothing to wait for, so nothing of the 5 s that were allowed is waited.
        let began = Instant::now();
        wait_for_end(Some(i32::MAX as u32), Duration::from_secs(5));
        assert!(began.elapsed() < slack_below(Duration::from_millis(300), Duration::from_secs(5)), "{:?}", began.elapsed());
        // One that is here, and stays: waited for as long as was said, and not much longer.
        let began = Instant::now();
        wait_for_end(Some(std::process::id()), Duration::from_millis(200));
        let waited = began.elapsed();
        assert!(waited >= Duration::from_millis(200), "{waited:?}");
        assert!(waited < slack_for(Duration::from_millis(1_500)), "{waited:?}");
        // A number that is not known: a short while, never the whole of the 10 s that were allowed.
        let began = Instant::now();
        wait_for_end(None, Duration::from_secs(10));
        assert!(began.elapsed() < slack_below(Duration::from_millis(2_000), Duration::from_secs(10)), "{:?}", began.elapsed());
    }
}
