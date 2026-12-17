//! The triggers and their receipts as one read of the file left them, in memory: what to ask of them, and the changes that are made to a copy before it is written back.
//!
//! A `Book` is made from one read of the file (`Triggers::read`) and is not kept: it is the view of that moment. Whoever changes anything does it through `Triggers::change`, which reads again under
//! the turn to change the file, makes the change to the newest copy and writes it whole. Nothing here touches a disk, so every rule of what may be done is tested on data alone; the changes
//! themselves are in `make` (making, switching on and off, pausing), `claim` (taking a place for a run), `landing` (what a start came to) and `settle` (what the Thread came to).

use super::file::{Doc, Found, Loaded};
use super::record::{Receipt, Stage, Trigger, TriggerId};
use super::{Fault, MOST_RECEIPTS, MOST_UNREAD};
use crate::assistants::id::AssistantId;
use serde_json::{Map, Value};

/// The triggers and receipts of one read of the file.
#[derive(Clone, Debug)]
pub struct Book {
    pub(super) triggers: Vec<Trigger>,
    pub(super) receipts: Vec<Receipt>,
    /// Rows that nothing could be made of (they did not read, or had the id of one that is there), as they were found.
    pub(super) unread: Vec<Value>,
    /// The keys of the file that this build does not know.
    pub(super) other: Map<String, Value>,
    /// How many times the file had been written when it was read.
    pub(super) revision: u64,
    /// What reading found: a file of a newer build, or one that could not be read, is a book that may not be written back.
    pub(super) found: Found,
    /// Whether a change was made to it: a change that finds everything as it should be writes nothing, so a look that finds nothing new costs no write.
    pub(super) dirty: bool,
}

impl Book {
    /// The triggers that a read of the file holds. A row that cannot be read is not lost: it is kept as it was (`unread`) and written back with the others.
    pub fn from_loaded(loaded: Loaded) -> Book {
        let Loaded { doc, found } = loaded;
        let Doc { revision, triggers: rows, receipts: lines, unread, other, .. } = doc;
        let mut unread = unread;
        let mut triggers: Vec<Trigger> = Vec::with_capacity(rows.len());
        for row in rows {
            match serde_json::from_value::<Trigger>(row.clone()) {
                Ok(one) if !triggers.iter().any(|have| have.id == one.id) => triggers.push(one),
                _ => unread.push(row),
            }
        }
        let mut receipts: Vec<Receipt> = Vec::with_capacity(lines.len());
        for row in lines {
            match serde_json::from_value::<Receipt>(row.clone()) {
                Ok(one) if !receipts.iter().any(|have| have.trigger == one.trigger && have.n == one.n) => receipts.push(one),
                _ => unread.push(row),
            }
        }
        let over = unread.len().saturating_sub(MOST_UNREAD);
        unread.drain(..over);
        Book { triggers, receipts, unread, other, revision, found, dirty: false }
    }

    /// The file as it is to be written: the triggers, the receipts, the rows that could not be read, and every key that this build does not know, as they were.
    pub(super) fn to_doc(&self, revision: u64) -> Result<Doc, Fault> {
        let rows = |values: Result<Vec<Value>, serde_json::Error>| values.map_err(|error| Fault::Disk(error.to_string()));
        let triggers = rows(self.triggers.iter().map(serde_json::to_value).collect())?;
        let receipts = rows(self.receipts.iter().map(serde_json::to_value).collect())?;
        Ok(Doc { version: super::file::VERSION, revision, triggers, receipts, unread: self.unread.clone(), other: self.other.clone() })
    }

    /// What reading found.
    pub fn found(&self) -> &Found {
        &self.found
    }

    /// How many times the file had been written when this was read.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Rows of the file that nothing could be made of, as they were found: nothing in them is used, and nothing in them is lost.
    pub fn unread(&self) -> &[Value] {
        &self.unread
    }

    /// Every trigger, in the order they were made.
    pub fn all(&self) -> &[Trigger] {
        &self.triggers
    }

    pub fn get(&self, id: &TriggerId) -> Option<&Trigger> {
        self.triggers.iter().find(|one| &one.id == id)
    }

    /// The triggers of one assistant.
    pub fn of_assistant<'a>(&'a self, assistant: &'a AssistantId) -> impl Iterator<Item = &'a Trigger> {
        self.triggers.iter().filter(move |one| &one.assistant == assistant)
    }

    /// Every receipt, oldest first.
    pub fn receipts(&self) -> &[Receipt] {
        &self.receipts
    }

    /// The receipts of one trigger, oldest first.
    pub fn receipts_of<'a>(&'a self, id: &'a TriggerId) -> impl Iterator<Item = &'a Receipt> {
        self.receipts.iter().filter(move |one| &one.trigger == id)
    }

    pub fn receipt(&self, id: &TriggerId, n: u64) -> Option<&Receipt> {
        self.receipts.iter().find(|one| &one.trigger == id && one.n == n)
    }

    /// The wakes of one trigger that still hold its place.
    pub fn open_of<'a>(&'a self, id: &'a TriggerId) -> impl Iterator<Item = &'a Receipt> {
        self.receipts_of(id).filter(|one| one.stage.is_open())
    }

    /// The newest receipt of the trigger, whatever it is.
    pub fn latest_of(&self, id: &TriggerId) -> Option<&Receipt> {
        self.receipts.iter().filter(|one| &one.trigger == id).max_by_key(|one| one.n)
    }

    /// The index of the trigger `id`, or why there is none.
    pub(super) fn slot(&self, id: &TriggerId) -> Result<usize, Fault> {
        self.triggers.iter().position(|one| &one.id == id).ok_or_else(|| Fault::Unknown(id.clone()))
    }

    /// The trigger at `at` to be changed: asking for it is saying that something is to change, so the book is written back after.
    pub(super) fn trigger_mut(&mut self, at: usize) -> &mut Trigger {
        self.dirty = true;
        &mut self.triggers[at]
    }

    /// The index of a receipt.
    pub(super) fn receipt_slot(&self, id: &TriggerId, n: u64) -> Option<usize> {
        self.receipts.iter().position(|one| &one.trigger == id && one.n == n)
    }

    /// The receipt at `at` to be changed.
    pub(super) fn receipt_mut(&mut self, at: usize) -> &mut Receipt {
        self.dirty = true;
        &mut self.receipts[at]
    }

    /// Adds a receipt. A book that is full lets go of its oldest receipt that nothing waits on (a wake that is over); where there is none, nothing is added and the wake is not made.
    pub(super) fn push_receipt(&mut self, receipt: Receipt) -> Result<(), Fault> {
        if self.receipts.len() >= MOST_RECEIPTS {
            let oldest = self.receipts.iter().position(|one| !one.stage.is_open());
            let Some(at) = oldest else { return Err(Fault::Full { what: "wakes that are still going", most: MOST_RECEIPTS }) };
            self.receipts.remove(at);
        }
        self.dirty = true;
        self.receipts.push(receipt);
        Ok(())
    }

    /// Whether the trigger has a wake that holds its place.
    pub fn is_busy(&self, id: &TriggerId) -> bool {
        self.open_of(id).next().is_some()
    }

    /// The number of the next receipt of the trigger at `at`, which is taken: it never comes again.
    pub(super) fn take_number(&mut self, at: usize) -> u64 {
        let one = self.trigger_mut(at);
        one.cursor.seq += 1;
        one.cursor.seq
    }

    /// Whether a receipt of this trigger ended in a way that a run of it did (not skipped, not still open).
    pub fn ended(stage: Stage) -> bool {
        !stage.is_open() && stage != Stage::Skipped
    }
}
