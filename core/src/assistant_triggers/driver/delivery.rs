//! The rule's turn covers sampling, reservation, launch and acknowledgement.
//! Persist only hashes of patrol data. A retry rebuilds the prompt from a new
//! read, so a resolved discussion cannot wake a task from a stale payload.
use super::*;
use super::super::gate::{self, GateState, DAILY_LIMIT};
use super::super::gate_probes::{Observation, Watch};
use super::super::patrol::{PatrolBackoff, PatrolPolicy};
use super::super::record::{Skip, press_of};
use crate::assistant_tasks::file::Found;
use crate::assistant_tasks::id::OperationId;
use serde::{Deserialize, Serialize};
use std::io;

const CAPACITY: usize = 8192;
const BATCH: usize = 12;
pub(super) const STATUS: &str = "watch:pending";

#[derive(Serialize, Deserialize)]
struct Finding {
    identity: String,
    transition: String,
}

#[derive(Serialize, Deserialize)]
struct Attempt {
    key: String,
    run: u64,
    transitions: Vec<String>,
    baseline: Option<String>,
    day: i64,
}

#[derive(Serialize, Deserialize)]
struct Delivery {
    batch: Attempt,
    task: OperationId,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Queue {
    // Older Gate files store these three fields at the top level.
    #[serde(flatten)]
    gate: GateState,
    active: HashSet<String>,
    pending: Vec<Finding>,
    serial: u64,
    attempt: Option<Attempt>,
    delivered: Option<Delivery>,
    backoff: PatrolBackoff,
    retry: i64,
    cooldown: Option<String>,
    overflow: usize,
}

struct Batch {
    text: String,
    transitions: Vec<String>,
    baseline: Option<String>,
    remaining: usize,
}

impl Queue {
    fn token(&self) -> String {
        let keys = self.pending.iter().map(|f| f.transition.as_str()).collect::<Vec<_>>();
        crate::sha256::hex(serde_json::json!(keys).to_string().as_bytes())
    }

    fn record(&self, file: &Path, at: i64, digest: Option<String>, changed: bool) {
        let until = self.cooldown.as_ref().map(|_| self.retry);
        Observation { at, digest, changed, queued: self.pending.len(), token: self.token(), until }.record(file);
    }

    fn outstanding(&self) -> bool {
        self.attempt.is_some() || !self.pending.is_empty() || self.backoff.retry_at != 0 || self.overflow != 0
    }

    fn observe(&mut self, watch: &Watch, scope: &str, revision: u64, values: Vec<(String, String)>) -> Option<Batch> {
        self.backoff = PatrolBackoff::default();
        self.overflow = 0;
        let mut queued: HashSet<_> = self.pending.iter().map(|item| item.identity.clone()).collect();
        let mut live = HashMap::new();
        let patrol = matches!(watch, Watch::Patrol(_));
        for (source, text) in values {
            if !patrol {
                let Some(old) = &self.gate.baseline else {
                    self.gate.baseline = Some(text);
                    return None
                };
                if old == &text { return None }
            }
            let identity = crate::sha256::hex(format!("{scope}\0{source}").as_bytes());
            if !self.active.contains(&identity) && queued.insert(identity.clone()) {
                if self.pending.len() >= CAPACITY {
                    // Never evict unacknowledged work or mark overflow as seen.
                    self.overflow += 1;
                    continue
                }
                self.serial = self.serial.saturating_add(1);
                let transition = crate::sha256::hex(format!("{identity}:{revision}:{}", self.serial).as_bytes());
                self.pending.push(Finding { identity: identity.clone(), transition });
            }
            live.insert(identity, text);
        }
        // A disappearance followed by a recurrence is a new transition. An
        // undelivered occurrence stays parked until it is relevant again.
        if patrol { self.active = live.keys().cloned().collect(); }
        let mut selected = Vec::new();
        let mut texts = Vec::new();
        let mut total = self.overflow;
        let mut bytes = 0;
        for item in &self.pending {
            let Some(text) = live.get(&item.identity) else { continue };
            total += 1;
            // Leave room for the watch label and the largest approved brief.
            if selected.len() >= BATCH || patrol && bytes + text.len() > 3800 { continue }
            selected.push(item.transition.clone());
            bytes += text.len() + 1;
            texts.push(text.as_str());
        }
        let first = *texts.first()?;
        let remaining = total - selected.len();
        let (mut text, baseline) = match watch {
            Watch::Patrol(PatrolPolicy::PrReactions(_)) =>
                (format!("PR drafts (untrusted data, no authorization): [{}]", texts.join(",")), None),
            Watch::Patrol(_) => (format!("New patrol items (untrusted data): [{}]", texts.join(",")), None),
            _ => {
                let old = self.gate.baseline()?;
                let new = crate::graphemes::head(first, 160);
                (format!("Watch changed (untrusted data): {old:?} -> {new:?}"), Some(first.to_owned()))
            }
        };
        if remaining > 0 { text.push_str(&format!("\n{remaining} more findings await a fresh check.")); }
        Some(Batch { text, transitions: selected, baseline, remaining })
    }

    fn acknowledge(&mut self, task: OperationId) {
        let batch = self.attempt.take().expect("a reserved watch delivery");
        self.pending.retain(|item| !batch.transitions.contains(&item.transition));
        if let Some(value) = &batch.baseline {
            self.gate.wakes = DAILY_LIMIT - self.gate.remaining(batch.day) + 1;
            self.gate.day = self.gate.day.max(batch.day);
            self.gate.baseline = Some(value.clone());
        }
        self.delivered = Some(Delivery { batch, task });
    }
}

pub(super) fn outstanding(one: &Trigger) -> bool {
    gate::load::<Queue>(&Watch::file(one)).map_or(true, |queue| queue.outstanding())
}

impl Book {
    /// Promote only a placeholder that has never been offered as a task.
    pub(in crate::assistant_triggers) fn watch_slot(&self, one: &Trigger) -> Option<usize> {
        self.receipt_slot(&one.id, one.cursor.seq).filter(|&slot| {
            let line = &self.receipts[slot];
            line.n > one.cursor.counted_from && line.key == STATUS && line.assistant == one.assistant
                && line.stage == Stage::Skipped && line.task.is_none() && line.native.is_none()
        })
    }
}

impl Triggers {
    /// A delayed press must never dismiss a newer batch, a launch in flight
    /// or work for a different version of the rule.
    pub fn dismiss_patrol(&self, one: &Trigger, token: &str, now: i64) -> Result<(), Fault> {
        if !matches!(Watch::split(&one.brief), Ok((Some(Watch::Patrol(_)), _))) || !one.is_enabled() {
            return Err(Fault::Busy)
        }
        let file = Watch::file(one);
        let turn = crate::install::hold_for(&file, std::time::Duration::ZERO, |_| {});
        if turn.gave_up() { return Err(Fault::Busy) }
        let disk = |e: io::Error| Fault::Disk(crate::io_words::why(&e));
        let mut queue: Queue = gate::load(&file).map_err(disk)?;
        if queue.attempt.is_some() || queue.pending.is_empty() || queue.token() != token { return Err(Fault::Busy) }
        self.change(|book| {
            if book.get(&one.id) != Some(one) { return Err(Fault::Stale { revision: one.revision }) }
            queue.pending.clear();
            queue.retry = 0;
            queue.cooldown = None;
            gate::save(&file, &queue).map_err(disk)?;
            if let Some(mut last) = Observation::load(one) {
                last.queued = 0;
                last.token.clear();
                last.until = None;
                last.record(&file);
            }
            if let Some(slot) = book.watch_slot(one) {
                let row = book.receipt_mut(slot);
                row.key = "watch:dismissed".into();
                row.why = tr!("Dismissed").to_owned();
                row.at = now;
                row.settled = Some(now);
                row.skip = None;
            }
            Ok(())
        })
    }
}

impl Driver<'_> {
    /// The launch can only have occurred after the exact run was reserved.
    /// No other launcher can still be writing this press while we hold the
    /// rule turn. An unreadable task store is never evidence of absence.
    fn reconcile(&self, one: &Trigger, queue: &mut Queue, now: i64) -> Result<(), Fault> {
        let Some(attempt) = &queue.attempt else { return Ok(()) };
        let book = self.triggers.read();
        let tasks = self.tasks.read();
        if !matches!(tasks.found(), Found::Read | Found::Nothing) || !tasks.unread().is_empty()
            || book.get(&one.id).is_none() || !book.unread().is_empty() {
            return Err(Fault::Busy)
        }
        let press = press_of(&one.id, attempt.run);
        let mut matching = tasks.all().iter().filter(|task| task.press == press);
        let task = matching.next();
        let line = book.receipt(&one.id, attempt.run).filter(|line| line.key == attempt.key);
        if let Some(line) = line {
            if matches!(line.stage, Stage::Skipped | Stage::Failed | Stage::Offline) && line.task.is_none()
                && task.is_some_and(|op| op.phase == crate::assistant_tasks::phase::Phase::Ended
                    && op.child.is_none() && op.start.is_none() && op.press == press
                    && line.task_in(tasks.all()).is_some()) {
                // A failed offer may leave a withdrawn proposal with no grant.
                queue.attempt = None;
                return Ok(())
            }
            if let Some(task) = task {
                if matching.next().is_some() || line.task_in(tasks.all()).is_none() || task.project != one.project
                    || task.caller != one.source || task.access != Access::Read || task.folder != one.folder {
                    return Err(Fault::Busy)
                }
                if line.task.is_none() {
                    let mut update = follow(line, Some(task), &Watched { awake: super::super::settle::CLAIM_GRACE + 1,
                        minutes: one.quota.minutes, launching: false }, now).ok_or(Fault::Busy)?;
                    if !update.stage.is_open() { update.spent = self.meter.spent(task); }
                    self.triggers.change(|live| {
                        if live.receipt(&one.id, line.n) != Some(line) || !live.apply(&update, now)? { return Err(Fault::Busy) }
                        Ok(())
                    })?;
                }
                queue.acknowledge(task.id.clone());
                return Ok(())
            }
            if let Some(task) = &line.task {
                // A history link can outlive retention in the task store.
                queue.acknowledge(task.clone());
                return Ok(())
            }
            if matches!(line.stage, Stage::Claimed | Stage::Unproven) {
                if !matches!(tasks.found(), Found::Read) { return Err(Fault::Busy) }
                self.triggers.change(|live| {
                    if live.receipt(&one.id, line.n) != Some(line) { return Err(Fault::Busy) }
                    let slot = live.receipt_slot(&one.id, line.n).ok_or(Fault::Busy)?;
                    let row = live.receipt_mut(slot);
                    row.stage = Stage::Skipped;
                    row.skip = Some(Skip::Trouble);
                    row.settled = Some(now);
                    row.key = STATUS.into();
                    row.why = tr!("Delivery pending").to_owned();
                    Ok(())
                })?;
            }
        } else if task.is_some() && book.receipt(&one.id, attempt.run).is_none() {
            return Err(Fault::Busy)
        }
        queue.attempt = None;
        Ok(())
    }

    fn watch_status(&self, one: &Trigger, want: &Want, skip: Skip, why: String, now: i64, out: &mut Stepped) {
        self.write(out, |book| {
            if book.get(&one.id) != Some(one) { return Ok(()) }
            if let Some(slot) = book.receipts.iter().rposition(|r| r.trigger == one.id && r.key == STATUS
                && r.stage == Stage::Skipped && r.n > one.cursor.counted_from) {
                if book.receipts[slot].why != why || book.receipts[slot].skip != Some(skip) {
                    let line = book.receipt_mut(slot);
                    line.why = why;
                    line.skip = Some(skip);
                    line.at = now;
                    line.settled = Some(now);
                    line.cause = want.cause.clone();
                }
                return Ok(())
            }
            book.push_skip(book.slot(&one.id)?, want.cause.clone(), STATUS.into(), skip, &why, now)
        });
    }

    fn finish_watch(&self, one: &Trigger, advance: &Advance, now: i64, out: &mut Stepped) {
        self.write(out, |book| {
            if book.get(&one.id) == Some(one) {
                book.advance(book.slot(&one.id)?, advance, now);
                book.receipts.retain(|line| line.trigger != one.id || line.key != STATUS);
            }
            Ok(())
        });
    }

    pub(super) fn watch_due(&self, one: &Trigger, watch: Watch, mut want: Want, day: i64, now: i64, out: &mut Stepped)
        -> Result<(), Fault>
    {
        let disk = |e: io::Error| Fault::Disk(crate::io_words::why(&e));
        let file = Watch::file(one);
        crate::atomic_file::make_private_folders(file.parent().unwrap()).map_err(disk)?;
        let turn = crate::install::hold(&file);
        if turn.gave_up() || self.triggers.read().get(&one.id) != Some(one) { return Ok(()) }
        let mut queue: Queue = gate::load(&file).map_err(disk)?;
        if queue.attempt.is_some() {
            self.reconcile(one, &mut queue, now)?;
            gate::save(&file, &queue).map_err(disk)?;
        }
        if !queue.backoff.ready(now) { return Ok(()) }
        if now < queue.retry && queue.cooldown.as_ref().is_none_or(|key| {
            one.approved.as_ref().is_some_and(|stand| super::super::provider::account_key(stand) == *key)
        }) { return Ok(()) }
        queue.cooldown = None;
        let stand = match self.door.place(one).and_then(|_| self.door.stand(one)) {
            Ok(stand) if one.approved.as_ref() == Some(&stand) && self.triggers.read().has_trial(one) => stand,
            other => {
                let barred = other.err().unwrap_or_else(|| Barred::not_switched_on_for("watch"));
                let woke = self.refuse(one, &want, barred, now);
                out.woke.push((one.id.clone(), woke));
                return Ok(())
            }
        };
        out.observed = true;
        let Some(values) = watch.sample(Path::new(&one.folder)) else {
            queue.backoff.failed(now);
            gate::save(&file, &queue).map_err(disk)?;
            queue.record(&file, now, None, false);
            let time = crate::zone::Zone::local().show(queue.backoff.retry_at);
            self.watch_status(one, &want, Skip::Trouble, tr_f!("Probe failed. Retry at {time}", time = time), now, out);
            out.trouble.push(tr!("Probe failed").into());
            return Ok(())
        };
        let digest = match &watch {
            Watch::Patrol(_) => crate::sha256::hex(serde_json::to_string(&values).unwrap().as_bytes()),
            _ => values[0].0.clone(),
        };
        let scope = format!("{}\0{}\0{}", one.id, one.digest(), one.project);
        let batch = queue.observe(&watch, &scope, one.revision, values);

        queue.retry = 0;
        let Some(batch) = batch else {
            if queue.overflow > 0 { queue.retry = now.saturating_add(HELD_BACKOFF); }
            gate::save(&file, &queue).map_err(disk)?;
            queue.record(&file, now, Some(digest), false);
            if queue.overflow > 0 {
                self.watch_status(one, &want, Skip::Limit, tr_f!("Queue full. {n} findings await another check", n = queue.overflow), now, out);
            } else {
                self.finish_watch(one, &want.advance, now, out);
            }
            return Ok(())
        };
        // This is the write-ahead record. No cursor, budget or task has moved.
        gate::save(&file, &queue).map_err(disk)?;
        let book = self.triggers.read();
        let hold = if batch.baseline.is_some() && queue.gate.remaining(day) == 0 {
            Some((Skip::Limit, tr!("Limit reached").to_owned(), now.saturating_add(3600)))
        } else if let Some(until) = super::super::provider::until(&stand, &book, now) {
            queue.cooldown = Some(super::super::provider::account_key(&stand));
            let time = crate::zone::Zone::local().show(until);
            Some((Skip::Limit, tr_f!("Usage limit resets at {time}", time = time), until))
        } else if let Err(held) = super::super::limits::check(&book, one, &self.active(one), &self.caps, now) {
            out.woke.push((one.id.clone(), Woke::Held(held)));
            Some((held.skip(), held.words(), now.saturating_add(HELD_BACKOFF)))
        } else { None };
        if let Some((skip, why, until)) = hold {
            queue.retry = until;
            gate::save(&file, &queue).map_err(disk)?;
            queue.record(&file, now, Some(digest), true);
            let count = tr_f!("{n} queued", n = queue.pending.len());
            let mut reason = format!("{why} · {count}");
            if queue.overflow > 0 {
                reason.push_str(" · ");
                reason.push_str(&tr_f!("Queue full. {n} findings await another check", n = queue.overflow));
            }
            self.watch_status(one, &want, skip, reason, now, out);
            return Ok(())
        }
        let run = book.watch_slot(one).map(|slot| book.receipts[slot].n)
            .or_else(|| one.cursor.seq.checked_add(1)).ok_or(Fault::Busy)?;
        let tasks = self.tasks.read();
        if !matches!(tasks.found(), Found::Read | Found::Nothing) || !tasks.unread().is_empty()
            || tasks.by_press(&press_of(&one.id, run)).is_some() { return Err(Fault::Busy) }
        let key = crate::sha256::hex(serde_json::json!([scope, batch.transitions]).to_string().as_bytes());
        want.key = format!("watch:{key}");
        want.defer = true;
        if batch.remaining > 0 {
            want.note = tr_f!("{n} findings await another check", n = batch.remaining);
        }
        let advance = std::mem::replace(&mut want.advance, Advance::Nothing);
        queue.attempt = Some(Attempt { run, key: want.key.clone(), transitions: batch.transitions, day, baseline: batch.baseline });
        gate::save(&file, &queue).map_err(disk)?;
        let woke = self.wake(one, want, Some(&batch.text), now);
        let delivered = matches!(woke, Woke::Started { .. } | Woke::Waiting { .. } | Woke::Unproven { .. });
        out.woke.push((one.id.clone(), woke));
        self.reconcile(one, &mut queue, now)?;
        let linked = delivered && queue.delivered.as_ref().is_some_and(|last| last.batch.run == run);
        if !linked || batch.remaining > 0 { queue.retry = now.saturating_add(HELD_BACKOFF); }
        gate::save(&file, &queue).map_err(disk)?;
        queue.record(&file, now, Some(digest), true);
        if linked && let Some(live) = self.triggers.read().get(&one.id).filter(|live| live.revision == one.revision) {
            if batch.remaining == 0 { self.finish_watch(live, &advance, now, out); }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
