//! Words of the settings pages that two places say, each kept once: a row and the search's copy of it (`searchable_of`) read the same
//! text from here, so that a mend of a word cannot mend one of them and leave the other. (A test keeps the table and the page equal,
//! and says which row drifted; this file is why the drift is not there to begin with.)

/// The line under the switch of dictation that presses Return after the words: what the press is for, and that it is the dictation's and not the spoken conversation's (a conversation sends
/// the words it heard as a message of its own, after its pause that can be cancelled). The config says it as "Press Return after the words, which sends them" (`VoiceConfig::send`).
pub(super) const SENDS_DICTATED: &str = tr_const!("Sends dictated words at once; a voice call sends by itself");

/// What the row of the Threads (`mcp_setup::TOOLS_FOR_THREADS`) says when it is rested on: what the switch is for the next Thread and for
/// one that is running, and for the MCP servers that are on.
pub(super) const TOOLS_FOR_THREADS_ABOUT: &str =
    tr_const!("Applies to the next Thread, with the MCP servers that are on; a running Thread keeps what it began with");

/// What a search lists the card that lists the agents and what each has of Cursio's tools as (it has no heading over it). It has the
/// name of the Threads' row in it (`mcp_setup::TOOLS_FOR_THREADS`) so that a search for that name finds the card before the words of other
/// pages that happen to have it: the name is what was found first when the row stood alone.
pub(super) const AGENTS_WITH_THE_TOOLS: &str = tr_const!("Tools per agent");

/// The words that find that card, the row of the Threads at the head of it (its name, and the words of what it is: "cockpit" is what an
/// older Welcome called the tools, "Cockpit tools", so a person who read it there finds the switch by the word) and the note under it.
pub(super) const AGENTS_WITH_THE_TOOLS_WORDS: &str = "mcp tools claude codex cursor omp pi opencode threads in cursio thread chat chats acp cockpit give agents panes browser screen update take away restart start running finds knows learns";

/// The note under that card: when the tools and MCP servers apply, which is what a person who gave them and sees nothing is looking for.
pub(super) const TOOLS_FOUND_AT_START: &str =
    tr_const!("Applies to the next Thread. Use Restart agent in a running Thread to give it the change.");

/// What the one box of a new computer says while it is empty. It is read whole in the box at the width of a small window (640 points),
/// where the one it had before ("me@mini.local, or a name from your ssh config", with a box for the name beside it) was cut in the middle
/// of a word (`P2-13`); the name is asked for only where the one made from this is taken, so that the box has the room.
pub(super) const MACHINE_HOST_HINT: &str = tr_const!("user@host, or a name from your ssh config");

/// What is behind the row of a computer, said as the words a person looks for it by: the forwards of its ports, the files that go to it and
/// come from it, the update of Cursio there, the key that its row is about. A search for one of them finds the page of the computers (P3-13
/// of the third audit: "forward", "fetch", "download" and "fingerprint" found nothing, and "update" and "send" led to other pages).
macro_rules! behind_a_computer_row {
    () => {
        "forward forwards forwarding port ports files file send fetch download upload update key keys fingerprint"
    };
}

/// The same words, for the open row that a search for one of them is taken to.
pub(super) const BEHIND_A_COMPUTER_ROW: &str = behind_a_computer_row!();

/// The line under the page of the computers (`build134_rex_small_words`, row 20 of Rex's 40 small things): when Cursio connects to a computer, in one
/// sentence. A connection is made when a tab of the computer is opened, when `Check` or `Try again` is pressed (`SettingsView::try_machine`) and for a
/// computer that has `Watch` on, whose agents are on the rail even when no tab of it is open (`config.toml`: `watch = true`). The three are said as what
/// happens and not as the only ways, since the window also asks a computer right after it is added or updated. Where the list is kept is not said
/// here: the file has its own door in the window.
pub(super) const COMPUTERS_FOOTER: &str =
    tr_const!("Cursio connects when you open a tab, press Check or Try again, or turn on Watch");

/// The one quiet line at the end of the page of the computers when git is much slower here than the size of the projects needs (`git_pace`): what slows it down most often, and the two
/// things that are the person's to do. It names no setting of the system and changes none.
pub(super) const GIT_SLOW: &str =
    tr_const!("Git is slow here, often because an antivirus scans project folders. Leave them out of its scans.");

/// The words that find the page of the computers (its list and the form that adds one): its own, and what is behind a row.
pub(super) const COMPUTERS_WORDS: &str =
    concat!("computers machines ssh remote server host install connect add mac mini cpu memory disk load meters rename ", behind_a_computer_row!());

/// The row of Notifications that gives a banner its buttons (`notifications.banner_buttons`): what the buttons are, and the words that find it.
pub(super) const BANNER_BUTTONS_ABOUT: &str = tr_const!("Open, and Allow or Deny for a short permission");
pub(super) const BANNER_BUTTONS_WORDS: &str = "banner buttons actions allow deny open answer permission ask reply";

/// The row of Notifications that tells a Thread's limit has reset (`notifications.limit_reset`): what the banner is, and the words that find it.
pub(super) const LIMIT_RESET_ABOUT: &str = tr_const!("One banner, with Continue, when a Thread that stopped at its agent\u{2019}s limit can go on");
pub(super) const LIMIT_RESET_WORDS: &str = "limit reset rate usage quota hour week five stopped resume continue go on";
/// The row of Notifications that keeps the tone quiet in a Focus of the Mac (`notifications.focus_mute`): what it does, and the words that find it.
pub(super) const FOCUS_MUTE_ABOUT: &str = tr_const!("The tone of Sound stays silent while a Focus of the Mac is on");
/// What the row `Bell flash` (it was `Visual bell`) says under its title and what a search finds it by: the flash of a pane when a program rings its bell, which stands beside the banner of the same bell
/// (his A1163d: it was a row of the Terminal page).
pub(super) const VISUAL_BELL_ABOUT: &str = tr_const!("The pane flashes when a program rings its bell");
pub(super) const VISUAL_BELL_WORDS: &str = "visual bell flash flashes beep sound the pane flashes when a program rings the bell terminal";
pub(super) const FOCUS_MUTE_WORDS: &str = "focus do not disturb dnd sleep work quiet mute silent sound tone chime beep mac";
/// The row of Notifications that lets a Thread go on by itself at the reset (`limit_go_on`, build137 t3): what it does, and the words that find it. The line is the most that a line of 90 letters
/// holds of what the window does and what holds it back; the tooltip of `Resume at` on the limit line (`chat_ui/resume_at.rs`) says all of it (the cap of six a day, a draft, another account), and the
/// reference says the rest. It does not need the banners, so it stands outside the rows that hang under them.
pub(super) const LIMIT_GO_ON_ABOUT: &str = tr_const!("Sends \u{201c}continue\u{201d} once at the reset, only in a safe or edit mode and never after a Stop");
pub(super) const LIMIT_GO_ON_WORDS: &str = "limit reset rate usage quota hour week five stopped resume continue go on automatic automatically by itself overnight unattended";
/// The row of Notifications that says in the Thread, once, that a window of a plan is near its end (`limit_near`, b2780): its title, what it does (the sentence says the number that `limits::near::NEAR_PERCENT`
/// has, and a test holds the two together) and the words that find it. It is a line in the Thread and needs no banner, so it stands outside the rows that hang under them.
pub(super) const LIMIT_NEAR: &str = tr_const!("Limit warning");
pub(super) const LIMIT_NEAR_ABOUT: &str = tr_const!("Says so once in the Thread, for each window of the plan, when 80% of it is used");
pub(super) const LIMIT_NEAR_WORDS: &str = "limit limits near almost close warn warning plan usage used percent eighty five hour week month thread line before";
/// The row of General that stops the Mac's idle sleep while an agent works: its title, the line under it and the words that find it. The
/// row and the search's copy of it (`searchable_of`) read them from here. The line says what is held (the idle sleep, not the display) and
/// what is not (the lid), because those are the two things a person would otherwise have to find out by being surprised.
/// A PC keeps its idle sleep off the same way (`prevent_idle_sleep`); the title says neither Mac nor PC, and only the line under it says PC there (`os_words::system_words`).
pub(super) fn keep_awake() -> &'static str {
    tr!("Keep awake")
}
pub(super) fn keep_awake_about() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("Stops the Mac\u{2019}s idle sleep while any agent is working. Closing the lid still sleeps it.")))
}
pub(super) const KEEP_AWAKE_WORDS: &str = "sleep sleeps idle caffeinate amphetamine lid closed battery power stay on prevent";

/// The row of General that chooses the language of the window's words (`language`, `Pick::Language`): its title, the one line under it, what the tip of `Automatic` says and the words that
/// find it. The row and the search's copy of it (`searchable_of`) read them from here. The line says when a choice is seen, because the language is read once, when Cursio starts
/// (`i18n.rs`); the two languages themselves are named in their own words in every language, so they are no text of this file. The title is `Display language` and not `Language`
/// because the Dictation page has a row of that name already (the language that is spoken), and a title stands on one page only.
pub(super) const LANGUAGE: &str = tr_const!("Display language");
pub(super) const LANGUAGE_ABOUT: &str = tr_const!("Applies the next time Cursio opens.");
pub(super) const LANGUAGE_AUTO_TIP: &str = tr_const!("Follows the system\u{2019}s list of languages");
pub(super) const LANGUAGE_WORDS: &str = "language english russian translate translation locale words text display interface automatic system follows";

/// The title of the block of the Computers page that names the computer the window is on, and the line under its field while it has no name of its own. The block, the search's copy
/// of it and the line read them from here, so that a PC says PC where a Mac says Mac (`os_words::system_words`).
pub(super) fn name_this_computer() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("Name this Mac")))
}
pub(super) fn this_computer_has_no_name() -> &'static str {
    tr!(crate::os_words::system_words(tr_const!("Empty: it is called This Mac.")))
}

/// What the row of the theme says under its title: what Auto is. The look follows the light or the dark of the system the window runs on, and the person knows that system
/// by its name, so the line says Windows' where it is Windows and a Mac's where it is a Mac (`mac_only::windows_here`). The row and the search's copy of it read it from here.
pub(super) fn auto_follows() -> &'static str {
    auto_follows_as(super::mac_only::windows_here())
}

/// `auto_follows` for a system that is Windows (`windows`) or is not: the system is a parameter so that one test says both.
pub(super) fn auto_follows_as(windows: bool) -> &'static str {
    if windows { tr!("Auto follows Windows") } else { tr!("Auto follows your Mac") }
}

#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_the_theme_name_the_system_the_window_runs_on() {
        // Before this, the rows said `your Mac` on Windows, where the window follows Windows' light or dark.
        assert_eq!(auto_follows_as(false), "Auto follows your Mac");
        assert_eq!(auto_follows_as(true), "Auto follows Windows");
    }
}