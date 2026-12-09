//! omp's background commands, asked for and stopped through the bridge (`omp_jobs` reads the words).
//!
//! WHAT IS ASKED. omp tells no frame for a command that it runs apart from its turn: it says only that the session is not settled. After a turn that left it so, or a run that it began by itself and that
//! ended waiting for a job, the bridge sends omp's own `/jobs` as a prompt of its own and reads the reply (`command_output`, or the words of the answer) for the commands that run. What it finds is told to the engine
//! as the update `omp_jobs`, and the Thread makes a row of each in its tray. No card of the Thread is made of the reply. The prompt goes only where omp's list of commands names `jobs` as its own: a word that omp does
//! not know as a command would go to the model as a message of the person's.
//!
//! WHAT IS STOPPED. A press on the Stop of a row is the plain prompt `/jobs kill ID` (`omp/stop_job`): omp cancels the job and sends the model nothing. A signal to the job's process would fail it, and a job that fails
//! wakes the agent with a request that is billed. The Stop is offered only where the list of commands names `kill` under `jobs`, and the list that is read after it says which jobs are gone.
//!
//! The bridge keeps one prompt of its own out at a time, and sends none while a turn runs or one of the person's waits for its end: what waits is sent when the line is free.

use super::*;
use crate::acp::omp_jobs::{self, Job, Offer};

/// What a prompt of the bridge's own is for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Want {
    /// The list of the commands that run. `killed` are the jobs that a Stop was sent for just before: the list says which of them are gone.
    Read { killed: Vec<String> },
    /// The cancelling of one job.
    Kill(String),
}

/// A prompt of the bridge's own that was sent and has not ended.
#[derive(Debug)]
struct Asked {
    /// The id of the request that carried it.
    id: String,
    want: Want,
    /// omp took the prompt: the answer to the request said so.
    answered: bool,
    /// Its reply has been read, from `command_output` or from the words of the answer.
    heard: bool,
}

/// How many ids of ended prompts of its own the bridge keeps to know their late frames by: a prompt that omp took ends the bridge's wait for its reply, and its `prompt_result` may still come after.
const LINGERING: usize = 8;

/// What the bridge knows of omp's background commands.
#[derive(Debug, Default)]
pub(super) struct Jobs {
    /// What omp's list of commands says of `/jobs`.
    offer: Offer,
    asked: Option<Asked>,
    /// The ids of prompts of its own that ended and whose last frames may still come: the end of one is no end of a turn, and asks for nothing.
    lingering: Vec<String>,
    /// What waits for the line to be free, in the order it was wanted.
    wanted: Vec<Want>,
    /// The engine was told of a command that runs and has not been told since that none does.
    told: bool,
}

impl OmpRpcBridge {
    /// omp's list of commands, as its update or its answer gives it: whether it names `/jobs`, and `kill` under it.
    pub(super) fn jobs_commands_said(&mut self, commands: &[Value]) {
        self.jobs.offer = omp_jobs::offer_of(commands);
    }

    /// Whether the request `id` carried a prompt of the bridge's own: one that is out, or one that ended and may still have a frame to come.
    pub(super) fn jobs_owns(&self, id: Option<&str>) -> bool {
        id.is_some() && (self.jobs.asked.as_ref().is_some_and(|asked| Some(asked.id.as_str()) == id) || self.jobs.lingering.iter().any(|late| Some(late.as_str()) == id))
    }

    /// The prompt that is out is let go of, ended or given up, and its id is kept for the frames of it that may still come.
    fn jobs_let_go(&mut self) -> Option<Asked> {
        let asked = self.jobs.asked.take()?;
        if self.jobs.lingering.len() >= LINGERING {
            self.jobs.lingering.remove(0);
        }
        self.jobs.lingering.push(asked.id.clone());
        Some(asked)
    }

    /// omp says that nothing remains that could wake its session (`sessionSettled: true`, or the frame `session_settled`): no command runs, and the engine is told so if it was told of any, before the end of the turn
    /// that it waits for, so that the Done of that turn does not wait for a command that is not there. A Stop that waited for the line has nothing left to stop.
    pub(super) fn jobs_settled(&mut self, to_engine: &mut Vec<Message>) {
        self.jobs.wanted.clear();
        if std::mem::take(&mut self.jobs.told) {
            to_engine.push(self.jobs_notice(Some(&[]), &[], &[]));
        }
    }

    /// A turn ended while omp says that something could still wake the session, or a run that omp began by itself ended waiting for a job: the commands that run are asked for, once, and what waits is sent.
    pub(super) fn jobs_after(&mut self, unsettled: bool, to_rpc: &mut Vec<String>) {
        if unsettled {
            self.jobs_want(Want::Read { killed: Vec::new() });
        }
        self.jobs_pump(to_rpc);
    }

    /// Whether a prompt of the bridge's own is out: the frames that come while it is are its, and no run of the agent's, and make no new asking.
    pub(super) fn jobs_prompt_is_out(&self) -> bool {
        self.jobs.asked.is_some()
    }

    /// The engine's Stop of a command (`omp/stop_job`): the plain prompt that cancels it, sent when the line is free. A command that omp has no `kill` for, or whose id could not go in a prompt, is not asked about, and the
    /// engine is told at once that it was not stopped.
    pub(super) fn jobs_stop(&mut self, params: &Value, to_rpc: &mut Vec<String>, to_engine: &mut Vec<Message>) {
        let Some(id) = params.get("jobId").and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty()) else { return };
        if !self.jobs.offer.kill || !omp_jobs::is_safe_id(id) {
            to_engine.push(self.jobs_notice(None, &[], &[(id.to_string(), String::new())]));
            return;
        }
        self.jobs_want(Want::Kill(id.to_string()));
        self.jobs_pump(to_rpc);
    }

    /// The answer to a prompt of the bridge's own. One that omp refused ends it, and a Stop that was refused is said to the engine in omp's own words, so that the row has its Stop back. For an omp that tells the reply in
    /// the answer and not as `command_output`, the words are read here.
    pub(super) fn jobs_answered(&mut self, resp: &RpcResponseFrame, to_rpc: &mut Vec<String>, to_engine: &mut Vec<Message>) {
        // A late word of a prompt that ended has nothing left to do.
        if !self.jobs.asked.as_ref().is_some_and(|asked| asked.id.as_str() == resp.id.as_deref().unwrap_or_default()) {
            return;
        }
        if !resp.success {
            if let Some(Asked { want: Want::Kill(id), .. }) = self.jobs_let_go() {
                let why = resp.error.as_deref().unwrap_or_default().trim();
                to_engine.push(self.jobs_notice(None, &[], &[(id, crate::graphemes::head(why, 200).to_string())]));
            }
            self.jobs_pump(to_rpc);
            return;
        }
        let heard = match self.jobs.asked.as_mut() {
            Some(asked) => {
                asked.answered = true;
                asked.heard
            }
            None => return,
        };
        let words = resp.data.as_ref().and_then(|data| data.get("output").or_else(|| data.get("message"))).and_then(Value::as_str).filter(|words| !words.trim().is_empty());
        if let (false, Some(words)) = (heard, words) {
            self.jobs_heard(words, to_engine);
        }
        self.jobs_ends_if_told(to_rpc);
    }

    /// A `command_output` frame: while a prompt of the bridge's own is out and its reply has not come, that is the reply, and no card is made of it. Whether it was.
    pub(super) fn jobs_output(&mut self, command: Option<&str>, text: &str, to_rpc: &mut Vec<String>, to_engine: &mut Vec<Message>) -> bool {
        let other = command.map(|name| name.trim().trim_start_matches('/')).is_some_and(|name| name != "jobs");
        if other || !self.jobs.asked.as_ref().is_some_and(|asked| !asked.heard) {
            return false;
        }
        self.jobs_heard(text, to_engine);
        self.jobs_ends_if_told(to_rpc);
        true
    }

    /// The `prompt_result` of a prompt of the bridge's own: it ends it, whatever else was said, and is no end of a turn of the agent's, now or when it comes late. Whether it was one.
    pub(super) fn jobs_result(&mut self, id: Option<&str>, to_rpc: &mut Vec<String>) -> bool {
        if !self.jobs_owns(id) {
            return false;
        }
        if self.jobs.asked.as_ref().is_some_and(|asked| Some(asked.id.as_str()) == id) {
            self.jobs_ends(to_rpc);
        } else {
            self.jobs_pump(to_rpc);
        }
        // Its last frame has come: the id is no longer known.
        self.jobs.lingering.retain(|late| Some(late.as_str()) != id);
        true
    }

    /// The prompt of the bridge's own that is out has had its answer and its reply: it is over.
    fn jobs_ends_if_told(&mut self, to_rpc: &mut Vec<String>) {
        if self.jobs.asked.as_ref().is_some_and(|asked| asked.answered && asked.heard) {
            self.jobs_ends(to_rpc);
        }
    }

    /// The prompt that is out is over. A Stop is followed by the list of the commands that run, which says whether the command is gone.
    fn jobs_ends(&mut self, to_rpc: &mut Vec<String>) {
        if let Some(Asked { want: Want::Kill(id), .. }) = self.jobs_let_go() {
            self.jobs.wanted.insert(0, Want::Read { killed: vec![id] });
        }
        self.jobs_pump(to_rpc);
    }

    /// The reply of the prompt that is out, read. The list of a reading is told to the engine, with the jobs that a Stop was sent for before it; the reply to a Stop says nothing that is wanted.
    fn jobs_heard(&mut self, text: &str, to_engine: &mut Vec<Message>) {
        let Some(asked) = self.jobs.asked.as_mut() else { return };
        asked.heard = true;
        let Want::Read { killed } = &asked.want else { return };
        let killed = killed.clone();
        let jobs = omp_jobs::read_jobs(text);
        self.jobs.told |= !jobs.is_empty();
        to_engine.push(self.jobs_notice(Some(&jobs), &killed, &[]));
    }

    /// Something is wanted: a reading where omp names `/jobs`, a Stop where it names `kill`. What is wanted already, or is out, is not wanted twice, and a prompt that omp took and that has said nothing since is let go.
    fn jobs_want(&mut self, want: Want) {
        let reading = matches!(want, Want::Read { .. });
        if (reading && !self.jobs.offer.jobs) || (!reading && !self.jobs.offer.kill) {
            return;
        }
        if self.jobs.asked.as_ref().is_some_and(|asked| asked.answered) {
            self.jobs_let_go();
        }
        let waiting = self.jobs.wanted.contains(&want) || self.jobs.asked.as_ref().is_some_and(|asked| asked.want == want);
        if !waiting {
            self.jobs.wanted.push(want);
        }
    }

    /// Sends what waits, once the line is free: no prompt of the bridge's own is out, no turn runs, and none of the person's waits for its end.
    pub(super) fn jobs_pump(&mut self, to_rpc: &mut Vec<String>) {
        if self.jobs.asked.is_some() || self.streaming || self.pending_prompt_acp_id.is_some() || self.jobs.wanted.is_empty() {
            return;
        }
        let want = self.jobs.wanted.remove(0);
        let message = match &want {
            Want::Read { .. } => "/jobs".to_string(),
            Want::Kill(id) => match omp_jobs::kill_prompt(id) {
                Some(message) => message,
                None => return,
            },
        };
        let id = self.send_cmd(RpcCommand::Prompt { message, images: Vec::new(), streaming_behavior: None }, to_rpc);
        self.jobs.asked = Some(Asked { id, want, answered: false, heard: false });
    }

    /// The update that tells the engine of the commands: the list as it stands now where there is one (an empty list says that none runs), whether omp takes a Stop for them, the jobs that a Stop was sent for before the
    /// list was read, and those that a Stop was refused for with omp's words.
    fn jobs_notice(&self, jobs: Option<&[Job]>, killed: &[String], failed: &[(String, String)]) -> Message {
        let mut update = json!({"sessionUpdate": "omp_jobs", "canKill": self.jobs.offer.kill});
        if let Some(jobs) = jobs {
            update["jobs"] = jobs.iter().map(|job| json!({"id": job.id, "command": job.command})).collect();
        }
        if !killed.is_empty() {
            update["killed"] = json!(killed);
        }
        if !failed.is_empty() {
            update["failed"] = failed.iter().map(|(id, why)| json!({"id": id, "why": why})).collect();
        }
        session_update_notice(&self.session_id, update)
    }
}
