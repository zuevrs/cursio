//! The commands that an agent's own screen has and that a Thread answers by what the window already holds, never by words for the model (b2398, b2399, b2400, b2401): `/copy` puts the last answer on the
//! clipboard, as the button under it does; `/skills` opens the sheet of Customize that the link at the foot of the `/` menu opens; `/help` puts a card in the Thread that lists the commands of this
//! Thread; `/exit` and `/quit` close the pane of the Thread as a press on its x does, asking first where an agent works; `/upgrade` runs the update that the Agents page's `Update` runs for the
//! Thread's agent and says how it went (it is found by typing its word, as `/exit` is: it runs an installer). The commands of the window's own that ask the agent for something are
//! `chat_offer::Builtin`'s; these do nothing of the kind, so the agent need not be up for them, and the `/` menu lists them with the window's own (`woven`). A command or a skill that the agent
//! advertises under the same name is the agent's (Codex has a `/skills` of its own): no row and no word of ours takes its place.

use crate::chat::{Command, HelpCard, HelpRow};
use crate::chat_offer::{Offer, Section, Skill, Talk};

/// How many rows of the `/` menu the card of `/help` is made from: far more than the menu shows at once, so that every command that an agent advertises is in it.
pub(super) const HELP_MOST: usize = 500;

/// One of the commands that only the window has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Door {
    /// The last answer goes to the clipboard, as the button under it puts it there.
    Copy,
    /// The sheet of Customize on its Skills pill, narrowed to the agent of the Thread, where the link `Manage skills...` at the foot of the `/` menu takes the person.
    Skills,
    /// A card in the Thread lists the commands of this Thread.
    Help,
    /// The pane of the Thread is closed, as a press on its x closes it (`ChatEvent::CloseThread`). The agent's screens end their program by this word; here it ends the Thread.
    Exit,
    /// `/quit`, the same as `/exit`: some agents' screens have the one, some the other.
    Quit,
    /// The agent of the Thread is updated by the line its card has for it, the one that `Update` on the Agents page runs (`ChatEvent::UpdateAgent`); the Thread says in one line how it went. The cards of some
    /// agents list `upgrade` among the words of their own screens (`screen_only`); the door takes that row's place, and an agent that advertises an `/upgrade` of its own keeps it (`theirs`).
    Upgrade,
}

impl Door {
    /// Every door, in the order the `/` menu lists them.
    pub(super) const ALL: [Door; 6] = [Door::Copy, Door::Skills, Door::Help, Door::Exit, Door::Quit, Door::Upgrade];

    /// The name after the slash.
    pub(super) fn name(self) -> &'static str {
        match self {
            Door::Copy => "copy",
            Door::Skills => "skills",
            Door::Help => "help",
            Door::Exit => "exit",
            Door::Quit => "quit",
            Door::Upgrade => "upgrade",
        }
    }

    /// Whether a bare slash lists it. `/exit` and `/quit` close the pane, and `/upgrade` runs an installer, so they are found by typing the word and never stand in a list that the arrow keys and Return
    /// walk through, where one Return too many would close the Thread or begin an update (`/help` does not list them either: it says what the menu says).
    pub(super) fn listed_bare(self) -> bool {
        !matches!(self, Door::Exit | Door::Quit | Door::Upgrade)
    }

    /// What its row in the `/` menu says of it.
    pub(super) fn about(self) -> &'static str {
        match self {
            Door::Copy => tr!("Copy the last answer"),
            Door::Skills => tr!("Open the skills of this agent"),
            Door::Help => tr!("List the commands of this Thread"),
            Door::Exit | Door::Quit => tr!("Close this Thread"),
            Door::Upgrade => tr!("Update this agent"),
        }
    }

    /// The door that `name` is, whatever its case.
    pub(super) fn named(name: &str) -> Option<Door> {
        Door::ALL.into_iter().find(|door| door.name().eq_ignore_ascii_case(name))
    }
}

/// Whether the agent has a command called `name`, or a skill is: what is offered or said under that name is theirs (the same question as `chat_offer`'s own `Talk::has`, which that file keeps to
/// itself).
fn theirs(talk: &Talk, skills: &[Skill], name: &str) -> bool {
    talk.commands.iter().any(|command| command.name.eq_ignore_ascii_case(name)) || skills.iter().any(|skill| skill.name.eq_ignore_ascii_case(name))
}

/// The doors that this Thread answers: every one that no command or skill of the agent has the name of.
pub(super) fn open_in(talk: &Talk, skills: &[Skill]) -> Vec<Door> {
    Door::ALL.into_iter().filter(|door| !theirs(talk, skills, door.name())).collect()
}

/// The door that a message is, where it is the bare name of one and nothing else: `/copy 2` has words after the name, which are no door's, and goes where `chat_offer::said` sends it.
pub(super) fn typed(talk: &Talk, skills: &[Skill], text: &str) -> Option<Door> {
    let door = Door::named(text.trim().strip_prefix('/')?)?;
    (!theirs(talk, skills, door.name())).then_some(door)
}

/// How well a door's name goes with what was typed after the slash, as `chat_offer` ranks the names of the window's own: 0 for just that name, 1 where it begins with it or nothing was typed, 2
/// where it has it.
fn rank(typed: &str, name: &str) -> Option<u8> {
    if typed.is_empty() {
        Some(1)
    } else if name == typed {
        Some(0)
    } else if name.starts_with(typed) {
        Some(1)
    } else if name.contains(typed) {
        Some(2)
    } else {
        None
    }
}

/// The rows of the `/` menu for what was typed after the slash (`chat_offer::offers`, with the row of the agent's settings in), with the doors that go with it among the window's own: after the last
/// of them, before the agent's. The row that the agent's screen has under a name that is a door's is the door's, so it is not listed twice. The second list says, row by row, which door a row is
/// (none for every other row): a door's row is an `Offer::Command` as the agent's rows are, which is what the list draws, and the list asks the second where the part that a row stands in and what
/// choosing it does are not the agent's.
pub(super) fn woven(mut rows: Vec<Offer>, talk: &Talk, skills: &[Skill], typed: &str, most: usize) -> (Vec<Offer>, Vec<Option<Door>>) {
    let typed = crate::fold::lower(typed);
    let mut ours: Vec<(u8, Door)> = open_in(talk, skills)
        .into_iter()
        .filter(|door| !typed.is_empty() || door.listed_bare())
        .filter_map(|door| rank(&typed, door.name()).map(|rank| (rank, door)))
        .collect();
    ours.sort_by_key(|(rank, _)| *rank);
    rows.retain(|row| !matches!(row, Offer::TerminalOnly(away) if ours.iter().any(|(_, door)| door.name().eq_ignore_ascii_case(away.name))));
    let mut doors: Vec<Option<Door>> = vec![None; rows.len()];
    let at = rows.iter().take_while(|row| matches!(row, Offer::Builtin(_) | Offer::Window(_) | Offer::Settings(_))).count();
    let (after_rows, after_doors) = (rows.split_off(at), doors.split_off(at));
    rows.extend(ours.iter().map(|(_, door)| Offer::Command(Command { name: door.name().to_string(), about: door.about().to_string(), hint: None })));
    doors.extend(ours.iter().map(|(_, door)| Some(*door)));
    rows.extend(after_rows);
    doors.extend(after_doors);
    rows.truncate(most);
    doors.truncate(most);
    (rows, doors)
}

/// The part of the `/` menu that each row stands in, for the quiet heads between the parts: a door's row stands among the window's own, though it is of the shape of the agent's rows, which
/// is all that `Offer::section` can see of it.
pub(super) fn sections(rows: &[Offer], doors: &[Option<Door>]) -> Vec<Option<Section>> {
    rows.iter().enumerate().map(|(at, row)| if doors.get(at).copied().flatten().is_some() { Some(Section::Thread) } else { row.section() }).collect()
}

/// Whether a quiet head stands over each part of the list: where it has more than one, and over the earlier Threads under the files, as `Section::parted` says for the parts that `Offer::section`
/// gives, here for the parts as `sections` has them.
pub(super) fn parted(sections: &[Option<Section>]) -> bool {
    let parts: Vec<Section> = sections.iter().flatten().copied().collect();
    parts.windows(2).any(|pair| pair[0] != pair[1]) || parts.contains(&Section::Threads)
}

/// What `/help` lists, made of the rows that the `/` menu lists for a bare slash (`woven`, with every row): the window's own commands, the row of the agent's settings and the doors in the window's
/// part, the agent's commands in the agent's. The skills of the folders are no commands of the Thread (`/skills` opens them), and a command of the agent's screen that a Thread cannot run is not
/// listed by a bare slash, so neither is here.
pub(super) fn help_of(who: &str, rows: &[Offer], doors: &[Option<Door>]) -> HelpCard {
    let mut card = HelpCard { who: who.to_string(), window: Vec::new(), agent: Vec::new() };
    for (at, offer) in rows.iter().enumerate() {
        let row = HelpRow { name: offer.title(), note: offer.note() };
        match offer {
            Offer::Builtin(_) | Offer::Window(_) | Offer::Settings(_) => card.window.push(row),
            Offer::Command(_) if doors.get(at).copied().flatten().is_some() => card.window.push(row),
            Offer::Command(_) => card.agent.push(row),
            _ => {}
        }
    }
    card
}
