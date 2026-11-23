//! The picture that the agent took of a page, at the end of the turn that took it.
//!
//! A call of a browser tool that takes a screenshot keeps the picture in its own row, where it is a thumbnail in the card that is open at rest. Once a turn is over and the agent
//! has said what it has to say, the work of the turn is one shut line and the picture in it is out of sight, so the last one of the turn is shown again under the answer: the same
//! thumbnail, and a press on it opens the picture as the row's does. It is shown only where the row that took it is behind a shut line (a call that is a row of its own shows its
//! picture itself, and two thumbnails of one picture a few lines apart would be one too many), and only for a page: a picture of the screen, a picture that was read from a file
//! and the words of a page stay in their rows.

use super::*;

/// Whether the name of a call says that it took a picture of a page in a browser, as each agent words a call of a server's tool (`mcp__server__tool`, `Tool: server/tool`):
/// `browser_screenshot` of Cursio's own tools and the same of other servers (`browser_take_screenshot`). A picture of the screen (`screen_screenshot`), a read of a picture
/// and the words of a page (`browser_snapshot`) are not it.
pub(super) fn names_a_page_picture(title: &str) -> bool {
    has_word(title, "browser") && has_word(title, "screenshot")
}

/// Whether `word` is in `text` in any case. The names of tools are ASCII, and this is asked of every call of a long turn at every frame, so no copy of the title is made.
fn has_word(text: &str, word: &str) -> bool {
    text.as_bytes().windows(word.len()).any(|part| part.eq_ignore_ascii_case(word.as_bytes()))
}

/// Whether the row of the item at `at` is out of sight at rest: the call is one of a run of work that is one shut line.
fn is_behind_a_shut_line(slots: &[Slot], at: usize) -> bool {
    slots.get(at).is_some_and(|slot| slot.shut && matches!(slot.shown, Shown::Run(_) | Shown::Inside(_)))
}

/// The address of the last picture of a page that the turn which the footer at `footer` ends took, when the row of the call that took it is behind a shut line, and none
/// when there is not one. A call of a child agent is a step of the child's own work (the turn is its manager's), a call that did not go well gave nothing, and a call that gave
/// no picture is passed over for the one before it. The turn is what `turn_edits` takes for one: what comes after the last message of the person.
pub(super) fn of_turn<'a>(items: &'a [Item], slots: &[Slot], footer: usize) -> Option<&'a str> {
    let end = footer.min(items.len());
    let start = items[..end].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1);
    (start..end).rev().find_map(|at| {
        let Item::Tool(tool) = &items[at] else { return None };
        if tool.parent.is_some() || tool.state != ToolState::Done || !is_behind_a_shut_line(slots, at) || !names_a_page_picture(&tool.title) {
            return None;
        }
        tool.details.iter().find_map(|line| match line {
            Detail::Output(text) => chat::picture_address(text),
            _ => None,
        })
    })
}

/// The row of the picture at the end of the turn at `ix`: the thumbnail that the row of a call draws (`pictures::tool_thumb`, whose box is `chat-toolpic-N-0` for the row N)
/// at the left edge of the column, where the words of the answer begin. A script knows the row as `chat-page-picture-N`.
pub(super) fn row(ix: usize, address: &str, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    named(div().w_full().flex().child(pictures::tool_thumb(address, ix, 0, theme, view)), move || format!("chat-page-picture-{ix}")).into_any_element()
}
