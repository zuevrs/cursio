//! A CSV or a TSV in the viewer, in a window of GPUI's test platform: that it opens as a table, where its head and its cells stand, what the foot
//! says of what is not shown, the way to the text and back, and the keys. The files are made by the test in a folder of its own and the tree is
//! a stand-in of that folder; the pane is a Terminal that nothing runs in, and the file is read in the Files tab of the panel at its right.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

pub(super) type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A folder of the test's own, taken away with it.
pub(super) struct Folder(pub(super) PathBuf);

impl Folder {
    pub(super) fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("cursio-table-window-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    pub(super) fn write(&self, name: &str, text: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A window of `size` points with one tab of one pane, which is in `root`, and a stand-in tree of `root` for the files. A file that is read opens the panel, and the tree of a panel that is
/// open follows the folder of the pane in front, so the pane is in the folder of the test. The file is read in the panel: at its right, in what the panel leaves of `size` after the panes'
/// least and the tree's column.
pub(super) fn open(cx: &mut TestAppContext, size: (f32, f32), root: &Path) -> Opened {
    let root = root.to_path_buf();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        ws.active = 0;
        if let Some(pane) = ws.panes.get(&1) {
            pane.terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone()));
        }
        ws.files.tree = Some(crate::files::Tree::far(root));
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(size.0), gpui_kit::px(size.1)));
        window.bounds_changed(cx);
    })
    .unwrap();
    draw(cx, handle);
    (guard, handle, view)
}

/// `open` with the panel made as wide as the window lets it go (its edge taken to the left): the file that is read at the right of the tree has most of the window then, as the
/// viewer that covered the panes had. What wants a page of 900 points (the list of headings of a Markdown page) is read there.
pub(super) fn open_wide(cx: &mut TestAppContext, size: (f32, f32), root: &Path) -> Opened {
    let opened = open(cx, size, root);
    act(cx, &opened, |ws, _, cx| {
        ws.files.width = Some(crate::workspace::files_panel::Made::Share(0.9));
        cx.notify();
    });
    opened
}

/// The window drawn a few times, with what is read out of the way of it taken in between.
fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// What the workspace does, and then the window as it is after.
fn act(cx: &mut TestAppContext, opened: &Opened, what: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| view.update(cx, |ws, cx| what(ws, window, cx))).unwrap();
    cx.run_until_parked();
    draw(cx, *handle);
}

/// The file asked for, read, and drawn. The panel that it opens grows to its width over a moment of the motion clock (`eased_dock_box`), so the clock goes past the end of that and the
/// window is drawn again: what is read next is the file at its place.
pub(super) fn ask(cx: &mut TestAppContext, opened: &Opened, path: PathBuf) {
    act(cx, opened, move |ws, window, cx| ws.preview_open(&path, window, cx));
    crate::widgets::advance_clock(std::time::Duration::from_millis(600));
    draw(cx, opened.1);
}

/// What the harness says of the file that is looked at.
pub(super) fn said(cx: &mut TestAppContext, opened: &Opened) -> String {
    opened.2.read_with(cx, |ws, _| {
        let mut said = String::new();
        ws.preview_describe(&mut said);
        said
    })
}

pub(super) fn key(cx: &mut TestAppContext, opened: &Opened, name: &str) {
    let event = KeyDownEvent { keystroke: crate::testkit::keys::parse(name).expect("a key"), is_held: false, prefer_character_input: false };
    act(cx, opened, move |ws, window, cx| ws.preview_key(&event, window, cx));
}

pub(super) type Boxes = std::collections::BTreeMap<String, [f32; 4]>;

pub(super) fn boxes(cx: &mut TestAppContext, opened: &Opened, prefix: &str) -> Boxes {
    spots(cx, opened.1, prefix)
}

/// Where the control of this name stands; the names there are, when it is not there.
pub(super) fn at(boxes: &Boxes, name: &str) -> [f32; 4] {
    boxes.get(name).copied().unwrap_or_else(|| panic!("`{name}` is not drawn; what is: {:?}", boxes.keys().collect::<Vec<_>>()))
}

#[gpui_kit::test]
fn a_csv_opens_as_a_table_with_its_head_over_the_rows_and_a_column_has_the_one_width_all_the_way_down(cx: &mut TestAppContext) {
    let folder = Folder::new("plain");
    let path = folder.write("fruit.csv", "name,count,price\napple,3,0.5\nwatermelon,12,0.75\n");
    let opened = open(cx, (1000.0, 700.0), &folder.0);
    ask(cx, &opened, path);
    let said = said(cx, &opened);
    assert!(said.contains("preview: fruit.csv (") && said.contains(") table, 3 columns, 2 rows"), "{said}");
    assert!(said.contains("preview table: comma delimiter, head, 3 columns, 2 rows, 0 more rows, 0 more columns, whole"), "{said}");
    assert!(said.contains("preview table widths: 10 5 5"), "{said}");
    assert!(said.contains("preview table alignment: left right right"), "{said}");
    let found = boxes(cx, &opened, "preview-table");
    for column in 0..3 {
        let head = self::at(&found, &format!("preview-table-head-{column}"));
        let cell = self::at(&found, &format!("preview-table-cell-0-{column}"));
        assert_eq!((head[0], head[2]), (cell[0], cell[2]), "column {column}: the head and the first row have one left edge and one width");
        assert!(cell[1] > head[1], "column {column}: the rows are under the head");
    }
    let (first, second) = (at(&found, "preview-table-head-0"), at(&found, "preview-table-head-1"));
    assert_eq!(first[0] + first[2], second[0], "the columns touch: their room is inside them");
    assert!(first[2] > second[2], "the column of long names is wider than the column of numbers");
    assert!(found.contains_key("preview-table-as-text") && found.contains_key("preview-table-foot"), "the way to the text is always at the foot: {found:?}");
    assert!(!found.contains_key("preview-table-told"), "nothing is left out, so the foot says nothing of it");
}

#[gpui_kit::test]
fn a_file_with_more_rows_than_are_kept_says_how_many_are_not_shown(cx: &mut TestAppContext) {
    let folder = Folder::new("rows");
    let mut text = String::from("n,v\n");
    for row in 0..2_500 {
        text.push_str(&format!("{row},x\n"));
    }
    let path = folder.write("long.csv", text);
    let opened = open(cx, (1000.0, 700.0), &folder.0);
    ask(cx, &opened, path);
    let said = said(cx, &opened);
    assert!(said.contains("preview table: comma delimiter, head, 2 columns, 2000 rows, 500 more rows, 0 more columns, whole"), "{said}");
    assert!(said.contains(") table, 2 columns, 2500 rows"), "the head of the card counts them all: {said}");
    assert!(boxes(cx, &opened, "preview-table").contains_key("preview-table-told"), "the foot has the line");
}

#[gpui_kit::test]
fn show_as_text_reads_the_file_again_as_text_and_the_text_has_the_way_back(cx: &mut TestAppContext) {
    let folder = Folder::new("flip");
    let path = folder.write("fruit.csv", "name,count\napple,3\npear,12\n");
    let opened = open(cx, (1000.0, 700.0), &folder.0);
    ask(cx, &opened, path);
    assert!(said(cx, &opened).contains(") table, 2 columns, 2 rows"));
    assert!(!boxes(cx, &opened, "preview-text-as-table").contains_key("preview-text-as-table"), "a table has no way to itself");

    act(cx, &opened, |ws, _, cx| ws.preview_show_as(Form::Text, cx));
    let text = said(cx, &opened);
    assert!(text.contains(") text, 3 lines, 3 drawn"), "{text}");
    assert!(text.contains("preview table: shown as text"), "{text}");
    assert!(!text.contains("preview table widths"), "{text}");
    let found = boxes(cx, &opened, "preview-");
    assert!(found.contains_key("preview-text-as-table") && found.contains_key("preview-text-foot"), "the way back is at the foot of the text: {found:?}");
    assert!(!found.contains_key("preview-table-as-text"), "{found:?}");

    act(cx, &opened, |ws, _, cx| ws.preview_show_as(Form::Natural, cx));
    assert!(said(cx, &opened).contains(") table, 2 columns, 2 rows"), "and back to the table");
}

#[gpui_kit::test]
fn a_tsv_and_a_txt_of_tabs_are_tables_and_a_txt_of_words_is_text(cx: &mut TestAppContext) {
    let folder = Folder::new("kinds");
    let tsv = folder.write("a.tsv", "id\tname\n1\tann\n2\tbob\n");
    let tabs = folder.write("b.txt", "id\tname\n1\tann\n2\tbob\n3\tcy\n");
    let words = folder.write("c.txt", "Dear all,\nthe meeting is at noon, bring coffee,\nthanks, bye\n");
    let semi = folder.write("d.csv", "a;b;c\n1,5;2,5;3\n4,5;5,5;6\n");
    let opened = open(cx, (1000.0, 700.0), &folder.0);
    ask(cx, &opened, tsv);
    assert!(said(cx, &opened).contains("preview table: tab delimiter, head, 2 columns, 2 rows"));
    ask(cx, &opened, tabs);
    assert!(said(cx, &opened).contains("preview table: tab delimiter, head, 2 columns, 3 rows"));
    ask(cx, &opened, words);
    let text = said(cx, &opened);
    assert!(text.contains(") text, 3 lines") && !text.contains("preview table"), "prose stays text, and has no way to a table: {text}");
    assert!(!boxes(cx, &opened, "preview-text-as-table").contains_key("preview-text-as-table"));
    ask(cx, &opened, semi);
    let text = said(cx, &opened);
    assert!(text.contains("preview table: semicolon delimiter, head, 3 columns, 2 rows"), "the delimiter is told from the rows: {text}");
    assert!(text.contains("preview table alignment: right right right"), "decimal commas are numbers: {text}");
}

#[gpui_kit::test]
fn a_csv_that_is_not_text_is_a_card_and_one_that_is_not_there_says_so(cx: &mut TestAppContext) {
    let folder = Folder::new("odd");
    let binary = folder.write("data.csv", b"x,y\n\0\0\0\n");
    let empty = folder.write("empty.csv", "");
    let opened = open(cx, (1000.0, 700.0), &folder.0);
    ask(cx, &opened, binary);
    assert!(said(cx, &opened).contains(") binary"));
    ask(cx, &opened, empty);
    let text = said(cx, &opened);
    assert!(text.contains(") table, 0 columns, 0 rows"), "{text}");
    ask(cx, &opened, folder.0.join("gone.csv"));
    assert!(said(cx, &opened).contains("not shown: It cannot be read: "));
}

#[gpui_kit::test]
fn the_keys_scroll_the_rows_and_go_sideways_over_columns_that_do_not_fit(cx: &mut TestAppContext) {
    let folder = Folder::new("keys");
    let mut text = (0..30).map(|column| format!("column number {column:02}")).collect::<Vec<_>>().join(",") + "\n";
    for row in 0..400 {
        text.push_str(&(0..30).map(|column| format!("cell of row {row} in column {column}")).collect::<Vec<_>>().join(","));
        text.push('\n');
    }
    let path = folder.write("wide.csv", text);
    let opened = open(cx, (900.0, 700.0), &folder.0);
    ask(cx, &opened, path);
    let (handle, across) = opened.2.read_with(cx, |ws, _| {
        let preview = ws.files.card.preview.as_ref().expect("a file is open");
        (preview.scroll.clone(), preview.across.clone())
    });
    assert!(f32::from(across.max_offset().x) > 100.0, "30 columns of 20 cells do not fit in 900 points: {:?}", across.max_offset());
    assert_eq!(f32::from(across.offset().x), 0.0);
    key(cx, &opened, "right");
    key(cx, &opened, "right");
    assert_eq!(f32::from(across.offset().x), -96.0, "each press goes 48 points");
    key(cx, &opened, "left");
    assert_eq!(f32::from(across.offset().x), -48.0);
    key(cx, &opened, "left");
    key(cx, &opened, "left");
    assert_eq!(f32::from(across.offset().x), 0.0, "and it stops at the first column");
    let top = |handle: &UniformListScrollHandle| f32::from(handle.0.borrow().base_handle.offset().y);
    assert_eq!(top(&handle), 0.0);
    key(cx, &opened, "pagedown");
    assert!(top(&handle) < 0.0, "the rows scroll under the head: {}", top(&handle));
    let page = top(&handle);
    key(cx, &opened, "end");
    assert!(top(&handle) < page, "End goes to the last row: {} after {page}", top(&handle));
    key(cx, &opened, "home");
    assert_eq!(top(&handle), 0.0, "Home goes back to the first");
    // Esc puts the file away.
    key(cx, &opened, "escape");
    assert!(!opened.2.read_with(cx, |ws, _| ws.previewing()));
}

#[gpui_kit::test]
fn a_narrow_card_has_the_same_table_and_its_foot_wraps_under_the_words(cx: &mut TestAppContext) {
    let folder = Folder::new("narrow");
    let mut text = String::from("name,count\n");
    for row in 0..2_100 {
        text.push_str(&format!("row {row},{row}\n"));
    }
    let path = folder.write("narrow.csv", text);
    // 700 points: the panel is 342 wide, too narrow for the tree beside the file, so the file has all of it (a window of 520 has no room for the panel at all).
    let opened = open(cx, (700.0, 700.0), &folder.0);
    ask(cx, &opened, path);
    let found = boxes(cx, &opened, "preview-table");
    let (card, foot, button) = (at(&found, "preview-table"), at(&found, "preview-table-foot"), at(&found, "preview-table-as-text"));
    assert!(foot[0] >= card[0] && foot[0] + foot[2] <= card[0] + card[2] + 1.0, "the foot is as wide as the card: {found:?}");
    assert!(button[0] + button[2] <= foot[0] + foot[2] + 1.0, "the button is inside the foot: {found:?}");
    assert!(card[1] + card[3] <= foot[1] + 1.0, "the rows end where the foot begins: {found:?}");
}
