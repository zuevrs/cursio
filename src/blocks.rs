//! Box-drawing and block characters, drawn as shapes, plus re-exports of command-block
//! smart output lenses and error packaging (`cmdblocks`).
//!
//! Fonts draw these glyphs as tall as the font, not as tall as the cell, so
//! with any extra line spacing the lines of a frame come apart between rows
//! (lazygit, htop and every TUI border show it). Painting them as
//! rectangles that fill the cell exactly makes them join up.

pub use crate::cmdblocks::{OutputLens, apply_lens};
#[cfg(test)]
use crate::cmdblocks::{detect_lens, package_error_for_agent};
use gpui_kit::{Bounds, Hsla, PathBuilder, Pixels, Window, fill, point, px, size};

#[allow(unused_imports)]
pub use crate::tsp_cards::{
    Card as TspCard, Node as TspNode, NodeStatus as TspNodeStatus, Session as TspSession,
    format_elapsed as format_tsp_elapsed, phase_counts as tsp_phase_counts, project_nodes as project_tsp_nodes,
};

pub fn handles(ch: char) -> bool {
    match ch {
        '\u{2571}'..='\u{2573}' => false,
        '\u{2500}'..='\u{257f}' | '\u{2580}'..='\u{259f}' => true,
        _ => false,
    }
}

/// Up, right, down, left: 0 nothing, 1 light, 2 heavy, 3 double.
const LINES: [[u8; 4]; 128] = [
    [0, 1, 0, 1], [0, 2, 0, 2], [1, 0, 1, 0], [2, 0, 2, 0], // 2500
    [0, 1, 0, 1], [0, 2, 0, 2], [1, 0, 1, 0], [2, 0, 2, 0], // 2504
    [0, 1, 0, 1], [0, 2, 0, 2], [1, 0, 1, 0], [2, 0, 2, 0], // 2508
    [0, 1, 1, 0], [0, 2, 1, 0], [0, 1, 2, 0], [0, 2, 2, 0], // 250C
    [0, 0, 1, 1], [0, 0, 1, 2], [0, 0, 2, 1], [0, 0, 2, 2], // 2510
    [1, 1, 0, 0], [1, 2, 0, 0], [2, 1, 0, 0], [2, 2, 0, 0], // 2514
    [1, 0, 0, 1], [1, 0, 0, 2], [2, 0, 0, 1], [2, 0, 0, 2], // 2518
    [1, 1, 1, 0], [1, 2, 1, 0], [2, 1, 1, 0], [1, 1, 2, 0], // 251C
    [2, 1, 2, 0], [2, 2, 1, 0], [1, 2, 2, 0], [2, 2, 2, 0], // 2520
    [1, 0, 1, 1], [1, 0, 1, 2], [2, 0, 1, 1], [1, 0, 2, 1], // 2524
    [2, 0, 2, 1], [2, 0, 1, 2], [1, 0, 2, 2], [2, 0, 2, 2], // 2528
    [0, 1, 1, 1], [0, 1, 1, 2], [0, 2, 1, 1], [0, 2, 1, 2], // 252C
    [0, 1, 2, 1], [0, 1, 2, 2], [0, 2, 2, 1], [0, 2, 2, 2], // 2530
    [1, 1, 0, 1], [1, 1, 0, 2], [1, 2, 0, 1], [1, 2, 0, 2], // 2534
    [2, 1, 0, 1], [2, 1, 0, 2], [2, 2, 0, 1], [2, 2, 0, 2], // 2538
    [1, 1, 1, 1], [1, 1, 1, 2], [1, 2, 1, 1], [1, 2, 1, 2], // 253C
    [2, 1, 1, 1], [1, 1, 2, 1], [2, 1, 2, 1], [2, 1, 1, 2], // 2540
    [2, 2, 1, 1], [1, 1, 2, 2], [1, 2, 2, 1], [2, 2, 1, 2], // 2544
    [1, 2, 2, 2], [2, 1, 2, 2], [2, 2, 2, 1], [2, 2, 2, 2], // 2548
    [0, 1, 0, 1], [0, 2, 0, 2], [1, 0, 1, 0], [2, 0, 2, 0], // 254C
    [0, 3, 0, 3], [3, 0, 3, 0], [0, 3, 1, 0], [0, 1, 3, 0], // 2550
    [0, 3, 3, 0], [0, 0, 1, 3], [0, 0, 3, 1], [0, 0, 3, 3], // 2554
    [1, 3, 0, 0], [3, 1, 0, 0], [3, 3, 0, 0], [1, 0, 0, 3], // 2558
    [3, 0, 0, 1], [3, 0, 0, 3], [1, 3, 1, 0], [3, 1, 3, 0], // 255C
    [3, 3, 3, 0], [1, 0, 1, 3], [3, 0, 3, 1], [3, 0, 3, 3], // 2560
    [0, 3, 1, 3], [0, 1, 3, 1], [0, 3, 3, 3], [1, 3, 0, 3], // 2564
    [3, 1, 0, 1], [3, 3, 0, 3], [1, 3, 1, 3], [3, 1, 3, 1], // 2568
    [3, 3, 3, 3], [0, 1, 1, 0], [0, 0, 1, 1], [1, 0, 0, 1], // 256C
    [1, 1, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], // 2570
    [0, 0, 0, 1], [1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], // 2574
    [0, 0, 0, 2], [2, 0, 0, 0], [0, 2, 0, 0], [0, 0, 2, 0], // 2578
    [0, 2, 0, 1], [1, 0, 2, 0], [0, 1, 0, 2], [2, 0, 1, 0], // 257C
];

/// Paints the character into the cell. Returns false when it is not one this
/// module knows, so the caller can leave it to the font.
pub fn paint(window: &mut Window, cell: Bounds<Pixels>, ch: char, color: Hsla) -> bool {
    let code = ch as u32;
    if (0x2580..=0x259f).contains(&code) {
        paint_block(window, cell, code, color);
        return true;
    }
    if !handles(ch) {
        return false;
    }
    if let Some(segments) = dashed_segments(cell, ch) {
        for seg in segments {
            window.paint_quad(fill(seg, color));
        }
        return true;
    }
    let arms = LINES[(code - 0x2500) as usize];
    if matches!(code, 0x256d..=0x2570) {
        paint_rounded(window, cell, code, color);
        return true;
    }
    paint_lines(window, cell, arms, color);
    true
}

/// Returns the broken dash rectangles for the 2-, 3-, and 4-dash box-drawing characters
/// (`U+2504..=U+250B` and `U+254C..=U+254F`), aligned on the same cell centreline as solid lines.
fn dashed_segments(cell: Bounds<Pixels>, ch: char) -> Option<Vec<Bounds<Pixels>>> {
    let (dashes, vertical, weight): (usize, bool, u8) = match ch as u32 {
        0x2504 => (3, false, 1),
        0x2505 => (3, false, 2),
        0x2506 => (3, true, 1),
        0x2507 => (3, true, 2),
        0x2508 => (4, false, 1),
        0x2509 => (4, false, 2),
        0x250a => (4, true, 1),
        0x250b => (4, true, 2),
        0x254c => (2, false, 1),
        0x254d => (2, false, 2),
        0x254e => (2, true, 1),
        0x254f => (2, true, 2),
        _ => return None,
    };
    let x0 = f32::from(cell.origin.x);
    let y0 = f32::from(cell.origin.y);
    let w = f32::from(cell.size.width);
    let h = f32::from(cell.size.height);
    let (cx, cy) = (x0 + w / 2.0, y0 + h / 2.0);
    let t = thickness(weight);

    let mut out = Vec::with_capacity(dashes);
    if vertical {
        let slot = h / dashes as f32;
        let len = (slot * 0.6).max(1.0);
        let pad = (slot - len) * 0.5;
        let x = cx - t / 2.0;
        for i in 0..dashes {
            let y = y0 + i as f32 * slot + pad;
            out.push(Bounds::new(point(px(x), px(y)), size(px(t), px(len))));
        }
    } else {
        let slot = w / dashes as f32;
        let len = (slot * 0.6).max(1.0);
        let pad = (slot - len) * 0.5;
        let y = cy - t / 2.0;
        for i in 0..dashes {
            let x = x0 + i as f32 * slot + pad;
            out.push(Bounds::new(point(px(x), px(y)), size(px(len), px(t))));
        }
    }
    Some(out)
}

fn rect(window: &mut Window, x: f32, y: f32, w: f32, h: f32, color: Hsla) {
    window.paint_quad(fill(
        Bounds::new(point(px(x), px(y)), size(px(w), px(h))),
        color,
    ));
}

fn paint_block(window: &mut Window, cell: Bounds<Pixels>, code: u32, color: Hsla) {
    let x = f32::from(cell.origin.x);
    let y = f32::from(cell.origin.y);
    let w = f32::from(cell.size.width);
    let h = f32::from(cell.size.height);
    let (hw, hh) = (w / 2.0, h / 2.0);

    match code {
        0x2580 => rect(window, x, y, w, hh, color),
        0x2581..=0x2588 => {
            let n = (code - 0x2580) as f32 / 8.0;
            rect(window, x, y + h * (1.0 - n), w, h * n, color);
        }
        0x2589..=0x258f => {
            let n = (0x2590 - code) as f32 / 8.0;
            rect(window, x, y, w * n, h, color);
        }
        0x2590 => rect(window, x + hw, y, hw, h, color),
        0x2591 => rect(window, x, y, w, h, color.opacity(0.25)),
        0x2592 => rect(window, x, y, w, h, color.opacity(0.5)),
        0x2593 => rect(window, x, y, w, h, color.opacity(0.75)),
        0x2594 => rect(window, x, y, w, h / 8.0, color),
        0x2595 => rect(window, x + w * 7.0 / 8.0, y, w / 8.0, h, color),
        0x2596..=0x259f => {
            // Quadrants: upper left, upper right, lower left, lower right.
            let parts: [bool; 4] = match code {
                0x2596 => [false, false, true, false],
                0x2597 => [false, false, false, true],
                0x2598 => [true, false, false, false],
                0x2599 => [true, false, true, true],
                0x259a => [true, false, false, true],
                0x259b => [true, true, true, false],
                0x259c => [true, true, false, true],
                0x259d => [false, true, false, false],
                0x259e => [false, true, true, false],
                _ => [false, true, true, true],
            };
            for (i, on) in parts.into_iter().enumerate() {
                if on {
                    let qx = x + if i % 2 == 1 { hw } else { 0.0 };
                    let qy = y + if i >= 2 { hh } else { 0.0 };
                    rect(window, qx, qy, hw, hh, color);
                }
            }
        }
        _ => {}
    }
}

fn thickness(weight: u8) -> f32 {
    match weight {
        2 => 2.0,
        _ => 1.0,
    }
}

fn paint_lines(window: &mut Window, cell: Bounds<Pixels>, arms: [u8; 4], color: Hsla) {
    let x0 = f32::from(cell.origin.x);
    let y0 = f32::from(cell.origin.y);
    let w = f32::from(cell.size.width);
    let h = f32::from(cell.size.height);
    let (cx, cy) = (x0 + w / 2.0, y0 + h / 2.0);
    let [up, right, down, left] = arms;

    let reach = |a: u8, b: u8| -> f32 {
        [a, b]
            .into_iter()
            .map(|weight| match weight {
                0 => 0.0,
                3 => 1.5,
                w => thickness(w) / 2.0,
            })
            .fold(0.0, f32::max)
    };
    let vertical_reach = reach(left, right);
    let horizontal_reach = reach(up, down);

    let strokes = |weight: u8| -> Vec<(f32, f32)> {
        match weight {
            3 => vec![(-1.0, 1.0), (1.0, 1.0)],
            0 => vec![],
            w => vec![(0.0, thickness(w))],
        }
    };

    for (offset, t) in strokes(up) {
        rect(window, cx + offset - t / 2.0, y0, t, cy - y0 + vertical_reach, color);
    }
    for (offset, t) in strokes(down) {
        rect(window, cx + offset - t / 2.0, cy - vertical_reach, t, y0 + h - cy + vertical_reach, color);
    }
    for (offset, t) in strokes(left) {
        rect(window, x0, cy + offset - t / 2.0, cx - x0 + horizontal_reach, t, color);
    }
    for (offset, t) in strokes(right) {
        rect(window, cx - horizontal_reach, cy + offset - t / 2.0, x0 + w - cx + horizontal_reach, t, color);
    }
}

/// ╭ ╮ ╯ ╰: a quarter circle joining the middle of two edges.
fn paint_rounded(window: &mut Window, cell: Bounds<Pixels>, code: u32, color: Hsla) {
    let x0 = f32::from(cell.origin.x);
    let y0 = f32::from(cell.origin.y);
    let w = f32::from(cell.size.width);
    let h = f32::from(cell.size.height);
    let (cx, cy) = (x0 + w / 2.0, y0 + h / 2.0);
    let r = w.min(h) / 2.0;

    let (vertical_edge, vertical_end, curve_end, horizontal_edge) = match code {
        0x256d => (y0 + h, cy + r, cx + r, x0 + w),
        0x256e => (y0 + h, cy + r, cx - r, x0),
        0x256f => (y0, cy - r, cx - r, x0),
        _ => (y0, cy - r, cx + r, x0 + w),
    };

    let mut path = PathBuilder::stroke(px(1.0));
    path.move_to(point(px(cx), px(vertical_edge)));
    path.line_to(point(px(cx), px(vertical_end)));
    path.curve_to(point(px(curve_end), px(cy)), point(px(cx), px(cy)));
    path.line_to(point(px(horizontal_edge), px(cy)));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_block_packaging_includes_command_exit_code_cwd_and_last_fifty_lines() {
        let mut lines = Vec::new();
        for i in 1..=70 {
            lines.push(format!("output line {i}"));
        }
        let full_output = lines.join("\n");
        let packaged = package_error_for_agent(
            "cargo test --workspace",
            101,
            Some("/Users/dev/project"),
            Some(&full_output),
        );

        assert!(packaged.contains("`cargo test --workspace`"));
        assert!(packaged.contains("Exit code: 101"));
        assert!(packaged.contains("`/Users/dev/project`"));
        assert!(!packaged.contains("output line 20\n"));
        assert!(packaged.contains("output line 21\n"));
        assert!(packaged.contains("output line 70"));
    }

    #[test]
    fn detects_and_formats_structured_json_lens() {
        let compact = r#"{"status":"error","code":500,"details":{"retry":true,"items":[1,2,3]}}"#;
        assert_eq!(detect_lens(compact), Some(OutputLens::Json));
        let formatted = apply_lens(compact, OutputLens::Json);
        assert!(formatted.contains("  \"status\": \"error\""));
        assert!(formatted.contains("    \"retry\": true"));
        assert_eq!(detect_lens("hello world\nfinished in 0.2s"), None);
    }

    #[test]
    fn detects_and_folds_rust_python_and_js_stacktraces() {
        let rust_bt = "\
thread 'main' panicked at src/main.rs:14:5:
index out of bounds: the len is 2 but the index is 5
stack backtrace:
   0: rust_begin_unwind
             at /rustc/12345/library/std/src/panicking.rs:652:5
   1: core::panicking::panic_fmt
             at /rustc/12345/library/core/src/panicking.rs:72:14
   2: my_app::process_items
             at ./src/main.rs:14:5
   3: std::rt::lang_start::{{closure}}
             at /rustc/12345/library/std/src/rt.rs:171:18";
        assert_eq!(detect_lens(rust_bt), Some(OutputLens::Stacktrace));
        let folded_rust = apply_lens(rust_bt, OutputLens::Stacktrace);
        assert!(folded_rust.contains("my_app::process_items"));
        assert!(folded_rust.contains("./src/main.rs:14:5"));
        assert!(folded_rust.contains("runtime/library frames folded"));
        assert!(!folded_rust.contains("rust_begin_unwind"));

        let js_bt = "\
TypeError: Cannot read properties of undefined (reading 'id')
    at renderUser (/app/src/user.js:42:13)
    at processTicksAndRejections (node:internal/process/task_queues:95:5)
    at Layer.handle (/app/node_modules/express/lib/router/layer.js:95:5)";
        assert_eq!(detect_lens(js_bt), Some(OutputLens::Stacktrace));
        let folded_js = apply_lens(js_bt, OutputLens::Stacktrace);
        assert!(folded_js.contains("renderUser (/app/src/user.js:42:13)"));
        assert!(folded_js.contains("runtime/library frames folded"));
        assert!(!folded_js.contains("node:internal/process/task_queues"));

        let py_bt = "\
Traceback (most recent call last):
  File \"/app/.venv/lib/python3.12/site-packages/flask/app.py\", line 1473, in wsgi_app
    response = self.full_dispatch_request()
  File \"/app/main.py\", line 19, in index
    return 1 / 0
ZeroDivisionError: division by zero";
        assert_eq!(detect_lens(py_bt), Some(OutputLens::Stacktrace));
        let folded_py = apply_lens(py_bt, OutputLens::Stacktrace);
        assert!(folded_py.contains("File \"/app/main.py\", line 19, in index"));
        assert!(folded_py.contains("ZeroDivisionError: division by zero"));
        assert!(folded_py.contains("runtime/library frames folded"));
    }

    #[test]
    fn dashed_box_drawing_characters_return_broken_segments_for_two_three_and_four_dash_families() {
        let cell = Bounds::new(point(px(10.0), px(20.0)), size(px(12.0), px(24.0)));
        // Solid horizontal and vertical remain None so `paint_lines` draws them unbroken.
        assert!(dashed_segments(cell, '\u{2500}').is_none());
        assert!(dashed_segments(cell, '\u{2502}').is_none());

        // 2-dash horizontal light (U+254C) and heavy (U+254D).
        let h2_light = dashed_segments(cell, '\u{254c}').expect("2-dash light horizontal");
        let h2_heavy = dashed_segments(cell, '\u{254d}').expect("2-dash heavy horizontal");
        assert_eq!(h2_light.len(), 2);
        assert_eq!(h2_heavy.len(), 2);
        assert_eq!(h2_light[0].size.height, px(1.0));
        assert_eq!(h2_heavy[0].size.height, px(2.0));
        assert!(h2_light[0].origin.x + h2_light[0].size.width < h2_light[1].origin.x, "gap between dashes");
        assert_eq!(h2_light[0].origin.y, px(20.0 + 12.0 - 0.5), "aligned on horizontal centreline");
        assert_eq!(h2_heavy[0].origin.y, px(20.0 + 12.0 - 1.0), "heavy aligned on horizontal centreline");

        // 3-dash horizontal light (U+2504) and vertical heavy (U+2507).
        let h3 = dashed_segments(cell, '\u{2504}').expect("3-dash light horizontal");
        let v3_heavy = dashed_segments(cell, '\u{2507}').expect("3-dash heavy vertical");
        assert_eq!(h3.len(), 3);
        assert_eq!(v3_heavy.len(), 3);
        assert_eq!(v3_heavy[0].size.width, px(2.0));
        assert_eq!(v3_heavy[0].origin.x, px(10.0 + 6.0 - 1.0), "aligned on vertical centreline");
        assert!(v3_heavy[0].origin.y + v3_heavy[0].size.height < v3_heavy[1].origin.y);

        // 4-dash horizontal heavy (U+2509) and vertical light (U+250A).
        let h4_heavy = dashed_segments(cell, '\u{2509}').expect("4-dash heavy horizontal");
        let v4_light = dashed_segments(cell, '\u{250a}').expect("4-dash light vertical");
        assert_eq!(h4_heavy.len(), 4);
        assert_eq!(v4_light.len(), 4);
        assert_eq!(v4_light[0].size.width, px(1.0));
        assert!(v4_light[2].origin.y + v4_light[2].size.height < v4_light[3].origin.y);
    }
}
