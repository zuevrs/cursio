//! The rows of the palette that are listed only where a press goes somewhere: Next and Previous tab, Answer the waiting agent, Go to the waiting agent, Fold other projects and Unfold the projects' tabs,
//! the commands of the blocks of a shell, and the door to the menu of a Thread's model chip. Each was listed in every window, and pressed where there was nothing to go to it did nothing, or only said so in the corner or on the pill.
//!
//! The answers are what the handler of each command would find, asked without a window (the lines of the palette are made without one) and from the same functions where the handler has them
//! (`projects_to_fold`). The one place that lists a command is the `match` of `Workspace::palette_entries`: it has an arm for each question here, and none for each command. A row is left out only
//! where no press of it could do anything: where a press does something in some state, its question says yes in that state.

use super::*;
use crate::reasons::{Reason, Spot};

/// What waits for the person, as far as a window can tell it: what the rows `Answer the waiting agent` and `Go to the waiting agent` are listed by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Waits {
    /// An agent of the tab in front waits: it asks, finished and was not looked at, or failed (`rail::waiting_order`, which the jump key goes through).
    pub(in crate::workspace) in_this_tab: bool,
    /// One waits in another tab of this window or on another computer that is open, or may wait on a computer that is only watched (its agents are asked by the shell, which a window cannot do, so
    /// a watched computer that is not open counts as one that may).
    pub(in crate::workspace) beyond: bool,
    /// An agent that runs outside Cursio asks: the rail has its card, and there is no pane of ours to go to.
    pub(in crate::workspace) outside: bool,
    /// A run of an Automation waits on the person: the rail lists the runs after the agents, and the inbox key brings the card of the first entry.
    pub(in crate::workspace) run: bool,
}

impl Waits {
    /// Whether the row of `command` is listed. The inbox key brings the card of whoever wants the person most, wherever it is, and has nothing to bring where nothing waits; the jump key goes to a
    /// pane that is not in the tab in front, and where there is none it says so on the pill, which the person who typed its name in the palette has no use for.
    pub(in crate::workspace) fn lists(self, command: Command) -> bool {
        match command {
            Command::AnswerAgents => self.in_this_tab || self.beyond || self.outside || self.run,
            Command::NextWaiting => self.beyond,
            _ => true,
        }
    }
}

impl Workspace {
    /// Whether `Next tab` and `Previous tab` have a tab to go to: the question `step_tab` answers by going. A stop beside the tab in front along the list at the side (and the rows of the computers
    /// under it, which the keys walk too), or a tab along the strip that is not folded away. A list that is put away may not be the one that the keys walk (`listed_tabs` asks the window's width),
    /// so a place in either is a place: the row is left out only where no key has one.
    pub(in crate::workspace) fn tabs_to_step_to(&self, cx: &gpui_kit::App) -> bool {
        if (0..self.tabs.len()).any(|ix| ix != self.active && !self.tab_folded(ix)) {
            return true;
        }
        let Some(order) = self.listed_tabs_now(cx) else { return false };
        order.iter().any(|ix| *ix != self.active) || self.other_computers_have_rows(cx)
    }

    /// What waits for the person, in this window and on the computers beside it.
    pub(in crate::workspace) fn waits(&self, cx: &gpui_kit::App) -> Waits {
        let here = self.front_panes();
        let (mut in_this_tab, mut beyond) = (false, false);
        for key in rail::waiting_order(&self.rail_agents(cx)) {
            if here.contains(&key) {
                in_this_tab = true;
            } else {
                beyond = true;
            }
        }
        Waits {
            in_this_tab,
            beyond: beyond || self.other_computers_wait(cx) || self.watches_a_computer_that_is_not_open(cx),
            outside: self.elsewhere_waiting() > 0,
            run: self.a_run_needs_the_person(),
        }
    }

    /// Whether an open computer other than this window's has something that waits: its chip says that panes of it ask for a look (`Machines::set_attention`: every window tells its own count), or
    /// a tab of it that its window told the list of is one that asks, finished or failed (what `rail::waiting_order` takes).
    fn other_computers_wait(&self, cx: &gpui_kit::App) -> bool {
        let machines = self.machines.read(cx);
        let own: Option<&str> = match &self.machine {
            Some(name) => Some(name.as_str()),
            None => machines.chips.first().map(|chip| -> &str { chip.name.as_ref() }),
        };
        machines.chips.iter().any(|chip| {
            let name: &str = chip.name.as_ref();
            Some(name) != own
                && (chip.attention > 0 || machines.tabs_of(name).iter().any(|row| matches!(row.look, rail::Look::Waiting | rail::Look::Done | rail::Look::Error)))
        })
    }

    /// Whether a computer that the config says to watch (`watch = true`, and not disconnected) has no open window of its own here: the shell asks it for its agents, which this window does not see.
    fn watches_a_computer_that_is_not_open(&self, cx: &gpui_kit::App) -> bool {
        let machines = self.machines.read(cx);
        self.config
            .machines
            .iter()
            .filter(|machine| machine.watch && !crate::machines::presence::is_in(&self.config.computers_disconnected, &machine.name))
            .any(|machine| {
                !machines.chips.iter().any(|chip| {
                    let name: &str = chip.name.as_ref();
                    name == machine.name.as_str() && chip.status == crate::machines::Status::Ready
                })
            })
    }

    /// Whether a run of an Automation of this computer waits on the person (`runs_asking`).
    pub(in crate::workspace) fn a_run_needs_the_person(&self) -> bool {
        self.runs_asking() > 0
    }

    /// Whether the pane with the keyboard can be given text by the search (the name of a file that is picked, a line of the history): a Thread takes it in its field and a Terminal on its line. The
    /// Browser has neither, since the shell under it is nobody's (`paste_into_focused`), and a window with no tab has no pane at all.
    pub(in crate::workspace) fn front_takes_text(&self) -> bool {
        self.focused_pane().is_some_and(|pane| pane.browser.is_none())
    }

    /// Says why a press of a row that puts text in the pane in front had nowhere to go (`front_takes_text`).
    pub(in crate::workspace) fn say_nothing_takes_it(&mut self, cx: &mut Context<Self>) {
        self.say_plain_here(Reason::NoPaneToTakeIt.at(Spot::Notice).to_string(), cx);
    }

    /// Whether the pane `id` is a Terminal: not a Thread, not a Browser and not the page of a new tab. The blocks of a shell (its prompts and what its commands printed) are a Terminal's.
    pub(in crate::workspace) fn pane_is_a_terminal(&self, id: PaneId) -> bool {
        self.can_reset_terminal(id)
    }

    /// The Thread in the pane with the keyboard, where the chip of its model opens the first menu (the model, how much it thinks and the mode): what Command-/ asks for from the field. None over a
    /// Terminal, a Browser or no pane, over a Thread whose agent is not up or has nothing to change (its foot has no chip), and over one whose chip opens a single list or none.
    pub(in crate::workspace) fn thread_with_a_model_menu(&self, cx: &gpui_kit::App) -> Option<Entity<crate::chat_ui::ChatView>> {
        let pane = self.panes.get(&self.tabs.get(self.active)?.focused)?;
        let chat = pane.chat.clone().filter(|_| pane.shows_chat())?;
        chat.read(cx).foot_opens_a_menu(cx).then_some(chat)
    }

    /// The press of `Change model, effort or mode`: the chip of the Thread opens its first menu at the next draw, as the key does. Where there is no such Thread (a key that the person gave
    /// to the row, pressed over a Terminal) the pane says so, and nothing else happens.
    pub(in crate::workspace) fn open_the_model_menu(&mut self, cx: &mut Context<Self>) {
        match self.thread_with_a_model_menu(cx) {
            Some(chat) => chat.update(cx, |chat, cx| chat.ask_model_menu_by_key(cx)),
            None => self.say_plain_here(Reason::NoModelMenu.at(Spot::Notice).to_string(), cx),
        }
    }
}
