//! The families that Cursio asks the text system for by name, in one table, so that no other file says `Menlo` or `Segoe UI`.
//!
//! Each part of the window has a list of families, the one it likes best first and the one that every machine of the kind has last: the text of a pane and
//! the code of a Thread (`mono`), the words of the window (`ui`), and the pictures that stand for letters (`emoji`). Which table a machine gets is a function
//! of the target (`table`). A Mac's is what the window has always asked for, and Linux is given the same, so that nothing there moves; Windows has the families
//! that its own Terminal and its own apps are drawn in.
//!
//! A family is used when the text system lists it (`pick`), and the last of a list is used without asking, as Menlo always was on a Mac.

/// The kind of machine a table is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Mac,
    Windows,
    /// Linux and the rest: the Mac's table, as it has been.
    Other,
}

/// The families of one target. A list that is empty names none, and the text system's own is used.
pub struct Fonts {
    /// The words of the window. A Mac names none: the kit draws them in the system's own family (`.SystemUIFont`). Nothing in the window reads this list
    /// yet, only this file's test, so it stands behind `cfg(test)` (`dead_rules`) until the window asks for it, and the `cfg` goes then.
    #[cfg(test)]
    pub ui: &'static [&'static str],
    /// The text of a pane and the code of a Thread.
    pub mono: &'static [&'static str],
    /// The family that draws the pictures that stand for letters. A Mac names none: its text system finds Apple Color Emoji by itself. Read by the test
    /// only, as `ui` is.
    #[cfg(test)]
    pub emoji: &'static [&'static str],
}

/// What the window has always asked for on a Mac: SF Mono where the Mac has it, and Menlo, which every Mac has, where it has not.
static MAC: Fonts = Fonts {
    #[cfg(test)]
    ui: &[],
    mono: &["SF Mono", "Menlo"],
    #[cfg(test)]
    emoji: &[],
};

/// What Windows is drawn in: Windows 11's own family for the words, where the system lists it, and Windows Terminal's families for the text of a pane
/// (Cascadia Mono comes with Windows 11, and Consolas with every Windows).
static WINDOWS: Fonts = Fonts {
    #[cfg(test)]
    ui: &["Segoe UI Variable", "Segoe UI"],
    mono: &["Cascadia Mono", "Consolas"],
    #[cfg(test)]
    emoji: &["Segoe UI Emoji"],
};

/// The families of a target.
pub fn table(target: Target) -> &'static Fonts {
    match target {
        Target::Windows => &WINDOWS,
        Target::Mac | Target::Other => &MAC,
    }
}

/// The target this build is for. The window's own tests name Menlo and SF Mono and pin what the Mac does with them, which is true on every system, so
/// a test build is given the Mac's table on Windows too; what Windows asks for is pinned by this file's own tests, which name `Target::Windows`.
pub fn here() -> Target {
    if cfg!(windows) && !cfg!(test) {
        Target::Windows
    } else if cfg!(target_os = "macos") {
        Target::Mac
    } else {
        Target::Other
    }
}

/// The families of the machine the window runs on.
pub fn fonts() -> &'static Fonts {
    table(here())
}

/// The first of `wanted` that `installed` lists, as the system writes it. When none is listed it is the last of `wanted`, which is the one that every
/// machine of the kind has and so is not asked about. Nothing wanted is no family at all.
pub fn pick(wanted: &[&str], installed: &[String]) -> String {
    let Some((last, rest)) = wanted.split_last() else { return String::new() };
    rest.iter().find_map(|name| installed.iter().find(|font| font.eq_ignore_ascii_case(name))).cloned().unwrap_or_else(|| (*last).to_string())
}

/// The family that a pane is drawn in until somebody names another: the last of this machine's `mono`.
pub fn default_mono() -> &'static str {
    fonts().mono.last().copied().unwrap_or_default()
}

/// The families that the sign of a key (`↵`, `⇥`) is looked for in before the text system's own choice, for the words of a key cap and of a line of keys, when the family of the
/// words has not the sign. A Mac and the rest name none: the text system finds the sign itself, as it always has. Windows is given Lucida Sans Unicode, which comes with it: the
/// text system there falls to Segoe UI Symbol for these signs, and its Enter and Tab are a speck of four points in a cap, where Lucida's are as tall as the words.
#[cfg(feature = "gui")]
pub fn key_sign_families(target: Target) -> &'static [&'static str] {
    match target {
        Target::Windows => &["Lucida Sans Unicode"],
        Target::Mac | Target::Other => &[],
    }
}

/// The families that the choice of the window's own font (`ui_font`) offers on a Mac, and on Windows, after the system's own: the ones that machine's own apps are drawn in.
#[cfg(feature = "gui")]
const WINDOW_OWN_MAC: &[&str] = &["Helvetica Neue", "Avenir Next", "Helvetica", "Gill Sans", "Optima", "Lucida Grande"];
#[cfg(feature = "gui")]
const WINDOW_OWN_WINDOWS: &[&str] = &["Segoe UI Variable", "Segoe UI", "Calibri", "Candara", "Corbel", "Bahnschrift"];
/// The families of both that are offered wherever the system lists them, among them the ones that people install for the look of a window.
#[cfg(feature = "gui")]
const WINDOW_COMMON: &[&str] = &["Arial", "Verdana", "Tahoma", "Trebuchet MS", "Inter", "Roboto", "Open Sans", "Noto Sans", "Source Sans 3", "Lato", "Fira Sans", "IBM Plex Sans", "Atkinson Hyperlegible"];

/// The families that a person may choose for the words of the window on `target`, in the order they are offered: those of that system's own list and of the common one that `installed` lists, each as
/// the system writes it and none twice. The list is short on purpose: a family of signs and pictures among them would make the words of the window, and this list, unreadable. A machine that lists none of
/// them is offered none, and the system's own family, which is not in this list, is the choice.
#[cfg(feature = "gui")]
pub fn window_choices(target: Target, installed: &[String]) -> Vec<String> {
    let own: &[&str] = match target {
        Target::Windows => WINDOW_OWN_WINDOWS,
        Target::Mac => WINDOW_OWN_MAC,
        Target::Other => &[],
    };
    let mut names: Vec<String> = Vec::new();
    for wanted in own.iter().chain(WINDOW_COMMON) {
        if let Some(found) = installed.iter().find(|font| font.eq_ignore_ascii_case(wanted))
            && !names.iter().any(|name| name.eq_ignore_ascii_case(found))
        {
            names.push(found.clone());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    // The choice of the window's font (`ui_font`): what a system lists of its own short list, in the order of the list, as the system writes it.
    #[cfg(feature = "gui")]
    #[test]
    fn the_window_is_offered_the_families_of_its_own_system_and_the_common_ones_that_are_listed_and_no_other_systems() {
        let on_windows = installed(&["Wingdings", "Inter", "segoe ui", "Arial", "Segoe UI Variable", "Helvetica Neue", "Menlo", "ARIAL"]);
        assert_eq!(window_choices(Target::Windows, &on_windows), ["Segoe UI Variable", "segoe ui", "Arial", "Inter"], "the system's own first, then the common, as listed and none twice");
        assert_eq!(window_choices(Target::Mac, &on_windows), ["Helvetica Neue", "Arial", "Inter"], "a Mac is not offered a family of Windows' own");
        assert_eq!(window_choices(Target::Other, &on_windows), ["Arial", "Inter"], "and the rest only the common");
        assert!(window_choices(Target::Windows, &[]).is_empty() && window_choices(Target::Windows, &installed(&["Wingdings", "Symbol"])).is_empty(), "none listed, none offered");
        for name in WINDOW_OWN_WINDOWS.iter().chain(WINDOW_COMMON) {
            assert!(!["SF Pro", "SF Mono", "Menlo", "Monaco", "Apple Color Emoji", ".AppleSystemUIFont", "Helvetica Neue"].contains(name), "{name} is a Mac's and is not in the list of Windows");
        }
        assert!(WINDOW_OWN_MAC.iter().chain(WINDOW_COMMON).all(|name| !name.starts_with("Segoe") && !["Calibri", "Candara", "Corbel", "Bahnschrift"].contains(name)), "no family of Windows' in a Mac's list");
    }

    #[test]
    fn a_mac_is_given_the_names_it_always_was_and_windows_its_own() {
        // The Mac: exactly what the window asked for before this table was, and no name for the words or the pictures, which the system draws itself.
        let mac = table(Target::Mac);
        assert_eq!(mac.mono, ["SF Mono", "Menlo"]);
        assert!(mac.ui.is_empty() && mac.emoji.is_empty());
        // Linux has the Mac's, as it had.
        let other = table(Target::Other);
        assert_eq!((other.mono, other.ui, other.emoji), (mac.mono, mac.ui, mac.emoji));
        // Windows: the family of its own apps, then the one that every Windows has; and the same for the text of a pane; and the family of its pictures.
        let windows = table(Target::Windows);
        assert_eq!(windows.ui, ["Segoe UI Variable", "Segoe UI"]);
        assert_eq!(windows.mono, ["Cascadia Mono", "Consolas"]);
        assert_eq!(windows.emoji, ["Segoe UI Emoji"]);
        // No list names a family of another system's, and none is empty where a name is wanted.
        for name in windows.ui.iter().chain(windows.mono).chain(windows.emoji) {
            assert!(!["SF Pro", "SF Mono", "Menlo", "Monaco", "Apple Color Emoji", ".AppleSystemUIFont", "Helvetica Neue"].contains(name), "{name} is a Mac's");
        }
        assert!(!windows.mono.is_empty());
        // A test build is given the Mac's table, which the window's tests name; a build for a Mac is.
        assert_eq!(fonts().mono, mac.mono);
        assert_eq!(default_mono(), "Menlo");
    }

    #[test]
    fn a_family_is_the_first_that_is_listed_and_the_last_of_the_list_where_none_is() {
        let mac = table(Target::Mac).mono;
        assert_eq!(pick(mac, &installed(&["Courier New", "Menlo", "Monaco", "SF Mono"])), "SF Mono");
        assert_eq!(pick(mac, &installed(&["sf mono"])), "sf mono", "as the system writes it");
        assert_eq!(pick(mac, &installed(&["Courier New", "Menlo"])), "Menlo");
        assert_eq!(pick(mac, &[]), "Menlo", "the last is not asked about");
        let windows = table(Target::Windows).mono;
        assert_eq!(pick(windows, &installed(&["Arial", "Consolas", "Cascadia Mono"])), "Cascadia Mono");
        assert_eq!(pick(windows, &installed(&["Arial", "Consolas"])), "Consolas");
        assert_eq!(pick(windows, &[]), "Consolas");
        // A Mac's family is not one of Windows' even where it is listed, and the other way round.
        assert_eq!(pick(windows, &installed(&["SF Mono", "Menlo"])), "Consolas");
        assert_eq!(pick(mac, &installed(&["Cascadia Mono", "Consolas"])), "Menlo");
        assert_eq!(pick(&[], &installed(&["Menlo"])), "");
    }
}
