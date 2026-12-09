//! What the first screen shows in a window as low as the smallest and as narrow as a phone's: its marks stand in even rows, and the line that says why
//! Continue was refused is in the first view and not under the fade.

use super::*;

/// The marks that a frame drew, row by row: the marks that stand at one height are a row, the top row first.
fn rows_of_marks(shown: &BTreeMap<String, [f32; 4]>) -> Vec<Vec<String>> {
    let mut marks: Vec<(&String, &[f32; 4])> = shown.iter().filter(|(name, _)| name.starts_with("welcome-mark-")).collect();
    marks.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]).then(a.1[0].total_cmp(&b.1[0])));
    let mut rows: Vec<(f32, Vec<String>)> = Vec::new();
    for (name, &[_, top, _, _]) in marks {
        match rows.last_mut() {
            Some((row_top, row)) if (top - *row_top).abs() < 2.0 => row.push(name.clone()),
            _ => rows.push((top, vec![name.clone()])),
        }
    }
    rows.into_iter().map(|(_, row)| row).collect()
}

#[gpui_kit::test]
fn the_marks_stand_in_even_rows_and_no_agent_is_left_alone_on_the_last_one_at_any_width(cx: &mut TestAppContext) {
    for size in [WIDE, LOW, NARROW, (420.0, 700.0), (360.0, 700.0)] {
        for count in [13_usize, 12, 11, 10, 9, 8, 7] {
            let rows: Vec<Row> = every_agent_ready().into_iter().take(count).collect();
            let (_guard, handle, _view) = welcome_window(cx, rows, None, size);
            let shown = rows_of_marks(&spots(cx, handle));
            let sizes: Vec<usize> = shown.iter().map(Vec::len).collect();
            assert_eq!(sizes.iter().sum::<usize>(), count, "{count} marks at {size:?}: {shown:?}");
            if sizes.len() > 1 {
                assert!(sizes.iter().all(|&marks| marks >= 2), "a mark stands alone at {size:?} with {count}: {sizes:?}");
                assert!(sizes.windows(2).all(|pair| pair[0] >= pair[1] && pair[0] - pair[1] <= 1), "the rows are not even at {size:?} with {count}: {sizes:?}");
            }
        }
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_line_that_says_why_continue_was_refused_is_in_the_first_view_of_the_lowest_window(cx: &mut TestAppContext) {
    let (home, places) = home_where_claude_cannot_be_written("refused-low");
    if can_write_where_it_should_not(&home) {
        finish(&home);
        return;
    }
    // Every agent is here, so that the marks fill the low window and the line of why comes under them, below what the body shows.
    let (_guard, handle, view) = welcome_window(cx, every_agent_ready(), Some(places), LOW);
    click(cx, handle, &view, "welcome-next");
    spots(cx, handle);
    let shown = spots(cx, handle);
    let [_, title_top, _, title_height] = shown["welcome-title"];
    // The body ends where what stands under it begins: the line that names the dots, which stands with the switch, or the switch's row less the margin above it (8 in a low window) where there is no
    // such line. The fade over its foot dims the last `FADE` points of it.
    let [_, row_top, _, _] = shown["welcome-switch-words"];
    let body_foot = shown.get("welcome-legend").map_or(row_top - 8.0, |legend| legend[1]);
    // The first of the lines: the one the screen scrolled to.
    let (name, &[_, top, _, height]) = shown
        .iter()
        .filter(|(name, _)| name.starts_with("welcome-failed-"))
        .min_by(|a, b| a.1[1].total_cmp(&b.1[1]))
        .unwrap_or_else(|| panic!("no line of why is drawn: {:?}", shown.keys().collect::<Vec<_>>()));
    assert!(
        top >= title_top + title_height - 1.0 && top + height <= body_foot - FADE + 1.0,
        "{name} stands from {top} to {} and what is clear of the fades is from {} to {}",
        top + height,
        title_top + title_height,
        body_foot - FADE
    );
    finish(&home);
}
