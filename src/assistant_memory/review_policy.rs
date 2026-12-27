use super::{Anchor, Book, Decision, DecisionId, Fault, State, Value, review};

pub fn reviewed_at(one: &Decision, now: u64) -> u64 {
    one.other.get("reviewed_at").and_then(Value::as_u64).filter(|time| *time <= now).unwrap_or_default()
}

pub fn marked(one: &Decision) -> bool {
    one.other.get("stale_revision").and_then(Value::as_u64) == Some(one.revision)
}

impl Book {
    pub fn review(&self, one: &Decision, now: u64) -> review::Review {
        self.review_after(one, now, review::DEFAULT_DAYS)
    }

    pub fn review_after(&self, one: &Decision, now: u64, days: u64) -> review::Review {
        let delivered = self.marks.iter().any(|mark| mark.decision == one.id && mark.revision == one.revision);
        // Only a person's review of accepted words can defer their reminder.
        let reviewed = if one.is_accepted() {
            reviewed_at(one, now)
        } else {
            0
        };
        let mut status = review::status(one.changed.max(one.made), reviewed, delivered, now, days);
        status.due |= marked(one);
        status
    }

    /// A reminder about this exact revision. The words, approval and
    /// delivery receipts stay intact. A later edit invalidates the marker.
    pub fn mark_stale(&mut self, at: &Anchor, id: &DecisionId, seen: u64) -> Result<(), Fault> {
        let one = self.open_for(at, id, seen)?;
        if !marked(one) {
            // An approval shown before the person flagged the proposal
            // can no longer be replayed. Never resend a saved decision.
            if one.state == State::Proposed {
                if seen >= u64::MAX - 2 {
                    return Err(Fault::Stale { revision: seen });
                }
                one.revision += 1;
            }
            one.other.insert("stale_revision".into(), Value::from(one.revision));
            self.dirty = true;
        }
        Ok(())
    }

    /// Preserve delivery receipts when the person confirms the same words.
    pub fn reaffirm(&mut self, at: &Anchor, id: &DecisionId, seen: u64, now: u64) -> Result<(), Fault> {
        self.reaffirm_after(at, id, seen, now, review::DEFAULT_DAYS)
    }

    pub fn reaffirm_after(&mut self, at: &Anchor, id: &DecisionId, seen: u64, now: u64, days: u64) -> Result<(), Fault> {
        let one = self.open_for(at, id, seen)?;
        if !one.is_accepted() {
            return Err(Fault::Scope("a proposal needs approval first"));
        }
        if marked(one) || review::due(one.changed.max(one.made), reviewed_at(one, now), now, days) {
            one.other.remove("stale_revision");
            one.other.insert("reviewed_at".into(), Value::from(now));
            self.dirty = true;
        }
        Ok(())
    }

    /// Invalidate outstanding approval buttons and keep the proposal inert.
    pub fn renew_proposal(&mut self, at: &Anchor, id: &DecisionId, seen: u64, now: u64, days: u64) -> Result<(), Fault> {
        let one = self.open_for(at, id, seen)?;
        if one.state != State::Proposed || one.revision >= u64::MAX - 1
            || (!marked(one) && !review::due(one.made.max(one.changed), 0, now, days))
        {
            return Err(Fault::Stale { revision: one.revision });
        }
        one.other.remove("stale_revision");
        one.changed = now;
        one.revision += 1;
        self.dirty = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_memory::fixtures::{memory_at, people, place};
    use review::DAY;

    #[test]
    fn renewal_is_neither_approval_nor_a_way_around_revision_checks() {
        let world = people();
        let at = world.anchor(&world.ola, &world.app);
        let other = world.anchor(&world.ola, &world.other_app);
        let path = place("review-proposal");
        let memory = memory_at(&path);
        let id = memory.change(|book, now| {
            book.put_forward(&at, "Archive completed branches", None, now)
        }).unwrap();
        let end = 1_000 + 2 * DAY;
        assert!(memory.change(|book, _| book.renew_proposal(&at, &id, 1, end - 1, 2)).is_err());
        assert!(memory.change(|book, _| book.renew_proposal(&other, &id, 1, end, 2)).is_err());
        memory.change(|book, _| book.renew_proposal(&at, &id, 1, end, 2)).unwrap();
        assert!(memory.change(|book, _| book.accept(&at, &id, 1, end)).is_err());
        let reopened = memory_at(&path).read();
        let pending = reopened.get(&id).unwrap();
        assert_eq!(pending.state, State::Proposed);
        assert!(!reopened.review(pending, end).due);
        memory.change(|book, _| book.edit(&at, &id, 2, "Archive merged branches", end + 19)).unwrap();
        assert!(memory.change(|book, _| book.remove(&id, 2)).is_err());
        memory.change(|book, _| book.accept(&at, &id, 3, end + 20)).unwrap();
        assert!(memory.change(|book, _| book.renew_proposal(&at, &id, 4, end + 50 * DAY, 2)).is_err());
        let again = memory.read();
        let accepted = again.get(&id).unwrap();
        assert!(accepted.is_accepted());
        assert!(!again.review_after(accepted, end + 3 * DAY, 41).due);
        assert!(again.review_after(accepted, end + 42 * DAY, 41).due);
        let dismissed = memory.change(|book, now| book.put_forward(&at, "Check generated files", None, now)).unwrap();
        memory.change(|book, _| book.remove(&dismissed, 1)).unwrap();
        assert!(memory.change(|book, _| book.renew_proposal(&at, &dismissed, 1, end, 2)).is_err());
        assert!(memory_at(&path).read().get(&dismissed).is_none());
    }

    #[test]
    fn marking_is_revision_bound_and_never_grants_or_revokes_approval() {
        let world = people();
        let at = world.anchor(&world.ola, &world.app);
        let other = world.anchor(&world.mira, &world.app);
        let path = place("review-mark");
        let memory = memory_at(&path);
        let id = memory.change(|book, now| book.save(&at, "Store reports locally", None, now)).unwrap();
        assert!(memory.change(|book, _| book.mark_stale(&other, &id, 1)).is_err());
        memory.change(|book, _| book.mark_stale(&at, &id, 1)).unwrap();
        let again = memory_at(&path).read();
        let saved = again.get(&id).unwrap();
        assert!(saved.is_accepted() && again.review(saved, 1_003).due);
        memory.change(|book, _| book.reaffirm(&at, &id, 1, 1_004)).unwrap();
        let fresh = memory.read();
        assert!(!fresh.review(fresh.get(&id).unwrap(), 1_005).due);
        let proposed = memory.change(|book, now| book.put_forward(&at, "Group reports by location", None, now)).unwrap();
        memory.change(|book, _| book.mark_stale(&at, &proposed, 1)).unwrap();
        assert!(memory.change(|book, now| book.reaffirm(&at, &proposed, 2, now)).is_err());
        assert!(memory.change(|book, now| book.accept(&at, &proposed, 1, now)).is_err());
        memory.change(|book, now| book.renew_proposal(&at, &proposed, 2, now, 2)).unwrap();
        let checked = memory.read();
        let item = checked.get(&proposed).unwrap();
        assert!(!checked.review(item, 1_001).due && !item.is_accepted());
    }
}
