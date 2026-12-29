//! A frame that waits in the gate for the window to say it has the one before, while the page is navigated. The window is told the address of the page that is on show when
//! a frame goes, so a frame of the page before would go under the name of the page after: a picture of A, and the address of B. What the gate keeps is of the page it was made
//! of, and one that is not of the page on show any more is let go of and not sent, A to B and back to A, the browser being told once of every frame. The pages here are
//! pretend ones that make the frames the tests say, one after the other as each is let go of, and are navigated as the tests say; no real browser runs.

use super::*;

const A: &str = "https://a.example/page";
const B: &str = "https://b.example/";

/// Where a page is, as the pump keeps it.
fn page(url: &str) -> Where {
    Where { tab: 1, url: url.to_string(), title: String::new(), loading: false }
}

/// A frame of the browser, numbered by what the browser is told when it is done with it, made of the page at `url`.
fn shot(ack: i64, url: &str) -> Shot {
    Shot { jpeg: vec![0], ack: Some(ack), made: page(url).made() }
}

fn acks(shots: Vec<Shot>) -> Vec<Option<i64>> {
    shots.into_iter().map(|shot| shot.ack).collect()
}

#[test]
fn a_frame_is_of_the_page_it_was_made_of_whatever_follows_a_hash_and_an_address_not_known_yet_says_nothing_against_it() {
    let on_show = |tab: usize, url: &str| Where { tab, url: url.to_string(), title: String::new(), loading: false }.made();
    let made = on_show(1, "https://a.example/page");
    assert!(made.is_of(&on_show(1, "https://a.example/page")));
    // The browser tells the address of a page with its hash in one place and without it in another, and a move within the page is not another page.
    assert!(made.is_of(&on_show(1, "https://a.example/page#section")));
    assert!(on_show(1, "https://a.example/page#top").is_of(&made));
    assert!(!made.is_of(&on_show(1, "https://b.example/")));
    assert!(!made.is_of(&on_show(1, "https://a.example/other")), "another path is another page");
    assert!(!made.is_of(&on_show(2, "https://a.example/page")), "another tab is another page");
    // An address that is not known says nothing against any other.
    assert!(made.is_of(&on_show(1, "")));
    assert!(on_show(1, "").is_of(&made));
    assert!(!on_show(1, "").is_of(&on_show(2, "")), "an address that is not known still has its tab");
}

#[test]
fn a_frame_kept_through_a_navigation_to_another_page_and_back_is_given_up_once_never_sent_and_costs_the_pace_nothing() {
    let began = Instant::now();
    let at = |ms: u64| began + Duration::from_millis(ms);
    let (a, b) = (page(A), page(B));
    let mut gate: Gate<Shot> = Gate::new(FRAME_GAP);
    // Every frame of the browser comes out as one of two things, once: sent, or given up for the browser to be told of.
    let (mut sent, mut let_go): (Vec<i64>, Vec<i64>) = (Vec::new(), Vec::new());

    // A is on show. Its first frame goes at once, and the next is kept: the window has not said it has the first.
    sent.extend(gate.offer(shot(1, A), at(0)).and_then(|went| went.ack));
    assert!(gate.offer(shot(2, A), at(5)).is_none());
    assert!(!give_up_old(&mut gate, &a).1, "a kept frame of the page on show stays");

    // The page is navigated to B while it is kept: it is given up, and it is not sent under B's address.
    let (given_up, of_another_page) = give_up_old(&mut gate, &b);
    assert!(of_another_page);
    let_go.extend(acks(given_up).into_iter().flatten());
    assert_eq!(let_go, vec![2]);
    let (again, of_another_page) = give_up_old(&mut gate, &b);
    assert!(again.is_empty() && !of_another_page, "it is not given up twice, and the browser is not told of it twice");

    // B's first frame is kept for the word of the window on the first of A. Nothing was sent for the frame that was given up, so that word is what is waited for and
    // no other: it goes when the window says it has the first, as soon as the pace lets it, and it is B's.
    assert!(gate.offer(shot(3, B), at(10)).is_none());
    assert!(!give_up_old(&mut gate, &b).1);
    let went = gate.ack(at(40)).expect("B's frame goes when the window has the first");
    assert!(went.made.is_of(&b.made()), "it goes under the address it was made under");
    sent.extend(went.ack);

    // B's next frame is kept, and the page goes back to A before the window has said it has the one that went: given up too.
    assert!(gate.offer(shot(4, B), at(50)).is_none());
    let (given_up, of_another_page) = give_up_old(&mut gate, &a);
    assert!(of_another_page);
    let_go.extend(acks(given_up).into_iter().flatten());
    assert_eq!(let_go, vec![2, 4]);

    // A's own frame after that is kept and goes when the window has the one before it, and it is A's.
    assert!(gate.offer(shot(5, A), at(60)).is_none());
    assert!(!give_up_old(&mut gate, &a).1);
    let went = gate.ack(at(90)).expect("A's frame goes when the window has the one before");
    assert!(went.made.is_of(&a.made()));
    sent.extend(went.ack);

    assert_eq!(sent, vec![1, 3, 5]);
    let mut every: Vec<i64> = sent.iter().chain(&let_go).copied().collect();
    every.sort_unstable();
    assert_eq!(every, vec![1, 2, 3, 4, 5], "no frame of the browser was lost or counted twice");
    assert!(gate.take_given_up().is_empty());
}

/// The pictures of the two pages differ in size, which is how a test tells whose pixels a frame has. Both are the shape of the window the tests open, 640 by 400.
#[cfg(unix)]
const A_PIXELS: (u16, u16) = (160, 100);
#[cfg(unix)]
const B_PIXELS: (u16, u16) = (320, 200);

/// What the browser makes, in turn, and the address that the page is navigated to once the frame is out, if it is: A paints twice, goes to B, which paints twice, and
/// goes back to A, which paints.
#[cfg(unix)]
const FRAMES: [((u16, u16), Option<&str>); 5] =
    [(A_PIXELS, None), (A_PIXELS, Some(B)), (B_PIXELS, None), (B_PIXELS, Some(A)), (A_PIXELS, None)];

/// A browser with one tab, at A, that paints the first of `FRAMES` when the screencast begins and the next each time a frame is let go of. The page says it was navigated
/// right after the frame that is followed by an address. The list of tabs catches up a little after the page's word, as a browser's does: it has the new address from the answer
/// to the let go of that frame on, so a look at the tabs never hears of an address before the page's word of it. Every call it is given is kept.
#[cfg(unix)]
fn page_that_is_navigated(calls: Calls) -> Arc<Cdp> {
    let at = Arc::new(Mutex::new(A.to_string()));
    let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(move |asked| {
        lock(&calls).push(asked.clone());
        let id = asked["id"].clone();
        let session = asked["sessionId"].clone();
        // The n-th frame (from 1), and the page's word that it was navigated after it, if it was.
        let made = |n: usize| {
            let (pixels, to) = FRAMES[n - 1];
            let mut said = vec![json!({"method": "Page.screencastFrame", "sessionId": session,
                "params": {"data": base64(&jpeg(pixels.0, pixels.1)), "sessionId": n, "metadata": {"deviceWidth": 640, "deviceHeight": 400}}})];
            if let Some(url) = to {
                said.push(json!({"method": "Page.frameNavigated", "sessionId": session, "params": {"frame": {"id": "F1", "url": url}}}));
            }
            said
        };
        let mut answer = vec![json!({"id": id, "result": {}})];
        match asked["method"].as_str() {
            Some("Target.getTargets") => {
                let url = lock(&at).clone();
                answer = vec![json!({"id": id, "result": {"targetInfos": [{"targetId": "T1", "type": "page", "title": "Pretend page", "url": url}]}})];
            }
            Some("Target.attachToTarget") => answer = vec![json!({"id": id, "result": {"sessionId": "S1"}})],
            Some("Page.startScreencast") => answer.extend(made(1)),
            Some("Page.screencastFrameAck") => {
                let n = asked["params"]["sessionId"].as_u64().unwrap_or(0) as usize;
                let navigated_to = n.checked_sub(1).and_then(|before| FRAMES.get(before).copied()).and_then(|(_, to)| to);
                if let Some(url) = navigated_to {
                    *lock(&at) = url.to_string();
                }
                if (1..FRAMES.len()).contains(&n) {
                    answer.extend(made(n + 1));
                }
            }
            _ => {}
        }
        answer
    });
    cdp
}

/// The numbers of the frames that the browser was told it is done with, in the order it was told.
#[cfg(unix)]
fn acked(calls: &Calls) -> Vec<i64> {
    calls_of(calls, "Page.screencastFrameAck").iter().filter_map(|call| call["params"]["sessionId"].as_i64()).collect()
}

/// The next frame the window is sent: its number, the size of its picture and the address it was sent under. It waits for the frame itself, and the one deadline, which a
/// slow machine stretches, only ends a hang.
#[cfg(unix)]
fn next_frame_under(window: &Window) -> (u64, (u32, u32), String) {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    loop {
        let left = until.saturating_duration_since(Instant::now());
        match window.messages.recv_timeout(left) {
            Ok(Message { header: Header::Frame { seq, w, h, url, .. }, .. }) => return (seq, (w, h), url),
            Ok(_) => {}
            Err(_) => panic!("no frame came"),
        }
    }
}

#[cfg(unix)]
#[test]
fn a_frame_of_a_page_that_waited_for_the_window_through_a_navigation_to_another_page_and_back_is_not_sent_under_the_other_address() {
    let calls: Calls = Arc::default();
    let host = host_of(page_that_is_navigated(calls.clone()));
    let (window, served) = open(&host, (640, 400));
    let size = |(width, height): (u16, u16)| (u32::from(width), u32::from(height));

    // A's first frame goes at once under A. The browser makes the next, of A too, and the window has not said it has the first, so it is kept; and then the page is
    // navigated to B. That frame is let go of where it is, and the window is not sent it with B's address.
    assert_eq!(next_frame_under(&window), (1, size(A_PIXELS), A.to_string()));
    wait_for("the frame of A that was kept was let go of", || acked(&calls).contains(&2));

    // The window says it has the first. What it is sent next is what B painted after that, under B.
    window.link.send(&Cmd::ViewFrameAck { seq: 1 }).expect("sent");
    assert_eq!(next_frame_under(&window), (2, size(B_PIXELS), B.to_string()), "the frame of A is not what the window is sent next");

    // The same again on the way back: B's next frame is kept, the page goes back to A, and the frame of B is let go of, not sent under A's address.
    wait_for("the frame of B that was kept was let go of", || acked(&calls).contains(&4));
    window.link.send(&Cmd::ViewFrameAck { seq: 2 }).expect("sent");
    assert_eq!(next_frame_under(&window), (3, size(A_PIXELS), A.to_string()), "the frame of B is not what the window is sent next");

    // The browser was told it is done with every frame once: the three that were sent and the two that were not. None was lost, which would have stopped the browser
    // making frames, and none was told twice.
    wait_for("the last frame was let go of", || acked(&calls).len() >= FRAMES.len());
    std::thread::sleep(crate::testkit::slack_for(Duration::from_millis(200)));
    assert_eq!(acked(&calls), vec![1, 2, 3, 4, 5]);
    window.link.close();
    served.join().expect("the view ended with the window");
}
