//! A window that is closed and opened again over the same data folder, on a PC: the close button writes the layout down (`Shell::closing`), the next window reads it, and what
//! comes back is the place and the size that the window had (its own, and not what a new window begins with), the three tabs in the order they were left in (one of them carried
//! to the front), the split of one of them, which tab was in front, and the folders of the panes with the blanks, the backslashes and the Cyrillic letters that the folders of a PC
//! have. The data folder is the test's own: `config::data_dir` in a test is a folder named by the process under the temporary folder, never the person's. The windows are GPUI's
//! test platform and the panes are stand-ins, as in the other window tests of the workspace; where a saved place is put on the screens is `app::place_restart_tests`.

use super::door_tests::tab_of;
use super::*;
use crate::config::{AxisState, Config, NodeState, State, WindowState};
use crate::session::Session;
use crate::testkit::scratch::{Made, Scratch};
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, Bounds, TestAppContext, WindowBounds, WindowOptions};
use std::path::PathBuf;

/// The folders of the four panes of the day (the second tab has two, side by side): a name with a blank in it and Cyrillic letters, one folder inside another, and a name with
/// a blank and an `&`, which a command line takes for the end of a command.
struct Day {
    _root: Scratch,
    folders: Vec<PathBuf>,
}

impl Day {
    fn new() -> Day {
        let root = Scratch::new("window-restart");
        let base = root.create().to_path_buf();
        let folders = vec![base.join("проект один"), base.join("two words"), base.join("two words").join("глубже"), base.join("last & with a blank")];
        for folder in &folders {
            std::fs::create_dir_all(folder).expect("a folder of the day");
        }
        Day { _root: root, folders }
    }

    /// The folder of the pane `ix` of the day, as the layout writes it.
    fn said(&self, ix: usize) -> String {
        self.folders[ix].to_string_lossy().into_owned()
    }
}

fn place_of(x: f32, y: f32, width: f32, height: f32) -> Bounds<gpui_kit::Pixels> {
    Bounds::new(gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)))
}

/// A window of the test platform at `place`, whose shell is over `state` and has the tabs that `make` leaves in its workspace. The window keeps a layout, as one over a server that
/// outlives it does: a window of a test has no such server, so this says it is the kind that does.
fn open(
    cx: &mut TestAppContext,
    place: Bounds<gpui_kit::Pixels>,
    state: State,
    make: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) -> (AnyWindowHandle, Entity<crate::shell::Shell>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions { window_bounds: Some(WindowBounds::Windowed(place)), ..Default::default() }, cx, move |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let shell = cx.new(|cx| crate::shell::Shell::new(scheme, Config::default(), session, state, true, window, cx));
            let local = shell.read(cx).local();
            local.update(cx, |ws, cx| {
                ws.tabs.clear();
                ws.panes.clear();
                ws.persist = true;
                make(ws, window, cx);
            });
            shell
        })
        .expect("a window")
    })
}

/// The close button of the window: whether the window closes (and the program goes with it).
fn close_button(cx: &mut TestAppContext, handle: AnyWindowHandle, shell: &Entity<crate::shell::Shell>) -> bool {
    handle.update(cx, |_, window, cx| shell.update(cx, |shell, cx| shell.closing(window, cx))).expect("the window is open")
}

/// What a tab holds, as its folders and its split say, whatever the numbers of the panes are (a new server gives them new ones).
fn shape(node: &NodeState) -> String {
    match node {
        NodeState::Leaf { cwd, .. } => format!("[{}]", cwd.as_deref().unwrap_or("-")),
        NodeState::Split { axis, ratio, first, second } => {
            let way = match axis {
                AxisState::Columns => "columns",
                AxisState::Rows => "rows",
            };
            format!("{way} {ratio:.2} ({} {})", shape(first), shape(second))
        }
    }
}

/// The tabs of a layout in their order: the name of each and what it holds.
fn layout(state: &State) -> Vec<(String, String)> {
    state.tabs.iter().map(|tab| (tab.name.clone().unwrap_or_default(), shape(&tab.root))).collect()
}

/// The panes of a layout's node from the first to the last, by the number they were saved with.
fn leaves_of(node: &NodeState) -> Vec<u32> {
    match node {
        NodeState::Leaf { pane, .. } => vec![*pane],
        NodeState::Split { first, second, .. } => {
            let mut all = leaves_of(first);
            all.extend(leaves_of(second));
            all
        }
    }
}

/// Which pane of the tab called `name` had the keyboard, counted from the first: the numbers of the panes are not the same after a restart, their places are.
fn focus_of(state: &State, name: &str) -> Option<usize> {
    let tab = state.tabs.iter().find(|tab| tab.name.as_deref() == Some(name))?;
    leaves_of(&tab.root).iter().position(|pane| *pane == tab.focused)
}

/// The three tabs of the day as they stand once the last of them is carried to the front, with the folders that each pane was in.
fn the_day_in_order(day: &Day) -> Vec<(String, String)> {
    vec![
        ("logs & more".to_string(), format!("[{}]", day.said(3))),
        ("build".to_string(), format!("[{}]", day.said(0))),
        ("двойной".to_string(), format!("columns 0.50 ([{}] [{}])", day.said(1), day.said(2))),
    ]
}

#[gpui_kit::test]
fn a_window_that_is_closed_comes_back_from_the_data_folder_with_its_place_its_size_its_three_tabs_in_order_and_the_split(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    // Nothing is written before this is known: a data folder that is not the test's own is not touched.
    let data = crate::config::data_dir();
    assert!(data.starts_with(std::env::temp_dir()), "the data folder is the test's own, under the temporary folder: {data:?}");
    let file = crate::config::state_path();
    assert_eq!(file, data.join("state.json"));
    let mut made = Made::default();
    made.add(&file);
    let _ = std::fs::remove_file(&file);
    let day = Day::new();

    // The first window: a place and a size of its own, three tabs (the second split in two), the last tab carried to the front while the second is the one in front, and the
    // window made smaller the way a person pulls its edge. The close button writes the layout.
    let folders = day.folders.clone();
    let (first, shell) = open(cx, place_of(333.0, 222.0, 1111.0, 777.0), State::default(), move |ws, window, cx| {
        tab_of(ws, &[71], "build", window, cx);
        tab_of(ws, &[72, 73], "двойной", window, cx);
        tab_of(ws, &[74], "logs & more", window, cx);
        for (pane, folder) in [71, 72, 73, 74].into_iter().zip(&folders) {
            ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.clone()));
        }
        // The keyboard is in the second pane of the split.
        ws.tabs[1].focused = 73;
        ws.active = 1;
        let last = ws.tabs[2].id;
        ws.move_tab(last, 0, cx);
    });
    cx.update_window(first, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(905.0), gpui_kit::px(641.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    assert!(close_button(cx, first, &shell), "the close button ends a window that is not kept at hand");
    State::wait_for_saves();

    let raw = std::fs::read_to_string(&file).expect("the close button wrote the layout into the data folder");
    let json: serde_json::Value = serde_json::from_str(&raw).expect("and it is JSON");
    let key = |name: &str| json["window"][name].as_f64();
    assert_eq!((key("x"), key("y"), key("width"), key("height")), (Some(333.0), Some(222.0), Some(905.0), Some(641.0)), "where the window was and how big, in the file: {raw}");
    assert!(json["window"].get("maximized").is_none(), "a window that is not maximized writes the file it always did: {raw}");
    let kept = State::load();
    assert_eq!(kept.window, Some(WindowState { x: 333.0, y: 222.0, width: 905.0, height: 641.0, maximized: false }));
    assert_eq!(layout(&kept), the_day_in_order(&day), "three tabs in the order they were carried to, the second split in two, every pane in its folder");
    assert_eq!(kept.tabs[kept.active].name.as_deref(), Some("двойной"), "the tab that was in front is the one in front, after the carrying");
    assert_eq!(focus_of(&kept, "двойной"), Some(1), "and the keyboard is in the second pane of its split");

    // The next start: a new server (the layout has the number of the old one), the window opened at the place the file kept, and the layout put back.
    let place = kept.window.expect("a place was kept");
    let again = State { server_id: 999_999, ..kept.clone() };
    let restored = again.clone();
    let (second, shell_again) = open(cx, place_of(place.x, place.y, place.width, place.height), again, move |ws, window, cx| ws.restore(&restored, window, cx));
    let (names, panes, in_front) = cx.update(|cx| {
        let ws = shell_again.read(cx).local().read(cx);
        (
            ws.tabs.iter().map(|tab| tab.name.clone().unwrap_or_default()).collect::<Vec<_>>(),
            ws.tabs.iter().map(|tab| tab.root.leaves().len()).collect::<Vec<_>>(),
            ws.tabs.get(ws.active).and_then(|tab| tab.name.clone()),
        )
    });
    assert_eq!(names, ["logs & more", "build", "двойной"], "the tabs of the window that opened again, in their order");
    assert_eq!(panes, [1, 1, 2], "and the split has its two panes");
    assert_eq!(in_front.as_deref(), Some("двойной"), "and the tab that was in front is in front");

    // Closed once more, it keeps the same: nothing drifts from one close to the next.
    assert!(close_button(cx, second, &shell_again));
    State::wait_for_saves();
    let kept_again = State::load();
    assert_eq!(kept_again.window, kept.window, "the place and the size of the window that was opened at them are the same after it is closed");
    assert_eq!(layout(&kept_again), the_day_in_order(&day), "and so are the tabs, the split and the folders");
    assert_eq!(kept_again.tabs[kept_again.active].name.as_deref(), Some("двойной"));
    assert_eq!(focus_of(&kept_again, "двойной"), Some(1), "the keyboard is in the same pane of the split after it came back and was closed again");

    // The windows end with the test, and the layout that they keep is not written once more as the program quits.
    for shell in [&shell, &shell_again] {
        cx.update(|cx| shell.read(cx).local().update(cx, |ws, _| ws.persist = false));
    }
    State::wait_for_saves();
}
