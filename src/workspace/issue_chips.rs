//! The links that a Thread's messages hold to the issues and pull requests of the project's own GitHub remote, from the window's side
//! (`chat_ui/issue_chip.rs` is the chip and the rule): GitHub is asked about each new one, away from the window thread, and what it says is
//! kept for the chips. Nothing here asks by itself: it reads through the door that already reads an issue or a pull request for a
//! hand-over (`git_asks::read_item`, which is `cursio git issue|pr view` through `ship::ask`), and the remotes of the folder through
//! `gitops::github_repos`, so a link to another repository is never asked about and stays a link.
//!
//! A look is bounded: every link is read at once (each on a thread of its own, at most `MOST_ASKED`), and what has not come back within
//! `BOUND` is let go of (a later look asks again after `ASK_AGAIN`). A window test never reaches `gh` unless it asked for the polls, and it
//! reads in turn on its own thread (`gather`): the stand-in `gh` of a test is a thread's own, and a thread that was started would find the real one.

use super::git_asks::read_item;
use super::ship::{Place, place_of};
use super::*;
use crate::chat_ui::issue_chip::{self, Known, Ref};
use crate::gitops;
use std::sync::{Arc, mpsc};

/// How long a look for the chips waits for GitHub, all of its links together.
#[cfg(not(test))]
const BOUND: Duration = Duration::from_secs(8);
#[cfg(test)]
const BOUND: Duration = Duration::from_secs(20);

/// Reads each of `wanted` with `read` and gives what came back within `bound`, as pairs of the link and what is known of it; a read that has
/// not come back by then is let go of (its thread ends by itself). `parallel`: each on a thread of its own, so that the time is that of the
/// slowest and not the sum; not parallel, they are read in turn on the calling thread, which is what a window test needs (the stand-in `gh` of
/// a test is the test thread's own: a thread that was started would find the real one).
fn gather<F>(wanted: Vec<Ref>, bound: Duration, parallel: bool, read: F) -> Vec<(Ref, Known)>
where
    F: Fn(&Ref) -> Option<Known> + std::marker::Send + Sync + 'static,
{
    let until = Instant::now() + bound;
    if !parallel {
        let mut found = Vec::new();
        for each in wanted {
            if Instant::now() >= until {
                break;
            }
            if let Some(known) = read(&each) {
                found.push((each, known));
            }
        }
        return found;
    }
    let read = Arc::new(read);
    let (tell, hear) = mpsc::channel();
    let asked = wanted.len();
    for each in wanted {
        let (read, tell) = (read.clone(), tell.clone());
        std::thread::spawn(move || {
            let said = read(&each);
            let _ = tell.send((each, said));
        });
    }
    drop(tell);
    let mut found = Vec::new();
    for _ in 0..asked {
        let Some(wait) = until.checked_duration_since(Instant::now()) else { break };
        match hear.recv_timeout(wait) {
            Ok((each, Some(known))) => found.push((each, known)),
            Ok((_, None)) => {}
            Err(_) => break,
        }
    }
    found
}

/// What GitHub said of each of `wanted` that is of a repository the folder has a remote to, within `bound`.
fn read_all(place: &Place, root: &Path, wanted: Vec<Ref>, bound: Duration) -> Vec<(Ref, Known)> {
    let own = gitops::github_repos(root);
    let wanted: Vec<Ref> = wanted.into_iter().filter(|each| own.contains(&(each.owner.to_ascii_lowercase(), each.repo.to_ascii_lowercase()))).collect();
    let (place, root) = (place.clone(), root.to_path_buf());
    gather(wanted, bound, !cfg!(test), move |each| {
        // `Err(true)`: GitHub has no such item (and the other kind may be there); `Err(false)`: nothing to say or no answer.
        let ask = |each: &Ref| -> Result<Known, bool> {
            let named = gitops::named(&each.address()).map_err(|_| false)?;
            match read_item(&place, &root, &named) {
                Ok(item) => Known::of_item(&item).ok_or(false),
                Err(gitops::Error::NoSuchItem { .. }) => Err(true),
                Err(_) => Err(false),
            }
        };
        match ask(each) {
            Ok(known) => Some(known),
            // The plain words `owner/repo#12` and a link that says `issues` may name a pull request (GitHub takes either address for either).
            Err(true) if !each.pull => ask(&Ref { pull: true, ..each.clone() }).ok(),
            Err(_) => None,
        }
    })
}

impl Workspace {
    /// A Thread's messages hold links that were not looked at: those of the project's own remote are read, and a chip is drawn for each that
    /// GitHub answered.
    pub(super) fn issue_chips_read(&mut self, id: PaneId, refs: Vec<Ref>, cx: &mut Context<Self>) {
        // A window test says that the polls are wanted (it must never reach a real `gh`).
        #[cfg(test)]
        if !self.files.card.ship.branches_on {
            return;
        }
        // What is on another computer is asked of it, when it can be; this reads only what this Mac can: the remotes of its own folders.
        if self.machine.is_some() {
            return;
        }
        let Some(root) = self
            .panes
            .get(&id)
            .and_then(|pane| pane.project.as_ref())
            .filter(|project| project.kind == projects::Kind::Git)
            .map(|project| project.worktree().to_path_buf())
        else {
            return;
        };
        let Ok(place) = place_of(&self.config, None) else { return };
        let wanted = issue_chip::claim(&refs, Instant::now());
        if wanted.is_empty() {
            return;
        }
        let chat = self.panes.get(&id).and_then(|pane| pane.chat.clone());
        cx.spawn(async move |this, cx| {
            let said = cx.background_executor().spawn(async move { read_all(&place, &root, wanted, BOUND) }).await;
            let _ = this.update(cx, |_, cx| {
                if said.is_empty() {
                    return;
                }
                for (each, known) in said {
                    issue_chip::remember(&each, known);
                }
                if let Some(chat) = chat {
                    chat.update(cx, |_, cx| cx.notify());
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::issue_chip::Standing;

    fn link(number: u64) -> Ref {
        Ref { owner: "gather".into(), repo: "tests".into(), number, pull: false }
    }

    fn known(title: &str) -> Known {
        Known { pull: false, title: title.into(), standing: Standing::Open }
    }

    #[test]
    fn what_is_slow_is_let_go_of_at_the_bound_and_the_rest_is_kept_whole_and_in_parallel() {
        let began = Instant::now();
        let found = gather(vec![link(1), link(2), link(3)], Duration::from_millis(600), true, |each| {
            if each.number == 2 {
                std::thread::sleep(Duration::from_secs(3));
            }
            Some(known(&format!("n{}", each.number)))
        });
        let mut numbers: Vec<u64> = found.iter().map(|(each, _)| each.number).collect();
        numbers.sort_unstable();
        assert_eq!(numbers, [1, 3], "the slow one is not waited for: {found:?}");
        assert!(began.elapsed() < Duration::from_millis(2500), "it came back at the bound and not after the slow read: {:?}", began.elapsed());
    }

    #[test]
    fn a_read_that_says_nothing_is_no_chip_and_the_others_still_are() {
        let found = gather(vec![link(1), link(2)], Duration::from_secs(5), true, |each| (each.number == 2).then(|| known("two")));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].0.number, found[0].1.title.as_str()), (2, "two"));
    }

    #[test]
    fn not_parallel_the_reads_are_made_in_turn_on_the_calling_thread_and_stop_at_the_bound() {
        let me = std::thread::current().id();
        let found = gather(vec![link(1), link(2)], Duration::from_secs(5), false, move |_| {
            assert_eq!(std::thread::current().id(), me, "a window test's stand-in gh is the thread's own");
            Some(known("x"))
        });
        assert_eq!(found.len(), 2);
        let none = gather(vec![link(1)], Duration::ZERO, false, |_| panic!("no time is left: nothing is read"));
        assert!(none.is_empty());
    }
}
