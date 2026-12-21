//! The chips under the field while the one search looks through the words of the Threads: Project, Agent, Author, Period and Archive. A chip is pressed with the pointer or turned by a key
//! (Option or Alt and its number, and with Shift the other way round); nothing is typed and no syntax is known to use one. A chip that is on says its value and is filled, and one that is
//! off says what it narrows. What a chip turns to is what the last look found (`Facets`: the projects and the agents that the Threads which say the words are in), so that no chip leads
//! to nothing; while no words are typed yet it is what the window lists.

use super::*;
use crate::session_index::{Archive, Facets, Narrowing, Period, Scope, Who};
use crate::sessions::Product;

/// One of the chips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Chip {
    Project,
    Agent,
    Author,
    Period,
    Archive,
}

impl Chip {
    /// In the order they stand, which is the order that the keys number them in: the first is 1.
    pub(super) const ALL: [Chip; 5] = [Chip::Project, Chip::Agent, Chip::Author, Chip::Period, Chip::Archive];

    /// What a script and a probe call it, in every language.
    pub(super) fn slug(self) -> &'static str {
        match self {
            Chip::Project => "project",
            Chip::Agent => "agent",
            Chip::Author => "author",
            Chip::Period => "period",
            Chip::Archive => "archive",
        }
    }

    /// What it narrows, said on the chip while it is off.
    pub(super) fn label(self) -> &'static str {
        match self {
            Chip::Project => tr!("Project"),
            Chip::Agent => tr!("Agent"),
            Chip::Author => tr!("Author"),
            Chip::Period => tr!("Period"),
            Chip::Archive => tr!("Archived"),
        }
    }

    /// What its tooltip says.
    pub(super) fn about(self) -> &'static str {
        match self {
            Chip::Project => tr!("Only the Threads of one Project"),
            Chip::Agent => tr!("Only the Threads of one agent"),
            Chip::Author => tr!("Only what you said, or only what the agent said"),
            Chip::Period => tr!("Only what was said lately"),
            Chip::Archive => tr!("Leave out the archived Threads, or look only through them"),
        }
    }
}

/// What a chip of a project or an agent can be turned to besides off: the projects and the agents that the words are said in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Offered {
    pub projects: Vec<PathBuf>,
    pub agents: Vec<Product>,
}

impl Offered {
    /// What the last look found to choose from, the most Threads first; where it found nothing (no words are typed, or none says them) what the window lists: its projects and the agents of the
    /// accounts in use. A folder is offered once, whichever way the look or the window wrote it (`each_place_once`).
    pub(super) fn of(facets: &Facets, scope: Option<&Scope>) -> Offered {
        let roots: Vec<PathBuf> = if facets.projects.is_empty() {
            scope.map(|scope| scope.projects.iter().map(|(root, _)| root.clone()).collect()).unwrap_or_default()
        } else {
            facets.projects.iter().map(|(root, _)| root.clone()).collect()
        };
        let projects = each_place_once(roots);
        let agents: Vec<Product> = if facets.agents.is_empty() {
            let mut agents: Vec<Product> = Vec::new();
            for (product, _) in scope.map(|scope| scope.accounts.as_slice()).unwrap_or_default() {
                if !agents.contains(product) {
                    agents.push(*product);
                }
            }
            agents
        } else {
            facets.agents.iter().map(|(product, _)| *product).collect()
        };
        Offered { projects, agents }
    }
}

/// `roots` with each folder once, as the first of the ways it is written writes it and where that one stood: the others that are the same place (`os_fs::same_place`) are left out. The window lists a project as it was
/// found and a pane that works in it says its folder as its shell wrote it, and the window drops only the folders that are the very same path (`Workspace::scope_projects`), so it can hold one folder twice or three times
/// (`C:\Work\Api`, `c:\work\api`, `\\?\C:\Work\Api`), and a ring with all of them has stops that are the folder it stands on. Another share or host, a folder in another and a folder that only begins as another does
/// are other places and stay, each a stop of its own.
fn each_place_once(roots: Vec<PathBuf>) -> Vec<PathBuf> {
    // On Windows a folder is told by its text (`os_fs::place_text`, the same for every way that `same_place` takes for one folder); on a Unix, which tells every way apart, by the path itself.
    let (mut texts, mut paths) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    roots.into_iter().filter(|root| if cfg!(windows) { texts.insert(crate::os_fs::place_text(root)) } else { paths.insert(root.clone()) }).collect()
}

/// Turns `chip` of `narrowing` to the next value (`forward`) or the one before it, round: off, and then each value it can be turned to.
pub(super) fn turn(narrowing: &mut Narrowing, chip: Chip, forward: bool, offered: &Offered) {
    match chip {
        // A folder is told by its place, and not by how the look wrote it this time: the project that was turned to is where it was in the ring when a Thread, or the window's list, writes the same folder
        // another way (`os_fs::same_place`: on a Unix it is `==`).
        Chip::Project => narrowing.project = step_by(&narrowing.project, &offered.projects, forward, |kept, value| crate::os_fs::same_place(kept, value)),
        Chip::Agent => narrowing.agent = step_of(&narrowing.agent, &offered.agents, forward),
        Chip::Author => narrowing.author = step_of(&narrowing.author, &[Who::You, Who::Agent], forward),
        Chip::Period => narrowing.period = narrowing.period.step(forward),
        Chip::Archive => narrowing.archive = narrowing.archive.step(forward),
    }
}

/// The value after `now` in the ring that is off and then `values` (or the one before it). A value that is not among them (the project that the other chips have left no Thread of) stands
/// first after off, so that it can be left and come back to.
fn step_of<T: Clone + PartialEq>(now: &Option<T>, values: &[T], forward: bool) -> Option<T> {
    step_by(now, values, forward, T::eq)
}

/// `step_of` where the value that stands for `now` among `values` is the one that is `now` as it is written, and where there is none the first that `same` takes for it. The ring is the same ring: the
/// folder that was turned to is one stop of it, and a press goes on from there to another project and never to the same folder written another way.
fn step_by<T: Clone + PartialEq>(now: &Option<T>, values: &[T], forward: bool, same: impl Fn(&T, &T) -> bool) -> Option<T> {
    let held = now.as_ref().and_then(|kept| values.iter().position(|value| value == kept).or_else(|| values.iter().position(|value| same(kept, value))));
    let mut ring: Vec<Option<T>> = vec![None];
    if let Some(kept) = now
        && held.is_none()
    {
        ring.push(Some(kept.clone()));
    }
    ring.extend(values.iter().cloned().map(Some));
    let at = match (now, held) {
        (None, _) => 0,
        (Some(_), Some(held)) => held + 1,
        (Some(_), None) => 1,
    };
    ring[if forward { (at + 1) % ring.len() } else { (at + ring.len() - 1) % ring.len() }].clone()
}

/// What the chip says while it is on; none while it is off. A project is said as the lists call it (`project_name`).
pub(super) fn said(narrowing: &Narrowing, chip: Chip, project_name: impl Fn(&Path) -> String) -> Option<String> {
    match chip {
        Chip::Project => narrowing.project.as_deref().map(project_name),
        Chip::Agent => narrowing.agent.map(|agent| agent.name().to_string()),
        Chip::Author => narrowing.author.map(|who| {
            let word = match who {
                Who::You => tr!("By you"),
                Who::Agent => tr!("By the agent"),
            };
            word.to_string()
        }),
        Chip::Period => match narrowing.period {
            Period::Any => None,
            Period::Day => Some(tr!("Past day").to_string()),
            Period::Week => Some(tr!("Past week").to_string()),
            Period::Month => Some(tr!("Past month").to_string()),
            Period::Year => Some(tr!("Past year").to_string()),
        },
        Chip::Archive => match narrowing.archive {
            Archive::Included => None,
            Archive::Hidden => Some(tr!("Not archived").to_string()),
            Archive::Only => Some(tr!("Archived only").to_string()),
        },
    }
}

/// What a script reads back of the chips that are on, in words that are the same in every language: `none`, or each that is on as `name=value`.
pub(super) fn plain(narrowing: &Narrowing) -> String {
    let mut on: Vec<String> = Vec::new();
    if let Some(project) = &narrowing.project {
        on.push(format!("project={}", project.display()));
    }
    if let Some(agent) = narrowing.agent {
        on.push(format!("agent={}", agent.key()));
    }
    if let Some(who) = narrowing.author {
        on.push(format!("author={}", if who == Who::You { "you" } else { "agent" }));
    }
    match narrowing.period {
        Period::Any => {}
        Period::Day => on.push("period=day".to_string()),
        Period::Week => on.push("period=week".to_string()),
        Period::Month => on.push("period=month".to_string()),
        Period::Year => on.push("period=year".to_string()),
    }
    match narrowing.archive {
        Archive::Included => {}
        Archive::Hidden => on.push("archive=hidden".to_string()),
        Archive::Only => on.push("archive=only".to_string()),
    }
    if on.is_empty() { "none".to_string() } else { on.join(" ") }
}
