//! A click belongs to one comparison, even if Cancel and Review reopen
//! exactly the same bytes. Retaining an old button must not renew consent.
use std::rc::Rc;

pub(super) struct Preview<T> {
    pub(super) source: Rc<T>,
}

impl<T> Preview<T> {
    pub(super) fn begin(source: &Rc<T>, edits: &[(usize, String)], count: usize) -> Option<Rc<Self>> {
        // Never allow confirmation of a subset of the replacements.
        if edits.is_empty() || edits.last()?.0 >= count || edits.windows(2).any(|pair| pair[0].0 >= pair[1].0) {
            return None;
        }
        Some(Rc::new(Self { source: source.clone() }))
    }

    pub(super) fn active(self: &Rc<Self>, current: Option<&Rc<Self>>, disk: Option<&Rc<T>>) -> bool {
        current.is_some_and(|now| Rc::ptr_eq(self, now)) && disk.is_some_and(|now| Rc::ptr_eq(&self.source, now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_and_reopened_reviews_reject_old_clicks_even_for_equal_content() {
        let disk = Rc::new(String::from("delta"));
        let edits = [(1, "north".into()), (3, "west".into())];
        let first = Preview::begin(&disk, &edits, 4).unwrap();
        assert!(first.active(Some(&first), Some(&disk)));
        assert!(!first.active(None, Some(&disk)));
        let next = Preview::begin(&disk, &edits, 4).unwrap();
        assert!(!first.active(Some(&next), Some(&disk)));
        assert!(!next.active(Some(&next), Some(&Rc::new((*disk).clone()))));
        assert!(!next.active(Some(&next), None));
        assert!(next.active(Some(&next), Some(&disk)));
    }

    #[test]
    fn no_partial_comparison_for_missing_duplicate_or_reordered_rows() {
        for positions in [vec![], vec![0, 3], vec![1, 1], vec![2, 0], vec![usize::MAX]] {
            let edits = positions.into_iter().map(|at| (at, "proposal".into())).collect::<Vec<_>>();
            assert!(Preview::begin(&Rc::new(()), &edits, 3).is_none());
        }
    }
}
