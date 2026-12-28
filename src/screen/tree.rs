pub(crate) mod scene;
mod cache;
use super::{Window, one_line, points};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The deepest `cursio screen tree` walks into a window's elements.
pub const MOST_TREE_DEPTH: usize = 8;

/// The most elements `cursio screen tree` prints for one window.
pub const MOST_TREE_ELEMENTS: usize = 400;

/// The most characters of a title, description or value printed on one line.
pub const MOST_ELEMENT_TEXT: usize = 200;

/// One element of a window's accessibility tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AxNode {
    pub role: String,
    pub subrole: Option<String>,
    pub title: String,
    pub description: String,
    pub value: Option<String>,
    pub enabled: Option<bool>,
    pub focused: bool,
    /// Bounding box in screen points `(x, y, width, height)`.
    pub frame: Option<(f64, f64, f64, f64)>,
    pub can_press: bool,
    pub children: Vec<AxNode>,
    /// Children that were not read when the platform walk stopped at a bound.
    pub omitted_children: usize,
}

impl AxNode {
    /// Whether this element is a password or secure text field whose value must
    /// never be read or printed.
    pub fn is_secure(&self) -> bool {
        self.role.trim().eq_ignore_ascii_case("AXSecureTextField")
            || self
                .subrole
                .as_deref()
                .is_some_and(|subrole| subrole.trim().eq_ignore_ascii_case("AXSecureTextField"))
    }

    /// The clipped title or description shown in quotes on the element's line.
    pub fn label(&self) -> String {
        let raw = if !self.title.trim().is_empty() {
            self.title.trim()
        } else {
            self.description.trim()
        };
        if raw.is_empty() {
            String::new()
        } else {
            one_line(raw, MOST_ELEMENT_TEXT)
        }
    }

    /// The clipped value shown after `=`, or `None` when empty or when the
    /// element is a secure text field.
    pub fn safe_value(&self) -> Option<String> {
        if self.is_secure() {
            return None;
        }
        let val = self.value.as_deref()?.trim();
        if val.is_empty() {
            None
        } else {
            Some(one_line(val, MOST_ELEMENT_TEXT))
        }
    }

    fn total_elements(&self) -> usize {
        1 + self.omitted_children + self.children.iter().map(Self::total_elements).sum::<usize>()
    }
}

/// One numbered `[ref]` from the last `screen_tree` of a window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TreeRef {
    pub index: usize,
    pub path: Vec<usize>,
    pub role: String,
    pub label: String,
    pub frame: Option<(f64, f64, f64, f64)>,
    pub can_press: bool,
}

/// What `screen_tree` remembers about a window so `screen_press` or
/// `screen_click --ref` can find the element again and tell when it is stale.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TreeSnapshot {
    pub window_id: u32,
    pub pid: i32,
    pub app: String,
    pub title: String,
    pub depth: usize,
    pub refs: Vec<TreeRef>,
}

#[derive(Default, Serialize, Deserialize)]
struct StoredTrees {
    last_window_id: Option<u32>,
    snapshots: Vec<cache::Entry>,
}

fn tree_state_path() -> PathBuf {
    crate::config::data_dir().join("screen-tree.json")
}

/// Keeps what a window showed, with its [ref] numbers, for `press` and `click --ref`. Where it could not be kept the reason is returned: the numbers are no use then, and the
/// commands that look for them would call them stale.
pub fn save_snapshot(snapshot: &TreeSnapshot) -> Result<(), String> {
    let path = tree_state_path();
    let mut stored = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str::<StoredTrees>(&text).ok())
        .unwrap_or_default();
    stored.last_window_id = Some(snapshot.window_id);
    stored.snapshots.retain(|old| old.snapshot.window_id != snapshot.window_id);
    stored.snapshots.push(cache::Entry::new(snapshot)?);
    if stored.snapshots.len() > 16 {
        let drop_count = stored.snapshots.len() - 16;
        stored.snapshots.drain(0..drop_count);
    }
    write_trees(&stored)
}

fn write_trees(stored: &StoredTrees) -> Result<(), String> {
    let path = tree_state_path();
    let json = serde_json::to_string(stored).map_err(|error| error.to_string())?;
    // The title of a window and the labels of what is in it are the person's alone, and the file is whole or not at all: two
    // `screen tree` that end together would otherwise write over each other's half. A missing folder is made 0700 by the writer.
    crate::atomic_file::write_quick(&path, json.as_bytes(), crate::atomic_file::PRIVATE).map_err(|error| crate::io_words::why_at(&path, &error))
}

pub fn load_snapshot(window_id: Option<u32>) -> Option<TreeSnapshot> {
    cache::load(window_id)
}

/// Formats a window's accessibility nodes into a compact text outline with
/// 1-indexed `[ref]` numbers, enforcing depth, element-count, text-length and
/// secure-field bounds.
pub fn build_outline(window: &Window, roots: &[AxNode], requested_depth: usize) -> (String, TreeSnapshot) {
    let max_depth = requested_depth.clamp(1, MOST_TREE_DEPTH);
    let mut out = String::new();
    let mut refs = Vec::new();
    let mut left_out = 0usize;
    let mut path = Vec::new();

    for (idx, node) in roots.iter().enumerate() {
        path.push(idx);
        walk_node(window, node, 0, max_depth, &mut path, &mut out, &mut refs, &mut left_out);
        path.pop();
    }

    if refs.is_empty() {
        out.push_str("no elements\n");
    } else if left_out > 0 {
        out.push_str(&format!("... ({left_out} more elements left out)\n"));
    }

    #[cfg(target_os = "macos")]
    cache::refresh(window, &mut refs, &mut out);
    let snapshot = TreeSnapshot {
        window_id: window.id,
        pid: window.pid,
        app: window.app.clone(),
        title: window.title.clone(),
        depth: max_depth,
        refs,
    };
    (out, snapshot)
}

#[allow(clippy::too_many_arguments)]
fn walk_node(
    window: &Window,
    node: &AxNode,
    level: usize,
    max_depth: usize,
    path: &mut Vec<usize>,
    out: &mut String,
    refs: &mut Vec<TreeRef>,
    left_out: &mut usize,
) {
    if refs.len() >= MOST_TREE_ELEMENTS {
        *left_out += node.total_elements();
        return;
    }

    let index = refs.len() + 1;
    let role = if node.role.trim().is_empty() { "AXUnknown" } else { node.role.trim() };
    let label = node.label();
    let value = node.safe_value();

    let indent = "  ".repeat(level);
    out.push_str(&format!("{indent}[{index}] {role}"));
    if !label.is_empty() {
        out.push_str(&format!(" \"{}\"", label.replace('"', "\\\"")));
    }
    if let Some(val) = &value {
        out.push_str(&format!(" = \"{}\"", val.replace('"', "\\\"")));
    }
    match node.enabled {
        Some(true) => out.push_str(" enabled"),
        Some(false) => out.push_str(" disabled"),
        None => {}
    }
    if node.focused {
        out.push_str(" focused");
    }
    if let Some((x, y, w, h)) = node.frame {
        let rx = x - window.x;
        let ry = y - window.y;
        out.push_str(&format!(" at {},{} {}x{}", points(rx), points(ry), points(w), points(h)));
    }
    out.push('\n');

    refs.push(TreeRef {
        index,
        path: path.clone(),
        role: role.to_string(),
        label,
        frame: node.frame,
        can_press: node.can_press,
    });

    *left_out += node.omitted_children;
    if level + 1 >= max_depth {
        let skipped: usize = node.children.iter().map(AxNode::total_elements).sum();
        *left_out += skipped;
        return;
    }

    for (child_idx, child) in node.children.iter().enumerate() {
        path.push(child_idx);
        walk_node(window, child, level + 1, max_depth, path, out, refs, left_out);
        path.pop();
    }
}

/// Looks up `[ref]` in `snapshot` and checks that the element still exists at
/// the same path with the same role and label in `live_roots`.
pub fn resolve_ref<'a>(
    snapshot: &'a TreeSnapshot,
    window: &Window,
    live_roots: &'a [AxNode],
    ref_num: usize,
) -> Result<(&'a TreeRef, &'a AxNode), String> {
    #[cfg(target_os = "macos")]
    if !cache::verify(snapshot, window) { return Err(format!("ref [{ref_num}] is stale: the window changed")) }
    if snapshot.window_id != window.id || snapshot.pid != window.pid || snapshot.title != window.title || !snapshot.app.eq_ignore_ascii_case(&window.app) {
        return Err(format!(
            "ref [{ref_num}] is stale: window {} changed since `cursio screen tree` was run",
            window.id
        ));
    }
    let Some(entry) = snapshot.refs.iter().find(|entry| entry.index == ref_num && ref_num != 0) else {
        return Err(format!(
            "ref [{ref_num}] is stale or out of range (window {} had {} elements in `cursio screen tree`)",
            window.id,
            snapshot.refs.len()
        ));
    };
    let Some(live) = node_at_path(live_roots, &entry.path) else {
        return Err(format!(
            "ref [{ref_num}] is stale: element [{ref_num}] is no longer in window {} (`cursio screen tree`)",
            window.id
        ));
    };
    let live_role = if live.role.trim().is_empty() { "AXUnknown" } else { live.role.trim() };
    if live_role != entry.role || live.label() != entry.label || live.frame != entry.frame || live.can_press != entry.can_press {
        return Err(format!(
            "ref [{ref_num}] is stale: element [{ref_num}] in window {} changed from {} \"{}\" to {} \"{}\" (`cursio screen tree`)",
            window.id,
            entry.role,
            entry.label,
            live_role,
            live.label()
        ));
    }
    Ok((entry, live))
}

fn node_at_path<'a>(roots: &'a [AxNode], path: &[usize]) -> Option<&'a AxNode> {
    let (&first, rest) = path.split_first()?;
    let mut current = roots.get(first)?;
    for &idx in rest {
        current = current.children.get(idx)?;
    }
    Some(current)
}

#[cfg(target_os = "macos")]
mod receiver;

#[cfg(target_os = "macos")]
pub mod mac {
    mod focus;
    use super::*;
    pub(crate) mod field_ax {
        include!("attended_mac/field_ax.rs");
    }

    use core_foundation::array::{CFArray, CFArrayRef};
    use core_foundation::base::{CFType, CFTypeRef, TCFType};
    use core_foundation::boolean::CFBoolean;
    use core_foundation::number::CFNumber;
    use core_foundation::string::{CFString, CFStringRef};
    use core_graphics::geometry::{CGPoint, CGSize};
    use std::ffi::c_void;

    type AXUIElementRef = *const c_void;
    type AXValueRef = *const c_void;
    type AXError = i32;

    const K_AX_ERROR_SUCCESS: AXError = 0;
    const K_AX_VALUE_CGPOINT_TYPE: u32 = 1;
    const K_AX_VALUE_CGSIZE_TYPE: u32 = 2;

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn AXUIElementCreateApplication(pid: libc::pid_t) -> AXUIElementRef;
        fn AXUIElementCopyAttributeValue(
            element: AXUIElementRef,
            attribute: CFStringRef,
            value: *mut CFTypeRef,
        ) -> AXError;
        fn AXUIElementCopyActionNames(element: AXUIElementRef, names: *mut CFArrayRef) -> AXError;
        fn AXUIElementPerformAction(element: AXUIElementRef, action: CFStringRef) -> AXError;
        fn AXUIElementSetAttributeValue(element: AXUIElementRef, attribute: CFStringRef, value: CFTypeRef) -> AXError;
        fn AXValueGetValue(value: AXValueRef, the_type: u32, value_ptr: *mut c_void) -> bool;
    }

    fn copy_attr(element: AXUIElementRef, name: &'static str) -> Option<CFType> {
        let attr = CFString::from_static_string(name);
        let mut out: CFTypeRef = std::ptr::null();
        let err = unsafe { AXUIElementCopyAttributeValue(element, attr.as_concrete_TypeRef(), &mut out) };
        if err == K_AX_ERROR_SUCCESS && !out.is_null() {
            Some(unsafe { CFType::wrap_under_create_rule(out) })
        } else {
            None
        }
    }

    fn attr_string(element: AXUIElementRef, name: &'static str) -> Option<String> {
        let val = copy_attr(element, name)?;
        if let Some(s) = val.downcast::<CFString>() {
            return Some(s.to_string());
        }
        if let Some(n) = val.downcast::<CFNumber>() {
            if let Some(i) = n.to_i64() {
                return Some(i.to_string());
            }
            if let Some(f) = n.to_f64() {
                return Some(points(f));
            }
        }
        if let Some(b) = val.downcast::<CFBoolean>() {
            return Some((b == CFBoolean::true_value()).to_string());
        }
        None
    }

    fn attr_bool(element: AXUIElementRef, name: &'static str) -> Option<bool> {
        let val = copy_attr(element, name)?;
        if let Some(b) = val.downcast::<CFBoolean>() {
            return Some(b == CFBoolean::true_value());
        }
        if let Some(n) = val.downcast::<CFNumber>() {
            return n.to_i64().map(|v| v != 0);
        }
        None
    }

    fn attr_number(element: AXUIElementRef, name: &'static str) -> Option<i64> {
        copy_attr(element, name)?.downcast::<CFNumber>()?.to_i64()
    }

    fn attr_frame(element: AXUIElementRef) -> Option<(f64, f64, f64, f64)> {
        let pos_val = copy_attr(element, "AXPosition")?;
        let size_val = copy_attr(element, "AXSize")?;
        let mut pt = CGPoint::new(0.0, 0.0);
        let mut sz = CGSize::new(0.0, 0.0);
        let ok_pt = unsafe {
            AXValueGetValue(
                pos_val.as_CFTypeRef() as AXValueRef,
                K_AX_VALUE_CGPOINT_TYPE,
                (&mut pt as *mut CGPoint).cast::<c_void>(),
            )
        };
        let ok_sz = unsafe {
            AXValueGetValue(
                size_val.as_CFTypeRef() as AXValueRef,
                K_AX_VALUE_CGSIZE_TYPE,
                (&mut sz as *mut CGSize).cast::<c_void>(),
            )
        };
        if ok_pt && ok_sz {
            Some((pt.x, pt.y, sz.width, sz.height))
        } else {
            None
        }
    }

    fn attr_children(element: AXUIElementRef) -> Vec<CFType> {
        let Some(val) = copy_attr(element, "AXChildren") else {
            return Vec::new();
        };
        let Some(array) = val.downcast::<CFArray>() else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(array.len() as usize);
        for item in array.iter() {
            if !(*item).is_null() {
                out.push(unsafe { CFType::wrap_under_get_rule(*item as CFTypeRef) });
            }
        }
        out
    }

    fn supports_press(element: AXUIElementRef) -> bool {
        let mut names_ref: CFArrayRef = std::ptr::null();
        let err = unsafe { AXUIElementCopyActionNames(element, &mut names_ref) };
        if err != K_AX_ERROR_SUCCESS || names_ref.is_null() {
            return false;
        }
        let names: CFArray<CFString> = unsafe { CFArray::wrap_under_create_rule(names_ref) };
        names.iter().any(|name| name.to_string() == "AXPress")
    }

    fn candidates_of(app: &CFType, window: &Window) -> Result<Vec<CFType>, String> {
        let Some(windows_val) = copy_attr(app.as_CFTypeRef() as AXUIElementRef, "AXWindows") else {
            return Err(format!("{} has no accessible windows", window.app));
        };
        let Some(array) = windows_val.downcast::<CFArray>() else {
            return Err(format!("{} has no accessible windows", window.app));
        };
        let mut candidates = Vec::new();
        for item in array.iter() {
            if !(*item).is_null() {
                candidates.push(unsafe { CFType::wrap_under_get_rule(*item as CFTypeRef) });
            }
        }
        if candidates.is_empty() {
            return Err(format!("{} has no accessible windows", window.app));
        }
        Ok(candidates)
    }

    fn find_ax_window(window: &Window) -> Result<CFType, String> {
        let app_ptr = unsafe { AXUIElementCreateApplication(window.pid) };
        if app_ptr.is_null() {
            return Err(format!("could not reach {} (pid {}) through Accessibility", window.app, window.pid));
        }
        let app = unsafe { CFType::wrap_under_create_rule(app_ptr as CFTypeRef) };
        let candidates = candidates_of(&app, window)?;

        // 1. Exact match by AXWindowNumber when the app exposes it.
        for candidate in &candidates {
            let elem = candidate.as_CFTypeRef() as AXUIElementRef;
            if attr_number(elem, "AXWindowNumber") == Some(i64::from(window.id)) {
                return Ok(candidate.clone());
            }
        }

        // 2. Match by bounds and title.
        let mut best: Option<(i32, CFType)> = None;
        for candidate in candidates {
            let elem = candidate.as_CFTypeRef() as AXUIElementRef;
            let mut score = 0;
            if let Some(title) = attr_string(elem, "AXTitle")
                && !window.title.is_empty()
                && title == window.title
            {
                score += 4;
            }
            if let Some((x, y, w, h)) = attr_frame(elem) {
                if (x - window.x).abs() <= 2.0 && (y - window.y).abs() <= 2.0 {
                    score += 3;
                }
                if (w - window.width).abs() <= 2.0 && (h - window.height).abs() <= 2.0 {
                    score += 2;
                }
            }
            if best.as_ref().is_none_or(|(best_score, _)| score > *best_score) {
                best = Some((score, candidate));
            }
        }
        best.map(|(_, win)| win).ok_or_else(|| format!("window {} was not found in {}", window.id, window.app))
    }

    pub fn read_tree(window: &Window, depth: usize) -> Result<Vec<AxNode>, String> {
        let before = scene::Scene::observe(window.id).filter(|s| s.matches(window));
        let ax_win = find_ax_window(window)?;
        let roots = read_contents(&ax_win, depth);
        let Some(before) = before.filter(|s| scene::Scene::observe(window.id).as_ref() == Some(s)
            && attr_frame(ax_win.as_CFTypeRef() as AXUIElementRef).is_some_and(|frame| aligned(window, frame))) else {
            return Err("The window is covered, off stage or changed during the tree read".into());
        };
        cache::began(before);
        Ok(roots)
    }

    /// The attended adapter must not use the general inspector's best guess.
    /// A sibling's smaller tree can fit completely inside the shared frame.
    pub fn read_shared_tree(window: &Window, depth: usize) -> Result<Vec<AxNode>, String> {
        let (_, selected) = target_pair(window)?;
        let roots = read_contents(&selected, depth);
        let (_, after) = target_pair(window)?;
        if after != selected {
            return Err("The shared window changed".into());
        }
        Ok(roots)
    }

    fn read_contents(ax_win: &CFType, depth: usize) -> Vec<AxNode> {
        let max_depth = depth.clamp(1, MOST_TREE_DEPTH);
        let mut seen = 0usize;
        let children = attr_children(ax_win.as_CFTypeRef() as AXUIElementRef);
        let mut roots = Vec::with_capacity(children.len());
        for child in children {
            roots.push(read_element(child.as_CFTypeRef() as AXUIElementRef, 0, max_depth, &mut seen));
        }
        roots
    }

    fn read_element(element: AXUIElementRef, level: usize, max_depth: usize, seen: &mut usize) -> AxNode {
        let role = attr_string(element, "AXRole").unwrap_or_else(|| "AXUnknown".to_string());
        let subrole = attr_string(element, "AXSubrole");
        let is_secure = role.trim().eq_ignore_ascii_case("AXSecureTextField")
            || subrole
                .as_deref()
                .is_some_and(|s| s.trim().eq_ignore_ascii_case("AXSecureTextField"));
        let title = attr_string(element, "AXTitle").unwrap_or_default();
        let description = attr_string(element, "AXDescription").unwrap_or_default();
        // Never read AXValue from a secure text field.
        let value = if is_secure { None } else { attr_string(element, "AXValue") };
        let enabled = attr_bool(element, "AXEnabled");
        let focused = attr_bool(element, "AXFocused").unwrap_or(false);
        let frame = attr_frame(element);
        let can_press = supports_press(element);

        *seen += 1;
        let raw_children = attr_children(element);
        if level + 1 >= max_depth || *seen >= MOST_TREE_ELEMENTS {
            return AxNode {
                role,
                subrole,
                title,
                description,
                value,
                enabled,
                focused,
                frame,
                can_press,
                children: Vec::new(),
                omitted_children: raw_children.len(),
            };
        }

        let mut children = Vec::new();
        let mut omitted_children = 0usize;
        for child in raw_children {
            if *seen >= MOST_TREE_ELEMENTS {
                omitted_children += 1;
            } else {
                children.push(read_element(child.as_CFTypeRef() as AXUIElementRef, level + 1, max_depth, seen));
            }
        }

        AxNode {
            role,
            subrole,
            title,
            description,
            value,
            enabled,
            focused,
            frame,
            can_press,
            children,
            omitted_children,
        }
    }

    pub fn press_element(window: &Window, path: &[usize]) -> Result<(), String> {
        let (_, ax_win) = target_pair(window)?;
        let mut current = ax_win.clone();
        for &idx in path {
            let children = attr_children(current.as_CFTypeRef() as AXUIElementRef);
            current = children.into_iter().nth(idx).ok_or_else(|| {
                format!("the element is stale: window {} changed since `cursio screen tree` was run", window.id)
            })?;
        }
        focus::press(window, &ax_win, current.as_CFTypeRef() as AXUIElementRef)
    }

    /// What is found at the end of a path in a window, as it stands when it is read: the verified server number and the observed frame,
    /// and the element, read for what tells one element from another (its kind, its names and its place) and for nothing more.
    #[derive(Clone, Debug)]
    pub struct Found {
        pub window_number: Option<i64>,
        pub window_frame: Option<(f64, f64, f64, f64)>,
        pub element: AxNode,
    }

    /// What came of a press that is made only on the element that was meant.
    #[derive(Debug, PartialEq)]
    pub enum Pressed {
        Done,
        /// What stands there is not the one that was meant, so nothing was pressed.
        Another,
    }

    /// What tells an element from another and no more of it: no value, no children and no actions are read.
    fn read_identity(element: AXUIElementRef) -> AxNode {
        AxNode {
            role: attr_string(element, "AXRole").unwrap_or_else(|| "AXUnknown".to_string()),
            subrole: attr_string(element, "AXSubrole"),
            title: attr_string(element, "AXTitle").unwrap_or_default(),
            description: attr_string(element, "AXDescription").unwrap_or_default(),
            frame: attr_frame(element),
            ..AxNode::default()
        }
    }

    /// Presses the element at the end of `path`, but only if `meant` says that what is found there now is the one that was meant. The window and
    /// the element are found again by this call, as `press_element` finds them, and the press is made on the very element that `meant` was shown:
    /// nothing is looked up between the two, so that what changed since an earlier look is not pressed in the place of what was looked at.
    pub fn press_element_if(window: &Window, path: &[usize], meant: &dyn Fn(&Found) -> bool) -> Result<Pressed, String> {
        let (_, ax_win) = target_pair(window)?;
        let mut current = ax_win.clone();
        for &idx in path {
            let children = attr_children(current.as_CFTypeRef() as AXUIElementRef);
            current = children.into_iter().nth(idx).ok_or_else(|| {
                format!("the element is stale: window {} changed since `cursio screen tree` was run", window.id)
            })?;
        }
        let element = current.as_CFTypeRef() as AXUIElementRef;
        let identity = read_identity(element);
        // A background app can still report its own focused window. Check both after the slow walk,
        // then let the interlock reject any interruption that arrived during those reads.
        let focused = target_pair(window).is_ok_and(|(app, found)| {
            let app = app.as_CFTypeRef() as AXUIElementRef;
            let focus = copy_attr(app, "AXFocusedWindow");
            press_has_focus(&ax_win, &found, focus.as_ref(), attr_bool(app, "AXFrontmost"))
        });
        let window_frame = attr_frame(ax_win.as_CFTypeRef() as AXUIElementRef);
        // The fresh target_pair above bound this same element to the server's number.
        // Never turn a missing or ambiguous match into a successful press.
        let window_number = focused.then_some(i64::from(window.id));
        if !focused {
            return Ok(Pressed::Another);
        }
        let owner = copy_attr(element, "AXWindow");
        let sent = receiver::press(
            &ax_win,
            owner.as_ref(),
            attr_bool(element, "AXEnabled"),
            || meant(&Found { window_number, window_frame, element: identity }) && scene::uninterrupted(),
            || {
                let action = CFString::from_static_string("AXPress");
                unsafe { AXUIElementPerformAction(element, action.as_concrete_TypeRef()) }
            },
        );
        match sent {
            None => Ok(Pressed::Another),
            Some(K_AX_ERROR_SUCCESS) => Ok(Pressed::Done),
            Some(err) => Err(format!("AXPress failed on window {} (AXError {err})", window.id)),
        }
    }

    fn press_has_focus<T: PartialEq>(walked: &T, shared: &T, focused: Option<&T>, frontmost: Option<bool>) -> bool {
        frontmost == Some(true) && walked == shared && focused == Some(shared)
    }

    fn unique_target(entries: impl Iterator<Item = (Option<i64>, bool)>, id: i64) -> Option<usize> {
        let mut exact = entries.enumerate().filter(|(_, (number, _))| *number == Some(id));
        let (index, (_, aligned)) = exact.next()?;
        (id > 0 && aligned && exact.next().is_none()).then_some(index)
    }

    // AXWindowNumber is optional on AppKit windows. A timeout, malformed value or
    // lost permission must not count as an unsupported attribute.
    fn optional_number(element: AXUIElementRef) -> Result<Option<i64>, String> {
        const ATTRIBUTE_UNSUPPORTED: AXError = -25205;
        let key = CFString::from_static_string("AXWindowNumber");
        let mut out: CFTypeRef = std::ptr::null();
        let err = unsafe { AXUIElementCopyAttributeValue(element, key.as_concrete_TypeRef(), &mut out) };
        if err == ATTRIBUTE_UNSUPPORTED { return Ok(None) }
        if err == K_AX_ERROR_SUCCESS && !out.is_null() {
            let value = unsafe { CFType::wrap_under_create_rule(out) };
            if let Some(n) = value.downcast::<CFNumber>().and_then(|v| v.to_i64()) {
                return Ok(Some(n));
            }
        }
        Err("Could not verify the accessibility window".to_string())
    }

    fn aligned(w: &Window, (x, y, width, height): (f64, f64, f64, f64)) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() <= 2.0;
        w.width > 0.0 && w.height > 0.0 && width > 0.0 && height > 0.0
            && near(x, w.x) && near(y, w.y) && near(width, w.width) && near(height, w.height)
    }

    // Only the window server can confirm that the original ID is still live.
    // Reject even a single replacement with the same title, owner and position.
    fn server_confirms(w: &Window, rows: &[Window]) -> bool {
        let mut matching = rows.iter().filter(|row| row.pid == w.pid && row.layer == w.layer
            && aligned(w, (row.x, row.y, row.width, row.height)));
        w.id != 0 && w.pid > 0 && !w.title.trim().is_empty()
            && matching.next().is_some_and(|one| one.id == w.id && one.title == w.title && one.app == w.app && one.alpha > 0.05)
            && matching.next().is_none()
    }

    fn verified_index(entries: &[(Option<i64>, bool)], w: &Window, verify: impl FnOnce(usize) -> bool) -> Option<usize> {
        if let Some(index) = unique_target(entries.iter().copied(), i64::from(w.id)) {
            return Some(index);
        }
        if entries.iter().any(|(id, _)| *id == Some(i64::from(w.id))) { return None }
        let mut matches = entries.iter().enumerate().filter(|(_, (_, same))| *same);
        let (index, (id, _)) = matches.next()?;
        (id.is_none() && matches.next().is_none() && verify(index)).then_some(index)
    }

    // A sheet may own the keyboard while AXFocusedWindow still names its parent.
    // Inspect only direct child roles, without reading any dialog content.
    fn unobstructed(element: AXUIElementRef) -> bool {
        const ATTRIBUTE_UNSUPPORTED: AXError = -25205;
        const NO_VALUE: AXError = -25212;
        let key = CFString::from_static_string("AXChildren");
        let mut out: CFTypeRef = std::ptr::null();
        let err = unsafe { AXUIElementCopyAttributeValue(element, key.as_concrete_TypeRef(), &mut out) };
        if matches!(err, ATTRIBUTE_UNSUPPORTED | NO_VALUE) { return true }
        if err != K_AX_ERROR_SUCCESS || out.is_null() { return false }
        let children = unsafe { CFType::wrap_under_create_rule(out) };
        let Some(array) = children.downcast::<CFArray>() else { return false };
        array.iter().all(|item| {
            !(*item).is_null() && attr_string(*item as AXUIElementRef, "AXRole")
                .is_some_and(|role| !matches!(role.as_str(), "AXSheet" | "AXDialog" | "AXWindow"))
        })
    }

    fn target_pair(window: &Window) -> Result<(CFType, CFType), String> {
        if window.pid <= 0 {
            return Err(format!("{} has no process to bring to the front", window.app));
        }
        let app_ptr = unsafe { AXUIElementCreateApplication(window.pid) };
        if app_ptr.is_null() {
            return Err(format!("could not reach {} (pid {}) through Accessibility", window.app, window.pid));
        }
        let app = unsafe { CFType::wrap_under_create_rule(app_ptr as CFTypeRef) };
        let candidates = candidates_of(&app, window)?;
        let mut entries = Vec::with_capacity(candidates.len());
        for one in &candidates {
            let element = one.as_CFTypeRef() as AXUIElementRef;
            let number = optional_number(element)?;
            let frame = attr_frame(element);
            entries.push((number, frame.is_some_and(|f| aligned(window, f))));
        }
        let index = verified_index(&entries, window, |i| {
            let element = candidates[i].as_CFTypeRef() as AXUIElementRef;
            attr_string(element, "AXTitle").as_deref() == Some(window.title.as_str())
                && super::super::windows_on_screen().is_ok_and(|rows| server_confirms(window, &rows))
        }).ok_or_else(|| format!("Cannot identify the shared window in {}", window.app))?;
        let found = candidates[index].clone();
        if !unobstructed(found.as_CFTypeRef() as AXUIElementRef) {
            return Err(format!("Cannot identify the shared window in {}", window.app));
        }
        if !scene::uninterrupted() {
            return Err("Mouse or keyboard input interrupted the action".into());
        }
        Ok((app, found))
    }

    pub fn window_focused(window: &Window) -> bool {
        target_pair(window).is_ok_and(|(app, found)| copy_attr(app.as_CFTypeRef() as AXUIElementRef, "AXFocusedWindow").as_ref() == Some(&found))
    }

    /// Keep the exact accessibility element through the asynchronous change of focus. A sibling has the same process id.
    pub fn bring_forward(window: &Window, wanted: &dyn Fn() -> bool) -> Result<impl Fn() -> bool, String> {
        let (app, found) = target_pair(window)?;
        let current = || wanted() && target_pair(window).is_ok_and(|(_, one)| one == found) && wanted();
        if !current() {
            return Err("The shared window changed".into());
        }
        let attribute = CFString::from_static_string("AXFrontmost");
        let err = unsafe {
            AXUIElementSetAttributeValue(app.as_CFTypeRef() as AXUIElementRef, attribute.as_concrete_TypeRef(), CFBoolean::true_value().as_CFTypeRef())
        };
        if err != K_AX_ERROR_SUCCESS {
            return Err(format!("{} would not come to the front (AXError {err})", window.app));
        }
        if !current() {
            return Err("The shared window changed".into());
        }
        let action = CFString::from_static_string("AXRaise");
        let err = unsafe { AXUIElementPerformAction(found.as_CFTypeRef() as AXUIElementRef, action.as_concrete_TypeRef()) };
        if err != K_AX_ERROR_SUCCESS {
            return Err(format!("{} could not raise the shared window (AXError {err})", window.app));
        }
        let selected = window.clone();
        Ok(move || {
            target_pair(&selected).is_ok_and(|(_, now)| now == found)
                && copy_attr(app.as_CFTypeRef() as AXUIElementRef, "AXFocusedWindow").as_ref() == Some(&found)
        })
    }

    #[cfg(test)]
    mod focus_tests {
        use super::{press_has_focus, unique_target, server_confirms, verified_index, Window};

        #[test]
        fn an_unnumbered_ax_window_requires_one_live_server_match() {
            let w = Window { id: 7, pid: 3, app: "Reader".into(), title: "Budget".into(), layer: 0,
                alpha: 1.0, x: 8.0, y: 0.0, width: 900.0, height: 600.0 };
            let ax = [(None, true)];
            let pick = |entries: &[(Option<i64>, bool)], rows: &[Window]| {
                verified_index(entries, &w, |_| server_confirms(&w, rows))
            };
            let one = std::slice::from_ref(&w);
            assert_eq!(pick(&ax, one), Some(0));
            assert_eq!(pick(&[(None, true), (None, true)], one), None);
            assert_eq!(pick(&[(Some(8), true)], one), None);
            assert_eq!(pick(&[(Some(7), false), (None, true)], one), None);
            assert_eq!(pick(&ax, &[]), None);
            assert_eq!(pick(&ax, &[w.clone(), Window { id: 8, ..w.clone() }]), None);
            assert_eq!(pick(&ax, &[Window { id: 8, ..w.clone() }]), None);
            assert_eq!(pick(&ax, &[Window { pid: 4, ..w.clone() }]), None);
            assert_eq!(pick(&ax, &[Window { title: "Other".into(), ..w.clone() }]), None);
            assert_eq!(pick(&ax, &[Window { y: 30.0, ..w.clone() }]), None);
        }

        #[test]
        fn a_window_still_selected_in_a_background_app_cannot_be_pressed() {
            assert!(press_has_focus(&7, &7, Some(&7), Some(true)));
            for frontmost in [Some(false), None] {
                assert!(!press_has_focus(&7, &7, Some(&7), frontmost));
            }
            assert!(!press_has_focus(&7, &7, Some(&8), Some(true)));
            assert!(!press_has_focus(&7, &8, Some(&8), Some(true)));
            assert!(!press_has_focus(&7, &7, None, Some(true)));
        }

        #[test]
        fn a_sibling_cannot_stand_in_for_the_shared_window() {
            let pick = |entries: &[(Option<i64>, bool)]| unique_target(entries.iter().copied(), 7);
            assert_eq!(pick(&[(Some(8), true)]), None);
            assert_eq!(pick(&[(None, true), (None, true)]), None);
            assert_eq!(pick(&[(None, true), (Some(7), true)]), Some(1));
            assert_eq!(pick(&[(Some(7), true), (Some(7), false)]), None);
            assert_eq!(pick(&[(None, false), (None, true)]), None);
            assert_eq!(pick(&[(Some(7), false)]), None);
        }
    }
}
