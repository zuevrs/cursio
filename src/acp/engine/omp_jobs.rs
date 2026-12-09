//! The commands that omp runs in the background, as rows of the Thread's tray (`acp::omp_jobs` reads omp's `/jobs`; the bridge tells this the update `omp_jobs`).
//!
//! A row is what the tray draws for a background task of the agent's own: the roster row of a command that runs apart from its turn (`task_type` `shell`, `detached`), with the command's words and the Stop
//! where omp takes one (`can_stop`: omp's list of commands names `kill` under `jobs`). It is no helper: the rail is told nothing and the Thread draws no card for it. Unlike the commands that other agents
//! put in the background it does wake the agent when it ends, so a turn that leaves one running is done for now (`Engine::background_tasks`).
//!
//! WHEN IT BEGINS: the bridge read a list of the commands that run, after a turn that left the session unsettled. A command that is listed has a row; one that is there is not made twice.
//! WHEN IT ENDS: a list that no longer has it (completed, or stopped where the person pressed its Stop), or the word that no command runs.
//! THE STOP: a press goes to omp as the notice `omp/stop_job`, which the bridge sends as the plain prompt `/jobs kill ID`. The row says `Stopping` until a list says that the command is gone; a Stop that omp
//! refused, or that the next list shows did not take, is given back with one line in the agent's name, and one that is not answered at all has the same line when the time is out (`helper_stops_due`).

use super::*;
use crate::acp::omp_jobs::{MOST_COMMAND, is_safe_id};

/// What the id of a row of one of omp's commands begins with: the id that omp gave the command follows it, so that no helper of omp's is taken for one.
const ROW_PREFIX: &str = "omp-job:";

/// Whether `row` is a command that omp runs in the background, as far as anything has said.
fn is_job(row: &plan::Subagent) -> bool {
    row.id.starts_with(ROW_PREFIX) && row.detached && row.task_type.as_deref() == Some("shell") && !row.status.is_over()
}

impl Engine {
    /// The update `omp_jobs`: the commands that run as the bridge read them (`jobs`; an empty list says that none runs, and no list says nothing of it), whether omp takes a Stop for them (`canKill`), the commands that a Stop
    /// was sent for before the list was read (`killed`) and those that a Stop was refused for (`failed`, with omp's words).
    pub(super) fn omp_jobs(&mut self, update: &Value, out: &mut Vec<Out>) {
        if self.is_replaying() {
            return;
        }
        let can_kill = update.get("canKill").and_then(Value::as_bool).unwrap_or(false);
        let mut changed = false;
        let listed: Option<Vec<(String, String)>> = update.get("jobs").and_then(Value::as_array).map(|jobs| {
            jobs.iter()
                .filter_map(|job| {
                    let id = text(job, "id").filter(|id| is_safe_id(id))?;
                    let command = text(job, "command").unwrap_or_default();
                    Some((id.to_string(), crate::graphemes::head(command.trim(), MOST_COMMAND).to_string()))
                })
                .collect()
        });
        if let Some(listed) = &listed {
            // Each command that runs has a row. What is there stays as it is, a Stop that omp takes is learned, and one that is over is not brought back by a late list.
            for (id, command) in listed {
                let row_id = format!("{ROW_PREFIX}{id}");
                if self.chat.roster.agents().iter().any(|row| row.id == row_id && row.status.is_over()) {
                    continue;
                }
                let row = plan::Subagent {
                    id: row_id,
                    agent: "bash".to_string(),
                    description: command.clone(),
                    task: command.clone(),
                    status: plan::AgentStatus::Running,
                    detached: true,
                    task_type: Some("shell".to_string()),
                    can_stop: can_kill,
                    ..plan::Subagent::default()
                };
                changed |= self.chat.roster.told_by_task("", vec![row]);
            }
            // A command that omp no longer lists is over: stopped where the person pressed its Stop, completed where it ended by itself.
            let gone: Vec<(String, bool)> = self
                .chat
                .roster
                .agents()
                .iter()
                .filter(|row| is_job(row) && !listed.iter().any(|(id, _)| format!("{ROW_PREFIX}{id}") == row.id))
                .map(|row| (row.id.clone(), row.stopping))
                .collect();
            for (id, stopped) in gone {
                let how = if stopped { plan::AgentStatus::Aborted } else { plan::AgentStatus::Completed };
                changed |= self.chat.roster.told_by_task("", vec![plan::Subagent { id: id.clone(), status: how, ..plan::Subagent::default() }]);
                self.helper_stop_over(&id);
            }
        }
        // A Stop that did not take: the list that was read after it still has the command, or omp refused it. The Stop is back, and the agent's name says so.
        let still: Vec<(String, String)> = update
            .get("killed")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|id| listed.as_ref().is_some_and(|listed| listed.iter().any(|(listed, _)| listed == id)))
            .map(|id| (id.to_string(), String::new()))
            .chain(
                update
                    .get("failed")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|failed| Some((text(failed, "id")?.to_string(), crate::wire::tidy(text(failed, "why").unwrap_or_default(), 200).unwrap_or_default()))),
            )
            .collect();
        for (id, why) in still {
            let row_id = format!("{ROW_PREFIX}{id}");
            let Some(row) = self.chat.roster.agents().iter().find(|row| row.id == row_id && is_job(row) && row.stopping) else { continue };
            let name = if row.description.trim().is_empty() { tr!("the task").to_string() } else { row.description.clone() };
            let who = if self.who.trim().is_empty() { tr!("The agent").to_string() } else { self.who.trim().to_string() };
            changed |= self.chat.roster.stopping(&row_id, false);
            self.helper_stop_over(&row_id);
            let words = if why.is_empty() { tr_f!("{who} did not stop {name}", who = who, name = name) } else { tr_f!("{who} did not stop {name}: {why}", who = who, name = name, why = why) };
            self.agent_note(words, true, out);
        }
        if changed {
            self.tell_roster(out);
        }
    }

    /// A press on the Stop of a row in the tray (`Input::StopTask`): where the row is one of omp's commands and omp takes a Stop for it, omp is told once, and the row says `Stopping` until a list says that the command is gone.
    /// Whether the press was for such a row, taken or not: it is never the press of a task that another agent's request ends (`air_task_stop`).
    pub(super) fn omp_job_stop(&mut self, id: &str, out: &mut Vec<Out>) -> bool {
        let Some(job) = id.strip_prefix(ROW_PREFIX) else { return false };
        if !self.opts.omp_rpc {
            return false;
        }
        let takes = self.chat.roster.agents().iter().any(|row| row.id == id && is_job(row) && row.can_stop && !row.stopping);
        if takes {
            out.push(Out::Agent(notice("omp/stop_job", json!({"jobId": job}))));
            self.helper_stops.push((id.to_string(), self.now + super::helper_stop::STOP_WITHIN));
            if self.chat.roster.stopping(id, true) {
                self.tell_roster(out);
            }
        }
        true
    }
}
