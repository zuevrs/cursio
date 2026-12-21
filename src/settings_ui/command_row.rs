//! The "Command line" row of the Terminal page (build84, c1): the `cursio` command on the person's own PATH, so that a terminal outside
//! Cursio, and the panes inside it, can run `cursio`, `cursio .` and `cursio -e`.
//!
//! What it shows is read from `command_link::state` for the Mac it acts on (`command_link::world`: this Mac, or a made-up one in tests,
//! scripts and pictures). The login shell is asked what the PATH is the first time the page is shown and again after five minutes, out
//! of the way of the window: until it answers the row says it is looking. What each press does is `command_link::install` and `remove`,
//! which never replace a file that is not Cursio's own link and never ask for a password; where nothing can be done the row gives the
//! command to copy. Nothing here writes `config.toml`: the link is the state.

use super::*;
use crate::command_link::first_run::{self, Marker};
use crate::command_link::world::{Made, World};
use crate::command_link::{self, OnWindows, Outside, State};
use gpui_kit::ClipboardItem;
use std::path::Path;
use std::time::{Duration, Instant};

/// The row's name.
pub(super) const COMMAND_LINE_TITLE: &str = tr_const!("Command line");
/// What a search finds the row by.
pub(super) const COMMAND_LINE_WORDS: &str =
    "command line cursio command path shell terminal link symlink install uninstall remove repair usr local bin homebrew type open folder here tab run any terminal iterm";
/// How long what the shell said of its PATH is kept before the shell is asked again.
const KEEP: Duration = Duration::from_secs(300);

/// What a button of the row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Install,
    Repair,
    Remove,
    Copy,
    Again,
}

impl Press {
    fn label(self) -> &'static str {
        match self {
            Press::Install => tr!("Install the cursio command"),
            Press::Repair => tr!("Repair"),
            Press::Remove => tr!("Remove"),
            Press::Copy => tr!("Copy the command"),
            Press::Again => tr!("Try again"),
        }
    }

    /// The name a script presses it by.
    fn probe(self) -> &'static str {
        match self {
            Press::Install => "command-line-install",
            Press::Repair => "command-line-repair",
            Press::Remove => "command-line-remove",
            Press::Copy => "command-line-copy",
            Press::Again => "command-line-again",
        }
    }

    /// What it is drawn as: the way forward is a button, the way back and the small helps are quiet.
    fn kind(self) -> Kind {
        match self {
            Press::Install | Press::Repair => Kind::Secondary,
            Press::Remove | Press::Copy | Press::Again => Kind::Quiet,
        }
    }
}

/// What the row knows besides how the disk stands: what the first run did about the link (`command_link::first_run`), where a copy that is not in
/// Applications stands, with the line for a person to run where there is one, and, on a Windows, where this program is and whether the PATH finds a `cursio`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Facts {
    pub first: Option<Marker>,
    pub outside: Option<(Outside, Option<String>)>,
    pub windows: Option<OnWindows>,
}

/// What the row shows for one state: the words under the title, whether they say something went wrong, the buttons, and the line a
/// script reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RowView {
    pub detail: String,
    pub wrong: bool,
    pub presses: Vec<Press>,
    pub describe: String,
}

/// The app that a program belongs to, for a line that names where a link goes: `/Applications/Cursio.app`, not its program.
fn app_of(program: &Path) -> &Path {
    program.ancestors().nth(3).unwrap_or(program)
}

/// What the row says for how things stand (none while the shell is still being asked) and for what the last press said (its words, and
/// whether it went wrong). Paths are written from the home folder as the person says them.
pub(super) fn row_view(standing: Option<&State>, said: Option<&(String, bool)>, home: &Path, facts: &Facts) -> RowView {
    // On a Windows Cursio makes no link and asks no shell: the row says what `cursio doctor` says of the PATH, with nothing to press, whatever a Mac would say of how the disk stands.
    let (detail, presses, describe) = match (standing, facts.windows.as_ref()) {
        (Some(_), Some(on)) => (command_link::windows_words(on), Vec::new(), windows_describe(on)),
        _ => standing_view(standing, home, facts),
    };
    match said {
        Some((words, wrong)) => RowView { detail: words.clone(), wrong: *wrong, presses, describe: format!("{describe}, said \"{words}\"") },
        None => RowView { detail, wrong: false, presses, describe },
    }
}

/// What a script reads of a Windows: whether the PATH finds a `cursio`, and where. The two openings are words of the dump (like `checking`) and not of the window, so they stand by themselves.
const DESCRIBE_ON_PATH: &str = "windows on the path";
const DESCRIBE_OFF_PATH: &str = "windows not on the path this program";

fn windows_describe(on: &OnWindows) -> String {
    match &on.on_path {
        Some(at) => format!("{DESCRIBE_ON_PATH} {at}"),
        None => format!("{DESCRIBE_OFF_PATH} {}", on.exe),
    }
}

/// The words, the buttons and the line of a script for a Mac that stands in the state `standing` says (none while the shell is still being asked).
fn standing_view(standing: Option<&State>, home: &Path, facts: &Facts) -> (String, Vec<Press>, String) {
    let shown = |path: &Path| command_link::shown(path, Some(home));
    match standing {
        None => (tr!("Looking at your shell\u{2026}").to_string(), Vec::new(), "checking".to_string()),
        // A person who removed the link is not given one again by Cursio itself: the row says so, and the button is theirs.
        Some(State::Missing { place: Some(place) }) if facts.first == Some(Marker::Removed) => (
            tr_f!("Lets any terminal run cursio: a link in {}. You removed it, so Cursio does not put it back by itself", shown(place)),
            vec![Press::Install],
            format!("missing, place {}, removed by you", shown(place)),
        ),
        Some(State::Missing { place: Some(place) }) => (
            tr_f!("Lets any terminal run cursio: a link in {}", shown(place)),
            vec![Press::Install],
            format!("missing, place {}", shown(place)),
        ),
        Some(State::Missing { place: None }) => (
            tr!("None of the folders your shell looks in is open to Cursio without a password: copy the command and run it yourself").to_string(),
            vec![Press::Copy],
            "missing, no place".to_string(),
        ),
        // What Cursio did by itself at its first run is told, so that a link that the person did not ask for is not a surprise, and Remove is there.
        Some(State::Linked { at }) if facts.first == Some(Marker::Linked) => (
            tr_f!("Cursio linked it when it first ran: {} goes to this app", shown(at)),
            vec![Press::Remove],
            format!("linked at the first run, {}", shown(at)),
        ),
        Some(State::Linked { at }) => (
            tr_f!("On your PATH: {} goes to this app", shown(at)),
            vec![Press::Remove],
            format!("linked, {}", shown(at)),
        ),
        // A link to an app that is gone is nobody's: Repair mends it and Remove takes it. A link to an app that is there and is not this one is another install's, and a Remove leaves it where it is (`command_link::owned`): the row
        // says before a press that it stays, and offers no Remove that would do nothing. Repair is a button of its own and stays: it puts this app over the link, which is the person's word, and is made only over the link that was shown.
        Some(State::Stale { at, to, another }) => (
            if *another {
                tr_f!("{} goes to {}, another install of Cursio, so Cursio leaves it as it is. Repair makes it go to this app", shown(at), shown(app_of(to)))
            } else {
                tr_f!("{} goes to {}, which is not this app", shown(at), shown(app_of(to)))
            },
            if *another { vec![Press::Repair] } else { vec![Press::Repair, Press::Remove] },
            format!("stale, {} to {}{}", shown(at), shown(to), if *another { " kept by another install" } else { "" }),
        ),
        Some(State::Elsewhere { at }) => (
            tr_f!("{} runs when you type cursio: Cursio leaves it as it is", shown(at)),
            Vec::new(),
            format!("elsewhere, {}", shown(at)),
        ),
        // A copy that is not in Applications is left alone, with the reason in one line and, where a link to it would last, the line to run.
        Some(State::NotInApplications) => match &facts.outside {
            Some((kind, by_hand)) => (
                command_link::outside_words(*kind, by_hand.as_deref()),
                if by_hand.is_some() { vec![Press::Copy] } else { Vec::new() },
                format!("not in applications, {}", match kind {
                    Outside::Image => "on a disk image",
                    Outside::Moved => "moved by macOS",
                    Outside::Elsewhere => "in another folder",
                }),
            ),
            None => (tr!("Available when Cursio is in Applications").to_string(), Vec::new(), "not in applications".to_string()),
        },
        Some(State::Unknown) => (
            tr!("Cursio could not ask your shell where it looks for commands").to_string(),
            vec![Press::Again],
            "unknown".to_string(),
        ),
    }
}

/// What the page knows of the command: the Mac as it was asked, how it stood, and what the last press said.
pub(super) struct CommandLine {
    world: Option<World>,
    /// Which made-up Mac `world` is, when it is one.
    made: Option<Made>,
    asked: Option<Instant>,
    standing: Option<State>,
    said: Option<(String, bool)>,
    /// What the first run did and where this copy stands (`Facts`): read from the data folder where the Mac is this one, and kept in memory where it is
    /// made up, so that a test or a script never writes the mark of the machine it runs on.
    facts: Facts,
    looking: Option<Task<()>>,
    /// The page was shown again: how the disk stands is read again, the shell is not asked unless it has been long.
    dirty: bool,
}

impl Default for CommandLine {
    fn default() -> CommandLine {
        CommandLine { world: None, made: None, asked: None, standing: None, said: None, facts: Facts::default(), looking: None, dirty: true }
    }
}

impl CommandLine {
    /// The words of the row now.
    pub(super) fn view(&self) -> RowView {
        let home = self.world.as_ref().map(|world| world.home().to_path_buf()).unwrap_or_default();
        row_view(self.standing.as_ref(), self.said.as_ref(), &home, &self.facts)
    }

    /// What the page knows of the first run and of where this copy stands, read again: the mark from the data folder where the Mac is this one (the
    /// one in memory stays where it is made up).
    fn learn(&mut self) {
        let Some(world) = self.world.as_ref() else {
            return;
        };
        if self.made.is_none() {
            self.facts.first = first_run::read(&crate::config::data_dir());
        }
        self.facts.outside = world.outside();
        self.facts.windows = world.windows().cloned();
    }

    /// Keeps what a press did to the link: the mark in the data folder where the Mac is this one, and in memory either way.
    fn keep(&mut self, marker: Marker) {
        if self.made.is_none() {
            first_run::write(&crate::config::data_dir(), marker);
        }
        self.facts.first = Some(marker);
    }

    /// The page is shown (again): the next look reads the disk anew, and what the last press said is let go.
    pub(super) fn show_again(&mut self) {
        self.dirty = true;
        self.said = None;
    }

    /// An Install, a Repair or a Remove that was pressed: what was done, or why it was not, is kept to be said under the title, and how the link stands is read again. A press acts on what stands on the disk when it is
    /// pressed and not on what the row showed: a Remove takes only the links of this install (`command_link::owned`), and an Install or a Repair is not made over a link that is not the one that the row showed
    /// (`command_link::install_shown`), so a link that another install made in between is left, and the row then says what it is.
    fn act(&mut self, press: Press) {
        let Some(world) = self.world.as_ref() else {
            return;
        };
        let home = world.home().to_path_buf();
        // A Remove that took one link and was refused the next is a Remove all the same: the person said it, so it is kept for that too.
        let mut partly = false;
        let said = match press {
            Press::Remove => world
                .remove()
                .map(|gone| match gone.as_slice() {
                    [] => tr!("There was no link of Cursio's to remove.").to_string(),
                    [one] => tr_f!("Removed the link at {}.", command_link::shown(one, Some(&home))),
                    many => tr_f!("Removed {} links of Cursio's.", many.len()),
                })
                .map_err(|refused| {
                    partly = refused.taken > 0;
                    refused.words
                }),
            _ => {
                let made = match self.standing.as_ref() {
                    Some(seen) => world.install_shown(seen),
                    None => world.install(),
                };
                made.map(|done| done.says(Some(&home)))
            }
        };
        self.standing = Some(world.state());
        // What the person did is kept: a Remove is the word that Cursio makes no link by itself again, and an Install or a Repair makes the link theirs.
        if said.is_ok() || partly {
            self.keep(if press == Press::Remove { Marker::Removed } else { Marker::Asked });
        }
        self.said = Some(match said {
            Ok(words) => (words, false),
            Err(words) => (words, true),
        });
    }
}

impl SettingsView {
    /// Looks at the command as the page is drawn, once for each time the page is shown: the disk is read at once; the login shell is asked
    /// out of the way of the window, the first time and when what it said is old. A made-up Mac answers at once and is asked nothing.
    pub(super) fn look_at_command_line(&mut self, cx: &mut Context<Self>) {
        let line = &mut self.command_line;
        if !line.dirty || line.looking.is_some() {
            return;
        }
        if let Some(made) = command_link::world::made_up_wanted() {
            // A press changes the made-up Mac, and the page keeps it for as long as it is the same window; a test that chose another one
            // is given that one.
            if line.made != Some(made) || line.world.is_none() {
                line.world = Some(World::made_up(made));
                line.made = Some(made);
                line.asked = Some(Instant::now());
            }
            line.standing = line.world.as_ref().map(World::state);
            line.learn();
            line.dirty = false;
            return;
        }
        let fresh = line.asked.is_some_and(|at| at.elapsed() < KEEP);
        if let (true, Some(world)) = (fresh, line.world.as_ref()) {
            line.standing = Some(world.state());
            line.learn();
            line.dirty = false;
            return;
        }
        line.standing = None;
        line.dirty = false;
        line.looking = Some(cx.spawn(async move |this, cx| {
            let world = cx.background_executor().spawn(async { World::real() }).await;
            let _ = this.update(cx, |this, cx| {
                let line = &mut this.command_line;
                line.standing = Some(world.state());
                line.world = Some(world);
                line.learn();
                line.asked = Some(Instant::now());
                line.looking = None;
                cx.notify();
            });
        }));
    }

    /// A button of the row was pressed. What was done, or why it was not, goes under the title until the page is shown again.
    pub(super) fn command_line_press(&mut self, press: Press, cx: &mut Context<Self>) {
        let line = &mut self.command_line;
        match press {
            Press::Again => {
                line.world = None;
                line.made = None;
                line.asked = None;
                line.said = None;
                line.dirty = true;
            }
            Press::Copy => {
                if let Some(command) = line.world.as_ref().and_then(World::by_hand) {
                    cx.write_to_clipboard(ClipboardItem::new_string(command));
                    line.said = Some((tr!("Copied: paste it in a terminal and press Return").to_string(), false));
                }
            }
            Press::Install | Press::Repair | Press::Remove => line.act(press),
        }
        cx.notify();
    }

    /// The row: its words under the title, and the buttons that fit how things stand.
    pub(super) fn command_line_item(&self, cx: &mut Context<Self>) -> Item {
        let view = self.command_line.view();
        let tone = if view.wrong { self.theme.danger } else { self.theme.text_dim };
        let buttons = view.presses.into_iter().map(|press| {
            named(
                widgets::button(press.probe(), press.label(), press.kind(), self.theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.command_line_press(press, cx))),
                move || press.probe().to_string(),
            )
        });
        let control = div().flex().items_center().gap(px(controls::MD)).children(buttons.collect::<Vec<_>>());
        drawn(self.row_told(tr!(COMMAND_LINE_TITLE), Some((SharedString::from(view.detail), tone)), COMMAND_LINE_WORDS, control))
    }

    /// What a script reads of the row.
    pub(super) fn command_line_describe(&self) -> String {
        format!("  command line: {}\n", self.command_line.view().describe)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod first_run_tests;

#[cfg(test)]
mod windows_tests;
