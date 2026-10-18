//! The settings in GPUI's test context: where the cards, the pictures to choose a look by, the dots of the colour scheme, the pages
//! down the side and the lines that open the advanced settings are drawn, and what a click on them does. Nothing is started and
//! nothing is written: no pane, no agent, no computer is asked, and what a click chooses is only heard from the window.

use super::*;
use crate::config_edit::ScheduleFields;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The window's controls are known to one registry for the whole process: one window at a time reads it.
use crate::probe::{WindowGuard, lock_window};

/// Where a control was drawn, in points: its left and top edge, and its width and height.
#[derive(Clone, Copy, Debug, Default)]
struct Spot {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Spot {
    fn right(self) -> f32 {
        self.x + self.w
    }
    fn bottom(self) -> f32 {
        self.y + self.h
    }
    /// Half way down.
    fn middle(self) -> f32 {
        self.y + self.h / 2.0
    }
}

/// Every control a frame drew, by name.
struct Drawn(BTreeMap<String, Spot>);

impl Drawn {
    fn at(&self, name: &str) -> Spot {
        self.0.get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn; what is: {:?}", self.0.keys().collect::<Vec<_>>()))
    }
    fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }
}

/// Two numbers that are the same to the eye: the layout rounds to a half point, and `probe::all` formats bounds with `{:.0}`.
fn same(a: f32, b: f32) -> bool {
    (a - b).abs() <= 2.0
}

/// The settings on `page` with this config, in a window that is as GPUI's test platform gives it. The card is 680 points high there:
/// the page under its head is 606.
fn settings_window(cx: &mut TestAppContext, page: Page, config: &Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let guard = lock_window();
    LAST_PAGE.store(0, std::sync::atomic::Ordering::Relaxed);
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
        })
    })
    .expect("the window is open");
    (guard, handle, view)
}

/// A frame is drawn twice (a scrolled body knows its length one frame late), and the controls it drew are read.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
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

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str) {
    let (x, y) = (0..4)
        .find_map(|_| {
            crate::probe::centre(name).or_else(|| {
                drawn(cx, handle);
                crate::probe::centre(name)
            })
        })
        .unwrap_or_else(|| panic!("{name} is not drawn"));
    let position = gpui_kit::point(px(x), px(y));
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::MouseDownEvent {
                button: gpui_kit::MouseButton::Left,
                position,
                modifiers: Default::default(),
                click_count: 1,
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
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// How long the page is, as the body that scrolls and how far it goes say.
fn page_length(cx: &mut TestAppContext, view: &Entity<SettingsView>, body: Spot) -> f32 {
    body.h + cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y))
}

#[gpui_kit::test]
fn the_pictures_of_a_look_are_cards_of_one_size_side_by_side_inside_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let body = boxes.at("settings-body");
    let theme = ["theme-dark", "theme-light", "theme-auto"].map(|name| boxes.at(name));
    let tabs = ["tabs-layout-horizontal", "tabs-layout-vertical"].map(|name| boxes.at(name));
    for row in [&theme[..], &tabs[..]] {
        for pair in row.windows(2) {
            assert!(same(pair[0].w, pair[1].w) && same(pair[0].h, pair[1].h), "{pair:?}: not one size");
            assert!(same(pair[0].y, pair[1].y), "{pair:?}: not on one line");
            assert!(pair[0].right() < pair[1].x, "{pair:?}: not apart, in the order of the words");
        }
        assert!(row.iter().all(|card| card.x >= body.x && card.right() <= body.right()), "{row:?}: outside of the page");
    }
    // The pictures of the tabs are of the same size as those of the theme, and come after them.
    assert!(same(tabs[0].w, theme[0].w) && same(tabs[0].h, theme[0].h));
    assert!(tabs[0].y > theme[0].bottom());
    // A picture is a window that is wider than it is tall, with its word under it.
    assert!(theme[0].w > theme[0].h);
}

#[gpui_kit::test]
fn the_dots_of_the_colour_scheme_are_on_the_line_of_the_button_that_opens_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let (dots, button) = (boxes.at("settings-scheme"), boxes.at("theme-picker"));
    assert!(dots.right() <= button.x, "{dots:?} is not left of {button:?}");
    assert!(same(dots.middle(), button.middle()), "{dots:?} and {button:?} are not on one line");
    assert!(dots.w > 0.0 && dots.h > 0.0);
}

#[gpui_kit::test]
fn a_click_on_a_picture_is_the_choice_it_shows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let picked = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let heard = picked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::Pick(pick) = event {
                heard.borrow_mut().push(pick.clone());
            }
        })
    });
    drawn(cx, handle);
    for name in ["theme-light", "theme-auto", "tabs-layout-vertical", "tabs-layout-horizontal", "theme-dark"] {
        click(cx, handle, name);
    }
    assert_eq!(
        *picked.borrow(),
        [
            Pick::Theme(ThemeChoice::Light),
            Pick::Theme(ThemeChoice::Auto),
            Pick::Tabs(config::TabsLayout::Vertical),
            Pick::Tabs(config::TabsLayout::Horizontal),
            Pick::Theme(ThemeChoice::Dark),
        ]
    );
}

/// The scripts of the e2e suite click `ctl NAME` where a control was last drawn and never scroll to it: what they click first is in view
/// on the page of the window they run in, and what they click after the page was taken to its end is near that end. The numbers are
/// what the page was before the pictures came, as far as those controls go (`scale_gui.sh` runs in a window 700 high, where the page
/// is 543 high; `settings_gui.sh` takes the page to its end and clicks the size of the text). A restyle that moves a control
/// further from where its script looks says so here, and not in a run that is three minutes long.
#[gpui_kit::test]
fn what_the_scripts_click_on_the_appearance_page_is_where_they_look_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let body = boxes.at("settings-body");
    let page = page_length(cx, &view, body);
    const PAGE_AT_700: f32 = 543.0;
    for name in ["theme-light", "theme-picker", "glass", "ui-scale-up", "density-compact", "density-comfortable"] {
        let seen = boxes.at(name).bottom() - body.y;
        assert!(seen <= PAGE_AT_700, "{name} ends {seen} down the page; a page of 543 shows no more");
    }
    for (name, was) in [("size-up", 542.0), ("font-menlo", 482.0)] {
        let spot = boxes.at(name);
        let from_the_end = page - (spot.middle() - body.y);
        assert!(from_the_end <= was, "{name} is {from_the_end} from the end of the page; it was {was}");
    }
    // The import, which is an act and not a setting, is the last thing on the page.
    let last = boxes.at("import-terminal");
    assert!(boxes.0.iter().filter(|(name, _)| !name.starts_with("page-") && !name.starts_with("settings-")).all(|(_, spot)| spot.y <= last.y + 0.5));
}

#[gpui_kit::test]
fn the_advanced_line_opens_and_shuts_what_is_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    drawn(cx, handle);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-100.0)));
            cx.notify();
        });
    })
    .unwrap();
    let shut = drawn(cx, handle);
    assert!(shut.has("settings-advanced-terminal"), "the line is there");
    assert!(!shut.has("history-file-field") && !shut.has("history-file-use"), "and what is behind it is not");
    click(cx, handle, "settings-advanced-terminal");
    let open = drawn(cx, handle);
    let (line, field) = (open.at("settings-advanced-terminal"), open.at("history-file-field"));
    assert!(open.has("history-file-use") && open.has("history-file-clear"));
    // Under its line and in the same place as the line was; the fonts, which came after the line, are lower.
    assert!(field.y >= line.bottom() && same(line.y, shut.at("settings-advanced-terminal").y));
    assert!(open.at("font-family").y > field.bottom());
    click(cx, handle, "settings-advanced-terminal");
    let shut_again = drawn(cx, handle);
    assert!(!shut_again.has("history-file-field"));
    assert!(
        (shut_again.at("font-family").y - shut.at("font-family").y).abs() <= 4.0,
        "the page is as long as it was: shut_again={:?} shut={:?}",
        shut_again.at("font-family"),
        shut.at("font-family")
    );
}

#[gpui_kit::test]
fn what_a_person_set_is_open_behind_its_advanced_line_from_the_first_frame(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.terminal.history_file = "/somewhere/history".into();
    let (_guard, handle, _view) = settings_window(cx, Page::Terminal, &config);
    let open = drawn(cx, handle);
    assert!(open.has("history-file-field") && open.has("history-file-clear"), "a file that was named is in view, and can be taken back");
}

#[gpui_kit::test]
fn the_pages_are_down_the_side_in_groups_that_room_keeps_apart_and_the_file_is_below_them(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    let page = |page: Page| boxes.at(&format!("page-{}", page.name()));
    let words = Page::ALL.iter().map(|page| page.group()).fold(Vec::<&str>::new(), |mut seen, group| {
        if !seen.contains(&group) {
            seen.push(group);
        }
        seen
    });
    assert_eq!(words.len(), 5, "{words:?}");
    // The groups have no word over them: the room between the last page of one and the first of the next is more than the room
    // between two pages of a group, and that is all that tells them apart.
    let (mut within, mut between) = (Vec::<f32>::new(), Vec::<f32>::new());
    for pair in Page::ALL.windows(2) {
        assert!(page(pair[0]).bottom() <= page(pair[1]).y + 0.5, "{:?} is not over {:?}", pair[0], pair[1]);
        assert!(same(page(pair[0]).x, page(pair[1]).x), "the pages are one column");
        let room = page(pair[1]).y - page(pair[0]).bottom();
        if pair[0].group() == pair[1].group() { within.push(room) } else { between.push(room) }
    }
    let (most_within, least_between) =
        (within.iter().cloned().fold(f32::MIN, f32::max), between.iter().cloned().fold(f32::MAX, f32::min));
    assert!(most_within < least_between, "within a group {most_within}, between groups {least_between}");
    assert!(!boxes.0.keys().any(|name| name.starts_with("settings-group-")), "a group has no word over it");
    assert!(page(*Page::ALL.last().unwrap()).bottom() <= boxes.at("open-config").y, "the list runs into the file under it");
}

#[gpui_kit::test]
fn a_computer_has_its_name_and_what_to_do_first_on_one_line_and_its_tools_under_it(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.machines.push(config::MachineConfig {
        name: "box".into(),
        host: "me@box.example".into(),
        command: None,
        ssh_args: Vec::new(),
        watch: false,
    });
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let boxes = drawn(cx, handle);
    let body = boxes.at("settings-body");
    let (check, remove) = (boxes.at("try-machine-0"), boxes.at("forget-machine-0"));
    assert!((check.middle() - remove.middle()).abs() <= 1.5, "{check:?} and {remove:?} are not on one line");
    assert!(check.right() <= remove.x && remove.right() <= body.right());
    // It has not answered: there is no Open, Watch, Ports or Files yet.
    for gone in ["open-machine-0", "more-machine-0", "watch-machine-0", "agents-machine-0", "ports-machine-0", "files-machine-0"] {
        assert!(!boxes.has(gone), "{gone} should not be drawn before the computer is reached");
    }
    // Once reached, Open, the row menu button, and Remove sit on one line, and the menu offers Watch, Agents, Update there, Ports and Files.
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.standing.insert("box".into(), Standing::Reached(None));
            cx.notify();
        });
    })
    .unwrap();
    let reached = drawn(cx, handle);
    let (open, more, remove) = (reached.at("open-machine-0"), reached.at("more-machine-0"), reached.at("forget-machine-0"));
    assert!((open.middle() - more.middle()).abs() <= 1.5 && (more.middle() - remove.middle()).abs() <= 1.5);
    assert!(open.right() <= more.x && more.right() <= remove.x && remove.right() <= body.right());
    click(cx, handle, "more-machine-0");
    let menu = drawn(cx, handle);
    for in_menu in ["watch-machine-0", "agents-machine-0", "update-machine-0", "ports-machine-0", "files-machine-0"] {
        assert!(menu.has(in_menu), "{in_menu} should be drawn when the row menu is open");
    }
}

#[gpui_kit::test]
fn set_theme_updates_fallback_font_and_computer_fields(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.terminal.history_file = "~/.zsh_history".into();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    let light = Theme::new(Appearance::Light);
    let updates = Rc::new(RefCell::new(0usize));
    let subs: Vec<_> = cx
        .update_window(handle, |_, window, cx| {
            let fields: Vec<Entity<Field>> = {
                let view = view.read(cx);
                let mut all = vec![view.fallback.clone()];
                all.extend(view.computers.all_fields().into_iter().cloned());
                all
            };
            let subs: Vec<_> = fields
                .iter()
                .map(|field| {
                    let updates = updates.clone();
                    cx.observe(field, move |_, _| *updates.borrow_mut() += 1)
                })
                .collect();
            view.update(cx, |view, cx| {
                view.set_theme(light, cx);
                view.go(Page::Terminal, window, cx);
                assert!(view.expanded_advanced.contains(ADVANCED_TERMINAL));
                // Manually closing an advanced group stays closed when another setting on the page saves.
                view.toggle_advanced(ADVANCED_TERMINAL, window, cx);
                assert!(!view.expanded_advanced.contains(ADVANCED_TERMINAL));
                let mut next = config.clone();
                next.terminal.visual_bell = !next.terminal.visual_bell;
                view.show(&next, ThemeChoice::Auto, cx);
                assert!(!view.expanded_advanced.contains(ADVANCED_TERMINAL));
            });
            subs
        })
        .expect("the window is open");
    cx.run_until_parked();
    drop(subs);
    assert_eq!(*updates.borrow(), 6, "fallback font + 5 computer fields should all be notified on set_theme");
}

/// What a window is told of the choices made in it.
fn listen(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<Vec<Pick>>>, gpui_kit::Subscription) {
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
fn said(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).describe(cx))
}

fn type_schedule(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, field: &str, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_schedule(field, text, window, cx))).expect("the window is open");
}

fn a_schedule() -> Config {
    Config::parse("[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nproject = \"~/app\"\n").unwrap()
}

#[gpui_kit::test]
fn a_schedule_is_made_in_the_form_once_its_time_is_one_and_a_wrong_one_is_told_and_not_saved(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let shut = drawn(cx, handle);
    assert!(shut.has("schedule-new") && shut.has("schedule-more-1"), "a row has one list for what can be done to it");
    assert!(!shut.has("schedule-edit-nightly") && !shut.has("schedule-delete-nightly"), "whose items are not there while it is closed");
    assert!(!shut.has("schedule-form"), "the form is not there until it is asked for");
    assert!(said(cx, &view).contains("schedule form: closed"));

    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    for name in [
        "schedule-form",
        "schedule-form-name",
        "schedule-form-when",
        "schedule-form-project",
        "schedule-form-agent",
        "schedule-form-prompt",
        "schedule-form-overlap",
        "schedule-form-save",
        "schedule-form-cancel",
    ] {
        assert!(open.has(name), "{name} is not in the form; what is: {:?}", open.0.keys().collect::<Vec<_>>());
    }
    assert!(!open.has("schedule-form-command"), "a new schedule starts an agent, so no command is asked for");
    assert!(!open.has("schedule-new"), "the form has a title of its own: the button that opened it is not drawn beside it");
    assert!(open.at("schedule-form").bottom() <= open.at("schedule-more-1").y, "and the form is over the list");

    // A time that is a time lists when it comes, on the clock of this computer.
    for (field, text) in [("name", "tidy"), ("when", "daily 09:00"), ("agent", "claude"), ("prompt", "Review it.")] {
        type_schedule(cx, handle, &view, field, text);
    }
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && told.contains("name \"tidy\" | when \"daily 09:00\" | starts agent"), "{told}");
    let listed = told.lines().filter(|line| line.starts_with("      ") && line.contains("(in ")).count();
    assert!(told.contains("when comes next, 5 times:") && listed == 5, "{told}");
    let times = drawn(cx, handle);
    assert!(times.has("schedule-form-when-check"), "the lines are under the time");
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: "tidy".into(),
            when: "daily 09:00".into(),
            agent: Some("claude".into()),
            prompt: Some("Review it.".into()),
            ..Default::default()
        })]
    );
    assert!(said(cx, &view).contains("schedule form: closed"), "saved: the form is put away");

    // A time that is not one says where, and Save does not write it.
    click(cx, handle, "schedule-new");
    for (field, text) in [("name", "again"), ("when", "sometimes"), ("agent", "claude")] {
        type_schedule(cx, handle, &view, field, text);
    }
    assert!(said(cx, &view).contains("when is wrong: \"sometimes\" is not a time. Try every 30m or weekdays 09:00."));
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(picked.borrow().len(), 1, "nothing more was picked");
    assert!(said(cx, &view).contains("note: Not read: \"sometimes\" is not a time. Try every 30m or weekdays 09:00."));

    // A name that is another schedule's is refused, whatever the time.
    for (field, text) in [("name", "Nightly"), ("when", "daily 09:00")] {
        type_schedule(cx, handle, &view, field, text);
    }
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(picked.borrow().len(), 1);
    assert!(said(cx, &view).contains("note: An automation called Nightly is there already"));

    // Cancel puts the form away with what was typed.
    drawn(cx, handle);
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed"));
    assert!(!drawn(cx, handle).has("schedule-form"));
}

#[gpui_kit::test]
fn edit_opens_the_form_with_what_the_schedule_says_and_delete_takes_two_presses(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-more-1");
    click(cx, handle, "schedule-edit-nightly");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: changing nightly"), "{told}");
    assert!(
        told.contains("name \"nightly\" | when \"daily 03:00\" | starts command | project \"~/app\" | agent \"\" | prompt \"\" | command \"make\" | overlap skip"),
        "{told}"
    );
    let open = drawn(cx, handle);
    assert!(open.has("schedule-form-command") && !open.has("schedule-form-agent"), "a command is what it starts");

    type_schedule(cx, handle, &view, "when", "weekdays 18:30");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-overlap-queue");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::UpdateSchedule {
            name: "nightly".into(),
            fields: ScheduleFields {
                name: "nightly".into(),
                when: "weekdays 18:30".into(),
                command: Some("make".into()),
                project: Some("~/app".into()),
                queue: true,
                ..Default::default()
            },
        }]
    );

    // The Delete of the row's list asks, and the row says what its own Delete will do; Keep puts the question away.
    drawn(cx, handle);
    click(cx, handle, "schedule-more-1");
    click(cx, handle, "schedule-delete-nightly");
    assert_eq!(picked.borrow().len(), 1, "one press is not enough");
    assert!(said(cx, &view).contains("delete asked once: nightly"));
    let asked = drawn(cx, handle);
    assert!(asked.has("schedule-delete-sure-nightly") && asked.has("schedule-keep-1"), "the row asks, and offers the way back");
    click(cx, handle, "schedule-keep-1");
    assert!(!said(cx, &view).contains("delete asked once"), "Keep takes the question back");
    assert!(!drawn(cx, handle).has("schedule-delete-sure-nightly"));
    assert_eq!(picked.borrow().len(), 1, "and nothing was deleted");

    // Asked again, the second press does it.
    click(cx, handle, "schedule-more-1");
    click(cx, handle, "schedule-delete-nightly");
    drawn(cx, handle);
    click(cx, handle, "schedule-delete-sure-nightly");
    assert_eq!(picked.borrow().last(), Some(&Pick::ForgetSchedule("nightly".into())));
    assert_eq!(picked.borrow().len(), 2);
}

/// Three entries: one that is on, one that is off, and one that the reader of the config refused.
fn a_few_schedules() -> Config {
    Config::parse(concat!(
        "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nproject = \"~/app\"\n",
        "[[schedule]]\nname = \"idle\"\nwhen = \"every 1h\"\ncommand = \"make\"\nenabled = false\n",
        "[[schedule]]\nname = \"bad\"\nwhen = \"sometimes\"\ncommand = \"make\"\n",
    ))
    .unwrap()
}

#[gpui_kit::test]
fn the_empty_schedules_page_keeps_its_words_and_offers_four_templates_that_open_the_form_filled_in(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let page = drawn(cx, handle);
    assert!(page.has("schedules-open-config") && page.has("schedule-new") && page.has("schedules-empty"), "what the page said before is still there");
    assert!(!page.has("schedule-glance-active") && !page.has("schedule-switch-1"), "no strip and no row without a schedule");
    let (triage, tests) = (page.at("schedule-tpl-triage"), page.at("schedule-tpl-tests"));
    let (health, changelog) = (page.at("schedule-tpl-health"), page.at("schedule-tpl-changelog"));
    assert!(triage.y >= page.at("schedules-open-config").bottom(), "the templates follow the words and the button to the file");
    assert!(same(triage.y, tests.y) && same(health.y, changelog.y) && health.y >= triage.bottom(), "two rows");
    assert!(triage.right() <= tests.x && health.right() <= changelog.x && same(triage.x, health.x) && same(tests.x, changelog.x), "of two columns");
    assert!(same(triage.w, tests.w) && same(health.w, changelog.w) && same(triage.w, health.w), "of one width");
    assert!(changelog.bottom() <= page.at("settings-body").bottom(), "all of it in the first screen");
    let told = said(cx, &view);
    assert!(told.contains("schedules: 0, refused 0"), "{told}");
    assert!(told.contains("templates: Morning triage, Nightly test sweep, Repo health check, Weekly changelog"), "{told}");

    // A command: the form opens with the name, the time and the command, and the cards are put away while it is open.
    click(cx, handle, "schedule-tpl-tests");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && !told.contains("templates:"), "{told}");
    assert!(
        told.contains("name \"nightly-test-sweep\" | when \"daily 02:00\" | starts command | project \"\" | agent \"\" | prompt \"\" | command \"cargo test\" | overlap skip"),
        "{told}"
    );
    let open = drawn(cx, handle);
    assert!(open.has("schedule-form-command") && !open.has("schedule-tpl-triage") && open.has("schedules-open-config"));
    assert!(!open.has("schedules-empty"), "No automations yet is not left under the form that makes the first one");

    // Cancel brings the cards back, and an agent's card fills in the agent and what it is asked.
    click(cx, handle, "schedule-form-cancel");
    let again = drawn(cx, handle);
    assert!(again.has("schedule-tpl-triage") && !again.has("schedule-form"), "the form is put away, and the cards are back");
    assert!(again.has("schedules-empty") && again.has("schedule-new"), "and what the page says of itself, and its button");
    click(cx, handle, "schedule-tpl-triage");
    let told = said(cx, &view);
    let asked = "Summarize open PRs and failing checks";
    assert!(
        told.contains(&format!("name \"morning-triage\" | when \"weekdays 09:00\" | starts agent | project \"\" | agent \"claude\" | prompt \"{asked}\" | command \"\"")),
        "{told}"
    );
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: "morning-triage".into(),
            when: "weekdays 09:00".into(),
            agent: Some("claude".into()),
            prompt: Some(asked.into()),
            ..Default::default()
        })]
    );
}

#[gpui_kit::test]
fn the_form_has_pills_for_the_time_and_for_what_starts_and_a_click_on_one_fills_its_field(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    for id in ["30m", "hourly", "daily", "weekdays", "change"] {
        assert!(open.has(&format!("schedule-form-time-{id}")), "{id}");
    }
    for id in ["claude", "codex", "omp"] {
        assert!(open.has(&format!("schedule-form-aim-{id}")), "{id}: an agent's field is offered agents");
    }
    for id in ["cargo-test", "git-status"] {
        assert!(!open.has(&format!("schedule-form-aim-{id}")), "{id}: and not the commands, which would be taken for agents");
    }
    let (when, check, time) = (open.at("schedule-form-when"), open.at("schedule-form-when-check"), open.at("schedule-form-time-30m"));
    assert!(time.y >= when.bottom() && time.bottom() <= check.y, "the times are under the field for the time and over the lines about it");
    let (prompt, project, aim) = (open.at("schedule-form-prompt"), open.at("schedule-form-project"), open.at("schedule-form-aim-claude"));
    assert!(aim.y >= prompt.bottom() && aim.bottom() <= project.y, "what starts is under the field for it and over the folder");
    assert!(open.at("schedule-form-time-change").right() <= open.at("schedule-form").right(), "a row that is inside the card");
    assert!(open.at("schedule-form-save").bottom() <= open.at("settings-body").bottom(), "Save is in the first screen");

    // One click writes the time, and the lines under it say what it comes to.
    click(cx, handle, "schedule-form-time-weekdays");
    let told = said(cx, &view);
    assert!(told.contains("when \"weekdays 09:00\"") && told.contains("when comes next, 5 times:"), "{told}");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-time-change");
    let told = said(cx, &view);
    assert!(told.contains("when is an event: When files that match src/** change"), "{told}");

    // The kind is chosen first, and the pills are the ones of that kind: commands under a command's field, and no agent among them.
    drawn(cx, handle);
    click(cx, handle, "schedule-form-starts-command");
    let command = drawn(cx, handle);
    assert!(command.has("schedule-form-command") && !command.has("schedule-form-agent"), "a command is what it starts now");
    for id in ["cargo-test", "git-status"] {
        assert!(command.has(&format!("schedule-form-aim-{id}")), "{id}: a command's field is offered commands");
    }
    for id in ["claude", "codex", "omp"] {
        assert!(!command.has(&format!("schedule-form-aim-{id}")), "{id}: and no agent");
    }
    click(cx, handle, "schedule-form-aim-cargo-test");
    let told = said(cx, &view);
    assert!(told.contains("starts command") && told.contains("command \"cargo test\""), "{told}");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-starts-agent");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-aim-codex");
    let told = said(cx, &view);
    assert!(told.contains("starts agent") && told.contains("agent \"codex\"") && told.contains("command \"cargo test\""), "{told}");
    let agent = drawn(cx, handle);
    assert!(agent.has("schedule-form-agent") && !agent.has("schedule-form-command"), "and an agent again");

    // What the pills wrote is saved as it is.
    type_schedule(cx, handle, &view, "name", "tidy");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: "tidy".into(),
            when: "on file_changed \"src/**\"".into(),
            agent: Some("codex".into()),
            ..Default::default()
        })]
    );
}

/// The fields had a hint for a label, which went as soon as something was typed, and the button that opened the form stood over a
/// heading of the same words. A label over each field stays, and the form has one title.
#[gpui_kit::test]
fn the_form_has_one_title_and_a_label_over_each_field_that_stays_when_the_field_is_filled(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    assert!(!open.has("schedule-new"), "one title: the button that opened the form is not drawn over its heading");
    let asked = [
        ("name", "schedule-form-name"),
        ("when", "schedule-form-when"),
        ("agent", "schedule-form-agent"),
        ("prompt", "schedule-form-prompt"),
        ("project", "schedule-form-project"),
    ];
    for (key, field) in asked {
        let (label, text) = (open.at(&format!("schedule-form-label-{key}")), open.at(field));
        assert!(label.bottom() <= text.y && label.y >= open.at("schedule-form").y, "{key}: the label is over its field, in the form");
        assert!(same(label.x, text.x) && label.h <= 18.0, "{key}: on the left edge of the field, in one line");
    }
    // A kind that has another field asks for that one under its own label.
    assert!(!open.has("schedule-form-label-command"), "an agent's form has no label for a command");

    for (field, text) in [("name", "tidy"), ("when", "daily 09:00"), ("agent", "claude"), ("prompt", "Review it."), ("project", "~/app")] {
        type_schedule(cx, handle, &view, field, text);
    }
    let filled = drawn(cx, handle);
    for (key, field) in asked {
        let (before, after, text) = (open.at(&format!("schedule-form-label-{key}")), filled.at(&format!("schedule-form-label-{key}")), filled.at(field));
        assert!(same(before.x, after.x) && same(before.w, after.w), "{key}: the label is still there, where it was");
        assert!(after.bottom() <= text.y, "{key}: and over its field, which has its words in it now");
    }
    click(cx, handle, "schedule-form-starts-command");
    let command = drawn(cx, handle);
    let (label, text) = (command.at("schedule-form-label-command"), command.at("schedule-form-command"));
    assert!(label.bottom() <= text.y && !command.has("schedule-form-label-agent"), "a command has its label, and the agent's is put away with its field");
}

/// The line under the time was the hint of the field said again, in two lines that broke the glob in the middle. It is one line of
/// examples, and it says what `file_changed` is for.
#[gpui_kit::test]
fn one_line_of_examples_is_under_the_time_until_something_is_typed_and_it_says_what_file_changed_is_for(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    // That it is one line at the width of the window is read by `automations_page_gui.sh`, with the real fonts: the text of this test
    // platform has widths of its own, and wraps what the window does not.
    let check = open.at("schedule-form-when-check");
    assert!(check.right() <= open.at("schedule-form").right() && check.y >= open.at("schedule-form-time-30m").bottom(), "under the pills, inside the form");
    let told = said(cx, &view);
    assert!(
        told.contains("example: Examples: every 30m, weekdays 09:00, or on file_changed \"src/**\" (when files change)"),
        "what file_changed is for is said where it is shown: {told}"
    );
    assert!(told.contains("overlap asks: If the last run is not done: Skip | Wait"), "{told}");

    // Once something is typed, the lines say what it comes to and the examples are gone.
    type_schedule(cx, handle, &view, "when", "daily 09:00");
    assert!(!said(cx, &view).contains("example:"));
}

#[gpui_kit::test]
fn a_page_with_schedules_has_a_strip_of_three_figures_between_the_form_and_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let page = drawn(cx, handle);
    let cards = ["active", "runs", "next"].map(|id| page.at(&format!("schedule-glance-{id}")));
    assert!(same(cards[0].y, cards[1].y) && same(cards[1].y, cards[2].y) && same(cards[0].h, cards[2].h), "side by side, as high as one another");
    assert!(cards[0].right() <= cards[1].x && cards[1].right() <= cards[2].x, "from left to right");
    assert!(same(cards[0].w, cards[1].w) && same(cards[1].w, cards[2].w), "of one width");
    assert!(cards[0].y >= page.at("schedule-new").bottom() && cards[0].bottom() <= page.at("schedule-more-1").y, "between the button and the list");
    assert!(!page.has("schedule-tpl-triage"), "the templates are for a page with none");
    assert!(page.has("schedule-switch-1") && page.has("schedule-switch-2") && page.has("schedule-refused-1") && page.has("schedules-open-config"));
    let told = said(cx, &view);
    assert!(told.contains("schedules: 2, refused 1") && !told.contains("templates:"), "{told}");
    assert!(told.contains("glance: Active automations 1 of 2 (1 off, 1 refused) | Runs "), "{told}");
    assert!(told.contains("refused: bad | Not read: \"sometimes\" is not a time. Try every 30m or weekdays 09:00.\n"), "{told}");
    assert!(!told.contains("column 1") && !told.contains("schedule \"bad\""), "the reader's own sentence is not what the page says: {told}");

    // The form opens above the strip, which stays where it was under it.
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    assert!(open.at("schedule-form").bottom() <= open.at("schedule-glance-active").y, "the form is over the strip");
    assert!(open.at("schedule-form-save").bottom() <= open.at("settings-body").bottom(), "Save is in the first screen");
}

/// "Show history" became the wider "Hide history", which moved what is beside it by a few points, so two rows no longer lined up.
#[gpui_kit::test]
fn the_button_for_the_history_has_one_width_and_nothing_in_the_row_moves_when_the_history_opens(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let shut = drawn(cx, handle);
    click(cx, handle, "schedule-history-1");
    assert!(said(cx, &view).contains("history shown"), "the history is open");
    let open = drawn(cx, handle);
    for what in ["text", "history", "more", "switch"] {
        let name = format!("schedule-{what}-1");
        let (before, after) = (shut.at(&name), open.at(&name));
        assert!(
            same(before.x, after.x) && same(before.y, after.y) && same(before.w, after.w) && same(before.h, after.h),
            "{name} was {before:?} and is {after:?} with the history open"
        );
    }
    // The second row is under the history now, and its own controls are where they were across, since the button has one width.
    for what in ["history", "more", "switch"] {
        let name = format!("schedule-{what}-2");
        assert!(same(shut.at(&name).x, open.at(&name).x) && same(shut.at(&name).w, open.at(&name).w), "{name} moved across");
    }
    assert!(same(open.at("schedule-history-1").x, open.at("schedule-history-2").x), "the buttons of two rows line up, whichever word each has");
    click(cx, handle, "schedule-history-1");
    assert!(!said(cx, &view).contains("history shown"));
    assert!(same(drawn(cx, handle).at("schedule-history-1").w, shut.at("schedule-history-1").w), "and the same width when it is shut again");
}

/// A row used to hold Run now, Show history, Edit, Delete and the switch, which left its own words 130 points and cut the ones that say
/// when it runs. Run now, Edit and Delete are one list now, and the words have the room.
#[gpui_kit::test]
fn a_row_keeps_run_now_edit_and_delete_in_one_list_and_gives_its_own_words_the_width(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let page = drawn(cx, handle);
    for n in 1..=2 {
        let at = |what: &str| page.at(&format!("schedule-{what}-{n}"));
        let (text, when, history, more, switch) = (at("text"), at("when"), at("history"), at("more"), at("switch"));
        assert!(text.right() <= history.x && history.right() <= more.x && more.right() <= switch.x, "row {n}: words, history, list, switch");
        assert!(text.w >= 280.0, "row {n}: its words have {} points, and had 130 beside five controls", text.w);
        assert!(when.h <= 18.0, "row {n}: when it runs is one line, not cut and not broken: {} high", when.h);
    }
    for inside in ["schedule-run-1", "schedule-edit-nightly", "schedule-delete-nightly"] {
        assert!(!page.has(inside), "{inside} is in the list, which is shut");
    }
    click(cx, handle, "schedule-more-1");
    let open = drawn(cx, handle);
    for inside in ["schedule-run-1", "schedule-edit-nightly", "schedule-delete-nightly"] {
        assert!(open.has(inside), "{inside} is in the list when it is open; what is: {:?}", open.0.keys().collect::<Vec<_>>());
    }
    assert!(open.at("schedule-run-1").y < open.at("schedule-edit-nightly").y && open.at("schedule-edit-nightly").y < open.at("schedule-delete-nightly").y);
    let told = said(cx, &view);
    assert!(told.contains("1: nightly | on | Every day at 03:00"), "{told}");
}

/// The words of the settings changed (Automation for Schedule, Thread for Chat): a person who types an old word finds the row that
/// has the new one, and the new word finds it too.
#[gpui_kit::test]
fn the_old_word_finds_the_row_that_has_the_new_one_in_the_settings(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &a_schedule());
    let search = |cx: &mut TestAppContext, text: &str| {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(text, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        said(cx, &view)
    };
    for (typed, row) in [
        ("schedule", "schedules/New automation"),
        ("schedules", "schedules/Automations at a glance"),
        ("automation", "schedules/New automation"),
        ("chat", "agents/Thread agents"),
        ("thread", "agents/Thread agents"),
        ("chat", "tools/In Cursio's threads"),
        ("chat", "agents/Add a thread agent"),
    ] {
        let seen = search(cx, typed);
        assert!(seen.contains(row), "{typed:?} must find {row:?}: {seen}");
    }
}

/// The first row that a search finds is the one the keyboard is on, and its page is the first page of the results: "chat" goes to the
/// rows about threads, and not to Density (the words it keeps out of sight have "changes", a letter from "chat") on the page that
/// stands highest in the list.
#[gpui_kit::test]
fn the_best_row_of_a_search_is_the_first_and_so_is_its_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search("chat", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let seen = said(cx, &view);
    let results = seen.lines().find_map(|line| line.trim_start().strip_prefix("results: ")).expect("a search lists what it found");
    let first = results.split(';').next().unwrap_or_default();
    assert!(first.to_lowercase().contains("thread"), "the first of the results is about threads: {results}");
    assert!(!results.contains("Density"), "a near miss of a hidden word is not a result: {results}");
}

#[gpui_kit::test]
fn the_browser_section_picks_when_the_panel_opens_and_asks_twice_before_it_resets_the_profile(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Tools, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The section is under the region's rows: the page is taken down to it, as a script would scroll.
    let first = drawn(cx, handle);
    let (body, reset) = (first.at("settings-body"), first.at("settings-browser-reset"));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(reset.y - body.y - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .unwrap();
    let boxes = drawn(cx, handle);
    for name in ["settings-browser-panel-auto", "settings-browser-panel-manual", "settings-browser-reset"] {
        assert!(boxes.has(name), "{name} is not on the page; what is: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let (auto, manual) = (boxes.at("settings-browser-panel-auto"), boxes.at("settings-browser-panel-manual"));
    assert!(same(auto.middle(), manual.middle()) && auto.right() <= manual.x, "Auto and Manual are one choice on a line");
    assert!(boxes.at("settings-browser-reset").y >= auto.bottom(), "the reset is under the choice of the panel");
    click(cx, handle, "settings-browser-panel-manual");
    assert_eq!(*picked.borrow(), [Pick::BrowserPanel(config::BrowserPanel::Manual)]);

    // One press only: the second would clear the real profile of this computer's agents' browser.
    assert!(said(cx, &view).contains("reset ready"));
    click(cx, handle, "settings-browser-reset");
    let told = said(cx, &view);
    assert!(told.contains("browser: panel auto") && told.contains("reset asked once"), "{told}");
}

#[gpui_kit::test]
fn plugins_page_draws_get_plugins_provenance_update_rollback_and_catalog_controls(cx: &mut TestAppContext) {
    use crate::plugin_install::CatalogEntry;
    use crate::plugin_proto::{PluginStatus, PluginSummary};
    use crate::settings_ui::plugins_page::PluginDo;

    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let plugin_events: Rc<RefCell<Vec<PluginDo>>> = Rc::new(RefCell::new(Vec::new()));
    let events_sink = plugin_events.clone();
    let _sub = cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.plugins.catalogs_loaded = true;
            view.plugins.catalog_entries = vec![CatalogEntry {
                id: "ci-watch".into(),
                name: "CI Watcher".into(),
                description: "Live workflow status on the rail".into(),
                source: "owner/ci-watch".into(),
                reference: None,
                tags: vec!["ci".into()],
                catalog: "catalog-one".into(),
            }];
            view.set_plugins(
                vec![PluginSummary {
                    id: "open-prs".into(),
                    name: "Open Pull Requests".into(),
                    version: "0.2.0".into(),
                    description: "Shows open pull requests".into(),
                    status: PluginStatus::Off,
                    enabled: false,
                    approved: false,
                    source: Some("owner/open-prs @ 1234567".into()),
                    behind: true,
                    rolled_back: Some("rolled back from 89abcde: crashed 1s after update".into()),
                    ..Default::default()
                }],
                true,
                cx,
            );
        });
        cx.subscribe(&view, move |_, event, _| {
            if let SettingsEvent::Plugin(what) = event {
                events_sink.borrow_mut().push(what.clone());
            }
        })
    }).unwrap();

    let boxes = drawn(cx, handle);
    for control in [
        "plugin-card-open-prs",
        "plugin-update-open-prs",
        "plugin-rollback-open-prs",
        "plugins-install-field",
        "plugins-install",
        "plugins-check-updates",
        "catalog-install-ci-watch",
    ] {
        assert!(boxes.has(control), "{control} not drawn; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }

    let told = said(cx, &view);
    assert!(told.contains("plugin open-prs source: owner/open-prs @ 1234567 (behind)"), "{told}");
    assert!(told.contains("plugin open-prs rolled_back: rolled back from 89abcde"), "{told}");
    assert!(told.contains("catalog ci-watch: CI Watcher"), "{told}");

    click(cx, handle, "plugin-update-open-prs");
    click(cx, handle, "plugin-rollback-open-prs");
    click(cx, handle, "plugins-check-updates");

    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.type_plugin_install("owner/my-plugin", window, cx);
        });
    }).unwrap();
    drawn(cx, handle);
    click(cx, handle, "plugins-install");
    click(cx, handle, "catalog-install-ci-watch");

    assert_eq!(
        *plugin_events.borrow(),
        vec![
            PluginDo::Update("open-prs".into()),
            PluginDo::Rollback("open-prs".into()),
            PluginDo::CheckUpdates,
            PluginDo::Install {
                source: "owner/my-plugin".into(),
                ref_: None,
            },
            PluginDo::Install {
                source: "owner/ci-watch".into(),
                ref_: None,
            },
        ]
    );
}

#[gpui_kit::test]
fn teaching_agents_writes_the_skill_and_hook_turns_tell_agents_on_and_remove_preserves_other_hooks(cx: &mut TestAppContext) {
    let temp = std::env::temp_dir().join(format!("cursio-settings-teach-window-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    let library = crate::library::Library::at(temp.join("library"));
    library.ensure_builtin_skill("cursio").expect("builtin skill");
    let folders = crate::library::Folders::under(&temp);
    std::fs::create_dir_all(temp.join(".claude")).unwrap();
    std::fs::create_dir_all(temp.join(".omp/agent")).unwrap();
    std::fs::write(
        temp.join(".claude/settings.json"),
        r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"my-own-hook"}]}]}}"#,
    )
    .unwrap();

    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.teach.places = Some((library.clone(), folders.clone()));
            view.show_teach(window, cx);
        });
    })
    .unwrap();
    let boxes = drawn(cx, handle);
    for name in ["tell-agents", "teach-run", "teach-remove"] {
        assert!(boxes.has(name), "{name} should be drawn on the Teach block");
    }
    let before = said(cx, &view);
    assert!(
        before.contains("tell agents: off")
            && before.contains("Claude Code (ticked): Not taught yet")
            && before.contains("omp (ticked): Not taught yet"),
        "{before}"
    );

    // Pressing Teach writes the skill and hook and emits Pick::TellAgents(true).
    click(cx, handle, "teach-run");
    cx.run_until_parked();
    assert_eq!(*picked.borrow(), [Pick::TellAgents(true)]);
    let on_cfg = Config { tell_agents: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.show(&on_cfg, ThemeChoice::Auto, cx));
    })
    .unwrap();
    drawn(cx, handle);
    let taught = said(cx, &view);
    assert!(
        taught.contains("tell agents: on")
            && taught.contains("Claude Code (ticked): Taught: skill and start-of-session hint")
            && taught.contains("omp (ticked): Taught: skill only (this agent cannot take a hint)"),
        "{taught}"
    );
    assert!(temp.join(".claude/skills/cursio/SKILL.md").exists());
    assert!(temp.join(".omp/agent/skills/cursio/SKILL.md").exists());
    let claude_json = std::fs::read_to_string(temp.join(".claude/settings.json")).unwrap();
    assert!(claude_json.contains("SessionStart") && claude_json.contains("my-own-hook"), "{claude_json}");

    // Turning the switch off emits Pick::TellAgents(false) and leaves the skill and status hooks in place.
    click(cx, handle, "tell-agents");
    assert_eq!(*picked.borrow(), [Pick::TellAgents(true), Pick::TellAgents(false)]);
    assert!(temp.join(".claude/skills/cursio/SKILL.md").exists());
    assert!(std::fs::read_to_string(temp.join(".claude/settings.json")).unwrap().contains("SessionStart"));

    // Pressing Remove removes both Cursio's skill and Cursio's hooks while leaving non-Cursio hooks untouched.
    drawn(cx, handle);
    click(cx, handle, "teach-remove");
    cx.run_until_parked();
    drawn(cx, handle);
    let after = said(cx, &view);
    assert!(
        after.contains("Claude Code (ticked): Not taught yet") && after.contains("omp (ticked): Not taught yet"),
        "{after}"
    );
    assert!(!temp.join(".claude/skills/cursio").exists());
    assert!(!temp.join(".omp/agent/skills/cursio").exists());
    let cleaned = std::fs::read_to_string(temp.join(".claude/settings.json")).unwrap();
    assert!(!cleaned.contains("hook claude") && cleaned.contains("my-own-hook"), "{cleaned}");

    let _ = std::fs::remove_dir_all(&temp);
}

#[gpui_kit::test]
fn computer_meter_line_shows_each_of_the_five_state_words_and_spark_bars(cx: &mut TestAppContext) {
    use crate::loadmeter::{Reading, Ring};
    use crate::settings_ui::computers::THIS_MAC_KEY;

    let mut config = Config::default();
    for (name, host) in [
        ("livebox", "me@live"),
        ("waitbox", "me@wait"),
        ("stalebox", "me@stale"),
        ("offbox", "me@off"),
        ("oldbox", "me@old"),
    ] {
        config.machines.push(config::MachineConfig {
            name: name.into(),
            host: host.into(),
            command: None,
            ssh_args: Vec::new(),
            watch: false,
        });
    }

    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let now = 12 * 3600 + 58 * 60 + 49; // 12:58:49 UTC
    let live_at = 12 * 3600 + 58 * 60 + 47; // 12:58:47 UTC (2s ago -> Live 12:58:47)
    let stale_at = now - 20; // 20s ago (> 12s -> Stale reading)

    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.computers.meters_polling = None;
            view.computers.meters_clock = Some(now);

            let mut mac_ring = Ring::new();
            mac_ring.push(Reading { cpu: Some(18.0), memory: 62.0, disk: 71.0, at: live_at });
            view.computers.meters.insert(THIS_MAC_KEY.into(), mac_ring);

            // 1. Live 12:58:47
            view.standing.insert("livebox".into(), Standing::Reached(None));
            let mut live_ring = Ring::new();
            for i in 0..10 {
                live_ring.push(Reading {
                    cpu: Some(30.0 + i as f32 * 7.0),
                    memory: 64.0,
                    disk: 92.0,
                    at: live_at - (9 - i) * 5,
                });
            }
            view.computers.meters.insert("livebox".into(), live_ring);

            // 2. Waiting for metrics (first reading has cpu: None)
            view.standing.insert("waitbox".into(), Standing::Reached(None));
            let mut wait_ring = Ring::new();
            wait_ring.push(Reading { cpu: None, memory: 48.0, disk: 55.0, at: live_at });
            view.computers.meters.insert("waitbox".into(), wait_ring);

            // 3. Stale reading (older than 12s)
            view.standing.insert("stalebox".into(), Standing::Reached(None));
            let mut stale_ring = Ring::new();
            stale_ring.push(Reading { cpu: Some(41.0), memory: 59.0, disk: 73.0, at: stale_at });
            view.computers.meters.insert("stalebox".into(), stale_ring);

            // 4. Computer offline (unreached computer does not draw meter line in the row)
            let mut off_ring = Ring::new();
            off_ring.mark_offline();
            view.computers.meters.insert("offbox".into(), off_ring);

            // 5. Update Cursio there for meters
            view.standing.insert("oldbox".into(), Standing::Reached(None));
            let mut old_ring = Ring::new();
            old_ring.mark_update();
            view.computers.meters.insert("oldbox".into(), old_ring);

            cx.notify();
        });
    })
    .unwrap();

    let boxes = drawn(cx, handle);
    for probe_id in [
        "computer-meters-this-mac",
        "computer-meters-livebox",
        "computer-meters-waitbox",
        "computer-meters-stalebox",
        "computer-meters-oldbox",
    ] {
        assert!(boxes.has(probe_id), "{probe_id} is not drawn; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.has("computer-meters-offbox"), "unreached computer should not draw a meter line");

    let told = said(cx, &view);
    assert!(told.contains("meters This Mac (computer-meters-this-mac): CPU 18%, Memory 62%, Disk 71% | Live 12:58:47"), "{told}");
    assert!(told.contains("meters livebox (computer-meters-livebox): CPU 93%, Memory 64%, Disk 92% | Live 12:58:47 (10 samples)"), "{told}");
    assert!(told.contains("meters waitbox (computer-meters-waitbox): CPU \u{2014}, Memory \u{2014}, Disk \u{2014} | Waiting for metrics"), "{told}");
    assert!(told.contains("meters stalebox (computer-meters-stalebox): CPU 41%, Memory 59%, Disk 73% | Stale reading"), "{told}");
    assert!(told.contains("meters offbox (computer-meters-offbox): CPU \u{2014}, Memory \u{2014}, Disk \u{2014} | Computer offline"), "{told}");
    assert!(told.contains("meters oldbox (computer-meters-oldbox): CPU \u{2014}, Memory \u{2014}, Disk \u{2014} | Update Cursio there for meters"), "{told}");
}

#[gpui_kit::test]
fn the_switch_for_tabs_that_agents_bring_forward_is_under_the_caps_and_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // The row is under the caps and under the fold, with more of the page after it: the page is taken down to it, as a script would scroll.
    let first = drawn(cx, handle);
    let (body, caps, focus) = (first.at("settings-body"), first.at("agent-each-up"), first.at("agents-may-focus"));
    assert!(focus.y > caps.y, "under the caps, not above them: {caps:?} {focus:?}");
    let down = |cx: &mut TestAppContext, view: &Entity<SettingsView>| {
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, cx| {
                view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(focus.y - body.y - 150.0).max(0.0))));
                cx.notify();
            });
        })
        .unwrap();
        drawn(cx, handle)
    };
    let boxes = down(cx, &view);
    let shown = boxes.at("agents-may-focus");
    assert!(shown.y >= body.y && shown.bottom() <= body.bottom(), "the switch is in the page's window: {body:?} {shown:?}");
    // Off to begin with, as the file has it; a click turns it on, and on it is turned off.
    assert!(said(cx, &view).contains("agents may focus: off"), "{}", said(cx, &view));
    click(cx, handle, "agents-may-focus");
    assert_eq!(*picked.borrow(), [Pick::AgentsMayFocus(true)]);
    let on = Config { agents_may_focus: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    down(cx, &view);
    assert!(said(cx, &view).contains("agents may focus: on"), "{}", said(cx, &view));
    click(cx, handle, "agents-may-focus");
    assert_eq!(*picked.borrow(), [Pick::AgentsMayFocus(true), Pick::AgentsMayFocus(false)]);
}

#[gpui_kit::test]
fn at_the_smallest_window_the_pages_are_one_row_the_file_is_beside_the_search_and_the_page_keeps_most_of_the_height(
    cx: &mut TestAppContext,
) {
    let (_guard, handle, _view) = settings_window(cx, Page::Plugins, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(560.0), px(360.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    // (The row of pages is brought to the page that is open one frame after it is known where each chip stands.)
    drawn(cx, handle);
    let boxes = drawn(cx, handle);
    let (body, search, link) = (boxes.at("settings-body"), boxes.at("search"), boxes.at("open-config"));
    assert!(body.h >= 0.6 * 360.0, "the page has {} of 360 points", body.h);
    // The way to the file is in the row of the search, after the field and on its line.
    assert!(same(search.middle(), link.middle()) && search.right() <= link.x + 0.5, "{search:?} {link:?}");
    // The pages are one row, over the page, with the one that is open in view although the row is longer than the card.
    let chips: Vec<Spot> = Page::ALL.iter().map(|page| boxes.at(&format!("page-{}", page.name()))).collect();
    assert!(chips.iter().all(|chip| same(chip.y, chips[0].y)), "{chips:?}: not one row");
    assert!(chips[0].bottom() <= body.y, "the row is over the page");
    let open = boxes.at("page-plugins");
    // (In a narrow window the page is as wide as the card.)
    assert!(open.x >= body.x - 0.5 && open.right() <= body.right() + 0.5, "the page that is open is out of view: {open:?} in {body:?}");
}

/// A key as a person presses it, through the window's own dispatch: the bindings of the library first, then the listeners.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(gpui_kit::Keystroke::parse(keys).expect("a keystroke"), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// Who has the keyboard, as the window says it, and whether its ring is drawn.
fn keyboard_is(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (String, bool) {
    let said = said(cx, view);
    let line = said.lines().find_map(|line| line.trim().strip_prefix("keyboard: ")).expect("the window says where the keyboard is");
    match line.strip_suffix(" (ring)") {
        Some(name) => (name.to_string(), true),
        None => (line.to_string(), false),
    }
}

/// Tab until the keyboard is on `name`, as far as `most` presses: whether it got there.
fn tab_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str, most: usize) -> bool {
    (0..most).any(|_| {
        press(cx, handle, "tab");
        keyboard_is(cx, view).0 == name
    })
}

#[gpui_kit::test]
fn tab_goes_from_the_search_to_the_list_of_pages_to_the_file_and_on_to_the_page_and_round_and_never_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    assert_eq!(keyboard_is(cx, &view), ("settings".to_string(), false), "the window itself has it to begin with");
    let mut walked = Vec::new();
    for _ in 0..60 {
        press(cx, handle, "tab");
        walked.push(keyboard_is(cx, &view));
    }
    // The pages are one stop between the search and the file; the controls of the page come after them.
    assert_eq!(walked[..3].iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["search", "pages", "open-config"], "{walked:?}");
    assert!(walked[3..].iter().any(|(name, _)| name == "density"), "the controls of the page are stops too: {walked:?}");
    assert!(walked[3..].iter().any(|(name, _)| name == "size"), "the steppers are stops too: {walked:?}");
    // The ring is drawn wherever a key put the keyboard, and it never leaves the settings: it comes round to the search again.
    assert!(walked.iter().skip(1).all(|(_, ring)| *ring), "{walked:?}");
    // (A button of the library, the menu of the colour scheme for one, is a stop with a ring of its own and no name here.)
    assert!(walked.iter().all(|(name, _)| name != "none"), "the keyboard left the settings: {walked:?}");
    let again = walked[3..].iter().position(|(name, _)| name == "search").expect("round to the first stop") + 3;
    assert!(again < 40, "round at the end of the page: {again}");
    // Shift-Tab goes back along the same way, and from the first stop round to the last, with its ring.
    assert!(tab_to(cx, handle, &view, "search", 40), "round to the first stop");
    press(cx, handle, "tab");
    press(cx, handle, "tab");
    assert_eq!(keyboard_is(cx, &view).0, "open-config");
    press(cx, handle, "shift-tab");
    assert_eq!(keyboard_is(cx, &view).0, "pages");
    press(cx, handle, "shift-tab");
    assert_eq!(keyboard_is(cx, &view).0, "search");
    press(cx, handle, "shift-tab");
    let (name, ring) = keyboard_is(cx, &view);
    assert!(ring && name != "none" && name != "search", "{name}");
}

#[gpui_kit::test]
fn the_arrows_open_the_pages_while_the_list_has_the_keyboard_and_leave_a_row_of_choices_to_itself(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    drawn(cx, handle);
    let (picked, _listening) = listen(cx, &view);
    assert!(tab_to(cx, handle, &view, "pages", 4));
    let page = |cx: &mut TestAppContext| said(cx, &view).lines().find_map(|line| line.trim().strip_prefix("page: ")).unwrap().to_string();
    assert_eq!(page(cx), "appearance");
    press(cx, handle, "down");
    assert_eq!(page(cx), "notifications");
    assert_eq!(keyboard_is(cx, &view), ("pages".to_string(), true), "the keyboard stays on the list");
    press(cx, handle, "end");
    assert_eq!(page(cx), "plugins");
    press(cx, handle, "down");
    assert_eq!(page(cx), "appearance", "round at the end, as the arrows always went");
    press(cx, handle, "up");
    assert_eq!(page(cx), "plugins");
    press(cx, handle, "home");
    assert_eq!(page(cx), "appearance");
    // On a row of choices the arrows choose inside the row, and the page stays.
    assert!(tab_to(cx, handle, &view, "density", 40), "a row of choices is a stop");
    press(cx, handle, "right");
    assert_eq!(*picked.borrow(), [Pick::Density(config::Density::Compact)]);
    assert_eq!(page(cx), "appearance", "the arrows did not turn the page");
    press(cx, handle, "left");
    assert_eq!(picked.borrow().len(), 1, "at its first choice a left arrow goes nowhere: it is the row's and is taken");
    assert_eq!(page(cx), "appearance");
    // A stepper goes up and down with them.
    assert!(tab_to(cx, handle, &view, "size", 40), "a stepper is a stop");
    press(cx, handle, "up");
    press(cx, handle, "down");
    let sizes: Vec<f32> = picked.borrow().iter().filter_map(|pick| if let Pick::FontSize(size) = pick { Some(*size) } else { None }).collect();
    let now = Config::default().font.size;
    assert_eq!(sizes, [now + 1.0, now - 1.0]);
}

/// Every title the search can find, page by page, as the rows are built now.
fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<(Page, &'static str)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let mut all = Vec::new();
            for page in Page::ALL {
                let items = view.items(page, window, cx);
                let mut seen = Vec::new();
                searchable(&items, None, &mut seen);
                all.extend(seen.into_iter().map(|(title, ..)| (page, title)));
            }
            all
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_key_of_dictation_and_pointing_at_the_screen_are_each_set_on_one_page_with_a_link_from_the_other_and_every_key_well_ends_at_one_edge(
    cx: &mut TestAppContext,
) {
    let mut config = Config::default();
    config.region.enabled = true;
    config.voice.enabled = true;
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &config);
    let boxes = drawn(cx, handle);
    // On Shortcuts the key for pointing at the screen and the switch for talking after the frame are set; the key of dictation
    // is not, and a link goes to the page that has it.
    assert!(boxes.has("shortcut-3") && boxes.has("region-talk"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("shortcut-1") && boxes.has("link-dictation-key"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // Every well that is drawn has one width and ends at one edge, with the button that turns it off or the room it keeps.
    let wells: Vec<Spot> = (0..6).filter_map(|id| boxes.0.get(&format!("shortcut-{id}")).copied()).collect();
    assert!(wells.len() >= 4, "{wells:?}");
    assert!(wells.iter().all(|well| same(well.x, wells[0].x) && same(well.right(), wells[0].right())), "{wells:?}");
    // The link goes to the page and the key is there.
    click(cx, handle, "link-dictation-key");
    assert_eq!(cx.update(|cx| view.read(cx).page), Page::Dictation);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("shortcut-1") && !boxes.has("link-dictation-key"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // On Tools the key for pointing at the screen and its talk are not set: a link goes to Shortcuts, and the button that tries
    // pointing out stays.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Tools, window, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("shortcut-3") && !boxes.has("region-talk"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("link-point-at-the-screen") && boxes.has("region-now"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "link-point-at-the-screen");
    assert_eq!(cx.update(|cx| view.read(cx).page), Page::Shortcuts);
}

#[gpui_kit::test]
fn a_shortcut_has_one_title_in_its_row_and_in_the_message_that_another_has_its_keys(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.voice.enabled = true;
    config.region.enabled = true;
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &config);
    let all = titles(cx, handle, &view);
    let (hotkey, voice, rail, region, waiting, quick) =
        (config.hotkey.key.clone(), config.voice.key.clone(), config.rail.key.clone(), config.region.key.clone(), config.next_waiting.clone(), config.quick_entry.key.clone());
    let keys = [
        (Shortcut::Window, hotkey),
        (Shortcut::Dictation, voice),
        (Shortcut::Agents, rail),
        (Shortcut::Region, region),
        (Shortcut::NextWaiting, waiting),
        (Shortcut::QuickEntry, quick),
    ];
    for (which, _) in &keys {
        // The title of its row is found once in the settings, and it is the one the message says.
        let name = shortcut_name(*which);
        assert_eq!(all.iter().filter(|(_, title)| *title == name).count(), 1, "{name} is not the title of one row: {all:?}");
    }
    // Another shortcut that is asked for the keys of one that is on is told by that name.
    cx.update(|cx| {
        let view = view.read(cx);
        for (which, spec) in &keys {
            if spec.trim().is_empty() || hotkey::parse(spec).is_err() {
                continue;
            }
            let other = keys.iter().map(|(other, _)| *other).find(|other| other != which).expect("another shortcut");
            assert_eq!(view.used_by(other, spec), Some(shortcut_name(*which)), "{which:?}");
        }
    });
}

/// Two edges that are one to the eye: within a point (the controls are read to the whole point).
fn one_edge(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0
}

#[gpui_kit::test]
fn the_file_link_of_an_empty_automations_page_stands_on_the_column_and_the_cards_bleed_for_their_fill(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Schedules, &Config::default());
    let boxes = drawn(cx, handle);
    // The link has the room of one row at its left, and the cards are the room of one row wider than the words they hold: the
    // fill bleeds, the column does not. (A library button's probe is inside its padding, so the link is the one to measure.)
    let (link, card) = (boxes.at("schedules-open-config"), boxes.at("schedule-tpl-triage"));
    assert!(one_edge(link.x, card.x + controls::MD), "the link starts at {}, the card at {}", link.x, card.x);
}

#[gpui_kit::test]
fn the_line_under_the_automations_ends_where_the_switches_of_their_rows_do(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let boxes = drawn(cx, handle);
    let (link, switch) = (boxes.at("schedules-open-config"), boxes.at("schedule-switch-1"));
    assert!(one_edge(link.right(), switch.right()), "the link ends at {}, the switch at {}", link.right(), switch.right());
}

#[gpui_kit::test]
fn computer_rows_hold_still_when_a_computer_answers_and_offer_row_menu_and_unfolds(cx: &mut TestAppContext) {
    use crate::remote::Build;

    let cfg = Config {
        machines: vec![
            config::MachineConfig { name: "denied".into(), host: "me@denied".into(), command: None, ssh_args: Vec::new(), watch: false },
            config::MachineConfig { name: "changed".into(), host: "me@changed".into(), command: None, ssh_args: Vec::new(), watch: false },
            config::MachineConfig { name: "good".into(), host: "me@good".into(), command: None, ssh_args: Vec::new(), watch: false },
        ],
        ..Config::default()
    };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &cfg);

    // Let `"settings-card"` finish its `widgets::arrive` rise before measuring row positions;
    // otherwise wall-clock progress along the 120 ms arrival curve shifts the whole card by
    // 0.5–1.5 pt between `before`, `after`, and `with_menu`.
    drawn(cx, handle);
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));

    let before = drawn(cx, handle);
    let y1_before = before.at("forget-machine-1").y;
    let y2_before = before.at("forget-machine-2").y;
    let y_add_before = before.at("add-machine").y;

    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.standing.insert(
                "denied".into(),
                Standing::Failed(
                    "me@denied: Permission denied (publickey).\n\nssh could not sign in to me@denied without a password. Put your ssh key on that computer (`ssh-copy-id me@denied`), or start your ssh agent (`ssh-add`) if the key has a passphrase.".into(),
                ),
            );
            view.standing.insert(
                "changed".into(),
                Standing::Failed(
                    "@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nOffending ECDSA key in /Users/me/.ssh/known_hosts:7\nHost key verification failed.\n\nThe host key of me@changed has changed since ssh last went there. Someone may be in the middle, or the computer was rebuilt: check in a terminal (`ssh me@changed`) before trusting the new key.".into(),
                ),
            );
            view.standing.insert("good".into(), Standing::Reached(None));
            view.builds.insert("good".into(), Build::Same);
            cx.notify();
        });
    })
    .unwrap();

    let after = drawn(cx, handle);
    assert_eq!(after.at("forget-machine-1").y, y1_before, "forget-machine-1 moved when row 0 answered");
    assert_eq!(after.at("forget-machine-2").y, y2_before, "forget-machine-2 moved when rows 0 and 1 answered");
    assert_eq!(after.at("add-machine").y, y_add_before, "add-machine moved when rows 0, 1 and 2 answered");

    // Unreached computers do not have watch, ports, files or meter controls; reached computer has Open, menu button and Remove, with secondary actions tucked in the menu.
    for gone in [
        "watch-machine-0",
        "ports-machine-0",
        "files-machine-0",
        "computer-meters-denied",
        "watch-machine-2",
        "agents-machine-2",
        "update-machine-2",
        "ports-machine-2",
        "files-machine-2",
    ] {
        assert!(!after.has(gone), "{gone} should not be in controls before opening the menu");
    }
    for present in [
        "how-machine-0",
        "how-machine-1",
        "details-machine-1",
        "open-machine-2",
        "more-machine-2",
        "menu-machine-2",
        "forget-machine-2",
        "computer-meters-good",
    ] {
        assert!(after.has(present), "{present} should be in controls");
    }

    // Opening the menu on the reached computer reveals Watch, Agents, Update there, Ports and Files without moving add-machine.
    click(cx, handle, "more-machine-2");
    let with_menu = drawn(cx, handle);
    for in_menu in [
        "try-machine-2",
        "watch-machine-2",
        "agents-machine-2",
        "update-machine-2",
        "ports-machine-2",
        "files-machine-2",
    ] {
        assert!(with_menu.has(in_menu), "{in_menu} should be in controls when the row menu is open");
    }
    assert_eq!(with_menu.at("add-machine").y, y_add_before, "opening the floating row menu should not move add-machine");
}

