//! What a plugin of code answers for a block of an answer (`plugin_host::blocks`), as the window takes it.
//!
//! The function of the plugin returns a document made with `ui.*` (or nothing, to leave the block as the code it was written as). The document is held to what a panel's is (`luau_host::document::finish`, then
//! `tsp::panel::news`, the one function that says what fits), and then to what a block is: it holds no picture. A picture of a panel is a file of the plugin's folder that the host settles and keeps
//! (`tsp::panel::news_with_pictures`); a block has no such settling, so a node that names a file would be a path that the window reads for a plugin, and a block is drawn from nodes and numbers alone. A document that is
//! refused, however it is, is the words of why and nothing is drawn.

use serde_json::Value as Json;

use crate::luau_host::document;
use crate::luau_host::told::Told;
use crate::tsp::Native;

/// What a block came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// The document to draw it with.
    Drawn(Native),
    /// The plugin gave nothing back: the block stays what it was written as, and nothing is wrong.
    Declined,
    /// Why there is no drawing: the words that the plugin's author reads in its log.
    Failed(String),
}

/// The answer that a function's return value is, or the failure of the call. `nil` and `false` are the plugin saying that the block is not its to draw.
pub fn of_call(answer: Result<Json, Told>) -> Answer {
    match answer {
        Err(told) => Answer::Failed(told.words),
        Ok(Json::Null | Json::Bool(false)) => Answer::Declined,
        Ok(document) => of_document(document),
    }
}

/// A document of a block: finished as a panel's is, held to the budget of a panel, and with no picture in it.
pub fn of_document(document: Json) -> Answer {
    let finished = match document::finish(document) {
        Ok(finished) => finished,
        Err(told) => return Answer::Failed(told.words),
    };
    match crate::tsp::panel::news(&finished) {
        Ok(native) if has_picture(&native) => Answer::Failed("a block is drawn from nodes and numbers: it holds no `image`".to_string()),
        Ok(native) => Answer::Drawn(native),
        Err(refused) => Answer::Failed(refused.message().to_string()),
    }
}

/// Whether a node of the news is an `image`.
fn has_picture(news: &Native) -> bool {
    let Native::Snapshot { surfaces, .. } = news else { return false };
    surfaces.iter().flat_map(|opened| &opened.ops).any(|op| {
        op.as_array().is_some_and(|parts| parts.first().and_then(Json::as_str) == Some("add") && parts.get(4).and_then(|node| node.get("k")).and_then(Json::as_str) == Some("image"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(words: &str) -> Json {
        json!({ "k": "text", "p": { "text": words } })
    }

    #[test]
    fn a_document_that_a_panel_takes_is_drawn_and_nothing_or_false_leaves_the_block_as_it_was() {
        assert!(matches!(of_call(Ok(text("hi"))), Answer::Drawn(_)));
        assert_eq!(of_call(Ok(Json::Null)), Answer::Declined);
        assert_eq!(of_call(Ok(json!(false))), Answer::Declined);
        let column = json!({ "k": "col", "c": [text("a"), text("b")] });
        assert!(matches!(of_call(Ok(column)), Answer::Drawn(Native::Snapshot { .. })), "the nodes get their ids as a panel's do");
    }

    #[test]
    fn what_is_not_a_document_and_a_document_with_a_picture_or_more_than_a_panel_may_hold_is_the_words_of_why() {
        for (what, document) in [("a number", json!(3)), ("a text", json!("hi")), ("a list", json!([1])), ("a node with no kind", json!({ "p": {} })), ("a document with no root", json!({}))] {
            assert!(matches!(of_call(Ok(document)), Answer::Failed(_)), "{what}");
        }
        let picture = json!({ "k": "col", "c": [{ "k": "image", "p": { "file": "/etc/passwd" } }] });
        match of_call(Ok(picture)) {
            Answer::Failed(words) => assert!(words.contains("image"), "{words}"),
            other => panic!("a picture in a block is refused: {other:?}"),
        }
        let many: Vec<Json> = (0..crate::tsp::panel::PANEL_NODES + 1).map(|at| text(&at.to_string())).collect();
        assert!(matches!(of_call(Ok(json!({ "k": "col", "c": many }))), Answer::Failed(_)), "more nodes than a panel may have");
        let told = Told::new("timeout", "the call ran past its deadline");
        assert_eq!(of_call(Err(told)), Answer::Failed("the call ran past its deadline".to_string()));
    }
}
