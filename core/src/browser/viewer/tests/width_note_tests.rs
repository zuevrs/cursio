//! The viewport that the note of an element picked on the agent's browser gives (`annotate_standing`): the host reads the size of the page's window from the page at the moment of the pick, so it is the
//! window that a width chosen in the panel made, however many reloads and late callbacks came between, and the window that a view was opened with when a view begins again. A page that is made by
//! the test, never a real one: its window is the size that it was last aimed at (the browser's own where none is), a reload leaves it as it is, and the callbacks of a reload that was asked for
//! before a new size come after that size, as a browser says them late. They are the page's own words and say nothing of a size.

#[cfg(unix)]
use super::annotate_tests::picked;
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use std::sync::atomic::{AtomicBool, Ordering};

/// A browser with one tab and a button whose page has the window that it was last aimed at: the browser's own, 1280 by 720, before any and where the aim was let go of. While `reloading` is set a
/// reload that was asked for is not over, and its callbacks are said after the next size that the page is aimed at.
#[cfg(unix)]
fn page_with_a_window_of_its_own(window: Arc<Mutex<(u32, u32)>>, reloading: Arc<AtomicBool>, calls: Calls) -> Arc<Cdp> {
    const OWN: (u32, u32) = (1280, 720);
    let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(move |asked| {
        let id = asked["id"].clone();
        let session = asked["sessionId"].clone();
        let ok = |result: Value| vec![json!({"id": id, "result": result})];
        // What a reload says as it goes: it began, it came to an address, it was loaded.
        let callbacks = || {
            vec![
                json!({"method": "Page.frameStartedLoading", "sessionId": session, "params": {"frameId": "F"}}),
                json!({"method": "Page.frameNavigated", "sessionId": session, "params": {"frame": {"id": "F", "url": "https://shop.example/pricing"}}}),
                json!({"method": "Page.loadEventFired", "sessionId": session, "params": {"timestamp": 1}}),
            ]
        };
        if asked["method"] == "Page.reload" {
            reloading.store(true, Ordering::SeqCst);
        }
        lock(&calls).push(asked.clone());
        match asked["method"].as_str() {
            Some("Target.getTargets") => ok(json!({"targetInfos": [{"targetId": "T1", "type": "page", "title": "Pricing - Shop", "url": "https://shop.example/pricing"}]})),
            Some("Target.attachToTarget") => ok(json!({"sessionId": "S1"})),
            Some("Emulation.setDeviceMetricsOverride") => {
                let side = |name: &str| asked["params"][name].as_u64().unwrap_or(0) as u32;
                *lock(&window) = (side("width"), side("height"));
                let mut said = ok(json!({}));
                if reloading.swap(false, Ordering::SeqCst) {
                    said.extend(callbacks());
                }
                said
            }
            Some("Emulation.clearDeviceMetricsOverride") => {
                *lock(&window) = OWN;
                ok(json!({}))
            }
            Some("Page.getLayoutMetrics") => {
                let (wide, tall) = *lock(&window);
                ok(json!({"cssVisualViewport": {"clientWidth": f64::from(wide), "clientHeight": f64::from(tall)}}))
            }
            Some("DOM.getNodeForLocation") => ok(json!({"backendNodeId": 7, "frameId": "F"})),
            Some("DOM.getBoxModel") => ok(json!({"model": {"border": [24, 24, 264, 24, 264, 204, 24, 204], "width": 240, "height": 180}})),
            Some("DOM.describeNode") => ok(json!({"node": {
                "nodeType": 1, "nodeName": "BUTTON", "localName": "button", "nodeValue": "", "backendNodeId": 7,
                "attributes": ["id", "buy"],
                "children": [{"nodeType": 3, "nodeName": "#text", "localName": "", "nodeValue": "Buy now"}], "childNodeCount": 1}})),
            Some("Accessibility.getPartialAXTree") => ok(json!({"nodes": [{"backendDOMNodeId": 7, "role": {"value": "button"}, "name": {"value": "Buy now"}}]})),
            Some("DOM.resolveNode") => ok(json!({"object": {"objectId": "obj-1"}})),
            Some("Runtime.callFunctionOn") if !asked["params"]["functionDeclaration"].as_str().is_some_and(|function| function.contains("chain")) => {
                ok(json!({"result": {"value": 8.0}}))
            }
            Some("Runtime.callFunctionOn") => ok(json!({"result": {"value": {
                "chain": [["main", "", ""], ["body", "", ""], ["html", "", ""]], "selector": "#buy", "radius": 8.0, "editable": false, "styles": []}}})),
            _ => ok(json!({})),
        }
    });
    cdp
}

/// The viewport that the note of an element says, for a pick at a point of the picture.
#[cfg(unix)]
fn viewport_of_a_pick(window: &Window) -> (u32, u32) {
    window.link.send(&Cmd::AnnotateAt { x: 60.0, y: 70.0 }).expect("sent");
    picked(window).0.viewport
}

#[cfg(unix)]
#[test]
fn the_viewport_of_a_picked_element_is_the_window_the_page_has_after_a_preset_a_typed_width_a_reload_with_late_callbacks_and_a_view_that_begins_again() {
    let page_window: Arc<Mutex<(u32, u32)>> = Arc::default();
    let reloading: Arc<AtomicBool> = Arc::default();
    let calls: Calls = Arc::default();
    let host = host_of(page_with_a_window_of_its_own(page_window.clone(), reloading.clone(), calls.clone()));
    let page_has = |size: (u32, u32)| wait_for("the page took the window it was aimed at", || *lock(&page_window) == size);

    // The view is opened at the size of the panel's place, and the note says it.
    let (window, served) = open(&host, (900, 640));
    page_has((900, 640));
    assert_eq!(viewport_of_a_pick(&window), (900, 640));

    // A phone's width is chosen: the panel asks for a window of it.
    window.link.send(&Cmd::ViewResize { width: 390, height: 700 }).expect("sent");
    page_has((390, 700));
    assert_eq!(viewport_of_a_pick(&window), (390, 700));

    // A reload is asked for, and before the page says it is loaded a typed width is chosen. The callbacks of the reload come after the new size.
    window.link.send(&Cmd::Reload).expect("sent");
    wait_for("the reload was asked for", || !calls_of(&calls, "Page.reload").is_empty());
    window.link.send(&Cmd::ViewResize { width: 500, height: 700 }).expect("sent");
    page_has((500, 700));
    wait_for("the callbacks of the reload came after the new size", || !reloading.load(Ordering::SeqCst));
    assert_eq!(viewport_of_a_pick(&window), (500, 700), "the late callbacks of the reload say nothing of a size");
    // A second reload, with nothing chosen after it: the window is the one it was.
    window.link.send(&Cmd::Reload).expect("sent");
    wait_for("the second reload was asked for", || calls_of(&calls, "Page.reload").len() == 2);
    assert_eq!(viewport_of_a_pick(&window), (500, 700));
    window.link.close();
    served.join().expect("the view ended with the window");

    // The view begins again, as a try again does: it is opened at the panel's own size, the typed width is asked for after it, and each note says the window the page has then.
    let (window, served) = open(&host, (900, 640));
    page_has((900, 640));
    assert_eq!(viewport_of_a_pick(&window), (900, 640));
    window.link.send(&Cmd::ViewResize { width: 500, height: 700 }).expect("sent");
    page_has((500, 700));
    assert_eq!(viewport_of_a_pick(&window), (500, 700));
    window.link.close();
    served.join().expect("the view ended with the window");
}
