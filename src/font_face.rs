//! The face of a family that the text of the panes is set in (`font.style`): a face as a font menu names it (`Regular`, `Light Italic`, `Book`), what such a
//! name asks of the text system, and which faces a family has. The text system picks a face by a weight and a lean and never by its name, so a name here is
//! the nearest thing to choosing the face itself: the weight that face is drawn at, and whether its letters lean.

use crate::config::FontWeight;

/// What a face asks of the text system: how heavy it is and whether its letters lean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    pub weight: FontWeight,
    pub italic: bool,
}

/// How the names of faces say a weight, and the number each stands for. A name is read with its case, spaces, hyphens and underscores taken out, so
/// `Extra Light`, `extra-light` and `ExtraLight` are one word.
const WEIGHT_WORDS: [(&str, u16); 17] = [
    ("thin", 100),
    ("hairline", 100),
    ("extralight", 200),
    ("ultralight", 200),
    ("light", 300),
    ("regular", 400),
    ("normal", 400),
    ("book", 400),
    ("roman", 400),
    ("medium", 500),
    ("semibold", 600),
    ("demibold", 600),
    ("bold", 700),
    ("extrabold", 800),
    ("ultrabold", 800),
    ("heavy", 800),
    ("black", 900),
];

/// The words that say the letters lean.
const LEANING_WORDS: [&str; 3] = ["italic", "oblique", "slanted"];

/// The face a name asks for, or none when it is no face's name. Only the weight and the lean are read from it: a name with no weight word in it (`Italic`) is the
/// regular weight, so `Regular`, `Book` and `Roman` are all 400.
pub fn parse(name: &str) -> Option<Face> {
    let mut rest: String = name.chars().filter(|ch| !matches!(ch, ' ' | '-' | '_' | '\t')).flat_map(char::to_lowercase).collect();
    if rest.is_empty() {
        return None;
    }
    let mut italic = false;
    // A leaning word is at either end (`Light Italic`, `Italic Light`), and may be stuck to the weight (`BoldItalic`).
    loop {
        if let Some(word) = LEANING_WORDS.iter().find(|word| rest.ends_with(**word)) {
            rest.truncate(rest.len() - word.len());
        } else if let Some(word) = LEANING_WORDS.iter().find(|word| rest.starts_with(**word)) {
            rest.replace_range(..word.len(), "");
        } else {
            break;
        }
        italic = true;
    }
    let number = if rest.is_empty() { 400 } else { WEIGHT_WORDS.iter().find(|(word, _)| *word == rest)?.1 };
    let (weight, _) = FontWeight::from_number(f64::from(number))?;
    Some(Face { weight, italic })
}

/// The word that a menu says for a weight, for the nearest hundred.
pub fn weight_word(number: u16) -> &'static str {
    match ((number + 50) / 100).clamp(1, 9) {
        1 => "Thin",
        2 => "Extra Light",
        3 => "Light",
        4 => "Regular",
        5 => "Medium",
        6 => "Semibold",
        7 => "Bold",
        8 => "Extra Bold",
        _ => "Black",
    }
}

/// A face's name as the file keeps it: `Regular`, `Italic`, `Light`, `Light Italic`, `Bold Italic` ... What `parse` reads back is the same face.
pub fn name_of(face: Face) -> String {
    let number = face.weight.number();
    match (face.italic, (number + 50) / 100) {
        (false, _) => weight_word(number).to_string(),
        (true, 4) => "Italic".to_string(),
        (true, _) => format!("{} Italic", weight_word(number)),
    }
}

/// The weights the text system is asked about to find the faces of a family.
const ASKED: [u16; 9] = [100, 200, 300, 400, 500, 600, 700, 800, 900];

/// The faces a family has, lightest first, upright ones and then leaning ones. `face(weight, italic)` is what the text system draws for that ask (anything
/// that tells two faces apart: its id), asked for each weight from 100 to 900 upright and leaning. A leaning ask that is answered by a face that an upright ask
/// gave means the family has no italic of its own: it is not a face. Each face is called by the weight that is its own among the asks that gave it, so asking
/// for that weight gets that face again.
pub fn faces_by<Id: PartialEq + Copy>(face: impl Fn(u16, bool) -> Id) -> Vec<Face> {
    let mut found: Vec<(Id, Vec<u16>, bool)> = Vec::new();
    for italic in [false, true] {
        for weight in ASKED {
            let id = face(weight, italic);
            if italic && found.iter().any(|(known, _, leaning)| !leaning && *known == id) {
                continue;
            }
            match found.iter_mut().find(|(known, _, leaning)| *known == id && *leaning == italic) {
                Some((_, asked, _)) => asked.push(weight),
                None => found.push((id, vec![weight], italic)),
            }
        }
    }
    let mut out = Vec::new();
    for italic in [false, true] {
        let group: Vec<&Vec<u16>> = found.iter().filter(|(_, _, leaning)| *leaning == italic).map(|(_, asked, _)| asked).collect();
        for asked in &group {
            let lighter = group.iter().any(|other| other[0] < asked[0]);
            let heavier = group.iter().any(|other| other[other.len() - 1] > asked[asked.len() - 1]);
            let number = called(asked, lighter, heavier);
            if let Some((weight, _)) = FontWeight::from_number(f64::from(number)) {
                out.push(Face { weight, italic });
            }
        }
    }
    out
}

/// The weight a face is called by, out of the asks that gave it (in order, none empty). The text system answers an ask with the face nearest to it, lighter
/// ones first below regular and heavier ones first above medium, so a face that has a neighbour keeps the asks on its own side of the neighbour:
/// where it has a lighter neighbour its least ask is its own weight, where it has a heavier one its greatest. The rest are 400 when it was asked for, 700
/// for the heaviest face that has it, and else the end that is nearer to regular.
fn called(asked: &[u16], lighter_beside: bool, heavier_beside: bool) -> u16 {
    let (least, most) = (asked[0], asked[asked.len() - 1]);
    if asked.contains(&400) {
        400
    } else if asked.contains(&500) && lighter_beside {
        // An ask for 500 goes to a face that is not lighter only when it is the face of exactly that weight.
        500
    } else if most <= 500 {
        if lighter_beside { least } else { most }
    } else if heavier_beside {
        most
    } else if asked.contains(&700) {
        700
    } else {
        least
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(number: u16, italic: bool) -> Face {
        Face { weight: FontWeight::from_number(f64::from(number)).unwrap().0, italic }
    }

    #[test]
    fn the_names_that_font_menus_give_to_faces_are_read_as_a_weight_and_a_lean() {
        for (name, number, italic) in [
            ("Regular", 400, false),
            ("regular", 400, false),
            ("Italic", 400, true),
            ("Oblique", 400, true),
            ("Roman", 400, false),
            ("Book", 400, false),
            ("Light", 300, false),
            ("Light Italic", 300, true),
            ("LightItalic", 300, true),
            ("Italic Light", 300, true),
            ("Extra Light", 200, false),
            ("extra-light italic", 200, true),
            ("ExtraLight", 200, false),
            ("Thin", 100, false),
            ("Medium", 500, false),
            ("Medium Italic", 500, true),
            ("Semi Bold", 600, false),
            ("SemiBold Italic", 600, true),
            ("Bold", 700, false),
            ("Bold Italic", 700, true),
            ("Extra Bold", 800, false),
            ("Heavy", 800, false),
            ("Black Oblique", 900, true),
            ("  Bold  ", 700, false),
        ] {
            assert_eq!(parse(name), Some(face(number, italic)), "{name:?}");
        }
        for name in ["", "   ", "Condensed", "Bold Condensed", "Fancy", "Italics", "Boldest", "400", "italic italic bold x"] {
            assert_eq!(parse(name), None, "{name:?} is no face's name");
        }
    }

    #[test]
    fn a_name_as_the_file_keeps_it_is_read_back_as_the_same_face() {
        for number in [100, 200, 300, 400, 500, 600, 700, 800, 900] {
            for italic in [false, true] {
                let want = face(number, italic);
                let name = name_of(want);
                assert_eq!(parse(&name), Some(want), "{name:?}");
            }
        }
        assert_eq!(name_of(face(400, false)), "Regular");
        assert_eq!(name_of(face(400, true)), "Italic");
        assert_eq!(name_of(face(300, true)), "Light Italic");
        assert_eq!(name_of(face(700, true)), "Bold Italic");
        // A number between two hundreds is called by the nearest one.
        assert_eq!(name_of(Face { weight: FontWeight::Custom(350), italic: false }), "Regular");
        assert_eq!(name_of(Face { weight: FontWeight::Custom(340), italic: false }), "Light");
    }

    /// What the text system answers: CSS's own order of looking (the one the Mac's font matching follows), over the weights a family has for its upright
    /// faces and for its leaning ones. The answer is `(weight, leaning)` of the face that was found, which is what tells one face from another.
    fn answers(upright: &'static [u16], leaning: &'static [u16]) -> impl Fn(u16, bool) -> (u16, bool) {
        move |asked, italic| {
            let from = if italic && !leaning.is_empty() { leaning } else { upright };
            let found = if from.contains(&asked) {
                asked
            } else if (400..=500).contains(&asked) {
                from.iter().copied().filter(|have| *have > asked && *have <= 500).min()
                    .or_else(|| from.iter().copied().filter(|have| *have < asked).max())
                    .or_else(|| from.iter().copied().filter(|have| *have > 500).min())
                    .unwrap()
            } else if asked < 400 {
                from.iter().copied().filter(|have| *have < asked).max().or_else(|| from.iter().copied().filter(|have| *have > asked).min()).unwrap()
            } else {
                from.iter().copied().filter(|have| *have > asked).min().or_else(|| from.iter().copied().filter(|have| *have < asked).max()).unwrap()
            };
            (found, italic && !leaning.is_empty())
        }
    }

    #[test]
    fn the_faces_of_a_family_are_found_by_asking_for_each_weight_and_are_called_by_the_weight_that_gets_them() {
        let names = |faces: Vec<Face>| faces.into_iter().map(name_of).collect::<Vec<_>>();
        // The four faces nearly every programming family has.
        assert_eq!(names(faces_by(answers(&[400, 700], &[400, 700]))), ["Regular", "Bold", "Italic", "Bold Italic"]);
        // A family with a regular and an italic only: bold and the weights around fall to the face it has.
        assert_eq!(names(faces_by(answers(&[400], &[400]))), ["Regular", "Italic"]);
        // A family with one face: no italic of its own is no face.
        assert_eq!(names(faces_by(answers(&[400], &[]))), ["Regular"]);
        // The whole ladder of a family that has every weight of a hundred step.
        let all: &'static [u16] = &[100, 200, 300, 400, 500, 600, 700, 800, 900];
        assert_eq!(
            names(faces_by(answers(all, &[]))),
            ["Thin", "Extra Light", "Light", "Regular", "Medium", "Semibold", "Bold", "Extra Bold", "Black"]
        );
        // Light, regular, medium and bold, each with its italic.
        assert_eq!(
            names(faces_by(answers(&[300, 400, 500, 700], &[300, 400, 500, 700]))),
            ["Light", "Regular", "Medium", "Bold", "Light Italic", "Italic", "Medium Italic", "Bold Italic"]
        );
        // A family whose lightest face is light and has a bold: the asks below light are the light face's.
        assert_eq!(names(faces_by(answers(&[300, 400, 700], &[]))), ["Light", "Regular", "Bold"]);
    }

    #[test]
    fn asking_for_the_weight_that_a_face_is_called_by_gets_a_face_of_its_own_and_every_face_that_can_be_got_is_in_the_list() {
        let sets: [(&'static [u16], &'static [u16]); 7] = [
            (&[400, 700], &[400, 700]),
            (&[300, 400, 500, 700], &[400]),
            (&[100, 300, 400, 600, 800], &[]),
            (&[200, 400, 900], &[200, 900]),
            (&[500], &[]),
            (&[400, 500], &[]),
            (&[400, 500, 600, 700], &[300]),
        ];
        for (upright, leaning) in sets {
            let ask = answers(upright, leaning);
            let faces = faces_by(&ask);
            let got: Vec<(u16, bool)> = faces.iter().map(|face| ask(face.weight.number(), face.italic)).collect();
            for (at, one) in got.iter().enumerate() {
                assert!(!got[..at].contains(one), "{upright:?} {leaning:?}: two names of the list get the one face {one:?}: {faces:?}");
            }
            for italic in [false, true] {
                for weight in ASKED {
                    let any = ask(weight, italic);
                    assert!(got.contains(&any), "{upright:?} {leaning:?}: asking {weight} {italic} gets {any:?}, which is in no name of the list: {faces:?}");
                }
            }
        }
    }
}
