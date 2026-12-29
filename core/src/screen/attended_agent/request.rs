//! What a request of boundary v1 may say, and nothing it may not.
//!
//! A request is JSON, and what an agent puts in it is not trusted: every key is named here, a key that is not named is refused (so a
//! claim such as `"approved": true` has nowhere to stand), and each word is cut to a size. The host's own keys (the thread, the lease,
//! the window and the generation) are read here too, because a request that holds them wrongly must not get further; whether they are
//! TRUE is for the adapter and for the core, which know the Threads and the leases.

use super::super::tree::{MOST_ELEMENT_TEXT, MOST_TREE_ELEMENTS};
use serde_json::Value;

/// The one version of the boundary there is.
pub(super) const VERSION: u64 = 1;

/// The longest opaque word: a thread, a lease, a window, a generation, a frame or the id of an element.
pub(super) const MOST_ID: usize = 128;

/// The longest role of an element.
pub(super) const MOST_ROLE: usize = 40;

/// The longest text that an act puts into a field.
pub(super) const MOST_VALUE: usize = 2_000;

/// The longest reason that an act gives the person, who reads it on their screen before they approve.
pub(super) const MOST_EXPLAIN: usize = 400;

/// The keys of boundary v1 and of its optional picture and follow-up observation.
const KEYS: [&str; 12] = ["v", "op", "thread", "lease", "window", "generation", "frame", "selector", "action", "scope", "image", "return_observation"];

/// The keys that say where something is. A selector says what an element IS; a place is the platform's to know, and a recipe made from places breaks at the next build.
pub(super) const PLACES: [&str; 12] =
    ["x", "y", "point", "points", "position", "pos", "bounds", "rect", "coords", "coordinates", "offset", "at"];

/// What the agent asks of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Op {
    /// Look: the tree of the window (or a picture of a frame whose tree was seen).
    Preview,
    /// Point at an element, on the person's screen. Nothing is done to it.
    Show,
    /// Do something to an element, once the person has approved it.
    Act,
    /// Stop what is being done and forget what was seen, until the agent looks again.
    Pause,
    /// Give the window back.
    Stop,
    /// Go on after a pause: what was seen before it is not trusted.
    Resume,
    /// Make a recipe of what was done, for another build of the same program.
    Replay,
}

impl Op {
    pub(super) fn word(self) -> &'static str {
        match self {
            Op::Preview => "preview",
            Op::Show => "show",
            Op::Act => "act",
            Op::Pause => "pause",
            Op::Stop => "stop",
            Op::Resume => "resume",
            Op::Replay => "replay",
        }
    }

    fn from_word(word: &str) -> Option<Op> {
        [Op::Preview, Op::Show, Op::Act, Op::Pause, Op::Stop, Op::Resume, Op::Replay].into_iter().find(|op| op.word() == word)
    }

    /// Whether it points at an element on the person's screen, makes the window do something, or lets it go on doing: only a person who is at the Thread may ask for it.
    pub(super) fn needs_a_person(self) -> bool {
        matches!(self, Op::Show | Op::Act | Op::Resume)
    }

    /// Whether it only takes power away. Such a request is let through for any Thread, as the one that gives the window back must always work.
    pub(super) fn takes_power_away(self) -> bool {
        matches!(self, Op::Pause | Op::Stop)
    }
}

/// How much of the screen the request is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    Window,
    /// The whole display, which is for looking at and never for acting on.
    Display,
}

impl Scope {
    pub(super) fn word(self) -> &'static str {
        match self {
            Scope::Window => "window",
            Scope::Display => "display",
        }
    }
}

/// What an act does to an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Press,
    Focus,
    SetValue,
    Select,
    Scroll,
    PressKey,
    Wait,
}

impl Kind {
    pub(super) fn word(self) -> &'static str {
        match self {
            Kind::Press => "press",
            Kind::Focus => "focus",
            Kind::SetValue => "set_value",
            Kind::Select => "select",
            Kind::Scroll => "scroll",
            Kind::PressKey => "press_key",
            Kind::Wait => "wait",
        }
    }

    fn from_word(word: &str) -> Option<Kind> {
        [Kind::Press, Kind::Focus, Kind::SetValue, Kind::Select, Kind::Scroll, Kind::PressKey, Kind::Wait].into_iter().find(|kind| kind.word() == word)
    }

    /// Whether it needs a word to go with it (what to type, which option, which way to scroll) and whether it may have one.
    pub(super) fn takes_value(self) -> bool {
        matches!(self, Kind::SetValue | Kind::Select | Kind::Scroll | Kind::PressKey | Kind::Wait)
    }
}

/// Which element, by what it is. Never by where it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Selector {
    /// The id the tree gave it, which holds for the frame that gave it and no other.
    pub id: Option<String>,
    pub role: Option<String>,
    pub name: Option<String>,
    /// Which of the elements that have the role and the name, from 0, in the order of the tree.
    pub index: Option<usize>,
}

impl Selector {
    pub(super) fn is_empty(&self) -> bool {
        self.id.is_none() && self.role.is_none() && self.name.is_none()
    }
}

/// What is done to the element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Action {
    pub kind: Kind,
    /// A desired switch state, never forwarded as an input or a permission.
    pub expected_checked: Option<bool>,
    pub value: Option<String>,
    /// Why, in the agent's words, for the person to read before they approve.
    pub explain: Option<String>,
}

/// A picture of a frame, as large as the agent says it needs and no larger than the adapter allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ImageAsk {
    pub max_side: Option<u32>,
    pub max_bytes: Option<u64>,
}

/// A request that was read and found right in form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Request {
    pub op: Op,
    pub thread: String,
    pub lease: Option<String>,
    pub window: Option<String>,
    pub generation: Option<String>,
    pub frame: Option<String>,
    pub selector: Option<Selector>,
    pub action: Option<Action>,
    pub scope: Scope,
    pub image: Option<ImageAsk>,
    pub return_observation: bool,
}

/// Why a request got no further: a short code that a program can read, and a sentence that an agent can.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Refused {
    pub code: &'static str,
    pub reason: String,
}

impl Refused {
    pub(super) fn new(code: &'static str, reason: impl Into<String>) -> Refused {
        Refused { code, reason: reason.into() }
    }
}

/// Whether a character is one that a person cannot see where it stands, or that reorders what is around it: a control, a zero-width mark, a bidirectional override.
pub(super) fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// Text from a window (or from a core) made safe to hand to an agent: no hidden character, every run of white space one space, cut to `most` letters between clusters.
pub(super) fn clean(text: &str, most: usize) -> String {
    let spaced: String = text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !is_hidden(*c)).collect();
    let one_line = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::graphemes::head(&one_line, most).to_string()
}

/// A word of the agent's, as it may be said back in a refusal: cleaned and short, for a name that an agent chose must not carry a sentence into the answer.
fn shown(word: &str) -> String {
    clean(word, 40)
}

/// An opaque word: something the host or the core made up and the agent only passes on. Printable ASCII, no space, 1 to `MOST_ID` characters.
pub(super) fn opaque(what: &str, value: &Value) -> Result<String, Refused> {
    let Some(text) = value.as_str() else {
        return Err(Refused::new("malformed", format!("{what} is a word")));
    };
    if text.is_empty() || text.len() > MOST_ID || !text.chars().all(|c| c.is_ascii_graphic()) {
        return Err(Refused::new("malformed", format!("{what} is 1 to {MOST_ID} printable characters with no space")));
    }
    Ok(text.to_string())
}

/// A word of the agent's that is read as text: no hidden character in it, and no more than `most` letters.
fn text(what: &str, value: &Value, most: usize, newlines: bool) -> Result<String, Refused> {
    let Some(text) = value.as_str() else {
        return Err(Refused::new("malformed", format!("{what} is text")));
    };
    if text.chars().any(|c| is_hidden(c) && !(newlines && matches!(c, '\n' | '\t'))) {
        return Err(Refused::new("malformed", format!("{what} has a character that cannot be seen")));
    }
    if text.chars().count() > most {
        return Err(Refused::new("malformed", format!("{what} is at most {most} letters")));
    }
    Ok(text.to_string())
}

fn number(what: &str, value: &Value, most: u64) -> Result<u64, Refused> {
    match value.as_u64() {
        Some(number) if number <= most => Ok(number),
        _ => Err(Refused::new("malformed", format!("{what} is a whole number up to {most}"))),
    }
}

fn selector(value: &Value) -> Result<Selector, Refused> {
    let Some(map) = value.as_object() else {
        return Err(Refused::new("malformed", "selector is an object"));
    };
    let mut chosen = Selector::default();
    for (key, one) in map {
        match key.as_str() {
            "id" => chosen.id = Some(opaque("selector.id", one)?),
            "role" => chosen.role = Some(text("selector.role", one, MOST_ROLE, false)?),
            "name" => chosen.name = Some(text("selector.name", one, MOST_ELEMENT_TEXT, false)?),
            "index" => chosen.index = Some(number("selector.index", one, MOST_TREE_ELEMENTS as u64)? as usize),
            place if PLACES.contains(&place) => {
                return Err(Refused::new("place", "a selector says what an element is (role, name, id), never where it is"));
            }
            other => return Err(Refused::new("unknown_key", format!("`{}` is not a key of a selector", shown(other)))),
        }
    }
    if chosen.is_empty() {
        return Err(Refused::new("malformed", "a selector has an id, or a role, or a name"));
    }
    Ok(chosen)
}

fn action(value: &Value) -> Result<Action, Refused> {
    let Some(map) = value.as_object() else {
        return Err(Refused::new("malformed", "action is an object"));
    };
    let (mut kind, mut said, mut explain) = (None, None, None);
    for (key, one) in map {
        match key.as_str() {
            "kind" => {
                let word = text("action.kind", one, 20, false)?;
                kind = Some(Kind::from_word(&word).ok_or_else(|| {
                    Refused::new("malformed", "action.kind is one of press, focus, set_value, select, scroll, press_key, wait")
                })?);
            }
            "expected_checked" => {}
            "value" => said = Some(text("action.value", one, MOST_VALUE, true)?),
            "chord" | "delta" | "ms" => {}
            "explain" => explain = Some(text("action.explain", one, MOST_EXPLAIN, false)?),
            place if PLACES.contains(&place) => {
                return Err(Refused::new("place", "an action says what to do to an element, never where on the screen"));
            }
            other => return Err(Refused::new("unknown_key", format!("`{}` is not a key of an action", shown(other)))),
        }
    }
    let kind = kind.ok_or_else(|| Refused::new("malformed", "an action has a kind"))?;
    let invalid = || Refused::new("malformed", "expected one supported chord, one scroll step or a wait of 50 to 3000 ms");
    let extra: Vec<_> = ["chord", "delta", "ms"].into_iter().filter(|k| map.contains_key(*k)).collect();
    if !extra.is_empty() || matches!(kind, Kind::PressKey | Kind::Wait) {
        if said.is_some() { return Err(invalid()) }
        said = Some(match (kind, extra.as_slice()) {
            (Kind::PressKey, ["chord"]) => {
                let parts = value["chord"].as_array().filter(|a| a.len() <= 2).ok_or_else(invalid)?;
                let keys = parts.iter().map(|v| text("key", v, 12, false)).collect::<Result<Vec<_>, _>>()?;
                crate::screen::attended_guard::reviewed_chord(&keys).ok_or_else(invalid)?
            }
            (Kind::Scroll, ["delta"]) => match value["delta"].as_i64() {
                Some(-1) => "up".into(), Some(1) => "down".into(), _ => return Err(invalid()),
            },
            (Kind::Wait, ["ms"]) => value["ms"].as_u64().filter(|ms| (50..=3000).contains(ms)).ok_or_else(invalid)?.to_string(),
            _ => return Err(invalid()),
        });
    }
    if kind == Kind::SetValue && said.as_deref() == Some("") { return Err(Refused::new("malformed", "expected non-empty text")) }
    if kind == Kind::Scroll && !matches!(said.as_deref(), Some("up" | "down")) { return Err(invalid()) }
    if kind.takes_value() && said.is_none() {
        return Err(Refused::new("malformed", format!("{} has a value", kind.word())));
    }
    if !kind.takes_value() && said.is_some() {
        return Err(Refused::new("malformed", format!("{} has no value", kind.word())));
    }
    let expected_checked = map.get("expected_checked").map(|v| {
        v.as_bool().filter(|_| kind == Kind::Press)
            .ok_or_else(|| Refused::new("malformed", "expected_checked is a boolean for a switch press"))
    }).transpose()?;
    Ok(Action { kind, value: said, explain, expected_checked })
}

fn image(value: &Value) -> Result<ImageAsk, Refused> {
    let Some(map) = value.as_object() else {
        return Err(Refused::new("malformed", "image is an object"));
    };
    let mut ask = ImageAsk { max_side: None, max_bytes: None };
    for (key, one) in map {
        match key.as_str() {
            "max_side" => ask.max_side = Some(number("image.max_side", one, u32::MAX as u64)? as u32),
            "max_bytes" => ask.max_bytes = Some(number("image.max_bytes", one, u64::MAX / 2)?),
            other => return Err(Refused::new("unknown_key", format!("`{}` is not a key of image", shown(other)))),
        }
    }
    Ok(ask)
}

fn scope(value: &Value) -> Result<Scope, Refused> {
    match value.as_str() {
        Some("window") => Ok(Scope::Window),
        Some("display") => Ok(Scope::Display),
        _ => Err(Refused::new("malformed", "scope is window or display")),
    }
}

/// Reads a request: the form of every key, and what each op needs to have been said. Whether the Thread is one that may ask is for the adapter.
pub(super) fn read(request: &Value) -> Result<Request, Refused> {
    let Some(map) = request.as_object() else {
        return Err(Refused::new("malformed", "a request is an object"));
    };
    if let Some(unknown) = map.keys().find(|key| !KEYS.contains(&key.as_str())) {
        return Err(Refused::new("unknown_key", format!("`{}` is not a key of boundary v1", shown(unknown))));
    }
    match map.get("v").and_then(Value::as_u64) {
        Some(VERSION) => {}
        _ => return Err(Refused::new("version", format!("v is {VERSION}: it is the one version there is"))),
    }
    let op_word = match map.get("op") {
        Some(Value::String(word)) => word,
        _ => return Err(Refused::new("malformed", "op is one of preview, show, act, pause, stop, resume, replay")),
    };
    let Some(op) = Op::from_word(op_word) else {
        return Err(Refused::new("malformed", "op is one of preview, show, act, pause, stop, resume, replay"));
    };
    let id = |key: &str| -> Result<Option<String>, Refused> { map.get(key).map(|value| opaque(key, value)).transpose() };
    let thread = id("thread")?.ok_or_else(|| Refused::new("malformed", "a request names its thread"))?;
    let (lease, window, generation, frame) = (id("lease")?, id("window")?, id("generation")?, id("frame")?);
    let selector = map.get("selector").map(selector).transpose()?;
    let action = map.get("action").map(action).transpose()?;
    let image = map.get("image").map(image).transpose()?;
    let scope = map.get("scope").map(scope).transpose()?.unwrap_or(Scope::Window);
    let return_observation = match map.get("return_observation") {
        None => false,
        Some(Value::Bool(want)) if op == Op::Act && scope == Scope::Window => *want,
        _ => return Err(Refused::new("malformed", "return_observation is a boolean for one window action")),
    };
    let request = Request { op, thread, lease, window, generation, frame, selector, action, scope, image, return_observation };
    needs(&request)?;
    Ok(request)
}

/// What each op has to have been given, and what it may not be given with.
fn needs(request: &Request) -> Result<(), Refused> {
    let missing = |what: &str| Err(Refused::new("malformed", format!("{} needs {what}", request.op.word())));
    if !request.op.takes_power_away() {
        if request.lease.is_none() {
            return missing("a lease");
        }
        if request.generation.is_none() {
            return missing("a generation");
        }
        if request.scope == Scope::Window && request.window.is_none() {
            return missing("a window");
        }
    }
    match request.op {
        Op::Show | Op::Act => {
            if request.frame.is_none() {
                return missing("the frame that was looked at");
            }
            if request.selector.is_none() {
                return missing("a selector");
            }
            if request.op == Op::Act && request.action.is_none() {
                return missing("an action");
            }
        }
        Op::Preview => {
            if request.image.is_some() && request.frame.is_none() {
                return Err(Refused::new("look_first", "a picture is of a frame whose tree you have: give the frame"));
            }
            if request.frame.is_some() && request.image.is_none() {
                return Err(Refused::new("malformed", "preview takes a frame only to picture it: give image too"));
            }
        }
        Op::Pause | Op::Stop | Op::Resume | Op::Replay => {}
    }
    Ok(())
}
