//! The profiles of the config in the menu of the `+` (build150 t2, research31d R10): each is a line of the menu under the closed tabs, and a press opens a Thread
//! tab that starts the profile's agent with its model, effort and mode. They go on the start line as Cursio's own words (`cursio acp --model M --effort E
//! --mode D`, `profiles::line_with`): the agent is asked for them once its session is up and before anything is said to it, as a person's own picks in the
//! Thread's menu would be, and a word that the agent does not offer ends the start with the list that it does offer (the Thread shows that, as it shows any
//! start that fails), so a profile never starts an agent in a mode that was not asked for. A profile whose agent is not here is a grey line that says so and
//! does nothing; one that names no agent of the nine is not listed at all (Settings, Agents says why).
//!
//! The window of another computer lists none: what a Thread there is made of is not known from here (`agent_list_for`, as the list of agents).

use super::*;
use crate::catalogue::{self, Kind as EntryKind};
use crate::config::ProfileConfig;
use crate::vendors;

/// One line of the menu: the profile, what it starts (or why it cannot be started), and whether the line is grey.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ProfileLine {
    pub name: String,
    pub detail: String,
    pub grey: bool,
}

impl Workspace {
    /// The profiles of the config for the menu of the plus, in the order of the file.
    pub(super) fn profile_lines(&self) -> Vec<ProfileLine> {
        if self.machine.is_some() {
            return Vec::new();
        }
        let merged = catalogue::merged(&self.config);
        let dirs = agents::search_dirs();
        self.config
            .profiles
            .iter()
            .filter_map(|profile| {
                let card = profile.card()?;
                let name = card.spec().display_name;
                let entry = merged.entries.iter().find(|entry| vendors::by_name(&entry.name) == Some(card));
                let (detail, grey) = match entry {
                    Some(entry) if entry.kind == EntryKind::Acp && catalogue::standing(entry, &dirs, &self.found).can_start() => (profile.summary(), false),
                    Some(entry) if entry.kind == EntryKind::Acp => (format!("{name} is not installed here"), true),
                    _ => (format!("{name} has no Thread here"), true),
                };
                Some(ProfileLine { name: profile.name.clone(), detail, grey })
            })
            .collect()
    }

    /// A line of the profiles was pressed: a new Thread tab, in the folder of the pane in front, whose agent is started with the profile's model, effort and
    /// mode. A profile that cannot be started from says why in a line of the window, and no tab opens.
    pub(super) fn open_profile_tab(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        let Some(profile) = ProfileConfig::find(&self.config.profiles, name).cloned() else {
            self.say_here(format!("no profile is called {name}"), true, cx);
            return None;
        };
        if let Some(line) = self.profile_lines().into_iter().find(|line| line.name == profile.name && line.grey) {
            self.say_here(format!("{}: {}", profile.name, line.detail), true, cx);
            return None;
        }
        let card = profile.card()?;
        let merged = catalogue::merged(&self.config);
        let entry = merged.entries.iter().find(|entry| vendors::by_name(&entry.name) == Some(card))?.clone();
        let start = crate::agents::StartLine::Thread(entry.start_line());
        let line = match crate::profiles::line_with(start, card, profile.model.as_deref(), profile.effort.as_deref(), profile.mode.as_deref()) {
            Ok((line, _)) => line,
            Err(why) => {
                self.say_here(format!("{}: {why}", profile.name), true, cx);
                return None;
            }
        };
        let cwd = self.current_directory(cx);
        self.start_thread_tab(cwd, &entry, line, window, cx)
    }
}
