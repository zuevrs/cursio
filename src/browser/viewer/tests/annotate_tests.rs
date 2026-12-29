//! The host's side of the Annotate button of the window (`design55`): the window points at a place of the picture and the host answers with the
//! element that is there, read through the page's protocol and bounded before any of it goes over the wire; a page that takes the element away between
//! the calls, or has nothing at the point, is a miss that says so and no more, and the agent can never pick for the person. A page that is made by
//! the test, never a real one.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::browser_protocol::annotate::Annotation;

/// A browser with one tab and a page that has a button of 240 by 180 at (24, 24) at every point left of x 500 and nothing right of it. While `gone`
/// is set the page answers the box of the button as it does for a node that was taken away.
#[cfg(unix)]
fn page_with_a_button(gone: Arc<std::sync::atomic::AtomicBool>, calls: Calls) -> Arc<Cdp> {
    let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(move |asked| {
        lock(&calls).push(asked.clone());
        let id = asked["id"].clone();
        let ok = |result: Value| vec![json!({"id": id, "result": result})];
        let fail = |message: &str| vec![json!({"id": id, "error": {"code": -32000, "message": message}})];
        match asked["method"].as_str() {
            Some("Target.getTargets") => ok(json!({"targetInfos": [
                {"targetId": "T1", "type": "page", "title": "Pricing - Shop", "url": "https://user:hunter2@shop.example/pricing?token=abc&plan=team#code=zzz"}]})),
            Some("Target.attachToTarget") => ok(json!({"sessionId": "S1"})),
            Some("Page.getLayoutMetrics") => ok(json!({"cssVisualViewport": {"clientWidth": 900.0, "clientHeight": 640.0}})),
            Some("DOM.getNodeForLocation") => {
                if asked["params"]["x"].as_i64().unwrap_or(0) > 500 {
                    fail("No node found at given location")
                } else {
                    ok(json!({"backendNodeId": 7, "frameId": "F"}))
                }
            }
            Some("DOM.getBoxModel") => {
                if gone.load(std::sync::atomic::Ordering::SeqCst) {
                    fail("Could not compute box model.")
                } else {
                    ok(json!({"model": {"border": [24, 24, 264, 24, 264, 204, 24, 204], "width": 240, "height": 180}}))
                }
            }
            Some("DOM.describeNode") => ok(json!({"node": {
                "nodeType": 1, "nodeName": "BUTTON", "localName": "button", "nodeValue": "", "backendNodeId": 7,
                "attributes": ["id", "buy", "class", "cta primary", "data-token", "abc123", "onclick", "steal()", "title", "Buy the plan"],
                "children": [{"nodeType": 3, "nodeName": "#text", "localName": "", "nodeValue": "Buy now"}], "childNodeCount": 1}})),
            Some("Accessibility.getPartialAXTree") => ok(json!({"nodes": [{"backendDOMNodeId": 7, "role": {"value": "button"}, "name": {"value": "Buy now"}}]})),
            Some("DOM.resolveNode") => ok(json!({"object": {"objectId": "obj-1"}})),
            // The one read of a picked element answers an object; the radius alone, which the hover asks, answers a number.
            Some("Runtime.callFunctionOn") if !asked["params"]["functionDeclaration"].as_str().is_some_and(|function| function.contains("chain")) => {
                ok(json!({"result": {"value": 8.0}}))
            }
            Some("Runtime.callFunctionOn") => ok(json!({"result": {"value": {
                "chain": [["main", "", ""], ["body", "", ""], ["html", "", ""]], "selector": "#buy", "radius": 8.0, "editable": false,
                "styles": [["display", "block"], ["background-color", "rgb(0, 100, 255)"]]}}})),
            _ => ok(json!({})),
        }
    });
    cdp
}

/// What the window's end of the view hears next of the kind that `take` picks out, within a few seconds.
#[cfg(unix)]
fn next_of<T>(window: &Window, mut take: impl FnMut(Header) -> Option<T>) -> T {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    while Instant::now() < until {
        if let Ok(message) = window.messages.recv_timeout(Duration::from_millis(200))
            && let Some(found) = take(message.header)
        {
            return found;
        }
    }
    panic!("what was waited for did not come");
}

#[cfg(unix)]
pub(super) fn picked(window: &Window) -> (Annotation, annotate::Outline) {
    next_of(window, |header| match header {
        Header::Annotated { annotation, outline } => Some((*annotation, outline)),
        _ => None,
    })
}

#[cfg(unix)]
#[test]
fn a_point_of_the_picture_is_read_as_the_element_that_is_there_with_nothing_a_person_would_not_hand_over() {
    let calls: Calls = Arc::default();
    let host = host_of(page_with_a_button(Arc::default(), calls.clone()));
    let (window, served) = open(&host, (900, 640));
    window.link.send(&Cmd::AnnotateAt { x: 60.0, y: 70.0 }).expect("sent");
    let (annotation, outline) = picked(&window);
    assert_eq!(annotation.element, "button#buy.cta.primary");
    assert_eq!((annotation.role.as_str(), annotation.name.as_str(), annotation.text.as_str()), ("button", "Buy now", "Buy now"));
    assert_eq!(annotation.rect, annotate::Rect { x: 24.0, y: 24.0, width: 240.0, height: 180.0 });
    assert_eq!(annotation.viewport, (900, 640));
    assert_eq!(annotation.selector, "#buy");
    assert_eq!(annotation.ancestors, ["body", "main"], "the outermost first, and no `html`");
    assert_eq!(annotation.n, 0, "the number is the window's to give");
    assert_eq!(annotation.title, "Pricing - Shop");
    // The address has lost its sign-in and the keys that carry a token.
    assert_eq!(annotation.url, "https://shop.example/pricing?token=\u{2026}&plan=team#code=\u{2026}");
    assert!(!annotation.url.contains("hunter2"), "the password of the address is not kept: {}", annotation.url);
    // What the page put on the button that is not for an agent to read is not in the excerpt: a handler and an attribute that is named like a key.
    for hidden in ["onclick", "steal()", "data-token", "abc123"] {
        assert!(!annotation.html.contains(hidden), "{hidden} is in {}", annotation.html);
    }
    assert!(annotation.html.contains("Buy now") && annotation.html.contains("class=\"cta primary\"") && annotation.html.contains("title=\"Buy the plan\""), "{}", annotation.html);
    assert_eq!((outline.label.as_str(), outline.rect, outline.radius, outline.node), ("button#buy.cta.primary", annotation.rect, 8.0, 7));
    window.link.close();
    served.join().expect("the view ended with the window");
}

#[cfg(unix)]
#[test]
fn a_point_with_nothing_at_it_and_an_element_that_went_away_are_misses_in_words_and_the_view_goes_on() {
    let gone: Arc<std::sync::atomic::AtomicBool> = Arc::default();
    let host = host_of(page_with_a_button(gone.clone(), Arc::default()));
    let (window, served) = open(&host, (900, 640));
    window.link.send(&Cmd::AnnotateAt { x: 700.0, y: 70.0 }).expect("sent");
    let text = next_of(&window, |header| match header {
        Header::AnnotateMiss { text } => Some(text),
        _ => None,
    });
    assert_eq!(text, "There is no element at that point");
    // The node is taken away between the call that found it and the call that measures it: no annotation, no panic, and the person is told.
    gone.store(true, std::sync::atomic::Ordering::SeqCst);
    window.link.send(&Cmd::AnnotateAt { x: 60.0, y: 70.0 }).expect("sent");
    let text = next_of(&window, |header| match header {
        Header::AnnotateMiss { text } => Some(text),
        _ => None,
    });
    assert_eq!(text, "The element went away before it could be read");
    // The page is back, and the next pick is read as the first was.
    gone.store(false, std::sync::atomic::Ordering::SeqCst);
    window.link.send(&Cmd::AnnotateAt { x: 60.0, y: 70.0 }).expect("sent");
    assert_eq!(picked(&window).0.element, "button#buy.cta.primary");
    window.link.close();
    served.join().expect("the view ended with the window");
}

#[cfg(unix)]
#[test]
fn the_pointer_over_an_element_is_its_outline_and_the_boxes_are_asked_again_by_the_numbers_the_browser_gave() {
    let gone: Arc<std::sync::atomic::AtomicBool> = Arc::default();
    let calls: Calls = Arc::default();
    let host = host_of(page_with_a_button(gone.clone(), calls.clone()));
    let (window, served) = open(&host, (900, 640));
    window.link.send(&Cmd::AnnotateHover { x: 60.0, y: 70.0 }).expect("sent");
    let outline = next_of(&window, |header| match header {
        Header::AnnotateHover { outline } => Some(outline),
        _ => None,
    });
    let outline = outline.expect("an outline for the button");
    assert_eq!((outline.label.as_str(), outline.node, outline.radius), ("button#buy.cta.primary", 7, 8.0));
    // Nothing under the pointer is no outline.
    window.link.send(&Cmd::AnnotateHover { x: 700.0, y: 70.0 }).expect("sent");
    let none = next_of(&window, |header| match header {
        Header::AnnotateHover { outline } => Some(outline),
        _ => None,
    });
    assert_eq!(none, None);
    // The boxes of what was picked are asked again after the page moved: a node that is gone is none, the others are as they stand.
    window.link.send(&Cmd::AnnotateBoxes { nodes: vec![7] }).expect("sent");
    let rects = next_of(&window, |header| match header {
        Header::AnnotateBoxes { rects } => Some(rects),
        _ => None,
    });
    assert_eq!(rects, [Some(annotate::Rect { x: 24.0, y: 24.0, width: 240.0, height: 180.0 })]);
    gone.store(true, std::sync::atomic::Ordering::SeqCst);
    window.link.send(&Cmd::AnnotateBoxes { nodes: vec![7, 8] }).expect("sent");
    let rects = next_of(&window, |header| match header {
        Header::AnnotateBoxes { rects } => Some(rects),
        _ => None,
    });
    assert_eq!(rects, [None, None]);
    // However many are asked for, no more than the most that go along with a message are looked at.
    window.link.send(&Cmd::AnnotateBoxes { nodes: (1..=500).collect() }).expect("sent");
    let rects = next_of(&window, |header| match header {
        Header::AnnotateBoxes { rects } => Some(rects),
        _ => None,
    });
    assert_eq!(rects.len(), annotate::MOST_PICKS);
    window.link.close();
    served.join().expect("the view ended with the window");
}

#[cfg(unix)]
#[test]
fn the_agent_cannot_pick_for_the_person_by_any_of_the_three_commands() {
    let calls: Calls = Arc::default();
    let host = host_of(page_with_a_button(Arc::default(), calls.clone()));
    for command in [Cmd::AnnotateAt { x: 60.0, y: 70.0 }, Cmd::AnnotateHover { x: 60.0, y: 70.0 }, Cmd::AnnotateBoxes { nodes: vec![7] }] {
        let refused = host.run_as_agent(command.clone()).expect_err("the agent's door refuses it");
        assert!(refused.contains("picked by the person"), "{refused}");
    }
    assert!(calls_of(&calls, "DOM.getNodeForLocation").is_empty() && calls_of(&calls, "DOM.getBoxModel").is_empty(), "the page was not asked");
}
