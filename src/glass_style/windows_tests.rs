//! The Windows table of the Glass, next to the Mac's (`build213`): what is pinned, and what is asked of the two tables alike.

use super::*;

#[test]
fn a_test_is_the_macs_on_every_system_and_windows_is_asked_for_by_name() {
    // A window test is a Mac's on every system, so that the pictures and the numbers of the look do not depend on the machine that ran them.
    assert_eq!(Platform::here(), Platform::Mac);
    for dark in [true, false] {
        for strength in [Strength::Calm, Strength::Clear] {
            assert_eq!(strength.alphas(dark), strength.alphas_on(Platform::Mac, dark), "dark {dark}, {strength:?}");
        }
        assert_eq!(tint_alpha(dark), tint_alpha_on(Platform::Mac, dark));
    }
}

#[test]
fn the_windows_table_is_these_numbers_and_the_macs_is_the_table_of_the_style() {
    let calm = |platform, dark| Strength::Calm.alphas_on(platform, dark);
    assert_eq!(calm(Platform::Mac, true), Alphas { pane: GLASS_DARK, side: SIDE_DARK, panel: PANEL_DARK, well: WELL_DARK });
    assert_eq!(calm(Platform::Mac, false), Alphas { pane: GLASS_LIGHT, side: SIDE_LIGHT, panel: PANEL_LIGHT, well: WELL_LIGHT });
    // The glass of macOS 26 is the Mac's table with the dark pane and sidebar that the counted tint leaves room for (build298).
    assert_eq!(calm(Platform::MacTinted, true), Alphas { pane: GLASS_DARK_TINTED, side: SIDE_DARK_TINTED, panel: PANEL_DARK, well: WELL_DARK });
    assert_eq!(calm(Platform::MacTinted, false), calm(Platform::Mac, false));
    assert_eq!(calm(Platform::Windows, true), Alphas { pane: WIN_PANE_DARK, side: WIN_SIDE_DARK, panel: WIN_PANEL_DARK, well: WIN_WELL_DARK });
    assert_eq!(calm(Platform::Windows, false), Alphas { pane: WIN_PANE_LIGHT, side: WIN_SIDE_LIGHT, panel: WIN_PANEL_LIGHT, well: WIN_WELL_LIGHT });
    assert_eq!((WIN_PANE_DARK, WIN_SIDE_DARK, WIN_PANEL_DARK, WIN_WELL_DARK), (0.84, 0.74, 0.80, 0.60), "a dark look on the acrylic of Windows");
    assert_eq!((WIN_PANE_LIGHT, WIN_SIDE_LIGHT, WIN_PANEL_LIGHT, WIN_WELL_LIGHT), (0.72, 0.62, 0.68, 0.50), "a light look on the acrylic of Windows");
    assert_eq!((WIN_TINT_DARK, WIN_TINT_LIGHT), (0.34, 0.20), "the tint that the system lays under the window");
    assert_eq!((TINT_DARK, TINT_LIGHT), (0.34, 0.26), "and the Mac's, which has not moved");
}

#[test]
fn both_tables_keep_the_order_of_the_surfaces_and_none_is_all_but_gone_at_either_strength() {
    for platform in [Platform::Mac, Platform::Windows] {
        for dark in [true, false] {
            for strength in [Strength::Calm, Strength::Clear] {
                let a = strength.alphas_on(platform, dark);
                assert!(a.pane > a.panel && a.panel > a.side && a.side > a.well, "{platform:?} dark {dark} {strength:?}: {a:?}");
                assert!(a.well > 0.3 && a.pane < 1.0, "{platform:?} dark {dark} {strength:?}: {a:?}");
            }
        }
    }
    // The dark look on the glass of macOS 26 is not in the loop above on purpose, and says why over the line (build298): its pane (62) and sidebar (47) are the pair that the counted tint leaves room for, and
    // they stand UNDER the panel (80) and the well (60), which that change did not move. What still holds is that the sidebar is the most see-through of the four and that nothing is all but gone.
    for strength in [Strength::Calm, Strength::Clear] {
        let a = strength.alphas_on(Platform::MacTinted, true);
        assert!(a.side < a.pane && a.side < a.well && a.side < a.panel, "{strength:?}: {a:?}");
        assert!(a.well > 0.3 && a.pane < 1.0, "{strength:?}: {a:?}");
    }
}

#[test]
fn the_acrylic_of_windows_takes_less_of_a_light_tint_than_a_mac_and_as_much_of_a_dark_one() {
    // Over a mid grey desktop the acrylic reads 85 of 255 under a tint of near black at 34 per cent (the Mac's glass: 88) and 172 under white at 26 per cent
    // (the Mac's: 161): white lifts more on the acrylic, so a Windows light tint is the smaller one that reads what the Mac's reads.
    assert_eq!(tint_alpha_on(Platform::Windows, true), tint_alpha_on(Platform::Mac, true));
    assert!(tint_alpha_on(Platform::Windows, false) < tint_alpha_on(Platform::Mac, false));
    for platform in [Platform::Mac, Platform::Windows] {
        for dark in [true, false] {
            let alpha = tint_alpha_on(platform, dark);
            assert!((0.1..=0.5).contains(&alpha), "{platform:?} dark {dark}: a tint of {alpha} is neither a veil nor a fill");
        }
    }
}

#[test]
fn mica_is_a_narrow_grey_and_the_two_ends_of_it_are_on_the_side_of_the_look() {
    assert_eq!(mica_bounds(true), [0, MICA_DARK_LIGHTEST]);
    assert_eq!(mica_bounds(false), [MICA_LIGHT_DARKEST, 255]);
    const { assert!(MICA_DARK_LIGHTEST < 0x80 && MICA_LIGHT_DARKEST > 0x80, "a dark Mica is dark and a light one is light") };
    // What was measured on Windows 11 behind two wallpapers (a blue one and a mid grey one): 31 to 37 and 32 for the dark, 242 to 249 for the light.
    const { assert!(MICA_DARK_LIGHTEST >= 37 && MICA_LIGHT_DARKEST <= 242, "the ends hold what was measured") };
    for dark in [true, false] {
        let [low, high] = mica_bounds(dark);
        assert!((low..=high).contains(&mica_typical(dark)), "a picture draws a Mica that is one the look is held to (dark {dark})");
    }
}
