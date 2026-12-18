//! What an assistant's card of background work asks of the triggers and of the tasks (`assistant_notes_background.rs`), as the window answers it: the window's own `Wake`.
//!
//! WHAT IT READS is the file of the triggers and the file of the tasks, as they are now, and it asks the `Driver` of the triggers (`assistant_triggers::driver`) what the card shows and what a press
//! comes to. A try or a check by hand is not begun here: it is OFFERED, as every handoff is, as the preview that a person says yes to on the card over the Thread that made the trigger
//! (`delegate.rs`), with the yes, the no and the rule that card has. So a run that a person asked for waits for a person, and that card is the one place that says yes.
//!
//! WHAT IT NEVER DOES is begin a Thread, give a yes, make a rule, or wake anything by the clock. The `Driver` is never stepped here and no news is heard, so nothing wakes by itself: a trigger that is
//! switched on is on, and waits for a scheduler that is not this window's. What is written is what the `Driver` writes of the triggers (the receipt of a run that was asked for, and how it stands once
//! its task moved) and the offer that every handoff writes.

use super::super::assistant_notes_background::{Do, Wake, Wakes};
use super::*;
use crate::assistant_memory::history::Row;
use crate::assistant_tasks::record::Operation;
use crate::assistant_triggers::door::{Barred, Door, Launched, Shot, TaskDoor, land};
use crate::assistant_triggers::driver::{Driver, Meter, Woke};
use crate::assistant_triggers::limits::{Caps, Held};
use crate::assistant_triggers::record::{Cause, Spent, Stand, Trigger, TriggerId};
use crate::assistant_triggers::store::Triggers;
use crate::assistant_triggers::watch::Disk;
use crate::assistant_triggers::{Fault as WakeFault, history, one_line};

/// What is in hand about the agent that does an assistant's work, as the window last looked: the Engine asks nothing of the computer, so the window says it (`Workspace::wake_look`) before it asks.
#[derive(Default)]
pub(in crate::workspace) struct Look(RefCell<Option<Where>>);

impl Look {
    /// What was said last, or nothing confirmed of the agent where nothing was said.
    fn get(&self) -> Where {
        self.0.borrow().clone().unwrap_or_else(|| Where { health: None, account: String::new(), config: crate::config::Config::default() })
    }
}

/// The window's own `Wake`: the files of the triggers and of the tasks, and the `Driver` over them.
pub(in crate::workspace) struct Engine {
    stores: Stores,
    triggers: Triggers,
    /// What the offers that are made here are marked with. Nothing is begun here, so it only stands in their records.
    run: String,
    look: Rc<Look>,
}

impl Engine {
    /// The triggers and the tasks of this person on this computer.
    pub(in crate::workspace) fn here(look: Rc<Look>) -> Engine {
        Engine::at(Stores::here(People::here()), Triggers::here(), look)
    }

    /// The same for the files that `stores` and `triggers` name: how a test says where they lie.
    pub(in crate::workspace) fn at(stores: Stores, triggers: Triggers, look: Rc<Look>) -> Engine {
        Engine { stores, triggers, run: crate::assistant_tasks::id::run_token(), look }
    }

    /// `then` with a `Driver` over the doors of this moment. It never is stepped: a trigger wakes only for a person's press.
    fn asking<T>(&self, then: impl FnOnce(&Driver<'_>) -> T) -> T {
        let place = self.look.get();
        let door = OfferDoor { stores: &self.stores, run: &self.run, here: place.here() };
        let driver = Driver::new(&self.triggers, &self.stores.tasks, &door, &Disk, &Unreported, Caps::default());
        then(&driver)
    }
}

impl Wake for Engine {
    fn shown(&self, who: &AssistantId, now: i64) -> Vec<Wakes> {
        self.asking(|driver| {
            // What became of the runs that were asked for is read from their tasks first, so that a yes that was said on the card, or a Thread that ended, is what the list says.
            driver.settle(now);
            driver.statuses(now).into_iter().filter(|status| &status.assistant == who).map(|status| Wakes { preview: driver.preview(&status.id, now), status }).collect()
        })
    }

    fn rows(&self, who: &AssistantId) -> Vec<Row> {
        let book = self.triggers.read();
        let tasks = self.stores.tasks.read();
        history::rows(&book, tasks.all(), who)
    }

    fn act(&self, id: &TriggerId, what: Do, now: i64) -> Result<(), WakeFault> {
        self.asking(|driver| match what {
            Do::Try => said(driver.run_now(id, Cause::Trial, now)?),
            Do::Check => said(driver.run_now(id, Cause::Manual, now)?),
            Do::TurnOn => driver.enable(id, now),
            Do::Pause => driver.pause(id, now),
            Do::Resume => driver.resume(id, now),
        })
    }
}

impl Workspace {
    /// What is in hand about the agent that does the work of `owner` is told to the `Wake` of the card, as the window knows it now: the card asks nothing of the computer by itself.
    pub(in crate::workspace) fn wake_look(&self, owner: &AssistantId) {
        *self.assistants.notes.look.0.borrow_mut() = Some(self.delegate_where(owner));
    }

    /// What a trigger of the assistant called `who` is made of: who she is, a Project of hers, the Thread of hers that is open and tied to her, and the files that it is made over. Nothing in the product
    /// makes a trigger yet, so a scripted run is given one to look at, try and turn on (the step `wake`, `harness.rs`). The offscreen build only.
    #[cfg(feature = "offscreen")]
    pub(crate) fn seed_for_script(&self, who: &str, cx: &gpui_kit::App) -> Result<Seed, Lacks> {
        let people = self.delegate.stores.people.clone();
        let (owner, folder) = {
            let snapshot = people.read();
            let one = snapshot.active().find(|one| one.name == who).ok_or(Lacks::Assistant)?;
            let folder = one.allowed.first().map(|allowed| PathBuf::from(&allowed.root)).ok_or(Lacks::Project)?;
            (one.id.clone(), folder)
        };
        let source = self
            .panes
            .keys()
            .find_map(|pane| self.delegate_caller(*pane, cx).ok().filter(|(found, _)| *found == owner))
            .map(|(_, caller)| caller)
            .ok_or(Lacks::Thread)?;
        Ok(Seed { owner, folder, source, people, tasks: self.delegate.stores.tasks.clone() })
    }
}

/// What a script makes a trigger of, and the files it is made over.
#[cfg(feature = "offscreen")]
pub(crate) struct Seed {
    pub(crate) owner: AssistantId,
    pub(crate) folder: PathBuf,
    pub(crate) source: Caller,
    pub(crate) people: People,
    pub(crate) tasks: Tasks,
}

/// What a script was short of for the trigger it asked for.
#[cfg(feature = "offscreen")]
#[derive(Clone, Copy, Debug)]
pub(crate) enum Lacks {
    Assistant,
    Project,
    Thread,
}

/// What a run that a person asked for came to, as the card is told. A run is made when it is written down and waits for the person's yes (or its Thread began), and the rest is a refusal in words.
fn said(woke: Woke) -> Result<(), WakeFault> {
    match woke {
        Woke::Started { .. } | Woke::Waiting { .. } => Ok(()),
        // The same press again within the second is the first one.
        Woke::Duplicate => Ok(()),
        Woke::Unproven { why, .. } | Woke::Trouble(why) => Err(WakeFault::Text(why)),
        Woke::Refused { barred, .. } => Err(WakeFault::Scope(barred.words().to_string())),
        Woke::Held(Held::WaitsForYes | Held::AtOnce { .. }) => Err(WakeFault::Busy),
        Woke::Held(held) => Err(WakeFault::Text(held.words())),
        Woke::Quiet(why) => Err(WakeFault::Text(why.to_string())),
    }
}

/// What a run of a trigger cost, as far as the agent said. This window reads none of what an agent says of its cost, so no run says what it cost, and a cost that nobody said is not none.
struct Unreported;

impl Meter for Unreported {
    fn spent(&self, _task: &Operation) -> Option<Spent> {
        None
    }
}

/// The door of the window's own `Driver`: a run is handed to the person as a preview to say yes to (any handoff is), and nothing is begun through it.
struct OfferDoor<'a> {
    stores: &'a Stores,
    run: &'a str,
    here: TaskHere<'a>,
}

impl Door for OfferDoor<'_> {
    fn stand(&self, trigger: &Trigger) -> Result<Stand, Barred> {
        let dispatcher = Dispatcher::new(&self.stores.tasks, &self.stores.people, &Idle, &Idle, self.run);
        TaskDoor { dispatcher: &dispatcher, here: self.here }.stand(trigger)
    }

    fn launch(&self, trigger: &Trigger, shot: &Shot<'_>) -> Launched {
        let stand = match self.stand(trigger) {
            Ok(stand) => stand,
            Err(barred) => return Launched::Refused(barred),
        };
        let origin = Origin::Scheduled { automation: trigger.id.automation(), run: shot.run.to_string() };
        let content = Content { title: &trigger.name, statement: shot.packet, passages: &[], files: &[] };
        let ask = Handoff {
            owner: &trigger.assistant,
            caller: &trigger.source,
            origin: &origin,
            press: None,
            host: &stand.host,
            folder: Path::new(&trigger.folder),
            access: trigger.access,
            content,
        };
        match with_handoffs(self.stores, self.run, &Idle, |handoffs| handoffs.offer(&ask, &self.here)) {
            // Where a rule of the person's covers it the yes is given already, and it still begins only on the press of the card.
            Ok(offer) => Launched::Waiting { task: offer.operation, why: one_line(&Refused::NotYet.to_string()) },
            Err(refused) => refusal(refused),
        }
    }
}

/// A refusal of an offer, as a launch that did not happen: what is the trigger's own to look at pauses it, and what is not leaves it as it is.
fn refusal(refused: Refused) -> Launched {
    let words = one_line(&refused.to_string());
    match refused {
        Refused::Task(tasks) => land(tasks, None),
        Refused::NotHeld(_) => Launched::Refused(Barred::Agent(words)),
        Refused::Isolation { .. } => Launched::Refused(Barred::NotStarted(words)),
        _ => Launched::Refused(Barred::Trouble(words)),
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests;
