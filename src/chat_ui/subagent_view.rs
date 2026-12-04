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
    key: String,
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
struct Face {
    title: String,
    model: Option<String>,
    phase: Phase,
    says: String,
    took: Option<String>,
    /// The id and the kind of agent where the helper can be stopped from here.
    stop: Option<(String, String)>,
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
    theme: Theme,
    mono: SharedString,
    /// The one line that says why there are no words, where the agent sends none.
    note: Option<String>,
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
            .children(note)
            .children(facts)
            .children(steps)
            .into_any_element()
    }
}

impl ChatView {
    /// Opens the side view of the helper whose card has the call `key` (or, for a helper that only the roster tells of, its id): the card of the chip is put away, the Thread keeps its place
    /// under the panel, and the keyboard goes to the panel so that Escape is its own. The words of a helper whose agent keeps them in a file are asked for, once.
    pub(crate) fn open_subagent_view(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        self.foot_close(cx);
        // Opening it is reading it: a card that ended is no longer unread.
        self.flipped.insert(format!("subagent-seen-{key}"));
        self.ask_for_words(&key, cx);
        let focus = cx.focus_handle();
        let (view, body_key) = (cx.entity().downgrade(), key.clone());
        let content = Rc::new(std::cell::Cell::new(0.0));
        let height = content.clone();
        let body = cx.new(|_| Body { view, key: body_key, height });
        self.subs.open = Some(Opened { key, focus: focus.clone(), scroll: ScrollHandle::new(), body, seen: std::cell::Cell::new(0.0), following: std::cell::Cell::new(true), content, from_list: false });
        // The keyboard goes to the panel when the press that opened it is over: the row that was pressed has taken it for itself as the press began.
        cx.defer_in(window, move |_, window, cx| window.focus(&focus, cx));
        cx.notify();
    }

    /// Opens the side view of a row of the list: the list is put away for it, and `Back` brings it again, so that the next helper is one press away.
    pub(super) fn open_subagent_view_from_list(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_subagent_view(key, window, cx);
        if let Some(open) = self.subs.open.as_mut() {
            open.from_list = true;
        }
    }

    /// `Back`: the panel is put away, and the list it was opened from stands again where it was. A panel that was opened from a card of the Thread has no list to go back to.
    pub(super) fn back_from_subagent_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let from_list = self.subs.open.as_ref().is_some_and(|open| open.from_list);
        if self.close_subagent_view(window, cx) && from_list {
            self.foot_toggle(foot_row::Slot::Chip(foot_row::Kind::Agents), cx);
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
            let Some((ix, Item::Tool(tool))) = log.items.iter().enumerate().find(|(_, item)| matches!(item, Item::Tool(tool) if tool.id == key)) else { return };
            let state = self.tree.state(&log.items, ix);
            card::read_card(self, tool, ix, state, cx).filter(|read| read.transcript).map(|read| (read.sub, tool.id.clone()))
        };
        if let Some((id, card)) = ask {
            self.read_helper(id, card, cx);
        }
    }

    /// The place of the card of the helper at `key` among the Thread's items, and the call itself.
    fn card_of<'a>(&self, log: &'a crate::chat::ChatLog, key: &str) -> Option<(usize, &'a Tool)> {
        log.items.iter().enumerate().find_map(|(ix, item)| match item {
            Item::Tool(tool) if tool.id == key => Some((ix, tool)),
            _ => None,
        })
    }

    /// The header of the panel for the helper at `key`: what the list says of it (so that the row and the panel never differ), else, for a card that the list does not hold (what a
    /// session told again, a call that began others), what the card says.
    fn view_face(&self, key: &str, cx: &App) -> Option<Face> {
        if let Some(entry) = self.sub_entries(cx).into_iter().find(|entry| entry.key == key) {
            let says = standing_words(entry.phase, &entry.says);
            return Some(Face { title: entry.title.clone(), model: entry.model.clone(), phase: entry.phase, says, took: entry.took.clone(), stop: entry.stop.then(|| (entry.sub.clone(), entry.agent.clone())) });
        }
        let log = self.terminal.read(cx).chat()?;
        let (ix, tool) = self.card_of(log, key)?;
        let state = self.tree.state(&log.items, ix);
        let read = card::read_card(self, tool, ix, state, cx)?;
        let says = standing_words(read.phase, &read.status.words);
        Some(Face {
            title: read.title,
            model: read.model.map(|line| line.label),
            phase: read.phase,
            says,
            took: self.took.get(&ix).map(|took| crate::elapsed::took(took.how_long())),
            stop: read.stop.then(|| (read.sub, tool.agent.clone().unwrap_or_else(|| "subagent".to_string()))),
        })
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
            // The agent that keeps no words for a helper (and has nothing to read them from) says so, once, over the steps that there are.
            let note = (!rich::has_words(&log.items, all_steps) && !log.can_steer_subagents && !log.reads_helpers).then(|| words::steps_only(&log.who));
            return Some(Parts { theme, mono, note, facts: read.facts, card: Some(Steps { ix, state, steps, cut, lines: read.lines, family: read.family }) });
        }
        // A helper that only the roster tells of: what the roster says, and that nothing else is sent.
        let metrics = log.subagents.iter().find(|sub| sub.id == key).and_then(rich::subagent_metrics);
        Some(Parts { theme, mono, note: Some(words::roster_only().to_string()), facts: metrics, card: None })
    }

    /// The panel over the Thread while a helper is open in it: a scrim that holds the pointer and puts the panel away when it is pressed, and at the right the panel: `Back` at its left
    /// top and the helper's `Stop` at its right where there is one, the title, one line of how it stands, and what it said and did under a hairline.
    pub(super) fn subagent_view_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.subs.open.as_ref()?;
        let theme = self.theme;
        // The helper is gone from the Thread (the Thread was cut back, or a session was swapped): there is nothing to show, and the panel is no panel.
        let face = self.view_face(&open.key, cx)?;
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
                .hover(move |style| style.bg(wash).text_color(theme.text))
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
        let top = div().w_full().min_w_0().flex().items_center().justify_between().child(back).children(stop_button);
        let title = named(
            div().w_full().min_w_0().text_size(px(THREAD_ROW)).text_color(theme.text).font_weight(FontWeight::MEDIUM).child(SharedString::from(face.title.clone())),
            || "chat-subagent-view-title".to_string(),
        );
        // How it stands, in one quiet line: the model, how it stands in words, and how long.
        let waits = face.phase == Phase::Waiting;
        let mut meta = div().w_full().min_w_0().flex().items_center().flex_wrap().gap_x(px(S2)).text_size(px(THREAD_META)).text_color(dim(theme));
        if let Some(model) = &face.model {
            meta = meta.child(SharedString::from(model.clone()));
        }
        if waits {
            meta = meta.child(div().text_color(legible(theme.warn, theme)).child(tr!("Needs you")));
        }
        // `Needs you` is the whole of what a subagent that waits says; its other word for it (`Waiting for approval`) would say it twice.
        if !face.says.is_empty() && !waits {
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
                if event.keystroke.key == "escape" && this.close_subagent_view(window, cx) {
                    cx.stop_propagation();
                }
            }))
            // A press inside the panel is not a press on the scrim.
            .on_mouse_down(gpui_kit::MouseButton::Left, |_: &gpui_kit::MouseDownEvent, _, cx| cx.stop_propagation())
            .child(header)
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
