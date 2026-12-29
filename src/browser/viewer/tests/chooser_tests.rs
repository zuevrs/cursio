//! A file chooser that a page opens (`t6` of `build97_p3_threads_browser_computers`): the person's own press in the panel gives the window
//! the system's picker and gives the page the files that it brings back; nothing else does. A click of the agent, a script of the page,
//! a chooser that the browser could not name an input for, and an answer that nobody asked for or that comes twice give nothing. The
//! browser is a pretend one that answers on a pair of pipes; no real browser and no real agent runs.

#[cfg(unix)]
use super::*;

/// A browser with one page that opens a file chooser when the left button of the mouse comes up in it, which is how a click of the
/// person goes, and when a key goes down in it, which is how the agent's `Enter` goes (and a key of the person's). The n-th chooser
/// names the n-th of `nodes` (the last for every one after that; `None` is a chooser that names no input), in the `mode` given.
/// Every call it is given is kept.
#[cfg(unix)]
fn page_with_a_chooser(calls: Calls, nodes: Vec<Option<i64>>, mode: &'static str) -> Arc<Cdp> {
    let opened = Arc::new(AtomicUsize::new(0));
    let (cdp, _thread) = crate::browser_protocol::tests::pretend_browser(move |asked| {
        lock(&calls).push(asked.clone());
        let id = asked["id"].clone();
        let session = asked["sessionId"].clone();
        let chooser = || {
            let mut params = json!({"mode": mode, "frameId": "F1"});
            if let Some(node) = nodes[opened.fetch_add(1, Ordering::SeqCst).min(nodes.len() - 1)] {
                params["backendNodeId"] = json!(node);
            }
            json!({"method": "Page.fileChooserOpened", "sessionId": session, "params": params})
        };
        match asked["method"].as_str() {
            Some("Target.getTargets") => vec![json!({"id": id, "result": {"targetInfos": [
                {"targetId": "T1", "type": "page", "title": "Pretend page", "url": "https://example.com/"}]}})],
            Some("Target.attachToTarget") => vec![json!({"id": id, "result": {"sessionId": "S1"}})],
            Some("Page.startScreencast") => vec![
                json!({"id": id, "result": {}}),
                json!({"method": "Page.screencastFrame", "sessionId": session,
                       "params": {"data": base64(&jpeg(160, 100)), "sessionId": 1, "metadata": {"deviceWidth": 640, "deviceHeight": 400}}}),
            ],
            Some("Input.dispatchMouseEvent") if asked["params"]["type"] == "mouseReleased" => vec![json!({"id": id, "result": {}}), chooser()],
            Some("Input.dispatchKeyEvent") if matches!(asked["params"]["type"].as_str(), Some("keyDown" | "rawKeyDown")) => {
                vec![json!({"id": id, "result": {}}), chooser()]
            }
            _ => vec![json!({"id": id, "result": {}})],
        }
    });
    cdp
}

#[cfg(unix)]
fn mouse(kind: &str) -> Cmd {
    Cmd::InputMouse { kind: kind.into(), x: 20.0, y: 30.0, button: "left".into(), buttons: 1, clicks: 1, modifiers: 0 }
}

/// A click of the person: the button goes down and comes up.
#[cfg(unix)]
fn click(window: &Window) {
    window.link.send(&mouse("pressed")).expect("send press");
    window.link.send(&mouse("released")).expect("send release");
}

/// Everything the view says to the window until `done` is satisfied by what it has said so far, or for five seconds.
#[cfg(unix)]
fn heard_until(window: &Window, done: impl Fn(&[Header]) -> bool) -> Vec<Header> {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(5));
    let mut heard = Vec::new();
    while Instant::now() < until && !done(&heard) {
        if let Ok(message) = window.messages.recv_timeout(Duration::from_millis(100)) {
            heard.push(message.header);
        }
    }
    heard
}

#[cfg(unix)]
fn offers(heard: &[Header]) -> Vec<(i64, bool)> {
    heard.iter().filter_map(|header| if let Header::FileChooser { node, multiple } = header { Some((*node, *multiple)) } else { None }).collect()
}

#[cfg(unix)]
fn refusals(heard: &[Header]) -> Vec<String> {
    heard.iter().filter_map(|header| if let Header::Said { ok: false, text } = header { Some(text.clone()) } else { None }).collect()
}

#[cfg(unix)]
fn scratch(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("cursio-viewer-chooser-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

#[cfg(unix)]
fn put(folder: &std::path::Path, name: &str) -> String {
    let at = folder.join(name);
    std::fs::write(&at, b"words").expect("a file");
    at.to_string_lossy().into_owned()
}

/// A window that shows the page and has had its first picture.
#[cfg(unix)]
fn shown(calls: &Calls, nodes: Vec<Option<i64>>, mode: &'static str) -> (Arc<Host>, Window, std::thread::JoinHandle<()>) {
    let host = host_of(page_with_a_chooser(calls.clone(), nodes, mode));
    let (window, served) = open(&host, (640, 400));
    let _ = next_frame(&window);
    (host, window, served)
}

#[cfg(unix)]
#[test]
fn a_press_of_the_person_that_opens_a_file_chooser_gives_the_window_its_picker_and_the_page_the_files_that_it_brings_back() {
    let folder = scratch("person");
    let files = vec![put(&folder, "report.pdf"), put(&folder, "\u{43e}\u{442}\u{447}\u{451}\u{442} \u{437}\u{430} 1 \u{43a}\u{432}\u{430}\u{440}\u{442}\u{430}\u{43b}.txt"), put(&folder, "two  spaces (1).md")];
    let calls: Calls = Arc::default();
    let (_host, window, served) = shown(&calls, vec![Some(77)], "selectMultiple");
    click(&window);
    let heard = heard_until(&window, |heard| !offers(heard).is_empty());
    assert_eq!(offers(&heard), vec![(77, true)], "the window is asked, and told that more than one file may be chosen: {heard:?}");
    assert!(refusals(&heard).is_empty(), "nothing is said of a dismissed chooser: {heard:?}");
    assert!(calls_of(&calls, "Page.handleFileChooser").is_empty(), "the chooser is not dismissed, the person is answering it");
    window.link.send(&Cmd::SetFiles { node: 77, paths: files.clone() }).expect("send the files");
    wait_for("the page was given the files", || !calls_of(&calls, "DOM.setFileInputFiles").is_empty());
    let given = calls_of(&calls, "DOM.setFileInputFiles");
    assert_eq!(given.len(), 1, "{given:?}");
    assert_eq!(given[0]["params"]["backendNodeId"], 77, "the input that the page opened the chooser for");
    assert_eq!(given[0]["params"]["files"], json!(files), "every file, in the order chosen, with its name as it is");
    assert_eq!(given[0]["sessionId"], "S1", "on the page that opened the chooser");
    window.link.close();
    served.join().expect("over");
    let _ = std::fs::remove_dir_all(&folder);
}

#[cfg(unix)]
#[test]
fn a_picker_that_was_cancelled_gives_the_page_no_files_and_a_chooser_for_one_file_says_so() {
    let calls: Calls = Arc::default();
    let (_host, window, served) = shown(&calls, vec![Some(5)], "selectSingle");
    click(&window);
    let heard = heard_until(&window, |heard| !offers(heard).is_empty());
    assert_eq!(offers(&heard), vec![(5, false)], "one file may be chosen: {heard:?}");
    window.link.send(&Cmd::SetFiles { node: 5, paths: Vec::new() }).expect("send the end");
    wait_for("the page was told that nothing was chosen", || !calls_of(&calls, "DOM.setFileInputFiles").is_empty());
    let given = calls_of(&calls, "DOM.setFileInputFiles");
    assert_eq!(given[0]["params"]["files"], json!([]), "cancelled is an empty choice");
    assert_eq!(given[0]["params"]["backendNodeId"], 5);
    window.link.close();
    served.join().expect("over");
}

#[cfg(unix)]
#[test]
fn a_chooser_that_the_agent_opened_is_dismissed_and_never_shown_to_the_person() {
    let calls: Calls = Arc::default();
    let (host, window, served) = shown(&calls, vec![Some(77)], "selectMultiple");
    // The agent presses Enter and the page opens a chooser for it: no press of a person is behind it.
    host.run_as_agent(Cmd::Press { key: "Enter".into() }).expect("the agent presses a key");
    let heard = heard_until(&window, |heard| !refusals(heard).is_empty());
    assert!(refusals(&heard).iter().any(|said| said.contains("file chooser was dismissed")), "{heard:?}");
    assert!(offers(&heard).is_empty(), "no picker is offered: {heard:?}");
    assert!(!calls_of(&calls, "Page.handleFileChooser").is_empty(), "it is dismissed, as it always was");
    // Whatever a window sends for it is refused, and nothing reaches the page.
    window.link.send(&Cmd::SetFiles { node: 77, paths: vec!["/etc/hosts".to_string()] }).expect("send the files");
    let later = heard_until(&window, |heard| refusals(heard).iter().any(|said| said.contains("not waiting")));
    assert!(refusals(&later).iter().any(|said| said.contains("not waiting")), "{later:?}");
    assert!(calls_of(&calls, "DOM.setFileInputFiles").is_empty(), "no file of the person's went to a page");
    window.link.close();
    served.join().expect("over");
}

#[cfg(unix)]
#[test]
fn a_press_of_the_person_that_the_agent_acted_after_does_not_make_what_the_agent_opened_the_persons() {
    let calls: Calls = Arc::default();
    let (host, window, served) = shown(&calls, vec![Some(77)], "selectMultiple");
    // The button goes down (a chooser opens on its coming up, which does not happen here), and then the agent presses Enter.
    window.link.send(&mouse("pressed")).expect("send press");
    wait_for("the press reached the page", || !calls_of(&calls, "Input.dispatchMouseEvent").is_empty());
    host.run_as_agent(Cmd::Press { key: "Enter".into() }).expect("the agent presses a key");
    let heard = heard_until(&window, |heard| !refusals(heard).is_empty());
    assert!(refusals(&heard).iter().any(|said| said.contains("file chooser was dismissed")), "{heard:?}");
    assert!(offers(&heard).is_empty(), "the agent came last: {heard:?}");
    assert!(calls_of(&calls, "DOM.setFileInputFiles").is_empty());
    window.link.close();
    served.join().expect("over");
}

#[cfg(unix)]
#[test]
fn a_chooser_that_names_no_input_cannot_be_answered_and_is_dismissed_even_after_a_press() {
    let calls: Calls = Arc::default();
    let (_host, window, served) = shown(&calls, vec![None], "selectSingle");
    click(&window);
    let heard = heard_until(&window, |heard| !refusals(heard).is_empty());
    assert!(refusals(&heard).iter().any(|said| said.contains("file chooser was dismissed")), "{heard:?}");
    assert!(offers(&heard).is_empty(), "{heard:?}");
    window.link.close();
    served.join().expect("over");
}

#[cfg(unix)]
#[test]
fn an_answer_that_nobody_asked_for_or_that_comes_twice_or_names_what_is_not_a_file_gives_the_page_nothing() {
    let folder = scratch("answers");
    let real = put(&folder, "real.txt");
    let gone = put(&folder, "gone.txt");
    let inner = folder.join("pictures");
    std::fs::create_dir_all(&inner).expect("a folder");
    let inner = inner.to_string_lossy().into_owned();
    let calls: Calls = Arc::default();
    let (_host, window, served) = shown(&calls, vec![Some(77)], "selectMultiple");
    // Before any chooser was shown there is nothing to answer.
    window.link.send(&Cmd::SetFiles { node: 77, paths: vec![real.clone()] }).expect("send");
    let heard = heard_until(&window, |heard| !refusals(heard).is_empty());
    assert!(refusals(&heard).iter().any(|said| said.contains("not waiting")), "{heard:?}");
    // A chooser is shown and answered with a folder among the files: nothing goes to the page, and the chooser is spent.
    click(&window);
    let heard = heard_until(&window, |heard| !offers(heard).is_empty());
    assert_eq!(offers(&heard), vec![(77, true)]);
    window.link.send(&Cmd::SetFiles { node: 77, paths: vec![real.clone(), inner] }).expect("send");
    let heard = heard_until(&window, |heard| !refusals(heard).is_empty());
    assert!(refusals(&heard).iter().any(|said| said == "pictures is a folder, not a file"), "{heard:?}");
    window.link.send(&Cmd::SetFiles { node: 77, paths: vec![real.clone()] }).expect("send again");
    let heard = heard_until(&window, |heard| !refusals(heard).is_empty());
    assert!(refusals(&heard).iter().any(|said| said.contains("not waiting")), "an answer comes once: {heard:?}");
    // A file that went while the picker was open.
    click(&window);
    let heard = heard_until(&window, |heard| !offers(heard).is_empty());
    assert_eq!(offers(&heard), vec![(77, true)]);
    std::fs::remove_file(&gone).expect("removed");
    window.link.send(&Cmd::SetFiles { node: 77, paths: vec![gone] }).expect("send");
    let heard = heard_until(&window, |heard| !refusals(heard).is_empty());
    assert!(refusals(&heard).iter().any(|said| said == "gone.txt is not there any more"), "{heard:?}");
    assert!(calls_of(&calls, "DOM.setFileInputFiles").is_empty(), "nothing of it went to the page");
    // And a good answer to a chooser that is shown does.
    click(&window);
    let heard = heard_until(&window, |heard| !offers(heard).is_empty());
    assert_eq!(offers(&heard), vec![(77, true)]);
    window.link.send(&Cmd::SetFiles { node: 77, paths: vec![real.clone()] }).expect("send");
    wait_for("the page was given the file", || !calls_of(&calls, "DOM.setFileInputFiles").is_empty());
    assert_eq!(calls_of(&calls, "DOM.setFileInputFiles").len(), 1);
    window.link.close();
    served.join().expect("over");
    let _ = std::fs::remove_dir_all(&folder);
}

#[cfg(unix)]
#[test]
fn two_choosers_that_wait_together_are_each_answered_for_its_own_input_in_any_order() {
    let folder = scratch("two");
    let (one, two) = (put(&folder, "one.txt"), put(&folder, "two.txt"));
    let calls: Calls = Arc::default();
    let (_host, window, served) = shown(&calls, vec![Some(10), Some(11)], "selectMultiple");
    click(&window);
    click(&window);
    let heard = heard_until(&window, |heard| offers(heard).len() >= 2);
    assert_eq!(offers(&heard), vec![(10, true), (11, true)], "the page asked twice, for two inputs: {heard:?}");
    window.link.send(&Cmd::SetFiles { node: 11, paths: vec![two.clone()] }).expect("send");
    window.link.send(&Cmd::SetFiles { node: 10, paths: vec![one.clone()] }).expect("send");
    wait_for("both answers", || calls_of(&calls, "DOM.setFileInputFiles").len() >= 2);
    let given = calls_of(&calls, "DOM.setFileInputFiles");
    assert_eq!((given[0]["params"]["backendNodeId"].clone(), given[0]["params"]["files"].clone()), (json!(11), json!([two])));
    assert_eq!((given[1]["params"]["backendNodeId"].clone(), given[1]["params"]["files"].clone()), (json!(10), json!([one])));
    window.link.close();
    served.join().expect("over");
    let _ = std::fs::remove_dir_all(&folder);
}

#[cfg(unix)]
#[test]
fn a_key_of_the_person_that_opens_a_file_chooser_is_the_persons_too() {
    let calls: Calls = Arc::default();
    let (_host, window, served) = shown(&calls, vec![Some(3)], "selectSingle");
    let enter = Cmd::InputKey {
        kind: "keyDown".into(),
        key: "Enter".into(),
        code: "Enter".into(),
        vk: 13,
        text: Some("\r".into()),
        modifiers: 0,
        commands: Vec::new(),
        repeat: false,
    };
    window.link.send(&enter).expect("send the key");
    let heard = heard_until(&window, |heard| !offers(heard).is_empty());
    assert_eq!(offers(&heard), vec![(3, false)], "{heard:?}");
    window.link.close();
    served.join().expect("over");
}

#[cfg(unix)]
#[test]
fn files_cannot_be_handed_to_a_page_by_a_command_of_the_agent() {
    let folder = scratch("agent");
    let real = put(&folder, "secret.txt");
    let calls: Calls = Arc::default();
    let (host, window, served) = shown(&calls, vec![Some(77)], "selectMultiple");
    // Even with a chooser that the person's press opened and a window that was shown it, a command is not a window: it is refused.
    click(&window);
    let heard = heard_until(&window, |heard| !offers(heard).is_empty());
    assert_eq!(offers(&heard), vec![(77, true)]);
    let command = Cmd::SetFiles { node: 77, paths: vec![real] };
    assert!(host.run_as_agent(command.clone()).is_err(), "the agent's door refuses it");
    assert!(host.run_unchecked(command.clone()).is_err(), "and so does the command that has no view");
    assert!(host.run_from_at(None, command, Instant::now()).is_err(), "and the one that names none");
    assert!(calls_of(&calls, "DOM.setFileInputFiles").is_empty(), "nothing reached the page");
    window.link.close();
    served.join().expect("over");
    let _ = std::fs::remove_dir_all(&folder);
}
