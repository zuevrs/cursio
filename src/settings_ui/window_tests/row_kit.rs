//! The kit's row and head (`build169_settings_kit_select`, k1). A row is a title with what it does at the left and ONE control at the
//! right, and the control is narrow: the row's own words set how tall it is, so that every row of a page has the pitch of its sentence.
//! The one control that ran past a quarter of the sheet was a track of four or more words (255 to 376 points): it took the sentence's
//! room, and a row that is 59 points tall by its words became 76 or 93. And a group has ONE head, the kit's `settings_section_header`
//! (15 on 22): the Computers page drew the name of its list in a second, smaller one.
//!
//! (The windows are here and not in `tests/` because both rules are read off boxes that a window drew.)

use super::*;

/// The widest a control may be at the right of a title, in points: a switch, a track of two or three words, a stepper, a key well, a
/// button or a select all stand well inside it. Rows whose control is a picture tile (`RowFit::Tall`) or chips that wrap (`RowFit::Chips`) are
/// not rows of this kind and are not measured.
const CONTROL_MOST: f32 = 260.0;

/// The controls of today that are wider, as the default config draws them on every page: page, the row's name as its probe says it
/// (`settings-control-NAME`), and what the control is. THE TABLE ONLY SHRINKS: a line is added to it by nobody (a control of this width is a
/// select, `controls::select`), and a line that is no longer true is taken out, which the second half of the test below makes it say.
/// (The widths are the test renderer's, whose font is about a tenth wider than the real one: the first three are a few points over.)
const WIDE_TODAY: &[(Page, &str, &str)] = &[
    (Page::Appearance, "agent-icons", "a track of four words or more: item k2 makes it a select"),
    (Page::Appearance, "color-scheme", "the strip of swatches and the name chip: the Appearance page's own item takes it out"),
    (Page::Appearance, "tab-details", "three small switches in one row: the Appearance page's own item takes them out"),
    (Page::Appearance, "tab-icon-colour", "a track of four words or more: item k2 makes it a select"),
    (Page::Terminal, "blink-speed", "a track of four words or more: item k2 makes it a select"),
    (Page::Terminal, "fade-panes-that-are-not-in-front", "a track of four words or more: item k2 makes it a select"),
    (Page::Terminal, "family", "the font chips that wrap: the Terminal page's own item takes them out"),
    (Page::Terminal, "option-as-meta", "a track of four words or more: item k2 makes it a select"),
    (Page::Terminal, "palette-colour-for-the-line", "a track of four words or more: item k2 makes it a select"),
    (Page::Terminal, "scroll-speed", "a track of four words or more: item k2 makes it a select"),
    (Page::Terminal, "shape", "a track of four words or more: item k2 makes it a select"),
];

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// Asks the rows to draw `settings-control-NAME` for as long as it lives, and gives that back when it ends (also when an assertion fails).
struct Probing;

impl Probing {
    fn on() -> Probing {
        PROBE_CONTROLS.with(|flag| flag.set(true));
        Probing
    }
}

impl Drop for Probing {
    fn drop(&mut self) {
        PROBE_CONTROLS.with(|flag| flag.set(false));
    }
}

/// "No control wider than 260 points stands at the right of a title": the widths of the controls of every page at rest.
#[gpui_kit::test]
fn no_control_wider_than_260_points_stands_at_the_right_of_a_title(cx: &mut TestAppContext) {
    let _probing = Probing::on();
    let mut wide: Vec<(Page, String, f32)> = Vec::new();
    for page in Page::ALL {
        let (_guard, handle, _view) = settings_window(cx, page, &Config::default());
        for (name, spot) in drawn(cx, handle).0.iter().filter(|(name, _)| name.starts_with("settings-control-")) {
            if spot.w > CONTROL_MOST {
                wide.push((page, name.trim_start_matches("settings-control-").to_string(), spot.w));
            }
        }
    }
    let said = |rows: Vec<&(Page, String, f32)>| rows.iter().map(|(page, name, w)| format!("{page:?} {name} {w:.0}")).collect::<Vec<_>>();
    let is_listed = |page: Page, name: &str| WIDE_TODAY.iter().any(|(listed, row, _)| *listed == page && *row == name);
    let new: Vec<_> = wide.iter().filter(|(page, name, _)| !is_listed(*page, name)).collect();
    assert!(new.is_empty(), "a control wider than {CONTROL_MOST} points stands at the right of a title (it is a select, `controls::select`): {:?}", said(new));
    let gone: Vec<_> = WIDE_TODAY.iter().filter(|(page, name, _)| !wide.iter().any(|(has, row, _)| has == page && row == name)).collect();
    assert!(gone.is_empty(), "these rows are not wider than {CONTROL_MOST} points any more: take them out of WIDE_TODAY: {gone:?}");
}

/// "One head size on the Computers page": the list's name is a head of the kit like `Add a computer`, on a line of 22.
#[gpui_kit::test]
fn the_computers_page_has_one_size_of_head(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("studio", "me@studio")], ..Config::default() };
    let (_guard, handle, _view) = settings_window(cx, Page::Computers, &config);
    let boxes = drawn(cx, handle);
    for name in ["settings-header-your-computers", "settings-header-add-a-computer"] {
        assert!(boxes.has(name), "{name} is not drawn: the heads of the page are {:?}", boxes.0.keys().filter(|key| key.starts_with("settings-header-")).collect::<Vec<_>>());
    }
    for (name, spot) in boxes.0.iter().filter(|(name, _)| name.starts_with("settings-header-")) {
        assert!(same(spot.h, controls::SECTION_LINE), "{name} is not on the kit's line of {}: {spot:?}", controls::SECTION_LINE);
    }
}
