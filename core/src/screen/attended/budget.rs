//! What an agent is given of the screen: a bounded tree first, with nothing protected in it and no place on the screen in it, and a picture only when it was
//! asked for after the tree, once for a screen, and a few for one yes.
//!
//! The backend says what it can see; this says what goes on to the agent, whatever the backend sent. A tree costs the agent's reading and a picture costs
//! more, so both are kept to what a task needs: the tree is cut at the bounds of `cursio screen tree`, a picture is the exception and is counted against
//! the lease, and the number of looks in a minute is limited so that an agent that loops does not wear the window out. Nothing here keeps a word of what
//! was on the screen: only counts, and the frame that a picture was last given for.
//!
//! A picture is counted as soon as it is offered, with an id that its receiver answers with, so that a receiver that says nothing never gets more than the yes
//! allows. One that the receiver says it did not take (it was stale, of a kind it cannot take, too large, unmasked, or for another recipient) was never given: it is
//! given back to the yes, and its screen may be pictured again, up to `MOST_IMAGE_RETRIES` times for a yes. The first word on a picture is the only one.

use super::{Code, Refusal};
use crate::screen::tree::{MOST_ELEMENT_TEXT, MOST_TREE_DEPTH, MOST_TREE_ELEMENTS};
use serde_json::{Map, Value};

/// The most looks (`preview`) in a minute for one lease: a person's task is some looks, a loop is hundreds.
pub const MOST_LOOKS_PER_MINUTE: u32 = 60;

/// The most pictures for one yes.
pub const MOST_IMAGES: u32 = 8;

/// The most characters a picture may be, as it is given (its text form).
pub const MOST_IMAGE_BYTES: usize = 1_500_000;

/// The most pictures for one yes that are given back because the one they were for did not take them: a second try is for a mistake and not for a loop, so past
/// this a refused picture stays counted, and a yes never takes more than `MOST_IMAGES` and this many more offers.
pub const MOST_IMAGE_RETRIES: u32 = 4;

const MINUTE_MS: u64 = 60_000;

/// Keys that say where on the screen, and so are not given to an agent that is to name an element by what it is.
const PLACES: [&str; 11] = ["x", "y", "at", "point", "rect", "bounds", "frame", "position", "coords", "coordinates", "origin"];

/// What a protected field holds, which is never given to anybody.
const SECRETS: [&str; 5] = ["value", "text", "selection", "selected_text", "contents"];

/// What has been counted for one Thread since it opened: numbers only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Looks, shows and acts asked of the window, whatever came of them.
    pub requests: u32,
    /// Of those, the ones that were not done.
    pub refused: u32,
    /// Trees given.
    pub trees: u32,
    /// Different observations of the screen given out (the frames).
    pub frames: u32,
    /// Pictures given: counted when offered, and not counted again if the one they were for said it did not take them.
    pub images: u32,
    /// Pictures that were given back because the one they were for did not take them: they are not in `images`.
    pub images_given_back: u32,
}

/// What one lease has used of its yes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Used {
    minute_start: u64,
    looks: u32,
    images: u32,
    image_frame: Option<String>,
    /// The pictures that were offered and have no receipt yet: the id of the offer and the screen it was of. They are in `images`, and never more than it.
    open: Vec<(String, Option<String>)>,
    /// How many pictures of this yes were given back.
    retried: u32,
}

impl Used {
    /// A look is let in, or refused for the minute it falls in.
    pub fn look(&mut self, now_ms: u64) -> Result<(), Refusal> {
        if now_ms < self.minute_start || now_ms - self.minute_start >= MINUTE_MS {
            self.minute_start = now_ms;
            self.looks = 0;
        }
        if self.looks >= MOST_LOOKS_PER_MINUTE {
            return Err(Refusal::new(Code::Budget, "too many looks in a minute: work from the tree you have"));
        }
        self.looks += 1;
        Ok(())
    }

    /// A picture of the screen the agent holds (`frame`, the one whose tree it has been given) may be asked for, if this lease has pictures left and none was
    /// given for that screen already.
    pub fn may_picture(&self, frame: &str) -> Result<(), Refusal> {
        if crate::screen::attended_agent::mcp::is_local() { return Ok(()) }
        if self.images >= MOST_IMAGES {
            return Err(Refusal::new(Code::Budget, "Image limit reached (8). Use the current tree or ask the person to share the window again."));
        }
        if self.image_frame.as_deref() == Some(frame) {
            return Err(Refusal::new(Code::Budget, "the picture of this screen was given: look again for another, or work from the tree"));
        }
        Ok(())
    }

    /// A picture of `frame` is offered, under the id `receipt` that its receiver answers with, and is counted until it is said that it was not taken.
    pub fn gave_picture(&mut self, frame: Option<&str>, receipt: &str) {
        self.images += 1;
        self.image_frame = frame.map(str::to_string);
        self.open.push((receipt.to_string(), self.image_frame.clone()));
    }

    /// The word of the receiver on the picture offered under `receipt`; none when that is not an open offer of this lease (one that never was, or that has a word
    /// already, so the first word is the only one). A picture that was refused is given back, unless this yes has given back `MOST_IMAGE_RETRIES` already.
    pub fn settle(&mut self, receipt: &str, said: Receipt) -> Option<Settled> {
        let at = self.open.iter().position(|(id, _)| id == receipt)?;
        let (_, frame) = self.open.remove(at);
        if said == Receipt::Taken {
            return Some(Settled::Taken);
        }
        if self.retried >= MOST_IMAGE_RETRIES {
            return Some(Settled::Kept);
        }
        self.retried += 1;
        self.images = self.images.saturating_sub(1);
        // The screen may be pictured again, unless a picture of another one was offered since: that one is the last, and is what the once-for-a-screen rule holds.
        if self.image_frame == frame {
            self.image_frame = None;
        }
        Some(Settled::GivenBack)
    }
}

/// What the one a picture was offered to (the agent's adapter, or the client behind it) says became of it. It is the host's word and an agent's never: it is no op
/// of the boundary, so nothing an agent sends can give a picture back (`Controller::receipt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receipt {
    /// It was handed over. It stays counted, and no word after this one changes that.
    Taken,
    /// It was not handed over, for `Cause`: it is not a picture that was given.
    Refused(Cause),
}

/// Why a picture was not taken. A fixed set, so that what a receiver says carries no text of its own into the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// It was of a screen that is not the one seen last, or its ticket was for another screen.
    Stale,
    /// It is of a kind that the receiver does not take.
    Unsupported,
    /// What is protected on the screen was not said to be hidden in it.
    Unmasked,
    /// It was for a recipient other than the one that asked.
    Recipient,
    /// It is larger or heavier than the receiver takes.
    Oversized,
    /// Anything else that kept it from being handed over.
    Other,
}

impl Cause {
    pub(super) fn word(self) -> &'static str {
        match self {
            Cause::Stale => "stale",
            Cause::Unsupported => "unsupported",
            Cause::Unmasked => "unmasked",
            Cause::Recipient => "wrong recipient",
            Cause::Oversized => "oversized",
            Cause::Other => "other",
        }
    }
}

/// What a word on an offered picture came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Settled {
    /// The picture was taken, and stays counted.
    Taken,
    /// The picture was refused, and is not counted any more.
    GivenBack,
    /// The picture was refused, but this yes has given back as many as it may: it stays counted.
    Kept,
}

/// The side, in pixels, and the weight, in bytes, that a picture is kept to: what the agent that asked for it said it can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageBound {
    pub side: u32,
    pub bytes: u64,
}

/// What was asked of the picture of a look: the bound the agent named (none when it named none), and whether the screen has to say that it hid what is protected before
/// a picture of it goes on, as a whole display has to (no list of its elements tells all that it can show).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Asked {
    pub bound: Option<ImageBound>,
    pub hidden: bool,
}

/// What goes on to the agent of one reply.
#[derive(Debug, Default)]
pub(super) struct Shaped {
    pub tree: Option<Value>,
    pub evidence: Option<Value>,
    pub picture: bool,
}

/// The tree and the evidence of a reply, as an agent may have them. A picture stays only when it was `asked` for and it is one that may go on: a picture, no larger than the
/// bound that was asked, and, where the screen has to say it hid what is protected, with that word. One that does not stay is not counted.
pub(super) fn shape(tree: Option<Value>, evidence: Option<Value>, asked: Option<Asked>) -> Shaped {
    let tree = tree.and_then(|tree| tidy_tree(&tree));
    let Some(Value::Object(mut evidence)) = evidence else {
        return Shaped { tree, evidence: None, picture: false };
    };
    let said_hidden = evidence.get("masked").and_then(Value::as_bool) == Some(true);
    let picture = evidence.remove("image");
    // The id that a picture's receiver answers with is the controller's to give: one that a backend sent is not passed on.
    evidence.remove("receipt");
    let (picture, dropped) = admit(picture, asked, said_hidden);
    let mut kept = Map::new();
    for (key, value) in evidence {
        if !PLACES.contains(&key.as_str()) {
            kept.insert(key, scrub(&value, 0, false));
        }
    }
    // A masked local OCR read has no external recipient or refund.
    let given = picture.is_some() && !crate::screen::attended_agent::mcp::is_local();
    if let Some(picture) = picture {
        kept.insert("image".to_string(), picture);
    }
    if let Some(why) = dropped {
        kept.insert("image_dropped".to_string(), Value::String(why.to_string()));
    }
    Shaped { tree, evidence: Some(Value::Object(kept)), picture: given }
}

/// The picture that may go on, and why one that was sent does not. A picture that was asked for and never came is said too: what an agent asks for is given
/// or told as not given, and a look is never a yes that is silent about it.
fn admit(picture: Option<Value>, asked: Option<Asked>, said_hidden: bool) -> (Option<Value>, Option<&'static str>) {
    let Some(picture) = picture.filter(|picture| !picture.is_null()) else { return (None, asked.map(|_| "no picture came")) };
    let Some(asked) = asked else { return (None, Some("no picture was asked for")) };
    let data = picture.get("data").and_then(Value::as_str);
    let mime = picture.get("mime").and_then(Value::as_str);
    match (mime, data) {
        (Some(mime), Some(data)) if mime.starts_with("image/") => {
            if data.len() > MOST_IMAGE_BYTES {
                return (None, Some("the picture is too large"));
            }
            // What the agent can take is what it asked for, and a picture of more is not one that was given: it is not counted, so that the screen can be pictured again.
            if let Some(bound) = asked.bound {
                let within = |key: &str| picture.get(key).and_then(Value::as_u64).is_some_and(|side| (1..=u64::from(bound.side)).contains(&side));
                if !(within("width") && within("height")) {
                    return (None, Some("the picture has no size, or one larger than was asked"));
                }
                if weight_of(data) > bound.bytes {
                    return (None, Some("the picture is heavier than was asked"));
                }
            }
            if asked.hidden && !said_hidden {
                return (None, Some("the screen was not said to be hidden of what is protected"));
            }
            // Only what a picture is: nothing else rides along with it.
            let mut clean = Map::new();
            clean.insert("mime".to_string(), Value::String(mime.to_string()));
            clean.insert("data".to_string(), Value::String(data.to_string()));
            for key in ["width", "height"] {
                if let Some(size) = picture.get(key).filter(|size| size.is_u64()) {
                    clean.insert(key.to_string(), size.clone());
                }
            }
            (Some(Value::Object(clean)), None)
        }
        _ => (None, Some("that is not a picture")),
    }
}

/// What a text of base64 weighs as a file, by its length and its padding. A text that is not base64 is for the agent's adapter to refuse; here it only has to weigh what it says.
pub(super) fn weight_of(data: &str) -> u64 {
    let padding = data.bytes().rev().take_while(|byte| *byte == b'=').count().min(2);
    (data.len() / 4 * 3).saturating_sub(padding) as u64
}

/// Whether an element is a field that holds what a person keeps secret.
fn is_secret(node: &Map<String, Value>) -> bool {
    if node.get("secure").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    ["role", "subrole"].iter().filter_map(|key| node.get(*key).and_then(Value::as_str)).any(|role| {
        matches!(role.trim().to_ascii_lowercase().as_str(), "axsecuretextfield" | "securetextfield" | "password" | "passwordbox" | "passwordedit")
    })
}

/// A value as it may go on: no place on the screen, no secret of a protected element, no line longer than a line of the tree.
fn scrub(value: &Value, depth: usize, secret: bool) -> Value {
    match value {
        Value::String(text) => Value::String(crate::graphemes::head(text, MOST_ELEMENT_TEXT).to_string()),
        Value::Array(list) if depth < MOST_TREE_DEPTH => Value::Array(list.iter().map(|item| scrub(item, depth + 1, secret)).collect()),
        Value::Object(map) if depth < MOST_TREE_DEPTH => {
            let secret = secret || is_secret(map);
            let kept = map
                .iter()
                .filter(|(key, _)| !PLACES.contains(&key.as_str()) && !(secret && SECRETS.contains(&key.as_str())))
                .map(|(key, value)| (key.clone(), scrub(value, depth + 1, secret)))
                .collect();
            Value::Object(kept)
        }
        Value::Array(_) | Value::Object(_) => Value::Null,
        other => other.clone(),
    }
}

/// The tree, cut at the bounds of `cursio screen tree` (depth and number of elements), with what was left out counted where it was left out.
fn tidy_tree(tree: &Value) -> Option<Value> {
    let mut seen = 0;
    match tree {
        Value::Object(_) => tidy_node(tree, 0, &mut seen),
        Value::Array(list) => {
            let (kept, omitted) = tidy_list(list, 0, &mut seen);
            let mut root = Map::new();
            root.insert("children".to_string(), Value::Array(kept));
            if omitted > 0 {
                root.insert("omitted".to_string(), Value::from(omitted));
            }
            Some(Value::Object(root))
        }
        _ => None,
    }
}

fn tidy_list(list: &[Value], depth: usize, seen: &mut usize) -> (Vec<Value>, usize) {
    let mut kept = Vec::new();
    for (at, child) in list.iter().enumerate() {
        match tidy_node(child, depth, seen) {
            Some(node) => kept.push(node),
            None => return (kept, list.len() - at),
        }
    }
    (kept, 0)
}

fn tidy_node(node: &Value, depth: usize, seen: &mut usize) -> Option<Value> {
    let Value::Object(map) = node else { return None };
    if *seen >= MOST_TREE_ELEMENTS {
        return None;
    }
    *seen += 1;
    let secret = is_secret(map);
    let mut kept = Map::new();
    for (key, value) in map {
        if key == "children" || PLACES.contains(&key.as_str()) || (secret && SECRETS.contains(&key.as_str())) {
            continue;
        }
        kept.insert(key.clone(), scrub(value, 0, secret));
    }
    if let Some(Value::Array(children)) = map.get("children") {
        let (below, omitted) = if depth + 1 >= MOST_TREE_DEPTH { (Vec::new(), children.len()) } else { tidy_list(children, depth + 1, seen) };
        if !below.is_empty() {
            kept.insert("children".to_string(), Value::Array(below));
        }
        if omitted > 0 {
            kept.insert("omitted".to_string(), Value::from(omitted));
        }
    }
    Some(Value::Object(kept))
}
