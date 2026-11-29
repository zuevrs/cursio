//! What the rail's windows ask of the system about where they show: which Spaces they are on, how they sit over other
//! windows, whether they go away when the app is not in front. It is decided here, from how the app lives (with a
//! Dock icon, or without one) and from `rail_everywhere`, and the calls that hand it to the system are in `macos`: what
//! is asked can be tested, and `cursio rail status` can put what the system was given beside what was meant.
//!
//! What the system does with it over another app's full-screen window is not something a test can see (it has no
//! Spaces). `Expect` says what is believed of that, and nothing here claims more.

/// How the app lives among the system's apps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    /// With a Dock icon, and a menu of its own while it is in front.
    #[cfg(any(not(windows), test))]
    Regular,
    /// Without a Dock icon: it lives in the menu bar alone (`[hotkey] over_fullscreen`).
    #[cfg(any(not(windows), test))]
    Accessory,
    /// Not shown at all, and with no windows.
    #[cfg(any(not(windows), test))]
    Prohibited,
}

impl Policy {
    /// The system's own number for it (`NSApplicationActivationPolicy`).
    #[cfg(any(not(windows), test))]
    pub fn from_number(number: i64) -> Option<Policy> {
        match number {
            0 => Some(Policy::Regular),
            1 => Some(Policy::Accessory),
            2 => Some(Policy::Prohibited),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            #[cfg(any(not(windows), test))]
            Policy::Regular => "regular (a Dock icon)",
            #[cfg(any(not(windows), test))]
            Policy::Accessory => "accessory (no Dock icon)",
            #[cfg(any(not(windows), test))]
            Policy::Prohibited => "prohibited (no windows)",
        }
    }
}

/// The system's own numbers for how a window sits among the Spaces (`NSWindowCollectionBehavior`): `macos` has a test that
/// they are the ones the system has.
#[cfg(any(not(windows), test))]
pub mod space {
    /// On every Space at once.
    pub const ALL_SPACES: u64 = 1 << 0;
    /// On the Space that is in front when it is brought forward, and there only.
    pub const ACTIVE_SPACE: u64 = 1 << 1;
    /// Left alone by Mission Control, as the desktop is.
    pub const STATIONARY: u64 = 1 << 4;
    /// Not one of the windows that Command-` goes through.
    pub const IGNORES_CYCLE: u64 = 1 << 6;
    /// May be on the same Space as a window that has the whole screen.
    pub const FULL_SCREEN_AUXILIARY: u64 = 1 << 8;
}

/// How high the rail's windows sit: above ordinary windows and the menu bar (24), under what menus open over (101).
#[cfg(any(not(windows), test))]
pub const LEVEL: i64 = 25;

/// What the rail's windows are to ask of the system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelPlan {
    pub level: i64,
    /// `NSWindowCollectionBehavior`, as the system numbers it.
    pub behaviour: u64,
    /// A floating panel: one that is not taken for a document, and is kept above the windows beside it.
    pub floating: bool,
    /// Whether it goes away when the app is not in front. It does not: that is when the rail is wanted.
    pub hides_on_deactivate: bool,
    /// Whether it goes when the app is hidden (Command-H).
    pub can_hide: bool,
    pub expect: Expect,
}

/// Whether the rail may be expected over another app's full-screen window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    /// On every Space, and the app has no Dock icon: believed to be shown there (the way a menu bar app's panel is).
    #[cfg(any(not(windows), test))]
    Yes,
    /// On every Space, but the app has a Dock icon: believed to be kept out by the system whatever the window asks for
    /// (nothing of Apple's says so; apps that tried say so). It asks as far as it can, and `over_fullscreen` is what
    /// takes the Dock icon away.
    #[cfg(any(not(windows), test))]
    Doubtful,
    /// Not asked to be on every Space: it is only where it was brought forward.
    #[cfg(any(not(windows), test))]
    No,
}

impl Expect {
    pub fn word(self) -> &'static str {
        match self {
            #[cfg(any(not(windows), test))]
            Expect::Yes => "yes (believed: on every Space, and the app has no Dock icon)",
            #[cfg(any(not(windows), test))]
            Expect::Doubtful => "doubtful (believed: the system keeps a window of an app with a Dock icon off another app's full screen)",
            #[cfg(any(not(windows), test))]
            Expect::No => "no (the rail is not asked to be on every Space)",
        }
    }
}

/// What the rail's windows are to ask: `everywhere` is `rail_everywhere` of the config. The kind of the app does not
/// change what is asked (it asks all it can); it changes only what is to be expected of it.
#[cfg(any(not(windows), test))]
pub fn panel_plan(policy: Policy, everywhere: bool) -> PanelPlan {
    let behaviour = if everywhere {
        space::ALL_SPACES | space::FULL_SCREEN_AUXILIARY | space::STATIONARY | space::IGNORES_CYCLE
    } else {
        space::ACTIVE_SPACE | space::FULL_SCREEN_AUXILIARY | space::IGNORES_CYCLE
    };
    let expect = match (everywhere, policy) {
        (true, Policy::Accessory) => Expect::Yes,
        (true, Policy::Regular) => Expect::Doubtful,
        _ => Expect::No,
    };
    PanelPlan { level: LEVEL, behaviour, floating: true, hides_on_deactivate: false, can_hide: false, expect }
}

/// How high the quick terminal's panel sits: the floating level (`NSFloatingWindowLevel`), over ordinary windows and under the menu bar, where the rail's windows are over the menu bar.
#[cfg(any(not(windows), test))]
pub const QUICK_LEVEL: i64 = 3;

/// What the quick terminal's panel is to ask of the system: the floating level, every Space, beside a full-screen window and out of the cycle of Command-`, and (as the rail's) it goes
/// neither when the app is not in front nor when the app is hidden. The same is asked whatever the kind of the app; what is to be expected over another app's full screen is the
/// rail's belief (`Expect`), and no test can see it.
#[cfg(any(not(windows), test))]
pub fn quick_plan(policy: Policy) -> PanelPlan {
    let expect = match policy {
        Policy::Accessory => Expect::Yes,
        Policy::Regular => Expect::Doubtful,
        Policy::Prohibited => Expect::No,
    };
    PanelPlan {
        level: QUICK_LEVEL,
        behaviour: space::ALL_SPACES | space::FULL_SCREEN_AUXILIARY | space::IGNORES_CYCLE,
        floating: true,
        hides_on_deactivate: false,
        can_hide: false,
        expect,
    }
}

/// The names of the bits of `NSWindowCollectionBehavior`, as the system's own documentation spells them.
const BEHAVIOURS: &[(u64, &str)] = &[
    (1 << 0, "canJoinAllSpaces"),
    (1 << 1, "moveToActiveSpace"),
    (1 << 2, "managed"),
    (1 << 3, "transient"),
    (1 << 4, "stationary"),
    (1 << 5, "participatesInCycle"),
    (1 << 6, "ignoresCycle"),
    (1 << 7, "fullScreenPrimary"),
    (1 << 8, "fullScreenAuxiliary"),
    (1 << 9, "fullScreenNone"),
    (1 << 11, "fullScreenAllowsTiling"),
    (1 << 12, "fullScreenDisallowsTiling"),
    (1 << 16, "primary"),
    (1 << 17, "auxiliary"),
    (1 << 18, "canJoinAllApplications"),
];

/// A collection behaviour in words: the names of the bits that are set, in the order of the bits; a bit that has no
/// name is told by its number; none is `none`.
pub fn behaviour_words(bits: u64) -> String {
    let mut words: Vec<String> = BEHAVIOURS.iter().filter(|(bit, _)| bits & bit != 0).map(|(_, name)| (*name).to_string()).collect();
    let named: u64 = BEHAVIOURS.iter().fold(0, |all, (bit, _)| all | bit);
    for shift in 0..64 {
        let bit = 1u64 << shift;
        if bits & bit != 0 && named & bit == 0 {
            words.push(format!("bit {shift}"));
        }
    }
    if words.is_empty() { "none".to_string() } else { words.join(" ") }
}

/// A window level as the number and, where the system has a name for it, the name: `25 (status)`.
pub fn level_words(level: i64) -> String {
    let name = match level {
        0 => "normal",
        3 => "floating",
        8 => "modal panel",
        20 => "dock",
        24 => "main menu",
        25 => "status",
        101 => "pop-up menu",
        1000 => "screen saver",
        _ => return level.to_string(),
    };
    format!("{level} ({name})")
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLICIES: [Policy; 3] = [Policy::Regular, Policy::Accessory, Policy::Prohibited];

    #[test]
    fn on_every_space_it_is_beside_full_screen_windows_out_of_the_cycle_and_kept_when_the_app_is_not_in_front() {
        for policy in POLICIES {
            let plan = panel_plan(policy, true);
            assert_eq!(plan.level, LEVEL);
            assert_eq!(
                plan.behaviour,
                space::ALL_SPACES | space::FULL_SCREEN_AUXILIARY | space::STATIONARY | space::IGNORES_CYCLE
            );
            assert!(plan.floating && !plan.hides_on_deactivate && !plan.can_hide);
        }
    }

    #[test]
    fn not_everywhere_it_is_on_the_space_it_was_brought_forward_on() {
        let plan = panel_plan(Policy::Regular, false);
        assert_eq!(plan.behaviour, space::ACTIVE_SPACE | space::FULL_SCREEN_AUXILIARY | space::IGNORES_CYCLE);
        assert_eq!(plan.behaviour & space::ALL_SPACES, 0);
        assert!(plan.floating && !plan.hides_on_deactivate && !plan.can_hide);
    }

    #[test]
    fn a_window_is_never_asked_to_be_on_every_space_and_on_the_one_in_front_together() {
        for policy in POLICIES {
            for everywhere in [true, false] {
                let bits = panel_plan(policy, everywhere).behaviour;
                assert!(bits & space::ALL_SPACES == 0 || bits & space::ACTIVE_SPACE == 0, "{bits:b}");
            }
        }
    }

    #[test]
    fn the_kind_of_the_app_changes_what_is_expected_and_not_what_is_asked() {
        for everywhere in [true, false] {
            let regular = panel_plan(Policy::Regular, everywhere);
            let accessory = panel_plan(Policy::Accessory, everywhere);
            assert_eq!(PanelPlan { expect: Expect::No, ..regular }, PanelPlan { expect: Expect::No, ..accessory });
        }
        assert_eq!(panel_plan(Policy::Accessory, true).expect, Expect::Yes);
        assert_eq!(panel_plan(Policy::Regular, true).expect, Expect::Doubtful);
        assert_eq!(panel_plan(Policy::Prohibited, true).expect, Expect::No);
        for policy in POLICIES {
            assert_eq!(panel_plan(policy, false).expect, Expect::No);
        }
    }

    #[test]
    fn the_kinds_of_app_are_told_by_the_systems_numbers_and_in_words() {
        assert_eq!(
            [0, 1, 2, 3, -1].map(Policy::from_number),
            [Some(Policy::Regular), Some(Policy::Accessory), Some(Policy::Prohibited), None, None]
        );
        assert_eq!(Policy::Regular.word(), "regular (a Dock icon)");
        assert_eq!(Policy::Accessory.word(), "accessory (no Dock icon)");
    }

    #[test]
    fn a_behaviour_is_told_by_the_names_of_its_bits() {
        assert_eq!(behaviour_words(0), "none");
        let all = panel_plan(Policy::Regular, true).behaviour;
        assert_eq!(behaviour_words(all), "canJoinAllSpaces stationary ignoresCycle fullScreenAuxiliary");
        assert_eq!(behaviour_words(space::ACTIVE_SPACE), "moveToActiveSpace");
        // A bit that has no name is not lost.
        assert_eq!(behaviour_words(space::ALL_SPACES | 1 << 20), "canJoinAllSpaces bit 20");
    }

    #[test]
    fn a_level_is_told_by_its_number_and_its_name_when_it_has_one() {
        assert_eq!(level_words(25), "25 (status)");
        assert_eq!(level_words(0), "0 (normal)");
        assert_eq!(level_words(101), "101 (pop-up menu)");
        assert_eq!(level_words(7), "7");
        assert_eq!(level_words(-1), "-1");
    }

    #[test]
    fn the_quick_terminals_panel_is_floating_on_every_space_beside_full_screen_windows_and_out_of_the_cycle() {
        for policy in POLICIES {
            let plan = quick_plan(policy);
            assert_eq!(plan.level, 3, "the floating level");
            assert_eq!(plan.behaviour, 0x141, "every Space, out of the cycle, beside a full-screen window");
            assert_eq!(plan.behaviour, space::ALL_SPACES | space::IGNORES_CYCLE | space::FULL_SCREEN_AUXILIARY);
            assert!(plan.floating && !plan.hides_on_deactivate && !plan.can_hide, "it stays when Cursio is not in front, and when Cursio is hidden");
            assert!(plan.level < panel_plan(policy, true).level, "under the rail's windows");
        }
    }

    #[test]
    fn the_quick_terminal_is_expected_over_a_full_screen_only_where_the_app_has_no_dock_icon() {
        assert_eq!(quick_plan(Policy::Accessory).expect, Expect::Yes);
        assert_eq!(quick_plan(Policy::Regular).expect, Expect::Doubtful);
        assert_eq!(quick_plan(Policy::Prohibited).expect, Expect::No);
    }
}
