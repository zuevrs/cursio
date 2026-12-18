//! The row in front of the one list in each of the sixteen schemes, Light ones included (`build131_tab_list_computers_and_eye`, t4). The row in front is one flat step of
//! the list's own ground towards the text (`design::selected`, `SELECTED_STEP`), and the older test of this folder's parent asked it to stand off the ground by more
//! than 1.04 only of the Dark schemes (a Light one was let go with `|| Light`), because the study that came before this measured the Dark scheme only. This measures every
//! scheme the same way, as the web counts contrast (`theme::contrast`, the ratio of the two luminances each lifted by 0.05): the row in front over the ground it stands on,
//! and the title's ink on the row. The table is printed by `cargo test the_row_in_front_stands_off_the_list -- --nocapture`, and with the line that broke on a failure.
//! The count of schemes is no longer sixteen (there are twenty-five); the line is held for every one of them.

use crate::design::{self, Tone, fill};
use crate::theme::{Appearance, Theme, contrast};

/// The least that the row in front stands off the list, as a ratio of luminances: under it a step is one that an eye cannot tell from none.
const STEP_LEAST: f32 = 1.04;
/// The least that the title's ink reads on the row in front: the web's level for text of this size.
const TITLE_LEAST: f32 = 4.5;

/// One scheme as the list wears it: its id, its look, the row in front over the list, the row pointed at over the list, the title's ink on the row in front and the
/// quieter second line's ink on it.
struct Measured {
    id: &'static str,
    look: Appearance,
    selected: f32,
    hovered: f32,
    title: f32,
    second: f32,
}

fn measured() -> Vec<Measured> {
    crate::theme::schemes::all()
        .iter()
        .map(|scheme| {
            let theme = Theme::from_scheme(scheme);
            let ground = fill(&theme, Tone::Ground);
            // As the list paints the row in front: a wash of the text's ink over the list (`design::picked_tab`, lighter than a pick since A1572), and what the words stand on is that over the ground.
            let lit = crate::theme::over(design::picked_tab(&theme), ground);
            Measured {
                id: scheme.id,
                look: theme.appearance,
                selected: contrast(lit, ground),
                hovered: contrast(design::hover(&theme, Tone::Ground), ground),
                title: contrast(theme.text, lit),
                second: contrast(theme.text_dim, lit),
            }
        })
        .collect()
}

#[test]
fn the_row_in_front_stands_off_the_list_by_a_step_in_every_scheme_light_ones_included_and_its_title_reads_on_it() {
    let table = measured();
    assert!(table.len() >= 16, "the table is of every scheme that there is, and there are never fewer than the sixteen it began with");
    // The table is what `--nocapture` prints, for a report; a failure prints it with the line that broke.
    let mut all = format!("{:<18} {:<6} {:>9} {:>10} {:>9} {:>10}\n", "scheme", "look", "row/list", "hover/list", "title/row", "second/row");
    for row in &table {
        all.push_str(&format!("{:<18} {:<6} {:>9.3} {:>10.3} {:>9.2} {:>10.2}\n", row.id, format!("{:?}", row.look), row.selected, row.hovered, row.title, row.second));
    }
    eprintln!("{all}");
    for row in &table {
        assert!(row.selected >= STEP_LEAST, "{} ({:?}): the row in front is {:.3} from the list, under the {STEP_LEAST} that a step must be\n{all}", row.id, row.look, row.selected);
        assert!(row.title >= TITLE_LEAST, "{} ({:?}): the title on the row in front is {:.2} : 1, under {TITLE_LEAST}\n{all}", row.id, row.look, row.title);
        assert!(row.second >= TITLE_LEAST, "{} ({:?}): the second line on the row in front is {:.2} : 1, under {TITLE_LEAST}\n{all}", row.id, row.look, row.second);
        assert!(row.selected > row.hovered, "{} ({:?}): the row in front ({:.3}) is no further from the list than the row pointed at ({:.3})\n{all}", row.id, row.look, row.selected, row.hovered);
    }
    // Both looks are in the table: a table of Dark ones alone would say nothing of Light.
    assert!(table.iter().any(|row| row.look == Appearance::Light) && table.iter().any(|row| row.look == Appearance::Dark));
}

#[test]
fn the_step_that_picks_lies_between_the_step_that_points_and_the_step_that_presses_on_both_looks() {
    // The pick of a light look is softer than a dark look's (his word of 2026-12-09), and on neither is it the pointer's or the press's: the three stay in this order.
    use crate::theme::{HOVER_STEP, PRESSED_STEP, selected_step};
    for look in [Appearance::Light, Appearance::Dark] {
        let step = selected_step(look);
        assert!(HOVER_STEP < step && step < PRESSED_STEP, "{look:?}: a pick of {step} is not between {HOVER_STEP} and {PRESSED_STEP}");
    }
    assert!(selected_step(Appearance::Light) <= selected_step(Appearance::Dark), "a light look is never picked harder than a dark one");
}

#[test]
fn the_tab_in_front_is_filled_lighter_than_a_pick_and_still_over_a_pointed_one_and_lets_the_glass_show_through() {
    // The order of the three is the request (a lighter active fill), not a number: the pointer's wash, then the tab in front, then what a pick is everywhere else.
    use crate::theme::{HOVER_STEP, selected_step};
    for look in [Appearance::Light, Appearance::Dark] {
        let step = design::picked_tab_step(look);
        assert!(HOVER_STEP < step && step < selected_step(look), "{look:?}: a tab in front of {step} is not between {HOVER_STEP} and {}", selected_step(look));
    }
    // A wash in every scheme, the dark Glass ones included: a solid fill stood out of the list as a block there.
    for scheme in crate::theme::schemes::all() {
        let theme = Theme::from_scheme(scheme);
        assert!(design::picked_tab(&theme).a < 1.0, "{}: the tab in front is a solid fill", scheme.id);
    }
}
