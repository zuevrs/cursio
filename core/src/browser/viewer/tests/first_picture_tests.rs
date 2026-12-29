//! The first picture of a view. The browser is told the size of the page's window and then to begin the screencast, in two calls, so the first frames of an aim are
//! those of the surface it had: its own window, or a part of the page. A window that is shown one draws the page letterboxed or cut and maps every point of the
//! mouse by the wrong size, and a part of a page that paints nothing more stays so for good. The pages here are pretend ones that make the frames the tests say,
//! one after the other as each is let go of; no real browser runs.

// Not behind `cfg(unix)` like the pretend browsers below: the last test is of a plain type and runs on every system.
use super::*;

/// A browser with one tab whose n-th frame (from 1) is of `frames(n)` pixels, the first when the screencast begins and the next each time the one before is let
/// go of, until `frames` says there is none (a page that paints nothing more), and that answers a photograph with a picture of `photo` pixels (none: it cannot).
/// Every call it is given is kept.
#[cfg(unix)]
fn page_that_paints(calls: Calls, frames: impl Fn(usize) -> Option<(u16, u16)> + Send + 'static, photo: Option<(u16, u16)>) -> Arc<Cdp> {
    let sent = Arc::new(AtomicUsize::new(0));
    let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(move |asked| {
        lock(&calls).push(asked.clone());
        let id = asked["id"].clone();
        let session = asked["sessionId"].clone();
        let frame = |n: usize, (width, height): (u16, u16)| {
            json!({"method": "Page.screencastFrame", "sessionId": session,
                   "params": {"data": base64(&jpeg(width, height)), "sessionId": n, "metadata": {"deviceWidth": 786, "deviceHeight": 759}}})
        };
        let mut answer = vec![json!({"id": id, "result": {}})];
        match asked["method"].as_str() {
            Some("Target.getTargets") => {
                answer = vec![json!({"id": id, "result": {"targetInfos": [{"targetId": "T1", "type": "page", "title": "Pretend page", "url": "https://example.com/"}]}})];
            }
            Some("Target.attachToTarget") => answer = vec![json!({"id": id, "result": {"sessionId": "S1"}})],
            Some("Page.startScreencast") => {
                sent.store(1, Ordering::SeqCst);
                answer.extend(frames(1).map(|pixels| frame(1, pixels)));
            }
            Some("Page.screencastFrameAck") => {
                let n = sent.load(Ordering::SeqCst) + 1;
                if let Some(pixels) = frames(n) {
                    sent.store(n, Ordering::SeqCst);
                    answer.push(frame(n, pixels));
                }
            }
            Some("Page.captureScreenshot") => {
                answer = match photo {
                    Some((width, height)) => vec![json!({"id": id, "result": {"data": base64(&jpeg(width, height))}})],
                    None => vec![json!({"id": id, "error": {"code": -32000, "message": "Unable to capture screenshot"}})],
                };
            }
            _ => {}
        }
        answer
    });
    cdp
}

#[cfg(unix)]
fn acked(calls: &Calls) -> Vec<i64> {
    calls_of(calls, "Page.screencastFrameAck").iter().filter_map(|call| call["params"]["sessionId"].as_i64()).collect()
}

#[cfg(unix)]
#[test]
fn the_first_frames_of_a_start_that_are_not_the_pages_are_not_shown_and_the_page_is_photographed_at_its_size() {
    // The page's window is asked at 786 by 759; the browser's first frame is its own window and the second is a part of the page, and it paints nothing more.
    let calls: Calls = Arc::default();
    let frames = |n: usize| match n {
        1 => Some((900, 640)),
        2 => Some((786, 465)),
        _ => None,
    };
    let host = host_of(page_that_paints(calls.clone(), frames, Some((1572, 1518))));
    let (window, served) = open(&host, (786, 759));
    // What the window is first shown is the photograph of the page at the size it asked for, at two pixels to a point, and it is the page's.
    let (seq, w, h, vw, vh) = next_frame(&window);
    assert_eq!((seq, w, h, vw, vh), (1, 1572, 1518, 786, 759), "the first picture is the page's, not a frame that the browser made before the size was taken");
    // The two frames were let go of, so that the browser went on making them (the second was only made because the first was).
    assert_eq!(acked(&calls), vec![1, 2]);
    assert_eq!(calls_of(&calls, "Page.captureScreenshot").len(), 1);
    window.link.close();
    served.join().expect("the view ended with the window");
}

#[cfg(unix)]
#[test]
fn a_first_frame_that_is_the_pages_goes_to_the_window_at_once_and_the_page_is_not_photographed() {
    let calls: Calls = Arc::default();
    let host = host_of(page_that_paints(calls.clone(), |n| (n == 1).then_some((786, 759)), Some((1572, 1518))));
    let (window, served) = open(&host, (786, 759));
    assert_eq!(next_frame(&window), (1, 786, 759, 786, 759));
    // Nothing more is asked of the page: a frame of its shape is a sign that it painted.
    std::thread::sleep(crate::testkit::slack_for(Duration::from_millis(400)));
    assert!(calls_of(&calls, "Page.captureScreenshot").is_empty(), "{:?}", calls_of(&calls, "Page.captureScreenshot"));
    window.link.close();
    served.join().expect("the view ended with the window");
}

#[cfg(unix)]
#[test]
fn a_browser_that_never_makes_the_shape_asked_for_is_kept_from_the_window_for_a_few_frames_and_not_for_good() {
    // Every frame is the browser's own window, and it cannot photograph the page either.
    let calls: Calls = Arc::default();
    let host = host_of(page_that_paints(calls.clone(), |_| Some((900, 640)), None));
    let (window, served) = open(&host, (786, 759));
    let (seq, w, h, vw, vh) = next_frame(&window);
    assert_eq!((seq, w, h, vw, vh), (1, 900, 640, 786, 759), "what it makes goes to the window in the end: it is the only picture there is");
    assert!(acked(&calls).len() >= usize::from(STALE_AT_MOST), "the frames kept back were let go of: {:?}", acked(&calls));
    window.link.close();
    served.join().expect("the view ended with the window");
}

#[test]
fn frames_that_are_not_the_shape_of_the_pages_window_are_kept_back_a_few_in_a_row_and_a_good_one_begins_the_count_again() {
    let mut stale = Stale::default();
    let page = (786, 759);
    let own_window = Some((900, 640));
    for n in 1..=STALE_AT_MOST {
        assert!(stale.keeps_from_the_window(own_window, page), "frame {n} of a row of them is kept back");
    }
    assert!(!stale.keeps_from_the_window(own_window, page), "after that it is the browser's own picture of the page");
    assert!(!stale.keeps_from_the_window(Some((786, 465)), page), "and it stays so while no frame of the shape comes");
    // A frame of the shape comes, at one pixel to a point or at two: the count is over.
    assert!(!stale.keeps_from_the_window(Some((1572, 1518)), page));
    assert!(stale.keeps_from_the_window(own_window, page), "a new row begins");
    // A frame whose size cannot be read is not judged.
    assert!(!Stale::default().keeps_from_the_window(None, page));
}
