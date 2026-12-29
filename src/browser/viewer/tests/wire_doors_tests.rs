//! What a page chooses of what the viewer says to the window: its address (Chromium takes one of megabytes and a page sets its own with
//! `history.pushState`), which is in every picture and in the list of tabs. A header over `stream::MAX_HEADER` is a broken wire to the window,
//! which hangs up on it, so a page that chose such an address would end its own view, or keep it from ever showing a picture.

#[cfg(unix)]
use super::*;

/// A browser with one page at `url` that shows a picture, as `pretend_page` does, and no more of it.
#[cfg(unix)]
fn page_at(url: String) -> Arc<Cdp> {
    let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(move |asked| {
        let id = asked["id"].clone();
        let session = asked["sessionId"].clone();
        match asked["method"].as_str() {
            Some("Target.getTargets") => vec![json!({"id": id, "result": {"targetInfos": [
                {"targetId": "T1", "type": "page", "title": "Pretend page", "url": url}]}})],
            Some("Target.attachToTarget") => vec![json!({"id": id, "result": {"sessionId": "S1"}})],
            Some("Page.startScreencast") => vec![
                json!({"id": id, "result": {}}),
                json!({"method": "Page.screencastFrame", "sessionId": session,
                       "params": {"data": base64(&jpeg(160, 100)), "sessionId": 1, "metadata": {"deviceWidth": 640, "deviceHeight": 400}}}),
            ],
            _ => vec![json!({"id": id, "result": {}})],
        }
    });
    cdp
}

#[cfg(unix)]
#[test]
fn a_page_with_an_address_of_megabytes_has_it_cut_and_its_view_goes_on_showing_it() {
    let address = format!("https://example.com/{}", "a".repeat(300_000));
    let host = host_of(page_at(address));
    let (window, served) = open(&host, (640, 400));
    let (mut tabs, mut frame) = (None, None);
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while Instant::now() < until && (tabs.is_none() || frame.is_none()) {
        match window.messages.recv_timeout(Duration::from_millis(200)) {
            Ok(Message { header: Header::Tabs { tabs: told }, .. }) => tabs = Some(told),
            Ok(Message { header: Header::Frame { url, .. }, .. }) => frame = Some(url),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            _ => {}
        }
    }
    window.link.close();
    served.join().expect("the view ended with the window");
    let tabs = tabs.expect("the list of tabs came: the wire was not broken by it");
    let url = frame.expect("a picture came: the wire was not broken by it");
    for shown in [url.as_str(), tabs[0].url.as_str()] {
        assert!(shown.starts_with("https://example.com/aaaa"), "it is the page's address, cut: {}", shown.len());
        assert!(shown.chars().count() <= MOST_ADDRESS, "{} letters of an address", shown.chars().count());
    }
}

#[cfg(unix)]
#[test]
fn an_address_of_a_page_that_fits_goes_to_the_window_whole() {
    let address = format!("https://example.com/search?q={}", "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}".repeat(100));
    assert!(address.chars().count() < MOST_ADDRESS);
    let host = host_of(page_at(address.clone()));
    let (window, served) = open(&host, (640, 400));
    let mut got = None;
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while Instant::now() < until && got.is_none() {
        if let Ok(Message { header: Header::Frame { url, .. }, .. }) = window.messages.recv_timeout(Duration::from_millis(200)) {
            got = Some(url);
        }
    }
    window.link.close();
    served.join().expect("the view ended with the window");
    assert_eq!(got.as_deref(), Some(address.as_str()));
}
