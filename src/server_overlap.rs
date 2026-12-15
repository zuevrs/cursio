//! Two helpers of one Manager whose Worktrees changed the same file: the Manager is told ONCE, and both helpers' cards say `Same file as NAME`.
//!
//! The question itself is `gitops::overlap` (which Worktrees of one repository clash on which paths, from files and three calls of git for each
//! Worktree, in two seconds at most, or no answer). This file decides WHEN it is asked and what is done with the answer.
//!
//! When: not on a thread of its own that ticks, but one more look in the watch of the panes (`watch_panes`, every 0.7 s), which costs a lock of
//! each pane's parent and no more while nothing is due. A check is DUE when a helper has begun or changed state (the report that exists already:
//! `Working`, `Done`, `Waiting`), at most once in `GAP`; and, with no change, once in `EVERY` (60 s) while two helpers work or a clash is on a
//! card (so that a Worktree that is put back is let go of). A check runs on a short-lived thread, one at a time, and holds the server only while
//! it asks. Fewer than two helpers of one Manager in Worktrees of one repository: `gitops::overlap` reads files and runs no git.
//!
//! The answer: each helper of a clashing Worktree is given `Reply::Info::same_file`, the other helper's name and the first path, so that a
//! card says it (the Board); a helper in no clash has none. The Manager is told through the door of `server_quiet::tell_parent`: in
//! words that say what is known and no more, `NAME_A and NAME_B both changed src/x.rs (and 2 more): their Worktrees will clash when they are
//! merged`. Once for each pair of Worktrees and each set of paths: told again only when a NEW path joins the clash, and never within `AGAIN`
//! (10 minutes) of the last telling of the pair. Cursio does nothing about it: it never stops a helper, merges, or moves a file.
//!
//! A check that could not be told (git late or old) changes nothing: what the cards say stays and nobody is told.

use super::*;
use crate::gitops::overlap as asked;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::OnceLock;

/// The least time between two checks that a change of state asks for.
const GAP: Duration = Duration::from_secs(10);

/// How often a check is made with no change, while two helpers work or a clash is shown: once in a minute.
const EVERY: Duration = Duration::from_secs(60);

/// How long after a telling the same pair is not told again, whatever joined the clash.
const AGAIN: Duration = Duration::from_secs(10 * 60);

/// `EVERY`, or what the environment says for a script that cannot wait for it (`CURSIO_OVERLAP_EVERY_MS`, read once).
fn every() -> Duration {
    static EVERY_MS: OnceLock<Duration> = OnceLock::new();
    *EVERY_MS.get_or_init(|| {
        std::env::var("CURSIO_OVERLAP_EVERY_MS").ok().and_then(|ms| ms.trim().parse().ok()).map_or(EVERY, Duration::from_millis)
    })
}

/// How many characters of a path a line says, from its end: the name of the file is what a person knows it by.
const MOST_PATH: usize = 80;
/// How many characters of a helper's name a line says.
const MOST_NAME: usize = 40;

/// What the server keeps of the checks.
#[derive(Default)]
pub(super) struct Watch {
    /// The helpers and their states at the last check, as a change of state is read from them.
    seen: Vec<(u32, bool)>,
    last: Option<Instant>,
    /// A check is at work on its thread.
    running: bool,
    /// How many panes carry a `same_file`, so that a check is made while there is one to take away.
    showing: usize,
    told: HashMap<(u32, PathBuf, PathBuf), Told>,
}

/// What the Manager was last told of one pair of Worktrees.
pub(super) struct Told {
    pub(super) paths: BTreeSet<String>,
    /// When, none for a pair that was never told.
    pub(super) at: Option<Instant>,
}

/// A helper at work, as the check reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Helper {
    pub(super) id: u32,
    /// The root of its family: the Manager that its parents lead to.
    pub(super) family: u32,
    pub(super) name: String,
    pub(super) working: bool,
    pub(super) cwd: PathBuf,
}

/// What a look at the panes found.
pub(super) enum Look {
    /// Nothing is due.
    Nothing,
    /// A check is due for these helpers: `settle_overlap` ends it.
    Due(Vec<Helper>),
}

/// The answer for the helpers of one family: the indexes of `Overlap` are those of `members`, which are indexes of the helpers.
pub(super) struct FamilyFound {
    family: u32,
    members: Vec<usize>,
    pub(super) found: Option<asked::Overlap>,
}

/// The sentence that a Manager is told and a card's tooltip may say: who, which file, and what follows. Not that anything is wrong yet: that
/// the two will clash when they are merged.
pub(super) fn words(a: &str, b: &str, paths: &[String], many: bool) -> String {
    let (a, b) = (clean_name(a), clean_name(b));
    let first = paths.first().map(|path| cut_path(path)).unwrap_or_default();
    let more = match (paths.len().saturating_sub(1), many) {
        (_, true) => " (and many more)".to_string(),
        (0, false) => String::new(),
        (rest, false) => format!(" (and {rest} more)"),
    };
    format!("{a} and {b} both changed {first}{more}: their Worktrees will clash when they are merged")
}

/// A name as a line says it: one line, and not longer than `MOST_NAME`.
fn clean_name(name: &str) -> String {
    let one: String = name.trim().chars().map(|letter| if letter.is_control() { ' ' } else { letter }).collect();
    let one = if one.is_empty() { "agent".to_string() } else { one };
    crate::graphemes::head(&one, MOST_NAME).to_string()
}

/// A path from its end: `\u{2026}/deep/er/x.rs` for one that is too long, cut at a whole grapheme.
pub(super) fn cut_path(path: &str) -> String {
    let tail = crate::graphemes::tail(path, MOST_PATH);
    if tail.len() == path.len() { path.to_string() } else { format!("\u{2026}{tail}") }
}

/// Whether the pair is to be told now, and what is remembered of it either way. `paths` are those that clash at this check. A pair that was told
/// is told again when a path is in it that was not, and not within `AGAIN`; a pair whose paths were all told stays quiet; a path that was
/// told and is gone is forgotten (a clash that comes back is a new one, but is still not told within `AGAIN`).
pub(super) fn due_to_tell(told: &mut HashMap<(u32, PathBuf, PathBuf), Told>, key: (u32, PathBuf, PathBuf), paths: &[String], now: Instant) -> bool {
    let now_paths: BTreeSet<String> = paths.iter().cloned().collect();
    let entry = told.entry(key).or_insert_with(|| Told { paths: BTreeSet::new(), at: None });
    let new_path = now_paths.iter().any(|path| !entry.paths.contains(path));
    let quiet_long_enough = entry.at.is_none_or(|at| now.saturating_duration_since(at) >= AGAIN);
    if new_path && quiet_long_enough {
        entry.paths = now_paths;
        entry.at = Some(now);
        return true;
    }
    // What is no longer in the clash is let go of; what is told stays told.
    entry.paths.retain(|path| now_paths.contains(path));
    false
}

impl Server {
    /// One look for the watch of the panes: whether a check of the Worktrees is due. It reads the panes that were given and runs no git.
    pub(super) fn look_overlap(&self, panes: &[Arc<Pane>], now: Instant) -> Look {
        let parents: HashMap<u32, Option<u32>> = panes.iter().map(|pane| (pane.id, pane.parent().filter(|&parent| parent != pane.id))).collect();
        let mut helpers = Vec::new();
        for pane in panes {
            if parents.get(&pane.id).copied().flatten().is_none() {
                continue;
            }
            let inner = lock(&pane.inner);
            let (Some(status), None, Some(cwd)) = (inner.status.as_ref(), inner.exited.as_ref(), inner.cwd.as_ref()) else { continue };
            let name = inner.name.clone().or_else(|| status.agent.clone()).unwrap_or_else(|| inner.process.clone());
            helpers.push(Helper { id: pane.id, family: family_of(pane.id, &parents), name, working: status.state == AgentState::Working, cwd: PathBuf::from(cwd) });
        }
        helpers.sort_by_key(|helper| helper.id);
        let paired = helpers.iter().any(|helper| helpers.iter().filter(|other| other.family == helper.family).count() >= 2);
        if !paired {
            let had = {
                let mut watch = lock(&self.overlap);
                watch.seen.clear();
                watch.showing > 0 && !watch.running
            };
            if had {
                self.settle_overlap(&helpers, Vec::new(), now);
            }
            return Look::Nothing;
        }
        let mut watch = lock(&self.overlap);
        if watch.running {
            return Look::Nothing;
        }
        let seen: Vec<(u32, bool)> = helpers.iter().map(|helper| (helper.id, helper.working)).collect();
        let since = watch.last.map(|last| now.saturating_duration_since(last));
        let changed = seen != watch.seen;
        let working = helpers.iter().filter(|helper| helper.working).count();
        let soon = changed && since.is_none_or(|since| since >= GAP);
        let again = (working >= 2 || watch.showing > 0) && since.is_none_or(|since| since >= every());
        if !(soon || again) {
            return Look::Nothing;
        }
        watch.seen = seen;
        watch.last = Some(now);
        watch.running = true;
        Look::Due(helpers)
    }

    /// The check itself, for the helpers that `look_overlap` gave: for each family that has two or more, which of their Worktrees clash. Git is
    /// run here, in what the check was given; the server's locks are not held.
    pub(super) fn ask_overlap(helpers: &[Helper]) -> Vec<FamilyFound> {
        let mut families: Vec<u32> = helpers.iter().map(|helper| helper.family).collect();
        families.sort_unstable();
        families.dedup();
        let mut out = Vec::new();
        for family in families {
            let members: Vec<usize> = (0..helpers.len()).filter(|&at| helpers[at].family == family).collect();
            if members.len() < 2 {
                continue;
            }
            let folders: Vec<PathBuf> = members.iter().map(|&at| helpers[at].cwd.clone()).collect();
            out.push(FamilyFound { family, found: asked::find(&folders), members });
        }
        out
    }

    /// Ends a check: the cards are told what it found, and the Manager of each clash that is new is told. A family whose answer could not be had
    /// keeps what its helpers were told and is told nothing. `found` empty takes the words away from every card.
    pub(super) fn settle_overlap(&self, helpers: &[Helper], found: Vec<FamilyFound>, now: Instant) {
        let mut remark: HashMap<u32, wire::SameFile> = HashMap::new();
        let mut kept: Vec<u32> = Vec::new();
        let mut to_tell: Vec<(u32, u32, String)> = Vec::new();
        {
            let mut watch = lock(&self.overlap);
            watch.running = false;
            let mut live: Vec<(u32, PathBuf, PathBuf)> = Vec::new();
            for family in &found {
                let Some(overlap) = &family.found else {
                    kept.extend(family.members.iter().map(|&at| helpers[at].id));
                    // What was told of this family stays as it was: the pairs are not read as gone.
                    live.extend(watch.told.keys().filter(|key| key.0 == family.family).cloned());
                    continue;
                };
                let ids = |tree: usize| -> Vec<&Helper> { overlap.worktrees[tree].inside.iter().map(|&at| &helpers[family.members[at]]).collect() };
                for clash in &overlap.clashes {
                    let (mine, theirs) = (ids(clash.a), ids(clash.b));
                    let (Some(first_a), Some(first_b)) = (mine.first(), theirs.first()) else { continue };
                    for helper in &mine {
                        remark.entry(helper.id).or_insert_with(|| wire::SameFile { name: clean_name(&first_b.name), path: clash.paths[0].clone() });
                    }
                    for helper in &theirs {
                        remark.entry(helper.id).or_insert_with(|| wire::SameFile { name: clean_name(&first_a.name), path: clash.paths[0].clone() });
                    }
                    let key = (family.family, overlap.worktrees[clash.a].root.clone(), overlap.worktrees[clash.b].root.clone());
                    live.push(key.clone());
                    if due_to_tell(&mut watch.told, key, &clash.paths, now) {
                        to_tell.push((family.family, first_a.id, words(&first_a.name, &first_b.name, &clash.paths, clash.many)));
                    }
                }
            }
            // A pair that no longer clashes forgets its paths, and is forgotten once its quiet time is over.
            for (key, told) in watch.told.iter_mut() {
                if !live.contains(key) {
                    told.paths.clear();
                }
            }
            watch.told.retain(|_, told| !told.paths.is_empty() || told.at.is_some_and(|at| now.saturating_duration_since(at) < AGAIN));
        }
        let showing = self.show_overlap(&remark, &kept);
        lock(&self.overlap).showing = showing;
        for (family, child, said) in to_tell {
            let name = helpers.iter().find(|helper| helper.id == child).map(|helper| helper.name.clone()).unwrap_or_default();
            let report = ChildReport {
                background: 0,
                child_pane: child,
                child_name: clean_name(&name),
                state: AgentState::Working,
                duration: Duration::ZERO,
                detail: String::new(),
                at: now,
                folder: None,
                said: Some(said.clone()),
                wait: None,
            };
            self.tell_parent(family, report, said, now);
        }
    }

    /// Gives each pane what a check found for it, and tells the windows of each that changed. How many panes carry one now.
    fn show_overlap(&self, remark: &HashMap<u32, wire::SameFile>, kept: &[u32]) -> usize {
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        let mut showing = 0;
        for pane in panes {
            let mut inner = lock(&pane.inner);
            if !kept.contains(&pane.id) {
                let now = remark.get(&pane.id).cloned();
                if inner.quiet.same_file != now {
                    inner.quiet.same_file = now;
                    let reply = pane.info_reply(&inner);
                    inner.broadcast_reply(&reply);
                }
            }
            showing += usize::from(inner.quiet.same_file.is_some());
        }
        showing
    }

    /// The whole of one check, for the watch of the panes: a look, and when one is due, the check on a short-lived thread (git is not run on the
    /// watch's own).
    pub(super) fn watch_overlap(self: &Arc<Self>, panes: &[Arc<Pane>]) {
        let Look::Due(helpers) = self.look_overlap(panes, Instant::now()) else { return };
        let server = self.clone();
        let spawned = std::thread::Builder::new().name("overlap".into()).spawn({
            let helpers = helpers.clone();
            move || {
                let _dies = clears_when_it_dies(server.clone());
                let found = Server::ask_overlap(&helpers);
                server.settle_overlap(&helpers, found, Instant::now());
            }
        });
        if spawned.is_err() {
            lock(&self.overlap).running = false;
        }
    }
}

/// What the thread of a check holds for the whole of its work: a check that panics ends the thread with `running` still set, and `look_overlap` gives nothing while one is said to run, so no
/// check would be made again for as long as the server lives. A check that ends in the usual way has cleared it in `settle_overlap`.
fn clears_when_it_dies(server: Arc<Server>) -> threads::OnPanic<impl FnMut()> {
    threads::on_panic(move || lock(&server.overlap).running = false)
}

/// The root of a pane's family: the pane that its parents lead to.
fn family_of(pane: u32, parents: &HashMap<u32, Option<u32>>) -> u32 {
    let mut at = pane;
    for _ in 0..parents.len() {
        match parents.get(&at).copied().flatten() {
            Some(parent) if parents.contains_key(&parent) => at = parent,
            _ => break,
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_that_dies_of_a_panic_leaves_the_next_look_free_to_start_one() {
        // The check is said to run from the look that gave it until `settle_overlap`; a panic in between skips that, and a watch that stays at `running` asks no more for the rest of the server's life.
        let server = Server::new_test_server();
        lock(&server.overlap).running = true;
        let held = server.clone();
        let dead = std::thread::spawn(move || {
            let _dies = clears_when_it_dies(held);
            panic!("the check failed in the middle");
        })
        .join();
        assert!(dead.is_err(), "the thread panicked");
        assert!(!lock(&server.overlap).running, "the next look may start a check");
    }
}
