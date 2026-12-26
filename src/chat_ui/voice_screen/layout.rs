//! Reserve space for the call controls and any pending screen decision.
pub(super) fn preview_height(height: f32, deciding: bool) -> f32 {
    let reserved = if deciding { 520.0 } else { 350.0 };
    let available = (height - reserved).max(0.0);
    if deciding && available < 100.0 {
        return 0.0;
    }
    (height * 0.52).min(available).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decision_can_displace_the_preview_without_ending_the_share() {
        assert_eq!(preview_height(480.0, true), 0.0);
        assert!(preview_height(480.0, false) > 0.0);
        assert!(preview_height(900.0, true) > 0.0);
    }

    #[test]
    fn asking_never_enlarges_the_picture() {
        for height in 1..1600 {
            let height = height as f32;
            assert!(preview_height(height, true) <= preview_height(height, false));
        }
    }
}
