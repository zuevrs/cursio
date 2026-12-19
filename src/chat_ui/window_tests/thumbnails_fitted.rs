//! What a Thread holds of its thumbnails: a picture that is drawn in a box of a few dozen points is held at the size of the box and not of its file (`picture_cache::source_fitted`), the card that
//! comes over a thumbnail is held the same way, and two files of one name in two folders are two pictures, each drawn from its own file. What is counted is the bytes that the cache holds (pixels and
//! texture), which is no look: a screenshot of a Retina screen is 20 MB of pixels and as much again as a texture, and a thumbnail of it shows a few kilobytes.

use super::pictures_idle_memory::{SMALL, open_screens, screenshots_in};
use super::scroll_scan::{Scene, done, said, user};
use super::*;
use crate::picture_cache::{decoded_of, held_figures, held_weight};
use gpui_kit::{AnyView, Context, IntoElement, Render, div};

/// The turns of the Thread, a screenshot in each: more than the pane shows, so that the thumbnails in view and round them are held and the rest are not asked for.
const TURNS: usize = 12;

/// The bytes that the bound counts for a picture of `SMALL` pixels that is held whole.
fn whole() -> usize {
    held_weight(SMALL.0 as usize * SMALL.1 as usize * 4)
}

#[gpui_kit::test]
fn the_thumbnails_of_a_thread_are_held_at_the_size_of_their_box_and_not_of_their_files(cx: &mut TestAppContext) {
    let paths = screenshots_in(crate::testkit::scratch::fresh("thumbs-fitted"), SMALL, TURNS);
    let opened = open_screens(cx, &paths);
    opened.settle(cx, 600);
    let held = cx.update(|cx| held_figures(cx));
    assert!(held.files.len() >= 3, "the thumbnails that are in view are held: {:?}", held.files);
    assert!(
        held.counted * 10 < held.files.len() * whole(),
        "{} thumbnails hold {} bytes, where the pictures of their files would hold {} each",
        held.files.len(),
        held.counted,
        whole()
    );
    for path in &held.files {
        let picture = cx.update(|cx| decoded_of(cx, path)).expect("the thumbnail is read");
        assert!(picture.size(0).width.0 < SMALL.0 as i32 / 2, "{} is drawn from a picture that is held at the size of its box: {:?}", path.display(), picture.size(0));
    }
}

/// The card that comes over a thumbnail where the pointer rests, in a window of its own.
struct Hovered {
    card: AnyView,
}

impl Render for Hovered {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(self.card.clone())
    }
}

#[gpui_kit::test]
fn the_card_over_a_thumbnail_holds_its_picture_at_the_size_of_the_card_and_not_of_its_file(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let side = (1600, 1000);
    let path = screenshots_in(crate::testkit::scratch::fresh("thumbs-card"), side, 1).remove(0);
    let theme = Theme::new(Appearance::Dark);
    let (handle, _card) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let card = picture_tip(path.clone(), None, theme)(window, cx);
            cx.new(|_| Hovered { card })
        })
        .expect("a window")
    });
    // The card draws, the file is read, the picture is shrunk, and the card draws again: each is a thing that the background does.
    for _ in 0..5 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        cx.run_until_parked();
    }
    let held = cx.update(|cx| held_figures(cx));
    assert_eq!(held.files, [path], "the picture of the card is held, and it is the only one");
    let whole = held_weight(side.0 as usize * side.1 as usize * 4);
    assert!(held.counted * 3 < whole, "the card holds {} bytes where the picture of its file would hold {whole}", held.counted);
}

/// A picture of one colour, of the size of `SMALL`, called `shot.png` in `folder`: what the tests below tell the pictures apart by is its green.
fn flat(folder: PathBuf, green: u8) -> PathBuf {
    let path = folder.join("shot.png");
    image::RgbaImage::from_pixel(SMALL.0, SMALL.1, image::Rgba([10, green, 10, 255])).save_with_format(&path, image::ImageFormat::Png).expect("a picture is written");
    path
}

/// The files that are held, each once: a file that is drawn at two sizes is held twice.
fn distinct(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = files.to_vec();
    files.sort();
    files.dedup();
    files
}

/// How green the pixels of the picture that the cache holds for `path` are.
fn green_of(cx: &mut TestAppContext, path: &Path) -> u8 {
    let picture = cx.update(|cx| decoded_of(cx, path)).expect("the picture of the file is held and read");
    picture.as_bytes(0).expect("it has pixels")[1]
}

#[gpui_kit::test]
fn two_files_of_one_name_in_two_folders_are_two_thumbnails_and_each_is_drawn_from_its_own_file(cx: &mut TestAppContext) {
    let (one, two) = (flat(crate::testkit::scratch::fresh("thumbs-names-one"), 100), flat(crate::testkit::scratch::fresh("thumbs-names-two"), 200));
    assert_eq!(one.file_name(), two.file_name(), "the two files have one name");
    // The first file is sent again in the last turn: a file that is sent twice is one picture.
    let opened = open_screens(cx, &[one.clone(), two.clone(), one.clone()]);
    opened.settle(cx, 600);
    let held = cx.update(|cx| held_figures(cx));
    assert_eq!(distinct(&held.files).len(), 2, "one picture for each file, whatever its name: {:?}", held.files);
    for (path, green) in [(&one, 100u8), (&two, 200u8)] {
        let got = green_of(cx, path);
        assert!(got.abs_diff(green) <= 1, "{} is drawn from its own file: its green is {got} and not {green}", path.display());
    }
}

#[gpui_kit::test]
fn two_pictures_of_one_name_and_one_words_in_two_answers_are_two_pictures_and_each_is_drawn_from_its_own_file(cx: &mut TestAppContext) {
    let (one, two) = (flat(crate::testkit::scratch::fresh("answers-names-one"), 100), flat(crate::testkit::scratch::fresh("answers-names-two"), 200));
    let mut history = Vec::new();
    for (turn, path) in [&one, &two].into_iter().enumerate() {
        history.push(user(&format!("Show me turn {turn}")));
        history.push(Event::Started);
        history.push(said(format!("Here it is:\n\n![shot]({})\n\nThat is all.", crate::testkit::file_address(path)), true));
        history.push(done());
    }
    // A pane that is higher than the two turns together, so that the pictures of both answers are in view.
    let opened = Scene { name: "answers", history, later: Vec::new(), front: true, find: false }.open(cx, (860.0, 1800.0));
    opened.settle(cx, 600);
    let held = cx.update(|cx| held_figures(cx));
    assert_eq!(distinct(&held.files).len(), 2, "one picture for each file, whatever its words: {:?}", held.files);
    for (path, green) in [(&one, 100u8), (&two, 200u8)] {
        let got = green_of(cx, path);
        assert!(got.abs_diff(green) <= 1, "{} is drawn from its own file: its green is {got} and not {green}", path.display());
    }
}
