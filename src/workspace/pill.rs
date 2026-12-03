//! The note that says a program opened a tab: "Claude Code opened builder", with a Go button, at the foot of the middle of the panes.
//! A tab that something else starts (`cursio tab new`, the tool `tab_open`, an agent that starts an agent) is put behind the tab in
//! front, because whoever started it did not ask for the window; the note is how the person finds out, and one click takes him
//! there. What the note says and when it goes is `Pills`, which knows no window and is told the time, so that its rules are tests; the
//! rest of this file is the window's side of it: the timers, the click and the drawing.
//!
//! An agent may bring a tab to the front itself only when the person allowed it (`agents_may_focus`, `config::focus_for`). The note is
//! what happens when he has not, and it never takes the keyboard: it is something to click, not something to answer.

use super::*;
use crate::config::{Focus, focus_for};
use crate::design::{self, Surface as _, Tone};

/// How long the note stays when nobody points at it: long enough to read it and reach for the mouse, short enough not to be
/// the thing that is always there.
const LASTS: Duration = Duration::from_secs(8);
/// A tab that comes this soon after the one before it is spoken of in the same note ("opened 3 tabs"), not in a note of its own: an
/// agent that opens a row of tabs does it in one breath.
const TOGETHER: Duration = Duration::from_secs(2);
/// The least the note stays after the pointer leaves it: long enough to go back to it. The line at the foot that has a button and goes by
/// itself (`notice::Notices::offer`) is held the same way, and takes this number.
pub(super) const AFTER_POINTER: Duration = Duration::from_secs(2);
/// How high the note is, and how far above the foot of the panes it stands.
const HEIGHT: f32 = 28.0;
const ABOVE_PANES: f32 = 16.0;
/// The size of the words of a line that floats over the panes: the note and the line at the foot (`notice`) say it in one size, 13 points, which is the size of the title of a
/// notice of Rex Beta (its line under a title is 11). It was 12 (b5264). The height of both stays 28: a line of 13 points takes less than that with the room above and below it.
pub(super) const WORDS: f32 = 13.0;
/// How far a message of a plugin (they stand at the same place) takes the note up.
const TOAST_LIFT: f32 = 44.0;
/// The most letters of a name that the words keep (the note is one line), and the most the note is wide.
const NAME_MOST: usize = 32;
const WIDTH_MOST: f32 = 560.0;

// ---- what the note is -----------------------------------------------------------------------------------------------------

/// A tab that the note speaks of: the window's number for it (it does not change when tabs move or others close) and what it was
/// called when it came.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Opened {
    pub tab: u64,
    pub name: String,
}

/// The note that is up.
#[derive(Clone, Debug)]
pub(super) struct Pill {
    /// Which note it is: what it fades in by, and the one that replaces it is another.
    pub id: u64,
    /// Who opened the tabs: a pane of this window. `None` is a program that is not one.
    pub who: Option<String>,
    /// The tabs, in the order they came: Go goes to the first that is still there.
    pub tabs: Vec<Opened>,
    /// When the last of them came, for the next one to be told from a row of them.
    last: Instant,
    /// When the note goes, if nobody points at it.
    until: Instant,
    /// The pointer is on it.
    pointed: bool,
    /// The pane that began the first of the tabs, when it was known: what makes two tabs the work of one program, because a pane's name
    /// changes with what it runs (a shell that runs `cursio tab new` is "cursio" for a moment) and the pane does not.
    by: Option<u32>,
}

/// A timer for the window to start: how long to wait, and the number to give back. A timer whose number is not the last one handed
/// out is out of date (the note was replaced, joined by another tab or left by the pointer since) and does nothing, as the timer of
/// a pane's note (`say_for`) does nothing for a note that is not its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Timer {
    pub serial: u64,
    pub wait: Duration,
}

/// The one note that may be up, and the counters that tell a note, and a timer, from the ones before it.
#[derive(Default)]
pub(super) struct Pills {
    shown: Option<Pill>,
    notes: u64,
    serial: u64,
    /// The pane that began the tab that the next `announce` is about, for that one call (`by`).
    began_by: Option<u32>,
}

impl Pills {
    pub fn shown(&self) -> Option<&Pill> {
        self.shown.as_ref()
    }

    /// Says which pane began the tab that the next `announce` is about. Two tabs of one pane are the work of one program, whatever the
    /// pane is called at each of the two moments; a tab whose pane is not said is told from the others by the name.
    pub fn by(&mut self, pane: Option<u32>) -> &mut Self {
        self.began_by = pane;
        self
    }

    /// A tab that something else opened lies behind the front one. It joins the note that is up when the same program opened that
    /// one and it comes within `TOGETHER` of the tab before (or it is a tab the note has: asking again is no second tab); anything
    /// else is a note of its own, and takes the place of the one that was up. The note lasts `LASTS` from now.
    pub fn announce(&mut self, tab: u64, name: String, who: Option<String>, now: Instant) -> Timer {
        let by = self.began_by.take();
        let joins = self.shown.as_ref().is_some_and(|pill| {
            let one_program = match (pill.by, by) {
                (Some(was), Some(is)) => was == is,
                _ => pill.who == who,
            };
            one_program && (pill.tabs.iter().any(|one| one.tab == tab) || now.saturating_duration_since(pill.last) <= TOGETHER)
        });
        match self.shown.as_mut().filter(|_| joins) {
            Some(pill) => {
                if !pill.tabs.iter().any(|one| one.tab == tab) {
                    pill.tabs.push(Opened { tab, name });
                }
                pill.by = pill.by.or(by);
                pill.last = now;
                pill.until = now + LASTS;
            }
            None => {
                self.notes += 1;
                // The pointer that was on the note that goes is on its place still: the new one has the same element, which keeps
                // what it knows of the pointer.
                let pointed = self.shown.as_ref().is_some_and(|pill| pill.pointed);
                self.shown = Some(Pill { id: self.notes, who, tabs: vec![Opened { tab, name }], last: now, until: now + LASTS, pointed, by });
            }
        }
        self.arm(LASTS)
    }

    fn arm(&mut self, wait: Duration) -> Timer {
        self.serial += 1;
        Timer { serial: self.serial, wait }
    }

    /// The pointer came onto the note or left it. While it is on it the note stays; when it leaves, the note stays at least
    /// `AFTER_POINTER` more (and the rest of its time, if that is longer), and the timer that says so is returned.
    pub fn pointed(&mut self, over: bool, now: Instant) -> Option<Timer> {
        let pill = self.shown.as_mut()?;
        if pill.pointed == over {
            return None;
        }
        pill.pointed = over;
        if over {
            return None;
        }
        pill.until = pill.until.max(now + AFTER_POINTER);
        let wait = pill.until.saturating_duration_since(now);
        Some(self.arm(wait))
    }

    /// A timer ran out: the note goes if the timer is the last one started and the pointer is not on the note. True when it went.
    pub fn expire(&mut self, serial: u64) -> bool {
        if serial != self.serial || self.shown.as_ref().is_none_or(|pill| pill.pointed) {
            return false;
        }
        self.shown = None;
        true
    }

    /// What a frame does before it draws the note. The tabs that were closed are not spoken of any more; a note with none left is
    /// over, and so is one of whose tabs the person has gone to himself (`front` is the tab in front). True when anything changed.
    pub fn prune(&mut self, alive: impl Fn(u64) -> bool, front: Option<u64>) -> bool {
        let Some(pill) = self.shown.as_mut() else {
            return false;
        };
        let before = pill.tabs.len();
        pill.tabs.retain(|one| alive(one.tab));
        let seen = front.is_some_and(|front| pill.tabs.iter().any(|one| one.tab == front));
        if pill.tabs.is_empty() || seen {
            self.shown = None;
            return true;
        }
        pill.tabs.len() != before
    }

    /// Go was pressed: the note is over, and the tab to go to is the first of its tabs that is still there. When none is, the note
    /// goes and nothing else happens: the person asked to be taken somewhere that is gone, and a second note about it would only be
    /// one more thing to dismiss.
    pub fn take_go(&mut self, alive: impl Fn(u64) -> bool) -> Option<u64> {
        let pill = self.shown.take()?;
        pill.tabs.into_iter().map(|one| one.tab).find(|tab| alive(*tab))
    }
}

/// What the note says. `who` is what the pane that opened the tab is called; a program that is not a pane of this window is
/// "A program". One tab is named, several are counted.
pub(super) fn pill_words(who: Option<&str>, tabs: &[Opened]) -> String {
    let who = who.map(|who| short(who, NAME_MOST)).filter(|who| !who.is_empty()).unwrap_or_else(|| tr!("A program").to_string());
    match tabs {
        [one] => match short(&one.name, NAME_MOST) {
            name if name.is_empty() => tr_f!("{who} opened a tab", who = who),
            name => tr_f!("{who} opened {name}", who = who, name = name),
        },
        many => tr_n!(many.len(), "{who} opened {n} tab", "{who} opened {n} tabs", who = who),
    }
}

/// A name on one line, cut to `most` letters with a mark where it was cut.
fn short(name: &str, most: usize) -> String {
    let line = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= most {
        return line;
    }
    let cut = crate::graphemes::head(&line, most.saturating_sub(1));
    format!("{}\u{2026}", cut.trim_end())
}

// ---- the window's side ----------------------------------------------------------------------------------------------------

impl Workspace {
    /// A tab that something else opened now lies at the tab at `ix`, behind the one in front: says so, with a way to it. `who` is what
    /// opened it (`tab_started_by`). A tab that is in front has no note: the person is looking at it.
    pub(super) fn announce(&mut self, ix: usize, who: Option<String>, cx: &mut Context<Self>) {
        if ix == self.active {
            return;
        }
        let Some(id) = self.tabs.get(ix).map(|tab| tab.id) else {
            return;
        };
        let name = self.tab_label(ix, cx).0;
        let by = self.tab_parent(ix);
        let timer = self.tab_pill.by(by).announce(id, name, who, Instant::now());
        self.pill_timer(timer, cx);
        cx.notify();
    }

    /// The pane of this window that began the tab at `ix` (`tab_started_by` says what it is called, which changes with what it runs):
    /// the pane in front is asked first, and then the others. `None` for a tab that no pane began.
    fn tab_parent(&self, ix: usize) -> Option<PaneId> {
        let tab = self.tabs.get(ix)?;
        let mut ids = vec![tab.focused];
        ids.extend(self.float.panes(tab).into_iter().filter(|id| *id != tab.focused));
        ids.into_iter()
            .find_map(|id| self.session.parent_pane(id).filter(|parent| *parent != id))
            .filter(|parent| self.panes.contains_key(parent))
    }

    /// What a tab that something else opened, or asked the person to look at, is done with. The window goes to it when it was asked to
    /// (`asked`: `--focus`, `tab_open` with `focus`, `tab go`) and the person allowed that here (`agents_may_focus`, by
    /// `config::focus_for`); in every other case the tab stays where it is and the note says so. The window's own config is the word
    /// that counts: the person set it in this window's settings, and a command line on another computer has no say in it.
    pub(super) fn arrived(&mut self, ix: usize, asked: bool, window: &mut Window, cx: &mut Context<Self>) {
        match focus_for(self.config.agents_may_focus, asked) {
            Focus::Go => self.select_tab_at(ix, window, cx),
            Focus::Ask => {
                let who = self.tab_started_by(ix, cx);
                self.announce(ix, who, cx);
            }
        }
    }

    /// A program asked every window to look at the tab that has these panes (`cursio tab go`). A window that does not have the tab
    /// has nothing to do.
    pub(super) fn tab_shown(&mut self, panes: &[u32], window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = panes.iter().find_map(|pane| self.tab_of_pane(*pane)) {
            self.arrived(ix, true, window, cx);
        }
    }

    fn pill_timer(&mut self, timer: Timer, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(timer.wait).await;
            let _ = this.update(cx, |this, cx| {
                if this.tab_pill.expire(timer.serial) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn pill_pointed(&mut self, over: bool, cx: &mut Context<Self>) {
        if let Some(timer) = self.tab_pill.pointed(over, Instant::now()) {
            self.pill_timer(timer, cx);
        }
    }

    /// Go: to the first tab of the note that is still there. The person asked, so this does not depend on what agents may do.
    fn pill_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tabs = &self.tabs;
        let target = self.tab_pill.take_go(|id| tabs.iter().any(|tab| tab.id == id));
        if let Some(ix) = target.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)) {
            self.select_tab_at(ix, window, cx);
        }
        cx.notify();
    }

    /// The note, over the panes, or nothing. `area` is where the panes are.
    pub(super) fn render_tab_pill(&mut self, area: Rect, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if self.tab_pill.shown().is_none() {
            probe::forget_named("tab-pill");
            return None;
        }
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        let alive: HashSet<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        self.tab_pill.prune(|id| alive.contains(&id), front);
        let Some(pill) = self.tab_pill.shown() else {
            probe::forget_named("tab-pill");
            return None;
        };
        let lift = TOAST_LIFT * self.plugin_state.toasts.shown().len() as f32;
        // The note stands `ABOVE_PANES` over the foot of the panes: the strip that the panes leave at the window's foot, the gutter of 8 in a window of a Mac in either style (design34) and
        // the rim of 12 on the ground of a window of Windows.
        // The strip of the tabs at the window's foot (`strip_at = "bottom"`) is a row under the panes, and the note stands over the foot of the panes.
        let foot = self.surface.get().margins.bottom + self.strip_foot();
        Some(note(
            pill,
            area,
            foot,
            lift,
            self.theme,
            cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.pill_go(window, cx);
            }),
            cx.listener(|this, over: &bool, _, cx| this.pill_pointed(*over, cx)),
        ))
    }

    /// What a script reads of the note: what it says, and the tab that Go goes to.
    pub(super) fn pill_report(&self) -> String {
        let Some(pill) = self.tab_pill.shown() else {
            return String::new();
        };
        let go = pill.tabs.iter().find_map(|one| self.tabs.iter().position(|tab| tab.id == one.tab));
        format!(
            "tab pill: \"{}\"{}{}\n",
            pill_words(pill.who.as_deref(), &pill.tabs),
            go.map(|ix| format!(", go to tab {ix}")).unwrap_or_default(),
            if pill.pointed { " [pointed]" } else { "" },
        )
    }
}

/// What the note is made of: a frame of step 1 (`design::POP`: a popup's corner, which on 28 points is a capsule, `MD` across, `HALF` above and below, the one ring and the tight shadow) that is `HEIGHT`
/// high, with 2 points at its right, where the Go button stands (build168, s8).
fn frame(theme: &Theme) -> gpui_kit::Div {
    div()
        .elevated(theme, design::POP)
        .h(px(HEIGHT))
        .pr(px(2.0))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .text_size(px(WORDS))
        .text_color(theme.text)
}

/// The note as it is drawn: a floating banner of 28 points (a capsule: the popup's 16 is more than half of it) with the words and a Go button, at the foot of the middle of `area`, `lift`
/// points higher than that where the messages of plugins stand, and `foot` points from the window's foot, which is the ground the panes leave there. It takes the pointer
/// where it is (what is under it is not clicked through it) and no keyboard: nothing in it can be focused. It comes in over `widgets::FADE` where motion is wanted.
fn note(
    pill: &Pill,
    area: Rect,
    foot: f32,
    lift: f32,
    theme: Theme,
    go: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    pointed: impl Fn(&bool, &mut Window, &mut gpui_kit::App) + 'static,
) -> gpui_kit::AnyElement {
    let words = SharedString::from(pill_words(pill.who.as_deref(), &pill.tabs));
    // The banner is a capsule (its form asks for more than half of its 28 points), so the button in it, two points in from its end, is the capsule of its own height: concentric with the end it stands in.
    let go_chip = controls::chip("tab-pill-go", tr!("Go"), theme).on(Tone::Floating).bright(true).capsule(controls::ICON_BUTTON).px(px(controls::CAPSULE_ROOM));
    let button = probe::named(go_chip.on_click(go), || "tab-pill-go".to_string());
    let body = frame(&theme)
        .id("tab-pill")
        .max_w(px(WIDTH_MOST.min((area.w - 2.0 * design::MD).max(0.0))))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_hover(pointed)
        .child(div().min_w_0().truncate().child(words))
        .child(button);
    let body = probe::named(body, || "tab-pill".to_string());
    let body = widgets::eased(widgets::fades(), body, ("tab-pill-in", pill.id), widgets::FADE, |body, done| body.opacity(widgets::settle(done)));
    div().absolute().left(px(area.x)).w(px(area.w)).bottom(px(foot + ABOVE_PANES + lift)).flex().justify_center().child(body).into_any_element()
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;

    /// build168 s8: the note is a banner of step 1 (`design::POP`: a popup's corner, which on 28 points is a capsule, `MD` across, `HALF` above and below, the one ring and the tight shadow), of the height
    /// that it was, in every scheme; the Go button stands 2 points in from its right edge.
    #[test]
    fn the_note_is_a_step_one_banner_in_every_scheme() {
        use crate::design::frame_check::{assert_frame, assert_room, themes, told};
        for (name, theme) in themes() {
            let style = told(&mut frame(&theme));
            assert_frame(&style, &theme, design::POP, name);
            assert_room(&style, (design::MD, 2.0, design::HALF, design::HALF), name);
            assert_eq!(style.size.height, Some(px(HEIGHT).into()), "{name}: still {HEIGHT} high, which is more than the step's two rooms and a line");
        }
    }

    const SECOND: Duration = Duration::from_secs(1);

    fn opened(tab: u64, name: &str) -> Opened {
        Opened { tab, name: name.to_string() }
    }

    fn everything_is_there(_: u64) -> bool {
        true
    }

    fn words_of(pills: &Pills) -> String {
        pills.shown().map(|pill| pill_words(pill.who.as_deref(), &pill.tabs)).unwrap_or_default()
    }

    #[test]
    fn the_words_name_who_opened_the_tab_or_count_the_tabs_and_a_program_without_a_name_is_a_program() {
        let one = [opened(1, "builder")];
        assert_eq!(pill_words(Some("Claude Code"), &one), "Claude Code opened builder");
        assert_eq!(pill_words(None, &one), "A program opened builder");
        assert_eq!(pill_words(Some("   "), &one), "A program opened builder", "a name of blanks is no name");
        let many = [opened(1, "a"), opened(2, "b"), opened(3, "c")];
        assert_eq!(pill_words(Some("omp"), &many), "omp opened 3 tabs");
        assert_eq!(pill_words(None, &many), "A program opened 3 tabs");
        assert_eq!(pill_words(None, &[opened(1, "a"), opened(2, "b")]), "A program opened 2 tabs");
        assert_eq!(pill_words(Some("omp"), &[opened(1, " ")]), "omp opened a tab", "a tab with no name is still a tab");
    }

    #[test]
    fn a_name_is_one_line_and_is_cut_where_it_is_long() {
        let long = "x".repeat(80);
        let said = pill_words(Some(&long), &[opened(1, "one\ntwo\tthree")]);
        assert!(said.starts_with(&format!("{}\u{2026} opened one two three", "x".repeat(31))), "{said}");
        assert!(!said.contains('\n') && !said.contains('\t'));
        assert_eq!(short("abc", 3), "abc");
        assert_eq!(short("abcd", 3), "ab\u{2026}");
        assert_eq!(short("\u{e9}\u{e9}\u{e9}\u{e9}", 3), "\u{e9}\u{e9}\u{2026}", "letters, not bytes");
    }

    #[test]
    fn tabs_that_come_in_one_breath_are_one_note_and_go_goes_to_the_first() {
        let (mut pills, start) = (Pills::default(), Instant::now());
        pills.announce(11, "a".into(), Some("omp".into()), start);
        assert_eq!(words_of(&pills), "omp opened a");
        pills.announce(12, "b".into(), Some("omp".into()), start + SECOND);
        assert_eq!(words_of(&pills), "omp opened 2 tabs");
        // Two seconds after the last one, not after the first: a row of tabs that goes on is still one note.
        pills.announce(13, "c".into(), Some("omp".into()), start + SECOND + TOGETHER);
        assert_eq!(words_of(&pills), "omp opened 3 tabs");
        let id = pills.shown().map(|pill| pill.id);
        assert_eq!(pills.take_go(everything_is_there), Some(11), "Go goes to the first");
        assert!(pills.shown().is_none(), "and the note is over");
        // Past the window the tab is a note of its own.
        pills.announce(14, "d".into(), Some("omp".into()), start + SECOND + TOGETHER + 2 * SECOND);
        pills.announce(15, "e".into(), Some("omp".into()), start + SECOND + TOGETHER + 2 * SECOND + TOGETHER + SECOND);
        assert_eq!(words_of(&pills), "omp opened e");
        assert_ne!(pills.shown().map(|pill| pill.id), id);
    }

    #[test]
    fn two_tabs_of_one_pane_are_one_note_whatever_the_pane_is_called_that_moment_and_two_panes_called_alike_are_two() {
        let (mut pills, start) = (Pills::default(), Instant::now());
        // A shell that runs `cursio tab new` is called "a" at one moment and "cursio" at the next: it is one program all the same.
        pills.by(Some(1)).announce(11, "one".into(), Some("a".into()), start);
        pills.by(Some(1)).announce(12, "two".into(), Some("cursio".into()), start + SECOND);
        assert_eq!(words_of(&pills), "a opened 2 tabs");
        // Another pane that is called the same is another program, and its tab is a note of its own.
        pills.by(Some(2)).announce(13, "three".into(), Some("a".into()), start + SECOND);
        assert_eq!(words_of(&pills), "a opened three");
        // A tab whose pane is not known is told from the others by the name, as it is when no pane is ever said; and the pane said
        // for one call is not kept for the next.
        pills.announce(14, "four".into(), Some("a".into()), start + SECOND);
        assert_eq!(words_of(&pills), "a opened 2 tabs");
        pills.announce(15, "five".into(), Some("b".into()), start + SECOND);
        assert_eq!(words_of(&pills), "b opened five");
    }

    #[test]
    fn go_goes_to_the_first_tab_that_is_still_there() {
        let (mut pills, start) = (Pills::default(), Instant::now());
        pills.announce(11, "a".into(), None, start);
        pills.announce(12, "b".into(), None, start);
        assert_eq!(pills.take_go(|tab| tab != 11), Some(12));
    }

    #[test]
    fn another_program_or_the_same_tab_again_does_not_make_a_count() {
        let (mut pills, start) = (Pills::default(), Instant::now());
        pills.announce(11, "a".into(), Some("omp".into()), start);
        // Another program, in the same breath: its tab has its own note, which takes the place of the first.
        pills.announce(12, "b".into(), Some("codex".into()), start);
        assert_eq!(words_of(&pills), "codex opened b");
        // And a program with no name is not one with a name.
        pills.announce(13, "c".into(), None, start);
        assert_eq!(words_of(&pills), "A program opened c");
        // The same tab asked for again is one tab, a long while after as well, while its note is up.
        pills.announce(13, "c".into(), None, start + SECOND);
        pills.announce(13, "c".into(), None, start + 6 * SECOND);
        assert_eq!(words_of(&pills), "A program opened c");
        assert_eq!(pills.shown().map(|pill| pill.tabs.len()), Some(1));
    }

    #[test]
    fn a_note_lasts_eight_seconds_and_a_timer_of_an_earlier_note_does_not_take_the_next() {
        let (mut pills, start) = (Pills::default(), Instant::now());
        let first = pills.announce(11, "a".into(), Some("omp".into()), start);
        assert_eq!(first.wait, Duration::from_secs(8));
        let second = pills.announce(12, "b".into(), Some("codex".into()), start + SECOND);
        assert_eq!(second.wait, Duration::from_secs(8), "a note that replaces another lasts as long as any");
        assert_ne!(first.serial, second.serial);
        assert!(!pills.expire(first.serial), "the first note's timer finds another note");
        assert_eq!(words_of(&pills), "codex opened b");
        // A tab that joins the note moves its end: the timer that was running is out of date as well.
        let joined = pills.announce(13, "c".into(), Some("codex".into()), start + 2 * SECOND);
        assert!(!pills.expire(second.serial));
        assert_eq!(words_of(&pills), "codex opened 2 tabs");
        assert!(pills.expire(joined.serial));
        assert!(pills.shown().is_none());
        assert!(!pills.expire(joined.serial), "nothing is left to take");
    }

    #[test]
    fn a_note_stays_while_the_pointer_is_on_it_and_a_little_after() {
        let (mut pills, start) = (Pills::default(), Instant::now());
        let timer = pills.announce(11, "a".into(), None, start);
        assert!(pills.pointed(true, start + 7 * SECOND).is_none(), "coming onto it asks for nothing");
        assert!(pills.pointed(true, start + 7 * SECOND).is_none(), "nor does being on it again");
        assert!(!pills.expire(timer.serial), "its time is up and the pointer is on it: it stays");
        assert!(pills.shown().is_some());
        // The pointer leaves after the note's time was up: two seconds more.
        let left = pills.pointed(false, start + 9 * SECOND).expect("a timer for what is left");
        assert_eq!(left.wait, AFTER_POINTER);
        assert!(!pills.expire(timer.serial), "the timer of before is out of date");
        assert!(pills.expire(left.serial));
        assert!(pills.pointed(false, start + 20 * SECOND).is_none(), "no note, no pointer to mind");
    }

    #[test]
    fn a_pointer_that_leaves_early_does_not_make_the_note_last_longer_than_its_time() {
        let (mut pills, start) = (Pills::default(), Instant::now());
        pills.announce(11, "a".into(), None, start);
        pills.pointed(true, start + SECOND);
        let left = pills.pointed(false, start + 2 * SECOND).expect("a timer");
        assert_eq!(left.wait, Duration::from_secs(6), "the rest of the eight seconds, which is more than two");
        assert!(pills.pointed(false, start + 3 * SECOND).is_none(), "it left already");
    }

    #[test]
    fn the_pointer_on_a_note_is_on_the_note_that_takes_its_place() {
        let (mut pills, start) = (Pills::default(), Instant::now());
        pills.announce(11, "a".into(), Some("omp".into()), start);
        pills.pointed(true, start + SECOND);
        let next = pills.announce(12, "b".into(), Some("codex".into()), start + 2 * SECOND);
        assert!(!pills.expire(next.serial), "the pointer is on the place where the new note is: it stays");
        assert!(pills.pointed(false, start + 3 * SECOND).is_some());
    }

    #[test]
    fn a_note_is_over_when_the_person_has_gone_to_its_tab_or_when_its_tabs_are_closed() {
        let (mut pills, start) = (Pills::default(), Instant::now());
        let announce_two = |pills: &mut Pills| {
            pills.announce(11, "a".into(), Some("omp".into()), start);
            pills.announce(12, "b".into(), Some("omp".into()), start);
        };
        announce_two(&mut pills);
        assert!(!pills.prune(everything_is_there, Some(1)), "a tab in front that is not the note's changes nothing");
        assert_eq!(words_of(&pills), "omp opened 2 tabs");
        // One of them closes: the note speaks of the one that is left, by name.
        assert!(pills.prune(|tab| tab != 11, Some(1)));
        assert_eq!(words_of(&pills), "omp opened b");
        assert_eq!(pills.shown().map(|pill| pill.tabs.clone()), Some(vec![opened(12, "b")]));
        // He goes to it himself.
        assert!(pills.prune(everything_is_there, Some(12)));
        assert!(pills.shown().is_none());
        // To the second of two: the note is over as well, he has seen what it is for.
        announce_two(&mut pills);
        assert!(pills.prune(everything_is_there, Some(12)));
        assert!(pills.shown().is_none());
        // All of them close.
        announce_two(&mut pills);
        assert!(pills.prune(|_| false, Some(1)));
        assert!(pills.shown().is_none());
        assert!(!pills.prune(everything_is_there, Some(12)), "nothing to look at");
    }

    #[test]
    fn go_when_the_tab_has_gone_ends_the_note_and_goes_nowhere() {
        let (mut pills, start) = (Pills::default(), Instant::now());
        pills.announce(11, "a".into(), None, start);
        assert_eq!(pills.take_go(|_| false), None);
        assert!(pills.shown().is_none(), "the note is over: it does not stay to be pressed again");
        assert_eq!(pills.take_go(everything_is_there), None);
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod window_tests {
    use super::*;
    use crate::workspace::popover_kit as kit;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{AnyWindowHandle, Entity, FocusHandle, Modifiers, MouseMoveEvent, PlatformInput, Render, TestAppContext};
    use std::cell::{Cell, RefCell};

    /// A window with the note over a field that has the keyboard, as the workspace has it over a pane. Where the panes are, how far
    /// the messages of plugins lift the note, and what the clicks and the pointer said are the test's.
    struct Stage {
        pills: Pills,
        area: Rect,
        lift: f32,
        keys: FocusHandle,
        went: Rc<Cell<u32>>,
        over: Rc<RefCell<Vec<bool>>>,
    }

    impl Render for Stage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (went, over) = (self.went.clone(), self.over.clone());
            div()
                .size_full()
                .relative()
                .child(div().id("keys").track_focus(&self.keys).size_full())
                .children(self.pills.shown().map(|pill| {
                    note(
                        pill,
                        self.area,
                        INSET,
                        self.lift,
                        kit::theme(),
                        move |_, _, _| went.set(went.get() + 1),
                        move |now, _, _| over.borrow_mut().push(*now),
                    )
                }))
        }
    }

    /// What `stage` gives back: the window, its stage, how often Go was pressed, and what the pointer said while it was over the note.
    type Staged = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Stage>, Rc<Cell<u32>>, Rc<RefCell<Vec<bool>>>);

    fn stage(cx: &mut TestAppContext, tabs: &[(u64, &str)]) -> Staged {
        let (went, over) = (Rc::new(Cell::new(0)), Rc::new(RefCell::new(Vec::new())));
        let (heard_went, heard_over) = (went.clone(), over.clone());
        let tabs: Vec<(u64, String)> = tabs.iter().map(|(tab, name)| (*tab, name.to_string())).collect();
        let (guard, handle, view) = kit::window(cx, move |window, cx| {
            let mut pills = Pills::default();
            let now = Instant::now();
            for (tab, name) in &tabs {
                pills.announce(*tab, name.clone(), Some("Claude Code".to_string()), now);
            }
            let keys = cx.focus_handle();
            window.focus(&keys, cx);
            Stage { pills, area: Rect::new(100.0, 44.0, 600.0, 400.0), lift: 0.0, keys, went: heard_went, over: heard_over }
        });
        (guard, handle, view, went, over)
    }

    fn spot(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> [f32; 4] {
        kit::spots(cx, handle, "tab-pill").get(name).copied().unwrap_or_else(|| panic!("{name} is not drawn"))
    }

    fn move_to(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
        cx.update_window(handle, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)),
                    pressed_button: None,
                    modifiers: Modifiers::none(),
                }),
                cx,
            );
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    #[gpui_kit::test]
    fn the_note_is_28_points_high_in_the_middle_of_the_panes_with_its_button_named_inside_it(cx: &mut TestAppContext) {
        let (_guard, handle, _view, _, _) = stage(cx, &[(1, "builder")]);
        let (body, go) = (spot(cx, handle, "tab-pill"), spot(cx, handle, "tab-pill-go"));
        assert!((body[3] - 28.0).abs() <= 1.0, "28 points high: {body:?}");
        assert!((body[0] + body[2] / 2.0 - (100.0 + 600.0 / 2.0)).abs() <= 1.5, "in the middle of the panes: {body:?}");
        assert!(go[0] >= body[0] && go[0] + go[2] <= body[0] + body[2] && go[1] >= body[1] && go[1] + go[3] <= body[1] + body[3], "Go is in the note: {body:?} {go:?}");
        assert!(go[0] > body[0] + body[2] / 2.0, "and at its end, after the words: {body:?} {go:?}");
        let window = cx.update_window(handle, |_, window, _| f32::from(window.viewport_size().height)).expect("the window is open");
        assert!((window - (body[1] + body[3]) - (INSET + ABOVE_PANES)).abs() <= 1.5, "at the foot of the panes, {ABOVE_PANES} points above it: {body:?} in {window}");
    }

    #[gpui_kit::test]
    fn the_messages_of_plugins_take_the_note_up_by_what_they_take(cx: &mut TestAppContext) {
        let (_guard, handle, view, _, _) = stage(cx, &[(1, "builder")]);
        let low = spot(cx, handle, "tab-pill");
        cx.update_window(handle, |_, _, cx| view.update(cx, |stage, cx| {
            stage.lift = 2.0 * TOAST_LIFT;
            cx.notify();
        }))
        .expect("the window is open");
        let high = spot(cx, handle, "tab-pill");
        assert!((low[1] - high[1] - 2.0 * TOAST_LIFT).abs() <= 1.0, "{low:?} {high:?}");
    }

    #[gpui_kit::test]
    fn go_is_pressed_once_for_a_click_and_the_keyboard_stays_where_it_was(cx: &mut TestAppContext) {
        let (_guard, handle, view, went, _) = stage(cx, &[(1, "builder"), (2, "tests")]);
        let focused = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.read(cx).keys.is_focused(window)).expect("the window is open");
        assert!(focused(cx), "the field has the keyboard to begin with");
        kit::click(cx, handle, "tab-pill", "tab-pill-go");
        assert_eq!(went.get(), 1);
        assert!(focused(cx), "a click on Go does not take the keyboard");
        // A click on the words is not a click on Go, and does not get to what is under the note.
        let body = spot(cx, handle, "tab-pill");
        kit::click_at(cx, handle, body[0] + 20.0, body[1] + body[3] / 2.0);
        assert_eq!(went.get(), 1);
        assert!(focused(cx));
    }

    #[gpui_kit::test]
    fn the_window_is_told_when_the_pointer_is_on_the_note_and_when_it_leaves(cx: &mut TestAppContext) {
        let (_guard, handle, _view, _, over) = stage(cx, &[(1, "builder")]);
        let body = spot(cx, handle, "tab-pill");
        move_to(cx, handle, body[0] + body[2] / 2.0, body[1] + body[3] / 2.0);
        assert_eq!(*over.borrow(), [true]);
        move_to(cx, handle, 10.0, 10.0);
        assert_eq!(*over.borrow(), [true, false]);
    }
}
