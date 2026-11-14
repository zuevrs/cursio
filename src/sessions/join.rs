//! Joining a session that runs (`build273_one_server_many_screens`): what asking an agent for a second screen onto it comes to, as plain data.
//!
//! `Join a session...` lists the sessions that run (`running`: what each agent leaves for a program that only looks) and, on a press, asks the agent's door
//! (`vendors::join::Door`) one more time, because what was listed may have ended since. What the door says is `Asked`: the line that opens the agent's own
//! screen on the session, or the one fact that stops it. Nothing here starts an agent, and no answer is ever the start of a second agent on a session that runs.
//!
//! Every function takes what it holds and no more (a list that was read, a tmux answer, the presence of a variable, what the server said), so a test hands
//! it literals and never asks a real agent. `ask` is the one that looks into this computer, for the window, which runs it off its own thread.

use super::*;
use crate::vendors::join::{Door, Holder};
use super::running::Running;

/// What asking the door of a session came to, at the press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// The door is there: the line to type in a new pane, which opens the agent's own screen on the session.
    Screen(String),
    /// The agent no longer has the session: it ended after the list was read.
    Ended,
    /// The shared server that holds the agent's sessions is not running, so a second screen would begin a program of its own on the session.
    NoServer,
    /// The way to look is not on this system (no tmux, a server that listens where this system cannot go).
    NotHere,
    /// The server is somewhere, and Cursio does not know where: the address was said by the line that began it, and nothing kept it.
    NoAddress,
    /// The server asks for a password, which the person has not given to this program: the name of the variable that it is given in. Never the password.
    Token(&'static str),
    /// The door could not be asked, in the words of the system or of the program that was asked, shortened to a line.
    Unsaid(String),
}

/// Where a server that was begun with an address is, and whether it asked for a password: what Cursio has to keep at the start of a server to join it later.
/// What was typed is what is kept, never the password itself, only that there was one (the variable that holds it is the card's, `Door::Server`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Served {
    /// `http://host:port` as the server listens.
    pub address: String,
    /// The server was begun with a password, so a screen has to give it.
    pub password: bool,
}

/// Whether `text` is the address of a server and nothing more (a scheme, a host and a port): it is typed into a line, so it is never a way to add a word to one.
pub fn is_address(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("http://").or_else(|| text.strip_prefix("https://")) else {
        return false;
    };
    let place = rest.trim_end_matches('/');
    !place.is_empty() && place.len() <= 255 && place.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | ':' | '[' | ']'))
}

/// A door that is a server at an address (`Door::Server`): the line that opens a screen on session `id`, or what is missing for it. `served` is what Cursio kept at
/// the server's start, `given` says whether a variable is set for this program (never its value), `attach` and `password` are the card's.
pub fn server_answer(product: Product, id: &str, attach: &[&str], password: Option<&'static str>, served: Option<&Served>, given: impl Fn(&str) -> bool) -> Asked {
    let Some(served) = served.filter(|served| is_address(&served.address)) else {
        return Asked::NoAddress;
    };
    if let Some(variable) = password.filter(|_| served.password)
        && !given(variable)
    {
        return Asked::Token(variable);
    }
    if !valid_session_id(id) {
        return Asked::Unsaid("its id is not one that can be typed".to_string());
    }
    let words: Vec<String> = attach
        .iter()
        .map(|word| match *word {
            "{address}" => shell_word(&served.address),
            "{id}" => shell_word(id),
            other => shell_word(other),
        })
        .collect();
    Asked::Screen(format!("{} {}", product.binary(), words.join(" ")))
}

/// A name that is typed after `persist attach`: Cursor Agent's own pattern for the name of a persistent session. Its one caller is the Unix reader of tmux
/// (`persistent.rs`), so a Windows build has it only for the tests.
#[cfg(any(unix, test))]
fn name_to_type(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|first| first.is_ascii_alphanumeric()) && name.len() <= 80 && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

/// Cursor Agent: the persistent sessions as tmux lists them just now, each as its name and the id of the chat that runs in it. The session that runs `chat` is
/// attached to by its name, which a tmux client does without taking the session from the terminal that has it, so that two terminals see the one program. No session
/// that runs it means it ended after the list that was shown was read.
#[cfg(any(unix, test))]
pub fn attach_answer(list: Vec<(String, String)>, chat: &str, program: &str) -> Asked {
    match list.into_iter().find(|(_, held)| !held.is_empty() && held == chat) {
        Some((name, _)) if name_to_type(&name) => Asked::Screen(format!("{program} persist attach {name}")),
        Some(_) => Asked::Unsaid("its name is not one that can be typed".to_string()),
        None => Asked::Ended,
    }
}

/// Codex: whether its shared server holds the thread (`codex_bridge::shared_server_holds`), as the server said it. A screen asked for a thread that the server
/// holds rejoins it; for one that it does not hold, it begins a program of its own on the session's file, so there the answer is that the session ended.
pub fn held_answer(product: Product, id: &str, held: Result<bool, String>) -> Asked {
    match held {
        Ok(true) => product.resume(id).map_or_else(|| Asked::Unsaid("its id is not one that can be typed".to_string()), Asked::Screen),
        Ok(false) => Asked::Ended,
        Err(why) if why.ends_with(crate::codex_bridge::NONE_RUNNING) => Asked::NoServer,
        Err(why) if why.ends_with(crate::codex_bridge::NOT_ON_WINDOWS) => Asked::NotHere,
        Err(why) => Asked::Unsaid(shorten(&words_of(&why), 90)),
    }
}

/// What this program kept of the servers that it began, by the product and the id of a session: nothing, for none is kept anywhere yet (`screens.tsv` of
/// build273 says what a server's start would have to leave: the address as `Served`, whether it asked for a password, the server's program and when it
/// began, and the folder). Tests give the answer their own way (`workspace::card::join::stand`).
pub fn remembered(_product: Product, _id: &str) -> Option<Served> {
    None
}

/// Asks the door of a session as it is now, for the window's press: the tmux server of Cursor Agent, the shared server of Codex, the address that was kept for a
/// server and the person's environment for its password. It waits for the answer, so the window runs it off the thread that draws, and a test gives the window
/// its own answer in place of it (`workspace::card::join::stand`) and never asks a real agent.
pub fn ask(door: Door, row: &Running) -> Asked {
    match door {
        // A card with no door has nothing to ask (the window says why without asking).
        Door::Nothing { .. } => Asked::NotHere,
        Door::Held(Holder::Tmux) => attach_here(row),
        Door::Held(Holder::SharedServer) => held_answer(row.product, &row.id, crate::codex_bridge::shared_server_holds(&row.id)),
        Door::Server { attach, password } => {
            let given = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
            server_answer(row.product, &row.id, attach, password, remembered(row.product, &row.id).as_ref(), given)
        }
    }
}

#[cfg(unix)]
fn attach_here(row: &Running) -> Asked {
    super::persistent::attach_in(&crate::agents::search_dirs(), super::persistent::ASK_WITHIN, row.product, &row.id)
}

/// Windows has no tmux to ask, and a persistent session of Cursor Agent is one of its tmux (`persistent.rs`): no row is ever listed there, and the door is not there.
#[cfg(windows)]
fn attach_here(_row: &Running) -> Asked {
    Asked::NotHere
}
