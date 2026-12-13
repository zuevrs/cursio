//! The head of the first menu where more than one agent is ready (`design50b_model_menu_agent_tabs`, the owner's A833): a row of tabs (a star, then each ready agent
//! with its mark), a field under it, and under the field the models of the lit tab. `agent_tabs` is its plan as data; this file draws it and takes the keys.
//!
//! The head is a view of its own inside the first menu, as the block of the levels is: the menu holds it and walks to it with the arrows. The keyboard stays in its
//! field: Up and Down move a lit row in the list (a row never takes the focus), at the ends they hand the walk back to the menu (`TabsEvent::Walk`), Left and Right
//! walk the tabs while nothing is typed (then they are the caret's), Return takes the lit row and Escape is the menu's. The tab of an agent that has no list has no field
//! (`agent_tabs::shows_field`, the owner's A986f), and the keyboard is then the head's own: its div holds the field's focus handle, so the keys still reach the menu. The rows are the ones the library's list had
//! (`side_row`, `switch_element`), drawn here in a line of their own, because the library's menu frames itself and a frame inside the frame would be a second one.

use super::*;
use crate::chat_ui::agent_tabs::{self, Door, Entry, Facts, LEAST_ROWS, ROW_PITCH, TAB_BOX, TAB_GAP, TAB_MARK, Tab, Tabs, Told, Who};
use gpui_kit::ScrollHandle;
use gpui_kit::component::scroll::ScrollableElement as _;
use crate::design::{Form, Shaped};

/// The agent's mark in front of a row of the star tab.
const ROW_MARK: f32 = 14.0;
/// What the rest of the menu and the window's bar take of the height, so that the list is made shorter in a window that is not tall (`list_rows`).
const REST_OF_MENU: f32 = 420.0;
/// How tall the body of a tab that has no field is at the most, in points: the tallest body of the reference's model picker (320 for the list and 72 for the footer under it). What such a tab holds
/// (one sentence, or a reason and `Try again`, and the row that goes on with the agent) is far less; the cap is for a sentence that a narrow pane wraps into many lines.
const NO_FIELD_MOST: f32 = 392.0;
/// How many draws a list waits for its own layout before it gives up scrolling to the model in use (`AgentTabs::to_in_use`): a menu that has just opened lays its list out a few
/// draws after the first (three to five in a window that draws only when it is told to), and a list that is not laid out by then is not going to be.
const DRAWS_TO_IN_USE: u8 = 12;
/// How often a head that waits for a read looks whether it is over, and how long it waits at the most (a read of a cold program has a limit of its own, and a retry comes after a pause).
const WAIT_EVERY: std::time::Duration = std::time::Duration::from_millis(500);
const WAIT_AT_MOST: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// What the head tells the menu it sits in.
pub(in crate::chat_ui) enum TabsEvent {
    /// A choice was made in the Thread's own agent's list: the whole menu is done.
    Done,
    /// The arrows came past the end of the list in this direction (the field is the head's first place and the last row of the list its last): the menu walks on.
    Walk(isize),
    /// The pointer is over the head: the list that is open beside a row of the menu shuts.
    Hovered,
    /// A row of another agent's tab was pressed: the Thread goes on with that agent, with the model of the row where the agent can start with it.
    Switch { who: Who, model: Option<String>, alt: bool },
    /// A row of the `+` tab was pressed: an agent that waits for a sign-in, the Terminal or `Add an agent`, by the id that the window is told (`agent_list`).
    Door { id: String, alt: bool },
    /// The lit tab changed: whether it is the Thread's own agent's, and the agent where it is an agent's tab. The rows of the menu under the head are that agent's: the Thread's own (its access, its
    /// levels, its window) under its tab, and under another agent's tab what that agent said last, which is its levels only (`next_foot`).
    Lit { own: bool, who: Option<Who> },
}

pub(in crate::chat_ui) struct AgentTabs {
    /// The plan with a tab for every ready agent (`agent_tabs::tabs`): what `tabs` is made from again whenever the panel gets another width.
    full: Tabs,
    /// The tabs as they are drawn: what of `full` the row has room for at the width of the panel (`Tabs::fitted`), the agents left out being rows of the `+`.
    tabs: Tabs,
    /// The lit tab.
    at: usize,
    control: Arc<chat_options::ModelControl>,
    field: Entity<Field>,
    query: String,
    /// The line of the plan that the arrows or the pointer are on: always a line that is a row (`Entry::is_row`).
    lit: Option<usize>,
    scroll: ScrollHandle,
    /// How many draws are left to scroll the list to the model in use (the list opens, and a tab is lit, with the model in use in sight): the list has to have been laid out once
    /// to be scrolled, so the first draws of it may have to wait for that. Nothing is left once it is done, and where words are typed the list is from the top.
    to_in_use: u8,
    /// How wide the menu's panel is, for the room that a name has in a row.
    width: f32,
    /// How many rows tall the list is at most, where the menu was planned for fewer than the agent lists (`newroom::menu_fit`: the list gives rows to keep the menu over its chip).
    cap: Option<usize>,
    /// What each agent of the tabs had starred when the menu was first drawn, by the key of its card (taken at the first plan, not in `new`, where the Thread may be being updated and cannot be read). The lists of
    /// the agents' tabs stand their starred models first in THIS order, and not in the order of the stars now, so that a press on a star moves no row of the open list (`model_stars`: where the list is made, and not
    /// while it is open). The star tab and the fill of each star ask for what is starred now.
    opened_with: std::cell::OnceCell<std::collections::BTreeMap<&'static str, Vec<String>>>,
    /// The agents whose read this head waits for (`wait_for_read`): one wait for each, however often its tab is lit.
    waiting_for: std::collections::BTreeSet<&'static str>,
    live: LiveTheme,
    view: WeakEntity<ChatView>,
    _field: Subscription,
    _keys: Subscription,
}

impl EventEmitter<TabsEvent> for AgentTabs {}

impl AgentTabs {
    pub(in crate::chat_ui) fn new(
        tabs: Tabs,
        control: Arc<chat_options::ModelControl>,
        live: LiveTheme,
        view: WeakEntity<ChatView>,
        cap: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // The panel is 264 wide until the menu says otherwise (`set_width`): the row is fitted to that at first and again when the width is told.
        let width = 264.0;
        let own = tabs.items[tabs.own].clone();
        let (shown, at) = tabs.fitted(width - 2.0 * PAD, &own);
        let field = cx.new(|cx| Field::new(shown.placeholder(at), live.get(), 12.5, window, cx));
        let query = cx.subscribe_in(&field, window, |this: &mut Self, field, _: &FieldEvent, _, cx| {
            let text = field.read(cx).text().to_string();
            this.queried(text, cx);
        });
        // Left and Right walk the tabs while nothing is typed: the field's own binding is the caret's and would use them up first, so they are asked for before it,
        // as Tab is (`ModelMenu::new`). A modifier makes them other keys, which are not touched.
        let (mine, this) = (window.window_handle(), cx.weak_entity());
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            let step = match key.key.as_str() {
                "left" => -1,
                "right" => 1,
                _ => return,
            };
            if key.modifiers.modified() || window.window_handle() != mine {
                return;
            }
            if this.update(cx, |tabs, cx| tabs.walk_tabs(step, window, cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        // The ends of the list and its pages are the keys of the list under the field (`Field::list_keys`); Home and End stay the field's.
        let listed = cx.weak_entity();
        field.update(cx, |field, _| field.list_keys(move |key, _, cx| listed.update(cx, |tabs, cx| tabs.list_keyed(key, cx)).unwrap_or(false)));
        // The field is the place where a script's `type` says its words, once the keyboard is in it, as the list's own field is.
        let (focus, known) = (field.read(cx).focus.clone(), field.downgrade());
        let told = view.clone();
        window.defer(cx, move |window, cx| {
            focus.focus(window, cx);
            told.update(cx, |chat, _| chat.model_search = Some(known)).ok();
        });
        AgentTabs { full: tabs, tabs: shown, at, control, field, query: String::new(), lit: None, scroll: ScrollHandle::new(), to_in_use: DRAWS_TO_IN_USE, width, cap, opened_with: std::cell::OnceCell::new(), waiting_for: Default::default(), live, view, _field: query, _keys: keys }
    }

    /// Where the keyboard is while it is in the head: in the field.
    pub(in crate::chat_ui) fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.read(cx).focus.clone()
    }

    /// How wide the menu's panel is now. The row of tabs is fitted to it again when it is not the width it was: a window that gets narrower holds fewer tabs and a menu that gets wider more, and the
    /// tab that is lit stays a tab through it.
    pub(in crate::chat_ui) fn set_width(&mut self, panel: f32) {
        if panel == self.width {
            return;
        }
        self.width = panel;
        let lit = self.tabs.items.get(self.at).unwrap_or(&self.full.items[self.full.own]).clone();
        let (shown, at) = self.full.fitted(panel - 2.0 * PAD, &lit);
        // The lines of the `+` tab are other lines when agents went to it or came back from it: the one that was lit is not what is in its place.
        if shown.more != self.tabs.more && matches!(shown.items.get(at), Some(Tab::More)) {
            self.lit = None;
        }
        (self.tabs, self.at) = (shown, at);
    }

    /// Whether the lit tab is the Thread's own agent's.
    pub(in crate::chat_ui) fn lit_is_own(&self) -> bool {
        matches!(self.tabs.items.get(self.at), Some(Tab::Agent(who)) if who.own)
    }

    /// Whether the lit tab lists models of its agent: the menu says that the settings of an agent are not known yet only under a tab that has some, and a tab with no list says its own sentence alone.
    pub(in crate::chat_ui) fn lit_lists_models(&self, cx: &App) -> bool {
        self.plan(cx).iter().any(|entry| matches!(entry, Entry::Model(_)))
    }

    /// Whether the lit tab has no field: the one that says it has no list, or that its read failed (`agent_tabs::shows_field`). Its body is as tall as what it says, and so is the menu under it
    /// (`ModelMenu` takes no least height then): a body that was held to the height of the tallest tab was a sentence and one row in a box of nothing (b5341).
    pub(in crate::chat_ui) fn lit_has_no_field(&self, cx: &App) -> bool {
        !agent_tabs::shows_field(&self.plan(cx))
    }

    /// What the Thread's own agent says of its models now: a choice made in the list leaves the menu, but a star or the agent's own report can change a row.
    pub(in crate::chat_ui) fn set_control(&mut self, control: &chat_options::ModelControl, cx: &mut Context<Self>) {
        if *self.control != *control {
            self.control = Arc::new(control.clone());
            cx.notify();
        }
    }

    /// What the lit tab lists now, for the query as it stands.
    fn plan(&self, cx: &App) -> Vec<Entry> {
        self.plan_for(&self.query, cx)
    }

    /// What the lit tab lists for `query`: with none it is all of the tab's list, which is what the height of the list follows (`list`), so that typing in the field narrows the rows and
    /// never moves the field.
    fn plan_for(&self, query: &str, cx: &App) -> Vec<Entry> {
        let chat = self.view.upgrade();
        // What another agent listed, less the models that the person left out of its list (`[model_hidden]`).
        let seen = |key: &str| {
            let mut listed = crate::small_jobs::listed(key);
            if let Some(chat) = chat.as_ref() {
                let hidden = chat.read(cx).hidden_of(key);
                listed.retain(|(value, _)| !hidden.contains(value));
            }
            listed
        };
        // An agent's tab orders its rows by the stars that stood when the menu was first drawn, so that a press on a star moves no row under the pointer; the star tab lists what is starred now.
        let opened_with = self.opened_with.get_or_init(|| {
            let stars_of = |key: &'static str| chat.as_ref().map(|chat| chat.read(cx).stars.list(key).values()).unwrap_or_default();
            self.tabs.agents().filter_map(|who| who.key).map(|key| (key, stars_of(key))).collect()
        });
        let in_star_tab = matches!(self.tabs.items.get(self.at), Some(Tab::Star));
        let starred = |key: &str| -> Vec<String> {
            let frozen = if in_star_tab { None } else { opened_with.get(key) };
            if let Some(then) = frozen {
                return then.clone();
            }
            let (Some(chat), Some(vendor)) = (chat.as_ref(), crate::vendors::by_key(key)) else { return Vec::new() };
            chat.read(cx).stars.list(vendor.spec().key).values()
        };
        let when = |key: &str| crate::small_jobs::kept_ago(key, std::time::SystemTime::now());
        // A read that is going on, and one that failed the first time and is asked once more, are `Reading the models`; the reason is told when the second try failed too (`Try again`).
        let read = |key: &str, name: &str| {
            if crate::models_probe::pending(key) {
                return Told::Reading;
            }
            crate::models_probe::failure(key).map_or(Told::Quiet, |failure| Told::Failed(failure.why.words(name)))
        };
        // The list of the Thread's own agent was cut to what a window takes: the engine told how many models there were and how many it kept (`ChatLog::models_cut`).
        let cut = chat.as_ref().and_then(|chat| chat.read(cx).terminal.read(cx).chat().and_then(|log| log.models_cut));
        agent_tabs::entries(&self.tabs, self.at, query, &Facts { own: &self.control, seen: &seen, starred: &starred, when: &when, read: &read, cut })
    }

    /// The words in the field are different: the list is the one for the new words, and with words typed the first row that is left is lit, so that Return takes it.
    fn queried(&mut self, text: String, cx: &mut Context<Self>) {
        self.query = text;
        self.lit = if self.query.trim().is_empty() { None } else { self.plan(cx).iter().position(Entry::is_row) };
        self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
        self.to_in_use = 0;
        cx.notify();
    }

    /// Tab `ix` is the lit one: its field is empty and has its words, and its list is from the top (or from the model in use, where it has one that is far down).
    fn light_tab(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.items.len() {
            return;
        }
        let changed = ix != self.at;
        self.at = ix;
        self.lit = None;
        self.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
        self.to_in_use = DRAWS_TO_IN_USE;
        let words = self.tabs.placeholder(ix);
        self.field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.set_placeholder(words, window, cx);
        });
        self.field.read(cx).focus.clone().focus(window, cx);
        if changed {
            // Every change of tab is told with the agent that is lit: the foot under the head is made for it (`ModelMenu::light_foot`).
            let who = match self.tabs.items.get(self.at) {
                Some(Tab::Agent(who)) => Some(who.clone()),
                _ => None,
            };
            cx.emit(TabsEvent::Lit { own: self.lit_is_own(), who });
            self.read_lit(cx);
            cx.notify();
        }
    }

    /// The key of the card of the lit tab's agent, where the lit tab is an agent's.
    fn lit_agent(&self) -> Option<&'static str> {
        match self.tabs.items.get(self.at) {
            Some(Tab::Agent(who)) => who.key,
            _ => None,
        }
    }

    /// The lit tab is another agent's and the window knows no models of it, or models that are a week old: asks for the read of them (`models_probe::begin`: once for an agent in a run, and
    /// only where reading is allowed), on a thread of its own, and draws the list again when it is done. While it goes on the tab says so (`Entry::Reading`); a read that gave nothing leaves the
    /// row that goes on with the agent. The result is kept (`small_jobs::read`) whether or not the menu is still open. Where the window asked already (its own reads, soon after its first paint, or
    /// the first try of this one that failed and is asked once more), the tab waits for that (`wait_for_read`).
    fn read_lit(&mut self, cx: &mut Context<Self>) {
        let Some(Tab::Agent(who)) = self.tabs.items.get(self.at) else { return };
        let (Some(key), false) = (who.key, who.own) else { return };
        let (name, command) = (who.name.clone(), who.command.clone());
        match crate::models_probe::begin(key, &name, &command, std::time::SystemTime::now()) {
            Some(job) => self.run_read(key, name, command, job, cx),
            None if crate::models_probe::pending(key) => self.wait_for_read(key, name, command, cx),
            None => {}
        }
    }

    /// Runs the read `job` on a thread of its own and draws the list again when it is done. A read that failed the first time is to be asked once more after its pause: the head waits for that.
    fn run_read(&mut self, key: &'static str, name: String, command: String, job: crate::models_probe::Job, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().spawn(async move { job.run() }).await;
            let _ = this.update(cx, |this, cx| {
                this.read_over(key, cx);
                if crate::models_probe::pending(key) {
                    this.wait_for_read(key, name, command, cx);
                }
            });
        })
        .detach();
    }

    /// The read of the agent with this key is over, whoever asked for it: a row that was lit while the line stood in its place is not what is in that place now (nobody takes a model they did not
    /// point at), and with words typed the first row that is left is lit, as it is whenever the words change.
    fn read_over(&mut self, key: &'static str, cx: &mut Context<Self>) {
        if self.lit_agent() == Some(key) {
            self.lit = if self.query.trim().is_empty() { None } else { self.plan(cx).iter().position(Entry::is_row) };
        }
        cx.notify();
    }

    /// The models of this agent are being read by somebody else (the window's own reads), or the first try failed and is asked once more after its pause: the tab waits, looks now and then, asks
    /// the second try itself when the pause is over (the window's timetable may have asked already: only one of the two gets the job), and draws the list again when nothing is left to wait for.
    fn wait_for_read(&mut self, key: &'static str, name: String, command: String, cx: &mut Context<Self>) {
        if !self.waiting_for.insert(key) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let began = std::time::Instant::now();
            while crate::models_probe::pending(key) && began.elapsed() < WAIT_AT_MOST {
                let again = crate::models_probe::Turn::Retry { now: std::time::Instant::now() };
                match crate::models_probe::begin_turn(key, &name, &command, std::time::SystemTime::now(), again) {
                    Some(job) => cx.background_executor().spawn(async move { job.run() }).await,
                    None => cx.background_executor().timer(WAIT_EVERY).await,
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.waiting_for.remove(key);
                this.read_over(key, cx);
            });
        })
        .detach();
    }

    /// A press on `Try again`: the read of the agent is asked at once, as many times as it has failed, and the tab says `Reading the models` until it is over.
    fn try_again(&mut self, who: &Who, cx: &mut Context<Self>) {
        let Some(key) = who.key else { return };
        if let Some(job) = crate::models_probe::begin_turn(key, &who.name, &who.command, std::time::SystemTime::now(), crate::models_probe::Turn::Press) {
            self.run_read(key, who.name.clone(), who.command.clone(), job, cx);
        }
        cx.notify();
    }

    /// Left and Right: the next tab, coming round at the ends. Only the field's keys are taken, and only while nothing is typed: with words in the field the keys are
    /// the caret's. Whether the keystroke was used.
    fn walk_tabs(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Words that stand in a field that is not drawn (the list went while they were typed) are nobody's caret: the keys walk the tabs then.
        let typed = !self.query.is_empty() && agent_tabs::shows_field(&self.plan(cx));
        if typed || !self.field.read(cx).focus.is_focused(window) {
            return false;
        }
        let count = self.tabs.items.len() as isize;
        self.light_tab((self.at as isize + step).rem_euclid(count) as usize, window, cx);
        true
    }

    /// The menu hands the keyboard to the head: from below (the arrow up past the first row of the menu) at the last row of the list, from above at the field.
    pub(in crate::chat_ui) fn enter(&mut self, from_below: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.lit = if from_below { self.plan(cx).iter().rposition(Entry::is_row) } else { None };
        self.field.read(cx).focus.clone().focus(window, cx);
        self.show_lit();
        cx.notify();
    }

    /// The keyboard went to the menu's rows: no row of the list is lit.
    pub(in crate::chat_ui) fn leave(&mut self, cx: &mut Context<Self>) {
        if self.lit.take().is_some() {
            cx.notify();
        }
    }

    /// Scrolls the list to the model in use, where it is among the rows that it has (the Thread's own agent's tab): a list that opened at its top with that row far down it would not show it.
    /// The list moves no further than the row needs (a row that is in sight stays where it is). A list can be scrolled once it has been laid out, which its first draw has not
    /// done: a draw that finds it not laid out asks for the next one.
    fn show_in_use(&mut self, plan: &[Entry], window: &mut Window) {
        if self.to_in_use == 0 {
            return;
        }
        let Some(ix) = plan.iter().position(|entry| matches!(entry, Entry::Model(pick) if pick.current)) else {
            self.to_in_use = 0;
            return;
        };
        if f32::from(self.scroll.bounds().size.height) > 0.0 {
            self.scroll.scroll_to_item(ix);
            self.to_in_use = 0;
        } else {
            self.to_in_use -= 1;
            window.request_animation_frame();
        }
    }

    /// Scrolls the lit row into view.
    fn show_lit(&self) {
        if let Some(lit) = self.lit {
            self.scroll.scroll_to_item(lit);
        }
    }

    /// Up and Down: the next row of the list. A walk that comes off the list at either end is the menu's.
    fn step(&mut self, step: isize, cx: &mut Context<Self>) {
        let plan = self.plan(cx);
        let rows: Vec<usize> = plan.iter().enumerate().filter(|(_, entry)| entry.is_row()).map(|(ix, _)| ix).collect();
        match agent_tabs::next_lit(&rows, self.lit, step > 0) {
            agent_tabs::Next::Row(lit) => self.lit = lit,
            agent_tabs::Next::Out(way) => {
                self.lit = None;
                return cx.emit(TabsEvent::Walk(way));
            }
        }
        self.show_lit();
        cx.notify();
    }

    /// An end of the list or a page on, from the field: the light goes to the first or the last row, or a page away, and stops there. False where the list has no row, and the key is the field's.
    fn list_keyed(&mut self, key: &'static str, cx: &mut Context<Self>) -> bool {
        let plan = self.plan(cx);
        let rows: Vec<usize> = plan.iter().enumerate().filter(|(_, entry)| entry.is_row()).map(|(ix, _)| ix).collect();
        let Some(lit) = agent_tabs::edge_lit(&rows, self.lit, key) else { return false };
        self.lit = Some(lit);
        self.show_lit();
        cx.notify();
        true
    }

    fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.step(1, cx);
    }

    fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.step(-1, cx);
    }

    /// Return: the lit row is taken.
    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if let Some(lit) = self.lit {
            self.press(lit, window, cx);
        }
    }

    /// A press on line `ix` of the plan, or Return on it: a model of the Thread's own agent is chosen and the menu is done; a model of another agent, or the row that
    /// goes on with it, tells the menu to switch the Thread; Fast mode flips.
    fn press(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let alt = window.modifiers().alt;
        match self.plan(cx).get(ix) {
            Some(Entry::Model(pick)) if pick.who.own => {
                let (id, value) = (self.control.id.clone(), pick.value.clone());
                let called = Called { what: WHAT_MODEL, title: pick.title.clone() };
                self.view.update(cx, |chat, cx| chat.set(id, value, Some(called), cx)).ok();
                cx.emit(TabsEvent::Done);
            }
            Some(Entry::Model(pick)) => cx.emit(TabsEvent::Switch { who: pick.who.clone(), model: Some(pick.value.clone()), alt }),
            Some(Entry::Continue(who)) => cx.emit(TabsEvent::Switch { who: who.clone(), model: None, alt }),
            // An agent that is ready and has no tab for want of room is gone on with as the row of its tab is, and not as a door that waits for a sign-in is.
            Some(Entry::Door(Door::Ready(who))) => cx.emit(TabsEvent::Switch { who: who.clone(), model: None, alt }),
            Some(Entry::Door(door)) => cx.emit(TabsEvent::Door { id: door.id(), alt }),
            Some(Entry::Fast) => {
                let Some(fast) = self.control.fast.as_ref() else { return };
                let chat_options::OtherKind::Switch { on, on_value, off_value } = &fast.kind else { return };
                let (id, next) = (fast.id.clone(), if *on { off_value.clone() } else { on_value.clone() });
                // Fast mode is said by its own row and by `/fast`; the Thread keeps no note of it from here.
                self.view.update(cx, |chat, cx| chat.set(id, next, None, cx)).ok();
                cx.emit(TabsEvent::Done);
            }
            _ => {}
        }
    }

    /// The pointer is on line `ix`: it is the lit one.
    fn point_at(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.lit != Some(ix) {
            self.lit = Some(ix);
            cx.notify();
        }
    }

    /// How many rows tall the list is at the most, for every tab: the rows that the menu was planned for (`cap`, from `ChatView::menu_fit`: up to `agent_tabs::GROW_ROWS`, fewer where the room over the
    /// chip is short), and where it was not planned the Thread's own agent's rows (`agent_tabs::list_rows`); and fewer in a window that is not tall, so that the menu, which opens upward from its
    /// chip, stays inside the window. The menu is held to the height of the own tab's plan (`newroom::menus::first_tabbed`), which is never less.
    fn list_rows(&self, window: &Window) -> usize {
        let room = f32::from(window.bounds().size.height) - REST_OF_MENU;
        let by_window = ((room / ROW_PITCH).floor().max(0.0) as usize).max(LEAST_ROWS);
        self.cap.unwrap_or_else(|| agent_tabs::list_rows(&self.control)).min(by_window)
    }

    /// The row of tabs.
    fn tab_row(&self, theme: &Theme, wash: gpui_kit::Hsla, cx: &mut Context<Self>) -> AnyElement {
        let mut row = div().id("chat-model-tabs").w_full().h(px(TAB_BOX)).flex().items_center().gap(px(TAB_GAP));
        // A tab is as wide as it is tall where the row has the room, and narrower where many agents are ready, down to its mark with a point of air at each side: `Tabs::fitted` keeps the number
        // of tabs to what the row holds at that width, so the row never reaches past the panel, and the agents that do not fit are rows of the `+`.
        let each = agent_tabs::tab_width(self.width - 2.0 * PAD, self.tabs.items.len());
        for (ix, tab) in self.tabs.items.iter().enumerate() {
            let lit = ix == self.at;
            let (name, slug, mark) = match tab {
                Tab::Star => {
                    let star = glyph(if lit { assets::STAR_FILLED } else { assets::STAR }, crate::controls::ICON, theme.text);
                    (tr!("Starred models").to_string(), "star".to_string(), star.into_any_element())
                }
                Tab::Agent(who) => {
                    let tile = widgets::disc(TAB_MARK, crate::mark::auto_rgb(&who.name), agent_list::face_of(&who.name), None, *theme);
                    (who.name.clone(), who.slug(), tile.into_any_element())
                }
                // The tabs have no place for an agent that waits for a sign-in, for the Terminal or for the way to add an agent: they stand under the plus.
                // The door says how many agents are behind it, where the row had no room for their tabs.
                Tab::More => {
                    let behind = self.tabs.more.ready.len();
                    let name = if behind == 0 { tr!("More agents").to_string() } else { tr_f!("More agents ({count})", count = behind) };
                    (name, "more".to_string(), glyph(assets::PLUS, crate::controls::ICON, theme.text).into_any_element())
                }
            };
            let key = format!("chat-model-tab-{slug}");
            let tab = div()
                .id(("chat-model-tab", ix))
                .relative()
                .flex_none()
                .w(px(each))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .shaped(Form::Chip)
                .cursor_pointer()
                .opacity(if lit { 1.0 } else { theme.unlit_opacity() })
                .map(|tab| crate::controls::fade_hover_with(tab.hover(move |this| this.opacity(1.0)), wash, move |tab| tab.hover(move |this| this.bg(wash).opacity(1.0))))
                .tooltip(widgets::tip_of(name, None, *theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.light_tab(ix, window, cx)))
                .child(mark)
                // The line under the lit tab: flat, in the ink of the words.
                .when(lit, |this| this.child(div().absolute().bottom_0().left(px(6.0)).right(px(6.0)).h(px(2.0)).bg(theme.text)));
            let tab = named(tab, {
                let key = key.clone();
                move || key.clone()
            });
            row = row.child(if lit { named(tab, move || format!("{key}-lit")) } else { tab });
        }
        named(row, || "chat-model-tabs".to_string()).into_any_element()
    }

    /// The field's row: the same one the list's own field has (`model_search::field_row`), with the room of `WELL` round it and its hairline at the foot of that room.
    fn well(&self, theme: &Theme, cx: &App) -> AnyElement {
        let row = named(model_search::field_row(theme, &self.field, cx), || "chat-model-search".to_string());
        model_search::under_field(theme, agent_tabs::WELL, row.into_any_element()).into_any_element()
    }
}

impl Render for AgentTabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.live.get();
        let wash = design::wash(&theme);
        let plan = self.plan(cx);
        // A row that the words took away, or that a list that came later does not have, is no longer lit.
        if self.lit.is_some_and(|lit| !plan.get(lit).is_some_and(Entry::is_row)) {
            self.lit = None;
        }
        self.show_in_use(&plan, window);
        let tabs = self.tab_row(&theme, wash, cx);
        // The tab that says it has no list has no field: there is nothing to search.
        let field = agent_tabs::shows_field(&plan);
        let well = field.then(|| self.well(&theme, cx));
        let entries = if self.query.is_empty() { plan.len() } else { self.plan_for("", cx).len() };
        let list = self.list(&plan, entries, &theme, wash, window, cx);
        let keyboard = self.field.read(cx).focus.clone();
        div()
            .id("chat-model-head")
            .w_full()
            .flex()
            .flex_col()
            // Where the menu is taller than this tab's body (`ChatView::open_tall`) the head takes the air, at the foot of its list, so that what stands under the head is at the foot of the menu.
            .flex_grow(1.0)
            .key_context("PopupMenu")
            // Where no field is drawn the keyboard's place is the head itself. The field's focus handle is still the one that is focused, and a handle that no drawn element holds is none: a key
            // would go to the window and not to the menu, which would hear neither Escape nor Return.
            .when(!field, |this| this.track_focus(&keyboard))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::confirm))
            .on_hover(cx.listener(|_, hovered: &bool, _, cx| {
                if *hovered {
                    cx.emit(TabsEvent::Hovered);
                }
            }))
            .child(tabs)
            .child(named(crate::controls::menu_rule_line(&theme), || "chat-model-tabs-rule".to_string()))
            .children(well)
            .child(list)
    }
}

impl AgentTabs {
    /// The lit tab's list: a line for each entry of the plan, as a scrolling column. `entries` is how many lines the tab lists with nothing typed (the height follows them, never the words typed).
    fn list(&self, plan: &[Entry], entries: usize, theme: &Theme, wash: gpui_kit::Hsla, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // What a name has the room for: the row of the library's list and this one lose the same to the edges, the check's place and the gap after it.
        let most = self.width;
        // The Thread's own agent's own rows are drawn with what its list always had (the company's mark, the second text of a name that two rows share, the card's words).
        let all_marks = model_marks::marks_for(&self.control.rows);
        let has_marks = model_marks::any_mark(&all_marks);
        let marks: HashMap<&str, model_marks::Provider> =
            self.control.rows.iter().zip(all_marks).filter_map(|(row, mark)| Some((row.value.as_str(), mark?))).collect();
        let repeating = repeats::repeating(&self.control.rows);
        let chat = self.view.upgrade();
        let card = chat.as_ref().and_then(|chat| chat.read(cx).model_card_here(cx));
        // A tick stands before the names where one of the rows is the model now: the names of the rows keep one column.
        let ticks = plan.iter().any(|entry| matches!(entry, Entry::Model(pick) if pick.current));
        let star_tab = matches!(self.tabs.items.get(self.at), Some(Tab::Star));
        let mut place = 0usize;
        let mut lines: Vec<AnyElement> = Vec::with_capacity(plan.len());
        for (ix, entry) in plan.iter().enumerate() {
            let lit = self.lit == Some(ix);
            let content: AnyElement = match entry {
                Entry::Group(name) => {
                    let label = quiet_label_element(name, format!("chat-model-group-{}", crate::probe::slug(name, || "group".to_string())), self.live.clone())(window, cx);
                    lines.push(div().w_full().px(px(8.0)).when(ticks, |this| this.pl(px(8.0 + 16.0))).py(px(S1)).child(label).into_any_element());
                    continue;
                }
                Entry::Rule => {
                    lines.push(crate::controls::menu_rule_line(theme).my(px(2.0)).into_any_element());
                    continue;
                }
                Entry::Nothing => {
                    let label = quiet_label_element(tr!("No model matches"), "chat-model-nothing".to_string(), self.live.clone())(window, cx);
                    lines.push(div().w_full().px(px(8.0)).py(px(S1)).child(label).into_any_element());
                    continue;
                }
                Entry::Quiet(words) => {
                    let label = quiet_label_element(words, "chat-model-quiet".to_string(), self.live.clone())(window, cx);
                    lines.push(div().w_full().px(px(8.0)).py(px(S1)).child(label).into_any_element());
                    continue;
                }
                Entry::Reading => {
                    let label = quiet_label_element(tr!("Reading the models"), "chat-model-reading".to_string(), self.live.clone())(window, cx);
                    let spin = widgets::spinner(crate::controls::ICON_SMALL, theme.text_faint, "chat-model-reading-spin");
                    lines.push(div().w_full().px(px(8.0)).py(px(S1)).flex().items_center().gap(px(S2)).child(spin).child(div().flex_1().min_w_0().child(label)).into_any_element());
                    continue;
                }
                Entry::Said { words, probe } => {
                    let label = quiet_label_element(words, probe.to_string(), self.live.clone())(window, cx);
                    lines.push(div().w_full().px(px(8.0)).py(px(S1)).child(label).into_any_element());
                    continue;
                }
                Entry::NoList(words) => {
                    let label = quiet_label_element(words, "chat-model-nolist".to_string(), self.live.clone())(window, cx);
                    lines.push(div().w_full().px(px(8.0)).py(px(S1)).child(label).into_any_element());
                    continue;
                }
                Entry::Failed { words, who } => {
                    let label = quiet_label_element(words, "chat-model-failed".to_string(), self.live.clone())(window, cx);
                    let who = who.clone();
                    let again = named(
                        // Filled, as a chosen chip is: a word with nothing round it, set under the reason, read as more of the reason and not as the one thing that can be pressed there.
                        widgets::chip(("chat-model-try-again", ix), tr!("Try again"), true, *theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.try_again(&who, cx))),
                        || "chat-model-try-again".to_string(),
                    );
                    lines.push(div().w_full().px(px(8.0)).flex().flex_col().items_start().gap(px(2.0)).child(label).child(again).into_any_element());
                    continue;
                }
                Entry::Door(door) => {
                    place += 1;
                    door_row(door, theme)
                }
                Entry::Fast => match self.control.fast.as_ref() {
                    Some(fast) => match &fast.kind {
                        chat_options::OtherKind::Switch { on, .. } => switch_element(fast, *on, self.live.clone())(window, cx).into_any_element(),
                        _ => continue,
                    },
                    None => continue,
                },
                Entry::Model(pick) => {
                    place += 1;
                    let own = pick.who.own;
                    // The star's list is the agent's own, by the key of its card: an agent that is no card has none and its rows have no star.
                    let stars = pick.who.key.zip(chat.as_ref()).map(|(key, chat)| chat.read(cx).stars.list(key));
                    let (id, lead, second) = if own {
                        let row = self.control.rows.iter().find(|row| row.value == pick.value);
                        let lead = if star_tab { model_marks::Lead::Nothing } else { model_marks::lead_of(marks.get(pick.value.as_str()).copied(), has_marks) };
                        (self.control.id.clone(), lead, row.and_then(|row| repeats::second_of(&repeating, row, card)))
                    } else {
                        (format!("{}-{}", self.control.id, pick.who.slug()), model_marks::Lead::Nothing, None)
                    };
                    let most = most - if star_tab { ROW_MARK + S2 - 2.0 } else { 0.0 };
                    // The levels that the agent says one of its own models has stand at the end of the row; another agent's models say none here.
                    let range = if own { self.control.range_of(&pick.value) } else { None };
                    let row = side_row(&self.view, &id, &pick.value, &pick.title, pick.tip.as_deref(), pick.thinks, lead, second, range, self.live.clone(), place - 1, stars.as_ref(), most)(window, cx);
                    // In the star tab the agent's own mark stands before the name, so that a starred model says whose it is.
                    if star_tab {
                        let tile = widgets::disc(ROW_MARK, crate::mark::auto_rgb(&pick.who.name), agent_list::face_of(&pick.who.name), None, *theme);
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(S2 - 2.0))
                            .child(named(div().flex_none().child(tile), || "chat-model-row-agent-mark".to_string()))
                            .child(div().flex_1().min_w_0().child(row))
                            .into_any_element()
                    } else {
                        row.into_any_element()
                    }
                }
                Entry::Continue(who) => {
                    place += 1;
                    let tile = widgets::disc(ROW_MARK, crate::mark::auto_rgb(&who.name), agent_list::face_of(&who.name), None, *theme);
                    let words = named(
                        div().min_w_0().truncate().text_size(px(MENU_WORDS)).text_color(theme.text).child(SharedString::from(agent_tabs::continue_words(&who.name))),
                        {
                            let slug = who.slug();
                            move || format!("chat-model-continue-{slug}-title")
                        },
                    );
                    let row = div().id(SharedString::from(format!("chat-model-continue-{}", who.slug()))).w_full().min_h(px(MENU_ROW)).flex().items_center().gap(px(S2)).child(tile).child(words);
                    named(row, {
                        let slug = who.slug();
                        move || format!("chat-model-continue-{slug}")
                    })
                    .into_any_element()
                }
            };
            let tick = ticks.then(|| {
                let current = matches!(entry, Entry::Model(pick) if pick.current);
                div().flex_none().size(px(12.0)).when(current, |this| this.child(glyph(assets::CHECK, 12.0, theme.text)))
            });
            let line = div()
                .id(("chat-model-line", ix))
                .w_full()
                .min_h(px(MENU_ROW))
                .px(px(8.0))
                .shaped(Form::Chip)
                .flex()
                .items_center()
                .gap(px(4.0))
                .cursor_pointer()
                .hover(move |this| this.bg(wash))
                .when(lit, |this| this.bg(wash))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered {
                        this.point_at(ix, cx);
                    }
                }))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.press(ix, window, cx)))
                .children(tick)
                .child(div().flex_1().min_w_0().child(content));
            lines.push(line.into_any_element());
        }
        // The list is as tall as the rows the tab lists with nothing typed (`agent_tabs::rows_shown`), up to the most that the menu was planned for (`list_rows`: more than the Thread's own agent's list where
        // another agent's tab lists more, and fewer where the window has no room): the card follows its rows, and the menu is held to the Thread's own tab's height at the least, so a tab that lists more makes
        // the menu taller and every one of its models is a row of the scrolling list. A tab that draws its field lists models and keeps at least `LEAST_ROWS` of them in sight, as the plan counts; a tab
        // with no field (the one line that says there is no list, and the row that goes on with the agent) is its rows tall at the least, and no room for a field either.
        let most = self.list_rows(window);
        let field = agent_tabs::shows_field(plan);
        // The line that says why a read failed is the reason (up to two lines) and the `Try again` under it: two rows.
        let shown = agent_tabs::rows_shown(entries + plan.iter().filter(|entry| matches!(entry, Entry::Failed { .. })).count(), field, most) as f32;
        let height = px(shown * ROW_PITCH - 2.0);
        // A list with a field is exactly its rows tall, so that it scrolls and the card does not move. A tab with no field is as tall as what it holds, up to `NO_FIELD_MOST` (b5341): the sentence that
        // says why there is no list, the hairline that every foot of this card has over it and the row that goes on with the agent, and nothing under them. The menu is as tall as that too
        // (`lit_has_no_field`: it takes no least height under such a tab). It was held to the height of the tallest tab, so that the strip stayed where it was, and the sentence stood over 186 points
        // of an empty box with the row that goes on at its foot, the one door of the tab at the end of a long way to look.
        let foot = (!field && matches!(plan.last(), Some(Entry::Continue(_)))).then(|| lines.pop()).flatten();
        let area = div().id("chat-model-inline").w_full().flex().flex_col().gap_y(px(2.0));
        let area = if field { area.h(height) } else { area.max_h(px(NO_FIELD_MOST)) };
        let foot = foot.map(|row| [crate::controls::menu_rule_line(theme).my(px(2.0)).into_any_element(), row]);
        let area = area.overflow_y_scroll().track_scroll(&self.scroll).children(lines).children(foot.into_iter().flatten());
        let holder = div().relative().w_full();
        named(holder.child(area).vertical_scrollbar(&self.scroll), || "chat-model-inline-list".to_string()).into_any_element()
    }
}

/// A row of the `+` tab, as a row of the old list of agents was (`agent_list`, whose names a script keeps): an agent's mark and name with the quiet word at the right (an agent that is ready
/// and has no tab has none), the shell's mark and `Terminal` with what it is, a plus and `Add an agent`.
fn door_row(door: &Door, theme: &Theme) -> AnyElement {
    let quiet = |words: SharedString| div().flex_none().text_size(px(META)).text_color(theme.text_faint).child(words);
    let words = |text: SharedString| div().flex_1().min_w_0().truncate().text_size(px(MENU_WORDS)).text_color(theme.text).child(text);
    let row = div().w_full().min_h(px(MENU_ROW)).flex().items_center().gap(px(S2));
    match door {
        Door::Agent { who, word } => {
            let tile = widgets::disc(ROW_MARK, crate::mark::auto_rgb(&who.name), agent_list::face_of(&who.name), None, *theme);
            let slug = who.slug();
            named(row.child(tile).child(words(SharedString::from(who.name.clone()))).child(quiet(SharedString::from(word.clone()))), move || format!("agent-list-{slug}")).into_any_element()
        }
        // An agent that is ready and has no tab for want of room: its mark and name, and no word at the right, for nothing is the matter with it.
        Door::Ready(who) => {
            let tile = widgets::disc(ROW_MARK, crate::mark::auto_rgb(&who.name), agent_list::face_of(&who.name), None, *theme);
            let slug = who.slug();
            named(row.child(tile).child(words(SharedString::from(who.name.clone()))), move || format!("agent-list-{slug}")).into_any_element()
        }
        Door::Terminal => {
            let shell = crate::mark::head_tile(None, None);
            let tile = crate::mark::tile(ROW_MARK + 2.0, shell.tint, shell.face, None, *theme, "agent-list-terminal-mark");
            let keys = agent_list::terminal_keys().map(|keys| quiet(SharedString::from(keys)));
            // The name is kept whole and what the row is gives way, for the room is shared the other way round by `words`: in Russian the note took its whole width and left `Terminal` three letters.
            let name = div().flex_auto().flex_shrink_0().text_size(px(MENU_WORDS)).text_color(theme.text).child(SharedString::from(tr!("Terminal")));
            let note = quiet(SharedString::from(agent_list::terminal_note())).flex_shrink_1().min_w_0().truncate();
            named(row.child(tile).child(name).child(note).children(keys), || "chat-agent-terminal".to_string()).into_any_element()
        }
        Door::Add => named(
            row.child(div().flex_none().w(px(ROW_MARK + 2.0)).flex().justify_center().child(glyph(assets::PLUS, crate::controls::ICON_SMALL, theme.text_dim))).child(
                div().flex_1().min_w_0().truncate().text_size(px(MENU_WORDS)).text_color(theme.text_dim).child(tr!("Add an agent\u{2026}")),
            ),
            || "chat-agent-add".to_string(),
        )
        .into_any_element(),
    }
}
