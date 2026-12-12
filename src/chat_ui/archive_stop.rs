//! What putting a Thread away does to what its agent left going. Archive ends the Thread's background commands, on purpose: they are the person's running work, and a Thread that
//! is in the fold has nobody to watch a dev server or a watcher it started. Each one is asked to end the way a press on its own Stop in the tray asks (`Input::StopRun` for a
//! program, `Input::StopTask` for a task of the agent's own), so what happens to it after that is what a press does, and the window says only how many it asked
//! (`Workspace::stop_background_of`).

use super::*;
use crate::running::StopState;

impl ChatView {
    /// Asks every background command that this Thread lists and that takes a Stop to end, and gives how many it asked: the programs the agent left running (all of them, also the
    /// ones the tray folds under `and 3 more`) that no Stop is waiting for, and the tasks of the agent's own that it said it can end (`canStop`) and that no Stop waits for. A program
    /// that did not end when it was asked once is left alone: the second press, which ends it with no asking, is the person's. A task that the agent gave no Stop for is left going and
    /// is not counted, for nothing was asked of it. A Thread whose program is gone, or that is kept as a picture, has nobody to take a Stop: none.
    pub(crate) fn stop_background_commands(&mut self, cx: &mut Context<Self>) -> usize {
        let asks: Vec<chat::Input> = match self.terminal.read(cx).chat() {
            Some(log) if tray::may_stand(log.over, self.still, false) => tray::Tray::all(&log.running)
                .iter()
                .filter(|row| matches!(row.stop, StopState::Running))
                .map(|row| chat::Input::StopRun { pid: row.key.0 })
                .chain(tray::tasks_of(&log.subagents).iter().filter(|row| row.offers_a_press()).map(|row| chat::Input::StopTask { id: row.id.clone() }))
                .collect(),
            _ => return 0,
        };
        asks.iter().filter(|ask| self.tell(ask, cx)).count()
    }
}
