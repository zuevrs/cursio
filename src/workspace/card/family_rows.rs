//! The Running list of the Sessions panel with its families in it: an agent that began other panes (`cursio agent start`) has them
//! under its row, in a step (no sign of a git branch: a helper is none), and says how many it started and what of them wants the person; they fold away
//! when every one of them is done. What stands where is `family::lines` (the same rule as the rail's: one level, a pane begun by a pane
//! under the head stands under the head and says `via` its name); here is what the window gives it, what a row of a family shows, and
//! the menu of such a row (open the pane that began this one, end this one and the panes it started).

use super::*;

/// How a line of the Running list stands in its family.
pub(super) enum Role {
    /// It began none, and none that is listed began it.
    Alone,
    /// It began panes: all of them, whether they are listed or folded away.
    Head { kids: Vec<rail::Agent>, folded: bool },
    /// Begun by the pane `head` (or by one that stands under it: `via` is the name of that one).
    Kid { head: rail::Key, via: Option<String> },
}

/// A line of the Running list: an agent, and how it stands in its family.
pub(super) struct Line {
    pub(super) agent: rail::Agent,
    pub(super) role: Role,
}

/// What a click in the menu of a row of a family does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FamilyDo {
    Open,
    OpenParent,
    /// What the agent of the pane did is taken as looked at (`read_marks.rs`, b3705).
    MarkRead,
    /// The agent of the pane, looked at, is marked for a look again.
    MarkUnread,
    End,
    /// When this helper wakes the pane that started it (`Session::set_wake_mode`).
    Wake(crate::wire::WakeMode),
    /// The agent of the row is taken out into a window of its own (`workspace/agent_window.rs`).
    MoveToWindow,
    /// The helper's pane is brought beside its Manager, into the Manager's tab (`bring_beside`).
    Beside,
    /// The helper's pane is taken out of the Manager's tab into a tab of its own (`break_pane_out`).
    ToTab,
}

/// The picture of a line of the menu of a row of a family, from what it does. There is no `_` arm, so a line that is added does not build until it has one: no line of the menu is bare. The marks
/// are the pane's own (the bell, and the bell with its dot), the way to a window and to a tab are the ones that the pane's list of places has, and the end is the one square that stops anything.
pub(super) fn family_icon(what: FamilyDo) -> &'static str {
    use crate::wire::WakeMode;
    match what {
        FamilyDo::Open => assets::ARROW_RIGHT,
        FamilyDo::OpenParent => assets::ARROW_LEFT,
        FamilyDo::MarkRead => assets::BELL,
        FamilyDo::MarkUnread => assets::BELL_DOT,
        FamilyDo::End => crate::workspace::menus::picture::STOP,
        FamilyDo::Wake(WakeMode::End) => assets::CHECK,
        // The word of a helper that is stuck is the word of a person who is needed (`settings_ui::notify_grid`).
        FamilyDo::Wake(WakeMode::Stuck) => assets::HAND,
        FamilyDo::Wake(WakeMode::Off) => assets::BELL_OFF,
        FamilyDo::MoveToWindow => crate::workspace::menus::picture::TO_WINDOW,
        FamilyDo::Beside => assets::SPLIT_RIGHT,
        FamilyDo::ToTab => crate::workspace::menus::picture::NEW_TAB,
    }
}

/// The three lines of a helper's menu that say when its Manager is told of it, and the key each is known by to a script.
pub(super) const WAKE_LINES: [(&str, &str, crate::wire::WakeMode); 3] = [
    (tr_const!("Tell the Manager: every end"), "wake-end", crate::wire::WakeMode::End),
    (tr_const!("Tell the Manager: only when stuck"), "wake-stuck", crate::wire::WakeMode::Stuck),
    (tr_const!("Tell the Manager: never"), "wake-off", crate::wire::WakeMode::Off),
];

/// What a row of a pane that another began says under its name: what it asks when it asks (the question itself: that it needs the person
/// is said at the end of the row), else what it does. What it is called already is not said twice, and neither is that it failed: a pane that
/// failed says what went wrong, as the card of the Board does, since the word at the end of its row says that it failed.
fn detail_of(title: &str, agent: &rail::Agent) -> Option<String> {
    let telling = agent.say(|view| view.failure().or_else(|| view.telling_line()));
    let (telling, message, task) = (telling.as_deref(), agent.message.as_deref(), agent.task.as_deref());
    let candidates = if agent.look == rail::Look::Waiting { [message, telling, task] } else { [telling, message, task] };
    let said = tabs::first_non_empty(candidates.map(|said| said.filter(|said| said.trim() != title)), "");
    (!said.is_empty()).then_some(said)
}

impl Workspace {
    /// Whether the pane of `agent` is in the project at `root`: its project is that one, or the folder its program works in is under it. `copies` is what the disk says of the copies of the
    /// project, read when a pane needs it and kept for the pass, so that many panes in a folder cost one read of it.
    pub(super) fn agent_in_project(
        &self,
        agent: &rail::Agent,
        root: &Path,
        copies: &std::cell::LazyCell<projects::CopyNames, impl FnOnce() -> projects::CopyNames>,
        cx: &gpui_kit::App,
    ) -> bool {
        self.panes.get(&agent.key.1).is_some_and(|pane| {
            pane.project.as_ref().is_some_and(|found| projects::same_folder(&found.root, root))
                || pane.terminal.read(cx).cwd.as_deref().is_some_and(|cwd| copies.holds(cwd))
        })
    }

    /// What a pane is called in a row that names it: the name its tab was given (by the person, or by `agent start --name`), else
    /// what the agent is.
    fn family_name(&self, agent: &rail::Agent) -> String {
        self.name_of(agent.key.1, agent.title())
    }

    /// What a pane is called when it has a tab with a name: that name; else `instead`.
    fn name_of(&self, pane: PaneId, instead: &str) -> String {
        if let Some(name) = self.own_name(pane) {
            return name.to_string();
        }
        let named = self.tabs.iter().find(|tab| self.float.holds(tab, pane)).and_then(|tab| tabs::non_empty(tab.name.as_deref()));
        named.unwrap_or(instead).to_string()
    }

    /// The panes that the chat in pane `chat` started, a pane that one of them began as well (the roster over its field lists them all, as
    /// the rail does under the head): what each is called, how it stands, and what it asks or does. A pane that asks says its question as
    /// the parent was told of it (`asked`), else as it says it of itself. A pane stays listed while it is there, also when it is no agent
    /// (any more): a shell that was typed in has let go of what it said, and it is a pane that was started all the same.
    pub(in crate::workspace) fn chat_family(&self, chat: PaneId, cx: &gpui_kit::App) -> family::Bar {
        let started = self.started_by(chat);
        // A start of this chat that the caps refused is said over the roster, also when it has started nothing yet.
        let refused = asked::refusal_of(chat).map(|message| family::refusal_note(&message));
        // The run that the agent of this chat keeps (`cursio workflow`) is part of the same card, with the panes it started or with none.
        let runs = self.session.workflow_runs_of(chat);
        // The starts of this chat that are no pane yet (`--anywhere`): the ones that wait for a Computer that fits, and the ones whose start is being made or is held for the person.
        let waiting = self.chat_waiting(chat);
        if started.is_empty() {
            return family::Bar::new(Vec::new(), refused).with_runs(runs).with_waiting(waiting);
        }
        let agents = self.agents(cx);
        let kids: Vec<family::Kin> = started
            .into_iter()
            .filter_map(|pane| {
                if !self.family_route(chat, pane, false, cx) { return None }
                let shown = self.panes.get(&pane)?;
                Some(match agents.iter().find(|agent| agent.key.1 == pane) {
                    Some(agent) => {
                        let name = self.family_name(agent);
                        // What the queue of asks says of the pane has the last word on whether it needs the person, here as on the rail, the Board and the tabs: a helper that was
                        // answered from another place is at work, not still asking.
                        let look = rail::look_by_queue(agent.look, self.queue_view.get(&pane));
                        let said = detail_of(&name, agent);
                        let said = match look {
                            rail::Look::Waiting => asked::subagent_question_of(pane).or(said),
                            _ => said,
                        };
                        // A pane's own words are read by the person, but a key in them is taken out here as it is in the lines of the feed.
                        let said = said.map(|said| crate::report::redact(&said));
                        let offers = (look == rail::Look::Waiting).then(|| self.offers_of(pane, agent, cx)).flatten();
                        // What it runs on, as its own Thread says it (a pane that is a Terminal has no Thread and says nothing).
                        let how = super::super::rail_agents::how_of(shown.terminal.read(cx));
                        family::Kin { pane, name, look, said, offers, how, mark: self.pane_tile(pane, &agents, cx), held: Some(agent.for_secs) }
                    }
                    None => family::Kin {
                        pane,
                        name: self.name_of(pane, &self.heading_of(shown.terminal.read(cx))),
                        look: rail::Look::Idle,
                        said: None,
                        offers: None,
                        how: None,
                        mark: self.pane_tile(pane, &agents, cx),
                        held: None,
                    },
                })
            })
            .collect();
        let starting = self.starting_helpers(&kids, cx);
        let quiet = self.quiet_helpers(&kids, cx);
        let doors: Vec<(u32, family::Door)> = kids.iter().filter_map(|kin| Some((kin.pane, self.helper_door(kin.pane)?))).collect();
        family::Bar::new(kids, refused).with_cost(self.family_cost(&[chat], &agents, cx)).with_starting(starting).with_quiet(quiet).with_doors(doors).with_runs(runs).with_waiting(waiting)
    }

    /// The helpers among `kids` that are at work and have gone quiet, with how many seconds, as the row says it: the ones whose own Thread says its agent has said nothing for longer
    /// than it may (`ChatLog::silent`, told by the engine once nothing excuses the wait: no tool running, no question open, no helper at work), and, for one that has no such word, the
    /// whole minutes that the server counts of a helper that has printed nothing for a quarter of an hour (`Session::quiet_minutes`), which is what the Board's card says of an agent's own screen.
    fn quiet_helpers(&self, kids: &[family::Kin], cx: &gpui_kit::App) -> Vec<(u32, u64)> {
        kids.iter()
            .filter(|kin| kin.look == rail::Look::Working)
            .filter_map(|kin| {
                let told = self.panes.get(&kin.pane).and_then(|view| view.terminal.read(cx).chat()).and_then(|log| log.silent);
                let secs = match told {
                    Some(silent) => silent_seconds(silent),
                    None => self.session.quiet_minutes(kin.pane).filter(|minutes| *minutes > 0)? * 60,
                };
                Some((kin.pane, secs))
            })
            .collect()
    }

    /// The panes of this window that the pane `chat` began, and the panes those began in turn, in the order they were started in (the panes are kept in a map that has no order, so
    /// two that stand alike are told apart by the number they were given, which counts up).
    pub(in crate::workspace) fn started_by(&self, chat: PaneId) -> Vec<u32> {
        let mut relations: Vec<(u32, Option<u32>)> = self.panes.keys().map(|id| (*id, self.session.parent_pane(*id))).collect();
        relations.sort_unstable_by_key(|(id, _)| *id);
        crate::wire::subtree_panes(chat, &relations).into_iter().skip(1).collect()
    }

    /// The helpers among `kids` whose Thread is on its way up (`ChatLog::is_starting`) and has been for `family::STARTING_AFTER`, as the row says it, each with the first install
    /// of the agent's adapter named where that is what the start waits for (`adapters::preparing_line`, the words of the Thread's own line). A run that takes pictures that must
    /// be the same every time has no clock to count the two seconds on, so there the start is said at once, as the Thread's own line is.
    fn starting_helpers(&self, kids: &[family::Kin], cx: &gpui_kit::App) -> Vec<(u32, Option<String>)> {
        #[cfg(feature = "offscreen")]
        let steady = crate::widgets::deterministic_clock();
        #[cfg(not(feature = "offscreen"))]
        let steady = false;
        kids.iter()
            .filter_map(|kin| {
                let terminal = self.panes.get(&kin.pane)?.terminal.read(cx);
                let log = terminal.chat().filter(|log| log.is_starting())?;
                let long_enough = steady || terminal.start_age() >= family::STARTING_AFTER;
                long_enough.then(|| (kin.pane, log.preparing.as_ref().map(|(_, secs)| crate::adapters::preparing_line(&log.who, *secs))))
            })
            .collect()
    }

    /// `Close done` in the head of the roster over the field of the Thread in pane `chat`: the helpers it started that are done now are closed as a person closes each, by
    /// the same door (`request_close_pane` for a pane in a tab, `close_pane_by_id` for one that is in none), so that what the server keeps of a helper that ended (a helper that
    /// was done when it was closed is done: `Lineage::end`) puts it in the Board's Closed block, with Bring back. `asked` is what the Thread had drawn when the button was pressed:
    /// a pane that is not done any more, or is not this Thread's, is left alone. Says how many were closed and where to find them.
    pub(in crate::workspace) fn close_done_helpers(&mut self, chat: PaneId, asked: &[u32], window: &mut Window, cx: &mut Context<Self>) {
        let done: Vec<PaneId> = self.chat_family(chat, cx).done_panes().into_iter().filter(|pane| asked.contains(pane)).collect();
        for pane in &done {
            if self.tabs.iter().any(|tab| self.float.holds(tab, *pane)) {
                self.request_close_pane(*pane, false, window, cx);
            } else {
                self.close_pane_by_id(*pane, window, cx);
            }
        }
        // A pane that a locked project or a pinned tab asked a second press for is still there, and is not told as closed.
        let closed = done.iter().filter(|pane| !self.panes.contains_key(pane)).count();
        if closed > 0 {
            self.say_here(family::closed_words(closed), false, cx);
        }
    }

    /// What the ask of the pane offers to press, as the card of its tab on the Board has it (`card_ask_of`: the same queue of asks, and for a
    /// Terminal agent the dialog that is on its screen, read as a list). None when the ask offers nothing to press (it needs words) and when
    /// nothing in the queue asks of the pane.
    fn offers_of(&self, pane: PaneId, agent: &rail::Agent, cx: &gpui_kit::App) -> Option<family::Offers> {
        use crate::waiting::Source;
        let item = self.waiting_items_of(agent, cx).into_iter().next()?;
        let mut options = item.options;
        if options.is_empty() && !(item.source == Source::Acp && self.is_a_task_thread(pane))
            && let Some(menu) = self.pane_screen_marked(pane, cx).as_deref().and_then(crate::menu::find)
        {
            options = crate::waiting::choices(&menu.options);
        }
        // A Thread's press is given to the ask that it was drawn for (`ChatView::answer_from_board`), so the ask's number goes with the offers.
        let ask = match item.route {
            crate::waiting::Route::Acp { ask, .. } if item.source == Source::Acp => Some(ask),
            _ => None,
        };
        // A set of questions is answered in its Thread, and the offers that the queue has of it are those of its first question: a button for one would look like the answer and
        // only open the Thread, so the row has the one door that says what it does instead.
        if item.source == Source::Acp
            && let Some(questions) = self.question_set_of(pane, cx)
        {
            return Some(family::Offers::of_set(questions, ask));
        }
        // Pasting into an ACP worker is not a reply to its request. For cards
        // without a safe inline choice, keep the existing door to the card.
        let offers = family::Offers::new(options, item.source == Source::Acp).map(|offers| offers.for_ask(ask));
        if self.is_a_task_thread(pane) && item.source == Source::Acp && offers.is_none() {
            return Some(family::Offers::of_set(1, ask));
        }
        offers
    }

    /// How many questions the Thread of `pane` asks now as ONE set, when its ask is such a set: several questions that its card pages through and sends together
    /// (`Shape::step` of more than one). One press of an offer cannot answer them (`ChatView::answer_from_board` says `NotHere` for it), so no card of the window draws the
    /// answers of the first question as buttons: they would look like the answer and only open the Thread.
    pub(in crate::workspace) fn question_set_of(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<usize> {
        let ask = self.panes.get(&pane)?.terminal.read(cx).chat()?.asked()?;
        if ask.what != crate::chat::AskKind::Question {
            return None;
        }
        ask.shape.step.map(|(_, of)| of).filter(|of| *of > 1)
    }

    /// An offer of the ask of a pane that the chat started was pressed in the bar over its field. The press is the Board's, made for the tab
    /// the pane is in (`board_choose` is the one place that says what a press does: a Thread answers in its own words, a Terminal agent's
    /// dialog is typed by the shell after its hold, and an offer that cannot be pressed from here opens the tab). A pane that is in no tab is
    /// gone, and nothing is pressed.
    pub(in crate::workspace) fn family_choose(&mut self, pane: PaneId, press: &family::Press, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, pane)) else {
            return;
        };
        let pressed = crate::workspace::overview::OfferPressed { option: press.option, risk: press.risk, label: press.label.clone(), thread: press.thread, ask: press.ask };
        self.board_choose(ix, Some(pane), &pressed, window, cx);
    }

    /// What the family under the panes `heads` cost so far, as the agents in it say (`family::cost_under`). Only a Thread tells: it keeps
    /// what its session cost in its own view of the conversation, read here from the pane itself (and not from the rail's slot, which has
    /// no currency and is empty for a pane whose program ended). An agent in a Terminal is a member that does not tell, a pane that is no agent
    /// is no member, and a pane that is open counts also when its program has ended: its dollars go when its pane is closed.
    pub(in crate::workspace) fn family_cost(&self, heads: &[PaneId], agents: &[rail::Agent], cx: &gpui_kit::App) -> family::Cost {
        let relations: Vec<(u32, Option<u32>)> = self.panes.keys().map(|id| (*id, self.session.parent_pane(*id))).collect();
        family::cost_under(heads, &relations, |pane| {
            let terminal = self.panes.get(&pane)?.terminal.read(cx);
            let thread = terminal.chat();
            let said = thread.and_then(|chat| chat.usage.as_ref()).and_then(|usage| usage.cost.clone());
            match agents.iter().find(|agent| agent.key.1 == pane) {
                Some(agent) => Some((self.family_name(agent), said)),
                None if thread.is_some() => Some((self.name_of(pane, &self.heading_of(terminal)), said)),
                None => None,
            }
        })
    }

    /// The sum of what the family cost, at the right end of the foot of a Manager's card on the Board: quiet words in the colour of the card's
    /// project and counts, that keep their place when the words before them are cut (`flex_none`), and say whom they are of when pointed at.
    /// Nothing where the family has no sum to say.
    pub(in crate::workspace) fn cost_chip(&self, cost: &family::Cost, ix: usize) -> Option<gpui_kit::AnyElement> {
        let words = cost.words()?;
        let chip = div().id(("board-family-cost", ix)).flex_none().child(SharedString::from(words));
        let chip = match cost.tip() {
            Some((title, hint)) => chip.tooltip(widgets::tip_with(title, hint, self.theme)),
            None => chip,
        };
        Some(probe::named(chip, move || format!("board-family-cost-{ix}")).into_any_element())
    }

    /// How the panes under the panes `heads` stand now, each counted once, as the window has the family: what works, what asks, what
    /// failed and what is done (`manager::Count`, which says it as `2 working, 1 needs you`). See `count_under`.
    pub(in crate::workspace) fn family_count(&self, heads: &[PaneId], agents: &[rail::Agent]) -> crate::manager::Count {
        self.family_count_but(heads, None, agents)
    }

    /// `family_count` without the pane `but`: for a card that already tells of that pane itself and would say it a second time in a count (the Board's
    /// card of a tab speaks for the pane that asks, so a helper that asks beside its Manager is not also one of the helpers that the card counts).
    pub(in crate::workspace) fn family_count_but(&self, heads: &[PaneId], but: Option<PaneId>, agents: &[rail::Agent]) -> crate::manager::Count {
        let relations: Vec<(u32, Option<u32>)> = self.panes.keys().map(|id| (*id, self.session.parent_pane(*id))).collect();
        count_under(heads, &relations, agents, but)
    }

    /// What the two views of a manager's feed say (the section of its row in the Sessions panel, the strip over the field of its chat): how
    /// the panes under it stand now, counted from the family as the window has it, and the lines that the server told of what they did,
    /// newest first, each named as the window calls the pane when it has it. Nothing for a pane that is no manager.
    pub(in crate::workspace) fn manager_feed(&self, manager: PaneId, cx: &gpui_kit::App) -> crate::manager::Feed {
        if !self.session.is_manager(manager) {
            return crate::manager::Feed::default();
        }
        let agents = self.agents(cx);
        let count = self.family_count(&[manager], &agents);
        let told = self.session.feed_of(manager);
        let name_of = |pane: PaneId| {
            let shown = self.panes.get(&pane)?;
            let by_agent = agents.iter().find(|agent| agent.key.1 == pane).map(|agent| self.family_name(agent));
            Some(by_agent.unwrap_or_else(|| self.name_of(pane, &self.heading_of(shown.terminal.read(cx)))))
        };
        let lines = crate::manager::lines(&told, std::time::Instant::now(), name_of, |pane| self.panes.contains_key(&pane));
        // A picture to keep says no time of the day (`widgets::deterministic_clock`): every line is `now`.
        let lines = if crate::widgets::deterministic_clock() { crate::manager::steady(lines) } else { lines };
        crate::manager::Feed { count, lines }
    }

    /// The feed of `manager` for its row in the Sessions panel: when the panes it started are unfolded below its row (`shown_kids`),
    /// lines that only repeat what those live rows already say (`said_by_live_row`) are left out; lines of panes that ended (`!there`),
    /// folded runs (`times > 1`), or earlier turns stay, and when the family is folded (`shown_kids` is empty) every line stays.
    pub(super) fn sessions_feed(&self, manager: PaneId, shown_kids: &[rail::Agent], cx: &gpui_kit::App) -> crate::manager::Feed {
        let mut feed = self.manager_feed(manager, cx);
        if !shown_kids.is_empty() {
            feed.lines.retain(|line| {
                let live_look = shown_kids.iter().find(|kid| kid.key.1 == line.pane).map(|kid| kid.look);
                !feed_rows::said_by_live_row(line, live_look)
            });
        }
        feed
    }

    /// The live child rows shown under `manager` in the Sessions panel when its family is open (`Role::Head { kids, folded: false }`):
    /// the panes that the field leaves out are no rows, and what they did stays in the feed.
    pub(super) fn shown_kids_of(&self, manager: PaneId, cx: &gpui_kit::App) -> Vec<rail::Agent> {
        let Some(root) = self.sessions_root() else {
            return Vec::new();
        };
        let key = (self.machine.clone(), manager);
        let lines = self.running_shown(&root, cx);
        let listed = |kid: &rail::Agent| lines.iter().any(|line| line.agent.key == kid.key);
        lines
            .iter()
            .find_map(|line| match &line.role {
                Role::Head { kids, folded: false } if line.agent.key == key => Some(kids.iter().filter(|kid| listed(kid)).cloned().collect()),
                _ => None,
            })
            .unwrap_or_default()
    }

    /// The agents that are at work in the project as lines of a list: what asks first and what failed next, as every list of agents
    /// has them, with the panes that an agent began under it (see `family::lines`). Of two alike, the order of the tabs.
    pub(super) fn running_lines(&self, root: &Path, cx: &gpui_kit::App) -> Vec<Line> {
        let agents = self.agents(cx);
        // The copies of the project are read from the disk once for the pass, and only if a pane is outside it.
        let copies = std::cell::LazyCell::new(|| projects::CopyNames::new(root));
        let panes: Vec<family::Pane> = agents
            .iter()
            .map(|agent| family::Pane {
                parent: rail::parent_of(&agent.key).and_then(|parent| agents.iter().position(|other| other.key == parent)),
                look: agent.look,
                here: self.agent_in_project(agent, root, &copies, cx),
                opened: self.files.card.family_open.get(&agent.key).copied(),
            })
            .collect();
        // While the pointer is on the Sessions list the ranks are the ones the agents had when it came (`hold_still`, b2855): the rows stand where they stood.
        family::lines_by(&panes, |at| self.files.card.hold.rank(&agents[at].key, panes[at].look.urgency()))
            .into_iter()
            .map(|line| {
                let role = match line.role {
                    family::Role::Alone => Role::Alone,
                    family::Role::Head { kids, folded } => Role::Head { kids: kids.into_iter().map(|at| agents[at].clone()).collect(), folded },
                    family::Role::Kid { head, via } => {
                        Role::Kid { head: agents[head].key.clone(), via: via.map(|at| self.family_name(&agents[at])) }
                    }
                };
                Line { agent: agents[line.at].clone(), role }
            })
            .collect()
    }

    /// The rows of the list that stand for the agents at work: none. The tabs above the past rows are those rows (`design61_sessions_one_column`, his A904: «активные вряд ли нужны»), so the body has
    /// none and no key counts one; `Join a session` is the door to the rest. What runs outside this window is still read (`running_now`), only so that a session that runs is no past row while it runs.
    pub(super) fn running_shown(&self, _root: &Path, _cx: &gpui_kit::App) -> Vec<Line> {
        Vec::new()
    }

    /// What the line under a head's name says of the panes it began: how many, and what of them wants the person. For a manager whose row
    /// has its feed under it, how many only: the head of the feed says how they stand, and two counts in different words are one too many.
    pub(super) fn started_words_of(&self, agent: &rail::Agent, kids: &[rail::Agent], cx: &gpui_kit::App) -> String {
        if self.feed_holds_the_fold(agent, cx) {
            return tr_f!("{} started", kids.len());
        }
        let looks: Vec<rail::Look> = kids.iter().map(|kid| kid.look).collect();
        family::started_words(&looks)
    }

    /// Whether the feed of a manager is shown under its line, so that the line that says how its panes stand is the head of that feed and `3 started` is not said as well.
    fn feed_holds_the_fold(&self, agent: &rail::Agent, cx: &gpui_kit::App) -> bool {
        agent.key.0 == self.machine && !self.manager_feed(agent.key.1, cx).is_empty()
    }

    /// Opens the menu of a row of a family where it was asked for. The keyboard goes to it, to be given back when it is closed. It is
    /// the menu of a session (`session_menu_layer` draws it, `close_session_menu` puts it away): there is one at a time.
    pub(super) fn open_family_menu(&mut self, pane: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let begun_by = self.session.parent_pane(pane);
        // The panes under it that the server ends with it: all that descend from it, not only the ones the list shows.
        let started = self.session.subtree_panes(pane).len().saturating_sub(1);
        let mut lines: Vec<(String, &'static str, FamilyDo)> = vec![(tr!("Open").to_string(), "open", FamilyDo::Open)];
        if begun_by.is_some() {
            lines.push((tr!("Open parent").to_string(), "parent", FamilyDo::OpenParent));
        }
        // The doors of the roster's rows (`Door`): a helper with a tab of its own is brought beside its Manager, one beside it is taken out into a tab.
        match self.helper_door(pane) {
            Some(door @ family::Door::Beside) => lines.push((door.tip().to_string(), "beside", FamilyDo::Beside)),
            Some(door @ family::Door::ToTab) => lines.push((door.tip().to_string(), "to-tab", FamilyDo::ToTab)),
            None => {}
        }
        // Whether it was looked at: the same two lines as the menu of the row's pane (`read_marks.rs`).
        match self.read_mark_of(pane, cx) {
            Some(super::read_marks::Mark::Read) => lines.push((tr!("Mark as read").to_string(), "mark-read", FamilyDo::MarkRead)),
            Some(super::read_marks::Mark::Unread) => lines.push((tr!("Mark as unread").to_string(), "mark-unread", FamilyDo::MarkUnread)),
            None => {}
        }
        // Into a window of its own: the line of every agent's row, where the agent runs in this window.
        if self.can_move_to_window(pane, cx) {
            lines.push((tr!("Move to window").to_string(), "move-to-window", FamilyDo::MoveToWindow));
        }
        // How its Manager is told of it: only for a helper, and only where the server can keep the word.
        let wake_now = self.session.wake_mode_of(pane);
        let says_wake = begun_by.is_some() && self.session.serves(crate::wire::READS_WAKE_MODE);
        if says_wake {
            lines.extend(WAKE_LINES.iter().map(|(label, key, mode)| (tr!(*label).to_string(), *key, FamilyDo::Wake(*mode))));
        }
        lines.push((family::end_words(started), "end", FamilyDo::End));
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            // The line `Tell the Manager: only when stuck` and its `now` need more room than the others.
            menu = menu.min_w(px(if says_wake { 264.0 } else { 216.0 }));
            for (label, key, what) in lines {
                let this = this.clone();
                // What ends something sits apart from what only goes to a pane, and so does the word of how its Manager is told.
                if what == FamilyDo::End || what == FamilyDo::Wake(crate::wire::WakeMode::End) {
                    menu = menu.separator();
                }
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let note = (what == FamilyDo::Wake(wake_now)).then(|| SharedString::from("now"));
                        let look = controls::MenuLook { icon: Some(family_icon(what)), destructive: what == FamilyDo::End, note, ..controls::MenuLook::default() };
                        probe::named(controls::menu_line(label.clone(), look, true, theme), move || format!("family-menu-{key}"))
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.family_do(what, pane, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        self.remember_menu_return_focus(window, cx);
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_session_menu(window, cx));
        let focus = popup.focus_handle(cx);
        // When the press is over: the panel takes the keyboard on a press that is on it, and the menu is to have it, for Esc and the arrows.
        Self::focus_popup_menu_first_item(&focus, window, cx);
        let card = &mut self.files.card;
        card.menu_focus = Some(focus);
        card.menu = Some(session_rows::SessionMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.files_menu = None;
        cx.notify();
    }

    /// Does what was picked in the menu of a row of a family, and closes the menu.
    fn family_do(&mut self, what: FamilyDo, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.menu = None;
        self.focus_current(window, cx);
        match what {
            FamilyDo::Open => {
                if self.agents(cx).iter().any(|agent| agent.key == (self.machine.clone(), pane) && agent.look == rail::Look::Waiting) {
                    self.reveal_to_answer(pane, window, cx);
                } else {
                    self.reveal(pane, window, cx);
                }
            }
            FamilyDo::OpenParent => {
                if let Some(parent) = self.session.parent_pane(pane) {
                    self.reveal(parent, window, cx);
                }
            }
            FamilyDo::MarkRead => self.mark_pane_read(pane, cx),
            FamilyDo::MarkUnread => self.mark_pane_unread(pane, cx),
            FamilyDo::Wake(mode) => {
                self.session.set_wake_mode(pane, mode);
            }
            FamilyDo::MoveToWindow => {
                self.move_pane_to_window(pane, window, cx);
            }
            FamilyDo::Beside => self.bring_beside(pane, window, cx),
            FamilyDo::ToTab => self.break_pane_out(pane, window, cx),
            // The server ends the pane and every pane that descends from it, the children first; each one is taken out of its tab here.
            FamilyDo::End => {
                for id in self.session.close_subtree(pane) {
                    self.close_pane_by_id(id, window, cx);
                }
            }
        }
        cx.notify();
    }
}

/// How the panes under `heads` stand (`manager::Count`): `relations` says who began whom, and an agent of `agents` says how its pane looks.
/// A pane that is under two of the heads is counted once, and a head is counted only when another head began it; a pane that is no agent,
/// or has said nothing, is not at work and has finished nothing, so it is not counted. The pane `but` is not counted whoever began it (the panes that it began
/// are counted as they are).
fn count_under(heads: &[PaneId], relations: &[(u32, Option<u32>)], agents: &[rail::Agent], but: Option<PaneId>) -> crate::manager::Count {
    let mut counted: HashSet<PaneId> = HashSet::new();
    let mut count = crate::manager::Count::default();
    for head in heads {
        for pane in crate::wire::subtree_panes(*head, relations).into_iter().skip(1) {
            if !counted.insert(pane) || Some(pane) == but {
                continue;
            }
            match agents.iter().find(|agent| agent.key.1 == pane).map(|agent| agent.look) {
                Some(rail::Look::Working) => count.working += 1,
                Some(rail::Look::Waiting) => count.asking += 1,
                Some(rail::Look::Error) => count.failed += 1,
                Some(rail::Look::Done) => count.done += 1,
                Some(rail::Look::Idle) | None => {}
            }
        }
    }
    count
}

/// How many seconds a Thread says its agent has been silent: what it was told, counted on to now; a run that takes pictures keeps the number it was told, as the Thread's own line does.
fn silent_seconds(silent: crate::chat::Silent) -> u64 {
    #[cfg(feature = "offscreen")]
    if crate::widgets::deterministic_clock() {
        return silent.told();
    }
    silent.for_how_long().as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(pane: u32, look: rail::Look) -> rail::Agent {
        rail::Agent {
            key: (None, pane),
            name: "Claude Code".to_string(),
            seat: None,
            place: None,
            look,
            message: None,
            task: None,
            activity: None,
            for_secs: 0,
            guessed: false,
            silence: None,
            subagents: Vec::new(),
            mark: Default::default(),
            outside: None,
            how: None,
            plan: None,
            gone: None,
        }
    }

    #[test]
    fn the_count_of_a_family_has_every_pane_under_the_heads_once_and_not_the_heads() {
        // 1 began 2, 3, 4 and 8; 3 began 5; 6 began nothing and 7 is under no one.
        let relations = [(1, None), (2, Some(1)), (3, Some(1)), (4, Some(1)), (5, Some(3)), (6, None), (7, None), (8, Some(1))];
        let agents = [
            agent(1, rail::Look::Working),
            agent(2, rail::Look::Working),
            agent(3, rail::Look::Waiting),
            agent(4, rail::Look::Done),
            agent(5, rail::Look::Error),
            agent(6, rail::Look::Working),
            agent(8, rail::Look::Idle),
        ];
        let one = count_under(&[1], &relations, &agents, None);
        assert_eq!((one.working, one.asking, one.failed, one.done), (1, 1, 1, 1), "2 works, 3 asks, 4 is done, 5 (under 3) failed, 8 said nothing");
        assert_eq!(one.words(), "1 working, 1 needs you, 1 failed, 1 done");
        // A head that began nothing, and a pane that is no agent, count for nothing.
        assert_eq!(count_under(&[6], &relations, &agents, None), crate::manager::Count::default());
        assert_eq!(count_under(&[7], &relations, &[], None).words(), "nothing running");
        // A tab of two panes, 1 and 9, where 1 began 9 and 9 began 10: 9 counts because 1 began it, and 10, which is under both, once.
        let relations = [(1, None), (9, Some(1)), (10, Some(9))];
        let both = count_under(&[1, 9], &relations, &[agent(9, rail::Look::Working), agent(10, rail::Look::Waiting)], None);
        assert_eq!((both.working, both.asking, both.panes()), (1, 1, 2));
    }

    #[test]
    fn the_pane_that_a_card_speaks_for_is_left_out_of_the_count_and_what_it_began_is_not() {
        // 1 is the Manager of the tab, 2 asks beside it and the card says so itself, 3 works and 4 (which 2 began) failed.
        let relations = [(1, None), (2, Some(1)), (3, Some(1)), (4, Some(2))];
        let agents = [agent(1, rail::Look::Working), agent(2, rail::Look::Waiting), agent(3, rail::Look::Working), agent(4, rail::Look::Error)];
        let all = count_under(&[1, 2], &relations, &agents, None);
        assert_eq!((all.working, all.asking, all.failed), (1, 1, 1), "without a pane left out: 2 asks, 3 works, 4 failed");
        let others = count_under(&[1, 2], &relations, &agents, Some(2));
        assert_eq!((others.working, others.asking, others.failed), (1, 0, 1), "the card tells of 2 itself: 3 works and 4, which 2 began, failed");
        // Left out and the only one there is: nothing is left to say, which is the count that says nothing.
        assert_eq!(count_under(&[1, 2], &[(1, None), (2, Some(1))], &agents[..2], Some(2)), crate::manager::Count::default());
        // A pane that is under no head is not made one by being left out.
        assert_eq!(count_under(&[1], &relations, &agents, Some(9)), count_under(&[1], &relations, &agents, None));
    }

    #[test]
    fn what_a_pane_does_is_said_under_its_name_and_not_twice() {
        let mut asking = agent(2, rail::Look::Waiting);
        asking.message = Some("Run the tests before I merge?".to_string());
        assert!(detail_of("reviewer", &asking).is_some_and(|said| said.contains("Run the tests before I merge?")));
        // When its name is what it said, there is nothing more to say of it.
        let mut same = agent(3, rail::Look::Working);
        same.message = Some("Writing the settings page".to_string());
        let detail = detail_of("Writing the settings page", &same);
        assert!(detail.as_deref() != Some("Writing the settings page"), "{detail:?}");
        assert_eq!(detail_of("builder", &agent(4, rail::Look::Idle)), None);
    }

    #[test]
    fn a_pane_that_failed_says_what_went_wrong_and_not_that_it_failed_again() {
        let mut failed = agent(5, rail::Look::Error);
        failed.message = Some("Build failed: missing semicolon in settings.rs".to_string());
        assert_eq!(detail_of("fixer", &failed).as_deref(), Some("Build failed: missing semicolon in settings.rs"));
        // It said nothing of the cause: the row has nothing to add to its word.
        assert_eq!(detail_of("fixer", &agent(6, rail::Look::Error)), None);
        // Only a failure is worded so: what a pane that is done says stays what it said.
        let mut done = agent(7, rail::Look::Done);
        done.message = Some("Settings page written".to_string());
        assert!(detail_of("builder", &done).is_some_and(|said| said.contains("Settings page written")));
    }
}
