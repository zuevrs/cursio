//! The reasons and the states of an assignment as an agent or a person reads them on a command line: one plain sentence each, naming the Computer, with nothing in it that the Computer did
//! not say about itself and nothing of a secret. The window says the same things in its own words (`workspace::dispatch_rows`).

use super::ledger::{Assignment, Fault, State};
use super::judge::Why;
use super::relay::{Kind, Notice};

/// What a Computer is called in a sentence: its name, or `this computer`.
pub fn computer(name: Option<&str>) -> String {
    match name {
        Some(name) => crate::graphemes::head(name, 40).to_string(),
        None => "this computer".to_string(),
    }
}

/// The first seven characters of a commit.
fn short(commit: &str) -> &str {
    crate::graphemes::head(commit, 7)
}

/// Why the work does not go to `name`, as a sentence that begins with the Computer.
pub fn why(name: Option<&str>, why: &Why) -> String {
    let who = computer(name);
    match why {
        Why::NotAllowed => format!("{who}: you have not allowed new work there"),
        Why::Offline { said } => format!("{who}: could not be reached ({})", crate::graphemes::head(said.lines().next().unwrap_or_default(), 120)),
        Why::Stale { seconds } => format!("{who}: what it said is {seconds} seconds old"),
        Why::Unsaid { what } => format!("{who}: did not say {what}"),
        Why::NoProject => format!("{who}: this folder is no git project, so no other computer can be shown to hold the same"),
        Why::NoFolderListed => format!("{who}: no project folder is listed for it (the person adds one in Settings, or in `folders` of its [[orchestration.computer]])"),
        Why::ProjectMissing { named: Some(folder) } => format!("{who}: {} there holds another project of the same name", crate::graphemes::head(folder, 120)),
        Why::ProjectMissing { named: None } => format!("{who}: none of its listed folders holds this project"),
        Why::Revision { folder, there, here } => {
            format!("{who}: {} is at {}, this folder is at {}", crate::graphemes::head(folder, 120), short(there), short(here))
        }
        Why::DirtyThere { folder } => format!("{who}: {} has changes that are not committed", crate::graphemes::head(folder, 120)),
        Why::DirtyHere => format!("{who}: this folder has changes that are not committed, which it would not see"),
        Why::NoAgent { agent } => format!("{who}: {} is not installed there", crate::graphemes::head(agent, 40)),
        Why::Account { here, there } => {
            let named = |account: &Option<String>| account.as_deref().map_or("its own login".to_string(), |name| format!("account {}", crate::graphemes::head(name, 40)));
            format!("{who}: it uses {} there and {} here", named(there), named(here))
        }
        Why::Spent => format!("{who}: its account has nothing left for now"),
        Why::NoModel { model } => format!("{who}: it does not offer the model {}", crate::graphemes::head(model, 60)),
        Why::OwnerFull { ours, workers } => format!("{who}: all the places you allowed there are in use ({ours} of {workers})"),
        Why::HostFull { working, limit } => format!("{who}: it is at its limit of Threads at work ({working} of {limit})"),
        Why::ManagerFull { at_work, cap } => format!("{who}: this Manager is at its limit of workers at work ({at_work} of {cap})"),
        Why::ModelUnlisted { model } => format!("{who}: it cannot say which models the agent offers there, so it cannot be shown to offer {}; start without a model", crate::graphemes::head(model, 60)),
    }
}

/// Every reason, one after the other, for an assignment that no Computer will take.
pub fn all_refuse(reasons: &[(Option<String>, Why)]) -> String {
    let lines: Vec<String> = reasons.iter().map(|(name, reason)| why(name.as_deref(), reason)).collect();
    format!("no computer fits: {}", lines.join("; "))
}

/// A refusal as a line that begins `refused:`, which is what every refused start says (and is what makes a command end with exit 5): a Computer's own refusal already begins so.
fn refusal(why: &str) -> String {
    if why.starts_with("refused:") { why.to_string() } else { format!("refused: {why}") }
}

/// How an assignment stands, in a few words.
pub fn state(state: &State) -> String {
    match state {
        State::Waiting => "waiting for a computer that fits".to_string(),
        State::Reserved { computer: name, .. } => format!("a place is held on {}; the start is being made", computer(name.as_deref())),
        State::Sent { computer: name, .. } => format!("the start was sent to {} and is not answered yet", computer(name.as_deref())),
        State::Started { computer: name, pane, .. } => format!("started on {} as pane {pane}", computer(name.as_deref())),
        State::Over { computer: name, pane, .. } => format!("pane {pane} on {} is over", computer(name.as_deref())),
        State::Refused { why } => refusal(why),
        State::Cancelled { .. } => "taken back".to_string(),
        State::Unknown { computer: name, why, .. } => format!("it may be running on {}: {why}", computer(name.as_deref())),
    }
}

/// A line for one assignment: its id, its name, and how it stands with the reasons that it waits for, as `cursio agent dispatch` lists it.
pub fn line(item: &Assignment) -> String {
    let called = item.order.name.as_deref().or_else(|| item.order.words.first().map(String::as_str)).unwrap_or("worker");
    let mut line = format!("{} {}: {}", item.id, crate::graphemes::head(called, 40), state(&item.state));
    if item.state == State::Waiting {
        for (name, reason) in &item.reasons {
            line.push_str("\n  ");
            line.push_str(&why(name.as_deref(), reason));
        }
    }
    line
}

/// The state as a word for a program: `waiting`, `reserved`, `sent`, `started`, `over`, `refused`, `cancelled` or `unknown`.
pub fn state_word(state: &State) -> &'static str {
    match state {
        State::Waiting => "waiting",
        State::Reserved { .. } => "reserved",
        State::Sent { .. } => "sent",
        State::Started { .. } => "started",
        State::Over { .. } => "over",
        State::Refused { .. } => "refused",
        State::Cancelled { .. } => "cancelled",
        State::Unknown { .. } => "unknown",
    }
}

/// One assignment as a document, for `--json`: its id, its key, how it stands, where it began and as which pane, and why it waits.
pub fn json_of(item: &Assignment) -> serde_json::Value {
    let (computer, pane) = match &item.state {
        State::Started { computer, pane, .. } | State::Over { computer, pane, .. } => (computer.clone(), Some(*pane)),
        State::Reserved { computer, .. } | State::Sent { computer, .. } | State::Unknown { computer, .. } => (computer.clone(), None),
        _ => (None, None),
    };
    serde_json::json!({
        "id": item.id,
        "key": item.key,
        "state": state_word(&item.state),
        "says": state(&item.state),
        "pane": pane,
        "computer": computer,
        "manager": item.manager,
        "reasons": item.reasons.iter().map(|(name, reason)| serde_json::json!({ "computer": name, "why": why(name.as_deref(), reason) })).collect::<Vec<_>>(),
    })
}

/// What `agent start --anywhere` and `agent dispatch show` print for an assignment, or the refusal that they end with. A worker that began is told as `agent start` tells it (the pane, or the document
/// with `pane`); one that waits, or whose start is being made, says how it stands and what to do; one that cannot go, or whose start may have been made and cannot be told, is an error.
pub fn report(item: &Assignment, json: bool) -> Result<String, String> {
    match &item.state {
        State::Refused { why } => return Err(refusal(why)),
        State::Cancelled { .. } => return Err("refused: it was taken back before it was sent".to_string()),
        State::Unknown { computer: name, why, .. } => {
            return Err(format!(
                "{}: the start may have been made on {} and what became of it cannot be told ({why}). It is held for you and is never made again: look there, then `cursio agent dispatch cancel {}` lets it go",
                item.id,
                computer(name.as_deref()),
                item.id
            ));
        }
        _ => {}
    }
    if json {
        return Ok(json_of(item).to_string());
    }
    Ok(match &item.state {
        State::Started { pane, .. } | State::Over { pane, .. } => pane.to_string(),
        State::Waiting => {
            let mut text = format!("waiting: no computer fits yet ({})", item.id);
            for (name, reason) in &item.reasons {
                text.push_str("\n  ");
                text.push_str(&why(name.as_deref(), reason));
            }
            text.push_str(&format!(
                "\nIt goes by itself to the first that does, once. `cursio agent dispatch show {}` says how it stands and `cursio agent dispatch cancel {}` takes it back; give the same --idem again to ask the same thing.",
                item.id, item.id
            ));
            text
        }
        State::Reserved { computer: name, .. } | State::Sent { computer: name, .. } => {
            format!("in progress: the start is being made on {} ({}); `cursio agent dispatch show {}` says how it stands. Do not start it again.", computer(name.as_deref()), item.id, item.id)
        }
        State::Refused { .. } | State::Cancelled { .. } | State::Unknown { .. } => String::new(),
    })
}

/// What a start on another computer says besides the pane: its number is that computer's, not a pane of this one. A worker that is followed (`relay`) comes back by itself, and one that is not is
/// looked for with `ps`.
pub fn elsewhere_note(item: &Assignment) -> Option<String> {
    match &item.state {
        State::Started { computer: Some(name), pane, .. } => {
            let name = crate::graphemes::head(name, 40);
            let mut note = format!("pane {pane} is on {name}: pane {pane} of this computer is another pane; use --machine {name} with it");
            if item.followed().is_some() {
                note.push_str(". What it asks and how it ends come back to you here as a line that begins [cursio] while a window of this computer is open: no need to look with ps, and do not start it again");
            } else {
                note.push_str(&format!(" (cursio ps --machine {name})"));
            }
            Some(note)
        }
        _ => None,
    }
}

/// The line that is typed to a Manager when its worker on another computer asks, ends or can no longer be followed (`relay`). It begins `[cursio]`, as the server's own reports of a helper do, and
/// names the computer, because the pane's number is that computer's and not a pane of this one. It is one line, and it holds only what the worker said about itself, in one line with the secrets
/// taken out: the commands that it names are the ones the Manager has, with `--machine`, and give it no right that it did not have.
pub fn notice(item: &Assignment, notice: &Notice) -> String {
    let called = item.order.name.as_deref().or_else(|| item.order.words.first().map(String::as_str)).unwrap_or("worker");
    let called = crate::graphemes::head(called, 40);
    let (name, pane) = match &item.state {
        State::Started { computer: Some(name), pane, .. } | State::Over { computer: Some(name), pane, .. } => (crate::graphemes::head(name, 40).to_string(), *pane),
        _ => ("its computer".to_string(), 0),
    };
    let said = |lead: &str| notice.said.as_deref().map(|said| format!("{lead} {said}")).unwrap_or_default();
    let who = format!("[cursio] Worker {called} on {name} (pane {pane} there, which is not a pane of this computer)");
    let prompt = format!("cursio agent prompt --machine {name} {pane} \"...\"");
    match notice.kind {
        Kind::Asks => format!("{who} is waiting for an answer{}. Answer a question with `{prompt}`; what it asks to be allowed is the user's to allow.", said(":")),
        Kind::Finished => format!("{who} finished{}. Its next work goes to it with `{prompt}`.", said(":")),
        Kind::Failed => format!("{who} failed{}. `cursio read --machine {name} {pane}` shows its screen.", said(":")),
        Kind::Gone => format!("{who} is gone{}.", said(":")),
        Kind::Moved => format!(
            "{who} cannot be followed any more: the session server there was started again, or another program runs in that pane now, so nothing more is told of it. `cursio ps --machine {name}` lists what is there."
        ),
        Kind::Unconfirmed => format!(
            "{who} was not looked at soon enough after it began to be sure that pane {pane} is still the worker, so nothing is told of it. `cursio ps --machine {name}` lists what is there."
        ),
    }
}

impl std::fmt::Display for Fault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Disk(why) => write!(out, "the list of assignments cannot be written: {why}"),
            Fault::Newer(version) => write!(out, "the list of assignments is of a newer Cursio (version {version}) and is left as it is"),
            Fault::Unreadable(why) => write!(out, "the list of assignments cannot be read and is left as it is: {why}"),
            Fault::Busy => write!(out, "another program is changing the list of assignments; try again"),
            Fault::Unknown(id) => write!(out, "no assignment is called {} (`cursio agent dispatch` lists them)", crate::graphemes::head(id, 40)),
            Fault::KeyUsed(id) => write!(out, "refused: this idempotence key was already used for another command (assignment {id}); use a new key for a different command"),
            Fault::Full => write!(out, "refused: as many assignments are open as are kept; wait for one to end, or take one back with `cursio agent dispatch cancel`"),
            Fault::NoneAllowed => write!(
                out,
                "refused: no computer is allowed for new work (the person allows one in Settings, or lists it under [[orchestration.computer]] in config.toml); start without --anywhere to work on this one"
            ),
            Fault::TooLong => write!(out, "refused: the prompt is longer than an assignment keeps; give the work in a file the worker reads"),
            Fault::Cannot { id, state: how } => write!(out, "{id} cannot be taken back: {how}"),
        }
    }
}
