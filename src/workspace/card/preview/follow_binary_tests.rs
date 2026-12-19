//! The file that is open in the viewer is read again when it is written to (`preview_follow`), and it is shown as what it is then: a text that is written over with the bytes of a picture, or with
//! zeros, is the card of a file that is not text (a picture is not read as text, and no picture is drawn for a name that is no picture's), and it is text again when it is text again.

use super::follow_tests::{Folder, Opened, frames, later, open, said, show, write};
use super::*;
use gpui_kit::TestAppContext;

/// What the viewer shows of the file, in a word.
fn kind(cx: &mut TestAppContext, opened: &Opened) -> &'static str {
    opened.2.read_with(cx, |ws, _| match ws.files.card.preview.as_ref().map(Preview::file) {
        Some(Shown::Text { .. }) => "text",
        Some(Shown::Table { .. }) => "table",
        Some(Shown::Binary) => "binary",
        Some(Shown::Image) => "image",
        Some(Shown::NotPicture) => "not a picture",
        Some(Shown::Said(_)) => "said",
        Some(Shown::Reading) => "reading",
        Some(_) => "something else",
        None => "nothing is open",
    })
}

fn picked(cx: &mut TestAppContext, opened: &Opened) -> Option<Picked> {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().and_then(|preview| preview.picked))
}

#[gpui_kit::test]
fn a_text_written_over_with_a_picture_or_with_zeros_is_a_file_that_is_not_text_and_is_text_again_when_it_is_text_again(cx: &mut TestAppContext) {
    let folder = Folder::new("text-binary-text");
    let path = folder.file("a.txt");
    write(&path, "1\n2\n3\n", 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    assert_eq!(kind(cx, &opened), "text");
    opened.2.update(cx, |ws, _| ws.files.card.preview.as_mut().unwrap().picked = Picked::click(None, 2, false));
    assert!(picked(cx, &opened).is_some());

    // The bytes of a picture have zeros: they are no text, whatever the name says.
    write(&path, crate::testkit::picture_heads::png(1, 1), 2);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(kind(cx, &opened), "binary", "a picture is not read as text");
    assert!(picked(cx, &opened).is_none(), "the lines that were picked go with the text that had them");

    write(&path, "1\n2\n3\n4\n", 3);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "1\n2\n3\n4", "the text is the text again");

    write(&path, [0u8, 1, 2, 255], 4);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(kind(cx, &opened), "binary", "zeros are no text");
    write(&path, "back\n", 5);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(said(cx, &opened), "back");
}

#[gpui_kit::test]
fn a_table_written_over_with_zeros_is_a_file_that_is_not_text_and_is_the_table_again_when_it_is_one(cx: &mut TestAppContext) {
    let folder = Folder::new("table-binary-table");
    let path = folder.file("b.csv");
    write(&path, "name,count\napple,3\n", 1);
    let opened = open(cx, &folder.0);
    show(cx, &opened, &path);
    assert_eq!(kind(cx, &opened), "table");

    write(&path, [0u8, 1, 2, 255], 2);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(kind(cx, &opened), "binary", "zeros are no table");

    write(&path, "name,count\npear,12\n", 3);
    later(cx, 3);
    frames(cx, &opened);
    assert_eq!(kind(cx, &opened), "table", "a file of a table's name that is a table again is shown as the table, as it was when it was opened, and not as its text");
}
