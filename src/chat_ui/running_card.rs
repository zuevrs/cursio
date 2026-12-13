//! What the windows that list what the agent left running share (`b869`; the list itself is `tray_view.rs`, in the tray of the chip `Running 3`): how a folder is read, how long a
//! program has been there, the second it is, the words of a Stop that was pressed (`stop_words`, the table of `words_running`) and `ChatView::running_stop`, which the card of a
//! Thread's pane in the window presses too (b2647).
//!
//! What a row says of a Stop is the program's word (`running::StopState`), not the window's guess: the first press asks the program to end and the row says so; if it is still
//! there after the wait the word is `Still running` and the button is `Stop anyway`, which is the press that ends it with no asking; a signal that could not be sent says why. The
//! window never says which signal: it says only which program (`Input::StopRun`).

use super::*;
use crate::running::StopState;
use crate::words_running::PROCESSES;

/// How many letters of a folder's path are shown: the end of it, which is what tells one folder from another.
const FOLDER_MOST: usize = 36;

/// The folder as a person reads it: the home as `~`, and a path that is long cut at its front. What stands between the names is what the system writes (`os_paths::separators`: a
/// Windows tells the folder of a program as `C:\Users\ann\proj`), and `~` goes on with `/` between them, as every other card of the window writes a folder below the home.
pub(crate) fn folder_words(folder: &str, home: Option<&str>) -> String {
    let at_home = home.filter(|home| home.len() > 1 && folder.starts_with(*home) && folder[home.len()..].chars().next().is_none_or(|next| crate::os_paths::separators().contains(&next)));
    let short = match at_home {
        Some(home) => format!("~{}", crate::os_paths::with_slashes(&folder[home.len()..])),
        None => folder.to_string(),
    };
    if short.chars().count() <= FOLDER_MOST {
        short
    } else {
        format!("\u{2026}{}", crate::graphemes::tail(&short, FOLDER_MOST - 1))
    }
}

/// How long a program has been there, in the one way the window says a length (`elapsed::span`): `42s`, `5m`, `2h`. A picture to keep has zero.
pub(crate) fn how_long(now: u64, since: u64) -> String {
    crate::elapsed::span(now.saturating_sub(since))
}

/// The second it is, since 1970, for counting how long a program has been there; zero where a picture is kept, so that it reads the same in every draw.
pub(crate) fn now_secs() -> u64 {
    // `widgets::deterministic_clock` exists only where pictures are taken: the app as it ships (`gui` alone) has no such clock to ask, and r190's tip did not compile there.
    #[cfg(feature = "offscreen")]
    if widgets::deterministic_clock() {
        return 0;
    }
    let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs());
    // In an offscreen build or a test the clock that a script or a test moves (`widgets::advance_clock`) moves the seconds of a program that has been there too, as it
    // moves the time of a message (`when::wall`): a test cannot wait a minute to see the seconds go on (b2694).
    #[cfg(any(feature = "offscreen", test))]
    {
        wall + widgets::clock_ms() / 1000
    }
    #[cfg(not(any(feature = "offscreen", test)))]
    {
        wall
    }
}

impl ChatView {
    /// A press on Stop of a program of the list: the program is told which one, and decides what it means (`running::Watch::stop`).
    pub(crate) fn running_stop(&mut self, pid: i32, cx: &mut Context<Self>) {
        self.tell(&chat::Input::StopRun { pid }, cx);
    }
}

/// What a row says of a Stop that was pressed: the words, the colour of them, and the button that is left, if one is (its label and ink). The words
/// are the table's (`words_running::PROCESSES`), the same for every card of processes.
pub(super) fn stop_words(stop: &StopState, theme: Theme) -> (Option<String>, gpui_kit::Hsla, Option<(&'static str, gpui_kit::Hsla)>) {
    let danger = legible(theme.danger, theme);
    match stop {
        StopState::Running => (None, dim(theme), Some((tr!(PROCESSES.stop), danger))),
        StopState::Asked => (Some(tr!(PROCESSES.asked).to_string()), dim(theme), None),
        StopState::Stuck => (Some(tr!(PROCESSES.still_running).to_string()), legible(theme.warn, theme), Some((tr!(PROCESSES.stop_anyway), danger))),
        StopState::Failed { why } => (Some(PROCESSES.did_not_stop(why)), danger, Some((tr!(PROCESSES.try_again), danger))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_read_from_the_home_and_a_long_path_keeps_its_end() {
        assert_eq!(folder_words("/Users/ann/proj/web", Some("/Users/ann")), "~/proj/web");
        assert_eq!(folder_words("/Users/ann", Some("/Users/ann")), "~");
        assert_eq!(folder_words("/Users/annabel/proj", Some("/Users/ann")), "/Users/annabel/proj", "a folder that only begins with the same letters is another's");
        assert_eq!(folder_words("/srv/app", None), "/srv/app");
        assert_eq!(folder_words("/srv/app", Some("/")), "/srv/app", "a home that is the root changes nothing");
        let long = "/Users/ann/work/clients/acme/services/web/packages/frontend";
        let cut = folder_words(long, Some("/Users/ann"));
        assert!(cut.starts_with('\u{2026}') && cut.ends_with("packages/frontend"), "{cut}");
        assert_eq!(cut.chars().count(), FOLDER_MOST);
    }

    #[test]
    fn a_path_that_just_fits_is_shown_whole_and_one_letter_more_is_cut_at_its_front() {
        let fits = format!("/srv/{}", "a".repeat(FOLDER_MOST - "/srv/".len()));
        assert_eq!(fits.chars().count(), FOLDER_MOST);
        assert_eq!(folder_words(&fits, None), fits, "as long as the room");
        let cut = folder_words(&format!("{fits}b"), None);
        assert!(cut.starts_with('\u{2026}') && cut.ends_with("ab"), "{cut}");
        assert_eq!(cut.chars().count(), FOLDER_MOST);
    }

    #[test]
    fn a_folder_that_windows_tells_with_backslashes_is_read_from_the_home_too_and_a_unix_keeps_a_backslash_in_a_name() {
        // `procinfo::cwd_of` tells the folder of a program of Windows as `C:\Users\ann\proj`, and the home is written so too: only a `/` after the home made the `~`, and a Windows
        // never had one. A Unix has a `\` as a letter of a name: what goes on with one after the home is another folder, and is not cut.
        let (folder, home) = (r"C:\Users\ann\proj\web", Some(r"C:\Users\ann"));
        assert_eq!(folder_words(folder, home), if cfg!(windows) { "~/proj/web" } else { folder }, "below the home, the names joined with `/` as the other cards of the window write them");
        assert_eq!(folder_words(r"C:\Users\ann", home), "~", "the home itself");
        assert_eq!(folder_words(r"C:\Users\annabel\proj", home), r"C:\Users\annabel\proj", "a folder that only begins with the same letters is another's");
    }

    #[test]
    fn how_long_is_the_one_ladder_of_the_window_and_never_below_nothing() {
        assert_eq!(how_long(1_000_042, 1_000_000), "42s");
        assert_eq!(how_long(1_000_600, 1_000_000), "10m");
        assert_eq!(how_long(1_007_200, 1_000_000), "2h");
        assert_eq!(how_long(999, 1_000), "0s", "a program that began after this clock says is just there");
    }

    #[test]
    fn what_a_stop_has_come_to_is_said_in_words_and_leaves_the_button_that_is_the_next_press() {
        let theme = Theme::new(Appearance::Dark);
        let words = |stop: StopState| {
            let (said, _, button) = stop_words(&stop, theme);
            (said, button.map(|(label, _)| label))
        };
        assert_eq!(words(StopState::Running), (None, Some("Stop")));
        assert_eq!(words(StopState::Asked), (Some("Stopping\u{2026}".to_string()), None));
        assert_eq!(words(StopState::Stuck), (Some("Still running".to_string()), Some("Stop anyway")));
        assert_eq!(words(StopState::Failed { why: "not allowed".into() }), (Some("It did not stop: not allowed".to_string()), Some("Try again")));
    }
}
