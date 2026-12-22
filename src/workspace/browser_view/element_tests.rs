//! An element that was picked on a page (build14_element_chip) goes to the agent in front the way the other things of the browser go, with
//! one difference: a Thread takes it as a chip, and as a second chip for its picture, and not as a dozen lines in its field. These are the
//! window's side of that: the notices, the clipboard, the queue that carries it to the window's own task, and what a Terminal agent and
//! nobody are given (the words, as they always were).
use super::*;
use crate::chat::Event as Told;
use crate::chat_ui::ChatView;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit as kit;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use crate::testkit::steps::{clipboard as on_clipboard};

/// What the browser tells of the element, as the viewer words it.
const WORDS: &str = "Inspected element at (957, 421) on https://ya.ru/:\nElement: <textarea id=\"text\">\nSelector: html > body > textarea#text\nBounds: (24, 96) 120x36px";

fn element(picture: Option<ElementShot>) -> PickedElement {
    PickedElement { words: WORDS.to_string(), name: "textarea#text".to_string(), url: "https://ya.ru/".to_string(), picture }
}

/// A picture of an element in a folder of this run's own, as the browser keeps one.
fn shot(name: &str) -> ElementShot {
    let dir = crate::testkit::scratch::dir("element-chip");
    let path = dir.join(name);
    std::fs::write(&path, b"the pixels of the element").unwrap();
    ElementShot { path, size: (96, 32) }
}

/// One tab: a shell beside a pane that is an agent's. With `thread` the agent tells a conversation (a Thread, which takes pictures);
/// without, it is a program of an agent that has no conversation (a Terminal agent). Returns the pane of the agent.
fn one_tab(cx: &mut TestAppContext, base: PaneId, thread: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PaneId) {
    let (shell, agent) = (base + 1, base + 2);
    let (guard, handle, view) = kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[shell, agent], "one", window, cx);
        ws
    });
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&agent].terminal.clone();
        if thread {
            let told = [
                Told::Reset,
                Told::Hello { who: "Claude".into(), cwd: format!("/w/element-{agent}"), ready: true, session: Some(format!("element-chip-{agent}")) },
                Told::Takes { image: true },
            ];
            terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        } else {
            terminal.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        }
    });
    cx.run_until_parked();
    (guard, handle, view, agent)
}

fn deliver(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, picked: PickedElement) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.browser_deliver_element(picked, ELEMENT_ADDED, Some(window), cx))).unwrap();
}

fn foot(ws: &Workspace) -> Option<String> {
    ws.browser.said.as_ref().map(|(said, _)| said.clone())
}

fn note_of(ws: &Workspace, pane: PaneId) -> Option<String> {
    ws.panes[&pane].note.as_ref().map(|note| note.text.clone())
}

/// The program in the pane asks for bracketed paste, as the agents' own screens do when they start: what is put in is then one piece,
/// whatever lines it has (`Workspace::keeps_pastes`).
fn asks_for_bracketed_paste(cx: &mut TestAppContext, view: &Entity<Workspace>, pane: PaneId) {
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, _| Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), b"\x1b[?2004h"));
    });
}

#[gpui_kit::test]
fn an_area_cannot_follow_a_replaced_session_into_its_draft(cx: &mut TestAppContext) {
    let (_guard, handle, view, thread) = one_tab(cx, 7994, true);
    let picture = shot("shot-1700000000794.png");
    let recipient = cx.update(|cx| view.read(cx).area_recipient(view.read(cx).browser_deliver_targets(cx).first(), cx)).unwrap();
    let area = area::picked(picture.path, picture.size, "https://example.org/", "App", None, &[], Some(recipient));
    let original = area.text();
    cx.update(|cx| {
        let terminal = view.read(cx).panes[&thread].terminal.clone();
        let told = [
            Told::Reset,
            Told::Hello { who: "Claude".into(), cwd: "/w/replacement".into(), ready: true, session: Some("replacement".into()) },
            Told::Takes { image: true },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.browser_deliver(area, AREA_ADDED, Some(window), cx))).unwrap();
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(ws.browser_deliver_targets(cx).first().unwrap().0, thread);
        let chat = ws.panes[&thread].chat.as_ref().unwrap().read(cx);
        assert!(chat.attached().is_empty());
        assert_eq!(chat.draft(cx), "");
        assert_eq!(cx.read_from_clipboard().and_then(|item| item.text()), Some(original));
    });
}

#[gpui_kit::test]
fn the_selected_area_reaches_the_thread_as_pixels_with_the_page_width(cx: &mut TestAppContext) {
    let (_guard, handle, view, thread) = one_tab(cx, 7990, true);
    let picture = shot("shot-1700000000790.png");
    let viewed = Some(area::Viewed { size: (390, 692), narrowed_to: Some(390) });
    let recipient = cx.update(|cx| view.read(cx).area_recipient(view.read(cx).browser_deliver_targets(cx).first(), cx));
    let area = area::picked(picture.path.clone(), picture.size, "https://example.org/", "App", viewed, &[], recipient);
    assert_eq!(area.text(), area::report(&picture.path, picture.size, "https://example.org/", "App", viewed, &[]));
    ChatView::forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.browser_deliver(area, AREA_ADDED, Some(window), cx))).unwrap();
    cx.update(|cx| {
        let chat = view.read(cx).panes[&thread].chat.as_ref().unwrap().read(cx);
        let kept = chat.attached();
        assert_eq!(kept.len(), 2, "{kept:?}");
        let words = std::fs::read_to_string(&kept[0]).unwrap();
        let name = std::path::Path::new(&kept[1]).file_name().unwrap().to_string_lossy();
        assert!(words.contains("390") && words.contains(name.as_ref()) && !words.contains(&picture.path.display().to_string()));
        assert_eq!(std::fs::read(&kept[1]).unwrap(), std::fs::read(&picture.path).unwrap());
        assert_eq!(chat.draft(cx), "");
        assert!(ChatView::said_so().is_empty());
    });
}

#[gpui_kit::test]
fn a_picked_element_goes_to_the_thread_in_front_as_a_chip_and_a_chip_for_its_picture_and_nothing_is_written_or_said(cx: &mut TestAppContext) {
    let (_guard, handle, view, thread) = one_tab(cx, 7300, true);
    let picture = shot("shot-1700000000100.png");
    ChatView::forget_told();
    deliver(cx, handle, &view, element(Some(picture.clone())));
    cx.update(|cx| {
        let ws = view.read(cx);
        let chat = ws.panes[&thread].chat.as_ref().expect("a Thread").read(cx);
        assert_eq!(chat.draft(cx), "", "nothing is written in the field");
        let kept = chat.attached();
        assert_eq!(kept.len(), 2, "{kept:?}");
        assert!(crate::os_paths::with_slashes(&kept[0]).contains("cursio-context/element-") && kept[0].ends_with(".md"), "{kept:?}");
        assert!(crate::os_paths::with_slashes(&kept[1]).contains("cursio-context/shot-") && kept[1].ends_with(".png"), "{kept:?}");
        // The first chip holds the words of the element, all of them, and says which file its picture is.
        let words = std::fs::read_to_string(&kept[0]).unwrap();
        let picture_name = std::path::Path::new(&kept[1]).file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(words, format!("{WORDS}\nElement screenshot (96 x 32 px): {picture_name} (attached)\n"));
        // It was added, and nothing was sent: the foot and the line of the pane say what the other doors of the browser say.
        assert_eq!(foot(ws).as_deref(), Some("Added the element to the prompt (Claude)"));
        assert_eq!(note_of(ws, thread).as_deref(), Some("Added the element to the prompt (Claude) (copied to clipboard)"));
        assert_eq!(ws.browser.said_kind, Notice::Info);
        assert!(ChatView::said_so().is_empty(), "said: {:?}", ChatView::said_so());
    });
    // The clipboard has the words as they were before there were chips: whole, with the place where the browser keeps the picture.
    assert_eq!(on_clipboard(cx), Some(format!("{WORDS}\nElement screenshot (96 x 32 px): {}", picture.path.display())));
}

#[gpui_kit::test]
fn the_same_element_picked_again_does_not_come_twice(cx: &mut TestAppContext) {
    let (_guard, handle, view, thread) = one_tab(cx, 7310, true);
    deliver(cx, handle, &view, element(None));
    deliver(cx, handle, &view, element(None));
    cx.update(|cx| {
        let chat = view.read(cx).panes[&thread].chat.as_ref().expect("a Thread").read(cx);
        assert_eq!(chat.attached().len(), 1, "{:?}", chat.attached());
    });
}

#[gpui_kit::test]
fn a_thread_that_has_no_room_for_a_chip_says_so_and_the_words_stay_on_the_clipboard(cx: &mut TestAppContext) {
    let (_guard, handle, view, thread) = one_tab(cx, 7320, true);
    let dir = std::env::temp_dir().join(format!("cursio-element-full-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let files: Vec<PathBuf> = (0..8)
        .map(|n| {
            let path = dir.join(format!("held-{n}.txt"));
            std::fs::write(&path, format!("held {n}")).unwrap();
            path
        })
        .collect();
    let chat = cx.update(|cx| view.read(cx).panes[&thread].chat.clone().expect("a Thread"));
    cx.update(|cx| chat.update(cx, |chat, cx| chat.attach(&files, cx)));
    deliver(cx, handle, &view, element(None));
    cx.update(|cx| {
        let ws = view.read(cx);
        let chat = ws.panes[&thread].chat.as_ref().expect("a Thread").read(cx);
        assert_eq!(chat.attached().len(), 8, "no ninth file");
        // It was not added, and the foot does not say that it was: it is not an information but a trouble.
        let said = foot(ws).expect("the foot says something");
        assert_eq!(said, "No room for the element in the prompt (Claude)");
        assert_eq!(ws.browser.said_kind, Notice::Trouble);
        assert_eq!(note_of(ws, thread).as_deref(), Some("No room for the element in the prompt (Claude) (copied to clipboard)"));
    });
    assert_eq!(on_clipboard(cx).as_deref(), Some(WORDS));
    std::fs::remove_dir_all(&dir).ok();
}

#[gpui_kit::test]
fn a_terminal_agent_is_given_the_words_as_it_always_was_and_so_is_the_clipboard(cx: &mut TestAppContext) {
    let (_guard, handle, view, agent) = one_tab(cx, 7330, false);
    // The agent's screen keeps what is put in it in one piece: the lines of the words are not commands there (s6: a screen that does not is
    // not given them, `the_lines_of_a_page_are_not_typed_into_a_terminal_that_would_run_each_of_them`).
    asks_for_bracketed_paste(cx, &view, agent);
    let picture = shot("shot-1700000000101.png");
    deliver(cx, handle, &view, element(Some(picture.clone())));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.panes[&agent].chat.is_none(), "a program in a terminal has no field to put a chip in");
        let said = foot(ws).expect("the foot says something");
        assert!(said.starts_with("Added the element to the prompt (") && ws.browser.said_kind == Notice::Info, "{said}");
    });
    // What is pasted into the program is these words (`Handed::text`): the element's lines and, after them, where its picture is.
    let words = format!("{WORDS}\nElement screenshot (96 x 32 px): {}", picture.path.display());
    assert_eq!(on_clipboard(cx).as_deref(), Some(words.as_str()));
    assert_eq!(Handed::Element(element(Some(picture))).text(), words);
    assert_eq!(Handed::Words("console".to_string()).text(), "console");
}

#[gpui_kit::test]
fn the_lines_of_a_page_are_not_typed_into_a_terminal_that_would_run_each_of_them(cx: &mut TestAppContext) {
    // The program has not asked for bracketed paste (a shell, an agent that is still starting): what is put in it is typed, and each end of a
    // line is an Enter. The words of an element are the page's (its `id`, its text), and the person vouches for none of them.
    let (_guard, handle, view, agent) = one_tab(cx, 7335, false);
    deliver(cx, handle, &view, element(None));
    cx.update(|cx| {
        let ws = view.read(cx);
        let said = foot(ws).expect("the foot says something");
        assert_eq!(said, crate::ask::NOT_KEPT);
        assert_eq!(ws.browser.said_kind, Notice::Trouble, "it is a trouble and not a thing that was done");
        assert_eq!(note_of(ws, agent).as_deref(), Some(crate::ask::NOT_KEPT));
    });
    // The words are on the clipboard as before, for the person to paste where they choose.
    assert_eq!(on_clipboard(cx).as_deref(), Some(WORDS));
}

#[gpui_kit::test]
fn with_no_agent_open_the_element_is_on_the_clipboard_and_the_foot_says_where(cx: &mut TestAppContext) {
    let (_guard, handle, view) = kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[7341], "one", window, cx);
        ws
    });
    deliver(cx, handle, &view, element(None));
    cx.update(|cx| assert_eq!(foot(view.read(cx)).as_deref(), Some("No agent open: copied to clipboard (paste with \u{2318}V)")));
    assert_eq!(on_clipboard(cx).as_deref(), Some(WORDS));
}

#[gpui_kit::test]
fn the_window_that_has_no_hand_free_queues_the_element_for_its_own_task_and_that_task_makes_the_chip(cx: &mut TestAppContext) {
    let (_guard, handle, view, thread) = one_tab(cx, 7350, true);
    let (tx, mut queue) = futures::channel::mpsc::unbounded::<(Handed, String)>();
    cx.update(|cx| view.update(cx, |ws, _| ws.browser.deliver_tx = Some(tx)));
    // Cut out in the background, where there is no window: the element is put in the queue, and nothing else is done.
    cx.update(|cx| view.update(cx, |ws, cx| ws.browser_deliver_element(element(None), ELEMENT_ADDED, None, cx)));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(foot(ws).is_none(), "nothing is said until the window's own task has it");
        assert!(ws.panes[&thread].chat.as_ref().expect("a Thread").read(cx).attached().is_empty());
    });
    let (handed, notice) = queue.try_recv().expect("one element was queued");
    assert!(matches!(&handed, Handed::Element(queued) if queued == &element(None)), "it is the element that was queued, not its words");
    assert_eq!(notice, ELEMENT_ADDED);
    // What the window's own task does with it.
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.browser_deliver(handed, &notice, Some(window), cx))).unwrap();
    cx.update(|cx| {
        let chat = view.read(cx).panes[&thread].chat.as_ref().expect("a Thread").read(cx);
        assert_eq!(chat.attached().len(), 1);
        assert_eq!(chat.draft(cx), "");
    });
}

#[gpui_kit::test]
fn what_the_viewer_says_beside_the_words_of_a_pick_is_what_the_chip_is_named_by(cx: &mut TestAppContext) {
    let (out_stream, in_stream) = crate::os_socket::Stream::pair().expect("a socket pair");
    let _ = in_stream.set_nonblocking(true);
    let (out, _seen) = mpsc::channel();
    let (_guard, _handle, view) = kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.browser.conn = Conn::Live(Live { link: Arc::new(Link::new(out_stream)), out, queued: Arc::new(Mutex::new(VecDeque::new())), _reading: Task::ready(()) });
        ws
    });
    let (tx, mut queue) = futures::channel::mpsc::unbounded::<(Handed, String)>();
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.browser.deliver_tx = Some(tx);
            // No box and no picture of the page to cut it out of: the pick is handed over at once.
            let header = Header::Inspected { summary: WORDS.to_string(), rect: None, name: "textarea#text".to_string(), url: "https://ya.ru/".to_string() };
            ws.browser_event(Event::Header(header), cx);
        })
    });
    let (handed, notice) = queue.try_recv().expect("one element was queued");
    assert_eq!(notice, ELEMENT_ADDED);
    match handed {
        Handed::Element(picked) => {
            assert_eq!((picked.words.as_str(), picked.name.as_str(), picked.url.as_str()), (WORDS, "textarea#text", "https://ya.ru/"));
            assert!(picked.picture.is_none());
        }
        Handed::Area { .. } => panic!("a picked element became an area"),
        Handed::Words(words) => panic!("the words of the element went and not the element: {words}"),
    }
    drop(in_stream);
}
