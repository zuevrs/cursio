//! The doing: what the clock, the disk, GitHub and a person say, turned into claims, runs and words, in the order that keeps every promise of this module.
//!
//! A `Driver` is handed the places it works through (the triggers' file, the tasks' file, the door that makes a run, the eyes that look at files, a meter of cost) and is asked, from outside, to
//! `step` (what is due by the clock or by the files), to hear GitHub (`github`), to run one by hand (`run_now`), to switch on (`enable`, `resume`), to follow what became of the runs (`settle`, also
//! done at every step), and to say how things stand (`statuses`, `notices`). It starts no thread and no timer: a caller that wires it in calls `step` as often as it likes, and a caller that never
//! does costs nothing.
//!
//! In every path the order is the same, and a model is asked only at the end of it:
//!
//! 1. a trigger that is not ON is not looked at (switched off, paused and done ones cost nothing: no disk, no clock arithmetic past the state);
//! 2. the event is found by cheap local means: arithmetic on the clock, a fingerprint of the files, a news item from the listener of GitHub. An unchanged fingerprint, a moment handled already, a
//!    news item heard a moment ago and an event that is outside the project end here, with nothing written and nothing woken;
//! 3. what the trigger would run as is asked, and compared with what it was switched on for; a change pauses it;
//! 4. the place is claimed in the file, whole or not at all (`claim`): limits, duplicates and the run that is not over are decided there, under the file's turn;
//! 5. only then, after what the trigger would run as is asked once more (the assistant can be changed while the place is taken, which the trigger's own revision does not say), is the run handed out,
//!    as a task, through the door (`door`), and what came of it is written (`landing`). The door holds the task it writes to what the trigger was switched on for, so that a change between the last look
//!    and the writing of the task is refused too, and the task is taken back.
//!
//! What the driver remembers in memory only is what must not outlive the program: when a file was last looked at, which content was seen, how long a run was seen going while the computer was awake,
//! which claims this program is starting now. Everything else is in the file, so that a restart changes nothing.

use super::book::Book;
use crate::assistants::holder::Activation;
use super::claim::{Advance, CHANGED_SINCE, Decision, Granted, Want};
use super::door::{Barred, Door, Launched, Shot};
use super::event::{self, GITHUB_AT_ONCE, GITHUB_MEMORY, Source};
use super::limits::{Active, Caps, Held};
use super::make::zone_of;
use super::notice::Notice;
use super::preview::Preview;
use super::record::{Cause, Pause, Quota, Spent, Stage, Stand, State, Trigger, TriggerId};
use super::settle::{Watched, follow};
use super::status::{Looked, Status};
use super::store::Triggers;
use super::watch::{Cache, Eyes, LOOK_EVERY, Trouble};
use super::{Fault, one_line};
use crate::assistant_tasks::record::{Access, Operation, Origin};
use crate::assistant_tasks::store::Tasks;
use crate::gitops::PrEvent;
use crate::schedule::{self, Spec};
use crate::scheduler::github::Heard;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The longest gap, in seconds, between two steps that still counts as time that the computer was awake: a longer one is a sleep, a stall or a clock that jumped, and no run is held to it.
pub const STEP_GAP: i64 = 30;
/// How long, in seconds, a change of files that was held back is left alone before it is looked at again.
const HELD_BACKOFF: i64 = 60;
/// How long, in seconds, a look that could not be made is left alone before it is tried again.
const TROUBLE_BACKOFF: i64 = 60;

/// What a run of a trigger cost, as far as anyone can say: the agent's own report of its Thread, where it gives one.
pub trait Meter: Sync {
    fn spent(&self, task: &Operation) -> Option<Spent>;
}

/// What one wake came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Woke {
    /// A Thread was started for the run `n`.
    Started { n: u64 },
    /// The run `n` is written down and waits for a person's yes: nothing runs.
    Waiting { n: u64, why: String },
    /// A start may have been made and cannot be told: it is not made again.
    Unproven { n: u64, why: String },
    /// Nothing was started, for certain: the run `n` was claimed first, or none was.
    Refused { n: Option<u64>, barred: Barred },
    /// A limit or a run that is not over holds it back; a line says so, and nothing woke.
    Held(Held),
    /// The same event was handled already: nothing was written and nothing woke.
    Duplicate,
    /// The trigger is not in a state to wake, or was changed meanwhile: nothing was written.
    Quiet(&'static str),
    /// A file or the disk would not let it be written down, so nothing was started.
    Trouble(String),
}

/// What one step did, for a test and for a log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stepped {
    /// How many looks at files were made.
    pub looks: u32,
    pub woke: Vec<(TriggerId, Woke)>,
    /// How many times of a trigger passed with the computer not there, and were written as one line each.
    pub missed: u32,
    /// How many receipts were brought up to date with their tasks.
    pub settled: usize,
    pub trouble: Vec<String>,
}

pub(super) mod clock;
mod scan;
use scan::Mind;

// Stored alongside the fingerprint so all windows observe the same resume,
// even if the assistant was paused and resumed between two polls.
const FILE_ACTIVATION: &str = "files_active_since";

#[derive(Default)]
struct Memory {
    last: Option<i64>,
    per: HashMap<TriggerId, Mind>,
    awake: HashMap<(TriggerId, u64), clock::Observed>,
    launching: HashSet<(TriggerId, u64)>,
}

impl Memory {
    fn mind(&mut self, id: &TriggerId) -> &mut Mind {
        self.per.entry(id.clone()).or_default()
    }
}

/// What a driver keeps in memory between its steps (the looks that were made, the changes that are waited on, the moment of the last step), to be handed to the driver that makes the next step: a
/// caller that cannot hold one driver for good (it makes one on a thread of its own for each step) would otherwise wait for a quiet file for ever and read every file at every step.
#[derive(Default)]
pub struct Remembered(Memory);

/// Whether two spellings of a project's folder are the same place.
fn same_folder(one: &str, other: &str) -> bool {
    one == other
        || matches!((crate::os_fs::canonical(one), crate::os_fs::canonical(other)), (Ok(first), Ok(second)) if first == second)
}

/// What a run is told of what woke it, for the news that the brief cannot know.
fn github_line(event: PrEvent, numbers: &[u64]) -> String {
    let list = numbers.iter().map(|number| format!("#{number}")).collect::<Vec<_>>().join(", ");
    match event {
        PrEvent::Opened => format!("GitHub: pull request {list} was opened in this project's repository."),
        PrEvent::ReviewRequested => format!("GitHub: a review of pull request {list} was asked of you."),
        PrEvent::ChecksFailed => format!("GitHub: the checks of pull request {list} failed."),
    }
}

/// The text a run starts from: the brief, and the line that says what woke it where it was news.
fn packet_of(one: &Trigger, line: Option<&str>) -> String {
    let brief = super::gate_probes::Watch::split(&one.brief).map_or(one.brief.as_str(), |(_, body)| body);
    match line {
        Some(line) => format!("{brief}\n\n{line}"),
        None => brief.to_owned(),
    }
}

/// The places a driver works through, and what it remembers.
pub struct Driver<'a> {
    pub triggers: &'a Triggers,
    pub tasks: &'a Tasks,
    pub door: &'a dyn Door,
    pub eyes: &'a dyn Eyes,
    pub meter: &'a dyn Meter,
    pub caps: Caps,
    memory: Mutex<Memory>,
}

impl Triggers {
    /// A draft made before the first conversation has no destination for
    /// approvals. Bind it exactly once, before issuing its first trial.
    pub(crate) fn bind_draft(&self, seen: &Trigger, caller: crate::assistant_tasks::record::Caller, now: i64) -> Result<(), Fault> {
        self.change(|book| {
            let at = book.slot(&seen.id)?;
            if book.get(&seen.id) != Some(seen) || seen.source.binding.is_some() || caller.binding.is_none()
                || !caller.host.is_empty() || seen.approved.is_some() || seen.trial.is_some()
                || !matches!(seen.state, State::Disabled) || book.is_busy(&seen.id)
                || seen.source.thread != format!("background-{}-{}", seen.assistant, seen.project)
            {
                return Err(Fault::Stale { revision: seen.revision })
            }
            let one = book.trigger_mut(at);
            one.source = caller;
            one.revision += 1;
            one.changed = now;
            Ok(())
        })
    }
}

impl<'a> Driver<'a> {
    pub fn new(triggers: &'a Triggers, tasks: &'a Tasks, door: &'a dyn Door, eyes: &'a dyn Eyes, meter: &'a dyn Meter, caps: Caps) -> Driver<'a> {
        Driver { triggers, tasks, door, eyes, meter, caps, memory: Mutex::new(Memory::default()) }
    }

    fn lock(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// This driver, with what an earlier one over the same files remembered.
    pub fn remembering(self, past: Remembered) -> Driver<'a> {
        Driver { memory: Mutex::new(past.0), ..self }
    }

    /// What this driver remembers, to be handed to the next one.
    pub fn into_remembered(self) -> Remembered {
        Remembered(self.memory.into_inner().unwrap_or_else(PoisonError::into_inner))
    }

    /// Writes a change to the file; a fault of the file is told in `out` once, and the caller goes on without the change.
    fn write<T>(&self, out: &mut Stepped, change: impl FnOnce(&mut Book) -> Result<T, Fault>) -> Option<T> {
        match self.triggers.change(change) {
            Ok(value) => Some(value),
            Err(fault) => {
                let words = one_line(&fault.to_string());
                if !out.trouble.contains(&words) {
                    out.trouble.push(words);
                }
                None
            }
        }
    }

    /// How long since the last step, in seconds, if it was short enough to be time that the computer was awake; the moment of this step is kept.
    fn tick(&self, now: i64) -> i64 {
        let mut memory = self.lock();
        let gap = match memory.last {
            Some(last) if now > last && now.saturating_sub(last) <= STEP_GAP => now.saturating_sub(last),
            _ => 0,
        };
        memory.last = Some(now);
        gap
    }

    /// The tasks that use a place now, as the task layer says: the ones of this trigger, of its assistant (its helpers and their children among them) and all of them.
    fn active(&self, one: &Trigger) -> Active {
        let tasks = self.tasks.read();
        let automation = one.id.automation();
        let mut active = Active::default();
        for task in tasks.all().iter().filter(|task| task.is_active()) {
            active.all += 1;
            if task.owner == one.assistant {
                active.assistant += 1;
            }
            if matches!(&task.origin, Origin::Scheduled { automation: of, .. } if *of == automation) {
                active.trigger += 1;
            }
        }
        active
    }

    /// Does what a step does: brings the receipts up to date with their tasks, then looks at every trigger that is on and takes the events that are due.
    pub fn step(&self, now: i64) -> Stepped {
        let mut out = Stepped::default();
        let gap = self.tick(now);
        out.settled = self.settle_at(now, gap, &mut out.trouble);
        let book = self.triggers.read();
        for one in book.all().iter().filter(|one| one.is_enabled() && !crate::assistant_availability::paused(one.assistant.as_str())) {
            match Source::parse(&one.when) {
                Ok(Source::Time(spec)) => self.time(one, &spec, now, &mut out),
                Ok(Source::Files { glob, debounce }) => self.files(one, &glob, debounce, &book, now, &mut out),
                Ok(Source::Github(_)) | Err(_) => {}
            }
        }
        out
    }

    /// A time: the latest moment that is due and was not handled, run if it is on time, or written down as missed if the computer was not there for it.
    fn time(&self, one: &Trigger, spec: &Spec, now: i64, out: &mut Stepped) {
        let Ok(zone) = zone_of(one.tz.as_deref()) else { return };
        let State::Enabled { since } = one.state else { return };
        let handled = clock::boundary(since, one.cursor.handled);
        let once = matches!(spec, Spec::Once { .. });
        let Some(moment) = clock::due(spec, &zone, handled, now) else {
            if once && let Some(at) = schedule::instant_of(spec, &zone).filter(|at| *at <= handled.min(now)) {
                self.write(out, |book| {
                    if book.get(&one.id) == Some(one) {
                        book.over(&one.id, at, now)?;
                    }
                    Ok(())
                });
            }
            return;
        };
        // The Computer can stay awake through an assistant pause. A recent
        // tick inside that pause is a manual choice even after a restart.
        let Ok(active_since) = crate::assistant_availability::active_since(one.assistant.as_str()) else { return };
        if !clock::launch_at(&moment, active_since, &zone, now, one.catches_up()) {
            if self.write(out, |book| {
                if book.get(&one.id) != Some(one) {
                    return Ok(false);
                }
                book.missed(&one.id, moment.due, moment.passed, once, now)?;
                Ok(true)
            }) == Some(true) {
                out.missed += 1;
            }
            return;
        }
        let want = Want {
            trigger: one.id.clone(),
            cause: Cause::Time { due: moment.due },
            key: event::time_key(moment.due),
            advance: Advance::Time { due: moment.due, once },
            memory: 0,
            defer: false,
            active: Active::default(),
            passed: moment.passed,
            seen: one.revision,
            note: String::new(),
        };
        use super::gate_probes::Watch;
        let mut delta = None;
        let mut turn = None;
        if one.brief.starts_with("[watch ") {
            let Ok((Some(watch), _)) = Watch::split(&one.brief) else { return };
            if once || one.access != Access::Read { return }
            let checked = self.door.place(one).and_then(|_| self.door.stand(one));
            let barred = match checked {
                Ok(stand) if one.approved.as_ref() == Some(&stand) && self.triggers.read().has_trial(one) => None,
                Ok(_) => Some(Barred::not_switched_on_for("watch")),
                Err(Barred::Trouble(_)) => return,
                Err(reason) => Some(reason),
            };
            if let Some(reason) = barred {
                let woke = self.refuse(one, &want, reason, now);
                out.woke.push((one.id.clone(), woke));
                return
            }
            // Serialize windows per rule, without blocking edits to other triggers.
            let file = Watch::file(one);
            if let Err(error) = crate::atomic_file::make_private_folders(file.parent().unwrap()) {
                out.trouble.push(crate::io_words::why(&error));
                return
            }
            let held = crate::install::hold(&file);
            if held.gave_up() || self.triggers.read().get(&one.id) != Some(one) { return }
            turn = Some(held);
            delta = match watch.poll(one, zone.local_of(now).div_euclid(86400), moment.due, now) {
                Ok(value) => value,
                Err(error) => { out.trouble.push(crate::io_words::why(&error)); None }
            };
            if delta.is_none() {
                self.write(out, |book| {
                    if book.get(&one.id) == Some(one) {
                        let at = book.slot(&one.id)?;
                        book.advance(at, &want.advance, now);
                    }
                    Ok(())
                });
                return
            }
        }
        let woke = self.wake(one, want, delta.as_deref(), now);
        drop(turn);
        out.woke.push((one.id.clone(), woke));
    }

    /// Files: a look, at most every `LOOK_EVERY` seconds, and an event only when the fingerprint differs from what was last handled and has stayed so for `debounce`.
    fn files(&self, one: &Trigger, glob: &str, debounce: i64, book: &Book, now: i64, out: &mut Stepped) {
        // A quiet watch may never reach dispatch. Retire a lost approval
        // before reading the project, even on the first scan after restart.
        let missing = if one.approved.is_none() {
            Some("approval")
        } else if !book.has_trial(one) {
            Some("trial")
        } else {
            None
        };
        if let Some(what) = missing {
            self.blocked_watch(one, &Barred::not_switched_on_for(what), false, now, out);
            return;
        }
        let assistant = one.assistant.as_str();
        let Some(period) = Activation::read(assistant) else { return };
        let activation = period.baseline().map(serde_json::Value::from);
        let rebase = one.other.get(FILE_ACTIVATION) != activation.as_ref();
        let (ticket, mut cache) = {
            let mut memory = self.lock();
            let mind = memory.mind(&one.id);
            let Some(ticket) = mind.begin(one.revision, now) else {
                return;
            };
            (ticket, std::mem::take(&mut mind.cache))
        };
        let seen = match self.door.place(one) {
            Ok(()) => {
                out.looks += 1;
                self.eyes.look(Path::new(&one.folder), glob, &mut cache)
            }
            Err(barred) => {
                if self.lock().mind(&one.id).complete(ticket, now, false) {
                    self.blocked_watch(one, &barred, matches!(&barred, Barred::Trouble(_)), now, out);
                }
                return;
            }
        };
        // Do not attribute a scan spanning a pause to either active period.
        if !period.holds(assistant) {
            self.lock().mind(&one.id).complete(ticket, now, false);
            return;
        }
        let baseline = one.cursor.baseline.as_deref().filter(|_| !rebase);
        let absorb = one.access == Access::Edit && book.is_busy(&one.id);
        let (fingerprint, news, ready) = {
            let mut memory = self.lock();
            let mind = memory.mind(&one.id);
            if !mind.complete(ticket, now, seen.is_ok()) {
                return;
            }
            mind.cache = cache;
            let fingerprint = match seen {
                Ok(seen) => seen.fingerprint,
                Err(trouble) => {
                    drop(memory);
                    return self.trouble_of_look(one, &trouble, now, out);
                }
            };
            let news = baseline.is_some_and(|base| base != fingerprint);
            mind.looked.looks = mind.looked.looks.saturating_add(1);
            mind.looked.at = now;
            mind.looked.news = news;
            let ready = if !news || absorb {
                // A run that edits files must not wake itself.
                mind.looked.quiet = mind.looked.quiet.saturating_add(1);
                mind.pending = None;
                false
            } else {
                // A quota hold leaves the change pending. A run in another window consumes it.
                let recent = scan::recent_runs(book.receipts(), one, &fingerprint, now);
                mind.ready(&fingerprint, now, debounce, baseline, recent)
            };
            (fingerprint, news, ready)
        };
        if baseline.is_none() || (news && absorb) {
            self.write(out, |book| {
                // A slow scan can finish after a pause, a new glob or another claim.
                if book.get(&one.id) == Some(one) && period.holds(assistant) {
                    book.set_baseline(&one.id, &fingerprint)?;
                    if rebase {
                        let at = book.slot(&one.id)?;
                        let live = book.trigger_mut(at);
                        if let Some(value) = activation {
                            live.other.insert(FILE_ACTIVATION.into(), value);
                        } else {
                            live.other.remove(FILE_ACTIVATION);
                        }
                    }
                }
                Ok(())
            });
            return;
        }
        if !ready {
            return;
        }
        let want = Want {
            trigger: one.id.clone(),
            cause: Cause::Files,
            key: event::files_key(&fingerprint),
            advance: Advance::Baseline(fingerprint),
            memory: 0,
            defer: true,
            active: Active::default(),
            passed: 0,
            seen: one.revision,
            note: String::new(),
        };
        let line = format!("Files that match `{glob}` changed in this project.");
        let woke = self.wake_batch(one, want, Some(&line), None, now, period);
        {
            let mut memory = self.lock();
            let mind = memory.mind(&one.id);
            if mind.latest(ticket) {
                match &woke {
                    Woke::Started { .. } => mind.rearm(now),
                    Woke::Held(_) => mind.next_look = now.saturating_add(HELD_BACKOFF),
                    // A definite non-start already has a durable retry delay in
                    // recent_runs. Keep observing other edits during that delay.
                    Woke::Refused { barred: Barred::Trouble(_), .. } => {
                        mind.pending = None;
                        mind.next_look = now.saturating_add(TROUBLE_BACKOFF);
                    }
                    Woke::Quiet(_) | Woke::Trouble(_) => {}
                    _ => mind.pending = None,
                }
            }
        }
        out.woke.push((one.id.clone(), woke));
    }

    /// A look that could not be made: a glob that is too broad pauses the trigger (a look that was cut would take the part for the whole); anything else is one line, and the next try is later.
    fn trouble_of_look(&self, one: &Trigger, trouble: &Trouble, now: i64, out: &mut Stepped) {
        match trouble {
            Trouble::TooBroad(words) => {
                let paused = self.write(out, |book| {
                    if book.get(&one.id) != Some(one) {
                        return Ok(false);
                    }
                    book.pause(&one.id, Pause::TooBroad, words, now)?;
                    Ok(true)
                });
                if paused == Some(true) {
                    out.woke.push((one.id.clone(), Woke::Quiet(Pause::TooBroad.words())));
                }
            }
            Trouble::Missing(words) | Trouble::Unreadable(words) => {
                let barred = Barred::Trouble(words.clone());
                self.blocked_watch(one, &barred, matches!(trouble, Trouble::Missing(_)), now, out);
            }
        }
    }

    fn blocked_watch(&self, one: &Trigger, barred: &Barred, offline: bool, now: i64, out: &mut Stepped) {
        let changed = self.write(out, |book| {
            if book.get(&one.id) != Some(one) || crate::assistant_availability::paused(one.assistant.as_str()) {
                return Ok(false);
            }
            let before = one.cursor.seq;
            book.barred(&one.id, Cause::Files, "files:trouble".to_string(), &Advance::Nothing, barred, now)?;
            // The folder may return with different contents. Never replay
            // changes from the interval in which the project was offline.
            if offline && one.cursor.baseline.is_some() {
                let at = book.slot(&one.id)?;
                book.trigger_mut(at).cursor.baseline = None;
                return Ok(true);
            }
            Ok(book.get(&one.id).is_some_and(|live| !live.is_enabled() || live.cursor.seq != before))
        });
        // The window redraws from the step result. A pause can stop the clock
        // here, so there may be no later dispatch to reveal that change.
        if changed == Some(true) {
            out.woke.push((one.id.clone(), Woke::Refused { n: None, barred: barred.clone() }));
        }
    }

    /// What the listener of GitHub heard, handed to the triggers that wait for it in the folder it was heard in. A pull request that was heard a moment ago is the same news; more than one at once is one run.
    pub fn github(&self, heard: &[Heard], now: i64) -> Stepped {
        let mut out = Stepped::default();
        let book = self.triggers.read();
        for news in heard {
            for one in book.all().iter().filter(|one| one.is_enabled()) {
                let Some(period) = Activation::read(one.assistant.as_str()) else { continue };
                let Ok(Source::Github(event)) = Source::parse(&one.when) else { continue };
                if event != news.event || self.door.place(one).is_err() || !same_folder(&one.folder, &news.folder) {
                    continue;
                }
                match &news.outcome {
                    Err(trouble) => {
                        let barred = Barred::Trouble(format!("GitHub could not be asked: {}", trouble.words));
                        let cause = Cause::Github { event: event.word().to_string(), number: 0 };
                        self.write(&mut out, |book| book.barred(&one.id, cause, format!("github:{}", trouble.kind), &Advance::Nothing, &barred, now));
                    }
                    Ok(numbers) if numbers.is_empty() => {}
                    Ok(numbers) => {
                        let first = numbers[0];
                        let want = Want {
                            trigger: one.id.clone(),
                            cause: Cause::Github { event: event.word().to_string(), number: first },
                            key: event::github_key(event, first),
                            advance: Advance::Nothing,
                            memory: GITHUB_MEMORY,
                            defer: false,
                            active: Active::default(),
                            passed: 0,
                            seen: one.revision,
                            note: String::new(),
                        };
                        let woke = self.wake_batch(one, want, None, Some((event, numbers)), now, period);
                        out.woke.push((one.id.clone(), woke));
                    }
                }
            }
        }
        out
    }

    /// An event is a wake: what the trigger would run as is asked and compared with what it was switched on for, the place is claimed in the file, and only then is the run handed out.
    fn wake(&self, one: &Trigger, want: Want, line: Option<&str>, now: i64) -> Woke {
        let Some(period) = Activation::read(one.assistant.as_str()) else {
            return Woke::Refused { n: None, barred: Barred::Trouble(tr!("This assistant is paused").to_string()) };
        };
        self.wake_batch(one, want, line, None, now, period)
    }

    fn wake_batch(&self, one: &Trigger, mut want: Want, line: Option<&str>, batch: Option<(PrEvent, &[u64])>, now: i64, period: Activation<'_>) -> Woke {
        if !want.cause.by_hand() && one.approved.is_none() {
            return self.refuse(one, &want, Barred::not_switched_on_for("approval"), now);
        }
        // Leave the due moment unclaimed while a mount is offline. The normal
        // lateness window still applies when it comes back.
        let stand = match self.door.stand(one) {
            Err(barred @ Barred::Trouble(_)) => return Woke::Refused { n: None, barred },
            Ok(stand) => stand,
            Err(barred) => return self.refuse(one, &want, barred, now),
        };
        // What a person asks for is their own act, as things are now: only a run that comes by itself is held to what the trigger was switched on for.
        let held_to = one.approved.as_ref().filter(|_| !want.cause.by_hand());
        if let Some(approved) = held_to
            && let Some(what) = approved.differs(&stand)
        {
            return self.refuse(one, &want, Barred::not_switched_on_for(what), now);
        }
        let sweep = if one.catches_up() && event::sweep_tasks().contains(&one.brief.as_str()) {
            let Some(work) = super::active::snapshot(&self.tasks.read(), &one.assistant, &one.project,
                &stand.host, &stand.account, Some(&one.id.automation()), 12) else {
                return Woke::Trouble("Cannot read active work".into());
            };
            Some(work)
        } else { None };
        want.active = self.active(one);
        let (decision, news) = match self.triggers.change(|book| {
            if !period.holds(one.assistant.as_str()) || book.get(&want.trigger).is_none_or(|live| live.assistant != one.assistant) {
                return Ok((Decision::Quiet(CHANGED_SINCE), None));
            }
            // A check requested by hand must not follow a competing claim made during preflight.
            if (want.cause.by_hand() || matches!(want.cause, Cause::Files)) && book.get(&one.id) != Some(one) {
                return Ok((Decision::Quiet(CHANGED_SINCE), None));
            }
            if !want.cause.by_hand() && !book.has_trial(one) {
                if book.get(&one.id) == Some(one) {
                    let barred = Barred::not_switched_on_for("trial");
                    book.barred(&one.id, want.cause.clone(), want.key.clone(), &want.advance, &barred, now)?;
                }
                return Ok((Decision::Quiet(CHANGED_SINCE), None));
            }
            if let Some(work) = &sweep && !want.cause.by_hand() {
                if book.get(&one.id) != Some(one) { return Ok((Decision::Quiet(CHANGED_SINCE), None)); }
                let last = one.other.get(super::active::LAST).and_then(|v| v.as_str());
                if last == Some(&work.key) || last.is_none() && work.empty {
                    book.advance(book.slot(&one.id)?, &want.advance, now);
                    return Ok((Decision::Quiet("Active work is unchanged"), None));
                }
            }
            let Some((event, numbers)) = batch else {
                return book.decide(&want, &self.caps, now).map(|decision| (decision, None));
            };
            book.decide_news(&mut want, &self.caps, event, numbers, now)
        }) {
            Ok(result) => result,
            Err(fault) => return Woke::Trouble(one_line(&fault.to_string())),
        };
        match decision {
            Decision::Go(granted) => self.start(one, &granted, &want.advance, news.as_deref().or(line), held_to, now, period, sweep.as_ref().map(|work| (work, &stand))),
            Decision::Duplicate => Woke::Duplicate,
            Decision::Held(held) => Woke::Held(held),
            Decision::Quiet(why) => Woke::Quiet(why),
        }
    }

    /// A wake that could not be made a run before anything was claimed. What a person asked for is answered and nothing is written; an event is written down once and used up. Where the trigger was changed,
    /// switched off or paused after the wake was read, nothing is written either (a claim of it writes nothing too): a one-time trigger is not done, and an event is not used up, by a refusal that is of what
    /// the trigger used to be.
    fn refuse(&self, observed: &Trigger, want: &Want, barred: Barred, now: i64) -> Woke {
        if !want.cause.by_hand() {
            let written = self.triggers.change(|book| {
                if book.get(&want.trigger) != Some(observed) || crate::assistant_availability::paused(observed.assistant.as_str()) {
                    return Ok(false);
                }
                book.barred(&want.trigger, want.cause.clone(), want.key.clone(), &want.advance, &barred, now).map(|()| true)
            });
            match written {
                Ok(true) => {}
                Ok(false) => return Woke::Quiet(CHANGED_SINCE),
                Err(fault) => return Woke::Trouble(one_line(&fault.to_string())),
            }
        }
        Woke::Refused { n: None, barred }
    }

    /// Asks again, now that the place is taken and before anything is handed out, whether what the trigger would run as is still what it was switched on for (`held_to`; none for a run that a person
    /// asked for). The trigger cannot have been changed since the wake was read (`Want::seen`), but the assistant can: a person who gives it another agent or model, puts it away or takes its Project
    /// back in this moment has not said yes to a run as that one, and the door would take it as it is then. What is refused here is written on the claim, as every refusal of a launch is. This look
    /// spares a task that would be written and taken back; it is not what binds the run: the door holds the task it writes to the same stand (`Shot::held_to`), a look that cannot be changed in between.
    fn unchanged(&self, current: &Book, one: &Trigger, held_to: Option<&Stand>) -> Option<Barred> {
        let approved = held_to?;
        if !current.get(&one.id).is_some_and(|live| {
            live.revision == one.revision && live.approved.as_ref() == Some(approved) && current.has_trial(live)
        }) {
            return Some(Barred::not_switched_on_for("approval"));
        }
        match self.door.stand(one) {
            Ok(stand) => approved.differs(&stand).map(Barred::not_switched_on_for),
            Err(barred) => Some(barred),
        }
    }

    /// Hands the run out, outside the file, and writes what came of it.
    fn start(&self, one: &Trigger, granted: &Granted, advance: &Advance, line: Option<&str>, held_to: Option<&Stand>, now: i64, period: Activation<'_>,
        sweep: Option<(&super::active::Work, &Stand)>) -> Woke {
        let n = granted.n;
        let key = (one.id.clone(), n);
        let packet = packet_of(one, sweep.map(|(work, _)| work.text.as_str()).or(line));
        self.lock().launching.insert(key.clone());
        let current = self.triggers.read();
        // Another window may already have recovered this claim while this
        // worker was suspended. Its decision is final even without a task.
        if !current.receipt(&one.id, n).is_some_and(|line| {
            line.assistant == one.assistant && line.stage == Stage::Claimed && line.task.is_none()
        }) || !current.get(&one.id).is_some_and(|live| live.assistant == one.assistant) {
            self.lock().launching.remove(&key);
            return Woke::Quiet(CHANGED_SINCE);
        }
        let launched = match self.unchanged(&current, one, held_to) {
            Some(barred) => Launched::Refused(barred),
            None if !period.holds(one.assistant.as_str()) => Launched::Refused(Barred::Trouble(CHANGED_SINCE.to_string())),
            None => self.door.launch(one, &Shot { run: n, packet: &packet, held_to: held_to.or(sweep.map(|(_, stand)| stand)), period }),
        };
        let written = self.triggers.change(|book| {
            book.land_claim(one, advance, n, &launched, now)?;
            if let Some((work, _)) = sweep && matches!(launched, Launched::Started { .. })
                && let Some(at) = book.triggers.iter().position(|row| row.id == one.id && row.revision == one.revision)
            {
                book.trigger_mut(at).other.insert(super::active::LAST.into(), work.key.clone().into());
            }
            Ok(())
        });
        self.lock().launching.remove(&key);
        if let Err(fault) = written {
            // The claim stays as it was. The task, if one was made, is found by its key at the next look at what became of the runs.
            return Woke::Trouble(one_line(&fault.to_string()));
        }
        match launched {
            Launched::Started { .. } => Woke::Started { n },
            Launched::Waiting { why, .. } => Woke::Waiting { n, why },
            Launched::Unproven { why, .. } => Woke::Unproven { n, why },
            Launched::Refused(barred) => Woke::Refused { n: Some(n), barred },
        }
    }

    /// Runs the trigger by hand, as a person's own act: a trial before it is switched on, or one check now. It is allowed while the trigger is off or paused, and counts in every limit like any other run.
    pub fn run_now(&self, id: &TriggerId, cause: Cause, now: i64) -> Result<Woke, Fault> {
        if !cause.by_hand() {
            return Err(Fault::Text("only a run that a person asks for is made this way".to_string()));
        }
        let book = self.triggers.read();
        let one = book.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        let note = if cause == Cause::Trial { "tried by hand, to see what it does" } else { "run by hand" };
        let want = Want {
            trigger: id.clone(),
            cause,
            key: format!("hand:{now}"),
            advance: Advance::Nothing,
            memory: 1,
            defer: false,
            active: Active::default(),
            passed: 0,
            seen: one.revision,
            note: note.to_string(),
        };
        Ok(self.wake(one, want, None, now))
    }

    /// Check access outside the file lock, then bind the approval to the same revision inside it.
    fn approve_current(&self, id: &TriggerId, apply: impl FnOnce(&mut Book, Stand) -> Result<(), Fault>) -> Result<(), Fault> {
        let one = self.triggers.read().get(id).cloned().ok_or_else(|| Fault::Unknown(id.clone()))?;
        let stand = self.door.stand(&one).map_err(|barred| Fault::Scope(barred.words().to_string()))?;
        self.triggers.change(|book| {
            if let Some(current) = book.get(id)
                && current.revision != one.revision
            {
                return Err(Fault::Stale { revision: current.revision });
            }
            apply(book, stand)
        })
    }

    /// Switches the trigger on for what it would run as now. It must have been tried by hand as it is.
    pub fn enable(&self, id: &TriggerId, now: i64) -> Result<(), Fault> {
        self.approve_current(id, |book, stand| book.enable(id, stand, now))
    }

    /// Puts a paused trigger back on, for what it would run as now: a person's yes to the changes that paused it.
    pub fn resume(&self, id: &TriggerId, now: i64) -> Result<(), Fault> {
        self.approve_current(id, |book, stand| book.resume(id, stand, now))
    }

    /// Switches the trigger off by a person's word. A run that is going is left to go on.
    pub fn disable(&self, id: &TriggerId, now: i64) -> Result<(), Fault> {
        self.triggers.change(|book| book.disable(id, now))
    }

    /// Pauses the trigger by a person's word: it is not told to them as news.
    pub fn pause(&self, id: &TriggerId, now: i64) -> Result<(), Fault> {
        self.triggers.change(|book| book.pause(id, Pause::Manual, "paused by you", now))
    }

    /// Brings every receipt that is not over up to date with its task, at the moment `now`.
    pub fn settle(&self, now: i64) -> usize {
        let mut trouble = Vec::new();
        self.settle_at(now, 0, &mut trouble)
    }

    fn settle_at(&self, now: i64, gap: i64, trouble: &mut Vec<String>) -> usize {
        let book = self.triggers.read();
        let following: Vec<_> = book.receipts().iter().filter(|line| book.should_follow(line)).collect();
        if following.is_empty() {
            return 0;
        }
        let tasks = self.tasks.read();
        let facts: Vec<(i64, bool)> = {
            let mut memory = self.lock();
            following
                .iter()
                .map(|line| {
                    let key = (line.trigger.clone(), line.n);
                    let awake = match line.stage {
                        Stage::Claimed if line.task.is_none() => memory.awake.entry(key.clone()).or_default().sample(true, gap),
                        Stage::Running => memory.awake.entry(key.clone()).or_default().sample(false, gap),
                        _ => 0,
                    };
                    (awake, memory.launching.contains(&key))
                })
                .collect()
        };
        let mut updates = Vec::new();
        for (line, (awake, launching)) in following.iter().zip(facts) {
            let minutes = book.get(&line.trigger).map_or(Quota::default().minutes, |one| one.quota.minutes);
            let task = line.task_in(tasks.all());
            if line.stage == Stage::Interrupted && !line.resumed(tasks.all()) {
                continue;
            }
            if let Some(mut update) = follow(line, task, &Watched { awake, minutes, launching }, now) {
                if !update.stage.is_open()
                    && let Some(task) = task
                {
                    update.spent = self.meter.spent(task);
                }
                updates.push((*line, update));
            }
        }
        if updates.is_empty() {
            return 0;
        }
        let mut out = Stepped::default();
        let written = self.write(&mut out, |book| {
            let mut count = 0;
            for (before, update) in &updates {
                let original = book.receipt(&update.trigger, update.n);
                if original != Some(*before) {
                    continue;
                }
                if book.apply(update, now)? {
                    count += 1;
                }
            }
            Ok(count)
        });
        trouble.extend(out.trouble);
        let Some(count) = written else { return 0 };
        let mut memory = self.lock();
        for (_, update) in updates.iter().filter(|(_, update)| !update.stage.is_open()) {
            memory.awake.remove(&(update.trigger.clone(), update.n));
        }
        count
    }

    /// What a person is shown before they try the trigger by hand or switch it on: asked of what is in hand now, writing nothing and calling no model.
    pub fn preview(&self, id: &TriggerId, now: i64) -> Result<Preview, Fault> {
        let book = self.triggers.read();
        let one = book.get(id).ok_or_else(|| Fault::Unknown(id.clone()))?;
        Ok(Preview::of(&book, one, self.door.stand(one), &self.active(one), &self.caps, now))
    }

    /// How every trigger stands, for a screen.
    pub fn statuses(&self, now: i64) -> Vec<Status> {
        let book = self.triggers.read();
        let memory = self.lock();
        book.statuses(now, |id| memory.per.get(id).map_or(Looked::default(), |mind| mind.looked))
    }

    /// What is to be told to a person now, each thing once.
    pub fn notices(&self, most: usize) -> Vec<Notice> {
        self.triggers.change(|book| Ok(book.take_notices(most))).unwrap_or_default()
    }
}

fn list_of(numbers: &[u64]) -> String {
    numbers.iter().map(|number| format!("#{number}")).collect::<Vec<_>>().join(", ")
}

impl Book {
    fn decide_news(&mut self, want: &mut Want, caps: &Caps, event: PrEvent, numbers: &[u64], now: i64) -> Result<(Decision, Option<String>), Fault> {
        // Filter and reserve the whole delivery under the same lock, including a quota skip.
        let mut covered = HashMap::new();
        for receipt in self.receipts_of(&want.trigger) {
            if now.saturating_sub(receipt.at) >= want.memory {
                continue;
            }
            if let Cause::Github { event: kind, number } = &receipt.cause && kind == event.word() {
                covered.insert(*number, *number);
                if let Some(rest) = receipt.other.get("covered_prs").and_then(|value| value.as_array()) {
                    covered.extend(rest.iter().filter_map(|value| value.as_u64()).map(|other| (other, *number)));
                }
            }
        }
        let mut unique = HashSet::new();
        let fresh: Vec<u64> = numbers.iter().copied().filter(|number| !covered.contains_key(number) && unique.insert(*number)).collect();
        let Some(&first) = fresh.first() else {
            // Count a repeated secondary PR on the receipt that covered it.
            want.key = event::github_key(event, covered[&numbers[0]]);
            return self.decide(want, caps, now).map(|decision| (decision, None));
        };
        want.key = event::github_key(event, first);
        want.cause = Cause::Github { event: event.word().to_string(), number: first };
        let rest = &fresh[GITHUB_AT_ONCE..];
        if !rest.is_empty() {
            want.note = format!("{} more came with it, covered by this run: {}", rest.len(), list_of(rest));
        }
        let decision = self.decide(want, caps, now)?;
        if matches!(decision, Decision::Go(_) | Decision::Held(_)) {
            if !rest.is_empty() {
                let slot = self.receipts().len() - 1;
                self.receipt_mut(slot).other.insert("covered_prs".into(), serde_json::json!(rest));
            }
            return Ok((decision, Some(github_line(event, &fresh))));
        }
        Ok((decision, None))
    }
}

#[cfg(test)]
mod recovery;
