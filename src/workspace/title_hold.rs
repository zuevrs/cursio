//! What a tab's title shows while the title changes in a burst (b3334). A program names itself, its pane names it again, a page says it is loading and then
//! what it is: a chip that followed every change would flicker. Rex Beta holds such a burst back and lets the first real title of a tab come in with a fade, and
//! this does the same with its numbers. A title that is only a placeholder (a word and a number, as `Window 3`, or one that ends in `(loading)`) waits a fifth
//! of a second, so that the real one that follows it at once never shows it. A real title that follows a placeholder waits twenty milliseconds for the next
//! one, and a burst is never held longer than eight tenths of a second, however long it goes on. Any other change is shown as it comes. The first real title
//! of a tab fades in over a third of a second; where motion is not wanted it does not (`widgets::moves`). A name that a person gave is no burst and is
//! shown as it is.

use super::*;
use crate::design::motion::Curve;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long a real title that follows a placeholder is held back for the next one; each new title starts the wait again.
const DEBOUNCE: Duration = Duration::from_millis(20);

/// How long a placeholder is held back, in case the real title comes at once.
const PLACEHOLDER: Duration = Duration::from_millis(200);

/// The longest that one burst of changes holds a title back.
const LONGEST: Duration = Duration::from_millis(800);

/// How long the first real title of a tab takes to come in.
const FADE: Duration = Duration::from_millis(350);

/// Whether a title is one that is made up before anything is known to say: one word and a number (`Window 3`), or a title that says it is loading.
fn is_placeholder(title: &str) -> bool {
    let title = title.trim().to_lowercase();
    if title.ends_with("(loading)") {
        return true;
    }
    title.rsplit_once(' ').is_some_and(|(word, number)| {
        !word.is_empty() && word.chars().all(char::is_alphabetic) && !number.is_empty() && number.chars().all(|digit| digit.is_ascii_digit())
    })
}

/// The title of one tab as it is shown, and what waits to take its place.
#[derive(Default)]
struct Hold {
    shown: String,
    /// What waits to be shown and when its time comes.
    waiting: Option<(String, Instant)>,
    /// When the burst of changes that the wait belongs to began.
    burst: Option<Instant>,
    /// When the first real title was shown: it comes in from that time.
    came: Option<Instant>,
}

impl Hold {
    /// What the tab shows when its title is `live` at `now`.
    fn offer(&mut self, live: &str, now: Instant) -> &str {
        if live == self.shown {
            // Back to what is shown: what waited is of no use, and the burst is over.
            self.waiting = None;
            self.burst = None;
        } else if !self.waiting.as_ref().is_some_and(|(waits, _)| waits == live) {
            let placeholder = is_placeholder(live);
            if live.is_empty() || (!placeholder && !is_placeholder(&self.shown)) {
                self.show(live.to_owned(), now);
            } else {
                let (delay, longest) = if placeholder { (PLACEHOLDER, PLACEHOLDER) } else { (DEBOUNCE, LONGEST) };
                let began = *self.burst.get_or_insert(now);
                self.waiting = Some((live.to_owned(), (now + delay).min(began + longest.max(delay))));
            }
        }
        if self.waiting.as_ref().is_some_and(|(_, due)| now >= *due)
            && let Some((title, _)) = self.waiting.take()
        {
            self.show(title, now);
        }
        &self.shown
    }

    fn show(&mut self, title: String, now: Instant) {
        if self.came.is_none() && !title.is_empty() && !is_placeholder(&title) {
            self.came = Some(now);
        }
        self.shown = title;
        self.waiting = None;
        self.burst = None;
    }

    /// How clear the title is at `now`: 0 as the first real title is shown and 1 a third of a second later, and 1 before there is one to come in.
    fn clear(&self, now: Instant) -> f32 {
        self.came.map_or(1.0, |came| Curve::EASE_IN_OUT.at((now.saturating_duration_since(came).as_secs_f32() / FADE.as_secs_f32()).min(1.0)))
    }

    /// Whether the next frame has something to do: a title is waiting, or the first one is still coming in.
    fn busy(&self, now: Instant) -> bool {
        self.waiting.is_some() || self.came.is_some_and(|came| now.saturating_duration_since(came) < FADE)
    }
}

/// The titles of the window's tabs as they are shown, by the id of the tab. In memory only.
#[derive(Default)]
pub(super) struct Holds(HashMap<u64, Hold>);

impl Holds {
    /// What the tab `tab` shows when its title is `live` now.
    pub(super) fn offer(&mut self, tab: u64, live: &str, now: Instant) -> String {
        self.0.entry(tab).or_default().offer(live, now).to_owned()
    }

    /// How clear the title of the tab `tab` is: 1 for a tab that has not been offered one.
    pub(super) fn clear(&self, tab: u64, now: Instant) -> f32 {
        self.0.get(&tab).map_or(1.0, |hold| hold.clear(now))
    }

    pub(super) fn busy(&self, now: Instant) -> bool {
        self.0.values().any(|hold| hold.busy(now))
    }

    /// Lets go of the tabs that are gone.
    pub(super) fn keep_only(&mut self, tabs: &[u64]) {
        self.0.retain(|tab, _| tabs.contains(tab));
    }
}

impl Workspace {
    /// What the strip and the list draw for the tab at `ix`: what it says (`tab_label`) with its name held back as a burst of changes is. A name that a person gave is no
    /// burst: it is as it is.
    pub(super) fn tab_label_held(&self, ix: usize, cx: &gpui_kit::App) -> (String, Option<String>) {
        let (name, folder) = self.tab_label(ix, cx);
        match self.tabs.get(ix).filter(|tab| tab.name.is_none()) {
            Some(tab) => (self.title_holds.borrow_mut().offer(tab.id, &name, widgets::now()), folder),
            None => (name, folder),
        }
    }

    /// How clear the title of the tab with the id `tab` is as it comes in: 1 where motion is not wanted.
    pub(super) fn title_clear(&self, tab: u64) -> f32 {
        if widgets::moves() { self.title_holds.borrow().clear(tab, widgets::now()) } else { 1.0 }
    }

    /// Asks for the next frame while a title waits or comes in (a window that draws only when something changes would stop in the middle of it), and lets go of the
    /// tabs that are gone.
    pub(super) fn keep_titles(&self, window: &mut Window) {
        let mut holds = self.title_holds.borrow_mut();
        let ids: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        holds.keep_only(&ids);
        if holds.busy(widgets::now()) {
            window.request_animation_frame();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_real_title_is_shown_as_it_comes_and_a_placeholder_waits_a_fifth_of_a_second_for_the_real_one() {
        let start = Instant::now();
        let mut hold = Hold::default();
        assert_eq!(hold.offer("claude", start), "claude", "the first real title of a tab is shown as it comes");
        assert_eq!(hold.offer("build", start + ms(5)), "build", "a real title that replaces a real one is shown as it comes");
        // A placeholder waits: the real title may follow at once, and then it never shows.
        assert_eq!(hold.offer("Window 3", start + ms(1000)), "build");
        assert_eq!(hold.offer("Window 3", start + ms(1199)), "build");
        assert_eq!(hold.offer("Window 3", start + ms(1200)), "Window 3", "and it shows when its wait is over");
        // A placeholder that follows another is one wait from the first, not a wait that starts again.
        let mut hold = Hold::default();
        hold.offer("build", start);
        assert_eq!(hold.offer("Window 3", start + ms(1000)), "build");
        assert_eq!(hold.offer("Window 4", start + ms(1150)), "build");
        assert_eq!(hold.offer("Window 4", start + ms(1199)), "build");
        assert_eq!(hold.offer("Window 4", start + ms(1200)), "Window 4");
    }

    #[test]
    fn a_real_title_that_comes_while_a_placeholder_waits_is_shown_and_the_placeholder_never_is() {
        let start = Instant::now();
        let mut hold = Hold::default();
        hold.offer("build", start);
        assert_eq!(hold.offer("Window 3", start + ms(1000)), "build");
        assert_eq!(hold.offer("test", start + ms(1100)), "test", "the real title is shown at once, the shown one is no placeholder");
        for later in [1150, 1300, 2000] {
            assert_eq!(hold.offer("test", start + ms(later)), "test", "and the placeholder does not come after it ({later})");
        }
    }

    #[test]
    fn a_real_title_that_follows_a_placeholder_waits_twenty_milliseconds_and_a_burst_is_never_held_past_eight_tenths_of_a_second() {
        let start = Instant::now();
        let mut hold = Hold::default();
        hold.offer("Window 3", start);
        assert_eq!(hold.offer("Window 3", start + ms(200)), "Window 3");
        let from = start + ms(1000);
        assert_eq!(hold.offer("claude", from), "Window 3", "a real title that replaces a placeholder waits");
        assert_eq!(hold.offer("claude", from + ms(19)), "Window 3");
        assert_eq!(hold.offer("claude", from + ms(20)), "claude", "twenty milliseconds on, when nothing newer came");
        // Titles that follow each other faster than that start the wait again each time, up to eight tenths of a second from the first.
        let mut hold = Hold::default();
        hold.offer("Window 3", start);
        hold.offer("Window 3", start + ms(200));
        let mut first = None;
        for step in 0..130u64 {
            let shown = hold.offer(&format!("claude-{step}"), from + ms(step * 15)).to_owned();
            if shown != "Window 3" && first.is_none() {
                first = Some(step * 15);
            }
        }
        assert_eq!(first, Some(810), "the first title that was shown came as the eight tenths ran out, not before");
    }

    #[test]
    fn the_words_that_are_placeholders() {
        for placeholder in ["Window 3", "tab 12", "  Terminal 4 ", "Loading (loading)", "page (LOADING)", " (loading) "] {
            assert!(is_placeholder(placeholder), "{placeholder:?} is a placeholder");
        }
        for real in ["", "claude", "Sprint 12 retro", "python3", "12", "api 2b", "New tab", "cursio-par", "a b 3"] {
            assert!(!is_placeholder(real), "{real:?} is a real title");
        }
    }

    #[test]
    fn only_the_first_real_title_of_a_tab_comes_in_with_a_fade() {
        let start = Instant::now();
        let mut hold = Hold::default();
        // A placeholder is no title to come in: nothing fades before there is a real one.
        hold.offer("Window 3", start);
        hold.offer("Window 3", start + ms(200));
        assert_eq!(hold.clear(start + ms(200)), 1.0);
        hold.offer("claude", start + ms(300));
        assert_eq!(hold.offer("claude", start + ms(320)), "claude");
        assert!(hold.clear(start + ms(320)) < 0.01, "it begins clear of nothing");
        let half = hold.clear(start + ms(320 + 175));
        assert!(half > 0.3 && half < 0.7, "half way in half the time: {half}");
        assert!(hold.clear(start + ms(320 + 350)) > 0.999);
        assert!(hold.busy(start + ms(320 + 100)) && !hold.busy(start + ms(320 + 350)));
        // A later title is shown as it comes, with no fade of its own.
        hold.offer("build", start + ms(3000));
        assert!(hold.clear(start + ms(3000)) > 0.999);
    }
}
