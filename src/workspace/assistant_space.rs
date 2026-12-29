//! The page of an assistant, as the window gives it to the Thread (`chat_ui::assistant_space`): what the records of that one assistant in that one Project say, and where a press on a line of it leads.
//!
//! WHAT IT IS MADE FROM: the tie of the pane (`tie_of_pane`: the assistant, the Project, the binding and who it is for), the tasks (`assistant_tasks`), the decisions (`assistant_memory`), the background
//! runs (`assistant_triggers::history`) and the conversations that the assistant is tied to in that Project, with the live title or the title and time already in Sessions. Nothing is asked of a model,
//! no agent is started and nothing is written to read it. The records are read from the disk, so what a frame is given is at most a second old (`FRESH`).
//!
//! WHERE A PRESS LEADS: every line says only what it is (`Go`); the window reads the tie of the pane and the record again at the press, and goes only where they still agree: a task that the assistant no longer
//! owns in that Project, a conversation that is not one of its bindings there and a pane that is no longer the assistant's lead nowhere, and the corner of the window says so. A question goes to the Thread of the
//! task, which is where it is asked; a result goes to the line in the conversation that handed the task over, where it was told (`delegate_thread_told`, `delegate_held`); a yes goes to the card over the field
//! of that conversation; the decisions go to the card that already holds them.
//!
//! WHAT IS KEPT: how each assistant's page was left (the tab, and whether the person had gone on into a conversation), in a small file of Cursio's own, so that the page comes back as it was after another tab
//! was in front and after Cursio was started again. A draft in the field is the Thread's own and is kept the way every draft is.

use super::*;
mod recovery;
mod restart;
mod restart_gate;
mod rejoin;
pub(super) mod run_history;
mod run_links;
mod task_links;
mod task_route;
pub(super) use rejoin::{Return, destination, pending};
pub(super) use recovery::source_is_current;
use crate::assistant_space::messages::saved;
use crate::assistant_space::{self as page, Chat, Facts, Go, Ink, Need, Ran, Stand, View};
use crate::assistant_tasks::id::OperationId;
use crate::assistants::agent::Part;
use crate::assistants::id::AssistantId;
use crate::assistants::record::Assistant;
use crate::chat_ui::{SpaceAct, SpaceGiven};
use std::time::{SystemTime, UNIX_EPOCH};
use crate::assistant_skills::home::Home;
use crate::assistant_skills::manifest::{Mode, Sync as SkillSync};
use crate::assistants::store::Store as AssistantStore;
use std::io::{self, ErrorKind};

/// How long what was read for a page is good for: the records are read from the disk, and a frame is not the time to read them.
const FRESH: Duration = Duration::from_secs(1);
/// The most pages that are held at once, and the most assistants whose way is kept in the file.
const MOST: usize = 64;
/// The name of the file, in the folder of Cursio's own data.
const FILE: &str = "assistant-pages.tsv";

/// How each assistant's page was left: in the window, and in the file where there is one (a test has none).
pub(super) struct Views {
    by: HashMap<String, View>,
    file: Option<PathBuf>,
}

impl Views {
    /// The way this window keeps it: in the file, which is read once now. A test keeps it in memory.
    pub(super) fn here() -> Views {
        if cfg!(test) { Views::in_memory() } else { Views::in_file(crate::config::data_dir().join(FILE)) }
    }

    pub(super) fn in_memory() -> Views {
        Views { by: HashMap::new(), file: None }
    }

    /// Reads `file`: a row that is not an assistant's, and a file that is not there, say nothing.
    pub(super) fn in_file(file: PathBuf) -> Views {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let by = text
            .lines()
            .filter_map(|line| {
                let (id, view) = line.split_once('\t')?;
                AssistantId::parse(id)?;
                Some((id.to_string(), View::read(view)))
            })
            .take(MOST)
            .collect();
        Views { by, file: Some(file) }
    }

    pub(super) fn get(&self, id: &AssistantId) -> Option<View> {
        self.by.get(id.as_str()).copied()
    }

    pub(super) fn return_to(&mut self, id: &AssistantId) {
        let tab = self.get(id).unwrap_or_default().tab;
        self.set(id, View { tab, away: false });
    }

    /// Keeps how `id`'s page was left, and writes the file where one changed. A file that cannot be written leaves the way kept for this run only, which is all that was lost.
    pub(super) fn set(&mut self, id: &AssistantId, view: View) {
        if self.by.get(id.as_str()) == Some(&view) {
            return;
        }
        if self.by.len() >= MOST && !self.by.contains_key(id.as_str()) {
            return;
        }
        self.by.insert(id.as_str().to_string(), view);
        let Some(file) = &self.file else { return };
        let mut rows: Vec<String> = self.by.iter().map(|(id, view)| format!("{id}\t{}", view.kept())).collect();
        rows.sort();
        let _ = crate::atomic_file::write_quick(file, rows.join("\n").as_bytes(), crate::atomic_file::PRIVATE);
    }
}

/// What was read for the pages, by assistant, Project and conversation, and when.
#[derive(Default)]
pub(super) struct Pages {
    pub(super) work: super::assistant_strip::work::Cache,
    by: HashMap<String, (Instant, Rc<page::Space>)>,
    snapshot: Option<Rc<crate::assistants::snapshot::Snapshot>>,
}

impl Pages {
    pub(super) fn clear(&mut self) {
        self.work = Default::default();
        self.snapshot = None;
        self.by.clear();
    }

    fn fresh(&self, key: &str) -> Option<Rc<page::Space>> {
        self.by.get(key).filter(|(at, _)| at.elapsed() < FRESH).map(|(_, space)| space.clone())
    }

    fn keep(&mut self, key: String, space: Rc<page::Space>) {
        if self.by.len() >= MOST {
            self.by.clear();
        }
        self.by.insert(key, (Instant::now(), space));
    }
}

pub(super) enum Destination {
    Conversation,
    Overview,
    Restore,
}

impl Workspace {
    /// The assistant that the Thread of `pane` is, with the Project, the binding and who it is for, as the one place that says it (`tie_of_pane`). None in a window of another Computer, which has no assistants.
    pub(super) fn space_tie(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<super::assistants::Of> {
        if self.machine.is_some() {
            return None;
        }
        self.tie_of_pane(pane, &self.assistants_seen().snapshot, cx)
    }

    /// What the Thread of `pane` is given for its page in each frame: none where it is no assistant's Thread. What the page shows is given only where the Thread asks for it (`wanted`: the person is not in the
    /// conversation), and is read from the records again when what was read is older than a second.
    pub(super) fn space_of(&self, pane: PaneId, wanted: bool, cx: &gpui_kit::App) -> Option<SpaceGiven> {
        let tie = self.space_tie(pane, cx)?;
        let look = self.assistants_seen();
        let one = look.snapshot.get(&tie.assistant).filter(|one| one.is_active())?;
        let saved = self.assistants.views.borrow().get(&tie.assistant).unwrap_or_default();
        // A press on the row of the assistant asked for the page before this Thread was up: that, and not the way it was left, is the first thing it shows.
        let saved = if self.assistants.asked.borrow_mut().remove(&pane) { View::default() } else { saved };
        let space = wanted.then(|| {
            self.assistants.pages.borrow_mut().snapshot = Some(look.snapshot.clone());
            // Keep unnamed panes separate and refresh the page after each handoff, question or result.
            let binding = tie.binding.as_ref().map_or_else(|| format!("pane-{pane}"), |binding| binding.as_str().to_string());
            let key = format!("{}/{}/{}/{}/{}", tie.assistant, tie.project, binding, look.snapshot.revision(), self.delegate.task_revision.get());
            let held = self.assistants.pages.borrow().fresh(&key);
            held.unwrap_or_else(|| {
                let mut space = self.space_built(Some(pane), &tie, one, cx);
                super::assistant_transfer::populate(&mut space, &tie, one, &look.snapshot, self.delegate.stores.tasks.read().all());
                // Transfer compares the original report. Only the presentation copy is searchable.
                scrub_page(&mut space);
                for report in space.reports.values_mut() {
                    *report = crate::assistant_find::history::searchable_report(report);
                }
                let made = Rc::new(space);
                self.assistants.pages.borrow_mut().keep(key, made.clone());
                made
            })
        });
        let target = tie.binding.as_ref().map(|binding| crate::chat_ui::assistant_command::Target {
            assistant: tie.assistant.as_str().to_owned(),
            project: tie.project.to_string(),
            binding: Some(binding.as_str().to_owned()),
            name: one.name.clone(),
        });
        Some(SpaceGiven { target, space, saved })
    }

    /// The page of `one` in the Project of `tie`, made now from the records.
    fn space_built(&self, pane: Option<PaneId>, tie: &super::assistants::Of, one: &Assistant, cx: &gpui_kit::App) -> page::Space {
        let tasks = self.delegate.stores.tasks.read();
        let decisions = self.assistants.notes.memory.read();
        // The background runs: what the journal of the assistant says of the triggers. The rows of its tasks are the page's own (made from the tasks), and a run that made a task is that task's line, so that
        // nothing is told twice.
        let runs: Vec<Ran> = self
            .assistants
            .notes
            .wake
            .project_runs(&one.id, &tie.project, tasks.all())
            .into_iter()
            .map(|row| {
                let ink = match row.outcome.kind() {
                    crate::assistant_memory::history::Kind::Worked => Ink::Good,
                    crate::assistant_memory::history::Kind::WaitingForYou => Ink::Warn,
                    crate::assistant_memory::history::Kind::Failed => Ink::Bad,
                    _ => Ink::Quiet,
                };
                let trigger = row.trigger.as_deref().and_then(crate::assistant_triggers::record::TriggerId::parse);
                let how = run_history::outcome(&row);
                Ran { trigger, key: row.id, at: row.at, what: row.what, how, ink }
            })
            .collect();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
        let zone = crate::zone::Zone::local();
        // Expired proposals stay recoverable in the review card, without
        // asking for approval on the overview or displacing active notes.
        let prefs = super::assistant_review::Preferences::for_owner(&one.id);
        let active: Vec<_> = decisions.of(&one.id, &tie.project)
            .filter(|note| !prefs.as_ref().is_some_and(|prefs| prefs.stale_offer(note, now)))
            .cloned().collect();
        let snapshot = self.assistants_seen().snapshot;
        let gate = crate::assistant_find::access::history_gate(&snapshot, &tasks, &crate::assistant_find::access::Disk, &tie.assistant, &tie.project);
        let mut space = page::build_visible(&Facts {
            assistant: one,
            project: &tie.project,
            project_label: pane.and_then(|pane| self.assistant_project_words(pane, cx)).unwrap_or_default(),
            tasks: tasks.all(),
            decisions: &active,
            runs,
            chats: self.space_chats(pane, tie, one, now, cx),
            now,
            zone: &zone,
        }, gate);
        // Keep the normal order within each group. A waiting conversation
        // belongs in the short Overview even if it is older than recent work.
        let waiting: std::collections::HashSet<_> = space.tasks.iter()
            .filter(|item| item.stand.asks_you()).filter_map(|item| item.caller.as_deref()).collect();
        space.chats.sort_by_key(|chat| !waiting.contains(chat.binding.as_str()));
        if !active.is_empty() {
            let labels = super::assistant_notes::review_topics(&one.id, active.iter()).unwrap_or_default();
            space.memory_hits = crate::assistant_find::history::Memory::scoped(&one.id, &tie.project, &active, labels);
        }
        space.avatar = super::assistant_identity::avatar(one.id.as_str()).unwrap_or_default();
        (space.review_status, space.review_preview) = self.review_badge(tie, &decisions);
        space
    }

    /// The conversations that `one` is tied to in the Project of `tie`, the one this Thread is in among them. A conversation that its binding has not named yet has not begun, and is none.
    fn space_chats(&self, pane: Option<PaneId>, tie: &super::assistants::Of, one: &Assistant, now: u64, cx: &gpui_kit::App) -> Vec<Chat> {
        let live = pane.and_then(|pane| self.panes.get(&pane)).and_then(|held| held.terminal.read(cx).chat());
        let project = pane.and_then(|pane| self.assistant_project_words(pane, cx)).unwrap_or_default();
        let snapshot = self.assistants_seen().snapshot;
        let mut chats: Vec<Chat> = one
            .bindings
            .iter()
            .filter(|binding| matches!(binding.part, Part::Talks) && binding.project == tie.project)
            .filter_map(|binding| {
                let conversation = binding.conversation.as_deref()?;
                let here = tie.binding.as_ref() == Some(&binding.id);
                let past = self.assistant_session_row(&binding.who.agent, conversation);
                // Session names are keyed by provider, so first verify the
                // binding and its Project before reading a local rename.
                let scoped = crate::assistants::reopen::eligible(&snapshot, &one.id, binding)
                    && one.allowed.iter().any(|place| place.project == tie.project
                        && past.is_none_or(|row| row.cwd == std::path::Path::new(&place.root)));
                // A failed title check must also exclude the time and the navigation target.
                if !scoped && !here {
                    return None;
                }
                let past = past.filter(|_| scoped);
                let given = if scoped {
                    let (key, archived) = self.thread_marks(&binding.who.agent, conversation, past.map(|row| row.at));
                    // A hidden pane can still own the current draft.
                    if !here && (archived || past.is_some_and(|row| row.archived)) {
                        return None;
                    }
                    self.session_given(&key)
                } else {
                    None
                };
                let age = past.and_then(|row| crate::chat_states::cold::age_of(crate::sessions::wall_now(), row.at));
                let title = live.filter(|log| here && log.session.as_deref() == Some(conversation))
                    .and_then(|log| log.title.as_deref()).map(str::trim).filter(|title| !title.is_empty())
                    .or_else(|| past.map(|row| row.title.trim()).filter(|title| !title.is_empty()));
                Some(Chat {
                    binding: binding.id.as_str().to_string(),
                    title: given.unwrap_or_else(|| title.unwrap_or_else(|| tr!("Thread")).to_string()),
                    project: project.clone(),
                    agent: crate::assistants::lines::agent_name(&binding.who.agent),
                    at: age.map(|age| now.saturating_sub(age.as_secs())),
                    here,
                    retired: !binding.is_active(),
                })
            })
            .collect();
        // The Thread that the page stands in is a row as soon as it is open. Where its agent has not said which conversation it is (it is starting, or it stopped before it could) no tie names it, and
        // a page that said there was no Thread over a Thread that is open would be wrong. Its row has no binding: a press goes on into this very Thread (`space_open_conversation`).
        if pane.is_some() && !chats.iter().any(|chat| chat.here) {
            let title = tr!("Thread").to_string();
            chats.push(Chat { binding: String::new(), title, project, agent: crate::assistants::lines::agent_name(&tie.agent), at: Some(now), here: true, retired: false });
        }
        chats
    }

    /// The page is what the Thread of `pane` shows: a press on the row of its assistant. A Thread that is not up yet (the agent is still starting) is remembered, and shows its page in its first frame.
    pub(super) fn space_show(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.daily_review(pane, cx);
        match self.panes.get(&pane).and_then(|held| held.chat.clone()) {
            Some(chat) => chat.update(cx, |chat, cx| chat.show_home(cx)),
            None => {
                self.assistants.asked.borrow_mut().insert(pane);
            }
        }
    }

    /// A draft can arrive before the first frame restores the page. Cancel the queued
    /// request for Overview as well as leaving a page already on screen.
    pub(super) fn space_conversation(&mut self, pane: PaneId, assistant: &AssistantId, cx: &mut Context<Self>) {
        self.assistants.asked.borrow_mut().remove(&pane);
        let tab = self.assistants.views.borrow().get(assistant).unwrap_or_default().tab;
        self.assistants.views.borrow_mut().set(assistant, View { tab, away: true });
        self.space_leave(pane, cx);
    }

    /// The conversation is what the Thread of `pane` shows.
    pub(super) fn space_leave(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) {
            chat.update(cx, |chat, cx| chat.leave_space(cx));
        }
    }

    /// The press on the row of an assistant whose conversation is in front, where the person had gone on into the conversation: the page comes back, and the press is spent. Where the page is up already it
    /// is not spent, and goes back to the place before it, as it always did.
    pub(super) fn space_brought_back(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return false };
        let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) else { return false };
        let Some(tie) = self.space_tie(pane, cx) else { return false };
        if chat.read(cx).space_owner() != Some(tie.assistant.as_str()) || !chat.read(cx).space_view().away {
            return false;
        }
        chat.update(cx, |chat, cx| chat.show_space(cx));
        self.daily_review(pane, cx);
        true
    }

    /// The pane is in front, with the keyboard.
    fn space_go_to(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_pane(pane, window, cx);
        self.focus_pane(pane, window, cx);
    }

    fn space_says(&mut self, words: String, cx: &mut Context<Self>) {
        self.say_here(words, true, cx);
    }

    /// What the page of the Thread in `pane` asked: to keep how it was left, to open the menu of its assistant, or to go where a line leads.
    pub(super) fn assistant_space_acted(&mut self, pane: PaneId, act: SpaceAct, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx) else {
            // A moved Project may have invalidated the binding since the page was painted.
            if matches!(&act, SpaceAct::Computer) {
                return self.assistant_computer(pane, window, cx);
            }
            if matches!(&act, SpaceAct::Files) {
                return self.assistant_files(pane, window, cx);
            }
            if !matches!(act, SpaceAct::Viewed(_)) {
                let snapshot = self.assistants.store.read();
                self.assistants.forget();
                let removed = self.panes.get(&pane).and_then(|held| {
                    let terminal = held.terminal.read(cx);
                    let (owner, _) = terminal.draft_scope()?.split_once(':')?;
                    AssistantId::parse(owner)
                }).is_some_and(|id| snapshot.get(&id).is_none() && matches!(
                    crate::assistants::opening::missing_owner(&snapshot, &id), crate::assistants::Fault::Unknown(_)
                ));
                let words = if removed { tr!("That assistant is not there any more") } else { tr!("Assistant unavailable. Try again.") };
                self.space_says(words.to_string(), cx);
            }
            return;
        };
        match act {
            SpaceAct::Skills { owner, request, sync, toggle } => {
                if tie.assistant.as_str() != owner { return; }
                let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) else { return };
                let store = self.assistants.store.clone();
                let id = tie.assistant;
                cx.spawn(async move |this, cx| {
                    let (rows, report) = cx.background_executor().spawn(async move {
                        update_skills(&store, &id, sync, toggle)
                    }).await;
                    let _ = this.update(cx, |_, cx| {
                        chat.update(cx, |view, cx| view.finish_skills(request, rows, report, cx));
                    });
                }).detach();
            }
            SpaceAct::Rules { owner, request, revoke } => {
                if tie.assistant.as_str() != owner { return; }
                let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) else { return };
                let stores = self.delegate.stores.clone();
                let (id, project) = (tie.assistant, tie.project);
                cx.spawn(async move |this, cx| {
                    let (rules, now, failed) = cx.background_executor().spawn(async move {
                        super::delegate::rule_door(&stores, |door| {
                            let failed = revoke.as_deref().is_some_and(|row| super::assistant_rules::revoke(door, &id, &project, row).is_err());
                            (super::assistant_rules::standing_rules(door, &id, &project), door.grants.now(), failed)
                        })
                    }).await;
                    let _ = this.update(cx, |this, cx| {
                        this.delegate.forget();
                        chat.update(cx, |view, cx| view.finish_rules(request, rules, now, failed, cx));
                        cx.notify();
                    });
                }).detach();
            }
            SpaceAct::StopTasks(rows) => self.stop_assistant_tasks(tie.assistant, tie.project, rows, window, cx),
            SpaceAct::DraftResult(row) => self.transfer_result(pane, row, window, cx),
            SpaceAct::Viewed(view) => {
                // A queued event can outlive the tie that painted this tab.
                if self.panes.get(&pane).and_then(|held| held.chat.as_ref())
                    .is_some_and(|chat| {
                        let current = chat.read(cx);
                        current.space_owner() == Some(tie.assistant.as_str()) && current.space_view() == view
                    })
                {
                    self.assistants.views.borrow_mut().set(&tie.assistant, view);
                }
            }
            SpaceAct::NewConversation if tie.binding.is_none() => {
                // A starting Thread has no parent binding for a second launch.
                self.space_conversation(pane, &tie.assistant, cx);
                self.focus_pane(pane, window, cx);
                self.space_says(tr!("That Thread has not begun").to_string(), cx);
            }
            SpaceAct::NewConversation => self.begin_conversation(pane, &tie.assistant, window, cx),
            SpaceAct::Edit => self.open_assistant_sheet(Some(tie.assistant), window, cx),
            SpaceAct::Agent => self.open_assistant_preferences(tie.assistant, true, window, cx),
            SpaceAct::Project => self.open_assistant_preferences(tie.assistant, false, window, cx),
            SpaceAct::Automations => self.open_assistant_notes_in(tie.assistant.clone(), super::assistant_notes::View::Background, Some(&tie.project), window, cx),
            SpaceAct::Notifications => cx.emit(WorkspaceEvent::AssistantNotifications),
            SpaceAct::Persona => self.assistant_persona(pane, window, cx),
            SpaceAct::Access => self.assistant_access(pane, window, cx),
            SpaceAct::Files => self.assistant_files(pane, window, cx),
            SpaceAct::ShareRole => self.assistant_share(pane, window, cx),
            SpaceAct::Computer => self.assistant_computer(pane, window, cx),
            SpaceAct::Restart(target, session) => self.review_restart(pane, target, session, window, cx),
            SpaceAct::Toolbox => self.assistant_toolbox(pane, window, cx),
            SpaceAct::Manage(agent, kind) => self.assistant_manage(pane, agent, kind, window, cx),
            SpaceAct::ReviewMemory => self.assistant_review(pane, window, cx),
            SpaceAct::Avatar => self.assistant_identity_menu(pane, window, cx),
            SpaceAct::Menu(at) => {
                let revision = self.assistants_seen().snapshot.get(&tie.assistant).map_or(0, |one| one.revision);
                self.open_assistant_menu(tie.assistant.clone(), revision, at, window, cx);
            }
            SpaceAct::Open(Go::Decision { key, revision }) => {
                let live = self.assistants.store.read();
                if !self.tie_of_pane(pane, &live, cx).is_some_and(|now| now.assistant == tie.assistant
                    && now.project == tie.project && now.binding == tie.binding) {
                    self.assistants.forget();
                    return self.space_says(tr!("Assistant unavailable. Try again.").to_string(), cx);
                }
                self.open_history_decision(&tie.assistant, &tie.project, &key, revision, window, cx);
            }
            SpaceAct::Open(Go::Decisions) => self.open_assistant_notes_in(tie.assistant.clone(), super::assistant_notes::View::Decisions, Some(&tie.project), window, cx),
            SpaceAct::Open(Go::Background(id)) => self.open_background_run(tie.assistant, &tie.project, id, window, cx),
            SpaceAct::Open(Go::Task(key)) => self.open_task_row(pane, &tie, &key, window, cx),
            SpaceAct::Open(Go::TaskThread { key, stamp, source }) => self.result_thread(pane, &key, &stamp, Some(source), window, cx),
            SpaceAct::Open(Go::TaskFiles { key, stamp }) => {
                if let Some(task) = self.receipt_task(pane, &key, &stamp, cx) {
                    self.assistant_result_files(pane, task, stamp, window, cx);
                } else {
                    self.space_says(tr!("That task is not there any more").to_string(), cx);
                }
            }
            SpaceAct::Open(Go::TaskReport { key, stamp, details }) => {
                if details {
                    self.result_thread(pane, &key, &stamp, None, window, cx);
                } else if let Some(task) = self.receipt_task(pane, &key, &stamp, cx) {
                    self.follow_task(pane, &tie, task, window, cx);
                } else {
                    self.space_says(tr!("That task is not there any more").to_string(), cx);
                }
            }
            SpaceAct::Open(Go::Conversation(binding)) => self.space_open_conversation(pane, &tie, &binding, window, cx),
            SpaceAct::Open(Go::Message(target)) => self.space_open_message(pane, &target, window, cx),
            SpaceAct::Open(Go::Nowhere) => {}
        }
    }

    pub(super) fn visit_branch_task(&mut self, task: &crate::assistant_tasks::record::Operation, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(parent) = self.assistant_task_destination(task, true, cx)
            && let Some(tie) = self.space_tie(parent, cx)
            && tie.assistant == task.owner && tie.project == task.project {
            return self.follow_task(parent, &tie, task.clone(), window, cx);
        }
        if let Some(worker) = self.assistant_task_destination(task, false, cx)
            && self.delegate_may_read(&task.id) {
            return self.task_jump(worker, window, cx);
        }
        if let Some(binding) = &task.caller.binding
            && source_is_current(&self.assistants.store.read(), &task.owner, &task.project, &task.caller) {
            return self.open_bound_thread(&task.owner, &task.project, binding.as_str(), window, cx);
        }
        self.space_says(tr!("The Thread that wrote it is not open here").to_owned(), cx);
    }

    fn open_task_row(&mut self, pane: PaneId, tie: &super::assistants::Of, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let book = self.delegate.stores.tasks.read();
        let task = OperationId::parse(key).and_then(|id| book.get(&id));
        let snapshot = self.assistants.store.read();
        let mut gate = crate::assistant_find::access::history_gate(&snapshot, &book, &crate::assistant_find::access::Disk, &tie.assistant, &tie.project);
        if let Some(task) = task.filter(|task| gate(task)
            && !crate::assistant_tasks::replaced::superseded(book.all()).contains(&task.id)).cloned() {
            self.follow_task(pane, tie, task, window, cx);
        } else {
            self.space_says(tr!("That task is not there any more").to_string(), cx);
        }
    }

    /// A line of a task was pressed: the record is read again, and only a task that this assistant still owns in this Project is gone to. A question is asked in the Thread of the task. A yes, or what became of a
    /// start that cannot be proven, stands as a card over the field of the conversation that handed the task over. A result, or how the work stands, is the line that the conversation told it by, where
    /// that conversation is open here, and else the Thread of the task.
    pub(super) fn space_open_task(&mut self, pane: PaneId, tie: &super::assistants::Of, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let task = OperationId::parse(key).and_then(|id| self.delegate.stores.tasks.read().get(&id).cloned());
        let Some(task) = task else {
            return self.space_says(tr!("That task is not there any more").to_string(), cx);
        };
        if task.owner != tie.assistant || task.project != tie.project {
            return self.space_says(tr!("That task is not this assistant's in this Project").to_string(), cx);
        }
        self.follow_task(pane, tie, task, window, cx);
    }

    fn follow_task(&mut self, pane: PaneId, tie: &super::assistants::Of, task: crate::assistant_tasks::record::Operation, window: &mut Window, cx: &mut Context<Self>) {
        // The conversation that handed it over, where this Computer holds it open, and the Thread of the work, where there is one.
        let caller = self.assistant_task_destination(&task, true, cx);
        let helper = self.assistant_task_destination(&task, false, cx);
        if caller == Some(pane) {
            if self.task_review(pane, &task, window, cx) {
                return;
            }
            // Looking again can repair a missed footer after a failed result write.
            // Reuse the watcher and the saved round. No input is sent to the helper.
            if helper.is_some() && task.is_active() && self.delegate_may_read(&task.id) {
                let latest = self.delegate.stores.tasks.read();
                if latest.get(&task.id) == Some(&task) && self.delegate_relink(&latest, &task.caller.thread, pane, cx) {
                    self.delegate_watch(window, cx);
                }
            }
        }
        match Stand::of(&task) {
            Stand::NeedsYou(Need::Answer) => {
                if !caller.is_some_and(|parent| self.open_task_question(parent, &task, helper, window, cx)) {
                    self.space_says(tr!("The Thread that asked is not open here").to_string(), cx);
                }
            },
            Stand::NeedsYou(_) => match caller {
                Some(caller) => {
                    self.task_jump(caller, window, cx);
                    if caller != pane {
                        self.task_review(caller, &task, window, cx);
                    }
                }
                None if Stand::of(&task) == Stand::NeedsYou(Need::Yes) && task.caller.binding.is_some() => {
                    self.recover_proposal(pane, tie, &task, window, cx);
                }
                None => self.space_says(tr!("The Thread that wrote it is not open here").to_string(), cx),
            },
            _ => {
                // The separate report control still opens evidence and review.
                if matches!(task.phase, crate::assistant_tasks::phase::Phase::Ended | crate::assistant_tasks::phase::Phase::Interrupted)
                    && self.visit_task_source(&task, window, cx) {
                    return;
                }
                if task.report.is_some() && (task.caller.binding.is_some() || helper.is_none()) {
                    return self.delegate_saved_result(pane, task, cx);
                }
                match helper {
                    Some(helper) => self.task_jump(helper, window, cx),
                    None => self.space_says(tr!("There is nothing to open for this task").to_string(), cx),
                }
            }
        }
    }

    /// Only pane state, bindings and the existing Sessions rows are consulted during layout.
    pub(super) fn space_messages(&self, pane: PaneId, words: &[String], cx: &gpui_kit::App) -> Option<saved::Request> {
        use crate::assistants::binding::Identity;
        let snapshot = self.assistants.pages.borrow().snapshot.clone()?;
        let owner = self.tie_of_pane(pane, &snapshot, cx)?;
        let one = snapshot.get(&owner.assistant).filter(|one| one.is_active())?;
        let allowed = one.allowed.iter().find(|place| place.project == owner.project)?;
        let scope = saved::Scope {
            assistant: owner.assistant.clone(), project: owner.project.clone(), root: PathBuf::from(&allowed.root),
            who: Identity { agent: owner.agent.clone(), account: owner.account.clone(), host: owner.host.clone() },
            revision: snapshot.revision(), current: owner.binding.as_ref().map(|id| id.as_str().to_owned()),
        };
        let mut search = page::messages::Search::new(words);
        if search.done() || !scope.who.host.is_empty() || self.assistant_waits_for_tie(pane) {
            return None;
        }
        let mut threads = Vec::new();
        for binding in one.bindings.iter().rev() {
            let Some(session) = binding.conversation.as_deref() else { continue };
            let Ok(holder) = self.assistant_holder(session, &owner.agent, cx) else { continue };
            let mut thread = saved::Thread {
                binding: binding.id.as_str().to_owned(), session: session.to_owned(), pane: holder.unwrap_or(pane), file: None,
            };
            if !scope.permits(&snapshot, &thread) {
                continue;
            }
            // Reopening an ended conversation does not reactivate its binding. Search its
            // scoped record as before, and let navigation focus the already open pane.
            if let Some(id) = holder && binding.is_active() {
                let Some((key, log)) = self.space_log(id, &owner, &snapshot, cx) else { continue };
                if key != thread.binding {
                    continue;
                }
                if !log.items.is_filed() && !log.items.is_empty() {
                    search.scan(id, key, &log.items);
                    continue;
                }
            }
            if let Some(row) = self.assistant_session_row(&owner.agent, session) {
                if row.cwd != scope.root {
                    continue;
                }
                thread.file = row.file.clone();
            }
            threads.push(thread);
        }
        let key = std::sync::Arc::new(saved::Key { scope, threads, words: words.to_vec() });
        let job = saved::Job { key, store: self.assistants.store.clone(), stop: Default::default() };
        Some(saved::Request { hits: search.hits, job })
    }

    fn space_log<'a>(&self, id: PaneId, owner: &super::assistants::Of, snapshot: &'a crate::assistants::snapshot::Snapshot,
        cx: &'a gpui_kit::App) -> Option<(&'a str, &'a crate::chat::ChatLog)> {
        let held = self.panes.get(&id)?;
        held.chat.as_ref()?;
        let terminal = held.terminal.read(cx);
        let log = terminal.chat()?;
        let session = log.session.as_deref()?;
        if session.is_empty() || log.carried_by_fork || log.brief_rows != 0 || !log.voices.is_empty() {
            return None;
        }
        // A restored pane can report a session before its folder, or change
        // Projects while a search result is on screen. Apply the Thread's
        // ownership checks again before exposing any live text.
        let source = self.tie_of_pane(id, snapshot, cx)?;
        if source.assistant != owner.assistant || source.project != owner.project
            || source.agent != owner.agent || source.host != owner.host || source.account != owner.account {
            return None;
        }
        let (_, binding) = snapshot.sole_holder_of(session)?;
        if source.binding.as_ref() != Some(&binding.id) {
            return None;
        }
        Some((binding.id.as_str(), log))
    }

    fn space_open_message(&mut self, pane: PaneId, target: &crate::assistant_space::messages::Target, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(place) = target.saved.clone() {
            let Some(request) = self.space_messages(pane, &place.key.words, cx).filter(|request| request.job.key == place.key) else {
                return self.space_says(tr!("That Thread is not this assistant's in this Project").to_string(), cx);
            };
            let from = self.tabs.get(self.active).map(|tab| (tab.id, tab.focused));
            cx.spawn_in(window, async move |this, cx| {
                let key = place.key.clone();
                let exact = place.exact();
                let hit = cx.background_executor().spawn(async move { request.job.open(&place) }).await;
                let _ = this.update_in(cx, |this, window, cx| {
                    if from != this.tabs.get(this.active).map(|tab| (tab.id, tab.focused)) {
                        return;
                    }
                    if !this.panes.get(&pane).and_then(|held| held.chat.as_ref()).is_some_and(|chat| chat.read(cx).still_shows_history_hit(&key)) {
                        return;
                    }
                    let current = this.space_messages(pane, &key.words, cx).is_some_and(|request| request.job.key == key);
                    let Some(hit) = hit.filter(|_| current) else {
                        return this.space_says(tr!("That Thread is not there any more.").to_string(), cx);
                    };
                    if let Ok(holder) = this.assistant_holder(&hit.id, &key.scope.who.agent, cx) {
                        // A closed Thread belongs to the configured adapter, just as when reopened from the assistant itself.
                        // A live holder needs no launch, even if the entry is no longer available.
                        let line = if holder.is_none() {
                            let Some(entry) = this.assistant_entry(&key.scope.who.agent) else {
                                return this.space_says(tr!("That Thread is not there any more.").to_string(), cx);
                            };
                            if entry.own {
                                let Some(line) = entry.resume_line(&hit.id) else {
                                    return this.space_says(tr!("That Thread is not there any more.").to_string(), cx);
                                };
                                Some(line)
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        this.open_found_message(&hit, false, line, Some(exact), false, false, window, cx);
                        if let Some(holder) = holder {
                            this.space_leave(holder, cx);
                        }
                    }
                });
            }).detach();
            return;
        }
        let snapshot = self.assistants.store.read();
        let found = self.tie_of_pane(pane, &snapshot, cx).and_then(|owner| {
            let (binding, log) = self.space_log(target.pane, &owner, &snapshot, cx)?;
            if binding != target.binding {
                return None;
            }
            Some((self.panes.get(&target.pane)?.chat.clone()?, target.resolve(&log.items)?))
        });
        let Some((chat, at)) = found else {
            return self.space_says(tr!("That Thread is not this assistant's in this Project").to_string(), cx);
        };
        if target.pane != pane {
            self.space_go_to(target.pane, window, cx);
        }
        self.space_leave(target.pane, cx);
        chat.update(cx, |chat, cx| chat.show_history_message(at, cx));
    }

    /// A line of a conversation was pressed: the assistant's own records are read again, and only a conversation that is one of its bindings in this Project is opened, as that very conversation. The one this
    /// Thread is in is shown. Another that is open in a pane is gone to; one that is not is gone back to by its session, as the row of the assistant does it. How the person left the page is kept as "gone on
    /// into the conversation" first, so that the Thread that opens shows the conversation and not the page.
    fn space_open_conversation(&mut self, pane: PaneId, tie: &super::assistants::Of, binding_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The row of the Thread that this page stands in, before its agent has said which conversation it is, names no tie: it can only mean going on into this Thread.
        if binding_id.is_empty() && tie.binding.is_none() {
            return self.space_conversation(pane, &tie.assistant, cx);
        }
        self.open_bound_thread(&tie.assistant, &tie.project, binding_id, window, cx);
    }

    fn visit_saved_thread(&mut self, revision: u64, assistant: &AssistantId, binding: &crate::assistants::binding::Binding, cx: &mut Context<Self>) -> bool {
        let result = crate::assistants::reopen::visit(&self.assistants.store, revision, assistant, binding);
        self.assistants.forget();
        cx.notify();
        result.is_ok()
    }

    pub(super) fn open_bound_thread(&mut self, assistant: &AssistantId, project: &crate::assistants::id::ProjectId, binding_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_selected_thread(assistant, project, binding_id, false, window, cx);
    }

    pub(super) fn stopped_before_session(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        self.assistant_waits_for_tie(pane) && self.panes.get(&pane).is_some_and(|held| {
            let terminal = held.terminal.read(cx);
            terminal.session().is_none() && terminal.chat().is_some_and(|chat| chat.over)
        })
    }

    /// Keep a focused child unless a failed startup obscures a saved Thread.
    pub(super) fn show_current_home(&mut self, id: &AssistantId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else { return false };
        let snapshot = self.assistants.store.read();
        let Some(tie) = self.tie_of_pane(pane, &snapshot, cx).filter(|tie| &tie.assistant == id) else { return false };
        if self.stopped_before_session(pane, cx)
            && let Some(bound) = snapshot.binding_of(id, Part::Talks, &tie.project).filter(|bound| bound.conversation.is_some())
        {
            self.open_selected_thread(id, &tie.project, bound.id.as_str(), true, window, cx);
        } else {
            self.space_show(pane, cx);
            self.focus_pane(pane, window, cx);
        }
        true
    }

    fn present_selection(&mut self, pane: PaneId, assistant: &AssistantId, destination: Destination, window: &mut Window, cx: &mut Context<Self>) {
        match destination {
            Destination::Restore => {
                // A live pane has its own tab. A resumed pane takes the saved one on its first frame.
                self.assistants.asked.borrow_mut().remove(&pane);
                self.assistants.views.borrow_mut().return_to(assistant);
                // A restored pane may not have drawn its first frame yet. Make
                // its page source see the same owner we verified at the press.
                self.assistants.forget();
                if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone())
                    && chat.read(cx).space_owner().is_none_or(|owner| owner == assistant.as_str())
                {
                    chat.update(cx, |chat, cx| chat.show_space(cx));
                }
            }
            Destination::Overview => self.space_show(pane, cx),
            Destination::Conversation => self.space_conversation(pane, assistant, cx),
        }
        self.focus_pane(pane, window, cx);
    }

    pub(super) fn single_local_session(&self, session: &str, found: bool, cx: &gpui_kit::App) -> bool {
        let count = |workspace: &Workspace| {
            workspace.panes.values().filter(|pane| {
                Self::session_at_work(pane.terminal.read(cx)) == Some(session)
            }).count()
        };
        let home = self.agent.as_ref().and_then(|home| home.workspace.upgrade());
        let root = home.as_ref().map_or(&*self, |home| home.read(cx));
        let own = self.agent.as_ref().and_then(|home| home.own);
        let elsewhere = home.is_some() && count(root) > 0
            || root.agent_window_workspaces().into_iter().any(|moved| Some(moved.entity_id()) != own && count(moved.read(cx)) > 0);
        rejoin::unique(count(self), found, elsewhere)
    }

    pub(super) fn open_selected_thread(&mut self, assistant: &AssistantId, project: &crate::assistants::id::ProjectId,
        binding_id: &str, home_page: bool, window: &mut Window, cx: &mut Context<Self>)
    {
        self.select_assistant_page(assistant, project, binding_id, if home_page { Destination::Overview } else { Destination::Conversation }, window, cx);
    }

    pub(super) fn select_assistant_page(&mut self, assistant: &AssistantId, project: &crate::assistants::id::ProjectId,
        binding_id: &str, home_page: Destination, window: &mut Window, cx: &mut Context<Self>)
    {
        let snapshot = self.assistants.store.read();
        let found = snapshot.get(assistant).filter(|one| one.is_active()).and_then(|one| {
            let binding = one.bindings.iter().find(|binding| binding.id.as_str() == binding_id && matches!(binding.part, Part::Talks) && &binding.project == project)?;
            Some((one.clone(), binding.clone()))
        });
        let Some((one, binding)) = found else {
            return self.space_says(tr!("That Thread is not this assistant's in this Project").to_string(), cx);
        };
        let Some(conversation) = binding.conversation.clone() else {
            return self.space_says(tr!("That Thread has not begun").to_string(), cx);
        };
        if self.machine.is_some() || !crate::assistants::reopen::eligible(&snapshot, assistant, &binding)
            || !self.assistant_resume_row(&binding.who.agent, &conversation).is_ok_and(|row| row.is_none_or(|past| {
                !past.archived && one.check_use("", &past.cwd).is_ok_and(|clear| clear.project == *project)
            }))
        {
            return self.space_says(tr!("That Thread is not this assistant's in this Project").to_string(), cx);
        }
        let Ok(holder) = self.assistant_holder(&conversation, &binding.who.agent, cx) else {
            return self.space_says(tr_f!("{name} cannot go back to its Thread with this agent", name = one.name), cx);
        };
        if !self.single_local_session(&conversation, holder.is_some(), cx) {
            return self.space_says(tr!("That Thread is not this assistant's in this Project").to_string(), cx);
        }
        // A restored worker can outlive its caller. Home only needs a page
        // host, so prefer a live conversation of this owner in this Project
        // before asking the provider to resume the absent caller.
        if matches!(home_page, Destination::Restore) && holder.is_none() {
            for other in one.bindings.iter().rev().filter(|other| other.part == Part::Talks
                && other.is_active() && &other.project == project && other.id != binding.id)
            {
                let Some(session) = other.conversation.as_deref() else { continue };
                let Ok(Some(pane)) = self.assistant_holder(session, &other.who.agent, cx) else { continue };
                if self.tab_of_pane(pane).is_none() || !self.single_local_session(session, true, cx)
                    || !self.panes.get(&pane).is_some_and(|held| held.shows_chat() && held.chat.is_some())
                    || !self.tie_of_pane(pane, &snapshot, cx).is_some_and(|tie| &tie.assistant == assistant
                        && &tie.project == project && tie.binding.as_ref() == Some(&other.id))
                {
                    continue;
                }
                self.space_go_to(pane, window, cx);
                self.present_selection(pane, assistant, Destination::Restore, window, cx);
                return;
            }
        }
        if let Some(holder) = holder {
            if self.holder_of_session(holder, &conversation, cx).is_some()
                || self.assistant_waits_for_tie(holder)
                || !self.panes.get(&holder).and_then(|pane| pane.terminal.read(cx).chat()?.folder())
                    .is_some_and(|folder| one.check_use("", &folder).is_ok_and(|place| place.project == *project))
                || !self.visit_saved_thread(snapshot.revision(), assistant, &binding, cx)
            {
                return self.space_says(tr!("That Thread is not this assistant's in this Project").to_string(), cx);
            }
            self.space_go_to(holder, window, cx);
            self.present_selection(holder, assistant, home_page, window, cx);
            return;
        }
        let product = crate::vendors::by_key(&binding.who.agent).and_then(|vendor| crate::sessions::Product::try_from(vendor).ok());
        let folder = one.allowed.iter().find(|allowed| allowed.project == binding.project).map(|allowed| PathBuf::from(&allowed.root));
        let (Some(product), Some(cwd)) = (product, folder) else {
            return self.space_says(tr_f!("{name} cannot go back to its Thread with this agent", name = one.name), cx);
        };
        let past = crate::sessions::Past { product, id: conversation, title: one.name.clone(), cwd, at: SystemTime::now(), file: None, archived: false, named: true };
        let line = match self.assistant_entry(&binding.who.agent).filter(|entry| entry.own) {
            Some(entry) => match entry.resume_line(&past.id) {
                Some(line) => Some(line),
                None => return self.space_says(tr_f!("{name} cannot go back to its Thread with this agent", name = one.name), cx),
            },
            None => None,
        };
        let previous = self.panes.keys().copied().collect::<std::collections::HashSet<_>>();
        let Some(line) = super::assistant_toolbox::access::resume(assistant.as_str(), one.talks.model.as_deref(), &past, line) else {
            return self.space_says(tr!("The assistant tool restrictions did not take effect").to_string(), cx);
        };
        if let Some(opened) = self.resume_found_with(&past, line, true, false, window, cx) {
            if previous.contains(&opened) {
                return self.space_says(tr_f!("{name} could not be opened", name = one.name), cx);
            }
            if !self.panes.get(&opened).is_some_and(|pane| {
                let terminal = pane.terminal.read(cx);
                Self::session_at_work(terminal) == Some(past.id.as_str())
                    && terminal.chat().is_none_or(|chat| {
                        Self::assistant_agent_matches(terminal, &binding.who.agent)
                            && chat.folder().is_some_and(|folder| one.check_use("", &folder).is_ok_and(|clear| clear.project == *project))
                    })
            })
                || !self.visit_saved_thread(snapshot.revision(), assistant, &binding, cx)
            {
                self.close_pane_by_id(opened, window, cx);
                return self.space_says(tr!("That Thread is not this assistant's in this Project").to_string(), cx);
            }
            self.present_selection(opened, assistant, home_page, window, cx);
        } else {
            self.space_says(tr_f!("{name} could not be opened", name = one.name), cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id() -> AssistantId {
        AssistantId::parse(&format!("asst-{:032x}", 7)).expect("an id")
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn home_with_an_absent_caller_reuses_a_verified_project_thread(cx: &mut gpui_kit::TestAppContext) {
        use crate::assistants::{binding::Identity, record::Draft};
        use crate::testkit::assistants::{of_project, seat};
        use crate::workspace::assistants_tests::{boxes, changed, claude_thread, counts, found_agents, project_folder, scene, tie, with};

        let (opened, store) = scene(cx, "home-absent-caller", &[(71211, "worker"), (71212, "host")]);
        let (_guard, handle, ws, _clock) = opened;
        found_agents(cx, &ws, &["claude"]);
        let root = project_folder("home-absent-caller");
        let owner = store.create(Draft { talks: seat("claude"), ..of_project("River", &root.to_string_lossy()) }).unwrap();
        tie(&store, &owner, &root, "claude", "absent");
        let snapshot = store.read();
        let one = snapshot.get(&owner).unwrap();
        let clear = one.check_use("", &root).unwrap();
        let caller = &one.bindings[0].id;
        let who = Identity { host: String::new(), agent: "claude".into(), account: String::new() };
        crate::assistants::opening::save_session(&store, &owner, &clear, &who, "host", Some(caller)).unwrap();
        claude_thread(cx, &ws, 71212, &root, "host", crate::wire::AgentState::Done);
        with(cx, handle, &ws, |ws, window, cx| ws.chat_changed(71212, window, cx));
        changed(cx, &ws);
        boxes(cx, handle, &ws);
        let before = counts(cx, &ws);
        with(cx, handle, &ws, |ws, window, cx| {
            ws.space_conversation(71212, &owner, cx);
            ws.select_tab_at(0, window, cx);
            ws.select_assistant_page(&owner, &clear.project, caller.as_str(), Destination::Restore, window, cx);
            assert_eq!(ws.tabs[ws.active].focused, 71212);
        });
        assert!(boxes(cx, handle, &ws).contains_key("assistant-space"));
        assert_eq!(counts(cx, &ws), before);
    }

    #[test]
    fn paused_skills_survive_rename_and_resync_without_losing_edits() {
        let root = crate::testkit::scratch::fresh("assistant-space-skills").canonicalize().unwrap();
        let project = root.join("project");
        std::fs::create_dir(&project).unwrap();
        let store = AssistantStore::at(root.join("assistants.json"));
        let id = store.create(crate::testkit::assistants::personal("Reader")).unwrap();
        crate::assistants::sheet::allow(&store, &id, &project).unwrap();
        let home = Home::new(&store, &id, "Reader");
        home.save("review", "my instructions").unwrap();
        let installed = project.join(".claude/skills/review/SKILL.md");
        update_skills(&store, &id, true, None).1.unwrap();
        assert_eq!(std::fs::read_to_string(&installed).unwrap(), "my instructions");
        let revision = store.read().get(&id).unwrap().revision;
        store.rename(&id, "Writer", revision).unwrap();
        let (rows, report) = update_skills(&store, &id, true, Some(("review".into(), false)));
        report.unwrap();
        assert!(!rows.unwrap()[0].1);
        assert!(!installed.exists());
        assert!(update_skills(&store, &id, true, Some(("review".into(), false))).1.is_err());
        update_skills(&store, &id, true, Some(("review".into(), true))).1.unwrap();
        assert_eq!(std::fs::read_to_string(installed).unwrap(), "my instructions");
    }

    #[test]
    fn displayed_reports_drop_nested_private_values_and_keep_the_task_key() {
        let mut space = page::Space::default();
        space.reports.insert("task".into(), r#"{"headers":{"x":"private-test-value"},"count":3}"#.into());
        scrub_page(&mut space);
        assert!(!space.reports["task"].contains("private-test-value"));
        assert!(space.reports["task"].contains('3'));
    }

    #[test]
    fn a_view_that_is_kept_in_a_file_comes_back_in_the_next_run_and_a_damaged_row_is_nothing() {
        let moment = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_nanos());
        let folder = std::env::temp_dir().join(format!("cursio-pages-{}-{moment}", std::process::id()));
        let file = folder.join("pages.tsv");
        let mut first = Views::in_file(file.clone());
        assert_eq!(first.get(&id()), None, "nothing is kept before anything is said");
        first.set(&id(), View { tab: page::Tab::Memory, away: false });
        first.set(&id(), View { tab: page::Tab::Tasks, away: true });
        let second = Views::in_file(file.clone());
        assert_eq!(second.get(&id()), Some(View { tab: page::Tab::Tasks, away: true }), "the last way is the one that is kept");
        std::fs::write(&file, format!("not an id\tmemory\n{}\tno such tab\n\n", id())).expect("a file");
        let damaged = Views::in_file(file.clone());
        assert_eq!(damaged.get(&id()), Some(View::default()), "a tab that this build does not know is the first tab");
        assert_eq!(damaged.by.len(), 1, "a row that is no assistant's is nothing");
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_view_is_kept_in_memory_where_there_is_no_file_and_what_is_held_stays_few() {
        let mut views = Views::in_memory();
        views.set(&id(), View { tab: page::Tab::History, away: false });
        assert_eq!(views.get(&id()).map(|view| view.tab), Some(page::Tab::History));
        let mut pages = Pages::default();
        for at in 0..(MOST + 5) {
            pages.keep(format!("page-{at}"), Rc::new(page::Space::default()));
        }
        assert!(pages.by.len() <= MOST, "what is held does not grow with the assistants and the Projects that were looked at: {}", pages.by.len());
        assert!(pages.by.contains_key(&format!("page-{}", MOST + 4)), "the page that was read last is the one that is held");
        pages.clear();
        assert!(pages.by.is_empty(), "a change that this window made is read again");
    }
}

// Scrub the display copy once, before search, ellipsis or splitting into lines.
// The original evidence and transfer identities stay in the task store.
fn scrub_page(space: &mut page::Space) {
    use crate::assistant_grants::scrub;
    for task in space.tasks.iter_mut().chain(&mut space.older_tasks).chain(&mut space.today.items) {
        task.title = scrub::text(&task.title);
        task.executor = scrub::text(&task.executor);
    }
    for event in space.events.iter_mut().chain(&mut space.older_activity) {
        event.what = scrub::text(&event.what);
        event.how = scrub::text(&event.how);
    }
    // The transfer is compared exactly on press. Omit an unsafe row instead of changing its identity.
    space.transfers.retain(|_, row| scrub::text(&row.title) == row.title && scrub::text(&row.summary) == row.summary);
    for note in &mut space.notes {
        note.words = scrub::text(&note.words);
    }
    for text in space.reports.values_mut().chain(space.receipts.values_mut()) {
        *text = scrub::text(text);
    }
    if let Some(preview) = &mut space.review_preview {
        *preview = scrub::text(preview);
    }
    for chat in &mut space.chats {
        chat.title = scrub::text(&chat.title);
    }
    space.role = scrub::text(&space.role);
    space.today.line = scrub::text(&space.today.line);
}

impl Workspace {
    pub(super) fn sync_created_skills(&self, id: AssistantId, cx: &mut Context<Self>) {
        let store = self.assistants.store.clone();
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move { update_skills(&store, &id, true, None).1 }).await;
            if !matches!(result, Ok(Some(report)) if report.conflicts.is_empty()) {
                let _ = this.update(cx, |this, cx| this.space_says(tr!("Check skills in assistant settings").to_owned(), cx));
            }
        }).detach();
    }
}

type SkillRows = Vec<(String, bool)>;

// Keep paused directories outside both the agent's discovery path and Home::sync's
// source. Moving the whole validated directory preserves edits and never copies a preview.
struct SkillFolders {
    active: Home,
    root: PathBuf,
    paused: PathBuf,
}

impl SkillFolders {
    fn open(store: &AssistantStore, one: &Assistant) -> io::Result<Self> {
        // The original home can outlive even the bounded list of former names.
        let current = store.home_of(&one.id, &one.name);
        let owner = current.parent().ok_or(ErrorKind::InvalidData)?;
        let mut original = None;
        if owner.try_exists()? {
            if !std::fs::symlink_metadata(owner)?.is_dir() { return Err(ErrorKind::InvalidData.into()); }
            for item in std::fs::read_dir(owner)? {
                let item = item?;
                if !item.file_type()?.is_dir() || item.file_name() == ".paused-skills" { continue; }
                if item.path().join("skills").try_exists()? {
                    let name = item.file_name().into_string().map_err(|_| ErrorKind::InvalidData)?;
                    if store.home_of(&one.id, &name) != item.path() || original.replace(name).is_some() {
                        return Err(ErrorKind::InvalidData.into());
                    }
                }
            }
        }
        let name = original.as_ref().unwrap_or(&one.name);
        let root = store.home_of(&one.id, name).join("skills");
        Ok(Self { active: Home::new(store, &one.id, name), root, paused: owner.join(".paused-skills") })
    }

    fn rows(&self) -> io::Result<SkillRows> {
        if !self.root.try_exists()? { return Ok(Vec::new()); }
        let mut rows: SkillRows = self.active.list(0)?.into_iter().map(|p| (p.slug, true)).collect();
        if self.paused.try_exists()? {
            crate::atomic_file::private_folder(&self.paused)?;
            for item in std::fs::read_dir(&self.paused)? {
                let item = item?;
                let slug = item.file_name().into_string().map_err(|_| ErrorKind::InvalidData)?;
                if !item.file_type()?.is_dir() || slug.is_empty() || slug.len() > 64
                    || !slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    || rows.iter().any(|(p, _)| p.eq_ignore_ascii_case(&slug)) {
                    return Err(ErrorKind::InvalidData.into());
                }
                rows.push((slug, false));
            }
        }
        rows.sort();
        Ok(rows)
    }

    fn toggle(&self, slug: &str, enabled: bool) -> io::Result<()> {
        let turn = crate::install::hold(&self.root.join("SKILL.md"));
        if turn.gave_up() { return Err(ErrorKind::WouldBlock.into()); }
        if !self.rows()?.iter().any(|(p, on)| p == slug && *on != enabled) {
            return Err(ErrorKind::InvalidInput.into());
        }
        crate::atomic_file::private_folder(&self.paused)?;
        let (from, to) = if enabled { (&self.paused, &self.root) } else { (&self.root, &self.paused) };
        let (source, target) = (from.join(slug), to.join(slug));
        if target.try_exists()? || !std::fs::symlink_metadata(source.join("SKILL.md"))?.is_file()
            || std::fs::read_dir(&source)?.count() != 1 {
            return Err(ErrorKind::InvalidData.into());
        }
        crate::os_fs::rename_over(source, target)
    }

    fn sync(&self, one: &Assistant) -> io::Result<SkillSync> {
        use crate::vendors::customize::{Base, Shape, SHARED};
        let spec = crate::vendors::by_key(&one.talks.agent).ok_or(ErrorKind::Unsupported)?.spec();
        let place = spec.customize.skills.place().ok_or(ErrorKind::Unsupported)?;
        let spot = place.spots.iter().chain(SHARED.skills.iter().filter(|_| place.shared))
            .find(|spot| spot.base == Base::Project && spot.shape == Shape::SkillDirs).ok_or(ErrorKind::Unsupported)?;
        let mode = if spec.skills_subdir.is_some() { Mode::PreferLink } else { Mode::Copy };
        if one.allowed.is_empty() { return Err(ErrorKind::PermissionDenied.into()); }
        let mut all = SkillSync::default();
        for allowed in &one.allowed {
            let cleared = one.check_use("", std::path::Path::new(&allowed.root)).map_err(|_| ErrorKind::PermissionDenied)?;
            if cleared.project != allowed.project { return Err(ErrorKind::PermissionDenied.into()); }
            let mut agent_skills_dir = cleared.root;
            for part in std::path::Path::new(spot.path).components() {
                let std::path::Component::Normal(name) = part else { return Err(ErrorKind::InvalidInput.into()) };
                agent_skills_dir.push(name);
                match std::fs::symlink_metadata(&agent_skills_dir) {
                    Ok(meta) if !meta.is_dir() || meta.is_symlink() => return Err(ErrorKind::PermissionDenied.into()),
                    #[cfg(windows)]
                    Ok(meta) if std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0 => {
                        return Err(ErrorKind::PermissionDenied.into());
                    }
                    Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
                    _ => {}
                }
            }
            let report = self.active.sync(&agent_skills_dir, mode)?;
            all.linked.extend(report.linked);
            all.copied.extend(report.copied);
            all.removed.extend(report.removed);
            all.conflicts.extend(report.conflicts);
        }
        Ok(all)
    }
}

fn update_skills(store: &AssistantStore, id: &AssistantId, sync: bool, toggle: Option<(String, bool)>)
    -> (io::Result<SkillRows>, io::Result<Option<SkillSync>>)
{
    let snapshot = store.read();
    let Some(one) = snapshot.get(id).filter(|one| one.is_active() && one.host.is_empty()) else {
        return (Err(ErrorKind::PermissionDenied.into()), Err(ErrorKind::PermissionDenied.into()));
    };
    let folders = match SkillFolders::open(store, one) {
        Ok(folders) => folders,
        Err(error) => return (Err(error), Err(ErrorKind::InvalidData.into())),
    };
    let result = (|| {
        if sync && !folders.root.try_exists()? { return Err(ErrorKind::NotFound.into()); }
        if let Some((slug, enabled)) = toggle { folders.toggle(&slug, enabled)?; }
        sync.then(|| folders.sync(one)).transpose()
    })();
    (folders.rows(), result)
}
