//! The read that a Droid session which is loaded again tells. Droid puts the path of the file that a read opens in the first frame of the call as its only words, a block of text with nothing but the
//! path (SEEN on 1.25.0, `droid-2026-12-10-history`: the live frame is still `pending`, and the update that ends the call has the lines that were read). A session that is told again says the whole call in ONE frame
//! that has ended already (`droid-2026-12-10-history-reopen`: `completed`, with the path as the only words), and the lines in the update right after it. The row then ended at that frame with the path as what it
//! printed, and the lines that came after the end were not shown, so a person who opened the session again read `/path/to/file` where the live row had the lines. The path is the name of the file and no output
//! of the read, so a frame that ENDS the call does not keep it: the end has nothing under it, stays open to the words that follow (`Transcript`, `ended_with`) and is told again with the lines when they come. A read
//! that never says its lines shows none, as it would live.

use serde_json::Value;

/// `update` without the block that is only the path of the file that its call reads, where the frame is the first telling of a read that has ended already. `None` for every other frame, and for a read whose
/// words are anything but its path: a frame that is still `pending` is the live call, which the update that ends it replaces; a block with the lines in it is what the call printed.
pub(super) fn without_its_path(update: &Value) -> Option<Value> {
    if update.get("sessionUpdate").and_then(Value::as_str) != Some("tool_call")
        || update.get("kind").and_then(Value::as_str) != Some("read")
        || !matches!(update.get("status").and_then(Value::as_str), Some("completed" | "failed"))
    {
        return None;
    }
    let blocks = update.get("content")?.as_array()?;
    let paths = paths_of(update);
    if paths.is_empty() {
        return None;
    }
    let kept: Vec<Value> = blocks.iter().filter(|block| !is_only_a_path(block, &paths)).cloned().collect();
    if kept.len() == blocks.len() {
        return None;
    }
    let mut said = update.clone();
    said["content"] = Value::Array(kept);
    Some(said)
}

/// The paths that the call names: its places, and the file that its input says.
fn paths_of(update: &Value) -> Vec<&str> {
    let places = update.get("locations").and_then(Value::as_array).into_iter().flatten().filter_map(|place| place.get("path").and_then(Value::as_str));
    let input = update.get("rawInput");
    let named = ["file_path", "path"].into_iter().filter_map(|key| input.and_then(|input| input.get(key)).and_then(Value::as_str));
    places.chain(named).filter(|path| !path.trim().is_empty()).collect()
}

/// Whether `block` is a block of text whose words are one of `paths` and nothing else.
fn is_only_a_path(block: &Value, paths: &[&str]) -> bool {
    block.get("type").and_then(Value::as_str) == Some("content")
        && block.pointer("/content/type").and_then(Value::as_str) == Some("text")
        && block.pointer("/content/text").and_then(Value::as_str).is_some_and(|words| paths.contains(&words.trim()))
}

#[cfg(test)]
#[path = "droid_reads_tests.rs"]
mod tests;
