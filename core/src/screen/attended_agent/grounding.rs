//! Suggestions for a checked picture. Only accessibility nodes have selectors.
//! A text center still needs a fresh visual proposal and host approval.
use super::super::scoped::{Node, is_secure_role, looks_secret, says_secret};
use super::super::context::label_key;
use crate::screen::ocr::TextHit;
use serde_json::{Value, json};

impl TextHit {
    /// Both Vision and Windows boxes use fractions of the source image.
    pub fn center(&self) -> Option<(f64, f64)> {
        if self.text.trim().is_empty() || !(0.0..=1.0).contains(&self.confidence) { return None }
        let axis = |start: f64, length: f64| {
            (start >= 0.0 && length > 0.0 && start + length <= 1.0).then_some(start + length / 2.0)
        };
        Some((axis(self.x, self.width)?, axis(self.y, self.height)?))
    }
}

fn label(node: &Node) -> Option<&str> {
    let name = node.name.trim();
    let text = if name.is_empty() { node.label.as_deref()?.trim() } else { name };
    (!text.is_empty()).then_some(text)
}

pub(super) fn needs_ocr(nodes: &[Node]) -> bool {
    // Even a complete toolbar says nothing about a canvas below it.
    !nodes.iter().any(|n| n.protected || is_secure_role(&n.role))
}

/// Keep distinct controls and repeated lines in reading order. Even a disabled
/// AX control must not become a coordinate suggestion through its text.
pub(super) fn merge(nodes: &[Node], hits: &[TextHit]) -> Vec<Value> {
    if !needs_ocr(nodes) { return Vec::new() }
    let mut targets: Vec<_> = nodes.iter().filter_map(|node| {
        let text = label(node)?;
        Some(json!({"source":"ax","id":node.id,"role":node.role,"text":text,"enabled":node.enabled,"focused":node.focused}))
    }).collect();
    let names: std::collections::HashSet<_> = nodes.iter()
        .flat_map(|node| std::iter::once(node.name.as_str()).chain(node.label.as_deref()))
        .map(label_key).collect();
    for hit in hits.iter().take(32) {
        let Some((u, v)) = hit.center() else { continue };
        let key = label_key(&hit.text);
        if looks_secret(&hit.text) || says_secret(&hit.text) || names.contains(&key) { continue }
        if hits.iter().filter(|other| label_key(&other.text) == key).count() != 1 {
            targets.push(json!({"source":"ocr","text":hit.text,"ambiguous":true}));
            continue;
        }
        targets.push(json!({"source":"ocr","text":hit.text,"at":{"u":u,"v":v},"confidence":hit.confidence}));
    }
    targets
}

/// Read only the filtered, bounded lines of the approved picture.
pub(super) fn line(value: &Value) -> Option<TextHit> {
    Some(TextHit {
        text: value["text"].as_str()?.into(), confidence: value["confidence"].as_f64()? as f32,
        x: value["x"].as_f64()?, y: value["y"].as_f64()?,
        width: value["width"].as_f64()?, height: value["height"].as_f64()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str) -> Node {
        Node { id: "e1".into(), name: name.into(), role: "Button".into(), parent: None,
            toggle: None, label: None, focused: false, enabled: false, protected: false }
    }

    fn hit(text: &str) -> TextHit {
        TextHit { text: text.into(), x: 0.25, y: 0., width: 0.5, height: 0.25, confidence: 0.9 }
    }

    #[test]
    fn sparse_tree_preserves_selectors_and_adds_only_missing_centers() {
        let targets = merge(&[node("Save"), node(" ")], &[hit(" save "), hit("Open"), hit("Open")]);
        assert_eq!(targets.len(), 3);
        assert_eq!(targets[0]["id"], "e1");
        assert!(targets[0].get("at").is_none());
        // A repeated label cannot identify either point.
        assert!(targets[1]["at"].is_null() && targets[2]["ambiguous"] == true);
        assert!(targets[1].get("id").is_none());
    }

    #[test]
    fn a_toolbar_does_not_hide_canvas_targets_but_protection_still_blocks_them() {
        let mut nodes = ["A", "B", "C", ""].map(node);
        assert!(needs_ocr(&nodes));
        nodes[3].label = Some("D".into());
        // Static canvas text and disabled controls cannot stand in for interactive targets.
        assert!(needs_ocr(&nodes));
        for n in &mut nodes { n.enabled = true; n.role = "AXStaticText".into(); }
        assert!(needs_ocr(&nodes));
        assert_eq!(merge(&nodes, &[hit("Open")])[4]["source"], "ocr");
        for n in &mut nodes { n.role = "Button".into(); }
        // A full toolbar can coexist with controls drawn into a canvas.
        assert!(needs_ocr(&nodes));
        assert_eq!(merge(&nodes, &[hit("Export")])[4]["at"], json!({"u":0.5,"v":0.125}));
        nodes[0].protected = true;
        assert!(!needs_ocr(&nodes[..1]));
        assert!(merge(&nodes[..1], &[hit("Open")]).is_empty());
    }

    #[test]
    fn five_buttons_search_and_canvas_keep_export_only_as_a_visual_hint() {
        let mut nodes = ["One","Two","Three","Four","Five","Search",""].map(node);
        for n in &mut nodes { n.enabled = true; }
        nodes[5].role = "Edit".into();
        nodes[6].role = "Canvas".into();
        let targets = merge(&nodes, &[hit("Export"), hit("Search")]);
        assert_eq!(targets.len(), 7);
        assert_eq!(targets[6]["source"], "ocr");
        assert_eq!(targets[6]["text"], "Export");
        assert!(targets[6].get("id").is_none());
        nodes[5].protected = true;
        assert!(merge(&nodes, &[hit("Export")]).is_empty());
    }

    #[test]
    fn canvas_lines_respect_disabled_labels_ties_and_native_password_roles() {
        let mut nodes = ["One", "Two", "Three", "Four", "Save as"].map(node);
        for n in &mut nodes[..4] { n.enabled = true; }
        let hits = [hit("SAVE  AS"), hit("Export"), hit("Open file"), hit("open\nfile")];
        let targets = merge(&nodes, &hits);
        assert_eq!(targets.len(), 8);
        assert_eq!(targets[5]["text"], "Export");
        assert!(targets[5]["at"].is_object());
        assert!(targets[6..].iter().all(|t| t["ambiguous"] == true && t.get("at").is_none()));
        for role in ["PasswordBox", "AXSecureTextField"] {
            nodes[4].role = role.into();
            assert!(merge(&nodes, &hits).is_empty());
        }
    }

    #[test]
    fn invalid_boxes_and_secret_lines_are_never_suggestions() {
        for x in [f64::NAN, f64::INFINITY, -0.5, 0.6] {
            assert!(merge(&[], &[TextHit { x, ..hit("Open") }]).is_empty());
        }
        assert!(merge(&[], &[hit("Password"), hit(" "), TextHit { height: 0., ..hit("Open") }]).is_empty());
    }
}
