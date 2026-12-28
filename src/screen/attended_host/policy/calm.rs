use crate::screen::tree::scene::Scene;
use std::time::Duration;

pub(crate) const SETTLE: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Break {
    Hands,
    Changed,
    Held,
}

/// A broken interval cannot become valid by waiting longer. A fresh
/// authorization must start another interval.
pub(crate) struct Calm {
    pub scene: Scene,
    pub hands: [u32; 10],
    stopped: Option<Break>,
}

impl Calm {
    pub fn new(scene: Scene, hands: [u32; 10]) -> Self {
        Self { scene, hands, stopped: None }
    }

    pub fn sample(&mut self, elapsed: Duration, scene: Option<&Scene>, hands: [u32; 10], running: bool) -> Result<bool, Break> {
        if let Some(reason) = self.stopped { return Err(reason) }
        self.stopped = if !running { Some(Break::Held) }
            else if hands != self.hands { Some(Break::Hands) }
            else if scene != Some(&self.scene) { Some(Break::Changed) }
            else { None };
        self.stopped.map_or(Ok(elapsed >= SETTLE), Err)
    }
}

#[cfg(test)]
mod tests;
