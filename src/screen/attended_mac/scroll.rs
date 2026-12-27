//! A line is one native step of the area's own vertical bar. A successful
//! AX return alone says nothing about movement (including at either end).
use super::{AxNode, field::Delivery};

pub(super) fn lines(value: i64) -> Option<i64> {
    (value != 0 && value.unsigned_abs() <= super::super::attended::MOST_LINES as u64).then_some(value)
}

pub(crate) fn same_area(original: &AxNode, live: &AxNode) -> bool {
    live.role == "AXScrollArea" && live.role == original.role && live.subrole == original.subrole
        && !live.is_secure() && live.enabled == Some(true) && live.enabled == original.enabled
        && live.frame.is_some() && live.frame == original.frame && live.focused == original.focused
        && live.title == original.title && live.description == original.description
}

pub(super) fn eligible(mut roots: &[AxNode], path: &[usize], original: &AxNode) -> bool {
    let Some((&last, parents)) = path.split_last() else { return false };
    for &index in parents {
        let Some(parent) = roots.get(index) else { return false };
        if parent.is_secure() || parent.enabled == Some(false) { return false }
        roots = &parent.children;
    }
    roots.get(last).is_some_and(|area| same_area(original, area))
}

#[derive(PartialEq, Debug)]
pub(crate) struct Position {
    pub min: f64,
    pub value: f64,
    pub max: f64,
}

impl Position {
    fn valid(&self) -> bool {
        self.min.is_finite() && self.max.is_finite() && self.min < self.max
            && (self.min..=self.max).contains(&self.value)
    }
}

/// Retain the receiver and keyboard owner across all steps. Once a send
/// was attempted even a subsequent refusal is a possible partial effect.
pub(crate) fn run<T: PartialEq>(
    count: i64,
    mut sample: impl FnMut(bool) -> Option<(T, Position)>,
    mut send: impl FnMut(&T, bool) -> bool,
) -> Delivery {
    let Some(count) = lines(count) else { return Delivery::Blocked };
    let down = count > 0;
    let mut previous = None;
    for _ in 0..count.unsigned_abs() {
        let failure = if previous.is_some() { Delivery::Unconfirmed } else { Delivery::Blocked };
        let Some((receiver, before)) = sample(previous.is_some()) else { return failure };
        if !before.valid() || previous.as_ref().is_some_and(|(who, at)| who != &receiver || at != &before)
            || before.value == if down { before.max } else { before.min }
        {
            return failure;
        }
        if !send(&receiver, down) { return Delivery::Unconfirmed }
        let Some((same, after)) = sample(true) else { return Delivery::Unconfirmed };
        if same != receiver || !after.valid() || before.min != after.min || before.max != after.max
            || !(if down { after.value > before.value } else { after.value < before.value })
        {
            return Delivery::Unconfirmed;
        }
        previous = Some((receiver, after));
    }
    Delivery::Verified
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn position(value: f64) -> Position {
        Position { min: -5., max: 12., value }
    }

    #[test]
    fn a_stale_or_protected_container_cannot_redirect_the_step() {
        let area = AxNode {
            role: "AXScrollArea".into(), enabled: Some(true), frame: Some((5., 9., 30., 40.)),
            ..AxNode::default()
        };
        let mut parent = AxNode { role: "AXGroup".into(), children: vec![area.clone()], ..AxNode::default() };
        let valid = |parent: &AxNode| eligible(std::slice::from_ref(parent), &[0, 0], &area);
        assert!(valid(&parent));
        parent.subrole = Some("AXSecureTextField".into());
        assert!(!valid(&parent));
        parent.subrole = None;
        parent.enabled = Some(false);
        assert!(!valid(&parent));
        parent.enabled = Some(true);
        parent.children[0].role = "AXSlider".into();
        assert!(!valid(&parent));
        parent.children[0] = area.clone();
        parent.children[0].frame = Some((3., 9., 30., 40.));
        assert!(!valid(&parent));
        parent.children[0] = area.clone();
        parent.children[0].focused = true;
        assert!(!valid(&parent));
        parent.children[0].focused = false;
        assert!(valid(&parent));
        assert!(!eligible(&[parent], &[0, usize::MAX], &area));
    }

    #[test]
    fn every_step_requires_positive_evidence_and_a_live_grant() {
        let value = Cell::new(2.);
        let owner = ("assistant", 32, 5, 19);
        let sample = |_| Some((owner, position(value.get())));
        let step = |_: &_, down| {
            value.set(value.get() + if down { 1. } else { -1. });
            true
        };
        for count in [-4, 6, -2] {
            assert_eq!(run(count, sample, step), Delivery::Verified);
        }
        assert_eq!(value.get(), 2.);
        for invalid in [0, i64::MIN, i64::MAX, super::super::super::attended::MOST_LINES + 1] {
            assert_eq!(run(invalid, sample, step), Delivery::Blocked);
        }
        for changed in [("other", 32, 5, 19), ("assistant", 31, 5, 19), ("assistant", 32, 4, 19), ("assistant", 32, 5, 18)] {
            assert_eq!(run(3, |after| Some((if after { changed } else { owner }, position(value.get()))), step), Delivery::Unconfirmed);
        }
        assert_eq!(value.get(), 6.);
        assert_eq!(run(2, |after| (!after).then(sample_value), |_, _| true), Delivery::Unconfirmed);
        fn sample_value() -> ((), Position) { ((), position(1.)) }
        assert_eq!(run(2, sample, |_, _| true), Delivery::Unconfirmed);
        assert_eq!(run(-1, sample, |_, _| step(&owner, true)), Delivery::Unconfirmed);
        assert_eq!(run(1, sample, |_, _| false), Delivery::Unconfirmed);
        assert_eq!(run(-2, sample, step), Delivery::Verified);
    }

    #[test]
    fn malformed_ranges_limits_and_partial_delivery_stop_without_retry() {
        for bad in [f64::NAN, f64::INFINITY, -6., 12., 13.] {
            assert_eq!(run(1, |_| Some(((), position(bad))), |_, _| panic!()), Delivery::Blocked);
        }
        let mut samples = [position(10.), position(11.), position(12.)].into_iter();
        let mut sent = 0;
        assert_eq!(run(2, |_| Some(((), samples.next()?)), |_, _| { sent += 1; true }), Delivery::Unconfirmed);
        assert_eq!(sent, 1);
        let mut changed = [position(1.), Position { max: 13., ..position(2.) }].into_iter();
        assert_eq!(run(1, |_| Some(((), changed.next()?)), |_, _| true), Delivery::Unconfirmed);
    }
}
