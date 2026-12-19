//! The Annotate button of the browser card: the person points at an element of the page, and it goes to the prompt of the Thread as a
//! numbered chip that the agent is told as data (`browser::annotate`, `chat_ui::annotation_chip`).
//!
//! The page is a picture here, so what the person points at is a point of the picture; the browser says which element of the page is
//! under it (`Cmd::AnnotateHover`, `Cmd::AnnotateAt`) and where its box is. What is drawn over the picture is drawn here from that box:
//! the outline of the element under the pointer with a flag that names it and gives its size, and a numbered outline for each element
//! that was picked, kept until its chip is taken off the message or the message is sent. While the picker is on the page gets no click
//! and no key of the person's: it is a picker, not a page. A click picks one element and ends the mode, Shift-click picks one and stays,
//! Escape or the button ends it, a press on any control of the window ends it too (`native_pane/pick_elsewhere.rs`), and the page moving to another address ends it and drops the outlines.
//!
//! Which Thread takes the chip: the browser does not know which agent drives it, so the front Thread of the tab (the focused pane first,
//! then the others as they stand). A tab that has none (a Browser opened by itself) still picks: the click copies the element's words and the
//! foot says that there was no Thread to add it to (his A1041a).

use super::*;
use crate::browser::annotate::{Annotation, Outline, Rect};
use crate::design::{Form, Shaped};

/// How far the line of an outline stands off the element's box, and how thick the line is.
const GAP: f32 = 2.0;
const LINE: f32 = 1.5;
/// The least time between two asks of the browser for the boxes of the outlines (the page is scrolled or resized under them), and the
/// longest an answer is waited for before another may be asked.
const MEASURE_EVERY: Duration = Duration::from_millis(250);
const MEASURE_WAIT: Duration = Duration::from_secs(2);
/// How long after the wheel turns the element under the pointer is asked for again: the page has moved under a pointer that did not.
const HOVER_AFTER_WHEEL: Duration = Duration::from_millis(150);
/// How many picks may wait for an answer at once: a hand that presses faster than the page is read is not given more.
const MOST_ASKED: usize = 4;

/// What the button says when it is rested on, by the state it is in (the title is the same in all of them).
pub(super) const TITLE: &str = tr_const!("Select an element");
/// The line under the title is said as Inspect says its own (`INSPECT_HELP`: what a click does, in the words of what it adds to), and the foot says the same
/// thing while the picker is on (`ON_FOOT`). A tab with no Thread says what the click does there: it copies.
const HINT_READY: &str = tr_const!("Click an element to add it to the Thread");
const HINT_READY_ALONE: &str = tr_const!("Click an element to copy it");
const HINT_NEEDS_PAGE: &str = tr_const!("Open a page first, then pick an element of it");
/// What the foot says while the picker is on, and the tip says while the button is lit: what to do and how to stop. It is information, not a refusal (`Notice::Info`).
pub(super) const ON_FOOT: &str = tr_const!("Click an element to add it to the Thread. Esc stops.");
pub(super) const ON_FOOT_ALONE: &str = tr_const!("Click an element to copy it. Esc stops.");
/// What the foot says after a click in a tab that has no Thread: the element's words are on the clipboard and nothing was added to a prompt.
pub(super) const COPIED_ALONE: &str = tr_const!("Copied the element: this tab has no Thread to add it to");
/// What the foot says after a press outside the page ended the picker (`native_pane/pick_elsewhere.rs`): the button went dark and this says why. The person's own ends of it (the button, Escape,
/// a click on an element) say nothing.
pub(super) const STOPPED_ELSEWHERE: &str = tr_const!("Stopped selecting an element");
/// What the foot says when the question about a page that did not load was put on the prompt of an agent (`Ask agent` on the page's failure): it is added and nothing is sent. The name of
/// the agent follows it in brackets (`browser_deliver`).
pub(super) const FAILURE_ADDED: &str = tr_const!("Added the page's error to the prompt");

/// What the browser is doing for the button, kept in `Browser`.
#[derive(Default)]
pub(super) struct Annotating {
    /// Whether the viewer is a picker.
    on: bool,
    /// The element under the pointer, as the browser last said (the tests of the card read it).
    pub(super) hover: Option<Outline>,
    /// The elements that were picked and have a chip: the outline each keeps.
    placed: Vec<Placed>,
    /// The Thread that the last pick went to.
    target: Option<PaneId>,
    /// Where the page was (the browser's tab and the address) when the picker began or the last element was picked: a page that is
    /// somewhere else is not the one the outlines are about, whoever took it there (a link, the address field, the agent).
    page: Option<(usize, String)>,
    /// How many picks have been asked of the browser and not yet answered: an answer that nobody asked for is let go of.
    pub(super) asked: usize,
    /// When the boxes of the outlines were last asked for (and whether the answer is still waited for).
    measured_at: Option<Instant>,
    measuring: Option<Instant>,
    /// The ask that waits for the page to be quiet, and the look at the element under the pointer after the wheel.
    later: Option<Task<()>>,
    again: Option<Task<()>>,
}

/// An element that was picked: the number of its chip and the outline the browser last gave for it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Placed {
    pub(super) n: u32,
    pub(super) outline: Outline,
}

impl Annotating {
    pub(super) fn is_on(&self) -> bool {
        self.on
    }

    /// The mode ends: no outline under the pointer, none asked for. What was picked keeps its outline.
    pub(super) fn end(&mut self) {
        self.on = false;
        self.hover = None;
        self.again = None;
    }

    /// Everything is let go of: the page it was about is gone or is another.
    pub(super) fn forget(&mut self) {
        self.suspend();
        self.placed.clear();
        self.target = None;
        self.page = None;
    }

    /// The card is put away: the picker ends and nothing is asked of the browser, but what was picked keeps its outline for when the card is
    /// shown again, if the page is still the same one then (the first picture after it says).
    pub(super) fn suspend(&mut self) {
        self.end();
        self.asked = 0;
        self.measured_at = None;
        self.measuring = None;
        self.later = None;
    }

    /// The page that the picker, and the outlines it keeps, are about.
    pub(super) fn about(&mut self, at: &At) {
        self.page = Some((at.tab, at.url.clone()));
    }

    /// The numbers of the outlines that are kept.
    pub(super) fn numbers(&self) -> Vec<u32> {
        self.placed.iter().map(|placed| placed.n).collect()
    }
}

/// How the button stands in the bar of the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stand {
    /// A page is there: the button may be pressed (with a Thread the click adds the element to its prompt, without one it copies the element).
    Ready,
    /// The picker is on: the button is lit.
    On,
    /// There is no page to pick from.
    NeedsPage,
}

/// How the button stands: dim for no page (asked first: a picker that is on over a page that has gone is put out by `annotate_follow_state` in the same frame, and is not lit in the
/// meantime), else lit while picking, else ready. A missing Thread does not dim it: the click copies.
pub(super) fn stand(page: bool, on: bool) -> Stand {
    if !page {
        Stand::NeedsPage
    } else if on {
        Stand::On
    } else {
        Stand::Ready
    }
}

/// The title and the line under it that the button's tip has in `stand`, for a tab that has a Thread (`thread`) or has none.
pub(super) fn help(stand: Stand, thread: bool) -> (&'static str, &'static str) {
    match (stand, thread) {
        (Stand::Ready, true) => (tr!(TITLE), tr!(HINT_READY)),
        (Stand::Ready, false) => (tr!(TITLE), tr!(HINT_READY_ALONE)),
        (Stand::On, _) => (tr!(TITLE), on_foot(thread)),
        (Stand::NeedsPage, _) => (tr!(TITLE), tr!(HINT_NEEDS_PAGE)),
    }
}

/// What the foot says while the picker is on.
pub(super) fn on_foot(thread: bool) -> &'static str {
    tr!(if thread { ON_FOOT } else { ON_FOOT_ALONE })
}

/// What the picture of a tool of the head is drawn in while there is no page to use it on: the quiet ink at the share of its alpha that a button of the frame keeps at rest
/// (`CHROME_REST_SHARE`), as clear as what cannot be used is anywhere (`controls::DISABLED`). It is made from the quiet ink and not from `chrome_rest`, which the 3 to 1 floor lifts in some looks:
/// where the floor lifts the ink of a ready tool, the ink of one that is off is not lifted with it, so it stands the farther under it. It wore the faintest words' ink (`text_faint`), which the
/// ink ladder puts within one level of the ink of a ready tool (157 and 156 of 255 in Cursio Dark), so on a blank page the tools read as ready. Measured when it was made, over every scheme as it is and
/// on the Glass, this one stands at least 40 levels of 255 away from the ready ink.
pub(super) fn off_ink(theme: &Theme) -> Hsla {
    theme.text_dim.opacity(controls::DISABLED * crate::theme::CHROME_REST_SHARE)
}

/// Where an element's box is drawn in the panel: the box of the page's own pixels, taken to the place the picture has (`stream::rect_to_panel`).
pub(super) fn panel_box(rect: &Rect, area: (f32, f32), viewport: (u32, u32)) -> Option<(f32, f32, f32, f32)> {
    let boxed = stream::InspectBox { tag: String::new(), selector: String::new(), x: rect.x, y: rect.y, width: rect.width, height: rect.height };
    stream::rect_to_panel(&boxed, area, viewport)
}

/// How round the outline of an element is drawn, in points: the element's own corners (CSS pixels, scaled as the picture is) and the
/// stand-off of the line, which keeps a round element's outline concentric with it; never more than half of the smaller side.
pub(super) fn outline_radius(radius: f64, scale: f32, outer: (f32, f32)) -> f32 {
    let own = if radius.is_finite() { (radius as f32 * scale).max(0.0) } else { 0.0 };
    (own + GAP + LINE).min(outer.0.min(outer.1) / 2.0).max(0.0)
}

/// The words of the flag over the outline under the pointer: what it is and its size in the page's pixels.
pub(super) fn flag_words(outline: &Outline) -> String {
    format!("{} \u{b7} {:.0}\u{d7}{:.0}", outline.label, outline.rect.width, outline.rect.height)
}

/// The `describe` lines for a script: whether the picker is on, the element under the pointer, and the outlines that are kept.
pub(super) fn describe(browser: &Browser, out: &mut String) {
    let a = &browser.annotate;
    if a.on {
        out.push_str("browser annotate: active\n");
        if let Some(hover) = &a.hover {
            out.push_str(&format!(
                "browser annotate box: {} ({:.0},{:.0} {:.0}x{:.0})\n",
                hover.label, hover.rect.x, hover.rect.y, hover.rect.width, hover.rect.height
            ));
        }
    }
    if !a.placed.is_empty() {
        let numbers: Vec<String> = a.numbers().iter().map(u32::to_string).collect();
        out.push_str(&format!("browser annotate outlines: {}\n", numbers.join(",")));
    }
}

impl Workspace {
    /// The Thread that a picked element goes to: the front Thread of this tab, the focused pane first and then the others as they stand in
    /// the tab. A pane that shows its agent's own screen is no Thread to put a chip in.
    pub(super) fn annotate_thread(&self) -> Option<(PaneId, Entity<ChatView>)> {
        let tab = self.tabs.get(self.active)?;
        let leaves = self.float.panes(tab);
        let at = leaves.iter().position(|id| *id == tab.focused).unwrap_or(0);
        (0..leaves.len()).map(|step| leaves[(at + step) % leaves.len()]).find_map(|id| {
            let held = self.panes.get(&id)?;
            if held.shows_chat() { held.chat.clone().map(|chat| (id, chat)) } else { None }
        })
    }

    /// The Thread for the next pick: the one the last pick went to while it is still a Thread of this tab, else the front one.
    fn annotate_find(&mut self) -> Option<(PaneId, Entity<ChatView>)> {
        let front = self.annotate_thread()?;
        let kept = self.browser.annotate.target.filter(|id| *id != front.0).and_then(|id| {
            let tab = self.tabs.get(self.active)?;
            if !self.float.panes(tab).contains(&id) {
                return None;
            }
            let held = self.panes.get(&id)?;
            if held.shows_chat() { held.chat.clone().map(|chat| (id, chat)) } else { None }
        });
        let found = kept.unwrap_or(front);
        self.browser.annotate.target = Some(found.0);
        Some(found)
    }

    /// The Thread whose draft holds an element that was picked in the Browser's page, for the words that are said about it (`Workspace::dictation_begins`): the one the last pick went to while it is a
    /// Thread of this tab and holds the chip of an element, and, when the page has moved on (which lets go of the pick but leaves the chips in their drafts), the first Thread of the tab that holds
    /// one, from the pane that has the keyboard on. None where no draft of the tab holds an element.
    pub(in crate::workspace) fn annotate_holder(&self, cx: &gpui_kit::App) -> Option<(PaneId, Entity<ChatView>)> {
        let tab = self.tabs.get(self.active)?;
        let leaves = self.float.panes(tab);
        let at = leaves.iter().position(|id| *id == tab.focused).unwrap_or(0);
        let last = self.browser.annotate.target.filter(|id| leaves.contains(id));
        last.into_iter().chain((0..leaves.len()).map(|step| leaves[(at + step) % leaves.len()])).find_map(|id| {
            let held = self.panes.get(&id).filter(|held| held.shows_chat())?;
            let chat = held.chat.clone()?;
            (!chat.read(cx).annotation_numbers().is_empty()).then_some((id, chat))
        })
    }

    /// What the agent of a pane is called, for the line that says a chip was added.
    fn annotate_agent_name(&self, pane: PaneId, cx: &gpui_kit::App) -> String {
        self.agents(cx).into_iter().find(|agent| agent.key.1 == pane).map(|agent| agent.name).unwrap_or_else(|| tr!("Thread").to_string())
    }

    /// The button (`"browser-annotate"`): the picker is turned on, or off when it is on. It is one of three ways of picking from the page
    /// (Inspect and Area are the others), and turning it on lets go of those.
    pub(super) fn toggle_browser_annotate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.browser.annotate.on {
            self.annotate_end(cx);
            return;
        }
        if !self.browser_page_ready() {
            self.browser_edit_address(window, cx);
            self.browser_say(tr!("Open a page first, then select an element of it").to_string(), Notice::Info, cx);
            return;
        }
        // A Thread of the tab takes the pick as a chip; a tab with none (a Browser opened by itself) still picks, and the click copies the element's words (`annotate_picked`).
        let thread = self.annotate_thread();
        if let Some((_, chat)) = &thread
            && let Err(why) = chat.read(cx).takes_annotation()
        {
            self.browser_say(why, Notice::Trouble, cx);
            return;
        }
        self.browser.inspect_mode = false;
        self.browser.inspect_hover = None;
        self.browser.pick = Pick::Off;
        self.annotate_prune(cx);
        let annotate = &mut self.browser.annotate;
        annotate.on = true;
        annotate.hover = None;
        annotate.target = thread.as_ref().map(|(pane, _)| *pane);
        annotate.about(&self.browser.at);
        let focus = self.browser.focus.clone();
        window.focus(&focus, cx);
        let (x, y) = self.browser.last_point;
        if x > 0.0 || y > 0.0 {
            self.browser_send(Cmd::AnnotateHover { x, y });
        }
        // The foot says what to do (and goes on saying it while the picker is on, `browser_status`): the page of a person's own is no picture that can show the pill of keys.
        self.browser_say(on_foot(thread.is_some()).to_string(), Notice::Info, cx);
    }

    /// The button and the picker must say the same thing: the picker is lit only while a page is there to pick from. A page that failed, went blank or was closed under a
    /// picker that was on ends it, so the button is dim and says why and no press is taken for a pick that nothing would answer. A Thread that went does not: a pick without one
    /// is copied. With every frame (`native_follow`).
    pub(super) fn annotate_follow_state(&mut self, cx: &mut Context<Self>) {
        if self.browser.annotate.on && !self.browser_page_ready() {
            self.annotate_end(cx);
        }
    }

    /// The line of the head's `...` for the picker, when the head has no room for its button (and as a second way to it where it has): the same words, the state in it (a check
    /// while it is on, grey with the reason while there is no page, which the tip of the button says too).
    pub(super) fn annotate_menu_line(&self) -> MenuLine {
        let state = stand(self.browser_page_ready(), self.browser.annotate.on);
        let usable = state != Stand::NeedsPage;
        MenuLine {
            enabled: usable,
            checked: state == Stand::On,
            why_not: (!usable).then(|| help(state, self.annotate_thread().is_some()).1),
            ..MenuLine::new(tr!(TITLE), "page-select", "", LineDo::Page(PageDo::Select)).with_icon(assets::ANNOTATE)
        }
    }

    /// The picker is turned off (Escape, the button, a pick that is not Shift-clicked): the outline under the pointer goes, what was picked stays.
    pub(super) fn annotate_end(&mut self, cx: &mut Context<Self>) {
        self.browser.annotate.end();
        self.browser.said = None;
        cx.notify();
    }

    /// Escape, while the picker is on: it ends. False when it was not on, and the key is somebody else's.
    pub(super) fn annotate_escape(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.browser.annotate.on {
            return false;
        }
        self.annotate_end(cx);
        true
    }

    /// The pointer goes down on the page while the picker is on: the point is asked of the browser, and the page is told nothing. A click that
    /// is not Shift-clicked ends the mode at once, and the answer still comes to the Thread. A press on a bar at the side of the picture
    /// (no page there) is nothing, and so is one of another button.
    pub(super) fn annotate_press(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left {
            return;
        }
        let Some((x, y)) = self.browser_point(event.position, false) else { return };
        let annotate = &mut self.browser.annotate;
        if annotate.asked >= MOST_ASKED {
            return;
        }
        annotate.asked += 1;
        annotate.hover = None;
        if !event.modifiers.shift {
            annotate.on = false;
            annotate.again = None;
        }
        self.browser_send(Cmd::AnnotateAt { x, y });
        cx.notify();
    }

    /// The pointer moves over the page while the picker is on: the browser is asked which element is under it.
    pub(super) fn annotate_moved(&mut self, x: f64, y: f64) {
        self.browser_send(Cmd::AnnotateHover { x, y });
    }

    /// The wheel turned over the page while the picker is on: the page moves under a pointer that does not, so the element under it is asked for again
    /// a moment after, when the page has moved.
    pub(super) fn annotate_wheeled(&mut self, cx: &mut Context<Self>) {
        self.browser.annotate.again = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOVER_AFTER_WHEEL).await;
            let _ = this.update(cx, |this, _| {
                let (x, y) = this.browser.last_point;
                this.browser.annotate.again = None;
                if this.browser.annotate.on && (x > 0.0 || y > 0.0) {
                    this.browser_send(Cmd::AnnotateHover { x, y });
                }
            });
        }));
    }

    /// The browser says which element is under the pointer: its outline follows, while the picker is on.
    pub(super) fn annotate_hovered(&mut self, outline: Option<Outline>, cx: &mut Context<Self>) {
        if !self.browser.annotate.on {
            return;
        }
        self.browser.annotate.hover = outline.map(|outline| outline.bounded());
        cx.notify();
    }

    /// The browser says what is at the point that was pressed: the element goes to the Thread as a chip with the next number, and keeps a numbered
    /// outline. What nobody asked for (the page changed since, which forgot the ask) is let go of.
    pub(super) fn annotate_picked(&mut self, annotation: Annotation, outline: Outline, cx: &mut Context<Self>) {
        if self.browser.annotate.asked == 0 {
            return;
        }
        self.browser.annotate.asked -= 1;
        let Some((pane, chat)) = self.annotate_find() else {
            // No Thread in this tab (a Browser opened by itself): the element's words, as an agent is told them, go to the clipboard to be pasted where they are wanted, and the foot says
            // that nothing was added to a prompt. No chip, so no number and no outline is kept.
            let alone = Annotation { n: 1, ..annotation.bounded() };
            cx.write_to_clipboard(ClipboardItem::new_string(crate::browser::annotate::block_of(&[alone])));
            self.browser_say(tr!(COPIED_ALONE).to_string(), Notice::Info, cx);
            cx.notify();
            return;
        };
        let annotation = annotation.bounded();
        match chat.update(cx, |chat, cx| chat.add_annotation(&annotation, cx)) {
            Ok(n) => {
                let annotate = &mut self.browser.annotate;
                annotate.about(&self.browser.at);
                annotate.placed.retain(|placed| placed.n != n);
                annotate.placed.push(Placed { n, outline: outline.bounded() });
                self.annotate_prune(cx);
                let said = tr_f!("Added annotation {n} to the prompt ({agent})", n = n, agent = self.annotate_agent_name(pane, cx));
                self.browser_say(said.clone(), Notice::Info, cx);
                self.say_for(pane, said, false, SAID_FOR, cx);
                self.annotate_measure_soon(cx);
            }
            Err(why) => {
                self.browser.annotate.end();
                self.browser_say(why, Notice::Trouble, cx);
            }
        }
        cx.notify();
    }

    /// The browser could not read the element that was pressed (it went from the page between the two asks, or the page would not say): the person is
    /// told, and the picker stays as it was.
    pub(super) fn annotate_missed(&mut self, text: String, cx: &mut Context<Self>) {
        self.browser.annotate.asked = self.browser.annotate.asked.saturating_sub(1);
        self.browser_say(text, Notice::Trouble, cx);
    }

    /// The outlines of chips that are no longer on the message (taken off, or the message was sent) are let go of.
    pub(super) fn annotate_prune(&mut self, cx: &gpui_kit::App) {
        let numbers = self
            .browser
            .annotate
            .target
            .and_then(|id| self.panes.get(&id))
            .and_then(|pane| pane.chat.as_ref())
            .map(|chat| chat.read(cx).annotation_numbers())
            .unwrap_or_default();
        self.browser.annotate.placed.retain(|placed| numbers.contains(&placed.n));
    }

    // ---- keeping the outlines where their elements are ----

    /// A picture came while there are outlines to keep: the page may have moved under them, so the browser is asked for their boxes again, at
    /// most as often as `MEASURE_EVERY`, and once more when it has been quiet that long.
    pub(super) fn annotate_measure_soon(&mut self, cx: &mut Context<Self>) {
        // The outlines of the person's own pages are kept where their elements are by the page itself.
        if self.native_person() {
            return;
        }
        // A chip that was taken off or sent no longer has an outline to keep, and its element is not asked for again.
        self.annotate_prune(cx);
        let annotate = &mut self.browser.annotate;
        if annotate.placed.is_empty() {
            annotate.later = None;
            return;
        }
        let waiting = annotate.measuring.is_some_and(|at| at.elapsed() < MEASURE_WAIT);
        let quiet = annotate.measured_at.is_none_or(|at| at.elapsed() >= MEASURE_EVERY);
        if quiet && !waiting {
            self.annotate_measure();
        } else if annotate.later.is_none() {
            annotate.later = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(MEASURE_EVERY).await;
                let _ = this.update(cx, |this, _| {
                    this.browser.annotate.later = None;
                    this.annotate_measure();
                });
            }));
        }
    }

    fn annotate_measure(&mut self) {
        let annotate = &mut self.browser.annotate;
        if annotate.placed.is_empty() || annotate.measuring.is_some_and(|at| at.elapsed() < MEASURE_WAIT) {
            return;
        }
        let now = Instant::now();
        annotate.measuring = Some(now);
        annotate.measured_at = Some(now);
        let nodes: Vec<i64> = annotate.placed.iter().map(|placed| placed.outline.node).collect();
        self.browser_send(Cmd::AnnotateBoxes { nodes });
    }

    /// The browser says where the boxes are now, in the order they were asked for: an element that is not on the page any more has no outline.
    pub(super) fn annotate_boxes_known(&mut self, rects: Vec<Option<Rect>>, cx: &mut Context<Self>) {
        let annotate = &mut self.browser.annotate;
        annotate.measuring = None;
        annotate.measured_at = Some(Instant::now());
        if rects.len() != annotate.placed.len() {
            // The list changed while the browser was asked: the next picture asks again.
            return;
        }
        let mut rects = rects.into_iter();
        annotate.placed.retain_mut(|placed| match rects.next().flatten() {
            Some(rect) => {
                placed.outline.rect = rect.bounded();
                true
            }
            None => false,
        });
        cx.notify();
    }

    /// The page may have come to another address (or another tab of the browser) with the picture or the state that was just taken in: the
    /// picker ends and the outlines are dropped (the chips stay on the message: they hold what was read). Else the outlines are measured again.
    /// It is the page that the picks were made on that is compared, not the one before this picture: the address field of the card writes
    /// its address into the card's state at once, before any picture of the new page comes.
    pub(super) fn annotate_followed(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.browser.annotate.page.clone() else { return };
        let at = &self.browser.at;
        let somewhere = !at.url.is_empty() && at.url != "about:blank";
        if somewhere && (at.tab, at.url.as_str()) != (page.0, page.1.as_str()) {
            self.browser.annotate.forget();
            cx.notify();
        } else {
            self.annotate_measure_soon(cx);
        }
    }

    // ---- what is drawn ----

    /// The button of the bar: the pointer in the corners of a frame, left of the card's other end buttons.
    pub(super) fn browser_annotate_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let state = stand(self.browser_page_ready(), self.browser.annotate.on);
        let (title, hint) = help(state, self.annotate_thread().is_some());
        let tip = widgets::tip(title, Some(hint), None, theme);
        let on_click = cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_browser_annotate(window, cx));
        // One button in every state, so that how it looks is the one rule of the frame's buttons: lit while the picker is on, and OFF (the quiet ink of a button that cannot be used, no
        // wash under the pointer) while there is no page. A tab with no Thread does not dim it (his A1041a): the click copies the element. The tip says why it is off, and a press still
        // puts the same words in the foot (and the keyboard in the address).
        probe::named(
            controls::icon_button("browser-annotate", assets::ANNOTATE, theme)
                .chrome()
                .selected(state == Stand::On)
                .disabled(state == Stand::NeedsPage)
                .when(state == Stand::NeedsPage, |button| button.ink(off_ink(&theme)))
                .tooltip(tip)
                .on_click(on_click),
            || "browser-annotate".to_string(),
        )
    }

    /// The pill over the top of the page that says what the keys are while the picker is on.
    pub(super) fn browser_annotate_hint(&self) -> impl IntoElement {
        let theme = self.theme;
        let part = |key: Option<&'static str>, rest: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .children(key.map(|key| div().font_weight(crate::theme::medium()).text_color(theme.text).child(key)))
                .child(div().text_color(theme.text_dim).child(rest))
        };
        let rule = || div().w(px(1.0)).h(px(12.0)).bg(theme.text_faint.opacity(0.4));
        probe::named(
            div()
                .id("browser-annotate-hint")
                .absolute()
                .top(px(10.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .px(px(12.0))
                        .py(px(6.0))
                        .shaped(Form::Control)
                        .tone(&theme, Tone::Floating)
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .text_size(px(12.0))
                        .child(part(None, tr!("Select an element")))
                        .child(rule())
                        .child(part(Some(tr!("Shift-click")), tr!("to add")))
                        .child(rule())
                        .child(part(Some(tr!("Esc")), tr!("to finish"))),
                ),
            || "browser-annotate-hint".to_string(),
        )
    }

    /// What is drawn over the picture for the picker: the outline of the element under the pointer with its flag, and a numbered outline for
    /// each element that was picked and still has its chip. In the page's place, from its top left, as the picture is.
    pub(super) fn browser_annotate_overlay(&self, cx: &gpui_kit::App) -> Option<impl IntoElement> {
        let annotate = &self.browser.annotate;
        if !annotate.on && annotate.placed.is_empty() {
            return None;
        }
        let viewport = self.browser_viewport()?;
        let (_, _, area_w, area_h) = self.browser.area.get();
        let theme = self.theme;
        // The chips that are on the message now: an outline whose chip was taken off is not drawn, though it is let go of only at the next pick.
        let held = annotate
            .target
            .and_then(|id| self.panes.get(&id))
            .and_then(|pane| pane.chat.as_ref())
            .map(|chat| chat.read(cx).annotation_numbers())
            .unwrap_or_default();
        let (_, _, fit_w, _) = stream::fit((area_w, area_h), (viewport.0 as f32, viewport.1 as f32));
        let scale = if viewport.0 == 0 { 1.0 } else { fit_w / viewport.0 as f32 };
        let mut layer = div().id("browser-annotate-layer").absolute().top_0().left_0().size_full();
        for placed in annotate.placed.iter().filter(|placed| held.contains(&placed.n)) {
            let Some(at) = panel_box(&placed.outline.rect, (area_w, area_h), viewport) else { continue };
            layer = layer.child(outline_view(("browser-annotate-outline", placed.n as usize), at, placed.outline.radius, scale, Flag::Number(placed.n), (area_w, area_h), &theme));
        }
        if annotate.on
            && let Some(hover) = &annotate.hover
            && let Some(at) = panel_box(&hover.rect, (area_w, area_h), viewport)
        {
            layer = layer.child(outline_view(("browser-annotate-hover", 0), at, hover.radius, scale, Flag::Words(flag_words(hover)), (area_w, area_h), &theme));
        }
        Some(layer)
    }
}

/// What the little flag over an outline says.
enum Flag {
    /// The number of a picked element's chip.
    Number(u32),
    /// What the element under the pointer is and how large.
    Words(String),
}

/// One outline: the element's box drawn `GAP` off it with a `LINE` of the accent, as round as the element, and the flag over its upper left
/// corner (under the corner when there is no room above it).
fn outline_view(id: (&'static str, usize), at: (f32, f32, f32, f32), radius: f64, scale: f32, flag: Flag, area: (f32, f32), theme: &Theme) -> impl IntoElement {
    let off = GAP + LINE;
    let (left, top, width, height) = (at.0 - off, at.1 - off, at.2 + 2.0 * off, at.3 + 2.0 * off);
    // A corner of the window is the corner of a form: the element's own corner, with the stand-off, is taken to the nearest of them (the outline follows the element of a page, which has no form of ours).
    let rung = outline_radius(radius, scale, (width, height));
    let round = if rung < 4.5 {
        0.0
    } else if rung < 8.0 {
        Form::Chip.corner().points()
    } else if rung < 12.0 {
        Form::Control.corner().points()
    } else {
        Form::Panel.corner().points()
    };
    // accent: transient — the outline of an element that is picked on the browser page, its line and its flag
    let accent = theme.accent;
    let flag_top = if top >= 24.0 { top - 22.0 } else { (top + height + 4.0).min((area.1 - 22.0).max(4.0)) };
    let flag_left = left.clamp(6.0, (area.0 - 120.0).max(6.0));
    let (words, name) = match flag {
        Flag::Number(n) => (SharedString::from(n.to_string()), format!("browser-annotate-number-{n}")),
        Flag::Words(words) => (SharedString::from(words), "browser-annotate-flag".to_string()),
    };
    let outline_name = if id.0 == "browser-annotate-hover" { "browser-annotate-hover".to_string() } else { format!("{}-{}", id.0, id.1) };
    div()
        .id(id)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(probe::named(
            div()
                .id(("browser-annotate-line", id.1))
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .h(px(height))
                .rounded_by(crate::design::Corner::following(round))
                .border(px(LINE))
                .border_color(accent),
            move || outline_name.clone(),
        ))
        .child(probe::named(
            div()
                .id(("browser-annotate-flag", id.1))
                .absolute()
                .left(px(flag_left))
                .top(px(flag_top))
                .max_w(px((area.0 - 12.0).max(120.0)))
                .px(px(6.0))
                .py(px(2.0))
                .shaped(Form::Chip)
                .bg(accent)
                .text_size(px(10.5))
                .font_weight(crate::theme::medium())
                .text_color(theme.on_fill)
                .truncate()
                .child(words),
            move || name.clone(),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_is_lit_while_picking_and_dim_only_for_no_page() {
        assert_eq!(stand(true, false), Stand::Ready);
        assert_eq!(stand(true, true), Stand::On);
        assert_eq!(stand(false, false), Stand::NeedsPage, "no page: that is asked first");
        assert_eq!(stand(false, true), Stand::NeedsPage, "a picker on a page that is gone is not lit (`annotate_follow_state` puts it out)");
        for thread in [true, false] {
            for state in [Stand::Ready, Stand::On, Stand::NeedsPage] {
                assert_eq!(help(state, thread).0, "Select an element");
            }
            assert_ne!(help(Stand::Ready, thread).1, help(Stand::NeedsPage, thread).1);
        }
    }

    /// NEW FACT (his A1041a): a tab with no Thread does not dim the button; the words say what a click does there (it copies) and not what it does with a Thread (it adds).
    #[test]
    fn with_no_thread_the_words_say_that_a_click_copies_and_with_one_that_it_adds() {
        assert_eq!(help(Stand::Ready, true).1, "Click an element to add it to the Thread");
        assert_eq!(help(Stand::Ready, false).1, "Click an element to copy it");
        assert_eq!(on_foot(true), "Click an element to add it to the Thread. Esc stops.");
        assert_eq!(on_foot(false), "Click an element to copy it. Esc stops.");
        assert_eq!(help(Stand::On, true).1, on_foot(true), "the tip of a lit button is what the foot says");
        assert_eq!(help(Stand::On, false).1, on_foot(false));
        assert!(COPIED_ALONE.starts_with("Copied the element"), "{COPIED_ALONE}");
    }

    #[test]
    fn an_outline_is_as_round_as_its_element_and_never_more_than_a_pill() {
        // A square element of radius 0 has the stand-off only.
        assert_eq!(outline_radius(0.0, 1.0, (100.0, 40.0)), GAP + LINE);
        // The element's own corners are scaled as the picture is, and the stand-off is added.
        assert_eq!(outline_radius(8.0, 0.5, (100.0, 40.0)), 4.0 + GAP + LINE);
        // A circle's huge radius is held to half of the smaller side.
        assert_eq!(outline_radius(9999.0, 1.0, (100.0, 40.0)), 20.0);
        assert_eq!(outline_radius(f64::NAN, 1.0, (100.0, 40.0)), GAP + LINE);
        assert_eq!(outline_radius(-5.0, 1.0, (100.0, 40.0)), GAP + LINE);
    }

    #[test]
    fn the_flag_names_the_element_and_its_size_in_the_pages_pixels() {
        let outline = Outline { label: "article#plan-team.plan-card".into(), rect: Rect { x: 10.0, y: 20.0, width: 320.4, height: 180.6 }, radius: 12.0, node: 7 };
        assert_eq!(flag_words(&outline), "article#plan-team.plan-card \u{b7} 320\u{d7}181");
    }

    #[test]
    fn a_box_of_the_page_is_drawn_inside_the_picture_and_never_smaller_than_a_dot() {
        // A page of 800 x 600 in a place of the same shape: points are pixels.
        let rect = Rect { x: 100.0, y: 50.0, width: 200.0, height: 100.0 };
        assert_eq!(panel_box(&rect, (800.0, 600.0), (800, 600)), Some((100.0, 50.0, 200.0, 100.0)));
        // A tiny element still has a box to draw.
        let dot = Rect { x: 10.0, y: 10.0, width: 1.0, height: 1.0 };
        let (_, _, w, h) = panel_box(&dot, (800.0, 600.0), (800, 600)).expect("a box");
        assert!(w >= 6.0 && h >= 6.0);
        // No page, no box; an element with no size has none.
        assert_eq!(panel_box(&rect, (800.0, 600.0), (0, 0)), None);
        assert_eq!(panel_box(&Rect::default(), (800.0, 600.0), (800, 600)), None);
    }

    #[test]
    fn a_page_that_moved_on_forgets_what_was_picked_and_one_that_stayed_does_not() {
        let at = At { tab: 1, url: "https://example.com/a".into(), title: String::new(), loading: false };
        let mut annotate = Annotating::default();
        assert_eq!(annotate.page, None, "no page is watched until there is something to lose by it");
        annotate.about(&at);
        assert_eq!(annotate.page, Some((1, "https://example.com/a".to_string())));
        annotate.on = true;
        annotate.placed.push(Placed { n: 2, outline: Outline::default() });
        annotate.asked = 1;
        annotate.target = Some(3);
        annotate.forget();
        assert!(!annotate.is_on() && annotate.placed.is_empty() && annotate.asked == 0 && annotate.target.is_none() && annotate.page.is_none());
        annotate.placed.push(Placed { n: 1, outline: Outline::default() });
        annotate.end();
        assert_eq!(annotate.numbers(), vec![1], "ending the mode keeps what was picked");
    }

    #[test]
    fn a_card_that_is_put_away_ends_the_picker_and_keeps_the_outlines_and_the_page() {
        let at = At { tab: 1, url: "https://example.com/a".into(), title: String::new(), loading: false };
        let mut annotate = Annotating::default();
        annotate.about(&at);
        annotate.on = true;
        annotate.placed.push(Placed { n: 1, outline: Outline::default() });
        annotate.asked = 2;
        annotate.measured_at = Some(Instant::now());
        annotate.suspend();
        assert!(!annotate.is_on() && annotate.asked == 0 && annotate.measured_at.is_none());
        assert_eq!(annotate.numbers(), vec![1]);
        assert_eq!(annotate.page, Some((1, "https://example.com/a".to_string())), "the page is still the one the outlines are about");
    }
}
