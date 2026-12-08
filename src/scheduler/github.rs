//! The Automations that wait for something on GitHub (`on github pr_opened`): what the engine asks of its host for them, and what the host keeps between two looks.
//!
//! GitHub is asked through the person's own `gh` (`gitops::ask_here`), in the folder of the Automation's project, about once a minute, from a thread of its own: a `gh` that waits on a bad network for half a
//! minute must not keep the other Automations from starting on their time. What is new in an answer is the event, and each pull request that it is news of starts one run, named in the history by what
//! happened to which pull request (`why_of`).
//!
//! An agent is told the number and what happened to it, and nothing else that GitHub holds: a title, a branch name or a description is what anybody who may open a pull request wrote, and an agent that is
//! given it among its instructions can be told to do anything (`told`). A command is told nothing, for there is no line of its own to put it on.

use super::Job;
use crate::config::ScheduleConfig;
use crate::gitops::{LookTrouble, PrEvent, Said, Seen};
use crate::zone::Unix;
use std::collections::HashMap;

/// How often, in seconds, GitHub is asked: a pull request is not an emergency, and `gh` is the person's own, with a rate limit that is theirs.
pub(super) const EVERY: i64 = 60;
/// How many pull requests that are news of one look start a run. A bot may open ten at once; a look that finds a hundred is not a hundred runs, and the rest is told in the history, once.
pub(super) const MOST_AT_ONCE: usize = 5;
/// How long a folder may be held as asked before it is asked again: a look whose thread died with its answer would otherwise keep an Automation from ever hearing again.
const STUCK: i64 = 10 * 60;

/// What is waited for in a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watch {
    pub folder: String,
    pub event: PrEvent,
}

/// What GitHub said of one event in one folder: the pull requests that are news of it, or why it could not be asked.
#[derive(Debug, PartialEq, Eq)]
pub struct Heard {
    pub folder: String,
    pub event: PrEvent,
    pub outcome: Result<Vec<u64>, LookTrouble>,
}

/// Where an Automation is asked of GitHub: the folder of its project on this computer, as a run is started in it (`~` written out). None for one with no project, and for one that runs on another
/// computer, whose folder is not on this one: the config refuses such an entry, and this keeps one that got past it from asking in the wrong place.
pub(super) fn folder_of(schedule: &ScheduleConfig) -> Option<String> {
    if schedule.machine_name().is_some() {
        return None;
    }
    let home = crate::procinfo::home();
    schedule.project_dir().map(|dir| crate::worktree::expand(dir, home.as_deref()))
}

/// What the host knows of GitHub between two looks: what each folder said last, which folders are being asked now, and what has been said and not yet taken. The threads that ask and the scheduler's own
/// both use it, behind one lock.
#[derive(Default)]
pub struct Listening {
    seen: HashMap<String, Seen>,
    /// The folders that are being asked now, and since when.
    busy: HashMap<String, Unix>,
    heard: Vec<Heard>,
}

impl Listening {
    /// What is to be asked now, for everything that `watches` says is waited for: the events of each folder that is not being asked already. What is no longer waited for is forgotten, so that
    /// an Automation that is switched on again begins from what GitHub says then and not from what it said when it was last waited on.
    pub fn begin(&mut self, watches: &[Watch], now: Unix) -> Vec<(String, Vec<PrEvent>)> {
        let mut wanted: Vec<(String, Vec<PrEvent>)> = Vec::new();
        for watch in watches {
            match wanted.iter_mut().find(|(folder, _)| *folder == watch.folder) {
                Some((_, events)) if events.contains(&watch.event) => {}
                Some((_, events)) => events.push(watch.event),
                None => wanted.push((watch.folder.clone(), vec![watch.event])),
            }
        }
        self.seen.retain(|folder, seen| match wanted.iter().find(|(name, _)| name == folder) {
            Some((_, events)) => {
                seen.keep_only(events);
                true
            }
            None => false,
        });
        self.busy.retain(|_, since| now - *since < STUCK);
        let asks: Vec<(String, Vec<PrEvent>)> = wanted.into_iter().filter(|(folder, _)| !self.busy.contains_key(folder)).collect();
        for (folder, _) in &asks {
            self.busy.insert(folder.clone(), now);
        }
        asks
    }

    /// A look at `folder` ended with this answer: the folder may be asked again, and what is new in it waits for `take`.
    pub fn end(&mut self, folder: &str, said: Vec<Said>) {
        self.busy.remove(folder);
        let news = self.seen.entry(folder.to_string()).or_default().learn(said);
        self.heard.extend(news.into_iter().map(|news| Heard { folder: folder.to_string(), event: news.event, outcome: news.outcome }));
    }

    /// A look that could not be made at all (no thread could be started): the folder is asked again at the next time.
    pub fn abandon(&mut self, folder: &str) {
        self.busy.remove(folder);
    }

    /// What was heard since the last call.
    pub fn take(&mut self) -> Vec<Heard> {
        std::mem::take(&mut self.heard)
    }
}

/// How a run that a pull request started is named in the history: `github pr_opened #12`.
pub fn why_of(event: PrEvent, number: u64) -> String {
    format!("github {} #{number}", event.word())
}

/// What `why_of` made of an event and a number, read back. Anything else is none, whatever the history holds.
pub fn pull_request_of(why: &str) -> Option<(PrEvent, u64)> {
    let (word, number) = why.strip_prefix("github ")?.split_once(" #")?;
    Some((PrEvent::from_word(word)?, number.parse().ok()?))
}

/// The line that tells an agent what happened, for the run that `why` names. It holds the number and fixed words, and never anything that a person on GitHub wrote.
fn told(why: &str) -> Option<String> {
    let (event, number) = pull_request_of(why)?;
    Some(match event {
        PrEvent::Opened => format!("GitHub: pull request #{number} was opened in this project's repository."),
        PrEvent::ReviewRequested => format!("GitHub: a review of pull request #{number} was asked of you."),
        PrEvent::ChecksFailed => format!("GitHub: the checks of your pull request #{number} failed."),
    })
}

/// The job of a run, with the line that says what happened on GitHub put after what the agent is told to do (or alone, where it is told nothing else). Only an agent is told it: what is run for a
/// command is the command, and a line added to it would be typed into a shell.
pub(super) fn with_event(mut job: Job, schedule: &ScheduleConfig, why: &str) -> Job {
    if schedule.agent_name().is_none() {
        return job;
    }
    if let Some(line) = told(why) {
        job.prompt = Some(match job.prompt.take() {
            Some(own) if !own.trim().is_empty() => format!("{}\n\n{line}", own.trim_end()),
            _ => line,
        });
    }
    job
}
