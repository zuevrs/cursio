//! The `chart` and `diagram` nodes of a plugin's document: what kind they are and what colours the series of a chart have. What a node says and where its parts stand is `tsp::plots`, with its own tests.

use super::*;
use crate::theme::Appearance;

#[test]
fn chart_and_diagram_are_shapes_of_their_own_and_the_hello_claims_neither() {
    assert_eq!(shape("chart"), Shape::Chart);
    assert_eq!(shape("diagram"), Shape::Diagram);
    assert!(!tsp::KINDS.contains(&"chart") && !tsp::KINDS.contains(&"diagram"), "no program of a pane is told that this window draws them: omp's own `chart` is not read");
}

#[test]
fn the_series_of_a_chart_are_in_the_hues_of_the_theme_and_the_first_six_differ() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        let colours: Vec<Hsla> = (0..6).map(|at| series_colour(&theme, at)).collect();
        for (at, colour) in colours.iter().enumerate() {
            assert!(theme.project.contains(colour), "series {at} has a hue that a Project has");
            assert!(colours.iter().skip(at + 1).all(|other| other != colour), "series {at} has a hue of its own");
        }
        assert_eq!(series_colour(&theme, 6), series_colour(&theme, 0), "the seventh begins again, and never goes off the list");
        assert_eq!(series_colour(&theme, usize::MAX), series_colour(&theme, usize::MAX % 6));
    }
}
