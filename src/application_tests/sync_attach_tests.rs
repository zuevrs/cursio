use crate::session::{Incoming as Told, Proxy, Sink};
use crate::testkit::{server::{Window, check_cuts, check_expiry}, term::Size};
use crate::{osc, wire};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Osc52, Term};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use std::sync::{Arc, atomic::AtomicBool, mpsc};

/// A window of a person: the real sink of a pane and its terminal, and what the server queued for it is taken as the window takes it.
struct Far {
    sink: Arc<Sink>,
    term: Arc<FairMutex<Term<Proxy>>>,
    _told: UnboundedReceiver<Told>,
}

impl Window for Far {
    type Listener = Proxy;

    fn term(&self) -> &FairMutex<Term<Proxy>> { &self.term }

    fn expire(&self) { self.sink.expire_sync(); }

    fn new(cols: usize, rows: usize, history: usize) -> Far {
        let (tx, told) = unbounded();
        let proxy = Proxy::new(tx, Arc::new(AtomicBool::new(false)));
        let term = Arc::new(FairMutex::new(Term::new(osc::emulator(history, Osc52::OnlyCopy), &Size(cols, rows), proxy.clone())));
        Far { sink: Sink::new(term.clone(), proxy), term, _told: told }
    }

    /// What the window does with each frame of its queue, in order: a picture is put in, output is given to the pane.
    fn take(&self, queue: &mpsc::Receiver<Arc<Vec<u8>>>) {
        for frame in queue.try_iter() {
            let mut bytes = &frame[..];
            match wire::read_raw(&mut bytes).ok().and_then(|raw| raw.into_outgoing().ok()) {
                Some(wire::Outgoing::Snapshot { cols, rows, data, .. }) => self.sink.restore_for_test(cols, rows, &data),
                Some(wire::Outgoing::Output { data, .. }) => self.sink.feed(&data),
                _ => {}
            }
        }
    }
}

#[test]
fn a_window_that_is_shown_a_pane_inside_a_synchronized_update_shows_what_the_pane_shows_and_draws_the_update_when_it_ends_with_the_cut_at_any_byte() {
    check_cuts::<Far>();
}

#[test]
fn an_update_that_never_ends_is_not_drawn_early_by_a_window_that_is_shown_the_pane_and_is_drawn_by_it_when_its_time_is_over() {
    check_expiry::<Far>();
}
