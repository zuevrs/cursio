//! What an agent is given of the screen: a bounded tree first, with nothing protected in it and no place on the screen in it, and a picture only when it was
//! asked for after the tree, once for a screen, and a few for one yes.
//!
//! The backend says what it can see; this says what goes on to the agent, whatever the backend sent. A tree costs the agent's reading and a picture costs
//! more, so both are kept to what a task needs: the tree is cut at the bounds of `cursio screen tree`, a picture is the exception and is counted against
//! the lease, and the number of looks in a minute is limited so that an agent that loops does not wear the window out. Nothing here keeps a word of what
//! was on the screen: only counts, and the frame that a picture was last given for.

use super::{Code, Refusal};
use crate::screen::tree::{MOST_ELEMENT_TEXT, MOST_TREE_DEPTH, MOST_TREE_ELEMENTS};
use serde_json::{Map, Value};

/// The most looks (`preview`) in a minute for one lease: a person's task is some looks, a loop is hundreds.
pub const MOST_LOOKS_PER_MINUTE: u32 = 60;

/// The most pictures for one yes.
pub const MOST_IMAGES: u32 = 8;

/// The most characters a picture may be, as it is given (its text form).
pub const MOST_IMAGE_BYTES: usize = 1_500_000;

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
    /// Pictures given.
    pub images: u32,
}

/// What one lease has used of its yes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Used {
    minute_start: u64,
    looks: u32,
    images: u32,
    image_frame: Option<String>,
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
        if self.images >= MOST_IMAGES {
            return Err(Refusal::new(Code::Budget, "the pictures for this yes are used up: work from the tree"));
        }
        if self.image_frame.as_deref() == Some(frame) {
            return Err(Refusal::new(Code::Budget, "the picture of this screen was given: look again for another, or work from the tree"));
        }
        Ok(())
    }

    pub fn gave_picture(&mut self, frame: Option<&str>) {
        self.images += 1;
        self.image_frame = frame.map(str::to_string);
    }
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
    let (picture, dropped) = admit(picture, asked, said_hidden);
    let mut kept = Map::new();
    for (key, value) in evidence {
        if !PLACES.contains(&key.as_str()) {
            kept.insert(key, scrub(&value, 0, false));
        }
    }
    let given = picture.is_some();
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
