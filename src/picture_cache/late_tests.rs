//! A picture whose shrink ends after the Thread that drew it was closed, after the picture was let go of, or after the same file was held again at another size (`source_fitted`, `arrived`). The background
//! ends a shrink when it ends and says so to the cache, whatever has become of the picture since; what comes of that is read here, with the entry of the picture put where a shrink leaves it and the
//! ending told by hand, so that the moment of it is the test's own.

use super::*;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// A Thread, to the cache: the cache knows a Thread by the id of its entity (`thread_framed`), and any entity has one.
struct Thread;

/// The room, in pixels, that a shrink was asked for.
const ROOM: (u32, u32) = (208, 160);

/// The copy that the background makes of a picture of 400 by 300 pixels for `ROOM`: a third of its pixels.
fn small() -> RenderImage {
    RenderImage::new(vec![Frame::new(RgbaImage::from_pixel(208, 156, image::Rgba([200, 30, 30, 255])))])
}

/// The bytes that the bound counts for the picture of the file (400 by 300 pixels) that is held whole.
fn whole() -> usize {
    held_weight(400 * 300 * 4)
}

/// A cache that knows a Thread and holds the picture of `path` as a shrink leaves it until it says that it is done: drawn by the Thread, whose last frame began as it was, and being shrunk.
fn shrinking(cx: &mut TestAppContext, path: &Path) -> Entity<Thread> {
    cx.update(|cx| {
        let thread = cx.new(|_| Thread);
        thread_framed(thread.entity_id(), cx);
        let held = Held {
            path: path.to_path_buf(),
            fit: Some(ROOM),
            item: None,
            fitting: Fitting::Shrinking(vec![thread.entity_id()]),
            drawn: crate::widgets::now(),
            owners: vec![(thread.entity_id(), crate::widgets::now())],
            elsewhere: None,
            mended: None,
        };
        cx.global_mut::<Pictures>().held.push(held);
        thread
    })
}

#[gpui_kit::test]
fn a_shrink_that_ends_after_its_thread_was_closed_leaves_the_copy_held_under_the_bound_alone(cx: &mut TestAppContext) {
    let path = PathBuf::from("/pictures/big.png");
    let thread = shrinking(cx, &path);
    cx.update(|cx| thread_closed(thread.entity_id(), cx));
    cx.update(|cx| arrived(cx, &path, ROOM, Some(small())));
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        let [held] = pictures.held.as_slice() else { panic!("one file, one entry: {}", pictures.held.len()) };
        assert!(held.path == path && matches!(held.fitting, Fitting::Small(_)) && held.item.is_none(), "the shrink came home: the copy is held, and nothing of the file is");
        assert!(held.weight() * 2 < whole(), "it holds {} bytes where the picture of its file would hold {}", held.weight(), whole());
        assert!(held.owners.is_empty(), "its Thread is gone, and no frame draws it");
    });
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 0, "no frame will say that it is far: the bound takes it in time");
}

#[gpui_kit::test]
fn a_shrink_that_ends_after_its_picture_was_let_go_of_holds_nothing(cx: &mut TestAppContext) {
    let path = PathBuf::from("/pictures/big.png");
    let _thread = shrinking(cx, &path);
    cx.update(|cx| forget(cx, &path));
    cx.update(|cx| arrived(cx, &path, ROOM, Some(small())));
    assert!(!cx.update(|cx| holds(cx, &path)), "what the background made after the picture was let go of is held by nobody");
}

#[gpui_kit::test]
fn a_shrink_that_ends_after_the_file_was_held_again_at_another_size_leaves_that_entry_as_it_was(cx: &mut TestAppContext) {
    let path = PathBuf::from("/pictures/big.png");
    let thread = shrinking(cx, &path);
    let other = (64, 48);
    // The same file is asked for at another size now: it is a picture of its own, read and shrunk by itself.
    cx.update(|cx| {
        let held = Held {
            path: path.clone(),
            fit: Some(other),
            item: None,
            fitting: Fitting::Untouched,
            drawn: crate::widgets::now(),
            owners: vec![(thread.entity_id(), crate::widgets::now())],
            elsewhere: None,
            mended: None,
        };
        cx.global_mut::<Pictures>().held.push(held);
    });
    cx.update(|cx| arrived(cx, &path, ROOM, Some(small())));
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        let at = |fit: (u32, u32)| pictures.held.iter().find(|held| held.fit == Some(fit)).expect("the file is held at each of its two sizes");
        assert!(matches!(at(ROOM).fitting, Fitting::Small(_)), "the copy is held at the size that it was made for");
        assert!(matches!(at(other).fitting, Fitting::Untouched), "and the picture of the other size is as it was");
    });
}
