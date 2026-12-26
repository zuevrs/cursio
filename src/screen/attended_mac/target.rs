//! Geometry belongs to a particular look. Only the server number can identify a target.
pub(super) fn unique<T>(windows: &[T], id: u32, number: impl Fn(&T) -> u32) -> Option<&T> {
    let mut matching = windows.iter().filter(|window| number(window) == id);
    let first = matching.next()?;
    (id != 0 && matching.next().is_none()).then_some(first)
}

pub(super) fn matches_ax(id: u32, number: Option<i64>, expected: [f64; 4], observed: Option<[f64; 4]>) -> bool {
    id != 0 && number == Some(i64::from(id))
        && observed.is_none_or(|bounds| bounds.into_iter().zip(expected).all(|(a, b)| (a - b).abs() <= 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_unique_nonzero_number_selects_a_row() {
        let rows = [(0, 1), (12, 1), (12, 2), (112, 3)];
        let select = |id| unique(&rows, id, |row| row.0);
        assert_eq!(select(112), Some(&rows[3]));
        for id in [0, 12, 2] {
            assert_eq!(select(id), None);
        }
    }

    #[test]
    fn moving_needs_new_bounds_and_bounds_never_identify_a_replacement() {
        let old = [0., 0., 400., 400.];
        let now = [-800., 40., 800., 800.];
        assert!(!matches_ax(42, Some(42), old, Some(now)));
        assert!(matches_ax(42, Some(42), now, Some(now)));
        for number in [None, Some(142), Some(-1)] {
            assert!(!matches_ax(42, number, now, Some(now)));
        }
    }
}
