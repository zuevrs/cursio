//! `cursio workflow start|phase|done|fail|stop|resume|status|list` (b2778, F23): where a run of several steps stands, kept by the session server so that it outlives a restart
//! of Cursio (`workflow_run`, `server_workflow`). The agent says where it is; nothing here runs the steps, and the helpers that it starts while the run works are found by the
//! server (`lineage.json`), not named here.
//!
//! What a line asks (`read`) and what the answer is printed as (`printed`) are pure, so a test can hold the words, the JSON and the codes without a server. A refusal is an
//! answer of the server whose line begins `refused:` when it is a rule (exit 5) and is plain words when it is a fault of the question (exit 2), as everywhere in this family.

use super::*;
use crate::wire::{READS_WORKFLOW, WorkflowVerb};
use crate::workflow_run::{list_text, phase_note, run_json, status_text};

/// What is said where `workflow` is given no verb, or one that it has not.
const SUBS: &str = "workflow wants one of start, phase, done, fail, stop, resume, status or list: cursio workflow start TITLE [--phase NAME]...";

/// What `workflow` says to a server that was started by a build before it: that server cannot read the word and would hang up (it said no `workflow` in its welcome). That is
/// told in words, the server is not broken: it is old.
const OLDER_SERVER_FOR_WORKFLOW: &str = "the session server was started by an older Cursio that does not know `workflow`. \
     Quit Cursio with \u{201c}Quit and End All Panes\u{201d} and open it again";

/// What one line of `cursio workflow` asked: the word for the server, whether the answer is JSON, and the pane that was named (the one the command runs in is looked for later).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    verb: WorkflowVerb,
    json: bool,
    pane: Option<String>,
}

/// A run's number as a person or an agent types it: whole, and not 0 (numbers begin at 1).
fn number(text: &str) -> Result<u64, String> {
    text.trim().parse::<u64>().ok().filter(|id| *id > 0).ok_or_else(|| format!("{text} is not the number of a run (cursio workflow list says them)"))
}

/// What the words after `workflow` ask. The first word is the verb; `--json` is for the three that print a document, and `--phase` only for `start`.
fn read(rest: &[String]) -> Result<Asked, String> {
    let Some((sub, rest)) = rest.split_first() else { return Err(SUBS.into()) };
    let args = Args::read(rest, &["--json"], &["--phase", "--pane", "--id"])?;
    let sub = sub.as_str();
    let json = args.flag(&["--json"]);
    if json && !matches!(sub, "start" | "status" | "list" | "ls") {
        return Err(format!("workflow {sub} has no --json: it prints one line (start, status and list print the run)"));
    }
    let phases = args.options(&["--phase"]);
    if !phases.is_empty() && sub != "start" {
        return Err("--phase names the phases of a run as it starts (cursio workflow start TITLE --phase NAME ...); cursio workflow phase NAME moves it on".into());
    }
    let words = args.words.join(" ");
    let words = words.trim().to_string();
    let said = (!words.is_empty()).then(|| words.clone());
    let id = args.option(&["--id"]).map(number).transpose()?;
    // A run that is named by what comes after the verb: `stop 3`, as well as `stop --id 3`.
    let named = |id: Option<u64>| -> Result<Option<u64>, String> {
        let word = match args.words.as_slice() {
            [] => None,
            [one] => Some(number(one)?),
            _ => return Err(format!("workflow {sub} takes the number of one run: cursio workflow {sub} [ID]")),
        };
        if id.is_some() && word.is_some() {
            return Err("name the run once: by its number or by --id".into());
        }
        Ok(id.or(word))
    };
    let verb = match sub {
        "start" => {
            if words.is_empty() {
                return Err("workflow start wants a title: cursio workflow start TITLE [--phase NAME]... [--pane N] [--json]".into());
            }
            WorkflowVerb::Start { title: words, phases: phases.into_iter().map(str::to_string).collect() }
        }
        "phase" => WorkflowVerb::Phase { id, to: said },
        "done" => WorkflowVerb::Done { id, said },
        "fail" => WorkflowVerb::Fail { id, said },
        "stop" => WorkflowVerb::Stop { id: named(id)? },
        "resume" => WorkflowVerb::Resume { id: named(id)? },
        "status" => WorkflowVerb::Status { id: named(id)? },
        "list" | "ls" => {
            if !words.is_empty() || id.is_some() {
                return Err("workflow list takes no words: cursio workflow list [--pane N] [--json]".into());
            }
            WorkflowVerb::List
        }
        other => return Err(format!("workflow {other}? {SUBS}")),
    };
    Ok(Asked { verb, json, pane: args.option(&["--pane"]).map(str::to_string) })
}

/// What the answer of the server is, as the command prints it: the number of the run for `start`, one line for the verbs that move a run, and the run or the list for
/// `status` and `list` (`--json`: the document). A refusal is the server's own words, which begin `refused:` when it is a rule.
fn printed(verb: &WorkflowVerb, reply: Reply, json: bool) -> Result<String, String> {
    let (runs, now) = match reply {
        Reply::Workflow { runs, now, .. } => (runs, now),
        Reply::Error { message, .. } => return Err(message),
        _ => return Err("the server answered something else".into()),
    };
    let pretty = |value: Value| serde_json::to_string_pretty(&value).unwrap_or_default();
    if matches!(verb, WorkflowVerb::List) {
        return Ok(if json { pretty(Value::Array(runs.iter().map(run_json).collect())) } else { list_text(&runs) });
    }
    let Some(run) = runs.first() else { return Err("the server told no run".into()) };
    Ok(match verb {
        WorkflowVerb::Start { .. } if json => pretty(run_json(run)),
        WorkflowVerb::Start { .. } => run.id.to_string(),
        WorkflowVerb::Status { .. } if json => pretty(run_json(run)),
        WorkflowVerb::Status { .. } => status_text(run, now),
        WorkflowVerb::Phase { .. } => match phase_note(run) {
            Some(note) => format!("workflow {}: phase {note}", run.id),
            None => format!("workflow {}: no phase is at work", run.id),
        },
        WorkflowVerb::Done { .. } => format!("workflow {}: done", run.id),
        WorkflowVerb::Fail { .. } => format!("workflow {}: failed", run.id),
        WorkflowVerb::Stop { .. } => format!("workflow {}: stopped", run.id),
        WorkflowVerb::Resume { .. } => format!("workflow {}: running again", run.id),
        WorkflowVerb::List | WorkflowVerb::Watch => String::new(),
    })
}

/// `cursio workflow VERB ...`: asks the session server (`Request::Workflow`). The agent that works the run is the one in the pane that `--pane` names (a pane that is not there is an
/// error), else the pane the command runs in (`CURSIO_PANE`, when it is a pane of this server: a stale number is no pane), and a person's own terminal has none: it may stop a run,
/// read the runs and list them, and starts and takes up none.
pub(super) fn workflow(rest: &[String]) -> Done {
    let asked = read(rest)?;
    let mut line = connect(false)?;
    let pane = match asked.pane.as_deref() {
        Some(wanted) => Some(find(&panes_of(&mut line)?, wanted)?.id),
        None => match mine() {
            Some(own) if panes_of(&mut line)?.iter().any(|pane| pane.id == own) => Some(own),
            _ => None,
        },
    };
    if !line.serves(READS_WORKFLOW) {
        return Err(OLDER_SERVER_FOR_WORKFLOW.into());
    }
    let reply = line.call(&Request::Workflow { verb: asked.verb.clone(), pane }).map_err(io)?;
    println!("{}", printed(&asked.verb, reply, asked.json)?);
    Ok(0)
}

#[cfg(test)]
mod tests;
