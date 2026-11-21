//! What the pages keep and what they say of the state of the web view: the person's store, what is cleared, and what the page reports (rows 18 to 20, 29 and 32 of the plan for the Windows page). So far the
//! person's store (`store`, `environment`) and the clearing of what the pages kept (`Clearing`) are here; the rest is not written yet.
//!
//! THE PERSON'S STORE is the folder that the web view's runtime keeps what the pages hold in (it calls it the user data folder): the logins, cookies and caches of the person's own pages. It is a folder
//! of its own in the person's own folder of the browser (`browser::profile::root`, `person-web`), never the agent's Chromium profile, and never a folder that another copy of Cursio shares (a copy with a
//! data folder of its own has a store of its own). Every environment that is made on it is made with the same options: the runtime's own documentation says that a second environment (a second window of the
//! same person) that asks for other options on the same folder is refused when it makes its first page (the header lists the folder and the options, `CreateCoreWebView2EnvironmentWithOptions` and
//! `ICoreWebView2EnvironmentOptions`, and says nothing of the refusal; measured with a real runtime: the second environment is made, the request for its first page is answered with 0x8007139F, and a second
//! environment with the same options makes its page). So the folder and the options are made here and nowhere else.
//!
//! WHAT THE PAGES KEPT is cleared through the profile that the person's pages share (`ICoreWebView2Profile2::ClearBrowsingDataAll`, which the header gives next to `ClearBrowsingData` and
//! `ClearBrowsingDataInTimeRange`): the logins, cookies, caches and the rest of the store, and the folder stays where it is, so that no view has to be closed and no file deleted while the runtime holds it. The
//! call is asynchronous: the system calls a handler back when it has done, and the window is told then (`Event::Cleared`), or told why it is not (`Event::NotCleared`). One clearing runs at a time (`Clearing`).
//! A page that is let go of while it clears is not heard from again, so the clearing is asked again through another page, or the window is told that it is not known to be gone (`Clearing::again`, `Clearing::lost`).
//! The same holds where the browser process ends while it clears (measured: no end comes, neither well nor ill, and the environment is made again): the window is told that it is not known to be gone.

use super::super::Event;
use super::runtime::{self, Settings};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The person's store, in `root` (the person's own folder of the browser).
pub(super) fn store(root: &Path) -> PathBuf {
    root.join(runtime::USER_DATA)
}

/// How an environment on the person's store is made: the one set of options that every window asks for. The runtime that the system has (none is named), and nothing given to its browser besides what it is
/// started with.
pub(super) fn environment(store: &Path) -> Settings<'_> {
    Settings { user_data: store, runtime: None, arguments: "" }
}

/// What the clearing of what the pages kept does when it ends: it is the call that the system's handler makes (`web`), and it says what the window is to hear.
pub(super) type Done = Box<dyn FnOnce(Result<(), String>) -> Option<Event>>;

/// Where the clearing of what the pages kept is: one at a time. A person who asks twice before the first has ended is told once, by the first.
///
/// Each ask of the system is numbered, and an end is the end of its own ask only. A page that is let go of while it clears is not heard from again (measured with a real runtime: no end came in 12 s after the
/// page was closed), so a clearing that runs through such a page is asked again through another (`again`), and the end of the first ask, if it comes after all, is not heard: it would tell the window twice, or
/// end the second ask early.
pub(super) struct Clearing {
    /// The number of the ask that runs, or 0 where none does.
    running: Rc<Cell<u32>>,
    /// The number that the last ask was given.
    last: Cell<u32>,
}

impl Clearing {
    pub(super) fn new() -> Clearing {
        Clearing { running: Rc::new(Cell::new(0)), last: Cell::new(0) }
    }

    /// Whether a clearing runs.
    pub(super) fn is_running(&self) -> bool {
        self.running.get() != 0
    }

    /// A clearing is asked for. What is to be called when it ends, or None where one runs already (it tells the window when it ends, and a second would tell it twice). The window hears that what the pages
    /// kept is gone, or why it is not.
    pub(super) fn begin(&self) -> Option<Done> {
        if self.is_running() {
            return None;
        }
        Some(self.ask())
    }

    /// The ask that runs is given up (the page that it was made through is gone) and is made again through another page: what the new ask is to call when it ends. The end of the first is not heard from now on.
    pub(super) fn again(&self) -> Done {
        self.ask()
    }

    /// A new ask, and the call that ends it.
    fn ask(&self) -> Done {
        let number = self.last.get().checked_add(1).unwrap_or(1);
        self.last.set(number);
        self.running.set(number);
        let running = self.running.clone();
        Box::new(move |outcome| {
            if running.get() != number {
                return None;
            }
            running.set(0);
            Some(match outcome {
                Ok(()) => Event::Cleared,
                Err(why) => Event::NotCleared { why },
            })
        })
    }

    /// The call to the system was refused, so no end will come: another clearing may be asked for.
    pub(super) fn refused(&self) {
        self.running.set(0);
    }

    /// The ask that runs is given up and there is no page to ask again through, so no end will come: what the window hears (it is not known that what the pages kept is gone, and `why`), and another clearing may be
    /// asked for. None where none runs.
    pub(super) fn lost(&self, why: &str) -> Option<Event> {
        if self.running.replace(0) == 0 {
            return None;
        }
        Some(Event::NotCleared { why: why.to_string() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::profile;

    #[test]
    fn the_store_is_the_webview2_folder_in_the_persons_own_folder_and_never_the_agents() {
        let person = profile::root();
        let folder = store(&person);
        assert_eq!(folder, person.join("webview2"), "the store has the one name that the runtime keeps its data under");
        let agent = crate::config::data_dir().join("browser");
        assert!(folder.starts_with(person.as_path()), "{folder:?} is in the person's own folder");
        assert!(!folder.starts_with(agent.as_path()) && !agent.starts_with(folder.as_path()), "{folder:?} and the agent's {agent:?} are apart");
        let trial = store(Path::new(r"C:\trial\person-web"));
        assert_eq!(trial, Path::new(r"C:\trial\person-web\webview2"), "a copy with a folder of its own has a store of its own");
        assert_ne!(trial, folder);
    }

    #[test]
    fn every_environment_on_the_store_is_made_with_the_same_options() {
        let first = store(Path::new(r"C:\data\person-web"));
        let one = environment(&first);
        assert_eq!(one.user_data, first.as_path(), "the folder is the store");
        assert_eq!(one.runtime, None, "the runtime that the system has is the one that is asked for");
        assert_eq!(one.arguments, "", "nothing is given to the browser besides what it is started with");
        // The options do not depend on who asks: not on the window, nor on the folder, nor on how many have asked before.
        for root in [r"C:\data\person-web", r"D:\other\person-web", r"\\server\share\person-web"] {
            let folder = store(Path::new(root));
            let again = environment(&folder);
            assert_eq!((again.runtime, again.arguments), (one.runtime, one.arguments), "{root}");
            assert_eq!(again.user_data, folder.as_path(), "{root}");
        }
    }

    #[test]
    fn the_options_of_an_environment_are_made_in_this_file_and_in_no_other() {
        // A file that wrote `Settings { .. }` of its own would be a second set of options on the same folder, which the runtime refuses.
        for (name, text) in [("mod.rs", include_str!("mod.rs")), ("tabs.rs", include_str!("tabs.rs"))] {
            let code = text.split("#[cfg(test)]\nmod tests").next().unwrap_or_default();
            assert!(!code.contains("Settings {"), "{name} makes the options of an environment itself");
        }
        let page = include_str!("mod.rs");
        assert!(page.contains("state::environment("), "the page asks for its environment through the one set of options");
        assert!(page.contains("state::store("), "and for the person's store through the one folder");
    }

    #[test]
    fn a_clearing_runs_one_at_a_time_and_tells_the_window_once_how_it_ended() {
        let clearing = Clearing::new();
        let done = clearing.begin().expect("the first is begun");
        assert!(clearing.begin().is_none(), "a second is not begun while the first runs: the first tells the window");
        assert_eq!(done(Ok(())), Some(Event::Cleared), "what the pages kept is gone");
        let again = clearing.begin().expect("another may be asked for when the first has ended");
        assert_eq!(again(Err("the system said 0x80004005".to_string())), Some(Event::NotCleared { why: "the system said 0x80004005".to_string() }), "and why it is not, where it is not");
        assert!(clearing.begin().is_some(), "a failure is an end too");
    }

    #[test]
    fn a_call_that_the_system_refused_gives_the_place_back() {
        let clearing = Clearing::new();
        let _done = clearing.begin().expect("begun");
        clearing.refused();
        assert!(clearing.begin().is_some(), "no end comes for a call that was refused, so the next clearing is not kept waiting for it");
    }

    #[test]
    fn an_ask_that_is_given_up_is_made_again_and_only_the_end_of_the_new_ask_is_heard() {
        let clearing = Clearing::new();
        let old = clearing.begin().expect("begun");
        let new = clearing.again();
        assert!(clearing.is_running());
        assert!(clearing.begin().is_none(), "the new ask runs: a second clearing is no more than it");
        assert_eq!(old(Ok(())), None, "the end of the ask that was given up is not heard: it would tell the window twice, or end the new ask early");
        assert!(clearing.is_running(), "the new ask runs still, after the end of the old one came");
        assert_eq!(new(Ok(())), Some(Event::Cleared), "the end of the new ask is heard once");
        assert!(!clearing.is_running());
        assert!(clearing.begin().is_some(), "and another clearing may be asked for");
    }

    #[test]
    fn an_ask_that_is_given_up_with_no_page_to_ask_through_is_told_as_not_cleared_and_the_next_is_not_kept_waiting() {
        let clearing = Clearing::new();
        assert_eq!(clearing.lost("none runs"), None, "nothing is told of a clearing that does not run");
        let old = clearing.begin().expect("begun");
        assert_eq!(clearing.lost("its page was closed"), Some(Event::NotCleared { why: "its page was closed".to_string() }), "the window hears that it is not known to be gone, and why");
        assert!(!clearing.is_running());
        let next = clearing.begin().expect("another clearing may be asked for");
        assert_eq!(old(Ok(())), None, "a late end of the ask that was given up is not heard, and does not end the next");
        assert!(clearing.is_running());
        assert_eq!(next(Ok(())), Some(Event::Cleared));
    }
}
