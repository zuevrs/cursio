//! A picture that a window draws in a small box is read in one step (`reads`): nothing of the picture of its whole file is held while it is read, no more than `most_reads` are read at once, a picture that waits
//! for its turn is not read once its row was scrolled past, and what a read that ended late says is heard only by the entry that began it.

use super::reads::{LOST_AFTER, most_reads};
use super::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, div, img, px};

/// The box that a picture is drawn in, in points.
const BOX: (f32, f32) = (100.0, 75.0);

/// The room, in pixels, that a read is for where a test makes the entry of a picture by hand.
const ROOM: (u32, u32) = (208, 160);

/// A picture of 400 by 300 pixels, written to a folder that is this test's own: 480,000 bytes of pixels.
fn picture(folder: &str) -> PathBuf {
    let path = crate::testkit::scratch::fresh(folder).join("big.png");
    let mut png = Vec::new();
    RgbaImage::from_pixel(400, 300, image::Rgba([200, 30, 30, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    std::fs::write(&path, png).unwrap();
    path
}

/// The rows of a list, each a file in the box, as the Thread draws a thumbnail. A `thread` says where its frame begins before it draws, as the Thread does.
struct Rows {
    files: Vec<PathBuf>,
    thread: bool,
}

impl Render for Rows {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.thread {
            thread_framed(cx.entity_id(), cx);
        }
        div().flex().flex_col().children(self.files.iter().map(|file| img(source_fitted(file.clone(), BOX)).w(px(BOX.0)).h(px(BOX.1))))
    }
}

/// A window of rows, and the way to draw it again with other files: each call is a frame.
fn window(cx: &mut TestAppContext, thread: bool) -> impl Fn(&mut TestAppContext, Vec<PathBuf>) + use<> {
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Rows { files: Vec::new(), thread })).expect("a window")
    });
    move |cx, files| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.files = files;
                cx.notify();
            });
            window.render_frame(cx);
        })
        .expect("the window is open");
    }
}

fn fitting_of<'a>(pictures: &'a Pictures, path: &Path) -> &'a Fitting {
    &pictures.held.iter().find(|held| held.path == path).expect("the picture is held").fitting
}

fn is_running(fitting: &Fitting) -> bool {
    matches!(fitting, Fitting::Reading(reading) if reading.running)
}

#[gpui_kit::test]
fn a_picture_in_a_small_box_is_read_in_one_step_and_the_whole_of_it_is_never_held(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let path = picture("picture-cache-read-one");
    let frame = window(cx, false);
    frame(cx, vec![path.clone()]);
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        let [held] = pictures.held.as_slice() else { panic!("one file, one entry: {}", pictures.held.len()) };
        assert!(is_running(&held.fitting), "the read has begun");
        assert!(held.item.is_none(), "GPUI was never given the file");
        assert_eq!(held.weight(), 0, "and nothing is held while it is read");
        assert!(held.decoded().is_none(), "nor is anything drawn");
        assert_eq!(pictures.running.len(), 1);
    });
    for _ in 0..3 {
        cx.run_until_parked();
        frame(cx, vec![path.clone()]);
    }
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        let [held] = pictures.held.as_slice() else { panic!("one file, one entry: {}", pictures.held.len()) };
        assert!(matches!(held.fitting, Fitting::Small(_)) && held.item.is_none(), "it is held at the size of its box, and nothing of its file is");
        assert!(held.weight() * 2 < held_weight(400 * 300 * 4), "it holds {} bytes where its file's picture would hold {}", held.weight(), held_weight(400 * 300 * 4));
        assert!(matches!(held.decoded(), Some(Ok(_))), "and what is drawn from it is there");
        assert!(pictures.running.is_empty(), "the room that the read took is free");
    });
}

#[gpui_kit::test]
fn no_more_than_the_most_reads_run_at_once_and_a_read_that_ends_lets_the_next_begin(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files: Vec<PathBuf> = (0..most_reads() * 2 + 2).map(|n| picture(&format!("picture-cache-read-many-{n}"))).collect();
    let frame = window(cx, false);
    frame(cx, files.clone());
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        assert_eq!(pictures.held.len(), files.len(), "every picture that the frame drew is held");
        assert_eq!(pictures.held.iter().filter(|held| is_running(&held.fitting)).count(), most_reads(), "the most that may run at once run, and the others wait");
        assert_eq!(pictures.running.len(), most_reads());
    });
    for _ in 0..3 {
        cx.run_until_parked();
        frame(cx, files.clone());
    }
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        assert!(pictures.held.iter().all(|held| matches!(held.fitting, Fitting::Small(_))), "every one of them has been read in the end");
        assert!(pictures.running.is_empty());
    });
}

#[gpui_kit::test]
fn a_read_that_has_run_for_very_long_keeps_no_other_read_from_beginning(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let path = picture("picture-cache-read-lost");
    let frame = window(cx, false);
    // Reads that began long ago and have not ended hold every place there is.
    cx.update(|cx| {
        if !cx.has_global::<Pictures>() {
            cx.set_global(Pictures::default());
        }
        let began = crate::widgets::now() - LOST_AFTER - Duration::from_secs(1);
        for token in 100..100 + most_reads() as u64 {
            cx.global_mut::<Pictures>().running.push(Running { token, cost: 1, began });
        }
    });
    frame(cx, vec![path.clone()]);
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        assert!(is_running(fitting_of(pictures, &path)), "they are taken for reads that will not end, and the picture is read");
        assert_eq!(pictures.running.len(), most_reads() + 1);
    });
    cx.run_until_parked();
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        assert!(matches!(fitting_of(pictures, &path), Fitting::Small(_)), "and it is held when it has been read");
        assert_eq!(pictures.running.len(), most_reads(), "the places of the reads that did not end are not given back by this one");
    });
}

/// A picture that waits for its read is read while a frame has drawn it lately, though the frame that follows does not draw it (a list asks for the rows that it lays out round its box once), and it is not read
/// once the reader has gone past its row for longer than `RECENT`. This is the first fact mended to the second: it said that a row that the next frame did not draw was not read at all, and that left the pictures
/// round the box of a list without a picture for as long as they were not in the box.
#[gpui_kit::test]
fn a_picture_that_waits_for_its_read_is_not_read_once_the_reader_has_gone_past_its_row_for_long(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files: Vec<PathBuf> = (0..most_reads() + 3).map(|n| picture(&format!("picture-cache-read-past-{n}"))).collect();
    let (past, last) = (files[..most_reads() + 2].to_vec(), files[most_reads() + 2].clone());
    let frame = window(cx, true);
    // The first frame draws rows that more than may be read at once: the first begin and the others wait. The list goes on for long, and the next frame draws a row of its own.
    frame(cx, past.clone());
    crate::widgets::advance_clock(RECENT + Duration::from_secs(1));
    frame(cx, vec![last.clone()]);
    cx.run_until_parked();
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        for path in &past[..most_reads()] {
            assert!(matches!(fitting_of(pictures, path), Fitting::Small(_)), "a read that had begun ends: {}", path.display());
        }
        for path in &past[most_reads()..] {
            assert!(matches!(fitting_of(pictures, path), Fitting::Reading(reading) if !reading.running), "a row that was scrolled past is not read: {}", path.display());
        }
        assert!(matches!(fitting_of(pictures, &last), Fitting::Small(_)), "the row that the list is at is read when there is room");
        assert!(pictures.running.is_empty());
    });
    // The reader comes back to them, and they are read.
    crate::widgets::advance_clock(Duration::from_millis(50));
    frame(cx, past[most_reads()..].to_vec());
    cx.run_until_parked();
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        for path in &past[most_reads()..] {
            assert!(matches!(fitting_of(pictures, path), Fitting::Small(_)), "read when it is drawn again: {}", path.display());
        }
    });
}

#[gpui_kit::test]
fn a_picture_that_was_let_go_of_while_it_was_read_and_is_drawn_again_is_read_again_and_held_once(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let path = picture("picture-cache-read-again");
    let frame = window(cx, false);
    frame(cx, vec![path.clone()]);
    cx.update(|cx| forget(cx, &path));
    frame(cx, vec![path.clone()]);
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        assert_eq!(pictures.held.len(), 1, "one entry");
        assert_eq!(pictures.running.len(), 2, "the read of the picture that was let go of still decodes, and holds its room until it ends");
    });
    for _ in 0..3 {
        cx.run_until_parked();
        frame(cx, vec![path.clone()]);
    }
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        assert!(matches!(fitting_of(pictures, &path), Fitting::Small(_)), "the entry holds the copy that its own read made");
        assert!(pictures.running.is_empty());
    });
}

#[gpui_kit::test]
fn a_picture_that_cannot_be_read_in_one_step_is_left_to_gpui_which_says_what_is_the_matter(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let path = picture("picture-cache-read-cut");
    let bytes = std::fs::read(&path).unwrap();
    // The header is whole, and so is the size that it says: only the pixels stop short.
    std::fs::write(&path, &bytes[..bytes.len() * 3 / 5]).unwrap();
    let frame = window(cx, false);
    frame(cx, vec![path.clone()]);
    for _ in 0..3 {
        cx.run_until_parked();
        frame(cx, vec![path.clone()]);
    }
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        let [held] = pictures.held.as_slice() else { panic!("one file, one entry: {}", pictures.held.len()) };
        assert!(matches!(held.fitting, Fitting::Untouched) && held.item.is_some(), "GPUI was given the file, as it always was");
        assert!(pictures.running.is_empty());
    });
}

/// `count` small pictures, each in a file of its own, in a folder that is this test's own.
fn small_pictures(folder: &str, count: usize) -> Vec<PathBuf> {
    let dir = crate::testkit::scratch::fresh(folder);
    (0..count)
        .map(|n| {
            let path = dir.join(format!("shot-{n}.png"));
            RgbaImage::from_pixel(32, 24, image::Rgba([(n % 250) as u8, 90, 30, 255])).save_with_format(&path, image::ImageFormat::Png).expect("a picture is written");
            path
        })
        .collect()
}

/// A hand that moves the list fast: each screen of `rows` is drawn twice, a blink after another and a blink before the next screen, so that every picture was drawn lately.
fn go_through(cx: &mut TestAppContext, frame: &impl Fn(&mut TestAppContext, Vec<PathBuf>), files: &[PathBuf], most: &mut usize) {
    for rows in files.chunks(8) {
        for _ in 0..2 {
            crate::widgets::advance_clock(Duration::from_millis(16));
            frame(cx, rows.to_vec());
            cx.run_until_parked();
        }
        *most = (*most).max(cx.update(|cx| cx.global::<Pictures>().held.len()));
    }
}

#[gpui_kit::test]
fn the_pictures_that_a_thread_has_gone_past_are_held_under_the_bound_however_lately_they_were_drawn(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("picture-cache-gone-past", MOST * 3);
    let frame = window(cx, true);
    let mut most = 0;
    go_through(cx, &frame, &files, &mut most);
    assert!(most <= MOST, "{most} pictures were held at the most, where the room is {MOST}");
    cx.update(|cx| {
        for path in files.chunks(8).last().expect("rows") {
            assert!(holds(cx, path), "what the last frame drew is held: {}", path.display());
        }
    });
}

#[gpui_kit::test]
fn the_pictures_that_a_thread_has_gone_past_stay_while_the_bound_holds_them_for_a_hand_that_turns_back(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("picture-cache-gone-past-kept", 40);
    let frame = window(cx, true);
    let mut most = 0;
    go_through(cx, &frame, &files, &mut most);
    assert_eq!(cx.update(|cx| cx.global::<Pictures>().held.len()), files.len(), "all of them are held: they are far fewer than the room");
}

#[gpui_kit::test]
fn a_frame_that_draws_more_than_the_room_holds_keeps_all_that_it_draws(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("picture-cache-in-view", MOST + 20);
    let frame = window(cx, true);
    for _ in 0..4 {
        crate::widgets::advance_clock(Duration::from_millis(16));
        frame(cx, files.clone());
        cx.run_until_parked();
    }
    assert_eq!(cx.update(|cx| cx.global::<Pictures>().held.len()), files.len(), "what is in view is never let go of, however many it is");
}

/// A picture of 1600 by 1000 pixels, which is 6.4 MB of pixels, written to a folder that is this test's own.
fn large_picture(folder: &str) -> PathBuf {
    let path = crate::testkit::scratch::fresh(folder).join("large.png");
    let mut png = Vec::new();
    RgbaImage::from_fn(1600, 1000, |x, y| image::Rgba([(x / 8) as u8, (y / 8) as u8, ((x + y) / 16) as u8, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    std::fs::write(&path, png).unwrap();
    path
}

/// The pictures of this thread are loaded by GPUI and shrunk on a copy, as they were before the reads in one step, for as long as this is held.
struct AsItWas;

impl AsItWas {
    fn on() -> AsItWas {
        reads::as_it_was(true);
        AsItWas
    }
}

impl Drop for AsItWas {
    fn drop(&mut self) {
        reads::as_it_was(false);
    }
}

/// The most that this thread held at once, above what it held before, while the window drew the picture at `path` and the background read it, shrank it and let go of what was left of its file.
fn peak_of_reading(cx: &mut TestAppContext, frame: &impl Fn(&mut TestAppContext, Vec<PathBuf>), path: &Path) -> usize {
    let ((), peak) = crate::testkit::alloc::peak_of(|| {
        for _ in 0..4 {
            frame(cx, vec![path.to_path_buf()]);
            cx.run_until_parked();
        }
    });
    peak
}

#[gpui_kit::test]
fn a_picture_that_is_read_in_one_step_holds_less_at_its_peak_than_the_load_and_the_shrink_after_it_did(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let frame = window(cx, false);
    let pixels = 1600 * 1000 * 4;
    // What a window does for the first picture, and GPUI's own load for the first that it makes, is not what is measured.
    peak_of_reading(cx, &frame, &large_picture("picture-cache-read-peak-warm"));
    let as_it_was = AsItWas::on();
    peak_of_reading(cx, &frame, &large_picture("picture-cache-read-peak-warm-old"));
    let before = peak_of_reading(cx, &frame, &large_picture("picture-cache-read-peak-old"));
    drop(as_it_was);
    let after = peak_of_reading(cx, &frame, &large_picture("picture-cache-read-peak-new"));
    assert!(after < pixels * 3 / 2, "{after} bytes were held at the most where the pixels of the picture are {pixels}");
    assert!(after * 3 < before * 2, "{after} bytes were held at the most where the load and the shrink after it held {before}");
}

/// A Thread, to the cache: the cache knows a Thread by the id of its entity (`thread_framed`), and any entity has one.
struct Thread;

/// The copy that the background makes of a picture of 400 by 300 pixels for `ROOM`: a third of its pixels.
fn small() -> RenderImage {
    RenderImage::new(vec![Frame::new(RgbaImage::from_pixel(208, 156, image::Rgba([200, 30, 30, 255])))])
}

/// A cache that holds the picture of `path` as a read leaves it until it says that it is done: read number `token` runs, and has taken its room.
fn reading(cx: &mut TestAppContext, path: &Path, token: u64) -> Entity<Thread> {
    cx.update(|cx| {
        let thread = cx.new(|_| Thread);
        thread_framed(thread.entity_id(), cx);
        let held = Held {
            path: path.to_path_buf(),
            fit: Some(ROOM),
            item: None,
            fitting: Fitting::Reading(Reading { token, cost: 1 << 20, running: true, views: Vec::new() }),
            drawn: crate::widgets::now(),
            owners: vec![(thread.entity_id(), crate::widgets::now())],
            elsewhere: None,
            mended: None,
        };
        let pictures = cx.global_mut::<Pictures>();
        pictures.held.push(held);
        pictures.running.push(Running { token, cost: 1 << 20, began: crate::widgets::now() });
        thread
    })
}

#[gpui_kit::test]
fn a_read_that_ends_leaves_the_copy_of_its_picture_held_and_gives_its_room_back(cx: &mut TestAppContext) {
    let path = PathBuf::from("/pictures/big.png");
    let _thread = reading(cx, &path, 5);
    cx.update(|cx| read_arrived(cx, &path, ROOM, 5, Some(small())));
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        let [held] = pictures.held.as_slice() else { panic!("one file, one entry: {}", pictures.held.len()) };
        assert!(matches!(held.fitting, Fitting::Small(_)) && held.item.is_none(), "the read came home: the copy is held, and nothing of the file is");
        assert!(pictures.running.is_empty(), "and the room that it took is free");
    });
}

#[gpui_kit::test]
fn a_read_that_ends_for_an_entry_that_was_made_again_since_is_none_of_its_business(cx: &mut TestAppContext) {
    let path = PathBuf::from("/pictures/big.png");
    let _thread = reading(cx, &path, 9);
    // The read of an entry that was let go of, and that this file has had since under another number, ends.
    cx.update(|cx| read_arrived(cx, &path, ROOM, 5, Some(small())));
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        assert!(matches!(fitting_of(pictures, &path), Fitting::Reading(reading) if reading.token == 9 && reading.running), "the entry is as it was: its own read still runs");
        assert_eq!(pictures.running.iter().map(|run| run.token).collect::<Vec<_>>(), vec![9], "the read that ended gave back only its own room");
    });
}

#[gpui_kit::test]
fn a_read_that_ends_after_its_picture_was_let_go_of_holds_nothing(cx: &mut TestAppContext) {
    let path = PathBuf::from("/pictures/big.png");
    let _thread = reading(cx, &path, 5);
    cx.update(|cx| forget(cx, &path));
    cx.update(|cx| read_arrived(cx, &path, ROOM, 5, Some(small())));
    assert!(!cx.update(|cx| holds(cx, &path)), "what the background made after the picture was let go of is held by nobody");
    assert!(cx.update(|cx| cx.global::<Pictures>().running.is_empty()), "and the room that the read took is free");
}

/// A Thread's list: rows of a fixed height, each with a thumbnail in a box, in the list that the Thread is drawn in. The list lays out the rows round its box for its overdraw, and asks for their pictures once, when
/// it measures them; the rows in its box it draws at every frame.
struct Listed {
    files: Vec<PathBuf>,
    list: gpui_kit::ListState,
}

impl Render for Listed {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        thread_framed(cx.entity_id(), cx);
        let files = self.files.clone();
        div().size_full().child(
            gpui_kit::list(self.list.clone(), move |at, _, _| {
                div()
                    .w_full()
                    .h(px(150.0))
                    .child(div().relative().size(px(40.0)).child(img(source_fitted(files[at].clone(), (40.0, 40.0))).absolute().inset_0().size_full()))
                    .into_any_element()
            })
            .size_full(),
        )
    }
}

/// The window of a list in a test, drawn by hand at the clock that the test steps: the clock goes on, the background runs, and the window draws.
struct Hand {
    handle: gpui_kit::AnyWindowHandle,
    view: Entity<Listed>,
}

impl Hand {
    fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            self.view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    fn pass(&self, cx: &mut TestAppContext, by: Duration) {
        crate::widgets::advance_clock(by);
        cx.executor().advance_clock(by);
        cx.run_until_parked();
    }

    /// `ms` of the clock in frames of 50 ms, the last one drawn.
    fn settle(&self, cx: &mut TestAppContext, ms: u64) {
        self.draw(cx);
        for _ in 0..ms.div_ceil(50) {
            self.pass(cx, Duration::from_millis(50));
            self.draw(cx);
        }
    }

    fn to_the_end(&self, cx: &mut TestAppContext) {
        cx.update(|cx| {
            self.view.update(cx, |view, _| {
                view.list.set_follow_mode(gpui_kit::FollowMode::Tail);
                view.list.scroll_to_end();
            })
        });
        self.settle(cx, 600);
    }
}

/// A window of `files`, a row for each, 860 by 760 points, with the list following its end as a Thread's does.
fn listed(cx: &mut TestAppContext, files: Vec<PathBuf>) -> Hand {
    let list = gpui_kit::ListState::new(files.len(), gpui_kit::ListAlignment::Top, px(400.0));
    list.set_follow_mode(gpui_kit::FollowMode::Tail);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Listed { files, list })).expect("a window")
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    Hand { handle: handle.into(), view }
}

/// A picture that a frame asked for and the frame after it did not (a row that the list laid out round its box, not in it) is read all the same: it was drawn lately, and the reader may come to it at any moment.
#[gpui_kit::test]
fn a_picture_that_the_next_frame_does_not_draw_again_is_read_while_it_was_drawn_lately(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files: Vec<PathBuf> = (0..most_reads() + 3).map(|n| picture(&format!("picture-cache-read-round-{n}"))).collect();
    let (round, last) = (files[..most_reads() + 2].to_vec(), files[most_reads() + 2].clone());
    let frame = window(cx, true);
    frame(cx, round.clone());
    crate::widgets::advance_clock(Duration::from_millis(50));
    frame(cx, vec![last.clone()]);
    cx.run_until_parked();
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        for path in round.iter().chain([&last]) {
            assert!(matches!(fitting_of(pictures, path), Fitting::Small(_)), "read, though the frame that came after it did not draw it: {}", path.display());
        }
        assert!(pictures.running.is_empty());
    });
}

/// The window of a Thread of twelve turns that is opened at its end and drawn as a person's is, with the background run between its frames: the list lays out the rows in its box and the ones round it, and asks for
/// the picture of each (the rows round it once), and every picture that it asked for is read, and none of the others is asked for. Before, the first read that ended asked the window for a frame, which came before the
/// turn of the reads that waited, and the rows that the list had asked for once were taken for rows that the reader had gone past: a Thread held thumbnails that had no picture.
#[gpui_kit::test]
fn every_picture_that_a_list_lays_out_round_its_box_is_read_though_it_asks_for_the_row_once(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = small_pictures("picture-cache-listed", 12);
    let hand = listed(cx, files.clone());
    hand.settle(cx, 300);
    hand.to_the_end(cx);
    cx.update(|cx| {
        let pictures = cx.global::<Pictures>();
        // More than may run at once, so that some wait for their turn (the list asks for ten here, which was twice the reads at once when three ran).
        assert!(pictures.held.len() > most_reads(), "the pictures of the rows in the box and round it are asked for: {}", pictures.held.len());
        assert!(pictures.held.len() < files.len(), "and the rows that the list never laid out are not: {}", pictures.held.len());
        for held in &pictures.held {
            assert!(matches!(held.fitting, Fitting::Small(_)), "every picture that was asked for is read: {}", held.path.display());
        }
        assert!(pictures.running.is_empty());
    });
}
