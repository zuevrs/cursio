//! The crumbs in the head of a file that is read in the panel (a file of this computer; one that is shown as it was at a revision, or that is read on another computer, keeps its name and its
//! folders in one line): each folder of the file's path and the file itself is a small button with a chevron between them, and a press on a crumb opens a list of the files that stand beside it
//! (for the file, the files of its own folder; for a folder, the files of the folder that holds it). A file chosen in the list is read in the place of this one, so a person who reads one file
//! and wants its neighbour does not go back to the tree. Cursor's tab of a file has the same row and the same list.
//!
//! What a crumb is, which of them are shown, what a folder lists and where a key moves the lit row has no window and is tested alone (`tests` below); the row, the list, the scrim that puts the
//! list away and the keys are the methods of the window at the end.

use super::*;
use crate::read_later;
use std::path::Component;

/// The folders that stand before the file in a head that has room for them; the ones before those are folded into one ellipsis.
const MOST_FOLDERS: usize = 3;
/// The same in a head that is short of room (the width at which the head keeps pictures only).
const MOST_FOLDERS_TIGHT: usize = 1;
/// How many files a list shows at the most. A folder that has more is cut here, in the order of the names, and the list says so under its last row.
pub(super) const MOST_LISTED: usize = 2000;
/// How many files of a folder are read before the rest is left unread: a folder of a hundred thousand files is not held in memory for a list that shows two thousand.
const MOST_READ: usize = 20_000;
/// How many rows a page key moves.
const PAGE: usize = 8;
/// The height of a row of the list, in points.
const ROW: f32 = 28.0;
/// The list is never taller than this, nor than the window leaves it (`AIR` is kept free under it).
const LIST_MOST: f32 = 320.0;
const AIR: f32 = 80.0;
/// The least height that the list keeps in a window that is very short.
const LIST_LEAST: f32 = 120.0;
/// How wide the list is at the least and at the most; a longer name is cut with an ellipsis.
const WIDTH_LEAST: f32 = 320.0;
const WIDTH_MOST: f32 = 420.0;
/// How far under the crumb the list stands.
const BELOW: f32 = 4.0;

/// One piece of the path of a file inside its project: a folder, or the file itself (the last).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Crumb {
    pub(super) label: String,
    pub(super) is_file: bool,
}

/// `path` with each `.` and each `..` that has a folder before it taken out, by the words and not by the disk (`a/../b.txt` is `b.txt`, as a person reads it, and a link in the way does not change
/// that): the crumbs and the folders they list are both made from this, so they cannot read the path two ways. A `..` that has nothing before it in a relative path stays, as a piece named `..`;
/// nothing is above a root, so a `..` at the start of an absolute path goes.
pub(super) fn resolved(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                let (folder, root) = match out.components().next_back() {
                    Some(Component::Normal(_)) => (true, false),
                    Some(Component::RootDir | Component::Prefix(_)) => (false, true),
                    _ => (false, false),
                };
                if folder {
                    out.pop();
                } else if !root {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The pieces of `inside`, the path of a file from the root of its project, in order: each folder, then the file. A root, a drive and a `.` are no pieces, and a `..` is taken out with the folder
/// before it (`resolved`).
pub(super) fn crumbs_of(inside: &Path) -> Vec<Crumb> {
    let parts: Vec<String> = resolved(inside)
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            Component::ParentDir => Some("..".to_string()),
            _ => None,
        })
        .collect();
    let last = parts.len().saturating_sub(1);
    parts.into_iter().enumerate().map(|(at, label)| Crumb { label, is_file: at == last }).collect()
}

/// The path of the file as the head says it (`resolved`), and the crumbs of it from the root of the project (the root as its words say it too): a file that is not under the root has every piece of
/// its path for a crumb.
pub(super) fn crumbs_in(path: &Path, root: &Path) -> (PathBuf, Vec<Crumb>) {
    let path = resolved(path);
    let crumbs = crumbs_of(path.strip_prefix(resolved(root)).unwrap_or(&path));
    (path, crumbs)
}

/// How many of the first folders are folded away so that no more than `most` folders stand before the file: the crumbs from that one on are the ones that are drawn.
pub(super) fn folded(crumbs: &[Crumb], most: usize) -> usize {
    crumbs.len().saturating_sub(1).saturating_sub(most)
}

/// The folder whose files the crumb `at` of a path of `count` pieces lists: the one that holds it (for the file, its own folder). It is counted from the end of `path` with its `..` taken out
/// (`resolved`, as the crumbs are), so it holds whether or not the file is under the root of its project, and a `..` in the path moves the crumbs and the folders together.
pub(super) fn holder_of(path: &Path, count: usize, at: usize) -> Option<PathBuf> {
    resolved(path).ancestors().nth(count.checked_sub(at)?).map(Path::to_path_buf)
}

/// One file of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Beside {
    pub(super) name: String,
    pub(super) path: PathBuf,
}

/// The files of a folder as a list shows them: in the order of the names with no regard to the case, and whether the folder had more than a list takes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Listing {
    pub(super) files: Vec<Beside>,
    pub(super) cut: bool,
}

/// The files that stand in `folder`: not the folders, not what the system keeps for itself (`.DS_Store`). A link to a file is a file. A folder that cannot be read has no files.
pub(super) fn files_in(folder: &Path) -> Listing {
    let Ok(read) = std::fs::read_dir(folder) else { return Listing::default() };
    let mut files = Vec::new();
    let mut unread = false;
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_file = entry.file_type().is_ok_and(|kind| kind.is_file() || (kind.is_symlink() && std::fs::metadata(entry.path()).is_ok_and(|meta| meta.is_file())));
        if !is_file || name == ".DS_Store" {
            continue;
        }
        if files.len() >= MOST_READ {
            unread = true;
            break;
        }
        files.push(Beside { name, path: entry.path() });
    }
    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.name.cmp(&b.name)));
    let cut = unread || files.len() > MOST_LISTED;
    files.truncate(MOST_LISTED);
    Listing { files, cut }
}

/// The row a list stands on when it opens: the file that is read, when the list has it, else the first.
pub(super) fn start_row(files: &[Beside], current: &Path) -> usize {
    files.iter().position(|file| file.path == current).unwrap_or(0)
}

/// Where a key takes the lit row of a list of `len` rows that stands on `at`: one row (round to the other end from the first or the last, as the arrows of every list do, unless the
/// key is `held`), a page, or all the way to an end. None for a key that moves nothing.
pub(super) fn moved_row(key: &str, at: usize, len: usize, held: bool) -> Option<usize> {
    let last = len.checked_sub(1)?;
    Some(match key {
        "down" | "up" => crate::controls::walk(key, at, len, held)?,
        "pagedown" => (at + PAGE).min(last),
        "pageup" => at.saturating_sub(PAGE),
        "home" => 0,
        "end" => last,
        _ => return None,
    })
}

/// How wide the list of these files is: what its longest name takes, between the least and the most.
fn width_of(files: &[Beside]) -> f32 {
    let longest = files.iter().map(|file| file.name.chars().count()).max().unwrap_or(0);
    (longest as f32 * 7.4 + 64.0).clamp(WIDTH_LEAST, WIDTH_MOST)
}

/// The list that a crumb has open under it.
pub(super) struct Crumbs {
    /// The crumb it belongs to, by its place in the whole path (a crumb that is folded away has none).
    pub(super) at: usize,
    /// The name of that crumb, for the words that the harness reads.
    pub(super) of: String,
    pub(super) listing: Listing,
    /// The row that the pointer or the keys stand on.
    pub(super) row: usize,
    pub(super) scroll: gpui_kit::ScrollHandle,
    /// The folder is still being read, off the window's thread (a mount that does not answer would hold the window): the list has no rows to show yet, and the keys that move in it wait for them.
    pub(super) reading: bool,
    /// The read, which goes with the list: a list that is put away lets go of it, and what it finds then lands on nothing.
    read: Option<Task<()>>,
}

impl Workspace {
    /// The row of crumbs of the head: the folders of the path (the first ones folded into an ellipsis when they are many) and the file, a chevron between each two. The file is the only
    /// one in the ink of the text; a folder is quiet and takes the ink of the text when it is pointed at or open.
    pub(super) fn preview_crumbs(&self, preview: &Preview, tight: bool, window: &Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let (_, all) = crumbs_in(&preview.path, &preview.root);
        let hidden = folded(&all, if tight { MOST_FOLDERS_TIGHT } else { MOST_FOLDERS });
        let open_at = preview.aids.crumbs.as_ref().map(|open| open.at);
        let chevron = || div().flex_none().child(glyph(assets::CHEVRON_RIGHT, controls::ICON_SMALL, theme.text_faint));
        let mut row = div().min_w_0().flex().items_center().overflow_hidden();
        if hidden > 0 {
            row = row.child(div().flex_none().px(px(4.0)).text_size(px(13.5)).text_color(theme.text_faint).child("\u{2026}")).child(chevron());
        }
        for (at, crumb) in all.iter().enumerate().skip(hidden) {
            if at > hidden {
                row = row.child(chevron());
            }
            let open = open_at == Some(at);
            let list = if open { self.crumbs_list(preview, window, cx) } else { None };
            row = row.child(self.crumb_button(crumb, at, open, list, window, cx));
        }
        row
    }

    /// One crumb: a button as high as a control is found in (`controls::HIT`), a stop of the Tab key, with the list under it while it is open (`list` is none while the folder is still being read, and
    /// the crumb already looks open).
    fn crumb_button(&self, crumb: &Crumb, at: usize, open: bool, list: Option<gpui_kit::AnyElement>, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        let ink = if crumb.is_file { theme.text } else { theme.text_faint };
        let label = SharedString::from(crumb.label.clone());
        let tip = SharedString::from(tr_f!("Files beside {name}", name = crumb.label));
        let button = div()
            .id(("preview-crumb-button", at))
            .h(px(controls::HIT))
            .min_w(px(controls::HIT))
            .px(px(6.0))
            .flex()
            .items_center()
            .justify_center()
            .shaped(crate::design::Form::Chip)
            .cursor_pointer()
            .text_size(px(13.5))
            .text_color(ink)
            .when(crumb.is_file, |this| this.font_weight(gpui_kit::FontWeight::SEMIBOLD))
            .when(open, |this| this.bg(quiet.hover).text_color(theme.text))
            .map(|crumb| crate::controls::fade_hover_with_press(crumb.hover(move |style| style.text_color(theme.text)), quiet.hover, move |crumb| crumb.hover(move |style| style.bg(quiet.hover).text_color(theme.text))))
            .active(move |style| style.bg(quiet.pressed))
            .tooltip(widgets::tip_rows_of(vec![(tip, None)], None, theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.crumbs_toggle(at, window, cx)))
            .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(label));
        let button = probe::named(button, move || format!("preview-crumb-{at}"));
        // The folders are cut before the file is: its stop shrinks the least.
        let shrink = if crumb.is_file { 1.0 } else { 2.0 };
        let name = format!("preview-crumb-{at}");
        self.card_stop_over(&name, button, crate::design::Form::Chip.corner(), window, cx, move |this, window, cx| this.crumbs_toggle(at, window, cx))
            .min_w_0()
            .flex_shrink(shrink)
            .children(list)
            .into_any_element()
    }

    /// The list of the crumb that is open: a zero-sized box at the crumb's foot holds it (the crumb's stop is the box it stands in), and the library moves it to fit where the window has no room
    /// for it. None when no list is open, and while its folder is still being read.
    fn crumbs_list(&self, preview: &Preview, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let open = preview.aids.crumbs.as_ref().filter(|open| !open.reading)?;
        let theme = self.theme;
        let height = LIST_MOST.min(f32::from(window.viewport_size().height) - AIR).max(LIST_LEAST);
        let rows: Vec<gpui_kit::AnyElement> = open
            .listing
            .files
            .iter()
            .enumerate()
            .map(|(ix, file)| {
                let (lit, here) = (ix == open.row, file.path == preview.path);
                probe::named(
                    div()
                        .id(("preview-sibling-row", ix))
                        .flex_none()
                        .w_full()
                        .h(px(ROW))
                        .px(px(design::SM))
                        .flex()
                        .items_center()
                        .gap(px(design::SM))
                        .shaped(crate::design::Form::Chip)
                        .cursor_pointer()
                        .text_size(px(12.5))
                        .text_color(if here { theme.text } else { theme.text_dim })
                        .when(here, |row| row.font_weight(gpui_kit::FontWeight::MEDIUM))
                        .when(lit, |row| row.bg(design::selected(&theme, Tone::Floating)))
                        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                            if *hovered {
                                this.crumbs_point_at(ix, false, cx);
                            }
                        }))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.crumbs_open_sibling(ix, window, cx)))
                        .child(div().flex_none().child(glyph(crate::files_list::icon_of(&file.name, false, false), controls::ICON_SMALL, theme.text_faint)))
                        .child(div().min_w_0().flex_1().overflow_hidden().whitespace_nowrap().text_ellipsis().child(SharedString::from(file.name.clone()))),
                    move || format!("preview-sibling-{ix}"),
                )
                .into_any_element()
            })
            .collect();
        let empty = rows.is_empty().then(|| {
            probe::named(
                div().flex_none().h(px(ROW)).px(px(design::SM)).flex().items_center().text_size(px(12.5)).text_color(theme.text_faint).child(tr!("No files here")),
                || "preview-crumbs-empty".to_string(),
            )
        });
        let foot = open.listing.cut.then(|| {
            div()
                .flex_none()
                .px(px(design::SM))
                .py(px(6.0))
                .text_size(px(11.5))
                .text_color(theme.text_faint)
                .child(SharedString::from(tr_f!("Showing the first {count} files.", count = diff::thousands(MOST_LISTED))))
        });
        let list = div().id("preview-crumbs-list").flex().flex_col().max_h(px(height)).overflow_y_scroll().track_scroll(&open.scroll).children(rows).children(empty).children(foot);
        let card = widgets::card_of(theme, design::POP)
            .w(px(width_of(&open.listing.files)))
            .p(px(design::HALF))
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(list);
        let card = controls::mount(probe::named(card, || "preview-crumbs-popup".to_string()), "preview-crumbs-mount");
        let held = gpui_kit::deferred(gpui_kit::anchored().child(card).snap_to_window_with_margin(px(design::SM))).with_priority(crate::layers::Layer::PopupOver.level());
        Some(div().absolute().top(px(controls::HIT + BELOW)).left_0().size_0().child(held).into_any_element())
    }

    /// What puts the list away when the pointer is pressed anywhere else: a layer over the whole file, under the list. None when no list is open.
    pub(super) fn crumbs_scrim(&self, preview: &Preview, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        preview.aids.crumbs.as_ref()?;
        let put_away = |this: &mut Self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| this.crumbs_close(cx);
        let scrim = div()
            .id("preview-crumbs-scrim")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(put_away))
            .on_mouse_down(MouseButton::Right, cx.listener(put_away));
        Some(gpui_kit::deferred(probe::named(scrim, || "preview-crumbs-scrim".to_string())).with_priority(crate::layers::Layer::Popup.level()).into_any_element())
    }

    /// The press of a crumb: its list opens (the keys are the list's while it is open), or goes away when it was the crumb's own that was open. The folder is read off the window's thread, so a
    /// mount that does not answer holds nothing but this list: it has its rows when they arrive (`crumbs_listed`), and a press of the crumb again, Esc or a press elsewhere puts it away meanwhile.
    pub(super) fn crumbs_toggle(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        if preview.aids.crumbs.as_ref().is_some_and(|open| open.at == at) {
            preview.aids.crumbs = None;
            cx.notify();
            return;
        }
        let (path, all) = crumbs_in(&preview.path, &preview.root);
        let (Some(crumb), Some(folder)) = (all.get(at), holder_of(&path, all.len(), at)) else { return };
        let (label, shown) = (crumb.label.clone(), preview.path.clone());
        let read = cx.spawn(async move |this, cx| {
            let listing = read_later::off_the_window(cx.background_executor(), move || files_in(&folder)).await;
            this.update(cx, |this, cx| this.crumbs_listed(at, &shown, listing, cx)).ok();
        });
        preview.aids.crumbs = Some(Crumbs { at, of: label, listing: Listing::default(), row: 0, scroll: gpui_kit::ScrollHandle::new(), reading: true, read: Some(read) });
        window.focus(&self.peek_focus, cx);
        cx.notify();
    }

    /// The folder of the crumb that is open was read: its files are the rows of the list now, and the light is on the file that is read. A list that was put away, or is another crumb's or another
    /// file's, takes nothing.
    fn crumbs_listed(&mut self, at: usize, shown: &Path, listing: Listing, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut().filter(|preview| preview.path == shown) else { return };
        let Some(open) = preview.aids.crumbs.as_mut().filter(|open| open.at == at && open.reading) else { return };
        open.row = start_row(&listing.files, &preview.path);
        open.listing = listing;
        open.reading = false;
        open.read = None;
        open.scroll.scroll_to_item(open.row);
        cx.notify();
    }

    /// The list goes away, and the file stays as it is.
    pub(super) fn crumbs_close(&mut self, cx: &mut Context<Self>) {
        if let Some(preview) = self.files.card.preview.as_mut()
            && preview.aids.crumbs.take().is_some()
        {
            cx.notify();
        }
    }

    /// The row that is lit: where the pointer is, or where a key took it (`scroll`: the list is moved to show it).
    fn crumbs_point_at(&mut self, row: usize, scroll: bool, cx: &mut Context<Self>) {
        let Some(open) = self.files.card.preview.as_mut().and_then(|preview| preview.aids.crumbs.as_mut()) else { return };
        if open.row != row {
            open.row = row;
            cx.notify();
        }
        if scroll {
            open.scroll.scroll_to_item(row);
        }
    }

    /// A file of the list is read in the place of this one. The file that is read already only puts the list away.
    pub(super) fn crumbs_open_sibling(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let picked = self.files.card.preview.as_ref().and_then(|preview| {
            let file = preview.aids.crumbs.as_ref()?.listing.files.get(ix)?;
            Some((file.path.clone(), file.path == preview.path))
        });
        match picked {
            Some((path, false)) => self.preview_open(&path, window, cx),
            _ => self.crumbs_close(cx),
        }
    }

    /// The keys of a list that is open: the arrows, Page and the ends move the lit row, Enter reads its file, Esc puts the list away and nothing else (the next one puts the file away).
    /// Anything else is not the list's: a key with Command, Control or Alt is a shortcut of the window, and a letter is nobody's here. True when the key was taken.
    pub(super) fn crumbs_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((row, len)) = self.files.card.preview.as_ref().and_then(|preview| preview.aids.crumbs.as_ref()).map(|open| (open.row, open.listing.files.len())) else {
            return false;
        };
        let modifiers = event.keystroke.modifiers;
        if modifiers.platform || modifiers.control || modifiers.alt {
            return false;
        }
        match event.keystroke.key.as_str() {
            "escape" => self.crumbs_close(cx),
            "enter" => self.crumbs_open_sibling(row, window, cx),
            key => match moved_row(key, row, len, event.is_held) {
                Some(to) => self.crumbs_point_at(to, true, cx),
                None => return false,
            },
        }
        cx.stop_propagation();
        cx.notify();
        true
    }

    /// What the harness says of the crumbs: the path as they say it, and the list that is open.
    pub(super) fn crumbs_describe(&self, out: &mut String) {
        let Some(preview) = self.files.card.preview.as_ref().filter(|preview| !preview.far && preview.at.is_none()) else { return };
        let (_, all) = crumbs_in(&preview.path, &preview.root);
        out.push_str(&format!("crumbs: {}\n", all.iter().map(|crumb| crumb.label.as_str()).collect::<Vec<_>>().join(" > ")));
        if let Some(open) = preview.aids.crumbs.as_ref() {
            out.push_str(&format!(
                "crumbs open: {} | {} file{}{} | row {}{}\n",
                open.of,
                open.listing.files.len(),
                if open.listing.files.len() == 1 { "" } else { "s" },
                // A plus after the count says that the list stops at the most it shows.
                if open.listing.cut { "+" } else { "" },
                open.row,
                // A list whose folder is not read yet has no rows to count.
                if open.reading { " | reading" } else { "" },
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    fn labels(crumbs: &[Crumb]) -> Vec<&str> {
        crumbs.iter().map(|crumb| crumb.label.as_str()).collect()
    }

    #[test]
    fn a_path_is_its_folders_in_order_and_then_its_file() {
        let crumbs = crumbs_of(Path::new("src/workspace/card/preview.rs"));
        assert_eq!(labels(&crumbs), ["src", "workspace", "card", "preview.rs"]);
        assert_eq!(crumbs.iter().map(|crumb| crumb.is_file).collect::<Vec<_>>(), [false, false, false, true]);
        let alone = crumbs_of(Path::new("README.md"));
        assert_eq!(labels(&alone), ["README.md"]);
        assert!(alone[0].is_file, "a file in the root of its project is the one crumb, and it is the file");
        assert!(crumbs_of(Path::new("")).is_empty(), "nothing is no crumb");
        // A root and a dot are not pieces of a path that a person reads.
        assert_eq!(labels(&crumbs_of(Path::new("/a/./b.txt"))), ["a", "b.txt"]);
    }

    #[test]
    fn a_dot_dot_in_a_path_is_taken_out_with_the_folder_before_it_so_the_crumbs_and_the_folders_they_list_agree() {
        // `a/..` is nothing: the file stands beside `a`, its one crumb is the file, and the folder it lists is the one above `a`.
        let crumbs = crumbs_of(Path::new("a/../b.txt"));
        assert_eq!(labels(&crumbs), ["b.txt"]);
        assert!(crumbs[0].is_file);
        assert_eq!(holder_of(Path::new("/p/a/../b.txt"), crumbs.len(), 0).as_deref(), Some(Path::new("/p")), "the folder above `a`, as the one crumb says");
        // A `..` that has no folder before it in a relative path is a piece of it, and the folder that its crumb lists is the one that it names.
        let above = crumbs_of(Path::new("../b"));
        assert_eq!(labels(&above), ["..", "b"]);
        assert_eq!(holder_of(Path::new("../b"), above.len(), 1).as_deref(), Some(Path::new("..")));
        // A `..` at the end takes the folder before it away: the path is `a`, and `a` is what it lists beside.
        let ends = crumbs_of(Path::new("a/b/.."));
        assert_eq!(labels(&ends), ["a"]);
        assert_eq!(holder_of(Path::new("/p/a/b/.."), ends.len(), 0).as_deref(), Some(Path::new("/p")));
        // Nothing is above a root; and a project's root with a `..` in it is read the same way as the file's path is.
        assert_eq!(labels(&crumbs_of(Path::new("/../x"))), ["x"]);
        let (path, inside) = crumbs_in(Path::new("/p/src/../lib/a.rs"), Path::new("/p/./"));
        assert_eq!((path.as_path(), labels(&inside)), (Path::new("/p/lib/a.rs"), vec!["lib", "a.rs"]));
    }

    #[test]
    fn the_first_folders_are_folded_so_that_no_more_than_the_most_stand_before_the_file() {
        let crumbs = crumbs_of(Path::new("a/b/c/d/e/f.txt"));
        assert_eq!(folded(&crumbs, 3), 2, "five folders, three kept, two folded");
        assert_eq!(folded(&crumbs, 1), 4);
        assert_eq!(folded(&crumbs, 9), 0, "a path that fits folds nothing");
        assert_eq!(folded(&crumbs_of(Path::new("f.txt")), 0), 0, "the file is never folded");
        assert_eq!(folded(&[], 3), 0);
    }

    #[test]
    fn a_crumb_lists_the_folder_that_holds_it_whether_or_not_the_file_is_under_the_root_of_its_project() {
        let path = Path::new("/work/project/src/deep/a.rs");
        // The root of the project is `/work/project`: the crumbs are `src`, `deep` and `a.rs`.
        assert_eq!(holder_of(path, 3, 2).as_deref(), Some(Path::new("/work/project/src/deep")), "the file lists its own folder");
        assert_eq!(holder_of(path, 3, 1).as_deref(), Some(Path::new("/work/project/src")), "a folder lists the folder that holds it");
        assert_eq!(holder_of(path, 3, 0).as_deref(), Some(Path::new("/work/project")));
        // A file outside any root has every piece of its path for a crumb.
        let crumbs = crumbs_of(path);
        assert_eq!(labels(&crumbs), ["work", "project", "src", "deep", "a.rs"]);
        assert_eq!(holder_of(path, crumbs.len(), 0).as_deref(), Some(Path::new("/")));
        assert_eq!(holder_of(path, 3, 4), None, "a crumb that the path does not have lists nothing");
    }

    #[test]
    fn a_list_has_the_files_of_a_folder_by_name_and_not_its_folders() {
        let scratch = Scratch::new("crumbs-files");
        let root = scratch.create().to_path_buf();
        for name in ["beta.txt", "Alpha.txt", "alpha2.txt", ".DS_Store", ".hidden"] {
            std::fs::write(root.join(name), "x").unwrap_or_default();
        }
        std::fs::create_dir_all(root.join("a-folder")).unwrap_or_default();
        let listing = files_in(&root);
        let names: Vec<&str> = listing.files.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(names, [".hidden", "Alpha.txt", "alpha2.txt", "beta.txt"], "by name with no regard to the case; no folder, and not the file the system keeps");
        assert!(!listing.cut);
        assert_eq!(listing.files[1].path, root.join("Alpha.txt"));
        assert_eq!(files_in(&root.join("nothing-here")), Listing::default(), "a folder that cannot be read has no files");
        assert_eq!(files_in(&root.join("a-folder")), Listing::default(), "a folder with no files has none");
    }

    #[test]
    fn a_folder_of_more_files_than_a_list_takes_is_cut_and_says_so() {
        let scratch = Scratch::new("crumbs-many");
        let root = scratch.create().to_path_buf();
        for n in 0..(MOST_LISTED + 5) {
            std::fs::write(root.join(format!("f{n:05}.txt")), "").unwrap_or_default();
        }
        let listing = files_in(&root);
        assert_eq!(listing.files.len(), MOST_LISTED);
        assert!(listing.cut);
        assert_eq!(listing.files[0].name, "f00000.txt", "what is kept is the first by name");
    }

    // Mended to the NEW fact: the arrows of this list stopped at its ends (the last row stayed the last, the first the first), and now come round there as the arrows
    // of every list do; a key that is held still stops, and the pages stop as they do everywhere.
    #[test]
    fn a_list_opens_on_the_file_that_is_read_and_the_keys_stay_inside_it() {
        let files: Vec<Beside> = ["a", "b", "c", "d"].iter().map(|name| Beside { name: name.to_string(), path: PathBuf::from(format!("/p/{name}")) }).collect();
        assert_eq!(start_row(&files, Path::new("/p/c")), 2);
        assert_eq!(start_row(&files, Path::new("/p/zzz")), 0, "a file the list does not have: the first row");
        assert_eq!(start_row(&[], Path::new("/p/c")), 0);

        assert_eq!(moved_row("down", 1, 4, false), Some(2));
        assert_eq!(moved_row("down", 3, 4, false), Some(0), "from the last row down comes round to the first");
        assert_eq!(moved_row("up", 0, 4, false), Some(3), "and up from the first comes round to the last");
        assert_eq!(moved_row("down", 3, 4, true), Some(3), "a key that is held stops at the last row");
        assert_eq!(moved_row("up", 0, 4, true), Some(0), "and at the first");
        assert_eq!(moved_row("up", 3, 4, false), Some(2));
        assert_eq!(moved_row("home", 3, 4, false), Some(0));
        assert_eq!(moved_row("end", 0, 4, false), Some(3));
        assert_eq!(moved_row("pagedown", 0, 40, false), Some(PAGE));
        assert_eq!(moved_row("pageup", 3, 40, false), Some(0));
        assert_eq!(moved_row("down", 0, 0, false), None, "no rows, nothing to move");
        assert_eq!(moved_row("a", 0, 4, false), None, "a letter moves nothing");
    }
}
