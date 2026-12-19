//! What the task of a helper changed and which checks were seen to end, looked at from the window and told to the Thread of the assistant that handed the work out, under the row of the result
//! (`chat_ui/evidence.rs` draws it; `assistant_tasks/evidence` is what makes it).
//!
//! WHEN IT LOOKS: once, when the result is told in the Thread (`delegate_tell_here`), and again when a person opens the details of the line. Never on a timer, never at a draw, and never because the
//! same result came again: a notice that comes with the key of one that was shown is that row and makes no look (`delegate_tell_here`), and a look that makes the same result again changes nothing
//! (`Ledger`). What is looked at is read only: git in the Worktree of the task, in a bounded time and off the thread that draws, and the commands of the helper's own Thread as that Thread holds
//! them. No check is started, no model is asked, and nothing is run in the Worktree.
//!
//! WHOSE RESULT IT IS. Everything is kept for a pair: the Thread that was told (the assistant's) and the Thread of the helper that did the work. The row that was told says which task it is of
//! and what it said. The Thread of the helper is taken in only where it is the conversation that the task was begun in (`Binding::owns_thread`), so rows of another Thread are no checks of this
//! task; a look that comes back late, or after another look was asked for the same row, is let go of; and the line stands under that row only (`chat_ui::EvidenceAct`). What a press on a line asks
//! for is done only for a link that the result of that very row holds, and a file is opened only inside the Worktree of the task and only while the assistant may still be used in its folder (asked again at the press).
//!
//! WHAT A RESTART KEEPS. The disk holds the record of the task (its Worktree, its Thread, and what the helper reported with the moment it did) and the helper's own Thread. Nothing that was looked at is
//! kept: not the line, not the result, not where the task stood when its result first came. A Cursio that starts again draws no line under a result that was told before, and a result that is told to it
//! then is looked at anew from the record, the Worktree and the Thread as they are now. It stands only as far as the moment of the report says (a file written after it makes it out of date, `Standing`);
//! a change that left no file behind, such as a file taken back to what it was, is not seen.

use super::*;
use crate::assistant_tasks::evidence::{Assessment, Facts as Told, GitWitness, Ledger, Link as Spot, Reach, Stamp, Taken, assess};
use crate::chat_ui::{EvidenceAct, Evidenced, Evidences};
use std::collections::BTreeMap;
use std::path::Component;

/// The most results that a window holds the line of: the oldest is let go of when a new one would be beyond that.
const MOST_ROWS: usize = 200;

/// The row that a result was told as, in the Thread of the assistant.
struct Row {
    task: OperationId,
    /// What the row said when it was told: the line stands under a row that says this and under no other of the same helper.
    said: String,
    /// When it was told, counted by the window and not by a clock: the oldest rows go first.
    order: u64,
}

/// What the window holds of the looks it made. It is the window's own and is not kept anywhere: a Cursio that starts again looks at what the Threads tell it again.
#[derive(Default)]
pub(super) struct Looked {
    /// One result for each task, as taken in: a look that makes the same result again changes nothing.
    ledger: Ledger,
    /// The rows that results were told as, by the Thread that was told and the Thread of the helper that did the work.
    rows: BTreeMap<(PaneId, PaneId), Row>,
    /// Where each task stood when the result that is told now first came: a later look is told from it, so that a result that stood and stands no more does not stand again because it was looked at once
    /// more. A result that is told again for the task (the answer to a follow-up) begins it anew.
    base: BTreeMap<String, Stamp>,
    /// Where the Worktree of each task really was at its last look, with every link in its path followed: a press on a file is done only while that is still the folder, so that a Worktree that was
    /// taken away and put back as a link to another folder between the look and the press is not read as if nothing had changed.
    roots: BTreeMap<String, PathBuf>,
    /// The look that was asked for last for a row: an older one that comes back after it is let go of.
    asked: BTreeMap<(PaneId, PaneId), u64>,
    /// What each Thread is told.
    told: BTreeMap<PaneId, Rc<Evidences>>,
    count: u64,
}

impl Looked {
    /// Whether the Thread `parent` is told something for the row of the helper `child` that said `said`.
    fn shows(&self, parent: PaneId, child: PaneId, said: &str) -> bool {
        self.told.get(&parent).and_then(|told| told.by_pane.get(&child)).is_some_and(|one| one.said == said)
    }

    /// Lets go of the oldest rows (and of what was made of them) when there are more than the most.
    fn trim(&mut self) {
        while self.rows.len() > MOST_ROWS {
            let Some(oldest) = self.rows.iter().min_by_key(|(_, row)| row.order).map(|(key, _)| *key) else { break };
            if let Some(row) = self.rows.remove(&oldest) {
                self.ledger.forget(&row.task);
                self.base.remove(row.task.as_str());
                self.roots.remove(row.task.as_str());
            }
            self.asked.remove(&oldest);
            if let Some(told) = self.told.get(&oldest.0) {
                let mut kept = (**told).clone();
                kept.by_pane.remove(&oldest.1);
                self.told.insert(oldest.0, Rc::new(kept));
            }
        }
    }
}

/// The rows of a Thread that matter to what the commands of a task are read from: each call that ran a command with all that it printed, and the kind and state of every other (an edit stands
/// between two checks and makes the first older). What the Thread said, and what the other calls printed, is not copied. A command that was stopped only because nobody told how it ended (its
/// Thread was cut short, or came back from a session that stopped short: `ChatLog::outcome_unknown`) is given as it was told, begun and not ended: it may have run to its end, and a check that a
/// person stopped is the only one that was not run.
fn calls_of(log: &chat::ChatLog) -> Vec<chat::Item> {
    log.items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Tool(tool) if tool.kind == "execute" => {
                let mut call = tool.clone();
                if call.state == chat::ToolState::Stopped && log.outcome_unknown(&call.id) {
                    call.state = chat::ToolState::Running;
                }
                Some(chat::Item::Tool(call))
            }
            chat::Item::Tool(tool) => Some(chat::Item::Tool(chat::Tool {
                id: tool.id.clone(),
                title: tool.title.clone(),
                kind: tool.kind.clone(),
                state: tool.state,
                details: Vec::new(),
                whole: Vec::new(),
                parent: tool.parent.clone(),
                agent: tool.agent.clone(),
                args: None,
                purpose: None,
            })),
            _ => None,
        })
        .collect()
}

/// Where a path that a result names is, inside the Worktree that the result is of: none for a path that is empty, absolute, or leaves the Worktree by `..`.
fn inside(worktree: &str, path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    let plain = !worktree.is_empty() && path.components().next().is_some() && path.components().all(|part| matches!(part, Component::Normal(_)));
    plain.then(|| Path::new(worktree).join(path))
}

/// Whether `spot` is one of the places that `result` itself names: a press on a line is done for those and for nothing else.
fn names(result: &Assessment, spot: &Spot) -> bool {
    let details = &result.details;
    details.files.rows.iter().any(|row| row.link == *spot)
        || details.checks.rows.iter().any(|row| row.output.as_ref() == Some(spot))
        || details.flags.rows.iter().any(|flag| flag.link == *spot)
}

impl Workspace {
    /// What the Thread at `parent` is told of the results that were told to it: nothing where none was looked at.
    pub(in crate::workspace) fn delegate_evidences(&self, parent: PaneId) -> Rc<Evidences> {
        self.delegate.evidence.told.get(&parent).cloned().unwrap_or_default()
    }

    /// The result of the task `task` was told in the Thread `parent` as the row that said `said`, and the helper that did it has the Thread `child`: the task is looked at, off the thread that draws.
    /// A helper that has no pane here is looked at by no one: its Thread is where the checks are read, and a Worktree alone does not say which task it was for.
    pub(super) fn delegate_note_result(&mut self, parent: PaneId, child: PaneId, task: &OperationId, said: &str, cx: &mut Context<Self>) {
        if child == 0 || self.delegate.stores.tasks.read().get(task).is_none() {
            return;
        }
        let looked = &mut self.delegate.evidence;
        looked.count += 1;
        let order = looked.count;
        looked.rows.insert((parent, child), Row { task: task.clone(), said: said.to_string(), order });
        // A result that is told is told once (`delegate_tell_here`), so another for the same task is the answer to a follow-up, after the helper worked on: it stands from its own first look and not from
        // where the round before it stood, which the helper was asked to move on from.
        looked.base.remove(task.as_str());
        looked.trim();
        self.delegate_look_at(parent, child, cx);
    }

    /// Asks for a look at the task of the row of the helper `child` in the Thread `parent`: what the window holds is gathered here, and git is read in the background.
    fn delegate_look_at(&mut self, parent: PaneId, child: PaneId, cx: &mut Context<Self>) {
        let Some(task_id) = self.delegate.evidence.rows.get(&(parent, child)).map(|row| row.task.clone()) else { return };
        let Some(task) = self.delegate.stores.tasks.read().get(&task_id).cloned() else { return };
        // The Thread that is in the pane of the helper now: its conversation, and what it holds of the calls. Whether it is the one that did the task is for the look to say.
        let thread = self.panes.get(&child).and_then(|pane| {
            let terminal = pane.terminal.read(cx);
            Some((terminal.session()?.to_string(), calls_of(terminal.chat()?)))
        });
        let kept = self.delegate.evidence.base.get(task_id.as_str()).cloned();
        let (now, reach) = (self.delegate.stores.tasks.now(), self.delegate.stores.people.clone());
        let looked = &mut self.delegate.evidence;
        looked.count += 1;
        let ticket = looked.count;
        looked.asked.insert((parent, child), ticket);
        cx.spawn(async move |this, cx| {
            let (result, root) = cx
                .background_executor()
                .spawn(async move {
                    let facts = Told { thread: thread.as_ref().map(|(name, items)| (name.as_str(), items.as_slice())), kept: kept.as_ref(), ..Told::default() };
                    let result = assess(&task, now, &reach, &GitWitness::default(), &facts);
                    // Where the folder really is at this look, asked here and not at a press: the press compares with it.
                    let root = Some(result.binding.path.as_str()).filter(|path| !path.is_empty()).and_then(|path| crate::os_fs::canonical(Path::new(path)).ok());
                    (result, root)
                })
                .await;
            let _ = this.update(cx, |this, cx| this.delegate_looked(parent, child, ticket, (result, root), cx));
        })
        .detach();
    }

    /// A look came back, with the folder of the Worktree as it was found. It is let go of when the row is gone, when another look was asked for the row after it, or when it is not of the task that the
    /// row was told for. Otherwise it is taken in, and the Thread is told only when that changes what it was told.
    fn delegate_looked(&mut self, parent: PaneId, child: PaneId, ticket: u64, (result, root): (Assessment, Option<PathBuf>), cx: &mut Context<Self>) {
        let looked = &mut self.delegate.evidence;
        if looked.asked.get(&(parent, child)) != Some(&ticket) {
            return;
        }
        let Some((task, said)) = looked.rows.get(&(parent, child)).map(|row| (row.task.clone(), row.said.clone())) else { return };
        if result.binding.task != task {
            return;
        }
        if let Some(stamp) = &result.stamp {
            looked.base.entry(task.as_str().to_string()).or_insert_with(|| stamp.clone());
        }
        // The folder of the latest look is the one that a press is held to, whether or not this look said anything new.
        match root {
            Some(root) => looked.roots.insert(task.as_str().to_string(), root),
            None => looked.roots.remove(task.as_str()),
        };
        let taken = looked.ledger.take(result);
        if taken == Taken::Same && looked.shows(parent, child, &said) {
            return;
        }
        let Some(held) = looked.ledger.get(&task) else { return };
        let mut told = looked.told.get(&parent).map(|told| (**told).clone()).unwrap_or_default();
        told.by_pane.insert(child, Evidenced { said, result: Rc::new(held.clone()) });
        looked.told.insert(parent, Rc::new(told));
        if let Some(chat) = self.panes.get(&parent).and_then(|pane| pane.chat.clone()) {
            chat.update(cx, |chat, cx| chat.evidence_changed(child, cx));
        }
        cx.notify();
    }

    /// A press on the line under a result in the Thread `parent`: its details were opened (the task is looked at again, so that they say what is true now), or a file or a command of them was
    /// pressed (it is shown where it can be read). Only for a row that this window told in that Thread, and only for a place that the result of that row names.
    pub(in crate::workspace) fn delegate_evidence_act(&mut self, parent: PaneId, act: EvidenceAct, window: &mut Window, cx: &mut Context<Self>) {
        let (child, spot) = match act {
            EvidenceAct::Look(child) => {
                self.delegate_look_at(parent, child, cx);
                return;
            }
            EvidenceAct::Go { pane, spot } => (pane, spot),
        };
        // A page is a web address that a service named: nothing here opens an address.
        if matches!(spot, Spot::Page { .. }) {
            return;
        }
        let (bound, looked_at, task) = {
            let looked = &self.delegate.evidence;
            let Some(row) = looked.rows.get(&(parent, child)) else { return };
            if !looked.shows(parent, child, &row.said) {
                return;
            }
            let Some(result) = looked.ledger.get(&row.task) else { return };
            if !names(result, &spot) {
                return;
            }
            (result.binding.clone(), looked.roots.get(row.task.as_str()).cloned(), row.task.clone())
        };
        // The person pressed in this Thread, so it is the pane that the way back from the place that the press leads to comes to, and its field has the keyboard when what was opened is put away. A press
        // that comes to nothing leaves the keyboard, and what was typed, where it was.
        self.focus_pane(parent, window, cx);
        match spot {
            Spot::Diff { path, line } => {
                // The details may have stood open while the assistant was put away or its Project was taken back, and a look is made under the answer of its own moment: a file is read only while the assistant
                // may still be used in the folder of the task, asked of the files and the disk again here as the look asks it (`Reach`).
                if !self.delegate_may_read(&task) {
                    self.say_here(tr!("The assistant may not be used in that folder now").to_string(), true, cx);
                    return;
                }
                self.delegate_show_file(&bound.path, looked_at.as_deref(), &path, line, window, cx)
            }
            Spot::Output { thread: said, call } => {
                // The card of a command is in the Thread that the task was begun in, and that Thread is the one in the pane of the helper: another is not where this command ran.
                let here = bound.thread == said && self.panes.get(&child).is_some_and(|pane| pane.terminal.read(cx).session() == Some(said.as_str()));
                let chat = self.panes.get(&child).and_then(|pane| pane.chat.clone()).filter(|_| here);
                let Some(chat) = chat else {
                    self.say_here(tr!("The Thread that ran it is not open here").to_string(), true, cx);
                    return;
                };
                if !self.reveal(child, window, cx) {
                    self.say_here(tr!("The Thread that ran it is not open here").to_string(), true, cx);
                    return;
                }
                if !chat.update(cx, |chat, cx| chat.show_call(&call, cx)) {
                    self.say_here(tr!("That command is not in its Thread any more").to_string(), true, cx);
                }
            }
            Spot::Page { .. } => {}
        }
    }

    /// Whether the assistant that answers for the task `task` may be used in the folder of the task now, as the files of the assistants and the disk say it at this moment (the answer of `Reach`, never
    /// one from before). A task that its record no longer holds is not one that a file is read for. The way back from the History of an assistant to the Thread of a task asks it too (`notes_open_place`).
    pub(in crate::workspace) fn delegate_may_read(&self, task: &OperationId) -> bool {
        let held = self.delegate.stores.tasks.read().get(task).cloned();
        held.is_some_and(|task| self.delegate.stores.people.still(&task).is_ok())
    }

    /// Shows a file that a task changed, at the line where its change begins: the viewer of the Files panel opens it from the Worktree of the task, whichever project the panel shows. The path is the
    /// one that the result names, below the Worktree and nowhere else, and the Worktree is the folder that was looked at: what is opened is the file that was found there, with every link followed.
    fn delegate_show_file(&mut self, worktree: &str, looked_at: Option<&Path>, path: &str, line: Option<u32>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = inside(worktree, path) else { return };
        // A link that leads out of the Worktree is not followed, a folder that is another one now (taken away and put back as a link) is not read in the place of the one that was looked at, and a file
        // that is gone is said to be.
        let held = crate::os_fs::canonical(Path::new(worktree)).ok().zip(crate::os_fs::canonical(&file).ok());
        let Some((root, found)) = held.filter(|(root, found)| looked_at == Some(root.as_path()) && found.starts_with(root) && found.is_file()) else {
            self.say_here(tr!("That file is not in its Worktree any more").to_string(), true, cx);
            return;
        };
        self.preview_open_in_tree(&root, &found, line.map(|line| line as usize), window, cx);
    }

    /// What the Thread at `parent` is told for the row of the helper `child`, for a test: the row it said and what was seen.
    #[cfg(test)]
    pub(super) fn delegate_evidence_of(&self, parent: PaneId, child: PaneId) -> Option<Evidenced> {
        self.delegate.evidence.told.get(&parent)?.by_pane.get(&child).cloned()
    }

    /// How many results the ledger of this window holds, for a test.
    #[cfg(test)]
    pub(super) fn delegate_evidence_held(&self) -> usize {
        self.delegate.evidence.ledger.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_a_result_names_is_below_the_worktree_or_it_is_none() {
        assert_eq!(inside("/w/tree", "src/a.rs"), Some(Path::new("/w/tree").join("src/a.rs")));
        for bad in ["", "/etc/passwd", "../outside.txt", "src/../../outside.txt", "./a.rs"] {
            assert_eq!(inside("/w/tree", bad), None, "{bad:?} leads out of the Worktree or is no file of it");
        }
        assert_eq!(inside("", "a.rs"), None, "a task with no Worktree has no place to name");
    }

    #[test]
    fn a_command_that_nobody_told_the_end_of_is_given_as_not_ended_and_one_that_a_person_stopped_as_stopped() {
        use crate::chat::{Event, ToolState};
        let begin = |id: &str| Event::ToolBegan { id: id.into(), title: format!("cargo test {id}"), kind: "execute".into(), parent: None, agent: None, args: None };
        let log = crate::testkit::small::log_of(vec![
            Event::Hello { who: "Codex".into(), cwd: "/work".into(), ready: true, session: None },
            crate::testkit::small::user("test it"),
            Event::Started,
            begin("a"),
            // The session was told again from its history and stopped short: nobody said how the call `a` ended.
            Event::Resumed { loaded: true, told: 3 },
            begin("b"),
            Event::ToolEnded { id: "b".into(), title: String::new(), ok: false, details: Vec::new(), stopped: true },
        ]);
        assert!(log.outcome_unknown("a") && !log.outcome_unknown("b"), "the Thread tells the two apart");
        let states: Vec<ToolState> = calls_of(&log).iter().filter_map(|item| if let chat::Item::Tool(tool) = item { Some(tool.state) } else { None }).collect();
        assert_eq!(states, [ToolState::Running, ToolState::Stopped], "the one that was cut short is not ended, and the one that was stopped is");
    }
}
