//! What a file viewer's function answered with, as the news that a window folds into the document of the peek (`[[file_viewers]]`).
//!
//! The function's answer is a tree of the nodes that a panel may hold (`ui.col{ ... }`), and it is taken as a panel's document is (`luau_host::document::finish`: every node has an id, no two have one,
//! and the budget of a panel is kept). A viewer draws no picture: a picture node would be a file that the window shows from the plugin's folder, and a viewer is given no folder. The words that a document
//! that is not taken is refused with are the host's own (`code: words`), which the window says in the peek's quiet line.

use serde_json::Value as Json;

use crate::luau_host::document;
use crate::luau_host::told;
use crate::tsp::Native;
use crate::tsp::panel;

/// The news for the answer of a viewer's function, or why it is not a document that the peek takes (`code: words`).
pub fn drawn(answer: Json) -> Result<Native, String> {
    let doc = document::finish(answer).map_err(|why| why.to_string())?;
    let news = panel::news(&doc).map_err(|refused| told::of_refused(&refused).to_string())?;
    if holds_a_picture(&news) {
        return Err("bad_params: a file viewer's document holds no picture (ui.image)".to_string());
    }
    Ok(news)
}

/// Whether the news adds an `image` node. The operations of a snapshot are flat (`["add", id, parent, before, node]`, whatever shape the plugin wrote), so this is the one place that finds one.
fn holds_a_picture(news: &Native) -> bool {
    let Native::Snapshot { surfaces, .. } = news else { return false };
    surfaces.iter().flat_map(|opened| opened.ops.iter()).any(|op| {
        op.get(0).and_then(Json::as_str) == Some("add") && op.get(4).and_then(|node| node.get("k")).and_then(Json::as_str) == Some("image")
    })
}
