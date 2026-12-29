//! The picture that an answer of the tool handed to the agent, read back from the answer itself once it was written, for the screen of the Thread.
//!
//! The answer that was written is the only thing read: nothing is asked of the window or the controller for it, and nothing is read from an answer that was never written (`Relay::undelivered`), so
//! what the person is shown is what the agent was given, with what is protected already left out of it, and never a newer picture. The picture is the image part of the result, and the word that it
//! is of is the frame of the tree that the answer carries beside it.

use crate::screen::attended_ui::Frame;
use serde_json::Value;
use std::sync::Arc;

/// The most that is kept of a picture: the adapter hands over none heavier than a megabyte, and a result that says more than four is not taken.
const MOST_BYTES: usize = 4 << 20;

/// The picture that the result `envelope` of a call carries, with the frame it is of: none for an answer that was not `ok`, that has no picture or no frame, and whose picture is not a PNG that has
/// the size that its own header says. Where the window was when it was handed over is not in the answer, and is not said here (`Frame::at`).
pub(super) fn frame_of(envelope: &Value) -> Option<Frame> {
    let parts = envelope.get("content")?.as_array()?;
    let kind = |part: &Value| part.get("type").and_then(Value::as_str).map(str::to_string);
    let said = parts.iter().find(|part| kind(part).as_deref() == Some("text"))?.get("text")?.as_str()?;
    let answer: Value = serde_json::from_str(said).ok()?;
    if answer.get("ok").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let id = answer.pointer("/tree/frame")?.as_str().filter(|id| !id.is_empty())?;
    let picture = parts.iter().find(|part| kind(part).as_deref() == Some("image"))?;
    if picture.get("mimeType").and_then(Value::as_str) != Some("image/png") {
        return None;
    }
    let data = picture.get("data")?.as_str()?;
    if data.len() > MOST_BYTES.div_ceil(3) * 4 {
        return None;
    }
    let png = crate::term_images::decode_base64(data.as_bytes()).filter(|png| !png.is_empty() && png.len() <= MOST_BYTES)?;
    let (width, height) = crate::term_images::image_dimensions(&png)?;
    Some(Frame { id: id.to_string(), width, height, png: Arc::new(png), at: None })
}
