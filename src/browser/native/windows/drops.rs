//! What is dragged into a page, and the drop target that gets it there (row 26 of the plan for the Windows page). What is typed is `text`'s (row 25).
//!
//! WHO GETS A DRAG. A window has one drop target registered with the system (`RegisterDragDrop`), and the system gives every drag over the window to it, whatever is drawn where the pointer is: a page that is hosted in the window's composition is no window of its own, so it hears
//! of no drag by itself. The window's own target is GPUI Fast's (`WindowsDragDropHandler` in its `window.rs`: it takes files, `CF_HDROP`, and no other kind of data, and says them to the window as a file drop, which the places of the window that take files hear of). Measured, with a drag
//! of one file given to the target that the window had registered, at a point of the card: the window under that point is the main window, the window's property `OleDropTargetInterface` is that target, the drop reached the handlers of the card and the page's script logged no drag event
//! and read no file. So a drop that is over the page lands on the window and not on the page, and the page is given what is over it by a drop target of ours that stands in front (`Hook`).
//!
//! HOW. `Hook::install` takes the window's own target out (`RevokeDragDrop`) and registers ours, `wrap`, which is a COM object made by hand (the macro of the `windows` crate that makes them names a crate that Cursio does not depend on). It keeps the window's own target to give it each drag
//! that is not the page's, and gives it back when the hook is let go of, if ours is still the one registered: a window whose target was changed by another meanwhile, or that is gone, is left as it is. A window with no target of its own is left as it is, and where ours is refused the window's own is
//! registered again (an error is written to the log where that fails too). A drag is the page's where the pointer is in the page's card (`Mouse::aimed`: the pane tells the window where the card stands in every frame that places the pages; the card's corner is in it and its far edge is not) and the window's anywhere else,
//! and `Router` is all of that: one side has the drag at each step; a drag that crosses the card's edge is left by the one side and entered by the other, as if it had come in there, with the data that the system gave at its enter (the system gives it at the enter and the drop only);
//! an enter that follows an enter lets go of the drag that was not left; a drop that is on the other side of the edge than the last step was crosses first; a step with no enter before it is the window's, since no data can be given to a page; a leave with no drag in the window says nothing.
//! The page is given its steps by `Pointed::drag`, which the page in front answers (`Web`: `to_the_page`), and a page that refuses is answered with no effect and written to the log once. The shell's helper that draws the picture of what is dragged is called for the page's steps as GPUI Fast's is
//! for its own, so that the picture follows the pointer over the page too (a helper that cannot be made is none: the drag goes on with no picture).
//!
//! WHAT THE PAGE IS GIVEN (the `*` of the row: confirmed in `WebView2.h`, which names the four calls of `ICoreWebView2CompositionController3`, `DragEnter`, `DragOver`, `DragLeave` and `Drop`, each with the point as a `POINT` and the effect as a `DWORD` that is written, and says nothing else of them;
//! `LEARN_NOTES.md` has nothing of drags; what follows is measured). The point is in the page's own pixels, the card's corner being (0, 0): not the window's pixels and not the screen's. One drop of two files, with the card at 50, 50 in the window's pixels at the scale 1.25, was given
//! three ways at the card's point (the window's pixel 300, 235): as 250, 185 the page saw the css pixel 200, 148 and read both files; as the window's pixel 300, 235 it saw 240, 188 (the card's offset is added), and as the screen's point it saw nothing. The effect that the page answers in the
//! steps is the one that goes back to the system: none at the enter and the first step after it, then copy. The files that a drop gives the page are read by the page itself from the data object that the system gave (`dataTransfer.files`: the names and the sizes arrived).
//!
//! Measured through the hook, one drag of one file at a time given to the target that is registered (a real window with a real page in it, driven from one program, the card at 50, 50, the scale 1.25): a drag that comes in and goes on over the card and drops in it was the page's alone (`dragenter`, `dragover` and `drop` with the
//! file, at the css pixels of the points) and the handlers of the card saw nothing; one that came in and dropped outside the card was the window's alone (the page saw nothing, the handlers of the card saw the moves); one that came in outside and went over the card was entered by the page at the crossing and
//! dropped there (the page read the file), and one that came in over the card and went out was left by the page (`dragleave`) and the window's own target had it from the crossing; the window's own target was registered again when the hook was let go of. The same four drags given through
//! the system's marshaling, as a drag from another program is (the registered target was taken out of the process's table of interfaces by a thread of another apartment, which made its own data object of a real file and called the four methods through the proxy, pumping messages as a program that is
//! dragging does), went the same way, and the page read the file through the proxy of the data object; what that does not show is another program's own drag loop.
//!
//! WHAT IS ALSO A DRAG'S, AND WHAT IS NOT. The pane hides the page while anything is carried over the window (`has_active_drag`), and a drag of files from outside is carried over it from the first step in the window (GPUI Fast's target says it at once), which would take the page from under
//! the drag that it is to be given; so the pane asks the host (`Host::dragged_in`, the hook's `is_in`: a drag is in from its enter to its leave or drop) and keeps the page where it stands for as long as a drag from outside is in the window, since no step can say before the drag crosses the card's edge whether
//! the page is to have it (a pane or a tab that is carried is none of that, and the page stands aside for it as before). The page's own context menu and the file chooser of its file input are windows of their own, over everything (measured, with posted mouse messages: one
//! case in a process, Windows 11, runtime 157.0.4341.60, scale 1.25, a click at the page's pixel 200, 148 for the menu and on the file input for the chooser): the chooser is a modal dialog (`#32770`) of this process, owned by the window, which stands at the window's client corner (960 by 600, visible) with a
//! second one of the system's over it, and a script that was asked of the page while it was open had not answered after 3 s, so what is asked of a page waits for the chooser; the menu stands where the pointer was (`text`). Neither needs a drop target. Passkeys are the system's (the web view asks
//! for them with a window of its own), and no prompt may be asked for here: how that window stands over this one is not known.
//!
//! A DRAG OUT of the page (a link, an image or some text that the person takes from it) is not written: `WebView2.h` names `add_DragStarting` and `ICoreWebView2DragStartingEventArgs` (the data, the allowed effects, `Handled`) with no words about them, and what the web view does with a drag that the host
//! does not handle is measured only with posted mouse messages, which are no hand: the page's script saw `dragstart` and `dragend` at once (at a point that is none of the page's), and one forwarded mouse message after it was refused as `0x8007139F`.
//!
//! NOT PROVED here, which a person with a real hand shows (nothing of it is shown to the person yet): drag a file from the file manager (its own drag loop, its picture and its cursor) over the pane, slowly, in and out of the card and past its edges, and drop it on the page's drop zone and on the page's file input: the picture of the file
//! follows the pointer, the cursor says copy over a page that takes it, the page reads the file, and a drop beside the card does what it did before (the places of the window that take files); drag some text from the page to its own text field and out of the page (drag out); open the file chooser
//! and the context menu on a display with another scale and one that is not the main display; pick a passkey; at a scale other than 1.25 and on Windows 10 the points are not measured.

use super::mouse::{Card, Drag, Mouse};
use super::web::its;
use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CompositionController3;
use windows::Win32::Foundation::{E_INVALIDARG, E_NOINTERFACE, E_POINTER, HWND, POINT, POINTL, S_OK};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IDataObject};
use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_NONE, IDropTarget, IDropTarget_Vtbl, RegisterDragDrop, RevokeDragDrop};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{CLSID_DragDropHelper, IDropTargetHelper};
use windows::Win32::UI::WindowsAndMessaging::GetPropW;
use windows::core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, w};

/// Who has a drag that is in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    /// The window's own drop target (GPUI Fast's), which the places of the window that take files are told of.
    Window,
    /// The page in front.
    Page,
}

/// Where a step of a drag is: the screen point that the system said (what the window's own target is given) and the point in the page's own pixels, the card's corner being (0, 0) (what the page is given; it is
/// only worth reading where the step is the page's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Spot {
    pub screen: (i32, i32),
    pub page: (i32, i32),
}

/// What a drag is given to, and what it is told of the window: the system's own is `Live`, a test's is a stand-in that writes what it is given. `D` is the source's data object.
pub(super) trait Door<D> {
    /// The window's client pixel that the screen point is.
    fn client(&self, screen: (i32, i32)) -> (i32, i32);
    /// Where the card of the page in front stands, in the window's client pixels. None where no page stands.
    fn card(&self) -> Option<Card>;
    /// `side` is told that the drag has come to it, and says the effect that it answers with.
    fn enter(&self, side: Side, data: &D, keys: u32, spot: Spot, effect: u32) -> u32;
    /// `side` is told that the drag goes on over it.
    fn over(&self, side: Side, keys: u32, spot: Spot, effect: u32) -> u32;
    /// `side` is told that the drag has left it.
    fn leave(&self, side: Side);
    /// `side` is given what is dragged.
    fn drop_on(&self, side: Side, data: &D, keys: u32, spot: Spot, effect: u32) -> u32;
}

/// A drag that is in the window, and the side that has it.
struct Held<D> {
    data: D,
    side: Side,
}

/// Which side has the drag at each step: the page where the pointer is over its card, the window everywhere else, and a drag that crosses the card's edge is let go of by the one and taken by the other, as if it
/// had come in there. The data is kept between the steps (the system gives it at the enter and the drop only) to be handed on at a crossing.
pub(super) struct Router<D> {
    held: RefCell<Option<Held<D>>>,
}

impl<D: Clone> Router<D> {
    pub(super) fn new() -> Router<D> {
        Router { held: RefCell::new(None) }
    }

    /// Whether a drag is in the window: from its enter to its leave or its drop.
    pub(super) fn is_in(&self) -> bool {
        self.held.borrow().is_some()
    }

    /// Which side the screen point is on now, and where in the page.
    fn spot(door: &dyn Door<D>, screen: (i32, i32)) -> (Side, Spot) {
        let client = door.client(screen);
        match door.card().filter(|card| card.holds(client)) {
            Some(card) => (Side::Page, Spot { screen, page: card.local(client) }),
            None => (Side::Window, Spot { screen, page: (0, 0) }),
        }
    }

    pub(super) fn enter(&self, door: &dyn Door<D>, data: &D, keys: u32, screen: (i32, i32), effect: u32) -> u32 {
        // A drag that was never left (the system does not always say) is let go of first. Nothing is borrowed while a side is called: it may call back.
        let stale = self.held.borrow_mut().take();
        if let Some(stale) = stale {
            door.leave(stale.side);
        }
        let (side, spot) = Self::spot(door, screen);
        let answer = door.enter(side, data, keys, spot, effect);
        *self.held.borrow_mut() = Some(Held { data: data.clone(), side });
        answer
    }

    pub(super) fn over(&self, door: &dyn Door<D>, keys: u32, screen: (i32, i32), effect: u32) -> u32 {
        let held = self.held.borrow().as_ref().map(|held| (held.data.clone(), held.side));
        let (side, spot) = Self::spot(door, screen);
        let Some((data, was)) = held else {
            // No enter came, so there is no data to give a page: the window's own target is asked, as it would have been.
            return door.over(Side::Window, keys, Spot { screen, page: (0, 0) }, effect);
        };
        if side == was {
            return door.over(side, keys, spot, effect);
        }
        door.leave(was);
        let answer = door.enter(side, &data, keys, spot, effect);
        if let Some(held) = self.held.borrow_mut().as_mut() {
            held.side = side;
        }
        answer
    }

    pub(super) fn leave(&self, door: &dyn Door<D>) {
        let held = self.held.borrow_mut().take();
        if let Some(held) = held {
            door.leave(held.side);
        }
    }

    pub(super) fn drop_on(&self, door: &dyn Door<D>, data: &D, keys: u32, screen: (i32, i32), effect: u32) -> u32 {
        let held = self.held.borrow_mut().take();
        let (side, spot) = Self::spot(door, screen);
        match held {
            Some(held) if held.side == side => {}
            Some(held) => {
                // The drop is on the other side of the card's edge than the last step was.
                door.leave(held.side);
                door.enter(side, data, keys, spot, effect);
            }
            None => {
                door.enter(side, data, keys, spot, effect);
            }
        }
        door.drop_on(side, data, keys, spot, effect)
    }
}

/// What the system's four calls of a drop target come to, and whether a drag is in the window: `Live` is the system's, a test's is a stand-in that writes what it is given.
pub(super) trait Gate {
    fn enter(&self, data: &IDataObject, keys: u32, screen: (i32, i32), effect: u32) -> u32;
    fn over(&self, keys: u32, screen: (i32, i32), effect: u32) -> u32;
    fn leave(&self);
    fn drop_on(&self, data: &IDataObject, keys: u32, screen: (i32, i32), effect: u32) -> u32;
    fn is_in(&self) -> bool;
}

/// What the page in front of the window is given of a drag, as the web view's composition controller takes it: the four calls of `ICoreWebView2CompositionController3`, which exist for a host that has a drop target
/// of its own (`WebView2.h`). The point is in the page's own pixels, and the effect that comes back is what the page answers with. A web view whose runtime is older than the calls (none) refuses.
pub(super) fn to_the_page(controller: Option<&ICoreWebView2CompositionController3>, step: Drag<'_>) -> Result<u32, String> {
    let Some(controller) = controller else {
        return Err("this web view takes no drags".to_string());
    };
    let point = |at: (i32, i32)| POINT { x: at.0, y: at.1 };
    let mut effect;
    // SAFETY: calls on the controller, from the thread that made it; the data object is alive for the call, and the effect is a local that the call writes.
    match step {
        Drag::Enter { data, keys, at, effect: allowed } => {
            effect = allowed;
            unsafe { controller.DragEnter(data, keys, point(at), &mut effect) }.map_err(its("DragEnter"))?;
        }
        Drag::Over { keys, at, effect: allowed } => {
            effect = allowed;
            unsafe { controller.DragOver(keys, point(at), &mut effect) }.map_err(its("DragOver"))?;
        }
        Drag::Leave => {
            unsafe { controller.DragLeave() }.map_err(its("DragLeave"))?;
            effect = DROPEFFECT_NONE.0;
        }
        Drag::Drop { data, keys, at, effect: allowed } => {
            effect = allowed;
            unsafe { controller.Drop(data, keys, point(at), &mut effect) }.map_err(its("Drop"))?;
        }
    }
    Ok(effect)
}

/// The drop target that the system calls for a drag over the window, made by hand (a COM object cannot be made here with `#[implement]`: the macro names the crate `windows_core`, which Cursio does not depend on): a block of
/// memory whose first word points at the table of the interface's functions. It gives each call to its gate.
#[repr(C)]
struct Wrapper {
    /// Read by COM, never by this file.
    _vtable: &'static IDropTarget_Vtbl,
    count: AtomicU32,
    gate: Rc<dyn Gate>,
}

static WRAPPER: IDropTarget_Vtbl = IDropTarget_Vtbl {
    base__: IUnknown_Vtbl { QueryInterface: query, AddRef: add_ref, Release: release },
    DragEnter: drag_enter,
    DragOver: drag_over,
    DragLeave: drag_leave,
    Drop: drop_on,
};

/// A drop target that gives every call to `gate`.
fn wrap(gate: Rc<dyn Gate>) -> IDropTarget {
    let object = Box::new(Wrapper { _vtable: &WRAPPER, count: AtomicU32::new(1), gate });
    // SAFETY: the block starts with the pointer to the table of the interface, as a COM object does, and it is given with the one reference that `count` says it has; `release` frees it at the end of its last.
    unsafe { IDropTarget::from_raw(Box::into_raw(object).cast()) }
}

unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, object: *mut *mut c_void) -> HRESULT {
    if iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    // SAFETY: both pointers are the caller's, and neither is null.
    let (iid, object) = unsafe { (&*iid, &mut *object) };
    if *iid == IUnknown::IID || *iid == IDropTarget::IID {
        // SAFETY: `this` is the block that `wrap` made, which is there while a reference to it is.
        unsafe { add_ref(this) };
        *object = this;
        S_OK
    } else {
        *object = std::ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    // SAFETY: as in `query`.
    unsafe { &*this.cast::<Wrapper>() }.count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    // SAFETY: as in `query`.
    let left = unsafe { &*this.cast::<Wrapper>() }.count.fetch_sub(1, Ordering::AcqRel) - 1;
    if left == 0 {
        // SAFETY: that was the last reference, so nothing else reads the block, which `wrap` made with a `Box`.
        drop(unsafe { Box::from_raw(this.cast::<Wrapper>()) });
    }
    left
}

/// The gate of the object, as its own reference: the call is made with nothing of the object borrowed, since a gate may be called into again by what it calls.
fn gate_of(this: *mut c_void) -> Rc<dyn Gate> {
    // SAFETY: as in `query`.
    unsafe { &*this.cast::<Wrapper>() }.gate.clone()
}

unsafe extern "system" fn drag_enter(this: *mut c_void, data: *mut c_void, keys: MODIFIERKEYS_FLAGS, at: POINTL, effect: *mut DROPEFFECT) -> HRESULT {
    if effect.is_null() {
        return E_POINTER;
    }
    // SAFETY: `data` is the system's pointer to the source's object, which is alive for the call; a null one is no object.
    let Some(data) = (unsafe { IDataObject::from_raw_borrowed(&data) }) else {
        // SAFETY: `effect` is the caller's, and is not null.
        unsafe { *effect = DROPEFFECT_NONE };
        return E_INVALIDARG;
    };
    // SAFETY: as above.
    let allowed = unsafe { (*effect).0 };
    let answer = gate_of(this).enter(data, keys.0, (at.x, at.y), allowed);
    // SAFETY: as above.
    unsafe { *effect = DROPEFFECT(answer) };
    S_OK
}

unsafe extern "system" fn drag_over(this: *mut c_void, keys: MODIFIERKEYS_FLAGS, at: POINTL, effect: *mut DROPEFFECT) -> HRESULT {
    if effect.is_null() {
        return E_POINTER;
    }
    // SAFETY: `effect` is the caller's, and is not null.
    let allowed = unsafe { (*effect).0 };
    let answer = gate_of(this).over(keys.0, (at.x, at.y), allowed);
    // SAFETY: as above.
    unsafe { *effect = DROPEFFECT(answer) };
    S_OK
}

unsafe extern "system" fn drag_leave(this: *mut c_void) -> HRESULT {
    gate_of(this).leave();
    S_OK
}

unsafe extern "system" fn drop_on(this: *mut c_void, data: *mut c_void, keys: MODIFIERKEYS_FLAGS, at: POINTL, effect: *mut DROPEFFECT) -> HRESULT {
    if effect.is_null() {
        return E_POINTER;
    }
    // SAFETY: as in `drag_enter`.
    let Some(data) = (unsafe { IDataObject::from_raw_borrowed(&data) }) else {
        // SAFETY: `effect` is the caller's, and is not null.
        unsafe { *effect = DROPEFFECT_NONE };
        return E_INVALIDARG;
    };
    // SAFETY: as above.
    let allowed = unsafe { (*effect).0 };
    let answer = gate_of(this).drop_on(data, keys.0, (at.x, at.y), allowed);
    // SAFETY: as above.
    unsafe { *effect = DROPEFFECT(answer) };
    S_OK
}

/// The window's client pixel that a screen point is, as a function: the system's (`ScreenToClient`) or a test's.
type ClientOf = Box<dyn Fn((i32, i32)) -> (i32, i32)>;

/// A window's drop target and what it stands in front of: the router that gives each drag to the page or to the window's own target (`original`, GPUI Fast's), the page in front being the mouse's (`Mouse::aimed`).
struct Live {
    router: Router<IDataObject>,
    client: ClientOf,
    original: IDropTarget,
    mouse: Rc<Mouse>,
    /// The shell's helper that draws the picture of what is dragged where the drag is over a target that is not the window's own (GPUI Fast's calls its own for the places of the window), where it could be made.
    ghost: Option<IDropTargetHelper>,
    /// The window that the helper draws over, as the number that it is.
    window: isize,
    /// What the side that refused last said, written to the log once and again only when the words are others, because a refused drag is asked at every move.
    refused: RefCell<Option<String>>,
}

impl Live {
    fn new(window: isize, client: ClientOf, original: IDropTarget, mouse: Rc<Mouse>, ghost: Option<IDropTargetHelper>) -> Live {
        Live { router: Router::new(), client, original, mouse, ghost, window, refused: RefCell::new(None) }
    }

    /// What a side answered, or nothing (`DROPEFFECT_NONE`) where it refused, which is written to the log.
    fn note(&self, answer: Result<u32, String>) -> u32 {
        match answer {
            Ok(effect) => {
                *self.refused.borrow_mut() = None;
                effect
            }
            Err(why) => {
                let mut refused = self.refused.borrow_mut();
                if refused.as_ref() != Some(&why) {
                    log::warn!("a drag was refused: {why}");
                    *refused = Some(why);
                }
                DROPEFFECT_NONE.0
            }
        }
    }

    /// The page in front is given a step of the drag. None in front is a page that took nothing.
    fn to_page(&self, step: Drag<'_>) -> Result<u32, String> {
        match self.mouse.aimed() {
            Some((page, _)) => page.drag(step),
            None => Ok(DROPEFFECT_NONE.0),
        }
    }

    fn window(&self) -> HWND {
        HWND(self.window as *mut _)
    }
}

impl Door<IDataObject> for Live {
    fn client(&self, screen: (i32, i32)) -> (i32, i32) {
        (self.client)(screen)
    }

    fn card(&self) -> Option<Card> {
        self.mouse.aimed().map(|(_, card)| card)
    }

    fn enter(&self, side: Side, data: &IDataObject, keys: u32, spot: Spot, effect: u32) -> u32 {
        let screen = POINT { x: spot.screen.0, y: spot.screen.1 };
        match side {
            Side::Window => {
                let mut answer = DROPEFFECT(effect);
                // SAFETY: a call on the window's own target, from the thread that owns the window; the data object is alive for the call, and the effect is a local.
                let told = unsafe { self.original.DragEnter(data, MODIFIERKEYS_FLAGS(keys), POINTL { x: screen.x, y: screen.y }, &mut answer) };
                self.note(told.map(|()| answer.0).map_err(its("DragEnter of the window's drop target")))
            }
            Side::Page => {
                let answer = self.note(self.to_page(Drag::Enter { data, keys, at: spot.page, effect }));
                if let Some(ghost) = &self.ghost {
                    // SAFETY: a call on the shell's helper from the thread that made it; the data object is alive for the call, and the point is a local.
                    let _ = unsafe { ghost.DragEnter(self.window(), data, &screen, DROPEFFECT(answer)) };
                }
                answer
            }
        }
    }

    fn over(&self, side: Side, keys: u32, spot: Spot, effect: u32) -> u32 {
        let screen = POINT { x: spot.screen.0, y: spot.screen.1 };
        match side {
            Side::Window => {
                let mut answer = DROPEFFECT(effect);
                // SAFETY: as in `enter`.
                let told = unsafe { self.original.DragOver(MODIFIERKEYS_FLAGS(keys), POINTL { x: screen.x, y: screen.y }, &mut answer) };
                self.note(told.map(|()| answer.0).map_err(its("DragOver of the window's drop target")))
            }
            Side::Page => {
                let answer = self.note(self.to_page(Drag::Over { keys, at: spot.page, effect }));
                if let Some(ghost) = &self.ghost {
                    // SAFETY: as in `enter`.
                    let _ = unsafe { ghost.DragOver(&screen, DROPEFFECT(answer)) };
                }
                answer
            }
        }
    }

    fn leave(&self, side: Side) {
        match side {
            Side::Window => {
                // SAFETY: as in `enter`.
                let told = unsafe { self.original.DragLeave() };
                self.note(told.map(|()| 0).map_err(its("DragLeave of the window's drop target")));
            }
            Side::Page => {
                self.note(self.to_page(Drag::Leave));
                if let Some(ghost) = &self.ghost {
                    // SAFETY: as in `enter`.
                    let _ = unsafe { ghost.DragLeave() };
                }
            }
        }
    }

    fn drop_on(&self, side: Side, data: &IDataObject, keys: u32, spot: Spot, effect: u32) -> u32 {
        let screen = POINT { x: spot.screen.0, y: spot.screen.1 };
        match side {
            Side::Window => {
                let mut answer = DROPEFFECT(effect);
                // SAFETY: as in `enter`.
                let told = unsafe { self.original.Drop(data, MODIFIERKEYS_FLAGS(keys), POINTL { x: screen.x, y: screen.y }, &mut answer) };
                self.note(told.map(|()| answer.0).map_err(its("Drop of the window's drop target")))
            }
            Side::Page => {
                let answer = self.note(self.to_page(Drag::Drop { data, keys, at: spot.page, effect }));
                if let Some(ghost) = &self.ghost {
                    // SAFETY: as in `enter`.
                    let _ = unsafe { ghost.Drop(data, &screen, DROPEFFECT(answer)) };
                }
                answer
            }
        }
    }
}

impl Gate for Live {
    fn enter(&self, data: &IDataObject, keys: u32, screen: (i32, i32), effect: u32) -> u32 {
        self.router.enter(self, data, keys, screen, effect)
    }

    fn over(&self, keys: u32, screen: (i32, i32), effect: u32) -> u32 {
        self.router.over(self, keys, screen, effect)
    }

    fn leave(&self) {
        self.router.leave(self);
    }

    fn drop_on(&self, data: &IDataObject, keys: u32, screen: (i32, i32), effect: u32) -> u32 {
        self.router.drop_on(self, data, keys, screen, effect)
    }

    fn is_in(&self) -> bool {
        self.router.is_in()
    }
}

/// What the system keeps of a window's drop target: which one is registered, and the calls that change it. The system's own is `System`; a test's is a stand-in that keeps one in a variable.
pub(super) trait Registry {
    /// The drop target that is registered on the window, if there is one.
    fn registered(&self, window: isize) -> Option<IDropTarget>;
    /// The window has none registered any more.
    fn revoke(&self, window: isize) -> Result<(), String>;
    /// `target` is registered on the window, which has none.
    fn register(&self, window: isize, target: &IDropTarget) -> Result<(), String>;
}

/// The system's registry of drop targets.
struct System;

impl Registry for System {
    fn registered(&self, window: isize) -> Option<IDropTarget> {
        // SAFETY: a question of the window's own property list; a window that is not there has none.
        let raw = unsafe { GetPropW(HWND(window as *mut _), w!("OleDropTargetInterface")) };
        // SAFETY: the property holds the interface pointer that `RegisterDragDrop` was given, which the system keeps for as long as the target is registered; the clone takes a reference of its own.
        unsafe { IDropTarget::from_raw_borrowed(&raw.0) }.cloned()
    }

    fn revoke(&self, window: isize) -> Result<(), String> {
        // SAFETY: a call of the system about a window of this thread.
        unsafe { RevokeDragDrop(HWND(window as *mut _)) }.map_err(its("RevokeDragDrop"))
    }

    fn register(&self, window: isize, target: &IDropTarget) -> Result<(), String> {
        // SAFETY: as in `revoke`; the system takes a reference to the target of its own.
        unsafe { RegisterDragDrop(HWND(window as *mut _), target) }.map_err(its("RegisterDragDrop"))
    }
}

/// The drop target that stands in front of a window's own, for as long as it lives: every drag that comes over the window is its, and it gives each to the page or to the window's own target. It gives the window's own
/// target back when it is let go of, if that is still the one that is registered.
pub(super) struct Hook {
    window: isize,
    registry: Rc<dyn Registry>,
    ours: IDropTarget,
    original: IDropTarget,
    gate: Rc<dyn Gate>,
}

impl Hook {
    /// Stands in front of the drop target of `window`, which gets the drags that are not over the page in front (`mouse` says which that is). A window that has no target is left as it is, and so is one whose target
    /// cannot be taken out and put back.
    pub(super) fn install(window: isize, mouse: &Rc<Mouse>) -> Result<Hook, String> {
        let mouse = mouse.clone();
        let client = Box::new(move |screen: (i32, i32)| {
            let mut at = POINT { x: screen.0, y: screen.1 };
            // SAFETY: the call writes one `POINT` through the pointer, a local that is there for the whole call. A window that is gone fails it: the point is then far from every card.
            if unsafe { ScreenToClient(HWND(window as *mut _), &mut at) }.as_bool() { (at.x, at.y) } else { (i32::MIN, i32::MIN) }
        });
        // SAFETY: a call that makes the shell's own helper, in a thread that the toolkit has put COM on for its own drop target; where it is not made there is none, and the page's drags have no picture.
        let ghost = unsafe { CoCreateInstance::<_, IDropTargetHelper>(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }.ok();
        Hook::install_with(Rc::new(System), window, move |original| Rc::new(Live::new(window, client, original, mouse, ghost)))
    }

    fn install_with(registry: Rc<dyn Registry>, window: isize, make: impl FnOnce(IDropTarget) -> Rc<dyn Gate>) -> Result<Hook, String> {
        let Some(original) = registry.registered(window) else {
            return Err("the window has no drop target to stand in front of".to_string());
        };
        registry.revoke(window)?;
        let gate = make(original.clone());
        let ours = wrap(gate.clone());
        if let Err(why) = registry.register(window, &ours) {
            // The window's own target goes back, so that its drops go on as they were.
            if let Err(again) = registry.register(window, &original) {
                log::error!("the window's drop target could not be put back: {again}");
            }
            return Err(why);
        }
        Ok(Hook { window, registry, ours, original, gate })
    }

    /// Whether a drag from outside is in the window now.
    pub(super) fn is_in(&self) -> bool {
        self.gate.is_in()
    }
}

impl Drop for Hook {
    /// The window's own target is registered again where ours is still the one: a window that is gone, or one whose target was changed by someone else since, is left as it is.
    fn drop(&mut self) {
        let ours_still = self.registry.registered(self.window).is_some_and(|now| now.as_raw() == self.ours.as_raw());
        if !ours_still {
            return;
        }
        if let Err(why) = self.registry.revoke(self.window) {
            log::warn!("the window's drop target could not be given back: {why}");
            return;
        }
        if let Err(why) = self.registry.register(self.window, &self.original) {
            log::warn!("the window's drop target could not be given back: {why}");
        }
    }
}
#[cfg(test)]
mod tests {
    use super::super::mouse::{Message, Pointed};
    use super::super::stand_in;
    use super::*;
    use std::cell::Cell;

    /// The card of the pictures at 125 percent: at 50, 50 in the window's pixels, 700 by 500.
    const CARD: Card = Card { left: 50, top: 50, width: 700, height: 500, scale: 1.25 };

    /// The screen point of the window's client pixel (0, 0).
    const ORIGIN: (i32, i32) = (125, 115);

    /// A screen point over the card: the window's pixel 300, 235, which is the page's own 250, 185.
    const OVER: (i32, i32) = (425, 350);

    /// A screen point in the window that is not over the card: the window's pixel 10, 10.
    const BESIDE: (i32, i32) = (135, 125);

    fn client_of(screen: (i32, i32)) -> (i32, i32) {
        (screen.0 - ORIGIN.0, screen.1 - ORIGIN.1)
    }

    fn at(spot: Spot) -> String {
        format!("{},{} page {},{}", spot.screen.0, spot.screen.1, spot.page.0, spot.page.1)
    }

    /// What a drag is given to, for the router alone: it writes each step with the side that it was given to, and answers each side with the effect that it is told that side answers with. The data is a number.
    struct Seen {
        lines: RefCell<Vec<String>>,
        card: Cell<Option<Card>>,
        window_says: Cell<u32>,
        page_says: Cell<u32>,
    }

    impl Seen {
        fn new() -> Seen {
            Seen { lines: RefCell::new(Vec::new()), card: Cell::new(Some(CARD)), window_says: Cell::new(0x1), page_says: Cell::new(0x2) }
        }

        /// What was given since the last time.
        fn said(&self) -> Vec<String> {
            self.lines.borrow_mut().drain(..).collect()
        }

        fn says(&self, side: Side) -> u32 {
            match side {
                Side::Window => self.window_says.get(),
                Side::Page => self.page_says.get(),
            }
        }
    }

    impl Door<u32> for Seen {
        fn client(&self, screen: (i32, i32)) -> (i32, i32) {
            client_of(screen)
        }

        fn card(&self) -> Option<Card> {
            self.card.get()
        }

        fn enter(&self, side: Side, data: &u32, keys: u32, spot: Spot, effect: u32) -> u32 {
            self.lines.borrow_mut().push(format!("{side:?} enter {data} keys {keys:#x} at {} allowed {effect:#x}", at(spot)));
            self.says(side)
        }

        fn over(&self, side: Side, keys: u32, spot: Spot, effect: u32) -> u32 {
            self.lines.borrow_mut().push(format!("{side:?} over keys {keys:#x} at {} allowed {effect:#x}", at(spot)));
            self.says(side)
        }

        fn leave(&self, side: Side) {
            self.lines.borrow_mut().push(format!("{side:?} leave"));
        }

        fn drop_on(&self, side: Side, data: &u32, keys: u32, spot: Spot, effect: u32) -> u32 {
            self.lines.borrow_mut().push(format!("{side:?} drop {data} keys {keys:#x} at {} allowed {effect:#x}", at(spot)));
            self.says(side)
        }
    }

    #[test]
    fn a_drag_that_comes_in_over_the_card_is_the_pages_with_the_pages_own_point_and_the_window_is_told_nothing() {
        let (door, router) = (Seen::new(), Router::new());
        let answer = router.enter(&door, &7, 0x1, OVER, 0x7);
        assert_eq!(door.said(), ["Page enter 7 keys 0x1 at 425,350 page 250,185 allowed 0x7"]);
        assert_eq!(answer, 0x2, "what the page answers is what the system is told");
        assert!(router.is_in());
    }

    #[test]
    fn a_drag_that_comes_in_beside_the_card_is_the_windows_and_the_page_is_told_nothing() {
        let (door, router) = (Seen::new(), Router::new());
        let answer = router.enter(&door, &7, 0x1, BESIDE, 0x7);
        assert_eq!(door.said(), ["Window enter 7 keys 0x1 at 135,125 page 0,0 allowed 0x7"]);
        assert_eq!(answer, 0x1, "what the window answers is what the system is told");
        assert!(router.is_in());
    }

    #[test]
    fn a_drag_that_goes_on_over_the_side_that_has_it_is_told_to_that_side_only() {
        let (door, router) = (Seen::new(), Router::new());
        router.enter(&door, &7, 0x1, OVER, 0x7);
        door.said();
        assert_eq!(router.over(&door, 0x9, (429, 353), 0x3), 0x2);
        assert_eq!(door.said(), ["Page over keys 0x9 at 429,353 page 254,188 allowed 0x3"]);
        let (door, router) = (Seen::new(), Router::new());
        router.enter(&door, &7, 0x1, BESIDE, 0x7);
        door.said();
        assert_eq!(router.over(&door, 0x1, (140, 130), 0x7), 0x1);
        assert_eq!(door.said(), ["Window over keys 0x1 at 140,130 page 0,0 allowed 0x7"]);
    }

    #[test]
    fn a_drag_that_crosses_into_the_card_leaves_the_window_and_enters_the_page_with_the_same_data() {
        let (door, router) = (Seen::new(), Router::new());
        router.enter(&door, &7, 0x1, BESIDE, 0x7);
        door.said();
        let answer = router.over(&door, 0x5, OVER, 0x3);
        assert_eq!(door.said(), ["Window leave", "Page enter 7 keys 0x5 at 425,350 page 250,185 allowed 0x3"], "the data that the system gave at the enter is handed on, with the keys and the effects of this step");
        assert_eq!(answer, 0x2);
        router.over(&door, 0x5, (430, 355), 0x3);
        assert_eq!(door.said(), ["Page over keys 0x5 at 430,355 page 255,190 allowed 0x3"], "and the page has it from then on");
    }

    #[test]
    fn a_drag_that_crosses_out_of_the_card_leaves_the_page_and_enters_the_window_with_the_same_data() {
        let (door, router) = (Seen::new(), Router::new());
        router.enter(&door, &7, 0x1, OVER, 0x7);
        door.said();
        let answer = router.over(&door, 0x1, BESIDE, 0x7);
        assert_eq!(door.said(), ["Page leave", "Window enter 7 keys 0x1 at 135,125 page 0,0 allowed 0x7"]);
        assert_eq!(answer, 0x1);
        router.over(&door, 0x1, OVER, 0x7);
        assert_eq!(door.said(), ["Window leave", "Page enter 7 keys 0x1 at 425,350 page 250,185 allowed 0x7"], "and back in");
    }

    #[test]
    fn the_card_is_the_pages_from_its_corner_to_the_last_pixel_before_its_far_edge() {
        for (client, side, page) in [
            ((50, 50), Side::Page, (0, 0)),
            ((749, 549), Side::Page, (699, 499)),
            ((49, 300), Side::Window, (0, 0)),
            ((300, 49), Side::Window, (0, 0)),
            ((750, 300), Side::Window, (0, 0)),
            ((300, 550), Side::Window, (0, 0)),
        ] {
            let (door, router) = (Seen::new(), Router::new());
            let screen = (client.0 + ORIGIN.0, client.1 + ORIGIN.1);
            router.enter(&door, &1, 0, screen, 1);
            assert_eq!(door.said(), [format!("{side:?} enter 1 keys 0x0 at {},{} page {},{} allowed 0x1", screen.0, screen.1, page.0, page.1)], "the window's pixel {client:?}");
        }
    }

    #[test]
    fn where_no_card_stands_every_drag_is_the_windows_and_a_card_that_goes_in_the_middle_of_a_drag_hands_it_back() {
        let (door, router) = (Seen::new(), Router::new());
        door.card.set(None);
        router.enter(&door, &7, 0x1, OVER, 0x7);
        assert_eq!(door.said(), ["Window enter 7 keys 0x1 at 425,350 page 0,0 allowed 0x7"], "no page in front: the window's own target gets it");
        let (door, router) = (Seen::new(), Router::new());
        router.enter(&door, &7, 0x1, OVER, 0x7);
        door.said();
        door.card.set(None);
        router.over(&door, 0x1, OVER, 0x7);
        assert_eq!(door.said(), ["Page leave", "Window enter 7 keys 0x1 at 425,350 page 0,0 allowed 0x7"], "the page went from under the drag");
    }

    #[test]
    fn a_drop_is_given_to_the_side_that_has_the_drag_at_the_point_of_the_drop_and_ends_the_drag() {
        let (door, router) = (Seen::new(), Router::new());
        router.enter(&door, &7, 0x1, OVER, 0x7);
        door.said();
        assert_eq!(router.drop_on(&door, &7, 0x1, (430, 355), 0x1), 0x2);
        assert_eq!(door.said(), ["Page drop 7 keys 0x1 at 430,355 page 255,190 allowed 0x1"]);
        assert!(!router.is_in(), "nothing is in the window after a drop");
        let (door, router) = (Seen::new(), Router::new());
        router.enter(&door, &7, 0x1, BESIDE, 0x7);
        door.said();
        assert_eq!(router.drop_on(&door, &7, 0x1, (140, 130), 0x1), 0x1);
        assert_eq!(door.said(), ["Window drop 7 keys 0x1 at 140,130 page 0,0 allowed 0x1"]);
    }

    #[test]
    fn a_drop_on_the_other_side_of_the_edge_than_the_last_step_crosses_first_and_a_drop_with_no_enter_enters_first() {
        let (door, router) = (Seen::new(), Router::new());
        router.enter(&door, &7, 0x1, BESIDE, 0x7);
        door.said();
        router.drop_on(&door, &7, 0x1, OVER, 0x1);
        assert_eq!(
            door.said(),
            ["Window leave", "Page enter 7 keys 0x1 at 425,350 page 250,185 allowed 0x1", "Page drop 7 keys 0x1 at 425,350 page 250,185 allowed 0x1"],
            "the window is let go of and the page has the drag, which it is then given"
        );
        let (door, router) = (Seen::new(), Router::new());
        router.drop_on(&door, &7, 0x1, OVER, 0x1);
        assert_eq!(door.said(), ["Page enter 7 keys 0x1 at 425,350 page 250,185 allowed 0x1", "Page drop 7 keys 0x1 at 425,350 page 250,185 allowed 0x1"]);
        assert!(!router.is_in());
    }

    #[test]
    fn a_drag_that_is_left_is_left_by_the_side_that_has_it_and_ends_and_a_leave_with_no_drag_says_nothing() {
        let (door, router) = (Seen::new(), Router::new());
        router.enter(&door, &7, 0x1, OVER, 0x7);
        door.said();
        router.leave(&door);
        assert_eq!(door.said(), ["Page leave"]);
        assert!(!router.is_in());
        router.leave(&door);
        assert_eq!(door.said(), Vec::<String>::new(), "there was nothing to leave");
        router.enter(&door, &7, 0x1, BESIDE, 0x7);
        door.said();
        router.leave(&door);
        assert_eq!(door.said(), ["Window leave"]);
    }

    #[test]
    fn an_enter_that_follows_an_enter_lets_go_of_the_drag_that_was_never_left() {
        let (door, router) = (Seen::new(), Router::new());
        router.enter(&door, &7, 0x1, OVER, 0x7);
        door.said();
        router.enter(&door, &8, 0x1, BESIDE, 0x7);
        assert_eq!(door.said(), ["Page leave", "Window enter 8 keys 0x1 at 135,125 page 0,0 allowed 0x7"]);
    }

    #[test]
    fn a_step_over_with_no_enter_is_the_windows_and_holds_no_drag() {
        let (door, router) = (Seen::new(), Router::new());
        assert_eq!(router.over(&door, 0x1, OVER, 0x7), 0x1);
        assert_eq!(door.said(), ["Window over keys 0x1 at 425,350 page 0,0 allowed 0x7"], "there is no data to give a page, so the window's own target is the one that is asked");
        assert!(!router.is_in());
    }

    /// What the system's calls come to, for the object alone: it writes each with what it was given.
    #[derive(Default)]
    struct Told {
        lines: RefCell<Vec<String>>,
        answer: Cell<u32>,
        is_in: Cell<bool>,
    }

    impl Told {
        fn said(&self) -> Vec<String> {
            self.lines.borrow_mut().drain(..).collect()
        }
    }

    impl Gate for Told {
        fn enter(&self, data: &IDataObject, keys: u32, screen: (i32, i32), effect: u32) -> u32 {
            self.lines.borrow_mut().push(format!("enter {},{} keys {keys:#x} data {:p} allowed {effect:#x}", screen.0, screen.1, data.as_raw()));
            self.answer.get()
        }

        fn over(&self, keys: u32, screen: (i32, i32), effect: u32) -> u32 {
            self.lines.borrow_mut().push(format!("over {},{} keys {keys:#x} allowed {effect:#x}", screen.0, screen.1));
            self.answer.get()
        }

        fn leave(&self) {
            self.lines.borrow_mut().push("leave".to_string());
        }

        fn drop_on(&self, data: &IDataObject, keys: u32, screen: (i32, i32), effect: u32) -> u32 {
            self.lines.borrow_mut().push(format!("drop {},{} keys {keys:#x} data {:p} allowed {effect:#x}", screen.0, screen.1, data.as_raw()));
            self.answer.get()
        }

        fn is_in(&self) -> bool {
            self.is_in.get()
        }
    }

    #[test]
    fn the_drop_target_answers_for_its_interface_only_and_is_freed_with_its_last_reference() {
        let told = Rc::new(Told::default());
        let target = wrap(told.clone());
        assert_eq!(Rc::strong_count(&told), 2, "the object holds its gate");
        let other = target.cast::<IUnknown>().expect("it is a COM object");
        assert!(target.cast::<IDataObject>().is_err(), "it is a drop target and no more");
        drop(target);
        assert_eq!(Rc::strong_count(&told), 2, "a reference is still held");
        drop(other);
        assert_eq!(Rc::strong_count(&told), 1, "the last one was let go of, and the object let go of its gate");
    }

    #[test]
    fn the_four_calls_of_the_system_reach_the_gate_with_what_it_gave_and_the_effect_that_the_gate_answers_goes_back() {
        let (data, _) = stand_in::data_object();
        let told = Rc::new(Told::default());
        told.answer.set(0x1);
        let target = wrap(told.clone());
        let mut effect = DROPEFFECT(0x7);
        // SAFETY: calls on a live drop target; the data object is alive, and the points and the effects are locals.
        unsafe { target.DragEnter(&data, MODIFIERKEYS_FLAGS(0x1), POINTL { x: 425, y: 350 }, &mut effect) }.expect("the object takes it");
        assert_eq!(effect.0, 0x1, "the effect that the gate answers is the one that the system is told");
        effect = DROPEFFECT(0x7);
        // SAFETY: as above.
        unsafe { target.DragOver(MODIFIERKEYS_FLAGS(0x9), POINTL { x: 429, y: 353 }, &mut effect) }.expect("the object takes it");
        assert_eq!(effect.0, 0x1);
        // SAFETY: as above.
        unsafe { target.DragLeave() }.expect("the object takes it");
        effect = DROPEFFECT(0x3);
        // SAFETY: as above.
        unsafe { target.Drop(&data, MODIFIERKEYS_FLAGS(0x1), POINTL { x: 430, y: 355 }, &mut effect) }.expect("the object takes it");
        assert_eq!(effect.0, 0x1);
        let object = format!("{:p}", data.as_raw());
        assert_eq!(
            told.said(),
            [
                format!("enter 425,350 keys 0x1 data {object} allowed 0x7"),
                "over 429,353 keys 0x9 allowed 0x7".to_string(),
                "leave".to_string(),
                format!("drop 430,355 keys 0x1 data {object} allowed 0x3"),
            ]
        );
    }

    #[test]
    fn a_call_with_no_data_object_or_no_effect_is_refused_and_the_gate_is_told_nothing() {
        let told = Rc::new(Told::default());
        told.answer.set(0x1);
        let target = wrap(told.clone());
        let vtable = Interface::vtable(&target);
        let mut effect = DROPEFFECT(0x7);
        // SAFETY: the calls are made as the system would, with a pointer that is null where the system's would be wrong; the effect is a local.
        let refused = unsafe { (vtable.DragEnter)(target.as_raw(), std::ptr::null_mut(), MODIFIERKEYS_FLAGS(0), POINTL { x: 1, y: 1 }, &mut effect) };
        assert_eq!(refused, E_INVALIDARG);
        assert_eq!(effect, DROPEFFECT_NONE, "nothing is taken");
        effect = DROPEFFECT(0x7);
        // SAFETY: as above.
        let refused = unsafe { (vtable.Drop)(target.as_raw(), std::ptr::null_mut(), MODIFIERKEYS_FLAGS(0), POINTL { x: 1, y: 1 }, &mut effect) };
        assert_eq!(refused, E_INVALIDARG);
        assert_eq!(effect, DROPEFFECT_NONE);
        // SAFETY: as above.
        assert_eq!(unsafe { (vtable.DragOver)(target.as_raw(), MODIFIERKEYS_FLAGS(0), POINTL { x: 1, y: 1 }, std::ptr::null_mut()) }, E_POINTER);
        assert_eq!(told.said(), Vec::<String>::new());
    }

    fn controller() -> (webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CompositionController3, Rc<stand_in::Controlled>) {
        let (composition, seen) = stand_in::composition();
        (composition.cast().expect("the stand-in answers for the third version too"), seen)
    }

    #[test]
    fn a_drag_is_given_to_the_controller_step_by_step_with_the_pages_own_point_and_the_effect_that_it_answers_comes_back() {
        let (controller, seen) = controller();
        let (data, _) = stand_in::data_object();
        seen.drag_effect.store(0x1, Ordering::Relaxed);
        assert_eq!(to_the_page(Some(&controller), Drag::Enter { data: &data, keys: 0x1, at: (250, 185), effect: 0x7 }), Ok(0x1));
        assert_eq!(to_the_page(Some(&controller), Drag::Over { keys: 0x1, at: (254, 188), effect: 0x7 }), Ok(0x1));
        assert_eq!(to_the_page(Some(&controller), Drag::Leave), Ok(0), "a page that is left answers nothing");
        assert_eq!(to_the_page(Some(&controller), Drag::Drop { data: &data, keys: 0x1, at: (259, 193), effect: 0x3 }), Ok(0x1));
        let object = format!("{:p}", data.as_raw());
        let steps = seen.drags.lock().expect("the record").clone();
        assert_eq!(
            steps,
            [
                format!("enter 250,185 keys 0x1 data {object} allowed 0x7"),
                "over 254,188 keys 0x1 allowed 0x7".to_string(),
                "leave".to_string(),
                format!("drop 259,193 keys 0x1 data {object} allowed 0x3"),
            ]
        );
    }

    #[test]
    fn a_controller_that_refuses_a_step_says_so_in_words_and_a_web_view_with_no_such_calls_refuses_them_all() {
        let (controller, seen) = controller();
        let (data, _) = stand_in::data_object();
        seen.drag_refused.store(true, Ordering::Relaxed);
        for (step, call) in [
            (Drag::Enter { data: &data, keys: 0, at: (1, 1), effect: 1 }, "DragEnter"),
            (Drag::Over { keys: 0, at: (1, 1), effect: 1 }, "DragOver"),
            (Drag::Leave, "DragLeave"),
            (Drag::Drop { data: &data, keys: 0, at: (1, 1), effect: 1 }, "Drop"),
        ] {
            let why = to_the_page(Some(&controller), step).expect_err("the controller refuses");
            assert!(why.starts_with(&format!("{call}: ")), "{why}");
        }
        let why = to_the_page(None, Drag::Leave).expect_err("a web view that has no such calls");
        assert!(why.contains("no drags"), "{why}");
    }

    /// A page for the mouse to aim at, that writes the steps of the drags that it is given and answers them.
    #[derive(Default)]
    struct Page {
        steps: RefCell<Vec<String>>,
        answer: Cell<u32>,
        refuses: Cell<bool>,
    }

    impl Page {
        fn said(&self) -> Vec<String> {
            self.steps.borrow_mut().drain(..).collect()
        }
    }

    impl Pointed for Page {
        fn mouse(&self, _message: Message) -> Result<(), String> {
            Ok(())
        }

        fn cursor(&self) -> u32 {
            0
        }

        fn drag(&self, step: Drag<'_>) -> Result<u32, String> {
            let line = match step {
                Drag::Enter { data, keys, at, effect } => format!("enter {},{} keys {keys:#x} data {:p} allowed {effect:#x}", at.0, at.1, data.as_raw()),
                Drag::Over { keys, at, effect } => format!("over {},{} keys {keys:#x} allowed {effect:#x}", at.0, at.1),
                Drag::Leave => "leave".to_string(),
                Drag::Drop { data, keys, at, effect } => format!("drop {},{} keys {keys:#x} data {:p} allowed {effect:#x}", at.0, at.1, data.as_raw()),
            };
            self.steps.borrow_mut().push(line);
            if self.refuses.get() { Err("it refuses".to_string()) } else { Ok(self.answer.get()) }
        }
    }

    /// A window as the drops see it, made of stand-ins: the mouse that aims at a page, the window's own target and the live object that stands in front of it.
    struct World {
        live: Rc<Live>,
        page: Rc<Page>,
        original: Rc<stand_in::Targeted>,
        mouse: Rc<Mouse>,
    }

    fn world() -> World {
        let (events, _woken) = stand_in::listening();
        let mouse = Mouse::new(events);
        let page = Rc::new(Page::default());
        page.answer.set(0x2);
        mouse.aim(Some((page.clone() as Rc<dyn Pointed>, CARD)));
        let (original, said) = stand_in::drop_target();
        said.effect.set(0x1);
        let live = Rc::new(Live::new(0, Box::new(client_of), original, mouse.clone(), None));
        World { live, page, original: said, mouse }
    }

    #[test]
    fn a_drag_over_the_card_goes_to_the_page_in_front_with_its_own_point_and_one_beside_it_to_the_windows_own_target_with_the_screen_point() {
        let world = world();
        let live = world.live.as_ref();
        let (data, _) = stand_in::data_object();
        let object = format!("{:p}", data.as_raw());
        assert_eq!(Gate::enter(live, &data, 0x1, OVER, 0x7), 0x2);
        assert_eq!(world.page.said(), [format!("enter 250,185 keys 0x1 data {object} allowed 0x7")]);
        assert!(world.original.calls.borrow().is_empty(), "the window's own target is told nothing of a drag that is the page's");
        assert_eq!(Gate::over(live, 0x1, BESIDE, 0x7), 0x1, "the drag goes out of the card: the window's own target answers now");
        assert_eq!(world.page.said(), ["leave"]);
        assert_eq!(world.original.calls.take(), [format!("enter 135,125 keys 0x1 data {object} allowed 0x7")], "the window's own target is given the screen point, as the system gave it");
        assert_eq!(Gate::drop_on(live, &data, 0x1, (140, 130), 0x7), 0x1);
        assert_eq!(world.original.calls.take(), [format!("drop 140,130 keys 0x1 data {object} allowed 0x7")]);
        assert!(!Gate::is_in(live));
    }

    #[test]
    fn a_page_that_refuses_a_drag_is_answered_with_no_effect_and_the_words_are_kept_until_it_takes_one() {
        let world = world();
        let live = world.live.as_ref();
        let (data, _) = stand_in::data_object();
        world.page.refuses.set(true);
        assert_eq!(Gate::enter(live, &data, 0x1, OVER, 0x7), 0, "a page that refuses takes nothing");
        assert_eq!(world.live.refused.borrow().as_deref(), Some("it refuses"));
        assert_eq!(Gate::over(live, 0x1, OVER, 0x7), 0);
        assert_eq!(world.live.refused.borrow().as_deref(), Some("it refuses"), "the same words are kept, so that they are written once");
        world.page.refuses.set(false);
        assert_eq!(Gate::over(live, 0x1, OVER, 0x7), 0x2);
        assert_eq!(world.live.refused.borrow().as_deref(), None, "a page that takes it again is not held to what it refused");
    }

    #[test]
    fn with_no_page_in_front_every_drag_is_the_windows_own_targets() {
        let world = world();
        world.mouse.aim(None);
        let (data, _) = stand_in::data_object();
        assert_eq!(Gate::enter(world.live.as_ref(), &data, 0x1, OVER, 0x7), 0x1);
        assert_eq!(world.original.calls.take().len(), 1);
        assert_eq!(world.page.said(), Vec::<String>::new());
    }

    /// What the system keeps of a window's drop target, for the hook alone: one in a variable, and what it was asked to do.
    struct Fake {
        current: RefCell<Option<IDropTarget>>,
        said: RefCell<Vec<String>>,
        refuse_registers: Cell<u32>,
    }

    impl Fake {
        fn holding(target: Option<&IDropTarget>) -> Rc<Fake> {
            Rc::new(Fake { current: RefCell::new(target.cloned()), said: RefCell::new(Vec::new()), refuse_registers: Cell::new(0) })
        }

        fn now(&self) -> Option<IDropTarget> {
            self.current.borrow().clone()
        }
    }

    impl Registry for Fake {
        fn registered(&self, _window: isize) -> Option<IDropTarget> {
            self.now()
        }

        fn revoke(&self, _window: isize) -> Result<(), String> {
            self.said.borrow_mut().push("revoke".to_string());
            *self.current.borrow_mut() = None;
            Ok(())
        }

        fn register(&self, _window: isize, target: &IDropTarget) -> Result<(), String> {
            if self.refuse_registers.get() > 0 {
                self.refuse_registers.set(self.refuse_registers.get() - 1);
                self.said.borrow_mut().push("register refused".to_string());
                return Err("RegisterDragDrop: refused".to_string());
            }
            if self.current.borrow().is_some() {
                self.said.borrow_mut().push("register on a window that has one".to_string());
                return Err("RegisterDragDrop: already registered".to_string());
            }
            self.said.borrow_mut().push("register".to_string());
            *self.current.borrow_mut() = Some(target.clone());
            Ok(())
        }
    }

    /// A window with a drop target of its own and a hook in front of it, made of stand-ins.
    struct Stage {
        hook: Hook,
        fake: Rc<Fake>,
        page: Rc<Page>,
        original: IDropTarget,
        said: Rc<stand_in::Targeted>,
    }

    fn staged() -> Stage {
        let (events, _woken) = stand_in::listening();
        let mouse = Mouse::new(events);
        let page = Rc::new(Page::default());
        page.answer.set(0x2);
        mouse.aim(Some((page.clone() as Rc<dyn Pointed>, CARD)));
        let (original, said) = stand_in::drop_target();
        said.effect.set(0x1);
        let fake = Fake::holding(Some(&original));
        let hook = Hook::install_with(fake.clone(), 7, move |own| Rc::new(Live::new(7, Box::new(client_of), own, mouse, None))).expect("a window that has a target");
        fake.said.borrow_mut().clear();
        Stage { hook, fake, page, original, said }
    }

    #[test]
    fn the_hook_stands_in_front_of_the_windows_own_target_and_each_drag_goes_to_the_page_or_to_the_windows_own_target() {
        let stage = staged();
        let registered = stage.fake.now().expect("a target is registered");
        assert_ne!(registered.as_raw(), stage.original.as_raw(), "it is ours that is registered now, and not the window's own");
        let (data, _) = stand_in::data_object();
        let mut effect = DROPEFFECT(0x7);
        // SAFETY: calls on a live drop target; the data object is alive, and the points and the effects are locals.
        unsafe { registered.DragEnter(&data, MODIFIERKEYS_FLAGS(0x1), POINTL { x: OVER.0, y: OVER.1 }, &mut effect) }.expect("taken");
        assert_eq!(effect.0, 0x2, "the page answers");
        assert_eq!(stage.page.said().len(), 1);
        assert!(stage.said.calls.borrow().is_empty());
        assert!(stage.hook.is_in());
        effect = DROPEFFECT(0x7);
        // SAFETY: as above.
        unsafe { registered.DragOver(MODIFIERKEYS_FLAGS(0x1), POINTL { x: BESIDE.0, y: BESIDE.1 }, &mut effect) }.expect("taken");
        assert_eq!(effect.0, 0x1, "the window's own target answers now");
        assert_eq!(stage.page.said(), ["leave"]);
        assert_eq!(stage.said.calls.borrow().len(), 1, "the window's own target was told of the drag as an enter");
        // SAFETY: as above.
        unsafe { registered.DragLeave() }.expect("taken");
        assert_eq!(stage.said.calls.borrow().last().map(String::as_str), Some("leave"));
        assert!(!stage.hook.is_in(), "the drag is over");
    }

    #[test]
    fn a_window_with_no_drop_target_of_its_own_is_left_alone() {
        let fake = Fake::holding(None);
        let (events, _woken) = stand_in::listening();
        let mouse = Mouse::new(events);
        let made = Hook::install_with(fake.clone(), 7, move |own| Rc::new(Live::new(7, Box::new(client_of), own, mouse, None)));
        assert!(made.is_err());
        assert!(fake.said.borrow().is_empty(), "nothing was revoked or registered");
        assert!(fake.now().is_none());
    }

    #[test]
    fn a_target_that_cannot_be_registered_after_the_windows_own_was_taken_out_is_put_back() {
        let (original, _said) = stand_in::drop_target();
        let fake = Fake::holding(Some(&original));
        fake.refuse_registers.set(1);
        let (events, _woken) = stand_in::listening();
        let mouse = Mouse::new(events);
        let why = Hook::install_with(fake.clone(), 7, move |own| Rc::new(Live::new(7, Box::new(client_of), own, mouse, None))).err().expect("the registration is refused");
        assert_eq!(why, "RegisterDragDrop: refused");
        assert_eq!(*fake.said.borrow(), ["revoke", "register refused", "register"], "the window's own target is registered again");
        assert_eq!(fake.now().map(|now| now.as_raw()), Some(original.as_raw()));
    }

    #[test]
    fn the_hook_gives_the_windows_own_target_back_when_it_ends_where_it_is_still_the_one_registered_and_leaves_any_other_alone() {
        let stage = staged();
        let (fake, original) = (stage.fake.clone(), stage.original.clone());
        drop(stage.hook);
        assert_eq!(*fake.said.borrow(), ["revoke", "register"]);
        assert_eq!(fake.now().map(|now| now.as_raw()), Some(original.as_raw()), "the window's own target is the registered one again");
        // Another target registered meanwhile is not ours to take out.
        let stage = staged();
        let (other, _said) = stand_in::drop_target();
        *stage.fake.current.borrow_mut() = Some(other.clone());
        let fake = stage.fake.clone();
        drop(stage.hook);
        assert!(fake.said.borrow().is_empty(), "nothing was done");
        assert_eq!(fake.now().map(|now| now.as_raw()), Some(other.as_raw()));
        // A window that has none (it is gone) has nothing to be given back to.
        let stage = staged();
        *stage.fake.current.borrow_mut() = None;
        let fake = stage.fake.clone();
        drop(stage.hook);
        assert!(fake.said.borrow().is_empty());
    }
}