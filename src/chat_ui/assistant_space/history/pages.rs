//! Keep offsets only. Back and retry must read under the current grant again.
#[derive(Clone, Copy)]
pub(super) enum Turn {
    Back,
    Next,
    Retry,
}

#[derive(Clone, Default)]
pub(super) struct Pages<T = usize> {
    prior: Vec<T>,
    current: T,
    pub(super) reload: bool,
}

impl<T: Copy + Ord> Pages<T> {
    pub(super) fn start(&mut self) -> T {
        self.reload = false;
        self.current
    }

    pub(super) fn destination(&self, turn: Turn, next: Option<T>) -> Option<T> {
        if self.reload {
            return None;
        }
        match turn {
            Turn::Back => self.prior.last().copied(),
            Turn::Next => next.filter(|&offset| offset > self.current),
            Turn::Retry => Some(self.current),
        }
    }

    pub(super) fn turn(&mut self, turn: Turn, next: Option<T>) -> bool {
        let Some(offset) = self.destination(turn, next) else { return false };
        match turn {
            Turn::Back => { self.prior.pop(); }
            Turn::Next => self.prior.push(self.current),
            Turn::Retry => {}
        }
        self.current = offset;
        self.reload = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uneven_batches_return_to_the_last_read_and_retry_in_place() {
        let mut pages = Pages::default();
        for offset in [1, 33, 38, 70] {
            assert!(pages.turn(Turn::Next, Some(offset)));
            assert!(!pages.turn(Turn::Next, Some(offset + 1)));
            assert_eq!(pages.start(), offset);
            assert!(!pages.turn(Turn::Next, Some(offset)));
            assert!(pages.turn(Turn::Retry, None));
            assert_eq!(pages.start(), offset);
        }
        assert!(!pages.turn(Turn::Next, None));
        for offset in [38, 33, 1, 0] {
            assert!(pages.turn(Turn::Back, None));
            assert_eq!(pages.start(), offset);
        }
        assert!(!pages.turn(Turn::Back, None));
    }
}
