//! The way out that a person is offered when a build of Cursio did not get to a working window the last times it was started (`launch_record`), before anything of theirs is loaded.
//!
//! The offer is a window of a process of its own: this program started again with one line in its environment (`choice::VAR`) that says what to offer. It draws one card (`window`) and ends with what the
//! person chose, and the start that held itself back goes on from that: as usual (the card was closed), once without plugins and without the saved tabs (`safe`), back to the build before this one where one was checked
//! and the person asks for it (`back`), or not at all (Quit). Nothing is rolled back, replaced or deleted by itself, and nothing that the person saved is read or written while the card is up.

pub(crate) mod back;
mod choice;
mod safe;
mod window;

use crate::launch_record::Offer;
use choice::{Chosen, Facts};

/// What the start that was held back does once the offer is over.
pub(crate) enum Then {
    /// Go on with the start as usual: the person closed the card, or it could not be shown.
    Start,
    /// The start ends here: a safe start or another program took its place, or the person quit.
    End,
}

/// Whether this process is the offer's window and not a start of Cursio.
pub(crate) fn is_offer_window() -> bool {
    std::env::var_os(choice::VAR).is_some()
}

/// The offer's window, until the person has chosen: the process ends with the choice. Only a build with a window has it.
#[cfg(feature = "gui")]
pub(crate) fn offer_window() {
    let facts = std::env::var(choice::VAR).ok().and_then(|text| Facts::of_text(&text)).unwrap_or_default();
    window::run(facts);
}

/// What a window of a safe start says once (`safe::notice`), the end of its own folder (`safe::remove_own`), whether a program is that window or runs in a pane of it (`safe::here`) and the home of the
/// person's own Cursio that it was told of (`safe::persons_home`): only a build with a window asks for them.
#[cfg(feature = "gui")]
pub(crate) use safe::{here as in_a_safe_start, notice as safe_notice, persons_home, remove_own as end_safe_start};

/// Offers the way out for a build whose last starts did not get to a working window, and says what the start does next. A card that cannot be shown or crashes leaves the usual start.
pub(crate) fn offer(offer: Offer) -> Then {
    crate::window_log::note("the last starts of this build did not get to a working window: a way out is offered before anything is loaded");
    // A Mac's update waits for the new build to say that it came up, and puts the old app back when it does not. A build that offers the person a choice is up, and nothing is swapped under the card.
    #[cfg(target_os = "macos")]
    crate::mac_install::came_up(&crate::config::data_dir(), env!("CARGO_PKG_VERSION"));
    offer_with(offer, &Ways { show: &show, find: &back::find, go: &back::go, safe: &safe::start })
}

/// What the offer asks of the world outside it: the card, the look for the way back, going back, and the safe start. `offer` gives the real ones; a test gives its own, so that no program is
/// run, no window is opened and nothing of the person's is read.
struct Ways<'a> {
    show: &'a dyn Fn(&Facts) -> Chosen,
    find: &'a dyn Fn() -> Option<back::Back>,
    go: &'a dyn Fn(&back::Back) -> Result<(), String>,
    safe: &'a dyn Fn() -> Result<(), String>,
}

/// The cards of the offer, one after the other, until the person's choice ends them: what a choice that did not work came to is said on the card that follows it.
fn offer_with(offer: Offer, ways: &Ways) -> Then {
    let mut note = None;
    loop {
        // Looked at again for every card: what the saved tabs and the server are can change while a card is up.
        let back = (ways.find)();
        let facts = Facts { failed: offer.failed, back: back.as_ref().map(|back| back.version.clone()), note: note.take() };
        match (ways.show)(&facts) {
            Chosen::Nothing => return Then::End,
            Chosen::Start => return Then::Start,
            Chosen::Safe => match (ways.safe)() {
                Ok(()) => return Then::End,
                Err(words) => note = Some(words),
            },
            Chosen::Back => match back {
                Some(back) => match (ways.go)(&back) {
                    Ok(()) => return Then::End,
                    Err(words) => note = Some(words),
                },
                None => note = Some(tr!("there is no earlier version that was checked").to_string()),
            },
        }
    }
}

/// Runs the card in a process of its own and waits for the person's choice.
fn show(facts: &Facts) -> Chosen {
    let Ok(exe) = std::env::current_exe() else { return Chosen::Start };
    let mut command = crate::os_exec::command(exe);
    command.env(choice::VAR, facts.text()).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    match command.status() {
        Ok(status) => Chosen::of_exit(status.code()),
        Err(error) => {
            crate::window_log::note(&format!("the offer could not be shown: {}", crate::io_words::why(&error)));
            Chosen::Start
        }
    }
}

#[cfg(test)]
mod failed_start_tests;
