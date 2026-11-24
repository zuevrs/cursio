//! Settings, Terminal, Terminal font, `Font style` (`font.style`, b3494): a list of the faces that the family has, with the words that say the weight row decides first. A choice
//! picks the face by its name, and the choice of the first words takes the key out again; what the file names that the family has no face of stays in the list, ticked.

use super::cursor_rows::into_view;
use super::keyboard_page::touch;
use super::*;
use crate::font_face::{Face, parse};
use super::super::terminal_page::FACES_TEST;

/// Says what faces the family has for as long as it lives, and takes it back, so that the next test on this thread asks the text system as it always does.
struct FacesAre;

impl FacesAre {
    fn these(names: &[&str]) -> FacesAre {
        let faces: Vec<Face> = names.iter().map(|name| parse(name).expect("a name of a face")).collect();
        FACES_TEST.with(|slot| *slot.borrow_mut() = Some(faces));
        FacesAre
    }
}

impl Drop for FacesAre {
    fn drop(&mut self) {
        FACES_TEST.with(|slot| *slot.borrow_mut() = None);
    }
}

/// The rows of the open list under the chip, with the names that a script clicks them by.
fn list_rows(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    let mut rows: Vec<(String, f32)> =
        drawn(cx, handle).0.iter().filter(|(name, _)| name.starts_with("font-style-") && !name.ends_with("-lead")).map(|(name, at)| (name.clone(), at.y)).collect();
    rows.sort_by(|first, second| first.1.total_cmp(&second.1));
    rows.into_iter().map(|(name, _)| name).collect()
}

#[gpui_kit::test]
fn the_list_has_the_words_for_the_weight_first_and_then_the_faces_the_family_has_and_a_choice_picks_the_face_by_its_name(cx: &mut TestAppContext) {
    let _faces = FacesAre::these(&["Regular", "Italic", "Light", "Bold Italic"]);
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    for name in ["settings-row-font-style", "select-font-style"] {
        assert!(boxes.has(name), "{name} is on the Terminal page; what is: {:?}", boxes.0.keys().filter(|name| name.contains("font")).collect::<Vec<_>>());
    }
    into_view(cx, handle, &view, "select-font-style");
    touch(cx, handle, &view, "select-font-style");
    let rows = list_rows(cx, handle);
    assert_eq!(rows, ["font-style-by-the-weight", "font-style-regular", "font-style-italic", "font-style-light", "font-style-bold-italic"], "{rows:?}");
    assert!(drawn(cx, handle).has("select-font-style-tick"), "and the words for the weight are the one that is ticked while the file says no face");
    click(cx, handle, "font-style-light");
    assert_eq!(picked.borrow().last(), Some(&Pick::FontStyle("Light".to_string())));
    touch(cx, handle, &view, "select-font-style");
    click(cx, handle, "font-style-bold-italic");
    assert_eq!(picked.borrow().last(), Some(&Pick::FontStyle("Bold Italic".to_string())));
    assert_eq!(picked.borrow().len(), 2, "one pick for each choice: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn a_face_the_file_names_that_the_family_has_none_of_stays_in_the_list_and_the_first_words_take_the_key_out(cx: &mut TestAppContext) {
    let _faces = FacesAre::these(&["Regular", "Bold"]);
    let named = Config::parse("[font]\nstyle = \"Black Italic\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &named);
    let (picked, _listening) = listen(cx, &view);
    assert!(said(cx, &view).contains("style Black Italic,"), "{}", said(cx, &view));
    into_view(cx, handle, &view, "select-font-style");
    touch(cx, handle, &view, "select-font-style");
    let rows = list_rows(cx, handle);
    assert_eq!(rows, ["font-style-by-the-weight", "font-style-regular", "font-style-bold", "font-style-black-italic"], "{rows:?}");
    click(cx, handle, "font-style-by-the-weight");
    assert_eq!(picked.borrow().last(), Some(&Pick::FontStyle(String::new())), "the empty name is the one that takes the key out");
}

#[gpui_kit::test]
fn the_readout_says_the_weight_decides_while_no_face_is_named_and_the_search_finds_the_row_by_the_words_a_person_types(cx: &mut TestAppContext) {
    let _faces = FacesAre::these(&["Regular", "Italic"]);
    let (guard, _handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    assert!(said(cx, &view).contains("style by the weight,"), "{}", said(cx, &view));
    // One window at a time: the lock of the first is let go before the second is opened.
    drop(guard);
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["font style", "italic", "oblique face"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let hits = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(hits.iter().any(|(page, found, _)| *page == Page::Terminal && *found == "Font style"), "searching for {query:?} finds Font style on Terminal: {hits:?}");
    }
}
