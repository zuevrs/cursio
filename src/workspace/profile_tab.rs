//! The profiles of the config in the menu of the `+` (build150 t2, research31d R10): each is a line of the menu under the closed tabs, and a press opens a Thread
//! tab that starts the profile's agent with its model, effort and mode. They go on the start line as Cursio's own words (`cursio acp --model M --effort E
//! --mode D`, `profiles::line_with`): the agent is asked for them once its session is up and before anything is said to it, as a person's own picks in the
//! Thread's menu would be, and a model or a mode that the agent does not offer ends the start with the list that it does offer (the Thread shows that, as it shows any
//! start that fails), so a profile never starts an agent in a mode that was not asked for; an effort that it does not offer changes nothing of what it may do, so it is left out
//! and the agent begins at its own level. A profile whose agent is not here is a grey line that says so and
//! does nothing; one that names no agent that Cursio knows is not listed at all (Settings, Agents says why).
//!
//! The window of another computer lists none: what a Thread there is made of is not known from here (`agent_list_for`, as the list of agents).

use super::*;
use crate::catalogue::{self, Kind as EntryKind};
use crate::config::ProfileConfig;
use crate::vendors;

#[cfg(test)]
thread_local! {
    /// Where a test says its programs are (a window is one thread, so one say for each test): no folder at all, so that only what `Workspace::found` holds
    /// is installed, whatever the Mac under the test has.
    static PROGRAMS_ARE_IN: std::cell::RefCell<Option<Vec<PathBuf>>> = const { std::cell::RefCell::new(None) };
}

/// A test that holds this has no program on any path, until it is dropped.
#[cfg(test)]
pub(super) struct NoProgramsOnPath;

#[cfg(test)]
impl NoProgramsOnPath {
    pub(super) fn new() -> NoProgramsOnPath {
        PROGRAMS_ARE_IN.with(|dirs| *dirs.borrow_mut() = Some(Vec::new()));
        NoProgramsOnPath
    }
}

#[cfg(test)]
impl Drop for NoProgramsOnPath {
    fn drop(&mut self) {
        PROGRAMS_ARE_IN.with(|dirs| *dirs.borrow_mut() = None);
    }
}

/// One line of the menu: the profile, what it starts (or why it cannot be started), and whether the line is grey.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ProfileLine {
    pub name: String,
    pub detail: String,
    pub grey: bool,
}

/// The rows of the palette for the profiles: one for each that can be started from here, in the order of the file. A grey profile (its agent is not installed, or has no Thread here) has no
/// row, for a press on it could only say so; its line in the menu of the `+` and the page of Settings, Agents say why.
pub(super) fn rows(lines: &[ProfileLine]) -> Vec<Entry> {
    lines.iter().filter(|line| !line.grey).map(|line| Entry::profile(&line.name, &line.detail)).collect()
}

impl Workspace {
    /// How an agent stands for the menu of the plus, which is drawn again and again: by the programs of this Mac as the window last heard of them (`catalogue::standing_kept`), which waits for no
    /// folder. A test that said where its programs are (`NoProgramsOnPath`) is asked of those folders, as it always was.
    pub(super) fn standing_here(&self, entry: &catalogue::Entry) -> catalogue::State {
        #[cfg(test)]
        if let Some(dirs) = PROGRAMS_ARE_IN.with(|dirs| dirs.borrow().clone()) {
            return catalogue::standing(entry, &dirs, &self.found);
        }
        catalogue::standing_kept(entry, &self.found)
    }

    /// The profiles of the config for the menu of the plus, in the order of the file.
    pub(super) fn profile_lines(&self) -> Vec<ProfileLine> {
        if self.machine.is_some() {
            return Vec::new();
        }
        let merged = catalogue::merged(&self.config);
        self.config
            .profiles
            .iter()
            .filter_map(|profile| {
                let card = profile.card()?;
                let name = card.spec().display_name;
                let entry = merged.entries.iter().find(|entry| vendors::by_name(&entry.name) == Some(card));
                let (detail, grey) = match entry {
                    Some(entry) if entry.kind == EntryKind::Acp && self.standing_here(entry).can_start() => (profile.summary(), false),
                    Some(entry) if entry.kind == EntryKind::Acp => (tr_f!("{name} is not installed here", name = name), true),
                    _ => (tr_f!("{name} has no Thread here", name = name), true),
                };
                Some(ProfileLine { name: profile.name.clone(), detail, grey })
            })
            .collect()
    }

    /// What a press on the profile `name` would start: the agent as the window knows it and the whole line that starts it (its Thread's line with the model,
    /// the effort and the mode on it), or why it cannot be started from here, in the words of a line of the window.
    pub(super) fn profile_start(&self, name: &str) -> Result<(catalogue::Entry, String), String> {
        let profile = ProfileConfig::find(&self.config.profiles, name).ok_or_else(|| tr_f!("no profile is called {name}", name = name))?;
        if let Some(line) = self.profile_lines().into_iter().find(|line| line.name == profile.name && line.grey) {
            return Err(line.detail);
        }
        let card = profile.card().ok_or_else(|| tr_f!("profile {} names {}, which is no agent that Cursio knows", profile.name, profile.agent))?;
        let merged = catalogue::merged(&self.config);
        let entry = merged.entries.iter().find(|entry| vendors::by_name(&entry.name) == Some(card)).cloned().ok_or_else(|| tr_f!("{} is not in the list of agents", card.spec().display_name))?;
        let start = crate::agents::StartLine::Thread(entry.start_line());
        let (line, _) = crate::profiles::line_with(start, card, profile.model.as_deref(), profile.effort.as_deref(), profile.mode.as_deref())?;
        Ok((entry, line))
    }

    /// A line of the profiles was pressed: a new Thread tab, in the folder of the pane in front, whose agent is started with the profile's model, effort and
    /// mode. A profile that cannot be started from says why in a line of the window, and no tab opens.
    pub(super) fn open_profile_tab(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        match self.profile_start(name) {
            Ok((entry, line)) => {
                let cwd = self.current_directory(cx);
                self.beginning_a_thread(|this| this.start_thread_tab(cwd, &entry, line, window, cx))
            }
            Err(why) => {
                self.say_here_error(format!("{name}: {why}"), cx);
                None
            }
        }
    }
}

#[cfg(test)]
mod rows_tests;
