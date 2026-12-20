//! Where a session opens when a person picks it in a Thread that is already up (`fix198_resume_where_it_was_made`, his question of 2026-11-04 about omp's `/resume`).
//!
//! A Thread of omp can go to another session of its own folder (omp's `switch_session` takes the session's file) and cannot go to one of another folder: omp answers that
//! switch with `cancelled`. Every other agent's Thread cannot go to another session at all (`Engine::swap_refused`). A person is never to be told to do by hand what the
//! window can do itself, so a session that the Thread cannot take opens in a NEW TAB, in the folder it was made in, as the row of the Sessions panel does
//! (`Workspace::resume_session`), and the Thread that was asked stays exactly as it was.
//!
//! This is the ONE rule, and a door that sends a session into a Thread that is up asks it first (`Past::opening_from`): what each agent can do is its card's
//! (`SessionFacts::in_a_thread`), never a match on its name, and the two folders are compared the way the rest of the window compares them (`projects::same_folder`: a
//! folder that is reached by a link, or whose path is spelled with a slash at its end, is the same folder). The press is made on the thread that draws the window, so the links are followed
//! on a thread of the disk's own and waited for a blink (`projects::same_folder_in_time`): a folder on a mount that does not answer is another folder, and the session has its tab.

use super::Past;
use crate::vendors::session_facts::InAThread;
use std::path::Path;

/// Where a session opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Opening {
    /// In the Thread that was asked: it goes to the session.
    #[default]
    Here,
    /// In a new tab, in the folder the session was made in. The Thread that was asked is not touched.
    NewTab,
}

impl Past {
    /// Where this session opens when it is asked for from a Thread that works in `thread`: the folder as the Thread said it (`ChatLog::folder`), or none while it has
    /// said none. A card that says its Thread never goes to another session (`InAThread::Never`) always has the tab. A card that says it goes to a session of its own
    /// folder has the tab for a session of another one, and has the Thread for the rest: a session that names no folder, and a Thread that has said none, are not
    /// shown to be of another folder, so the Thread is asked, as it was before, and what it refuses it says (`notes/new_tab.rs`).
    pub fn opening_from(&self, thread: Option<&Path>) -> Opening {
        match self.product.spec().session.in_a_thread {
            InAThread::Never => Opening::NewTab,
            InAThread::SameFolder => match thread {
                Some(thread) if !self.cwd.as_os_str().is_empty() && !crate::projects::same_folder_in_time(thread, &self.cwd) => Opening::NewTab,
                _ => Opening::Here,
            },
        }
    }
}

/// A folder as a row or a line of the window names it: its last part (`/Users/me/proj` is `proj`, a slash at the end changes nothing), and the whole path where it has none
/// (`/`). The sheet of omp's sessions says it on a row that opens in a new tab and in its search, and the line that says where a tab was opened says it too. A folder that was made for a Thread with
/// no project is its two words (`thread_scratch::display_name`).
pub fn folder_name(folder: &Path) -> String {
    if let Some(words) = crate::thread_scratch::display_name(folder) {
        return words;
    }
    folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// `folder_name`, called by what an assistant is called now where the folder is the one that Cursio made for that assistant alone (`assistants::store::Store::home_of`). The folder keeps on the disk the name
/// the assistant had when it was made, which a rename leaves as it was (the agents keep their sessions by the folder's place), so the last part of its path says whose it is no longer: the id in the path does
/// (`Snapshot::home_name`). The file of the assistants is read for such a folder only, which is rare in any list, and a folder whose assistant is not in it (it was let go, or the folder is another computer's)
/// is called by its last part, as it always was.
pub fn folder_name_here(folder: &Path) -> String {
    folder_name_in(folder, &crate::assistants::store::Store::here())
}

/// `folder_name_here` for the assistants that `store` keeps.
pub(crate) fn folder_name_in(folder: &Path, store: &crate::assistants::store::Store) -> String {
    if folder.to_str().is_some_and(crate::assistants::store::is_home)
        && let Some(name) = store.read().home_name(folder)
    {
        return name.to_string();
    }
    folder_name(folder)
}

#[cfg(test)]
mod stuck_tests;

#[cfg(test)]
mod home_name_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::Product;
    use std::path::PathBuf;
    use std::time::SystemTime;

    fn past(product: Product, cwd: &str) -> Past {
        Past {
            product,
            id: "s1".into(),
            title: "A session".into(),
            cwd: PathBuf::from(cwd),
            at: SystemTime::UNIX_EPOCH,
            file: None,
            archived: false,
            named: false,
        }
    }

    #[test]
    fn omp_keeps_a_session_of_the_threads_folder_in_the_thread_and_sends_any_other_to_a_tab() {
        let here = Path::new("/w");
        assert_eq!(past(Product::Omp, "/w").opening_from(Some(here)), Opening::Here, "the folder itself");
        assert_eq!(past(Product::Omp, "/w/").opening_from(Some(here)), Opening::Here, "a slash at the end of the path is the same folder");
        assert_eq!(past(Product::Omp, "/w").opening_from(Some(Path::new("/w/"))), Opening::Here, "and the other way round");
        assert_eq!(past(Product::Omp, "/other").opening_from(Some(here)), Opening::NewTab, "another folder");
        assert_eq!(past(Product::Omp, "/w/sub").opening_from(Some(here)), Opening::NewTab, "a folder under it is another folder: omp files it under a name of its own");
        assert_eq!(past(Product::Omp, "/").opening_from(Some(here)), Opening::NewTab, "the folder above it too");
    }

    #[test]
    fn a_folder_is_named_by_its_last_part() {
        assert_eq!(folder_name(Path::new("/Users/me/proj")), "proj");
        assert_eq!(folder_name(Path::new("/Users/me/proj/")), "proj", "a slash at the end changes nothing");
        assert_eq!(folder_name(Path::new("/")), "/", "the root has no last part: the whole path is its name");
        assert_eq!(folder_name(Path::new("")), "", "no folder, no name");
    }

    #[test]
    fn a_session_that_names_no_folder_and_a_thread_that_has_said_none_are_left_to_the_program() {
        assert_eq!(past(Product::Omp, "").opening_from(Some(Path::new("/w"))), Opening::Here, "no folder on the session: not shown to be another");
        assert_eq!(past(Product::Omp, "/other").opening_from(None), Opening::Here, "no folder on the Thread: the program is asked, as it was");
        assert_eq!(past(Product::Omp, "").opening_from(None), Opening::Here);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_is_reached_by_a_link_is_the_same_folder() {
        let dir = crate::testkit::scratch::fresh("opening-link");
        let real = dir.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let link = dir.join("link");
        crate::os_fs::symlink(&real, &link).unwrap();
        let by_link = past(Product::Omp, &link.display().to_string());
        assert_eq!(by_link.opening_from(Some(&real)), Opening::Here, "the session says the link, the Thread the real folder");
        let by_real = past(Product::Omp, &real.display().to_string());
        assert_eq!(by_real.opening_from(Some(&link)), Opening::Here, "and the other way round");
        let beside = dir.join("beside");
        std::fs::create_dir_all(&beside).unwrap();
        assert_eq!(past(Product::Omp, &beside.display().to_string()).opening_from(Some(&link)), Opening::NewTab, "a real other folder is another one");
    }

    #[test]
    fn an_agent_whose_thread_never_goes_to_another_session_has_the_tab_for_every_session() {
        for product in [Product::Claude, Product::Codex, Product::Pi, Product::Cursor, Product::OpenCode] {
            assert_eq!(past(product, "/w").opening_from(Some(Path::new("/w"))), Opening::NewTab, "{product:?}: even a session of the Thread's own folder");
            assert_eq!(past(product, "/other").opening_from(Some(Path::new("/w"))), Opening::NewTab, "{product:?}");
            assert_eq!(past(product, "/w").opening_from(None), Opening::NewTab, "{product:?}: a Thread that has said no folder");
        }
    }

    #[test]
    fn the_cards_say_which_agents_open_in_place_and_which_need_the_tab_exactly_as_their_threads_do() {
        // The card's word is what the Thread's engine does (`swap_refused`): it lets a session in only where the start line is omp's own protocol. So a card cannot
        // say `SameFolder` for an agent whose Thread will refuse, nor `Never` for the one whose Thread will go.
        let mut in_place = Vec::new();
        crate::vendors::with_tenth(|| {
            for id in crate::vendors::all() {
                let spec = id.spec();
                let words: Vec<String> = spec.default_acp_command.map(|line| line.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
                let runs_omp_protocol = crate::acp::omp_rpc::resolve_omp_rpc_command(&words, false).is_some();
                let says_in_place = spec.session.in_a_thread != InAThread::Never;
                assert_eq!(says_in_place, runs_omp_protocol, "{}: the card says {:?}, its start line is {:?}", spec.key, spec.session.in_a_thread, spec.default_acp_command);
                if says_in_place {
                    in_place.push(spec.key);
                }
            }
        });
        assert_eq!(in_place, ["omp"], "omp is the only agent whose Thread goes to a session of its own folder");
    }
}
