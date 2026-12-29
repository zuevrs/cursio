//! Pictures of a window: the least that an agent needs, and no more than its Thread can carry.
//!
//! The tree is looked at first, and a picture is for what a tree does not say (a drawing, a chart, a canvas). So a picture is asked for with the frame of a tree that
//! was handed over, whatever the agent asked for is cut to a side and a size here, a frame is pictured only a few times, and an agent that takes no pictures is told
//! so with the word for what it lacks. What the core hands back is held to the same bounds as what the agent asks for, and a picture of a frame that has a protected
//! element goes on only when the core says that it hid it. What goes on reaches the agent as a picture and as nothing else (`parted`): one image part of the tool's
//! result, never the text of its pixels and never the path of a file.

use super::request::{ImageAsk, Refused};
use crate::screen::attended::Cause;
use serde_json::{Map, Value, json};

/// The side of a picture, in pixels, when the agent says none.
pub(super) const DEFAULT_SIDE: u32 = 768;

/// The longest side there is. The services behind the agents shrink what is larger than this, so more would only be carried and not seen.
pub(super) const MOST_SIDE: u32 = 1_568;

/// The weight of a picture as a file, when the agent says none.
pub(super) const DEFAULT_BYTES: u64 = 256 << 10;

/// The most that a picture weighs as a file: a third of what goes inside a message as it is (`acp::dialect::MOST_PICTURE_SENT`).
pub(super) const MOST_BYTES: u64 = 1 << 20;

/// How many times one frame is pictured.
pub(super) const MOST_PER_FRAME: u32 = 2;

/// The kinds of picture that go on.
const KINDS: [&str; 3] = ["image/png", "image/jpeg", "image/webp"];

/// A side and a weight that a picture keeps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Bound {
    pub side: u32,
    pub bytes: u64,
}

impl Bound {
    /// What the agent asked for, cut to what is allowed.
    pub(super) fn of(ask: &ImageAsk) -> Bound {
        Bound {
            side: ask.max_side.unwrap_or(DEFAULT_SIDE).clamp(1, MOST_SIDE),
            bytes: ask.max_bytes.unwrap_or(DEFAULT_BYTES).clamp(1, MOST_BYTES),
        }
    }

    /// Whether the agent asked for more than it is given.
    pub(super) fn cuts(ask: &ImageAsk) -> bool {
        ask.max_side.is_some_and(|side| side > MOST_SIDE) || ask.max_bytes.is_some_and(|bytes| bytes > MOST_BYTES)
    }
}

/// The weight in bytes of what a text of base64 says, or none where it is no base64: the letters and the digits, `+` and `/`, and up to two `=` at the end,
/// in a whole number of groups of four.
fn weight_of(data: &str) -> Option<u64> {
    let body = data.trim_end_matches('=');
    let padding = data.len() - body.len();
    let sound = padding <= 2 && data.len().is_multiple_of(4) && body.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/'));
    sound.then(|| (data.len() / 4 * 3 - padding) as u64)
}

/// `check` without the reason that the core is told of a picture that was refused: the refusal that the agent is told.
#[cfg(any(test, test_support))]
pub(super) fn vet(said: &Value, bound: Bound, hides: bool) -> Result<Value, Refused> {
    check(said, bound, hides).map_err(|(refused, _)| refused)
}

/// The picture that the core handed back, when it is one that may go on: a kind of picture, a width and a height within the side that was allowed, data that
/// is base64 and no heavier than was allowed, and, where the frame has an element that is protected or is of the whole display (`hides`), the core's own word that it
/// hid what is protected (`evidence.masked`). Only the keys of a picture go on. Where the core held a picture back, what it said of why (`evidence.image_dropped`)
/// goes on with the refusal, so that an agent is told what was wrong with the one that it asked for. A refusal comes with the reason that the core is told when it counted the picture as offered
/// (`attended::Receipt`): what was wrong with it, in the few words that the core has for that.
pub(super) fn check(said: &Value, bound: Bound, hides: bool) -> Result<Value, (Refused, Cause)> {
    let bad = |what: &str, cause: Cause| (Refused::new("bad_image", format!("the window gave a picture that {what}")), cause);
    if said.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(bad("was not approved for delivery", Cause::Other));
    }
    let evidence = said.get("evidence").and_then(Value::as_object).ok_or_else(|| bad("is not in the evidence", Cause::Other))?;
    let image = evidence.get("image").and_then(Value::as_object).ok_or_else(|| match evidence.get("image_dropped").and_then(Value::as_str) {
        Some(why) => bad(&format!("is not there ({})", crate::graphemes::head(why, 120)), Cause::Other),
        None => bad("is not there", Cause::Other),
    })?;
    let kind = image.get("mime").and_then(Value::as_str).filter(|kind| KINDS.contains(kind)).ok_or_else(|| bad("is not a png, a jpeg or a webp", Cause::Unsupported))?;
    let side = |key: &str| image.get(key).and_then(Value::as_u64).filter(|side| (1..=u64::from(bound.side)).contains(side));
    let (Some(width), Some(height)) = (side("width"), side("height")) else {
        // A side that is more than was allowed is a picture that is too large; no size at all, or a size of nothing, is no picture that goes on.
        let too_large = ["width", "height"].iter().any(|key| image.get(*key).and_then(Value::as_u64).is_some_and(|side| side > u64::from(bound.side)));
        return Err(bad("has no size, or one larger than the side that was allowed", if too_large { Cause::Oversized } else { Cause::Other }));
    };
    let data = image.get("data").and_then(Value::as_str).filter(|data| !data.is_empty()).ok_or_else(|| bad("has no data", Cause::Other))?;
    // What is too heavy is refused with the way to go on: the agent asks again for a smaller one. A refused ask is not counted for the frame, so the retry is allowed.
    let heavy = || bad("is heavier than was allowed: ask again for a smaller one, with a lower `max_side` or `max_bytes`", Cause::Oversized);
    // A text that is longer than the weight allowed can be in base64 is refused as it stands, before a character of it is read: the core's own bound is not trusted to hold.
    if data.len() as u64 > bound.bytes.div_ceil(3) * 4 {
        return Err(heavy());
    }
    let bytes = weight_of(data).ok_or_else(|| bad("is not base64", Cause::Other))?;
    if bytes > bound.bytes {
        return Err(heavy());
    }
    if hides && evidence.get("masked").and_then(Value::as_bool) != Some(true) {
        let refused = Refused::new("protected_in_view", "the window did not say that it hid what is protected in the picture: no picture is given");
        return Err((refused, Cause::Unmasked));
    }
    let mut out = Map::new();
    out.insert("mime".into(), kind.into());
    out.insert("width".into(), width.into());
    out.insert("height".into(), height.into());
    out.insert("bytes".into(), bytes.into());
    out.insert("data".into(), data.into());
    Ok(Value::Object(out))
}

/// An answer as it is told, and the picture that it holds as the image part of the result that goes with it, in the form of an MCP `image` content block: the data of the
/// picture and its kind. The picture is taken out of what is told, so that it is in the result once: what stays in `evidence.image` is what it is (its kind, its size and
/// its weight), with none of its pixels. A client takes an image part as a picture (Codex makes an `input_image` of it, an agent of Claude Code gives it to the model as an
/// image, omp keeps it inline), and the same pixels as the text of an answer are only a long text that a client cuts or reads as words. A picture goes only with an answer
/// that was `ok` and only when it is of a kind that goes on and has data; otherwise nothing of it is left in the answer.
pub(super) fn parted(mut answer: Value) -> (Value, Option<Value>) {
    let ok = answer.get("ok").and_then(Value::as_bool) == Some(true);
    let Some(evidence) = answer.get_mut("evidence").and_then(Value::as_object_mut) else {
        return (answer, None);
    };
    let Some(Value::Object(mut image)) = evidence.remove("image") else {
        return (answer, None);
    };
    let data = image.remove("data");
    let kind = image.get("mime").and_then(Value::as_str).filter(|kind| KINDS.contains(kind)).map(str::to_string);
    match (ok, kind, data) {
        (true, Some(kind), Some(Value::String(data))) if !data.is_empty() => {
            evidence.insert("image".into(), Value::Object(image));
            (answer, Some(json!({ "type": "image", "data": data, "mimeType": kind })))
        }
        _ => (answer, None),
    }
}
