//! The workspace returns Waiting even for a grant-backed offer. Keep the
//! observed key across restart until the original round actually delivers.
use super::*;
use crate::assistant_tasks::phase::Outcome;
use crate::assistant_triggers::{active, event, file};

const PENDING: &str = "pending_active_work";
const LAST: &str = "last_active_work";

pub(super) fn offered(stores: &Stores, rule: &Trigger, stand: &Stand, packet: &str) -> Option<String> {
    if !rule.catches_up() || !event::sweep_tasks().contains(&rule.brief.as_str()) { return None }
    let work = active::snapshot(&stores.tasks.read(), &rule.assistant, &rule.project, &stand.host, &stand.account,
        Some(&rule.id.automation()), 12)?;
    (packet == format!("{}\n\n{}", rule.brief, work.text)).then_some(work.key)
}

impl Clock {
    // The trigger book exposes immutable rows outside the driver. Change
    // only extension fields under the store's lock, preserving unknown rows.
    fn sweep_fields(&self, seen: &Trigger, edit: impl FnOnce(&mut serde_json::Value)) {
        let Some(path) = &self.sweep_file else { return };
        let _turn = crate::install::hold(path);
        let file::Loaded { mut doc, found } = file::load(path);
        if found != file::Found::Read { return }
        let Some(row) = doc.triggers.iter_mut().find(|row| row.get("id").and_then(|id| id.as_str()) == Some(seen.id.as_str())) else { return };
        if serde_json::from_value::<Trigger>(row.clone()).as_ref().ok() != Some(seen) { return }
        edit(row);
        let Some(next) = doc.revision.checked_add(1) else { return };
        doc.revision = next;
        let _ = file::save(path, &doc);
    }

    pub(super) fn remember_sweep(&self, run: &Fresh, key: &str) {
        let book = self.triggers.read();
        let Some(rule) = book.get(&run.trigger) else { return };
        if rule.revision != run.revision || rule.cursor.seq != run.number
            || !book.receipt(&rule.id, run.number).is_some_and(|line| line.task.as_ref().is_some_and(|id| id.as_str() == run.operation)) {
            return;
        }
        self.sweep_fields(rule, |row| row[PENDING] = serde_json::json!([run.revision, run.number, key]));
    }

    pub(super) fn acknowledge_sweeps(&self) {
        if self.sweep_file.is_none() { return }
        let book = self.triggers.read();
        for rule in book.all().iter().filter(|rule| rule.is_enabled() && rule.catches_up()) {
            let Some(pending) = rule.other.get(PENDING) else { continue };
            let Ok((revision, n, key)) = serde_json::from_value::<(u64, u64, String)>(pending.clone()) else { continue };
            let line = book.receipt(&rule.id, n);
            let current = revision == rule.revision && line.is_some()
                && !book.receipts_of(&rule.id).any(|later| later.n > n && later.task.is_some());
            let delivered = current && line.and_then(|line| {
                let tasks = self.stores.tasks.read();
                let task = line.task_in(tasks.all())?;
                Some(task.round == 0 && task.outcome == Some(Outcome::Done) && matches!(task.delivery, Delivery::Delivered { .. })
                    && task.caller == rule.source && task.project == rule.project && task.access == Access::Read
                    && rule.approved.as_ref().is_some_and(|stand| drifted(task, stand).is_none()))
            }) == Some(true);
            if current && !delivered && line.is_some_and(|line| line.stage.is_open() || line.stage == Stage::Finished) { continue }
            self.sweep_fields(rule, |row| {
                if let Some(fields) = row.as_object_mut() {
                    fields.remove(PENDING);
                    if delivered { fields.insert(LAST.into(), key.into()); }
                }
            });
        }
    }
}
