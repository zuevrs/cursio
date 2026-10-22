//! An element that was picked with the browser's Inspect button goes into a Thread's field as a chip (build14_element_chip), and not as a
//! dozen lines of words: the words are the file that goes along with the message, the field keeps what the person wrote, and nothing is
//! said to the agent until Send is pressed. The picture that was cut of the element is a chip of its own, where the agent takes pictures.
use super::*;
use crate::chat::Input;

/// The smallest picture there is: a 1 x 1 PNG, for the picture of an element.
const TINY_PNG: [u8; 67] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06,
    0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D,
    0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// What the browser tells of the element `tag` with the id `id`, as the viewer words it, and the parts that name its chip.
fn picked(tag: &str, id: &str, picture: Option<ElementShot>) -> PickedElement {
    let words = format!(
        "Inspected element at (957, 421) on https://ya.ru/:\nElement: <{tag} id=\"{id}\">\nSelector: html > body > {tag}#{id}\nBounds: (24, 96) 120x36px\nStyles: display: block; color: rgb(0, 0, 0)\nHTML:\n<{tag} id=\"{id}\"></{tag}>"
    );
    PickedElement { words, name: format!("{tag}#{id}"), url: "https://ya.ru/".to_string(), picture }
}

/// A picture of an element as the browser keeps it: a file of its own, named for the moment.
fn browser_shot(dir: &Path, millis: u64) -> ElementShot {
    let path = dir.join(format!("shot-{millis}.png"));
    std::fs::write(&path, TINY_PNG).unwrap();
    ElementShot { path, size: (96, 32) }
}

/// What the chat's pills say of the files that go along with the message now: their kind and their name, a file that is no pill by its path.
fn chips(view: &ChatView) -> Vec<String> {
    view.files.iter().map(|file| file.pill.as_ref().map_or_else(|| file.path.clone(), |pill| format!("{}: {}", pill.kind.title(), pill.label))).collect()
}

#[gpui_kit::test]
fn an_element_picked_in_the_browser_is_one_chip_that_holds_all_its_words_and_the_field_keeps_its_own(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let element = picked("textarea", "text", None);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("what is this", window, cx)));
        assert!(view.update(cx, |view, cx| view.add_element(&element, window, cx)), "the element is in the field");
        // The field says what it said: the dozen lines are not in it, and not one of them is said to the agent.
        assert_eq!(view.read(cx).draft(cx), "what is this");
        assert!(said_so().is_empty(), "said: {:?}", said_so());
        // One chip, called what a person calls the element and the page it is on, and a kind.
        let field = view.read(cx);
        assert_eq!(chips(field), ["Element: textarea#text - ya.ru"]);
        let pill = field.files[0].pill.clone().expect("a chip");
        assert_eq!(pill.kind, context::Kind::Element);
        // Its file is the words, all of them, as they were before the chip.
        let path = field.files[0].path.clone();
        assert!(path.contains("cursio-context/element-") && path.ends_with(".md"), "{path}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("{}\n", element.words));
        assert_eq!(field.files[0].lines, Some(7), "the badge says how much goes along");
        // Rested on, the chip says what it holds (the first lines), not where its file is, and not the part that is the page's own HTML.
        let tip = pill.tip.expect("a tip");
        assert!(tip.starts_with("Inspected element at (957, 421) on https://ya.ru/:\nElement: <textarea id=\"text\">\nSelector: html > body > textarea#text\nBounds: (24, 96) 120x36px"), "{tip}");
        assert!(!tip.contains("cursio-context") && !tip.contains("HTML:"), "{tip}");
        // The chip is drawn as the cards of the mentions are, with its way to take it back.
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        let drawn = crate::probe::all();
        assert!(drawn.contains("chat-context-0:"), "the chip is drawn:\n{drawn}");
        assert!(!drawn.contains("chat-file-0:"), "an element is not a file:\n{drawn}");
        // Only Send says it: the person's words, and the file of the element along with them.
        view.update(cx, |view, cx| view.send(window, cx));
        match said_so().as_slice() {
            [Input::Say { text, files }] => {
                assert_eq!(text, "what is this");
                assert_eq!(files, &vec![path.clone()]);
            }
            other => panic!("one message was said: {other:?}"),
        }
        assert!(view.read(cx).files.is_empty() && view.read(cx).draft(cx).is_empty(), "what went is not in the field any more");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_same_element_picked_twice_is_one_chip_and_another_element_is_another(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (first, other) = (picked("textarea", "text", None), picked("button", "save", None));
    cx.update_window(handle, |_, window, cx| {
        assert!(view.update(cx, |view, cx| view.add_element(&first, window, cx)));
        assert!(view.update(cx, |view, cx| view.add_element(&first, window, cx)), "again: it is in the field");
        assert_eq!(chips(view.read(cx)), ["Element: textarea#text - ya.ru"], "the file is named by what it holds, so it is one");
        assert!(view.update(cx, |view, cx| view.add_element(&other, window, cx)));
        assert_eq!(chips(view.read(cx)), ["Element: textarea#text - ya.ru", "Element: button#save - ya.ru"]);
        assert_ne!(view.read(cx).files[0].path, view.read(cx).files[1].path);
        // A chip is taken back by its own button, as a mention's is.
        view.update(cx, |view, cx| view.detach(0, cx));
        assert_eq!(chips(view.read(cx)), ["Element: button#save - ya.ru"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_element_with_its_picture_is_two_chips_and_its_words_call_the_picture_by_the_name_of_its_file(cx: &mut TestAppContext) {
    let dir = a_project("element-picture");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let element = picked("button", "save", Some(browser_shot(&dir, 1_700_000_000_000)));
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("is this the one", window, cx)));
        assert!(view.update(cx, |view, cx| view.add_element(&element, window, cx)));
        let field = view.read(cx);
        // The element first, and its picture after it: a card of a file, kept beside the words of the element.
        assert_eq!(field.files.len(), 2, "{:?}", chips(field));
        assert_eq!(chips(field)[0], "Element: button#save - ya.ru");
        assert!(field.files[1].pill.is_none(), "the picture is a file");
        let (words_path, picture_path) = (field.files[0].path.clone(), field.files[1].path.clone());
        let picture_name = Path::new(&picture_path).file_name().unwrap().to_string_lossy().into_owned();
        assert!(picture_path.contains("cursio-context/shot-") && picture_name.ends_with(".png"), "{picture_path}");
        assert_eq!(std::fs::read(&picture_path).unwrap(), TINY_PNG, "a copy of the picture, as it was cut");
        // The words name the picture by its file, so that the agent can tell the two apart, and not by the place the browser keeps it.
        let words = std::fs::read_to_string(&words_path).unwrap();
        assert!(words.contains(&format!("\nElement screenshot (96 x 32 px): {picture_name} (attached)\n")), "{words}");
        assert!(!words.contains(&dir.to_string_lossy().into_owned()), "{words}");
        assert!(words.starts_with(&element.words), "all the words of the element come first: {words}");
        // The same element picked again (a picture of its own file, the same pixels) is not added again, with its picture or without.
        let again = picked("button", "save", Some(browser_shot(&dir, 1_700_000_000_777)));
        assert!(view.update(cx, |view, cx| view.add_element(&again, window, cx)));
        assert_eq!(view.read(cx).files.len(), 2, "{:?}", chips(view.read(cx)));
        assert!(said_so().is_empty(), "said: {:?}", said_so());
        // Send says both: the element's words and its picture.
        view.update(cx, |view, cx| view.send(window, cx));
        match said_so().as_slice() {
            [Input::Say { text, files }] => {
                assert_eq!(text, "is this the one");
                assert_eq!(files, &vec![words_path.clone(), picture_path.clone()]);
            }
            other => panic!("one message was said: {other:?}"),
        }
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn an_agent_that_takes_no_pictures_is_given_the_element_and_the_place_of_its_picture_in_the_words(cx: &mut TestAppContext) {
    let dir = a_project("element-no-pictures");
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Takes { image: false }]);
    let shot = browser_shot(&dir, 1_700_000_000_001);
    let element = picked("button", "save", Some(shot.clone()));
    cx.update_window(handle, |_, window, cx| {
        assert!(view.update(cx, |view, cx| view.add_element(&element, window, cx)));
        let field = view.read(cx);
        assert_eq!(chips(field), ["Element: button#save - ya.ru"], "the picture is not a chip for an agent that takes none");
        assert!(field.path_offers.is_empty(), "and it is not offered as a path: the words say where it is");
        let words = std::fs::read_to_string(&field.files[0].path).unwrap();
        assert_eq!(words, format!("{}\n", element.text()), "the words are what they were before there were chips");
        assert!(words.contains(&format!("Element screenshot (96 x 32 px): {}", shot.path.display())), "{words}");
        assert!(!words.contains("(attached)"), "{words}");
    })
    .unwrap();
    cx.update(|cx| assert!(notes(&terminal, cx).is_empty(), "nothing was refused: {:?}", notes(&terminal, cx)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn a_message_that_holds_all_the_files_it_takes_says_so_and_a_picture_does_not_take_the_place_of_the_element(cx: &mut TestAppContext) {
    let dir = a_project("element-full");
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let files: Vec<PathBuf> = (0..MOST_FILES).map(|n| a_file(&format!("element-full-{n}.txt"))).collect();
    let element = picked("button", "save", Some(browser_shot(&dir, 1_700_000_000_002)));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.attach(&files, cx));
        assert_eq!(view.read(cx).files.len(), MOST_FILES);
        // No room: it is not added, and the Thread says how many files are the most (as it does for a mention), and the window is told.
        assert!(!view.update(cx, |view, cx| view.add_element(&element, window, cx)));
        assert_eq!(view.read(cx).files.len(), MOST_FILES);
        assert_eq!(notes(&terminal, cx), ["The element: 8 files are the most that go along with a message"]);
        // One place left: the element has it, and its picture does not (it needs two), so the words say where the picture is.
        view.update(cx, |view, cx| view.detach(MOST_FILES - 1, cx));
        assert!(view.update(cx, |view, cx| view.add_element(&element, window, cx)));
        let field = view.read(cx);
        assert_eq!(field.files.len(), MOST_FILES);
        assert_eq!(chips(field).last().map(String::as_str), Some("Element: button#save - ya.ru"));
        let words = std::fs::read_to_string(&field.files[MOST_FILES - 1].path).unwrap();
        assert!(words.contains(&format!("Element screenshot (96 x 32 px): {}", dir.join("shot-1700000000002.png").display())), "{words}");
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_same_element_again_takes_no_place_when_the_message_has_one_left(cx: &mut TestAppContext) {
    let dir = a_project("element-again-full");
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![Event::Takes { image: true }]);
    let others: Vec<PathBuf> = (0..MOST_FILES - 3).map(|n| a_file(&format!("element-again-{n}.txt"))).collect();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.attach(&others, cx));
        let element = picked("button", "save", Some(browser_shot(&dir, 1_700_000_000_004)));
        assert!(view.update(cx, |view, cx| view.add_element(&element, window, cx)));
        // The other files, the element and its picture are all but one of the places: a NEW pick would not find the two that it needs.
        assert_eq!(view.read(cx).files.len(), MOST_FILES - 1);
        let before = view.read(cx).attached();
        // The same element with the same pixels is what is there already, and it is still the element and its picture, never the words that
        // say where the picture is (that would be a second file, and the last place).
        let again = picked("button", "save", Some(browser_shot(&dir, 1_700_000_000_005)));
        assert!(view.update(cx, |view, cx| view.add_element(&again, window, cx)));
        assert_eq!(view.read(cx).attached(), before, "{:?}", chips(view.read(cx)));
    })
    .unwrap();
    cx.update(|cx| assert!(notes(&terminal, cx).is_empty(), "nothing was refused: {:?}", notes(&terminal, cx)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn where_the_box_that_edits_an_earlier_message_is_open_the_element_goes_into_it_as_words_and_there_is_no_chip(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    let dir = a_project("element-edit");
    let element = picked("textarea", "text", Some(browser_shot(&dir, 1_700_000_000_003)));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-3");
        assert_eq!(the_edit_of(&view, cx).map(|(ix, words, _)| (ix, words)), Some((3, "second".to_string())));
        assert!(view.update(cx, |view, cx| view.add_element(&element, window, cx)), "it is in the box");
        let (_, words, _) = the_edit_of(&view, cx).expect("the box is open");
        assert!(words.starts_with("second\n\nInspected element at (957, 421) on https://ya.ru/:\nElement: <textarea id=\"text\">"), "{words}");
        assert!(words.contains("Selector: html > body > textarea#text") && words.contains(&format!("Element screenshot (96 x 32 px): {}", dir.join("shot-1700000000003.png").display())), "{words}");
        assert!(view.read(cx).files.is_empty(), "the box has the words of one message and no chips of its own: {:?}", chips(view.read(cx)));
        // What the door `add_context` is given goes the same way.
        let snapshot = context::Snapshot { kind: context::Kind::Element, label: "div".into(), text: "Selector: div".into() };
        assert!(view.update(cx, |view, cx| view.add_context(snapshot, window, cx)));
        assert!(the_edit_of(&view, cx).is_some_and(|(_, words, _)| words.ends_with("Selector: div")));
        assert!(view.read(cx).files.is_empty());
    })
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn the_door_for_what_was_read_puts_it_among_the_files_under_the_label_it_is_given(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let snapshot = context::Snapshot { kind: context::Kind::Element, label: "dialog.modal".into(), text: "Selector: dialog.modal\n".into() };
        assert!(view.update(cx, |view, cx| view.add_context(snapshot, window, cx)));
        assert_eq!(chips(view.read(cx)), ["Element: dialog.modal"]);
        assert_eq!(view.read(cx).draft(cx), "", "nothing is written in the field");
        assert_eq!(view.read(cx).files[0].pill.as_ref().and_then(|pill| pill.tip.clone()), Some("Selector: dialog.modal".to_string()));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chip_of_an_element_is_kept_in_the_draft_and_comes_back_as_a_chip_of_its_kind(cx: &mut TestAppContext) {
    let _drafts = crate::scrollsave::use_test_draft_dir("element-chip-restart");
    let session = format!("s-element-chip-{}", std::process::id());
    let (_guard, handle, terminal, view) =
        chat_window(cx, true, vec![Event::Hello { who: "Claude".into(), cwd: "/w-element-chip".into(), ready: true, session: Some(session) }]);
    let element = picked("textarea", "text", None);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_element(&element, window, cx))).unwrap();
    let path = cx.update(|cx| view.read(cx).files[0].path.clone());
    // A Thread that is opened again over the same conversation (the window was closed, or the app began again) has the chip in its field.
    let theme = Theme::new(Appearance::Dark);
    let again = cx.update_window(handle, |_, window, cx| cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx))).unwrap();
    cx.update(|cx| {
        let field = again.read(cx);
        assert_eq!(field.attached(), vec![path.clone()], "the file is where it was");
        assert_eq!(context::kind_of_file(&path, &context_dir()), Some(context::Kind::Element), "and is known for the words of an element");
        // As for a mention, what is made again from the file says its kind, and not the name that the browser gave (the draft keeps files).
        assert!(field.files[0].pill.is_none());
    });
}
