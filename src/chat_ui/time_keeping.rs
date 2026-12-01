//! The beat of a second that a Thread has for what is counted on its screen: the seconds that a turn has been at work, every third second the time that each program it left
//! running has been there (the tray), and the answer, once it is old, of the port of the server that the chip over the field names (`port_watch`). It runs only while one of
//! them is there to count. A Thread that stands at rest, and a Thread in a tab that nobody looks at is mostly one, keeps no clock: it was woken once a second, each Thread, for
//! as long as the window lived, to find that there was nothing to count. What starts to count starts the beat (the Thread hears something: `keep_time` is asked at each thing
//! it hears, when the view is made, and when an answer about a port comes), and the first beat that finds nothing to count ends it.

use super::*;

impl ChatView {
    /// Whether anything is counted by the beat now: a turn at work, a program left running, an answer of the port that has yet to be old. A view that is kept as a picture counts nothing.
    fn counts_time(&self, cx: &App) -> bool {
        !self.still && (self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || !log.running.is_empty()) || self.ports.counts_time())
    }

    /// Starts the beat of a second when something is counted by it and it is not running; it ends itself at the first beat that has nothing left to count.
    pub(super) fn keep_time(&mut self, cx: &mut Context<Self>) {
        if self.clock || !self.counts_time(cx) {
            return;
        }
        self.clock = true;
        cx.spawn(async move |this, cx| {
            let mut second = 0u32;
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                second = second.wrapping_add(1);
                let more = this.update(cx, |this, cx| {
                    // A Thread that is kept as a picture counts nothing (`still`). One that stands at rest is drawn again when what it knows of the server of its chip is old (`port_watch`).
                    let counting = this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || (tray::is_read_second(second) && !log.running.is_empty()));
                    if !this.still && (counting || this.ports.wake(widgets::now())) {
                        cx.notify();
                    }
                    this.clock = this.counts_time(cx);
                    this.clock
                });
                if !more.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Whether the beat is running, for a test.
    #[cfg(test)]
    pub(super) fn keeps_time(&self) -> bool {
        self.clock
    }
}
