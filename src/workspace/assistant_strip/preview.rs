//! Stable priority within a narrow strip. Reserve the counter before placing the last face.
pub const FACE: f32 = 20.0;
pub const GAP: f32 = 4.0;

pub fn rank(needs: bool, unread: bool, working: bool) -> u8 {
    if needs { 0 } else if unread { 1 } else if working { 2 } else { 3 }
}

pub fn fit(count: usize, width: f32) -> usize {
    let slots = ((width + GAP) / (FACE + GAP)) as usize;
    if count <= slots { return count }
    let counter = 12.0 + 8.0 * count.to_string().len() as f32;
    ((width - counter) / (FACE + GAP)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urgency_wins_and_ties_keep_their_order() {
        let facts = [(false,false,false), (false,true,true), (true,true,false), (false,false,true), (false,true,false)];
        let mut order = [0,1,2,3,4];
        order.sort_by_key(|&i| { let (n,u,w) = facts[i]; rank(n,u,w) });
        assert_eq!(order, [2,1,4,3,0]);
    }

    #[test]
    fn overflow_never_displaces_the_counter() {
        for count in 0..150 {
            for width in 0..400 {
                let shown = fit(count, width as f32);
                assert!(shown <= count);
                if shown > 0 && shown < count {
                    assert!(shown as f32 * (FACE + GAP) + 12.0 + 8.0 * (count - shown).to_string().len() as f32 <= width as f32);
                }
            }
        }
    }
}
