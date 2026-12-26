//! The side view of one helper: a panel that comes from the right over the Thread, with the words and the steps of that one subagent in it, read-only, so that a person reads what a
//! helper did without leaving the Thread and comes back with one press (`Back`, Escape, or a press on the Thread that is left clear). It is Cursor's preview of an agent (a tray
//! over its composer that holds the agent's own conversation) made as the panel of a sheet.
//!
//! It holds nothing of its own: the card of the helper is read as the Thread reads it (`subagent_card::read_card`), and its steps are drawn by the same body that the card opens to
//! (`rich::steps_body`), only without the bound that a card keeps on how many calls it shows. Where the agent keeps the words of a helper in a file (omp's bridge, Claude Code's
//! record) and the card has none yet, the view asks for them as it opens, once; where the agent never sends what a helper says, the view says that in one line and shows the steps that
//! there are, and never a blank panel. A helper that waits for the person's answer says `Needs you`: the question itself stands in the Thread, where `Back` leads.
//!
//! The Thread behind the panel is under a scrim and holds no press; a panel that follows a helper at work stays at the end of what it said until the person scrolls up, and follows again
//! when the end is reached. The steps are drawn by a view of their own (`Body`), as the rows of the Thread are: their rows read the Thread, which is being drawn while the panel is made.

use super::subagent_card::{self as card, Phase};
use super::subagent_list::words;
use super::thread_card;
use super::*;
use crate::design::{Form, Shaped};
use gpui_kit::{ScrollHandle, svg};
use std::rc::Rc;

/// The id the layer is drawn under.
pub(super) const LAYER: &str = "chat-subagent-view";

/// The most that the view shows of a helper's calls: far more than a card in a row does (it is the place to read all of them), and still a bound against a helper that made a hundred thousand.
const MOST_CALLS: usize = 400;

/// The widest the panel is, in points; narrower than the Thread it lies over, it leaves the Thread's left side clear to be pressed.
const PANEL_MOST: f32 = 560.0;

/// The share of the Thread's width that the panel takes where the Thread is not wide.
const PANEL_SHARE: f32 = 0.84;

/// The room over and under what the body holds.
const BODY_ROOM: f32 = S3;

/// The view that is open: which helper it is of, and what the keyboard and the scrolling are held with.
pub(super) struct Opened {
    pub(super) key: String,
    pub(super) owner: (String, Option<String>),
    focus: FocusHandle,
    scroll: ScrollHandle,
    body: Entity<Body>,
    /// The offset of the scrolling at the last frame, to tell a person who scrolled up from content that grew.
    seen: std::cell::Cell<f32>,
    /// Whether the panel stays at the end of what the subagent says.
    following: std::cell::Cell<bool>,
    /// How tall what the body holds is, as the last frame measured it (the body writes it): the scroller's own extent counts the animated line of a step that runs, which is no more to read.
    content: Rc<std::cell::Cell<f32>>,
    /// It was opened from the list of the chip, which `Back` brings again.
    from_list: bool,
}

impl Opened {
    /// How far the body can be scrolled: what it holds, with the room round it, less what the scroller shows.
    fn overflow(&self) -> f32 {
        (self.content.get() + 2.0 * BODY_ROOM - f32::from(self.scroll.bounds().size.height)).max(0.0)
    }

    /// Keeps the panel at the end of what a subagent says, until the person scrolls up (the offset got less negative), and again once the end is reached: one at work grows at its end, and
    /// one that is over is read from its last words.
    fn follow(&self) {
        // Nothing is measured before the first frame has been drawn, and a panel that is not laid out yet holds no place to keep.
        if f32::from(self.scroll.bounds().size.height) <= 0.0 || self.content.get() <= 0.0 {
            return;
        }
        let (offset, overflow) = (f32::from(self.scroll.offset().y), self.overflow());
        if offset > self.seen.get() + 1.0 {
            self.following.set(false);
        } else if overflow > 0.0 && offset <= -overflow + 2.0 {
            self.following.set(true);
        }
        if self.following.get() && overflow > 1.0 {
            self.scroll.set_offset(gpui_kit::point(px(0.0), px(-overflow)));
        }
        self.seen.set(f32::from(self.scroll.offset().y));
    }
}

/// What the header of the panel says of a helper.
pub(super) struct Face {
    title: String,
    model: Option<String>,
    phase: Phase,
    says: String,
    took: Option<String>,
    /// The id and the kind of agent where the helper can be stopped from here.
    stop: Option<(String, String)>,
    /// What the panel asks of the helper's agent in words, where it offers any ask (`Ask to stop`, `Ask to steer`).
    asks: Option<Asks>,
}

/// The helper that the person asks about, and which of the two asks the panel offers for it (`helper_asks`).
#[derive(Clone)]
struct Asks {
    /// The title and the id that name the helper in what the person asks of its agent.
    title: String,
    id: String,
    offered: crate::vendors::HelperAsks,
}

/// How a subagent stands, in the one short word of its state while it is over: the row of the list gives the reason of a failure under its title, and the panel is where it is read whole
/// (the steps and what the subagent said are under the header), so the header says only how it ended. A panel has no dot, so a subagent that ended well says so.
fn standing_words(phase: Phase, at_work: &str) -> String {
    match phase {
        Phase::Done => tr!("Done").to_string(),
        Phase::Failed | Phase::Stopped | Phase::Unreadable => card::phase_words(phase).to_string(),
        Phase::Working | Phase::Waiting => at_work.to_string(),
    }
}

/// What the body of the panel is made of, read from the Thread when the body is drawn.
struct Parts {
    title: String,
    theme: Theme,
    mono: SharedString,
    /// The one line that says why there are no words, where the agent sends none.
    note: Option<String>,
    /// The one line that says how many characters of what the helper said its card left out, where it did.
    left_out: Option<String>,
    /// The facts of its record (omp's), or what the roster says of a helper that no card stands for.
    facts: Option<String>,
    /// Where the card of the helper stands among the Thread's items, and the steps that it opens to; none for a helper that only the roster tells of.
    card: Option<Steps>,
}

struct Steps {
    ix: usize,
    state: ToolState,
    steps: Vec<usize>,
    cut: Option<usize>,
    lines: Vec<crate::acp::Detail>,
    family: crate::chat_tools::Family,
}

/// The body of the panel as a view of its own: the rows of the steps read the Thread (`rich::steps_body`), and the Thread is being drawn while the panel is made, so they are drawn from here,
/// after it.
pub(super) struct Body {
    view: WeakEntity<ChatView>,
    key: String,
    /// Where the body says how tall it is.
    height: Rc<std::cell::Cell<f32>>,
}

impl Render for Body {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = self.key.clone();
        let parts = self.view.read_with(cx, |this, cx| this.view_parts(&key, cx)).ok().flatten();
        let Some(parts) = parts else { return div().into_any_element() };
        let theme = parts.theme;
        let note = parts.note.map(|words| named(div().w_full().min_w_0().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(words)), || "chat-subagent-view-note".to_string()));
        let facts = parts.facts.map(|words| named(div().w_full().min_w_0().truncate().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(words)), || "chat-subagent-view-facts".to_string()));
        let left_out = parts.left_out.map(|words| named(div().w_full().min_w_0().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(words)), || "chat-subagent-view-left-out".to_string()));
        // The steps are drawn as the card of a subagent hangs them under its call, a little in; here nothing is over them, so they start where the title does.
        let steps = parts
            .card
            .and_then(|steps| rich::steps_body(&steps.steps, steps.cut, &steps.lines, &steps.family, steps.state, steps.ix, 0, theme, &parts.mono, &self.view, cx))
            .map(|steps| div().w_full().min_w_0().ml(px(-(S3 + S2))).child(steps));
        let (height, view) = (self.height.clone(), self.view.clone());
        div()
            .relative()
            .w_full()
            .min_w_0()
            .px(px(S2 + S2))
            .flex()
            .flex_col()
            .gap(px(S2))
            .child(
                gpui_kit::canvas(
                    move |bounds, window, cx| {
                        let now = f32::from(bounds.size.height);
                        if (height.get() - now).abs() > 0.5 {
                            height.set(now);
                            // The panel reads the number to keep its place at the end, so it is drawn once more with it.
                            window.defer(cx, move |_, cx| {
                                view.update(cx, |_, cx| cx.notify()).ok();
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .children((!parts.title.is_empty()).then(|| named(
                div().w_full().min_w_0().text_size(px(THREAD_META)).text_color(theme.text).whitespace_normal().child(SharedString::from(parts.title)),
                || "chat-subagent-view-full-title".to_string(),
            )))
            .children(note)
            .children(facts)
            .children(left_out)
            .children(steps)
            .into_any_element()
    }
}

impl ChatView {
    /// Opens the side view of the helper whose card has the call `key` (or, for a helper that only the roster tells of, its id): the card of the chip is put away, the Thread keeps its place
    /// under the panel, and the keyboard goes to the panel so that Escape is its own. The words of a helper whose agent keeps them in a file are asked for, once.
    pub(crate) fn open_subagent_view(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let owner = (log.who.clone(), log.session.clone());
        // Inspecting a live helper does not acknowledge its future result.
        let entries = self.sub_entries(cx);
        let selected = entries.iter().find(|entry| entry.key == key);
        if selected.is_none() && self.card_of(log, &key).is_none() {
            return;
        }
        if selected.is_some_and(|entry| entry.phase == Phase::Done) {
            self.flipped.insert(format!("subagent-seen-{key}"));
        }
        self.foot_close(cx);
        self.ask_for_words(&key, cx);
        let focus = cx.focus_handle();
        let (view, body_key) = (cx.entity().downgrade(), key.clone());
        let content = Rc::new(std::cell::Cell::new(0.0));
        let height = content.clone();
        let body = cx.new(|_| Body { view, key: body_key, height });
        self.subs.open = Some(Opened { key, owner, focus: focus.clone(), scroll: ScrollHandle::new(), body, seen: std::cell::Cell::new(0.0), following: std::cell::Cell::new(true), content, from_list: false });
        // The keyboard goes to the panel when the press that opened it is over: the row that was pressed has taken it for itself as the press began.
        cx.defer_in(window, move |_, window, cx| window.focus(&focus, cx));
        cx.notify();
    }

    /// Opens the side view of a row of the list: the list is put away for it, and `Back` brings it again, so that the next helper is one press away.
    pub(super) fn open_subagent_view_from_list(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.sub_entries(cx).iter().any(|entry| entry.key == key) {
            return;
        }
        self.open_subagent_view(key, window, cx);
        if let Some(open) = self.subs.open.as_mut() {
            open.from_list = true;
        }
    }

    /// `Back`: the panel is put away, and the list it was opened from stands again where it was. A panel that was opened from a card of the Thread has no list to go back to.
    pub(super) fn back_from_subagent_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.subs.open.as_ref().filter(|open| open.from_list).map(|open| open.key.clone());
        if !self.close_subagent_view(window, cx) {
            return;
        }
        if let Some(key) = selected {
            if !self.pills.foot.hold.is_open(foot_row::Kind::Agents) {
                self.foot_toggle(foot_row::Slot::Chip(foot_row::Kind::Agents), cx);
            }
            // Reading a result can reorder the list. Return to the same worker.
            let list = self.sub_listing(cx);
            if let Some(index) = list.active.iter().chain(&list.recent).position(|entry| entry.key == key) {
                if index >= list.active.len() + list.shown_recent(self.subs.more).len() {
                    self.subs.more = index - list.active.len() + 1 - super::subagent_list::RECENT_FIRST;
                }
                let stop = self.stop_handle(&format!("subagent-row-{key}"), cx);
                cx.defer_in(window, move |_, window, cx| window.focus(&stop, cx));
            }
        }
    }

    /// Puts the panel away, and says whether there was one: Escape that closed it is taken, and goes no further. The keyboard goes back to the field where the panel had it.
    pub(super) fn close_subagent_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(open) = self.subs.open.take() else { return false };
        if open.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        forget_named("chat-subagent-view");
        cx.notify();
        true
    }

    /// Asks the agent for the words of the helper at `key` where it keeps them in a file and the card has none: the same rule as the chip `Transcript` of the card (`read_card`).
    fn ask_for_words(&mut self, key: &str, cx: &mut Context<Self>) {
        let ask = {
            let Some(log) = self.terminal.read(cx).chat() else { return };
            let Some((ix, tool)) = self.card_of(log, key) else { return };
            if tool.id != key && card::child_id(log, tool) != key {
                return;
            }
            let state = self.tree.state(&log.items, ix);
            card::read_card(self, tool, ix, state, cx).filter(|read| read.transcript).map(|read| (read.sub, tool.id.clone()))
        };
        if let Some((id, card)) = ask {
            self.read_helper(id, card, cx);
        }
    }

    /// The place of the card of the helper at `key` among the Thread's items, and the call itself.
    fn card_of<'a>(&self, log: &'a crate::chat::ChatLog, key: &str) -> Option<(usize, &'a Tool)> {
        // An exact child call wins. Only borrow the spawning call when the
        // engine explicitly attributed it to this one child and no sibling.
        let direct = log.items.iter().enumerate().rev().find_map(|(ix, item)| match item {
            Item::Tool(tool) if tool.id == key && card::is_a_card_call(tool) => Some((ix, tool)),
            _ => None,
        });
        if direct.is_some() {
            return direct;
        }
        let rows = log.subagents.iter().map(|row| (row.id.as_str(), row.parent_call.as_deref()));
        let parent = card::identity::unique_parent(rows, key)?;
        log.items.iter().enumerate().rev().find_map(|(ix, item)| match item {
            Item::Tool(tool) if tool.id == parent => Some((ix, tool)),
            _ => None,
        })
    }

    /// The header of the panel for the helper at `key`: what the list says of it (so that the row and the panel never differ), else, for a card that the list does not hold (what a
    /// session told again, a call that began others), what the card says.
    pub(super) fn view_face(&self, key: &str, cx: &App) -> Option<Face> {
        if let Some(entry) = self.sub_entries(cx).into_iter().find(|entry| entry.key == key) {
            let says = standing_words(entry.phase, &entry.says);
            let log = self.terminal.read(cx).chat()?;
            let model = log.subagents.iter().find(|row| row.id == entry.sub)
                .and_then(|row| row.glance.as_ref()?.model.as_deref())
                .map(str::trim).filter(|id| !id.is_empty()).map(str::to_owned)
                .or(entry.model);
            let asks = self.helper_asks(entry.phase, entry.stop, &entry.title, &entry.sub, cx);
            return Some(Face { title: entry.title.clone(), model, phase: entry.phase, says, took: entry.took.clone(), stop: entry.stop.then(|| (entry.sub.clone(), entry.agent.clone())), asks });
        }
        let log = self.terminal.read(cx).chat()?;
        let (ix, tool) = self.card_of(log, key)?;
        let state = self.tree.state(&log.items, ix);
        let read = card::read_card(self, tool, ix, state, cx)?;
        let says = standing_words(read.phase, &read.status.words);
        let asks = self.helper_asks(read.phase, read.stop, &read.title, &read.sub, cx);
        Some(Face {
            title: read.title,
            model: read.model.map(|line| line.hover.map_or(line.label, |hover| hover.model)),
            phase: read.phase,
            says,
            took: self.helper_took(ix, read.phase).map(crate::elapsed::took),
            stop: read.stop.then(|| (read.sub, tool.agent.clone().unwrap_or_else(|| "subagent".to_string()))),
            asks,
        })
    }

    /// What the panel of a helper asks of its agent in words: the title and the id to name the helper by, and which asks the panel offers. The helper is at work, and the card of its agent says which asks the agent
    /// has a tool for (`VendorAcpQuirks::helper_asks`: Claude Code, Codex, dsh and Cursor Agent, whose helpers have no steer to press and, but for Cursor's, no Stop); where the window has a Stop of its own for the
    /// helper the ask to stop is left out. A message must be able to reach the agent as the person means it (`plan::asks_offered`).
    fn helper_asks(&self, phase: Phase, real_stop: bool, title: &str, sub: &str, cx: &App) -> Option<Asks> {
        if !matches!(phase, Phase::Working | Phase::Waiting) || sub.is_empty() {
            return None;
        }
        let log = self.terminal.read(cx).chat()?;
        if !log.ready || log.over {
            return None;
        }
        let card = crate::vendors::by_name(&log.who).map(|vendor| vendor.spec().acp_quirks.helper_asks())?;
        let facts = send_ways::SendFacts::of(log, false, self.stopping(cx), self.send_choice());
        let offered = crate::acp::plan::asks_offered(card, real_stop, facts.working, facts.may_steer())?;
        Some(Asks { title: title.to_string(), id: sub.to_string(), offered })
    }

    /// One of the two asks of the panel (`helper_asks`): the sentence that names the helper goes to its agent. Stop is put into the Thread as a message that is typed while a turn works is (`say_to_agent`); Steer is put
    /// at the end of the field, for the person to finish and send as they send, since what to change is theirs to say. The panel is put away either way, so that the Thread and its field are in view.
    fn ask_agent_about_helper(&mut self, ask: crate::acp::plan::Ask, title: &str, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let words = crate::acp::plan::ask_words(ask, title, id);
        self.close_subagent_view(window, cx);
        match ask {
            crate::acp::plan::Ask::Stop => {
                self.say_to_agent(words, cx);
            }
            crate::acp::plan::Ask::Steer => self.add_text(&words, window, cx),
        }
    }

    /// Puts one message to the agent into the Thread by the way that a message typed while a turn works goes: it is told as said and, where the agent takes a message into the turn, sent in at once as `Send now` does
    /// (`send_with` makes the same two inputs). The field is not touched: what was written there stays. Whether it was told.
    fn say_to_agent(&mut self, text: String, cx: &mut Context<Self>) -> bool {
        let steer_at = {
            let Some(log) = self.terminal.read(cx).chat() else { return false };
            let facts = send_ways::SendFacts::of(log, false, self.stopping(cx), self.send_choice());
            (log.ready && !log.over && facts.working && facts.may_steer()).then(|| waiting_at_end(log))
        };
        let mut said = false;
        for (at, input) in crate::acp::plan::ask_inputs(&text, steer_at).iter().enumerate() {
            if !self.tell(input, cx) {
                break;
            }
            said |= at == 0;
        }
        if said {
            self.sync(cx);
            self.list.update(cx, |list, cx| list.scroll_to_end(cx));
            cx.notify();
        }
        said
    }

    /// What the body of the panel for the helper at `key` is made of now.
    fn view_parts(&self, key: &str, cx: &App) -> Option<Parts> {
        let log = self.terminal.read(cx).chat()?;
        let (theme, mono) = (self.theme, self.mono.clone());
        if let Some((ix, tool)) = self.card_of(log, key) {
            let state = self.tree.state(&log.items, ix);
            let read = card::read_card(self, tool, ix, state, cx)?;
            let all_steps = self.tree.steps(ix);
            let (_, rest) = card::split_steps(&log.items, all_steps);
            let (steps, cut) = rich::shown_steps_to(&log.items, &rest, MOST_CALLS);
            // The agent that keeps no words for a helper (and has nothing to read them from) says so, once, over the steps that there are. A helper of the standard form (`SESSION:subagent:THREAD`) is one whose
            // words the agent sends: a helper of it that has said nothing yet is not one whose words are kept back.
            let standard = tool.id.contains(":subagent:");
            let note = (!standard && !rich::has_words(&log.items, all_steps) && !log.can_steer_subagents && !log.reads_helpers).then(|| words::steps_only(&log.who));
            let left_out = log.subagents.iter().find(|sub| sub.id == key || sub.id == read.sub).and_then(|sub| sub.glance.as_ref()).map(|glance| glance.words_left_out).filter(|count| *count > 0).map(words::left_out);
            let title = log.assigned.get(&tool.id).filter(|text| !text.trim().is_empty()).cloned()
                .or_else(|| rich::delegated_title(&tool.title))
                .unwrap_or_else(|| read.title.clone());
            let title = if tool.id != key {
                let child = log.subagents.iter().find(|row| row.id == key)?;
                super::subagent_list::roster_task(child).into_owned()
            } else {
                title
            };
            let title = if title == read.title && crate::graphemes::middle(&title, 48) == title { String::new() } else { title };
            let facts = read.facts.and_then(|facts| {
                let model = card::roster_for(log, tool).and_then(|row| row.glance.as_ref()?.model.as_deref());
                let extra = card::identity::extra_facts(&facts, model, &read.status.words);
                (!extra.is_empty()).then_some(extra)
            });
            return Some(Parts { title, theme, mono, note, left_out, facts, card: Some(Steps { ix, state, steps, cut, lines: read.lines, family: read.family }) });
        }
        // A helper that only the roster tells of: what the roster says, and that nothing else is sent.
        let helper = log.subagents.iter().find(|sub| sub.id == key)?;
        let metrics = rich::subagent_metrics(helper);
        let task = super::subagent_list::roster_task(helper);
        let title = if task == super::subagent_list::roster_title(helper) { String::new() } else { task.into_owned() };
        Some(Parts { title, theme, mono, note: Some(words::roster_only().to_string()), left_out: None, facts: metrics, card: None })
    }

    /// The panel over the Thread while a helper is open in it: a scrim that holds the pointer and puts the panel away when it is pressed, and at the right the panel: `Back` at its left
    /// top and the helper's `Stop` at its right where there is one, the title, one line of how it stands, and what it said and did under a hairline.
    pub(super) fn subagent_view_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.subs.open.as_ref()?;
        let theme = self.theme;
        let log = self.terminal.read(cx).chat()?;
        if log.who != open.owner.0 || log.session != open.owner.1 {
            return None;
        }
        // The helper is gone from the Thread (the Thread was cut back, or a session was swapped): there is nothing to show, and the panel is no panel.
        let face = self.view_face(&open.key, cx)?;
        let child_probe = format!("chat-subagent-view-child-{}", open.key);
        open.follow();
        let wide = self.thread_width().map_or(PANEL_MOST, |width| (width * PANEL_SHARE).clamp(280.0_f32.min(width), PANEL_MOST));
        let back = {
            let stop = self.stop_handle("subagent-view-back", cx);
            let wash = design::hover_over(&theme, field_ground(theme));
            let button = div()
                .id("chat-subagent-view-back-btn")
                .flex_none()
                .flex()
                .items_center()
                .gap(px(S1))
                .h(px(28.0))
                .pl(px(S2))
                .pr(px(S3))
                .shaped(Form::Chip)
                .cursor_pointer()
                .text_size(px(THREAD_META))
                .text_color(dim(theme))
                .map(|button| crate::controls::fade_fill_inked(button, wash, theme.text))
                .child(svg().path(assets::ARROW_LEFT).size(px(crate::controls::ICON_SMALL)).flex_none().text_color(dim(theme)))
                .child(tr!("Back"))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.back_from_subagent_view(window, cx)));
            named(crate::controls::key_stop(button, &stop, "subagent-view-back", &theme), || "chat-subagent-view-back".to_string())
        };
        let stop_button = face.stop.clone().map(|(id, agent)| {
            let probe = id.clone();
            named(
                thread_card::action(("chat-subagent-view-stop-btn", 0), "subagent-view-stop", tr!("Stop"), dim(theme)).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.cancel_subagent(id.clone(), agent.clone(), cx))),
                move || format!("chat-subagent-view-stop-{probe}"),
            )
        });
        // A helper whose agent has no stop or steer of its own to press is asked in words: each ask the card allows puts one sentence to the agent that names the helper.
        let asks = face.asks.clone().map(|Asks { title, id, offered }| {
            let mut buttons = div().min_w_0().flex().flex_wrap().items_center().gap(px(S1));
            if offered.steer {
                let (steer_title, steer_id) = (title.clone(), id.clone());
                buttons = buttons.child(named(
                    thread_card::action(("chat-subagent-view-ask-steer-btn", 0), "subagent-view-ask-steer", words::ask_steer(), dim(theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.ask_agent_about_helper(crate::acp::plan::Ask::Steer, &steer_title, &steer_id, window, cx))),
                    || "chat-subagent-view-ask-steer".to_string(),
                ));
            }
            if offered.stop {
                buttons = buttons.child(named(
                    thread_card::action(("chat-subagent-view-ask-stop-btn", 0), "subagent-view-ask-stop", words::ask_stop(), dim(theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.ask_agent_about_helper(crate::acp::plan::Ask::Stop, &title, &id, window, cx))),
                    || "chat-subagent-view-ask-stop".to_string(),
                ));
            }
            buttons
        });
        // The head wraps: in a narrow window, or in a language of longer words, the buttons go under `Back` and stay at the right, whole, where they would else be cut off by the edge of the panel.
        let next = if open.from_list {
            let list = self.sub_listing(cx);
            let rows = list.active.iter().chain(&list.recent).map(|row| row.key.as_str());
            card::identity::next_key(rows, &open.key)
                .map(|next| {
                    let key = next.to_string();
                    named(
                        thread_card::action(("chat-subagent-view-next-btn", 0), "subagent-view-next", tr!("Next"), dim(theme))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.open_subagent_view_from_list(key.clone(), window, cx))),
                        || "chat-subagent-view-next".to_string(),
                    )
                })
        } else {
            None
        };
        let top = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_y(px(S1))
            .child(back)
            .children(next)
            .children(stop_button)
            .children(asks);
        let title = named(
            div().w_full().min_w_0().truncate().text_size(px(THREAD_ROW)).text_color(theme.text).font_weight(crate::theme::medium()).child(SharedString::from(face.title.clone())),
            || "chat-subagent-view-title".to_string(),
        );
        // How it stands, in one quiet line: the model, how it stands in words, and how long.
        let waits = face.phase == Phase::Waiting;
        let mut meta = div().w_full().min_w_0().flex().items_center().flex_wrap().gap_x(px(S2)).text_size(px(THREAD_META)).text_color(dim(theme));
        if let Some(model) = face.model.as_ref().filter(|model| !card::identity::repeated(&face.title, model)) {
            meta = meta.child(named(
                div().max_w_full().min_w_0().whitespace_normal().child(SharedString::from(model.clone())),
                || "chat-subagent-view-model".to_string(),
            ));
        }
        if waits {
            meta = meta.child(div().text_color(legible(theme.warn, theme)).child(tr!("Needs you")));
        }
        // `Needs you` is the whole of what a subagent that waits says; its other word for it (`Waiting for approval`) would say it twice.
        if !face.says.is_empty() && !waits && !face.title.trim().eq_ignore_ascii_case(face.says.trim()) {
            meta = meta.child(div().max_w_full().truncate().text_color(dim(theme)).child(SharedString::from(face.says.clone())));
        }
        if let Some(took) = &face.took {
            meta = meta.child(SharedString::from(took.clone()));
        }
        let meta = named(meta, || "chat-subagent-view-meta".to_string());
        let header = div().flex_none().w_full().min_w_0().flex().flex_col().gap(px(S1)).px(px(S2)).pt(px(S2)).pb(px(S3)).child(top).child(div().px(px(S2)).flex().flex_col().gap(px(S1)).child(title).child(meta));
        let rule = div().flex_none().w_full().h(px(1.0)).bg(design::edge_on(&theme, field_ground(theme)));
        let body = named(
            div().id("chat-subagent-view-body").flex_1().min_h_0().overflow_y_scroll().track_scroll(&open.scroll).child(div().w_full().min_w_0().py(px(BODY_ROOM)).child(open.body.clone())),
            || "chat-subagent-view-body".to_string(),
        );
        let panel = div()
            .h_full()
            .w(px(wide))
            .flex_none()
            .flex()
            .flex_col()
            .overflow_hidden()
            .elevated(&theme, design::SHEET)
            .p_0()
            .track_focus(&open.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.back_from_subagent_view(window, cx);
                    cx.stop_propagation();
                }
            }))
            // A press inside the panel is not a press on the scrim.
            .on_mouse_down(gpui_kit::MouseButton::Left, |_: &gpui_kit::MouseDownEvent, _, cx| cx.stop_propagation())
            .child(named(header, move || child_probe))
            .child(rule)
            .child(body);
        Some(
            named(
                div()
                    .id("chat-subagent-view")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .p(px(S2))
                    .flex()
                    .justify_end()
                    .bg(theme.scrim)
                    .on_mouse_down(
                        gpui_kit::MouseButton::Left,
                        cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| {
                            this.close_subagent_view(window, cx);
                        }),
                    )
                    .child(crate::controls::arrive(panel, "chat-subagent-view-arrive")),
                || LAYER.to_string(),
            )
            .into_any_element(),
        )
    }
}
