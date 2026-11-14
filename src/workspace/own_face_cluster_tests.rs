//! When the discs of tabs lie over one another each shows one letter of its agent's monogram, and that is the first whole cluster of it, never
//! the first `char` of one (b132: `own_face` took `chars().take(1)`, so an agent called by a family of emoji showed one man of it).

use super::*;

fn agent_called(name: &str) -> rail::Agent {
    rail::Agent {
        key: (None, 1),
        name: name.to_string(),
        seat: None,
        place: None,
        look: rail::Look::Idle,
        message: None,
        task: None,
        activity: None,
        for_secs: 0,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        how: None,
        plan: None,
        gone: None,
    }
}

fn letters_of(face: widgets::Face) -> String {
    match face {
        widgets::Face::Initials(letters) => letters,
        _ => panic!("a name that no logo is known for is told by its letters"),
    }
}

#[test]
fn the_one_letter_of_a_disc_under_another_is_a_whole_cluster() {
    let clusters = [
        ("a flag", "\u{1F1F7}\u{1F1FA}", "\u{1F1F7}\u{1F1FA}"),
        ("a family", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}"),
        ("a letter with its accent", "e\u{301}", "E\u{301}"),
        ("a key cap", "1\u{fe0f}\u{20e3}", "1\u{fe0f}\u{20e3}"),
    ];
    for (what, cluster, capital) in clusters {
        let agent = agent_called(&format!("{cluster}qq"));
        assert_eq!(letters_of(own_face(Some(&agent), true)), capital, "{what}: the one letter of a disc that lies under another");
        assert_eq!(letters_of(own_face(Some(&agent), false)), format!("{capital}Q"), "{what}: both letters of a disc on its own");
    }
}
