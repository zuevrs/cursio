//! The commands that omp runs in the background (its `bash` tool with a job of its own), as omp's own `/jobs` lists them.
//!
//! omp keeps no frame for such a job: the session says only that something could still wake it (`sessionSettled: false`), and the one list of the jobs is the reply of the command `/jobs`
//! (`[id] bash (running) - 2s`, and the command on the line under it). The bridge asks for that reply after a turn that left the session unsettled, and this reads it. A line that does not
//! have the shape makes no row, and a job that is not a command of `bash` that runs is no row either: a helper of omp has its own rows, and a job that ended is not at work.
//!
//! A Stop of a job is the plain prompt `/jobs kill ID` and nothing else: it cancels the job and sends the model nothing, where a signal to the job's process would fail it, and a job that
//! fails wakes the agent with a request of its own. The prompt names the id that omp gave, so an id is put in one only when it is made of the letters that an id has.

use serde_json::Value;

/// The kind of job that has a row: a command that omp runs in the background.
const COMMAND_KIND: &str = "bash";

/// How many jobs one reading keeps: a list longer than any session runs is a list that was not understood.
pub(crate) const MOST_JOBS: usize = 40;

/// The most letters of a job's id: the id goes into a prompt.
const MOST_ID: usize = 64;

/// The most letters of a command that a row keeps: the window cuts it to a line of the tray.
pub(crate) const MOST_COMMAND: usize = 200;

/// One command of omp's that runs in the background.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Job {
    pub(crate) id: String,
    pub(crate) command: String,
}

/// Whether `id` is one that a prompt may carry: the letters, digits and `_ - . :` that an id of omp's is made of, and not the word that kills every job.
pub(crate) fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().count() <= MOST_ID
        && id.chars().all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-' | '.' | ':'))
        && !id.eq_ignore_ascii_case("all")
}

/// The prompt that cancels job `id`, or none for an id that is not safe to put in a prompt.
pub(crate) fn kill_prompt(id: &str) -> Option<String> {
    is_safe_id(id).then(|| format!("/jobs kill {id}"))
}

/// What omp's list of commands says of `/jobs`: that it has the command, and that the command takes `kill`. A command of that name that is not omp's own (an extension's) is none of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) jobs: bool,
    pub(crate) kill: bool,
}

/// Reads the commands of omp's `available_commands_update` or `get_available_commands`: the command `jobs` of omp's own and the subcommands that it lists.
pub(crate) fn offer_of(commands: &[Value]) -> Offer {
    let Some(jobs) = commands.iter().find(|command| {
        let named = command.get("name").and_then(Value::as_str).map(|name| name.trim().trim_start_matches('/'));
        let source = command.get("source").and_then(Value::as_str).map(str::trim).filter(|source| !source.is_empty());
        named == Some("jobs") && source.is_none_or(|source| source == "builtin")
    }) else {
        return Offer::default();
    };
    let kill = jobs
        .get("subcommands")
        .and_then(Value::as_array)
        .is_some_and(|subs| subs.iter().any(|sub| sub.get("name").and_then(Value::as_str).map(str::trim) == Some("kill")));
    Offer { jobs: true, kill }
}

/// The parts of a line that names a job.
struct Header<'a> {
    id: &'a str,
    kind: &'a str,
    state: &'a str,
}

/// A line of the shape `[id] kind (state)`, with ` - how long` after it or nothing, and a bullet before it or none.
fn header_of(line: &str) -> Option<Header<'_>> {
    let line = line.trim_start_matches(|letter: char| letter.is_whitespace() || matches!(letter, '-' | '*' | '\u{2022}' | '\u{b7}' | '\u{203a}' | '>'));
    let rest = line.strip_prefix('[')?;
    let (id, rest) = rest.split_once(']')?;
    let (kind, rest) = rest.trim_start().split_once(char::is_whitespace)?;
    let (state, tail) = rest.trim_start().strip_prefix('(')?.split_once(')')?;
    let tail = tail.trim();
    (tail.is_empty() || tail.starts_with(['-', '\u{2013}', '\u{2014}'])).then_some(Header { id: id.trim(), kind, state: state.trim() })
}

/// The jobs that omp's reply to `/jobs` lists as commands that run, in the order it lists them. The command of a job is the line under its own, where that line is not another job's.
pub(crate) fn read_jobs(reply: &str) -> Vec<Job> {
    let plain = crate::escapes::without_escapes(reply);
    let mut jobs: Vec<Job> = Vec::new();
    let mut lines = plain.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(header) = header_of(line) else { continue };
        let under = lines.next_if(|next| header_of(next).is_none()).map(str::trim).unwrap_or_default();
        let runs = header.kind.eq_ignore_ascii_case(COMMAND_KIND) && header.state.eq_ignore_ascii_case("running");
        if !runs || !is_safe_id(header.id) || jobs.iter().any(|job| job.id == header.id) || jobs.len() >= MOST_JOBS {
            continue;
        }
        jobs.push(Job { id: header.id.to_string(), command: crate::graphemes::head(under, MOST_COMMAND).to_string() });
    }
    jobs
}

#[cfg(test)]
mod tests;
