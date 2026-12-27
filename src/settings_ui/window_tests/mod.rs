//! The settings in GPUI's test context: where the cards, the pictures to choose a look by, the dots of the colour scheme, the pages
//! down the side and the lines that open the advanced settings are drawn, and what a click on them does. Nothing is started and
//! nothing is written: no pane, no agent, no computer is asked, and what a click chooses is only heard from the window.

pub(super) use super::*;
pub(super) use crate::config_edit::ScheduleFields;
pub(super) use crate::theme::Appearance;
pub(super) use gpui_kit::test::TestWindowExt as _;
pub(super) use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext, WindowOptions};
pub(super) use std::cell::RefCell;
pub(super) use std::collections::BTreeMap;
pub(super) use std::rc::Rc;

/// The window's controls are known to one registry for the whole process: one window at a time reads it.
pub(super) use crate::probe::{WindowGuard, lock_window};


mod agent_list;
mod agent_list_lit;
mod agent_list_one_program;
mod agent_list_newer_word;
mod agent_list_says;
mod agent_page;
mod agent_page_cursio;
mod agent_page_doors;
mod agents_once;
mod agent_page_has;
mod agent_page_head;
mod agent_page_hearing;
mod agent_page_step_head;
mod agent_page_never;
mod agent_page_own_screen;
mod agent_page_starts;
mod agent_tabs;
mod agent_choice_return;
mod agent_page_states;
mod agent_page_signed_in;
mod agents;
mod automations;
mod automations_calm;
mod computers;
mod computer_work;
mod computers_calm;
mod computers_form;
mod computers_idle;
mod computers_upload;
#[cfg(unix)] mod computers_move_target;
mod folds_open;
mod general_setup;
mod keyboard;
mod keyboard_page;
mod keyboard_prefix;
mod keyboard_find;
mod keyboard_conflict;
mod terminal_tabs_window;
mod keyboard_taps;
mod keyboard_presets;
mod narrow_rows;
mod one_place;
mod page_fits;
mod pages;
// The lint of the calm words: how long a name, the line under it, a lead and a title over a card may be and how many rows stand before `More`, and the list of what is not calm yet (`calm_offenders.tsv`).
mod calm_words;
mod pages_list;
mod nav_foot_640;
mod plugins;
mod preset_arrows;
mod projects_page;
mod refused_rule;
mod rows_keyboard;
mod search_lands;
mod search_ranking;
mod states_one_look;
mod welcome_settings;
mod shortcut_keys;
mod theme_row_least;
mod thinking_switch;
mod agents_calm;
mod projects_calm;
mod tools_calm;
mod tools_screen;
// The same row where macOS says no to the copy that runs and a new program of the same code is let: the screen waits for Cursio to be opened again, and is no refusal.
mod tools_screen_behind;
// The button of that row opens the pane of System Settings as the Permissions page does: a pane that this macOS has not is followed by System Settings itself, once, and the ask is made once.
mod tools_screen_pane;
mod tools_cost;
mod released;
// Settings that stay open until they are put away, and are where they were left when they are opened again (his A1145d).
mod settings_stay_open;
mod about;
mod agents_update;
mod command_line_row;
// The Subscriptions page: the three rows of the plans, and what the agents used (`build280_subscriptions_place`).
mod subscriptions;
// What the Used block of that page says and how it answers: the lists, the money line, the words a script reads, a computer that cannot tell, the hits (`build280_subscriptions_place`).
mod subscriptions_used;
mod project_choice;
mod project_scope_pick;
// A folder that Windows spells in more than one way is one project in the strip (`project_scope.rs`).
mod project_scope_spelled;
// What stands outside the scroller of a page (the choice of project, the foot of a form) stands in the column of the rows in a window wider than the column.
mod strips_in_the_column;
mod rex_rail;
mod mac_only_rows;
mod helpers_open_row;
mod hidden_rows;
// The rows that hang on another setting are not drawn, found or opened by a door while that setting stands the other way (`hung.rs`).
mod hung_rows;
mod mac_words;
mod rows_dump;
mod browser_setup;
mod computers_order;
mod computers_step;
// A look of the theme that the pointer or the keys are on is told to the window, and the way back is told when they leave.
mod theme_try;
// An Automation drafted from a message of a Thread, what a change shows and the history that a row counts: the form asks what the message leaves unsaid, and nothing is written but by Save.
mod schedule_draft;
mod schedule_save;
// An Automation that is changed while its form is open: the form is brought up to date and says what changed, and the typed words and the chosen agent are kept.
mod schedule_meanwhile;
/// Where a control was drawn, in points: its left and top edge, and its width and height.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Spot {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

impl Spot {
    pub(super) fn right(self) -> f32 {
        self.x + self.w
    }
    pub(super) fn bottom(self) -> f32 {
        self.y + self.h
    }
    /// Half way down.
    pub(super) fn middle(self) -> f32 {
        self.y + self.h / 2.0
    }
}

/// Every control a frame drew, by name.
pub(super) struct Drawn(pub(super) BTreeMap<String, Spot>);

impl Drawn {
    pub(super) fn at(&self, name: &str) -> Spot {
        self.0.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", self.0.keys().collect::<Vec<_>>()))
    }
    pub(super) fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }
}

/// Two numbers that are the same to the eye: the layout rounds to a half point, and `probe::all` formats bounds with `{:.0}`.
pub(super) fn same(a: f32, b: f32) -> bool {
    (a - b).abs() <= 2.0
}

/// The browsers and editors that the Mac of these tests is said to have: two browsers, the first of them the one agents run, and three
/// editors (Cursor, VS Code and Zed: not all that the table knows, which are twenty-five). The page reads them from the Mac that runs the test, and what it
/// draws (the chips of the Browser section, the Editor row's Auto and three choices or its one line) is laid out by them, so a runner (Chrome, Chrome for Testing and Edge, and no editor that the `PATH` finds) drew another
/// page than a developer's Mac did. A test that wants others says them after the window opens (`editor_row::set_test_editors`). The ssh names
/// (the row under `Add a computer`) are none in every test, as `machines::ssh_hosts_kept` gives them; a test of the page with some seeds
/// `SettingsView::ssh_hosts`, as `page_fits` does.
fn stand_in_computer() {
    let at = |name: &str| std::path::PathBuf::from(format!("/stand-in/{name}.app/Contents/MacOS/{name}"));
    let browsers = ["Google Chrome", "Brave Browser"].map(|name| browser_card::Found { name: name.to_string(), path: at(name) });
    // Mended to the new fact (build259): the card is told how the browser STANDS, not only which one is used, so the stand-in Mac has Chrome ready.
    let chrome = at("Google Chrome");
    browser_card::set_test_browsers(Some((browsers.to_vec(), crate::browser::Standing::Ready { name: "Google Chrome".to_string(), path: chrome })));
    // Mended: `Editor::ALL` is twenty-five editors now, and these tests were written for a Mac that has the three.
    let editors = [crate::editor::Editor::Cursor, crate::editor::Editor::VsCode, crate::editor::Editor::Zed]
        .map(|editor| crate::editor::Found { editor, launcher: std::path::PathBuf::from(format!("/stand-in/{}", editor.word())) });
    editor_row::set_test_editors(Some(editors.to_vec()));
}

/// The settings on `page` with this config, in a window that is as GPUI's test platform gives it. The card is the biggest one there (`MOST_DOWN` high):
/// the page is that less its head.
pub(super) fn settings_window(cx: &mut TestAppContext, page: Page, config: &Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let guard = lock_window();
    let (handle, view) = settings_window_held(cx, page, config);
    (guard, handle, view)
}

/// `settings_window` for a test that holds the lock of the windows already (`lock_window`) and opens one window after another under it, each one taken away before the next: a walk of two
/// hundred rows that took the lock again for each of them stood behind every other window test of the process at each row, and its 600 s of wall time (`testkit::wall`) were gone in a run of the
/// whole crate (b1930). The lock is the caller's: this takes none, and a caller that has none makes windows that another test draws over.
pub(super) fn settings_window_held(cx: &mut TestAppContext, page: Page, config: &Config) -> (AnyWindowHandle, Entity<SettingsView>) {
    // Mended to the new fact (build242, item 3): slot 0 of `Page::ALL` is General and was Appearance, so a window opens on General here and `go(page)`
    // below takes it to the page that the test asked for. A test that wants the page that is open at the start asks for General.
    set_last_page_idx(0);
    // Whether Claude Code's limits are on is read from Claude Code's own file on the Mac, and the `More` of Tools opens by it: a test says
    // its own, off, and a test of the fold says another before it opens the page again (`folds_open`).
    tools_page::set_test_limits(Some(false));
    stand_in_computer();
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| SettingsView::new(config, theme, ThemeChoice::Auto, window, cx))
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.mono = Some(vec![
                "Menlo".into(),
                "Monaco".into(),
                "SF Mono".into(),
                "JetBrains Mono".into(),
                "Fira Code".into(),
                "Courier New".into(),
                "Andale Mono".into(),
                "Courier".into(),
            ]);
            view.go(page, window, cx);
            // The long pages keep most of their rows behind named folds (`terminal_folds.rs`, `appearance_folds.rs`): a test that goes to a control of one of them finds it open, where it stood before the fold; a test of the
            // fold shuts it first.
            match page {
                Page::Terminal => {
                    view.expanded_advanced.extend(terminal_folds::ids());
                    // The page is five tabs and lays out the folds of the one that is open; a test that goes to a control of it by its name wants the whole page drawn, as it was before the tabs. The tests
                    // of the tabs themselves put this back (`terminal_tabs_window.rs`).
                    view.terminal_tabs.every = true;
                }
                Page::Appearance => {
                    view.expanded_advanced.extend(appearance_folds::ids());
                }
                _ => {}
            }
            // The form of an Automation offers the agents that are here as chips (build140, t2): which ones is what the Agents page read from this
            // Mac's PATH, so a test of that page says its own (`agents_are`), and none is the start of every other.
            if matches!(page, Page::Schedules) {
                view.catalogue_stand_in(Vec::new());
            }
        })
    })
    .expect("the window is open");
    // Start and finish the card's 120 ms arrival (`widgets::arrive`) before any test reads boxes,
    // so `probe::all`'s whole-point rounding never catches a mid-rise fraction between touching rows.
    drawn(cx, handle);
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    (handle, view)
}

/// The items of a page with its folds taken apart: what stood in a fold stands where the fold was, in the order it had. A test that looks for a row or a head by its title finds it whether the page
/// keeps it in the first card or behind `More`.
pub(super) fn flat_items(items: Vec<Item>) -> Vec<Item> {
    items
        .into_iter()
        .flat_map(|item| match item {
            Item::Advanced(more) => more.items,
            other => vec![other],
        })
        .collect()
}

/// Opens the fold `More` of a page (by its id), as a press on its line does, so that a test can go to a row that stands behind it; the next frame draws it.
pub(super) fn open_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &'static str) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.expanded_advanced.insert(id);
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// The titles of the rows of a page in the order it draws them: the rows behind a fold stand where its line is, after the rows before it.
pub(super) fn titles_of(items: &[Item]) -> Vec<&'static str> {
    items
        .iter()
        .flat_map(|item| match item {
            Item::Row(row) => vec![row.title],
            Item::Advanced(more) => titles_of(&more.items),
            _ => Vec::new(),
        })
        .collect()
}

/// What is drawn, for a test that goes to a control by its name: when the name is not there and the page has folds, every fold is opened, as a person presses each line `More`, and the page
/// is drawn again, so that the control is found where it stands behind one.
pub(super) fn drawn_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn(cx, handle);
    if first.has(name) {
        return first;
    }
    let folds = cx
        .update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                let page = view.page;
                view.items(page, window, cx).into_iter().filter_map(|item| if let Item::Advanced(more) = item { Some(more.id) } else { None }).collect::<Vec<_>>()
            })
        })
        .expect("the window is open");
    if folds.is_empty() {
        return first;
    }
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.expanded_advanced.extend(folds);
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle)
}

/// A frame is drawn twice (a scrolled body knows its length one frame late), and the controls it drew are read.
pub(super) fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    for _ in 0..4 {
        let all = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                window.render_frame(cx);
                crate::probe::forget();
                window.render_frame(cx);
                crate::probe::all()
            })
            .expect("the window is open");
        let map: BTreeMap<String, Spot> = all
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                let mut nums = rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
                Some((name.to_string(), Spot { x: nums.next()?, y: nums.next()?, w: nums.next()?, h: nums.next()? }))
            })
            .collect();
        if !map.is_empty() {
            return Drawn(map);
        }
    }
    Drawn(BTreeMap::new())
}

/// Opens the fold `Advanced` of the list of pages, as a press on its line does, so that every page has its row in the list: the tests of the list and of the pages that stand behind the
/// fold start from it.
pub(super) fn open_list_fold(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.pages_advanced = true;
            cx.notify();
        })
    });
}

/// A fold `More` of a page opened by a press on its line, unless the page opened it by itself (it holds something that was set): what stands behind a fold is drawn only while it is open.
pub(super) fn fold_open(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &str) {
    if !cx.update(|cx| view.read(cx).expanded_advanced.contains(id)) {
        click(cx, handle, &format!("settings-advanced-{id}"));
    }
    drawn(cx, handle);
}

/// The line of the plugin `id` is opened by a press on it, unless it is open already: what stands under it (its buttons, its settings, where it came from) is drawn after that.
pub(super) fn plugin_open(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &str) {
    if !drawn(cx, handle).has(&format!("plugin-detail-{id}")) {
        click(cx, handle, &format!("plugin-card-{id}"));
    }
    drawn(cx, handle);
}

/// The items of a page with the ones inside a fold in place, in the order the page has them, and the line of each fold kept before what stands behind it (`flat_items` takes the folds
/// apart and leaves no line of them, and takes the items, where this one only looks at them).
pub(super) fn flat_items_with_folds(items: &[Item]) -> Vec<&Item> {
    let mut flat = Vec::new();
    for item in items {
        flat.push(item);
        if let Item::Advanced(group) = item {
            flat.extend(flat_items_with_folds(&group.items));
        }
    }
    flat
}

/// The rows of a page's items, the ones inside a fold too, in the order the page has them.
pub(super) fn flat_rows(items: &[Item]) -> Vec<&Row> {
    let mut rows = Vec::new();
    for item in items {
        match item {
            Item::Row(row) => rows.push(row),
            Item::Advanced(group) => rows.extend(flat_rows(&group.items)),
            _ => {}
        }
    }
    rows
}

/// The window of the page of the computers with its fold `More` open, for a test that reads what stands behind it: this Mac's name, `Only online` and the SSH agent.
pub(super) fn computers_window(cx: &mut TestAppContext, config: &Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Computers, config);
    fold_open(cx, handle, &view, super::computers::MORE_ID);
    (guard, handle, view)
}

pub(super) fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let (x, y) = (0..4)
        .find_map(|_| {
            crate::probe::centre(name).or_else(|| {
                drawn(cx, handle);
                crate::probe::centre(name)
            })
        })
        .unwrap_or_else(|| panic!("{name} is not drawn"));
    press(cx, handle, x, y);
}

/// A press and a let-go of the left button at a point of the window, in points.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    press_counted(cx, handle, x, y, 1);
}

/// The same as a press of `clicks` in a row (`click_count`). A place of the FIRST window that moves it (the free part of its bar, of the head of its list) answers a plain press by asking the
/// system for the move (`workspace::drag_window`: `start_window_move`), which GPUI's test window cannot do and stops the test for; a double press asks that place for the title bar's
/// double click instead, which the test window takes as nothing. What is not such a place takes either as a press.
fn press_counted(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32, clicks: usize) {
    let position = gpui_kit::point(px(x), px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: clicks,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            gpui_kit::MouseUpEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: clicks,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// How long the page is, as the body that scrolls and how far it goes say.
pub(super) fn page_length(cx: &mut TestAppContext, view: &Entity<SettingsView>, body: Spot) -> f32 {
    body.h + cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y))
}

/// What a window is told of the choices made in it.
pub(super) fn listen(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<Vec<Pick>>>, gpui_kit::Subscription) {
    let picked = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let heard = picked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::Pick(pick) = event {
                heard.borrow_mut().push(pick.clone());
            }
        })
    });
    (picked, listening)
}

/// What the window says about itself, as a script reads it.
pub(super) fn said(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).describe(cx))
}

pub(super) fn type_schedule(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, field: &str, text: &str) {
    let typed = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_schedule(field, text, window, cx))).expect("the window is open");
    assert!(typed, "the schedule form has no field called {field}");
}

pub(super) fn a_schedule() -> Config {
    Config::parse("[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nproject = \"~/app\"\n").unwrap()
}

/// The agents of the page are these, each as the state says, whatever this Mac has: the chips over the field of the agent in the form of an
/// Automation offer them (`schedule_agents`). Nothing is read, written or run; a name is one of the catalogue's.
pub(super) fn agents_are(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, states: &[(&str, crate::catalogue::State)]) {
    let all = crate::catalogue::merged(&Config::default()).entries;
    let agents: Vec<(crate::catalogue::Entry, crate::catalogue::State)> = states
        .iter()
        .map(|(name, state)| (all.iter().find(|entry| entry.name == *name).cloned().unwrap_or_else(|| panic!("{name} is in the catalogue")), state.clone()))
        .collect();
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.catalogue_stand_in(agents);
            cx.notify();
        })
    })
    .expect("the window is open");
}

/// Three entries: one that is on, one that is off, and one that the reader of the config refused.
pub(super) fn a_few_schedules() -> Config {
    Config::parse(concat!(
        "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nproject = \"~/app\"\n",
        "[[schedule]]\nname = \"idle\"\nwhen = \"every 1h\"\ncommand = \"make\"\nenabled = false\n",
        "[[schedule]]\nname = \"bad\"\nwhen = \"sometimes\"\ncommand = \"make\"\n",
    ))
    .unwrap()
}
mod account_row;
mod cursor_rows;
mod echo_row;
mod scroll_rows;
mod secure_input_rows;
mod plugin_fields;
mod secure_limits;
mod search_threads_switch;
mod notify_buttons;
mod thread_sleep_row;
mod keep_awake_row;
// The row `Language` of General: three words, one quiet line, the key `language` (his A1062f).
mod language_row;
// The switch `Tell a Thread’s agent where it runs` of the Tools page (b1544).
mod client_prompt_row;
mod plugin_turn_on;
mod plugin_remove;
mod plugin_catalogue_states;
mod plugin_catalogs_off_the_window;
mod plugin_declares;
// The line of the Turn on card that says the places a plugin may fill (b2702).
mod plugin_places_card;
// The switch on a plugin's card that puts it into the lists of other plugins, and what a press of it chooses.
mod plugin_add_on_row;
// The sheet that a Thread theme file comes to on `Import theme`: what it holds and what is not in it, before anything is added.
mod thread_theme_sheet;
// The line of the Turn on card that says the blocks of an answer a plugin may draw.
mod plugin_blocks_card;
mod plugin_engines;
// A plugin that comes with Cursio: its card says so, has no Remove and asks nothing when it is turned on.
mod plugin_included;
mod project_workers;
// A plugin that was installed waits off: its line has the way to the card that says what it is and asks, and only that card turns it on.
mod plugin_review;
// The card of a plugin that the host would not turn on, because it was written again after the card was read, comes back as the plugin is now and says so.
mod plugin_read_again;
// The yes on that card names the folder that the card was made from, so that the host turns on that folder and no other.
mod plugin_pin;
mod project_tools_card;
mod row_in_sight;
mod lit_rows_walk;
mod doors_to_a_row;
mod lit_row_light;
mod agents_told;
mod remote_control;
mod font_cells;
mod pane_room;
mod line_height_row;
mod scrollbar;
mod ground_rows;
mod selection_ui_rows;
// The block `Color schemes` of the Appearance page: a heading and a strip for each mode, what a card writes, and what the heading says.
mod theme_modes_block;
mod keys_door;
mod visits_walk;
mod terminal_command;
mod settings_path_row;
mod this_mac_name;
mod compact_layout_row;
mod theme_pair_fit;
mod theme_modes_hostile;
mod rex_text_rows;
mod new_tab_row;
mod extended_palette_row;
mod app_links_rows;
mod cursor_trail_row;
mod sidebar_swipe_row;
mod switch_commands;
mod notify_grid;
mod style_cards;
mod miniature_follows;
mod miniature_hide;
mod rail_scene;
mod agents_find;
mod agents_profiles;
mod tabs_hide_row;
mod calls_row;
mod switch_carries_row;
// The line under the Computers page that says where the list is kept (`build134_rex_small_words`).
mod rex_words_page;
// What stands under the address box of the Computers page, in one line at the width of a small window (`build134_rex_small_words`).
mod computers_words;
mod updates_restart_later;
// What the Updates page keeps apart, and what it says a restart or an end of the panes would end.
mod updates_scopes;
mod updates_row_room;
// The versions that stand under the names of the Updates page, and the room that a line of them takes in a wide window.
mod updates_versions;
mod updates_rows;
mod small_job_model;
mod model_rows_row;
// The chips of the form of an Automation in the window, and the line under the field of the agent (build140, t2).
mod schedule_agents;
mod limit_go_on_row;
mod computers_ssh_names;
// The About page's switch that has Update press Return for the person (`build139_agent_update_follows`, t3).
mod agent_update_return_row;
// The choice `File icons`: Calm or Colour, after the shell icons (build148).
mod file_icons_row;
// An Automation that runs once, in the form and in the list (build145, t3).
mod schedule_once;
// What the Agents page says of an update that the window follows, in the words of the notice's list (b918, b916).
mod agents_update_said;
// What the Updates page says of an agent after a line that took or changed nothing, with the words of the run held or let go of.
mod updates_truth;
// The row of an update stands as the update does, whichever language its words were made in and whichever the page reads them in.
mod updates_kinds;
// What the Updates page offers for a copy that its card's lines cannot reach, and says for one whose way has not got the newest yet.
mod updates_reach;
// Where `Update` of Cursio's row goes: the window's own update where the build installs itself, the page of the release where it cannot.
mod updates_go;
// The page of a newer Droid, Devin CLI, Hermes Agent and dsh, one test for each kind of feed.
mod agents_update_feeds;
// The step of a script that types into a field of the form of an Automation (b893): the field is replaced, no text empties it, a field the form has not is refused.
mod automation_field_step;
// The two optional lines of that form: the free check under More options and the line of what the Automation is for.
mod automation_check_and_about;
// The kit's row and head (`build169_settings_kit_select`, k1): no control wider than 260 points at the right of a title, and one size of head on the Computers page.
mod row_kit;
// The select (`build169_settings_kit_select`, k2): a choice of four words or more is one chip and a list.
mod select;
// The kit's rules read off what the pages build (`build169_settings_kit_select`, k3): the cards of a page and the kinds of control at rest.
mod kit_rules;
// The form of an Automation in the order a person thinks it, and a foot that stays (build171_automation_form_calm, f1).
mod schedule_form_order;
mod schedule_form_when;
mod schedule_list_next;
// Appearance, calmed (`build170_settings_pages_calm` p1): Light and Dark are one control each, the cards are eight rows or fewer, the pictures end inside their card at 350.
mod appearance_calm;
// Buttons and a line of help, calmed (`build170_settings_pages_calm` p2): one filled button on About, one kind of Set up, one line of help under Profiles.
mod buttons_calm;
// Notifications, calmed (`build170_settings_pages_calm` p3): the sentence under the grid of states is one line.
// Shortcuts, calmed (`build170_settings_pages_calm` p4): the `+` of a row is drawn for the row under the pointer or in focus, the presets come first.
mod shortcuts_calm;
// Terminal and Projects, calmed (`build170_settings_pages_calm` p5): no card of more than eight rows or with no head, Scroll speed is one chip, no head over one row.
mod terminal_calm;
// What the Keyboard page says of sequences, key modes and the programs that keys run (k4 of build184).
mod keyboard_extras;
// The font rows of the Terminal page are two cards, none of more rows than the rule allows (b3894).
mod terminal_cards;
// The folds of the Terminal page: the page and the table of the search put every row in the same fold.
mod terminal_fold_rows;
// The row `Scheme editor` of Appearance: one button that asks the window for the sheet that edits a colour scheme (build185; the second, `New scheme...`, went with his A1163d).
mod scheme_editor_row;
// The choice `Tab list side`: Left or Right, in the group of the list (`tabs_side`, build187, b673).
mod tabs_side_row;
// The four cards of `Tab position` (a small window for each place, a word under it), the one row that says where the tabs stand: no row `Tabs` beside it, and no note under the card of the tab list.
mod tab_position_cards;
// The row of About that says how the server stands (his A1119): a word for what the window was told, with `Open` where the server is not of this build; no line over the list of pages.
mod server_status_line;
// The quiet word of a row of the Agents page, `Heard 2m ago` or `Not heard yet` (build195, h4).
mod agents_heard_row;
mod agents_health;
mod agents_health_install;
mod agents_health_fix_buttons;
mod agents_health_fix_said;
mod agents_health_fix_each;
mod agents_health_fix_adapter;
// The adapter of an agent that a person puts on is fetched at once, and the row of the agent says so while it goes and why where it failed.
mod agent_adapter_fetch;
mod agents_health_comes_back;
mod agents_refused_line;
mod agents_press_keeps;
#[cfg(unix)]
// The card of an agent whose version is known not to work: `Needs an update` and an Update that types the card's line (`fix292_pi_card_honest`, A677).
mod agents_outdated_card;
// The row `Agent icons` says what the stack of cards is, and is found by the words that a person looks for it by (`build201_tabs_calm` t2, A667).
mod agent_icons_words;
// The label of a page in the list of pages is one line inside its row in every language, and a label that is too long for the row ends at a whole word.
mod rail_labels;
// The row `Server` of About: what holds the panes, and the one line and the button that stand only where the server is known to be older (`build281_about_server_row`).
mod about_server_row;
// The same row while the server turns into this build in place, after it did, and when it would not.
mod about_server_turn;
// The question that the row asks before it ends the panes and what it says after the yes (one ask, counted as it opens).
mod about_server_ends;
// The General page, first in the list: its four rows and where scripts find them, and the rows that Appearance no longer has (`build242`, item 3).
mod general_first;
// The row `Bar when the list is away` is gone (his A1163d): the tests say that the page has none, and that a search for its title or its words lands on `Tab list`.
mod chrome_away_row;
// What Appearance says in a person's own window over a config with no word of the bar, the tabs or the look (his A960, A979c and A979e), and in a window that a script drives.
mod own_window_defaults;
// The one row `Tab list` that took the place of `Sidebar swipe` and `Auto-hide the tab list` (his A980b).
mod tab_list_row;
// The lead under the title of each page as the window draws it, the strip of a narrow window, and the compact card with none (`design51`, his A835).
mod page_leads;
// The one line that pi's row has when pi is here: its tools are kept by pi-acp and not handed to pi (b2086).
mod tools_every_agent;
mod tools_pi_note;
// The switch `Cursor glow` of the Terminal page (b2511).
mod cursor_glow_row;
// The switch `Smooth cursor movement` of the Terminal page.
mod cursor_glide_row;
// The switch that begins a PC's Keyboard page and sets the three keys that work from any app, which a PC does not have at the start (b1929).
mod pc_keys_row;
// The row `Stay quiet in a Focus` (b2336, his A994).
mod focus_mute_row;
// A Computer whose login ssh could not make without asking has `Set up in a Terminal tab` in its strip, which types its ssh line into a new tab and does not run it.
mod computers_set_up;
// The row `Web links` of the Terminal page: two words that write the key `web_links`, found by the words a person looks for it by.
mod web_links_row;
// The row `Sound volume` of the Notifications page, the fourth of its first card and above the grid (b2025): Quiet, Normal or Loud.
mod sound_volume_row;
// The row `Text contrast` at the end of the look's rows of Appearance (b2025): Normal or Higher.
mod text_contrast_row;
// The switch `Tint bars` (once `Tint with theme`) after it (b3480): whether the colours of the look are on the surfaces of the window itself.
mod tint_with_theme_row;
// The row `Text smoothing` of a Mac's Appearance page (b2899): how pale text is drawn on a dark look, from the next start.
mod text_smoothing_row;
// The row `New Thread starts with` at the end of the card `Profiles` of the Agents page: a profile by its name, or the agent used last.
mod default_profile_row;
// `Rename` and `Remove` on the line of each account of an agent, on the panel of the Agents page.
mod account_rename_remove;
// The row `Show what's left` of the Subscriptions page: every bar of a plan says what is left, or what is used.
mod limits_left_row;
// The row `Warn when a limit is near` of the Notifications page: the earlier line of a limit, once for each window of a plan.
mod limit_near_row;
// Gemini CLI at the one version where its hooks were seen not to run over ACP: `Needs an update`, the card's words under the row and no button.
mod agents_outdated_gemini;
// The Diagnostics page: its row in the list, what it says before the look at the computer and after it, the copy of the report, the folder of the logs and the plugins (b2609).
mod diagnostics;
// The live cards of the Diagnostics page: closed at first, the events, the GPU share, the connections and the console of the session server (b1708).
mod diagnostics_live;
// The row `Empty Thread background`: the picture and the name of the background in use and `Choose...`, which asks for the card (b2636, A1145).
mod thread_background_row;
// The card that chooses what stands behind the Threads, in a window of its own: its tiles, the kinds of look, the pointer and the keys that try and choose (A1145).
mod scene_card;
// What that card keeps of the pictures behind its tiles: each at the size of a tile, never at the size of its file (b4900).
mod scene_card_small;
// The same card while a plugin comes or goes under it: its list is made again, and the pointer is taken off a scene that is gone (b4917).
mod scene_card_changed;
mod scene_card_trials;
// The page `macOS permissions`: a row for each of Screen Recording, Accessibility, Microphone and Notifications, how macOS stands, and the button that asks and opens the pane (b2608).
mod permissions;
mod banners_refused_line;
// The setup of the capture of the window in front under those rows: the switch that is off, the leave to record the screen, and the key (b2604).
mod capture_setup;
// The row `Threads working at once` behind More on the Agents page: off until a number is asked for, a stepper, and a search that finds it.
mod work_limit_stepper;
// The rows `Send a message with` and `While the agent works` of More: two words each, found by the words a person looks for them by, and what a press picks.
mod send_keys_rows;
// The rows `Thread width` and `Wrap long lines` of More: three words and a switch, found by the words a person looks for them by, and what a press picks.
mod column_look_rows;
// The row `Close finished workers` of More, after `Workers open`: four words that are a select, the sentence that says what the time does, and what a press on a word picks.
mod helpers_close_row;
// The block `Custom instructions` of the fold `More` of the Agents page: one text for every agent, 4,000 letters at most (b2751).
mod custom_instructions_row;
// The row `Draw visuals in replies` of the Agents page, behind More: off until it is turned on, with the words that say what it is and that it has no network.
mod draw_visuals_row;
// The scenes that a plugin gives, in the list of the row `Empty Thread background` and the row of the steps under it (b2700).
mod scene_background_rows;
// Two plugins that give a scene of the same name: each of the two rows says its plugin (b2966).
mod scene_background_alike;
// The third word `Hidden` of the row `Tab list`, the switch of the window's width and the switch `Only online` of the Computers page: drawn where they belong, and a press picks the key (his A1046a-c).
mod rex_shape_choices_rows;
// The row `Show app icon` of General (b3176, his A1065a): the Dock, the menu bar or both on a Mac, and the tray switch on a PC; a press picks a word and the page reads it back.
mod app_icon_row;
// The card that asks to turn on a plugin of kind `luau` says it runs in the window and has no sentence about a program (b2707).
mod plugin_luau_card;
// The same card for a plugin that is data only (scenes and no code): no warning of code, the places that its manifest fills, the two buttons kept; and the card of code keeps its own.
mod plugin_data_card;
// The lines `In the + menu` and `Place in the + menu` of the frame of an agent: what the file says of the menu, and the list that a press of each picks.
mod agent_menu;
// The line `Thinking summaries` of the frame `Cursio in Claude Code`: off until the file says on, a press picks the other end, and no other agent has it.
mod thinking_summaries_row;
// The lines `Model id` and `Models in the list` under the Model row of the frame of an agent: a typed id written to the agent's table, and the chips that leave a model out of the lists of models.
mod agent_model_rows;
// The line `Program and flags` at the foot of the page of an agent: the field, `Use` and `Reset`, and what the dump says of the line that is saved.
mod agent_program_row;
// The rows `New Worktree command` and `Removal command` of the Projects page: two fields (one for a new Worktree, one before one is taken away), each with `Use` and `Reset` and a line, and what a press picks.
mod worktree_commands;
// The row `Worktree folder` of the Projects page: where the Worktrees of the Tasks are made, chosen with the picker and taken back with Reset (`worktree_dir`).
mod worktree_folder_row;
// The block `Branch prefix` of the Projects page: what the branch of a new Task begins with, edited in a field, `Use` and `Reset` (`worktree_branch_prefix`).
mod branch_prefix_row;
// The switch `Show ignored files` of the Projects page: whether the Files panel lists what git leaves out (`show_ignored_files`).
mod show_ignored_row;
// The row `Search engine` among the Browser's rows in `More` of the Tools page: the engine of the address field (`browser_search`).
mod browser_search_row;
// The row `Default zoom` among the Browser's rows in `More` of the Tools page: the zoom a page opens at (`browser_zoom`).
mod browser_zoom_row;
// The switch `Drop agent credit` of the Projects page: whether a merge leaves the agent's line out of its message (`merge_drop_agent_line`).
mod merge_line_row;
// The card `Help and feedback` of About: the guide, the list of settings, the way to tell what is wrong and the licenses, one button each.
mod about_doors;
// The two cards of About, the build and the help, and the way out apart; what Copy version copies is on the page.
mod about_build_facts;
// The row `Test notification` of Notifications: one button that asks the window for a banner and a tone of its own.
mod notify_test_row;
// The row `Filter` of Keyboard: a box that narrows the commands under it to those that have the words typed in it.
mod keys_filter_rows;
// A key typed into the row `Filter` (`cmd+k`): the commands that have it, in each place it is bound, and the line that says none does.
mod keys_filter_chord;
// The card `Ask first` of General: three switches that make a press that takes something away ask first.
mod ask_first_rows;
// `Rename` under the line of a computer of the list: the box, the pick that names both names, and the name that another computer has.
mod renaming_rows;
// The word `Automatic` of the row `Language` of Dictation: it goes by the keyboard that is in use, and a press on it writes `auto`.
mod dictation_language_rows;
mod speech_rows;
mod speech_local;
// The row `Input device` of Dictation: the door to the Mac's Sound settings, where the microphone is chosen.
mod dictation_input_row;
// The four rows of what each state sounds like, with a Play button for each, under the grid of the Notifications page (b3507).
mod sound_tone_rows;
mod notify_play;
// The test of the microphone, the language and the recognizer on the page of Dictation: what it does, and what it never does.
mod dictation_try;
// What the same card says and offers for each failure that the recognizer gives once it listens: Dictation that is off, a recognizer that was cut off, no speech.
mod dictation_trouble;
// The block `Corrected words` of Dictation: a line for each entry, change and remove with the way back, what the file would refuse, and the search over the list.
mod voice_terms_page;
// The same page drawn as Windows draws it, over a PC of stand-ins: its rows, what the card says of the language that is set, and the way to where what is missing is mended.
mod pc_dictation;
// The row `Call mode` of Dictation, behind More: how the next call begins, a press on either word picks it, a PC has it too, a search finds it and the fold opens for a file that says hold.
mod call_mode_row;
// The switch `Key sequence hints` of the Keyboard page (b3178): on until the file says `chain_hints = false`, and a press picks the other end.
mod chain_hints_row;
// What the Keyboard page says of a key that the system keeps: told once under the row, with who has it, and still given (b3550).
mod keyboard_reserved;
// What the Keyboard page says of the keys that run several commands: a card for them, a search that finds it, none of it for a file that has none (b3659).
mod keyboard_commands;
// The row `Limits under tabs` of the Usage and limits page (b2837): under `Show what's left`, one switch for the line of limits at the foot of the list, found by what it is about.
mod limits_in_list_row;
// The row `Offer to compact a quiet Thread` of the Agents page, behind More (b2837): off until it is turned off, found by what it is about, and what a press picks.
mod offer_compact_row;
// The row `Fence OpenCode, omp and Pi` of the Agents page, behind More, after `Offer to compact a quiet Thread` (b1702): off until it is turned on, found by what it is about, and what a press picks.
mod fence_agents_row;
// The Accounts page (b2756): each agent's accounts in the order the rotation tries them, a bar for each window an account was told, and `Sign in again` that moves nothing.
mod accounts_page;
// The accounts of an agent put in an order by hand or with the keys: the store keeps it and the card, `Next in line` and the rotation follow it.
mod account_order;
// The Accounts page at the second a window of a limit resets, and a read that comes late: the card, `Switch account` and the account of a project say the same, on a clock that the test sets.
mod accounts_reset;
// `Sign out` beside `Sign in again` on the Accounts page: asked once, then the agent is asked over its own protocol where it says it can, and its own line or screen is typed in a new tab where it does not.
mod accounts_sign_out;
// The frame `Allowed` of the page of one agent: its own rules from its file where the card holds the place, `Not read yet` and the word of its own screen where not, and what Cursio allowed for the Thread in front with a `Forget` for each.
mod agent_page_allowed;
// The fold `The rules, one by one` of that frame: shut when the page opens, pressed it lists the file's rules with their answers in the words that are safe to show, and the row `Sandbox` where the file sets it.
mod agent_page_rules;
// The one row of motion (his A1163d: `Reduce motion` is gone from the page, and the key the file has had since b269 is read as ever): the page has `Animation style` and no second row, and the readout and the search still know the file's word.
mod motion_one_row;
// The row `Diff colours` of the group `Window style`, after `Animation style`: Standard, Colour-blind and High contrast, a press picks a word, and what a change is drawn in.
mod diff_colours_row;
// The row `Glass amount` under the two cards of `Interface style`: a stepper from -4 to 4, `0` the Glass as it was; a press picks the next step, and the file says how far the glass goes.
mod glass_amount_row;
// The row `Stroke weight` of `Spacing and weight`, under `Font style` (the weight, `Thicker text` and `Thinner text` were three rows of it; his A1163d): Thinner, Normal and Thicker; a press picks the word of `font.stroke_weight`, and a pane is drawn by it.
mod font_stroke_weight_row;
// The switch `Hide private info`, a row of General: a press picks `hide_private`, and the search finds it.
mod hide_private_row;
// The rows `Code font` and `Code size` in the card `Code` under the font of the Terminal page: a choice of a family and the arrows of the size pick the keys of `font`, and the search finds them.
mod code_font_row;
// The family of the Terminal font: one select of the families the Mac lists, in place of a chip for each.
mod font_family_select;
mod font_style_row;
// The row `Interface font` after `Compact layout` on the Appearance page: a choice of a family picks `ui_font`, the list ticks the one the file names, and the search finds it.
mod interface_font_row;
// The row `Button order`, the last of the card `Tab list` on the Appearance page: a press on one of its two words picks `list_buttons`, the readout says it, and the search finds the row.
mod list_buttons_row;
// The block `SSH agent` of the Computers page: the choice (b3513) and the rows that the items after it add to the block.
mod ssh_agent;
// His A1119, the Computers page: the card of the list that says what it is for while this Mac is the only computer, and the block `SSH agent` with no computer.
mod computers_empty;
// What the open part of a computer lets a person choose: the picture (b3510), the field over the list (b3511), the switch for the list of the tabs (b3512).
mod computer_looks;
// The row `Pane head` at the end of the look's rows of Appearance: Always, On hover or Hidden; a press on each picks it, and the search finds the row.
mod pane_head;
// The flash of a refusal over the well of a field that is refused, which ends and which a window that wants no motion has not (b3414).
mod refusal_flash;

// Settings, Diagnostics: the group `Storage` (b3375).
mod diagnostics_storage;

// Settings, Dictation: the block `Words that send` (b3379).
mod send_words_row;
#[cfg(any(target_os = "macos", windows))]
mod voice_models;
// The switch `Keep palette text` of the Keyboard page (b3632): off until the file says `palette_keeps_text = true`, and a press picks the other end.
mod palette_keeps_text_row;
// The switch `Panes in palette` of the Keyboard page: off until the file says `palette_panes = true`, and a press picks the other end.
mod palette_panes_row;
// The table of the doors of the palette is what the pages list, and a door takes its page to its row and lights it (b3180).
mod setting_doors;
// The step `Install updates` of the row `Update automatically` of the Updates page (b3517, b6167): a PC's alone, on until the file says `install_updates = false`, and a press on a step picks what the keys say for it.
mod install_updates_row;
// The row `Notification position` of the Notifications page (b3506): where the line that says what the window did stands, one of six places, in a list under a chip.
mod notice_position_row;

// The small Reset beside a row whose value is not the default (b3476): a number or a choice that was moved has it, a switch never, and a press takes that row's keys out of the file.
mod reset_rows;

// A link to one setting from the menu of a found row (b3477): the right button offers it, a press copies it.
mod row_link;

// The filters of the search, `@changed` and `@project`: their lines, where a press goes, and the Reset of a line.
mod search_filters_window;

// The row `Use trackpad gestures`: one switch over the pinch of a pane and the swipe of the tab list (b3489).
mod trackpad_gestures_row;

// The sheet `Move settings` (General, More): what is saved to a file, what a file from another computer would change, and what Apply and Undo write.
mod transfer_flows;

// The same sheet where two rows meet over a key and the warning comes and goes, where the keyboard stands when a button goes with its press, and where the system's panel answers late.
mod transfer_conflicts;

// The row `Show window on launch`: whether the window opens when Cursio starts, a Mac's (b3493).
mod show_window_row;

// The way to the docs at the foot of the list of pages (b3523).
mod docs_link;

// The number on a page of the list that has something to look at (b3524).
mod page_badges;

// The rows `Log level` and `Logs` (with `Open log`, once `Window log`) of the Diagnostics page (b3638).
mod log_level_row;
// The picture of a tab's marks under the heading `Icons` of the Appearance page (b3327): drawn, with three cards, over the rows that choose the marks.
mod tab_icons_preview;
// The row `Sidebar text size`, the last of the card `Tab list` on the Appearance page: a press on an arrow picks the size one point away, none is the system's size, and the search finds the row (b3485).
mod sidebar_text_row;
// The commands of the palette that the table of keys writes no row for stand on the Keyboard page, take a recorded key, and are none of what a search lists (b3549).
mod keyboard_more;
// The Undo of a key put on a command on the Keyboard page: the note under the row, the button beside its keys, and the one pick it writes (b2510).
mod keys_undo;
// A Reset of a command's keys pressed with a key keeps the keyboard on the command (or in the box `Filter` that no longer lists it) and the row in sight when the lines over it that told of a clash go; a control that goes while it has the keyboard gives it back to the window.
mod keys_reset_keyboard;
// The two caps on the Worktrees of Tasks in Settings, Projects (b3715): two steppers that are off until the file says a number, and the words that the search finds them by.
mod worktree_caps;
// The switch and the number of the clean-up of a Task that nobody has used (b1554), and the four rows of the clean-up where `This project` is chosen.
mod idle_rows;
// The row `Tab status` of the first card of the Appearance page (the rows `Activity in tabs` and `Words on tabs` made one): the dot and the words as one choice that writes both keys.
mod tab_status_row;
// The row `Tab icon tint` of the card `Icons`: Off, Accent or Terminal.
mod tab_icon_tint_row;
// The row `Shell icons` with its fourth word, Ink: a chip and a list under it.
mod shell_ink_row;
// The row `Tab icon count` of the card `Icons`: a number between two arrows, from one to five.
mod tab_icon_count_row;
// The switch `Pane glass` of the Appearance page: the page draws it and a press writes the one key.
mod pane_glass_row;
// The Command line row on a Windows (b3095): where the `cursio` of the PATH is, or that it has none, and no button.
mod command_line_windows;

// The row of an automation: the mark of the agent that it starts and the small chart of its last runs (b3714).
mod schedule_runs;
// The row `Send now on a waiting message` of the Agents page, behind More: a pill of two words that picks `queue_send_now`, and the fold that opens when it is not as it starts.
mod queue_send_now_row;
// What a screen reader is told of the choices of the Settings: the cards of the theme and of the tabs and the rows of an open list say their words and whether each is the chosen one.
mod spoken_choices;
// The row `Highlight active pane` of the Terminal page: its list (off, or a colour) and the stepper of tenths pick their keys, the dump says them, and the search finds the row.
mod focus_line_rows;
// The row `Animation style` of Appearance, the one place of motion: Snappy, Natural and Off pick `animation_style`, the dump says it, and the search finds the row.
mod animation_style_row;
// The row `App icon artwork` of General, right after `Show app icon`: Automatic, Light and Dark pick `app_icon_art`, the dump says it, the search finds it, and a Windows page has none.
mod app_icon_art_row;
// The tiles of the icon's artwork on General (his A1119). The updates are the Updates page's now: `updates_rows.rs`.
mod general_updates;
// The list `Your schemes` and the field over it (b3509): the looks of a person's own, narrowed by what is typed.
mod own_themes_window_tests;
// The row `Diff view` of More, after `Wrap long lines`: unified or split, what a press picks and writes, and the fold that opens for `split`.
mod diff_view_row;
// The row `Thread text size` of More, after `Wrap long lines`: how big the agent's words are in a Thread, what a press picks and writes, and the fold that opens for a step that is not Normal.
mod thread_text_row;
// The row `Suggest next message` of More, after `Diff view`: the switch of the grey prediction in the empty field of a Thread, what a press picks and writes, and the fold that opens for `false`.
mod suggest_next_row;
// The two rows after `Suggest next message` in More: `Pin the message at the top` and `Pin the to-dos at the top`, the cards that stick to the top of a Thread: what a press picks and writes, and the fold that opens for `false`.
mod sticky_cards_row;
// The row `Show the windows the agent looks at` of More, after `Pin the to-dos at the top`: the switch of the card of the windows an agent looks at while it works with a computer, what a press picks and writes, and the fold that opens for `false`.
mod computer_card_row;
// The block `Commit and pull request asks` of More, after `Custom instructions`: the words of the two asks of the Changes view, and the fold that opens for a file that has words for one.
mod ask_words_row;
// What the three text areas owe the file when the window goes with the keyboard still in one (`typed_picks`).
mod typed_before_close;
// What the three text areas keep in a draft while the words are not the file's yet, and what the window after a kill starts them with (`typed_kept`).
mod typed_kept_window;
// The row `Project order` of Appearance, after `Model under Threads`: how the projects stand in the tab list, what a press picks and writes, the place of the row and the words that find it.
mod project_order_row;
// The row `Trail style` of the Cursor rows of the Terminal page and the sample under them: ten looks, the one key, the cursor that hops when a look is picked (b3458).
mod trail_style_row;
// The row `Bold and italic` after `Cell width`: which of the two faces a program's text is drawn in, and whether the missing ones are drawn by hand (b3496; the switch of forcing is its middle word since his A1163d).
mod font_bold_italic_row;
// The row `Toolbar`: the sentence of `Hidden`, which takes the way back out of sight, is drawn under the row.
mod toolbar_hidden_sentence;
// The form of a profile has the menus of the page of one agent for its model, effort and mode (b2925, design69 item 10, d69_place = B): a pick is a word that Add writes, and another agent has other words.
mod agents_profile_menus;
// The switch `Show tips in a new Thread` behind More on the Agents page (b3395): on until the file says off, a press writes its key, a file that says off opens More, and a search finds it.
mod show_tips_switch;
// The fold `Editor for a kind of file` of the Projects page (`[editor_kinds]`): shut until a kind is named, a choice for each kind, a pick that writes and one that takes the key out.
mod editor_kinds_row;
// The fold `Your projects` of the Projects page: a name and a logo for a project (`[projects."/folder"]`), shut until one is given, a form with `Use` and `Use the folder's name`, a name that is too long refused.
mod your_projects;
// The end of the fold `Your projects`: where a project is set up, `Remove` that asks first and names what stays on the disk, the projects that were taken out and `Put back`.
mod your_projects_remove;
// The rows that say where a project is set up: its folder, the config file its table is kept in, and where its Worktrees are made (`project_setup_lines`).
mod your_projects_setup_rows;
// One account for a project, the last row of the account block of an agent on the Agents page: a project, the account it works on, and the readers that read it there.
mod account_project_row;
// The three rows of how the panes stand, under the rows of the panes on the Terminal page: the surface (cards or a sheet), how far the lines of a sheet run and their tone (b3440).
mod sheet_rows;
// The row `Use Display P3` of the Terminal page (b3498): a Mac's switch, on until the file says `display_p3 = false`; a press picks the other end, and a Windows page has no row for it.
mod display_p3_row;
// The row `Import theme` of the Appearance page: a button for the file panel, and what a file that is chosen comes to (b3521).
mod theme_import_row;
// A theme of VS Code chosen on `Import theme` is handed to the window to be looked at and nothing is written; an answer of the file panel for an earlier press is not read.
mod theme_import_review;
// The red line that says a change could not be made: under the head of the page and above its rows.
mod problem_line;
// The row `Color schemes` of the Appearance page: a strip of cards, a pocket for each page, and what a press on either comes to (b3478).
mod theme_carousel_row;
// The keys of a strip of looks: an arrow shows the look on the window and picks nothing, Enter keeps it, Escape or another page puts the window back.
mod theme_carousel_try;
// The banner at the top of the Keyboard page while the file's keys have a problem (b3525): the title counts, the words name the slip, the link opens the file.
mod banner;
// The caption under the row `Animation style` (b3447): the row says that animation is disabled while the style is Off or the window moves less, and the search's copy says the same.
mod animation_caption;
// The switch `Folder for a Thread with no project` behind More on the Agents page (b3799): on in a person's own window until the file says off and off where a script drives, a press writes the other end, a file that moves it opens More, and a search finds it.
mod scratch_threads_switch;
// The switch `Show the status bar in a Thread` behind More on the Agents page (b3559): on until the file says off, a press writes its key, a file that says off opens More, and a search finds it.
mod show_status_bar_switch;
// The row `Option-click moves cursor` of the Terminal page (b3631): on until the file says `alt_click_moves_cursor = false`, a press picks the other end, and a search finds it.
mod alt_click_row;
// The card of the settings as it is drawn in the windows of a person, and the column of the page of an agent in it (his A1085j).
mod sheet_room_drawn;
// The row `Show agents that run outside Cursio` of the Rail page (his A1107a): off until the file says on, a press picks the other end, the sheet takes up a change, a search finds it, and Russian has its words.
mod rail_outside_row;
// The row `Task budget` of the Usage and limits page (b1721): off until a number is asked for, the steps, the minus that turns it off, and the search.
mod task_budget_row;
// The page `Set up this PC` (b2449): a page of a Windows PC and not of a Mac, the four steps by what the look found, the Copy buttons, the search, and the same page in Russian.
mod pc_setup_page;
mod pc_setup_walk;
mod schedule_preview;
// The same card on Windows, where a folder is a path with a drive and may be spelled in more than one way.
mod schedule_preview_windows;
// The row `Check spelling while typing` of the More of the Agents page: off until the file says on, and a press picks the other end.
mod spell_check_row;
// The one quiet line at the end of the page of the computers when git is much slower than its work needs: a PC draws it, only while that is so.
mod computers_git_slow;
// The row `Put-away windows` of the Terminal page (b4149): the corner of the strip of the floating windows that are put away, four words in a list under a chip, one key written, and a search that finds it.
mod put_away_row;
// The row `Back and forward` of the Appearance page (b4145): off until the file says on, a press picks the other end and writes only its key, and a search finds it.
mod nav_buttons_row;
// A number pulled sideways (b4157): a step for each six points, Shift and Option, the ends of the range, a press that does not move, Escape, and a stepper with no walk.
mod number_drag;
// A wheel over a text area that is full goes on to the page behind it where the text is at its end, and moves the text while it can.
mod wheel_over_text;
// `Disconnect` and `Connect` on the Computers page (b4147): the button under a held computer's line, the word and the `Connect` of one on the list of the disconnected, and what each press asks for.
mod computers_disconnect;
// The strip of three sample tabs over the rows of the tab switches (b4156), on the Appearance page and on the Rail page: a row or a column by where the tabs stand, and the sign of work, the word,
// the x and the stack of cards by the switches.
mod tab_strip;
// Every page drawn in Russian has its controls under the names they have in English (the names are made of the English of the titles, `i18n::source`).
mod russian_names;
// The name of a row and the line under it, on every page drawn in Russian, are the table's words and never an English text that the table has a row for.
mod russian_rows;
// The table of the search and the doors of the palette, in Russian: the table gives the names and lines that the pages draw, a door finds its row by its Russian name, and a synonym finds its row.
mod russian_search;
// The rows of the Quick Terminal on the page of the keys: the switch alone while it is off, the seven rows under it while it is on, what each picks, the key's refusal, the search, and none on a PC.
mod quick_terminal_rows;
// `settingstyping` types into the field of the settings that has the keyboard: a one-line field of the kit and a text area, and into nothing where no field has it.
mod type_in_focus;
// The older titles of the rows that were joined each find the row that took their place (his A1163d): a person who types one, and a script, meets ONE row
mod older_titles_found;
// The two sheets that take Cursio out (b4685): `Take Cursio out of all my agents` at the foot of More and `Remove Cursio from this Mac…` in About: what each says before it begins, the order of the steps, what it says of each agent after, and the one button at the end of the second.
mod leave_sheets;
// What the sheet that takes Cursio off this Mac says it leaves before the press, and where its keyboard stands.
mod leave_stays;
// What the same sheets say before they begin of the steps after the agents, a size that cannot be read, a step that is tried again alone, a second removal, and the app that is asked for again at the last button.
#[cfg(unix)] mod leave_again;
// The three settings of the plans stand at the end of the plan part of the card of an agent that tells a plan, and a door to one lands on the card of that agent.
mod plan_settings_on_card;
// The sheet that takes Cursio off a PC, as a PC speaks it: the row, each state of the sheet, and the one button that starts the uninstaller of Setup, has a zip's folder moved to the Recycle Bin, or only shows the folder.
mod leave_pc_sheets;
mod bring_in_sheets;
mod reader_nodes;
// Where a search takes a person and the way back: a row that Return found has the keyboard and is told to a reader, and Back and Forward bring a place back as it was left, with no new place for a letter typed.
mod search_arrival;
// What this visit changed, as the strip lists it and the Undo puts it back, on a stand-in for the shell's writer.
mod changed_visit;
// The cards of the agents that say what they used in their own screen (Cursor Agent, Devin, Gemini CLI, Grok, OpenCode): the page names the command and the way to the screen, and asks nothing (b4767).
mod subscriptions_own_usage;
mod usage_door;
// `Restore all defaults` of the Keyboard page asks first, as the Reset of the Browser does: the first press picks nothing, the second puts the keys back, and anything else on the page drops the question.
mod keyboard_restore_asks;
// The words of every choice on every page, drawn in a window that speaks Russian, are the table's words and never an English text that the table has a row for (b4922).
mod choice_labels_russian;
// The one row of the extended palette is on the Appearance page and not on the Terminal page, and a search lights it there (b5001, then one row for both families).
mod extended_palette_one_row;
// A key that is held repeats and a repeat is nobody's second press: an Enter held on a link of the foot of a page asks for the file once (b5259).
mod held_key;
// The Agents page looks again at what is installed when the window comes back, when a command ends in a pane and when the page is shown.
mod agents_look_again;
// The rules and the keys of an agent's own file that a press on its page changes (b5527): Cursor Agent's rules with `Remove` and `Undo`, its Vim keys and thinking, pi's theme and hiding of thinking.
mod agent_page_file_writes;
// The row `Official build` of the About page: whether the program that runs is the one that the release published, in one line.
mod about_official_row;
// The icon of Cursio to drag into the list of System Settings, on the rows of Screen Recording and Accessibility (b5210).
mod permissions_drag;
// A row for the microphone and one for the speech recognition, and how each stands: refused, kept off by a profile, switched off while Cursio ran, or out of reach of this copy.
mod permission_states;
// The same page where macOS says no to Screen Recording for the copy that runs: a leave that waits for a reopen, a refusal, a check that could not be made, and an answer that comes late.
mod permission_screen_behind;
// The page of the updates asks the window to look again when it is opened with no answer on it.
mod updates_look_again;
// The page of the updates asks the window to read the versions of the agents again each time it is opened.
mod updates_read_again;
// The two resets behind `More` on the Diagnostics page ask once before they act, and a look at the computer drops a question that is open.
mod diagnostics_resets;
// The first card of the Diagnostics page lists what is not as it should be, above the checks, with one button for each fault that changes nothing by itself; the report is read before it is copied.
mod diagnostics_attention;
// The findings about Cursio's integration with an agent (Hermes with an older block, Codex with no hooks): one phrase each, the sheet of that one agent over the page, and no button where the window keeps its data apart.
mod diagnostics_integration;
// The look again at the head of the Diagnostics page.
mod diagnostics_head;
mod diagnostics_report;
// The lines that a search found take the chords of the ends and the pages from the field above them, and the field keeps its caret.
mod list_ends;
// The line under a row whose name cannot say its states is drawn, for each row that the tables of the pages name.
mod drawn_lines;
// What a row says after a press that starts work, button by button: the press is taken at once and each end of the work puts the row in a state of its own.
mod press_truth;
// The quiet strip of the Keyboard page about default keys that an update changed: the list with the old and the new key side by side, the same two answers as the line at the foot of the window, and Undo.
mod shortcut_change;
// The end of the command in the tab that `Set up in a Terminal tab` opened asks that Computer again, as `Check` does, and its row says what comes back.
mod computers_set_up_ends;
// A forward that was refused a login has `Set up in a Terminal tab` in its row, which types the line for that forward alone and asks no other.
mod computers_forward_set_up;
mod computers_asked;
// One card for each agent: the accounts and the plan of an agent are parts of its card, and the two pages that held them are out of the list and open the page of the agents.
mod one_card;
// The Updates page while the wait for a server that said nothing runs out: one timer draws it again when the wait ends, and none runs while nothing waits.
mod kept_answer_tests;
// `Copy details` on a failed row of the Updates page says `Copied` once the words are on the clipboard, and offers the copy again for a fault that reads another way.
mod updates_copy_details;
// A removal of a plugin that was said yes to: the card's own Remove waits where it stands, says why the plugin stayed, and is not asked twice.
mod plugin_remove_waits;
// The Updates page keeps its controls and its rows where they were while a look or an update goes from one state to the next.
mod updates_steady;
// A button that changes its own word keeps its box, and what stands beside it keeps its place.
mod label_swaps_steady;
// The keys and buttons that put typed words away ask first, or can be taken back: the Automation form's Cancel, Escape and ways out, Escape in a field, the Reset of a text area.
mod leave_words;
// The switch `Plan without asking` of the Tools page, the last row of More: off until the file says `true`, a press picks the other end once, and a search finds it.
mod mode_switch_row;
