//! Where the frames of the study's list were taken a step of what floats (build168, s9), and what they no longer say: a frame that sits in a long `render` cannot be got at by a test
//! without a window, so the program's own text is read. Each file says the one call that gives its frame the corner, the ring and the shadow of its step (at least so many times),
//! and does not say what it said (a padding of 14 or 22, two of the seven that are off the ladder, or the shadow that one surface cast for itself). The frames that were taken out
//! of a `render` (the Thread's docks, the tips, the toast) are read as data in their own tests.

struct Site {
    file: &'static str,
    text: &'static str,
    says: &'static [(&'static str, usize)],
    no_more: &'static [&'static str],
}

const SITES: &[Site] = &[
    Site {
        file: "workspace/rail_menus.rs",
        text: include_str!("../workspace/rail_menus.rs"),
        says: &[("widgets::card_of(theme, crate::design::CARD)", 1)],
        no_more: &[".p(px(14.0))"],
    },
    Site { file: "shell.rs", text: include_str!("../shell.rs"), says: &[("widgets::card_of(theme, crate::design::CARD)", 1)], no_more: &[".p(px(22.0))"] },
    Site { file: "settings_ui/computers.rs", text: include_str!("../settings_ui/computers.rs"), says: &[("widgets::card_of(theme, design::POP)", 1)], no_more: &[] },
    Site { file: "workspace/peek.rs", text: include_str!("../workspace/peek.rs"), says: &[("widgets::card_of(theme, crate::design::CARD)", 1)], no_more: &[] },
    Site { file: "welcome_ui.rs", text: include_str!("../welcome_ui.rs"), says: &[("widgets::card_of(theme, crate::design::CARD)", 1)], no_more: &[] },
    Site { file: "import_ui.rs", text: include_str!("../import_ui.rs"), says: &[("widgets::card_of(theme, crate::design::CARD)", 1)], no_more: &[] },
    // MENDED to the new fact: the palette no longer comes down over a scrim on the sheet's step, it floats on a step of its own (`design::palette::PANEL`: the sheet's shadow, the corner of a popup).
    Site { file: "palette.rs", text: include_str!("../palette.rs"), says: &[(".elevated(&theme, measure::PANEL)", 1)], no_more: &[] },
    Site { file: "chat_ui/omp_settings/sheet.rs", text: include_str!("../chat_ui/omp_settings/sheet.rs"), says: &[(".elevated(&theme, crate::design::SHEET)", 1)], no_more: &[] },
    // The cards docked over the Thread's field come up as `TRAY_IN` says (the pure steps are `tray_step`'s tests) and the list of offers, a popover, as `POP_IN` says (`pop_step`): the call that
    // wraps each of them is read here, since a window test never sees them move (the clock of a test stands still, so `tray_moves` is false there).
    Site { file: "chat_ui/ask_dock.rs", text: include_str!("../chat_ui/ask_dock.rs"), says: &[("motion::tray_in(super::motion::tray_moves(), dock,", 1)], no_more: &[] },
    Site { file: "chat_ui/view_offers.rs", text: include_str!("../chat_ui/view_offers.rs"), says: &[("motion::pop_in(super::motion::tray_moves(), list,", 1), (".elevated(theme, design::POP.list())", 1)], no_more: &[] },
    // The trays that a pill of the row opens (`foot_chips`): the ground of a tray (the soft shadow of step 2 round the corner of a panel) and the way each comes, a tray as `TRAY_IN` says and the offered files, the small
    // popover of `@`, as `POP_IN` says.
    Site {
        file: "chat_ui/foot_chips.rs",
        text: include_str!("../chat_ui/foot_chips.rs"),
        says: &[(".shadow(design::CARD.shadow.of(&theme))", 1), ("motion::tray_in(super::motion::tray_moves(), tray,", 1), ("motion::pop_in(super::motion::tray_moves(), list,", 1)],
        no_more: &[],
    },
    Site { file: "chat_ui/side/card.rs", text: include_str!("../chat_ui/side/card.rs"), says: &[("motion::tray_in(crate::chat_ui::motion::tray_moves(), root,", 1)], no_more: &[] },
    // The Quick Entry window leaves 24 points round its card (`quick_entry::MARGIN`), and the shadow of a sheet is seen 33 to 45 out: it would be cut at the window's edge and show as a line,
    // so its card and its list take the tight shadow of step 2, and the copy of `cast` that it kept for itself is gone.
    Site {
        file: "quick_entry_ui.rs",
        text: include_str!("../quick_entry_ui.rs"),
        says: &[(".elevated(&theme, design::CARD)", 2)],
        no_more: &["fn cast(", ".shadow(cast("],
    },
];

#[test]
fn every_frame_of_the_list_asks_for_its_step_and_says_none_of_what_it_said() {
    for site in SITES {
        for (call, least) in site.says {
            let count = site.text.matches(call).count();
            assert!(count >= *least, "src/{}: says `{call}` {count} times, and a frame of the list asks for it {least}", site.file);
        }
        for old in site.no_more {
            assert!(!site.text.contains(old), "src/{}: still says `{old}`", site.file);
        }
    }
}
