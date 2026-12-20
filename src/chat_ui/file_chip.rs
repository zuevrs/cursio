//! A file that an answer names in code, as a chip (b3265; Cursor's file reference): `` `src/main.rs:12-20` `` is the picture of the file, its name and the lines, one object in the line, and a press
//! on it shows the file in the window. Only a file that is THERE under the folder of the Thread is a chip: any other code stays code, set as the library sets it (a method such as `self.value`, a
//! command, a path that is no file), so a chip never says what is not so.
//!
//! What names a file is `file_ref`, which reads no disk: one word with no space in it and no bracket but the pair that opens a part of a router's path (`app/[id]/page.tsx`), that has a separator in it or ends in an extension, and the lines that may follow it (`:12`,
//! `:12:5`, `:12-20`, `#L12`, `#L12-L20`). Whether the file is there is asked when the Markdown is parsed (`Files::parse`), which is once for each change of the words and not for each frame, under
//! the folder that the Thread's own frame has set for it (`keep_root`): a plugin has no window to ask. It is asked on a thread of its own and waited for only a blink (`is_there`), so that a folder
//! on a mount that does not answer shows code and holds no parse. `turn::open_target` says which file a path is, and refuses another computer's.

use super::*;
use super::small_menu::Line;
use gpui_kit::component::text::{MarkdownExtensions, MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast};
use crate::design::Lit;

/// The longest word of code that is read as a file: a path of a real project is far under it.
const MOST_WORD: usize = 300;

/// What the words of a piece of code say of a file: the path as it was written, and the lines that follow it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct FileRef<'a> {
    pub said: &'a str,
    /// The lines as they are said on the chip: `12`, or `12-20`. The column of `12:5` is not one of them.
    pub lines: Option<String>,
}

/// Whether `ext` is what follows the last dot of a file's name: one to ten letters and digits, at least one of them a letter (`1.2` and `v3` are no file).
fn is_extension(ext: &str) -> bool {
    (1..=10).contains(&ext.len()) && ext.bytes().all(|byte| byte.is_ascii_alphanumeric()) && ext.bytes().any(|byte| byte.is_ascii_alphabetic())
}

/// The lines that come after a path in code: `12`, `12:5`, `12-20` after a colon, and `L12`, `L12-L20`, `L12C5` after a hash. None for words that are no lines.
fn lines_of(tail: &str) -> Option<String> {
    fn digits(part: &str) -> bool {
        !part.is_empty() && part.len() <= 7 && part.bytes().all(|byte| byte.is_ascii_digit())
    }
    // The line of a part that may carry a column the way GitHub says it: `12C5` is the line 12, and the column is not said, as the one of `12:5` is not.
    fn line_of(part: &str) -> &str {
        match part.split_once('C') {
            Some((line, column)) if digits(column) => line,
            _ => part,
        }
    }
    let tail = tail.strip_prefix('L').unwrap_or(tail);
    let (first_said, rest) = match tail.split_once(['-', ':']) {
        Some((first, rest)) => (first, Some(rest)),
        None => (tail, None),
    };
    let first = line_of(first_said);
    if !digits(first) {
        return None;
    }
    match rest {
        None => Some(first.to_string()),
        // A column (`12:5`) is not said; a last line (`12-20`, `12-L20`) is.
        Some(rest) => {
            let rest = rest.strip_prefix('L').unwrap_or(rest);
            let last = line_of(rest.split(':').next().unwrap_or_default());
            if !digits(last) {
                return None;
            }
            let is_range = tail.as_bytes().get(first_said.len()) == Some(&b'-');
            Some(if is_range { format!("{first}-{last}") } else { first.to_string() })
        }
    }
}

/// What a press on a file that words name hands to the window (`ChatView::open_said_path`): the path as it was written and, after a colon, the FIRST line the words named, so that the file
/// is shown at the line they point at (`src/a.rs#L12-L20` and `src/a.rs:12:5` are both `src/a.rs:12`). Words with no line, or with line 0, are the path alone.
pub(super) fn target_of(said: &str, lines: Option<&str>) -> String {
    match lines.and_then(|lines| lines.split('-').next()?.parse::<usize>().ok()).filter(|line| *line > 0) {
        Some(line) => format!("{said}:{line}"),
        None => said.to_string(),
    }
}

/// The file that the destination of a link names, where it is a path and no address (`[main.rs](src/main.rs#L12)`, `[a](./a.rs:12)`): the path as it was written, and the first line it ends in
/// after a colon (`target_of`), with the `%20` escapes of a blank read (`my%20docs/a.md` is `my docs/a.md`). No disk is asked. An address (`https://`, `mailto:`), the anchor of the page (`#top`) and words that read like no file are none.
pub(super) fn file_of_link(url: &str) -> Option<String> {
    let url = url.trim();
    if url.starts_with('#') || crate::links::allowed(url) {
        return None;
    }
    // A destination of a link has no room for a blank, so an answer writes it as `%20` (`[a](my%20docs/a.md)`): the path is what the escapes stand for. An escape that is cut or wrong leaves the words as they were.
    let decoded = if url.contains('%') { percent_decoded(url) } else { None };
    file_ref(decoded.as_deref().unwrap_or(url)).map(|each| target_of(each.said, each.lines.as_deref()))
}

/// `text` with each `%XX` turned into the byte it stands for; none where an escape is cut, is no pair of hex digits, or the bytes are no text.
fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let digits = bytes.get(at + 1..at + 3).filter(|digits| digits.iter().all(u8::is_ascii_hexdigit))?;
            out.push(u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// What stands after the pair of brackets that opens a part of a path written for a router (`[id]`, `[[...slug]]`, `(auth)`), when the part opens with one: one or two of a kind round a name of
/// letters, digits and `_ - .`, with as many closing as opening. The part as it is where it does not.
fn after_route_pair(part: &str) -> &str {
    let (open, close) = if part.starts_with('[') {
        ('[', ']')
    } else if part.starts_with('(') {
        ('(', ')')
    } else {
        return part;
    };
    let inside = part.trim_start_matches(open);
    let opened = part.len() - inside.len();
    let name = inside.find(|ch: char| !(ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.'))).unwrap_or(inside.len());
    let rest = &inside[name..];
    let closed = rest.len() - rest.trim_start_matches(close).len();
    if opened <= 2 && name > 0 && closed == opened { &rest[closed..] } else { part }
}

/// Whether the last part of a path, past its last separator, ends in an extension (`a.rs`, not `a`, `a.` or `v1.2`).
fn ends_in_extension(path: &str) -> bool {
    path.rsplit(['/', '\\']).next().and_then(|name| name.rsplit_once('.')).is_some_and(|(_, ext)| is_extension(ext))
}

/// A blank inside the name of a file: the plain space, and the narrow no-break space that macOS writes before AM or PM in the name of a screenshot (`Screenshot 2026-12-10 at 2.41.02 PM.png`).
/// The no-break space and the thin space are not one: in a line of prose they stand between words, not in a name.
fn is_blank_of_a_name(ch: char) -> bool {
    ch == ' ' || ch == '\u{202f}'
}

/// What a piece of code says of a file, when it reads like the name of one (no disk is asked). None for anything with a bracket, a quote or an operator in it, for a space where no extension ends the word, for an address
/// (`https://`, `a::b`), for a flag (`-x`), for a `~` that is not the front of `~/`, and for a word that has neither a separator nor an extension in it. A bracket is let through only as the pair that opens a part between slashes
/// (`app/[id]/page.tsx`, `app/(auth)/login.tsx`, `pages/[...slug].tsx`): that is how a router names a folder or a file. A `#` that no line follows is a letter of the name where an extension ends the word and
/// none stands before the `#` (`notes#1.md`; `page.md#install` is a place in a page).
pub(super) fn file_ref(code: &str) -> Option<FileRef<'_>> {
    // The long form of a path of a drive (`\\?\C:\Users\me\a.rs`) is that path, which its `?` would turn away.
    let code = turn::without_verbatim(code.trim());
    if code.len() < 3 || code.len() > MOST_WORD || code.contains("://") || code.contains("::") || code.starts_with(['-', '$']) {
        return None;
    }
    // A `~` begins a path only as `~/` (below the home folder, `turn::open_target`); `~5`, `~user/a.rs` and a lone `~` are other words.
    if code.starts_with('~') && crate::os_paths::tilde_below(code).is_none() {
        return None;
    }
    // A blank is let through here (a folder of a Mac is called `Application Support`, `My Drive`); the name is asked again below, where the lines are cut off the end of it.
    if code.split(['/', '\\']).any(|part| after_route_pair(part).chars().any(|ch| (ch.is_whitespace() && !is_blank_of_a_name(ch)) || ch.is_control() || "<>()[]{}*?\"'`|=;,@^%!&".contains(ch))) {
        return None;
    }
    // The lines are after a hash (`a.rs#L12-L20`) or after the colon that ends the place (`a.rs:12:5`). A hash with no line after it is a letter of the name when the name ends in an extension
    // that the hash is no part of (`notes#1.md`, `docs/C#/Program.cs`); after the extension of a file it is a place in a page (`page.md#install`), and the words name no file.
    let (said, lines) = if let Some((said, tail)) = code.rsplit_once('#') {
        match lines_of(tail) {
            Some(lines) => (said, Some(lines)),
            None if !ends_in_extension(said) && ends_in_extension(code) => (code, None),
            None => return None,
        }
    } else if let Some(at) = crate::os_paths::position_colon(code) {
        (&code[..at], Some(lines_of(&code[at + 1..])?))
    } else {
        (code, None)
    };
    // A blank is a letter of a name only where an extension ends the name (`My Docs/notes.md`): the disk says whether such a file is there, and words that only end in `x.rs` are none of the folder's.
    if said.contains(is_blank_of_a_name) && !ends_in_extension(said) {
        return None;
    }
    let name = said.rsplit(['/', '\\']).next().unwrap_or_default();
    if name.is_empty() || name.chars().all(|ch| ch == '.') {
        return None;
    }
    let has_extension = name.rsplit_once('.').is_some_and(|(_, ext)| is_extension(ext));
    (has_extension || crate::os_paths::looks_like_a_path(said)).then_some(FileRef { said, lines })
}

thread_local! {
    /// Where each Thread of this window looks for the files that its answers name: set by the Thread's own frame (`keep_root`), read when its Markdown is parsed. A window is one thread, so this
    /// is one list for each app, and a Thread that is not drawn yet has none (its words are set as they were, with no chip).
    static ROOTS: RefCell<HashMap<gpui_kit::EntityId, std::sync::Arc<std::path::PathBuf>>> = RefCell::new(HashMap::new());
}

thread_local! {
    /// The folders that the agent of each Thread has besides its own, as its last frame set them (`keep_also`): a file under one of them is a chip too, and the chip says which folder it is in.
    static ALSO: RefCell<HashMap<gpui_kit::EntityId, std::sync::Arc<Vec<PathBuf>>>> = RefCell::new(HashMap::new());
}

/// Says which folders the agent of the Thread `of` has besides its own (what its engine told, `Terminal::project_folders_told`): none for a Thread whose agent has no more, which leaves nothing in the table.
pub(super) fn keep_also(of: gpui_kit::EntityId, places: Vec<PathBuf>) {
    ALSO.with(|table| {
        let mut table = table.borrow_mut();
        if places.is_empty() {
            table.remove(&of);
        } else if table.get(&of).is_none_or(|kept| **kept != places) {
            table.insert(of, std::sync::Arc::new(places));
        }
    });
}

/// The folders that the agent of the Thread `of` has besides its own, as its last frame set them.
fn also_of(of: gpui_kit::EntityId) -> std::sync::Arc<Vec<PathBuf>> {
    ALSO.with(|table| table.borrow().get(&of).cloned().unwrap_or_default())
}

/// Every folder that the chips of the Thread `of` ask the disk about, as its last frame set them: its own and the ones that its agent has besides it (`chip_of_in` asks each under its own place, so each says its
/// own words late). None for a Thread that has no folder, and then nothing of it is a chip.
pub(super) fn chip_folders_of(of: gpui_kit::EntityId) -> Vec<PathBuf> {
    let Some(root) = root_of(of) else { return Vec::new() };
    let mut folders = vec![PathBuf::clone(&root)];
    for folder in also_of(of).iter() {
        if !folders.contains(folder) {
            folders.push(folder.clone());
        }
    }
    folders
}

/// Says where the Thread `of` looks for files: its folder, when the Thread is on this computer; none otherwise, and then nothing of it is a chip.
pub(super) fn keep_root(of: gpui_kit::EntityId, root: Option<PathBuf>) {
    ROOTS.with(|roots| {
        let mut roots = roots.borrow_mut();
        match root {
            Some(root) if roots.get(&of).is_none_or(|kept| **kept != root) => {
                roots.insert(of, std::sync::Arc::new(root));
            }
            Some(_) => {}
            None => {
                roots.remove(&of);
            }
        }
    });
}

/// Has the table let go of the folder of the Thread whose context this is, once the Thread is let go. The table is kept by the Thread's number, which no Thread that is made later is given, so
/// what a Thread that was closed left in it stayed for as long as the app ran (`closed_pane_lets_go_tests`).
pub(super) fn forget_when_let_go(cx: &mut Context<ChatView>) {
    let of = cx.entity_id();
    cx.on_release(move |_, _| {
        keep_root(of, None);
        keep_also(of, Vec::new());
    })
    .detach();
}

/// The folder that the Thread `of` looks for files in, as its last frame set it.
pub(super) fn root_of(of: gpui_kit::EntityId) -> Option<std::sync::Arc<PathBuf>> {
    ROOTS.with(|roots| roots.borrow().get(&of).cloned())
}

/// The folder that the table holds for the Thread `of`, as a test of the window reads it: no frame asks for it this way.
#[cfg(test)]
pub(super) fn kept_root(of: gpui_kit::EntityId) -> Option<PathBuf> {
    root_of(of).map(|root| root.as_ref().clone())
}

/// How many Threads the table holds a folder for, as a test of the window that opens and closes Threads counts them.
#[cfg(test)]
pub(super) fn kept_roots() -> usize {
    ROOTS.with(|roots| roots.borrow().len())
}

/// The Markdown of a Thread's words, with the plugin of the file chips added where the Thread has a folder: `extensions` is what the chips of GitHub made (`issue_chip::extensions`), and the
/// revision that a view is told to parse again by is theirs and the folder's, so that a Thread that moves to another folder reads its words again.
pub(super) fn with_files(extensions: MarkdownExtensions, theme: Theme, door: &WeakEntity<ChatView>, at: String) -> MarkdownExtensions {
    let Some(root) = root_of(door.entity_id()) else { return extensions };
    let also = also_of(door.entity_id());
    let mut hasher = DefaultHasher::new();
    root.hash(&mut hasher);
    // A folder that answered after the words were read has more to say of the files they name: the words are read again when it has (`is_there`), once for each time that it did. Each folder that the agent
    // has besides its own is asked under a place of its own and says its words late on its own, so its count is read too: a chip in a folder of a share that is slow came late for no one else's word.
    for folder in chip_folders_of(door.entity_id()) {
        crate::stuck_disk::late_answers("chip", &folder).hash(&mut hasher);
    }
    also.hash(&mut hasher);
    extensions.parser_revision(issue_chip::generation().wrapping_add(hasher.finish())).plugin(Files { theme, door: door.clone(), root, also, at })
}

/// One file that a piece of code names and that is there.
pub(super) struct Chip {
    /// What a press hands to the window (`ChatView::open_said_path`): the path as it was written and the first line it named (`target_of`).
    said: String,
    /// The file's name, and the lines after it.
    name: String,
    lines: Option<String>,
    /// Where the file is, for the tip.
    path: PathBuf,
    /// The words of the link that this chip is made of, where it is one (`[the login screen](docs/login.png)`): they stand on the chip in the place of the file's name.
    words: Option<String>,
    /// The name of the folder that the file is in where that is one that the agent has besides the Thread's own: the same name in two repositories is two files, and the chip says which.
    repo: Option<String>,
}

/// The chip that a piece of code is, when it names a file of the Thread's folder `root` that is there: none for any other code. The disk is asked about no path but one that lies under `root`
/// (`is_there`); `open_target` and `file_ref` ask it nothing.
#[cfg(test)]
pub(super) fn chip_of(root: &Path, code: &str) -> Option<Chip> {
    chip_of_in(root, &[], code)
}

/// `chip_of` for a Thread whose agent has the folders `also` besides `root`: a file under one of them is a chip too, and says which folder it is in (`repo`). A path that is written whole is the file that it names, in
/// whichever folder; a path that is not is the agent's own folder's, as the agent reads it. The disk is asked about no path that does not lie under one of these folders, and each is asked under its own place
/// (`is_there`), so that one that does not answer holds up the others' chips no more than it holds up a frame.
pub(super) fn chip_of_in(root: &Path, also: &[PathBuf], code: &str) -> Option<Chip> {
    let wanted = file_ref(code)?;
    let (path, _) = turn::open_target(root, wanted.said)?;
    let held = crate::os_fs::first_holding(&path, std::iter::once(root).chain(also.iter().map(PathBuf::as_path)))?;
    if !is_there(held, &path) {
        return None;
    }
    let name = path.file_name()?.to_string_lossy().into_owned();
    let repo = (held != root).then(|| held.file_name().map_or_else(|| held.display().to_string(), |name| name.to_string_lossy().into_owned()));
    Some(Chip { said: target_of(wanted.said, wanted.lines.as_deref()), name, lines: wanted.lines, path, words: None, repo })
}

/// The most that the words of a link may be for the link to be a chip: longer words are a sentence, and stay the library's link.
const MOST_LINK_WORDS: usize = 48;

/// The words that a link's children say: what is typed and what is in code, with the marks of stress left out. False where there is something else among them (a picture, a break, a piece of HTML), which
/// a chip would take away: that link stays the library's.
fn link_words(nodes: &[markdown_ast::Node], out: &mut String) -> bool {
    nodes.iter().all(|node| match node {
        markdown_ast::Node::Text(text) => {
            out.push_str(&text.value);
            true
        }
        markdown_ast::Node::InlineCode(code) => {
            out.push_str(&code.value);
            true
        }
        markdown_ast::Node::Emphasis(inner) => link_words(&inner.children, out),
        markdown_ast::Node::Strong(inner) => link_words(&inner.children, out),
        markdown_ast::Node::Delete(inner) => link_words(&inner.children, out),
        _ => false,
    })
}

/// The chip that a link is, when its destination names a PICTURE of the Thread's folder that is there (`[the login screen](docs/login.png)`), so that the card of the picture can hang from it (`peek`): the
/// chip says what the link said, where that is short, and a press does what a press on the link did (it shows the picture). None for every other link, for a link whose words are a sentence, and for one
/// to a file that is no picture, which stay as the library sets them. The disk is asked what it is asked for a file in code (`chip_of`), and no more.
#[cfg(test)]
pub(super) fn picture_link_of(root: &Path, link: &markdown_ast::Link) -> Option<Chip> {
    picture_link_in(root, &[], link)
}

/// `picture_link_of` for a Thread whose agent has the folders `also` besides `root` (`chip_of_in`).
pub(super) fn picture_link_in(root: &Path, also: &[PathBuf], link: &markdown_ast::Link) -> Option<Chip> {
    let url = link.url.trim();
    if url.starts_with('#') || crate::links::allowed(url) {
        return None;
    }
    let decoded = if url.contains('%') { percent_decoded(url) } else { None };
    let wanted = file_ref(decoded.as_deref().unwrap_or(url))?;
    if wanted.lines.is_some() || !peek::is_worth_a_look(Path::new(wanted.said)) {
        return None;
    }
    let mut said = String::new();
    if !link_words(&link.children, &mut said) {
        return None;
    }
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    if crate::graphemes::head(&said, MOST_LINK_WORDS).len() < said.len() {
        return None;
    }
    let mut chip = chip_of_in(root, also, wanted.said)?;
    chip.words = (!said.is_empty()).then_some(said);
    Some(chip)
}

/// Whether the file is there, as the disk says it within a moment (`stuck_disk::files_among`): a message that names many files is parsed at once, and on a folder that does not answer each of them held the window for as long as
/// the system waits. The question is asked under the Thread's folder, so that all the chips of a Thread are ONE place: the first of them waits a moment, and the others, and the parse of every message after it, are
/// turned away at once while the folder is out; what was turned away goes in the next question, and what a folder says after the moment is kept for the words that are read again when it has said it (`with_files`).
/// A folder that has not answered is not known to hold the file: the words stay code, as they are for a file that is not there.
pub(super) fn is_there(root: &Path, path: &Path) -> bool {
    let groups = [(root.to_path_buf(), vec![path.to_path_buf()])];
    crate::stuck_disk::files_among_as_last_said("chip", &groups, Path::is_file).pop().and_then(|mut said| said.pop()).flatten().unwrap_or(false)
}

/// The plugin of the file chips: an inline code node that names a file that is there becomes a node of its own, drawn as one object in the line.
pub(super) struct Files {
    theme: Theme,
    /// The Thread's view: a press on a chip shows the file (`open_said_path`).
    door: WeakEntity<ChatView>,
    root: std::sync::Arc<PathBuf>,
    /// The folders that the Thread's agent has besides its own (`keep_also`).
    also: std::sync::Arc<Vec<PathBuf>>,
    /// Which words of the Thread these are (the kind of row and its number): the stop of a chip that the keyboard may come to is called by it and by the file, so that the same picture named in two messages is two stops.
    at: String,
}

impl MarkdownPlugin for Files {
    fn name(&self) -> &str {
        "file-chip"
    }

    fn parse(&self, node: &markdown_ast::Node, _cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        match node {
            markdown_ast::Node::InlineCode(code) => {
                let chip = chip_of_in(&self.root, &self.also, &code.value)?;
                Some(MarkdownNode::new("file-chip", chip).text(code.value.clone()))
            }
            markdown_ast::Node::Link(link) => {
                let chip = picture_link_in(&self.root, &self.also, link)?;
                let words = chip.words.clone().unwrap_or_else(|| chip.name.clone());
                Some(MarkdownNode::new("file-chip", chip).text(words))
            }
            _ => None,
        }
    }

    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match node.data::<Chip>() {
            Some(chip) => {
                let at = format!("{}-{}", self.at, node.source_range().map_or(0, |range| range.start));
                drawn(chip, self.theme, &self.root, &self.door, &at, window, cx)
            }
            None => div().child(node.as_text().to_string()).into_any_element(),
        }
    }
}

/// The chip: the picture of the file by its name, the name, and the lines when the code said them; a press shows the file. Where the file is a picture, the pointer at rest on the chip (and the keyboard
/// on it) brings the card of the picture (`peek`); where it is not, the pointer at rest says where the file is. It is `chat-file-chip-NAME` to a script. `at` is the place of the chip among the words
/// of the Thread, which tells two chips of one file apart.
fn drawn(chip: &Chip, theme: Theme, root: &std::sync::Arc<PathBuf>, door: &WeakEntity<ChatView>, at: &str, window: &mut Window, cx: &mut App) -> AnyElement {
    let (said, door) = (chip.said.clone(), door.clone());
    let name = chip.name.clone();
    let (menu_door, menu_said, menu_path) = (door.clone(), chip.said.clone(), chip.path.clone());
    let target = peek::is_worth_a_look(&chip.path).then(|| peek::Target::new(&chip.path, root));
    let looks = target.is_some();
    let press_door = door.clone();
    let element = div()
        .id(SharedString::from(format!("file-chip-{at}-{}", chip.path.display())))
        .h(px(issue_chip::CHIP_H))
        .px(px(S2))
        .flex()
        .items_center()
        .gap(px(S1))
        .bg(design::hover(&theme, Tone::Raised))
        .lit(&theme, Lit::Chip)
        .cursor_pointer()
        .text_size(px(META + 1.0))
        .text_color(theme.text)
        .on_click(move |_: &ClickEvent, _, cx| {
            press_door
                .update(cx, |this, cx| {
                    // A card that hangs from the chip is put away by the press that opens the picture, so that it does not stand over it.
                    if looks {
                        this.peek_dismiss(cx);
                    }
                    this.open_said_path(&said, cx)
                })
                .ok();
        })
        // The right button is the menu of the file (`open_file_menu`), and the answer's own menu does not open over it (`picture_menu::handed` does the same for a picture).
        .on_mouse_down(gpui_kit::MouseButton::Right, |_, _, cx| cx.stop_propagation())
        .on_mouse_up(gpui_kit::MouseButton::Right, move |event: &gpui_kit::MouseUpEvent, window, cx| {
            cx.stop_propagation();
            let (path, said, at) = (menu_path.clone(), menu_said.clone(), event.position);
            menu_door.update(cx, |this, cx| this.open_file_menu(path, said, at, window, cx)).ok();
        });
    let element = match target {
        // A file that is no picture says where it is when the pointer has come to rest on it.
        None => element.tooltip(widgets::tip_of(chip.path.strip_prefix(root.as_path()).unwrap_or(&chip.path).display().to_string(), None, theme)),
        Some(target) => {
            // The card says where the file is, so the tip does not: two sets of the same words at once are one too many. The keyboard may come to the chip, and the card is asked for where it does.
            let stop_name = format!("peek-{at}");
            let stop = door.read_with(&*cx, |this, cx| this.stop_handle(&stop_name, cx)).ok();
            let listens = door.read_with(&*cx, |this, _| this.peek.listens(&stop_name)).unwrap_or(true);
            if let (Some(stop), false) = (&stop, listens) {
                let (door, stop, target, stop_name) = (door.clone(), stop.clone(), target.clone(), stop_name.clone());
                window.defer(cx, move |window, cx| {
                    door.update(cx, |this, cx| this.peek_watch(&stop_name, &target, &stop, window, cx)).ok();
                });
            }
            let element = match &stop {
                Some(stop) => crate::controls::key_stop(element, stop, stop_name, &theme),
                None => element,
            };
            let (here, moved, scrolled) = (door.clone(), door.clone(), door.clone());
            let (inside, moving) = (target.clone(), target);
            element
                // A key (Escape among them) does not end the hover: a card that Escape put away stays away while the pointer is on the chip, and does not come back with the next tremor of a hand.
                .hover_listener_mode(gpui_kit::HoverListenerMode::InputModalityIndependent)
                .on_hover(move |hovered: &bool, _, cx| {
                    let hovered = *hovered;
                    here.update(cx, |this, cx| this.peek_hover(&inside, hovered, cx)).ok();
                })
                .on_mouse_move(move |_, _, cx| {
                    moved.update(cx, |this, cx| this.peek_moved(&moving, cx)).ok();
                })
                // A wheel over the chip moves the list under the pointer: the wait for the pointer to rest is called off, as the card is put away where it is up (`peek_layer`).
                .on_scroll(move |_: &gpui_kit::ScrollEvent, _, cx| {
                    scrolled
                        .update(cx, |this, cx| {
                            this.peek_end(cx);
                        })
                        .ok();
                })
                .child(peek::say_where(chip.path.clone(), stop, door.clone()))
        }
    };
    let label = chip.words.clone().unwrap_or_else(|| chip.name.clone());
    named(
        element
            .child(div().flex_none().child(glyph(crate::files_list::icon_small_of(&chip.name, false), crate::controls::ICON_SMALL, dim(theme))))
            .child(SharedString::from(label))
            .children(chip.repo.clone().map(|repo| div().flex_none().text_color(dim(theme)).child(SharedString::from(format!("\u{b7} {repo}")))))
            .children(chip.lines.clone().map(|lines| div().flex_none().text_color(dim(theme)).child(SharedString::from(lines)))),
        move || format!("chat-file-chip-{name}"),
    )
    .into_any_element()
}

impl ChatView {
    /// The menu of a file chip (`chat-file-menu`), where the right button is let go on it: `Open` shows the file, as a press does, `Add to the Thread` puts it in the field as a file that goes along with the
    /// next message (b3267), a line `Open with TITLE` for each viewer of a running plugin that takes the file (`viewer_lines`), and `Copy path`, which puts its path on the clipboard.
    pub(super) fn open_file_menu(&mut self, path: PathBuf, said: String, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let door = cx.weak_entity();
        let viewers = self.viewer_lines(&path, cx);
        let (open_door, add_door) = (door.clone(), door.clone());
        let (add_path, copied, open_said) = (path.clone(), path.display().to_string(), said);
        let mut lines = vec![
            Line::new(tr!("Open"), "open", move |_, cx| {
                open_door.update(cx, |this, cx| this.open_said_path(&open_said, cx)).ok();
            }),
            Line::new(tr!("Add to the Thread"), "add", move |_, cx| {
                add_door.update(cx, |this, cx| this.attach(std::slice::from_ref(&add_path), cx)).ok();
            }),
        ];
        lines.extend(viewers.into_iter().map(|viewer| {
            let (door, path) = (door.clone(), path.clone());
            Line::new(viewer.label.clone(), format!("view-{}-{}", viewer.plugin, viewer.viewer), move |_, cx| {
                door.update(cx, |this, cx| this.open_path_with(&path, &viewer, cx)).ok();
            })
        }));
        lines.push(Line::new(tr!("Copy path"), "copy", move |_, cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(copied.clone()))));
        self.open_small_menu("chat-file-menu", at, lines, window, cx);
    }
}

#[cfg(test)]
mod picture_links_tests;
#[cfg(test)]
mod probe_scope_tests;
#[cfg(test)]
mod repo_chips_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn said(code: &str) -> Option<(&str, Option<String>)> {
        file_ref(code).map(|each| (each.said, each.lines))
    }

    #[test]
    fn code_that_reads_like_the_name_of_a_file_is_one_with_its_lines() {
        assert_eq!(said("src/main.rs"), Some(("src/main.rs", None)));
        assert_eq!(said("Cargo.toml"), Some(("Cargo.toml", None)));
        assert_eq!(said(".gitignore"), Some((".gitignore", None)));
        assert_eq!(said("./a/b.ts"), Some(("./a/b.ts", None)));
        assert_eq!(said("src/main.rs:12"), Some(("src/main.rs", Some("12".into()))));
        assert_eq!(said("src/main.rs:12:5"), Some(("src/main.rs", Some("12".into()))));
        assert_eq!(said("src/main.rs:12-20"), Some(("src/main.rs", Some("12-20".into()))));
        assert_eq!(said("src/main.rs#L12"), Some(("src/main.rs", Some("12".into()))));
        assert_eq!(said("src/main.rs#L12-L20"), Some(("src/main.rs", Some("12-20".into()))));
        assert_eq!(said("docs/notes"), Some(("docs/notes", None)), "a path with a separator may be a file with no extension; the disk says");
    }

    /// Mended to the new fact: a word with a blank in it was never a file (`a b.rs` was in the list of the words that are none), so a file in a folder of a Mac that has a space in its name
    /// (`My Drive/notes.md`) was no chip and no link. It is one now where an extension ends the word and the disk says the file is there (`Files::parse`).
    #[test]
    fn a_blank_is_a_letter_of_the_name_where_an_extension_ends_the_word() {
        assert_eq!(said("My Docs/notes.md"), Some(("My Docs/notes.md", None)));
        assert_eq!(said("a b.rs"), Some(("a b.rs", None)));
        assert_eq!(said("Application Support/app.json:12"), Some(("Application Support/app.json", Some("12".into()))));
        assert_eq!(said("My Docs/a b.md#L3-L9"), Some(("My Docs/a b.md", Some("3-9".into()))));
        assert_eq!(file_of_link("My Docs/notes.md").as_deref(), Some("My Docs/notes.md"));
        assert_eq!(file_of_link("My Docs/notes.md#L7").as_deref(), Some("My Docs/notes.md:7"));
        // No extension at the end, another kind of white space, a place that is no line: still no file.
        for code in ["My Docs/notes", "x + y", "cargo build", "run it.", "a\tb.rs", "a\u{a0}b.rs", "a b.rs extra", "two words.rs:x", "my docs/", "a b.rs\nc.rs"] {
            assert_eq!(said(code), None, "{code:?}");
        }
    }

    /// The space before AM or PM in the name of a screenshot of macOS is U+202F, not a plain space, so a word with it was no file; it is a blank of a name now, like the plain one.
    #[test]
    fn the_narrow_blank_of_a_screenshots_name_is_a_blank_of_a_name_like_the_plain_one() {
        let shot = "Screenshot 2026-12-10 at 2.41.02\u{202f}PM.png";
        assert_eq!(said(shot), Some((shot, None)));
        assert_eq!(said("Desktop/Screenshot 2026-12-10 at 2.41.02\u{202f}PM.png:3"), Some(("Desktop/Screenshot 2026-12-10 at 2.41.02\u{202f}PM.png", Some("3".into()))));
        assert_eq!(file_of_link(shot).as_deref(), Some(shot));
        assert_eq!(file_of_link("Screenshot%202026-12-10%20at%202.41.02%E2%80%AFPM.png").as_deref(), Some(shot));
        // Where no extension ends the word, and for the other blanks that stand between words: still no file.
        for code in ["Desktop/a\u{202f}b", "a\u{a0}b.rs", "a\u{2009}b.rs", "a\u{202f}b.rs extra", "x\u{202f}+\u{202f}y"] {
            assert_eq!(said(code), None, "{code:?}");
        }
    }

    #[test]
    fn a_hash_that_no_line_follows_is_a_letter_of_the_name_unless_the_extension_of_a_file_stands_before_it() {
        // Other apps mended `files with # in their path`; the anchor of a page after its extension stays no file.
        assert_eq!(said("notes#1.md"), Some(("notes#1.md", None)));
        assert_eq!(said("docs/C#/Program.cs"), Some(("docs/C#/Program.cs", None)));
        assert_eq!(said("src/a#b.rs#L12"), Some(("src/a#b.rs", Some("12".into()))), "a line after the last hash is still the line");
        assert_eq!(said("page.md#install"), None, "an anchor after the extension is a place in a page");
        assert_eq!(said("README#usage"), None);
        assert_eq!(said("issue#42"), None, "a number after a word that is no file is no line of a file");
        assert_eq!(file_of_link("docs/a#b.md").as_deref(), Some("docs/a#b.md"));
        assert_eq!(file_of_link("page.md#install"), None);
    }

    #[test]
    fn a_column_after_the_line_of_a_hash_place_is_not_said_and_does_not_stop_the_chip() {
        // GitHub names a column too: `#L12C5`, and a range `#L12C5-L14C8`.
        assert_eq!(said("src/main.rs#L12C5"), Some(("src/main.rs", Some("12".into()))));
        assert_eq!(said("src/main.rs#L12C5-L14C8"), Some(("src/main.rs", Some("12-14".into()))));
        assert_eq!(said("src/main.rs#L12-L14C8"), Some(("src/main.rs", Some("12-14".into()))));
        for code in ["a.rs#L12Cx", "a.rs#LC5", "a.rs#L12C"] {
            assert_eq!(said(code), None, "{code:?}");
        }
    }

    #[test]
    fn code_that_is_not_the_name_of_a_file_is_none() {
        for code in [
            "", "a", "ab", "foo", "self", "x + y", "foo(bar)", "Vec<String>", "a=b.c", "--flag", "-x.rs", "https://a.org/b.rs", "std::fs::read", "127.0.0.1:8080", "1.2.3", "v1.2", "...", "src/", "~", "~5.rs", "~user/a.rs", "~~/a.rs", "$HOME/a.rs",
            "a.rs:x", "a.rs:", "a.rs#L", "a.rs:1-", "@scope/pkg", "a,b.rs", "{a}.rs",
        ] {
            assert_eq!(said(code), None, "{code:?}");
        }
        assert_eq!(said(&format!("{}.rs", "a".repeat(MOST_WORD))), None, "a word that long is no file");
    }

    #[test]
    fn the_pair_that_opens_a_part_of_a_routers_path_is_part_of_the_name_of_a_file() {
        for (code, name, lines) in [
            ("app/[id]/page.tsx", "app/[id]/page.tsx", None),
            ("app/(auth)/login/page.tsx:12", "app/(auth)/login/page.tsx", Some("12")),
            ("src/routes/[slug]/+page.svelte#L3-L9", "src/routes/[slug]/+page.svelte", Some("3-9")),
            ("app/docs/[...slug]/page.tsx", "app/docs/[...slug]/page.tsx", None),
            ("app/[[...slug]]/page.tsx", "app/[[...slug]]/page.tsx", None),
            ("pages/posts/[id].tsx:5:3", "pages/posts/[id].tsx", Some("5")),
            ("app/(.)photo/[id]/page.tsx", "app/(.)photo/[id]/page.tsx", None),
            ("[id]/page.tsx", "[id]/page.tsx", None),
        ] {
            assert_eq!(said(code), Some((name, lines.map(str::to_string))), "{code:?}");
        }
    }

    #[test]
    fn a_bracket_that_is_not_such_a_pair_still_makes_code_no_file() {
        for code in [
            "a[0].rs", "arr[i]/x.rs", "app/[id/page.tsx", "app/id]/page.tsx", "app/[]/page.tsx", "app/[a b]/page.tsx", "app/[[id]/page.tsx", "app/[id]]/page.tsx", "app/[[[id]]]/page.tsx",
            "app/[id](x)/page.tsx", "src/foo(bar).rs", "x/[a+b]/y.rs",
        ] {
            assert_eq!(said(code), None, "{code:?}");
        }
    }

    /// Mended to the new fact: `~/a.rs` was refused as no file, and a link `[~/.zshrc](~/.zshrc)` of an answer did nothing when pressed; it is a file below the home folder (`turn::open_target`).
    #[cfg(unix)]
    #[test]
    fn a_path_that_begins_with_a_tilde_and_a_slash_is_the_name_of_a_file_below_the_home_folder() {
        assert_eq!(said("~/a.rs"), Some(("~/a.rs", None)));
        assert_eq!(said("~/.zshrc"), Some(("~/.zshrc", None)));
        assert_eq!(said("~/.config/app/a.toml:12"), Some(("~/.config/app/a.toml", Some("12".into()))));
        assert_eq!(said("~/notes/a.md#L3-L9"), Some(("~/notes/a.md", Some("3-9".into()))));
        assert_eq!(file_of_link("~/.zshrc").as_deref(), Some("~/.zshrc"), "a link whose destination is such a path is a file link");
        assert_eq!(file_of_link("~user/a.rs"), None);
    }
}
