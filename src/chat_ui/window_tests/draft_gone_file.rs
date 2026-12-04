//! The files of a draft that comes back (b4846): a file that was attached when the draft was kept and is gone when it is read again is not put back as a chip of no size. The
//! agent could not read it, and the chip would say `0 B` of a file that is not there. The files that are there come back with the size they have now.

use super::*;
use crate::scrollsave::{self, ChatDraft};

#[gpui_kit::test]
fn a_file_of_a_kept_draft_that_is_gone_is_not_put_back_and_the_others_come_with_their_size(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-gone-file");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let dir = crate::testkit::scratch::fresh("draft-gone-file");
    let (kept, gone, folder) = (dir.join("kept.txt"), dir.join("gone.txt"), dir.join("a folder"));
    std::fs::write(&kept, "one\ntwo\nthree\n").unwrap();
    std::fs::create_dir(&folder).unwrap();
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { files: vec![text(&gone), text(&kept), text(&folder)], ..Default::default() }).unwrap();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            // The Thread read its draft when it came up, and found nothing: it reads again, as it does for a key that it has not read.
            view.draft_keys.clear();
            view.draft_restore(window, cx);
        });
    })
    .unwrap();
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.attached(), [text(&kept)], "only the file that is there comes back: a file that is gone and a folder do not");
        assert_eq!(view.files[0].size, 14, "with the size that it has now");
    });
}
