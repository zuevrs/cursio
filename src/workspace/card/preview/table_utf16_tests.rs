//! A CSV that Windows wrote in UTF-16 (`Export-Csv -Encoding Unicode`, a `>` of Windows PowerShell 5.1) opens as a table in the viewer, as one in UTF-8 does, and its text is text: for the zeros of its
//! letters it was the card of a file that is not text (`table_file::read_head`, `disk::glance_of_bytes`). The file is made by the test in a folder of its own.

use super::at_revision_tests::with;
use super::table_tests::{Folder, ask, open, said};
use super::*;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_csv_that_windows_wrote_in_utf16_opens_as_a_table_and_its_text_is_text(cx: &mut TestAppContext) {
    let folder = Folder::new("utf16");
    let mut bytes = vec![0xFF, 0xFE];
    for unit in "name,count\r\napple,3\r\npear,12\r\n".encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let path = folder.write("fruit.csv", bytes);
    let opened = open(cx, (1000.0, 700.0), &folder.0);
    ask(cx, &opened, path);
    let table = said(cx, &opened);
    assert!(table.contains(") table, 2 columns, 2 rows"), "{table}");
    assert!(table.contains(", 0 more columns, whole"), "all of the file was read: its bytes are twice its letters, which is no head: {table}");

    with(cx, &opened, |ws, _, cx| ws.preview_show_as(Form::Text, cx));
    let words = said(cx, &opened);
    assert!(words.contains(") text, 3 lines, 3 drawn"), "{words}");
}
