//! Shared by the scheduled sweep, review preview and the decisions card.
//! The existing file is per assistant. Its older weekly flag remains the
//! default for a Project until someone chooses another interval.
use super::*;
use crate::assistant_memory::book::{review, review_policy};

impl Preferences {
    pub(in crate::workspace) fn for_owner(id: &crate::assistants::id::AssistantId) -> Option<Self> {
        Self::read(&path_of(id)).ok()
    }

    pub(in crate::workspace) fn threshold(&self, project: &str) -> u64 {
        self.setting(project).1.into()
    }

    pub(super) fn interval(&self, project: &str) -> u32 {
        self.intervals.get(project).copied().unwrap_or_else(|| if self.weekly.contains(project) { 7 } else { 1 })
    }

    pub(in crate::workspace) fn retention(&self, project: &str) -> u32 {
        self.retention.get(project).copied().unwrap_or(review::DEFAULT_DAYS as u32)
    }

    pub(super) fn valid_periods(&self) -> bool {
        self.intervals.values().all(|days| (1..=365).contains(days))
            && self.retention.values().all(|days| *days <= 365)
    }

    pub(super) fn change_period(&mut self, project: &str, action: Action) -> Result<(), ()> {
        match action {
            Action::Interval(days @ 1..=365) => {
                self.set_weekly(project, days == 7);
                if days != 1 && days != 7 {
                    self.intervals.insert(project.to_owned(), days);
                }
            }
            Action::Retention(days @ 0..=365) => {
                self.retention.insert(project.to_owned(), days);
            }
            _ => return Err(()),
        }
        self.scans.remove(project);
        Ok(())
    }

    pub(in crate::workspace) fn stale_offer(&self, one: &Decision, now: u64) -> bool {
        offered(one) && (review_policy::marked(one)
            || review::due(one.made.max(one.changed), 0, now, self.retention(one.project.as_str()).into()))
    }

    pub(in crate::workspace) fn reminder(&self, book: &Book, one: &Decision, now: u64) -> review::Review {
        let project = one.project.as_str();
        let days = if offered(one) { self.retention(project) } else { self.setting(project).1 };
        let mut status = book.review_after(one, now, days.into());
        if one.is_accepted() && self.kept_current(one) {
            status.due = false;
        }
        status
    }

    pub(in crate::workspace) fn kept_current(&self, one: &Decision) -> bool {
        self.kept.get(&receipt(one)).is_some_and(|&(made, time)| made == one.made && time >= one.changed.max(one.made))
    }
}

pub(super) fn path_of(owner: &crate::assistants::id::AssistantId) -> PathBuf {
    crate::config::data_dir().join("assistant-review").join(format!("{}.json", owner.as_str()))
}

impl Workspace {
    /// Review cadence belongs to one Project. A concurrent change in the
    /// other review surface wins over an older copy of these settings.
    pub(in crate::workspace) fn memory_period(&self, id: &crate::assistants::id::AssistantId,
        project: &crate::assistants::id::ProjectId, prefs: &Preferences, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let key = project.as_str();
        let (on, days) = prefs.setting(key);
        let selected = if on { prefs.interval(key) } else { 0 };
        let mut choices = crate::controls::segmented(self.theme);
        for (period, label) in [(0, tr!("Off")), (1, tr!("Daily")), (7, tr!("Weekly"))] {
            let (owner, target, shown) = (id.clone(), project.clone(), prefs.clone());
            let name = format!("assistant-tidy-period-{period}");
            let button = crate::controls::segment(SharedString::from(name.clone()), label, selected == period, self.theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    let Some(card) = this.assistants.notes.card.as_ref() else { return };
                    if card.id != owner || card.project() != Some(&target) || selected == period { return }
                    let mut next = shown.clone();
                    next.configure(target.as_str(), period != 0, days);
                    if period != 0 { next.set_weekly(target.as_str(), period == 7); }
                    let saved = Anchor::check(&this.assistants.store.inspect(), &owner, &target).is_ok()
                        && shown.replace(&path_of(&owner), &next).is_ok();
                    this.notes_reload();
                    if !saved && let Some(card) = this.assistants.notes.card.as_mut() {
                        card.fault = Some(tr!("Review unavailable").into());
                    }
                    cx.notify();
                }));
            choices = choices.child(probe::named(button, move || name));
        }
        choices.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_keep_their_project_consent_and_can_be_changed_after_reload() {
        let mut old: Preferences = serde_json::from_str(r#"{"days":11,"kept":{},"weekly":["west"],"projects":{"west":[true,8]}}"#).unwrap();
        assert_eq!(old.interval("west"), 7);
        assert_eq!(old.setting("east"), (false, 11));
        let path = crate::testkit::assistants::place("retention-legacy");
        let blank = Preferences::read(&path).unwrap();
        blank.replace(&path, &old).unwrap();
        let mut next = old.clone();
        next.change_period("west", Action::Interval(13)).unwrap();
        next.change_period("west", Action::Retention(19)).unwrap();
        old.replace(&path, &next).unwrap();
        assert!(old.replace(&path, &old).is_err());
        let again = Preferences::read(&path).unwrap();
        assert_eq!(again.interval("west"), 13);
        let mut active = again.clone();
        let start = 41;
        active.scans.insert("west".into(), (start, 74, 0));
        assert!(!active.pending("west", start + 13 * age::DAY - 1, 74));
        assert!(active.pending("west", start + 13 * age::DAY, 74));
        assert!(!active.pending("east", u64::MAX, 74));
        assert_eq!(again.retention("west"), 19);
        assert_eq!(again.retention("east"), review::DEFAULT_DAYS as u32);
        assert_eq!(again.setting("west"), (true, 8));
        assert!(old.change_period("west", Action::Interval(0)).is_err());
        assert!(old.change_period("east", Action::Retention(u32::MAX)).is_err());
    }

    #[test]
    fn expired_offers_can_be_renewed_in_the_same_project_but_never_become_decisions() {
        use crate::testkit::assistants as fixtures;
        use crate::assistant_memory::store::Memory;
        let mut snapshot = fixtures::empty();
        let draft = fixtures::of_project("Quill", "/work/glade");
        let project = draft.allowed[0].project.clone();
        let owner = snapshot.create(draft, 1).unwrap();
        let at = Anchor::check(&snapshot, &owner, &project).unwrap();
        let memory = Memory::at(fixtures::place("retention-items"));
        let path = fixtures::place("retention-policy");
        let mut prefs = Preferences::read(&path).unwrap();
        prefs.change_period(project.as_str(), Action::Retention(4)).unwrap();
        let start = 782;
        let end = start + 4 * age::DAY;
        let key = memory.change(|book, _| book.put_forward(&at, "Keep changelogs local", None, start)).unwrap();
        let view = memory.read();
        let one = view.get(&key).unwrap();
        assert!(!prefs.stale_offer(one, end - 1));
        assert!(prefs.stale_offer(one, end));
        memory.change(|book, _| resolve_offer(book, &snapshot, &at, one, Action::Renew(0), &prefs, &path, end)).unwrap();
        assert!(memory.change(|book, _| resolve_offer(book, &snapshot, &at, one, Action::Accept(0), &prefs, &path, end)).is_err());
        let next = memory.read();
        let fresh = next.get(&key).unwrap();
        assert!(offered(fresh) && !prefs.stale_offer(fresh, end));
        memory.change(|book, _| resolve_offer(book, &snapshot, &at, fresh, Action::Reject(0), &prefs, &path, end)).unwrap();
        assert!(memory.read().get(&key).is_none());
    }
}
