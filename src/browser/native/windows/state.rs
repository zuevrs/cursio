//! What the pages keep and what they say of the state of the web view: the person's store, what is cleared, and what the page reports (rows 18 to 20, 29 and 32 of the plan for the Windows page). So far the
//! person's store (`store`, `environment`) and the clearing of what the pages kept (`Clearing`) are here; the rest is not written yet.
//!
//! THE PERSON'S STORE is the folder that the web view's runtime keeps what the pages hold in (it calls it the user data folder): the logins, cookies and caches of the person's own pages. It is a folder
//! of its own in the person's own folder of the browser (`browser::profile::root`, `person-web`), never the agent's Chromium profile, and never a folder that another copy of Cursio shares (a copy with a
//! data folder of its own has a store of its own). Every environment that is made on it is made with the same options: the runtime's own documentation says that a second environment (a second window of the
//! same person) that asks for other options on the same folder is refused when it makes its first page (the header lists the folder and the options, `CreateCoreWebView2EnvironmentWithOptions` and
//! `ICoreWebView2EnvironmentOptions`, and says nothing of the refusal). So the folder and the options are made here and nowhere else.
//!
//! WHAT THE PAGES KEPT is cleared through the profile that the person's pages share (`ICoreWebView2Profile2::ClearBrowsingDataAll`, which the header gives next to `ClearBrowsingData` and
//! `ClearBrowsingDataInTimeRange`): the logins, cookies, caches and the rest of the store, and the folder stays where it is, so that no view has to be closed and no file deleted while the runtime holds it. The
//! call is asynchronous: the system calls a handler back when it has done, and the window is told then (`Event::Cleared`), or told why it is not (`Event::NotCleared`). One clearing runs at a time (`Clearing`).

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
pub(super) struct Clearing {
    running: Rc<Cell<bool>>,
}

impl Clearing {
    pub(super) fn new() -> Clearing {
        Clearing { running: Rc::new(Cell::new(false)) }
    }

    /// A clearing is asked for. What is to be called when it ends, or None where one runs already (it tells the window when it ends, and a second would tell it twice). The window hears that what the pages
    /// kept is gone, or why it is not.
    pub(super) fn begin(&self) -> Option<Done> {
        if self.running.replace(true) {
            return None;
        }
        let running = self.running.clone();
        Some(Box::new(move |outcome| {
            running.set(false);
            Some(match outcome {
                Ok(()) => Event::Cleared,
                Err(why) => Event::NotCleared { why },
            })
        }))
    }

    /// The call to the system was refused, so no end will come: another clearing may be asked for.
    pub(super) fn refused(&self) {
        self.running.set(false);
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
}
