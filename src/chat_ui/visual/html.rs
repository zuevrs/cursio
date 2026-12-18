//! The HTML visual (` ```visual `): one page that an agent drew, a chart, a mockup or a demo, shown in the Thread in a web view that has no way out.
//!
//! This file is what needs no window and no web view. How a page is made safe to hand over (`Page::of`: the caps, the policy that is written into the page itself,
//! the colours of the Thread's ground as variables), what the web view may do (`Guard`: show the one page it was given and nothing else, every other ask refused
//! and counted), how tall the card is (`height_of`), whether the page still answers (`Live::check`), and what the view tells back (`from_page`, `Event`, `Live`).
//! The view itself is a `Host`, which is the system's web view in a window that can hold one and a stand-in in a test.
//!
//! What stops a page, and where:
//! - the page's own policy (`POLICY`, a `<meta>` that comes before anything of the agent's): no address of any kind can be loaded, no frame, no worker, no form
//!   is sent, no base address is set; scripts and styles are those inside the page and images are those it carries as `data:`;
//! - the host, which refuses every navigation but the load of the page it was given, every window the page asks for, every file chooser and download,
//!   keeps no cookie or login (its store is not the Browser's), and shuts the network of the view with the system's own switches, which hold for what the page's policy cannot
//!   reach: the connection that the system opens ahead for a hint or for a click on a link, before anything is asked;
//! - the watch (`Live::check`): a page that stops answering is cut and the card says so, and a page that is too large is not given to a view at all.
//!
//! The page cannot see how it is watched: the messages that tell its height and that it is alive are sent from a script in a world of their own (`WATCH_SCRIPT`),
//! which the page's scripts can neither read nor answer.

use crate::chat_ui::mermaid;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

/// The most of HTML that is handed to a web view, in bytes: a visual is a few kilobytes, and one that is more is not a visual.
pub(crate) const MOST_HTML: usize = 256 * 1024;
/// The tallest that a card is, in points, the shortest, and the height before the page says its own.
pub(crate) const MOST_HEIGHT: f32 = 640.0;
pub(crate) const LEAST_HEIGHT: f32 = 48.0;
pub(crate) const FIRST_HEIGHT: f32 = 200.0;
/// How often the page's watch script tells that it is alive, and how long the silence of a page is let be before it is cut (a page that has told nothing yet has
/// longer: it is still being loaded). A page that is not on the screen is not asked: a view that is hidden is slowed down by the system.
pub(crate) const BEAT: Duration = Duration::from_millis(500);
pub(crate) const SILENT_FOR: Duration = Duration::from_secs(6);
pub(crate) const FIRST_BEAT_WITHIN: Duration = Duration::from_secs(10);
/// How long a page may be out of sight before its view is let go of, and its process ended: a page that is not looked at is not asked whether it answers, and one that spins burns a
/// core where nobody sees it. The card makes the view again when it is shown.
pub(crate) const HIDDEN_FOR: Duration = Duration::from_secs(120);
/// How many views a window keeps alive at once: the one that is put away longest ago is let go of when a seventh is made.
pub(crate) const MOST_LIVE: usize = 6;
/// The longest that a message of the page's watch script may be: the longer ones are not read.
const MOST_MESSAGE: usize = 160;
/// The name that the watch script's messages go to (`window.webkit.messageHandlers.cursio`), in the world of the watch only.
pub(crate) const HANDLER: &str = "cursio";

/// The policy that the page carries as its first line. Everything is shut (`default-src 'none'`) and what is opened is only what lies inside the page: its own scripts and
/// styles, and pictures, fonts and media that it carries as `data:`. A request for any address, a frame, a worker, a plugin, a form that is sent and a base address are
/// all refused by the web view itself, and each refusal is told to the watch script (`securitypolicyviolation`), which counts it. It is one line in a file of its own
/// (`assets/visual/policy.txt`, no newline at its end): the page carries it word for word.
pub(crate) const POLICY: &str = include_str!("../../../assets/visual/policy.txt");

/// The name of the attribute that makes a `<meta>` a policy of the document, as HTML spells it (a name of the markup, which no person reads).
const POLICY_ATTRIBUTE: &str = "http-equiv";

/// What the page's own scripts are given before they run, in the world they share with it: the few things that a page could use to reach outside are taken away. It is
/// a second fence and not the first (a page that gets round it is still under `POLICY` and the host): no window of its own, no clipboard, no camera, no microphone, no
/// peer connection. What is taken away cannot be put back by the page: the names are fixed. A window that a script asks for is none, and the stand-in says so to the watch by the event
/// that the policy's refusals are told by, so that it is counted as a refused window. It is a script in a file of its own (`assets/visual/page.js`).
pub(crate) const PAGE_SCRIPT: &str = include_str!("../../../assets/visual/page.js");

/// What the page's watch script does, in a world of its own: every `BEAT` it tells the height of what the page shows and how many of the page's asks the policy
/// has refused, and which was the last. The message is `b HEIGHT COUNT DIRECTIVE`; nothing else is sent, and a page that stalls stops it, which is how a page that never
/// ends is known. `webkit.messageHandlers.cursio` is the handler of that world only. It is a script in a file of its own (`assets/visual/watch.js`).
pub(crate) const WATCH_SCRIPT: &str = include_str!("../../../assets/visual/watch.js");

/// Why a page is not given to a web view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Unfit {
    /// There is nothing in it.
    Empty,
    /// It is more than `MOST_HTML` bytes, which is what it is.
    TooBig(usize),
}

impl Unfit {
    /// What the head of the card says: the block stays its source, with this said.
    pub(crate) fn words(&self) -> String {
        match self {
            Unfit::Empty => tr!("Nothing to draw").to_string(),
            Unfit::TooBig(_) => tr_f!("Too large to draw (over {size} KB)", size = MOST_HTML / 1024),
        }
    }
}

/// A page, ready for a web view: the whole document, and a number that names what it was made of (the source and the colours).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Page {
    pub(crate) document: String,
    pub(crate) key: u64,
}

/// Whether `text` is `#rrggbb`: the colours of a page are written into a style, so nothing else is.
fn hex_or(text: &str, fallback: &'static str) -> String {
    let ok = text.len() == 7 && text.starts_with('#') && text[1..].chars().all(|ch| ch.is_ascii_hexdigit());
    if ok { text.to_ascii_lowercase() } else { fallback.to_string() }
}

impl Page {
    /// The page for the source that an agent wrote, in the colours of the Thread's ground (`colors`; `dark` is the look's kind, which sets the page's colour scheme), or
    /// why there is none. The source is put as it is after the page's own head, which has the policy first: whatever the source says of its own head, its policy and
    /// its base address cannot undo that one (a second policy only narrows the first).
    pub(crate) fn of(source: &str, colors: &mermaid::Colors, dark: bool) -> Result<Page, Unfit> {
        if source.trim().is_empty() {
            return Err(Unfit::Empty);
        }
        if source.len() > MOST_HTML {
            return Err(Unfit::TooBig(source.len()));
        }
        let body = source.replace('\0', "\u{fffd}");
        let ink = hex_or(&colors.text, "#808080");
        let dim = hex_or(&colors.dim, "#808080");
        let line = hex_or(&colors.line, "#808080");
        let fill = hex_or(&colors.fill, "#808080");
        let accent = hex_or(&colors.stroke, "#808080");
        let ground = hex_or(&colors.ground, if dark { "#1e1e1e" } else { "#ffffff" });
        let frame = hex_or(&colors.frame, "#808080");
        let scheme = if dark { "dark" } else { "light" };
        let document = format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta {POLICY_ATTRIBUTE}=\"Content-Security-Policy\" content=\"{POLICY}\">\
             <meta name=\"color-scheme\" content=\"{scheme}\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
             <style>:root{{--ink:{ink};--dim:{dim};--line:{line};--fill:{fill};--accent:{accent};--ground:{ground};--frame:{frame};color-scheme:{scheme}}}\
             html,body{{margin:0;background:var(--ground);color:var(--ink)}}\
             body{{padding:12px 14px;font:13px/1.5 -apple-system,BlinkMacSystemFont,system-ui,sans-serif;overflow-wrap:anywhere}}\
             a{{color:var(--accent)}}</style></head><body>{body}</body></html>"
        );
        let key = {
            let mut hasher = DefaultHasher::new();
            (source, &ink, &dim, &line, &fill, &accent, &ground, &frame, dark).hash(&mut hasher);
            hasher.finish()
        };
        Ok(Page { document, key })
    }
}

/// How tall the card is for the height that the page tells, in points: not shorter than `LEAST_HEIGHT` and not taller than `MOST_HEIGHT`, a page that tells no number
/// (or one that is not a number) has `FIRST_HEIGHT`.
pub(crate) fn height_of(reported: f64) -> f32 {
    if !reported.is_finite() {
        return FIRST_HEIGHT;
    }
    (reported.ceil().clamp(0.0, 1.0e6) as f32).clamp(LEAST_HEIGHT, MOST_HEIGHT)
}

/// What a refused ask was, in the words of what a person would call it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// A request for an address: a fetch, a picture, a script, a style sheet, a font, a frame, a socket.
    Network,
    /// A click on a link.
    Link,
    /// A form that was sent.
    Form,
    /// A window of its own (`window.open`, a link with a target).
    Window,
    /// A file that the page would have saved.
    Download,
    /// A file, as a chooser or as an address.
    File,
    /// A program: an address of a scheme that opens one (`mailto:`, `tel:`, another application's).
    Program,
    /// Anything else that a page asked and the view did not do.
    Other,
}

impl Why {
    /// The words for the tip of the line that says what was refused.
    pub(crate) fn words(self) -> &'static str {
        match self {
            Why::Network => tr!("a request for an address"),
            Why::Link => tr!("a click on a link"),
            Why::Form => tr!("a form that was sent"),
            Why::Window => tr!("a window of its own"),
            Why::Download => tr!("a download"),
            Why::File => tr!("a file"),
            Why::Program => tr!("a program"),
            Why::Other => tr!("something else"),
        }
    }

    /// The directive of the page's policy that refused an ask, as the policy names it, and what that was: everything that loads something is a request for an address, a form
    /// that is sent is a form, a window that a script asked for (`window-open`, which the page script's stand-in for `window.open` names) is a window, and the directives that do not
    /// refuse an ask (`base-uri`, `sandbox`, `frame-ancestors`) are nothing.
    pub(crate) fn of_directive(directive: &str) -> Option<Why> {
        match directive {
            "default-src" | "script-src" | "script-src-elem" | "script-src-attr" | "style-src" | "style-src-elem" | "style-src-attr" | "img-src" | "font-src" | "media-src" | "connect-src" | "frame-src"
            | "child-src" | "worker-src" | "object-src" | "manifest-src" | "prefetch-src" => Some(Why::Network),
            "form-action" => Some(Why::Form),
            "window-open" => Some(Why::Window),
            "base-uri" => Some(Why::Other),
            _ => None,
        }
    }
}

/// How a frame is told to go somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Nav {
    /// A click on a link.
    Link,
    /// A form that was sent.
    Form,
    /// Anything else: a script that sets the address, a refresh, the first load that the host itself makes, going back or forward.
    Other,
}

/// What a web view asks of the host before it does it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask<'a> {
    /// A frame is about to go to `url`. `main` is whether it is the page's own frame.
    Navigate { url: &'a str, nav: Nav, main: bool },
    /// The page asked for a window of its own, at `url`.
    Window { url: &'a str },
    /// A file chooser was asked for.
    Chooser,
    /// A file is to be saved.
    Download,
}

/// What is done with an ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Allow,
    Refuse(Why),
}

/// What a web view may do. It shows the one page that it was given, and that is the only navigation that is allowed: the first one, to a blank address, once. What comes
/// after is the page asking, and every ask is refused. The state is one fact: whether the page was given yet.
#[derive(Debug, Default)]
pub(crate) struct Guard {
    given: bool,
}

/// The scheme of an address, in lower case, when it has one.
fn scheme_of(url: &str) -> Option<String> {
    let url = url.trim();
    let end = url.find(':')?;
    let scheme = &url[..end];
    (!scheme.is_empty() && scheme.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))).then(|| scheme.to_ascii_lowercase())
}

/// What an address that a page went to is, as a refusal: a file is a file, an address that opens a program is a program, and the rest, which is the web, is a request
/// for an address.
fn why_of_address(url: &str) -> Why {
    match scheme_of(url).as_deref() {
        Some("file") => Why::File,
        Some("http" | "https" | "ftp" | "ws" | "wss" | "data" | "blob" | "about") | None => Why::Network,
        Some("javascript") => Why::Other,
        Some(_) => Why::Program,
    }
}

impl Guard {
    /// Whether the page that Cursio hands over was given already (the tests read it; the host only asks `decide`).
    #[cfg(test)]
    pub(crate) fn given(&self) -> bool {
        self.given
    }

    /// What is done with an ask. The one thing that is allowed is the load of the page itself: a navigation of the page's own frame to a blank address (`about:blank` is
    /// the address that a page loaded from a string has), while it was not given yet. Everything after it, and every other ask, is refused, and the verdict says what it was.
    pub(crate) fn decide(&mut self, ask: Ask) -> Verdict {
        match ask {
            Ask::Navigate { url, nav: Nav::Other, main: true } if !self.given && matches!(url.trim(), "" | "about:blank") => {
                self.given = true;
                Verdict::Allow
            }
            Ask::Navigate { nav: Nav::Link, .. } => Verdict::Refuse(Why::Link),
            Ask::Navigate { nav: Nav::Form, .. } => Verdict::Refuse(Why::Form),
            Ask::Navigate { url, nav: Nav::Other, .. } => Verdict::Refuse(why_of_address(url)),
            Ask::Window { .. } => Verdict::Refuse(Why::Window),
            Ask::Chooser => Verdict::Refuse(Why::File),
            Ask::Download => Verdict::Refuse(Why::Download),
        }
    }
}

/// What a web view tells the window, by the key of its card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Event {
    /// The page's watch script spoke: it is alive, this tall, and the policy has refused `refused` asks of the page so far, the last by `last`.
    Beat { height: f64, refused: u32, last: Option<Why> },
    /// The host refused an ask.
    Refused(Why),
    /// The page was loaded.
    Loaded,
    /// The process of the page ended.
    Crashed,
    /// The page could not be loaded, and why.
    Failed(String),
    /// The pick script that a card starts (`comment`) said something: its message as the web view gave it, which the window reads with `browser::native::pick::decode`. It is kept as
    /// text and bounded (`MOST_PICK`): what it holds is read where the person's draft is, never here.
    Picked(String),
    /// The picture of a part of the page that was asked for (`Host::snapshot`): a PNG, or nothing where the view could not make one.
    Shot(Option<Vec<u8>>),
}

/// The most that a message of the pick script may weigh, as the Browser's pick holds it (`native::pick`): what is more is not read.
pub(crate) const MOST_PICK: usize = 192 * 1024;

/// What a message of the page's watch script is, when it is one: `b HEIGHT COUNT DIRECTIVE`. Anything else is nothing, and so is a message that is too long: the script is
/// in a world the page cannot reach, but a web view's message is still text from outside, read as little as can be.
pub(crate) fn from_page(message: &str) -> Option<Event> {
    if message.len() > MOST_MESSAGE {
        return None;
    }
    let mut parts = message.split(' ');
    if parts.next()? != "b" {
        return None;
    }
    let height: f64 = parts.next()?.parse().ok()?;
    let refused: u32 = parts.next()?.parse().ok()?;
    let last = Why::of_directive(parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    Some(Event::Beat { height, refused: refused.min(1_000_000), last })
}

/// Why a view stopped.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Stop {
    /// The page did not answer for `SILENT_FOR`.
    Silent,
    /// The process of the page ended.
    Crashed,
    /// The page could not be loaded, or the view could not be made.
    Failed(String),
}

impl Stop {
    /// What the head of the card says, with the source shown.
    pub(crate) fn words(&self) -> String {
        match self {
            Stop::Silent => tr!("Stopped: it did not answer").to_string(),
            Stop::Crashed => tr!("Stopped: its web view ended").to_string(),
            Stop::Failed(why) => tr_f!("Stopped: {why}", why = crate::graphemes::head(why, 120)),
        }
    }
}

/// Where a visual is in its life.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Phase {
    /// Made, and the page has not said anything yet.
    Loading,
    /// The page has answered.
    Running,
    /// It was stopped, and stays stopped.
    Stopped(Stop),
}

/// What a card knows of its web view: its phase, its height, and how many asks were refused.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Live {
    pub(crate) phase: Phase,
    pub(crate) height: f32,
    /// What the host refused (`Event::Refused`) and what the policy refused in the page (`Event::Beat`): the page's count is the page's own total, so it is kept apart and the
    /// two are added when they are shown.
    host_refused: u32,
    page_refused: u32,
    pub(crate) last: Option<Why>,
    /// The last time that the page was heard, or the time it was made or last shown: the silence is counted from it.
    since: Instant,
    heard: bool,
}

/// What an event changed, for the card: its height (the row is measured again), what it says (it is drawn again), or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Nothing,
    Drawn,
    Height,
}

impl Live {
    /// A visual that was made at `now` and has not been heard.
    pub(crate) fn begin(now: Instant) -> Live {
        Live { phase: Phase::Loading, height: FIRST_HEIGHT, host_refused: 0, page_refused: 0, last: None, since: now, heard: false }
    }

    /// How many asks were refused.
    pub(crate) fn refused(&self) -> u32 {
        self.host_refused.saturating_add(self.page_refused)
    }

    /// Whether it is stopped.
    pub(crate) fn stopped(&self) -> Option<&Stop> {
        match &self.phase {
            Phase::Stopped(stop) => Some(stop),
            _ => None,
        }
    }

    /// What the view said. A visual that is stopped hears nothing more.
    pub(crate) fn hear(&mut self, event: Event, now: Instant) -> Change {
        if self.stopped().is_some() {
            return Change::Nothing;
        }
        match event {
            Event::Beat { height, refused, last } => {
                self.since = now;
                self.heard = true;
                let mut change = Change::Nothing;
                if self.phase == Phase::Loading {
                    self.phase = Phase::Running;
                    change = Change::Drawn;
                }
                // The first message of the script comes before the page has a body, and says nothing of how tall it is.
                if height.is_finite() && height >= 1.0 {
                    let height = height_of(height);
                    if (height - self.height).abs() >= 1.0 {
                        self.height = height;
                        change = Change::Height;
                    }
                }
                if refused > self.page_refused {
                    // The line that says what was refused is under the page from the first refusal on: that one makes the card taller, the next ones only change its words.
                    let first = self.refused() == 0;
                    self.page_refused = refused;
                    self.last = last.or(self.last);
                    if first {
                        change = Change::Height;
                    } else if change == Change::Nothing {
                        change = Change::Drawn;
                    }
                }
                change
            }
            Event::Refused(why) => {
                let first = self.refused() == 0;
                self.host_refused = self.host_refused.saturating_add(1);
                self.last = Some(why);
                if first { Change::Height } else { Change::Drawn }
            }
            // The view was hidden until it was loaded: the card is drawn again, and puts it in.
            Event::Loaded => {
                self.since = now;
                Change::Drawn
            }
            Event::Crashed => self.stop(Stop::Crashed),
            Event::Failed(why) => self.stop(Stop::Failed(why)),
            // A pick and its picture are the Thread's to read (`comment`), and tell the card nothing of itself.
            Event::Picked(_) | Event::Shot(_) => Change::Nothing,
        }
    }

    fn stop(&mut self, stop: Stop) -> Change {
        self.phase = Phase::Stopped(stop);
        Change::Height
    }

    /// The silence of a page that is on the screen is looked at: one that has said nothing for as long as it may is stopped. True when it was stopped now (the card says so).
    pub(crate) fn check(&mut self, now: Instant) -> bool {
        if self.stopped().is_some() {
            return false;
        }
        let may = if self.heard { SILENT_FOR } else { FIRST_BEAT_WITHIN };
        if now.saturating_duration_since(self.since) >= may {
            self.phase = Phase::Stopped(Stop::Silent);
            return true;
        }
        false
    }

    /// The page is shown again after it was put away (scrolled out, another tab): a view that is hidden is slowed down by the system, so its silence while it was away is not held
    /// against it.
    pub(crate) fn shown_again(&mut self, now: Instant) {
        self.since = now;
    }

    /// The view was made again after it was let go of (it was hidden for long, or another visual needed its room): it loads again, at the height and with the count that it had so that the card does not
    /// jump, and has the time of a page that has not been heard. A visual that was stopped stays stopped.
    pub(crate) fn reopen(&mut self, now: Instant) {
        if self.stopped().is_none() {
            self.phase = Phase::Loading;
            self.since = now;
            self.heard = false;
        }
    }
}

/// The line under the page that says what the policy refused, when it refused anything: `No network here: 3 requests refused`.
pub(crate) fn refused_line(refused: u32) -> Option<String> {
    (refused > 0).then(|| tr_n!(refused, "No network here: {n} request refused", "No network here: {n} requests refused"))
}
