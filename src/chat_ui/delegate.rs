//! Work that the assistant of this Thread would hand to another agent, shown over the field before anything is started. The card is the one of a switch to another agent
//! (`handoff_preview`) in its parts: who does the work and where, what it may do, and one row for each thing that goes along (the words of the task, each passage, each file), with the way to
//! leave one out. Nothing goes until the person presses `Hand over`; `Later` puts the card away and the offer stays asked for, and `Decline` takes it back.
//!
//! The window tells the Thread what is offered (`Delegation`, a copy: it is made again from the records at each look) and hears what was pressed (`ChatEvent::Delegate`). The Thread holds nothing
//! of the work itself, only which card is open and which were put away. A yes that was just given asks, on a card of its own and never together with the yes, whether the same kind of handoff
//! may be made again without asking (`Keep`). What was put away with `Later` and the rules that stand are listed in the card of the agents (`delegate_tray`), each with its way back.

use super::family_bar::word_button;
use super::merge_proof_card::{Badge, MergeProofCard, Origin, Receipt, ShipState};
use crate::assistant_tasks::ship::Press;
use crate::widgets;
use super::foot_card::{FootCard, Sign, Way};
use super::thread_card::{self, Row, Seat};
use super::*;
use crate::agent_row;
use crate::controls;
use crate::design::card as anatomy;
use crate::mark::Status;
use crate::rail::Look;
use gpui_kit::RenderOnce;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Keep the actions within reach while reading a long task.
const DETAIL_HEIGHT: f32 = 128.0;

/// How wide the excerpt of a part may be in its row before it is cut with an ellipsis.
const EXCERPT_MOST: f32 = 240.0;

/// What a row of the card keeps for its name and its margins before the figures take the rest, and the least that the figures keep.
const NAME_ROOM: f32 = 190.0;
const MIN_FIGURE: f32 = 70.0;

/// How the Thread asks the window what its assistant has offered to hand over from here: nothing where nothing was given.
pub type Source = Rc<dyn Fn(&App) -> Rc<Delegation>>;

/// What the window tells a Thread of the handoffs of its assistant.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Delegation {
    peers: Vec<Peer>,
    /// What waits for a person's yes, oldest first.
    pub offers: Vec<Offer>,
    /// A yes that was just given and may be kept as a standing rule, if the person wants it to be.
    pub keep: Option<Keep>,
    /// The standing rules of this Thread's assistant that hold now, each of which the person can take back.
    pub rules: Vec<Rule>,
    /// The questions that the Threads of the tasks that this Thread handed out wait for a person to answer, each with a key that is the same for as long as the question waits and the words that a
    /// spoken conversation with this Thread says of it (`Workspace::voice_helper_news`). The Thread draws none of it: the question is answered in the Thread of the task.
    pub asked: Vec<(u64, String)>,
}

#[derive(Clone, Debug, PartialEq)]
struct Peer {
    op: String,
    name: String,
    scope: String,
    phase: crate::assistant_tasks::phase::Phase,
    done: bool,
    agent: String,
    changed: u64,
    step: Option<String>,
    started: u64,
}

fn short_line(text: &str, words: usize) -> String {
    let line = text.split_whitespace().take(words).collect::<Vec<_>>().join(" ");
    crate::graphemes::head(&line, 160).to_owned()
}

impl Peer {
    fn finished(&self) -> bool {
        self.phase.is_ended() && self.done
    }

    fn stoppable(&self) -> bool {
        use crate::assistant_tasks::phase::Phase;
        matches!(self.phase, Phase::Running | Phase::NeedsAnswer)
    }

    fn status(&self) -> (Status, String) {
        use crate::assistant_tasks::phase::Phase;
        let step = self.step.as_deref().filter(|s| !s.is_empty());
        match self.phase {
            Phase::Running => (Status::Working, short_line(step.unwrap_or(tr!("Running")), 10)),
            Phase::NeedsAnswer => (Status::Needs, tr!("Waiting for your answer").to_owned()),
            Phase::Ended if self.done => (Status::Unseen, tr!("Done").to_owned()),
            Phase::Ended | Phase::Interrupted => {
                let state = if self.phase.is_ended() { tr!("Failed") } else { tr!("Interrupted") };
                (Status::Failed, step.map_or_else(|| state.to_owned(), |step| format!("{state} · {}", short_line(step, 8))))
            }
            Phase::Uncertain => (Status::Needs, tr!("Status unavailable").to_owned()),
            _ => (Status::Needs, tr!("Waiting").to_owned()),
        }
    }
}

impl Delegation {
    pub(crate) fn add_peer(&mut self, task: &crate::assistant_tasks::record::Operation, name: &str, scope: &str) {
        self.peers.push(Peer { op: task.id.to_string(), name: crate::report::redact(name), scope: scope.to_owned(),
            phase: task.phase, done: task.outcome == Some(crate::assistant_tasks::phase::Outcome::Done),
            agent: task.executor.agent.clone(), changed: task.changed,
            step: task.note.as_deref().map(|note| crate::report::redact(note)),
            started: task.child.as_ref().map_or_else(|| task.start.as_ref().map_or(0, |start| start.at), |child| child.started),
        });
    }

    fn roster(&self, hidden: &BTreeSet<String>) -> (Vec<&Peer>, Vec<&Peer>) {
        let mut visible = self.peers.iter().filter(|peer| !hidden.contains(&peer.op)).collect::<Vec<_>>();
        visible.sort_by_key(|peer| (peer.phase.is_ended(), std::cmp::Reverse(peer.changed)));
        visible.into_iter().partition(|peer| !peer.finished())
    }

    /// Only the owner of the worker Thread can supply its live activity.
    pub(crate) fn set_peer_step(&mut self, op: &str, step: &str) {
        if let Some(peer) = self.peers.iter_mut().find(|peer| peer.op == op && peer.stoppable()) {
            peer.step = Some(short_line(&crate::report::redact(step), 10));
        }
    }

    pub(crate) fn has_peer(&self, op: &str) -> bool {
        self.peers.iter().any(|peer| peer.op == op)
    }
}

/// What kind of thing goes along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A passage of the Thread that the assistant picked out.
    Passage,
    /// A file or a folder of the project that is to be read.
    File,
}

/// One thing that goes along with the words of the task, and that the person may leave out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// What the window knows it by: it does not change while the offer is made again after a part was left out.
    pub id: String,
    pub kind: Kind,
    /// Where it is from (a passage) or what it is called (a file).
    pub label: String,
    /// The first words of it, and the rest of its lines for where the row is open.
    pub lines: Vec<String>,
    /// Whether it is left out now.
    pub out: bool,
}

/// How a decision of the assistant stands for this one task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// It does not go along. A person may add it, for this task only.
    Out,
    /// It goes along because a person chose it for this task, and may be taken back.
    Chosen,
    /// A required rule stays on the task even after the last optional decision is left out.
    Rule,
}

/// A decision that the assistant kept, as the card lists it: one that goes along with this task as the preview says, or one that could go along and does not. None goes along unless a person added it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// What the assistant's decisions know it by: it does not change while the offer is made again.
    pub id: String,
    /// A rule that must be kept, and not a note.
    pub rule: bool,
    /// The revision of the decision that these words are of: adding it says which words were looked at, and a decision that is another revision by then is not the one that was added.
    pub revision: u64,
    /// Its words, on one line, as they would go.
    pub text: String,
    /// The name of the Thread it was written in, where that is known.
    pub from: Option<String>,
    /// None when the saved revision can no longer be traced.
    pub project_only: Option<bool>,
    /// The saved preview no longer matches an available decision.
    pub stale: bool,
    pub stand: Stand,
}

/// One preview that waits for a yes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    /// What the card is known by while the person decides: it holds from one preview of a handoff to the next one that is made after something was left out.
    pub key: String,
    /// The task and the digest of the preview, which `Hand to ...` says yes to.
    pub op: String,
    pub digest: String,
    pub title: String,
    /// The assistant that is answerable for the work, and the agent that does it with its model.
    pub recipient: String,
    pub agent: String,
    pub model: Option<String>,
    /// The Computer it runs on, where that is not this one.
    pub computer: Option<String>,
    pub project: String,
    /// Whether the work may change files (in a Worktree of its own) and not only read.
    pub edits: bool,
    /// The agent's own name for how it is held to that (its mode).
    pub mode: Option<String>,
    /// The words of the task, one line each.
    pub statement: Vec<String>,
    pub pieces: Vec<Piece>,
    /// A local suggestion only. Inclusion rebuilds the preview as a real passage.
    pub personality: Option<Piece>,
    /// The decisions of the assistant that go along (those that a person added for this task, and the rules that come with them) and those that could, none of them listed twice. Empty where the
    /// assistant has none that it may offer: then no memory is in question and the card says that none goes along.
    pub notes: Vec<Note>,
    pub(crate) topics: Vec<crate::assistant_memory::context::topics::Topic>,
    /// What was asked to go along and cannot: what it was, and why.
    pub left_out: Vec<(String, String)>,
    /// Why the card says other things than the one that was pressed: something changed in between.
    pub notice: Option<String>,
    /// Whether the request was spoken: only this card's press hands it over, whatever a rule says.
    pub spoken: bool,
}

/// A yes that was given, and the rule that it could become.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keep {
    pub grant: String,
    pub recipient: String,
    pub agent: String,
    pub project: String,
    pub edits: bool,
    /// How many times, and for how many days, the rule would hold.
    pub uses: u32,
    pub days: u32,
}

/// A standing rule as the card of the agents lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: String,
    /// Who may hand work to whom, and where.
    pub name: String,
    /// What it still holds: the uses that are left, and for how long.
    pub left: String,
}

/// What a press on the card asks of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    OpenPeer { op: String },
    /// `Hand over` on the preview of the task `op` whose digest is `digest`.
    Approve { key: String, op: String, digest: String },
    /// `Decline`: the preview is said no to and the task is taken back.
    Decline { key: String, op: String },
    /// A part was left out (`out`) or put back: the window makes the preview again from what is chosen.
    Choose { key: String, piece: String, out: bool },
    /// `Allow` on the card of a standing rule, for the yes with this id.
    Keep { grant: String },
    /// `Take back` on a standing rule that is listed in the card of the agents.
    Revoke { rule: String },
    /// A decision of the assistant was added to what goes along with this task (`add`) or taken back from it: the window makes the preview again from what is chosen, and a person says yes to that one.
    Note { key: String, id: String, revision: u64, add: bool },
    Topic { op: String, snapshot: String, add: bool },
    SkipKeep { grant: String },
}

/// Which card stands over the field now, as the last frame drew it: what Escape puts away.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Up {
    Offer(String),
    Keep(String),
}

/// What the Thread holds of the cards: which are open, which were put away and which were pressed and wait for the window.
#[derive(Default)]
pub(super) struct State {
    source: Option<Source>,
    hidden_peers: BTreeSet<String>,
    peer_timer: bool,
    show_done: bool,
    stop_peer: Option<Rc<dyn Fn(&str, &mut Window, &mut App)>>,
    review_open: Option<u64>,
    shipping: Option<Shipping>,
    conflicts: Option<Conflicts>,
    activation: Option<gpui_kit::Subscription>,
    active: bool,
    due: bool,
    generation: u64,
    /// The cards whose parts are shown.
    wide: BTreeSet<String>,
    /// The parts that are open under their rows.
    read: BTreeSet<String>,
    /// The cards that were put away with `Later`.
    later: BTreeSet<String>,
    review: Option<(String, String)>,
    /// The cards that were pressed and whose answer is waited for, with the task that the press was on: a card that the window makes again for the same request (its part was left out, or what it showed
    /// had changed) keeps its key and has a task of its own, and it is not the card that was pressed.
    busy: BTreeMap<String, String>,
    /// The cards of a standing rule that were said no to or yes to.
    kept: BTreeSet<String>,
    /// The card that the last frame drew over the field.
    up: Option<Up>,
    /// How tall that card was where the last frame drew it: the room that the tray of a chip leaves under itself (`delegate_room`), so that the two are never one over the other.
    room: Rc<Cell<f32>>,
}

impl ChatView {
    /// Gives the Thread the window's answer to what its assistant offers to hand over.
    pub fn set_delegate_source(&mut self, source: Source) {
        self.delegate.source = Some(source);
    }

    /// What is offered now, as the window tells it.
    fn delegation(&self, cx: &App) -> Rc<Delegation> {
        let mut view = self.delegate.source.as_ref().map(|source| source(cx)).unwrap_or_default();
        if let Some((key, op)) = &self.delegate.review
            && let Some(at) = view.offers.iter().position(|offer| &offer.key == key && &offer.op == op)
            && at > 0
        {
            Rc::make_mut(&mut view).offers[..=at].rotate_right(1);
        }
        view
    }

    /// Bring back just this request, including after Later. The normal decision
    /// handlers still verify the key and operation of the visible preview.
    /// Workspace has already resolved the offer. Calling the source here
    /// would read Workspace during its own update.
    pub(crate) fn review_operation(&mut self, offer: &Offer, cx: &mut Context<Self>) {
        self.delegate.review = Some((offer.key.clone(), offer.op.clone()));
        self.delegate.later.remove(&offer.key);
        self.foot_close(cx);
        cx.notify();
    }

    /// Only a decision that would actually be drawn takes precedence over the assistant page.
    pub(super) fn delegate_pending(&self, cx: &App) -> bool {
        let view = self.delegation(cx);
        view.offers.iter().any(|offer| !self.delegate.later.contains(&offer.key))
            || view.keep.as_ref().is_some_and(|keep| !self.delegate.kept.contains(&keep.grant))
    }

    /// The card over the field, or none where none stands (a question of the agent's has the place, or one of the kinds that come first in `over_order` does). The tray of a chip stands over it
    /// and not over its words, so the box of the card is measured: the Thread is drawn again where that box changed, and where the card is gone.
    pub(super) fn delegate_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let was_up = self.delegate.room.get() > 0.0;
        let view = cx.entity().downgrade();
        let Some(card) = self.delegate_card(asking, cx) else {
            self.delegate.room.set(0.0);
            if was_up {
                cx.defer(move |cx| {
                    view.update(cx, |_, cx| cx.notify()).ok();
                });
            }
            return None;
        };
        let room = self.delegate.room.clone();
        Some(
            div()
                .w_full()
                .min_w_0()
                .child(card)
                .on_children_prepainted(move |boxes, _, cx| {
                    let high = boxes.first().map_or(0.0, |one| f32::from(one.size.height));
                    if (room.replace(high) - high).abs() > 0.5 {
                        let view = view.clone();
                        cx.defer(move |cx| {
                            view.update(cx, |_, cx| cx.notify()).ok();
                        });
                    }
                })
                .into_any_element(),
        )
    }

    /// How much room over the row the card of a hand-over has, as the last frame drew it: what a tray stands over, so that the helpers' card and this one are never one over the other.
    pub(super) fn delegate_room(&self, asking: bool) -> f32 {
        if asking { 0.0 } else { self.delegate.room.get() }
    }

    /// The sender and the worker can belong to different assistants. Only
    /// the workspace can resolve a peer operation to its current live pane.
    pub(crate) fn set_peer_stop(&mut self, stop: impl Fn(&str, &mut Window, &mut App) + 'static) {
        self.delegate.stop_peer = Some(Rc::new(stop));
    }

    fn peer_card(&self, at: usize, peer: &Peer, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let (status, words) = peer.status();
        // The original probes address the first visible worker. Each sibling
        // has its own probe and keeps its operation identity when reordered.
        let probe = |base: &str| if at == 0 { base.to_owned() } else { format!("{base}-{at}") };
        let group = SharedString::from(format!("peer-{}", peer.op));
        let id = |key: &str| SharedString::from(format!("{key}-{}", peer.op));
        let face = crate::mark::auto_logo(&peer.agent).map_or(widgets::Face::Glyph(assets::BOT), widgets::Face::Logo);
        let tile = crate::mark::tile_with(20.0, crate::mark::auto_rgb(&peer.agent), face, Some(status), theme,
            |size| widgets::spinner(size.across(), theme.working(), id("peer-running")));
        let op = peer.op.clone();
        let open = widgets::button(id("peer-open"), tr!("Open"), widgets::Kind::Quiet, theme)
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                view.delegate_act(Act::OpenPeer { op: op.clone() }, cx);
            }));
        let mut ways = div().id(id("peer-ways")).flex_none().flex().items_center().opacity(0.0)
            .group_hover(group.clone(), |style| style.opacity(1.0)).in_focus(|style| style.opacity(1.0))
            .child(named(open, || probe("peer-open")));
        if peer.stoppable() && let Some(stop) = self.delegate.stop_peer.clone() {
            let op = peer.op.clone();
            let started = peer.started;
            let button = widgets::button(id("peer-stop"), tr!("Stop"), widgets::Kind::Quiet, theme)
                .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if view.delegation(cx).peers.iter().any(|p| p.op == op && p.started == started && p.stoppable()) {
                        stop(&op, window, cx);
                    }
                }));
            ways = ways.child(named(button, || probe("peer-stop")));
        }
        let op = peer.op.clone();
        let dismiss = widgets::button(id("peer-dismiss"), tr!("Hide"), widgets::Kind::Quiet, theme)
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                view.delegate.hidden_peers.insert(op.clone());
                cx.notify();
            }));
        let elapsed = (peer.started != 0).then(|| {
            let now = if peer.phase.is_ended() { peer.changed } else { super::running_card::now_secs() };
            div().flex_none().text_color(theme.text_faint).child(super::running_card::how_long(now, peer.started))
        });
        let title = if peer.scope.is_empty() { peer.name.clone() } else { format!("{} · {}", peer.name, peer.scope) };
        let row = div().id(id("delegate-peer")).group(group).w_full().min_w_0().flex_none().flex().items_center()
            .px(px(anatomy::PAD)).py(px(design::XS)).gap(px(anatomy::GAP)).text_size(px(THREAD_META)).text_color(theme.text)
            .tooltip(widgets::tip_with(peer.name.clone(), peer.scope.clone(), theme))
            .child(tile)
            .child(div().flex_1().min_w_0().flex().flex_col()
                .child(div().truncate().font_weight(crate::theme::medium()).child(short_line(&title, 10)))
                .child(div().truncate().text_color(status.word_colour(theme)).child(words)))
            .children(elapsed).child(ways.child(named(dismiss, || probe("peer-dismiss"))));
        named(row, || probe("delegate-peer")).into_any_element()
    }

    fn peer_roster(&mut self, view: &Delegation, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (active, done) = view.roster(&self.delegate.hidden_peers);
        if done.is_empty() { self.delegate.show_done = false; }
        if active.is_empty() && done.is_empty() { return None }
        if !self.delegate.peer_timer && active.iter().any(|peer| !peer.phase.is_ended()) {
            self.delegate.peer_timer = true;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                this.update(cx, |view, cx| {
                    view.delegate.peer_timer = false;
                    cx.notify();
                }).ok();
            }).detach();
        }
        let first_done = active.len();
        let mut rows = div().id("delegate-roster").w_full().min_w_0().flex().flex_col().max_h(px(DETAIL_HEIGHT))
            .overflow_y_scroll().children(active.into_iter().enumerate().map(|(at, peer)| self.peer_card(at, peer, cx)));
        if !done.is_empty() {
            let count = tr_f!("{n} done", n = done.len());
            let arrow = if self.delegate.show_done { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT };
            let toggle = div().id("peer-done").tab_index(0).cursor_pointer().flex_none().flex().items_center()
                .px(px(anatomy::PAD)).gap(px(anatomy::GAP)).text_size(px(THREAD_META)).text_color(dim(self.theme))
                .child(count).child(glyph(arrow, controls::ICON_SMALL, dim(self.theme)))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.delegate.show_done = !this.delegate.show_done;
                    cx.notify();
                }));
            rows = rows.child(named(toggle, || "peer-done".into()));
            if self.delegate.show_done {
                rows = rows.children(done.into_iter().enumerate().map(|(at, peer)| self.peer_card(first_done + at, peer, cx)));
            }
        }
        Some(rows.into_any_element())
    }

    fn delegate_card(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-delegate");
        self.delegate.up = None;
        if asking {
            return None;
        }
        let view = self.delegation(cx);
        if let Some((key, op)) = &self.delegate.review
            && !view.offers.iter().any(|offer| &offer.key == key && &offer.op == op)
        {
            self.delegate.review = None;
        }
        // What was answered is no longer waited for once the window says other things than before (a new preview, or none).
        self.delegate.busy.retain(|key, op| view.offers.iter().any(|offer| offer.key == *key && offer.op == *op));
        if let Some(offer) = view.offers.iter().find(|offer| !self.delegate.later.contains(&offer.key)) {
            self.delegate.up = Some(Up::Offer(offer.key.clone()));
            return Some(self.offer_card(offer, cx));
        }
        let Some(keep) = view.keep.as_ref().filter(|keep| !self.delegate.kept.contains(&keep.grant)) else {
            let roster = self.peer_roster(&view, cx);
            let proof = self.report_shipping(cx);
            return match (roster, proof) {
                (Some(roster), Some(proof)) => Some(div().w_full().min_w_0().flex().flex_col().child(roster).child(proof).into_any_element()),
                (roster, proof) => roster.or(proof),
            };
        };
        self.delegate.up = Some(Up::Keep(keep.grant.clone()));
        Some(self.keep_card(keep, cx))
    }

    /// Escape, with a card up: an offer is put away and stays asked for (the card of the agents lists it), and the question of a rule is let go. False where none is up.
    pub(crate) fn delegate_escape(&mut self, cx: &mut Context<Self>) -> bool {
        match self.delegate.up.take() {
            Some(Up::Offer(key)) => {
                self.delegate.review = None;
                self.delegate.later.insert(key);
            }
            Some(Up::Keep(grant)) => {
                cx.emit(ChatEvent::Delegate(Act::SkipKeep { grant: grant.clone() }));
                self.delegate.kept.insert(grant);
            }
            None => return false,
        }
        cx.notify();
        true
    }

    /// The cards that were put away come back: asked for by the person (`Show` in the card of the agents).
    fn delegate_review(&mut self, cx: &mut Context<Self>) {
        self.delegate.later.clear();
        cx.notify();
    }

    fn delegate_toggle(&mut self, key: &str, cx: &mut Context<Self>) {
        if !self.delegate.wide.remove(key) {
            self.delegate.wide.insert(key.to_string());
        }
        forget_named("chat-delegate");
        cx.notify();
    }

    fn delegate_toggle_part(&mut self, piece: &str, cx: &mut Context<Self>) {
        if !self.delegate.read.remove(piece) {
            self.delegate.read.insert(piece.to_string());
        }
        cx.notify();
    }

    fn delegate_act(&mut self, act: Act, cx: &mut Context<Self>) {
        match &act {
            Act::Approve { key, op, .. } | Act::Decline { key, op } => {
                // A click can arrive after the preview changed or while the first answer is pending.
                let current = self.delegation(cx);
                let visible = current.offers.iter().find(|offer| !self.delegate.later.contains(&offer.key));
                let Some(offer) = visible else { return };
                if offer.key != *key || offer.op != *op || self.delegate.busy.get(key) == Some(op) {
                    return;
                }
                if let Act::Approve { digest, .. } = &act {
                    if offer.digest != *digest {
                        cx.notify();
                        return;
                    }
                }
                self.delegate.busy.insert(key.clone(), op.clone());
            }
            Act::Keep { grant } | Act::SkipKeep { grant } => {
                self.delegate.kept.insert(grant.clone());
            }
            Act::OpenPeer { .. } | Act::Choose { .. } | Act::Revoke { .. } | Act::Note { .. } | Act::Topic { .. } => {}
        }
        cx.emit(ChatEvent::Delegate(act));
        cx.notify();
    }

    /// The card of a standing rule is said no to.
    fn delegate_keep_no(&mut self, grant: &str, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::Delegate(Act::SkipKeep { grant: grant.to_string() }));
        self.delegate.kept.insert(grant.to_string());
        cx.notify();
    }

    fn offer_card(&mut self, offer: &Offer, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let wide = self.delegate.wide.contains(&offer.key);
        let busy = self.delegate.busy.get(&offer.key) == Some(&offer.op);
        let name = offer.agent.clone();
        let said = offer_words(offer);
        // Where it runs and with which model, in names only.
        let note = [Some(offer.project.clone()), offer.computer.clone(), offer.model.clone()].into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
        let warn = offer.notice.is_some() || offer.notes.iter().any(|note| note.stale);
        let sign = if warn { Sign::Warn } else { Sign::Dot };
        let (key, op, digest) = (offer.key.clone(), offer.op.clone(), offer.digest.clone());
        let go = {
            let way = Way::new(
                "chat-delegate-go",
                if busy { tr_f!("Handing to {name}\u{2026}", name = name) } else { tr!("Hand over").to_string() },
                cx.listener(move |this, _: &ClickEvent, _, cx| this.delegate_act(Act::Approve { key: key.clone(), op: op.clone(), digest: digest.clone() }, cx)),
            )
            .main();
            if busy { way.waiting() } else { way }
        };
        let details = {
            let key = offer.key.clone();
            Way::new(
                "chat-delegate-details",
                if wide { tr!("Less") } else { tr!("Details") },
                cx.listener(move |this, _: &ClickEvent, _, cx| this.delegate_toggle(&key, cx)),
            )
        };
        let later = {
            let key = offer.key.clone();
            Way::new(
                "chat-delegate-later",
                tr!("Later"),
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.delegate.review = None;
                    this.delegate.later.insert(key.clone());
                    cx.notify();
                }),
            )
        };
        let ways = if busy { vec![details, go] } else { vec![details, later, go] };
        let mut card = FootCard::new(theme, "chat-delegate", sign, tr_f!("Hand to {name}?", name = name)).said(said.join(" ")).said_warns(warn);
        if !note.is_empty() {
            card = card.note(note);
        }
        if wide {
            let mut rows = self.offer_rows(offer, theme, cx);
            if !busy {
                let (key, op) = (offer.key.clone(), offer.op.clone());
                let decline = thread_card::action(("chat-delegate-no", 0), "chat-delegate-no", tr!("Decline"), theme.danger)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.delegate_act(Act::Decline { key: key.clone(), op: op.clone() }, cx);
                    }));
                rows.push(Row::new(("chat-delegate-decline", 0)).shown([named(decline, || "chat-delegate-no".into()).into_any_element()]));
            }
            card = card.rows(rows);
        }
        card.ways(ways).width(self.foot_width()).element()
    }

    /// What goes, one row for each thing: the words of the task, each passage and file with the way to leave it out, where it runs, whether any memory goes along and the decisions that could with the
    /// way to add each, and what could not go along.
    fn offer_rows(&self, offer: &Offer, theme: Theme, cx: &mut Context<Self>) -> Vec<Row> {
        // What a row's figures may take: what the card has over the longest name and its margins, so that in a narrow card the name is not the part that is cut.
        let room = (self.foot_width() - NAME_ROOM).clamp(MIN_FIGURE, EXCERPT_MOST);
        let mut rows = Vec::new();
        let words_id = format!("{}-words", offer.key);
        let open = !self.delegate.read.contains(&words_id);
        rows.push(self.delegate_row(0, tr!("Task"), if open { tr!("Less").to_string() } else { offer.statement.first().cloned().unwrap_or_default() }, &offer.statement, false, open, &words_id, "chat-delegate-part-task", room, theme, cx));
        for (at, piece) in offer.pieces.iter().chain(offer.personality.iter()).enumerate() {
            let name = match piece.kind {
                Kind::Passage if piece.id.starts_with("persona-") => tr!("Assistant personality").to_string(),
                Kind::Passage => tr_f!("Passage \u{b7} {from}", from = piece.label),
                Kind::File => tr_f!("File \u{b7} {path}", path = piece.label),
            };
            // A source label is supplied by the bot. Show the actual text on
            // review, even if a different proposal used the same piece id.
            let part = format!("{}-piece-{}", offer.key, piece.id);
            let open = (piece.kind == Kind::Passage && !piece.out) != self.delegate.read.contains(&part);
            let probe = format!("chat-delegate-part-{}", piece.id);
            let excerpt = if open { tr!("Less").to_string() } else { piece.lines.first().cloned().unwrap_or_default() };
            let mut row = self.delegate_row(at + 1, name, excerpt, &piece.lines, piece.out, open, &part, &probe, room, theme, cx);
            let ways = PieceWays {
                n: at + 1,
                group: SharedString::from(format!("delegate-part-{}-row", at + 1)),
                row_stop: self.stop_handle(&probe, cx),
                key: offer.key.clone(),
                piece: piece.id.clone(),
                revision: 0,
                out: piece.out,
                target: None,
                theme,
                view: cx.entity().downgrade(),
            };
            row = row.over([ways.into_any_element()]);
            rows.push(row);
        }
        let first = rows.len();
        let place = match &offer.computer {
            Some(computer) => tr_f!("{agent} on {computer}, in {project}", agent = offer.agent, computer = computer, project = offer.project),
            None => tr_f!("{agent} on this Computer, in {project}", agent = offer.agent, project = offer.project),
        };
        let place_id = format!("{}-place", offer.key);
        let place_open = self.delegate.read.contains(&place_id);
        let place_lines = [place.clone(), rights_words(offer)];
        let place = self.delegate_row(first, tr!("Does the work"), place, &place_lines, false, place_open, &place_id, "chat-delegate-part-where", room, theme, cx);
        rows.push(place.quiet().name_mark("chat-delegate-name-where"));
        // Memory goes along only where a person added it for this task: the row says how many do, as the words under the head do, and under it stand the decisions that could, each with the way to add it
        // or to take it back.
        let carried = offer.notes.iter().filter(|note| note.stand != Stand::Out).count();
        let count = if offer.notes.iter().any(|note| note.stale) { tr!("Changed").to_string() } else { memory_figure(carried) };
        let mut memory = Row::new(("delegate-part", first + 1)).name(tr!("Memory")).figures(figure_words(count, theme, room)).mark("chat-delegate-part-memory").name_mark("chat-delegate-name-memory");
        if carried == 0 {
            memory = memory.quiet();
        }
        rows.push(memory);
        for (at, topic) in offer.topics.iter().enumerate() {
            let lines: Vec<_> = topic.members.iter().filter_map(|(id, revision)| {
                offer.notes.iter().find(|note| &note.id == id && note.revision == *revision && !note.stale)
            }).collect();
            if lines.len() != topic.members.len() {
                continue;
            }
            let add = lines.iter().any(|note| note.stand == Stand::Out);
            let texts: Vec<_> = lines.iter().map(|note| note.text.clone()).collect();
            let probe = format!("chat-delegate-topic-{at}");
            let open = self.delegate.read.contains(&topic.key);
            let label = tr_f!("Topic · {name}", name = topic.name.clone());
            let mut row = self.delegate_row(first + 2 + at, label, memory_figure(texts.len()), &texts, false, open,
                &topic.key, &probe, room, theme, cx);
            let n = first + 2 + at;
            let ways = PieceWays {
                n,
                group: SharedString::from(format!("delegate-part-{n}-row")),
                row_stop: self.stop_handle(&probe, cx),
                key: offer.op.clone(),
                piece: topic.key.clone(),
                revision: 0,
                out: add,
                target: Some(MemoryTarget::Topic(at)),
                theme,
                view: cx.entity().downgrade(),
            };
            row = row.over([ways.into_any_element()]);
            rows.push(row);
        }
        let first = first + offer.topics.len();
        for (at, note) in offer.notes.iter().enumerate() {
            let id = format!("{}-note-{}", offer.key, note.id);
            let open = self.delegate.read.contains(&id);
            rows.push(self.note_row(first + 2 + at, &offer.key, note, &id, open, room, theme, cx));
        }
        let first = first + offer.notes.len();
        for (at, (what, why)) in offer.left_out.iter().enumerate() {
            let id = format!("{}-excluded-{at}", offer.key);
            let probe = format!("chat-delegate-part-left-{at}");
            let open = self.delegate.read.contains(&id);
            let lines = [what.clone(), why.clone()];
            let line = self.delegate_row(first + 2 + at, tr_f!("Not sent \u{b7} {what}", what = what), why.clone(), &lines, false, open, &id, &probe, room, theme, cx);
            rows.push(line.quiet());
        }
        rows
    }

    #[allow(clippy::too_many_arguments)]
    fn delegate_row(&self, n: usize, name: impl Into<SharedString>, excerpt: String, lines: &[String], out: bool, open: bool, id: &str, probe: &str, room: f32, theme: Theme, cx: &mut Context<Self>) -> Row {
        let ink = if out { theme.text_faint } else { theme.text_dim };
        let words = if out { tr!("Left out").to_string() } else { String::new() };
        let figures = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(S2))
            .child(div().min_w_0().max_w(px(room)).truncate().text_size(px(thread_card::FIGURE)).text_color(theme.text_faint).child(SharedString::from(excerpt)))
            .child(div().flex_none().text_size(px(thread_card::FIGURE)).text_color(ink).child(SharedString::from(words)));
        let stop_name = probe.to_string();
        let part = id.to_string();
        let mut row = Row::new(("delegate-part", n))
            .name(name)
            .figures(figures)
            .lit(open)
            .press(cx.listener(move |this, _: &ClickEvent, _, cx| this.delegate_toggle_part(&part, cx)))
            .stop(self.stop_handle(&stop_name, cx), stop_name.clone())
            .mark(stop_name);
        if out {
            row = row.quiet();
        }
        if open {
            let body = div().w_full().min_w_0().flex().flex_col().gap(px(2.0)).pl(px(thread_card::SIDE + thread_card::SIGN + thread_card::GAP)).pr(px(thread_card::SIDE)).pb(px(S1));
            let lines_name = format!("{probe}-lines");
            let body = body.id(SharedString::from(format!("delegate-text-{id}"))).max_h(px(DETAIL_HEIGHT)).overflow_y_scroll()
                .child(div().w_full().flex_none().text_size(px(thread_card::FIGURE)).text_color(theme.text).child(SharedString::from(lines.join("\n"))));
            row = row.under(named(body, move || lines_name));
        }
        row
    }

    /// One decision of the assistant under the row of memory: whether it is a rule or a note, a piece of what it says and how it stands for this task. A rule has the lock. Once added, a rule stays on this task.
    /// Opening a row shows the full text and its source.
    #[allow(clippy::too_many_arguments)]
    fn note_row(&self, n: usize, key: &str, note: &Note, id: &str, open: bool, room: f32, theme: Theme, cx: &mut Context<Self>) -> Row {
        let slug = crate::probe::slug(&note.id, || "note".to_string());
        let words = match (note.stale, note.stand, note.rule) {
            (true, _, _) => tr!("Changed"),
            (_, Stand::Out, true) => tr!("Required with memory"),
            (_, Stand::Out, false) => tr!("not sent"),
            (_, Stand::Rule, _) => tr!("Required"),
            (_, Stand::Chosen, _) => tr!("This task only"),
        };
        let excerpt = match &note.from {
            Some(title) => format!("{} · {}", tr_f!("From {title}", title = title), note.text),
            None => note.text.clone(),
        };
        let figures = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(S2))
            .child(div().min_w_0().max_w(px(room)).truncate().text_size(px(thread_card::FIGURE)).text_color(theme.text_faint).child(SharedString::from(excerpt)))
            .child(div().flex_none().text_size(px(thread_card::FIGURE)).text_color(dim(theme)).child(SharedString::from(words.to_string())));
        let stop_name = format!("chat-delegate-note-{slug}");
        let row_stop = self.stop_handle(&stop_name, cx);
        let sign = if note.rule { glyph(assets::LOCK, controls::ICON_SMALL, theme.text_dim).into_any_element() } else { div().into_any_element() };
        let part = id.to_string();
        let mut row = Row::new(("delegate-part", n))
            .sign(sign)
            .name(if note.rule { tr!("Rule to keep") } else { tr!("Remembered") })
            .figures(figures)
            .lit(open)
            .press(cx.listener(move |this, _: &ClickEvent, _, cx| this.delegate_toggle_part(&part, cx)))
            .stop(row_stop.clone(), stop_name.clone())
            .name_mark(format!("chat-delegate-name-note-{slug}"))
            .mark(stop_name);
        if note.stand == Stand::Out {
            row = row.quiet();
        }
        if !note.stale && note.stand != Stand::Rule {
            let ways = PieceWays {
                n,
                group: SharedString::from(format!("delegate-note-{n}-row")),
                row_stop,
                key: key.to_string(),
                piece: note.id.clone(),
                revision: note.revision,
                out: note.stand == Stand::Out,
                target: Some(MemoryTarget::Decision),
                theme,
                view: cx.entity().downgrade(),
            };
            row = row.over([ways.into_any_element()]);
        }
        if open {
            let mut body = div().w_full().min_w_0().flex().flex_col().gap(px(2.0)).pl(px(thread_card::SIDE + thread_card::SIGN + thread_card::GAP)).pr(px(thread_card::SIDE)).pb(px(S1));
            body = body.child(div().w_full().min_w_0().text_size(px(thread_card::FIGURE)).text_color(theme.text_dim).child(SharedString::from(note.text.clone())));
            if note.stand == Stand::Chosen && !note.stale {
                body = body.child(div().w_full().text_size(px(thread_card::FIGURE)).text_color(theme.text_dim).child(tr!("Leaving this out affects only this task.")));
            }
            let source = match (&note.from, note.project_only) {
                (_, None) => tr!("Source unavailable").to_string(),
                (Some(title), _) => tr_f!("From {title}", title = title),
                (None, _) => tr!("Assistant memory").to_string(),
            };
            let scope = match note.project_only {
                Some(true) => tr!("This Project"),
                Some(false) => tr!("All Projects"),
                None => tr!("Changed"),
            };
            body = body.child(div().w_full().min_w_0().text_size(px(thread_card::FIGURE)).text_color(theme.text_dim)
                .child(SharedString::from(format!("{source} · {scope} · {}", words))));
            if note.rule && !note.stale {
                body = body.child(div().w_full().text_size(px(thread_card::FIGURE)).text_color(theme.text_dim)
                    .child(tr!("Adding memory includes all required rules for this task. Removing notes keeps those rules.")));
            }
            let body = div().id(SharedString::from(format!("delegate-decision-{id}"))).w_full().max_h(px(DETAIL_HEIGHT)).overflow_y_scroll().child(body);
            let lines_name = format!("chat-delegate-note-{slug}-lines");
            row = row.under(named(body, move || lines_name));
        }
        row
    }

    /// The card that asks whether the handoff that was just given may be made again without asking.
    fn keep_card(&mut self, keep: &Keep, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let said = if keep.edits {
            tr_f!(
                "{name} may hand work to {agent} in {project} without asking: up to {uses} times, for {span}, and always in a Worktree of its own. Nothing is merged or published. You can take it back in the list of agents.",
                name = keep.recipient,
                agent = keep.agent,
                project = keep.project,
                uses = keep.uses,
                span = crate::elapsed::span(u64::from(keep.days) * 86_400)
            )
        } else {
            tr_f!(
                "{name} may hand reading work to {agent} in {project} without asking: up to {uses} times, for {span}. You can take it back in the list of agents.",
                name = keep.recipient,
                agent = keep.agent,
                project = keep.project,
                uses = keep.uses,
                span = crate::elapsed::span(u64::from(keep.days) * 86_400)
            )
        };
        let grant = keep.grant.clone();
        let yes = Way::new("chat-delegate-keep-yes", tr!("Allow"), cx.listener(move |this, _: &ClickEvent, _, cx| this.delegate_act(Act::Keep { grant: grant.clone() }, cx))).main();
        let grant = keep.grant.clone();
        let no = Way::new("chat-delegate-keep-no", tr!("Not now"), cx.listener(move |this, _: &ClickEvent, _, cx| this.delegate_keep_no(&grant, cx)));
        FootCard::new(theme, "chat-delegate-keep", Sign::Info, tr!("Hand work like this over without asking next time?")).said(said).ways([no, yes]).width(self.foot_width()).element()
    }

    /// How many handoffs were put away and wait for a yes, and how many standing rules there are: what the chip of the agents counts of them.
    pub(super) fn delegate_standing(&self, cx: &App) -> (usize, usize) {
        let view = self.delegation(cx);
        (view.offers.iter().filter(|offer| self.delegate.later.contains(&offer.key)).count(), view.rules.len())
    }

    /// What the card of the agents says of the handoffs of this Thread's assistant: each that was put away and waits for a yes, with the way back to its card, and each standing rule, with the
    /// way to take it back. The rows are the ones of the helpers under it (`agent_row`).
    pub(super) fn delegate_tray(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-delegate-tray");
        let view = self.delegation(cx);
        let waiting: Vec<&Offer> = view.offers.iter().filter(|offer| self.delegate.later.contains(&offer.key)).collect();
        if waiting.is_empty() && view.rules.is_empty() {
            return None;
        }
        let theme = self.theme;
        let room = self.foot_width() - 2.0 * anatomy::PAD;
        let me = cx.entity().downgrade();
        let mark = |icon: &'static str| div().w(px(agent_row::MARK)).flex_none().flex().items_center().justify_center().child(glyph(icon, controls::ICON, dim(theme)));
        let mut parts: Vec<AnyElement> = Vec::new();
        if !waiting.is_empty() {
            parts.push(tray_head(tr!("Waiting for your yes").to_string(), theme));
            let mut rows = Vec::new();
            for (at, offer) in waiting.iter().enumerate() {
                let look = Look::Waiting;
                let mut row = agent_row::Row::standing(tr_f!("\u{201c}{title}\u{201d}", title = offer.title), look, false);
                row.says = Some(format!("{} \u{b7} {}", offer.agent, offer.project));
                row.status = Status::of(look, false);
                row.dot = true;
                let view = me.clone();
                let show = word_button("chat-delegate-show", at as u32, tr!("Show"), theme.text, theme, move |_, cx| {
                    view.update(cx, |this, cx| {
                        this.delegate_review(cx);
                        this.foot_close(cx);
                    })
                    .ok();
                });
                rows.push(tray_row(&row, room, mark(assets::SEND), vec![show], ("chat-delegate-tray-line", at), format!("chat-delegate-tray-{at}"), theme));
            }
            parts.push(tray_list(rows));
        }
        if !view.rules.is_empty() {
            parts.push(tray_head(tr!("May hand over without asking").to_string(), theme));
            let mut rows = Vec::new();
            for (at, rule) in view.rules.iter().enumerate() {
                let (view, id) = (me.clone(), rule.id.clone());
                let take_back = word_button("chat-delegate-take-back", at as u32, tr!("Revoke"), legible(theme.danger, theme), theme, move |_, cx| {
                    view.update(cx, |this, cx| this.delegate_act(Act::Revoke { rule: id.clone() }, cx)).ok();
                });
                let detail = rule.left.replace(tr!("May change files in a Worktree of its own"), tr!("Edits in Worktree"));
                rows.push(super::assistant_space::rules_panel::compact_row(theme, format!("chat-delegate-rule-{at}"),
                    rule.name.clone(), detail, false, vec![take_back]));
            }
            parts.push(tray_list(rows));
        }
        Some(named(div(), || "chat-delegate-tray".to_string()).w_full().min_w_0().flex().flex_col().child(div().w_full().flex().flex_col().children(parts)).into_any_element())
    }
}

/// What the word of a row's one button takes of the room at its end, for the words of the row to be fitted to what is left.
const WORD_ROOM: f32 = 3.0 * agent_row::BUTTON;

/// The head of a part of the tray: the card's own recipe for a name, in the plain ink.
fn tray_head(words: String, theme: Theme) -> AnyElement {
    div()
        .w_full()
        .min_w_0()
        .px(px(anatomy::PAD))
        .py(px(anatomy::GAP))
        .truncate()
        .text_size(px(anatomy::HEAD))
        .line_height(px(anatomy::HEAD_LINE))
        .font_weight(crate::theme::medium())
        .text_color(theme.text)
        .child(SharedString::from(words))
        .into_any_element()
}

/// The rows of a part of the tray, as the list of helpers has its own: the card's padding at the sides and its gap under.
fn tray_list(rows: Vec<AnyElement>) -> AnyElement {
    div().w_full().min_w_0().flex().flex_col().gap(px(anatomy::ROW_GAP)).px(px(anatomy::PAD)).pb(px(anatomy::GAP)).children(rows).into_any_element()
}

/// One row of the tray: a mark, the words of `row`, and its one button at the end.
fn tray_row(row: &agent_row::Row, room: f32, mark: Div, actions: Vec<AnyElement>, id: (&'static str, usize), name: String, theme: Theme) -> AnyElement {
    let words_room = room - agent_row::MARK - 2.0 * anatomy::GAP - WORD_ROOM - agent_row::DOT_ROOM;
    let says = format!("{name}-says");
    let line = agent_row::draw(row, words_room, theme, agent_row::Parts { mark: mark.into_any_element(), tail: None, actions, names: agent_row::Names { word: None, age: None, says: Some(says), place: None } })
        .id(id)
        .w_full();
    named(line, move || name).into_any_element()
}

/// The words under the head of the card: what changed since it was shown, who asks for what, what the work may do, whether any memory goes along, and that a spoken request is handed over by this press only.
/// The brief that the agent is given is made from the words of the task, its passages and its files and from nothing else (`assistant_grants::packet`), and from the decisions of the assistant that a
/// person added on this card for this task: none is in it otherwise, no rule and no note, and the card says so in words of its own, for a list of what goes along would not say whether memory was looked at.
fn offer_words(offer: &Offer) -> Vec<String> {
    let mut said = Vec::new();
    if let Some(notice) = &offer.notice {
        said.push(notice.clone());
    }
    if offer.notes.iter().any(|note| note.stale) {
        said.push(tr!("Memory changed. Press the handover button to refresh the preview, then review it before sending.").to_string());
    }
    said.push(tr_f!("{assistant} asks: \u{201c}{title}\u{201d}.", assistant = offer.recipient, title = offer.title));
    // The bot can quote a fact in its own text even when the user
    // selected no saved decisions. Show those two sources separately.
    let excerpts = offer.pieces.iter().filter(|part| part.kind == Kind::Passage && !part.out).count();
    if excerpts > 0 {
        said.push(tr_n!(excerpts, "The assistant included {n} excerpt. Review it before sending.", "The assistant included {n} excerpts. Review them before sending."));
    }
    said.push(rights_words(offer));
    if !offer.notes.iter().any(|note| note.stale) {
        said.push(memory_words(offer));
    }
    if offer.spoken {
        said.push(tr!("You asked for it by voice, so only this press hands it over.").to_string());
    }
    said
}

/// What the card says of memory under its head where the assistant has nothing that it may offer to hand over.
fn memory_sentence() -> String {
    tr!("No saved decisions selected.").to_string()
}

/// What the card says of memory under its head: that none goes along where the assistant has nothing to offer, that it has decisions and none goes unless a person adds it, or how many go along and that
/// they give no permission. What goes is what the preview says, so the count is of the decisions that the preview carries, rules that came with a note included.
fn memory_words(offer: &Offer) -> String {
    let carried = offer.notes.iter().filter(|note| note.stand != Stand::Out).count();
    if offer.notes.is_empty() {
        memory_sentence()
    } else if carried == 0 && !offer.notes.iter().any(|note| note.rule) {
        tr_f!("{assistant} has decisions for this Project. No saved decisions selected.", assistant = offer.recipient)
    } else if carried == 0 {
        tr_f!("No memory selected. Add {assistant}’s decisions for this task only.", assistant = offer.recipient)
    } else {
        tr_n!(carried, "{n} decision goes along with this task. It records what was decided and gives no permission.", "{n} decisions go along with this task. They record what was decided and give no permission.")
    }
}

/// What the row of memory says where the parts are listed: none, or how many decisions go along.
fn memory_figure(carried: usize) -> String {
    if carried == 0 { tr!("Not selected").to_string() } else { tr_n!(carried, "{n} decision", "{n} decisions") }
}

/// What the work may do, in words.
fn rights_words(offer: &Offer) -> String {
    match (&offer.mode, offer.edits) {
        (Some(mode), true) => tr_f!("{agent} may change files in a Worktree of its own and starts in its {mode} mode. Nothing is merged or published.", agent = offer.agent, mode = mode),
        (None, true) => tr_f!("{agent} may change files in a Worktree of its own. Nothing is merged or published.", agent = offer.agent),
        (Some(mode), false) => tr_f!("{agent} reads the project's files and changes nothing; it starts in its {mode} mode.", agent = offer.agent, mode = mode),
        (None, false) => tr_f!("{agent} reads the project's files and changes nothing.", agent = offer.agent),
    }
}

/// A piece of words in the quiet ink of a row's figures.
fn figure_words(words: String, theme: Theme, room: f32) -> AnyElement {
    div().min_w_0().max_w(px(room)).truncate().text_size(px(thread_card::FIGURE)).text_color(theme.text_faint).child(SharedString::from(words)).into_any_element()
}

/// The button of a part (or, with `note`, of a decision of the assistant) that comes over the end of its name with the pointer on its row or the keyboard on it: leave it out (or put it back), or take a
/// decision back (or add it). It keeps its box and its place in the Tab order all the time and only its picture waits (`code_blocks::come_with`), as the buttons of a changed file do. `out` is
/// whether the part is left out, or the decision does not go along, now: the press is the other way.
#[derive(IntoElement)]
struct PieceWays {
    n: usize,
    group: SharedString,
    row_stop: FocusHandle,
    key: String,
    piece: String,
    /// The revision of the decision that the row shows; nothing for a part of the task.
    revision: u64,
    out: bool,
    target: Option<MemoryTarget>,
    theme: Theme,
    view: WeakEntity<ChatView>,
}

enum MemoryTarget {
    Decision,
    Topic(usize),
}

impl RenderOnce for PieceWays {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let PieceWays { n, group, row_stop, key, piece, revision, out, target, theme, view } = self;
        let note = target.is_some();
        let (base, icon, tip) = match (note, out) {
            (false, true) if piece.starts_with("persona-") => ("chat-delegate-leave", assets::PLUS, tr!("Add")),
            (false, true) => ("chat-delegate-leave", assets::EYE, tr!("Put back")),
            (false, false) => ("chat-delegate-leave", assets::CLOSE, tr!("Leave out")),
            (true, true) => ("chat-delegate-add", assets::PLUS, tr!("Add")),
            (true, false) => ("chat-delegate-add", assets::CLOSE, tr!("Leave out")),
        };
        let out_name = if let Some(MemoryTarget::Topic(at)) = &target { format!("chat-delegate-topic-toggle-{at}") } else if note { format!("{base}-{}", crate::probe::slug(&piece, || "note".to_string())) } else { format!("{base}-{piece}") };
        let out_stop = view.read_with(cx, |this, cx| this.stop_handle(&out_name, cx)).unwrap_or_else(|_| cx.focus_handle());
        let shown = code_blocks::come_with(&group, &[&row_stop, &out_stop], out, window);
        let leave = {
            let (asked, name) = (view.clone(), out_name.clone());
            controls::icon_button((base, n), icon, theme)
                .tip(tip, None)
                .shown_with(shown.clone())
                .track_focus(&out_stop)
                .tab_stop(true)
                .key_context(controls::stop_context(name))
                .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_: &ClickEvent, _, cx| {
                    // The press is the button's own: it does not open or shut the part under the row.
                    cx.stop_propagation();
                    let act = if matches!(&target, Some(MemoryTarget::Topic(_))) { Act::Topic { op: key.clone(), snapshot: piece.clone(), add: out } } else if note { Act::Note { key: key.clone(), id: piece.clone(), revision, add: out } } else { Act::Choose { key: key.clone(), piece: piece.clone(), out: !out } };
                    asked.update(cx, |this, cx| this.delegate_act(act, cx)).ok();
                })
        };
        // The row's own wash stands under the button, so that the end of the name is not read through it.
        let wash = design::hover_over(&theme, Seat::Field.ground(theme));
        let wash_now = shown.as_ref() == controls::NO_GROUP;
        div()
            .flex_none()
            .flex()
            .items_center()
            .pl(px(S1))
            .shaped(Form::Chip)
            .when(wash_now, move |this| this.bg(wash))
            .when(!wash_now, move |this| this.group_hover(group, move |style| style.bg(wash)))
            .child(named(div().flex_none().child(leave), move || out_name))
    }
}

/// What a window test reads of the cards.
#[cfg(test)]
impl ChatView {
    /// The offer that the card shows, by its key, as the window told it.
    pub(crate) fn delegate_shown(&self, cx: &App) -> Option<Offer> {
        let view = self.delegation(cx);
        view.offers.iter().find(|offer| !self.delegate.later.contains(&offer.key)).cloned()
    }

    /// The words under the head of the card that stands, as the card says them, one after the other.
    pub(crate) fn delegate_said(&self, cx: &App) -> Option<Vec<String>> {
        self.delegate_shown(cx).map(|offer| offer_words(&offer))
    }

    /// What the card says of memory under its head.
    pub(crate) fn delegate_memory_sentence() -> String {
        memory_sentence()
    }
}

struct Conflicts {
    ticket: u64,
    names: Vec<String>,
    diff: Option<Vec<String>>,
    inspecting: bool,
}

struct Shipping {
    origin: Origin,
    receipt: Option<Receipt>,
    failures: u8,
    watching: bool,
    checked: std::time::Instant,
    ticket: u64,
    busy: bool,
    state: Option<ShipState>,
    failed: bool,
}

impl ChatView {
    pub(crate) fn show_conflicts(&mut self, ticket: u64, names: Vec<String>, diff: Option<Vec<String>>) {
        if self.evidence.request == ticket && self.evidence.proof.is_some() {
            self.delegate.conflicts = Some(Conflicts { ticket, names, diff, inspecting: false });
        }
    }

    fn shipping_origin(&self, cx: &App) -> Option<Origin> {
        if let Some(page) = &self.evidence.proof {
            if page.review.is_none() || !(page.allowed)(cx) { return None }
            return Some(Origin::Inspector { key: page.key.clone(), stamp: page.stamp.clone()? });
        }
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        if let Some(task) = &terminal.assistant_worker {
            if log.working.is_some() { return None }
            return Some(Origin::Worker { key: task.to_string(), session: terminal.session()?.to_owned() });
        }
        let target = self.assistant_page.target.as_ref()?;
        let report = log.items.iter().rev().find_map(|item| match item {
            Item::Report { task_key: Some(key), .. } => Some(key.clone()),
            _ => None,
        })?;
        Some(Origin::Report { report, owner: target.assistant.clone(), project: target.project.clone(),
            binding: target.binding.clone()? })
    }

    fn ship_lookup(&mut self, ticket: u64, press: Option<Press>, cx: &mut Context<Self>) {
        let Some(origin) = self.shipping_origin(cx) else { return };
        if self.evidence.request != ticket { return }
        let same = self.delegate.shipping.as_ref().is_some_and(|job| job.ticket == ticket && job.origin == origin);
        if same && self.delegate.shipping.as_ref().is_some_and(|job| job.busy) { return }
        if press.is_some() && !same { return }
        let mut prior = self.delegate.shipping.take().filter(|_| same);
        let receipt = prior.as_mut().and_then(|job| job.receipt.take());
        let shown = receipt.as_ref().map(|r| r.stamp.clone());
        if !same { self.delegate.review_open = None; }
        let failures = prior.as_ref().map_or(0, |job| job.failures);
        let watching = prior.as_ref().is_some_and(|job| job.watching);
        self.delegate.due = false;
        self.delegate.generation = self.delegate.generation.wrapping_add(1);
        let generation = self.delegate.generation;
        self.delegate.shipping = Some(Shipping { origin: origin.clone(), receipt, ticket, busy: true,
            state: prior.and_then(|job| job.state), failed: false, failures, watching, checked: Instant::now() });
        cx.spawn(async move |this, cx| {
            let (receipt, mut state, failed) = cx.background_executor().spawn(async move {
                let Some(receipt) = origin.receipt() else { return (None, None, false) };
                if press.is_some() && shown.as_ref() != Some(&receipt.stamp) { return (Some(receipt), None, true) }
                let (state, failed) = ShipState::load(&receipt.key, &receipt.stamp, press);
                (Some(receipt), state, failed)
            }).await;
            this.update(cx, |view, cx| {
                if view.evidence.request != ticket || view.delegate.generation != generation { return }
                let Some(job) = view.delegate.shipping.as_mut() else { return };
                let watching = state.as_ref().map_or(watching, |s| s.watching);
                let failures = if state.is_some() { 0 } else { failures.saturating_add(1) };
                job.busy = false;
                job.receipt = receipt;
                if let Some(next) = &mut state && let Some(previous) = &job.state {
                    next.retain_review(previous);
                }
                job.state = state;
                job.failed = failed;
                job.failures = failures;
                job.watching = watching;
                job.checked = Instant::now();
                // The worker can go idle just before the task book records its result.
                let finishing = matches!(job.origin, Origin::Worker { .. }) && job.receipt.is_none() && failures <= 3;
                let delay = if finishing { Some(Duration::from_secs(2)) }
                    else { super::merge_proof_card::refresh_delay(watching, failures) };
                if let Some(delay) = delay {
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(delay).await;
                        this.update(cx, |view, cx| {
                            if view.evidence.request == ticket && view.delegate.generation == generation {
                                view.delegate.due = true;
                                if view.delegate.active || finishing { cx.notify(); }
                            }
                        }).ok();
                    }).detach();
                }
                cx.notify();
            }).ok();
        }).detach();
    }

    fn checklist(&self, card: &MergeProofCard) -> AnyElement {
        use crate::assistant_tasks::merge_proof::BaseState;
        let theme = self.theme;
        let (passed, total) = card.passed();
        let gap = card.first_gap();
        let ink = if gap.is_none() { theme.ok } else { theme.warn };
        let count = tr_f!("{passed}/{total} checks", passed = passed, total = total);
        let label = match gap {
            Some(badge @ (Badge::Base(BaseState::Behind) | Badge::Checks(_) | Badge::Head | Badge::Diff | Badge::Tests(_))) =>
                format!("{passed}/{total} · {}", badge.label(false)),
            _ => count,
        };
        let rows: Vec<_> = card.badges.iter().map(|&(badge, passed)| {
            let label = badge.label(passed);
            (format!("{} {label}", if passed { "✓" } else { "!" }), passed)
        }).collect();
        let tip = widgets::tip_rows_of(rows.iter().map(|(line, _)| (SharedString::from(line.clone()), None)).collect(), None, theme);
        let live = self.card_theme.clone();
        let button = widgets::chip("delegate-checklist-pill", label, true, theme).text_color(ink);
        let pill = widgets::list_button("delegate-checklist", button, Anchor::BottomLeft, move |menu, _, _| {
            let rows = rows.clone();
            let live = live.clone();
            menu.min_w(px(210.0)).item(controls::menu_item(move |_, _| {
                let theme = live.get();
                div().flex().flex_col().p(px(design::SM)).gap(px(design::XS)).text_size(px(THREAD_META))
                    .children(rows.iter().map(|(line, passed)| div().text_color(if *passed { theme.ok } else { theme.warn }).child(line.clone())))
            }))
        }, tip);
        named(pill, || "delegate-checklist".into()).into_any_element()
    }

    fn report_shipping(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(origin) = self.shipping_origin(cx) else {
            self.delegate.shipping = None;
            self.delegate.review_open = None;
            return None;
        };
        let ticket = self.evidence.request;
        if self.delegate.shipping.as_ref().is_none_or(|job| job.ticket != ticket || job.origin != origin)
            || self.delegate.due && (self.delegate.active || self.delegate.activation.is_none())
        {
            self.ship_lookup(ticket, None, cx);
        }
        let job = self.delegate.shipping.as_ref()?;
        let theme = self.theme;
        let state = job.state.as_ref();
        let page = self.evidence.proof.as_ref();
        let receipt = job.receipt.as_ref();
        let title = page.map(|p| p.title.as_str()).or_else(|| receipt.map(|r| r.title.as_str()))?;
        let card = MergeProofCard::present(&short_line(title, 10), state.and_then(|s| s.offer.as_ref()),
            state.and_then(|s| s.refusal), state.and_then(|s| s.checklist));
        let conflict = self.delegate.conflicts.as_ref().filter(|c| c.ticket == ticket && page.is_some());
        let mut chips = div().min_w_0().flex().items_center().gap(px(design::SM)).text_size(px(THREAD_META));
        let status = if job.busy { Some(tr!("Checking PR…")) }
            else if conflict.is_some() { Some(tr!("Conflicting files")) }
            else if let Some(reason) = card.warning() { Some(reason) }
            else if job.failed { Some(tr!("Action failed. Refresh and review the branch.")) }
            else if state.is_none() { Some(tr!("PR unavailable")) }
            else if card.refusal.is_some() && card.badges.is_empty() { Some(tr!("Check the branch, commits and local edits.")) }
            else { None };
        if let Some(label) = status {
            chips = chips.child(div().min_w_0().truncate().text_color(if job.busy { dim(theme) } else { theme.warn }).child(label));
        } else if !card.badges.is_empty() {
            chips = chips.child(self.checklist(&card));
        }
        if let Some(r) = receipt && let Some(totals) = &r.totals {
            let files = tr_n!(totals.files, "{n} file", "{n} files");
            let summary = format!("+{} −{} · {files}", totals.added, totals.removed);
            let mut diff = div().id("delegate-diff").min_w_0().truncate().text_color(dim(theme)).child(summary);
            if page.is_some_and(|p| p.files) || matches!(origin, Origin::Report { .. }) {
                let (key, stamp) = (r.key.clone(), r.stamp.clone());
                let expected = origin.clone();
                diff = diff.cursor_pointer().tooltip(widgets::tip(tr!("Task files"), None, None, theme))
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if view.evidence.request != ticket || view.shipping_origin(cx).as_ref() != Some(&expected) { return }
                        view.show_space(cx);
                        let go = crate::assistant_space::Go::TaskFiles { key: key.clone(), stamp: stamp.clone() };
                        cx.emit(ChatEvent::AssistantSpace(SpaceAct::Open(go)));
                    }));
            }
            chips = chips.child(diff);
        }
        let mut ways = Vec::new();
        if !job.busy {
            if page.is_some() {
                let label = if self.delegate.review_open == Some(ticket) { tr!("Less") }
                    else if conflict.is_some() { tr!("Resolve") } else { tr!("Details") };
                ways.push(Way::new("delegate-review", label, cx.listener(move |view, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if view.evidence.request == ticket {
                        view.delegate.review_open = (view.delegate.review_open != Some(ticket)).then_some(ticket);
                        cx.notify();
                    }
                })));
            }
            ways.push(Way::icon("delegate-ship-refresh", assets::RELOAD, tr!("Refresh"),
                cx.listener(move |view, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    view.ship_lookup(ticket, None, cx);
                    cx.notify();
                })));
            // Task files still open the completion report. This comparison is pinned to the live PR instead.
            if let Some(pair) = state.and_then(|s| s.review.clone()) {
                let url = format!("https://{}/compare/{}...{}", pair.repository, pair.base_sha, pair.head_sha);
                let expected = origin.clone();
                ways.push(Way::new("delegate-review-pr", tr!("Review changes"), cx.listener(move |view, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if view.evidence.request != ticket || view.shipping_origin(cx).as_ref() != Some(&expected) { return }
                    let Some(state) = view.delegate.shipping.as_mut().filter(|j| !j.busy && j.origin == expected)
                        .and_then(|job| job.state.as_mut()) else { return };
                    if state.review.as_ref() != Some(&pair) { return }
                    state.opened = true;
                    view.open_link(&url, cx);
                    cx.notify();
                })));
            }
            if conflict.is_none() && !job.failed && state.is_some_and(ShipState::can_press)
                && let Some(label) = card.prompt(tr!("Open PR"), tr!("Update branch"), |n| tr_f!("Merge PR #{number}", number = n))
                && let Some(shown) = card.offer.clone()
            {
                ways.push(Way::new("delegate-ship", label, cx.listener(move |view, event: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if view.evidence.request != ticket || view.shipping_origin(cx).as_ref() != Some(&origin) { return }
                    let Some(job) = view.delegate.shipping.as_mut().filter(|j| !j.busy && j.origin == origin) else { return };
                    if let Some(press) = job.state.as_mut().and_then(|s| s.press(&shown, event)) {
                        view.ship_lookup(ticket, Some(press), cx);
                        cx.notify();
                    }
                })).main());
            }
        }
        let sign = if job.busy { Sign::Working } else if status.is_some() || card.first_gap().is_some() { Sign::Warn } else { Sign::Info };
        let mut foot = FootCard::new(theme, "delegate-merge-proof", sign, card.title)
            .one_line().chip(chips, 0).ways(ways).width(self.foot_width());
        if self.delegate.review_open == Some(ticket) && let Some(page) = page && let Some((can_apply, review)) = page.review.clone() {
            foot = foot.lines(self.shipping_review(ticket, &page.key, can_apply, review, conflict, cx));
        }
        let mut panel = div().w_full().min_w_0().child(foot.element());
        if self.delegate.activation.is_none() {
            let view = cx.entity().downgrade();
            panel = panel.on_children_prepainted(move |_, window, cx| {
                let view = view.clone();
                window.defer(cx, move |window, cx| {
                    view.update(cx, |view, cx| {
                        if view.delegate.activation.is_some() { return }
                        view.delegate.active = window.is_window_active();
                        view.delegate.activation = Some(cx.observe_window_activation(window, |view, window, cx| {
                            view.delegate.active = window.is_window_active();
                            if view.delegate.active && let Some(job) = &view.delegate.shipping
                                && view.evidence.request == job.ticket && !job.busy
                                && (job.watching || job.state.as_ref().and_then(|s| s.checklist).is_some_and(|c| c.open))
                            {
                                view.delegate.due |= job.failures == 0 && job.checked.elapsed().as_secs() >= 5;
                                cx.notify();
                            }
                        }));
                    }).ok();
                });
            });
        }
        Some(panel.into_any_element())
    }

    fn shipping_review(&self, ticket: u64, task_key: &str, can_apply: bool, review: super::evidence::ReviewAction,
        conflict: Option<&Conflicts>, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mut actions = div().flex().flex_wrap().items_center().gap(px(design::XS));
        let mut row = div().flex().flex_col().text_size(px(THREAD_META)).text_color(theme.text);
        let mut details = None;
        if let Some(c) = conflict {
            let name = c.names.first().map_or("", String::as_str);
            row = row.child(div().text_color(theme.warn).child(format!("{} · {name}", tr!("Conflicting files"))));
            row = row.child(tr!("Keeping the Project version declines the remaining proposal.").to_string());
            if let Some(lines) = &c.diff {
                let inspect = widgets::button("conflict-inspect", tr!("Inspect diff"), widgets::Kind::Quiet, theme)
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if let Some(c) = view.delegate.conflicts.as_mut().filter(|c| c.ticket == ticket) {
                            c.inspecting = !c.inspecting;
                            cx.notify();
                        }
                    }));
                actions = actions.child(named(inspect, || "conflict-inspect".into()));
                if c.inspecting {
                    let mut diff = div().id("conflict-diff").w_full().max_h(px(DETAIL_HEIGHT)).overflow_y_scroll()
                        .text_size(px(THREAD_META)).text_color(theme.text);
                    for line in lines { diff = diff.child(div().child(line.clone())); }
                    details = Some(diff);
                }
            }
            let request = tr_f!("Rebase the Worktree for task {task} onto the current Project branch. Preserve local edits and report any remaining conflicts.", task = task_key);
            let rebase = widgets::button("conflict-rebase", tr!("Ask bot to rebase"), widgets::Kind::Secondary, theme)
                .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    if view.evidence.request == ticket && view.space_is_up() && view.evidence.proof.as_ref().is_some_and(|p| (p.allowed)(cx)) {
                        view.leave_space(cx);
                        view.add_text(&request, window, cx);
                    }
                }));
            actions = actions.child(named(rebase, || "conflict-rebase".into()));
        }
        let choices = if let Some(c) = conflict {
            [("conflict-take", tr!("Take Worktree version"), None, c.inspecting && c.diff.is_some()),
             ("conflict-keep", tr!("Keep Project version"), Some(false), true)]
        } else {
            [("delegate-apply", tr!("Apply to Project"), None, can_apply),
             ("delegate-discard", tr!("Discard proposal"), Some(false), true)]
        };
        for (id, label, action, visible) in choices {
            if !visible { continue }
            let review = review.clone();
            let button = widgets::button(id, label, widgets::Kind::Secondary, theme)
                .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if view.evidence.request == ticket && view.space_is_up() && view.evidence.proof.as_ref().is_some_and(|page| (page.allowed)(cx)) {
                        let review = review.clone();
                        cx.defer(move |cx| review(action, cx));
                    }
                }));
            actions = actions.child(named(button, move || id.to_string()));
        }
        div().w_full().flex().flex_col().gap(px(design::XS)).child(row).children(details).child(actions)
    }
}

#[cfg(test)]
mod roster_tests {
    use super::*;
    use crate::assistant_tasks::phase::Phase;

    #[test]
    fn hidden_workers_stay_out_and_failures_are_never_counted_as_successes() {
        let peer = |op: &str, phase, done, changed| Peer {
            op: op.into(), name: String::new(), scope: String::new(), agent: String::new(),
            phase, done, started: 0, step: None, changed,
        };
        let view = Delegation {
            peers: vec![
                peer("done", Phase::Ended, true, 4), peer("working", Phase::Running, false, 1),
                peer("failed", Phase::Ended, false, 7), peer("hidden", Phase::Running, false, 6),
                peer("waiting", Phase::NeedsAnswer, false, 2), peer("recent", Phase::Ended, true, 5),
            ],
            ..Default::default()
        };
        let (active, done) = view.roster(&BTreeSet::from(["hidden".into()]));
        assert_eq!(active.iter().map(|p| p.op.as_str()).collect::<Vec<_>>(), ["waiting", "working", "failed"]);
        assert_eq!(done.iter().map(|p| p.op.as_str()).collect::<Vec<_>>(), ["recent", "done"]);
        assert!(!active[2].stoppable());
    }
}
