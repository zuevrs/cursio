//! The tree of a tool's result that is JSON (b1695, Tern 0.9.7): the lines that `json_fold` makes of it, in the well that the lines of any result are in, each line one press that opens or shuts the entry it
//! stands for. A shut object or list is its first entries on one line with how many it holds; an open one is the lines of its own entries under it, each shut again. What is open is kept by the Thread as
//! every open row is (`ChatView::toggle`), by the call and the place of the entry in the result, so that a result stays as the person left it while the Thread scrolls and is built again.

use super::*;
use crate::json_fold::{self, Kind, Line};
use serde_json::Value;
use crate::design::{Form, Shaped};

/// How far each level of the tree is set in from the one over it, and the room of the chevron that a line that opens has (the others keep it empty, so that the words line up).
const INDENT: f32 = 14.0;
const MARK: f32 = crate::controls::ICON_SMALL;

/// The value that what a call printed is, when it is ONE object or list worth folding (`json_fold::parse`): none while the call has printed nothing, for a print that is cut in its middle
/// (`Detail::Left`) or holds a line that is no text, and for any text that is not JSON. What the call kept whole is read where it kept some, and what it showed at rest where it did not.
pub(super) fn value_of(tool: &Tool) -> Option<Value> {
    let held: &[Detail] = if tool.whole.is_empty() { rows::lines_of(&tool.details) } else { rows::lines_of(&tool.whole) };
    let (Detail::Output(first), Detail::Output(last)) = (held.first()?, held.last()?) else {
        return None;
    };
    let (first, last) = (first.trim_start(), last.trim_end());
    let shaped = (first.starts_with('{') && last.ends_with('}')) || (first.starts_with('[') && last.ends_with(']'));
    if !shaped {
        return None;
    }
    let mut text = String::new();
    for line in held {
        let Detail::Output(line) = line else {
            return None;
        };
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&chat_tools::strip_ansi(line));
    }
    json_fold::parse(&text)
}

/// What the Thread keeps of an entry being open: the call's place among the items and the entry's place in its result.
fn key(ix: usize, path: &str) -> String {
    format!("json-{ix}-{path}")
}

/// The name that a test or a script knows a line by: `r` is the top, `r-1` its second entry, `r-1-0` the first of that.
fn slug(path: &str) -> String {
    path.replace('$', "r").replace('/', "-")
}

/// The tree of `value`, as the well of a card holds it. The top is open at rest, so that the entries of the result are in view, each as one line.
pub(super) fn tree(value: &Value, (ix, root): (usize, usize), theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let lines = json_fold::lines(value, &|path| {
        let usual = path == "$";
        view.read_with(cx, |this, _| this.is_open(&key(ix, path), usual)).unwrap_or(usual)
    });
    div()
        .w_full()
        .relative()
        .flex()
        .flex_col()
        .py(px(S2))
        .shaped(Form::Card)
        .overflow_hidden()
        .bg(well_ground(theme))
        .font_family(mono.clone())
        .text_size(px(code_text_size()))
        .line_height(relative(well::LINE_RATIO))
        .children(lines.iter().map(|line| row(line, (ix, root), theme, view)))
        .child(rim(theme))
        .into_any_element()
}

/// How many entries a container holds, in words; none for a container that holds none.
fn count_words(line: &Line) -> Option<String> {
    let count = line.count.filter(|count| *count > 0)?;
    Some(match line.kind {
        Kind::Object => tr_n!(count, "{n} key", "{n} keys"),
        _ => tr_n!(count, "{n} item", "{n} items"),
    })
}

fn row(line: &Line, (ix, root): (usize, usize), theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let (dim, faint) = (dim(theme), theme.text_faint);
    let name = format!("chat-json-{ix}-{}", slug(&line.path));
    let room = S3 + INDENT * line.depth as f32;
    let base = div().id(SharedString::from(name.clone())).w_full().min_w_0().flex().items_center().gap(px(S1)).pl(px(room)).pr(px(S3)).text_color(dim);
    if let Some(left) = line.rest {
        let words = tr_f!("\u{2026} and {count} more", count = crate::diff::thousands(left));
        return named(base.child(div().w(px(MARK)).flex_none()).child(SharedString::from(words)), move || name).into_any_element();
    }
    let mark: AnyElement = if line.opens {
        glyph(if line.open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, crate::controls::ICON_SMALL, faint).into_any_element()
    } else {
        div().w(px(MARK)).h(px(MARK)).flex_none().into_any_element()
    };
    let key = key(ix, &line.path);
    let toggle = view.clone();
    let opens = line.opens;
    let row = base
        .when(opens, |this| {
            this.cursor_pointer().eased_hover_tone(&theme, Tone::Raised).on_click(move |_: &ClickEvent, _, cx| {
                let key = key.clone();
                toggle.update(cx, |this, cx| this.toggle(&key, root, cx)).ok();
            })
        })
        .child(mark)
        .when_some(line.label.clone(), |this, label| {
            this.child(div().flex_none().text_color(theme.text).child(SharedString::from(label))).child(div().flex_none().child(":"))
        })
        // An open container is its entries, under it: what it says of itself is how many.
        .when(!line.open, |this| this.child(div().min_w_0().truncate().child(SharedString::from(line.said.clone()))))
        .when_some(count_words(line), |this, words| this.child(div().flex_none().text_color(faint).child(SharedString::from(words))));
    named(row, move || name).into_any_element()
}
