//! Local review. The memory book owns the decisions. The local preference
//! file contains the schedule, counts and receipts for specific reviewed revisions.
use super::*;
use super::assistants::Of;
use crate::assistant_memory::{book::Book, record::{Decision, Reach}, scope::Anchor, words};
use crate::design::card as anatomy;
use crate::keymap::modes;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod age;
mod approval;
mod batch;
mod compare;
mod daily;
mod later;
#[path = "assistant_notes_background/maintenance.rs"]
mod maintenance;
mod retire;
mod settings;
mod sweep;
mod view;

pub(super) use approval::accept_offer;
#[cfg(test)]
mod tests;

#[derive(Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Preferences {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    intervals: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    retention: BTreeMap<String, u32>,
    #[serde(default)]
    projects: BTreeMap<String, (bool, u32)>,
    #[serde(default)]
    scans: BTreeMap<String, (u64, u64, usize)>,
    #[serde(default)]
    weekly: std::collections::BTreeSet<String>,
    #[serde(default)]
    delays: later::Delays,
    days: u32,
    kept: BTreeMap<String, (u64, u64)>,
}

impl Preferences {
    fn read(path: &Path) -> Result<Self, ()> {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice::<Self>(&bytes).ok().filter(Self::valid_periods).ok_or(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self { intervals: Default::default(), retention: Default::default(), delays: Default::default(), weekly: Default::default(), projects: BTreeMap::new(), scans: BTreeMap::new(), days: 5, kept: BTreeMap::new() }),
            Err(_) => Err(()),
        }
    }

    fn replace(&self, path: &Path, next: &Self) -> Result<(), ()> {
        let folder = path.parent().ok_or(())?;
        crate::atomic_file::make_private_folders(folder).map_err(|_| ())?;
        // A busy writer wins. The next wake retries a pending scan and the
        // review card offers Reload, without blocking the window on the lock.
        let turn = crate::install::hold_for(path, std::time::Duration::ZERO, |_| {});
        if turn.gave_up() {
            return Err(());
        }
        if Self::read(path)? != *self {
            return Err(());
        }
        let bytes = serde_json::to_vec(next).map_err(|_| ())?;
        crate::atomic_file::write(path, &bytes, crate::atomic_file::PRIVATE).map_err(|_| ())
    }
}

fn readable(book: &Book) -> bool {
    use crate::assistant_memory::file::Found;
    matches!(book.found(), Found::Read | Found::Nothing) && !book.has_unread_rows()
}

pub(super) fn pinned(one: &Decision) -> bool {
    one.other.get("pinned").is_some_and(|value| value.as_bool() != Some(false))
}

fn receipt(one: &Decision) -> String {
    format!("{}/{}/{}", one.project.as_str(), one.id.as_str(), one.revision)
}

fn offered(one: &Decision) -> bool {
    one.state == crate::assistant_memory::record::State::Proposed
}

fn resolve_offer(book: &mut Book, snapshot: &crate::assistants::snapshot::Snapshot, at: &Anchor, one: &Decision, action: Action, prefs: &Preferences, path: &Path,
                 now: u64) -> Result<(), crate::assistant_memory::Fault> {
    let stale = || crate::assistant_memory::Fault::Stale { revision: one.revision };
    if matches!(action, Action::Accept(_)) {
        return accept_offer(book, at, one, snapshot, now);
    }
    if !approval::current_offer(book, at, one) {
        return Err(stale());
    }
    match action {
        Action::Renew(_) if flaggable(one) => {
            book.renew_proposal(at, &one.id, one.revision, now, prefs.retention(one.project.as_str()).into())
        }
        Action::FlagOffer(_) if flaggable(one) => book.mark_stale(at, &one.id, one.revision),
        Action::DelayOffer(_) => prefs.defer(path, one, now).map_err(|_| stale()),
        Action::Reject(_) if flaggable(one) => book.remove(&one.id, one.revision).map(|_| ()),
        _ => Err(stale()),
    }
}

struct Candidate {
    note: Decision,
    peer: Option<(String, String)>,
    similar: bool,
    on_overview: bool,
    due: bool,
    reviewed: bool,
    aged: bool,
    sleeping: bool,
}

fn flaggable(one: &Decision) -> bool {
    !one.required && !pinned(one)
}

fn candidates(book: &Book, at: &Anchor, prefs: &Preferences, now: u64) -> Vec<Candidate> {
    classify(book.of(at.assistant(), at.project()).collect(), at, prefs, now, false)
}

fn classify(mut notes: Vec<&Decision>, at: &Anchor, prefs: &Preferences, now: u64, include_reviewed: bool) -> Vec<Candidate> {
    let mut rows = Vec::new();
    // Prefer a protected copy, then the newest. Similar wording in another
    // agent's scope is not a duplicate.
    notes.retain(|one| one.is_accepted() && &one.owner == at.assistant() && &one.project == at.project());
    notes.sort_by_key(|one| (std::cmp::Reverse(one.changed.max(one.made)), one.id.as_str()));
    let overview: Vec<_> = notes.iter().take(crate::assistant_space::MOST_PINNED).map(|one| one.id.clone()).collect();
    let retained = |one: &Decision| prefs.kept_current(one);
    notes.sort_by_key(|one| !(one.required || pinned(one) || retained(one)));
    let keys: Vec<_> = notes.iter().map(|one| age::wording(&words::key(&one.text))).collect();
    let mut comparisons = compare::Comparisons::default();
    for (index, &one) in notes.iter().enumerate() {
        let agent = match &one.reach {
            Reach::Project => None,
            Reach::Agent { agent } => Some(agent.as_str()),
        };
        let other = comparisons.insert(agent, &keys[index], index);
        let similar = other.is_some_and(|i| keys[i] != keys[index]);
        let peer = other.map(|i| (receipt(notes[i]), notes[i].text.clone()));
        let reviewed = retained(one);
        if reviewed && !include_reviewed {
            continue;
        }
        let changed = one.changed.max(one.made).max(crate::assistant_memory::book::review_policy::reviewed_at(one, now));
        let aged = crate::assistant_memory::book::review_policy::marked(one)
            || age::due(now, changed, None, prefs.setting(at.project().as_str()).1, false);
        let sleeping = prefs.asleep(one, now);
        let due = !sleeping && !reviewed && flaggable(one) && (aged || peer.is_some());
        rows.push(Candidate { note: one.clone(), sleeping, reviewed, aged, peer, similar, on_overview: overview.contains(&one.id), due });
    }
    rows.sort_by_key(|row| (!row.due, row.note.required || pinned(&row.note), row.peer.is_none(), row.similar, row.note.changed.max(row.note.made)));
    rows
}

fn forget_confirmed(book: &mut Book, at: &Anchor, one: &Decision, confirmed: bool) -> Result<(), crate::assistant_memory::Fault> {
    if !confirmed || one.required || pinned(one) || !verify(book, at, one) {
        return Err(crate::assistant_memory::Fault::Stale { revision: one.revision });
    }
    book.remove(&one.id, one.revision).map(|_| ())
}

fn verify(book: &Book, at: &Anchor, one: &Decision) -> bool {
    one.is_accepted() && &one.owner == at.assistant() && &one.project == at.project() && book.get(&one.id) == Some(one)
}

pub(super) struct Review {
    pane: PaneId,
    tie: Of,
    revision: u64,
    focus: FocusHandle,
    name: String,
    path: PathBuf,
    prefs: Preferences,
    topics: Option<BTreeMap<String, String>>,
    positions: BTreeMap<String, usize>,
    rows: Vec<Candidate>,
    offers: Vec<Decision>,
    retired: Vec<Decision>,
    identity: std::rc::Rc<()>,
    batch: batch::Batch,
    all: bool,
    selected: Option<usize>,
    asking: Option<Action>,
    now: u64,
    failed: bool,
}

#[derive(Clone, Copy)]
enum Action {
    Topics,
    Source(usize),
    OfferSource(usize),
    Later,
    AskOffer(usize),
    Offer(usize),
    Accept(usize),
    Reject(usize),
    DelayOffer(usize),
    Renew(usize),
    FlagOffer(usize),
    Interval(u32),
    Retention(u32),
    Reload,
    Check(usize),
    Preview,
    Mark,
    PreviewRetire,
    Retire,
    AskRestore(usize),
    Restore(usize),
    Toggle,
    Daily,
    Weekly,
    Reopen,
    Days(u32),
    Open(usize),
    Back,
    Ask,
    AskKeep,
    Keep,
    Forget,
}

impl Review {
    fn same_topics(&self, book: &Book, at: &Anchor) -> bool {
        self.topics.is_some()
            && self.topics == super::assistant_notes::review_topics(at.assistant(), book.of(at.assistant(), at.project()))
    }
}

impl Workspace {
    fn review_anchor(&self, pane: PaneId, tie: &Of, cx: &gpui_kit::App) -> Option<(Anchor, String, u64)> {
        self.review_in(&self.assistants.store.inspect(), pane, tie, cx)
    }

    fn review_in(&self, snapshot: &crate::assistants::snapshot::Snapshot, pane: PaneId, tie: &Of,
                 cx: &gpui_kit::App) -> Option<(Anchor, String, u64)> {
        if self.machine.is_some() {
            return None;
        }
        if !super::assistant_computer::local_owner(snapshot, tie) || self.tie_of_pane(pane, snapshot, cx).as_ref() != Some(tie) {
            return None;
        }
        let anchor = Anchor::check(snapshot, &tie.assistant, &tie.project).ok()?;
        let owner = snapshot.get(&tie.assistant)?;
        if owner.other.get("paused").is_some_and(|value| value.as_bool() != Some(false)) {
            return None;
        }
        let place = owner.allowed.iter().find(|item| item.project == tie.project)?;
        Some((anchor, format!("{} · {}", owner.name, place.root), owner.revision))
    }

    pub(super) fn assistant_review(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tie) = self.space_tie(pane, cx) else {
            self.review_unavailable(window, cx);
            return;
        };
        self.load_review(pane, tie, window, cx);
    }

    fn load_review(&mut self, pane: PaneId, tie: Of, window: &mut Window, cx: &mut Context<Self>) {
        let Some((at, name, revision)) = self.review_anchor(pane, &tie, cx) else {
            self.review_unavailable(window, cx);
            return;
        };
        let path = daily::path_for(&tie);
        let book = self.assistants.notes.memory.inspect();
        let loaded = Preferences::read(&path);
        let unreadable = loaded.is_err() || !readable(&book);
        let mut prefs = loaded.unwrap_or_default();
        let now = self.notes_now().max(0) as u64;
        let rows = if unreadable {
            Vec::new()
        } else {
            classify(book.of(at.assistant(), at.project()).collect(), &at, &prefs, now, true)
        };
        let topics = if unreadable { None } else {
            super::assistant_notes::review_topics(at.assistant(), book.of(at.assistant(), at.project()))
        };
        let offers = if unreadable { Vec::new() } else {
            let mut offers: Vec<_> = book.of(at.assistant(), at.project()).filter(|one| offered(one)).cloned().collect();
            offers.sort_by_key(|one| (!prefs.stale_offer(one, now), one.changed.max(one.made)));
            offers
        };
        let retired = if unreadable { Vec::new() } else { retire::retired(&book, &at) };
        let mut next = prefs.clone();
        if !unreadable && topics.is_some() {
            next.record(&at, &book, now, &rows);
        }
        let failed = unreadable || topics.is_none() || (next != prefs && prefs.replace(&path, &next).is_err());
        if !failed {
            prefs = next;
            self.assistants.pages.borrow_mut().clear();
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let positions = rows.iter().enumerate().map(|(i, row)| (receipt(&row.note), i)).collect();
        self.review = Some(Review {
            pane, tie, revision, focus, name, path, prefs, topics, positions, rows, offers, retired,
            identity: Default::default(), batch: Default::default(), all: false, selected: None, asking: None, now, failed,
        });
        cx.notify();
    }

    fn close_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.review = None;
        self.assistants.pages.borrow_mut().clear();
        self.catch_up_reviews(cx);
        self.focus_current(window, cx);
        cx.notify();
    }

    fn review_unavailable(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_review(window, cx);
        self.say_here(tr!("Can’t open memory. Check Project access and try again.").to_string(), true, cx);
    }

    fn review_act(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut card) = self.review.take() else { return };
        let Some((at, _, _)) = self.review_anchor(card.pane, &card.tie, cx).filter(|(_, _, revision)| *revision == card.revision) else {
            self.review_unavailable(window, cx);
            return;
        };
        if matches!(action, Action::Reload) {
            self.load_review(card.pane, card.tie, window, cx);
            return;
        }
        if matches!(action, Action::Topics) {
            self.close_review(window, cx);
            self.open_assistant_notes_in(card.tie.assistant, super::assistant_notes::View::Decisions,
                Some(&card.tie.project), window, cx);
            return;
        }
        if card.failed {
            self.review = Some(card);
            return;
        }
        let memory = self.assistants.notes.memory.clone();
        let result = match action {
            Action::Interval(_) | Action::Retention(_) => {
                let mut next = card.prefs.clone();
                next.change_period(card.tie.project.as_str(), action)
                    .and_then(|_| card.prefs.replace(&card.path, &next))
            }
            Action::Weekly => {
                let mut next = card.prefs.clone();
                let project = card.tie.project.as_str();
                next.set_weekly(project, true);
                card.prefs.replace(&card.path, &next)
            }
            Action::Daily => {
                let mut next = card.prefs.clone();
                let project = card.tie.project.as_str();
                let (enabled, days) = next.setting(project);
                next.configure(project, !enabled, days);
                card.prefs.replace(&card.path, &next)
            }
            Action::Days(days) => {
                let mut next = card.prefs.clone();
                let project = card.tie.project.as_str();
                next.configure(project, next.setting(project).0, days);
                card.prefs.replace(&card.path, &next)
            }
            Action::Check(_) | Action::Preview => {
                match action {
                    Action::Check(i) => card.batch.toggle(&card.rows, i),
                    Action::Preview => card.batch.confirming = card.batch.count() > 0,
                    _ => unreachable!(),
                }
                self.review = Some(card);
                cx.notify();
                return;
            }
            Action::PreviewRetire if card.batch.confirming && !card.batch.retiring && card.batch.count() > 0 => {
                card.batch.retiring = true;
                self.review = Some(card);
                cx.notify();
                return;
            }
            Action::Source(i) | Action::OfferSource(i) => {
                let shown = match action {
                    Action::Source(_) if card.selected == Some(i) => card.rows.get(i).map(|row| &row.note),
                    Action::OfferSource(_) if matches!(card.asking, Some(Action::Offer(j)) if j == i) => card.offers.get(i),
                    _ => None,
                };
                let book = memory.inspect();
                let Some(one) = shown.filter(|one| readable(&book) && book.get(&one.id) == Some(*one)
                    && card.same_topics(&book, &at)) else {
                    self.load_review(card.pane, card.tie, window, cx);
                    return;
                };
                self.close_review(window, cx);
                self.open_assistant_notes_in(card.tie.assistant, super::assistant_notes::View::Decisions,
                    Some(&card.tie.project), window, cx);
                self.return_to_decision(one, window, cx);
                return;
            }
            Action::AskOffer(i) if card.offers.get(i).is_some() && card.selected.is_none() && !card.batch.confirming => {
                let book = memory.inspect();
                if approval::current_offer(&book, &at, &card.offers[i]) && card.same_topics(&book, &at) {
                    card.asking = Some(Action::Offer(i));
                    self.review = Some(card);
                    cx.notify();
                    return;
                }
                Err(())
            }
            Action::Accept(i) | Action::Reject(i) | Action::DelayOffer(i) | Action::Renew(i) | Action::FlagOffer(i) => {
                memory.change(|book, now| {
                    let stale = || crate::assistant_memory::Fault::Stale { revision: card.revision };
                    let snapshot = self.assistants.store.inspect();
                    let (fresh, _, _) = self.review_in(&snapshot, card.pane, &card.tie, cx)
                        .filter(|(_, _, revision)| *revision == card.revision).ok_or_else(stale)?;
                    if !matches!(card.asking, Some(Action::Offer(j)) if j == i)
                        || !card.same_topics(book, &fresh) || Preferences::read(&card.path).ok().as_ref() != Some(&card.prefs)
                    {
                        return Err(stale());
                    }
                    let one = card.offers.get(i).ok_or_else(stale)?;
                    resolve_offer(book, &snapshot, &fresh, one, action, &card.prefs, &card.path, now)
                }).map_err(|_| ())
            }
            Action::AskRestore(i) if card.retired.get(i).is_some() && card.selected.is_none() && !card.batch.confirming => {
                card.asking = Some(Action::Restore(i));
                self.review = Some(card);
                cx.notify();
                return;
            }
            Action::Retire | Action::Restore(_) => {
                memory.change(|book, now| {
                    use crate::assistant_memory::Fault;
                    let stale = || Fault::Stale { revision: card.revision };
                    let (fresh, _, _) = self.review_anchor(card.pane, &card.tie, cx)
                        .filter(|(_, _, revision)| *revision == card.revision).ok_or_else(stale)?;
                    if !card.same_topics(book, &fresh) || Preferences::read(&card.path).ok().as_ref() != Some(&card.prefs) {
                        return Err(stale());
                    }
                    match action {
                        Action::Retire => retire::apply(&card.batch, &card.rows, book, &fresh, &card.prefs, now),
                        Action::Restore(i) if matches!(card.asking, Some(Action::Restore(j)) if i == j) => {
                            retire::restore(book, &fresh, card.retired.get(i).ok_or_else(stale)?, true, now)
                        }
                        _ => Err(stale()),
                    }
                }).map_err(|_| ())
            }
            Action::Mark => {
                memory.change(|book, now| {
                    let stale = crate::assistant_memory::Fault::Stale { revision: card.revision };
                    let Some((fresh, _, _)) = self.review_anchor(card.pane, &card.tie, cx)
                        .filter(|(_, _, revision)| *revision == card.revision) else { return Err(stale) };
                    if !readable(book) || !card.same_topics(book, &fresh) {
                        return Err(stale);
                    }
                    card.batch.submit(&card.rows, book, &fresh, &card.prefs, &card.path, now).map_err(|_| stale)
                }).map_err(|_| ())
            }
            Action::Toggle => {
                card.all = !card.all;
                self.review = Some(card);
                cx.notify();
                return;
            }
            Action::Back => {
                if card.batch.retiring {
                    card.batch.retiring = false;
                } else if card.batch.confirming {
                    card.batch.confirming = false;
                } else if card.asking.is_some() {
                    card.asking = None;
                } else {
                    card.selected = None;
                }
                self.review = Some(card);
                cx.notify();
                return;
            }
            _ => {
                let index = if let Action::Open(i) = action { Some(i) } else { card.selected };
                let Some(row) = index.and_then(|i| card.rows.get(i)).filter(|row| row.due || card.all) else {
                    self.review_unavailable(window, cx);
                    return;
                };
                let one = &row.note;
                if matches!(action, Action::Open(_) | Action::Ask | Action::AskKeep) {
                    if !verify(&memory.inspect(), &at, one) {
                        self.load_review(card.pane, card.tie, window, cx);
                        return;
                    }
                    card.selected = index;
                    card.asking = match action {
                        Action::Ask if !one.required && !pinned(one) => Some(Action::Forget),
                        Action::AskKeep => Some(Action::Keep),
                        _ => None,
                    };
                    self.review = Some(card);
                    cx.notify();
                    return;
                }
                memory.change(|book, now| {
                    use crate::assistant_memory::Fault;
                    let (fresh, _, _) = self.review_anchor(card.pane, &card.tie, cx)
                        .filter(|(_, _, revision)| *revision == card.revision)
                        .ok_or(Fault::Stale { revision: one.revision })?;
                    if !readable(book) || !verify(book, &fresh, one) || !card.same_topics(book, &fresh)
                        || Preferences::read(&card.path).ok().as_ref() != Some(&card.prefs) {
                        return Err(Fault::Stale { revision: one.revision });
                    }
                    if !row.reviewed && !row.sleeping && row.peer.is_some() && !candidates(book, &fresh, &card.prefs, now).iter()
                        .any(|current| current.note == *one && current.peer == row.peer)
                    {
                        return Err(Fault::Stale { revision: one.revision });
                    }
                    match action {
                        Action::Later if row.due && card.asking.is_none() => {
                            card.prefs.defer(&card.path, one, now).map_err(|_| Fault::Stale { revision: one.revision })
                        }
                        Action::Reopen if row.reviewed || row.sleeping => {
                            let mut next = card.prefs.clone();
                            next.kept.remove(&receipt(one));
                            if let Some(entries) = next.delays.get_mut(one.project.as_str()) {
                                entries.remove(&receipt(one));
                            }
                            next.scans.remove(one.project.as_str());
                            card.prefs.replace(&card.path, &next).map_err(|_| Fault::Stale { revision: one.revision })
                        }
                        Action::Keep if matches!(card.asking, Some(Action::Keep)) => {
                            let mut next = card.prefs.clone();
                            // Retain receipts only for live revisions of this Project.
                            let live: std::collections::HashSet<_> = book.of(&one.owner, &one.project)
                                .map(receipt)
                                .collect();
                            let prefix = format!("{}/", one.project.as_str());
                            next.kept.retain(|key, _| !key.starts_with(&prefix) || live.contains(key));
                            next.scans.remove(one.project.as_str());
                            next.kept.insert(receipt(one), (one.made, now.max(one.changed).max(one.made)));
                            card.prefs.replace(&card.path, &next).map_err(|_| Fault::Stale { revision: one.revision })
                        }
                        Action::Forget => forget_confirmed(book, &fresh, one, matches!(card.asking, Some(Action::Forget))),
                        _ => Err(Fault::Stale { revision: one.revision }),
                    }
                }).map_err(|_| ())
            }
        };
        if result.is_err() {
            card.failed = true;
            card.batch = Default::default();
            card.asking = None;
            card.topics = None;
            card.positions.clear();
            card.rows.clear();
            card.offers.clear();
            card.retired.clear();
            card.selected = None;
            self.review = Some(card);
            cx.notify();
            return;
        }
        if matches!(action, Action::Renew(_) | Action::FlagOffer(_) | Action::Accept(_) | Action::Reject(_) | Action::Forget | Action::Retire | Action::Restore(_)) {
            self.assistants.forget_decisions();
            self.notes_reload();
            self.mend_waiting_hand_offs();
        }
        self.load_review(card.pane, card.tie, window, cx);
    }
}
