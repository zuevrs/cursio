//! The rows of the tools, set by what they are: a command is its words and how it ended, a read is a file and the lines of it, a change
//! is the file and the diff, a search is its places, a fetch is a page, a tool of a server is its server and its tool, and a call that
//! starts a child agent is a row that holds the calls of the child. What is not one of them is set as `tool_row` has always set it.
//! The words, the paths, the places and the tree are `chat_tools`; here they become rows.

use super::*;
use crate::agent_row;
use crate::chat_tools as tools;
use crate::design::card as anatomy;
use crate::design::{self, Tone};
use crate::design::{Form, Shaped};

/// How tall what a command printed is at most in its card (what is more is scrolled inside the box, as Cursor's shell card does): `printed_scroll`, and the reply of a slash command (`scrolled`).
const SHELL_MOST: f32 = 200.0;
/// How many lines of a file a read shows, from its first, before the way to all of them.
const HEAD: usize = 12;
/// How many lines a card ever sets: what the agent printed is bounded where it is told (`acp::transcript`), and this is what is set of
/// it, if more was handed over.
const MOST_CARD: usize = 2000;
/// How many places of a search show as chips before the way to the rest, and how many are set when all are shown.
const PLACES: usize = 12;
const MOST_PLACES: usize = 400;
/// How many calls of a child agent are set inside its row, and how many levels of children are set inside each other.
const MOST_STEPS: usize = 40;
/// The line that the words of a row of a tool are set on: 24, the line of the prose (`PROSE_LINE_DRAWN`) and the line that Cursor sets its rows on. The row's box is this and a
/// point above and a point below (`TOOL_BOX`, 26), and the list takes 24 of it. It is given and not left to the words (`THREAD_ROW`, 15, whose own line would be the 1.6 of the
/// prose, a whole 24 at this size but a fraction at another), because a box that is a fraction off is a row that is a fraction off the list's room (S scale, `list_slots`).
pub(super) const TOOL_LINE: f32 = 24.0;
/// The box of a row that is pressed to open: a row of a tool, a thought's line and the line of a fold (`rows.rs`): `TOOL_LINE` and a point of padding above and below, 26. It
/// is two over `controls::HIT`, the least that a hand finds, which is the least a pressed box is and not a size, so it stays (it is every control's) and the box is its own number.
/// The margins of -1 stay: the list takes 24 of the 26, a line of the prose, so the pitch of the rows (24 and the `S1` between them) is 28, as it was when the line was 22 and the
/// padding two points: the words grew from 14 to 15 and the line with them, and the room between the rows did not.
pub(super) const TOOL_BOX: f32 = TOOL_LINE + 2.0;

/// What a row is of: the call, and where it is among the items; `root` is the row of the list that is measured again when something in
/// it opens (the call itself, or the call that starts the child that it is a step of).
struct Look<'a> {
    tool: &'a Tool,
    ix: usize,
    root: usize,
    state: ToolState,
    theme: Theme,
    mono: &'a SharedString,
    view: &'a WeakEntity<ChatView>,
    /// The texts that name the Thread's folder: a path of the row under it is said from it (`path_el`, `chat::folder_forms`).
    folder: std::rc::Rc<chat::folder_forms::Forms>,
}

/// What a header says, besides the picture, how it ended, the time and the chevron.
struct Parts {
    verb: String,
    object: AnyElement,
    chips: Vec<AnyElement>,
    /// Whether it opens, and whether it is usually open.
    usual: Option<bool>,
    /// A line under the header, shut or open: what a narrow pane would take the room of the title for.
    line: Option<AnyElement>,
}

/// A row for a tool of a kind that has a look of its own, or none (see `Item::Tool` in `row`). `at` is its place among the items, the row
/// of the list that holds it, and how deep in the calls of child agents it is (0 for a row of the list).
pub(super) fn row(tool: &Tool, (ix, root, depth): (usize, usize, usize), theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> Option<AnyElement> {
    let known = has_own_look(tool.kind.as_str()) || server_call(tool);
    if !known {
        return None;
    }
    let look = Look { tool, ix, root, state: state_of(tool, ix, view, cx), theme, mono, view, folder: folder_of(view, cx) };
    Some(match tool.kind.as_str() {
        // A call that began a subagent is a card of its own, from the first (`subagent_card`); the stages that an adapter tells of one that began already are rows in the card of
        // the call that spawned it (`chat_tools::Tree`), and the card of a start that no spawn came before is its own.
        tools::SUBAGENT if begins_a_helper(tool) && !is_a_stage_of_a_card(tool, ix, view, cx) => {
            super::subagent_card::card(tool, (ix, root, depth), look.state, theme, mono, view, cx)
        }
        tools::SUBAGENT => subagent(&look, depth, cx),
        tools::SLASH => slash(&look, cx),
        "execute" => command(&look, cx),
        "read" => read(&look, cx),
        "edit" | "write" | "delete" | "move" => change(&look, cx),
        "search" => search(&look, cx),
        "fetch" => fetch(&look, cx),
        tools::WEB_SEARCH => web_search(&look, cx),
        _ => by_server(&look, cx),
    })
}

/// Whether a kind of call has a row of its own (`row` has an arm for it), and not the row of a tool of a server.
fn has_own_look(kind: &str) -> bool {
    matches!(kind, "execute" | "read" | "edit" | "write" | "delete" | "move" | "search" | "fetch" | tools::SUBAGENT | tools::WEB_SEARCH | tools::SLASH)
}

/// Whether a call is of a tool of a server: its title names one, or it was given words and is of no kind that the agent knows.
fn server_call(tool: &Tool) -> bool {
    tools::server_of(&tool.title).is_some() || (tool.args.is_some() && tool.kind == "other")
}

/// Whether the row of this call is the row of a tool of a server (`by_server`), the one that the others do not have: it has the names of the server and of the tool and the words of what it was given.
pub(super) fn is_server_row(tool: &Tool) -> bool {
    server_call(tool) && !has_own_look(tool.kind.as_str())
}

/// How a tool is going: its own state, and for a call that starts a child agent, what the calls of the child make of it (`Tree::state`).
fn state_of(tool: &Tool, ix: usize, view: &WeakEntity<ChatView>, cx: &App) -> ToolState {
    view.read_with(cx, |this, cx| this.terminal.read(cx).chat().map_or(tool.state, |log| this.tree.state(&log.items, ix))).unwrap_or(tool.state)
}

/// The texts that name the Thread's folder, as the view made them when the folder was set (`ChatView::folder_forms_sync`): a row asks them for
/// each path it says, and reads no disk.
fn folder_of(view: &WeakEntity<ChatView>, cx: &App) -> std::rc::Rc<chat::folder_forms::Forms> {
    view.read_with(cx, |this, _| this.folder_forms.clone()).unwrap_or_default()
}

/// A tool of a kind that has no look of its own (`row` has none for it): its title, and what it changed or printed behind a press, as a
/// row of the others is. `ix` is its place among the items, and `root` the row of the list that holds it.
pub(super) fn plain_row(tool: &Tool, (ix, root): (usize, usize), theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let look = Look { tool, ix, root, state: state_of(tool, ix, view, cx), theme, mono, view, folder: folder_of(view, cx) };
    let (verb, said) = tools::words(tool, look.state);
    let lines = lines_of(&tool.details);
    let edits = lines.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    let cut = if edits { CUT_DIFF } else { MOST_DETAIL };
    let object = object_el(&Object::Words(said), &look);
    let chips = change_counts(lines).map(|counts| row_counts(counts, theme).into_any_element()).into_iter().collect();
    let (kept, left) = counted(tool, lines);
    let all = Some((opens_to_more(lines, &tool.whole, cut), all_words(kept, left), cut));
    let parts = Parts { verb, object, chips, usual: turn::opens(&tool.details).then_some(false), line: None };
    let whole = tool.whole.clone();
    frame(
        &look,
        parts,
        |all_open| {
            let source: &[Detail] = if all_open && !whole.is_empty() { &whole } else { lines };
            Some(lit(source, if all_open { usize::MAX } else { cut }, &look, None))
        },
        all,
        cx,
    )
}

// ---- the pieces ---------------------------------------------------------------------------------------------------------------

/// A word beside the title: the result of the row, in a line. It is of the size of the title (`THREAD_ROW`) and is told from it by its quiet
/// ink: a smaller one would stand on a baseline of its own.
fn chip(words: impl Into<String>, color: gpui_kit::Hsla, mono: Option<&SharedString>) -> AnyElement {
    div()
        .flex_none()
        .text_size(px(THREAD_ROW))
        .text_color(color)
        .when_some(mono.cloned(), |this, mono| this.font_family(mono))
        .child(SharedString::from(words.into()))
        .into_any_element()
}

/// `+3 −2` at the end of the row of a tool, of the size of the row, in the font of the words before it, and as far from them as the stat of a batch line is (`rows::STAT_GAP`; Cursor's row of one edit
/// has 8 points before its stat and its group line 9.5, and the two lines of ours stand one over the other in the Thread). It is not set in the code font: the hyphen of that is as wide as a digit, so
/// that the one figure was a short hyphen in the line and a long dash in the row under it, and a row's figure is the line's figure. (`counts_chip` is the smaller one, in the code font, for the heads of
/// cards, where every word is of that size.)
fn row_counts(counts: (usize, usize), theme: Theme) -> Div {
    counts_line(counts, S1, theme, None).text_size(px(THREAD_ROW)).ml(px(super::rows::STAT_GAP - S1))
}

/// What the chip of a search says of how many places it found: `No results`, `1 result`, `1,234 results`.
pub(super) fn results_words(total: usize) -> String {
    match total {
        0 => tr!("No results").to_string(),
        n => tr_n!(n, "{count} result", "{count} results", count = crate::diff::thousands(n)),
    }
}

/// The last line of a list of places that the card cuts short: `… 12 more places`.
pub(super) fn more_places_words(hidden: usize) -> String {
    tr_n!(hidden, "\u{2026} {count} more place", "\u{2026} {count} more places", count = crate::diff::thousands(hidden))
}

/// The line of a helper's card that counts the calls it left out: `… and 12 more calls`.
pub(super) fn more_calls_words(more: usize) -> String {
    tr_n!(more, "\u{2026} and {count} more call", "\u{2026} and {count} more calls", count = crate::diff::thousands(more))
}

/// What the head of a hunk says when lines of the file lie between it and the hunk before it: `+120 lines`.
pub(super) fn skip_words(skip: usize) -> String {
    tr_f!("+{} lines", crate::diff::thousands(skip))
}

/// How many letters the head of a hunk has room for in all, the file and the words after it (` · Hunk 3`): the line between its picture and its
/// counts is about 380 points in a pane of 700, and a letter of the font of code is 7.8, so about 48. A pane that is narrower cuts the line at its
/// end, as the head always did (`truncate`); this is where a file that is longer than the room is cut at its FRONT (`head_file`, fix193 t2, b818).
const HEAD_ROOM: usize = 48;
/// The fewest letters that the file of a head is given, whatever stands after it: the name of the file has to be there.
const HEAD_FILE_LEAST: usize = 20;

/// The file as the head of a hunk says it (b818): from the Thread's folder where it lies under it, `src/main.rs`, as the row above the diff says
/// it (`path_link`), and whole where it does not; and, where that is longer than `room` letters, its END with an ellipsis before it, for the name
/// of a file is what a person looks for. The head said the agent's whole path and was cut at its end (`/private/tmp/cursio-shot-fixed/allowed_edit_row/h…`),
/// which lost exactly the name. A cut never tears a letter from its accents (`graphemes::tail`); a path of one long name loses the front of the name.
pub(super) fn head_file(forms: &chat::folder_forms::Forms, path: &str, room: usize) -> String {
    let said = forms.under(path);
    if said.chars().count() <= room {
        return said.to_string();
    }
    format!("\u{2026}{}", crate::graphemes::tail(said, room.saturating_sub(1)))
}

/// The words of the head of one hunk of a diff: its file (`head_file`, given what room the words after it leave), then `Hunk 2`, or how many lines
/// of the file lie before the hunk where the diff left some out; a hunk of no known file says only those words. `hunk` counts from 0. The window draws the two
/// pieces of `head_parts`; the tests read the words in one.
#[cfg(test)]
pub(super) fn head_words(forms: &chat::folder_forms::Forms, path: Option<&str>, skipped_before: Option<usize>, hunk: usize) -> String {
    let (front, name) = head_parts(forms, path, skipped_before, hunk);
    format!("{front}{name}")
}

/// The same words in two pieces (b899, `fix204` t6): the folders of the file with the slash after the last of them, which a pane that has less room than the words
/// need cuts first (at their end, with the ellipsis the renderer puts there), and the name of the file with the words after it, which it keeps whole while it can. A file
/// that sits in the folder itself, and a hunk of no file, have no folders: the first piece is empty. The pieces put together are `head_words`.
pub(super) fn head_parts(forms: &chat::folder_forms::Forms, path: Option<&str>, skipped_before: Option<usize>, hunk: usize) -> (String, String) {
    let after = skipped_before.map_or_else(|| tr_f!("Hunk {}", hunk + 1), skip_words);
    match (path, skipped_before) {
        (Some(path), _) => {
            // The words after the file and the dot between them come off the room; the file keeps at least `HEAD_FILE_LEAST` whatever they are.
            let room = HEAD_ROOM.saturating_sub(after.chars().count() + 3).max(HEAD_FILE_LEAST);
            let file = head_file(forms, path, room);
            // The slash (or, on Windows, the backslash the agent wrote) is one byte, so the cut is at a boundary of the text whatever stands on either side of it.
            let at = file.rfind(crate::os_paths::separators()).map_or(0, |slash| slash + 1);
            (file[..at].to_string(), format!("{} \u{b7} {after}", &file[at..]))
        }
        (None, Some(_)) => (String::new(), tr_f!("Hunk {} \u{b7} {after}", hunk + 1, after = after)),
        (None, None) => (String::new(), after),
    }
}

/// What the row of a helper that works under the agent says it has done so far: `3 tools · 12,345 tokens`.
pub(super) fn metrics_words(tools: u64, tokens: u64) -> String {
    format!(
        "{} \u{b7} {}",
        tr_n!(tools, "{count} tool", "{count} tools", count = crate::diff::thousands(tools as usize)),
        tr_n!(tokens, "{count} token", "{count} tokens", count = crate::diff::thousands(tokens as usize))
    )
}

/// What the verb of a row says in place of its own when the call failed, as Cursor says it: `Read attempted` of a read that did not come
/// to anything and `Edit attempted` of an edit that did not. Nothing is said of any other call that failed (a command that failed is a
/// command, drawn as the others are), and nothing of one that was stopped or that went well.
pub(super) fn attempted_words(kind: &str, state: ToolState) -> Option<&'static str> {
    match (kind, state) {
        ("read", ToolState::Failed) => Some(tr!("Read attempted")),
        ("edit" | "write", ToolState::Failed) => Some(tr!("Edit attempted")),
        _ => None,
    }
}

/// A name: the tool and the server of a call of a tool of a server, as words in the font of code (the tool, `strong`, in the
/// medium weight and the server in the regular one; both in the ink of what follows the verb, which they take from the line they stand in, `frame`). It was a
/// pill with a frame and a tint of the accent; the words say it as well. It is a point under the verb before it (`CODE` is 14 and `THREAD_ROW` 15, the
/// size of the prose), and the line gives every piece the one height, so that they stand in one box.
fn name_el(words: &str, strong: bool, mono: &SharedString) -> Div {
    div()
        .flex_none()
        .max_w(px(220.0))
        .truncate()
        .font_family(mono.clone())
        .text_size(px(CODE))
        .when(strong, |this| this.font_weight(FontWeight::MEDIUM))
        .child(SharedString::from(words.to_string()))
}

/// A path: the folder it is in and the name of the file are in the one ink of the line (the ink of what follows the verb, which they take from the line they
/// stand in, `frame`), and the name is told from the folder by its medium weight. The name is what stays when there is no room. The row has no picture:
/// its words begin at the edge of the prose.
fn path_el(path: &str) -> AnyElement {
    let (folder, name) = tools::split_path(path);
    div()
        .min_w_0()
        .flex()
        .items_center()
        .overflow_hidden()
        .text_size(px(THREAD_ROW))
        .child(
            div()
                .min_w_0()
                .flex()
                .overflow_hidden()
                .when(!folder.is_empty(), |this| this.child(div().min_w_0().truncate().child(SharedString::from(folder.to_string()))))
                .child(div().flex_none().font_weight(FontWeight::MEDIUM).child(SharedString::from(name.to_string()))),
        )
        .into_any_element()
}

/// A path that is a way to its file: a press on it (and not on the rest of the row, which opens and shuts) shows the file in the
/// window's Files. The pointer on it lights it one step more than the row is lit. It is SAID from the Thread's folder where it lies under it
/// (`src/lib.rs`, b777: `Forms::under`, in either text that names the folder), and whole where it does not; the press is given what the agent
/// said, whole, so that it opens that very file.
fn path_link(path: &str, look: &Look) -> AnyElement {
    let (theme, view, said) = (look.theme, look.view.clone(), path.to_string());
    let lit = design::selected(&theme, Tone::Raised);
    let ix = look.ix;
    let link = div()
        .id(("tool-path", look.ix))
        .min_w_0()
        .flex()
        .shaped(Form::Chip)
        .cursor_pointer()
        .hover(move |style| style.bg(lit))
        .on_mouse_down(gpui_kit::MouseButton::Left, move |_, _, cx| {
            cx.stop_propagation();
            let said = said.clone();
            view.update(cx, |this, cx| this.open_said_path(&said, cx)).ok();
        })
        .child(path_el(look.folder.under(path)));
    // Named, so that a test or a script reads whether a row has a link to a file: only an object that is a path has one.
    named(link, move || format!("chat-line-path-{ix}")).into_any_element()
}

/// What the object of a row (what the verb was done to) is: a path, or words. What an agent writes as the title of a call is any of them:
/// `src/main.rs` is a path, `Starting first omp agent` is a sentence and `agent_start docs` is a name and a word. Only a path is set as
/// one (its folder quiet, its name in the medium weight, a press on it shows the file in the Files); words are ONE run in ONE ink, and are
/// never cut at their first space into a bold word and a small rest, which is what put one phrase on two sizes and two baselines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Object {
    /// A path, and what the title says after it (`(lines 1-40)`), quietly.
    Path { path: String, note: String },
    Words(String),
}

/// Whether a word of a title is a path: it has no space in it and is no address with a scheme (`xd://agent_start` is a device, not a
/// file), and it looks like a place (`os_paths::looks_like_a_path`: a separator of the system in it), or is a name with an extension that has a letter in it (`Cargo.toml`, `main.rs`, `main.rs:42`) or a
/// dotfile (`.gitignore`). A name such as `agent_start` or a word such as `Starting` is not one.
fn is_path(word: &str) -> bool {
    let word = word.trim_matches(|c: char| matches!(c, '`' | '\'' | '"' | ',' | ';' | '(' | ')'));
    // `main.rs:42` and `main.rs:42:7` are places in a file: the file is what is looked at.
    let word = word.trim_end_matches(|c: char| c.is_ascii_digit() || c == ':');
    if word.is_empty() || word.contains(char::is_whitespace) || word.contains("://") {
        return false;
    }
    crate::os_paths::looks_like_a_path(word)
        || word.rsplit_once('.').is_some_and(|(stem, ext)| {
            let a_word = ext.bytes().all(|b| b.is_ascii_alphanumeric()) && ext.bytes().any(|b| b.is_ascii_alphabetic());
            a_word && (stem.is_empty() || ext.len() <= 8)
        })
}

/// The object of a row from what the title says after its verb (`said`) and the file that the call is known to touch (`file`, from its
/// details). A first word that is a path is the path (the call's own file, where there is one, when the title names the file without a
/// folder: it is the more exact place), and the rest of the title is said quietly after it. A title of one word that is no address is
/// the name of a file too (`Makefile`, `LICENSE`): it is one run either way. When it is not a path, the call's own file is the path where
/// there is one, with the title after it where the title is a sentence; with none, the title is words.
pub(super) fn object_of(said: &str, file: Option<&str>) -> Object {
    let said = said.trim();
    let (head, rest) = said.split_once(char::is_whitespace).map_or((said, ""), |(head, rest)| (head, rest.trim()));
    let one_word = rest.is_empty() && !head.is_empty() && !head.contains("://");
    if is_path(head) || one_word {
        let path = file.filter(|_| !crate::os_paths::looks_like_a_path(head)).unwrap_or(head);
        return Object::Path { path: path.to_string(), note: rest.to_string() };
    }
    match file {
        // A sentence is what the agent said of the file.
        Some(file) => Object::Path { path: file.to_string(), note: said.to_string() },
        None => Object::Words(said.to_string()),
    }
}

/// The object of a row as an element. A path is `path_link` with what is said after it in the same size and ink; words are one run. Every piece of
/// the line of a row (the verb, the object, what follows it, the chips and the time) is of the one size `THREAD_ROW`, in two inks as Cursor's line has
/// them: the verb is the quiet ink of the words (`dim`) and what follows it, the object, its chips and the time, is the quieter one (`thing_ink`), which the
/// object takes from the line it stands in (`frame`). The medium weight of a name and the font of code tell the names apart, and not a size, because
/// pieces of two sizes in a flex row stand on two baselines (the smaller one higher when the row is not centred, a point off when it is). The words of code are the one exception
/// since the row went to the size of the prose: they keep `CODE`, a point under it (`name_el`, `code_el`, `shell_el`), and stand in the box of the line like every piece.
fn object_el(object: &Object, look: &Look) -> AnyElement {
    let ix = look.ix;
    match object {
        Object::Words(words) => div().min_w_0().truncate().text_size(px(THREAD_ROW)).child(SharedString::from(words.clone())).into_any_element(),
        Object::Path { path, note } => div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(S1))
            .child(path_link(path, look))
            .when(!note.is_empty(), |this| {
                let words = div().min_w_0().truncate().text_size(px(THREAD_ROW)).child(SharedString::from(note.clone()));
                this.child(named(words, move || format!("chat-line-note-{ix}")))
            })
            .into_any_element(),
    }
}

/// Words that stand for something that was done to a thing: code in the font of code, in the ink of what follows the verb (the line it stands in gives it, `frame`).
fn code_el(words: &str, mono: &SharedString) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .font_family(mono.clone())
        .text_size(px(CODE))
        .child(SharedString::from(words.to_string()))
        .into_any_element()
}

/// The ink of what follows the verb in the line of a row of work, as Cursor sets it in two levels: the verb is `dim` (`verb_el`) and what it was done to, the words of a
/// command, the time and the counts that come after it, are the third grey of the words, `text_faint`, which the theme holds to `FAINT_LEAST` on every surface. A look whose
/// faint ink is not quieter than the verb's over the pane keeps the verb's ink for the thing, so that the line is as it was there and no look is made louder by the change (the lint of
/// the ladder, `look_rules::ink_ladder_tests`, keeps the faint ink a step under `text_dim` in every look that ships, and `dim` is that or louder, so none of them does).
pub(super) fn thing_ink(theme: Theme) -> gpui_kit::Hsla {
    let (verb, on) = (dim(theme), pane(theme));
    if contrast(theme.text_faint, on) < contrast(verb, on) { theme.text_faint } else { verb }
}

/// The first line of a shell command, in the font of code, in the ink that the line it stands in gives it (`frame`: `thing_ink` for a row that has a verb, the
/// verb's own for one that has none). A command that failed is set as the others are: what it printed is in the card that the row opens to.
fn shell_el(words: &str, mono: &SharedString) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .font_family(mono.clone())
        .text_size(px(CODE))
        .child(SharedString::from(words.to_string()))
        .into_any_element()
}

/// The first line of some words, and whether there is more of them.
fn first(words: &str) -> (String, bool) {
    let mut lines = words.lines().map(str::trim_end).skip_while(|line| line.trim().is_empty());
    let line = lines.next().unwrap_or_default().to_string();
    (line, lines.any(|more| !more.trim().is_empty()))
}

// ---- how a row says what is going on ------------------------------------------------------------------------------------------

/// A tool that took less than this has no time on its row: under a second is not worth its words.
const FAST: Duration = Duration::from_secs(1);

/// What a row says of how long its tool took: nothing for one that was stopped (its verb is the one that did not end, `Run` and not `Ran`, and the line that ends the turn
/// says `Stopped` once: a word on every row that was at work would say it again), nothing for one at work (its verb shimmers, and the
/// time of the whole turn is on the pill over the field: a clock on every row would be a second sign of the one fact) and nothing for
/// one that was quick.
pub(super) fn time_words(state: ToolState, took: Option<Duration>) -> Option<String> {
    match state {
        ToolState::Stopped | ToolState::Running => None,
        ToolState::Done | ToolState::Failed => took.filter(|took| *took >= FAST).map(crate::elapsed::took),
    }
}

/// The code that a command ended with, for the box that its row opens to (`exit 101` is a line at the foot of it): the code when it is not zero, and none for a command that went well,
/// one that was stopped (its verb says that it did not end, and the code that a signal gives, 143 or 137, would say it twice) and one that is at work. The code is the last entry of what the call
/// printed (`Detail::Exit`, which the engine puts after the cut and only for a code that is not zero). The row itself says nothing of it: a row is the verb and the command, as Cursor's is.
pub(super) fn exit_code(details: &[Detail], state: ToolState) -> Option<i32> {
    match (state, details.last()) {
        (ToolState::Done | ToolState::Failed, Some(Detail::Exit(code))) if *code != 0 => Some(*code),
        _ => None,
    }
}

/// The verb of a row (`Reading`, `Ran`). The one sign that a tool is at work is that its verb shimmers; where motion is not wanted the
/// verb is in the colour of the text and not the dim one. It is the quiet one when the tool failed too (a read or an edit says `attempted`). `lit` is the row pointed at that opens:
/// it has no fill under the pointer, so its verb goes one step up, to the text.
pub(super) fn verb_el(verb: String, state: ToolState, ix: usize, lit: bool, theme: Theme) -> AnyElement {
    let running = state == ToolState::Running;
    let moves = widgets::moves();
    let ink = if (running && !moves) || lit { theme.text } else { dim(theme) };
    #[cfg(test)]
    agent_row::note_inks(&format!("chat-verb-{ix}"), ink, None);
    let word = div().flex_none().text_size(px(THREAD_ROW)).text_color(ink);
    if running && moves {
        word.child(widgets::Shimmer::new(verb).id(("tool-shimmer", ix))).into_any_element()
    } else {
        word.child(SharedString::from(verb)).into_any_element()
    }
}

/// The chevron of what opens and shuts: right when shut, down when open. Where it is in a move (`moving`, from `ChatView::disclosure`) it is
/// the one picture of the chevron that turns through the quarter between the two, 0 to 90 degrees, as its disclosure opens, on its own move
/// (`Tempo::TURN`, shorter than the one of the card under it); else it is the picture of where it points, which is what the turning one ends as.
pub(super) fn chevron(open: bool, moving: Option<motion::Moving>, key: (&'static str, usize), theme: Theme) -> AnyElement {
    let arrow = |path: &'static str| glyph(path, 12.0, theme.text_faint);
    match moving {
        Some(moving) => widgets::eased(true, arrow(assets::CHEVRON_RIGHT), (key.0, fade_key(key.1, u64::from(moving.epoch))), widgets::Tempo::TURN.time, move |svg, time| {
            svg.with_transformation(gpui_kit::Transformation::rotate(gpui_kit::percentage(0.25 * moving.way(time, widgets::Tempo::TURN.curve))))
        }),
        None => arrow(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }).into_any_element(),
    }
}

/// A line that opens and shuts (the line of a fold, of a tool, of a thought) and what it knows of the pointer, for the chevron that is drawn only under it (`line_chevron`).
/// `build` is given whether the pointer is on the line, the clear layer that finds that out (`pointer_layer`: the first child of the line, which has to be `relative`) and the window,
/// and gives the line. The answer is kept by the line's own `id` in the state that the window keeps for an element, and goes with the line when the line is scrolled out of the
/// list, so that a row that comes back is never left lit by a pointer that was somewhere else.
#[derive(IntoElement)]
pub(super) struct OnLine {
    id: gpui_kit::ElementId,
    build: BuildLine,
}

/// How a line is made once it knows the pointer: given whether the pointer is on it, the layer that finds that out and the window, it gives the line.
type BuildLine = Box<dyn FnOnce(bool, AnyElement, &mut Window, &mut App) -> AnyElement>;

impl OnLine {
    pub(super) fn new(id: impl Into<gpui_kit::ElementId>, build: impl FnOnce(bool, AnyElement, &mut Window, &mut App) -> AnyElement + 'static) -> Self {
        OnLine { id: id.into(), build: Box::new(build) }
    }
}

impl gpui_kit::RenderOnce for OnLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let here = window.use_keyed_state(self.id, cx, |_, _| false);
        let on = *here.read(cx);
        (self.build)(on, pointer_layer(here), window, cx)
    }
}

/// A clear layer of the size of the line that it stands in, that tells `here` whether the pointer is on the line. It paints nothing and takes no press: its hitbox is a
/// normal one, which everything over or under it keeps hearing through. What it says is compared with what `here` holds at every frame and at every move of the pointer
/// (as `cards::pointer_here` does for a message), and a change is what draws the Thread again.
fn pointer_layer(here: Entity<bool>) -> AnyElement {
    let at_move = here.clone();
    gpui_kit::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui_kit::HitboxBehavior::Normal),
        move |_, hitbox, window, cx| {
            let now = hitbox.is_hovered(window);
            if *here.read(cx) != now {
                let here = here.clone();
                window.defer(cx, move |_, cx| here.update(cx, |on, cx| {
                    if *on != now {
                        *on = now;
                        cx.notify();
                    }
                }));
            }
            window.on_mouse_event(move |_: &gpui_kit::MouseMoveEvent, phase, window, cx| {
                if phase.bubble() {
                    let now = hitbox.is_hovered(window);
                    at_move.update(cx, |on, cx| {
                        if *on != now {
                            *on = now;
                            cx.notify();
                        }
                    });
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The chevron of a line that opens, as Cursor draws it: its room is in the line all the time, and the mark is drawn only while the pointer is on the line (`pointed`; the keyboard
/// on a line is as the pointer on it) or what it opens is open or moving. It comes whole in the frame in which the pointer comes, with no fade in, and goes out over `Tempo::COME`
/// (100 ms); where motion is not wanted it is there or not in the frame. It turns through the quarter as the line opens (`chevron`). `name` is the box of its room, which a test
/// or a script reads whether the mark is drawn or not, and `fade` is the fade's own id, which the kit keeps from one frame to the next.
#[allow(clippy::too_many_arguments)]
pub(super) fn line_chevron(open: bool, moving: Option<motion::Moving>, key: (&'static str, usize), fade: &'static str, name: String, pointed: bool, theme: Theme, window: &mut Window, cx: &mut App) -> AnyElement {
    let wanted = pointed || open || moving.is_some();
    let time = if wanted || !widgets::moves() || widgets::step_mode() { Duration::ZERO } else { widgets::Tempo::COME.time };
    let id = gpui_kit::ElementId::from((fade, key.1));
    let clear = gpui_kit::base::motion::transition(id, if wanted { 1.0_f32 } else { 0.0 }, gpui_kit::base::motion::Transition::new(time), window, cx);
    let room = named(div().flex_none().opacity(clear).child(chevron(open, moving, key, theme)), move || name);
    crate::probe::with_opacity(clear, (0.0, 0.0), room)
}

/// Whether the keyboard is on a line: it is a stop that the keyboard went to (a press of the pointer does not take it, `controls::key_stop`).
pub(super) fn keyboard_on(stop: &FocusHandle, window: &Window) -> bool {
    stop.is_focused(window) && window.last_input_was_keyboard()
}

/// Whether the way that the Thread sets its calls in opens this row at rest (`ThreadCalls::opens_diffs`, `opens_output`; b3269): an edit to its diff with `diff-focus` and `detailed`, and a command to what
/// it printed with `detailed`. A row that has nothing to open to is none of this (`Parts::usual` is none for it).
fn opens_by_the_way(look: &Look, cx: &App) -> bool {
    let calls = look.view.read_with(cx, |this, _| this.calls).unwrap_or_default();
    match look.tool.kind.as_str() {
        "edit" | "write" | "delete" | "move" => calls.opens_diffs(),
        "execute" => calls.opens_output(),
        _ => false,
    }
}

/// The header, the card, and the way to all of it: what every row of a tool is, as `tool_row` sets them.
fn frame(look: &Look, parts: Parts, body: impl FnOnce(bool) -> Option<AnyElement>, all: Option<(bool, String, usize)>, cx: &App) -> AnyElement {
    frame_with(look, parts, body, all, None, cx)
}

/// `frame` for a row that has something to show under its line while it is shut: `tail` stands where the card stands when the row is open, as wide as the card, and gives way to the card when the row
/// opens (the last lines that a command at work printed, `tail_under`).
fn frame_with(look: &Look, parts: Parts, body: impl FnOnce(bool) -> Option<AnyElement>, all: Option<(bool, String, usize)>, tail: Option<AnyElement>, cx: &App) -> AnyElement {
    let mut parts = parts;
    if let Some(words) = attempted_words(&look.tool.kind, look.state) {
        parts.verb = words.to_string();
    }
    let (theme, ix, root) = (look.theme, look.ix, look.root);
    // The line says its words in two levels, as Cursor's does: the verb in the quiet ink (`verb_el`) and what follows it, the object, its chips and the time, one step
    // quieter (`thing_ink`). A row that says no verb (the reply of a slash command) has only the first level, in the verb's own ink.
    let thing = if parts.verb.is_empty() { dim(theme) } else { thing_ink(theme) };
    #[cfg(test)]
    agent_row::note_inks(&format!("chat-line-object-{ix}"), thing, None);
    let key = format!("tool-{ix}");
    // A call that was allowed leaves no word on its row or in its card (Cursor's way): the answer to the question is the call itself.
    // A row whose card holds a picture is open at rest: what the agent saw is what the row is for, and the person may shut it.
    let usual = parts.usual.map(|open| open || pictures::carries(&look.tool.details) || opens_by_the_way(look, cx));
    let (open, moving) = match usual {
        Some(usual) => look.view.read_with(cx, |this, _| this.disclosure(&key, usual, widgets::Tempo::OPEN)).unwrap_or((usual, None)),
        None => (false, None),
    };
    let took = look.view.read_with(cx, |this, _| this.took.get(&ix).copied()).ok().flatten();
    let time = time_words(look.state, took.map(|took| took.how_long()));
    // A tool that did not go well is a row like the rest (Cursor's way): no red word at the end of it and no red line under it. Why it did
    // not is what it printed, in the card that the row opens to; a read or an edit says `attempted` in its verb (`attempted_words`).
    // What stands after the object is of the size of the object (see `object_el`). Each piece of the line is named `chat-line-…` (not
    // `chat-tool-…`: what counts the boxes of that prefix counts the rows), so that a test reads that they all stand in the one line.
    let mut said: Vec<AnyElement> = parts
        .chips
        .into_iter()
        .enumerate()
        .map(|(at, chip)| named(div().flex_none().flex().child(chip), move || format!("chat-line-chip-{ix}-{at}")).into_any_element())
        .collect();
    said.extend(time.map(|time| {
        #[cfg(test)]
        agent_row::note_inks(&format!("chat-line-time-{ix}"), thing, None);
        named(div().flex_none().text_size(px(THREAD_ROW)).text_color(thing).child(SharedString::from(time)), move || format!("chat-line-time-{ix}")).into_any_element()
    }));
    let more = usual.is_some();
    let toggle = look.view.clone();
    // A row has no fill at rest, no frame and none under the pointer: a row that opens has the hand, the chevron that comes in and its words one step up (`lit`) to say so.
    let stop = look.view.read_with(cx, |this, cx| this.stop_handle(&format!("tool-open-{ix}"), cx)).unwrap_or_else(|_| cx.focus_handle());
    // The row of a child agent has a card of what it was sent to do, which comes after the pointer has rested on the row (`assign_card`).
    let assign = assign_card::of(look.tool, look.view, theme, cx);
    // The row of a search, a fetch or a search of the web that is shut has a card of what the call found, which comes the same way (`results_card`): a row that is open shows the places itself.
    let assign = assign.or_else(|| if open || moving.is_some() { None } else { results_card::of(look.tool, ix, look.state, look.view, theme) });
    // The row of a command and the row of a call of a tool of a server have a menu where the right button is let go on them (`row_menu`); the pane's own menu does not open over it.
    let press = row_menu::of(look.tool, (ix, root), look.view);
    let (verb, state, object, under) = (parts.verb, look.state, parts.object, parts.line);
    // The row has no picture before its words, and nothing sets them in: they begin at the edge of the prose, as Cursor's do (b2486). Its chevron is in the line all
    // the time and is drawn only while the pointer is on the line or the row is open (b2487; `line_chevron`), and it stands right after the last word of the line,
    // one word space (`S1`, the gap that the line of a run has) from it, where the words end at the edge of the line it stands at that edge and never over them.
    let header = OnLine::new(("tool-hover", ix), move |pointed, layer, window, cx| {
        let pointed = pointed || keyboard_on(&stop, window);
        let lit = pointed && more;
        let header = div()
            .id(("tool", ix))
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .px(px(user_box::OUTDENT))
            // The box that is pressed is `TOOL_BOX` high (the line and the point above and below it that this is) and the row takes 24 of the list's
            // room, a line of the prose: Cursor's row (`fix7_thread_look`).
            .py(px((TOOL_BOX - TOOL_LINE) / 2.0))
            .my(px(-1.0))
            .shaped(Form::Chip)
            .when_some(press, |this, press| {
                this.on_mouse_down(gpui_kit::MouseButton::Right, |_, _, cx| cx.stop_propagation()).on_mouse_up(gpui_kit::MouseButton::Right, move |event: &gpui_kit::MouseUpEvent, window, cx| {
                    cx.stop_propagation();
                    press(event.position, window, cx);
                })
            })
            .when(more, |this| {
                let line = this.cursor_pointer().on_click({
                    let key = key.clone();
                    move |_: &ClickEvent, _, cx| {
                        let key = key.clone();
                        toggle.update(cx, |this, cx| this.toggle(&key, root, cx)).ok();
                    }
                });
                // The row that opens is a stop of the Tab key like the buttons of the bar: Enter and Space open it.
                crate::controls::key_stop(line, &stop, format!("tool-open-{ix}"), &theme)
            })
            .child(layer)
            .child(
                div()
                    .w_full()
                    .min_h(px(TOOL_LINE))
                    // The line is given, not left to the size of the words: words of 15 points on the font's own reckoning of a line would make a box a fraction
                    // over or under the `TOOL_BOX` that the list's room (S scale, `list_slots`) is made for.
                    .line_height(px(TOOL_LINE))
                    .flex()
                    .items_center()
                    // The verb, what it was done to, what follows it and the chevron are one word space apart, as they are in the line of a run: the line reads as one phrase.
                    .gap(px(S1))
                    // Named by the row, so that a test or a script reads how wide the words of the verb are (`Read attempted` is wider than `Read`).
                    // Not `chat-tool-…`: what counts the boxes of that prefix counts the rows. A row that says no verb (a slash command) has none.
                    .when(!verb.is_empty(), |this| this.child(named(div().flex().flex_none().child(verb_el(verb, state, ix, lit, theme)), move || format!("chat-verb-{ix}"))))
                    // The object is as wide as its words and gives way at the end of the line (it has no room of its own to grow into), and the ink that it and its parts take is the line's.
                    .child(named(div().min_w_0().flex().overflow_hidden().text_color(if lit { dim(theme) } else { thing }).child(object), move || format!("chat-line-object-{ix}")))
                    .children(said)
                    .when(more, |this| this.child(line_chevron(open, moving, ("tool-chevron", ix), "tool-chevron-fade", format!("chat-line-chevron-{ix}"), pointed, theme, window, cx))),
            )
            .when_some(under, |this, line| this.child(div().min_w_0().child(line)));
        let header = match assign {
            Some(card) => header.tooltip_show_delay(assign_card::REST).tooltip(move |window, cx| card(window, cx)),
            None => header,
        };
        named(header, move || format!("chat-tool-{ix}")).into_any_element()
    });
    // The card hangs out to the left by the room that the header has round its words (`OUTDENT`, the column's one), so that what it opens to is in line with them.
    let mut card = div().relative().flex().flex_col().ml(px(-user_box::OUTDENT)).child(header);
    // The way to all of the lines is open while the person has it so, and while the find looks at a match that only the lines past the cut say
    // (`found_deep`; the third word is how many lines the card shows at rest): a match that is counted and lit has to be seen.
    let (can, words, shown) = all.unwrap_or((false, String::new(), 0));
    let all_open = can && look.view.read_with(cx, |this, _| this.is_open(&format!("all-{ix}"), false) || this.found_deep(ix, look.tool, shown)).unwrap_or(false);
    if open || moving.is_some() {
        if let Some(body) = body(all_open) {
            let content = named(div().w_full().px(px(user_box::OUTDENT)).py(px(S1)).child(body), move || format!("chat-tool-body-{ix}"));
            // What opens grows from its header and comes clear as it grows, and goes back the same way.
            card = card.child(motion::reveal(content, ("tool-body", ix), moving, widgets::Tempo::OPEN));
        } else {
            forget_named(&format!("chat-tool-body-{ix}"));
        }
    } else {
        forget_named(&format!("chat-tool-body-{ix}"));
        // What the shut row has to show under its line stands where its card does and is as wide as the card.
        card = card.children(tail.map(|tail| div().w_full().px(px(user_box::OUTDENT)).py(px(S1)).child(tail)));
    }
    let words = if all_open { tr!("Show less").to_string() } else { words };
    card.children(all_control(ix, root, open && can, all_open, words, theme, look.view)).into_any_element()
}

/// The lines of a card, as the code view sets them, bounded, in the well that stands at the two edges of the row's header (`hung`).
fn lit(lines: &[Detail], most: usize, look: &Look, lang: Option<highlight::Lang>) -> AnyElement {
    hung(look.ix, well_of_lines(lines, most, look, lang, &[]))
}

/// A well of lines, as it stands where another box holds it (`scrolled` clips it to its own, and `slash` hangs that one). A line that is a picture the tool sent
/// (`pictures::picture_line`) is not a line of text: the picture is drawn under the others, in the same well, and the address is not read out. `inked` is what the call printed in
/// colour, none for a card that was not told any.
fn well_of_lines(lines: &[Detail], most: usize, look: &Look, lang: Option<highlight::Lang>, inked: &[Inked]) -> AnyElement {
    // A call of any card that printed bytes and no text is the one line that says so (`binary_el`).
    if let Some(words) = tools::binary_words(lines) {
        return binary_el(words, look);
    }
    // The row is given also where no line was printed in colour: the rule of the lines (`chat-well-rule-ROW-N`) is named by it.
    let ink = Some((look.ix, inked));
    if !pictures::carries(lines) {
        return details_ink(lines, most.min(MOST_CARD), look.theme, look.mono, lang, ink).child(rim(look.theme)).into_any_element();
    }
    let (addresses, words) = pictures::split_pictures(lines);
    details_ink(&words, most.min(MOST_CARD), look.theme, look.mono, lang, ink)
        .child(pictures::tool_pictures(&addresses, look.ix, look.theme, !words.is_empty(), look.view))
        .child(rim(look.theme))
        .into_any_element()
}

/// A framed block in the body of an open row stands at the two edges of the row's header, as the diff of a change and the card of a command do: the body that holds it leaves `OUTDENT`
/// at each side of what it holds, which is right for the words of the row (they begin where the header's words do), and a block with a frame gives both back. The header that the
/// pointer lights and the well under it are then one width, and not a bar that overhangs a smaller box at each end (b4544). Named `chat-well-ROW` so that a test reads its two edges.
fn hung(ix: usize, block: AnyElement) -> AnyElement {
    named(div().w_auto().mx(px(-user_box::OUTDENT)).child(block), move || format!("chat-well-{ix}")).into_any_element()
}

/// What a card holds of a call that printed bytes and no text (`tools::binary_words`): ONE quiet line, in the well of the lines that it stands for, named
/// `chat-binary-…` so that a test or a script knows that the bytes were not set. The lines themselves stay in the call.
fn binary_el(words: String, look: &Look) -> AnyElement {
    let ix = look.ix;
    named(details_lit(&[Detail::Output(words)], 1, look.theme, look.mono, None).child(rim(look.theme)), move || format!("chat-binary-{ix}")).into_any_element()
}

/// The lines that the call printed in colour, as the log of the window was told them (`Event::Ink`): none for a call that printed none.
fn inks_of(look: &Look, cx: &App) -> Vec<Inked> {
    look.view.read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| log.inks.get(&look.tool.id).cloned())).ok().flatten().unwrap_or_default()
}

/// What a tool printed without the escapes of the terminal.
fn plain(lines: &[Detail]) -> Vec<Detail> {
    lines.iter().map(|line| match line {
        Detail::Output(text) => Detail::Output(tools::strip_ansi(text)),
        other => other.clone(),
    }).collect()
}

/// How many lines a tool printed and how many were left out, as the way to all of them says it. What a print left out between its first lines and its
/// last (`Detail::Left`) is counted by `count_lines`; what a change was cut short of (`Detail::Cut`, the lines it put in and took away, and
/// `Detail::More`, the entries it left out at its end) is added here, because the card does not hold those lines: a rewrite of 3,000 lines of which the
/// card keeps 37 rows says `Show 37 of 5,997 lines` and not `Show all 37 lines`. The unchanged lines that a diff folds (`Detail::Skip`) are no lines
/// that it holds back. What the way opens to is the whole where the call told it, and it is that one which is counted.
pub(super) fn counted(tool: &Tool, lines: &[Detail]) -> (usize, usize) {
    let held: &[Detail] = if tool.whole.is_empty() { lines } else { &tool.whole };
    let (kept, left) = chat::count_lines(held);
    let cut_short: usize = held
        .iter()
        .map(|detail| match detail {
            Detail::More(count) => *count,
            Detail::Cut { added, removed, .. } => added + removed,
            _ => 0,
        })
        .sum();
    (kept, left + cut_short)
}

// ---- a command ----------------------------------------------------------------------------------------------------------------

#[cfg(test)]
thread_local! {
    /// What the row of each command was last drawn saying, by the name of its row: the verb and the words after it.
    static COMMAND_ROWS: std::cell::RefCell<std::collections::BTreeMap<String, (String, String)>> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// Says what the row of a command is drawn saying. The window keeps the text of a row to itself, so a window test asks what the row said it drew (`command_rows_said`); in the app
/// it is nothing.
#[cfg(test)]
fn note_command_row(ix: usize, verb: &str, words: &str) {
    COMMAND_ROWS.with(|rows| {
        rows.borrow_mut().insert(format!("chat-tool-{ix}"), (verb.to_string(), words.to_string()));
    });
}

/// What the rows of the commands drawn so far on this thread said, by the name of the row: `(verb, words)`.
#[cfg(test)]
pub(super) fn command_rows_said() -> std::collections::BTreeMap<String, (String, String)> {
    COMMAND_ROWS.with(|rows| rows.borrow().clone())
}

/// The runs of colour of one command: where each begins and ends in it, and its colour. Named so that the table of them below is not one very complex type (clippy).
#[cfg(test)]
type RunsOfColour = Vec<(usize, usize, gpui_kit::Hsla)>;

#[cfg(test)]
thread_local! {
    /// The runs of colour that the command of each card was last drawn with, by the name of its words: where each begins and ends in the command, and its colour.
    static COMMAND_RUNS: std::cell::RefCell<std::collections::BTreeMap<String, RunsOfColour>> = const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// What the runs of colour of a card's command were, as the window drew them (`command_runs_drawn`); in the app it is nothing.
#[cfg(test)]
fn note_command_runs(ix: usize, runs: &[(std::ops::Range<usize>, HighlightStyle)]) {
    let runs = runs.iter().filter_map(|(range, style)| style.color.map(|color| (range.start, range.end, color))).collect();
    COMMAND_RUNS.with(|all| {
        all.borrow_mut().insert(format!("chat-raw-words-{ix}"), runs);
    });
}

/// The runs of colour that the commands of the cards drawn so far on this thread were set with, by the name of their words.
#[cfg(test)]
pub(super) fn command_runs_drawn() -> std::collections::BTreeMap<String, Vec<(usize, usize, gpui_kit::Hsla)>> {
    COMMAND_RUNS.with(|runs| runs.borrow().clone())
}

/// A command: its words as code and how long it took. It is one line at rest, with none of what it printed under it, also when
/// it did not go well (Cursor's way: nothing is red, and the row has no word of the code); it opens to the box of `shell_card`: what it printed, scrolled in at most 200 points, and under it, outside
/// the scroll, the code that it ended with as a line of its own (`exit_code`, `exit 101`, in the ink of the rest of it), and the way to all of it where the card holds more.
/// Where the agent said what the command is for (`Tool::purpose`) the row says those words (`Ran Count the lines of the Rust files`, as `chat_tools::purpose_words` reads them) and no longer the command
/// line, and the box holds the command itself, whole, over what it printed.
fn command(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let purposed = tools::purposed(tool, look.state);
    let described = purposed.is_some();
    let said = purposed.unwrap_or_else(|| tools::said(tool, look.state));
    let (line, more) = first(&said.object);
    let lines = lines_of(&tool.details);
    let shown = if more { format!("{line} \u{2026}") } else { line };
    #[cfg(test)]
    note_command_row(look.ix, &said.verb, &shown);
    // A command that only looks is said as what it looks at, as the row of a read or of a search is (a path, or words), and not as a line of the
    // shell; the line itself is the first of its card. The agent's own words are words, in one run, and never code.
    let object = match said.looks {
        _ if described => object_el(&Object::Words(shown), look),
        Some(tools::Looks::Read) => object_el(&object_of(&shown, None), look),
        Some(_) => object_el(&Object::Words(shown), look),
        None => shell_el(&shown, look.mono),
    };
    // What it printed when that was bytes and no text (a program, a picture) is ONE quiet line that says so, with no way to more lines: the lines are boxes and replacement
    // marks that nobody reads, and they stay in the call (`binary_el`). It is read from the lines as they came, which `plain` takes the control marks out of.
    let binary = tools::binary_words(if tool.whole.is_empty() { lines } else { &tool.whole });
    let (kept, left) = counted(tool, lines);
    // The box scrolls what it holds, so it has no count of the lines under its edge: the way to all of the lines is the accent word that the other rows have, where the call holds more than the card shows.
    let all = binary.is_none().then(|| (opens_to_more(lines, &tool.whole, MOST_DETAIL), all_words(kept, left), MOST_DETAIL));
    // The code that it ended with is a line of its own at the foot of its box, under what scrolls, and no word at the end of its row.
    let code = exit_code(&tool.details, look.state);
    let (details, whole) = (plain(lines), plain(&tool.whole));
    let mut chips: Vec<AnyElement> = Vec::new();
    // A command at work may be sent to the background where the agent's steer does that (b1699): the one action of its row.
    if look.state == ToolState::Running {
        chips.extend(command_background::offer(look.ix, look.theme, look.view, cx));
    }
    // A command that the row says in fewer words than it was worded in (its shell and its folder taken away, or what it looks at) opens, even
    // if it printed nothing: the card keeps what ran.
    let raw = said.raw;
    let parts = Parts { verb: said.verb, object, chips, usual: (turn::opens(&tool.details) || code.is_some() || raw.is_some()).then_some(false), line: None };
    let ix = look.ix;
    frame_with(
        look,
        parts,
        |all_open| {
            let source = if all_open && !whole.is_empty() { &whole } else { &details };
            // A command at work has not told its lines of its own yet (they come with its end): its box holds the last that it printed, which its shut row shows under its line (`tail_under`).
            let live = if source.is_empty() { live_lines(look) } else { Vec::new() };
            let source = if live.is_empty() { source } else { &live };
            // What the command printed in colour, read only for a card that is open.
            let ink = inks_of(look, cx);
            let output = (!source.is_empty()).then(|| match &binary {
                Some(words) => binary_line(words.clone(), look),
                None => scrolled(printed(source, if all_open { usize::MAX } else { MOST_DETAIL }, look, &ink), ix, all_open, box_ground(look.theme), look.view, cx),
            });
            // The code is under the box that scrolls and not the last of its lines: a print of more than the 200 points that the box shows would keep it behind its scroll.
            let foot = code.map(|code| {
                let ground = box_ground(look.theme);
                printed_ink(&[Detail::Exit(code)], 1, look.theme, quiet_on(look.theme, ground), ground, None).into_any_element()
            });
            let output = match (output, foot) {
                (Some(lines), Some(foot)) => Some(div().w_full().flex().flex_col().child(lines).child(foot).into_any_element()),
                (lines, foot) => lines.or(foot),
            };
            // The box holds the command, whole, where the row says it in other words than its own (the agent's words, or the shell and the folder taken away); a row that says the line itself has the box of
            // what it printed alone.
            (raw.is_some() || output.is_some()).then(|| shell_card(raw.as_deref(), output, look, cx, true, format!("chat-shell-card-{ix}")))
        },
        all,
        tail_under(look, cx),
        cx,
    )
}

/// How many lines of the command as it was worded its box holds before it says there are more: a script of a hundred lines is not what the card is for, and the row has always said the first line of
/// it. The box shows a script whole to this many lines (a here-doc of ten is read as it was written), then its head and a gap.
pub(super) const MOST_RAW: usize = 24;

/// What the box of a command's card is filled with: the fill of the card that closes an answer (`thread_card::Seat::Turn`), so that the two are one family.
fn box_ground(theme: Theme) -> gpui_kit::Hsla {
    super::thread_card::Seat::Turn.ground(theme)
}

/// The quiet ink of what stands in that box, the `$` and what the command printed: the row's third grey (`thing_ink`), lifted where it would not read on the box.
fn quiet_on(theme: Theme, ground: gpui_kit::Hsla) -> gpui_kit::Hsla {
    legible_on(thing_ink(theme), ground, theme)
}

/// What a command printed, set for its box (`rows::printed_ink`): the lines, in the colours that the command said them in where it did, with the pictures that the call sent under them. The
/// quiet ink is the box's own (`quiet_on`), the same for the `$` above them.
fn printed(lines: &[Detail], most: usize, look: &Look, ink: &[Inked]) -> AnyElement {
    let (theme, ground) = (look.theme, box_ground(look.theme));
    let quiet = quiet_on(theme, ground);
    #[cfg(test)]
    agent_row::note_inks(&format!("chat-raw-output-{}", look.ix), quiet, None);
    let row = Some((look.ix, ink));
    if !pictures::carries(lines) {
        return printed_ink(lines, most.min(MOST_CARD), theme, quiet, ground, row).into_any_element();
    }
    let (addresses, words) = pictures::split_pictures(lines);
    printed_ink(&words, most.min(MOST_CARD), theme, quiet, ground, row)
        .child(pictures::tool_pictures(&addresses, look.ix, look.theme, !words.is_empty(), look.view))
        .into_any_element()
}

/// `binary_el` for the box of a command: the one quiet line that says that bytes were printed and no text, with no well round it. Named `chat-binary-…` as it is there.
fn binary_line(words: String, look: &Look) -> AnyElement {
    let (ix, theme) = (look.ix, look.theme);
    let ground = box_ground(theme);
    named(printed_ink(&[Detail::Output(words)], 1, theme, quiet_on(theme, ground), ground, None), move || format!("chat-binary-{ix}")).into_any_element()
}

/// The three dots at the top right of the box of a command: they open the menu that the right button opens on its row (`row_menu`: `Copy Command` and `Open in Terminal Pane`, which Cursor keeps behind
/// the same dots), where the row has one. None where it has none, so that the dots are never drawn for nothing.
fn menu_button(look: &Look, cx: &App) -> Option<AnyElement> {
    let press = row_menu::of(look.tool, (look.ix, look.root), look.view)?;
    let (ix, theme) = (look.ix, look.theme);
    let dots = icon_button(("chat-raw-more", ix), assets::MORE, theme, cx).on_click(move |event: &ClickEvent, window, cx| press(event.position(), window, cx));
    let dots = div().id(("chat-raw-dots", ix)).flex_none().tooltip(widgets::tip(tr!("More"), None, None, theme)).child(dots);
    Some(named(div().absolute().top(px(S1)).right(px(S1)).child(dots), move || format!("chat-raw-menu-{ix}")).into_any_element())
}

/// The card that a command opens to: ONE box, in the fill, the rim and the corners of the card that closes an answer (`thread_card::Seat::Turn`), whose first lines are the command itself, whole, after a `$`, and
/// under them, from the same left edge, what it printed (`output`, scrolled inside, at most 200 points tall; none where nothing was printed, and the box is the command alone). Where the row says the command
/// line itself (`command` is none) the box is what it printed alone. The `$` is a mark of its own in the quiet ink of the row's words and no part of the text (what is found or copied is the command), and the
/// command is set by the lexer of the shell in the colours of the Thread's code blocks: that palette, fitted to the ground that the box is filled with (`palette_on` on `box_ground`, as `code_palette` is on a
/// block's), so that each hue reads 4.5 to 1 on the box in every scheme. The lexer's classes are few: the names of the programs, the operators and the flags stay in the colour of the text, and its strings,
/// variables, numbers and keywords have the hues. The words wrap at the box's edge: a long command is never cut, and a script of more lines than `MOST_RAW` is cut as the card of a command has always cut it
/// (its head and a gap, or the line that is being written where it is at work). At the top right the three dots open the menu of the row where it has one (`menu_button`; `menu` false draws none). Named `name` (`chat-shell-card-…` for the card of a row, `chat-tail-…` for the preview of a command at work, `tail_under`), its lines
/// `chat-raw-…` (the mark `chat-raw-prompt-…`, the first line's words `chat-raw-words-…`, the dots `chat-raw-menu-…`), none of them `chat-tool-…`, which counts the rows.
fn shell_card(command: Option<&str>, output: Option<AnyElement>, look: &Look, cx: &App, menu: bool, name: String) -> AnyElement {
    let ix = look.ix;
    let theme = look.theme;
    let ground = box_ground(theme);
    let (palette, faint) = (highlight::palette_on(&theme, ground), quiet_on(theme, ground));
    #[cfg(test)]
    {
        agent_row::note_inks(&format!("chat-raw-prompt-{ix}"), faint, None);
        agent_row::note_inks(&format!("chat-raw-words-{ix}"), palette.text, None);
    }
    let has_output = output.is_some();
    let block = command.map(|command| {
        // One lexer goes through the lines that are shown in order, so that a quote that goes on over a line is still one.
        let mut lexer = highlight::Highlighter::new(highlight::Lang::Shell);
        let rows = super::command_follow::rows(command, MOST_RAW, look.state == ToolState::Running);
        let lines = rows.into_iter().map(|row| {
            let (first, words) = match row {
                super::command_follow::Row::Line(at, words) => {
                    let runs: Vec<_> = lexer
                        .line(&words)
                        .iter()
                        .filter(|span| !palette.is_text(span.kind))
                        .map(|span| (span.range.clone(), HighlightStyle { color: Some(palette.color(span.kind)), ..Default::default() }))
                        .collect();
                    #[cfg(test)]
                    if at == 0 {
                        note_command_runs(ix, &runs);
                    }
                    (at == 0, StyledText::new(SharedString::from(words)).with_highlights(runs).into_any_element())
                }
                super::command_follow::Row::Gap => (false, SharedString::from("\u{2026}").into_any_element()),
            };
            // A line that is empty in a script is still a line high.
            let words = div().flex_1().min_w_0().min_h(px(well::line())).text_color(palette.text).child(words);
            let mark = div().w(px(S2)).flex_none().text_color(faint);
            let line = div().w_full().flex().gap(px(S2)).px(px(S3));
            if first {
                line.child(named(mark.child("$"), move || format!("chat-raw-prompt-{ix}"))).child(named(words, move || format!("chat-raw-words-{ix}"))).into_any_element()
            } else {
                line.child(mark).child(words).into_any_element()
            }
        });
        // The words leave room at the right for the dots (Cursor's box does), and the room of a line under them where the output follows.
        named(div().w_full().flex().flex_col().pr(px(MENU_ROOM)).when(has_output, |this| this.pb(px(S2))).children(lines), move || format!("chat-raw-{ix}"))
    });
    let menu = if menu { menu_button(look, cx) } else { None };
    // Where the box is what the command printed alone, its first line is under the dots: the lines leave them their room.
    let output = output.map(|output| if block.is_none() && menu.is_some() { div().w_full().pr(px(MENU_ROOM)).child(output).into_any_element() } else { output });
    let card = super::thread_card::Seat::Turn
        .frame(theme)
        // As wide as the card of changed files that stands in the same column: the body that holds the box leaves `OUTDENT` at each side of it, and both are given back.
        .w_auto()
        .mx(px(-user_box::OUTDENT))
        .p(px(0.0))
        .py(px(S2))
        .relative()
        .font_family(look.mono.clone())
        .text_size(px(code_text_size()))
        .line_height(relative(well::LINE_RATIO))
        .children(block)
        .children(output)
        .children(menu);
    named(card, move || name).into_any_element()
}

/// How much room the words of the command leave at the right of the box, for the three dots: they are 22 points wide and stand 4 from the edge, and a line of words ends well before them.
const MENU_ROOM: f32 = S3 + S3 + S2;

/// The last lines of what a command that is at work has printed, which its row shows under its line while it is shut (`fix186` t3, b765; Cursor's row shows
/// five lines or two thousand characters): a long build is seen to move without a press. What the engine tells while the call is at work is kept where what it
/// printed is kept (`Event::Output`, `Tool::whole`) and goes with the call's end, when the row is one line again, as every row of a call that is over is. A call
/// that has printed nothing yet has none, and a call that is over has none. The tail is the box of the card (`shell_card`) with the lines alone and no dots, under the shut line; where the row opens, the same lines
/// are in its box under the command (`live_lines`) and the tail is gone.
fn tail_under(look: &Look, cx: &App) -> Option<AnyElement> {
    let lines = live_lines(look);
    if lines.is_empty() {
        return None;
    }
    let ix = look.ix;
    // Named `chat-tail-…` and not `chat-tool-…`: what counts the boxes of that prefix counts the rows. It is the box that the card of the row is (`shell_card`) with the lines alone and no dots.
    Some(shell_card(None, Some(printed(&lines, lines.len(), look, &[])), look, cx, false, format!("chat-tail-{ix}")))
}

/// The last lines that a command at work has printed, as the tail of its shut row and its open box show them: none for a call that is over or has printed nothing yet.
fn live_lines(look: &Look) -> Vec<Detail> {
    let tool = look.tool;
    if tool.state != ToolState::Running {
        return Vec::new();
    }
    // What a command at work has printed that is bytes is the one line that says so, as in its card: a build that prints a program is not a tail of boxes.
    match tools::binary_words(&tool.whole) {
        Some(words) => vec![Detail::Output(words)],
        None => chat::tail_of(&plain(&tool.whole)),
    }
}

/// What a box holds of the lines of a call, as tall as its lines and no taller than `SHELL_MOST`: what is more is scrolled until the card is opened to all of its lines. The box keeps its place in the
/// Thread's own state, and the wheel reaches it where the Thread's list cannot move (`nested_scroll`). It is the output of a command in the box of its card (`shell_card`) and the reply of a slash command.
/// The lines that go on past the box's top or its bottom give way to its `ground` over the last 16 points on that side (`open_box::edges`), so that a box that holds back what wrapped lines pushed out of
/// its height is seen to scroll and not to end there.
fn scrolled(well: AnyElement, ix: usize, all_open: bool, ground: gpui_kit::Hsla, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let card = div().id(("tool-out", ix)).w_full().shaped(Form::Card).child(well);
    if all_open {
        return card.into_any_element();
    }
    let card = card.max_h(px(SHELL_MOST)).overflow_y_scroll();
    match view.read_with(cx, |this, _| this.nested.handle(ix)) {
        Ok(handle) => {
            let scroller = nested_scroll::listen(card.track_scroll(&handle).into_any_element(), handle.clone(), view.clone(), format!("chat-tool-out-{ix}"));
            div().relative().w_full().child(scroller).child(open_box::edges(ix, handle, ground, None)).into_any_element()
        }
        Err(_) => card.into_any_element(),
    }
}

// ---- what a slash command replied ----------------------------------------------------------------------------------------------

/// The reply of a slash command (b1813): a card titled with the command (`/context`), set in the font of code, open of itself, with the lines as the reply put them and no
/// markdown in them (a `#` at the start of a line stays a `#`, the columns of a table stand where the reply put them), in the well and the box of a command's lines, which is
/// scrolled past `SHELL_MOST`. It is a row of the list as a tool's is, so the find and the selection read it as one, and a press on its title shuts it. The command is its
/// title and its first word, in the quiet colour of a command; it has no verb, because nothing ran.
fn slash(look: &Look, cx: &App) -> AnyElement {
    // The words of a reply are plain, as a command's are (`plain`), and the bars that omp draws in colours (`/context`) are drawn in them where the log was told them.
    let lines = plain(lines_of(&look.tool.details));
    let ink = inks_of(look, cx);
    let parts = Parts { verb: String::new(), object: shell_el(look.tool.title.trim(), look.mono), chips: Vec::new(), usual: Some(true), line: None };
    let ix = look.ix;
    // A reply is `SHELL_MOST` tall at most, as it was (b1813); the box that scrolls it is what stands at the header's edges.
    frame(look, parts, |all_open| Some(hung(ix, scrolled(well_of_lines(&lines, MOST_CARD, look, None, &ink), ix, all_open, well_ground(look.theme), look.view, cx))), None, cx)
}

// ---- a file read --------------------------------------------------------------------------------------------------------------

/// A read: the file, with its folder said quietly, the lines that were read; it opens to the first lines in the colours of the language.
fn read(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let (verb, said) = tools::words(tool, look.state);
    let lines = lines_of(&tool.details);
    let (printed, _) = tools::printed(lines);
    let mut chips = Vec::new();
    if let Some((from, to)) = tools::range(&printed) {
        chips.push(chip(if from == to { tr_f!("L{from}", from = from) } else { tr_f!("L{from}\u{2013}{to}", from = from, to = to) }, thing_ink(look.theme), Some(look.mono)));
    }
    // A file when the title says one; what is not one (`agent_start docs`) is words, in one run.
    let object = object_el(&object_of(&said, None), look);
    let (kept, left) = counted(tool, lines);
    let all = Some((opens_to_more(lines, &tool.whole, HEAD), all_words(kept, left), HEAD));
    let lang = read_lang(tool);
    // A read of a picture opens to the picture too (`pictures::read_pictures`): the files that its title names by the name of a picture, at most four, drawn only while
    // the row is open.
    let named = pictures::names_in(&tool.title);
    let parts = Parts { verb, object, chips, usual: (turn::opens(&tool.details) || !named.is_empty()).then_some(false), line: None };
    let whole = tool.whole.clone();
    frame(
        look,
        parts,
        |all_open| {
            let source: &[Detail] = if all_open && !whole.is_empty() { &whole } else { lines };
            let words = || lit(source, if all_open { usize::MAX } else { HEAD }, look, lang);
            if named.is_empty() {
                return Some(words());
            }
            let (folder, here) = look
                .view
                .read_with(cx, |this, cx| (this.terminal.read(cx).chat().and_then(|log| log.folder()), this.agent_is_here()))
                .unwrap_or((None, false));
            let thumbs = pictures::read_pictures(&named, look.ix, look.theme, folder.as_deref(), here, !source.is_empty(), look.view);
            Some(div().w_full().flex().flex_col().when(!source.is_empty(), |this| this.child(words())).child(thumbs).into_any_element())
        },
        all,
        cx,
    )
}

// ---- a change -----------------------------------------------------------------------------------------------------------------

/// What the row of a change says it changed when the call changed more than one file: `3 files`. A file that the call names twice is one, and
/// the files that a cut change left out whole (`Detail::Cut`) are counted: the number is of what was changed and not of what the card keeps.
pub(super) fn files_words(lines: &[Detail]) -> Option<String> {
    let named: HashSet<&str> = lines.iter().filter_map(|detail| if let Detail::File(path) = detail { Some(path.as_str()) } else { None }).collect();
    let left_out: usize = lines.iter().map(|detail| if let Detail::Cut { files, .. } = detail { *files } else { 0 }).sum();
    let files = named.len() + left_out;
    (files > 1).then(|| tr_f!("{} files", crate::diff::thousands(files)))
}

/// A change of a file: the file, how many lines it added and took away; it opens to the diff, with the lines that did not change
/// folded. It is shut until it is pressed: a turn that changed ten files is ten lines, not ten diffs. A call that changed several files is
/// one row that says how many (`files_words`) and opens to a diff for each.
fn change(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let (verb, said) = tools::words(tool, look.state);
    let lines = lines_of(&tool.details);
    let edits = lines.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    let path = lines.iter().find_map(|detail| match detail {
        Detail::File(path) => Some(path.clone()),
        _ => None,
    });
    // The file is the path where the title names one or the call is known to touch one; a title that says neither (`Starting first omp
    // agent`) is words, in one run, and has no file to show and no hunk head to put one in. A call that changed several files is `3 files`:
    // the row says what the call did, and not the first of the files; the card that it opens to has a diff for each, headed with its name.
    let shown = match files_words(lines) {
        Some(words) => Object::Words(words),
        None => object_of(&said, path.as_deref()),
    };
    let shown_path = match &shown {
        Object::Path { path, .. } => Some(path.clone()),
        Object::Words(_) => None,
    };
    let object = object_el(&shown, look);
    let mut chips = Vec::new();
    if let Some(counts) = change_counts(lines) {
        chips.push(row_counts(counts, look.theme).into_any_element());
    }
    let cut = if edits { CUT_DIFF } else { MOST_DETAIL };
    let (kept, left) = counted(tool, lines);
    let all = Some((opens_to_more(lines, &tool.whole, cut), all_words(kept, left), cut));
    // An edit is a line (the file, `+18 −3`) that is shut: the diff is one press away and the end-of-turn line is where the changes of the
    // turn are looked at together.
    let parts = Parts { verb, object, chips, usual: turn::opens(&tool.details).then_some(false), line: None };
    let whole = tool.whole.clone();
    let tool_id = tool.id.clone();
    frame(
        look,
        parts,
        |all_open| {
            let source: &[Detail] = if all_open && !whole.is_empty() { &whole } else { lines };
            if edits {
                let hunks = tools::hunks_from_details(shown_path.as_deref(), source);
                if !hunks.is_empty() {
                    return Some(hunk_cards(&tool_id, look.root, &hunks, if all_open { usize::MAX } else { cut }, look, cx));
                }
            }
            Some(lit(source, if all_open { usize::MAX } else { cut }, look, None))
        },
        all,
        cx,
    )
}

fn hunk_cards(
    tool_id: &str,
    root: usize,
    hunks: &[tools::ToolHunk],
    most: usize,
    look: &Look,
    cx: &App,
) -> AnyElement {
    let theme = look.theme;
    let dim = dim(theme);
    let mono = look.mono.clone();
    let id_prefix = if tool_id.is_empty() { look.ix.to_string() } else { tool_id.to_string() };
    let mut remaining = most.min(MOST_CARD);
    // The cards of the hunks are plates of their own: they stand where the card that holds them does, from edge to edge, and not inside the room that it leaves round its words.
    div()
        .flex()
        .flex_col()
        .mx(px(-user_box::OUTDENT))
        .gap(px(S2))
        .children(hunks.iter().map(|hunk| {
            let take = remaining;
            remaining = remaining.saturating_sub(hunk.lines.len());
            let h = hunk.index;
            let state = look.view.read_with(cx, |this, _| this.hunk_state(&id_prefix, h)).unwrap_or_default();
            let (accept_view, reject_view) = (look.view.clone(), look.view.clone());
            let (accept_id, reject_id) = (id_prefix.clone(), id_prefix.clone());
            let (accept_probe, reject_probe) = (id_prefix.clone(), id_prefix.clone());
            // The file is said as the row above the diff says it, from the Thread's folder, and from its end where it is long (b818): the head
            // said the agent's whole path and cut it at its end.
            let (head_front, head_name) = head_parts(&look.folder, hunk.path.as_deref(), hunk.skipped_before, h);
            let (head_probe, front_probe, name_probe) = (id_prefix.clone(), id_prefix.clone(), id_prefix.clone());
            // What came of a hunk is a word with a little of its colour in the well (solid, no tint laid over it). The head is a hair of the text over the well, a tint over the block's one surface and
            // never a grey of its own (it was the pane's own ground in a light look and a darker band in a dark one); in a light look a hairline lies under it as well, as a head that is only a grey step
            // from the well is the one flat strip of the card, and the rows under it are the only part that has a hue.
            let light = theme.appearance == crate::theme::Appearance::Light;
            let well = well_ground(theme);
            let bar_fill = mix(well, theme.text, 0.04);
            let status_badge = match state {
                tools::HunkState::Pending => None,
                tools::HunkState::Accepted => {
                    let ground = mix(bar_fill, theme.ok, 0.16);
                    Some((tr!("Accepted"), legible_on(theme.ok, ground, theme), ground))
                }
                tools::HunkState::Rejected => {
                    let ground = mix(bar_fill, theme.warn, 0.16);
                    Some((tr!("Reverted"), legible_on(theme.warn, ground, theme), ground))
                }
            };
            let accept_active = state == tools::HunkState::Accepted;
            let reject_active = state == tools::HunkState::Rejected;
            let accept_btn = named(
                Button::new(SharedString::from(format!("hunk-accept-{id_prefix}-{h}")))
                    .label(if accept_active { tr!("Accepted") } else { tr!("Accept") })
                    .ghost()
                    .compact()
                    .with_size(Size::XSmall)
                    .h(px(24.0))
                    .px(px(S2))
                    .shaped(Form::Chip)
                    .text_size(px(THREAD_META))
                    .text_color(if accept_active { green(theme) } else { theme.text })
                    .tab_stop(true)
                    .key_context(crate::controls::stop_context(format!("hunk-accept-{id_prefix}-{h}")))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        accept_view.update(cx, |this, cx| this.accept_hunk(accept_id.clone(), h, root, cx)).ok();
                    }),
                move || format!("chat-hunk-accept-{accept_probe}-{h}"),
            );
            let reject_btn = named(
                Button::new(SharedString::from(format!("hunk-reject-{id_prefix}-{h}")))
                    .label(if reject_active { tr!("Reverted") } else { tr!("Reject") })
                    .ghost()
                    .compact()
                    .with_size(Size::XSmall)
                    .h(px(24.0))
                    .px(px(S2))
                    .shaped(Form::Chip)
                    .text_size(px(THREAD_META))
                    .text_color(if reject_active { red(theme) } else { dim })
                    .tab_stop(true)
                    .key_context(crate::controls::stop_context(format!("hunk-reject-{id_prefix}-{h}")))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        reject_view.update(cx, |this, cx| this.reject_hunk(reject_id.clone(), h, root, cx)).ok();
                    }),
                move || format!("chat-hunk-reject-{reject_probe}-{h}"),
            );
            // The buttons keep their own 8 inside their box, so the last word of the head ends 12 from the card's edge, as the words of the Files card's head do.
            let bar = div()
                .w_full()
                .h(px(28.0))
                .pl(px(S3))
                .pr(px(S1))
                .flex()
                .items_center()
                .gap(px(S2))
                // `overflow_hidden` of the card cuts to a rectangle and does not round what is inside, so the band has the card's own top corners or it paints square ones over the arc.
                .shaped_top(Form::Card)
                .bg(bar_fill)
                .relative()
                .text_size(px(THREAD_META))
                .text_color(dim)
                .child(glyph(assets::FILE_CODE, 12.0, dim))
                // The folders of the file give way first, cut at their end; the name of the file and the words after it stay whole while the head has room for them (b899).
                .child(named(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .font_family(mono.clone())
                        .when(!head_front.is_empty(), |this| {
                            this.child(named(div().min_w_0().truncate().child(SharedString::from(head_front)), move || format!("chat-hunk-head-front-{front_probe}-{h}")))
                        })
                        .child(named(div().flex_none().max_w_full().truncate().child(SharedString::from(head_name)), move || format!("chat-hunk-head-name-{name_probe}-{h}"))),
                    move || format!("chat-hunk-head-{head_probe}-{h}"),
                ))
                .child(counts_chip((hunk.added, hunk.removed), theme, &mono))
                .when_some(status_badge, |this, (words, fg, bg)| {
                    this.child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .shaped(Form::Chip)
                            .bg(bg)
                            .text_size(px(THREAD_META))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(fg)
                            .child(words),
                    )
                })
                // The two buttons are one group with no gap of their own: the words at the head's right end stand 16 apart (the head's gap and a button's own 8), the counts from Accept as Accept from Reject.
                .child(div().flex_none().flex().items_center().child(accept_btn).child(reject_btn))
                // The hairline under a light look's head lies over its last point and moves nothing (it is not a border: the head keeps its 28).
                .when(light, |bar| bar.child(div().absolute().left_0().right_0().bottom_0().h(px(1.0)).bg(design::line(&theme, Tone::Sunken))));
            // A change that came with an exact patch has the line of each row beside it (`hunk.starts`); one that came as text has no place in its file and is as it was.
            let body = details_placed(&hunk.lines, take, theme, &mono, None, None, hunk.starts, Some(well_scroll_id(look.ix, 1 + h)));
            div().w_full().relative().flex().flex_col().shaped(Form::Card).overflow_hidden().bg(well).child(bar).child(body).child(rim(theme))
        }))
        .into_any_element()
}

// ---- a search -----------------------------------------------------------------------------------------------------------------

/// A search: what was searched for, as code, and how many places it found; it opens to the places, as chips of `path:line`.
fn search(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let (verb, said) = tools::words(tool, look.state);
    let lines = lines_of(&tool.details);
    let (printed, left) = tools::printed(if tool.whole.is_empty() { lines } else { &tool.whole });
    // The lines of a search of meanings that say a file and a line in front of their words are places too (`search_places`), where they were words.
    let (found, others) = search_places::places_of(&printed);
    let finished = look.state != ToolState::Running;
    let mut chips = Vec::new();
    if finished && look.state != ToolState::Failed {
        let total = found.len() + left;
        chips.push(chip(results_words(total), thing_ink(look.theme), None));
    }
    let object = code_el(&said, look.mono);
    let can_all = found.len() > PLACES;
    let all = Some((can_all, if left > 0 { tr_f!("Show {} of {}", found.len().min(MOST_PLACES), found.len() + left) } else { tr_f!("Show all {}", found.len()) }, PLACES));
    let parts = Parts { verb, object, chips, usual: turn::opens(&tool.details).then_some(false), line: None };
    let (theme, mono) = (look.theme, look.mono.clone());
    frame(
        look,
        parts,
        |all_open| {
            let most = if all_open { MOST_PLACES } else { PLACES };
            let places = div()
                .w_full()
                .flex()
                .flex_wrap()
                .gap(px(S1))
                .children(found.iter().take(most).map(|hit| place_chip(hit, theme, &mono)));
            let words = others.iter().take(3).map(|line| div().w_full().min_w_0().truncate().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(line.clone())));
            let hidden = found.len().saturating_sub(most);
            Some(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(S1))
                    .child(places)
                    .children(words)
                    .when(hidden > 0, |this| this.child(div().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(more_places_words(hidden)))))
                    .into_any_element(),
            )
        },
        all,
        cx,
    )
}

/// A place that a search found, as the rows of the list of files say theirs: the folder quietly, the name, and the line.
fn place_chip(hit: &tools::Hit, theme: Theme, mono: &SharedString) -> Div {
    let (folder, name) = tools::split_path(&hit.path);
    div()
        .flex_none()
        .max_w(px(420.0))
        .h(px(20.0))
        .px(px(S2))
        .flex()
        .items_center()
        .overflow_hidden()
        .shaped(Form::Chip)
        .bg(well_ground(theme))
        .font_family(mono.clone())
        .text_size(px(THREAD_META))
        .when(!folder.is_empty(), |this| this.child(div().min_w_0().truncate().text_color(dim(theme)).child(SharedString::from(folder.to_string()))))
        .child(div().flex_none().text_color(theme.text).child(SharedString::from(name.to_string())))
        .when_some(hit.line, |this, line| this.child(div().flex_none().text_color(dim(theme)).child(SharedString::from(format!(":{line}")))))
}

// ---- a page -------------------------------------------------------------------------------------------------------------------

/// A fetch: the host of the page, and the path quietly; how the server answered and how much came; it opens to what the page is called,
/// its first lines, and a way to open it (in the browser, as every link of the program is).
fn fetch(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let (verb, said) = tools::words(tool, look.state);
    let lines = lines_of(&tool.details);
    let (printed, _) = tools::printed(if tool.whole.is_empty() { lines } else { &tool.whole });
    let page = tools::page(&said, &printed).or_else(|| tools::page(&tool.title, &printed));
    let theme = look.theme;
    let object = match &page {
        Some(page) => div()
            .min_w_0()
            .flex()
            .overflow_hidden()
            .text_size(px(THREAD_ROW))
            .child(div().flex_none().max_w(px(260.0)).truncate().font_weight(FontWeight::MEDIUM).child(SharedString::from(page.host.clone())))
            .child(div().min_w_0().truncate().child(SharedString::from(page.path.clone())))
            .into_any_element(),
        None => code_el(&said, look.mono),
    };
    let mut chips = Vec::new();
    if let Some(status) = page.as_ref().and_then(|page| page.status) {
        chips.push(chip(status.to_string(), if status >= 400 { red(theme) } else { thing_ink(theme) }, Some(look.mono)));
    }
    let bytes: usize = printed.iter().map(|line| line.len() + 1).sum();
    if bytes > 0 && look.state == ToolState::Done {
        chips.push(chip(tools::size_words(bytes), thing_ink(theme), None));
    }
    let (kept, left) = counted(tool, lines);
    let all = Some((opens_to_more(lines, &tool.whole, HEAD), all_words(kept, left), HEAD));
    let parts = Parts { verb, object, chips, usual: (turn::opens(&tool.details) || page.is_some()).then_some(false), line: None };
    let (whole, ix) = (tool.whole.clone(), look.ix);
    frame(
        look,
        parts,
        |all_open| {
            let source: Vec<Detail> = plain(if all_open && !whole.is_empty() { &whole } else { lines });
            let url = page.as_ref().map(|page| page.url.clone());
            let heading = page.as_ref().and_then(|page| page.title.clone());
            let link = url.map(|url| {
                let door = look.view.clone();
                let words = tr_f!("Open {}", url.trim_start_matches("https://").trim_start_matches("http://"));
                // The chip hangs out by its own padding: its words stand on the line of the words above it (a page's title, the header's), and only the pill that the pointer lights is outside it.
                let control = div()
                    .id(("tool-link", ix))
                    .flex_none()
                    .max_w_full()
                    .truncate()
                    .ml(px(-S2))
                    .px(px(S2))
                    .py(px(S1))
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .text_size(px(THREAD_META))
                    // accent: press — the link of a tool to a place
                    .text_color(legible(theme.accent, theme))
                    .hover(|style| style.bg(theme.pill_hover))
                    .child(SharedString::from(words))
                    .on_click(move |_: &ClickEvent, _, cx| view_links::follow(&door, &url, cx));
                named(control, move || format!("chat-tool-link-{ix}"))
            });
            Some(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(S1))
                    .when_some(heading, |this, heading| this.child(div().text_size(px(THREAD_ROW)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(heading))))
                    .child(lit(&source, if all_open { usize::MAX } else { HEAD }, look, None))
                    .children(link)
                    .into_any_element(),
            )
        },
        all,
        cx,
    )
}

// ---- a search of the web ------------------------------------------------------------------------------------------------------

/// A search of the web: `Searched the web` and the query, and how many places it found; it opens to the places, a title and an address for each in the
/// quiet ink (each a link, which opens in the browser as every link of the program does), and to all of them. Where what it printed has no place that can
/// be read (a tool that says only words) the card shows those lines, as the card of a fetch does, and the row claims no count.
fn web_search(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let (verb, said) = tools::words(tool, look.state);
    let lines = lines_of(&tool.details);
    let (printed, _) = tools::printed(if tool.whole.is_empty() { lines } else { &tool.whole });
    let found = tools::web_hits(&printed);
    let mut chips = Vec::new();
    if look.state == ToolState::Done && !found.is_empty() {
        chips.push(chip(results_words(found.len()), thing_ink(look.theme), None));
    }
    let object = object_el(&Object::Words(said), look);
    let all = Some((found.len() > PLACES, tr_f!("Show all {}", found.len()), PLACES));
    let parts = Parts { verb, object, chips, usual: (turn::opens(&tool.details) || !found.is_empty()).then_some(false), line: None };
    let (theme, ix) = (look.theme, look.ix);
    let whole = tool.whole.clone();
    frame(
        look,
        parts,
        |all_open| {
            if found.is_empty() {
                let source: Vec<Detail> = plain(if all_open && !whole.is_empty() { &whole } else { lines });
                return Some(lit(&source, if all_open { usize::MAX } else { HEAD }, look, None));
            }
            let most = if all_open { MOST_PLACES } else { PLACES };
            Some(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .children(found.iter().take(most).enumerate().map(|(at, hit)| web_place(hit, ix, at, theme, look.view)))
                    .when(found.len() > most, |this| this.child(div().px(px(S2)).text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(more_places_words(found.len() - most)))))
                    .into_any_element(),
            )
        },
        all,
        cx,
    )
}

/// A place that a search of the web found: what it is called in the ink of the row and its address after it in the quiet one (the host first, then the
/// rest), both in one line that gives way at its end; a press opens it in the browser.
fn web_place(hit: &tools::WebHit, ix: usize, at: usize, theme: Theme, door: &WeakEntity<ChatView>) -> AnyElement {
    let page = tools::page(&hit.url, &[]);
    let (host, path) = page.as_ref().map_or((hit.url.clone(), String::new()), |page| (page.host.clone(), page.path.clone()));
    let title = if hit.title.is_empty() { host.clone() } else { hit.title.clone() };
    let (url, door) = (hit.url.clone(), door.clone());
    let line = div()
        .id(("web-place", ix.saturating_mul(1000).saturating_add(at)))
        .w_full()
        .min_w_0()
        .min_h(px(TOOL_LINE))
        .line_height(px(TOOL_LINE))
        .px(px(S2))
        .flex()
        .items_center()
        .gap(px(S2))
        .overflow_hidden()
        .shaped(Form::Chip)
        .cursor_pointer()
        .text_size(px(THREAD_ROW))
        .hover(|style| style.bg(theme.pill_hover))
        .child(div().min_w_0().max_w(px(420.0)).truncate().text_color(theme.text).child(SharedString::from(title)))
        .child(div().min_w_0().flex_1().truncate().text_color(dim(theme)).child(SharedString::from(format!("{host}{path}"))))
        .on_click(move |_: &ClickEvent, _, cx| view_links::follow(&door, &url, cx));
    named(line, move || format!("chat-web-place-{ix}-{at}")).into_any_element()
}

// ---- a tool of a server -------------------------------------------------------------------------------------------------------

/// What the row of a call of a tool of a server says, apart from how it is drawn (b799).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ServerRow {
    /// Cursio's own question tool (`mcp::ask::NAME` on the server that Cursio gives a Thread, `mcp_setup::NAME`). The row says what the call IS, a
    /// question put to the person: `Asking you` while the card of the question stands and the call is at work, `Asked you` after it, in the words of the
    /// line that the answered card leaves and of the rows next to it. `names` (the server, the tool and what it was given, which the row used to say
    /// as its words) is the first line of what the row opens to, and is said nowhere else.
    Question { verb: &'static str, names: String },
    /// A call of computer use (`tools::computer_use`, b3377): the row says what the call IS, `Using computer` while it goes and `Used computer` after it, then the name of the tool where it
    /// has one of its own (`screen_click` of Cursio's server; the tool that is the computer itself, `computer`, has none to say after the verb) and what it was given. Where the call carries a
    /// picture its card says what the picture is and where the pointer was (`computer_notes`).
    Computer { verb: &'static str, name: Option<String> },
    /// A tool of any server, and a tool of the name of the question tool on another server too: the tool and the server as two names, as Cursor's line says it (`Ran search_issues in github`;
    /// `chat_tools::server_call_verb` is the verb, which the live line has too).
    Tool { verb: &'static str, server: String, name: String },
    /// A title that names no server.
    Title { verb: &'static str },
}

/// The words of the row of a call of a tool of a server: by its title (`mcp__cursio__ask_user_question` or `Tool: cursio/ask_user_question`), what it
/// was given in a few words and how it stands.
pub(super) fn server_row(title: &str, args: Option<&str>, state: ToolState) -> ServerRow {
    let calling = if state == ToolState::Running { tr!("Calling") } else { tr!("Called") };
    match tools::server_of(title) {
        Some((server, name)) if server == crate::mcp_setup::NAME && name == crate::mcp::ask::NAME => ServerRow::Question {
            verb: if state == ToolState::Running { tr!("Asking") } else { tr!("Asked") },
            names: match args.map(str::trim).filter(|args| !args.is_empty()) {
                Some(args) => format!("{server} {name} {args}"),
                None => format!("{server} {name}"),
            },
        },
        Some((_, name)) if tools::computer_use(title) => ServerRow::Computer {
            verb: if state == ToolState::Running { tr!(tools::USING_COMPUTER) } else { tr!(tools::USED_COMPUTER) },
            name: (!tools::is_the_computer(&name)).then_some(name),
        },
        Some((server, name)) => ServerRow::Tool { verb: tools::server_call_verb(state), server, name },
        None => ServerRow::Title { verb: calling },
    }
}

/// The quiet lines under what a call of computer use carries (b3377): what the picture is, and where the pointer was where the call was given a place. One line each, named for a script
/// (`chat-computer-caption-N`, `chat-computer-position-N`), in the inset of the pictures above them; none where the call carries no picture.
fn computer_notes(look: &Look) -> Option<AnyElement> {
    let (tool, ix, theme) = (look.tool, look.ix, look.theme);
    if !pictures::carries(&tool.details) {
        return None;
    }
    let line = |words: String, name: String| named(div().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(words)), move || name.clone());
    let place = tool.args.as_deref().and_then(tools::pointer_of).map(tools::position_words);
    Some(
        div()
            .w_full()
            .flex()
            .flex_col()
            .px(px(S3))
            .pb(px(S1))
            .child(line(tools::screenshot_caption(tool.args.as_deref()).to_string(), format!("chat-computer-caption-{ix}")))
            .when_some(place, |this, words| this.child(line(words, format!("chat-computer-position-{ix}"))))
            .into_any_element(),
    )
}

/// A call of a tool of a server: the tool and the server as two names (`Ran search_issues in github`), and what it was given in a few words; it opens to what came of it. A call of
/// Cursio's own question tool says `Asking you` and `Asked you` instead (`server_row`), with the names and the words it was given as the first line
/// of what it opens to, and a call of computer use says `Using computer` and `Used computer`, with the picture that it carries and the lines under it.
fn by_server(look: &Look, cx: &App) -> AnyElement {
    let tool = look.tool;
    let lines = lines_of(&tool.details);
    let ix = look.ix;
    // What it was given, after its names, in the size of the line (the quiet ink tells it from them, not a smaller size): the ink of what follows the verb,
    // which the line gives it (`frame`).
    let args = |args: String| named(div().min_w_0().truncate().text_size(px(THREAD_ROW)).child(SharedString::from(args)), move || format!("chat-line-args-{ix}"));
    // The words of what it was given are off the row when the person took them off in the row's menu (`row_menu`: `Hide input`).
    let given = if look.view.read_with(cx, |this, _| this.is_open(&row_menu::input_key(ix), false)).unwrap_or(false) { None } else { tool.args.clone() };
    let row = server_row(&tool.title, tool.args.as_deref(), look.state);
    let names = if let ServerRow::Question { names, .. } = &row { Some(names.clone()) } else { None };
    let computer = matches!(row, ServerRow::Computer { .. });
    let (verb, object) = match row {
        ServerRow::Question { verb, .. } => (
            verb.to_string(),
            named(div().min_w_0().truncate().text_size(px(THREAD_ROW)).child(tr!("you")), move || format!("chat-line-asked-{ix}")).into_any_element(),
        ),
        ServerRow::Computer { verb, name } => (
            verb.to_string(),
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(S1))
                .when_some(name, |this, name| this.child(named(name_el(&name, false, look.mono), move || format!("chat-line-name-{ix}"))))
                .when_some(tool.args.clone(), |this, words| this.child(args(words)))
                .into_any_element(),
        ),
        ServerRow::Tool { verb, server, name } => (
            verb.to_string(),
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(S1))
                .child(named(name_el(&name, true, look.mono), move || format!("chat-line-name-{ix}")))
                .child(div().flex_none().text_size(px(THREAD_ROW)).child(tools::server_call_joint()))
                .child(named(name_el(&server, false, look.mono), move || format!("chat-line-server-{ix}")))
                .when_some(given, |this, words| this.child(args(words)))
                .into_any_element(),
        ),
        ServerRow::Title { verb } => (
            verb.to_string(),
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(S1))
                .child(div().flex_none().text_size(px(THREAD_ROW)).child(SharedString::from(tool.title.clone())))
                .when_some(given, |this, words| this.child(args(words)))
                .into_any_element(),
        ),
    };
    let (kept, left) = counted(tool, lines);
    // A result that is one object or list of JSON is a tree whose entries open (`json_tree`), and is not the lines that it was printed in, so it has no way to more of them.
    let folded = if names.is_none() && !computer { json_tree::value_of(tool) } else { None };
    let all = if folded.is_some() { None } else { Some((opens_to_more(lines, &tool.whole, MOST_DETAIL), all_words(kept, left), MOST_DETAIL)) };
    // A row that says `Asking you` always opens, to the names it hides, also when the call has printed nothing yet.
    let parts = Parts { verb, object, chips: Vec::new(), usual: (names.is_some() || turn::opens(&tool.details)).then_some(false), line: None };
    let whole = tool.whole.clone();
    frame(
        look,
        parts,
        |all_open| {
            if let Some(value) = &folded {
                return Some(json_tree::tree(value, (ix, look.root), look.theme, look.mono, look.view, cx));
            }
            let mut source: Vec<Detail> = plain(if all_open && !whole.is_empty() { &whole } else { lines });
            // The line of names is one more line than the call printed, so the room at rest grows by it and no printed line is lost to it.
            let room = if all_open { usize::MAX } else { MOST_DETAIL + usize::from(names.is_some()) };
            if let Some(names) = &names {
                source.insert(0, Detail::Output(names.clone()));
            }
            let body = lit(&source, room, look, None);
            // A call of computer use that carries a picture says under it what the picture is and where the pointer was (`computer_notes`).
            Some(match computer.then(|| computer_notes(look)).flatten() {
                Some(notes) => div().w_full().flex().flex_col().child(body).child(notes).into_any_element(),
                None => body,
            })
        },
        all,
        cx,
    )
}

// ---- a child agent --------------------------------------------------------------------------------------------------------------

/// The row of a call of the kind `subagent` that does not begin one: a stage that an adapter tells of a child that began already (`Interact with`, `Interrupt`, `Complete subagent NAME`,
/// which `delegation_words` says in plain words), with how it is and how many calls the child made; it opens to the calls of the child. A call that BEGINS a child is a card of its own
/// (`subagent_card`).
fn subagent(look: &Look, depth: usize, cx: &App) -> AnyElement {
    let (tool, ix, theme) = (look.tool, look.ix, look.theme);
    let dim = dim(theme);
    let sub_id = tool.id.rsplit_once(':').map(|(_, sub)| sub).unwrap_or(tool.id.as_str()).to_string();
    let (family, (steps, cut), locally_cancelled, can_stop, can_read, own_card) = look
        .view
        .read_with(cx, |this, cx| {
            let cancelled = this.cancelled_subagents.contains(&sub_id);
            let Some(log) = this.terminal.read(cx).chat() else {
                return (tools::Family::default(), (Vec::new(), None), cancelled, false, None, false);
            };
            // The chip reads a file that the agent keeps of a helper that is over (omp's, or Claude Code's: `Event::ReadsHelpers`), so it needs an agent that has
            // the file, a card with none of those words, and the roster's word for how the helper is: `Some(over)`.
            let can_read = ((log.can_steer_subagents || log.reads_helpers) && !has_words(&log.items, this.tree.steps(ix)))
                .then(|| log.subagents.iter().find(|sub| sub.id == sub_id).is_some_and(|sub| sub.status.is_over()));
            (this.tree.family(&log.items, ix), shown_steps(&log.items, this.tree.steps(ix)), cancelled, log.can_steer_subagents, can_read, log.reads_helpers)
        })
        .unwrap_or_default();
    let eff_state = if locally_cancelled && look.state == ToolState::Running { ToolState::Stopped } else { look.state };
    let failed = eff_state == ToolState::Failed;
    let aborted = locally_cancelled
        || (eff_state == ToolState::Stopped
            && tool.args.as_deref().is_some_and(|args| args == "aborted" || args.starts_with("aborted \u{b7} ")));
    let calls = (family.calls > 0).then(|| tools::calls_words(family.calls));
    // What the row says: what was delegated, and the kind of agent as a chip where it tells something. The quiet line under it does not say the
    // kind again, and a child that failed says why there, in the words that it printed.
    let own = look.view.read_with(cx, |this, cx| this.terminal.read(cx).chat().map(|log| log.author_of(ix).to_string())).ok().flatten().unwrap_or_default();
    let words = delegation_words(&tool.title, tool.agent.as_deref(), look.state, &own);
    let why = failed.then(|| why_of(&tool.details)).flatten();
    let told = [tool.args.clone(), why].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
    let said = turn::status_line(None, eff_state, aborted, calls, family.running, Some(told.as_str()));
    let mut chips: Vec<AnyElement> = Vec::new();
    if let Some(kind) = words.chip.clone() {
        let chip = div().flex_none().px(px(S1)).py(px(1.0)).shaped(Form::Chip).bg(design::hover(&theme, Tone::Raised)).text_size(px(THREAD_META)).text_color(dim).child(SharedString::from(kind));
        chips.push(named(chip, move || format!("chat-subagent-kind-{ix}")).into_any_element());
    }
    // The one thing of the row that is done and not said: a child that runs can be stopped from here, where the agent takes the stop
    // (`Event::Steerable`: the same one as the Cancel of the roster). It stands in the header, where the time is, and not among the words of
    // the quiet line under it.
    if can_stop && eff_state == ToolState::Running && (tool.parent.is_some() || tool.id.contains(':')) {
        let stop_id = sub_id.clone();
        let stop_probe = sub_id.clone();
        let stop_agent = tool.agent.clone().unwrap_or_else(|| "subagent".to_string());
        let stop_view = look.view.clone();
        chips.push(
            named(
                div()
                    .id(("chat-subagent-tree-stop", ix))
                    .px(px(S1))
                    .py(px(1.0))
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .text_size(px(THREAD_ROW))
                    .text_color(dim)
                    .hover(|s| s.bg(theme.pill_hover).text_color(theme.text))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        stop_view.update(cx, |this, cx| this.cancel_subagent(stop_id.clone(), stop_agent.clone(), cx)).ok();
                    })
                    .child(tr!("Stop")),
                move || format!("chat-subagent-tree-stop-{stop_probe}"),
            )
            .into_any_element(),
        );
    }
    // The words of a helper that is over that this window did not hear (it was opened late, or omp told none) are in the agent's file of it: the chip reads them,
    // once, and goes where they stand. It is for a helper that is over, in the card of an agent that has such a file, and not while a read is out. omp's card is
    // a call inside the call that began the helper (`t1:Scout`); Claude Code's is that call itself, which is why an agent that reads its helpers' files (`own_card`)
    // needs no parent or `:` in the id.
    if let Some(told_over) = can_read
        && (told_over || eff_state != ToolState::Running)
        && (own_card || tool.parent.is_some() || tool.id.contains(':'))
    {
        let (read_id, read_card, read_probe, read_view) = (sub_id.clone(), tool.id.clone(), sub_id.clone(), look.view.clone());
        chips.push(
            named(
                div()
                    .id(("chat-subagent-tree-transcript", ix))
                    .px(px(S1))
                    .py(px(1.0))
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .text_size(px(THREAD_ROW))
                    .text_color(dim)
                    .hover(|s| s.bg(theme.pill_hover).text_color(theme.text))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        read_view.update(cx, |this, cx| this.read_helper(read_id.clone(), read_card.clone(), cx)).ok();
                    })
                    .child(tr!("Transcript")),
                move || format!("chat-subagent-transcript-{read_probe}"),
            )
            .into_any_element(),
        );
    }
    // A child at work has its time at the right, from the first second on (the rows of other tools have none: the pill over the field has the
    // time of the turn, but a child is a turn of its own); done or failed it has how long it took, as every row has it (`frame`).
    if look.state == ToolState::Running {
        let took = look.view.read_with(cx, |this, _| this.took.get(&ix).copied()).ok().flatten();
        if let Some(time) = child_time_words(ToolState::Running, took.map(|took| took.how_long())) {
            // It counts in place every second, so its digits are all one width (`motion::tabular`) and the title beside it does not shift as it does.
            let at = div().flex_none().font_features(motion::tabular()).text_size(px(THREAD_ROW)).text_color(thing_ink(theme)).child(SharedString::from(time));
            chips.push(named(at, move || format!("chat-subagent-time-{ix}")).into_any_element());
        }
    }
    // Named by the words that it says, so that a script reads the row (`controls` lists the names).
    let said_name = crate::probe::slug(&format!("{} {}", crate::i18n::source(&words.verb), words.object), || ix.to_string());
    let object = named(
        div()
            .min_w_0()
            .truncate()
            .text_size(px(THREAD_ROW))
            // What it was sent to do is the ink that the line gives to what follows the verb (`frame`), and the red of a failure where it failed.
            .when(failed, |this| this.text_color(red(theme)))
            .child(SharedString::from(words.object.clone())),
        move || format!("chat-subagent-object-{ix}-{said_name}"),
    )
    .into_any_element();
    // What kind of agent, how it ended and how much it did are ONE quiet line of their own (under the title, so that the words of what it
    // was sent to do keep the room of the header in a narrow pane). The verb says that it is at work, and the line does not say it again.
    // The line rolls to a new status (held for 1200 ms, then 300 ms up), so that a child that makes calls in quick turns reads as one line
    // that goes on, and not as words that flicker.
    let line = (!said.is_empty()).then(|| motion::Rolling::new(("chat-subagent-line", ix), said, THREAD_META, dim).into_any_element());
    // What the helper's record says besides that (the step it is at, its model, what it cost, what its context holds, how far it says it is, a retry) is ONE
    // more quiet line under its name, in the same small ink and with only the facts that came: a helper that told none has no line, and a card that is over
    // says what was true of the whole of it (`Glance::facts_words`).
    let facts = look
        .view
        .read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| log.helper_facts(tool, eff_state != ToolState::Running)))
        .ok()
        .flatten()
        .map(|facts| {
            let slug = crate::probe::slug(&facts, || ix.to_string());
            named(
                div().min_w_0().truncate().text_size(px(THREAD_META)).text_color(dim).child(SharedString::from(facts)),
                move || format!("chat-subagent-facts-{ix}-{slug}"),
            )
            .into_any_element()
        });
    let line = match (line, facts) {
        (Some(line), Some(facts)) => Some(div().min_w_0().flex().flex_col().child(line).child(facts).into_any_element()),
        (line, facts) => line.or(facts),
    };
    let (view, mono, root) = (look.view.clone(), look.mono.clone(), look.root);
    let lines = lines_of(&tool.details).to_vec();
    let has_body = !steps.is_empty() || !lines.is_empty() || family.calls > 0 || look.state == ToolState::Running;
    let parts = Parts { verb: words.verb.clone(), object, chips, usual: has_body.then_some(false), line };
    frame(
        look,
        parts,
        |_| steps_body(&steps, cut, &lines, &family, look.state, root, depth, theme, &mono, &view, cx),
        None,
        cx,
    )
}

/// The body of the card of a helper: the calls of the helper as they came, each as its row, in a little under the call, what it said where it came, the line that
/// counts the calls that are left out, and what the call itself printed. `steps` and `cut` are `shown_steps` of it, `family` its count of calls, `state` how it
/// stands, `root` the row of the list that is measured again when something in it opens, and `depth` how deep this card is among the others.
#[allow(clippy::too_many_arguments)]
pub(super) fn steps_body(steps: &[usize], cut: Option<usize>, lines: &[Detail], family: &tools::Family, state: ToolState, root: usize, depth: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> Option<AnyElement> {
    let dim = dim(theme);
    // The calls of the child, as they came, each as its row, in a little under the call.
    let mut drawn_calls = 0usize;
    let mut rows: Vec<AnyElement> = steps
        .iter()
        .filter_map(|at| {
            let child = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| match log.items.get(*at) {
                Some(Item::Tool(child)) => Some(child.clone()),
                _ => None,
            })).ok().flatten()?;
            // What the helper itself said is a row of words, and no call of it.
            if tools::is_words(&child.kind) {
                return helper_words(&child, *at, theme);
            }
            drawn_calls += 1;
            Some(match depth < tools::DEPTH {
                true => row(&child, (*at, root, depth + 1), theme, mono, view, cx).unwrap_or_else(|| super::tool_row(&child, *at, root, theme, mono, view, cx)),
                false => super::tool_row(&child, *at, root, theme, mono, view, cx),
            })
        })
        .collect();
    let more = family.calls.saturating_sub(drawn_calls);
    let waiting = rows.is_empty() && state == ToolState::Running;
    // The line that counts the calls that are left out stands where the first of them would have: the last words of a helper that made many
    // calls stay below it, in the order that they came.
    let more_line = |more: usize| {
        div().px(px(S2)).text_size(px(THREAD_META)).text_color(dim).child(SharedString::from(more_calls_words(more))).into_any_element()
    };
    let mut more_at_end = more > 0;
    if more > 0
        && let Some(place) = cut
    {
        rows.insert(place.min(rows.len()), more_line(more));
        more_at_end = false;
    }
    Some(
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(S1))
            .ml(px(S3))
            .pl(px(S2))
            .when(waiting, |this| this.child(div().px(px(S2)).text_size(px(THREAD_META)).text_color(dim).child(tr!("Working\u{2026}"))))
            .children(rows)
            .when(more_at_end, |this| this.child(more_line(more)))
            .children((!lines.is_empty()).then(|| div().w_full().child(details_lit(&plain(lines), MOST_DETAIL, theme, mono, None)).into_any_element()))
            .into_any_element(),
    )
}

/// The steps of the card of a helper that are drawn, and where the line that counts the calls left out stands among them: the first `MOST_STEPS` calls as
/// before, and every row of what the helper said where it came, so that the last words of a helper that made more calls than that are not lost behind that
/// line. A row that holds nothing (the bound on a helper's words emptied it) has no place in the card.
pub(super) fn shown_steps(items: &[Item], steps: &[usize]) -> (Vec<usize>, Option<usize>) {
    let mut shown = Vec::with_capacity(steps.len().min(MOST_STEPS * 2));
    let (mut calls, mut cut) = (0, None);
    let last_words = steps.iter().rposition(|at| matches!(items.get(*at), Some(Item::Tool(tool)) if tools::is_words(&tool.kind)));
    for (place, at) in steps.iter().enumerate() {
        let Some(Item::Tool(tool)) = items.get(*at) else { continue };
        if tools::is_words(&tool.kind) {
            // A line that says that a read failed is the last word on it only until another words row comes after it: the next press, or the words.
            let superseded = tool.kind == tools::HELPER_READ && tool.state == ToolState::Failed && last_words.is_some_and(|last| last > place);
            if (reading_now(tool) || !tool.details.is_empty()) && !superseded {
                shown.push(*at);
            }
        } else if calls < MOST_STEPS {
            calls += 1;
            shown.push(*at);
        } else if cut.is_none() {
            cut = Some(shown.len());
        }
    }
    (shown, cut)
}

/// Whether this is the line that says that the file of a helper is being read: a read that was asked for and that omp has not answered.
fn reading_now(tool: &Tool) -> bool {
    tool.kind == tools::HELPER_READ && tool.state == ToolState::Running
}

/// Whether the card of a helper has words that its Thread holds: a row of what it said, thought or was told, or of a read that found nothing, which is the last
/// word on its file. A read that is out (its row has not ended) is no words yet, and a read that failed is none; the chip `Transcript` is for a card that has none.
/// A read that is out hides the chip all the same, so that a second press would not ask twice.
pub(super) fn has_words(items: &[Item], steps: &[usize]) -> bool {
    steps.iter().any(|at| match items.get(*at) {
        Some(Item::Tool(tool)) if tools::is_words(&tool.kind) => match (tool.kind.as_str(), tool.state) {
            (tools::HELPER_READ, ToolState::Running) => true,
            (tools::HELPER_READ, ToolState::Failed) => false,
            _ => !tool.details.is_empty(),
        },
        _ => false,
    })
}

/// The row of the words of a helper where they came in its card: what it said in the ink of a row, what it thought and what its card was told about it in
/// the quiet ink, a line for each paragraph (`tools::paragraphs`). It has no icon and no title, it is not pressed, and it is named for a script.
fn helper_words(tool: &Tool, at: usize, theme: Theme) -> Option<AnyElement> {
    // A read that goes on says so; a row that has ended with nothing in it has nothing to say.
    let paragraphs = if reading_now(tool) { vec![tr!("Reading\u{2026}").to_string()] } else { tools::paragraphs(&tool.details) };
    if paragraphs.is_empty() {
        return None;
    }
    let ink = match (tool.kind.as_str(), tool.state) {
        (_, ToolState::Failed) => red(theme),
        (tools::HELPER_TEXT, _) => theme.text,
        _ => dim(theme),
    };
    Some(
        named(
            div()
                .w_full()
                .px(px(S2))
                .flex()
                .flex_col()
                .gap(px(S1))
                .text_size(px(THREAD_ROW))
                .line_height(px(TOOL_LINE))
                .text_color(ink)
                .children(paragraphs.into_iter().map(|text| div().w_full().child(SharedString::from(text)))),
            move || format!("chat-helper-words-{at}"),
        )
        .into_any_element(),
    )
}

/// What the header of the row of a child agent says in words: the verb, what it was sent to do, and the kind of agent where that tells
/// something that the words do not.
#[derive(Debug, PartialEq)]
struct Words {
    verb: String,
    object: String,
    chip: Option<String>,
}

/// Whether a name tells which agent it is: it is not empty, and it is not the name of the agent of the chat itself (Codex's child is
/// called `codex`), nor the name of the tool that starts a child, which is what every child is.
pub(super) fn tells(name: &str, own: &str) -> bool {
    let name = name.trim();
    !name.is_empty() && !name.eq_ignore_ascii_case(own.trim()) && !["task", "agent", "subagent"].iter().any(|plain| name.eq_ignore_ascii_case(plain))
}

/// Whether a title is only the name of the tool that starts a child (`Task`, `Agent`, `spawnAgent`, `Task (explore)`), which is what an agent
/// calls the call before it has said what it is for: it says nothing of what was delegated.
fn names_a_tool(title: &str) -> bool {
    let word = title.trim().to_ascii_lowercase();
    word.is_empty()
        || word == "tool call"
        || ["task", "agent", "subagent", "sub_agent", "spawn_agent", "spawnagent", "delegate"].contains(&word.as_str())
        || (word.starts_with("task (") && word.ends_with(')'))
}

/// The words of the row of a child agent for `title` (what the call is called: the line of what it was sent to do, or the name of the
/// tool where it was told nothing, or the title of one of Codex's lifecycle calls), the `agent` that the call says it starts or is (a kind
/// such as `Explore`, or the name of the child), the `state` it is in, and `own`, the name of the agent of the chat.
///
/// A delegation says what was delegated, with the kind of agent as a chip where that tells something. A lifecycle call of Codex's adapter
/// (`Start`, `Interact with`, `Interrupt`, `Complete subagent NAME`) is not a delegation: the call that began the child said what it was
/// for, and this is a stage that the child has come to, so it is said as that, in plain words, and not as the adapter titled it.
fn delegation_words(title: &str, agent: Option<&str>, state: ToolState, own: &str) -> Words {
    use crate::acp::Stage;
    let running = state == ToolState::Running;
    if let Some((stage, name)) = crate::acp::stage_of(title) {
        let verb = match (stage, running) {
            (Stage::Started, true) => tr!("Starting"),
            (Stage::Started, false) => tr!("Started"),
            (Stage::Interacted, true) => tr!("Messaging"),
            (Stage::Interacted, false) => tr!("Messaged"),
            (Stage::Interrupted, true) => tr!("Interrupting"),
            (Stage::Interrupted, false) => tr!("Interrupted"),
            (Stage::Completed, true) => tr!("Finishing"),
            (Stage::Completed, false) => tr!("Finished"),
        };
        let object = match (tells(name, own), stage) {
            (true, _) => tr_f!("subagent {name}", name = name.trim()),
            (false, Stage::Started) => tr!("a subagent").to_string(),
            (false, _) => tr!("the subagent").to_string(),
        };
        return Words { verb: verb.to_string(), object, chip: None };
    }
    let object = if names_a_tool(title) { tr!("a subagent").to_string() } else { title.trim().to_string() };
    let chip = agent.map(str::trim).filter(|kind| tells(kind, own) && !object.to_lowercase().contains(&kind.to_lowercase())).map(str::to_string);
    Words { verb: if running { tr!("Delegating") } else { tr!("Delegated") }.to_string(), object, chip }
}

/// What a row of a child agent has at its right: how long it has been at work once that is worth saying (a clock that reads 0 s at every
/// start is noise), and the rest as any row has it (`time_words`).
fn child_time_words(state: ToolState, took: Option<Duration>) -> Option<String> {
    match state {
        ToolState::Running => took.filter(|took| *took >= FAST).map(crate::elapsed::took),
        _ => time_words(state, took),
    }
}

/// Whether a call began a helper of the agent's own: of the kind that says so, and not one of the stages that the adapter of Codex tells of a helper that began already
/// (`Interact with subagent X`, `Complete subagent X`: those are what the helper came to, and not a helper).
pub(super) fn begins_a_helper(tool: &Tool) -> bool {
    use crate::acp::Stage;
    tool.kind == tools::SUBAGENT && matches!(crate::acp::stage_of(&tool.title), None | Some((Stage::Started, _)))
}

/// Whether the call is a stage that Codex's adapter tells of a child (`Start subagent NAME`) and the tree made it a step of the call that spawned the child: the card of that
/// call says how the child stands, and the stage is a row that the card opens to.
fn is_a_stage_of_a_card(tool: &Tool, ix: usize, view: &WeakEntity<ChatView>, cx: &App) -> bool {
    crate::acp::stage_of(&tool.title).is_some() && view.read_with(cx, |this, _| this.tree.parent(ix).is_some()).unwrap_or(false)
}

/// What a stage of a child that Codex's adapter tells says as the line of what the child does now (`Starting subagent Ada`), in the Thread of the agent `own`; none for a call that
/// is no stage.
pub(super) fn stage_line(tool: &Tool, own: &str) -> Option<String> {
    crate::acp::stage_of(&tool.title)?;
    let words = delegation_words(&tool.title, tool.agent.as_deref(), tool.state, own);
    Some(format!("{} {}", words.verb, words.object))
}

/// What a helper was sent to do, as its call says it: the words that follow `Delegated` in its row. None where the call is only the name of the tool that starts a helper
/// (`Task`), or a stage that the adapter of Codex tells.
pub(super) fn delegated_title(title: &str) -> Option<String> {
    (crate::acp::stage_of(title).is_none() && !names_a_tool(title)).then(|| title.trim().to_string())
}

/// Why a child failed, in a line: the first line of what it printed, cut to what a row can say.
pub(super) fn why_of(details: &[Detail]) -> Option<String> {
    const MOST: usize = 99;
    let first = details.iter().find_map(|detail| match detail {
        Detail::Output(text) => text.lines().map(|line| tools::strip_ansi(line).trim().to_string()).find(|line| !line.is_empty()),
        _ => None,
    })?;
    Some(if first.chars().count() > MOST { format!("{}\u{2026}", crate::graphemes::head(&first, MOST)) } else { first })
}

// ---- the strip over the field ----------------------------------------------------------------------------------------------------

/// The goal of the agent, the first line of the strip over the field (`chat-goal-line`): its state, what it is, what it has cost so far,
/// and the ways to pause or resume it and to clear it. It is a line of the strip and has no card of its own.
pub(super) fn goal_row(words: &strip::GoalWords, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>) -> AnyElement {
    use strip::{GoalTone, GoalWay};

    let dim = dim(theme);
    // A goal that is put aside is of the colour of what waits, as a pane that waits for the person is: no colour of its own, and no accent.
    let (mark, head) = match words.tone {
        GoalTone::Active => (theme.text_dim, theme.text),
        GoalTone::Paused => (theme.waiting, legible(theme.waiting, theme)),
        GoalTone::Done => (theme.done, theme.text),
    };
    let button = |way: GoalWay| -> AnyElement {
        let (id, probe, label, op) = match way {
            GoalWay::Pause => ("chat-goal-pause-btn", "chat-goal-pause", tr!("Pause"), "pause"),
            GoalWay::Resume => ("chat-goal-resume-btn", "chat-goal-resume", tr!("Resume"), "resume"),
            GoalWay::Clear => ("chat-goal-clear-btn", "chat-goal-clear", tr!("Clear"), "drop"),
        };
        let view = view.clone();
        let button = div()
            .id(id)
            .flex_none()
            .px(px(S1))
            .py(px(1.0))
            .shaped(Form::Chip)
            .cursor_pointer()
            .text_color(match way {
                GoalWay::Resume => theme.text,
                GoalWay::Pause => dim,
                GoalWay::Clear => theme.text_faint,
            })
            .when(way == GoalWay::Resume, |this| this.font_weight(FontWeight::MEDIUM))
            .hover(|style| style.bg(theme.pill_hover).text_color(theme.text))
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.goal_op(op, None, cx)).ok();
            })
            .child(label);
        named(button, move || probe.to_string()).into_any_element()
    };
    // `Edit` stands before the buttons of a goal that can be written again: the field takes its objective and a banner says that it is being changed (`edit_session.rs`).
    let edit = words.editable.then(|| {
        let view = view.clone();
        let button = div()
            .id("chat-goal-edit-btn")
            .flex_none()
            .px(px(S1))
            .py(px(1.0))
            .shaped(Form::Chip)
            .cursor_pointer()
            .text_color(dim)
            .hover(|style| style.bg(theme.pill_hover).text_color(theme.text))
            .on_click(move |_: &ClickEvent, window, cx| {
                view.update(cx, |this, cx| this.begin_goal_edit(window, cx)).ok();
            })
            .child(tr!("Edit"));
        named(button, || "chat-goal-edit".to_string()).into_any_element()
    });
    // What the goal is matters more than what is spent of it, and nothing is ever cut to a piece that reads as something else (a budget
    // of `12` for `12.4k / 50k`): where the pane has no room for the whole of the budget it goes under the objective with the ways, and
    // the line has two rows. The objective keeps a few words on the first row (`min_w`), and the ways stay together at the right.
    // A row of the card that holds it (`thread_card`): its height, the room at its sides, the size of its words and the box of its mark are the rows'.
    let line = div()
        .w_full()
        .min_w_0()
        .min_h(px(thread_card::ROW))
        .px(px(thread_card::SIDE))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(thread_card::GAP))
        .gap_y(px(S1))
        .text_size(px(thread_card::NAME))
        .line_height(px(thread_card::LINE))
        .child(div().flex_none().w(px(thread_card::SIGN)).h(px(thread_card::LINE)).flex().items_center().justify_center().child(glyph(assets::ZAP, 12.0, mark)))
        .child(div().flex_none().font_weight(FontWeight::MEDIUM).text_color(head).child(SharedString::from(words.head.clone())))
        .child(div().flex_1().min_w(px(110.0)).truncate().text_color(dim).child(SharedString::from(words.objective.clone())))
        .when_some(words.budget.clone(), |this, budget| {
            this.child(
                div().flex_none().whitespace_nowrap().text_size(px(thread_card::FIGURE)).font_family(mono.clone()).text_color(theme.text_faint).child(SharedString::from(budget)),
            )
        })
        .child(div().flex().flex_none().items_center().gap(px(S1)).ml_auto().text_size(px(thread_card::FIGURE)).children(edit).children(words.ways.iter().map(|way| button(*way))));
    named(line, || "chat-goal-line".to_string()).into_any_element()
}

/// What the strip holds of the plan that is at work.
pub(super) struct PlanParts<'a> {
    pub(super) strip: &'a tools::Strip,
    pub(super) steps: &'a [Step],
    /// The agent's list of to-dos where it says more than the steps (`strip::todos_at`): the open strip lists its phases and not the steps.
    pub(super) phases: Option<&'a [crate::acp::plan::Phase]>,
    pub(super) open: bool,
    /// The steps, by their place, that say what the Thread's find looks for: their rows are lit (`step_row`, b3569).
    pub(super) lit: &'a [usize],
    /// The step, by its place, that the walk of the find is on (one of `lit`): its row has the ring that the row of the Thread that is looked at has, and the window of a long plan shows it (b3571).
    pub(super) walk: Option<usize>,
}

/// The plan at work as the parts of the card: in the head how far it has come and which step is at work (the ring, `3 of 7 Steps`, what is blocked and the step at work), with a
/// thin line of how far; when it is open, the steps (done, at work, still to take: a row of the card each) or, where the list says more than the steps, its phases, and in the
/// foot the way to the plan in the Thread.
fn plan_lines(card: thread_card::ThreadCard, plan: PlanParts<'_>, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>) -> thread_card::ThreadCard {
    use thread_card::{Foot, Head};

    let PlanParts { strip, steps, phases, open, lit, walk } = plan;
    let percent = (strip.done * 100 / strip.of.max(1)) as u32;
    let item = strip.item;
    let toggle = view.clone();
    let reveal = view.clone();
    // What is blocked is said in the head as well as in the list, as the drawer says it: a list that is shut must not hide it.
    let blocked = phases.map_or(0, |phases| crate::acp::plan::tally(phases).blocked);
    // The head names the plan and the step at work; how far it has come is the ring, the line under the head and the chip under the card (`Plan 1/3`), so it is not said a fourth time.
    let mut head = Head::new(("plan", 0), tr!("Plan"))
        .sign(widgets::ring(percent, 14.0, if blocked > 0 { theme.warn } else { theme.text_dim }))
        .press(
            move |_: &ClickEvent, _, cx| {
                toggle.update(cx, |this, cx| this.toggle_strip(cx)).ok();
            },
            widgets::tip(tr!("Plan"), None, crate::keymap::live::mac_only("\u{2325}\u{2318}P").map(str::to_string), theme),
        )
        .actions([glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_UP }, 12.0, theme.text_faint).into_any_element()])
        .mark("plan-toggle");
    if blocked > 0 {
        head = head.chip(blocked_chip(blocked, theme));
    }
    if let Some(doing) = strip.doing.clone() {
        head = head.note(format!("\u{b7} {doing}"));
    }
    let line = div()
        .w_full()
        .h(px(2.0))
        .bg(theme.card_border)
        .child(div().h_full().w(relative(strip.done as f32 / strip.of.max(1) as f32)).bg(theme.text_dim));
    let card = card.head(head).parts([line]);
    if !open {
        return card;
    }
    let list = div()
        .id("plan-steps")
        .w_full()
        .max_h(px(220.0))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        // The phases are lists of their own, which keep their room; the steps are rows of the card and have it in themselves.
        .when(phases.is_some(), |this| this.gap(px(S2)).px(px(thread_card::SIDE)).py(px(S2)));
    // Known by name, so that a script reads what the open strip lists.
    let list = named(list, || "plan-steps".to_string());
    // A plan of many steps is shown through a window of three round the one at work (`plan_window`), in a box that is as high at every step; a short one lists them all.
    let long = phases.is_none() && steps.len() > plan_window::ALL_UP_TO;
    // The lights of the last frame are taken off before the rows that are lit now are drawn: a step that is no longer lit, or is no longer shown, leaves none behind.
    forget_named("plan-step-lit-");
    forget_named("plan-step-hit-");
    let list: AnyElement = match phases {
        Some(phases) => list.children(phase_rows(phases, theme, mono)).into_any_element(),
        None if long => plan_window::element(steps, theme, lit, walk),
        None => list.children(steps.iter().enumerate().map(|(at, step)| step_row(at, step, theme, light_of(lit, walk, at)))).into_any_element(),
    };
    // accent: press — the word button that goes to the plan in the Thread
    let to_plan = thread_card::action(("plan-reveal", 0), "plan-reveal", tr!("Go to the plan in the Thread"), legible(theme.accent, theme)).on_click(move |_: &ClickEvent, _, cx| {
        reveal.update(cx, |this, cx| this.reveal(item, cx)).ok();
    });
    card.parts([list]).foot(Foot::new().actions([to_plan.into_any_element()]))
}

/// The card of the chip `Plan` (build125; it was the strip docked over the field): one card, as wide as the card of the field, with the goal of the agent
/// first, when it has one, and the plan under it, when one is at work. Each is the card alone when the other is not there: a goal outlasts the plan of a
/// turn, and a plan needs no goal. The card in the Thread is where the plan is looked at; this is only so that the plan is not lost when that card is
/// scrolled away. It is the Thread's one card on the field's seat (`thread_card::ThreadCard`), as the card of the queue is: the same frame, head and rows.
pub(super) fn plan_strip(goal: Option<AnyElement>, plan: Option<PlanParts<'_>>, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>) -> AnyElement {
    use thread_card::{Seat, ThreadCard};

    let card = ThreadCard::new(Seat::Field, theme).named("plan-strip").parts(goal);
    match plan {
        Some(plan) => plan_lines(card, plan, theme, mono, view),
        None => card,
    }
    .element()
}

/// How the step `at` of the plan stands to the find: lit where it says what the bar looks for, and the one that is looked at where the walk is on it.
fn light_of(lit: &[usize], walk: Option<usize>, at: usize) -> Option<find::Hit> {
    if !lit.contains(&at) {
        return None;
    }
    Some(if walk == Some(at) { find::Hit::Current } else { find::Hit::Other })
}

/// A step of the plan as a row of the card: its mark, its words (quiet but for the one at work), known as `plan-step-N` to a script. Where the step says what the Thread's find looks for (`lit`),
/// the row has the faint wash that the rows of the conversation have for it (`rows::find_light`, which lies over the row and takes no room and no click), known as `plan-step-lit-N`; the one that
/// the walk is on has the ring of the row that is looked at too, known as `plan-step-hit-N`.
fn step_row(at: usize, step: &Step, theme: Theme, lit: Option<find::Hit>) -> AnyElement {
    use thread_card::{Row, Seat};

    let state = match step.status {
        StepStatus::Done => State::Done,
        StepStatus::Doing => State::Doing,
        StepStatus::Pending => State::Pending,
    };
    let mark = state_mark(state, theme, format!("plan-step-mark-{at}-{}", state.word()));
    let row = Row::new(("plan-step", at)).sign(mark).name(step.what.clone()).wraps().mark(format!("plan-step-{at}"));
    let row = match step.status {
        StepStatus::Doing => row.medium(),
        StepStatus::Done | StepStatus::Pending => row.quiet(),
    }
    .element(Seat::Field, theme, false);
    let Some(hit) = lit else { return row };
    let light = rows::find_light_as(hit, 0.0, theme, move || format!("plan-step-hit-{at}"));
    named(div().relative().w_full().child(row).child(light), move || format!("plan-step-lit-{at}")).into_any_element()
}

/// What a step of the plan or a to-do of a list is at, as its mark says it: ONE set of marks for the rows of the plan's card and the rows of the to-dos' drawer
/// (b2056). The drawer drew `[x] [>] [!] [-] [ ]` as text where the card drew a check, a spinner and a ring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Done,
    Doing,
    Blocked,
    Dropped,
    Pending,
}

impl State {
    /// The word that a script knows the mark by: the end of its name.
    fn word(self) -> &'static str {
        match self {
            State::Done => "done",
            State::Doing => "doing",
            State::Blocked => "blocked",
            State::Dropped => "dropped",
            State::Pending => "pending",
        }
    }
}

/// The mark of a state in a box of the icons' size (`thread_card::SIGN`), known as `name`: a check, a spinner (a dot where nothing moves), the warning's mark, a dash,
/// a ring. Every one is the same box, so the words of the rows that have them begin on one line whatever state a row is in.
fn state_mark(state: State, theme: Theme, name: String) -> AnyElement {
    let mark: AnyElement = match state {
        State::Done => glyph(assets::CHECK, 12.0, legible(theme.ok, theme)).into_any_element(),
        State::Doing => widgets::spinner(crate::controls::ICON_SMALL, theme.working(), SharedString::from(format!("{name}-spin"))),
        State::Blocked => glyph(assets::ALERT, 12.0, legible(theme.warn, theme)).into_any_element(),
        State::Dropped => glyph(assets::MINUS, 12.0, theme.text_faint).into_any_element(),
        State::Pending => div().size(px(7.0)).shaped(Form::Round).border_1().border_color(theme.text_faint).into_any_element(),
    };
    named(div().flex_none().size(px(thread_card::SIGN)).flex().items_center().justify_center().child(mark), move || name).into_any_element()
}

/// The two pieces of the head of a phase of to-dos: its name, at the left, and how many of its tasks are over, at the right in the monospace.
pub(super) fn phase_head_words(name: &str, done: usize, total: usize) -> (String, String) {
    (name.to_string(), format!("{done}/{total}"))
}

/// The words of the badge of a task that waits for something, and none for a task that is not at that. A badge is for what the head's chip and its ring count too
/// (`plan::tally`), which is the status `Blocked` and nothing else: a task that is done and still carries the words of what it once waited for is not blocked.
pub(super) fn blocker_words(status: crate::acp::plan::TodoStatus, blocker: Option<&str>) -> Option<String> {
    let blocked = status == crate::acp::plan::TodoStatus::Blocked;
    blocked.then(|| match blocker.filter(|s| !s.trim().is_empty()) {
        Some(b) => tr_f!("blocked: {b}", b = b),
        None => tr!("blocked").to_string(),
    })
}

/// The phases of a list of to-dos as rows: a head for each phase (its name and how many of its tasks are over) and a row for each task, with its
/// mark, a badge for what blocks it, its notes and its details. The drawer at the top of the thread and the open strip over the field draw
/// the same rows, and `strip::todos_at` says which of the two has the list: it is drawn once.
fn phase_rows(phases: &[crate::acp::plan::Phase], theme: Theme, mono: &SharedString) -> Vec<AnyElement> {
    use crate::acp::plan::TodoStatus;

    let dim = dim(theme);
    let mono_font = mono.clone();
    phases
        .iter()
        .enumerate()
        .map(|(p_ix, phase)| {
            let p_done = phase
                .tasks
                .iter()
                .filter(|t| matches!(t.status, TodoStatus::Completed | TodoStatus::Abandoned))
                .count();
            let p_total = phase.tasks.len();
            let (head_name, head_count) = phase_head_words(&phase.name, p_done, p_total);
            let mono_phase = mono_font.clone();
            let phase_head = named(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(S2))
                    .text_size(px(META))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(div().min_w_0().truncate().child(SharedString::from(head_name)))
                    .child(div().flex_none().font_family(mono_phase).text_color(dim).child(SharedString::from(head_count))),
                move || format!("chat-todo-phase-{p_ix}"),
            );
            let tasks = phase.tasks.iter().enumerate().map(move |(t_ix, task)| {
                let (state, text_color) = match task.status {
                    TodoStatus::Completed => (State::Done, dim),
                    TodoStatus::InProgress => (State::Doing, theme.text),
                    TodoStatus::Blocked => (State::Blocked, theme.text),
                    TodoStatus::Abandoned => (State::Dropped, theme.text_faint),
                    TodoStatus::Pending => (State::Pending, dim),
                };
                // The same marks as the card of the plan draws, each in a box of the icons' size, so the words of the tasks begin on one line.
                let mark = state_mark(state, theme, format!("chat-todo-mark-{p_ix}-{t_ix}-{}", state.word()));
                let blocker_badge = blocker_words(task.status, task.blocker.as_deref()).map(|label| {
                    let warn_fg = legible(theme.warn, theme);
                    div()
                        .flex_none()
                        .px(px(S1 + 2.0))
                        .py(px(1.0))
                        .shaped(Form::Chip)
                        .bg(mix(card_ground(theme), theme.danger, 0.16))
                        .text_size(px(META))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(warn_fg)
                        .child(SharedString::from(label))
                });
                let notes = task.notes.iter().map(|note| {
                    div()
                        .pl(px(26.0))
                        .text_size(px(META))
                        .text_color(dim)
                        .child(SharedString::from(tr_f!("note: {note}", note = note)))
                });
                let detail = task.details.as_ref().filter(|d| !d.trim().is_empty()).map(|d| {
                    div()
                        .pl(px(26.0))
                        .text_size(px(META))
                        .text_color(theme.text_faint)
                        .child(SharedString::from(d.clone()))
                });
                let row = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(S2))
                            .text_size(px(ROW))
                            .text_color(text_color)
                            .when(matches!(task.status, TodoStatus::InProgress | TodoStatus::Blocked), |s| s.font_weight(FontWeight::MEDIUM))
                            .child(mark)
                            .child(div().flex_1().min_w_0().truncate().child(SharedString::from(task.content.clone())))
                            .children(blocker_badge),
                    )
                    .children(notes)
                    .children(detail);
                named(row, move || format!("chat-todo-task-{p_ix}-{t_ix}"))
            });
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(S1))
                .child(phase_head)
                .children(tasks)
                .into_any_element()
        })
        .collect()
}

/// `2 blocked` after the warning's own mark: how many tasks of a list wait for something, said where the list is shut as well as where it is open. The mark is
/// the one that a blocked task has in the list (`state_mark`), not the `[!]` of a text.
fn blocked_chip(blocked: usize, theme: Theme) -> Div {
    let ink = legible(theme.warn, theme);
    named(
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(S1))
            .px(px(S1 + 2.0))
            .py(px(1.0))
            .shaped(Form::Chip)
            .bg(mix(card_ground(theme), theme.danger, 0.14))
            .text_size(px(META))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink)
            .child(named(div().flex_none().child(glyph(assets::ALERT, 12.0, ink)), || "chat-blocked-chip-mark".to_string()))
            .child(SharedString::from(tr_f!("{n} blocked", n = blocked))),
        || "chat-blocked-chip".to_string(),
    )
}

/// Collapsible Phases & Todos drawer (`chat-todos-drawer`) for `ChatLog.todos`, docked under the card that sticks to the top of the
/// conversation. `open` is whether it is open; `moving` is the move that it is in, if it is in one (a drawer that is shutting keeps its
/// body for as long as the move takes, and the move is what the chevron turns with as well as what the body grows with).
pub(super) fn todos_drawer(
    phases: &[crate::acp::plan::Phase],
    open: bool,
    moving: Option<motion::Moving>,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
) -> AnyElement {
    use crate::acp::plan::{current, tally};

    let dim = dim(theme);
    let counts = tally(phases);
    let finished = counts.total > 0 && counts.done == counts.total;
    let percent = (counts.done * 100).checked_div(counts.total).unwrap_or(0).min(100) as u32;
    let ring_color = if counts.blocked > 0 {
        theme.warn
    } else if finished {
        theme.ok
    } else {
        theme.text_dim
    };
    let toggle = view.clone();
    // The chevron says where the drawer is going, not where it has been while it gets there.
    let opening = moving.map_or(open, |moving| moving.open);
    let blocked_badge = (counts.blocked > 0).then(|| blocked_chip(counts.blocked, theme));
    let active_task = current(phases).map(|todo| todo.content.clone());
    let head = div()
        .id("chat-todos-toggle")
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S1 + 2.0))
        .cursor_pointer()
        .hover(move |style| style.bg(design::pressed(&theme, Tone::Raised)))
        .on_click(move |_: &ClickEvent, _, cx| {
            toggle.update(cx, |this, cx| this.toggle_todos(cx)).ok();
        })
        .child(widgets::ring(percent, 14.0, ring_color))
        .child(
            div()
                .flex_none()
                .text_size(px(META))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                .child(SharedString::from(tr_f!("{} of {} To-dos Completed", counts.done, counts.total))),
        )
        .children(blocked_badge)
        .when_some(active_task, |this, doing| {
            this.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(META))
                    .text_color(dim)
                    .child(SharedString::from(format!("\u{b7} {doing}"))),
            )
        })
        .child(div().flex_1())
        .child(match moving {
            // Up when it is open and down when it is shut, and the half turn between the two is the drawer's own move.
            Some(moving) => widgets::eased(true, glyph(assets::CHEVRON_UP, 12.0, theme.text_faint), ("chat-todos-chevron", fade_key(0, u64::from(moving.epoch))), widgets::Tempo::DRAWER.time, move |svg, time| {
                svg.with_transformation(gpui_kit::Transformation::rotate(gpui_kit::percentage(0.5 * (1.0 - moving.way(time, widgets::Tempo::DRAWER.curve)))))
            }),
            None => glyph(if opening { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, 12.0, theme.text_faint).into_any_element(),
        });
    let head = named(head, || "chat-todos-toggle".to_string());
    let line = div()
        .w_full()
        .h(px(2.0))
        .bg(theme.card_border)
        .child(div().h_full().w(relative(counts.done as f32 / counts.total.max(1) as f32)).bg(ring_color));

    let body = (open || moving.is_some()).then(|| {
        div()
            .id("chat-todos-body")
            .w_full()
            .max_h(px(220.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(S2))
            .px(px(S3))
            .py(px(S2))
            .children(phase_rows(phases, theme, mono))
    });

    // The body grows from the head and comes clear as it does, over the whole of its height, and goes back the same way.
    let body = body.map(|body| motion::reveal(body, ("chat-todos-reveal", 0), moving, widgets::Tempo::DRAWER));
    let card = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .shaped(Form::Control)
        .bg(card_ground(theme))
        .child(head)
        .child(line)
        .children(body);
    named(card, || "chat-todos-drawer".to_string()).into_any_element()
}

/// What a row of the roster gives of its width to what stands at its right end, in points: the counts of its work in the font of code, the tool it runs now
/// and its two buttons. The state word and the age give way to the name where the rest leaves them no room (`agent_row::lines`).
const METRICS_ROOM: f32 = 150.0;
const BADGE_ROOM: f32 = 80.0;
const STEER_ROOM: f32 = 100.0;

/// The handle of a subagent, as the agent that runs it names it: `explore#a0`, which tells its kind and which of them it is. It is in the tip of its row and
/// in what Steer writes in the field, and it is no longer the name of the row.
pub(super) fn subagent_handle(sub: &crate::acp::plan::Subagent) -> String {
    format!("{}#{}", sub.agent, sub.id)
}

/// What a subagent was asked, as its row names it: the line that says what it is for, else the name of its task, else the first of what it was told, and
/// its handle where none of these was said (a row with no name would be a blank).
fn subagent_asked(sub: &crate::acp::plan::Subagent) -> String {
    [&sub.description, &sub.task, &sub.assignment]
        .into_iter()
        .map(|words| words.trim())
        .find(|words| !words.is_empty())
        .map_or_else(|| subagent_handle(sub), str::to_string)
}

/// What the head of the roster says of the first helper at work, after the count (`\u{b7} explore: Scout the build`): the helper's own name and what it was asked for, and never its handle,
/// whose id is a machine's (`child-1`, a call id, a UUID in the middle of a line) and is in the tip of its row. Where it was asked nothing that can be said, the name is all.
pub(super) fn subagent_summary(sub: &crate::acp::plan::Subagent) -> String {
    let (name, asked) = (sub.agent.trim(), subagent_asked(sub));
    // A helper that was told nothing has its handle for a name (`subagent_asked`): that is the id again.
    if asked == subagent_handle(sub) || asked == name {
        // With no kind either, the id is all that is known of it.
        return format!("\u{b7} {}", if name.is_empty() { sub.id.as_str() } else { name });
    }
    if name.is_empty() { format!("\u{b7} {asked}") } else { format!("\u{b7} {name}: {asked}") }
}

/// What the tip of a row says: the handle, and under it what the subagent was told where that is more than the name says.
fn subagent_tip(sub: &crate::acp::plan::Subagent) -> (String, Option<String>) {
    let name = subagent_asked(sub);
    let more = [&sub.task, &sub.assignment].into_iter().map(|words| words.trim()).find(|words| !words.is_empty() && *words != name).map(str::to_string);
    (subagent_handle(sub), more)
}

/// The row of a subagent in the one anatomy of an agent's panel (`agent_row`): what it was asked for its name; how it stands in one of the window's words
/// (one that was stopped says `Stopped`) and, while it works and from a minute, for how long it has worked. One that is over has no clock: the time that
/// its progress record keeps is how long it ran, which is not how long ago it ended.
pub(super) fn subagent_row(sub: &crate::acp::plan::Subagent) -> agent_row::Row {
    use crate::acp::plan::AgentStatus;
    use crate::rail::Look;
    let (look, word) = match sub.status {
        AgentStatus::Pending | AgentStatus::Running => (Look::Working, tr!("Working")),
        AgentStatus::Completed => (Look::Done, tr!("Done")),
        AgentStatus::Failed => (Look::Error, tr!("Failed")),
        AgentStatus::Aborted => (Look::Idle, tr!("Stopped")),
    };
    let mut row = agent_row::Row::standing(subagent_asked(sub), look, false);
    row.word = Some(word.to_string());
    row.held = sub.glance.as_ref().filter(|_| !sub.status.is_over()).map(|glance| glance.millis / 1000);
    row
}

/// What the row of a subagent counts of its work (`3 tools \u{b7} 1,200 tokens`), and nothing where both are zero or the agent told nothing of them.
pub(super) fn subagent_metrics(sub: &crate::acp::plan::Subagent) -> Option<String> {
    let (tools, tokens) = sub.glance.as_ref()?.counted()?;
    Some(metrics_words(tools, tokens))
}

/// Collapsible Subagents Roster bar/popover above the composer (`chat-subagents-pill` / `chat-subagents-roster`) for `ChatLog.subagents`.
pub(super) fn subagents_roster(
    agents: &[crate::acp::plan::Subagent],
    open: bool,
    can_steer: bool,
    theme: Theme,
    mono: &SharedString,
    view: &WeakEntity<ChatView>,
    seen: &std::rc::Rc<std::cell::Cell<f32>>,
) -> AnyElement {
    use crate::acp::plan::AgentStatus;

    let dim = dim(theme);
    // accent: press — the Steer button of a sub-agent and its tool label
    let accent = legible(theme.accent, theme);
    let running_count = agents.iter().filter(|a| !a.status.is_over()).count();
    let total = agents.len();
    let toggle = view.clone();
    let first_running = agents.iter().find(|a| !a.status.is_over());
    let lead_mark: AnyElement = if running_count > 0 {
        widgets::spinner(12.0, theme.working(), "chat-subagents-roster-spin")
    } else {
        widgets::dot(theme.ok, 6.0).into_any_element()
    };
    let head = div()
        .id("chat-subagents-pill")
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S1 + 2.0))
        .cursor_pointer()
        .hover(|style| style.bg(theme.pill_hover))
        .tooltip(widgets::tip(tr!(crate::words_running::AGENTS_WORKING.name), None, None, theme))
        .on_click(move |_: &ClickEvent, _, cx| {
            toggle.update(cx, |this, cx| this.toggle_subagents(cx)).ok();
        })
        .child(lead_mark)
        .child(
            div()
                .flex_none()
                .text_size(px(META))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text)
                // `Agents 1 of 2 working`: an agent works, and a count of agents says it in the table's words (`words_running`).
                .child(SharedString::from(crate::words_running::AGENTS_WORKING.roster(running_count, total))),
        )
        .when_some(first_running, |this, sub| {
            this.child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(META))
                    .text_color(dim)
                    .child(SharedString::from(subagent_summary(sub))),
            )
        })
        .child(div().flex_1())
        .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_UP }, 12.0, theme.text_faint));
    let head = named(head, || "chat-subagents-pill".to_string());

    let roster_body = open.then(|| {
        let mono_font = mono.clone();
        let view = view.clone();
        let room = match seen.get() {
            wide if wide > 0.0 => wide,
            _ => f32::MAX,
        };
        let list = div()
            .id("chat-subagents-roster")
            .relative()
            .w_full()
            .max_h(px(190.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(S1))
            .px(px(S3))
            // Its room above is the card's gap, between the head and the list, and not a padding of its own on top of it.
            .pb(px(S2))
            // How wide the card is, as the last frame measured it: the row says its state word and its age only where the words have room for them.
            .child(agent_row::width_mark(seen, {
                let again = view.clone();
                move |cx| {
                    again.update(cx, |_, cx| cx.notify()).ok();
                }
            }))
            .children(agents.iter().enumerate().map(|(ix, sub)| {
                let is_running = !sub.status.is_over();
                let status_dot: AnyElement = match sub.status {
                    AgentStatus::Pending | AgentStatus::Running => widgets::dot(theme.working(), 6.0).into_any_element(),
                    AgentStatus::Completed => glyph(assets::CHECK, crate::controls::ICON_SMALL, theme.ok).into_any_element(),
                    AgentStatus::Failed => widgets::dot(theme.failed_mark(), 6.0).into_any_element(),
                    AgentStatus::Aborted => widgets::dot(theme.text_faint, 6.0).into_any_element(),
                };
                let id_for_row = sub.id.clone();
                let current_tool = sub.glance.as_ref().and_then(|glance| glance.tool.clone());
                let metrics = subagent_metrics(sub);
                let now_badge = current_tool.as_ref().filter(|s| !s.trim().is_empty()).map(|now| {
                    div()
                        .flex_none()
                        .px(px(S1 + 1.0))
                        .py(px(1.0))
                        .shaped(Form::Chip)
                        // accent: owed — the tint behind the tool that a sub-agent runs now (B6)
                        .bg(mix(field_ground(theme), theme.accent, 0.12))
                        .font_family(mono_font.clone())
                        .text_size(px(META))
                        .text_color(accent)
                        .child(SharedString::from(tr_f!("at {now}", now = now)))
                });
                // Steer and Cancel are offered only by an agent that takes them (`Event::Steerable`): for any other the row says how its
                // subagent is, and a button that did nothing would say that it had done something.
                let actions = (is_running && can_steer).then(|| {
                    let v_steer = view.clone();
                    let v_cancel = view.clone();
                    let id_steer = sub.id.clone();
                    let id_steer_probe = sub.id.clone();
                    let agent_steer = sub.agent.clone();
                    let id_cancel = sub.id.clone();
                    let id_cancel_probe = sub.id.clone();
                    let agent_cancel = sub.agent.clone();
                    let steer_btn = named(
                        div()
                            .id(("chat-subagent-steer", ix))
                            .flex_none()
                            .px(px(S1 + 2.0))
                            .py(px(1.0))
                            .shaped(Form::Chip)
                            .edged(theme.outline_of(super::code_blocks::pane(theme)))
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.pill_hover))
                            .text_size(px(META))
                            .text_color(accent)
                            .child(tr!("Steer"))
                            .on_click(move |_: &ClickEvent, window, cx| {
                                v_steer
                                    .update(cx, |this, cx| this.steer_subagent(id_steer.clone(), agent_steer.clone(), window, cx))
                                    .ok();
                            }),
                        move || format!("chat-subagent-steer-{id_steer_probe}"),
                    );
                    let cancel_btn = named(
                        div()
                            .id(("chat-subagent-cancel", ix))
                            .flex_none()
                            .px(px(S1 + 2.0))
                            .py(px(1.0))
                            .shaped(Form::Chip)
                            .edged(theme.outline_of(super::code_blocks::pane(theme)))
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.pill_hover))
                            .text_size(px(META))
                            .text_color(legible(theme.danger, theme))
                            .child(tr!("Cancel"))
                            .on_click(move |_: &ClickEvent, _, cx| {
                                v_cancel
                                    .update(cx, |this, cx| this.cancel_subagent(id_cancel.clone(), agent_cancel.clone(), cx))
                                    .ok();
                            }),
                        move || format!("chat-subagent-cancel-{id_cancel_probe}"),
                    );
                    div().flex_none().flex().items_center().gap(px(S1)).child(steer_btn).child(cancel_btn)
                });
                // What the words have: the card less its sides, the mark, the gaps and what stands at the right end of the row.
                let ends_room = metrics.as_ref().map_or(0.0, |_| METRICS_ROOM) + now_badge.as_ref().map_or(0.0, |_| BADGE_ROOM) + actions.as_ref().map_or(0.0, |_| STEER_ROOM);
                let words_room = (room - 2.0 * S3 - agent_row::MARK - 2.0 * S2 - ends_room).max(0.0);
                let mut ends: Vec<AnyElement> = Vec::new();
                ends.extend(metrics.map(|metrics| {
                    div().flex_none().font_family(mono_font.clone()).text_size(px(META)).text_color(dim).child(SharedString::from(metrics)).into_any_element()
                }));
                ends.extend(now_badge.map(IntoElement::into_any_element));
                ends.extend(actions.map(IntoElement::into_any_element));
                let mark = div().w(px(agent_row::MARK)).flex_none().flex().items_center().justify_center().child(status_dot).into_any_element();
                let (handle, more) = subagent_tip(sub);
                let line = agent_row::draw(
                    &subagent_row(sub),
                    words_room,
                    theme,
                    agent_row::Parts {
                        mark,
                        tail: None,
                        actions: ends,
                        names: agent_row::Names { word: Some(format!("chat-subagent-word-{id_for_row}")), age: Some(format!("chat-subagent-age-{id_for_row}")), ..Default::default() },
                    },
                )
                .id(("chat-subagent-line", ix))
                .w_full();
                let line = match more {
                    Some(more) => line.tooltip(widgets::tip_with(handle, more, theme)),
                    None => line.tooltip(widgets::tip_of(handle, None, theme)),
                };
                named(line, move || format!("chat-subagent-row-{id_for_row}"))
            }));
        named(list, || "chat-subagents-roster".to_string())
    });

    // A card of the card's own tone and radius, as wide as the card, with no stroke: the pane is what tells it apart. The head and the list
    // are of one tone and a gap of the anatomy apart; no line stands inside a card.
    named(div(), || "chat-subagents-card".to_string())
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .shaped(Form::Card)
        .bg(field_ground(theme))
        .gap(px(anatomy::GAP))
        .child(head)
        .children(roster_body)
        .into_any_element()
}

mod plan_window;
// The card of a search over the row reads its places with this too (`results_card::said`, b4024).
pub(super) mod search_places;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod roster_head_tests;
#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = widgets::ms;

    #[test]
    fn a_row_says_how_long_its_tool_took_only_when_it_took_a_second_or_more() {
        // Under a second is not worth its words, and a tool nobody saw at work has no time to give.
        assert_eq!(time_words(ToolState::Done, Some(MS(0))), None);
        assert_eq!(time_words(ToolState::Done, Some(MS(999))), None);
        assert_eq!(time_words(ToolState::Done, None), None);
        assert_eq!(time_words(ToolState::Done, Some(FAST)).as_deref(), Some("1s"));
        assert_eq!(time_words(ToolState::Done, Some(MS(4_200))).as_deref(), Some("4.2s"));
        assert_eq!(time_words(ToolState::Done, Some(Duration::from_secs(75))).as_deref(), Some("1m 15s"));
        // A failure keeps its time as well; one that was stopped has no word on its row (the line that ends the turn says `Stopped`, once,
        // and the row has the picture of the stop), and one at work has no clock of its own (its verb shimmers, and the pill over the
        // field has the time of the whole turn).
        assert_eq!(time_words(ToolState::Failed, Some(MS(3_000))).as_deref(), Some("3s"));
        assert_eq!(time_words(ToolState::Failed, Some(MS(10))), None);
        assert_eq!(time_words(ToolState::Stopped, Some(MS(10))), None, "a stopped row does not say Stopped beside the line that does");
        assert_eq!(time_words(ToolState::Stopped, Some(Duration::from_secs(75))), None, "whatever time it had");
        assert_eq!(time_words(ToolState::Stopped, None), None);
        assert_eq!(time_words(ToolState::Running, Some(MS(40_000))), None);
    }

    fn said(title: &str, agent: Option<&str>, state: ToolState, own: &str) -> Words {
        delegation_words(title, agent, state, own)
    }

    fn words(verb: &str, object: &str, chip: Option<&str>) -> Words {
        Words { verb: verb.to_string(), object: object.to_string(), chip: chip.map(str::to_string) }
    }

    #[test]
    fn a_child_row_says_what_was_delegated_and_names_the_kind_only_where_it_tells_something() {
        use ToolState::*;
        // Claude's Task and Agent, OpenCode's task and Pi's, omp's batch of tasks: the title is what the child was sent to do (the engine
        // made it so from the description), and its kind is a chip. Running is the verb in its own form, and done is the past one.
        assert_eq!(said("Find where the rows are drawn", Some("Explore"), Running, "Claude"), words("Delegating", "Find where the rows are drawn", Some("Explore")));
        assert_eq!(said("Check the cards", Some("general"), Done, "OpenCode"), words("Delegated", "Check the cards", Some("general")));
        assert_eq!(said("Find the rows (+1 more)", Some("explore"), Done, "omp"), words("Delegated", "Find the rows (+1 more)", Some("explore")));
        assert_eq!(said("Fix both", Some("task"), Failed, "omp"), words("Delegated", "Fix both", None), "omp's plain task is no kind to tell");
        assert_eq!(said("Check the cards", None, Stopped, "Pi"), words("Delegated", "Check the cards", None));
        // A kind that is the name of the agent of the chat tells nothing, and a kind that the words already say is not said twice.
        assert_eq!(said("Audit the retry logic", Some("codex"), Done, "Codex").chip, None);
        assert_eq!(said("Audit the retry logic", Some("Codex"), Done, "codex").chip, None);
        assert_eq!(said("Explore the rows", Some("explore"), Done, "Claude").chip, None);
        // A title that is the name of the tool says nothing of what was delegated, and is not what the row says.
        for title in ["Task", "Agent", "task", "spawnAgent", "tool call", " "] {
            assert_eq!(said(title, Some(""), Running, "Codex"), words("Delegating", "a subagent", None), "{title:?}");
        }
    }

    #[test]
    fn codex_says_what_a_child_does_after_it_was_sent_and_the_row_says_that_and_not_the_title_it_was_given() {
        use ToolState::*;
        // The four titles of the adapter are stages of a child that was begun by the call before them, not a delegation of their own.
        assert_eq!(said("Start subagent codex", Some("codex"), Running, "Codex"), words("Starting", "a subagent", None));
        assert_eq!(said("Start subagent codex", Some("codex"), Done, "Codex"), words("Started", "a subagent", None));
        assert_eq!(said("Interact with subagent codex", Some("codex"), Done, "Codex"), words("Messaged", "the subagent", None));
        assert_eq!(said("Interrupt subagent codex", Some("codex"), Done, "Codex"), words("Interrupted", "the subagent", None));
        assert_eq!(said("Complete subagent codex", Some("codex"), Done, "Codex"), words("Finished", "the subagent", None));
        assert_eq!(said("Complete subagent codex", Some("codex"), Failed, "Codex"), words("Finished", "the subagent", None));
        // A name that tells which child it is, is said once, in the words and not beside them.
        assert_eq!(said("Complete subagent explorer", Some("explorer"), Done, "Codex"), words("Finished", "subagent explorer", None));
        assert_eq!(said("Start subagent reviewer", Some("reviewer"), Running, "Codex"), words("Starting", "subagent reviewer", None));
        // Whatever the stage, the raw words of the adapter are not on the row, and no word is said twice.
        for title in ["Start subagent codex", "Interact with subagent codex", "Interrupt subagent codex", "Complete subagent codex", "Complete subagent worker"] {
            for state in [Running, Done, Failed, Stopped] {
                let row = said(title, Some(title.rsplit(' ').next().unwrap()), state, "Codex");
                let all = format!("{} {} {}", row.verb, row.object, row.chip.clone().unwrap_or_default()).to_lowercase();
                assert!(!all.contains("complete ") && !all.contains("start ") && !all.contains("interact ") && !all.contains("interrupt "), "{title}: {row:?}");
                let mut seen = std::collections::HashSet::new();
                assert!(all.split_whitespace().filter(|word| !["a", "the"].contains(word)).all(|word| seen.insert(word.to_string())), "{title}: {row:?}");
            }
        }
    }

    #[test]
    fn a_child_that_runs_has_its_time_on_its_row_and_one_that_is_done_has_how_long_it_took() {
        // At work, from the first second on (a clock that says 0 s at every start is noise); done or failed, as any row has it.
        assert_eq!(child_time_words(ToolState::Running, Some(MS(40_000))), Some(crate::elapsed::took(MS(40_000))));
        assert_eq!(child_time_words(ToolState::Running, Some(MS(1_000))), Some(crate::elapsed::took(MS(1_000))));
        assert_eq!(child_time_words(ToolState::Running, Some(MS(400))), None);
        assert_eq!(child_time_words(ToolState::Running, None), None);
        assert_eq!(child_time_words(ToolState::Done, Some(MS(4_200))).as_deref(), Some("4.2s"));
        assert_eq!(child_time_words(ToolState::Done, Some(MS(40))), None);
        assert_eq!(child_time_words(ToolState::Failed, Some(MS(3_000))).as_deref(), Some("3s"));
        assert_eq!(child_time_words(ToolState::Stopped, None), None, "a child that was stopped has the picture of the stop, and the line of the turn says the word");
        // The time of any other row at work is still not on the row.
        assert_eq!(time_words(ToolState::Running, Some(MS(40_000))), None);
    }

    #[test]
    fn a_child_that_failed_says_why_in_the_first_line_of_what_it_printed() {
        let out = |text: &str| Detail::Output(text.to_string());
        assert_eq!(why_of(&[out("\n  Error: the model is not available\nsecond line")]).as_deref(), Some("Error: the model is not available"));
        assert_eq!(why_of(&[Detail::File("a.rs".into()), out("it broke")]).as_deref(), Some("it broke"));
        let long = why_of(&[out(&"w".repeat(400))]).unwrap();
        assert!(long.chars().count() <= 100 && long.ends_with('\u{2026}'), "{long}");
        assert_eq!(why_of(&[]), None);
        assert_eq!(why_of(&[out("  \n ")]), None);
    }
}
