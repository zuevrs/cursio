//! What a note of a part of the agent's picture says of the page's window (`area::report`): the size of the window that the picture on show is of, and the width that the person narrowed it to. The two
//! are numbers of one layout. The browser is asked for a window of a chosen width a moment after the choice, and the picture of the window before stays on show until one of the new window comes, so a
//! note made in between has to tell the window of the picture and not the width that is chosen now. A window of the test platform with a pane of the Browser on a live page whose link is a stand-in: the
//! window's commands come out of a channel, and the browser's pictures are put in by hand, each of the window that it says it is of. Nothing here reads a size on the screen, and no browser runs.
use super::keys_tests::{open_page, settle};
use super::*;
use crate::browser::native::width::{self, PageWidth};
use gpui_kit::TestAppContext;

/// A page that the pictures show, as the browser reports it.
const PAGE: &str = "http://127.0.0.1:3000/";

/// A window with the Browser on a live page, the commands it sends, and the first picture of the page's window, which is the panel's own.
struct Rig {
    _guard: crate::probe::WindowGuard,
    view: Entity<Workspace>,
    asks: mpsc::Receiver<Cmd>,
    _peer: crate::os_socket::Stream,
    /// The window that the browser is first asked for: the panel's own size, which is what the page has until a width is chosen.
    panel: (u32, u32),
    /// A typed width that is not the panel's own, so that a picture of the panel's window is never taken for one of it.
    typed: PageWidth,
}

/// A picture of a page's window of this size, as the browser sends it: a few pixels, and the size that it says it is of.
fn frame_of(window: (u32, u32), seq: u64) -> Event {
    let image = Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::new(8, 6))]));
    Event::Frame { picture: Picture { image, seq, w: 8, h: 6, vw: window.0, vh: window.1 }, tab: 1, url: PAGE.into(), title: "App".into(), loading: false }
}

/// The state that the browser says of the page.
fn state(loading: bool) -> Event {
    Event::Header(Header::State { tab: 1, url: PAGE.into(), title: "App".into(), loading })
}

/// The window's end of a link to the browser that is not one: what it is told comes out of the channel, and nothing answers.
fn a_link() -> (Conn, mpsc::Receiver<Cmd>, crate::os_socket::Stream) {
    let (out_stream, in_stream) = crate::os_socket::Stream::pair().expect("a socket pair");
    let _ = in_stream.set_nonblocking(true);
    let (tx, rx) = mpsc::channel();
    let live = Live { link: Arc::new(Link::new(out_stream)), out: tx, queued: Arc::new(Mutex::new(VecDeque::new())), _reading: Task::ready(()) };
    (Conn::Live(live), rx, in_stream)
}

/// The window that the browser was last asked for, out of what the window sent since this was last called.
fn newest_ask(asks: &mpsc::Receiver<Cmd>) -> Option<(u32, u32)> {
    asks.try_iter().filter_map(|cmd| if let Cmd::ViewResize { width, height } = cmd { Some((width, height)) } else { None }).last()
}

impl Rig {
    fn new(cx: &mut TestAppContext) -> Rig {
        let (guard, handle, view, asks, peer) = open_page(cx);
        // The panel has its place after the first frame, and the browser is asked for the window that the place comes to. Pictures are put in only after it: none is drawn here.
        settle(cx, handle);
        let mut rig = Rig { _guard: guard, view, asks, _peer: peer, panel: (0, 0), typed: PageWidth::chosen(500) };
        rig.panel = newest_ask(&rig.asks).expect("the first frame asked the browser for the panel's window");
        assert!(rig.panel.0 >= 50 && rig.panel.1 >= 50, "{:?}", rig.panel);
        assert!(![width::PHONE, width::TABLET].contains(&rig.panel.0), "the panel's width is none of the presets, or a picture of it would be taken for one of them: {:?}", rig.panel);
        if rig.panel.0 == 500 {
            rig.typed = PageWidth::chosen(520);
        }
        rig.hears(cx, frame_of(rig.panel, 1));
        rig
    }

    fn hears(&self, cx: &mut TestAppContext, event: Event) {
        cx.update(|cx| self.view.update(cx, |ws, cx| ws.browser_event(event, cx)));
    }

    /// A width is chosen and the panel asks the browser for it, as the next frame does. The window that the browser was asked for is returned.
    fn chooses(&self, cx: &mut TestAppContext, chosen: PageWidth) -> (u32, u32) {
        cx.update(|cx| {
            self.view.update(cx, |ws, cx| {
                ws.browser_choose_width(chosen, cx);
                if let Some(requested) = chosen.css() {
                    let (notice, _) = ws.browser.said.as_ref().expect("a choice tells the requested width");
                    let number = notice.split(|c: char| !c.is_ascii_digit()).find_map(|part| part.parse::<u32>().ok());
                    assert_eq!(number, Some(requested), "the notice follows the choice while the note still follows the picture");
                }
                ws.browser_size(cx);
            })
        });
        newest_ask(&self.asks).expect("the browser was asked for a window of the chosen width")
    }

    /// The window is asked for as the next frame does it, which is only when it is not the window that the browser was asked for already.
    fn asks_again(&self, cx: &mut TestAppContext) -> Option<(u32, u32)> {
        cx.update(|cx| self.view.update(cx, |ws, cx| ws.browser_size(cx)));
        newest_ask(&self.asks)
    }

    /// The window that the picture on show is of and the width that a note says it was narrowed to, as the numbers of the note that an agent reads for a part of that picture.
    fn told(&self, cx: &mut TestAppContext) -> (u32, u32, Option<u32>) {
        let viewed = cx.update(|cx| self.view.read(cx).browser_viewed());
        let note = area::report(std::path::Path::new("/tmp/part.png"), (200, 100), PAGE, "App", viewed, &[]);
        let line = note.lines().find(|line| line.contains("CSS px")).unwrap_or_else(|| panic!("the note tells the window: {note}"));
        let numbers: Vec<u32> = line.split(|letter: char| !letter.is_ascii_digit()).filter_map(|digits| digits.parse().ok()).collect();
        assert!((2..=3).contains(&numbers.len()), "a width and a height, and a width it was narrowed to when it was: {line}");
        (numbers[0], numbers[1], numbers.get(2).copied())
    }

    /// The number of the picture on show.
    fn on_show(&self, cx: &mut TestAppContext) -> Option<u64> {
        cx.update(|cx| self.view.read(cx).browser.picture.as_ref().map(|picture| picture.seq))
    }
}

#[gpui_kit::test]
fn a_note_tells_the_window_of_its_picture_and_the_narrowing_only_of_a_picture_that_has_it_from_a_preset_to_a_typed_width_and_back(cx: &mut TestAppContext) {
    let rig = Rig::new(cx);
    let panel = rig.panel;
    assert_eq!(rig.told(cx), (panel.0, panel.1, None), "no width is chosen: the window is the panel's and nothing is narrowed");

    // The phone's width is chosen. The browser has been asked, and the picture on show is still of the panel's window: the note says that one, whole.
    let phone = rig.chooses(cx, PageWidth::Phone);
    assert_eq!(phone.0, 390);
    assert_eq!(rig.told(cx), (panel.0, panel.1, None), "the note does not say narrowed to 390 of a window that is not 390 wide");
    // The picture of the new window comes: the window and the width are the same number.
    rig.hears(cx, frame_of(phone, 2));
    assert_eq!(rig.told(cx), (390, phone.1, Some(390)));

    // A typed width in place of the preset, before the browser has answered: the picture on show is the phone's, and it is told as the phone's.
    let typed = rig.chooses(cx, rig.typed);
    assert_eq!(Some(typed.0), rig.typed.css());
    assert_eq!(rig.told(cx), (390, phone.1, None), "the picture is of 390 and the choice is another: the note says one window, the picture's");
    rig.hears(cx, frame_of(typed, 3));
    assert_eq!(rig.told(cx), (typed.0, typed.1, Some(typed.0)));

    // Back to the panel's width: its window is asked for, the picture on show is of the typed width until it comes, and then nothing is narrowed.
    let back = rig.chooses(cx, PageWidth::Panel);
    assert_eq!(back, panel);
    assert_eq!(rig.told(cx), (typed.0, typed.1, None), "the panel's width is no narrowing, so none is told of the picture of the typed width");
    rig.hears(cx, frame_of(back, 4));
    assert_eq!(rig.told(cx), (panel.0, panel.1, None));
}

#[gpui_kit::test]
fn a_late_picture_of_an_older_window_after_a_choice_or_a_reload_is_not_the_window_a_note_tells(cx: &mut TestAppContext) {
    let rig = Rig::new(cx);
    let panel = rig.panel;
    let phone = rig.chooses(cx, PageWidth::Phone);
    // A picture of the panel's window comes after the choice: the browser made it before it took the new size. It is not shown, the note keeps the window that is on show, and the browser is let go on.
    rig.hears(cx, frame_of(panel, 2));
    assert_eq!(rig.on_show(cx), Some(1), "the late picture is not the one on show");
    assert_eq!(rig.told(cx), (panel.0, panel.1, None));
    rig.hears(cx, frame_of(phone, 3));
    assert_eq!(rig.on_show(cx), Some(3));
    assert_eq!(rig.told(cx), (390, phone.1, Some(390)));

    // A reload is the same page in the same window: no window is asked for, and what comes back is of the one that was.
    cx.update(|cx| rig.view.update(cx, |ws, _| ws.browser_send(Cmd::Reload)));
    assert!(rig.asks.try_iter().all(|cmd| !matches!(cmd, Cmd::ViewResize { .. })), "a reload does not ask for a window");
    rig.hears(cx, state(true));
    rig.hears(cx, frame_of(phone, 4));
    rig.hears(cx, state(false));
    assert_eq!(rig.told(cx), (390, phone.1, Some(390)), "after the reload the note tells the window the picture is of, and it is the width that is chosen");

    // The choice moves to the tablet while a picture of the phone's window is still on its way: that one is late, and the picture on show is told as it is.
    let tablet = rig.chooses(cx, PageWidth::Tablet);
    assert_eq!(tablet.0, 768);
    rig.hears(cx, frame_of(phone, 5));
    assert_eq!(rig.on_show(cx), Some(4));
    assert_eq!(rig.told(cx), (390, phone.1, None), "the choice is 768, the picture on show is of 390");
    rig.hears(cx, frame_of(tablet, 6));
    assert_eq!(rig.told(cx), (768, tablet.1, Some(768)));
}

#[gpui_kit::test]
fn a_view_that_begins_again_has_its_first_picture_told_as_the_panels_window_and_the_chosen_width_after_it(cx: &mut TestAppContext) {
    let mut rig = Rig::new(cx);
    let typed = rig.chooses(cx, rig.typed);
    rig.hears(cx, frame_of(typed, 2));
    assert_eq!(rig.told(cx), (typed.0, typed.1, Some(typed.0)));

    // The view is let go of with its picture and opened again, as a try again does: a new link, and the browser is first asked for the panel's own window.
    let (conn, asks, peer) = a_link();
    let panel = rig.panel;
    cx.update(|cx| {
        rig.view.update(cx, |ws, cx| {
            ws.browser_end(cx);
            assert_eq!(ws.browser_viewed(), None, "a view that has no picture has no window to tell");
            assert_eq!(ws.browser_first_ask(), panel);
            ws.browser.conn = conn;
        })
    });
    (rig.asks, rig._peer) = (asks, peer);
    rig.hears(cx, frame_of(panel, 1));
    assert_eq!(rig.told(cx), (panel.0, panel.1, None), "the first picture is of the window the view was opened with, and the note does not say it was narrowed to the typed width");

    // The chosen width is asked for again on the next frame, and the picture of it is told with the width.
    let again = rig.asks_again(cx).expect("the chosen width is asked for again");
    assert_eq!(again, typed);
    rig.hears(cx, frame_of(again, 2));
    assert_eq!(rig.told(cx), (typed.0, typed.1, Some(typed.0)));
}
