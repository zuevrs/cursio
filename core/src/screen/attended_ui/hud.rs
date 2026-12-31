//! A single read of the strip. Never retain a picture, typed text, a
//! selector, or the body of a review in the overlay.
use super::*;
use std::time::{Duration, Instant};
use crate::screen::attended_visual::plan::Point;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Click, Type, Scroll, Read, Point }

impl Action {
    fn from_step(step: &str) -> Self {
        match step {
            "click" | "press" | "double_click" => Self::Click,
            "type" | "key" | "paste" | "set_value" => Self::Type,
            "scroll" | "scroll_up" | "scroll_down" => Self::Scroll,
            "read" | "look" | "inspect" => Self::Read,
            _ => Self::Point,
        }
    }
}

pub const RECENT: Duration = Duration::from_millis(2200);

#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub kind: Action,
    pub label: String,
    pub rect: Rect,
    pub window: Rect,
    pub at: Instant,
    pub serial: u64,
    pub trail: Vec<Point>,
}

fn safe_label(label: &str) -> String {
    use crate::screen::attended_agent::scoped::{looks_secret, says_secret};
    let short = crate::graphemes::head(label, 240);
    let line: String = short.chars().filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .map(|c| if c.is_control() { ' ' } else { c }).collect();
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if says_secret(&line) || looks_secret(&line) { return String::new() }
    crate::graphemes::head(&line, 60).to_owned()
}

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
    pub marker: Option<Marker>,
    pub review: Option<AskKind>,
    pub escape_twice: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Progress {
    serial: u64,
    batch: Option<(u64, u64, usize)>,
    calm: Option<u64>,
    marker: Option<Marker>,
}

impl Ui {
    pub fn begin_steps(&mut self, thread: &str, count: usize) -> Option<u64> {
        if !self.is_of(thread) || self.progress.batch.is_some() || !(1..=8).contains(&count)
            || !self.live().is_some_and(|l| l.reach == Reach::Work && l.paused.is_none()) { return None }
        self.progress.serial += 1;
        self.progress.batch = Some((self.progress.serial, self.steps_done, count));
        self.touch();
        Some(self.progress.serial)
    }

    pub fn end_steps(&mut self, serial: u64) {
        if self.progress.batch.is_some_and(|(id, ..)| id == serial) {
            self.progress.batch = None;
            self.touch();
        }
    }

    pub fn begin_calm(&mut self, thread: &str, window: u32) -> Option<u64> {
        let live = self.live()?;
        if !self.is_of(thread) || live.paused.is_some() || live.reach != Reach::Work
            || !matches!(live.scope, Scope::Window { id, .. } if id == window) { return None }
        self.progress.serial += 1;
        self.progress.calm = Some(self.progress.serial);
        self.touch();
        Some(self.progress.serial)
    }

    pub fn end_calm(&mut self, serial: u64) {
        if self.progress.calm == Some(serial) {
            self.progress.calm = None;
            self.touch();
        }
    }

    pub(super) fn clear_progress(&mut self) {
        self.progress.batch = None;
        self.progress.calm = None;
        self.progress.marker = None;
    }

    /// Record the target while its verified geometry is still available. A
    /// completion can remove the live highlight before the next paint.
    pub(crate) fn note_worked_target(&mut self, kind: &str, label: &str, rect: Option<Rect>) {
        self.note_target(Action::from_step(kind), label, rect, self.live().and_then(|live| live.frame));
    }

    pub(super) fn note_hud_event(&mut self, event: &Event, area: Option<Rect>) {
        match event {
            Event::Moved(frame) if self.live().and_then(|live| live.frame) != Some(*frame) => self.progress.marker = None,
            // The bridge also unmarks before each independent completion.
            // Retire only a live highlight, preserving the previous step's trail.
            Event::Unmarked if self.live().is_some_and(|live| live.marking.is_some()) => self.progress.marker = None,
            Event::Covered | Event::Asks(_) => self.progress.marker = None,
            Event::Marked(mark) | Event::Pointed { highlight: mark, .. } => {
                let kind = if mark.doing { Action::from_step(&mark.says) } else { Action::Point };
                self.note_target(kind, &mark.label, Some(mark.rect), area);
            }
            Event::Worked(done) => {
                if let Some(rect) = self.live().and_then(|live| live.marking.as_ref()).map(|mark| mark.rect) {
                    self.note_worked_target(&done.action, &done.label, Some(rect));
                }
            }
            _ => {}
        }
    }

    pub(super) fn note_target(&mut self, kind: Action, label: &str, rect: Option<Rect>, area: Option<Rect>) {
        let previous = self.progress.marker.take();
        let Some(live) = self.live() else { return };
        if live.scope.is_display() || live.paused.is_some() || live.covered || live.asking.is_some() { return }
        let Some(window) = area.filter(|area| live.frame.is_none_or(|frame| frame == *area)) else { return };
        let Some(rect) = rect.and_then(|rect| rect.within(&window)) else { return };
        let mut trail = previous.filter(|m| m.window == window && m.at.elapsed() < RECENT)
            .map(|m| m.trail).unwrap_or_default();
        let point = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        if trail.last() != Some(&point) {
            if trail.len() == 6 { trail.remove(0); }
            trail.push(point);
        }
        // Only a button name can enter the caption. In particular neither
        // typed values, key names nor a field's current contents are labels.
        let label = if kind == Action::Click { safe_label(label) } else { String::new() };
        self.progress.serial += 1;
        self.progress.marker = Some(Marker { kind, label, rect, window, at: Instant::now(), serial: self.progress.serial, trail });
    }

    pub fn recent_marker(&self) -> Option<&Marker> {
        let marker = self.progress.marker.as_ref()?;
        let live = self.live()?;
        (live.paused.is_none() && !live.covered && live.asking.is_none()
            && live.frame == Some(marker.window) && marker.at.elapsed() < RECENT).then_some(marker)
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
            None => live.marking.as_ref().filter(|mark| !mark.doing || Action::from_step(&mark.says) != Action::Type)
                .map(|mark| (&mark.label, mark.rect)),
        }.filter(|(_, rect)| rect.valid() && live.paused.is_none() && !live.covered)
            .map(|(name, rect)| (safe_label(name), rect));
        let step = self.progress.batch.map(|(_, start, count)| {
            let completed = self.steps_done.saturating_sub(start) as usize;
            (completed.saturating_add(1).min(count), count)
        }).or_else(|| self.progress.calm.map(|_| (1, 1)));
        Some(Hud { scope: live.scope.clone(), badge, step, control, marker: self.recent_marker().cloned(), review, escape_twice: live.reach == Reach::Work })
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod feedback_tests {
    use super::*;

    const WINDOW: Rect = Rect::new(-100.0, 0.0, 400.0, 200.0);

    fn sharing() -> Ui {
        let mut ui = Ui::new();
        let scope = Scope::Window { id: 8, app: "Notes".into(), title: "Plan".into() };
        ui.choose("one", Recipient { agent: "Helper".into(), computer: None }, scope, Asked::Person).unwrap();
        ui.intend(Intent::Share).unwrap();
        ui.apply(Event::Granted { frame: Some(WINDOW) });
        ui
    }

    #[test]
    fn only_recent_distinct_centres_in_the_same_window_survive() {
        let mut ui = sharing();
        for x in 0..10 {
            let rect = Rect::new(x as f64, -2.0, 8.0, 6.0);
            for _ in 0..2 {
                ui.apply(Event::Marked(Highlight { rect, label: "Save".into(), says: String::new(), doing: false }));
            }
        }
        let marker = ui.hud().unwrap().marker.unwrap();
        assert_eq!(marker.trail.len(), 6);
        assert!(marker.trail.iter().all(|&(x, y)| WINDOW.holds(x, y)));
        assert_eq!(marker.trail.first(), Some(&(8.0, 2.0)));
        ui.apply(Event::Moved(WINDOW));
        assert_eq!(ui.recent_marker(), Some(&marker));
        ui.apply(Event::Moved(Rect { w: 399.0, ..WINDOW }));
        ui.apply(Event::Moved(WINDOW));
        assert!(ui.recent_marker().is_none());
        ui.note_worked_target("click", "Save", Some(marker.rect));
        assert_eq!(ui.recent_marker().unwrap().trail.len(), 1);
        ui.apply(Event::Paused(PauseWhy::Person));
        assert!(ui.progress.marker.is_none());
        ui.apply(Event::Ended(EndWhy::Person));
        assert!(ui.hud().is_none());
    }

    #[test]
    fn consecutive_completed_actions_share_only_a_short_lived_trail() {
        let mut ui = sharing();
        for x in [20.0, 60.0] {
            ui.apply(Event::Unmarked);
            ui.note_worked_target("scroll", "", Some(Rect::new(x, 20.0, 8.0, 8.0)));
            ui.apply(Event::Worked(Done { label: String::new(), action: "scroll".into(), came: None }));
        }
        assert_eq!(ui.recent_marker().unwrap().trail.len(), 2);
        ui.progress.marker.as_mut().unwrap().at -= RECENT;
        assert!(ui.recent_marker().is_none());
        ui.note_worked_target("read", "", Some(Rect::new(0.0, 0.0, 8.0, 8.0)));
        assert_eq!(ui.recent_marker().unwrap().trail.len(), 1);
        ui.apply(Event::Moved(Rect { x: 10.0, ..WINDOW }));
        assert!(ui.progress.marker.is_none());
    }

    #[test]
    fn typed_values_and_protected_labels_never_enter_feedback() {
        let mut ui = sharing();
        let rect = Rect::new(0.0, 0.0, 20.0, 20.0);
        ui.apply(Event::Marked(Highlight { rect, label: "private input".into(), says: "type".into(), doing: true }));
        assert!(ui.hud().unwrap().control.is_none());
        ui.note_worked_target("type", "private input", Some(rect));
        let marker = ui.hud().unwrap().marker.unwrap();
        assert_eq!(marker.kind, Action::Type);
        assert!(marker.label.is_empty());
        ui.note_worked_target("click", "Password", Some(rect));
        assert!(ui.recent_marker().unwrap().label.is_empty());
        ui.note_worked_target("click", &format!("\u{202e}Save\n{}", "界".repeat(90)), Some(rect));
        let label = &ui.recent_marker().unwrap().label;
        assert!(label.starts_with("Save ") && label.chars().count() <= 60);
        ui.note_worked_target("scroll", "", Some(Rect::new(420.0, 30.0, 10.0, 10.0)));
        assert!(ui.recent_marker().is_none());
    }
}
