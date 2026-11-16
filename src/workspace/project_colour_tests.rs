//! A Project's colour (`build100_g3`, t3, `project_colour.rs`): the person picks one of eight in the menu that a right click opens on the project's
//! name, and it is a mark on the chip in the bar, a mark after the group's name in the list and a thin edge at the left of each of the project's
//! tabs; it is kept in the layout, comes back with the window and is let go when the folder is gone. Every move here goes through the real input
//! path: a right click, a click on a swatch, a key of the menu. The colours themselves are held in `theme/contrast_tests.rs`.

use super::door_tests::tab_of;
use super::popover_kit::{click, spots, window};
use super::*;
use crate::config::{Config, State, TabsLayout};
use crate::session::Session;
use crate::theme::{Appearance, PROJECT_COLOURS, PROJECT_NAMES};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, KeyDownEvent, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, point, px};
use project_colour::{Colours, after_press, index_of, next_after, words_of};
use std::collections::BTreeMap;

struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<Workspace>,
}

/// A window with three tabs: two of the project `app` (the pane in front is in it, so the chip in the bar names it) and one of `other`.
fn scene(cx: &mut TestAppContext, state: State, layout: TabsLayout, app: &Path, other: &Path) -> Scene {
    let (app, other) = (app.to_path_buf(), other.to_path_buf());
    let (guard, handle, view) = window(cx, move |window, cx| {
        let session = Session::connect(false).expect("test session");
        session.close();
        let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
        let scheme = crate::theme::schemes::default_for(Appearance::Dark);
        let mut ws = Workspace::new(scheme, Config::default(), session, state, None, machines, window, cx);
        ws._scan = None;
        ws._quiet = None;
        ws._news = None;
        ws.files.watch = None;
        ws.projects.watch = None;
        let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
        for id in ids {
            ws.session.unregister(id);
        }
        ws.tabs.clear();
        ws.panes.clear();
        ws.config.tabs = layout;
        for (ix, (name, root)) in [("alpha", &app), ("beta", &app), ("gamma", &other)].into_iter().enumerate() {
            let id = 11 + ix as PaneId;
            tab_of(&mut ws, &[id], name, window, cx);
            ws.tabs[ix].kept_with = Some(root.clone());
        }
        if let Some(pane) = ws.panes.get_mut(&11) {
            pane.project = Some(projects::Found::new(app.clone(), Some("main".to_string())));
        }
        ws
    });
    Scene { _guard: guard, handle, view }
}

/// The names of the controls that start with `prefix` in a frame drawn now.
fn names(cx: &mut TestAppContext, scene: &Scene, prefix: &str) -> Vec<String> {
    spots(cx, scene.handle, prefix).into_keys().collect()
}

/// A right click on the middle of the control with this name, as the mouse makes it.
fn right_click(cx: &mut TestAppContext, scene: &Scene, prefix: &str, name: &str) {
    spots(cx, scene.handle, prefix);
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", names(cx, scene, prefix)));
    let at = point(px(x), px(y));
    cx.update_window(scene.handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Right, position: at, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }),
            cx,
        );
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Right, position: at, modifiers: Modifiers::default(), click_count: 1 }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A key of the keyboard, as the window hears it.
fn press(cx: &mut TestAppContext, scene: &Scene, key: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::KeyDown(KeyDownEvent { keystroke: crate::testkit::keys::parse(key).expect("a key"), is_held: false, prefer_character_input: false }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The window reads the folder of each pane in the background, and the folder of a stand-in pane (`/tmp/project`) is no project: when the
/// executor has run, the pane in front is put back in the project `scene` gave it, as a pane in a real project keeps it, so that the chip
/// goes on naming it.
fn in_its_project(cx: &mut TestAppContext, scene: &Scene, root: &Path) {
    scene.view.update(cx, |ws, _| {
        if let Some(pane) = ws.panes.get_mut(&11) {
            pane.project = Some(projects::Found::new(root.to_path_buf(), Some("main".to_string())));
        }
    });
}

fn colour_of(cx: &mut TestAppContext, scene: &Scene, root: &Path) -> Option<usize> {
    scene.view.read_with(cx, |ws, _| ws.project_colour(root))
}

fn menu_is_open(cx: &mut TestAppContext, scene: &Scene) -> bool {
    scene.view.read_with(cx, |ws, _| ws.sidebar.menu.is_some())
}

fn described(cx: &mut TestAppContext, scene: &Scene) -> String {
    scene.view.read_with(cx, |ws, cx| ws.describe(cx))
}

fn app() -> PathBuf {
    PathBuf::from("/tmp/colour-app")
}

fn other() -> PathBuf {
    PathBuf::from("/tmp/colour-other")
}

// ---- the words, as data ----------------------------------------------------------------------------------------------------

#[test]
fn the_eight_words_are_the_swatches_and_each_is_found_by_its_word() {
    assert_eq!(PROJECT_NAMES.len(), PROJECT_COLOURS);
    for (ix, word) in PROJECT_NAMES.iter().enumerate() {
        assert_eq!(index_of(word), Some(ix));
        assert!(!words_of(ix).is_empty() && words_of(ix).to_lowercase() == *word, "{word}: the menu says it as {}", words_of(ix));
    }
    // A word of a newer build, a capital, a hex colour, nothing: none of them is a colour here.
    for word in ["", "Red", "mauve", "#ff0000", "red ", "🇷🇺", "teal\n"] {
        assert_eq!(index_of(word), None, "{word:?}");
    }
    assert_eq!(words_of(PROJECT_COLOURS), "");
}

#[test]
fn the_row_of_the_menu_gives_the_next_colour_and_a_swatch_pressed_again_takes_its_colour_off() {
    let mut now = None;
    let mut seen = Vec::new();
    for _ in 0..PROJECT_COLOURS + 1 {
        now = next_after(now);
        seen.push(now);
    }
    let walk: Vec<Option<usize>> = (0..PROJECT_COLOURS).map(Some).chain([None]).collect();
    assert_eq!(seen, walk, "the first, each in turn, and after the last none");
    assert_eq!(after_press(None, Some(3)), Some(3));
    assert_eq!(after_press(Some(3), Some(3)), None, "the colour that is chosen, chosen again, is off");
    assert_eq!(after_press(Some(3), Some(5)), Some(5));
    assert_eq!(after_press(Some(3), None), None);
    assert_eq!(after_press(None, None), None);
}

#[test]
fn the_colours_that_stand_are_those_with_a_word_of_this_build_and_a_folder_that_is_there() {
    let here = std::env::temp_dir();
    let gone = "/nowhere/at/all/colour-gone".to_string();
    let saved: BTreeMap<String, String> = [
        (here.to_string_lossy().into_owned(), "teal".to_string()),
        (gone.clone(), "red".to_string()),
        ("/tmp/colour-newer".to_string(), "mauve".to_string()),
    ]
    .into();
    let kept = Colours::load(&saved, |root| root.is_dir());
    assert_eq!(kept.get(&here), Some(4), "the folder is there and the word is known");
    assert_eq!(kept.get(Path::new(&gone)), None, "a folder that is gone has no colour");
    assert_eq!(kept.get(Path::new("/tmp/colour-newer")), None, "a word of a newer build is not drawn");
    assert_eq!(kept.len(), 1);
    // A Computer's folders cannot be looked at from here: every known word is kept.
    assert_eq!(Colours::load(&saved, |_| true).len(), 2);
    assert_eq!(Colours::load(&BTreeMap::new(), |_| true).len(), 0);
}

#[test]
fn the_colours_are_written_by_folder_in_order_and_a_colour_given_twice_is_no_change() {
    let mut colours = Colours::default();
    assert!(colours.saved().is_empty(), "nothing given: nothing written");
    assert!(colours.set(PathBuf::from("/b"), Some(1)));
    assert!(colours.set(PathBuf::from("/a"), Some(7)));
    assert!(!colours.set(PathBuf::from("/a"), Some(7)), "the same colour again is no change");
    assert!(colours.set(PathBuf::from("/a"), Some(2)), "another colour is");
    let saved = colours.saved();
    assert_eq!(saved.into_iter().collect::<Vec<_>>(), vec![("/a".to_string(), "yellow".to_string()), ("/b".to_string(), "orange".to_string())]);
    assert!(colours.set(PathBuf::from("/a"), None));
    assert!(!colours.set(PathBuf::from("/a"), None), "taken off twice is no change");
    assert_eq!(colours.len(), 1);
}

// ---- the menu and what it draws ------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_swatch_pressed_in_the_menu_of_the_group_colours_the_group_and_the_edge_of_its_tabs_and_no_other(cx: &mut TestAppContext) {
    let scene = scene(cx, State::default(), TabsLayout::Vertical, &app(), &other());
    assert!(names(cx, &scene, "side-colour").is_empty(), "no colour was given: none is drawn");
    assert!(!described(cx, &scene).contains("project colour"));

    // A right click on the name of the group opens its menu: the row of the lock, and the row of the colours with eight swatches and `No colour`.
    let heading = names(cx, &scene, "side-heading-").into_iter().next().expect("a group has a heading");
    right_click(cx, &scene, "side-heading-", &heading);
    assert!(menu_is_open(cx, &scene), "the menu of the project is open");
    let drawn = names(cx, &scene, "project-");
    assert!(drawn.contains(&"project-menu-lock".to_string()) && drawn.contains(&"project-menu-colour".to_string()), "{drawn:?}");
    for word in PROJECT_NAMES {
        assert!(drawn.contains(&format!("project-colour-{word}")), "{word} is a swatch of the menu: {drawn:?}");
    }
    assert!(drawn.contains(&"project-colour-none".to_string()));

    // A press on teal: the menu goes, the project has the colour, the group and the tabs of the project show it, the other project's tab does not.
    click(cx, scene.handle, "project-colour-", "project-colour-teal");
    assert!(!menu_is_open(cx, &scene), "the menu is gone");
    assert_eq!(colour_of(cx, &scene, &app()), Some(index_of("teal").unwrap()));
    assert_eq!(colour_of(cx, &scene, &other()), None);
    let drawn = names(cx, &scene, "side-colour");
    assert!(drawn.contains(&"side-colour-heading-0".to_string()), "the group's name has its mark: {drawn:?}");
    assert!(drawn.contains(&"side-colour-0".to_string()) && drawn.contains(&"side-colour-1".to_string()), "the two tabs of the project have the edge: {drawn:?}");
    assert!(!drawn.contains(&"side-colour-2".to_string()), "the tab of the other project has none: {drawn:?}");
    assert_eq!(drawn.iter().filter(|name| name.starts_with("side-colour-heading")).count(), 1, "one group is coloured");
    let said = described(cx, &scene);
    assert!(said.lines().filter(|line| line.contains("[project colour: teal]")).count() == 2, "{said}");
    assert!(said.lines().any(|line| line.contains("tab 2") && !line.contains("project colour")), "{said}");

    // The same swatch pressed again takes the colour off, and the marks go.
    right_click(cx, &scene, "side-heading-", &heading);
    click(cx, scene.handle, "project-colour-", "project-colour-teal");
    assert_eq!(colour_of(cx, &scene, &app()), None);
    assert!(names(cx, &scene, "side-colour").is_empty());

    // Another colour, and then `No colour`.
    right_click(cx, &scene, "side-heading-", &heading);
    click(cx, scene.handle, "project-colour-", "project-colour-pink");
    assert_eq!(colour_of(cx, &scene, &app()), Some(index_of("pink").unwrap()));
    right_click(cx, &scene, "side-heading-", &heading);
    click(cx, scene.handle, "project-colour-", "project-colour-none");
    assert_eq!(colour_of(cx, &scene, &app()), None);
    assert!(!menu_is_open(cx, &scene));
}

/// Mended to the new fact of `build311_horizontal_project_chip` (his A912a, rule 8): the strip has ONE chip, `strip-scope-chip`, which names the project whose tabs the strip shows. With
/// no scope (`All projects`) it names none and has no mark, and a right press on it opens the menu of the project of the pane in front (the colour is chosen there); with that project the
/// scope the chip wears the mark, and the strip has the two tabs of the project, each with its edge.
#[gpui_kit::test]
fn the_chip_in_the_bar_and_the_tabs_of_the_strip_wear_the_colour_too(cx: &mut TestAppContext) {
    let scene = scene(cx, State::default(), TabsLayout::Horizontal, &app(), &other());
    assert!(names(cx, &scene, "strip-scope-colour").is_empty() && names(cx, &scene, "tab-colour").is_empty());

    // The right click is on the chip; with no scope it is the menu of the project of the pane in front.
    right_click(cx, &scene, "strip-scope-chip", "strip-scope-chip");
    assert!(menu_is_open(cx, &scene), "the menu of the project is open");
    click(cx, scene.handle, "project-colour-", "project-colour-red");
    assert_eq!(colour_of(cx, &scene, &app()), Some(0));
    in_its_project(cx, &scene, &app());
    assert!(names(cx, &scene, "strip-scope-colour").is_empty(), "All projects is no project: the chip has no mark yet");
    scene.view.update(cx, |ws, cx| {
        ws.strip_scope = Some(app());
        cx.notify();
    });
    let mark = names(cx, &scene, "strip-scope-colour");
    assert_eq!(mark, vec!["strip-scope-colour".to_string()], "with the project as the scope the chip has its mark; drawn now:\n{}", crate::probe::all());
    let strip = names(cx, &scene, "tab-colour");
    assert_eq!(strip, vec!["tab-colour-0".to_string(), "tab-colour-1".to_string()], "the two tabs of the project have the edge, and the third is not in the strip");
    let said = described(cx, &scene);
    assert!(said.lines().filter(|line| line.contains("[project colour: red]")).count() == 2, "{said}");
}

#[gpui_kit::test]
fn the_keys_of_the_menu_reach_the_row_of_colours_and_give_the_next_one(cx: &mut TestAppContext) {
    let scene = scene(cx, State::default(), TabsLayout::Horizontal, &app(), &other());
    right_click(cx, &scene, "strip-scope-chip", "strip-scope-chip");
    assert!(menu_is_open(cx, &scene));
    // The menu is opened with its first row lit (the lock): one press of Down reaches the colours, and Return gives the first colour.
    press(cx, &scene, "down");
    press(cx, &scene, "enter");
    assert_eq!(colour_of(cx, &scene, &app()), Some(0), "the row gives the first colour");
    assert!(!menu_is_open(cx, &scene), "and the menu is gone");
    // The same again gives the next.
    right_click(cx, &scene, "strip-scope-chip", "strip-scope-chip");
    press(cx, &scene, "down");
    press(cx, &scene, "enter");
    assert_eq!(colour_of(cx, &scene, &app()), Some(1));
    // Escape leaves the menu and changes nothing.
    right_click(cx, &scene, "strip-scope-chip", "strip-scope-chip");
    press(cx, &scene, "escape");
    assert_eq!(colour_of(cx, &scene, &app()), Some(1));
}

// ---- what is kept -----------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_colours_go_into_the_layout_by_folder_and_stay_when_the_last_tab_of_a_project_is_closed(cx: &mut TestAppContext) {
    let scene = scene(cx, State::default(), TabsLayout::Horizontal, &app(), &other());
    assert!(scene.view.read_with(cx, |ws, cx| ws.state(cx).project_colours.is_empty()), "no colour: nothing written");
    scene.view.update(cx, |ws, cx| {
        assert!(ws.set_project_colour(other(), Some(index_of("blue").unwrap()), cx));
        assert!(ws.set_project_colour(app(), Some(index_of("green").unwrap()), cx));
        assert!(!ws.set_project_colour(app(), Some(index_of("green").unwrap()), cx), "the same again is no change");
    });
    let saved = scene.view.read_with(cx, |ws, cx| ws.state(cx).project_colours);
    assert_eq!(
        saved.into_iter().collect::<Vec<_>>(),
        vec![(app().to_string_lossy().into_owned(), "green".to_string()), (other().to_string_lossy().into_owned(), "blue".to_string())],
        "by folder, in order"
    );
    // Every tab of a project closes: the colour is the folder's and stays.
    scene.view.update(cx, |ws, _| ws.tabs.retain(|tab| tab.kept_with.as_deref() != Some(app().as_path())));
    assert_eq!(colour_of(cx, &scene, &app()), Some(index_of("green").unwrap()));
    assert_eq!(scene.view.read_with(cx, |ws, cx| ws.state(cx).project_colours.len()), 2);
}

#[gpui_kit::test]
fn a_colour_that_was_saved_is_there_when_the_window_comes_back_and_one_of_a_gone_folder_or_a_word_not_known_is_not(cx: &mut TestAppContext) {
    let here = std::env::temp_dir().join(format!("cursio-colour-window-{}", std::process::id()));
    let (kept, gone) = (here.join("kept-project"), here.join("removed-project"));
    std::fs::create_dir_all(&kept).unwrap();
    let _ = std::fs::remove_dir_all(&gone);
    let state = State {
        project_colours: [
            (kept.to_string_lossy().into_owned(), "purple".to_string()),
            (gone.to_string_lossy().into_owned(), "red".to_string()),
            (here.to_string_lossy().into_owned(), "ultraviolet".to_string()),
        ]
        .into(),
        ..State::default()
    };
    let scene = scene(cx, state, TabsLayout::Vertical, &kept, &other());
    assert_eq!(colour_of(cx, &scene, &kept), Some(index_of("purple").unwrap()), "the folder is there: its colour is");
    assert_eq!(colour_of(cx, &scene, &gone), None, "a removed or renamed project has no colour");
    assert_eq!(colour_of(cx, &scene, &here), None, "a word that this build does not know is not drawn");
    assert!(names(cx, &scene, "side-colour").contains(&"side-colour-heading-0".to_string()), "and it is drawn with the first frame");
    let written = scene.view.read_with(cx, |ws, cx| ws.state(cx).project_colours);
    assert_eq!(written.len(), 1, "what is written is what stands: {written:?}");
    // A folder that goes while the window is open takes its colour at the next save.
    let renamed = here.join("renamed-project");
    std::fs::create_dir_all(&renamed).unwrap();
    scene.view.update(cx, |ws, cx| {
        ws.set_project_colour(renamed.clone(), Some(1), cx);
        std::fs::remove_dir_all(&renamed).unwrap();
        ws.drop_gone_colours();
        assert_eq!(ws.project_colour(&renamed), None);
        assert_eq!(ws.project_colour(&kept), Some(index_of("purple").unwrap()));
    });
    let _ = std::fs::remove_dir_all(&here);
}

#[gpui_kit::test]
fn a_project_with_a_name_of_emoji_a_flag_accents_or_right_to_left_letters_takes_a_colour_and_is_drawn(cx: &mut TestAppContext) {
    let odd = PathBuf::from("/tmp/🇷🇺 проект — דוח שנתי é\u{301} 📊");
    let long = PathBuf::from(format!("/tmp/{}", "х".repeat(5_000)));
    let scene = scene(cx, State::default(), TabsLayout::Vertical, &odd, &long);
    scene.view.update(cx, |ws, cx| {
        ws.set_project_colour(odd.clone(), Some(0), cx);
        ws.set_project_colour(long.clone(), Some(PROJECT_COLOURS - 1), cx);
    });
    let drawn = names(cx, &scene, "side-colour");
    assert!(drawn.contains(&"side-colour-0".to_string()) && drawn.contains(&"side-colour-2".to_string()), "{drawn:?}");
    let saved = scene.view.read_with(cx, |ws, cx| ws.state(cx).project_colours);
    assert_eq!(saved.get(odd.to_str().unwrap()).map(String::as_str), Some("red"));
    assert_eq!(saved.get(long.to_str().unwrap()).map(String::as_str), Some("pink"));
    let text = serde_json::to_string(&State { project_colours: saved.clone(), ..State::default() }).unwrap();
    assert_eq!(serde_json::from_str::<State>(&text).unwrap().project_colours, saved, "and it comes back from the file as it was written");
}
