//! The pictures that an answer draws through its Markdown view. That view is a view of its own inside the Thread's (`TextView` makes one for its text), so the view that the cache sees drawing such a
//! picture is not the Thread, and a picture that says nothing of the Thread it is drawn for is taken for one that no Thread draws: it is held under the bound alone, however long the Thread has left it
//! behind, and nothing of it is in view to the system's last word. A picture that says (`source_fitted_in`) is the Thread's like the pictures of the rows that the Thread draws itself.
//!
//! The fixture is the answer of a Thread: a paragraph for each of thirty pictures, drawn by the real Markdown view with a block of its own for them, as the Thread's words are. Where the Thread is shown it
//! says where its frame begins, and one that is not shown draws nothing, as a tab that is behind another does. Two of them stand side by side where a test needs two, drawing the same files.

use super::*;
use gpui_kit::component::text::{MarkdownExtensions, MarkdownNode, MarkdownParseContext, TextView, markdown_ast};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyElement, AnyWindowHandle, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, div, img, px};

/// How many pictures the answer holds, and the box that each is drawn in, in points.
const COUNT: usize = 30;
const BOX: (f32, f32) = (64.0, 40.0);

/// The name of the block that draws a picture of the answer.
const BLOCK: &str = "test-picture";

/// What the block of a picture is drawn from.
struct Block {
    file: PathBuf,
}

/// The parser of the answer's words for a paragraph that is only a picture, as the Thread's is (`chat_ui::pictures`).
fn parse(node: &markdown_ast::Node, _cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
    let markdown_ast::Node::Paragraph(paragraph) = node else { return None };
    let [markdown_ast::Node::Image(image)] = paragraph.children.as_slice() else { return None };
    Some(MarkdownNode::new(BLOCK, Block { file: PathBuf::from(image.url.as_str()) }))
}

/// The block of a picture: a box of its own size with the picture fitted to it, of the Thread `thread` where the picture says so.
fn picture(node: &MarkdownNode, thread: EntityId, says: bool) -> AnyElement {
    let Some(Block { file }) = node.data::<Block>() else { return div().into_any_element() };
    let source = if says { source_fitted_in(thread, file.clone(), BOX) } else { source_fitted(file.clone(), BOX) };
    img(source).w(px(BOX.0)).h(px(BOX.1)).into_any_element()
}

/// A Thread with an answer of pictures, drawn by a Markdown view inside it.
struct Answer {
    files: Vec<PathBuf>,
    /// Whether the Thread is shown: one that is not draws nothing and says nothing.
    shown: bool,
    /// Whether the pictures say which Thread they are drawn for.
    says: bool,
}

impl Render for Answer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.shown {
            return div().into_any_element();
        }
        thread_framed(cx.entity_id(), cx);
        thread_drawn_in(window.window_handle().window_id(), cx.entity_id(), cx);
        let (thread, says) = (cx.entity_id(), self.says);
        let words: String = self.files.iter().map(|file| format!("![shot]({})\n\n", file.display())).collect();
        TextView::markdown(("answer", thread.as_u64() as usize), words)
            .markdown_extensions(MarkdownExtensions::default().block_parser(parse).block_renderer(BLOCK, move |node, _, _| picture(node, thread, says)))
            .into_any_element()
    }
}

/// Two Threads in one window, side by side.
struct Panes {
    first: Entity<Answer>,
    second: Entity<Answer>,
}

impl Render for Panes {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_row().child(self.first.clone()).child(self.second.clone())
    }
}

/// `COUNT` pictures in a folder of this test's own, each different from the others, each larger than its box shows: they are shrunk to it.
fn files_in(folder: &str) -> Vec<PathBuf> {
    let dir = crate::testkit::scratch::fresh(folder);
    (0..COUNT)
        .map(|n| {
            let path = dir.join(format!("shot-{n:02}.png"));
            image::RgbaImage::from_fn(192, 128, |x, y| image::Rgba([(x * 2) as u8, (y * 3) as u8, (n * 8) as u8, 255]))
                .save_with_format(&path, image::ImageFormat::Png)
                .expect("a picture is written");
            path
        })
        .collect()
}

/// A window with two Threads that draw nothing yet; `says` tells whether their pictures say which Thread they are drawn for.
fn window(cx: &mut TestAppContext, says: bool) -> (AnyWindowHandle, Entity<Answer>, Entity<Answer>) {
    cx.update(|cx| gpui_kit::init(cx));
    another_window(cx, says)
}

/// One more window of the same kind, for a test that needs two.
fn another_window(cx: &mut TestAppContext, says: bool) -> (AnyWindowHandle, Entity<Answer>, Entity<Answer>) {
    let mut panes = None;
    let (handle, _panes) = cx.update(|cx| {
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| {
            let first = cx.new(|_| Answer { files: Vec::new(), shown: true, says });
            let second = cx.new(|_| Answer { files: Vec::new(), shown: true, says });
            panes = Some((first.clone(), second.clone()));
            cx.new(|_| Panes { first, second })
        })
        .expect("a window")
    });
    let (first, second) = panes.expect("both Threads were made");
    (handle, first, second)
}

/// One screen: the Threads draw the files they are told of (and are shown, or not), and frames follow until what they asked for is read, shrunk and drawn.
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, (first, a): (&Entity<Answer>, &[PathBuf]), (second, b): (&Entity<Answer>, &[PathBuf])) {
    for (pane, files) in [(first, a), (second, b)] {
        pane.update(cx, |answer, cx| {
            answer.files = files.to_vec();
            cx.notify();
        });
    }
    // A frame is a moment later than the one before it, as it is for a person: the Markdown view draws the words it had until the new ones are parsed, and that frame is not the last one.
    for _ in 0..5 {
        crate::widgets::advance_clock(Duration::from_millis(1));
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        cx.run_until_parked();
    }
}

/// The frame that a person sees next, with nothing read and nothing shrunk before it: the Markdown views that were not drawn are parsed again, as the text of an answer is when its pane is shown, and then
/// the frame draws their pictures. Returns how many of the pictures held that frame drew, and how many of those it had nothing to draw (a picture that is read again is a blank in the frame).
fn first_frame(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (usize, usize) {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    cx.run_until_parked();
    crate::widgets::advance_clock(Duration::from_millis(1));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    cx.update(|cx| {
        let now = crate::widgets::now();
        let pictures = cx.global::<Pictures>();
        let drawn: Vec<&Held> = pictures.held.iter().filter(|held| held.drawn == now).collect();
        (drawn.len(), drawn.iter().filter(|held| held.decoded().is_none()).count())
    })
}

fn held_files(cx: &mut TestAppContext) -> Vec<PathBuf> {
    let mut held = cx.update(|cx| held_figures(cx).files);
    held.sort();
    held
}

fn decoded(cx: &mut TestAppContext, file: &Path) -> Arc<RenderImage> {
    cx.update(|cx| decoded_of(cx, file)).expect("the picture is held and read")
}

#[gpui_kit::test]
fn the_pictures_that_an_answer_draws_through_its_markdown_view_are_given_back_once_the_thread_has_left_them_behind(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = files_in("nested-own");
    let (handle, thread, beside) = window(cx, true);
    show(cx, handle, (&thread, &files), (&beside, &[]));
    assert_eq!(held_files(cx), files, "all thirty are drawn by the Markdown view, and read");
    let kept = decoded(cx, &files[25]);

    // The answer is cut short: the Thread's next frame draws the last ten.
    crate::widgets::advance_clock(Duration::from_secs(5));
    show(cx, handle, (&thread, &files[20..]), (&beside, &[]));
    assert_eq!(held_files(cx).len(), COUNT, "they are all held until something gives them back");
    let gone = cx.update(|cx| let_go_of_far(Some(thread.entity_id()), None, cx));
    assert_eq!(gone, 20, "the twenty that its last frame did not draw, which a Markdown view drew for it");
    assert_eq!(held_files(cx), files[20..].to_vec(), "and what the frame drew stays");
    assert!(Arc::ptr_eq(&kept, &decoded(cx, &files[25])), "it is the very picture that was held, and was not read again");
}

#[gpui_kit::test]
fn the_systems_first_word_gives_back_what_every_pane_has_left_behind_and_keeps_what_one_of_them_still_shows(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = files_in("nested-two");
    let (handle, one, other) = window(cx, true);
    // Two Threads draw the same thirty files: each file is read once, and held once.
    show(cx, handle, (&one, &files), (&other, &files));
    assert_eq!(held_files(cx), files, "the same file, drawn by two Threads, is one picture");

    // Both panes are visible and nothing moves: whatever the quiet, every picture is in view of both of them.
    crate::widgets::advance_clock(Duration::from_secs(60));
    show(cx, handle, (&one, &files), (&other, &files));
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 0, "what both of them show is not left behind");

    // One goes on to the last twenty, the other to the last ten: the first ten are in neither's frame, the next ten are in the first's.
    crate::widgets::advance_clock(Duration::from_secs(60));
    show(cx, handle, (&one, &files[10..]), (&other, &files[20..]));
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 10, "the first ten are drawn by neither of them now: they were never given back as long as two Threads had drawn them");
    assert_eq!(held_files(cx), files[10..].to_vec(), "and what either of them shows stays");
}

#[gpui_kit::test]
fn a_pane_that_is_switched_away_keeps_what_it_showed_and_shows_it_at_once_when_it_is_back(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = files_in("nested-switch");
    let (handle, front, behind) = window(cx, true);
    show(cx, handle, (&front, &files), (&behind, &files));
    let before: Vec<Arc<RenderImage>> = files.iter().map(|file| decoded(cx, file)).collect();

    // The second pane is switched away from, and the first goes on to the last ten while it is.
    behind.update(cx, |answer, _| answer.shown = false);
    crate::widgets::advance_clock(Duration::from_secs(10));
    show(cx, handle, (&front, &files[20..]), (&behind, &files));
    assert_eq!(cx.update(|cx| let_go_of_far(Some(behind.entity_id()), None, cx)), 0, "what the pane behind drew last is what it shows when it is back: its list has been still, and gives nothing back");
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 0, "and the first pane's moving on does not take it away");
    assert_eq!(held_files(cx).len(), COUNT);

    // It is back, quickly: the first frame that draws its pictures draws every one that it drew last, at the size of its box, with nothing to wait for.
    behind.update(cx, |answer, _| answer.shown = true);
    let (drawn, blank) = first_frame(cx, handle);
    assert_eq!((drawn, blank), (COUNT, 0), "every picture of the pane that is back is drawn in its first frame, and none of them is one that is read again");
    for (file, was) in files.iter().zip(&before) {
        let now = decoded(cx, file);
        assert!(Arc::ptr_eq(&now, was), "{file:?} is the picture that was held, not one that was read again");
        cx.update_window(handle, |_, window, _| assert!(window.has_image_atlas_entry(&now), "{file:?} still has its texture")).expect("the window is open");
    }
}

#[gpui_kit::test]
fn the_systems_last_word_keeps_what_every_pane_in_front_shows_and_takes_what_the_pane_behind_showed(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = files_in("nested-pressure");
    let (handle, left, right) = window(cx, true);
    show(cx, handle, (&left, &files[..10]), (&right, &files[10..20]));
    let (left_picture, right_picture) = (decoded(cx, &files[0]), decoded(cx, &files[10]));

    // Both panes are on the screen, and the window has been at rest for a minute: the system's last word must not leave either of them with a blank where a picture was.
    crate::widgets::advance_clock(Duration::from_secs(60));
    let gone = cx.update_window(handle, |_, window, cx| let_go_of_idle(window, cx)).expect("the window is open");
    assert_eq!(gone, 0, "every picture of the last frame of both panes is on the screen");
    assert!(Arc::ptr_eq(&left_picture, &decoded(cx, &files[0])) && Arc::ptr_eq(&right_picture, &decoded(cx, &files[10])));
    cx.update_window(handle, |_, window, _| assert!(window.has_image_atlas_entry(&left_picture) && window.has_image_atlas_entry(&right_picture), "both keep their textures")).expect("the window is open");
    let (drawn, blank) = first_frame(cx, handle);
    assert_eq!((drawn, blank), (20, 0), "and the next frame draws every one of them at once: none is read again");

    // The right pane is switched away from and a minute goes by with the left one drawing: what the right pane showed is behind it now, and goes; what the left one shows stays.
    right.update(cx, |answer, _| answer.shown = false);
    show(cx, handle, (&left, &files[..10]), (&right, &files[10..20]));
    crate::widgets::advance_clock(Duration::from_secs(60));
    show(cx, handle, (&left, &files[..10]), (&right, &files[10..20]));
    crate::widgets::advance_clock(Duration::from_secs(60));
    let gone = cx.update_window(handle, |_, window, cx| let_go_of_idle(window, cx)).expect("the window is open");
    assert_eq!(gone, 10, "the ten that only the pane behind showed");
    assert_eq!(held_files(cx), files[..10].to_vec());
    cx.update_window(handle, |_, window, _| assert!(window.has_image_atlas_entry(&left_picture) && !window.has_image_atlas_entry(&right_picture))).expect("the window is open");

    // It is back after that, and its pictures are read again and shown: the cold way back that nothing that was in view had to take.
    right.update(cx, |answer, _| answer.shown = true);
    show(cx, handle, (&left, &files[..10]), (&right, &files[10..20]));
    assert_eq!(held_files(cx), files[..20].to_vec());
    assert!(Arc::ptr_eq(&left_picture, &decoded(cx, &files[0])), "the left pane's pictures were never touched");
}

#[gpui_kit::test]
fn the_pictures_of_a_thread_that_closes_are_held_by_the_other_thread_that_draws_them_and_by_the_bound_alone_where_none_does(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = files_in("nested-closed");
    let (handle, one, other) = window(cx, true);
    show(cx, handle, (&one, &files[..20]), (&other, &files[10..]));

    cx.update(|cx| thread_closed(one.entity_id(), cx));
    one.update(cx, |answer, _| answer.shown = false);
    // The other Thread goes on to the last ten: the first twenty are left behind by it; the ten that only the closed Thread drew have no Thread to say so and stay under the bound.
    crate::widgets::advance_clock(Duration::from_secs(5));
    show(cx, handle, (&other, &files[20..]), (&one, &[]));
    let gone = cx.update(|cx| let_go_of_far(None, None, cx));
    assert_eq!(gone, 10, "the ten that were the other Thread's as well, which it has left behind");
    assert_eq!(held_files(cx), files[..10].iter().chain(&files[20..]).cloned().collect::<Vec<_>>(), "the pictures that only the closed Thread drew are held under the bound, and the last ten are shown");
}

#[gpui_kit::test]
fn a_picture_that_says_nothing_of_its_thread_is_held_under_the_bound_alone(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = files_in("nested-quiet");
    let (handle, thread, beside) = window(cx, false);
    show(cx, handle, (&thread, &files), (&beside, &[]));
    crate::widgets::advance_clock(Duration::from_secs(5));
    show(cx, handle, (&thread, &files[20..]), (&beside, &[]));
    assert_eq!(cx.update(|cx| let_go_of_far(None, None, cx)), 0, "the Markdown view that draws them is no Thread: the cache cannot tell that they were left behind");
    assert_eq!(held_files(cx).len(), COUNT);
}

/// The moment the frame of `pane` began last.
fn framed_at(cx: &mut TestAppContext, pane: &Entity<Answer>) -> Option<Instant> {
    cx.update(|cx| cx.global::<Pictures>().threads.iter().find(|(id, _)| *id == pane.entity_id()).map(|&(_, began)| began))
}

#[gpui_kit::test]
fn a_draw_of_the_window_begins_the_frame_of_every_pane_in_it_though_only_one_of_them_has_something_new(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = files_in("nested-frames");
    let (handle, busy, quiet) = window(cx, true);
    show(cx, handle, (&busy, &files[..10]), (&quiet, &files[10..20]));
    let before = framed_at(cx, &quiet).expect("the pane has framed");

    // A minute later one pane has something new, and the window is drawn as the platform draws it for that: the views are not all refreshed first. What the system's last word keeps is what the panes in front
    // drew in their last frames, and that holds only if a pane that nothing made dirty is framed by the same draw.
    crate::widgets::advance_clock(Duration::from_secs(60));
    busy.update(cx, |_, cx| cx.notify());
    cx.update_window(handle, |_, window, cx| window.draw(cx).clear(cx)).expect("the window is open");
    assert!(framed_at(cx, &quiet).is_some_and(|began| began > before), "the pane that nothing had made dirty began a frame in that draw");
    assert_eq!(framed_at(cx, &quiet), framed_at(cx, &busy), "and it is the same moment as the pane that had");
}

#[gpui_kit::test]
fn the_systems_last_word_keeps_what_a_window_that_rests_shows_when_another_window_drew_since(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let files = files_in("nested-windows");
    let (left_at, left, left_spare) = window(cx, true);
    let (right_at, right, right_spare) = another_window(cx, true);
    show(cx, left_at, (&left, &files[..10]), (&left_spare, &[]));
    show(cx, right_at, (&right, &files[10..20]), (&right_spare, &[]));
    let (left_picture, right_picture) = (decoded(cx, &files[0]), decoded(cx, &files[10]));

    // A minute goes by: the left window draws again, as a window does where an answer streams in, and the right one rests with its last frame on its screen.
    crate::widgets::advance_clock(Duration::from_secs(60));
    show(cx, left_at, (&left, &files[..10]), (&left_spare, &[]));
    let gone = cx.update_window(left_at, |_, window, cx| let_go_of_idle(window, cx)).expect("the window is open");
    assert_eq!(gone, 0, "the right window's pictures are on its screen, and it is not behind another window as a tab is behind a tab");
    assert!(Arc::ptr_eq(&right_picture, &decoded(cx, &files[10])) && Arc::ptr_eq(&left_picture, &decoded(cx, &files[0])));
    cx.update_window(right_at, |_, window, _| assert!(window.has_image_atlas_entry(&right_picture), "and its texture is where it was")).expect("the window is open");
    let (drawn, blank) = first_frame(cx, right_at);
    assert_eq!((drawn, blank), (10, 0), "when the right window is drawn again every picture is drawn at once");

    // Its Thread is closed: nothing shows them now, and they go with the rest of what is idle.
    cx.update(|cx| thread_closed(right.entity_id(), cx));
    right.update(cx, |answer, _| answer.shown = false);
    crate::widgets::advance_clock(Duration::from_secs(60));
    show(cx, left_at, (&left, &files[..10]), (&left_spare, &[]));
    let gone = cx.update_window(left_at, |_, window, cx| let_go_of_idle(window, cx)).expect("the window is open");
    assert_eq!(gone, 10, "the ten that only the closed Thread's window showed");
    assert_eq!(held_files(cx), files[..10].to_vec());
}
