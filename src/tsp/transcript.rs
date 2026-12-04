//! The rows of the transcript of a surface: what `main` holds, and what the program put beside the three regions, with a long column read into the rows it
//! holds. It reads the surface and nothing of a window, so the tests of the host ask for it where there is none; `tsp_view` draws the rows it names.

use super::Surface;

/// A `col` with more children than this is not one row of the transcript but as many as it has: only the rows that are in sight
/// are made, however long the column is.
pub(crate) const WIDE: usize = 48;

/// The rows of the transcript: what `main` holds, and what the program put beside the three regions, with a long column read
/// into the rows it holds.
pub fn transcript(surface: &Surface) -> Vec<String> {
    fn rows(surface: &Surface, id: &str, depth: usize, out: &mut Vec<String>) {
        let Some(node) = surface.nodes.get(id) else { return };
        if node.hidden() {
            return;
        }
        if node.kind == "col" && node.children.len() > WIDE && depth < 4 {
            for child in &node.children {
                rows(surface, child, depth + 1, out);
            }
        } else {
            out.push(id.to_string());
        }
    }
    let mut out = Vec::new();
    let Some(root) = surface.nodes.get(&surface.id) else { return out };
    for child in &root.children {
        match child.as_str() {
            "main" => {
                if let Some(main) = surface.nodes.get("main") {
                    for row in &main.children {
                        rows(surface, row, 0, &mut out);
                    }
                }
            }
            "dock" | "layer" => {}
            other => rows(surface, other, 0, &mut out),
        }
    }
    out
}
