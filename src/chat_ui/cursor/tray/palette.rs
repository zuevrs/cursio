//! The hues of the parts of a context: one for each part, the same in the bar, the legend and the report, and the same from one opening of the tray to the next.
//!
//! The eight that an agent's context is usually made of have a hue of their own, as the owner's reference has them (a grey prompt, violet tools, green rules, amber skills, pink servers, blue helpers, a red
//! summary and a coral conversation), each in a light and a dark form that read on the ground of either theme. What no category covers (`Other`) is a neutral, lighter than the prompt's grey. A part that an
//! agent has of its own (omp's `System context`) takes the next of a few more hues, in the order of its id among the others of its kind, so that two of them are never alike. The blue of the effort
//! control is its own and stands for nothing here.

use crate::chat::parts::Known;
use crate::theme::{Appearance, Theme};
use gpui_kit::{Hsla, rgb};

/// One hue as it is for a light ground and for a dark one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Hue {
    light: u32,
    dark: u32,
}

impl Hue {
    const fn new(light: u32, dark: u32) -> Hue {
        Hue { light, dark }
    }

    /// The hue in the form that the theme's ground wants.
    pub(in crate::chat_ui) fn on(self, theme: &Theme) -> Hsla {
        let hex = match theme.appearance {
            Appearance::Light => self.light,
            Appearance::Dark => self.dark,
        };
        rgb(hex).into()
    }

    #[cfg(test)]
    fn hex(self, appearance: Appearance) -> u32 {
        match appearance {
            Appearance::Light => self.light,
            Appearance::Dark => self.dark,
        }
    }
}

const SYSTEM_PROMPT: Hue = Hue::new(0x858890, 0xa5a5a5);
const TOOLS: Hue = Hue::new(0x8660df, 0xb092ff);
const RULES: Hue = Hue::new(0x1ca76a, 0x42c983);
const SKILLS: Hue = Hue::new(0xe19308, 0xf5a11a);
const MCP: Hue = Hue::new(0xe05299, 0xff6fa4);
const SUBAGENTS: Hue = Hue::new(0x448cea, 0x70aeff);
const SUMMARIZED: Hue = Hue::new(0xe34851, 0xff6464);
const CONVERSATION: Hue = Hue::new(0xef7042, 0xff8058);
/// What no category covers: a neutral that is lighter than the prompt's grey on a light ground and darker than it on a dark one.
const OTHER: Hue = Hue::new(0xc4c7ce, 0x646870);

/// What a part of an agent's own takes, one after the other: a teal, a lime, a brown and a sand. A fifth is given the first again.
const OWN: [Hue; 4] = [Hue::new(0x12a3a8, 0x3cc8cd), Hue::new(0x7aa61f, 0xa6d44f), Hue::new(0x9c6b45, 0xcf9a72), Hue::new(0xb9a64a, 0xdccb6a)];

/// The hue of a category that every agent has, or none for one that an agent has of its own.
fn known(id: &str) -> Option<Hue> {
    Some(match id {
        Known::SYSTEM_PROMPT => SYSTEM_PROMPT,
        Known::TOOLS => TOOLS,
        Known::RULES => RULES,
        Known::SKILLS => SKILLS,
        Known::MCP => MCP,
        Known::SUBAGENTS => SUBAGENTS,
        Known::SUMMARIZED => SUMMARIZED,
        Known::CONVERSATION => CONVERSATION,
        Known::OTHER => OTHER,
        _ => return None,
    })
}

/// The hue of each of `ids`, in their order: the known ones by what they are, the rest in the order of their ids among the rest, so that what an agent has of its own keeps its hue for as
/// long as the same parts are there, whatever order the agent said them in.
pub(in crate::chat_ui) fn hues(ids: &[&str]) -> Vec<Hue> {
    let mut own: Vec<&str> = ids.iter().copied().filter(|id| known(id).is_none()).collect();
    own.sort_unstable();
    own.dedup();
    ids.iter().map(|id| known(id).unwrap_or_else(|| OWN[own.iter().position(|other| other == id).unwrap_or(0) % OWN.len()])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lab(hex: u32) -> [f64; 3] {
        let channel = |shift: u32| {
            let value = f64::from((hex >> shift) & 255) / 255.0;
            if value > 0.04045 { ((value + 0.055) / 1.055).powf(2.4) } else { value / 12.92 }
        };
        let (r, g, b) = (channel(16), channel(8), channel(0));
        let (x, y, z) = ((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047, 0.2126 * r + 0.7152 * g + 0.0722 * b, (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883);
        let f = |t: f64| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
        [116.0 * f(y) - 16.0, 500.0 * (f(x) - f(y)), 200.0 * (f(y) - f(z))]
    }

    fn apart(a: u32, b: u32) -> f64 {
        let (a, b) = (lab(a), lab(b));
        a.iter().zip(&b).map(|(one, other)| (one - other).powi(2)).sum::<f64>().sqrt()
    }

    #[test]
    fn the_parts_that_every_agent_has_are_told_apart_by_their_hue_in_both_themes() {
        let ids = [Known::SYSTEM_PROMPT, Known::TOOLS, Known::RULES, Known::SKILLS, Known::MCP, Known::SUBAGENTS, Known::SUMMARIZED, Known::CONVERSATION, Known::OTHER, "x-a", "x-b", "x-c", "x-d"];
        let all = hues(&ids);
        for appearance in [Appearance::Light, Appearance::Dark] {
            for (one, first) in all.iter().enumerate() {
                for (other, second) in all.iter().enumerate().skip(one + 1) {
                    // The owner's own summary and conversation are 24 apart in the light form and 19 in the dark: nothing of ours is nearer than that.
                    assert!(apart(first.hex(appearance), second.hex(appearance)) >= 18.0, "{} and {} in {appearance:?}", ids[one], ids[other]);
                }
            }
        }
    }

    #[test]
    fn the_hues_are_the_owners_for_the_eight_and_stay_where_a_part_is_left_out() {
        let eight = [Known::SYSTEM_PROMPT, Known::TOOLS, Known::RULES, Known::SKILLS, Known::MCP, Known::SUBAGENTS, Known::SUMMARIZED, Known::CONVERSATION];
        let all = hues(&eight);
        assert_eq!(all[0].hex(Appearance::Light), 0x858890);
        assert_eq!(all[7].hex(Appearance::Dark), 0xff8058);
        // A hue belongs to the part and not to the place it stands in.
        assert_eq!(hues(&[Known::MCP, Known::RULES]), vec![all[4], all[2]]);
    }

    #[test]
    fn a_part_of_an_agents_own_keeps_its_hue_whatever_order_it_was_said_in_and_two_of_them_are_never_alike() {
        let one = hues(&["x-system-context", Known::TOOLS, "x-plugins"]);
        let other = hues(&["x-plugins", "x-system-context"]);
        assert_eq!(one[0], other[1]);
        assert_eq!(one[2], other[0]);
        assert_ne!(one[0], one[2]);
        assert_eq!(hues(&["x-a", "x-a"]), vec![OWN[0], OWN[0]], "one id is one hue");
    }
}
