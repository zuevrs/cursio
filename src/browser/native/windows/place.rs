//! Where the pages stand in the window: the page card's rectangle, and what is done when it moves, hides, changes its scale or goes to another tab.
//!
//! A tab's page stands on a surface of its own in the window's composition (a `Leaf`: the surface and the web view that hangs on it). The window asks once for each frame that draws the card,
//! from the card's prepaint, and `Placing::place` answers it: the leaf of the tab in front is put in the card's rectangle, fitted to it and shown, and every other leaf is taken away and hidden.
//! A frame with no card takes them all away. Measured with two tabs on two surfaces of one window, a green page and a red one (pictures taken from outside, a screen of 125 percent): a second surface made
//! while the first page is shown leaves that page where it is; with tab 1 in front the green page is seen whole and no red, with tab 2 in front the red page and no green, back to tab 1 the green page, and
//! after the tab in front is let go of and tab 1 is brought up the green page is whole and none of the red page is left.
//!
//! HOW A PAGE IS HIDDEN. Two things hide it, and both are done; either alone hides it from the eye (measured with pictures taken from outside, see `layer`: with only the rectangle emptied, or only the
//! web view told, none of the page's pixels is left). The surface's rectangle is emptied: that takes the whole page out of the window in the very frame in which the card is gone, whatever the web
//! view is doing, and it is the one way that the layer has (its own `set_visible(false)` fails on the visuals of the window's composition, see `layer`). The web view's own `SetIsVisible(false)` is
//! asked as well, because a web view that is only clipped away goes on drawing what no one sees (a page that animates, a video) and does not know that it is hidden, while a hidden one stops and tells
//! the page so (it sees its visibility turn to hidden). The rectangle is what the eye sees at once, and does not wait for another process; the web view's own hiding is what spares the machine.
//!
//! HOW A PAGE IS SCALED. The window gives the card in points and says its scale (1.0, 1.25, 1.5 ...). The surface is put in the card's rectangle in device pixels (`layer::device_bounds`), and the
//! page is made exactly as big in pixels, at the same scale, so that its own pixels are the screen's and it is not stretched (a web view is scaled by the visuals above it unless it is told its
//! scale, and is blurred by it). The scale is the window's: the web view is told it and not left to find it from the screen, so that the surface and the page can never disagree, and a window
//! that is told a new scale (it is dragged to another screen) fits the page again in the next frame. Measured by telling a window that it is on 150, 125 and 100 percent (the display is not touched): the
//! page is 840 by 600 pixels at 60, 60, then 700 by 500 at 50, 50, then 560 by 400 at 40, 40 for a card of 560 by 400 points at 40, 40, and the page itself reports 560 by 400 at 1.5, 1.25 and 1.0 times.
//!
//! WHERE A PAGE STANDS. The page's rectangle (the web view's bounds) is put at the card's corner in the window's pixels, and not at the window's origin: the web view works out every screen point that it tells
//! the page (the page's own screen place, the screen point of a mouse event, where its context menu opens) from those bounds and from where the window stands on the screen, and with the bounds at the origin
//! they were wrong by the card's offset (measured on 125 percent with the card at 50, 50 pixels, a window whose client origin is the screen point 125, 115: the page said 100, 92 for the point 140, 132 that it
//! is at, a mouse event at 200, 148 in the page said 300, 240 for 340, 280, and its menu opened at 358, 295 for a click at 425, 350; with the bounds at the card's corner the page says 140, 132, the event says
//! 340, 280 and the menu opens at 408, 345). The web view does not read the window's place again when the window is moved: it says the old one (140, 132 where the page stood at 175, 166, after a move of
//! 44, 43 pixels) until it is told that the window moved (`Leaf::moved`, asked of the web view as `NotifyParentWindowPositionChanged`; the header names the call and says nothing of its use, what it does is
//! measured). `Placing::window_at` is given the screen point of the window's client origin before each frame: a page that stands is told the first time and whenever that point is another than the one it
//! was told, a page that does not stand is told nothing until it stands, and a window that cannot say where it is leaves the pages as they are.

use super::layer;
use super::mouse::{Card, Pointed};
use crate::browser::native::model::TabId;
use gpui_kit::{Bounds, DevicePixels, Pixels, PlatformSurfaceAttachment, px};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::core::IUnknown;

/// A card this small or smaller, in points, in either direction is no card: the page is taken away, as the Mac's is (a pane that is being dragged shut shows nothing of a page).
const LEAST: f32 = 2.0;

/// A tab's page as the placing sees it: the surface that it stands on and the web view that hangs on the surface. Each call that asks something of the web view is the one call of the
/// system's web view that does it, and a call that the web view refuses comes back as its words, which the placing writes to the log before it goes on. The mouse is the page's as well (`Pointed`): the leaf in front
/// is the one that the mouse is forwarded to (`Placing::front_card`).
pub trait Leaf: Pointed {
    /// The surface of the window's composition that the page stands on. None when the window no longer has it.
    fn surface(&self) -> Option<&dyn PlatformSurfaceAttachment>;
    /// The page stands at `left`, `top` of the window's client area (the card's corner, in device pixels) and is `width` by `height` of them, drawn at `scale` (1.25 on a screen of 125 percent).
    fn fit(&self, left: i32, top: i32, width: i32, height: i32, scale: f64) -> Result<(), String>;
    /// The window has moved on the screen: the page does not read the window's place again, and is told it.
    fn moved(&self) -> Result<(), String>;
    /// The page is shown, or hidden: a hidden page draws nothing and is told that it is not seen.
    fn show(&self, shown: bool) -> Result<(), String>;
    /// The web view is hung on `visual`, which is the surface's own: what it draws is drawn there.
    fn root(&self, visual: &IUnknown) -> Result<(), String>;
    /// The keyboard goes into the page: its own window has it from now on, and the keys of the person are the page's.
    fn focus(&self) -> Result<(), String>;
}

/// Where a page is to stand in this frame: the card in the window's device pixels, and the window's scale.
type Stand = (Bounds<DevicePixels>, f64);

/// Where a page is fitted: its corner in the window's client pixels (where the card is: the web view puts the input method's windows and the page's menus by it, see `text`), its size in pixels and the scale.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    scale: f64,
}

/// What is to be done with one leaf in this frame.
#[derive(Default)]
struct Job {
    /// The surface is put in this rectangle.
    put: Option<Bounds<DevicePixels>>,
    /// The surface is taken away.
    away: bool,
    /// The page is fitted to this place, size and scale.
    fit: Option<Fit>,
    /// The page is told that its window has moved on the screen.
    moved: bool,
    /// The page is shown (true) or hidden (false).
    show: Option<bool>,
    /// The page is hung on its surface's visual, and the window's composition is made to commit it.
    root: bool,
}

/// A leaf, and what it was last told, so that a frame that changes nothing asks the web view nothing.
struct Slot {
    tab: TabId,
    leaf: Rc<dyn Leaf>,
    /// The place, size and scale that the page was last fitted to. None before the first fit.
    fitted: Option<Fit>,
    /// The screen point of the window's client origin that the page was last told of (`Leaf::moved`). None before the first time.
    told: Option<(i32, i32)>,
    /// Whether the page was last shown or hidden. None before either.
    shown: Option<bool>,
    /// Whether the page was hung on its surface's visual. It is hung once, when it is first shown: a page that is not in front is not hung yet.
    rooted: bool,
}

impl Slot {
    fn new(tab: TabId, leaf: Rc<dyn Leaf>) -> Slot {
        Slot { tab, leaf, fitted: None, told: None, shown: None, rooted: false }
    }

    /// What is to be done so that this leaf stands as `stand` says, or nowhere. The surface of a page that stands is put in its rectangle in every frame (the window learns from the call where the
    /// card is in relation to what is drawn over it); what the web view is asked is only what changed since it was last told, and a leaf that is not shown is taken away once. `corner` is where the window stands on the
    /// screen (the screen point of its client origin), where it is known: a page that stands is told when that is another than the one that it was told, and the first time. A page that does not stand is told nothing: it
    /// is told when it stands.
    fn plan(&mut self, stand: Option<Stand>, corner: Option<(i32, i32)>) -> Job {
        let mut job = Job::default();
        match stand {
            Some((device, scale)) => {
                job.put = Some(device);
                let now = Fit { left: device.origin.x.0, top: device.origin.y.0, width: device.size.width.0, height: device.size.height.0, scale };
                if self.fitted != Some(now) {
                    self.fitted = Some(now);
                    job.fit = Some(now);
                }
                if corner.is_some() && self.told != corner {
                    self.told = corner;
                    job.moved = true;
                }
                if self.shown != Some(true) {
                    self.shown = Some(true);
                    job.show = Some(true);
                }
                if !self.rooted {
                    self.rooted = true;
                    job.root = true;
                }
            }
            None => {
                if self.shown != Some(false) {
                    self.shown = Some(false);
                    job.away = true;
                    job.show = Some(false);
                }
            }
        }
        job
    }
}

/// Writes down a call of the web view that was refused, and says whether it was taken. Nothing else is done: a page that cannot be sized is not a reason to leave the surface or the other pages alone.
fn note(what: &str, result: Result<(), String>) -> bool {
    match result {
        Ok(()) => true,
        Err(why) => {
            log::warn!("the page could not be {what}: {why}");
            false
        }
    }
}

/// Does `job` to `leaf`: the surface first, so that the page is where it is to be before it is told anything.
fn run(leaf: &dyn Leaf, job: Job) {
    if let Some(surface) = leaf.surface() {
        if let Some(device) = job.put {
            layer::put(surface, device);
        }
        if job.away {
            layer::take_away(surface);
        }
    }
    if let Some(Fit { left, top, width, height, scale }) = job.fit {
        note("fitted to the card", leaf.fit(left, top, width, height, scale));
    }
    if job.moved {
        note("told that its window has moved", leaf.moved());
    }
    if let Some(shown) = job.show {
        note(if shown { "shown" } else { "hidden" }, leaf.show(shown));
    }
    if job.root {
        hang(leaf);
    }
}

/// Hangs the page on its surface's visual, and makes the window's composition commit it (layer::commit): nothing of the page is seen until it has. A page that could not be hung is not committed.
fn hang(leaf: &dyn Leaf) {
    let Some(surface) = leaf.surface() else { return };
    let visual = surface.platform_handle().map_err(|error| error.to_string()).and_then(layer::visual_of);
    match visual {
        Ok(visual) => {
            if note("hung on its surface", leaf.root(&visual)) {
                layer::commit(surface);
            }
        }
        Err(why) => log::warn!("the page could not find its surface's visual: {why}"),
    }
}

/// Asks the leaf's surface to say when the window's composition has rebuilt it (`Placing::recreated`). The placing is held by a weak reference: the surface keeps the callback for as long as the window
/// lives, and the placing must not live for that long because of it.
fn watch(placing: &Rc<Placing>, tab: TabId, leaf: &dyn Leaf) {
    let Some(surface) = leaf.surface() else { return };
    let placing = Rc::downgrade(placing);
    let taken = layer::on_recreated(surface, move |visual| {
        if let Some(placing) = placing.upgrade() {
            placing.recreated(tab, &visual);
        }
    });
    if !taken {
        log::warn!("the surface of tab {tab} does not say when it is rebuilt");
    }
}

/// The window's scale as the web view is told it: 1.1 is 1.1 and not what a 32-bit number makes of it (1.100000023841858), because the scale of a screen is a number of whole percents.
fn exact(scale: f32) -> f64 {
    (f64::from(scale) * 1000.0).round() / 1000.0
}

/// The leaves of a window, one for each tab, and which tab is in front.
pub struct Placing {
    slots: RefCell<Vec<Slot>>,
    front: Cell<Option<TabId>>,
    /// Where the card stood in the last frame that placed the pages, in the pixels and at the scale that the mouse's points are made from: none after a frame with no card.
    card: Cell<Option<Card>>,
    /// Where the window stands on the screen (the screen point of its client origin), as the window said it before the next frame places the pages (`window_at`): none where it could not say.
    corner: Cell<Option<(i32, i32)>>,
}

impl Placing {
    /// A placing for these tabs' leaves. None is in front until `select` says which.
    pub fn new(leaves: Vec<(TabId, Rc<dyn Leaf>)>) -> Rc<Placing> {
        let placing = Rc::new(Placing { slots: RefCell::new(Vec::new()), front: Cell::new(None), card: Cell::new(None), corner: Cell::new(None) });
        for (tab, leaf) in leaves {
            placing.adopt(tab, leaf);
        }
        placing
    }

    /// A tab's leaf joins the placing: from the next frame on it is placed with the others (hidden, until its tab is in front), and it is watched for the window's composition rebuilding its surface.
    pub fn adopt(self: &Rc<Self>, tab: TabId, leaf: Rc<dyn Leaf>) {
        watch(self, tab, leaf.as_ref());
        self.slots.borrow_mut().push(Slot::new(tab, leaf));
    }

    /// The window's composition has rebuilt the tab's surface on a new graphics device, and `visual` is the surface's new visual: the page is hung on it again. Nothing is committed here: the composition sets
    /// the order of its surfaces and commits right after it has told all of them, in the same rebuild. A page that is not hung yet (not shown yet) has nothing to hang again, and is hung on the new visual when it
    /// is first shown.
    pub fn recreated(&self, tab: TabId, visual: &IUnknown) {
        let leaf = self.slots.borrow().iter().find(|slot| slot.tab == tab && slot.rooted).map(|slot| slot.leaf.clone());
        if let Some(leaf) = leaf {
            note("hung on its rebuilt surface", leaf.root(visual));
        }
    }

    /// This tab's page is the one in front from the next frame on.
    pub fn select(&self, tab: TabId) {
        self.front.set(Some(tab));
    }

    /// Where the window stands on the screen now: the screen point of its client origin, none where the window could not say. The next `place` tells the pages that stand where it is, if it is not where they were
    /// told (`text`: a page puts the input method's windows and its menus by the window's place, which it keeps from the last time that it was told and does not read again).
    pub fn window_at(&self, corner: Option<(i32, i32)>) {
        self.corner.set(corner);
    }

    /// Whether this tab is the one that was selected: its page is in front from the next frame on, or is already.
    pub fn is_front(&self, tab: TabId) -> bool {
        self.front.get() == Some(tab)
    }

    /// The leaf of the tab in front, if it is shown now: the only page that can have the keyboard (a page that is hidden or not in front has no window that hears). None while no frame has placed it, after a frame with
    /// no card, and where the tab in front has no leaf yet.
    pub fn in_front(&self) -> Option<Rc<dyn Leaf>> {
        let front = self.front.get()?;
        self.slots.borrow().iter().find(|slot| slot.tab == front && slot.shown == Some(true)).map(|slot| slot.leaf.clone())
    }

    /// The leaf in front, as `in_front` has it, and where its card stands (the corner in the window's device pixels and the window's own scale, as the last frame placed it): what the mouse is forwarded to. None
    /// where `in_front` has none, and where the last frame had no card.
    pub fn front_card(&self) -> Option<(Rc<dyn Leaf>, Card)> {
        let card = self.card.get()?;
        Some((self.in_front()?, card))
    }

    /// The tab's leaf is let go of: its page is hidden and its surface is taken away (a surface cannot be removed from the window's composition here, it is left empty), and the leaf is not placed again.
    pub fn release(&self, tab: TabId) {
        let gone = {
            let mut slots = self.slots.borrow_mut();
            slots.iter().position(|slot| slot.tab == tab).map(|at| slots.remove(at))
        };
        if let Some(mut slot) = gone {
            let job = slot.plan(None, None);
            run(slot.leaf.as_ref(), job);
        }
    }

    /// The leaf of the tab in front is put in `bounds` (the window's points) at the window's `scale`, fitted to it and shown, and the others are taken away and hidden. With no card (`None`, or one of no
    /// size) they are all taken away. Asked in every frame that draws the card, even when nothing moved.
    pub fn place(&self, scale: f32, bounds: Option<Bounds<Pixels>>) {
        let card = bounds
            .filter(|card| card.size.width > px(LEAST) && card.size.height > px(LEAST))
            .map(|card| (layer::device_bounds(card, scale), exact(scale)));
        // The mouse's points are the window's divided by the scale as the window has it (32 bits), so the scale that is kept is that one and not `exact`'s.
        self.card.set(card.map(|(device, _)| Card { left: device.origin.x.0, top: device.origin.y.0, width: device.size.width.0, height: device.size.height.0, scale }));
        let front = self.front.get();
        let corner = self.corner.get();
        // The leaves are asked outside the borrow: a web view that answers by calling into the window must not find the list locked.
        let jobs: Vec<(Rc<dyn Leaf>, Job)> = self
            .slots
            .borrow_mut()
            .iter_mut()
            .map(|slot| {
                let stand = card.filter(|_| Some(slot.tab) == front);
                (slot.leaf.clone(), slot.plan(stand, corner))
            })
            .collect();
        for (leaf, job) in jobs {
            run(leaf.as_ref(), job);
        }
    }
}

// The viewport that a page of a chosen width is given at the scales of a PC: through a refresh, a try again, another scale and a page that is made again.
#[cfg(test)]
#[path = "place_viewport_tests.rs"]
mod viewport_tests;

#[cfg(test)]
mod tests {
    use super::super::mouse::Message;
    use super::*;
    use gpui_kit::{Point, point, size};
    use std::any::Any;
    use windows::core::Interface;

    /// What the placing did, in order, by the surfaces and the pages together: one log, so that the order of a surface and a page is seen as well.
    type Log = Rc<RefCell<Vec<String>>>;

    fn lines(log: &Log) -> Vec<String> {
        log.borrow_mut().drain(..).collect()
    }

    fn rect(bounds: Bounds<DevicePixels>) -> String {
        format!("{},{} {}x{}", bounds.origin.x.0, bounds.origin.y.0, bounds.size.width.0, bounds.size.height.0)
    }

    /// What the window's composition keeps of a native surface: its rectangle. It writes every rectangle it is given in the log, and keeps the place in the log of each one that was not the rectangle it had:
    /// the window's composition asks the visual (and commits the device) only for those.
    struct Plane {
        name: &'static str,
        bounds: Cell<Bounds<DevicePixels>>,
        log: Log,
        changes: RefCell<Vec<usize>>,
        handle_is_a_visual: Cell<bool>,
        /// The visual that the surface has now.
        visual: RefCell<IUnknown>,
        callback: RefCell<Option<layer::Rebuilt>>,
    }

    impl PlatformSurfaceAttachment for Plane {
        fn set_bounds(&self, bounds: Bounds<DevicePixels>) -> gpui_kit::Result<()> {
            if bounds != self.bounds.get() {
                self.changes.borrow_mut().push(self.log.borrow().len());
            }
            self.log.borrow_mut().push(format!("{} put {}", self.name, rect(bounds)));
            self.bounds.set(bounds);
            Ok(())
        }

        fn bounds(&self) -> Bounds<DevicePixels> {
            self.bounds.get()
        }

        fn set_parent_origin(&self, _origin: Point<DevicePixels>) -> gpui_kit::Result<()> {
            Ok(())
        }

        fn set_visible(&self, _visible: bool) -> gpui_kit::Result<()> {
            Ok(())
        }

        fn platform_handle(&self) -> gpui_kit::Result<Box<dyn Any>> {
            if self.handle_is_a_visual.get() { Ok(Box::new(self.visual.borrow().clone())) } else { Ok(Box::new(0_usize)) }
        }

        fn set_compositor_recreated_callback(&self, callback: Rc<dyn Fn(Box<dyn Any>) -> gpui_kit::Result<()>>) -> gpui_kit::Result<()> {
            *self.callback.borrow_mut() = Some(callback);
            Ok(())
        }

        /// What GPUI Fast's surface does when the composition has rebuilt it: its callback is called with the surface's handle.
        fn compositor_recreated(&self, _platform_context: &dyn Any) -> gpui_kit::Result<()> {
            let callback = self.callback.borrow().clone();
            if let Some(callback) = callback {
                callback(self.platform_handle()?)?;
            }
            Ok(())
        }
    }

    impl Plane {
        fn changes(&self) -> Vec<usize> {
            self.changes.borrow().clone()
        }

        /// The composition rebuilds the surface on a new device: it has a new visual, and says so.
        fn rebuilt(&self) -> gpui_kit::Result<()> {
            *self.visual.borrow_mut() = layer::some_object();
            self.compositor_recreated(&())
        }
    }

    /// What the placing does when it hangs a page on its surface: the page is hung, and the surface's rectangle is changed (one pixel wider) and put back, so that the window's composition commits.
    fn hung(name: &str, x: i32, y: i32, width: i32, height: i32) -> Vec<String> {
        vec![format!("{name} root"), format!("{name} put {x},{y} {}x{height}", width + 1), format!("{name} put {x},{y} {width}x{height}")]
    }

    /// A tab's leaf: a surface and a page that write what they are asked in the log. The page refuses where it is told to, as a web view that is closing does.
    struct Sheet {
        name: &'static str,
        plane: Plane,
        log: Log,
        refuses: Cell<bool>,
        refuses_root: Cell<bool>,
        /// The visuals that the page was hung on, in order, as the addresses of the objects.
        hung_on: RefCell<Vec<usize>>,
    }

    impl Sheet {
        fn answer(&self) -> Result<(), String> {
            if self.refuses.get() { Err("the web view is closing".to_string()) } else { Ok(()) }
        }
    }

    impl Leaf for Sheet {
        fn surface(&self) -> Option<&dyn PlatformSurfaceAttachment> {
            Some(&self.plane)
        }

        fn fit(&self, left: i32, top: i32, width: i32, height: i32, scale: f64) -> Result<(), String> {
            self.log.borrow_mut().push(format!("{} fit {left},{top} {width}x{height} at {scale}", self.name));
            self.answer()
        }

        fn moved(&self) -> Result<(), String> {
            self.log.borrow_mut().push(format!("{} moved", self.name));
            self.answer()
        }

        fn show(&self, shown: bool) -> Result<(), String> {
            self.log.borrow_mut().push(format!("{} show {shown}", self.name));
            self.answer()
        }

        fn root(&self, visual: &IUnknown) -> Result<(), String> {
            self.log.borrow_mut().push(format!("{} root", self.name));
            self.hung_on.borrow_mut().push(visual.as_raw() as usize);
            if self.refuses_root.get() { Err("the web view is closing".to_string()) } else { Ok(()) }
        }

        fn focus(&self) -> Result<(), String> {
            self.log.borrow_mut().push(format!("{} focus", self.name));
            self.answer()
        }
    }

    impl Pointed for Sheet {
        fn mouse(&self, message: Message) -> Result<(), String> {
            self.log.borrow_mut().push(format!("{} mouse {} {:#x} {} {},{}", self.name, message.kind, message.keys, message.data, message.at.0, message.at.1));
            self.answer()
        }

        fn cursor(&self) -> u32 {
            0
        }
    }

    fn sheet(name: &'static str, log: &Log) -> Rc<Sheet> {
        let plane = Plane { name, bounds: Cell::new(Bounds::default()), log: log.clone(), changes: RefCell::new(Vec::new()), handle_is_a_visual: Cell::new(true), visual: RefCell::new(layer::some_object()), callback: RefCell::new(None) };
        Rc::new(Sheet { name, plane, log: log.clone(), refuses: Cell::new(false), refuses_root: Cell::new(false), hung_on: RefCell::new(Vec::new()) })
    }

    /// A placing of these sheets as tabs 1, 2, 3 ...
    fn placing(sheets: &[&Rc<Sheet>]) -> Rc<Placing> {
        let leaves = sheets
            .iter()
            .zip(1..)
            .map(|(sheet, tab)| {
                let sheet: Rc<Sheet> = Rc::clone(sheet);
                (tab, sheet as Rc<dyn Leaf>)
            })
            .collect();
        Placing::new(leaves)
    }

    fn card(x: f32, y: f32, width: f32, height: f32) -> Option<Bounds<Pixels>> {
        Some(Bounds { origin: point(px(x), px(y)), size: size(px(width), px(height)) })
    }

    /// The card of the pictures: 560 by 400 points, 40 from the corner.
    fn standard() -> Option<Bounds<Pixels>> {
        card(40.0, 40.0, 560.0, 400.0)
    }

    fn new_log() -> Log {
        Rc::new(RefCell::new(Vec::new()))
    }

    #[test]
    fn the_page_is_put_in_the_card_and_fitted_to_it_at_every_scale_that_a_pc_offers() {
        let scales = [(1.0_f32, 40, 40, 560, 400), (1.25, 50, 50, 700, 500), (1.5, 60, 60, 840, 600), (1.75, 70, 70, 980, 700), (2.0, 80, 80, 1120, 800), (2.5, 100, 100, 1400, 1000), (3.0, 120, 120, 1680, 1200)];
        for (scale, x, y, width, height) in scales {
            let log = new_log();
            let a = sheet("a", &log);
            let placing = placing(&[&a]);
            placing.select(1);
            placing.place(scale, standard());
            let mut want = vec![format!("a put {x},{y} {width}x{height}"), format!("a fit {x},{y} {width}x{height} at {scale}"), "a show true".to_string()];
            want.extend(hung("a", x, y, width, height));
            assert_eq!(lines(&log), want, "at {scale}");
        }
    }

    #[test]
    fn a_frame_that_changes_nothing_asks_the_page_nothing_and_the_surface_is_asked_all_the_same() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.25, standard());
        lines(&log);
        for _ in 0..3 {
            placing.place(1.25, standard());
            assert_eq!(lines(&log), ["a put 50,50 700x500"]);
        }
    }

    #[test]
    fn a_card_that_moves_or_grows_is_followed_and_the_page_is_fitted_again_where_the_card_now_stands() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        lines(&log);
        placing.place(1.0, card(100.0, 60.0, 560.0, 400.0));
        assert_eq!(lines(&log), ["a put 100,60 560x400", "a fit 100,60 560x400 at 1"], "moved, the same size: the page is told where it stands, which the input method's windows and the page's menus are put by");
        placing.place(1.0, card(100.0, 60.0, 600.0, 420.0));
        assert_eq!(lines(&log), ["a put 100,60 600x420", "a fit 100,60 600x420 at 1"]);
        placing.place(1.0, card(100.0, 60.0, 600.0, 420.0));
        assert_eq!(lines(&log), ["a put 100,60 600x420"], "a card that stays is not fitted again");
    }

    #[test]
    fn a_new_scale_fits_the_page_again_in_the_next_frame() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        lines(&log);
        placing.place(1.5, standard());
        assert_eq!(lines(&log), ["a put 60,60 840x600", "a fit 60,60 840x600 at 1.5"], "the page is told its new size and its new scale, and is not shown a second time");
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400", "a fit 40,40 560x400 at 1"]);
    }

    #[test]
    fn the_scale_of_a_screen_is_told_as_it_is_and_not_as_a_32_bit_number_makes_it() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.1, card(0.0, 0.0, 100.0, 100.0));
        assert_eq!(lines(&log)[1], "a fit 0,0 110x110 at 1.1");
    }

    #[test]
    fn a_frame_with_no_card_takes_the_surface_away_and_hides_the_page_once() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        lines(&log);
        placing.place(1.0, None);
        assert_eq!(lines(&log), ["a put 40,40 0x0", "a show false"], "emptied where it stood, and the page is told that it is hidden");
        placing.place(1.0, None);
        assert_eq!(lines(&log), Vec::<String>::new(), "nothing is asked of what is hidden already");
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400", "a show true"], "the page comes back where it was, and at the size it had, which it is not told again");
    }

    fn say(leaf: &dyn Leaf) {
        leaf.mouse(Message { kind: 512, keys: 0, data: 0, at: (1, 2) }).expect("the leaf takes it");
    }

    #[test]
    fn the_leaf_in_front_and_where_its_card_stands_are_what_the_mouse_is_forwarded_to() {
        let log = new_log();
        let (a, b) = (sheet("a", &log), sheet("b", &log));
        let placing = placing(&[&a, &b]);
        assert!(placing.front_card().is_none(), "no tab is in front before one is selected");
        placing.select(1);
        assert!(placing.front_card().is_none(), "and a leaf that no frame has placed is not shown, so the mouse has nothing to go to");
        placing.place(1.25, standard());
        lines(&log);
        let (leaf, card) = placing.front_card().expect("the leaf of tab 1 is in front");
        assert_eq!(card, Card { left: 50, top: 50, width: 700, height: 500, scale: 1.25 }, "the corner and the size of the card in the window's pixels, and the window's scale");
        say(leaf.as_ref());
        assert_eq!(lines(&log), ["a mouse 512 0x0 0 1,2"], "it is the leaf of tab 1");
        placing.select(2);
        placing.place(1.5, card_at(10.0, 20.0));
        lines(&log);
        let (leaf, card) = placing.front_card().expect("the leaf of tab 2 is in front");
        assert_eq!(card, Card { left: 15, top: 30, width: 450, height: 300, scale: 1.5 });
        say(leaf.as_ref());
        assert_eq!(lines(&log), ["b mouse 512 0x0 0 1,2"], "it is the leaf of tab 2");
    }

    fn card_at(x: f32, y: f32) -> Option<Bounds<Pixels>> {
        card(x, y, 300.0, 200.0)
    }

    #[test]
    fn a_frame_with_no_card_or_a_page_that_is_hidden_leaves_the_mouse_nothing_to_go_to() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        assert!(placing.front_card().is_some());
        placing.place(1.0, None);
        assert!(placing.front_card().is_none(), "a frame with no card");
        placing.place(1.0, card(10.0, 10.0, 1.0, 1.0));
        assert!(placing.front_card().is_none(), "a card of no size is no card");
        placing.place(1.0, standard());
        assert!(placing.front_card().is_some(), "and the card is back");
        placing.release(1);
        assert!(placing.front_card().is_none(), "a leaf that is let go of is not in front");
    }

    #[test]
    fn the_scale_that_the_mouse_is_given_is_the_windows_own_number_and_not_the_rounded_one_that_the_page_is_told() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.1, card_at(0.0, 0.0));
        let (_, card) = placing.front_card().expect("in front");
        assert_eq!(card.scale.to_bits(), 1.1_f32.to_bits(), "the points of an event were divided by this number, so they are multiplied by it");
        assert!(lines(&log).contains(&"a fit 0,0 330x220 at 1.1".to_string()), "while the page is told 1.1");
    }

    #[test]
    fn a_card_of_no_size_is_no_card() {
        for (width, height) in [(2.0, 300.0), (300.0, 2.0), (0.0, 0.0), (1.0, 1.0)] {
            let log = new_log();
            let a = sheet("a", &log);
            let placing = placing(&[&a]);
            placing.select(1);
            placing.place(1.0, card(10.0, 10.0, width, height));
            assert_eq!(lines(&log), ["a put 0,0 0x0", "a show false"], "{width} by {height}");
        }
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, card(10.0, 10.0, 2.5, 2.5));
        let mut want = vec!["a put 10,10 3x3".to_string(), "a fit 10,10 3x3 at 1".to_string(), "a show true".to_string()];
        want.extend(hung("a", 10, 10, 3, 3));
        assert_eq!(lines(&log), want, "a card a little bigger than that is a card");
    }

    #[test]
    fn each_tab_has_a_surface_of_its_own_and_only_the_tab_in_front_is_in_the_card() {
        let log = new_log();
        let (a, b) = (sheet("a", &log), sheet("b", &log));
        let placing = placing(&[&a, &b]);
        placing.select(1);
        placing.place(1.0, standard());
        let mut want = vec!["a put 40,40 560x400".to_string(), "a fit 40,40 560x400 at 1".to_string(), "a show true".to_string()];
        want.extend(hung("a", 40, 40, 560, 400));
        want.extend(["b put 0,0 0x0".to_string(), "b show false".to_string()]);
        assert_eq!(lines(&log), want);
        placing.select(2);
        placing.place(1.0, standard());
        let mut want = vec!["a put 40,40 0x0".to_string(), "a show false".to_string(), "b put 40,40 560x400".to_string(), "b fit 40,40 560x400 at 1".to_string(), "b show true".to_string()];
        want.extend(hung("b", 40, 40, 560, 400));
        assert_eq!(lines(&log), want, "the second page is hung when it is first shown, and the first is not hung again when it comes back");
        assert_eq!(a.plane.bounds(), Bounds { origin: point(DevicePixels(40), DevicePixels(40)), size: size(DevicePixels(0), DevicePixels(0)) });
        placing.select(1);
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400", "a show true", "b put 40,40 0x0", "b show false"], "back to the first, which is not fitted again");
    }

    #[test]
    fn a_leaf_that_joins_later_is_placed_as_the_others_are_and_watched_for_its_surface_being_rebuilt() {
        let log = new_log();
        let (a, b) = (sheet("a", &log), sheet("b", &log));
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        lines(&log);
        placing.adopt(2, b.clone() as Rc<dyn Leaf>);
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400", "b put 0,0 0x0", "b show false"], "the tab in front stays as it was, and the one that joined is hidden until its tab is in front");
        placing.select(2);
        placing.place(1.0, standard());
        let mut want = vec!["a put 40,40 0x0".to_string(), "a show false".to_string(), "b put 40,40 560x400".to_string(), "b fit 40,40 560x400 at 1".to_string(), "b show true".to_string()];
        want.extend(hung("b", 40, 40, 560, 400));
        assert_eq!(lines(&log), want);
        b.plane.rebuilt().expect("the composition rebuilt the surface");
        assert_eq!(lines(&log), ["b root"], "a leaf that joined later is hung on its new visual as the others are");
    }

    #[test]
    fn with_no_tab_in_front_every_page_is_hidden() {
        let log = new_log();
        let (a, b) = (sheet("a", &log), sheet("b", &log));
        let placing = placing(&[&a, &b]);
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 0,0 0x0", "a show false", "b put 0,0 0x0", "b show false"]);
        placing.select(9);
        placing.place(1.0, standard());
        assert_eq!(lines(&log), Vec::<String>::new(), "a tab that has no leaf is in front, and nothing of the others is shown");
    }

    #[test]
    fn only_the_page_of_the_tab_in_front_that_is_shown_can_be_given_the_keyboard() {
        let log = new_log();
        let (a, b) = (sheet("a", &log), sheet("b", &log));
        let placing = placing(&[&a, &b]);
        assert!(placing.in_front().is_none(), "no tab is in front yet");
        placing.select(1);
        assert!(placing.in_front().is_none(), "tab 1 is in front, but no frame has shown its page");
        placing.place(1.0, standard());
        lines(&log);
        placing.in_front().expect("tab 1 is in front and its page is shown").focus().expect("taken");
        assert_eq!(lines(&log), ["a focus"], "the leaf of the tab in front, and no other");
        placing.select(2);
        assert!(placing.in_front().is_none(), "tab 2 is in front from the next frame on: its page is not shown yet, and the first page is no longer the one in front");
        placing.place(1.0, standard());
        lines(&log);
        placing.in_front().expect("tab 2 is shown now").focus().expect("taken");
        assert_eq!(lines(&log), ["b focus"]);
        placing.place(1.0, None);
        assert!(placing.in_front().is_none(), "a frame with no card shows no page: none has a window that hears");
        placing.place(1.0, standard());
        placing.release(2);
        assert!(placing.in_front().is_none(), "the page of a tab that is let go of is gone");
        placing.select(9);
        placing.place(1.0, standard());
        assert!(placing.in_front().is_none(), "a tab that has no leaf is in front");
    }

    #[test]
    fn a_tab_that_is_let_go_of_is_hidden_and_left_empty_and_is_not_placed_again() {
        let log = new_log();
        let (a, b) = (sheet("a", &log), sheet("b", &log));
        let placing = placing(&[&a, &b]);
        placing.select(2);
        placing.place(1.0, standard());
        lines(&log);
        placing.release(2);
        assert_eq!(lines(&log), ["b put 40,40 0x0", "b show false"]);
        placing.place(1.0, standard());
        assert_eq!(lines(&log), Vec::<String>::new(), "tab 2 is gone and tab 1 is not in front");
        placing.release(2);
        assert_eq!(lines(&log), Vec::<String>::new(), "a tab that is gone is not let go of twice");
    }

    #[test]
    fn a_page_that_refuses_a_call_does_not_stop_the_next_call() {
        let log = new_log();
        let a = sheet("a", &log);
        a.refuses.set(true);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        let mut want = vec!["a put 40,40 560x400".to_string(), "a fit 40,40 560x400 at 1".to_string(), "a show true".to_string()];
        want.extend(hung("a", 40, 40, 560, 400));
        assert_eq!(lines(&log), want, "the fit was refused and the page is shown and hung all the same");
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400"], "what was refused is not asked again until something changes");
    }

    fn device(x: i32, y: i32, width: i32, height: i32) -> Bounds<DevicePixels> {
        Bounds { origin: point(DevicePixels(x), DevicePixels(y)), size: size(DevicePixels(width), DevicePixels(height)) }
    }

    #[test]
    fn a_page_is_hung_on_its_surface_and_committed_by_a_rectangle_that_changes_after_it() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        let all = lines(&log);
        let hung_at = all.iter().position(|line| line == "a root").expect("the page was hung");
        // The window's composition commits the device of a surface when the surface is given a rectangle that is not the one it has (a rectangle that is the same is not asked of the visual at
        // all), and nothing of a page that was hung on a visual is seen until that device has committed.
        assert!(a.plane.changes().iter().any(|&at| at > hung_at), "a change of the rectangle came after the page was hung: {all:?}");
        assert_eq!(a.plane.bounds(), device(40, 40, 560, 400), "the surface ends in the card, as it was");
    }

    #[test]
    fn a_page_is_hung_once_and_committed_once() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        lines(&log);
        let changes = a.plane.changes().len();
        for _ in 0..3 {
            placing.place(1.0, standard());
            assert_eq!(lines(&log), ["a put 40,40 560x400"]);
        }
        assert_eq!(a.plane.changes().len(), changes, "a frame that changes nothing is not a commit");
        // A page that is hidden and shown again is hung already.
        placing.place(1.0, None);
        placing.place(1.0, standard());
        assert!(!lines(&log).contains(&"a root".to_string()));
    }

    #[test]
    fn a_page_that_is_not_in_front_is_not_hung_until_it_comes_to_the_front() {
        let log = new_log();
        let (a, b) = (sheet("a", &log), sheet("b", &log));
        let placing = placing(&[&a, &b]);
        placing.select(1);
        placing.place(1.0, standard());
        let first = lines(&log);
        assert!(first.contains(&"a root".to_string()) && !first.contains(&"b root".to_string()), "{first:?}");
        placing.select(2);
        placing.place(1.0, standard());
        let second = lines(&log);
        assert!(second.contains(&"b root".to_string()) && !second.contains(&"a root".to_string()), "{second:?}");
    }

    #[test]
    fn a_page_that_cannot_be_hung_is_not_committed_and_is_not_asked_again() {
        let log = new_log();
        let a = sheet("a", &log);
        a.refuses_root.set(true);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400", "a fit 40,40 560x400 at 1", "a show true", "a root"], "no rectangle is changed after a root that was refused");
        assert_eq!(a.plane.changes().len(), 1, "the one change is the card itself");
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400"]);
    }

    #[test]
    fn a_surface_that_has_no_visual_is_not_hung() {
        let log = new_log();
        let a = sheet("a", &log);
        a.plane.handle_is_a_visual.set(false);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400", "a fit 40,40 560x400 at 1", "a show true"], "a handle that is not a visual is nothing to hang a page on");
    }

    fn visual_now(plane: &Plane) -> usize {
        plane.visual.borrow().as_raw() as usize
    }

    #[test]
    fn every_leaf_is_asked_to_say_when_its_surface_is_rebuilt() {
        let log = new_log();
        let (a, b) = (sheet("a", &log), sheet("b", &log));
        let _placing = placing(&[&a, &b]);
        assert!(a.plane.callback.borrow().is_some() && b.plane.callback.borrow().is_some());
    }

    #[test]
    fn a_page_is_hung_on_the_new_visual_when_its_surface_is_rebuilt_and_nothing_is_committed_by_it() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        lines(&log);
        let first = visual_now(&a.plane);
        assert_eq!(*a.hung_on.borrow(), [first], "hung on the first visual");
        a.plane.rebuilt().expect("the callback never fails the rebuild");
        let second = visual_now(&a.plane);
        assert_ne!(first, second, "the stand-in has a new visual");
        assert_eq!(*a.hung_on.borrow(), [first, second], "hung again, on the new one");
        assert_eq!(lines(&log), ["a root"], "nothing else is asked of the surface: the composition commits after it has told them all");
    }

    #[test]
    fn a_page_that_is_not_hung_yet_is_hung_on_the_new_visual_when_it_is_first_shown() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        a.plane.rebuilt().expect("the callback never fails the rebuild");
        assert!(a.hung_on.borrow().is_empty(), "a page that was never shown has nothing to hang again");
        placing.place(1.0, standard());
        assert_eq!(*a.hung_on.borrow(), [visual_now(&a.plane)]);
    }

    #[test]
    fn each_tab_is_told_of_its_own_surface_only() {
        let log = new_log();
        let (a, b) = (sheet("a", &log), sheet("b", &log));
        let placing = placing(&[&a, &b]);
        placing.select(1);
        placing.place(1.0, standard());
        placing.select(2);
        placing.place(1.0, standard());
        lines(&log);
        b.plane.rebuilt().expect("the callback never fails the rebuild");
        assert_eq!(lines(&log), ["b root"]);
        a.plane.rebuilt().expect("the callback never fails the rebuild");
        assert_eq!(lines(&log), ["a root"]);
    }

    #[test]
    fn a_rebuild_that_comes_after_the_placing_is_gone_does_nothing_and_does_not_fail() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        lines(&log);
        let weak = Rc::downgrade(&placing);
        drop(placing);
        assert!(weak.upgrade().is_none(), "the surface's callback does not keep the placing alive");
        a.plane.rebuilt().expect("the callback never fails the rebuild");
        assert_eq!(lines(&log), Vec::<String>::new());
    }

    #[test]
    fn a_handle_that_is_not_a_visual_or_a_page_that_refuses_does_not_fail_the_rebuild() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        lines(&log);
        a.plane.handle_is_a_visual.set(false);
        a.plane.rebuilt().expect("a handle that is not a visual does not fail the rebuild");
        assert_eq!(lines(&log), Vec::<String>::new());
        a.plane.handle_is_a_visual.set(true);
        a.refuses_root.set(true);
        a.plane.rebuilt().expect("a page that refuses to be hung again does not fail the rebuild");
        assert_eq!(lines(&log), ["a root"]);
    }

    #[test]
    fn a_page_that_stands_is_told_where_its_window_is_the_first_time_and_whenever_the_window_is_somewhere_else() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.window_at(Some((125, 115)));
        placing.place(1.25, standard());
        let mut want = vec!["a put 50,50 700x500".to_string(), "a fit 50,50 700x500 at 1.25".to_string(), "a moved".to_string(), "a show true".to_string()];
        want.extend(hung("a", 50, 50, 700, 500));
        assert_eq!(lines(&log), want, "the first time it stands the page is told where the window is: after it is told where it stands, and before it is shown");
        placing.place(1.25, standard());
        assert_eq!(lines(&log), ["a put 50,50 700x500"], "the window did not move: nothing is asked");
        placing.window_at(Some((169, 158)));
        placing.place(1.25, standard());
        assert_eq!(lines(&log), ["a put 50,50 700x500", "a moved"], "the window moved and the card did not: the page is told that, and is not fitted again");
        placing.place(1.25, standard());
        assert_eq!(lines(&log), ["a put 50,50 700x500"], "and it is told once");
    }

    #[test]
    fn a_window_that_cannot_say_where_it_is_tells_the_page_nothing_and_a_page_that_is_hidden_is_told_when_it_stands_again() {
        let log = new_log();
        let a = sheet("a", &log);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.place(1.0, standard());
        assert!(!lines(&log).contains(&"a moved".to_string()), "no place is known, so none is told");
        placing.window_at(Some((10, 20)));
        placing.place(1.0, None);
        assert_eq!(lines(&log), ["a put 40,40 0x0", "a show false"], "a page that is hidden is told nothing, whatever the window did");
        placing.window_at(Some((30, 40)));
        placing.place(1.0, None);
        assert_eq!(lines(&log), Vec::<String>::new());
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400", "a moved", "a show true"], "it is told where the window is when it stands again, and is not fitted again (the card is the same)");
        placing.window_at(None);
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400"], "a window that cannot say where it is leaves the page with what it was told");
    }

    #[test]
    fn each_page_is_told_where_the_window_is_when_it_first_stands_and_not_before() {
        let log = new_log();
        let (a, b) = (sheet("a", &log), sheet("b", &log));
        let placing = placing(&[&a, &b]);
        placing.select(1);
        placing.window_at(Some((1, 2)));
        placing.place(1.0, standard());
        let first = lines(&log);
        assert!(first.contains(&"a moved".to_string()) && !first.contains(&"b moved".to_string()), "{first:?}");
        placing.select(2);
        placing.place(1.0, standard());
        let second = lines(&log);
        assert!(second.contains(&"b moved".to_string()) && !second.contains(&"a moved".to_string()), "the second page is told when it comes to the front, the first is hidden and is not: {second:?}");
        placing.select(1);
        placing.place(1.0, standard());
        assert!(!lines(&log).contains(&"a moved".to_string()), "the window is where the first page was told it was");
    }

    #[test]
    fn a_page_that_refuses_to_be_told_is_not_told_again_until_the_window_moves_again() {
        let log = new_log();
        let a = sheet("a", &log);
        a.refuses.set(true);
        let placing = placing(&[&a]);
        placing.select(1);
        placing.window_at(Some((1, 2)));
        placing.place(1.0, standard());
        let mut want = vec!["a put 40,40 560x400".to_string(), "a fit 40,40 560x400 at 1".to_string(), "a moved".to_string(), "a show true".to_string()];
        want.extend(hung("a", 40, 40, 560, 400));
        assert_eq!(lines(&log), want, "the notice was refused, and the page is shown and hung all the same");
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400"], "what was refused is not asked again until something changes");
        placing.window_at(Some((3, 4)));
        placing.place(1.0, standard());
        assert_eq!(lines(&log), ["a put 40,40 560x400", "a moved"], "the window moved");
    }
}
