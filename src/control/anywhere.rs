//! `cursio agent start --anywhere` and `cursio agent dispatch`: the commands that put new work on whichever Computer fits and say how that stands (`dispatch.rs`).
//!
//! `--anywhere` changes only WHERE: the start itself is `cursio agent start` again, with the Computer chosen and the key of its assignment (`dispatch::real::start_args`), so the caps, the
//! power of the Manager, the Worktree and the key of every other start hold for it. Without the word nothing here runs and a start is what it always was.

use super::{Args, Done, env_pane, folder_given, machine, wake_mode_given};
use crate::dispatch::drive::{self, Seen};
use crate::dispatch::ledger::{Order, Request, Store};
use crate::dispatch::{real, words};
use std::time::Duration;

/// How long `agent dispatch run` waits between two passes.
const PASS_EVERY: Duration = Duration::from_secs(15);

/// How long `agent dispatch run` goes on for at the most, as long as `dispatch::WAIT_MOST` and a little over: what waits longer than that is refused by then.
const RUN_MOST: Duration = Duration::from_secs(crate::dispatch::WAIT_MOST + 60);

/// `agent start --anywhere`: asks for a place for new work and makes one pass at placing it.
pub(super) fn start(args: &Args) -> Done {
    if machine().is_some() {
        return Err("--anywhere chooses the computer: give it or --machine, not both".into());
    }
    let request = request_of(args, env_pane().unwrap_or(0))?;
    let world = real::World::this()?;
    let (placed, _new) = drive::request(&Store::here(), &world, request).map_err(|fault| fault.to_string())?;
    say(&placed, args.flag(&["--json"]))
}

/// What `agent start --anywhere` asks for, from the words of the command (read as `agent start` reads them) and the pane of the Manager that runs it (0: none): the work, and what it needs of a Computer.
/// It is the whole of what a command says before a Computer is looked at, so that a test can follow a Manager's call to its placement over Computers of its own.
pub(crate) fn request_of(args: &Args, manager: u32) -> Result<Request, String> {
    if args.option(&["--profile"]).is_some() {
        return Err("--anywhere takes the agent by its name: a profile is the setting of one computer".into());
    }
    if args.flag(&["--wait"]) {
        return Err("--anywhere does not wait for the worker: `cursio agent dispatch show ID` says how it stands (or give the same --idem again)".into());
    }
    if args.words.is_empty() {
        return Err("which agent? (cursio agent start --anywhere claude)".into());
    }
    let notify = wake_mode_given(args.option(&["--notify"]))?.map(|mode| mode.word().to_string());
    let folder = folder_given(args, None).unwrap_or_default();
    let order = Order {
        words: args.words.clone(),
        name: args.option(&["--name"]).map(str::to_string),
        prompt: args.option(&["--prompt"]).map(str::to_string),
        model: args.option(&["--model"]).map(str::to_string),
        notify,
        same_folder: args.flag(&["--same-folder"]),
        terminal: args.flag(&["--terminal"]),
        folder,
    };
    let key = args.option(&["--idem"]).map(str::trim).filter(|key| !key.is_empty()).map(str::to_string);
    let need = real::need_of(&order);
    Ok(Request { manager, key, need, order })
}

/// What the assignment comes to, said as `agent start` says it: the pane for a worker that began (a pane of another computer with the note that its name is not a pane here), and
/// how it stands for one that waits. Refusals are the errors that every refused start is.
fn say(item: &crate::dispatch::ledger::Assignment, json: bool) -> Done {
    let text = words::report(item, json)?;
    println!("{text}");
    if let Some(note) = words::elsewhere_note(item) {
        eprintln!("cursio: {note}");
    }
    Ok(0)
}

/// `agent dispatch list | show ID | cancel ID | run [--once]`.
pub(super) fn dispatch(rest: &[String]) -> Done {
    let verb = rest.first().map(String::as_str);
    match verb {
        None | Some("list" | "ls") => list(rest.get(1..).unwrap_or_default()),
        Some("show") => show(&rest[1..]),
        Some("cancel") => cancel(&rest[1..]),
        Some("run") => run(&rest[1..]),
        Some(_) => Err("cursio agent dispatch [list [--json] | show ID [--json] | cancel ID | run [--once]]".into()),
    }
}

/// The pane this command runs in, when an agent runs it, and the run of the session server that it is in (none where that cannot be asked): such a caller sees and takes back only the assignments of its own
/// pane (`Assignment::is_for`), and the pane that has a number after the session server was started again is not the one that had it before. A person's shell has no pane, is not asked, and sees every one.
fn only_of() -> (Option<u32>, Option<u64>) {
    let pane = env_pane();
    (pane, pane.and_then(|_| real::session_run_here()))
}

fn list(rest: &[String]) -> Done {
    let args = Args::read(rest, &["--json"], &[])?;
    if !args.words.is_empty() {
        return Err("usage: cursio agent dispatch list [--json]".into());
    }
    let ledger = Store::here().read().map_err(|fault| fault.to_string())?;
    let (pane, run) = only_of();
    let shown: Vec<&crate::dispatch::ledger::Assignment> = ledger.items.iter().filter(|item| item.is_for(pane, run)).collect();
    if args.flag(&["--json"]) {
        println!("{}", serde_json::Value::Array(shown.iter().map(|item| words::json_of(item)).collect()));
    } else if shown.is_empty() {
        println!("no assignments");
    } else {
        for item in shown {
            println!("{}", words::line(item));
        }
    }
    Ok(0)
}

/// The assignment that `word` names, if it is one that this caller may look at.
fn own(word: Option<&String>, store: &Store) -> Result<String, String> {
    let id = word.map(|id| id.trim()).filter(|id| !id.is_empty()).ok_or("which assignment? (cursio agent dispatch list says them)")?;
    let ledger = store.read().map_err(|fault| fault.to_string())?;
    let item = ledger.get(id).ok_or_else(|| crate::dispatch::ledger::Fault::Unknown(id.to_string()).to_string())?;
    let (pane, run) = only_of();
    if item.is_for(pane, run) {
        Ok(item.id.clone())
    } else {
        Err(format!("refused: {id} is another Manager's: an agent sees and takes back only the work that its own pane handed out"))
    }
}

fn show(rest: &[String]) -> Done {
    let args = Args::read(rest, &["--json"], &[])?;
    let store = Store::here();
    let id = own(args.words.first(), &store)?;
    let world = real::World::this()?;
    // Work that waits for a Manager that was closed is let go of and not placed: a person who looks at it is not the one who asked.
    drive::let_go_of_closed(&store, &world).map_err(|fault| fault.to_string())?;
    // Looking at an assignment that waits is also a pass at placing it, so that a Manager that only asks gets it done when no window is there to do it.
    let placed = drive::place(&store, &world, &id, &mut Seen::default()).map_err(|fault| fault.to_string())?;
    say(&placed, args.flag(&["--json"]))
}

fn cancel(rest: &[String]) -> Done {
    let args = Args::read(rest, &[], &[])?;
    let store = Store::here();
    let id = own(args.words.first(), &store)?;
    drive::cancel(&store, &id).map_err(|fault| fault.to_string())?;
    println!("{id} taken back");
    Ok(0)
}

/// `agent dispatch run`: goes through everything that waits every few seconds until nothing does, or once with `--once`. What a window does while it is open, for a computer with none.
fn run(rest: &[String]) -> Done {
    let args = Args::read(rest, &["--once"], &[])?;
    if !args.words.is_empty() {
        return Err("usage: cursio agent dispatch run [--once]".into());
    }
    let store = Store::here();
    let world = real::World::this()?;
    let began = std::time::Instant::now();
    loop {
        for placed in drive::tick(&store, &world).map_err(|fault| fault.to_string())? {
            println!("{}", words::line(&placed));
        }
        let open = store.read().map_err(|fault| fault.to_string())?.items.iter().any(|item| item.state.in_flight());
        if args.flag(&["--once"]) || !open || began.elapsed() > RUN_MOST {
            return Ok(0);
        }
        std::thread::sleep(PASS_EVERY);
    }
}
