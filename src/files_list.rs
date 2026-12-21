//! The rows of the files, as the tree of the component library is given them.
//!
//! `files::Tree` is what knows which folders are open and what is in them, here or on
//! another computer. The library's tree is only the view of it: it draws the rows that
//! are in sight and no others (a project with a few thousand open files costs what a
//! screenful does), keeps the one that is picked, has the scrollbar, and tells the
//! roles of its rows to what reads the screen aloud. It is handed the rows as nested
//! items, made again whenever what they show is not what it was.

use crate::assets;
use crate::design::{self, Tone};
use crate::files::{Mark, Row, Tree as Files};
use crate::probe;
use crate::theme::Theme;
use crate::widgets;
use crate::workspace::glyph;
use gpui_kit::base::Tree as Rows;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tree::{TreeEntry, TreeItem, TreeState};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, Modifiers, MouseButton, ParentElement as _, Pixels, Point, SharedString,
    ScrollStrategy, StatefulInteractiveElement as _, StyleRefinement, Styled as _, UniformListScrollHandle, Window, div, linear_color_stop, linear_gradient, };
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use crate::design::{Form, Shaped};

/// Goes between a folder and what is in its place when there is nothing to show: a row
/// that is not a file or a folder has no path of its own. It is the zero, the one mark
/// that no name of a file or a folder can have on any system.
const STAND_IN: char = '\0';

/// How git says a file stands, how much of a folder has changed, and whether the row is a
/// link, as they were when the rows were made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub mark: Option<Mark>,
    pub below: usize,
    /// The row is a link (`disk::Entry::link`): a link to a folder opens as a folder does, and its row says what it is.
    pub link: bool,
    /// Where a link points, as the row says it after the name (`disk::Entry::target`), on one line.
    pub target: Option<SharedString>,
    /// The row is a folder that is open and has not been read yet (the note that it is being read stands under it): its picture is a ring until what is in it has come.
    pub waiting: bool,
    /// The row is something that the ignore files of the project leave out (`disk::Entry::ignored`): it is drawn at `IGNORED_OPACITY` of its ink.
    pub ignored: bool,
}

/// How much of its ink a row that the ignore files leave out is drawn in: it is in the folder and it is not the project's, so it is a little quieter than the rows around it.
pub const IGNORED_OPACITY: f32 = 0.8;

/// What each row of the tree is marked with, by the id of the row.
pub type Looks = Rc<RefCell<HashMap<SharedString, Look>>>;

/// Goes between the text that a path is shown as and the letters that it is written with, for a path that has a name which is not text.
const NOT_TEXT: char = '\u{1e}';

/// The path as text that tells it from every other: the path itself when it is text, as it always was. A name with a letter that no text has (a Unix file name of any bytes, a Windows one
/// with half of a pair of letters) is told as the text that it is lossily made into, and then the letters that it has, so that two such names do not have one id.
fn text_of(path: &Path) -> String {
    match path.to_str() {
        Some(text) => text.to_string(),
        None => format!("{}{NOT_TEXT}{}", path.to_string_lossy(), letters_of(path)),
    }
}

/// The letters of a path, one number for each, as it is held by the system that this program runs on.
#[cfg(windows)]
fn letters_of(path: &Path) -> String {
    use std::os::windows::ffi::OsStrExt as _;
    path.as_os_str().encode_wide().map(|unit| format!("{unit:04x}")).collect()
}

#[cfg(unix)]
fn letters_of(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt as _;
    path.as_os_str().as_bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What a row is told apart from the others by: the path of a file or a folder.
pub fn id_of(path: &Path) -> SharedString {
    SharedString::from(text_of(path))
}

/// The family of a file, as far as a picture says it when no type of `types::ROWS` has the file: told by its name (a lock file is one by what it is
/// called, and a dotfile has no extension to speak of), and then by its extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Code,
    Text,
    Image,
    Config,
    Lock,
    Plain,
    /// A file of rows and columns (`.csv`, `.tsv`): the viewer shows it as a table.
    Table,
}

impl Kind {
    pub fn of(name: &str) -> Kind {
        // Of a path (the files that have changed are listed with the folders they are in) it is the last part that says.
        let lower = crate::os_paths::name_of(name).to_ascii_lowercase();
        let lower = lower.as_str();
        if lower.ends_with(".lock") || lower.ends_with(".lockb") || lower.ends_with("-lock.json") || lower.ends_with("-lock.yaml") || lower == "go.sum" {
            return Kind::Lock;
        }
        match lower {
            "dockerfile" | "makefile" | "justfile" | "rakefile" | "cmakelists.txt" | ".gitignore" | ".gitattributes" | ".gitmodules" | ".editorconfig"
            | ".dockerignore" => return Kind::Config,
            "license" | "licence" | "readme" | "changelog" | "authors" | "notice" | "copying" | "contributing" => return Kind::Text,
            _ => {}
        }
        if lower.starts_with(".env") {
            return Kind::Config;
        }
        match lower.rsplit_once('.') {
            Some((stem, extension)) if !stem.is_empty() => Kind::by_extension(extension),
            Some(_) => Kind::Config,
            None => Kind::Plain,
        }
    }

    fn by_extension(extension: &str) -> Kind {
        match extension {
            "rs" | "py" | "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "go" | "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" | "java" | "kt" | "kts"
            | "swift" | "m" | "mm" | "rb" | "php" | "sh" | "bash" | "zsh" | "fish" | "lua" | "zig" | "cs" | "scala" | "ex" | "exs" | "erl" | "hs"
            | "ml" | "mli" | "sql" | "css" | "scss" | "sass" | "less" | "html" | "htm" | "vue" | "svelte" | "dart" | "r" | "pl" | "pm" | "clj" | "nim"
            | "jl" | "tf" | "proto" | "graphql" | "gql" | "wgsl" | "glsl" | "metal" | "asm" | "bat" | "ps1" | "gradle" | "vim" | "el" => Kind::Code,
            "md" | "markdown" | "mdx" | "txt" | "rst" | "adoc" | "org" | "tex" | "log" | "rtf" => Kind::Text,
            "csv" | "tsv" => Kind::Table,
            "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "ico" | "icns" | "bmp" | "tif" | "tiff" | "avif" | "heic" => Kind::Image,
            "json" | "jsonc" | "json5" | "toml" | "yaml" | "yml" | "ini" | "cfg" | "conf" | "plist" | "xml" | "properties" | "env" | "mod" | "xcconfig"
            | "entitlements" | "code-workspace" => Kind::Config,
            _ => Kind::Plain,
        }
    }

    /// The picture of it.
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Code => assets::FILE_CODE,
            Kind::Text => assets::FILE_TEXT,
            Kind::Image => assets::FILE_IMAGE,
            Kind::Config => assets::FILE_CONFIG,
            Kind::Lock => assets::FILE_LOCK,
            Kind::Plain => assets::FILE,
            Kind::Table => assets::FILE_TABLE,
        }
    }
}

/// The picture before the name of a file or a folder, said once for every list of them: the rows of the tree here, and the rows that the
/// `@` of a Thread's field offers (`chat_ui::offer_icon`), so the same file wears the same picture in both. A file has the picture of its type
/// where `types::ROWS` has one for its name, and else that of its family (`Kind`: a type that is not known has the plain page), and a folder has
/// its own, open when `open`.
pub fn icon_of(name: &str, dir: bool, open: bool) -> &'static str {
    match (dir, open) {
        (false, _) => types::find(name).map_or_else(|| Kind::of(name).icon(), |row| row.picture),
        (true, true) => assets::FOLDER_OPEN,
        (true, false) => assets::FOLDER,
    }
}

/// The same picture for the small size, 12 points beside a name in a Thread (the `@` offers, the chips, the cards of the files that an agent read or changed): a type that
/// has letters in its picture has one letter or none there, because more are not read at that size (`types::small_picture`). A folder, and a file that no row has, are as in
/// `icon_of`.
pub fn icon_small_of(name: &str, dir: bool) -> &'static str {
    match (dir, types::find(name)) {
        (false, Some(row)) => types::small_picture(row),
        _ => icon_of(name, dir, false),
    }
}

/// The ink of the glyph of a file or a folder, said once for the tree here and for the rows of the Changes list (`file_icons`, build148): the quiet ink of
/// the row, a folder's a little brighter than a file's, in `Calm` and for a type that has no tint; in `Colour` the tint of its type (`file_icon_colour`).
pub fn icon_ink(icons: crate::config::FileIcons, name: &str, dir: bool, theme: &Theme) -> gpui_kit::Hsla {
    let calm = if dir { theme.text_dim } else { theme.text_faint };
    match icons {
        crate::config::FileIcons::Calm => calm,
        crate::config::FileIcons::Colour => crate::file_icon_colour::ink(name, dir, theme).unwrap_or(calm),
    }
}

/// Whether a row is a file or a folder, and not a note that stands where one would be.
pub fn is_path(id: &str) -> bool {
    !id.contains(STAND_IN)
}

/// A summary of what the rows show: what they are made of, whether a link, how deep, whether open, and
/// what git says of them. When it is the same, the rows are the same.
pub fn signature(tree: &Files, rows: &[Row], here: Option<&Path>, listed: bool) -> u64 {
    let mut hasher = DefaultHasher::new();
    (listed, here).hash(&mut hasher);
    for row in rows {
        match row {
            Row::Item { entry, depth, open } => (0u8, &entry.path, &entry.name, entry.dir, entry.link, &entry.target, entry.ignored, depth, open).hash(&mut hasher),
            Row::More { count, depth } => (1u8, count, depth).hash(&mut hasher),
            Row::Waiting { depth } => (2u8, depth).hash(&mut hasher),
            Row::Shut { depth, why } => (3u8, depth, why).hash(&mut hasher),
        }
    }
    for change in tree.changes() {
        (&change.path, change.mark).hash(&mut hasher);
    }
    hasher.finish()
}

/// The rows as the library has them: a folder holds what is in it, a folder that is
/// shut holds a row that is not shown (a folder without anything in it would be taken
/// for a file), and what stands for more than is listed, or for what has not come yet,
/// is a row that cannot be picked.
pub fn items(rows: &[Row], root: &Path) -> Vec<TreeItem> {
    level(rows, &mut 0, 0, root)
}

fn level(rows: &[Row], at: &mut usize, depth: usize, parent: &Path) -> Vec<TreeItem> {
    let mut items = Vec::new();
    while let Some(row) = rows.get(*at) {
        match row {
            Row::Item { entry, depth: at_depth, open } => {
                if *at_depth < depth {
                    break;
                }
                *at += 1;
                let mut item = TreeItem::new(id_of(&entry.path), crate::graphemes::on_one_line(&entry.name).into_owned());
                if entry.dir {
                    let mut inside = if *open { level(rows, at, at_depth + 1, &entry.path) } else { Vec::new() };
                    if inside.is_empty() {
                        let (what, said) = if *open { ("empty", tr!("Empty")) } else { ("shut", "") };
                        let id = format!("{}{STAND_IN}{what}", text_of(&entry.path));
                        inside.push(TreeItem::new(id, said).disabled(true));
                    }
                    item = item.children(inside).expanded(*open);
                }
                items.push(item);
            }
            Row::More { count, depth: at_depth } => {
                if *at_depth < depth {
                    break;
                }
                *at += 1;
                let id = format!("{}{STAND_IN}more", text_of(parent));
                items.push(TreeItem::new(id, tr_f!("and {count} more", count = count)).disabled(true));
            }
            Row::Waiting { depth: at_depth } => {
                if *at_depth < depth {
                    break;
                }
                *at += 1;
                let id = format!("{}{STAND_IN}waiting", text_of(parent));
                items.push(TreeItem::new(id, tr!("Reading\u{2026}")).disabled(true));
            }
            Row::Shut { depth: at_depth, why } => {
                if *at_depth < depth {
                    break;
                }
                *at += 1;
                // The id carries the reason itself: a folder is shut in one way at a time, so it is its own, and the row needs no word of ours for it.
                let id = format!("{}{STAND_IN}{why:?}", text_of(parent));
                items.push(TreeItem::new(id, shut_words(*why)).disabled(true));
            }
        }
    }
    items
}

/// What a folder that cannot be opened says in the place of what it holds: it is not empty, it is not known what is in it.
pub(crate) fn shut_words(why: std::io::ErrorKind) -> String {
    match why {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::NotFound => {
            tr_f!("The folder did not open: {why}", why = crate::io_words::why(&std::io::Error::from(why)))
        }
        _ => tr!("The folder did not open").to_string(),
    }
}

/// What git says of each file and folder of the rows, and which of them are links and where those lead.
pub fn looks(tree: &Files, rows: &[Row]) -> HashMap<SharedString, Look> {
    let mut looks = HashMap::new();
    for (at, row) in rows.iter().enumerate() {
        if let Row::Item { entry, open, .. } = row {
            let waiting = entry.dir && *open && matches!(rows.get(at + 1), Some(Row::Waiting { .. }));
            let look = Look {
                mark: tree.mark_of(&entry.path),
                below: if entry.dir { tree.changed_under(&entry.path) } else { 0 },
                link: entry.link,
                // A link's own text can hold a break or a tab like any name (it is whatever was written in it), and a row is one line.
                target: entry.target.as_deref().map(|target| SharedString::from(crate::graphemes::on_one_line(target).into_owned())),
                waiting,
                ignored: entry.ignored,
            };
            if look != Look::default() {
                looks.insert(id_of(&entry.path), look);
            }
        }
    }
    looks
}

mod sticky;
pub(crate) mod types;
#[cfg(test)]
mod shut_note_tests;

/// What a click on a file means, by the keys held with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// Nothing held: the file is read.
    Read,
    /// The secondary key (⌘, or Ctrl elsewhere): the file is picked with others, or let go of, and is not read.
    Pick,
    /// Shift: every file from the one that was clicked last to this one is picked. It wins over the secondary key, since a
    /// range only adds to what is picked.
    Range,
    /// The copy of an open folder that sticks to the top of the list (b5188) was pressed: the folder is shut, as its own row would shut it.
    Fold,
}

impl Click {
    pub fn of(modifiers: Modifiers, cx: &App) -> Click {
        if modifiers.shift {
            Click::Range
        } else if modifiers.secondary(cx) {
            Click::Pick
        } else {
            Click::Read
        }
    }
}

/// What is done when a file is clicked: it is told which, and how (see `Click`).
pub type Clicked = Rc<dyn Fn(&Path, Click, &mut Window, &mut App)>;

/// What is done when the right button is pressed on a file or a folder: which, whether it is a folder, and where.
pub type Menu = Rc<dyn Fn(PathBuf, bool, Point<Pixels>, &mut Window, &mut App)>;

/// A folder that is opening or shutting (`workspace::files_view_unfold`), as far as the rows need to know to be drawn. The tree of the library is a list of rows of one height, so the move is
/// made of what it can do: the rows of the run under the folder are given to it as far as the run has grown, the one that is part-way shows a part of its height, the run is as clear as it
/// has grown, the rows after the run stand a part of a row higher than their place so that they follow the run's end, and the arrow of the folder is turned as far as it has gone.
#[derive(Clone, Debug, PartialEq)]
pub struct Moving {
    /// The id of the folder's row.
    pub folder: SharedString,
    /// Whether the folder is open as it will be when the move is over.
    pub open: bool,
    /// Where the first row of the run is in the list, and how many rows of the run the list has now.
    pub first: usize,
    pub fed: usize,
    /// How tall the run is, in rows.
    pub rows: f32,
    /// How far, in rows, the rows after the run stand above their place.
    pub lift: f32,
    /// How clear the run is, 0 to 1.
    pub clear: f32,
    /// How far the arrow of the folder has turned towards open, 0 to 1.
    pub turn: f32,
}

impl Moving {
    /// The share of its height that row `ix` of the list shows, when it is a row of the run: the rows before the one that is part-way show all of theirs.
    pub fn share(&self, ix: usize) -> Option<f32> {
        (ix >= self.first && ix < self.first + self.fed).then(|| (self.rows - (ix - self.first) as f32).clamp(0.0, 1.0))
    }

    /// How far, in rows, row `ix` of the list stands above its place: the rows after the run do, by the part of a row that the last row of the run is not showing.
    pub fn lift_of(&self, ix: usize) -> f32 {
        if ix >= self.first + self.fed { self.lift } else { 0.0 }
    }
}

/// What a row needs to be drawn and to do what it is asked.
pub struct Shown {
    pub theme: Theme,
    pub root: PathBuf,
    /// Only the files that have changed are listed: each by its path, and not in the folders it is in.
    pub listed: bool,
    pub looks: Looks,
    /// The files that are picked, to be sent together: they are tinted and have a tick where a file has its gap.
    pub chosen: Rc<HashSet<PathBuf>>,
    /// Whether the tree itself has the keyboard, so that the selected row wears the focus ring.
    pub focused: bool,
    /// Whether the menu of a file is open over the panel, so that the mark of a row keeps out of its way.
    pub menu_open: bool,
    /// A file was clicked.
    pub clicked: Clicked,
    /// The right button was pressed on a file or a folder.
    pub menu: Menu,
    /// How wide the panel is, in design points; a name wider than its row has its middle taken out (`shown_name`). Nothing (0) cuts nothing.
    pub width: f32,
    /// How the glyph of a file or a folder is inked (`file_icons`, build148): `Calm` is the quiet ink of the row, `Colour` the tint of its type
    /// (`file_icon_colour`), and a type that has none keeps the ink of the row.
    pub icons: crate::config::FileIcons,
    /// The folder that is opening or shutting, while one is.
    pub moving: Option<Moving>,
}

/// What the box of the tree leaves at each side of a row (`px(6.0)` in `render_files`).
const BOX_SIDE: f32 = 6.0;

/// What is taken off the room that `name_room` works out, so that a name is cut a little early and never left a little too wide for the end of
/// the row to clip: the row's own `truncate` stays under the cut for what the sum gets wrong.
const ROOM_MARGIN: f32 = 4.0;

/// How wide the box of one mark after a name is, in design points: git's letter has one and so does the mark of a link, so that the letters stand in one column at the end of the rows.
const MARK_BOX: f32 = 14.0;

/// What the mark of a link takes of the room of a name: its box and the gap before it.
const LINK_ROOM: f32 = design::XS + MARK_BOX;

/// How big the letters of a name are, in design points.
pub const NAME_SIZE: f32 = 13.0;

/// How far each level of folders stands in from the one over it, in design points: the middle of a folder's picture is where the guide of the level under it is drawn.
pub const INDENT: f32 = 14.0;

/// Where the guides of a row that is `level` folders deep stand, in design points from the row's left edge: one for each folder over it (the root row of the tree is the first), under the
/// middle of that folder's picture, so that each is a hairline of one point and the rows one over another make one line down the tree (design65, his A949j).
pub fn guide_xs(level: usize) -> Vec<f32> {
    (0..level).map(|folder| design::SM + folder as f32 * INDENT + crate::controls::ICON / 2.0).collect()
}

/// How wide the name of a changed file may be in the list of the changes before its folders (the name's own `max_w` in `row`).
const LISTED_NAME_MOST: f32 = 150.0;

/// How many points of a row are for the words of its name, where the panel is `panel` points wide, the row is `depth` folders deep and `after`
/// points stand after the name (git's letter or its dot, and the gap before it): what is left of the width when the box of the tree, the
/// row's own padding, the picture and its gap have taken theirs. In design points, as the panel's width is.
fn name_room(panel: f32, depth: usize, after: f32) -> f32 {
    let before = design::SM + depth as f32 * INDENT + crate::controls::ICON + design::XS;
    (panel - 2.0 * BOX_SIDE - before - design::SM - after - ROOM_MARGIN).max(0.0)
}

/// How wide `text` is when it is set on one line at `size` points, in the real points it is drawn at.
fn text_width(window: &Window, text: &str, size: f32) -> f32 {
    let run = window.text_style().to_run(text.len());
    f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(size), &[run], None).width)
}

/// How wide `text` is when it is set on one line as a name is, in the real points it is drawn at.
fn name_width(window: &Window, text: &str) -> f32 {
    text_width(window, text, NAME_SIZE)
}

/// The size of the words of a row that stands where a file or a folder would be.
const NOTE_SIZE: f32 = 11.5;

/// The words of a row that stands where a file or a folder would be, as one line of the panel holds them: all of them where `fits` says they do, else what comes before the colon
/// (`The folder did not open`; the cause is what follows it), which is a row's own `truncate` to cut where even that is too wide. The whole line is the row's tooltip then (`name_tip`).
fn note_shown(words: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(words) {
        return words.to_string();
    }
    words.split_once(':').map_or(words, |(lead, _)| lead).to_string()
}

/// `note_shown` for a panel that is `width` design points wide, where the row is `depth` folders deep and has no picture before its words (0 where the width is not known: nothing is cut).
fn note_words(window: &Window, words: &str, width: f32, depth: usize) -> String {
    if width <= 0.0 {
        return words.to_string();
    }
    let room = crate::scale::lens(name_room(width, depth, 0.0) + crate::controls::ICON + design::XS);
    note_shown(words, |text| text_width(window, text, NOTE_SIZE) <= room + 0.5)
}

/// The name of a row as it is drawn: the whole name where it is no wider than `room` design points, else its middle taken out and its
/// extension kept (`graphemes::middle_to_fit`), so that `report-final-version-2.pdf` shows what it is and what it ends in. The room is
/// compared with the width of the text as it is set (a wide letter is wide, `i` is narrow), at the size that the interface is drawn at now.
fn shown_name(window: &Window, name: &str, room: f32) -> String {
    let room = crate::scale::lens(room);
    crate::graphemes::middle_to_fit(name, |text| name_width(window, text) <= room + 0.5)
}

/// The words that a row shows for `name` in a panel that is `width` design points wide (0 where the width is not known, and then nothing is cut).
/// A row of the tree has what `name_room` leaves of the panel, after the letter of its mark or the dot of the changes below it (`marked`,
/// `below`) and the `depth` folders it is in; a row of the list of the changes has the name's own `LISTED_NAME_MOST`, because the folders
/// follow the name on that row.
fn row_name(window: &Window, name: String, width: f32, listed: bool, depth: usize, marked: bool, below: usize) -> String {
    if width <= 0.0 {
        return name;
    }
    let after = if marked { design::XS + MARK_BOX } else if below > 0 { 2.0 * design::XS + 6.0 } else { 0.0 };
    let room = if listed { LISTED_NAME_MOST } else { name_room(width, depth, after) };
    shown_name(window, &name, room)
}

/// The width that the name of a row is cut to fit, for a panel that is `width` design points wide: the panel's own, less what the mark of a link takes where the row is one (it stands
/// after the name as git's letter does, and the room of its box is taken off the name's as the letter's is). A width that is not known (0) is still not known, and cuts nothing.
fn name_panel(width: f32, link: bool) -> f32 {
    if link && width > 0.0 { (width - LINK_ROOM).max(1.0) } else { width }
}

/// What the tooltip of a row's name says (b322): the whole name, and only where the row shows less of it (`row_name` took its middle out). A
/// name that is shown whole has nothing to add, and a tip that repeated it would only be in the way.
fn name_tip(whole: &str, shown: &str) -> Option<String> {
    (shown != whole).then(|| whole.trim_end_matches('/').to_string())
}

/// How tall the fade is at the foot of the folders that stick, and at the top of a list that has been scrolled, in design points.
const STICKY_FADE: f32 = 12.0;

/// How tall the soft edge is at the top of the copy of a folder that its folder's end is pushing up under the row above it, in design points (Cursor's mask fades such a row in over 8).
const PUSHED_EDGE: f32 = 8.0;

/// What a list scrolled away from its top shows over its first rows: which folders stick, and how the rows are measured that they were worked out with.
struct Sticky {
    rows: Vec<sticky::Stuck>,
    /// How tall a row is, in the real points that the list is drawn in.
    pitch: f32,
    /// The list is a little way down: its first row has gone up (the top of it is faded).
    scrolled: bool,
    /// How far down the list was scrolled and how tall its window on the rows was when the rows that stick were worked out (`reading`).
    read: (f32, f32),
}

/// How far down a list is scrolled and how tall its window on the rows is, in real points, as the last frame left them.
fn reading(scroll: &UniformListScrollHandle) -> (f32, f32) {
    let handle = scroll.0.borrow();
    let viewport = handle.last_item_size.map_or(0.0, |size| f32::from(size.item.height));
    (-f32::from(handle.base_handle.offset().y), viewport)
}

/// Whether the list is scrolled to its last row, or holds no more rows than it shows: nothing is below it to fade out.
fn at_end(scroll: &UniformListScrollHandle) -> bool {
    let handle = scroll.0.borrow();
    let Some(size) = handle.last_item_size else { return true };
    f32::from(size.contents.height) - f32::from(size.item.height) + f32::from(handle.base_handle.offset().y) <= 0.5
}

/// What the stack of folders that stick needs to know of each row of the list, in order.
fn lines_of(tree: &TreeState) -> Vec<sticky::Line> {
    (0..)
        .map_while(|ix| tree.entry(ix))
        .map(|entry| sticky::Line { depth: entry.depth(), open_folder: entry.is_folder() && entry.is_expanded() && is_path(&entry.item().id) })
        .collect()
}

/// Scrolls the list so that the row at `ix`, which is in `depth` folders, shows whole and not under the folders that stick for it. The scroll is the library's, taken as the list is laid out (from the rows
/// as they are by then), and it keeps free at the top a row for each folder that the row is in (`sticky::kept_free`), as Cursor's tree does when it walks to a row.
pub fn reveal(list: &TreeState, ix: usize, depth: usize) {
    let handle = list.scroll_handle();
    let (_, viewport) = reading(handle);
    let pitch = f32::from(crate::scale::px(row_height()));
    handle.scroll_to_item_with_offset(ix, ScrollStrategy::Nearest, sticky::kept_free(depth, viewport, pitch));
}

/// The same for a row that the list has now (the row that the keys walk to): its depth is what the list says.
pub fn reveal_row(list: &TreeState, ix: usize) {
    reveal(list, ix, list.entry(ix).map_or(0, |entry| entry.depth()));
}

/// How tall a row of the list is, in real points: what a scroll of the list is counted in.
pub fn pitch() -> f32 {
    f32::from(crate::scale::px(row_height()))
}

/// The rows that a list keeps still when its rows are made again, and how far each was from the top of the list's window. The library keeps a scroll as points from the first row, so a row that
/// comes in above what is looked at (a burst of files made in a folder that is higher up, or a folder read again) moves what is on the screen by as many rows as came in, and the person has lost
/// the place. What is looked at is the picked row, when the window shows it (it is the file that was just clicked, and may be about to be pressed again), and else the row at the top; the rows
/// that the window shows below those come after them, for a burst that takes the first ones away.
#[derive(Clone, Debug)]
pub struct Anchor {
    /// The rows to keep still, the one that is looked at most first: the list puts back the first that it still has.
    rows: Vec<Held>,
    /// How tall the window on the rows was, which a list that is at its top is held to.
    viewport: f32,
    /// The list was at its top, where rows that come in above show, and the picked row is only kept from being pushed out of the window.
    at_top: bool,
}

/// A row that is kept still, and how far the top of the window was below the top of the row: more than nothing for the row at the top (a part of it was scrolled out of sight), and less than nothing for
/// a row lower down in the window.
#[derive(Clone, Debug)]
struct Held {
    id: SharedString,
    inside: f32,
}

impl Anchor {
    /// What the list keeps still now. None for a list that is at its top and shows no picked row, or one that holds no row at that place: a list at its top has no place to keep, and stays there
    /// as rows come in. A list that has not been drawn has no window (`reading`), so it has no picked row in it either.
    pub fn of(list: &TreeState) -> Option<Anchor> {
        let (top, viewport) = reading(list.scroll_handle());
        let pitch = pitch();
        let mut rows = Vec::new();
        if viewport > 0.0
            && let Some(at) = list.selected_index()
            && (at + 1) as f32 * pitch > top
            && (at as f32) * pitch < top + viewport
            && let Some(entry) = list.entry(at)
        {
            rows.push(Held { id: entry.item().id.clone(), inside: top - at as f32 * pitch });
        }
        if top > 0.0 {
            // The row at the top, and behind it the rows that the window shows below it: a burst that renames or removes the row at the top (and the picked row with it, or the picked row is not in the
            // window) leaves the next row that is still there to hold the place, and not the points that the library keeps, which are another row once rows have come in above.
            let at = (top / pitch).floor() as usize;
            let shown = if viewport > 0.0 { (viewport / pitch).ceil() as usize + 1 } else { 1 };
            for ix in at..at + shown {
                let Some(entry) = list.entry(ix) else { break };
                rows.push(Held { id: entry.item().id.clone(), inside: top - ix as f32 * pitch });
            }
        }
        (!rows.is_empty()).then_some(Anchor { rows, viewport, at_top: top <= 0.0 })
    }

    /// Puts the first row that the list still has back at the place it was at. A list that was at its top stays there while the picked row is in its window, and is scrolled only as far as keeps
    /// it in. Rows that are all gone leave the scroll where it is, as the library has it.
    pub fn keep(&self, list: &TreeState) {
        let pitch = pitch();
        let Some((at, inside)) = self.rows.iter().find_map(|held| Some((list.index_of(&held.id)?, held.inside))) else { return };
        let top = if self.at_top {
            // The row that is below the window now is brought to its foot, which is as little as shows it.
            ((at + 1) as f32 * pitch - self.viewport).max(0.0)
        } else {
            // A row from lower in the window that is now near the first row has no points above the list to stand at: the list is at its top then.
            (at as f32 * pitch + inside).max(0.0)
        };
        list.scroll_handle().0.borrow().base_handle.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-top)));
    }

    /// The row that is kept still first.
    #[cfg(test)]
    pub fn row(&self) -> &SharedString {
        &self.rows[0].id
    }

    /// How many points that row is above the top of the window (a row at the top: how much of it is scrolled out of sight; a row lower down: less than nothing).
    #[cfg(test)]
    pub fn inside(&self) -> f32 {
        self.rows[0].inside
    }
}

impl Sticky {
    /// What the list shows now: the scroll position as the last frame left it, and the rows as the tree holds them. A list at its top, or one that has not been drawn yet, has nothing stuck.
    fn of(state: &Entity<TreeState>, cx: &App) -> Sticky {
        let tree = state.read(cx);
        let pitch = f32::from(crate::scale::px(row_height()));
        let read = reading(tree.scroll_handle());
        let (top, viewport) = read;
        let scrolled = top > 5.0;
        if top <= 0.0 || viewport <= 0.0 {
            return Sticky { rows: Vec::new(), pitch, scrolled, read };
        }
        Sticky { rows: sticky::stack(&lines_of(tree), top, viewport, pitch), pitch, scrolled, read }
    }

    /// How far down the list the rows begin that scroll under the folders that stick.
    fn foot(&self) -> f32 {
        sticky::foot(&self.rows, self.pitch)
    }

    /// The rows that stick, each in a box of its own that is as tall as it shows: a row that its folder's end is pushing up out of the stack has its top cut off, by as much as it has gone up
    /// past the place that it has in the stack, so that it slides under the row above it. The press of a folder's copy shuts the folder (`Click::Fold`) and the box takes the mouse from the
    /// rows of the list under it, but not the wheel.
    fn drawn(&self, state: &Entity<TreeState>, shown: &Rc<Shown>, window: &Window, cx: &App) -> Vec<AnyElement> {
        let tree = state.read(cx);
        let picked = tree.selected_index();
        let ground = design::fill(&shown.theme, Tone::Panel);
        let edge_most = f32::from(px(PUSHED_EDGE));
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(place, stuck)| {
                let entry = tree.entry(stuck.index)?;
                let slot = place as f32 * self.pitch;
                let lost = (slot - stuck.top).max(0.0);
                let shows = self.pitch - lost;
                if shows <= 0.0 {
                    return None;
                }
                let line = row(stuck.index, entry, picked == Some(stuck.index), false, shown, window, true);
                // Where the panel has a fill of its own, the top of a row that slides under the one above it fades in from that fill, as the foot of the stack does.
                let edge = (lost > 0.0 && ground.a >= 0.999).then(|| {
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(gpui_kit::px(edge_most.min(shows)))
                        .bg(linear_gradient(180.0, linear_color_stop(ground, 0.0), linear_color_stop(design::fade(ground, 0.0), 1.0)))
                });
                Some(
                    div()
                        .id(("file-stuck", stuck.index))
                        .absolute()
                        .top(gpui_kit::px(slot))
                        .left_0()
                        .right_0()
                        .h(gpui_kit::px(shows))
                        .overflow_hidden()
                        .block_mouse_except_scroll()
                        .child(div().mt(gpui_kit::px(-lost)).child(line))
                        .children(edge)
                        .into_any_element(),
                )
            })
            .collect()
    }
}

/// What it holds, painted only from `foot` real points under its own top downward: the rows of the list that scroll under the folders that stick are laid out where they are and not painted
/// there. The panel is a see-through fill in the glass, so a ground laid over the rows would show as a block; the rows are cut instead (as the Thread cuts its rows at the foot of its sticky
/// card, `chat_ui::cursor::shown_rows`).
struct CutAbove {
    child: AnyElement,
    foot: f32,
    /// The list's scroll, and what `reading` said of it when the rows that stick were worked out: a scroll that is only done while the list is laid out (a row asked for with `scroll_to_item`, the
    /// first measure of the window) leaves the copies a frame behind, and they are drawn once more when it did.
    scroll: UniformListScrollHandle,
    read: (f32, f32),
}

impl IntoElement for CutAbove {
    type Element = CutAbove;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl gpui_kit::Element for CutAbove {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui_kit::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _id: Option<&gpui_kit::GlobalElementId>, _inspector_id: Option<&gpui_kit::InspectorElementId>, window: &mut Window, cx: &mut App) -> (gpui_kit::LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(&mut self, _id: Option<&gpui_kit::GlobalElementId>, _inspector_id: Option<&gpui_kit::InspectorElementId>, _bounds: gpui_kit::Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        self.child.prepaint(window, cx);
    }

    fn paint(&mut self, _id: Option<&gpui_kit::GlobalElementId>, _inspector_id: Option<&gpui_kit::InspectorElementId>, bounds: gpui_kit::Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        let now = reading(&self.scroll);
        if (now.0 - self.read.0).abs() > 0.5 || (now.1 - self.read.1).abs() > 0.5 {
            window.request_animation_frame();
        }
        if self.foot <= 0.0 {
            self.child.paint(window, cx);
            return;
        }
        let shown = window.content_mask().bounds;
        let from = (bounds.top() + gpui_kit::px(self.foot)).min(shown.bottom());
        let cut = gpui_kit::Bounds::from_corners(gpui_kit::point(shown.left(), from), shown.bottom_right());
        window.with_content_mask(Some(gpui_kit::ContentMask { bounds: cut }), |window| self.child.paint(window, cx));
    }
}

/// The tree to put in the files' panel: the library's rows (its list of what is in sight, with its scrollbar), drawn as the
/// files are. The library's own wrapper of the tree is not used, because it has a menu of its own on the right
/// button, which would take the keyboard from the menu of a file as soon as it is opened. A list that has been scrolled keeps the folders that
/// the top row is in at its top (`sticky`), and its rows fade in under them where the panel has a fill of its own to fade into; a list that goes on below fades out at its foot, as Cursor's does.
pub fn view(state: &Entity<TreeState>, shown: Shown, window: &Window, cx: &App) -> impl IntoElement {
    let shown = Rc::new(shown);
    let scroll = state.read(cx).scroll_handle().clone();
    let stuck = Sticky::of(state, cx);
    let foot = stuck.foot();
    let ground = design::fill(&shown.theme, Tone::Panel);
    let fades = ground.a >= 0.999 && stuck.scrolled;
    let fades_below = ground.a >= 0.999 && !at_end(&scroll);
    let copies = stuck.drawn(state, &shown, window, cx);
    let list = Rows::new(state)
        .item({
            let shown = shown.clone();
            move |ix, entry, picked, window, _cx| {
                row(ix, entry, picked.is_selected(), picked.is_right_clicked(), &shown, window, false)
                    .disabled(entry.is_disabled())
                    .selected(picked.is_selected())
                    .into_any_element()
            }
        })
        .list_style(StyleRefinement::default().flex_grow_1().size_full())
        .relative()
        .size_full();
    div()
        .id(SharedString::from(format!("files-tree-{}", state.entity_id())))
        .size_full()
        .relative()
        .child(CutAbove { child: list.into_any_element(), foot, scroll: scroll.clone(), read: stuck.read })
        .when(fades, |outer| {
            outer.child(
                div()
                    .absolute()
                    .top(gpui_kit::px(foot))
                    .left_0()
                    .right_0()
                    .h(px(STICKY_FADE))
                    .bg(linear_gradient(180.0, linear_color_stop(ground, 0.0), linear_color_stop(design::fade(ground, 0.0), 1.0))),
            )
        })
        .when(fades_below, |outer| {
            outer.child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(px(STICKY_FADE))
                    .bg(linear_gradient(180.0, linear_color_stop(design::fade(ground, 0.0), 0.0), linear_color_stop(ground, 1.0))),
            )
        })
        .children(copies)
        .vertical_scrollbar(&scroll)
}

/// How tall a row of the files is: a tone's height, not a hairline's. The rows of the panels at the left and the right are as
/// tall as each other and as every row of a list, and the density asks for one or the other (`scale::ROWS`).
pub fn row_height() -> f32 {
    crate::scale::row_height(crate::scale::Row::File)
}

/// The box at the left of a folder's row, one picture wide (Cursor's file tree, the same three things in the same place): the folder's own picture, which gives way to the arrow while the
/// pointer is on the row (`group` is the row's, so the whole row is the place to point at) and while the keys are on it (`keys`); the arrow, turned down by `turn` (0 shut, 1 open); and,
/// in the place of both, a ring while what is in the folder is being read (`reading`).
pub fn folder_slot(theme: &Theme, picture: gpui_kit::Svg, turn: f32, keys: bool, reading: bool, group: SharedString, ring: impl Into<gpui_kit::ElementId>) -> gpui_kit::Div {
    let slot = div().relative().flex_none().size(px(crate::controls::ICON)).flex().items_center().justify_center();
    if reading {
        return slot.child(widgets::spinner(crate::controls::ICON_SMALL, theme.text_faint, ring));
    }
    let arrow = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .opacity(if keys { 1.0 } else { 0.0 })
        .group_hover(group.clone(), |style| style.opacity(1.0))
        .child(glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, theme.text_dim).with_transformation(gpui_kit::Transformation::rotate(gpui_kit::percentage(0.25 * turn))));
    // The picture's share at rest is its own line: a line that names a hover and an opacity of a value would be read as a hover colour made by hand, and it is the picture's own share.
    let picture = picture.opacity(if keys { 0.0 } else { 1.0 });
    slot.child(picture.group_hover(group, |style| style.opacity(0.0))).child(arrow)
}

/// One line of the files: a folder, which opens and closes, or a file. It is a tone and its words: the pointer lights it, the pick
/// (and the file that was pressed with the right button) is a step lighter, and no line is drawn round it or between it and the next.
///
/// `stuck` is the copy of an open folder that sticks to the top of the list (`Sticky`): the same row, under a name of its own, and a press of it shuts the folder.
fn row(ix: usize, entry: &TreeEntry, picked: bool, pressed: bool, shown: &Shown, window: &Window, stuck: bool) -> ListItem {
    let theme = shown.theme;
    let id = entry.item().id.clone();
    // The root row (`files_view::root_row`) is the level 0 and the first row of the tree the level 1: every row stands one level in under it.
    let level = entry.depth() + 1;
    let indent = design::SM + level as f32 * INDENT;
    // A row has the corner of its height (design60: 6 up to 26 points tall, 10 from 28: a row of the comfortable density is a control's, a compact one a chip's), and the room before its words
    // is the content's own, so that the guides, which are drawn in the content from its left edge, stand where the row's edge is.
    let line = ListItem::new((if stuck { "file-stuck-row" } else { "file" }, ix))
        .h(px(row_height()))
        .py(px(0.0))
        .pl(px(0.0))
        .pr(px(design::SM))
        .shaped(Form::of_height(row_height()))
        .when(pressed && !picked, |line| line.bg(design::selected(&theme, Tone::Raised)))
        .when(picked && shown.focused, |line| line.shadow(crate::controls::focus_ring(&theme)));
    // The hairlines of the levels, one point wide at 6 per cent of the ink (`design::line`), over the whole height of the row.
    let guides = |theme: &Theme| {
        guide_xs(level).into_iter().map(|x| div().absolute().top_0().left(px(x)).w(px(1.0)).h_full().bg(design::line(theme, Tone::Panel))).collect::<Vec<_>>()
    };
    // What stands where a row would be: it says so, and is not a thing to click. A line that is wider than the panel keeps what it says first, and the whole of it is its tooltip (`note_words`).
    if !is_path(&id) {
        let whole = entry.item().label.to_string();
        let said = note_words(window, &whole, shown.width, level);
        let tip = name_tip(&whole, &said).filter(|_| !shown.menu_open);
        return moved(
            line.child(
                div()
                    .relative()
                    .w_full()
                    .h(px(row_height()))
                    .pl(px(indent))
                    .flex()
                    .items_center()
                    .text_size(px(NOTE_SIZE))
                    .text_color(theme.text_faint)
                    .children(guides(&theme))
                    .child(
                        div()
                            .id(("file-note", ix))
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .when_some(tip, |this, whole| this.tooltip(widgets::tip_of(whole, None, theme)))
                            .child(SharedString::from(said)),
                    ),
            ),
            shown,
            ix,
        );
    }
    let path = PathBuf::from(id.as_ref());
    let (dir, open) = (entry.is_folder(), entry.is_expanded());
    // A file that is picked to be sent with others: lit as the pick is, with a tick where the arrow of a folder would be.
    let chosen = !dir && shown.chosen.contains(&path);
    let line = line.when(chosen && !picked, |line| line.bg(design::selected(&theme, Tone::Raised)));
    let look = shown.looks.borrow().get(&id).cloned().unwrap_or_default();
    let (mark, below, link) = (look.mark, look.below, look.link);
    // A link says where it leads: the arrow and its target, which take what the name leaves of the row and are cut at their end (the whole of it is the tip).
    let leads_to = look.target.as_ref().map(|target| format!("\u{2192} {target}"));
    let relative = path.strip_prefix(&shown.root).unwrap_or(&path).to_string_lossy().into_owned();
    let tint = mark.map(|mark| match mark {
        Mark::Modified => theme.warn,
        Mark::Added | Mark::Untracked => theme.ok,
        Mark::Deleted | Mark::Conflict => theme.danger,
        Mark::Renamed => theme.text_dim,
    });
    // The files that have changed are listed by themselves: the name, and the folders it is in after it.
    let listed = shown.listed && !dir;
    let label = entry.item().label.to_string();
    let (folders, name) = if listed {
        let plain = label.trim_end_matches('/');
        let slash = if label.ends_with('/') { "/" } else { "" };
        match plain.rsplit_once('/') {
            Some((folders, name)) => (folders.to_string(), format!("{name}{slash}")),
            None => (String::new(), format!("{plain}{slash}")),
        }
    } else {
        (String::new(), label.clone())
    };
    let icon_ink = icon_ink(shown.icons, &label, dir, &theme);
    // A name that is wider than its row has its middle taken out, so that its extension is seen and the end of it is not clipped.
    let whole = name.clone();
    let name = row_name(window, name, name_panel(shown.width, link), listed, level, mark.is_some(), below);
    // The name that was cut says all of it when it is rested on, sooner than the other tips (`widgets::tip_of`), and not while a menu is open.
    let cut_tip = name_tip(&whole, &name).filter(|_| !shown.menu_open);
    // The picture of the row stands in a box of its own, one picture wide. A folder's gives way to its arrow while the pointer is on the row and while the keys are (the arrow is turned
    // down for a folder that is open), and to a ring while what is in the folder is being read; a file that is picked to be sent with others shows its tick in the place of its picture.
    let group = SharedString::from(format!("file-row-{ix}"));
    let slot = if dir {
        // A folder that is opening or shutting has its picture and its arrow as the move has them: the picture is the open one from the moment of the click (and the shut one from the click that
        // shuts it), and the arrow is turned as far as it has gone.
        let (turn, open) = match shown.moving.as_ref().filter(|moving| moving.folder == id) {
            Some(moving) => (moving.turn, moving.open),
            None => (if open { 1.0 } else { 0.0 }, open),
        };
        folder_slot(&theme, glyph(icon_of(&label, true, open), crate::controls::ICON, icon_ink), turn, picked && shown.focused, look.waiting, group.clone(), ("file-ring", ix))
    } else {
        div()
            .size(px(crate::controls::ICON))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(if chosen {
                probe::named(div().child(glyph(assets::CHECK, crate::controls::ICON_SMALL, theme.text)), || {
                    format!("files-picked-{}", probe::slug(&relative, || ix.to_string()))
                })
                .into_any_element()
            } else {
                glyph(icon_of(&label, false, false), crate::controls::ICON, icon_ink).into_any_element()
            })
    };
    let content = div()
        .relative()
        .group(group)
        .w_full()
        .h(px(row_height()))
        .pl(px(indent))
        .flex()
        .items_center()
        .gap(px(design::XS))
        // What the ignore files leave out is listed in the ink of the other rows at a part of it, and moves nothing.
        .when(look.ignored, |this| this.opacity(IGNORED_OPACITY))
        .children(guides(&theme))
        .child(slot)
        .child(
            div()
                .id(("file-name", ix))
                .min_w_0()
                .truncate()
                .text_size(px(NAME_SIZE))
                .when_some(cut_tip, |this, whole| this.tooltip(widgets::tip_of(whole, None, theme)))
                .when(listed, |this| this.flex_none().max_w(px(LISTED_NAME_MOST)))
                .when(!listed && leads_to.is_none(), |this| this.flex_1())
                .text_color(match tint {
                    // A changed file is told by its letter (and, in the Changes view, by its place in the list); its name is no longer orange or green as well: three colours in a narrow list
                    // were noise. The names of folders and of files are one ink (design65, his A949j: the icon tells which is which), and only a name that begins with a dot is quieter.
                    Some(_) => theme.text,
                    None if label.starts_with('.') => theme.text_faint,
                    None => theme.text,
                })
                .child(SharedString::from(name)),
        )
        .when(listed, |this| {
            this.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(folders)),
            )
        })
        .when_some(leads_to, |this, words| {
            this.child(
                div()
                    .id(("link-target", ix))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .when(!shown.menu_open, |el| el.tooltip(widgets::tip_of(words.clone(), None, theme)))
                    .child(SharedString::from(words)),
            )
        })
        .when(link, |this| {
            // What the disk says of the row: it is a link (one to a folder opens as a folder, and its target stands after its name). One quiet glyph in the ink of a quiet name, before git's letter.
            this.child(probe::named(
                div()
                    .id(("link", ix))
                    .flex_none()
                    .w(px(MARK_BOX))
                    .flex()
                    .justify_center()
                    .when(!shown.menu_open, |el| el.tooltip(widgets::tip(tr!("Link"), None, None, theme)))
                    .child(glyph(assets::LINK, crate::controls::ICON_SMALL, theme.text_faint)),
                || format!("files-link-{}", probe::slug(&relative, || ix.to_string())),
            ))
        })
        .when_some(mark, |this, mark| {
            // What git says of the file: one quiet letter, in the colour of what it means. Not a tile.
            this.child(
                div()
                    .id(("mark", ix))
                    .flex_none()
                    .w(px(MARK_BOX))
                    .flex()
                    .justify_center()
                    .text_size(px(11.0))
                    .font_weight(crate::theme::medium())
                    .text_color(tint.unwrap_or(theme.warn))
                    .when(!shown.menu_open, |el| el.tooltip(widgets::tip(mark.title(), None, None, theme)))
                    .child(mark.letter()),
            )
        })
        .when(mark.is_none() && below > 0, |this| this.child(div().flex_none().size(px(6.0)).mr(px(design::XS)).shaped(Form::Round).bg(theme.warn)));
    let line = line
        .cursor_pointer()
        .active(move |style| style.bg(design::pressed(&theme, Tone::Raised)))
        .child(content)
        .on_mouse_down(MouseButton::Right, {
            let (menu, path) = (shown.menu.clone(), path.clone());
            move |event, window, cx| menu(path.clone(), dir, event.position, window, cx)
        });
    // A folder is opened and shut by the tree itself, and the files are told of it; a file is not the tree's to deal with.
    let line = if dir && !stuck {
        line
    } else {
        let (clicked, path) = (shown.clicked.clone(), path.clone());
        line.on_click(move |event, window, cx| clicked(&path, if dir { Click::Fold } else { Click::of(event.modifiers(), cx) }, window, cx))
    };
    probe::named(moved(line, shown, ix), || format!("{}-{}", if stuck { "files-sticky" } else { "file" }, probe::slug(&relative, || ix.to_string())))
}

/// A row as the move of a folder draws it (`Moving`): a row of the run shows the part of its height that the run has reached and is as clear as the run is, a row after the run stands higher
/// by the part of a row that the run's last row is not showing, and every other row is as it was.
fn moved(line: ListItem, shown: &Shown, ix: usize) -> ListItem {
    let Some(moving) = shown.moving.as_ref() else {
        return line;
    };
    match moving.share(ix) {
        Some(share) => line.h(px(row_height() * share)).overflow_hidden().opacity(moving.clear),
        None => match moving.lift_of(ix) {
            lift if lift > 0.0 => line.relative().top(px(-lift * row_height())),
            _ => line,
        },
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod sticky_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod name_tests;
#[cfg(test)]
mod stand_in_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tip_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tree_click_tests;
#[cfg(test)]
mod id_tests;
#[cfg(all(test, feature = "offscreen"))]
mod anchor_tests;
#[cfg(test)]
mod ring_tests;
#[cfg(test)]
mod link_tests;
#[cfg(all(test, feature = "offscreen"))]
mod link_mark_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Entry;

    fn item(path: &str, depth: usize, dir: bool, open: bool) -> Row {
        let name = path.rsplit('/').next().unwrap().to_string();
        Row::Item { entry: Entry { path: PathBuf::from(path), name, dir, link: false, target: None, ignored: false }, depth, open }
    }

    fn ids(items: &[TreeItem]) -> Vec<String> {
        items.iter().map(|item| item.id.to_string()).collect()
    }

    #[test]
    fn the_rows_are_nested_as_the_folders_are_open() {
        let rows = vec![
            item("/p/src", 0, true, true),
            item("/p/src/ui", 1, true, true),
            item("/p/src/ui/view.rs", 2, false, false),
            item("/p/src/main.rs", 1, false, false),
            item("/p/docs", 0, true, false),
            item("/p/Cargo.toml", 0, false, false),
        ];
        let items = items(&rows, Path::new("/p"));
        assert_eq!(ids(&items), ["/p/src", "/p/docs", "/p/Cargo.toml"]);
        let src = &items[0];
        assert!(src.is_folder() && src.is_expanded());
        assert_eq!(ids(&src.children), ["/p/src/ui", "/p/src/main.rs"]);
        assert_eq!(ids(&src.children[0].children), ["/p/src/ui/view.rs"]);
        assert!(!src.children[1].is_folder(), "a file has nothing in it");
        // A folder that is shut is still a folder, with a row in it that is not shown.
        let docs = &items[1];
        assert!(docs.is_folder() && !docs.is_expanded());
        assert_eq!(docs.children.len(), 1);
        assert!(docs.children[0].is_disabled() && !is_path(&docs.children[0].id));
        assert!(!items[2].is_folder());
    }

    #[test]
    fn a_folder_with_nothing_in_it_says_so_and_can_still_be_shut() {
        let rows = vec![item("/p/empty", 0, true, true), item("/p/z.txt", 0, false, false)];
        let items = items(&rows, Path::new("/p"));
        assert_eq!(items.len(), 2);
        let empty = &items[0];
        assert!(empty.is_folder() && empty.is_expanded());
        assert_eq!(empty.children.len(), 1);
        assert_eq!(empty.children[0].label.as_ref(), "Empty");
        assert!(empty.children[0].is_disabled());
    }

    #[test]
    fn what_is_more_than_is_listed_and_what_has_not_come_yet_are_rows_that_cannot_be_picked() {
        let rows = vec![
            item("/p/big", 0, true, true),
            item("/p/big/a", 1, false, false),
            Row::More { count: 40, depth: 1 },
            item("/p/far", 0, true, true),
            Row::Waiting { depth: 1 },
            Row::More { count: 3, depth: 0 },
        ];
        let items = items(&rows, Path::new("/p"));
        assert_eq!(items.len(), 3, "{:?}", ids(&items));
        let big = &items[0];
        assert_eq!(big.children.len(), 2);
        assert_eq!(big.children[1].label.as_ref(), "and 40 more");
        assert!(big.children[1].is_disabled());
        let far = &items[1];
        assert_eq!(far.children[0].label.as_ref(), "Reading\u{2026}");
        assert!(far.children[0].is_disabled());
        // What is more than the folder at the top lists is a row at the top.
        assert_eq!(items[2].label.as_ref(), "and 3 more");
        assert!(ids(&[items[0].clone(), items[1].clone(), items[2].clone()]).iter().all(|id| !id.is_empty()));
    }

    #[test]
    fn the_files_that_have_changed_are_a_list_without_folders() {
        let rows = vec![item("/p/src/a.rs", 0, false, false), item("/p/src/b.rs", 0, false, false)];
        let items = items(&rows, Path::new("/p"));
        assert_eq!(ids(&items), ["/p/src/a.rs", "/p/src/b.rs"]);
        assert!(items.iter().all(|item| !item.is_folder()));
    }

    #[test]
    fn rows_that_are_the_same_have_the_same_signature_and_any_difference_changes_it() {
        let tree = Files::far(PathBuf::from("/p"));
        let rows = vec![item("/p/src", 0, true, false), item("/p/a.txt", 0, false, false)];
        let signature_of = |rows: &[Row], here: Option<&Path>, listed: bool| signature(&tree, rows, here, listed);
        let base = signature_of(&rows, None, false);
        assert_eq!(base, signature_of(&rows.clone(), None, false));
        let mut opened = rows.clone();
        opened[0] = item("/p/src", 0, true, true);
        assert_ne!(base, signature_of(&opened, None, false));
        assert_ne!(base, signature_of(&rows[..1], None, false));
        assert_ne!(base, signature_of(&rows, Some(Path::new("/p/src")), false));
        assert_ne!(base, signature_of(&rows, None, true));
        let renamed = vec![item("/p/src", 0, true, false), item("/p/b.txt", 0, false, false)];
        assert_ne!(base, signature_of(&renamed, None, false));
    }

    #[test]
    fn a_file_is_told_by_its_name_and_then_by_its_extension() {
        let kinds = |names: &[&str]| names.iter().map(|name| Kind::of(name)).collect::<Vec<_>>();
        assert_eq!(kinds(&["main.rs", "view.TSX", "build.sh", "style.css", "src/ui/view.py"]), vec![Kind::Code; 5]);
        assert_eq!(kinds(&["README.md", "notes.txt", "LICENSE", "CHANGELOG", "paper.rtf"]), vec![Kind::Text; 5]);
        // A file of rows and columns is told by its extension in any capitals, and by a folder's name before it, as the others are; a name that only looks like one is not.
        assert_eq!(kinds(&["data.csv", "SALES.TSV", "export/q3.CSV", "a.b.tsv"]), vec![Kind::Table; 4]);
        assert_eq!(kinds(&["csv", "pdf", ".pdf", "a.pdf.txt", "notes.pdfx"]), vec![Kind::Plain, Kind::Plain, Kind::Config, Kind::Text, Kind::Plain]);
        assert_eq!(kinds(&["logo.png", "photo.JPG", "icon.svg", "shot.webp"]), vec![Kind::Image; 4]);
        assert_eq!(
            kinds(&["Cargo.toml", "package.json", "ci.yml", ".gitignore", ".env", ".env.local", ".zshrc", "Dockerfile", "docker/Dockerfile", "go.mod"]),
            vec![Kind::Config; 10]
        );
        // A lock file is one by its name, whatever its extension says.
        assert_eq!(kinds(&["Cargo.lock", "package-lock.json", "pnpm-lock.yaml", "yarn.lock", "bun.lockb", "go.sum"]), vec![Kind::Lock; 6]);
        // What is not known is a plain file, and so is a name with no extension that is not a known one.
        assert_eq!(kinds(&["archive.zip", "noextension", "weird.", "a.b.unknown"]), vec![Kind::Plain; 4]);
        // A folder that is listed with a slash is told by what comes before it.
        assert_eq!(Kind::of("src/main.rs/"), Kind::Code);
    }

    #[test]
    fn every_kind_has_a_picture_of_its_own() {
        let icons: std::collections::HashSet<_> = [Kind::Code, Kind::Text, Kind::Image, Kind::Config, Kind::Lock, Kind::Plain, Kind::Table].into_iter().map(Kind::icon).collect();
        assert_eq!(icons.len(), 7);
    }

    #[test]
    fn calm_is_the_ink_the_glyph_always_had_and_colour_tints_only_the_types_that_have_a_tint() {
        use crate::config::FileIcons::{Calm, Colour};
        for appearance in [crate::theme::Appearance::Dark, crate::theme::Appearance::Light] {
            let theme = Theme::new(appearance);
            // Calm: a file's glyph is the faint ink and a folder's the dim one, whatever the name says, as it was before the setting.
            for (name, dir) in [("main.rs", false), ("Cargo.lock", false), ("data.xyz", false), ("src", true), ("target", true)] {
                assert_eq!(icon_ink(Calm, name, dir, &theme), if dir { theme.text_dim } else { theme.text_faint }, "{name}");
            }
            // Colour: the tint of the type, and the row's own ink for a type that has none.
            assert_eq!(icon_ink(Colour, "main.rs", false, &theme), crate::file_icon_colour::tint(crate::file_icon_colour::Kind::Rust, &theme));
            assert_eq!(icon_ink(Colour, "docs", true, &theme), crate::file_icon_colour::tint(crate::file_icon_colour::Kind::Docs, &theme));
            assert_eq!(icon_ink(Colour, "data.xyz", false, &theme), theme.text_faint);
            assert_eq!(icon_ink(Colour, "target", true, &theme), theme.text_dim);
            assert_ne!(icon_ink(Colour, "main.rs", false, &theme), icon_ink(Calm, "main.rs", false, &theme));
        }
    }

    /// The rows in a window of their own, with what was clicked kept for the test to read.
    #[cfg(feature = "offscreen")]
    struct Host {
        state: Entity<TreeState>,
        chosen: Rc<HashSet<PathBuf>>,
        clicks: Rc<RefCell<Vec<(PathBuf, Click)>>>,
    }

    #[cfg(feature = "offscreen")]
    impl gpui_kit::Render for Host {
        fn render(&mut self, window: &mut Window, cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            let shown = Shown {
                theme: Theme::new(crate::theme::Appearance::Dark),
                root: PathBuf::from("/p"),
                listed: false,
                looks: Default::default(),
                chosen: self.chosen.clone(),
                focused: false,
                menu_open: false,
                clicked: Rc::new(move |path, click, _, _| clicks.borrow_mut().push((path.to_path_buf(), click))),
                menu: Rc::new(|_, _, _, _, _| {}),
                width: 0.0,
                icons: crate::config::FileIcons::Calm,
                moving: None,
            };
            view(&self.state, shown, window, cx)
        }
    }

    /// The secondary key depends on the host (kit 0.8), so the rule is read from an app: the test platform is the Mac it runs on.
    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_keys_held_with_a_click_say_whether_a_file_is_read_picked_or_picked_as_a_range_and_shift_wins(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            let held = |shift: bool, secondary: bool| {
                let base = if secondary { Modifiers::secondary_key(cx) } else { Modifiers::none() };
                Click::of(Modifiers { shift, ..base }, cx)
            };
            assert_eq!(held(false, false), Click::Read);
            assert_eq!(held(false, true), Click::Pick);
            assert_eq!(held(true, false), Click::Range);
            assert_eq!(held(true, true), Click::Range, "a range only adds to what is picked, so both keys together are the range");
        });
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_click_on_a_file_says_which_keys_were_held_and_a_picked_file_has_a_tick(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::AppContext as _;
        use gpui_kit::InputEvent as _;
        use gpui_kit::test::TestWindowExt as _;
        let _guard = crate::probe::lock_window();
        let rows = vec![item("/p/a.rs", 0, false, false), item("/p/b.rs", 0, false, false), item("/p/c.rs", 0, false, false)];
        let state = cx.new(|cx| TreeState::new(cx));
        state.update(cx, |state, cx| state.set_items(items(&rows, Path::new("/p")), cx));
        let clicks = Rc::new(RefCell::new(Vec::new()));
        let chosen = Rc::new(HashSet::from([PathBuf::from("/p/b.rs")]));
        let (handle, _host) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
                cx.new(|_| Host { state: state.clone(), chosen: chosen.clone(), clicks: clicks.clone() })
            })
            .expect("a window")
        });
        let click = |window: &mut Window, cx: &mut App, name: &str, modifiers: gpui_kit::Modifiers| {
            let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} was not drawn"));
            let position = gpui_kit::point(px(x), px(y));
            window.dispatch_event(
                gpui_kit::MouseDownEvent { button: MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false }
                    .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                gpui_kit::MouseUpEvent { button: MouseButton::Left, position, modifiers, click_count: 1 }.to_platform_input(),
                cx,
            );
        };
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(260.0), px(200.0)));
            window.bounds_changed(cx);
            // The table of what was drawn is one for the whole process: draw until the rows are in it.
            for _ in 0..8 {
                crate::probe::forget_named("file-");
                crate::probe::forget_named("files-");
                window.render_frame(cx);
                if crate::probe::centre("file-a-rs").is_some()
                    && crate::probe::centre("file-b-rs").is_some()
                    && crate::probe::centre("file-c-rs").is_some()
                {
                    break;
                }
            }
            click(window, cx, "file-a-rs", gpui_kit::Modifiers::none());
            let secondary = gpui_kit::Modifiers::secondary_key(cx);
            click(window, cx, "file-b-rs", secondary);
            click(window, cx, "file-c-rs", gpui_kit::Modifiers::shift());
            assert!(crate::probe::centre("files-picked-b-rs").is_some(), "the file that is picked has its tick");
            assert!(crate::probe::centre("files-picked-a-rs").is_none(), "the one that is not has none");
        })
        .unwrap();
        assert_eq!(
            *clicks.borrow(),
            [(PathBuf::from("/p/a.rs"), Click::Read), (PathBuf::from("/p/b.rs"), Click::Pick), (PathBuf::from("/p/c.rs"), Click::Range)]
        );
    }

    /// The guides (design65, his A949j): a row has one for each folder over it, the root row of the tree counted as the first, so that the rows one over another make one hairline down the
    /// tree, and a level is as far from the next as a name is (`INDENT`).
    #[test]
    fn the_guides_of_a_row_are_one_for_each_folder_over_it_one_level_apart() {
        assert!(guide_xs(0).is_empty(), "the root row has no folder over it");
        let three = guide_xs(3);
        assert_eq!(three.len(), 3);
        for pair in three.windows(2) {
            assert_eq!(pair[1] - pair[0], INDENT, "one level apart, as the names are: {three:?}");
        }
        // The names of the next level begin one level in: the room before a name is the row's own padding, the levels, the picture and the gaps.
        assert_eq!(name_room(260.0, 1, 0.0) - name_room(260.0, 2, 0.0), INDENT);
    }
}
