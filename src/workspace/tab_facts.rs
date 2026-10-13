//! What a tab knows about itself, collected: the branch its folder is on and how it stands, the ports its programs listen
//! on, the last thing its agent said. `facts` is what they are and how they are said; this is when to look and what to
//! keep. Nothing here has a timer of its own: it is asked with `follow_projects`, which has one already, and every look
//! that costs something (git, a process tree) is made out of the way of the window and as rarely as `facts` allows.
//!
//! Where each fact comes from, and why:
//! - the branch name is what the panes' projects already found (every 1.5 s, by reading `HEAD`); how dirty it is and how far
//!   from its remote is what `git status` says, asked here;
//! - the ports are found by the session server, which is where the shell's process ids are (a window does not have them,
//!   and one on another computer could not look at all): they arrive with the pane's `Info`;
//! - the last message is read from what the pane already holds: a chat's last answer, or what an agent in the terminal
//!   said of itself through its hooks.

use super::*;
use crate::facts::{self, Facts, Last};
use std::time::{SystemTime, UNIX_EPOCH};

/// How often the folders are asked whether a look at git is due (the answer, `facts::status_due`, is nearly always no).
const ASKED_EVERY: Duration = Duration::from_millis(1000);

/// The most folders one look at git takes: what is more is for the next one.
const FOLDERS_AT_ONCE: usize = 3;

/// What a look at the git folder of a project found.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    head: facts::Head,
    status: Option<facts::Status>,
    default: Option<String>,
}

/// What the window keeps for the facts of its tabs.
#[derive(Default)]
pub(super) struct FactsState {
    /// What each project's folder said, and when it was asked.
    seen: HashMap<PathBuf, (Instant, Seen)>,
    asked_at: Option<Instant>,
    /// The look at git that is going on: never two at once.
    reading: Option<Task<()>>,
    /// The last thing each pane's agent said.
    said: HashMap<PaneId, Said>,
}

/// The last thing a pane's agent said, and the state of the pane it was read at.
struct Said {
    key: u64,
    /// The first sentence, and who said it.
    text: Option<(String, String)>,
    /// When this window saw it change; none for what was there to begin with.
    at: Option<u64>,
}

/// The name that a `HEAD` is shown by, as the panes' projects have it.
fn head_name(head: &facts::Head) -> Option<&str> {
    match head {
        facts::Head::Branch(name) | facts::Head::Detached(name) => Some(name),
        facts::Head::Unknown => None,
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// A number that is another one when what a pane's agent said may be another: what a chat was told, or how many times the
/// agent in the terminal reported.
fn last_key(terminal: &Terminal) -> u64 {
    match terminal.chat() {
        Some(log) => log.told << 1 | 1,
        None => terminal.status.as_ref().map_or(0, |status| status.serial << 1),
    }
}

/// The first sentence of what a pane's agent said last, and who said it.
fn last_text(terminal: &Terminal) -> Option<(String, String)> {
    if let Some(log) = terminal.chat() {
        let said = log.items.iter().rev().find_map(|item| match item {
            crate::chat::Item::Said(text) => Some(text.as_str()),
            _ => None,
        })?;
        return Some((facts::first_sentence(said)?, log.who.clone()));
    }
    let status = terminal.status.as_ref()?;
    Some((facts::first_sentence(status.message.as_deref()?)?, status.agent.clone().unwrap_or_default()))
}

impl Workspace {
    /// Keeps what the tabs say of themselves up to date: the last messages are read when they changed (a few comparisons
    /// of numbers, with every frame), and the folders are looked at out of the way of the window when `facts::status_due`
    /// says so. Called by `follow_projects`, so with every frame and with its timer.
    pub(super) fn keep_facts(&mut self, cx: &mut Context<Self>) {
        self.note_lasts(cx);
        // What a computer over there has is not looked at from here: the branch is what it said, and nothing more.
        if self.machine.is_some() || self.facts.reading.is_some() {
            return;
        }
        if self.facts.asked_at.is_some_and(|at| at.elapsed() < ASKED_EVERY) {
            return;
        }
        let now = Instant::now();
        self.facts.asked_at = Some(now);
        // Each project once: whether a tab in front is in it, and the branch its panes found it on.
        let mut roots: Vec<(PathBuf, bool, Option<String>)> = Vec::new();
        for (ix, tab) in self.tabs.iter().enumerate() {
            for id in tab.root.leaves() {
                let Some(found) = self.panes.get(&id).and_then(|pane| pane.project.as_ref()) else {
                    continue;
                };
                let front = ix == self.active;
                match roots.iter_mut().find(|(root, ..)| *root == found.root) {
                    Some(known) => known.1 |= front,
                    None => roots.push((found.root.clone(), front, found.branch.clone())),
                }
            }
        }
        self.facts.seen.retain(|root, _| roots.iter().any(|(known, ..)| known == root));
        let mut due: Vec<(PathBuf, bool)> = roots
            .into_iter()
            .filter(|(root, front, branch)| {
                let seen = self.facts.seen.get(root);
                // The branch that was switched to since the look is looked at again at once.
                let changed = seen.is_some_and(|(_, seen)| head_name(&seen.head).is_some_and(|head| Some(head) != branch.as_deref()));
                facts::status_due(seen.map(|(at, _)| *at), false, changed, *front, now)
            })
            .map(|(root, front, _)| (root, front))
            .collect();
        // The one in front first, and not more than a few at once.
        due.sort_by_key(|(_, front)| !*front);
        due.truncate(FOLDERS_AT_ONCE);
        if due.is_empty() {
            return;
        }
        let due: Vec<PathBuf> = due.into_iter().map(|(root, _)| root).collect();
        self.facts.reading = Some(cx.spawn(async move |this, cx| {
            let looked = cx
                .background_executor()
                .spawn(async move {
                    due.into_iter()
                        .map(|root| {
                            let git = crate::disk::git_folder(&root);
                            let head = git.as_deref().map_or(facts::Head::Unknown, crate::disk::head_of);
                            let default = git.as_deref().and_then(crate::disk::remote_default);
                            let status = crate::disk::branch_status(&root);
                            (root, Seen { head, status, default })
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.facts.reading = None;
                let mut changed = false;
                for (root, mut seen) in looked {
                    // A look that git was too slow for says nothing new: what was known of this branch stays.
                    if let Some((_, old)) = this.facts.seen.get(&root)
                        && seen.status.is_none()
                        && head_name(&old.head) == head_name(&seen.head)
                    {
                        seen.status = old.status.clone();
                    }
                    changed |= this.facts.seen.get(&root).is_none_or(|(_, old)| *old != seen);
                    this.facts.seen.insert(root, (Instant::now(), seen));
                }
                if changed {
                    cx.notify();
                }
            });
        }));
    }

    /// Reads what each pane's agent said last, for the panes whose agent said something since it was read.
    fn note_lasts(&mut self, cx: &mut Context<Self>) {
        let now = unix_now();
        let mut changed = false;
        let panes = &self.panes;
        self.facts.said.retain(|id, _| panes.contains_key(id));
        for (id, pane) in panes {
            let terminal = pane.terminal.read(cx);
            let key = last_key(terminal);
            let before = self.facts.said.get(id);
            if before.is_some_and(|said| said.key == key) {
                continue;
            }
            let text = last_text(terminal);
            // It is dated when it changed in front of this window; what was there when the pane was first looked at is not.
            let at = match before {
                Some(before) if before.text == text => before.at,
                Some(_) if text.is_some() => Some(now),
                _ => None,
            };
            changed |= before.is_some_and(|before| before.text != text);
            self.facts.said.insert(*id, Said { key, text, at });
        }
        if changed {
            cx.notify();
        }
    }

    /// What the tab at `ix` says of itself: from its pane in front, and then its other panes.
    pub(super) fn tab_facts(&self, ix: usize, cx: &gpui_kit::App) -> Facts {
        let Some(tab) = self.tabs.get(ix) else {
            return Facts::default();
        };
        let mut ids = vec![tab.focused];
        ids.extend(tab.root.leaves().into_iter().filter(|id| *id != tab.focused));
        let mut found = Facts::default();
        let mut ports = Vec::new();
        for id in ids {
            let Some(pane) = self.panes.get(&id) else {
                continue;
            };
            if found.branch.is_none() {
                found.branch = self.pane_branch(pane);
            }
            if found.last.is_none() {
                found.last = self.facts.said.get(&id).and_then(|said| {
                    said.text.as_ref().map(|(text, who)| Last { text: text.clone(), who: who.clone(), at: said.at })
                });
            }
            ports.extend(pane.terminal.read(cx).ports.iter().copied());
        }
        found.ports = facts::tidy_ports(ports);
        found
    }

    /// The branch a pane's folder is on, with what git said of it when that was the branch git was asked about.
    fn pane_branch(&self, pane: &Pane) -> Option<facts::Branch> {
        let project = pane.project.as_ref()?;
        let name = project.branch.as_deref()?;
        match self.facts.seen.get(&project.root) {
            Some((_, seen)) if head_name(&seen.head) == Some(name) => {
                facts::branch_of(&seen.head, seen.status.as_ref(), seen.default.as_deref())
            }
            _ => facts::branch_of(&facts::Head::Branch(name.to_string()), None, None),
        }
    }
}
