//! The rows of the files, as the tree of the component library is given them.
//!
//! `files::Tree` is what knows which folders are open and what is in them, here or on
//! another computer. The library's tree is only the view of it: it draws the rows that
//! are in sight and no others (a project with a few thousand open files costs what a
//! screenful does), keeps the one that is picked, has the scrollbar, and tells the
//! roles of its rows to what reads the screen aloud. It is handed the rows as nested
//! items, made again whenever what they show is not what it was.

use crate::assets;
use crate::files::{Mark, Row, Tree as Files};
use crate::probe;
use crate::theme::Theme;
use crate::widgets;
use crate::workspace::glyph;
use gpui_kit::base::Tree as Rows;
use gpui_kit::component::Selectable as _;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tree::{TreeEntry, TreeItem, TreeState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Entity, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, Point, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, div, px,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Goes between a folder and what is in its place when there is nothing to show: a row
/// that is not a file or a folder has no path of its own.
const STAND_IN: char = '\u{1f}';

/// How tall a row is. The library's tree measures the first and gives all the same.
pub const ROW_HEIGHT: f32 = 24.0;

/// How git says a file stands, and how much of a folder has changed, as they were when
/// the rows were made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub mark: Option<Mark>,
    pub below: usize,
}

/// What each row of the tree is marked with, by the id of the row.
pub type Looks = Rc<RefCell<HashMap<SharedString, Look>>>;

/// What a row is told apart from the others by: the path of a file or a folder.
fn id_of(path: &Path) -> SharedString {
    SharedString::from(path.to_string_lossy().into_owned())
}

/// Whether a row is a file or a folder, and not a note that stands where one would be.
pub fn is_path(id: &str) -> bool {
    !id.contains(STAND_IN)
}

/// A summary of what the rows show: what they are made of, how deep, whether open, and
/// what git says of them. When it is the same, the rows are the same.
pub fn signature(tree: &Files, rows: &[Row], here: Option<&Path>, listed: bool) -> u64 {
    let mut hasher = DefaultHasher::new();
    (listed, here).hash(&mut hasher);
    for row in rows {
        match row {
            Row::Item { entry, depth, open } => (0u8, &entry.path, &entry.name, entry.dir, depth, open).hash(&mut hasher),
            Row::More { count, depth } => (1u8, count, depth).hash(&mut hasher),
            Row::Waiting { depth } => (2u8, depth).hash(&mut hasher),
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
                let mut item = TreeItem::new(id_of(&entry.path), entry.name.clone());
                if entry.dir {
                    let mut inside = if *open { level(rows, at, at_depth + 1, &entry.path) } else { Vec::new() };
                    if inside.is_empty() {
                        let (what, said) = if *open { ("empty", "Empty") } else { ("shut", "") };
                        let id = format!("{}{STAND_IN}{what}", entry.path.display());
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
                let id = format!("{}{STAND_IN}more", parent.display());
                items.push(TreeItem::new(id, format!("and {count} more")).disabled(true));
            }
            Row::Waiting { depth: at_depth } => {
                if *at_depth < depth {
                    break;
                }
                *at += 1;
                let id = format!("{}{STAND_IN}waiting", parent.display());
                items.push(TreeItem::new(id, "Reading\u{2026}").disabled(true));
            }
        }
    }
    items
}

/// What git says of each file and folder of the rows.
pub fn looks(tree: &Files, rows: &[Row]) -> HashMap<SharedString, Look> {
    let mut looks = HashMap::new();
    for row in rows {
        if let Row::Item { entry, .. } = row {
            let look = Look { mark: tree.mark_of(&entry.path), below: if entry.dir { tree.changed_under(&entry.path) } else { 0 } };
            if look != Look::default() {
                looks.insert(id_of(&entry.path), look);
            }
        }
    }
    looks
}

/// What is done when a file is clicked: it is told which.
pub type Clicked = Rc<dyn Fn(&Path, &mut Window, &mut App)>;

/// What is done when the right button is pressed on a file or a folder: which, whether it is a folder, and where.
pub type Menu = Rc<dyn Fn(PathBuf, bool, Point<Pixels>, &mut Window, &mut App)>;

/// What a row needs to be drawn and to do what it is asked.
pub struct Shown {
    pub theme: Theme,
    pub root: PathBuf,
    /// Only the files that have changed are listed: each by its path, and not in the folders it is in.
    pub listed: bool,
    pub looks: Looks,
    /// A file was clicked.
    pub clicked: Clicked,
    /// The right button was pressed on a file or a folder.
    pub menu: Menu,
}

/// The tree to put in the card: the library's rows (its list of what is in sight, with its scrollbar), drawn as the
/// files are. The library's own wrapper of the tree is not used, because it has a menu of its own on the right
/// button, which would take the keyboard from the menu of a file as soon as it is opened.
pub fn view(state: &Entity<TreeState>, shown: Shown, cx: &App) -> impl IntoElement {
    let shown = Rc::new(shown);
    let scroll = state.read(cx).scroll_handle().clone();
    div()
        .id(SharedString::from(format!("files-tree-{}", state.entity_id())))
        .size_full()
        .child(
            Rows::new(state)
                .item(move |ix, entry, picked, _window, _cx| {
                    row(ix, entry, &shown)
                        .disabled(entry.is_disabled())
                        .selected(picked.is_selected())
                        .secondary_selected(picked.is_right_clicked())
                        .into_any_element()
                })
                .list_style(StyleRefinement::default().flex_grow_1().size_full())
                .relative()
                .size_full(),
        )
        .vertical_scrollbar(&scroll)
}

/// One line of the files: a folder, which opens and closes, or a file.
fn row(ix: usize, entry: &TreeEntry, shown: &Shown) -> ListItem {
    let theme = shown.theme;
    let id = entry.item().id.clone();
    let indent = 6.0 + entry.depth() as f32 * 14.0;
    let line = ListItem::new(("file", ix)).h(px(ROW_HEIGHT)).py(px(0.0)).pl(px(indent)).pr(px(6.0)).rounded(px(7.0));
    // What stands where a row would be: it says so, and is not a thing to click.
    if !is_path(&id) {
        return line.child(
            div()
                .pl(px(15.0))
                .text_size(px(11.5))
                .text_color(theme.text_faint)
                .child(entry.item().label.clone()),
        );
    }
    let path = PathBuf::from(id.as_ref());
    let (dir, open) = (entry.is_folder(), entry.is_expanded());
    let look = shown.looks.borrow().get(&id).copied().unwrap_or_default();
    let (mark, below) = (look.mark, look.below);
    let relative = path.strip_prefix(&shown.root).unwrap_or(&path).to_string_lossy().into_owned();
    let tint = mark.map(|mark| match mark {
        Mark::Modified => theme.warn,
        Mark::Added | Mark::Untracked => theme.ok,
        Mark::Deleted | Mark::Conflict => theme.danger,
        Mark::Renamed => theme.accent,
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
    let content = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(if dir {
            glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 11.0, theme.text_faint).into_any_element()
        } else {
            div().size(px(11.0)).flex_none().into_any_element()
        })
        .child(glyph(
            match (dir, open) {
                (false, _) => assets::FILE,
                (true, true) => assets::FOLDER_OPEN,
                (true, false) => assets::FOLDER,
            },
            14.0,
            if dir { theme.accent.opacity(0.8) } else { theme.text_faint },
        ))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(12.5))
                .when(listed, |this| this.flex_none().max_w(px(150.0)))
                .when(!listed, |this| this.flex_1())
                .text_color(match tint {
                    Some(tint) => tint,
                    None if label.starts_with('.') => theme.text_faint,
                    None if dir => theme.text,
                    None => theme.text_dim,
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
        .when_some(mark, |this, mark| {
            this.child(
                div()
                    .id(("mark", ix))
                    .flex_none()
                    .w(px(14.0))
                    .flex()
                    .justify_center()
                    .text_size(px(10.5))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(tint.unwrap_or(theme.warn))
                    .tooltip(widgets::tip(mark.title(), None, None, theme))
                    .child(mark.letter()),
            )
        })
        .when(mark.is_none() && below > 0, |this| {
            this.child(div().flex_none().size(px(6.0)).mr(px(4.0)).rounded_full().bg(theme.warn.opacity(0.85)))
        });
    let line = line
        .cursor_pointer()
        .active(|style| style.bg(theme.pill_active))
        .child(content)
        .on_mouse_down(MouseButton::Right, {
            let (menu, path) = (shown.menu.clone(), path.clone());
            move |event, window, cx| menu(path.clone(), dir, event.position, window, cx)
        });
    // A folder is opened and shut by the tree itself, and the files are told of it; a file is not the tree's to deal with.
    let line = if dir {
        line
    } else {
        let (clicked, path) = (shown.clicked.clone(), path.clone());
        line.on_click(move |_, window, cx| clicked(&path, window, cx))
    };
    probe::named(line, || format!("file-{}", probe::slug(&relative, || ix.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Entry;

    fn item(path: &str, depth: usize, dir: bool, open: bool) -> Row {
        let name = path.rsplit('/').next().unwrap().to_string();
        Row::Item { entry: Entry { path: PathBuf::from(path), name, dir }, depth, open }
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
}
