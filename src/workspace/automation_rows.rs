//! Which rows of the palette are about the automations, and where each is listed. A row stands where it does something: the list of the automations over a window that has a tab to draw it
//! over, the picker that runs one now where there is one to run, and the card of the runs where a run is news. Where it would only answer `No automation yet` or `Nothing has anything for you`
//! it is not listed, and the list and the form of a new one are the doors that stay (`Command::ShowAutomations`, `Command::NewStandingAgent`).

use crate::palette::Command;

/// What decides it, as plain values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Facts {
    /// The window has a tab. The list of the automations is a popover over the panes, and a window with none draws no popover.
    pub tab: bool,
    /// How many automations the settings file has: every window of Cursio has the same ones, whichever computer its tabs are on.
    pub automations: usize,
    /// A run of the computer of this window is news (`Workspace::run_news`).
    pub news: bool,
    /// More than one computer is open. The card of the runs is brought for the first computer that has news, and this one may not be it, so the row stays where it cannot tell.
    pub elsewhere: bool,
}

/// Whether `command` is listed for a window that stands as `facts` says. A command that is not about the automations is listed as it was.
pub(super) fn listed(command: Command, facts: Facts) -> bool {
    match command {
        Command::ShowAutomations => facts.tab,
        Command::RunSchedule => facts.automations > 0,
        Command::ShowScheduleRuns => facts.news || facts.elsewhere,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The commands that are about the automations, which the table below walks.
    const ROWS: [Command; 4] = [Command::ShowAutomations, Command::RunSchedule, Command::ShowScheduleRuns, Command::NewStandingAgent];

    /// Every state of the four facts, the few values of each that tell the cases apart.
    fn states() -> Vec<Facts> {
        let mut all = Vec::new();
        for tab in [false, true] {
            for automations in [0, 1, 5] {
                for news in [false, true] {
                    for elsewhere in [false, true] {
                        all.push(Facts { tab, automations, news, elsewhere });
                    }
                }
            }
        }
        all
    }

    #[test]
    fn a_row_about_the_automations_is_listed_where_it_does_something_and_never_where_it_could_only_say_there_is_nothing() {
        for facts in states() {
            let shown: Vec<Command> = ROWS.into_iter().filter(|command| listed(*command, facts)).collect();
            // The form of a new one is the door that is always there, so a person who typed the word is never left with no row at all.
            assert!(shown.contains(&Command::NewStandingAgent), "{facts:?}: {shown:?}");
            // The list is drawn over the panes of a window that has a tab, whatever the list holds: with no automation it is the page that says how to make one.
            assert_eq!(shown.contains(&Command::ShowAutomations), facts.tab, "{facts:?}");
            // A picker of the automations to run needs one to pick.
            assert_eq!(shown.contains(&Command::RunSchedule), facts.automations > 0, "{facts:?}");
            // The card of the runs needs a run that is news, here or on another computer that may have it.
            if !facts.news && !facts.elsewhere {
                assert!(!shown.contains(&Command::ShowScheduleRuns), "no run to show: {facts:?}");
            }
            if facts.news {
                assert!(shown.contains(&Command::ShowScheduleRuns), "a run is news: {facts:?}");
            }
        }
    }

    #[test]
    fn what_a_person_made_has_a_door_in_every_state_of_the_window() {
        // The state the owner saw (his A1405): the window's menu is not drawn (a window with its list at an edge and nothing waiting), and an agent has made an automation. The list has a row
        // in the palette over every window that can draw it, and where none can, the form's row is the way to the page of the automations.
        for facts in states().into_iter().filter(|facts| facts.automations > 0) {
            let doors: Vec<Command> = [Command::ShowAutomations, Command::NewStandingAgent].into_iter().filter(|command| listed(*command, facts)).collect();
            assert!(!doors.is_empty(), "no door to what was made: {facts:?}");
            if facts.tab {
                assert!(doors.contains(&Command::ShowAutomations), "the list itself has a door: {facts:?}");
            }
        }
    }

    #[test]
    fn a_command_that_is_not_about_the_automations_is_listed_in_every_state() {
        for facts in states() {
            for command in [Command::OpenSettings, Command::NewTab, Command::Notices, Command::OpenSubscriptions] {
                assert!(listed(command, facts), "{command:?}: {facts:?}");
            }
        }
    }
}
