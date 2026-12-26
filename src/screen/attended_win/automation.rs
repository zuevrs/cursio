//! Resolve patterns inside one HWND. COM interfaces live only in the calling apartment.
//! No fallback to a global focus, cursor, or input queue.

use super::backend::{Ancestor, Backend, Do, DoError, Element, Found, Hwnd, Patterns, Rect, Snapshot, TreeError};
use super::system::System;
use crate::screen::tree::{MOST_TREE_DEPTH, MOST_TREE_ELEMENTS};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Ole::{
    SafeArrayDestroy, SafeArrayGetDim, SafeArrayGetElement, SafeArrayGetElemsize, SafeArrayGetLBound, SafeArrayGetUBound, SafeArrayGetVartype,
};
#[allow(non_upper_case_globals)]
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetWindowThreadProcessId};

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: exactly balances the successful initialization on this thread.
        unsafe { CoUninitialize() };
    }
}

fn apartment() -> Result<Apartment, TreeError> {
    use windows::Win32::System::Com::COINIT_APARTMENTTHREADED;
    // SAFETY: a desktop callback may already be in the GUI STA. Join that apartment if MTA cannot be entered.
    // Balance exactly one successful initialization, including S_FALSE. Never move a proxy between threads.
    unsafe {
        let first = CoInitializeEx(None, COINIT_MULTITHREADED);
        if first == windows::Win32::Foundation::RPC_E_CHANGED_MODE {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().map_err(|_| TreeError::Denied)?;
        } else {
            first.ok().map_err(|_| TreeError::Denied)?;
        }
    }
    Ok(Apartment)
}

fn runtime(node: &IUIAutomationElement) -> Option<Vec<i32>> {
    // SAFETY: GetRuntimeId transfers a SAFEARRAY of LONGs to the caller. Check its
    // dimension and stride and copy only valid indices before destroying it once.
    unsafe {
        let array = node.GetRuntimeId().ok()?;
        if array.is_null() {
            return None;
        }
        let result = (|| {
            if SafeArrayGetDim(array) != 1 || SafeArrayGetElemsize(array) != 4
                || SafeArrayGetVartype(array).ok()? != windows::Win32::System::Variant::VT_I4 {
                return None;
            }
            let start = SafeArrayGetLBound(array, 1).ok()?;
            let end = SafeArrayGetUBound(array, 1).ok()?;
            if !(0..64).contains(&end.checked_sub(start)?) {
                return None;
            }
            (start..=end).map(|index| {
                let mut value = 0_i32;
                SafeArrayGetElement(array, &index, (&raw mut value).cast()).ok()?;
                Some(value)
            }).collect()
        })();
        let _ = SafeArrayDestroy(array);
        result
    }
}

struct Walk {
    owner: HWND,
    pid: u32,
    walker: IUIAutomationTreeWalker,
    left: usize,
    wanted: Option<Vec<i32>>,
    selected: Option<IUIAutomationElement>,
}

impl Walk {
    fn owns(&self, node: &IUIAutomationElement, root: bool) -> bool {
        // SAFETY: live UIA proxy and a stack PID output. Never follow a foreign native child.
        unsafe {
            if node.CurrentProcessId().ok().and_then(|id| u32::try_from(id).ok()) != Some(self.pid) {
                return false;
            }
            let Ok(handle) = node.CurrentNativeWindowHandle() else { return false };
            if handle.0.is_null() {
                return !root;
            }
            let mut pid = 0;
            (!root || handle == self.owner) && GetAncestor(handle, GA_ROOT) == self.owner
                && GetWindowThreadProcessId(handle, Some(&mut pid)) != 0 && pid == self.pid
        }
    }

    /// Re-read the selected proxy's control-view path after pattern resolution.
    fn attached(&mut self, node: &IUIAutomationElement, target: &Found) -> bool {
        let mut current = node.clone();
        for expected in target.ancestors.iter().rev() {
            // SAFETY: this walker and every parent remain in the dispatch apartment.
            let Ok(parent) = (unsafe { self.walker.GetParentElement(&current) }) else { return false };
            self.left = 1;
            let Ok(Some(item)) = self.visit(&parent, 0, false) else { return false };
            if Ancestor::from(&item) != *expected {
                return false;
            }
            current = parent;
        }
        self.owns(&current, true)
    }

    #[allow(non_upper_case_globals)]
    fn visit(&mut self, node: &IUIAutomationElement, depth: usize, root: bool) -> Result<Option<Element>, TreeError> {
        self.left = self.left.checked_sub(1).ok_or(TreeError::Denied)?;
        if super::HALTS.waiting() {
            return Err(TreeError::Denied);
        }
        if !self.owns(node, root) {
            return Ok(None);
        }
        // SAFETY: all property reads use the same live proxy. UIA reports physical edges.
        unsafe {
            let password = node.CurrentIsPassword().map_err(|_| TreeError::Denied)?.as_bool();
            if password {
                return Ok(None);
            }
            let runtime_id = runtime(node).ok_or(TreeError::Denied)?;
            let rect = node.CurrentBoundingRectangle().ok().and_then(|r| {
                Some(Rect::new(r.left, r.top, r.right.checked_sub(r.left)?, r.bottom.checked_sub(r.top)?))
            });
            let role = match node.CurrentControlType().map_err(|_| TreeError::Denied)? {
                UIA_ButtonControlTypeId => "Button",
                UIA_EditControlTypeId => "Edit",
                UIA_MenuItemControlTypeId => "MenuItem",
                UIA_WindowControlTypeId => "Window",
                UIA_HyperlinkControlTypeId => "Hyperlink",
                UIA_TextControlTypeId => "Text",
                UIA_CheckBoxControlTypeId => "CheckBox",
                UIA_ListItemControlTypeId => "ListItem",
                _ => "Control",
            };
            let mut item = Element {
                runtime_id, role: role.into(), pid: self.pid, window: self.owner.0 as u64,
                name: node.CurrentName().map_err(|_| TreeError::Denied)?.to_string(),
                automation_id: node.CurrentAutomationId().map_err(|_| TreeError::Denied)?.to_string(),
                enabled: node.CurrentIsEnabled().is_ok_and(|v| v.as_bool()),
                offscreen: node.CurrentIsOffscreen().map_or(true, |v| v.as_bool()),
                focused: node.CurrentHasKeyboardFocus().map_err(|_| TreeError::Denied)?.as_bool(),
                focusable: node.CurrentIsKeyboardFocusable().is_ok_and(|v| v.as_bool()),
                rect,
                patterns: Patterns { invoke: node.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).is_ok(), ..Default::default() },
                ..Default::default()
            };
            if self.wanted.as_ref() == Some(&item.runtime_id) && self.selected.replace(node.clone()).is_some() {
                return Err(TreeError::Denied);
            }
            if depth > 0 && self.left > 0 {
                let mut child = self.walker.GetFirstChildElement(node);
                while let Ok(next) = child {
                    if self.left == 0 {
                        item.cut = 1;
                        break;
                    }
                    if let Some(owned) = self.visit(&next, depth - 1, false)? {
                        item.children.push(owned);
                    }
                    child = self.walker.GetNextSiblingElement(&next);
                }
            }
            Ok(Some(item))
        }
    }
}

/// Keep the apartment alive until the selected proxy and any pattern have been released.
fn walk(hwnd: Hwnd, owner_pid: u32, depth: usize, count: usize, wanted: Option<&[i32]>) -> Result<(Snapshot, Walk), TreeError> {
    let facts = System.window(hwnd).ok_or(TreeError::Gone)?;
    if facts.pid != owner_pid || facts.root != hwnd {
        return Err(TreeError::Gone);
    }
    let super::backend::Process::Alive(process) = System.process(facts.pid) else { return Err(TreeError::Denied) };
    let identity = super::identity::Identity::of(&facts, &process);
    super::ops::vouched(&System, &identity, Some(&facts.class), wanted.is_some()).map_err(|_| TreeError::Denied)?;
    let owner = HWND(usize::try_from(hwnd).map_err(|_| TreeError::Gone)? as *mut _);
    // SAFETY: COM is initialized by the caller, and the sole root is the approved HWND.
    unsafe {
        let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|_| TreeError::Denied)?;
        let approved = System.window(hwnd).ok_or(TreeError::Gone)?;
        if approved.pid != facts.pid || approved.thread != facts.thread || approved.root != hwnd {
            return Err(TreeError::Gone);
        }
        let root = client.ElementFromHandle(owner).map_err(|_| TreeError::Denied)?;
        let mut walk = Walk {
            owner, pid: facts.pid, walker: client.ControlViewWalker().map_err(|_| TreeError::Denied)?,
            left: count, wanted: wanted.map(Vec::from), selected: None,
        };
        let root = walk.visit(&root, depth.saturating_sub(1), true)?.ok_or(TreeError::Denied)?;
        super::ops::vouched(&System, &identity, Some(&facts.class), wanted.is_some()).map_err(|_| TreeError::Denied)?;
        Ok((Snapshot { roots: vec![root] }, walk))
    }
}

pub(super) fn read(hwnd: Hwnd, owner_pid: u32, depth: usize, count: usize) -> Result<Snapshot, TreeError> {
    let _apartment = apartment()?;
    walk(hwnd, owner_pid, depth, count, None).map(|(tree, _)| tree)
}

pub(super) fn dispatch(hwnd: Hwnd, target: &Found, what: &Do, current: impl FnOnce(&Snapshot) -> bool) -> Result<(), DoError> {
    if !matches!(what, Do::Invoke | Do::Focus) {
        return Err(DoError::Denied);
    }
    let _apartment = apartment().map_err(|_| DoError::Denied)?;
    let (snapshot, mut walk) = walk(hwnd, target.owner_pid, MOST_TREE_DEPTH, MOST_TREE_ELEMENTS, Some(&target.runtime_id)).map_err(|_| DoError::Changed)?;
    let node = walk.selected.take().ok_or(DoError::Changed)?;
    // SAFETY: hold the actual provider object through validation and dispatch on this apartment.
    // No retry on an ambiguous provider failure: the action may already have taken effect.
    unsafe {
        let pattern = if matches!(what, Do::Invoke) {
            Some(node.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).map_err(|_| DoError::Denied)?)
        } else {
            None
        };
        walk.wanted = None;
        if !walk.attached(&node, target) {
            return Err(DoError::Changed);
        }
        walk.left = 1;
        let item = walk.visit(&node, 0, false).map_err(|_| DoError::Changed)?.ok_or(DoError::Changed)?;
        if !target.still_matches(&item)
            || (pattern.is_some() && !item.patterns.invoke) || (pattern.is_none() && !item.focusable) || !current(&snapshot) {
            return Err(DoError::Changed);
        }
        match pattern {
            Some(invoke) => invoke.Invoke(),
            None => node.SetFocus(),
        }.map_err(|_| DoError::Failed("Windows could not confirm the action".into()))
    }
}
