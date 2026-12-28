//! A single read of the strip. Never retain a picture, typed text, a
//! selector, or the body of a review in the overlay.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    Ready,
    Settling,
    Review,
    Covered,
    Takeover,
    Paused(PauseWhy),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hud {
    pub scope: Scope,
    pub badge: Badge,
    pub step: Option<(usize, usize)>,
    pub control: Option<(String, Rect)>,
    pub review: Option<AskKind>,
    pub escape_twice: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Progress {
    serial: u64,
    batch: Option<(u64, u64, usize)>,
    calm: Option<u64>,
}

impl Ui {
    pub(crate) fn begin_steps(&mut self, thread: &str, count: usize) -> Option<u64> {
        if !self.is_of(thread) || self.progress.batch.is_some() || !(1..=8).contains(&count)
            || !self.live().is_some_and(|l| l.reach == Reach::Work && l.paused.is_none()) { return None }
        self.progress.serial += 1;
        self.progress.batch = Some((self.progress.serial, self.steps_done, count));
        self.touch();
        Some(self.progress.serial)
    }

    pub(crate) fn end_steps(&mut self, serial: u64) {
        if self.progress.batch.is_some_and(|(id, ..)| id == serial) {
            self.progress.batch = None;
            self.touch();
        }
    }

    pub(crate) fn begin_calm(&mut self, thread: &str, window: u32) -> Option<u64> {
        let live = self.live()?;
        if !self.is_of(thread) || live.paused.is_some() || live.reach != Reach::Work
            || !matches!(live.scope, Scope::Window { id, .. } if id == window) { return None }
        self.progress.serial += 1;
        self.progress.calm = Some(self.progress.serial);
        self.touch();
        Some(self.progress.serial)
    }

    pub(crate) fn end_calm(&mut self, serial: u64) {
        if self.progress.calm == Some(serial) {
            self.progress.calm = None;
            self.touch();
        }
    }

    pub(super) fn clear_progress(&mut self) {
        self.progress.batch = None;
        self.progress.calm = None;
    }

    pub fn hud(&self) -> Option<Hud> {
        let live = self.live()?;
        let review = live.asking.as_ref().map(|ask| ask.kind);
        let badge = match live.paused {
            Some(PauseWhy::Typing) => Badge::Takeover,
            Some(why) => Badge::Paused(why),
            None if review.is_some() => Badge::Review,
            None if live.covered => Badge::Covered,
            None if self.progress.calm.is_some() => Badge::Settling,
            None => Badge::Ready,
        };
        let control = match &live.asking {
            Some(Ask { kind: AskKind::Manual(_) | AskKind::Work, .. }) => None,
            Some(ask) => Some((&ask.target.label, ask.target.rect)),
            None => live.marking.as_ref().map(|mark| (&mark.label, mark.rect)),
        }.filter(|(_, rect)| rect.valid() && live.paused.is_none() && !live.covered)
            .map(|(name, rect)| (crate::graphemes::head(name, 80).to_string(), rect));
        let step = self.progress.batch.map(|(_, start, count)| {
            let completed = self.steps_done.saturating_sub(start) as usize;
            (completed.saturating_add(1).min(count), count)
        }).or_else(|| self.progress.calm.map(|_| (1, 1)));
        Some(Hud { scope: live.scope.clone(), badge, step, control, review, escape_twice: live.reach == Reach::Work })
    }
}

#[cfg(test)]
mod tests;
