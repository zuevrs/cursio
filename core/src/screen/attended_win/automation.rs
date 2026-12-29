//! Resolve patterns inside one HWND. COM interfaces live only in the calling apartment.
//! No fallback to a global focus, cursor, or input queue.

use super::backend::{Ancestor, Backend, Do, DoError, Element, Expansion, Found, Hwnd, Patterns, Rect, Snapshot, TreeError, Vertical};
use super::system::System;
use super::platform::budget;
use crate::screen::tree::{MOST_TREE_DEPTH, MOST_TREE_ELEMENTS};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Ole::{
    SafeArrayDestroy, SafeArrayGetDim, SafeArrayGetElement, SafeArrayGetElemsize, SafeArrayGetLBound, SafeArrayGetUBound, SafeArrayGetVartype,
};
#[allow(non_upper_case_globals)]
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetWindowThreadProcessId};

/// The outer worker deadline also covers activation and release of the COM proxy.
fn client(owner: HWND, until: u64) -> Result<IUIAutomation2, TreeError> {
    message(owner, windows::Win32::UI::WindowsAndMessaging::WM_NULL, until)?;
    // SAFETY: this worker owns the apartment and uses only the approved root.
    unsafe {
        let client: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
            .map_err(|_| TreeError::Denied)?;
        let ms = until.saturating_sub(System.now()).min(250) as u32;
        if ms == 0 { return Err(TreeError::Timeout) }
        client.SetConnectionTimeout(ms).map_err(|_| TreeError::Denied)?;
        client.SetTransactionTimeout(ms).map_err(|_| TreeError::Denied)?;
        Ok(client)
    }
}

/// Only scalar, read-only messages are permitted. No caller buffer is lent
/// to a target that might still be processing the message after timeout.
fn message(hwnd: HWND, msg: u32, until: u64) -> Result<usize, TreeError> {
    use windows::Win32::{Foundation::{LPARAM, WPARAM}, UI::WindowsAndMessaging::*};
    let mut result = 0;
    let ms = until.saturating_sub(System.now()).min(80) as u32;
    if ms == 0 { return Err(TreeError::Timeout) }
    // SAFETY: WM_NULL and EM_GETPASSWORDCHAR take no pointer arguments.
    let ok = unsafe { SendMessageTimeoutW(hwnd, msg, WPARAM(0), LPARAM(0),
        SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT, ms, Some(&mut result)) };
    if ok.0 == 0 || System.now() >= until { Err(TreeError::Timeout) } else { Ok(result) }
}

/// UIA can miss a native edit whose masking was changed at runtime.
fn protected(node: &IUIAutomationElement, owner: HWND, until: u64) -> Result<bool, TreeError> {
    use windows::Win32::UI::WindowsAndMessaging::{ES_PASSWORD, GetClassNameW, GetWindowLongW, GWL_STYLE};
    const EM_GETPASSWORDCHAR: u32 = 0x00d2;
    if System.now() >= until { return Err(TreeError::Timeout) }
    // SAFETY: read only the protection flags and the class of an owned HWND.
    unsafe {
        if node.CurrentIsPassword().map_err(|_| TreeError::Denied)?.as_bool() { return Ok(true) }
        let hwnd = node.CurrentNativeWindowHandle().map_err(|_| TreeError::Denied)?;
        if hwnd.0.is_null() {
            if node.CurrentControlType().map_err(|_| TreeError::Denied)? != UIA_EditControlTypeId { return Ok(false) }
            let class = node.CurrentClassName().map_err(|_| TreeError::Denied)?.to_string().to_lowercase();
            return Ok(class.contains("password") || class.contains("masked") || class.contains("secure"));
        }
        let (mut owner_pid, mut pid) = (0, 0);
        if GetAncestor(hwnd, GA_ROOT) != owner || GetWindowThreadProcessId(owner, Some(&mut owner_pid)) == 0
            || GetWindowThreadProcessId(hwnd, Some(&mut pid)) == 0 || pid != owner_pid || pid == std::process::id() {
            return Err(TreeError::Denied);
        }
        let mut name = [0; 256];
        let len = GetClassNameW(hwnd, &mut name);
        if len <= 0 { return Err(TreeError::Denied) }
        let class = String::from_utf16_lossy(&name[..len as usize]).to_ascii_lowercase();
        if class.contains("password") || class.contains("maskededit") { return Ok(true) }
        if class != "edit" && !class.starts_with("richedit") && !class.starts_with("windowsforms10.edit.") { return Ok(false) }
        let style = GetWindowLongW(hwnd, GWL_STYLE);
        if style == 0 { return Err(TreeError::Denied) }
        Ok(style & ES_PASSWORD != 0 || message(hwnd, EM_GETPASSWORDCHAR, until)? != 0)
    }
}

fn position(pattern: &IUIAutomationScrollPattern) -> Option<Vertical> {
    // SAFETY: read the selected apartment-local pattern without changing focus.
    unsafe {
        if !pattern.CurrentVerticallyScrollable().ok()?.as_bool() {
            return None;
        }
        Vertical::read(pattern.CurrentVerticalScrollPercent().ok()?)
    }
}

#[allow(non_upper_case_globals)]
fn expansion_state(pattern: &IUIAutomationExpandCollapsePattern) -> Option<Expansion> {
    // SAFETY: this pattern stays on the worker that resolved its element.
    match unsafe { pattern.CurrentExpandCollapseState() }.ok()? {
        ExpandCollapseState_Collapsed => Some(Expansion::Collapsed),
        ExpandCollapseState_Expanded => Some(Expansion::Expanded),
        ExpandCollapseState_PartiallyExpanded => Some(Expansion::PartiallyExpanded),
        ExpandCollapseState_LeafNode => Some(Expansion::LeafNode),
        _ => None,
    }
}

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

/// Only the element reached by this navigation step. Do not fetch a subtree,
/// text values, names of unverified controls, or any actionable patterns.
fn properties(client: &IUIAutomation2) -> Result<IUIAutomationCacheRequest, TreeError> {
    // SAFETY: the request belongs to this walk and its COM apartment.
    unsafe {
        let cache = client.CreateCacheRequest().map_err(|_| TreeError::Denied)?;
        cache.SetTreeScope(TreeScope_Element).map_err(|_| TreeError::Denied)?;
        for property in [
            UIA_ProcessIdPropertyId, UIA_NativeWindowHandlePropertyId, UIA_ControlTypePropertyId,
            UIA_BoundingRectanglePropertyId, UIA_IsEnabledPropertyId, UIA_IsOffscreenPropertyId,
            UIA_HasKeyboardFocusPropertyId, UIA_IsKeyboardFocusablePropertyId, UIA_AutomationIdPropertyId,
        ] {
            cache.AddProperty(property).map_err(|_| TreeError::Denied)?;
        }
        Ok(cache)
    }
}

struct Walk {
    cache: IUIAutomationCacheRequest,
    owner: HWND,
    pid: u32,
    walker: IUIAutomationTreeWalker,
    left: usize,
    until: u64,
    wanted: Option<Vec<i32>>,
    selected: Option<IUIAutomationElement>,
}

impl Walk {
    fn owned_handle(&self, node: &IUIAutomationElement, root: bool, cached: bool) -> Option<Hwnd> {
        // SAFETY: live UIA proxy and a stack PID output. Never follow a foreign native child.
        unsafe {
            let pid = if cached { node.CachedProcessId() } else { node.CurrentProcessId() }.ok()?;
            if u32::try_from(pid).ok()? != self.pid { return None }
            let handle = if cached { node.CachedNativeWindowHandle() } else { node.CurrentNativeWindowHandle() }.ok()?;
            if handle.0.is_null() {
                return (!root).then_some(0);
            }
            let mut pid = 0;
            ((!root || handle == self.owner) && GetAncestor(handle, GA_ROOT) == self.owner
                && GetWindowThreadProcessId(handle, Some(&mut pid)) != 0 && pid == self.pid).then_some(handle.0 as u64)
        }
    }

    /// Re-read the selected proxy's control-view path after pattern resolution.
    fn attached(&mut self, node: &IUIAutomationElement, target: &Found) -> bool {
        let mut current = node.clone();
        for expected in target.ancestors.iter().rev() {
            // SAFETY: this walker and every parent remain in the dispatch apartment.
            let Ok(parent) = (unsafe { self.walker.GetParentElementBuildCache(&current, &self.cache) }) else { return false };
            self.left = 1;
            let Ok(Some(item)) = self.visit(&parent, 0, false) else { return false };
            if Ancestor::from(&item) != *expected {
                return false;
            }
            current = parent;
        }
        self.owned_handle(&current, true, false) == Some(self.owner.0 as u64)
    }

    #[allow(non_upper_case_globals)]
    fn visit(&mut self, node: &IUIAutomationElement, depth: usize, root: bool) -> Result<Option<Element>, TreeError> {
        self.left = self.left.checked_sub(1).ok_or(TreeError::Denied)?;
        if System.now() >= self.until { return Err(TreeError::Timeout) }
        if super::platform::interrupted() { return Err(TreeError::Denied) }
        let Some(native) = self.owned_handle(node, root, true) else {
            return Ok(None);
        };
        // SAFETY: all property reads use the same live proxy. UIA reports physical edges.
        unsafe {
            if protected(node, self.owner, self.until)? {
                if node.CurrentHasKeyboardFocus().map_or(true, |v| v.as_bool()) { return Err(TreeError::Password) }
                return Ok(None);
            }
            let runtime_id = runtime(node).ok_or(TreeError::Denied)?;
            let rect = node.CachedBoundingRectangle().ok().and_then(|r| {
                Some(Rect::new(r.left, r.top, r.right.checked_sub(r.left)?, r.bottom.checked_sub(r.top)?))
            }).filter(|r| !r.is_empty());
            let role = match node.CachedControlType().map_err(|_| TreeError::Denied)? {
                UIA_ButtonControlTypeId => "Button",
                UIA_EditControlTypeId => "Edit",
                UIA_MenuItemControlTypeId => "MenuItem",
                UIA_WindowControlTypeId => "Window",
                UIA_HyperlinkControlTypeId => "Hyperlink",
                UIA_TextControlTypeId => "Text",
                UIA_CheckBoxControlTypeId => "CheckBox",
                UIA_RadioButtonControlTypeId => "RadioButton",
                UIA_ListItemControlTypeId => "ListItem",
                UIA_ListControlTypeId => "List",
                UIA_PaneControlTypeId => "Pane",
                UIA_DocumentControlTypeId => "Document",
                UIA_CalendarControlTypeId => "Calendar",
                UIA_ComboBoxControlTypeId => "ComboBox",
                UIA_ImageControlTypeId => "Image",
                UIA_MenuControlTypeId => "Menu",
                UIA_MenuBarControlTypeId => "MenuBar",
                UIA_ProgressBarControlTypeId => "ProgressBar",
                UIA_ScrollBarControlTypeId => "ScrollBar",
                UIA_SliderControlTypeId => "Slider",
                UIA_SpinnerControlTypeId => "Spinner",
                UIA_StatusBarControlTypeId => "StatusBar",
                UIA_TabControlTypeId => "Tab",
                UIA_TabItemControlTypeId => "TabItem",
                UIA_ToolBarControlTypeId => "ToolBar",
                UIA_ToolTipControlTypeId => "ToolTip",
                UIA_TreeControlTypeId => "Tree",
                UIA_TreeItemControlTypeId => "TreeItem",
                UIA_CustomControlTypeId => "Custom",
                UIA_GroupControlTypeId => "Group",
                UIA_ThumbControlTypeId => "Thumb",
                UIA_DataGridControlTypeId => "DataGrid",
                UIA_DataItemControlTypeId => "DataItem",
                UIA_SplitButtonControlTypeId => "SplitButton",
                UIA_HeaderControlTypeId => "Header",
                UIA_HeaderItemControlTypeId => "HeaderItem",
                UIA_TableControlTypeId => "Table",
                UIA_TitleBarControlTypeId => "TitleBar",
                UIA_SeparatorControlTypeId => "Separator",
                UIA_SemanticZoomControlTypeId => "SemanticZoom",
                UIA_AppBarControlTypeId => "AppBar",
                _ => "Control",
            };
            // ValuePattern also exists on non-edit controls. Never turn a
            // slider, combo or document into a text replacement by inference.
            let mut patterns = Patterns {
                invoke: node.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).is_ok(),
                ..Default::default()
            };
            let enabled = node.CachedIsEnabled().is_ok_and(|v| v.as_bool());
            let offscreen = node.CachedIsOffscreen().map_or(true, |v| v.as_bool());
            if enabled && !offscreen
                && let Ok(scroll) = node.GetCurrentPatternAs::<IUIAutomationScrollPattern>(UIA_ScrollPatternId) {
                patterns.vertical = position(&scroll);
            }
            if enabled && !offscreen && System.now() < self.until
                && let Ok(pattern) = node.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId) {
                patterns.expand = true;
                patterns.expansion = expansion_state(&pattern);
            }
            let mut edit_before = None;
            if enabled && !offscreen && role == "CheckBox"
                && let Ok(pattern) = node.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                && let Ok(state) = pattern.CurrentToggleState() {
                patterns.toggle = true;
                edit_before = Some(state.0.to_string());
            }
            if enabled && !offscreen && role == "RadioButton"
                && let Ok(pattern) = node.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
                && let Ok(state) = pattern.CurrentIsSelected() {
                patterns.select = true;
                edit_before = Some(u8::from(state.as_bool()).to_string());
            }
            if enabled && !offscreen && role == "Edit" && let Ok(value) = node.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                patterns.read_only = value.CurrentIsReadOnly().map_or(true, |v| v.as_bool());
                if !patterns.read_only && !protected(node, self.owner, self.until)?
                    && let Ok(previous) = value.CurrentValue()
                    && previous.len() <= super::wire::MOST_SET * 2
                    && let Ok(text) = String::try_from(&previous) {
                    patterns.value = true;
                    edit_before = Some(text);
                }
            }
            if protected(node, self.owner, self.until)? { return Err(TreeError::Password) }
            let mut name = String::try_from(node.CurrentName().map_err(|_| TreeError::Denied)?).map_err(|_| TreeError::Denied)?;
            let automation_id = String::try_from(node.CachedAutomationId().map_err(|_| TreeError::Denied)?).map_err(|_| TreeError::Denied)?;
            if name.trim().is_empty() && !crate::screen::attended_agent::scoped::looks_secret(&automation_id)
                && !crate::screen::attended_agent::scoped::says_secret(&automation_id) {
                name = automation_id.clone();
            }
            let mut item = Element {
                native, runtime_id, role: role.into(), pid: self.pid, window: self.owner.0 as u64,
                name, automation_id, enabled, offscreen,
                focused: node.CachedHasKeyboardFocus().map_err(|_| TreeError::Denied)?.as_bool(),
                focusable: node.CachedIsKeyboardFocusable().is_ok_and(|v| v.as_bool()),
                rect,
                value: if patterns.toggle || patterns.select { edit_before.clone() } else { None },
                patterns, edit_before,
                ..Default::default()
            };
            // UIA property calls can re-enter the provider. A control that
            // changed protection during this read invalidates the whole frame.
            if protected(node, self.owner, self.until)? { return Err(TreeError::Password) }
            if self.wanted.as_ref() == Some(&item.runtime_id) && self.selected.replace(node.clone()).is_some() {
                return Err(TreeError::Denied);
            }
            if depth > 0 && self.left > 0 {
                if System.now() >= self.until { return Err(TreeError::Timeout) }
                let mut child = self.walker.GetFirstChildElementBuildCache(node, &self.cache);
                while let Ok(next) = child {
                    if self.left == 0 {
                        item.cut = 1;
                        break;
                    }
                    if let Some(owned) = self.visit(&next, depth - 1, false)? {
                        item.children.push(owned);
                    }
                    if System.now() >= self.until { return Err(TreeError::Timeout) }
                    child = self.walker.GetNextSiblingElementBuildCache(&next, &self.cache);
                }
            }
            Ok(Some(item))
        }
    }
}

/// Keep the apartment alive until the selected proxy and any pattern have been released.
fn walk(hwnd: Hwnd, owner_pid: u32, depth: usize, count: usize, until: u64, wanted: Option<&[i32]>) -> Result<(Snapshot, Walk), TreeError> {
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
        let client = client(owner, until)?;
        let approved = System.window(hwnd).ok_or(TreeError::Gone)?;
        if approved.pid != facts.pid || approved.thread != facts.thread || approved.root != hwnd {
            return Err(TreeError::Gone);
        }
        let cache = properties(&client)?;
        let root = client.ElementFromHandleBuildCache(owner, &cache).map_err(|_| TreeError::Denied)?;
        let mut walk = Walk {
            owner, cache, pid: facts.pid, walker: client.ControlViewWalker().map_err(|_| TreeError::Denied)?,
            left: count, until, wanted: wanted.map(Vec::from), selected: None,
        };
        let root = walk.visit(&root, depth.saturating_sub(1), true)?.ok_or(TreeError::Denied)?;
        super::ops::vouched(&System, &identity, Some(&facts.class), wanted.is_some()).map_err(|_| TreeError::Denied)?;
        Ok((Snapshot { roots: vec![root] }, walk))
    }
}

pub(super) fn read(hwnd: Hwnd, owner_pid: u32, depth: usize, count: usize, until: u64) -> Result<Snapshot, TreeError> {
    let _apartment = apartment()?;
    walk(hwnd, owner_pid, depth, count, until, None).map(|(tree, _)| tree)
}

pub(super) fn dispatch(hwnd: Hwnd, target: &Found, what: &Do, until: u64, current: impl FnOnce(&Snapshot) -> bool) -> Result<(), DoError> {
    if !matches!(what, Do::Invoke | Do::Key(_) | Do::Toggle | Do::Select | Do::Expand | Do::Collapse | Do::Focus | Do::SetValue(_) | Do::Scroll(-1 | 1)) {
        return Err(DoError::Denied);
    }
    let _apartment = apartment().map_err(|_| DoError::Denied)?;
    let (snapshot, mut walk) = walk(hwnd, target.owner_pid, MOST_TREE_DEPTH, MOST_TREE_ELEMENTS, until, Some(&target.runtime_id))
        .map_err(|error| match error {
            TreeError::Timeout => DoError::Timeout,
            TreeError::Password => DoError::Password,
            _ => DoError::Changed,
        })?;
    if !super::outcome::clear_focus(&snapshot) {
        return Err(DoError::Changed);
    }
    let node = walk.selected.take().ok_or(DoError::Changed)?;
    let confirm_expansion = matches!(what, Do::Expand | Do::Collapse);
    let expansion = if confirm_expansion {
        if target.expansion.and_then(Expansion::next).as_ref() != Some(what) {
            return Err(DoError::Changed);
        }
        // SAFETY: keep this exact pattern through the last check and dispatch.
        Some(unsafe { node.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId) }
            .map_err(|_| DoError::Changed)?)
    } else {
        None
    };
    super::outcome::verified(|| {
        let expansion = expansion;
        let proxy = Proxy { node: &node, hwnd, until, expansion: expansion.as_ref() };
        super::receiver::send(&proxy, what, |write, scroll| {
            walk.wanted = None;
            if !walk.attached(&node, target) {
                return false;
            }
            walk.left = 1;
            // Pattern resolution can re-enter the provider. Refresh even this
            // single node before comparing it with the approved frame.
            if System.now() >= until || super::platform::interrupted() { return false }
            // SAFETY: the original element and request are still apartment-local.
            let Ok(fresh) = (unsafe { node.BuildUpdatedCache(&walk.cache) }) else { return false };
            let Ok(Some(item)) = walk.visit(&fresh, 0, false) else { return false };
            if !target.still_matches(&item) || (matches!(what, Do::Invoke) && !item.patterns.invoke)
                || (matches!(what, Do::Key(_)) && (!item.focused || item.role != "Edit"))
                || (matches!(what, Do::Focus) && !item.focusable) {
                return false;
            }
            // SAFETY: the retained pattern, element and walker are in this apartment.
            // Leave only the host's deadline, stop and exposure check after UIA.
            unsafe {
                if let Some(pattern) = scroll {
                    let Some(start) = position(pattern) else { return false };
                    if Some(start) != target.vertical || !matches!(what, Do::Scroll(lines) if start.allows(*lines)) {
                        return false;
                    }
                }
                if let Some((value, _)) = write {
                    if item.role != "Edit" || !item.patterns.value || item.patterns.read_only
                        || value.CurrentIsReadOnly().map_or(true, |v| v.as_bool())
                        || protected(&node, walk.owner, until) != Ok(false) {
                        return false;
                    }
                    let Ok(before) = value.CurrentValue() else { return false };
                    if before.len() > super::wire::MOST_SET * 2 || item.edit_before.is_none()
                        || item.edit_before != String::try_from(&before).ok() {
                        return false;
                    }
                }
                walk.owned_handle(&node, target.ancestors.is_empty(), false) == Some(target.native)
                    && runtime(&node).as_ref() == Some(&target.runtime_id)
                    && node.CurrentHasKeyboardFocus().is_ok_and(|value| value.as_bool() == target.focused)
                    && current(&snapshot) && protected(&node, walk.owner, until) == Ok(false)
                    && expansion.as_ref().is_none_or(|pattern| expansion_state(pattern) == target.expansion)
                    && !super::platform::interrupted() && System.foreground() == Some(hwnd) && System.now() < until
            }
        })
    }, || {
        // Keep the original apartment and the addressed proxy alive. Poll only
        // observations, never resolve the selector again to send another call.
        let deadline = until.min(System.now().saturating_add(400));
        let active = || System.now() < deadline && System.input_desktop_is_default() && System.foreground() == Some(hwnd)
            && !super::platform::interrupted() && System.now() < deadline;
        let mut original_confirmed = !confirm_expansion;
        let settled = super::outcome::settled(&snapshot, target, what, active, || {
            let (tree, mut fresh) = self::walk(hwnd, target.owner_pid, MOST_TREE_DEPTH, MOST_TREE_ELEMENTS, deadline, None).ok()?;
            if confirm_expansion {
                // Keep the original element as an identity witness, but
                // acquire a new readback pattern for each observation.
                // SAFETY: this proxy still belongs to the dispatch apartment.
                let pattern = unsafe { node.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId) }.ok()?;
                if !fresh.attached(&node, target) || fresh.owned_handle(&node, target.ancestors.is_empty(), false) != Some(target.native)
                    || runtime(&node).as_ref() != Some(&target.runtime_id) || !active() {
                    return None;
                }
                let state = expansion_state(&pattern)?;
                if state == Expansion::LeafNode { return None }
                original_confirmed = state.confirms(what);
            }
            Some(tree)
        }, || std::thread::sleep(std::time::Duration::from_millis(16)));
        settled && original_confirmed
    })
}

/// A borrowed proxy cannot outlive the apartment of the tree that selected it.
struct Proxy<'a> {
    node: &'a IUIAutomationElement,
    hwnd: Hwnd,
    until: u64,
    expansion: Option<&'a IUIAutomationExpandCollapsePattern>,
}

fn unconfirmed(_: windows::core::Error) -> DoError {
    DoError::Failed("Windows could not confirm the action".into())
}

impl super::receiver::Receiver for Proxy<'_> {
    type Invoke = IUIAutomationInvokePattern;
    type Scroll = IUIAutomationScrollPattern;

    fn viewport(&self) -> Result<Self::Scroll, DoError> {
        // SAFETY: use only the proxy retained for this runtime ID.
        unsafe { self.node.GetCurrentPatternAs(UIA_ScrollPatternId) }.map_err(|_| DoError::Denied)
    }

    fn scroll(&self, pattern: Self::Scroll, lines: i32) -> Result<(), DoError> {
        let vertical = match lines {
            -1 => ScrollAmount_SmallDecrement,
            1 => ScrollAmount_SmallIncrement,
            _ => return Err(DoError::Denied),
        };
        // SAFETY: consume the checked pattern once, leaving the other axis alone.
        unsafe { pattern.Scroll(ScrollAmount_NoAmount, vertical) }.map_err(unconfirmed)
    }

    type Edit = (IUIAutomationValuePattern, windows::core::BSTR);

    fn button(&self) -> Result<Self::Invoke, DoError> {
        // SAFETY: the pattern is taken from the selected element in this apartment.
        unsafe { self.node.GetCurrentPatternAs(UIA_InvokePatternId) }.map_err(|_| DoError::Denied)
    }

    fn edit(&self, text: &str) -> Result<Self::Edit, DoError> {
        // SAFETY: hold the pattern and the entire replacement through the final check.
        let value = unsafe { self.node.GetCurrentPatternAs(UIA_ValuePatternId) }.map_err(|_| DoError::Denied)?;
        Ok((value, windows::core::BSTR::from(text)))
    }

    fn invoke(&self, pattern: Self::Invoke) -> Result<(), DoError> {
        // SAFETY: the approved node and its pattern are still live here.
        unsafe { pattern.Invoke() }.map_err(unconfirmed)
    }

    fn targeted(&self, what: &Do, check: impl FnOnce() -> bool) -> Result<(), DoError> {
        // Resolve the pattern before rechecking the receiver and its grant.
        unsafe {
            match what {
                Do::Expand | Do::Collapse => {
                    let pattern = self.expansion.ok_or(DoError::Denied)?;
                    if !check() { return Err(DoError::Changed) }
                    let result = if matches!(what, Do::Expand) { pattern.Expand() } else { pattern.Collapse() };
                    result.map_err(unconfirmed)
                }
                Do::Toggle => {
                    let toggle = self.node.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).map_err(|_| DoError::Denied)?;
                    if !check() { return Err(DoError::Changed) }
                    toggle.Toggle().map_err(unconfirmed)
                }
                Do::Select => {
                    let option = self.node.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).map_err(|_| DoError::Denied)?;
                    if !check() { return Err(DoError::Changed) }
                    option.Select().map_err(unconfirmed)
                }
                Do::Key(key) => keyboard(self.hwnd, key, self.until, check),
                _ => Err(DoError::Denied),
            }
        }
    }

    fn focus(&self) -> Result<(), DoError> {
        // SAFETY: SetFocus is addressed only to this validated element.
        unsafe { self.node.SetFocus() }.map_err(unconfirmed)
    }

    fn replace(&self, (pattern, text): Self::Edit) -> Result<(), DoError> {
        // SAFETY: the checked provider and BSTR both live through this single call.
        unsafe { pattern.SetValue(&text) }.map_err(unconfirmed)
    }
}

/// Map Command to Control on Windows. The Windows logo key is never injected.
fn keyboard(hwnd: Hwnd, key: &str, until: u64, check: impl FnOnce() -> bool) -> Result<(), DoError> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    if !crate::screen::attended_guard::canonical_key(key) { return Err(DoError::Denied) }
    let control = key.contains('+');
    let code = match key {
        "enter" => VK_RETURN, "escape" => VK_ESCAPE, "tab" => VK_TAB,
        "up" => VK_UP, "down" => VK_DOWN, "left" => VK_LEFT, "right" => VK_RIGHT,
        "delete" => VK_DELETE, "backspace" => VK_BACK,
        _ if control => VIRTUAL_KEY(key.as_bytes().last().unwrap().to_ascii_uppercase() as u16),
        _ => return Err(DoError::Denied),
    };
    let event = |w_vk, flags| INPUT {
        r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: w_vk, dwFlags: flags,
            dwExtraInfo: crate::screen::attended_visual::win_driver::OWN_INPUT_EXTRA_INFO, ..Default::default() } },
    };
    let mut batch = Vec::new();
    if control { batch.push(event(VK_CONTROL, KEYBD_EVENT_FLAGS(0))); }
    let flags = if matches!(code, VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_DELETE) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
    batch.push(event(code, flags));
    batch.push(event(code, flags | KEYEVENTF_KEYUP));
    if control { batch.push(event(VK_CONTROL, KEYEVENTF_KEYUP)); }
    if !check() || super::platform::interrupted() || !System.input_desktop_is_default() { return Err(DoError::Changed) }
    fn release(up: &INPUT) -> Result<(), crate::screen::attended_visual::plan::SurfaceError> {
        // SAFETY: only one of our accepted key downs can register this release.
        if unsafe { SendInput(std::slice::from_ref(up), size_of::<INPUT>() as i32) } == 1 { Ok(()) }
        else { Err(crate::screen::attended_visual::plan::SurfaceError::DriverUnavailable) }
    }
    let mut held = crate::screen::attended_visual::delivery::Held::new(release);
    // SAFETY: the batch contains one balanced chord and no mouse input.
    unsafe {
        if [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|vk| GetAsyncKeyState(vk.0.into()) < 0)
            || System.foreground() != Some(hwnd) { return Err(DoError::Changed) }
        let size = std::mem::size_of::<INPUT>() as i32;
        if System.now() >= until { return Err(DoError::Timeout) }
        let sent = SendInput(&batch, size) as usize;
        if sent != batch.len() {
            // Held pops releases in reverse order.
            held.ups.extend(super::backend::missing_ups(&batch, sent).iter().rev().copied());
            return Err(DoError::Failed("incomplete key delivery".into()))
        }
    }
    Ok(())
}

/// A screenshot can include controls omitted from the outline. Ask the raw
/// subtree only for its protection flags and refuse incomplete observations.
pub(super) fn password_present(hwnd: Hwnd, pid: u32) -> Option<bool> {
    let until = budget::deadline(1000);
    budget::run(pid, until, move || inspect_passwords(hwnd, pid, until, super::platform::interrupted))?
}

pub(super) fn inspect_passwords(hwnd: Hwnd, pid: u32, until: u64, cancelled: impl Fn() -> bool) -> Option<bool> {
    if cancelled() || System.now() >= until { return None }
    let _apartment = apartment().ok()?;
    let owner = HWND(usize::try_from(hwnd).ok()? as *mut _);
    // SAFETY: all proxies are local to this apartment and dropped before it.
    unsafe {
        let client = client(owner, until).ok()?;
        let mut actual = 0;
        if GetWindowThreadProcessId(owner, Some(&mut actual)) == 0 || actual != pid || cancelled() { return None }
        let root = client.ElementFromHandle(owner).ok()?;
        if root.CurrentProcessId().ok()? != i32::try_from(pid).ok()? || root.CurrentNativeWindowHandle().ok()? != owner
            || System.now() >= until || cancelled() { return None }
        let controls = root.FindAll(TreeScope_Subtree, &client.CreateTrueCondition().ok()?).ok()?;
        let count = controls.Length().ok()?;
        if count <= 0 || count as usize > MOST_TREE_ELEMENTS { return None }
        for index in 0..count {
            if cancelled() || System.now() >= until { return None }
            if protected(&controls.GetElement(index).ok()?, owner, until).ok()? { return Some(true) }
        }
        Some(false)
    }
}
