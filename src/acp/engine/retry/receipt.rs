//! Evidence for a lost result belongs to one send. Keep no copy of the answer.
#[derive(Default)]
pub(super) struct Receipt {
    visible: bool,
    warned: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Loss {
    Unknown,
    Partial,
}

impl Receipt {
    pub(super) fn visible(&self) -> bool {
        self.visible
    }

    pub(super) fn observe(&mut self, words: &str) {
        self.visible |= !words.trim().is_empty();
    }

    pub(super) fn loss(&mut self) -> Option<Loss> {
        if self.warned {
            return None;
        }
        self.warned = true;
        Some(if self.visible { Loss::Partial } else { Loss::Unknown })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_loss_per_send() {
        let mut receipt = Receipt::default();
        receipt.observe(" \n");
        assert_eq!(receipt.loss(), Some(Loss::Unknown));
        assert_eq!(receipt.loss(), None);
        let mut next = Receipt::default();
        next.observe("62");
        next.observe(" ");
        assert_eq!(next.loss(), Some(Loss::Partial));
        assert_eq!(next.loss(), None);
    }
}
