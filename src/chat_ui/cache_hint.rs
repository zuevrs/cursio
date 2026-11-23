//! Whether the prompt cache of a Claude Thread is probably still warm, and what the Thread says of it.
//!
//! Claude keeps the start of a request, which is the whole context so far, in a cache for a short while: five minutes unless the request asked for an hour. A request that comes after
//! the cache has gone reads the whole context again at the full price, and a person who steps away for a quarter of an hour and then sends one word pays for all of it with nothing to say so.
//! This says it, as an ESTIMATE, from what the Thread has: when the agent last finished a turn that the Thread watched (the clock is TOLD, as the live line's is, so a script steps it) and how big
//! the context is. It is told and never acted on: nothing that is sent changes, and no button stands in the line.
//!
//! What the window is told: `chat::Usage` holds the size of the context, the window and the cost, and the engine adds, at the end of each turn of Claude Code, what the answer that ended it said of the
//! cache (`chat::Event::Cache`): the tokens read from it, written to it and sent outside it, and the lifetime of a write where the answer names one. The counts are the turn's, not a request's (the adapter
//! adds the requests of a turn together), so the tip says `Last turn`. The adapter that is pinned does not name the lifetime: its answer has five counts and no split of a write by how long it is kept
//! (that split is in the SDK's own record, which the adapter reads for itself), so `Observation::ttl` stays none, which is five minutes, until an answer names it. An hour-long cache (what a write may ask
//! for) is therefore taken for expired after five minutes: the estimate errs towards telling a person, never towards a bill nobody told them of. Every agent that is not Claude is `Unknown`, and an
//! `Unknown` Thread has no line and no words in its tip.
//!
//! The rules (`assess`, `tip`, `strip_words`) and the memory (`Seen`) are plain data, tested with no window (`tests/cache_hint.rs`); what is drawn of them is under `impl ChatView`.

use super::*;
use crate::vendors::VendorId;

/// How long a write to the cache is kept unless it asked for more.
pub(super) const DEFAULT_TTL: Duration = Duration::from_secs(5 * 60);

/// The most a write can ask for: an hour. A lifetime that is told as longer than this is not believed (the cache would outlive anything it was ever offered), and one that is told as nothing is not either.
pub(super) const LONGEST_TTL: Duration = Duration::from_secs(60 * 60);

/// What the context holds at least for the line over the field to stand. Under it reading the context again costs little and the line would be a nag; the tip says it at any size.
pub(super) const LINE_FROM: u64 = 20_000;

/// How long after the last moment of the cache the frame that draws the line is asked for, so that the clock has gone past it when the frame is made.
const WAKE_AFTER: Duration = Duration::from_millis(250);

/// The three numbers that the agent says of the turn that ended last (it tallies the requests of a turn together): what it read from the cache, what it wrote to it and what went in outside
/// it. Each is some only where the agent said it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Request {
    pub read: Option<u64>,
    pub written: Option<u64>,
    pub input: Option<u64>,
}

/// Everything the estimate is made from, as values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Observation {
    /// The agent is Claude. For every other agent the cache is not this one's, and nothing is said.
    pub claude: bool,
    /// How long a write was seen to be kept; none where it was not (five minutes is taken, `lifetime`).
    pub ttl: Option<Duration>,
    /// When the agent last finished a turn that was lived here; none where there was none.
    pub last_response_at: Option<SystemTime>,
    /// How much the context holds, as the agent says; none where it said nothing.
    pub context_tokens: Option<u64>,
    /// How much the agent says its window holds; none where it said nothing.
    pub window: Option<u64>,
    /// What the agent said of its last turn.
    pub last_request: Request,
}

/// What can be said of the cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Warmth {
    Warm,
    Expired,
    Unknown,
}

/// How long the cache is kept, for a lifetime that was `observed` or was not: one that was told as nothing or as more than the longest a write can ask for is not believed.
pub(super) fn lifetime(observed: Option<Duration>) -> Duration {
    match observed {
        Some(time) if !time.is_zero() => time.min(LONGEST_TTL),
        _ => DEFAULT_TTL,
    }
}

/// How long ago the last response was; none where there was none, and none where the clock reads before it (a clock that was set back says nothing of how long ago).
pub(super) fn idle(last: Option<SystemTime>, now: SystemTime) -> Option<Duration> {
    now.duration_since(last?).ok()
}

/// Whether the cache is probably warm: warm for as long as the lifetime has not gone by since the last response, expired after. Unknown for an agent that is not Claude, with no response yet,
/// with no usage (or an empty context, where there is nothing to lose) and where the clock reads before the response.
pub(super) fn assess(observation: &Observation, now: SystemTime) -> Warmth {
    if !observation.claude || observation.context_tokens.is_none_or(|used| used == 0) {
        return Warmth::Unknown;
    }
    match idle(observation.last_response_at, now) {
        None => Warmth::Unknown,
        Some(idle) if idle < lifetime(observation.ttl) => Warmth::Warm,
        Some(_) => Warmth::Expired,
    }
}

/// What the next message reads again once the cache is gone: the whole context, and never more than the window holds (an agent that says its context is bigger than its window is wrong
/// about one of the two, and the window is what a request can hold).
fn rereads(observation: &Observation) -> Option<u64> {
    let used = observation.context_tokens.filter(|used| *used > 0)?;
    Some(observation.window.filter(|window| *window > 0).map_or(used, |window| used.min(window)))
}

/// A count of tokens for a sentence that says `about`: a thousand is the least that is said from ten thousand up (`84k`, not `84.3k`).
pub(super) fn about_words(count: u64) -> String {
    if count >= 10_000 { chat::compact(count.saturating_add(500) / 1_000 * 1_000) } else { chat::compact(count) }
}

/// How long ago, as the window says a time everywhere (`crate::elapsed`): `just now` under a minute, `7m ago`, `1h ago`, `yesterday`, `3d ago`. It is a whole phrase, so the row that holds it
/// is `Last response 7m ago` and never `Last response 7 min ago` (a time spelled by hand is a fault that `words_test` finds).
pub(super) fn ago_words(idle: Duration) -> String {
    crate::elapsed::ago(idle.as_secs())
}

/// The three numbers of a turn in a sentence, as many of them as the agent said: `Last turn: 40k read from the cache, 1.5k written to it, 12 not cached.`
fn request_words(request: &Request) -> Option<String> {
    let parts: Vec<String> = [
        request.read.map(|count| tr_f!("{} read from the cache", chat::compact(count))),
        request.written.map(|count| tr_f!("{} written to it", chat::compact(count))),
        request.input.map(|count| tr_f!("{} not cached", chat::compact(count))),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| tr_f!("Last turn: {}.", parts.join(", ")))
}

/// What the tooltip of the context ring adds for a Thread whose cache can be spoken of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Tip {
    /// The rows under the first row of the tooltip, which says how full the context is: `Prompt cache: likely warm` and `Last response 7 min ago`.
    pub rows: Vec<String>,
    /// The sentences that follow what the tooltip said already, the last of them that it is an estimate.
    pub sentences: Vec<String>,
}

impl Tip {
    /// The rows of the tooltip: `first` is its own first row (how full the context is) and the rest are these.
    pub(super) fn all_rows(&self, first: String) -> Vec<(SharedString, Option<SharedString>)> {
        std::iter::once(first).chain(self.rows.iter().cloned()).map(|words| (SharedString::from(words), None)).collect()
    }

    /// The line under the rows: what the tooltip said under its first row already (`details`, which may be nothing), and these sentences after it.
    pub(super) fn paragraph(&self, details: &str) -> String {
        let details = details.trim().trim_end_matches('.');
        let sentences = self.sentences.join(" ");
        if details.is_empty() { sentences } else { format!("{details}. {sentences}") }
    }
}

/// What the tooltip of the ring says of the cache; none where nothing can be said (`Unknown`).
pub(super) fn tip(observation: &Observation, now: SystemTime) -> Option<Tip> {
    let warmth = assess(observation, now);
    let idle = idle(observation.last_response_at, now).filter(|_| warmth != Warmth::Unknown)?;
    let state = if warmth == Warmth::Warm { tr!("likely warm") } else { tr!("likely expired") };
    let rows = vec![tr_f!("Prompt cache: {state}", state = state), tr_f!("Last response {}", ago_words(idle))];
    let mut sentences = Vec::new();
    if warmth == Warmth::Expired
        && let Some(count) = rereads(observation)
    {
        sentences.push(tr_f!("The next message may re-read about {} tokens.", about_words(count)));
    }
    sentences.extend(request_words(&observation.last_request));
    sentences.push(tr!("This is an estimate.").to_string());
    Some(Tip { rows, sentences })
}

/// The line over the field, where it is due: the cache is expired and the context holds at least `LINE_FROM` tokens. None everywhere else.
pub(super) fn strip_words(observation: &Observation, now: SystemTime) -> Option<String> {
    if assess(observation, now) != Warmth::Expired {
        return None;
    }
    let count = rereads(observation).filter(|count| *count >= LINE_FROM)?;
    Some(tr_f!("The cache has expired: the next message re-reads about {} tokens", about_words(count)))
}

/// What a Thread remembers of its cache between frames: when it last saw its agent finish a turn, and how long a write was last said to be kept.
///
/// The time is taken only from a turn that was seen to be lived: the agent at work, and then at rest. It is never taken from what a Thread was told when it came back to a session (the replay is
/// the past of another process, and whether its cache is gone is something nobody here knows), so such a Thread is `Unknown` until a turn is lived in it, and that is the honest answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Seen {
    working: bool,
    at: Option<SystemTime>,
    session: Option<String>,
    ttl: Option<Duration>,
}

impl Seen {
    /// Looks at the Thread once: `working` is whether the agent is at work, `session` which conversation it is, `now` what the clock reads. Where work that was seen has just ended, the
    /// time is taken, and true is said so that a frame can be asked for when the cache is no longer likely to be warm. Another conversation (a new session in the same pane) has another cache, and
    /// forgets the time; a conversation that is only now said which it is does not.
    pub(super) fn see(&mut self, working: bool, session: Option<&str>, now: SystemTime) -> bool {
        if let (Some(known), Some(told)) = (self.session.as_deref(), session)
            && known != told
        {
            self.at = None;
            self.ttl = None;
        }
        if session.is_some() {
            self.session = session.map(str::to_string);
        }
        let ended = self.working && !working;
        self.working = working;
        if ended {
            self.at = Some(now);
        }
        ended
    }

    /// When the agent last finished a turn that was watched.
    pub(super) fn last_response(&self) -> Option<SystemTime> {
        self.at
    }

    /// What the agent said, at the end of the turn that was just seen to end, of how long a write is kept (`secs`). A later turn may say nothing of it (one that wrote nothing has no write to say
    /// it of), and then what was said before stands; a lifetime of nothing is not one, and none is believed past an hour (`lifetime` says the same of what is read).
    pub(super) fn keeps(&mut self, secs: Option<u64>) {
        if let Some(secs) = secs.filter(|secs| *secs > 0) {
            self.ttl = Some(Duration::from_secs(secs).min(LONGEST_TTL));
        }
    }

    /// How long a write was last said to be kept; none where no turn of this conversation said it.
    pub(super) fn kept(&self) -> Option<Duration> {
        self.ttl
    }
}

impl ChatView {
    /// What the Thread knows of its cache now, as values for the rules.
    pub(super) fn cache_observation(&self, cx: &App) -> Observation {
        let term = self.terminal.read(cx);
        let Some(log) = term.chat() else {
            return Observation::default();
        };
        let claude = live_line::card_of(log, term.chat_command()).is_some_and(|card| card.id == VendorId::Claude);
        let said = log.cache.unwrap_or_default();
        Observation {
            claude,
            ttl: self.memory.cache.kept(),
            last_response_at: self.memory.cache.last_response(),
            context_tokens: log.usage.as_ref().map(|usage| usage.used),
            window: log.usage.as_ref().map(|usage| usage.size),
            last_request: Request { read: said.read, written: said.written, input: said.input },
        }
    }

    /// What the tooltip of the ring adds for this Thread. A Thread that has seen no end of a turn says nothing, and is not asked what its agent is.
    pub(super) fn cache_tip(&self, cx: &App) -> Option<Tip> {
        self.memory.cache.last_response()?;
        tip(&self.cache_observation(cx), when::wall())
    }

    /// Looks at the Thread at each `sync`, which is made each time its program told something, also when it is out of sight (a tab that is not in front is not drawn): the end of a turn is noticed
    /// when it comes, not when a frame is next made, so the time of the last response is the time of the response.
    pub(super) fn cache_look(&mut self, cx: &mut Context<Self>) {
        let (ended, kept) = {
            let log = self.terminal.read(cx).chat();
            let working = log.is_some_and(|log| log.working.is_some());
            let ended = self.memory.cache.see(working, log.and_then(|log| log.session.as_deref()), when::wall());
            // What the agent said of the turn that has just ended is in the log by now: it is told before the end of the turn.
            (ended, log.and_then(|log| log.cache).and_then(|cache| cache.kept_secs))
        };
        if ended {
            self.memory.cache.keeps(kept);
            self.cache_wake(cx);
        }
    }

    /// Asks for a frame at the moment the cache is no longer likely to be warm: a Thread at rest draws nothing by itself, and the line would come for nobody to see until something else moved.
    fn cache_wake(&self, cx: &mut Context<Self>) {
        let left = lifetime(self.cache_observation(cx).ttl) + WAKE_AFTER;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// The line over the field, for this frame: one dim line with a quiet mark, the sentence and nothing to press. Nothing is drawn while the agent works or is not up, while a card of a question
    /// stands over the field, where the Thread is over, and for any Thread whose cache is not expired or whose context is small (`strip_words`); where it is not drawn it takes no room.
    pub(super) fn cache_strip(&self, asking: bool, cx: &App) -> Option<AnyElement> {
        forget_named("chat-cache-notice");
        self.memory.cache.last_response()?;
        let at_rest = self.terminal.read(cx).chat().is_some_and(|log| log.ready && !log.over && log.working.is_none());
        if asking || !at_rest {
            return None;
        }
        let words = strip_words(&self.cache_observation(cx), when::wall())?;
        let theme = self.theme;
        let line = div()
            .w_full()
            .min_w_0()
            .pb(px(S2))
            .px(px(S2))
            .flex()
            .items_center()
            .gap(px(S2))
            .child(div().flex_none().child(glyph(assets::INFORMATION_CIRCLE, crate::controls::ICON_SMALL, theme.text_faint)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(words)));
        Some(named(line, || "chat-cache-notice".to_string()).into_any_element())
    }
}
