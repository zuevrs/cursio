//! The settings in GPUI's test context: where the cards, the pictures to choose a look by, the dots of the colour scheme, the pages
//! down the side and the lines that open the advanced settings are drawn, and what a click on them does. Nothing is started and
//! nothing is written: no pane, no agent, no computer is asked, and what a click chooses is only heard from the window.

use super::*;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext, WindowOptions};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The window's controls are known to one registry for the whole process: one window at a time reads it.
static WINDOW_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
fn settings_window(cx: &mut TestAppContext, page: Page, config: &Config) -> (std::sync::MutexGuard<'static, ()>, AnyWindowHandle, Entity<SettingsView>) {
    let guard = WINDOW_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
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
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
    })
    .expect("the window is open");
    Drawn(
        crate::probe::all()
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                let mut nums = rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
                Some((name.to_string(), Spot { x: nums.next()?, y: nums.next()?, w: nums.next()?, h: nums.next()? }))
            })
            .collect(),
    )
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str) {
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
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
    assert!(
        field.y >= line.bottom() && same(line.y, shut.at("settings-advanced-terminal").y),
        "field={field:?} line={line:?} shut_line={:?}",
        shut.at("settings-advanced-terminal")
    );
    assert!(open.at("font-family").y > field.bottom());
    click(cx, handle, "settings-advanced-terminal");
    let shut_again = drawn(cx, handle);
    assert!(!shut_again.has("history-file-field"));
    assert!(
        same(shut_again.at("font-family").y, shut.at("font-family").y),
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
fn the_pages_are_down_the_side_in_groups_each_under_its_word_and_the_file_is_below_them(cx: &mut TestAppContext) {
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
    for pair in Page::ALL.windows(2) {
        assert!(page(pair[0]).bottom() <= page(pair[1]).y + 0.5, "{:?} is not over {:?}", pair[0], pair[1]);
        assert!(same(page(pair[0]).x, page(pair[1]).x), "the pages are one column");
    }
    for (at, one) in Page::ALL.iter().enumerate() {
        if at > 0 && Page::ALL[at - 1].group() == one.group() {
            continue;
        }
        let word = boxes.at(&format!("settings-group-{}", one.group().to_lowercase()));
        assert!(word.bottom() <= page(*one).y + 0.5, "the word of {} is not over its first page", one.group());
        if at > 0 {
            assert!(word.y >= page(Page::ALL[at - 1]).bottom() - 0.5, "the word of {} is not under the page before it", one.group());
        }
    }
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
    let (_guard, handle, _view) = settings_window(cx, Page::Computers, &config);
    let boxes = drawn(cx, handle);
    let body = boxes.at("settings-body");
    let (check, remove) = (boxes.at("try-machine-0"), boxes.at("forget-machine-0"));
    assert!((check.middle() - remove.middle()).abs() <= 1.5, "{check:?} and {remove:?} are not on one line");
    assert!(check.right() <= remove.x && remove.right() <= body.right());
    // It has not answered: there is no Open yet, and the tools are the line under.
    assert!(!boxes.has("open-machine-0") && !boxes.has("agents-machine-0"));
    let (watch, ports, files) = (boxes.at("watch-machine-0"), boxes.at("ports-machine-0"), boxes.at("files-machine-0"));
    assert!(watch.y >= check.bottom() && ports.y >= check.bottom());
    assert!(same(ports.middle(), files.middle()) && ports.right() <= files.x);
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

