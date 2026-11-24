//! The picture that the agent took of a page, at the end of the turn that took it.
//!
//! A call of a browser tool that takes a screenshot keeps the picture in its own row, where it is a thumbnail in the card that is open at rest. Once a turn is over and the agent
//! has said what it has to say, the work of the turn is one shut line and the picture in it is out of sight, so the last one of the turn is shown again under the answer: the same
//! thumbnail, and a press on it opens the picture as the row's does. It is shown only where the row that took it is behind a shut line (a call that is a row of its own shows its
//! picture itself, and two thumbnails of one picture a few lines apart would be one too many) and for as long as the line is shut: the press that opens the line shows the row of the call
//! with its own picture, and the one under the answer is gone. It is shown only for a page: a picture of the screen, a picture that was read from a file and the words of a page stay
//! in their rows.

use super::*;

/// What the name of a server says when its tool `take_screenshot` takes a picture of a page: it is the server of a browser, or of the tools that drive one (`chrome-devtools`, `playwright`, `puppeteer`).
const OF_A_BROWSER: [&str; 5] = ["browser", "chrome", "devtools", "playwright", "puppeteer"];

/// The tool of the server of Chrome's DevTools that takes a picture of a page: it has no `browser` in its name, and servers that take a picture of the screen call theirs the same.
const TAKE_SCREENSHOT: &str = "take_screenshot";

/// The tool of the Puppeteer server that takes a picture of a page (it has no other that takes one): its own name says the browser it drives, so no server's part is read before it.
const PUPPETEER_SCREENSHOT: &str = "puppeteer_screenshot";

/// Whether the name of a call says that it took a picture of a page in a browser, as each agent words a call of a server's tool (`mcp__server__tool`, `Tool: server/tool`, `server: tool`):
/// `browser_screenshot` of Cursio's own tools and the same of other servers (`browser_take_screenshot`), `puppeteer_screenshot` of the Puppeteer server, and `take_screenshot` where the
/// server that it is of is a browser's (`mcp__chrome-devtools__take_screenshot`). A picture of the screen (`screen_screenshot`, or `take_screenshot` of a server of the screen), a read of a
/// picture and the words of a page (`browser_snapshot`) are not it.
pub(super) fn names_a_page_picture(title: &str) -> bool {
    (has_word(title, "browser") && has_word(title, "screenshot")) || ends_with_tool(title, PUPPETEER_SCREENSHOT) || is_take_screenshot_of_a_browser(title)
}

/// Whether the title ends with the tool `tool`, in any case. The tool ends the title, so a read of a file that is called by its name (`puppeteer_screenshot.png`) is not it.
fn ends_with_tool(title: &str, tool: &str) -> bool {
    let title = title.trim_end();
    title.len().checked_sub(tool.len()).is_some_and(|at| title.as_bytes()[at..].eq_ignore_ascii_case(tool.as_bytes()))
}

/// Whether the title ends with the tool `take_screenshot` and what comes before it, the server's part (`mcp__chrome-devtools__`, `chrome-devtools: `, `Tool: chrome-devtools/`,
/// `chrome-devtools_`), says a browser (`OF_A_BROWSER`). The tool ends the title, so a read of a file that is called by its name (`take_screenshot.png`) is not it.
fn is_take_screenshot_of_a_browser(title: &str) -> bool {
    let title = title.trim_end();
    let Some(at) = title.len().checked_sub(TAKE_SCREENSHOT.len()) else { return false };
    if !title.as_bytes()[at..].eq_ignore_ascii_case(TAKE_SCREENSHOT.as_bytes()) {
        return false;
    }
    title.get(..at).is_some_and(|server| OF_A_BROWSER.iter().any(|word| has_word(server, word)))
}

/// Whether `word` is in `text` in any case. The names of tools are ASCII, and this is asked of every call of a long turn at every frame, so no copy of the title is made.
fn has_word(text: &str, word: &str) -> bool {
    text.as_bytes().windows(word.len()).any(|part| part.eq_ignore_ascii_case(word.as_bytes()))
}

/// Whether the row of the item at `at` is out of sight: the call is one of a run of work that is one shut line, and `open` does not say that the line was opened. `open` is asked with the
/// item that the run begins at and whether the run is shut at rest (`ChatView::run_open`: the press on the line, or the find that opens it for a match); a line that is open shows its rows,
/// the row of the call among them with its own picture.
fn is_behind_a_shut_line(slots: &[Slot], at: usize, open: &impl Fn(usize, bool) -> bool) -> bool {
    let Some(slot) = slots.get(at) else { return false };
    let first = match slot.shown {
        Shown::Run(_) => at,
        Shown::Inside(first) => first,
        _ => return false,
    };
    slot.shut && !open(first, slot.shut)
}

/// The address of the last picture of a page that the turn which the footer at `footer` ends took, when the row of the call that took it is behind a shut line, and none
/// when there is not one: the lines as the items set them, shut at rest (`Slot::shut`), which is what the slots and the signatures of the rows are made of, and they have no view. A call
/// of a child agent is a step of the child's own work (the turn is its manager's), a call that did not go well gave nothing, and a call that gave no picture is passed over for the one
/// before it. The turn is what `turn_edits` takes for one: what comes after the last message of the person.
pub(super) fn of_turn<'a>(items: &'a [Item], slots: &[Slot], footer: usize) -> Option<&'a str> {
    of_turn_now(items, slots, footer, |_, _| false)
}

/// `of_turn` for the row that draws it: a line that is open now has its rows in sight, the row of the call with its own picture, and none is shown under the answer as well. `open` says
/// it of a run (`ChatView::run_open`), and is asked with the item that the run begins at and whether the run is shut at rest: a press on the line opens it, and so does the find for a match.
pub(super) fn of_turn_now<'a>(items: &'a [Item], slots: &[Slot], footer: usize, open: impl Fn(usize, bool) -> bool) -> Option<&'a str> {
    let end = footer.min(items.len());
    let start = items[..end].iter().rposition(|item| matches!(item, Item::User { queued: false, .. })).map_or(0, |at| at + 1);
    (start..end).rev().find_map(|at| {
        let Item::Tool(tool) = &items[at] else { return None };
        if tool.parent.is_some() || tool.state != ToolState::Done || !is_behind_a_shut_line(slots, at, &open) || !names_a_page_picture(&tool.title) {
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
