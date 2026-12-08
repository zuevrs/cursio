//! Which pane a command runs in when its agent keeps its commands apart from the pane, and what is said when the pane a start names is not one of this Cursio's.
//!
//! A command that an agent runs finds its pane in `CURSIO_PANE`. That is right where the command is a child of the agent and the agent a child of the pane's shell, which is every card but
//! Hermes: its tools run their commands in a background gateway that every screen of its home shares (`VendorHooks::session_variable`), and the gateway carries the `CURSIO_*` of whoever started
//! it first. A helper that a Hermes screen asked for was then started under a pane that may be closed, may be another screen's, or may belong to another Cursio window and its server, and the
//! command said the helper's number and nothing else, so the person saw no tab and no worker and the agent said it had opened it. Three things are done about it:
//! - the pane is found from the session, the one thing that the gateway does give each command, the way a hook of such an agent finds its pane (`hooks::pane_for`: the pane that the server
//!   was told this session for, else the one whose screen shows the session's banner), and the pane of the environment is taken only when no screen is found;
//! - a start that names a pane which the server it reached does not have is refused in words that the agent can tell the person (`not_here`), where it used to be started under a parent that
//!   was not there, in a window that may be nobody's;
//! - a start that names a pane is never the start of a server (`connect_for_start`): the server that has the pane is the one to ask, and one that is gone cannot be remade by a command that
//!   only remembers it (a trial window's socket, after the window was closed, would hold the helper where nobody looks).

use crate::hooks::{self, ScreenMark};
use crate::server::Line;
use crate::vendors::VendorId;
use crate::wire::{PaneInfo, Reply, Request};
use std::sync::{Mutex, OnceLock};

/// The agent that this command runs for and the session it runs under, as the first card with a session variable finds it in `get` (the environment, or a stand-in for it). None for a command
/// of any other agent, and for a variable with nothing in it.
pub(crate) fn session_in(get: impl Fn(&str) -> Option<String>) -> Option<(VendorId, String)> {
    crate::vendors::all().iter().find_map(|&vendor| {
        let card = vendor.spec().hooks?;
        let session = get(card.session_variable()?)?;
        let session = session.trim();
        (!session.is_empty()).then(|| (vendor, session.to_string()))
    })
}

/// The pane of a command that runs under the session `mark` stands for, among the panes of the server on `line`: the pane that `hooks::pane_for` finds (told this session, or showing its
/// banner, and never two), else `named`, the pane that the environment says. A server that cannot say leaves it at `named`.
pub(crate) fn pane_over(line: &mut Line, named: Option<u32>, mark: &ScreenMark) -> Option<u32> {
    let Ok(panes) = super::panes_of(line) else { return named };
    match hooks::pane_for(&panes, mark, |pane, rows| read_screen(line, pane, rows)) {
        Ok(Some(found)) => Some(found.id),
        _ => named,
    }
}

/// The text of a pane's screen, and of what has scrolled off it when `rows` says more than the screen.
fn read_screen(line: &mut Line, pane: u32, rows: usize) -> std::io::Result<String> {
    match line.call(&Request::Read { pane, lines: rows, marked: false })? {
        Reply::Text { text, .. } => Ok(text),
        Reply::Error { message, .. } => Err(std::io::Error::other(message)),
        _ => Err(std::io::Error::other("the server answered something else")),
    }
}

/// What this process knows of where it found its pane, by the session and the pane that the environment named: one connection and a few reads per process, not per question.
type Found = ((String, Option<u32>), Option<u32>);

/// The pane that this process runs in, given `named`, the pane of its `CURSIO_PANE`: the pane of its session where its agent keeps its commands apart from the pane and a screen of the
/// server this process talks to shows that session, and `named` for every other command.
pub(crate) fn pane(named: Option<u32>) -> Option<u32> {
    static FOUND: OnceLock<Mutex<Vec<Found>>> = OnceLock::new();
    let Some((vendor, session)) = session_in(|name| std::env::var(name).ok()) else { return named };
    let Some(mark) = vendor.spec().hooks.and_then(|card| card.mark_of_session(&session)) else { return named };
    let key = (session, named);
    let memo = FOUND.get_or_init(Mutex::default);
    let remembered = memo.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().find(|(asked, _)| *asked == key).map(|(_, pane)| *pane);
    if let Some(pane) = remembered {
        return pane;
    }
    let found = match Line::open(false) {
        Ok(mut line) => pane_over(&mut line, named, &mark),
        Err(_) => named,
    };
    memo.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((key, found));
    found
}

/// Why a command that says it runs in a pane that is not here was started where it was: what the agent is to tell the person. For an agent that keeps its commands apart from its pane the
/// reason is that, and for every other one the pane is simply gone.
fn why_not_here(apart: Option<&str>) -> String {
    match apart {
        Some(agent) => format!(
            "{agent} keeps one background program for all of its screens, and what its commands say of their pane is the pane of the screen that started that program: that pane is closed, or in a Cursio window that is not this one."
        ),
        None => "The agent was started in a pane that is closed, or in a Cursio window that is not this one.".to_string(),
    }
}

/// What the person is to be told for a start that was refused: the helper can still be had, from a pane of the window that is open.
const THEN_TELL: &str = "Tell the person: the worker can be started from a pane of this window.";

/// The refusal of a start under `parent`, a pane that the server it reached does not have. It begins `refused:` so that the command ends with the code that an agent reads as a refusal to report
/// to the person and not to retry around (`exit_of`), and it says that nothing was started.
pub(crate) fn not_here(parent: u32, apart: Option<&str>) -> String {
    format!("refused: this command says it runs in pane {parent}, and this Cursio has no pane {parent}, so nothing was started. {} {THEN_TELL}", why_not_here(apart))
}

/// The refusal of a start under `parent` when no server runs where the command was told to look: the Cursio that has the pane is gone, and none is made in its place.
pub(crate) fn server_gone(parent: u32, apart: Option<&str>) -> String {
    format!("refused: this command says it runs in pane {parent}, and the Cursio that has that pane is not running, so nothing was started. {} {THEN_TELL}", why_not_here(apart))
}

/// What `cursio whoami` adds when the pane it was told of is not one of the server's: what a person reads of it, without the part that is about a start.
pub(crate) fn whoami_note(pane: u64, apart: Option<&str>) -> String {
    format!("this Cursio has no pane {pane}, so a worker that is started from here is refused. {}", why_not_here(apart))
}

/// The display name of the agent that keeps its commands apart from the pane, when this process runs for one (the environment says its session).
pub(crate) fn apart_agent() -> Option<&'static str> {
    session_in(|name| std::env::var(name).ok()).map(|(vendor, _)| vendor.spec().display_name)
}

/// The connection for a command that is about to start panes, given the pane `caller` that it says it runs in. A command that is in a pane belongs to the server that has the pane, so none is started
/// for it; a command outside any pane has one started, as it always had (`cursio spawn` in a plain terminal).
pub(crate) fn connect_for_start(caller: Option<u32>) -> Result<Line, String> {
    super::connect(caller.is_none()).map_err(|message| when_not_running(message, caller, super::machine().is_none(), apart_agent()))
}

/// What a failed connection says to a command that is about to start panes: for one that runs in a pane of this computer, and finds no server where it was told to look, that the Cursio with the
/// pane is gone (`server_gone`); anything else as it was said.
pub(crate) fn when_not_running(message: String, caller: Option<u32>, local: bool, apart: Option<&str>) -> String {
    match caller {
        Some(parent) if local && message.starts_with("no session server is running") => server_gone(parent, apart),
        _ => message,
    }
}

/// Whether `parent`, the pane that a start says it is made for, is a pane of the server on `line`: none (a person's start, or one for another computer) always is. A server that cannot list its
/// panes is left to answer the start for itself.
pub(crate) fn check_pane_is_here(line: &mut Line, parent: Option<u32>) -> Result<(), String> {
    let Some(parent) = parent else { return Ok(()) };
    let Ok(panes) = super::panes_of(line) else { return Ok(()) };
    pane_among(&panes, parent, apart_agent())
}

/// `check_pane_is_here` for the panes that were listed.
pub(crate) fn pane_among(panes: &[PaneInfo], parent: u32, apart: Option<&str>) -> Result<(), String> {
    if panes.iter().any(|pane| pane.id == parent) { Ok(()) } else { Err(not_here(parent, apart)) }
}
