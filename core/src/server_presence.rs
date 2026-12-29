//! Who else is attached to this server (b3716, his A1065a-b; Rex Beta's `SessionPresence`: a client count, an away count, away since).
//!
//! The standalone server holds the panes of a computer and serves more than one window: one on a laptop, one at a desk, one that is left open at home. A window of this build says
//! `Request::Away` when it joins and each time it goes away (another program has the keyboard, or it is hidden) or comes back, and by saying it once says that it reads `Reply::Attached`:
//! it is told how many OTHER windows there are, how many of those are away and for how long the one that has been away the longest has been. A window of an older build says nothing, so
//! it is counted as a window that is here and is told nothing (a word that it cannot read ends its conversation). A command line is no window: a connection is counted when it said
//! `outside` in its greeting, as every window does, or when it said `Away`.

use super::*;

/// One window of the others, as a window that is told of them has to know it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Seen {
    /// In use, or at least not said to be away.
    Here,
    /// Away since this moment.
    Away(Instant),
}

/// What the windows that are told have said of themselves: `None` while one is here, and the moment that it went away otherwise. A window that has said nothing has no entry.
#[derive(Default)]
pub(super) struct Presence {
    pub(super) said: Mutex<HashMap<u64, Option<Instant>>>,
}

/// The count that a window is told of the others: how many, how many of them are away, and how long the one that went away first has been.
pub(super) fn tally(others: &[Seen], now: Instant) -> (u32, u32, Option<Duration>) {
    let away: Vec<Instant> = others.iter().filter_map(|seen| if let Seen::Away(since) = seen { Some(*since) } else { None }).collect();
    let longest = away.iter().min().map(|since| now.saturating_duration_since(*since));
    (others.len() as u32, away.len() as u32, longest)
}

impl Server {
    /// A window said that it is away, or that it is back (`Request::Away`): it is told who else is attached, and so are the others, who have one window more or less here. Saying that it is
    /// away again keeps the moment that it went.
    pub(super) fn window_away(&self, client: &Client, away: bool) {
        {
            let mut said = lock(&self.presence.said);
            let kept = said.get(&client.id).copied().flatten();
            said.insert(client.id, if away { kept.or_else(|| Some(Instant::now())) } else { None });
        }
        self.tell_attached();
    }

    /// A connection has been put among the clients: if it is a window the windows that count the others are told that there is one more. A command line that comes tells nobody
    /// anything; it is a window when it said `outside` in its greeting, and a window of an older build (which says nothing else) is counted so.
    pub(super) fn window_joined(&self, client: &Client) {
        if client.outside {
            self.tell_attached();
        }
    }

    /// A connection is gone: what it said of itself goes with it, and the windows that are left are told that there is one fewer. A command line that comes and goes is no window and
    /// tells nobody anything.
    pub(super) fn forget_presence(&self, client: &Client) {
        let said = lock(&self.presence.said).remove(&client.id).is_some();
        if said || client.outside {
            self.tell_attached();
        }
    }

    /// Tells each window that said `Away` how many other windows are attached and how many of those are away (`Reply::Attached`), each its own count.
    pub(super) fn tell_attached(&self) {
        let said = lock(&self.presence.said).clone();
        let windows: Vec<Arc<Client>> = lock(&self.clients).iter().filter(|client| client.outside || said.contains_key(&client.id)).cloned().collect();
        let now = Instant::now();
        for watcher in windows.iter().filter(|window| said.contains_key(&window.id)) {
            let others: Vec<Seen> = windows
                .iter()
                .filter(|other| other.id != watcher.id)
                .map(|other| said.get(&other.id).copied().flatten().map_or(Seen::Here, Seen::Away))
                .collect();
            let (others, away, longest) = tally(&others, now);
            watcher.reply(&Reply::Attached { others, away, away_for_ms: longest.map(|length| u64::try_from(length.as_millis()).unwrap_or(u64::MAX)) });
        }
    }
}
