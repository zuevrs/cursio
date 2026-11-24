//! The Running list of the Sessions panel with its families in it: an agent that began other panes (`cursio agent start`) has them
//! under its row, in a step (no sign of a git branch: a helper is none), and says how many it started and what of them wants the person; they fold away
//! when every one of them is done. What stands where is `family::lines` (the same rule as the rail's: one level, a pane begun by a pane
//! under the head stands under the head and says `via` its name); here is what the window gives it, what a row of a family shows, and
//! the menu of such a row (open the pane that began this one, end this one and the panes it started).

use super::session_rows::{agent_key, Filter};
use super::*;

/// How far in from the edge of the list a pane that another one began stands: its mark and its name move, and nothing comes before the mark.
pub(super) const INDENT: f32 = 10.0;

/// How a line of the Running list stands in its family.
pub(super) enum Role {
    /// It began none, and none that is listed began it.
    Alone,
    /// It began panes: all of them, whether they are listed or folded away.
    Head { kids: Vec<rail::Agent>, folded: bool },
    /// Begun by the pane `head` (or by one that stands under it: `via` is the name of that one).
    Kid { head: rail::Key, via: Option<String> },
}

/// What a row of the Running list says under its name, and how much taller the row is for it than for one line.
pub(super) struct Second {
    pub(super) element: Option<gpui_kit::AnyElement>,
    pub(super) taller: f32,
}

/// What one more line under a name costs a row.
const NOTE_ROOM: f32 = 14.0;
/// What the fold line under a head's name costs a row beyond the 13 points of its words: it is a control, so it is `HIT` high, and
/// the row of 32 points grows by what the line is taller than its words.
const FOLD_ROOM: f32 = crate::controls::HIT - 13.0;

/// A line of the Running list: an agent, and how it stands in its family.
pub(super) struct Line {
    pub(super) agent: rail::Agent,
    pub(super) role: Role,
}

/// What a click in the menu of a row of a family does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FamilyDo {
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
}

/// The words of that: none for the usual.
pub(super) fn wake_words(mode: crate::wire::WakeMode) -> Option<&'static str> {
    match mode {
        crate::wire::WakeMode::End => None,
        crate::wire::WakeMode::Stuck => Some(tr!("Manager: if stuck")),
        crate::wire::WakeMode::Off => Some(tr!("Manager: never")),
    }
}

/// The words under the name of a helper's row: how its Manager is told of it when that is not at every end (`wake_words`, nothing for the usual), then
/// what the row says of a pane that another began (`family::kid_line`). The wake words come first, so that a panel at its narrowest cuts the end of the
/// line and not the one fact that was changed; they are said under the name and not at the row's end, where the state stands and a row of the least
/// width has no room left.
pub(super) fn second_words(mode: crate::wire::WakeMode, kid: Option<String>) -> Option<String> {
    match (wake_words(mode), kid) {
        (Some(wake), Some(kid)) => Some(format!("{wake} \u{b7} {kid}")),
        (Some(wake), None) => Some(wake.to_string()),
        (None, kid) => kid,
    }
}

/// The three lines of a helper's menu that say when its Manager is told of it, and the key each is known by to a script.
pub(super) const WAKE_LINES: [(&str, &str, crate::wire::WakeMode); 3] = [
    (tr_const!("Tell the Manager: every end"), "wake-end", crate::wire::WakeMode::End),
    (tr_const!("Tell the Manager: only when stuck"), "wake-stuck", crate::wire::WakeMode::Stuck),
    (tr_const!("Tell the Manager: never"), "wake-off", crate::wire::WakeMode::Off),
];

/// What a row of a pane that another began says under its name: what it asks when it asks (the question itself: that it needs the person
/// is said at the end of the row), else what it does. What it is called already is not said twice.
fn detail_of(title: &str, agent: &rail::Agent) -> Option<String> {
    let telling = agent.say(|view| view.telling_line());
    let (telling, message, task) = (telling.as_deref(), agent.message.as_deref(), agent.task.as_deref());
    let candidates = if agent.look == rail::Look::Waiting { [message, telling, task] } else { [telling, message, task] };
    let said = tabs::first_non_empty(candidates.map(|said| said.filter(|said| said.trim() != title)), "");
    (!said.is_empty()).then_some(said)
}

/// Whether an agent at work passes a filter as a session that is over does (`arrange`): it is one of the agents chosen in the funnel (none
/// chosen is all of them), and every word typed is in the words of its row or in the name of the agent, in any case.
pub(super) fn running_passes(filter: &Filter, agent: &str, said: &[&str]) -> bool {
    if !filter.agents.is_empty() && !filter.agents.contains(&agent_key(agent)) {
        return false;
    }
    let hay = crate::fold::lower(&format!("{} {agent}", said.join(" ")));
    filter.text.split_whitespace().all(|word| hay.contains(&crate::fold::lower(word)))
}

/// Which lines of the Running list stay under a filter. `shape` has a line each: its key and, when another pane began it, its head's key;
/// `hits` says which of them are what the filter asks for themselves. A family is not torn: a head stays when it or a pane it began is
/// asked for, and a pane that another began stays when it or its head is.
pub(super) fn kept_lines<K: PartialEq>(shape: &[(K, Option<K>)], hits: &[bool]) -> Vec<bool> {
    let hit = |key: &K| shape.iter().zip(hits).any(|((other, _), &hit)| hit && other == key);
    shape
        .iter()
        .zip(hits)
        .map(|((key, head), &own)| {
            own || head.as_ref().is_some_and(hit) || shape.iter().zip(hits).any(|((_, began_by), &kid_hit)| kid_hit && began_by.as_ref() == Some(key))
        })
        .collect()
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
        let mut relations: Vec<(u32, Option<u32>)> = self.panes.keys().map(|id| (*id, self.session.parent_pane(*id))).collect();
        // The panes are kept in a map that has no order: two rows that stand alike keep the order the panes were started in, not the map's.
        relations.sort_unstable_by_key(|(id, _)| *id);
        let started: Vec<u32> = crate::wire::subtree_panes(chat, &relations).into_iter().skip(1).collect();
        // A start of this chat that the caps refused is said over the roster, also when it has started nothing yet.
        let refused = asked::refusal_of(chat).map(|message| family::refusal_note(&message));
        if started.is_empty() {
            return family::Bar::new(Vec::new(), refused);
        }
        let agents = self.agents(cx);
        let kids: Vec<family::Kin> = started
            .into_iter()
            .filter_map(|pane| {
                let shown = self.panes.get(&pane)?;
                Some(match agents.iter().find(|agent| agent.key.1 == pane) {
                    Some(agent) => {
                        let name = self.family_name(agent);
                        let said = detail_of(&name, agent);
                        let said = match agent.look {
                            rail::Look::Waiting => asked::subagent_question_of(pane).or(said),
                            _ => said,
                        };
                        // A pane's own words are read by the person, but a key in them is taken out here as it is in the lines of the feed.
                        let said = said.map(|said| crate::report::redact(&said));
                        let offers = (agent.look == rail::Look::Waiting).then(|| self.offers_of(pane, agent, cx)).flatten();
                        // What it runs on, as its own Thread says it (a pane that is a Terminal has no Thread and says nothing).
                        let how = super::super::rail_agents::how_of(shown.terminal.read(cx));
                        family::Kin { pane, name, look: agent.look, said, offers, how, mark: self.pane_tile(pane, &agents, cx), held: Some(agent.for_secs) }
                    }
                    None => family::Kin {
                        pane,
                        name: self.name_of(pane, &shown.terminal.read(cx).heading()),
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
        family::Bar::new(kids, refused).with_cost(self.family_cost(&[chat], &agents, cx)).with_starting(starting)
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
        if options.is_empty()
            && let Some(menu) = self.pane_screen_marked(pane, cx).as_deref().and_then(crate::menu::find)
        {
            options = crate::waiting::choices(&menu.options);
        }
        family::Offers::new(options, item.source == Source::Acp)
    }

    /// An offer of the ask of a pane that the chat started was pressed in the bar over its field. The press is the Board's, made for the tab
    /// the pane is in (`board_choose` is the one place that says what a press does: a Thread answers in its own words, a Terminal agent's
    /// dialog is typed by the shell after its hold, and an offer that cannot be pressed from here opens the tab). A pane that is in no tab is
    /// gone, and nothing is pressed.
    pub(in crate::workspace) fn family_choose(&mut self, pane: PaneId, press: &family::Press, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, pane)) else {
            return;
        };
        let pressed = crate::workspace::overview::OfferPressed { option: press.option, risk: press.risk, label: press.label.clone(), thread: press.thread };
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
                None if thread.is_some() => Some((self.name_of(pane, &terminal.heading()), said)),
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
        let relations: Vec<(u32, Option<u32>)> = self.panes.keys().map(|id| (*id, self.session.parent_pane(*id))).collect();
        count_under(heads, &relations, agents)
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
            Some(by_agent.unwrap_or_else(|| self.name_of(pane, &shown.terminal.read(cx).heading())))
        };
        let lines = crate::manager::lines(&told, std::time::Instant::now(), name_of, |pane| self.panes.contains_key(&pane));
        // A picture to keep says no time of the day (`widgets::deterministic_clock`): every line is `now`.
        #[cfg(feature = "offscreen")]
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

    /// The Running list as the field lets it through: `running_lines` less the agents that the words typed and the agents chosen in the
    /// funnel leave out (`running_passes`), as the list of the sessions that are over is, and a family is not torn (`kept_lines`). With
    /// nothing typed and no agent chosen it is `running_lines`. Every place that counts or walks the rows asks for this list, so that
    /// the numbers of the rows agree.
    pub(super) fn running_shown(&self, root: &Path, cx: &gpui_kit::App) -> Vec<Line> {
        // The sessions stand in the list of tabs (`Card::in_list`): the tabs above the group are the rows of the agents at work, so the body has none and no key counts one.
        if self.files.card.in_list.get() {
            return Vec::new();
        }
        let lines = self.running_lines(root, cx);
        let filter = self.session_filter(cx);
        if !filter.narrows() {
            return lines;
        }
        // The agent whose tab is in front keeps its row whatever is typed (b3723): it is the one that is open, as Cursor's list keeps the row of the agent just opened.
        let hits: Vec<bool> = lines.iter().map(|line| self.agent_in_front(&line.agent) || self.running_hit(&line.agent, &filter)).collect();
        let shape: Vec<(rail::Key, Option<rail::Key>)> = lines
            .iter()
            .map(|line| (line.agent.key.clone(), if let Role::Kid { head, .. } = &line.role { Some(head.clone()) } else { None }))
            .collect();
        let kept = kept_lines(&shape, &hits);
        lines.into_iter().zip(kept).filter_map(|(line, kept)| kept.then_some(line)).collect()
    }

    /// Whether the tab in front is the pane of `agent`, which is what a row marks as the open one (`running_row`).
    fn agent_in_front(&self, agent: &rail::Agent) -> bool {
        agent.key.0 == self.machine && self.tabs.get(self.active).is_some_and(|tab| tab.focused == agent.key.1)
    }

    /// Whether an agent at work is what the filter asks for, by what its row says: its title (the name of its tab or what it is doing),
    /// the place it works in, and which agent it is, and by how it stands where the funnel asks for some ways (`session_stands`).
    fn running_hit(&self, agent: &rail::Agent, filter: &Filter) -> bool {
        if !filter.states.is_empty() && !filter.states.contains(&self.posture_of(agent)) {
            return false;
        }
        let (_, title) = self.running_names(agent);
        running_passes(filter, &agent.name, &[title.as_str(), agent.place.as_deref().unwrap_or_default()])
    }

    /// What a row of a family says under its name, the whole width of the row (under the state at its end too): what the head started
    /// (which is also what folds and opens them), or, for a pane that another began, who began it when that is not the head and what it
    /// does or asks. A row that is alone has none, unless the list says the model under a Thread (`list_rows = "with_model"`): then it has that line.
    pub(super) fn running_second(&self, ix: usize, title: &str, line: &Line, cx: &mut Context<Self>) -> Second {
        let theme = self.theme;
        // A manager that has its feed under its row has the fold line there (`feed_section`), as the line that says how its panes stand:
        // under its name it has nothing, and the row is the one line it is for any other agent.
        let (said, room) = match &line.role {
            // A row that is alone has only the line of its model, for `list_rows = "with_model"` (a Thread: the tab list's own words for it).
            Role::Alone => match self.running_model_words(&line.agent, cx) {
                Some(words) => (Some(self.running_model_line(ix, words)), self.session_model_room()),
                None => (None, 0.0),
            },
            Role::Head { .. } if self.feed_holds_the_fold(&line.agent, cx) => (None, 0.0),
            Role::Head { kids, folded } => (Some(self.started_line(ix, &line.agent, kids, *folded, cx)), FOLD_ROOM),
            Role::Kid { via, .. } => {
                // How this helper's Manager is told of it, said only when it is not at every end (the calm rule); a pane of another computer is not known to this window's list of modes.
                let wake = if line.agent.key.0 == self.machine { self.session.wake_mode_of(line.agent.key.1) } else { crate::wire::WakeMode::End };
                let said = wake_words(wake).is_some();
                let words = second_words(wake, family::kid_line(via.as_deref(), detail_of(title, &line.agent).as_deref()));
                (
                    words.map(|words| {
                        let ink = if line.agent.look == rail::Look::Waiting { theme.warn } else { theme.text_faint };
                        let text = div().w_full().min_w_0().truncate().text_size(px(10.5)).line_height(px(13.0)).text_color(ink).child(SharedString::from(words));
                        if said { probe::named(text, move || format!("session-wake-chip-{ix}")).into_any_element() } else { text.into_any_element() }
                    }),
                    0.0,
                )
            }
        };
        // A start that the caps refused for this pane stands under it, also when it has nothing else to say there; with something it
        // is a line more, and the row is made that much taller.
        let Some(refused) = asked::refusal_of(line.agent.key.1) else { return Second { element: said, taller: room } };
        let note = self.refusal_line(ix, &family::refusal_note(&refused), cx);
        match said {
            None => Second { element: Some(note), taller: 0.0 },
            Some(said) => Second {
                element: Some(div().w_full().min_w_0().flex().flex_col().child(said).child(note).into_any_element()),
                taller: room + NOTE_ROOM,
            },
        }
    }

    /// The line under the name of a row at work that is alone, for `list_rows = "with_model"` (b885): the agent and the model of its Thread, in the quiet ink and
    /// the size of the line that an earlier session of this panel has (`session_row`).
    fn running_model_line(&self, ix: usize, words: String) -> gpui_kit::AnyElement {
        probe::named(
            div().w_full().min_w_0().truncate().text_size(px(11.0)).line_height(px(15.0)).text_color(self.theme.text_faint).child(SharedString::from(words)),
            move || format!("session-running-model-{ix}"),
        )
        .into_any_element()
    }

    /// How much taller than one line the row of `line` is for the line of its model: the room of it when the row has one, and none for a row of a family,
    /// whose second line is its own. A row keeps it while its name is typed, as a tab's row of the list does (`side_model_line`).
    pub(super) fn running_model_room(&self, line: &Line, cx: &gpui_kit::App) -> f32 {
        if matches!(line.role, Role::Alone) && self.running_model_words(&line.agent, cx).is_some() { self.session_model_room() } else { 0.0 }
    }

    /// The line that says a start was refused: in the colour of what went wrong, and a click goes to what changes it (Settings, Agents).
    fn refusal_line(&self, ix: usize, words: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            div()
                .id(("session-refused", ix))
                .w_full()
                .min_w_0()
                .truncate()
                .cursor_pointer()
                .text_size(px(10.5))
                .line_height(px(13.0))
                .text_color(theme.danger)
                .when(!self.files.card.has_menu() && self.pane_menu.is_none(), |el| {
                    // The note is short (`one level only`); the tooltip says what it means, and where a click goes.
                    let hint = match family::refusal_hint(words) {
                        Some(means) => tr_f!("{means} Open Settings, Agents.", means = means),
                        None => tr!("Open Settings, Agents.").to_string(),
                    };
                    el.tooltip(widgets::tip_with(words.to_string(), hint, theme))
                })
                .child(SharedString::from(words.to_string()))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(WorkspaceEvent::TeachAgents);
                })),
            move || format!("session-refused-{ix}"),
        )
        .into_any_element()
    }

    /// The cell of a row of a family: its words and the state at its end on the first line, and the second line under both.
    pub(super) fn family_cell(&self, words: gpui_kit::AnyElement, slot: gpui_kit::Div, second: gpui_kit::AnyElement) -> gpui_kit::AnyElement {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .justify_center()
            .child(div().w_full().h(px(18.0)).flex().items_center().gap(px(design::SM)).child(words).child(slot))
            .child(second)
            .into_any_element()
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

    /// Whether the fold line of a manager's row is in the head of its feed, under the row (`feed_section`), because the feed is shown there:
    /// the line that says how its panes stand is the one that folds them, and `3 started` is not said as well.
    pub(super) fn feed_holds_the_fold(&self, agent: &rail::Agent, cx: &gpui_kit::App) -> bool {
        agent.key.0 == self.machine && !self.manager_feed(agent.key.1, cx).is_empty()
    }

    /// The line under the name of an agent that began panes: a chevron, how many it started, and what of them wants the person. A click
    /// opens or folds them.
    fn started_line(&self, ix: usize, agent: &rail::Agent, kids: &[rail::Agent], folded: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let looks: Vec<rail::Look> = kids.iter().map(|kid| kid.look).collect();
        let words = self.started_words_of(agent, kids, cx);
        let ink = if looks.contains(&rail::Look::Waiting) {
            theme.warn
        } else if looks.contains(&rail::Look::Error) {
            theme.danger
        } else {
            theme.text_faint
        };
        self.fold_toggle(ix, agent, folded, words, None, ink, cx)
    }

    /// The control that folds the panes of `agent` away and opens them: a chevron and `words`, `HIT` high and as wide as the room it has (a
    /// line of its own, under the row of the head or in the head of its feed). What the person chose stays, whatever the panes do after.
    /// `started` is how many it started when `words` do not say it (the head of a feed says only how they stand): the tooltip says it first.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fold_toggle(&self, ix: usize, agent: &rail::Agent, folded: bool, words: String, started: Option<usize>, ink: Hsla, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let head = agent.key.clone();
        let menu_open = self.files.card.has_menu() || self.pane_menu.is_some();
        let (title, hint) = family::fold_tip(&words, started, folded);
        probe::named(
            div()
                .id(("session-family-toggle", ix))
                .flex_none()
                .max_w_full()
                .h(px(crate::controls::HIT))
                .flex()
                .items_center()
                .gap(px(3.0))
                .cursor_pointer()
                .text_size(px(10.5))
                .text_color(ink)
                .when(!menu_open, |el| el.tooltip(widgets::tip_with(title.clone(), hint.to_string(), theme)))
                .child(glyph(if folded { assets::CHEVRON_RIGHT } else { assets::CHEVRON_DOWN }, crate::controls::ICON_SMALL, ink))
                .child(div().min_w_0().truncate().child(SharedString::from(words)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    // A folded list opens, an open one folds: and what the person chose stays, whatever the panes do after.
                    this.files.card.family_open.insert(head.clone(), folded);
                    cx.notify();
                })),
            move || format!("session-family-toggle-{ix}"),
        )
        .into_any_element()
    }

    /// What a row of a family can be asked at its end, over its state, while it is pointed at: a pane that was begun by another opens
    /// (a click on the row does so too), and the menu of the row is under the three dots. The head keeps its pencil, which names its tab. A row that stands
    /// alone has the dots too (b3706): they open the menu that the right button opens on it, the menu of its pane.
    pub(super) fn family_actions(&self, ix: usize, line: &Line, rename: Option<gpui_kit::AnyElement>, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let (theme, pane, asks) = (self.theme, line.agent.key.1, line.agent.look == rail::Look::Waiting);
        let alone = matches!(line.role, Role::Alone);
        let menu_open = self.files.card.has_menu() || self.pane_menu.is_some();
        let mut actions: Vec<gpui_kit::AnyElement> = Vec::new();
        match &line.role {
            Role::Alone => actions.extend(rename),
            Role::Kid { .. } => actions.push(
                probe::named(
                    controls::icon_button(("session-kid-open", ix), assets::OPEN, theme)
                        .lifted()
                        .when(!menu_open, |btn| btn.tooltip(widgets::tip_for_icon(tr!("Open"), None, theme)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            if asks {
                                this.reveal_to_answer(pane, window, cx);
                            } else {
                                this.reveal(pane, window, cx);
                            }
                        })),
                    move || format!("session-kid-open-{ix}"),
                )
                .into_any_element(),
            ),
            Role::Head { .. } => actions.extend(rename),
        }
        actions.push(
            probe::named(
                controls::icon_button(("session-family-menu", ix), assets::MORE, theme)
                    .lifted()
                    .opens_list(menu_open)
                    .when(!menu_open, |btn| btn.tooltip(widgets::tip_for_icon(tr!("More"), None, theme)))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        if alone {
                            this.open_head_menu(pane, event.position(), window, cx);
                        } else {
                            this.open_family_menu(pane, event.position(), window, cx);
                        }
                    })),
                move || format!("session-family-menu-{ix}"),
            )
            .into_any_element(),
        );
        actions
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
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            // The line `Tell the Manager: only when stuck` and its `now` need more room than the others.
            menu = menu.min_w(px(if says_wake { 264.0 } else { 216.0 }));
            for (label, key, what) in lines {
                let this = this.clone();
                // What ends something sits apart from what only goes to a pane, and so does the word of how its Manager is told.
                if what == FamilyDo::End || what == FamilyDo::Wake(crate::wire::WakeMode::End) {
                    menu = menu.separator();
                }
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let note = (what == FamilyDo::Wake(wake_now)).then(|| SharedString::from("now"));
                        let look = controls::MenuLook { destructive: what == FamilyDo::End, note, ..controls::MenuLook::default() };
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
/// or has said nothing, is not at work and has finished nothing, so it is not counted.
fn count_under(heads: &[PaneId], relations: &[(u32, Option<u32>)], agents: &[rail::Agent]) -> crate::manager::Count {
    let mut counted: HashSet<PaneId> = HashSet::new();
    let mut count = crate::manager::Count::default();
    for head in heads {
        for pane in crate::wire::subtree_panes(*head, relations).into_iter().skip(1) {
            if !counted.insert(pane) {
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
        let one = count_under(&[1], &relations, &agents);
        assert_eq!((one.working, one.asking, one.failed, one.done), (1, 1, 1, 1), "2 works, 3 asks, 4 is done, 5 (under 3) failed, 8 said nothing");
        assert_eq!(one.words(), "1 working, 1 needs you, 1 failed, 1 done");
        // A head that began nothing, and a pane that is no agent, count for nothing.
        assert_eq!(count_under(&[6], &relations, &agents), crate::manager::Count::default());
        assert_eq!(count_under(&[7], &relations, &[]).words(), "nothing running");
        // A tab of two panes, 1 and 9, where 1 began 9 and 9 began 10: 9 counts because 1 began it, and 10, which is under both, once.
        let relations = [(1, None), (9, Some(1)), (10, Some(9))];
        let both = count_under(&[1, 9], &relations, &[agent(9, rail::Look::Working), agent(10, rail::Look::Waiting)]);
        assert_eq!((both.working, both.asking, both.panes()), (1, 1, 2));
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
}
