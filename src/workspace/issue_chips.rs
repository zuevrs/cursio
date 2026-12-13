//! The links that a Thread's messages hold to the issues and pull requests of the project's own GitHub remote, from the window's side
//! (`chat_ui/issue_chip.rs` is the chip and the rule): GitHub is asked about each new one, away from the window thread, and what it says is
//! kept for the chips. Nothing here asks by itself: it reads through the door that already reads an issue or a pull request for a
//! hand-over (`git_asks::read_item`, which is `cursio git issue|pr view` through `ship::ask`), and the remotes of the folder through
//! `gitops::github_repos` (on a Computer, through `cursio git remotes` there: `own_repos`), so a link to another repository is never asked about
//! and stays a link.
//!
//! A look is bounded: every link is read at once (each on a thread of its own, at most `MOST_ASKED`), and what has not come back within
//! `BOUND` is let go of (a later look asks again after `ASK_AGAIN`). A window test never reaches `gh` unless it asked for the polls, and it
//! reads in turn on its own thread (`gather`): the stand-in `gh` of a test is a thread's own, and a thread that was started would find the real one.

use super::git_asks::read_item;
use super::ship::{self, Do, Place, field, place_of};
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

/// The GitHub repositories that the remotes in what a Cursio said of `cursio git remotes` are, once each, as the words of an address are read (what
/// came from another computer is not taken as it came).
fn repos_told(said: &serde_json::Value) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for repo in field::<Vec<gitops::RemoteRepo>>(said, "remotes").unwrap_or_default().iter().filter_map(gitops::RemoteRepo::repo) {
        if !found.contains(&repo) {
            found.push(repo);
        }
    }
    found
}

/// The GitHub repositories that the remotes of the project at `root` are, where the project is: on this Mac they are read from its own config, and
/// on a Computer the Cursio there is asked, since nothing of its folders can be read from here. A Computer that cannot say (a Cursio older than the
/// question, no answer) says none: its links stay links.
fn own_repos(place: &Place, root: &Path) -> Vec<(String, String)> {
    match place {
        Place::Here => gitops::github_repos(root),
        Place::There(_) => ship::ask(place, root, &Do::Remotes).map(|said| repos_told(&said)).unwrap_or_default(),
    }
}

/// What GitHub said of each of `wanted` that is of a repository the folder has a remote to, within `bound` (the time that the Computer takes to say
/// which repositories those are is a part of it).
fn read_all(place: &Place, root: &Path, wanted: Vec<Ref>, bound: Duration) -> Vec<(Ref, Known)> {
    let began = Instant::now();
    let own = own_repos(place, root);
    let bound = bound.saturating_sub(began.elapsed());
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
        let Some(root) = self
            .panes
            .get(&id)
            .and_then(|pane| pane.project.as_ref())
            .filter(|project| project.kind == projects::Kind::Git)
            .map(|project| project.worktree().to_path_buf())
        else {
            return;
        };
        let Ok(place) = place_of(&self.config, self.machine.as_deref()) else { return };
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

    #[test]
    fn what_a_computer_says_of_its_remotes_is_read_as_an_address_is_and_what_does_not_fit_is_none() {
        let said = serde_json::json!({"ok": true, "remotes": [
            {"name": "origin", "github": "Acme/Widgets"},
            {"name": "lab", "github": null},
            {"name": "fork", "github": "me/widgets"},
            {"name": "again", "github": "acme/widgets"},
            {"name": "odd", "github": "evil.example/x@y/z"},
        ]});
        assert_eq!(repos_told(&said), [("acme".to_string(), "widgets".to_string()), ("me".to_string(), "widgets".to_string())]);
        // A Cursio older than the question has no `remotes` to say, and a shape that it does not know is no list.
        for none in [serde_json::json!({"ok": true}), serde_json::json!({"ok": true, "remotes": "origin"}), serde_json::json!({"ok": true, "remotes": [{"name": 3}]})] {
            assert!(repos_told(&none).is_empty(), "{none}");
        }
        // What runs there is `cursio git --root DIR --json remotes`, as for every other question of the window.
        assert_eq!(Do::Remotes.words(), ["remotes"]);
        assert_eq!(crate::remote::gitops_args(Path::new("/work/widgets"), &Do::Remotes.words()), ["git", "--root", "/work/widgets", "--json", "remotes"]);
    }

    /// What a look for the chips of `wanted` finds in a project on a Computer whose ssh is the stand-in that does `script` (after it has kept
    /// the words it was called with), and those words, a line for each call.
    #[cfg(unix)]
    fn on_a_computer(name: &str, script: &str, wanted: Vec<Ref>) -> (Vec<(Ref, Known)>, Vec<String>) {
        use crate::testkit::computers::{Stand, computer};
        let stand = Stand::new(name);
        let calls = stand.file("calls", "");
        let ssh = stand.ssh_looked_at("ssh", &format!("echo \"$*\" >> '{calls}'\n{script}"));
        let _in_the_place_of_ssh = crate::testkit::remote::program_in_test(&ssh);
        let found = read_all(&Place::There(computer(None)), Path::new("/work/widgets"), wanted, Duration::from_secs(20));
        let asked = std::fs::read_to_string(&calls).unwrap_or_default().lines().map(str::to_string).collect();
        (found, asked)
    }

    #[cfg(unix)]
    #[test]
    fn on_a_computer_the_links_of_its_own_remote_are_read_there_and_a_link_to_another_repository_is_not_asked_about() {
        let script = r#"case "$*" in
*remotes*) echo '{"ok":true,"remotes":[{"name":"origin","github":"acme/widgets"},{"name":"lab","github":null}]}' ;;
*/issues/12*) echo '{"ok":true,"item":{"kind":"issue","number":12,"title":"Crash on an empty file","body":"","url":"https://github.com/Acme/Widgets/issues/12","labels":[],"state":"open"}}' ;;
*) echo 'nothing like it' >&2; exit 1 ;;
esac"#;
        let ours = Ref { owner: "Acme".into(), repo: "Widgets".into(), number: 12, pull: false };
        let theirs = Ref { owner: "other".into(), repo: "thing".into(), number: 5, pull: false };
        let (found, asked) = on_a_computer("chips-there", script, vec![theirs, ours]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].0.number, found[0].1.title.as_str(), found[0].1.standing), (12, "Crash on an empty file", Standing::Open));
        assert_eq!(asked.len(), 2, "the remotes, then the one link of the project and none for the stranger's: {asked:?}");
        assert!(asked[0].contains("remotes") && asked[1].contains("/issues/12"), "{asked:?}");
        assert!(asked.iter().all(|call| call.contains("/work/widgets")), "each is asked about the project where it is: {asked:?}");
        assert!(!asked.iter().any(|call| call.contains("other/thing")), "{asked:?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_computer_that_cannot_name_its_remotes_gives_no_chip_and_is_asked_nothing_more() {
        let one = || vec![Ref { owner: "acme".into(), repo: "widgets".into(), number: 12, pull: false }];
        // A Cursio older than the question does not know the word.
        let older = r#"echo '{"ok":false,"error":{"kind":"usage"},"message":"not something to do: remotes"}'; exit 2"#;
        let (found, asked) = on_a_computer("chips-older", older, one());
        assert!(found.is_empty() && asked.len() == 1, "{found:?} {asked:?}");
        // A Computer that cannot be reached.
        let (found, asked) = on_a_computer("chips-down", "echo 'ssh: connect to host devbox port 22: Connection refused' >&2; exit 255", one());
        assert!(found.is_empty() && asked.len() == 1, "{found:?} {asked:?}");
        // A project there that has no remote, and one whose remotes are not GitHub's.
        for said in [r#"{"ok":true,"remotes":[]}"#, r#"{"ok":true,"remotes":[{"name":"lab","github":null}]}"#] {
            let (found, asked) = on_a_computer("chips-none", &format!("echo '{said}'"), one());
            assert!(found.is_empty() && asked.len() == 1, "{said}: {found:?} {asked:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn on_a_computer_one_look_asks_for_the_remotes_once_however_many_links_it_has() {
        let script = r#"case "$*" in
*remotes*) echo '{"ok":true,"remotes":[{"name":"origin","github":"acme/widgets"}]}' ;;
*/issues/*) echo '{"ok":true,"item":{"kind":"issue","number":1,"title":"An issue","body":"","url":"https://github.com/acme/widgets/issues/1","labels":[],"state":"open"}}' ;;
*) echo 'nothing like it' >&2; exit 1 ;;
esac"#;
        let links: Vec<Ref> = (1..=4).map(|number| Ref { owner: "acme".into(), repo: "widgets".into(), number, pull: false }).collect();
        let (found, asked) = on_a_computer("chips-once", script, links);
        assert_eq!(found.len(), 4, "{found:?} {asked:?}");
        assert_eq!(asked.iter().filter(|call| call.contains("remotes")).count(), 1, "the Computer is asked for its remotes once for the look: {asked:?}");
        assert_eq!(asked.len(), 5, "and once for each link: {asked:?}");
    }
}
