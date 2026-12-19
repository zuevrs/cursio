//! Keeping a look that was made in the scheme editor (build185, e3): the id its name gives it, what is refused and in which words, the text of its
//! file, and the writing of it. A look that is kept is one file of the folder of looks, `schemes/ID.toml`: the same reader reads it at the next start
//! as reads a look that a person wrote by hand (`by_hand.rs`), the same bin of the picker takes it away (`delete.rs`), and the same watcher of the
//! folder (`shell/schemes_heard.rs`) tells the window that it is there. There is no second store for it. The file says every colour, so that it stands
//! on no look that may be changed or taken away later.
//!
//! Nothing here touches the list that the window holds: the caller reads the folder again (`theme::custom::reload`) after `write`.

use super::edit::{Draft, Slot, Tokens, Well, clean_name, hex};
use super::{Appearance, Scheme, by_hand};
use crate::atomic_file::{self, Mode};
use crate::{import, io_words};
use std::path::{Path, PathBuf};

/// The most letters of an id that a name gives. The id is the name of the file, and `import::hand_id_ok` allows 48.
const MOST_ID: usize = 40;

/// What the number that ends an id takes of it: the dash and the eight digits (`number_of`).
const NUMBER_ROOM: usize = 9;

/// What the name of a look gives as its id and as the name of its file: its letters and digits in lower case and one dash for each run of anything
/// else (`My Midnight!` is `my-midnight`). A name with no such letter in it (a name in another alphabet) gets `look-` and a number made of the name, and one that has letters of another alphabet
/// besides ours (`Моя Nord`, which is what the sheet calls a look that starts from Nord in Russian) ends in that number too, so that one name is always the same id and two names are not,
/// and the letters of ours alone are never taken for a look of Cursio's own (`nord`). No id has a slash or a dot in it, so no name reaches outside the folder, and none is a name that Windows keeps for a
/// device (`Nul` is `my-nul`: there `nul.toml` is the device, which takes what is written and keeps none of it).
pub fn id_of(name: &str) -> String {
    let mut id = String::new();
    let mut gap = false;
    // A letter or a digit that is not ours is only a gap in the id, so what the id says is less than what the name says.
    let mut unsaid = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            if gap && !id.is_empty() {
                id.push('-');
            }
            gap = false;
            id.push(ch.to_ascii_lowercase());
        } else {
            gap = true;
            unsaid |= ch.is_alphanumeric();
        }
    }
    // Only ASCII is in it, so the cut cannot fall inside a letter.
    id.truncate(if unsaid { MOST_ID - NUMBER_ROOM } else { MOST_ID });
    while id.ends_with('-') {
        id.pop();
    }
    if id.is_empty() {
        id = format!("look-{:08x}", number_of(name));
    } else if unsaid {
        id = format!("{id}-{:08x}", number_of(name));
    }
    // A file that begins so is read as a look that came from another terminal, by the reader of those. A device name of Windows gets the same word on every system, so that a folder of looks
    // that a Mac and a Windows share has one id for one name.
    if id.starts_with(import::ID_PREFIX) || crate::os_fs::names_a_device(&id) {
        id = format!("my-{id}");
    }
    id
}

/// A number that a name makes (FNV-1a over its letters in lower case, as `same_name` reads them): the same for the same name, and not for another.
fn number_of(name: &str) -> u32 {
    crate::fold::lower(&clean_name(name)).bytes().fold(0x811c_9dc5_u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193))
}

/// What `Save` is going to write.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// The id of the look, which is the name of its file without `.toml`.
    pub id: String,
    /// The name as the picker will show it.
    pub name: String,
    /// A file of this id is there already, and is made over: the look of the person's own that the sheet changed where it stood.
    pub replaces: bool,
    /// The words of the file.
    pub text: String,
}

/// What would be written for this sheet in `dir`, or why not, in a sentence for the sheet to say. Nothing is written.
pub fn plan(draft: &Draft, dir: &Path) -> Result<Plan, String> {
    if let Some(trouble) = draft.name_trouble(&super::edit::looks_there_are()) {
        return Err(trouble);
    }
    if let Some(slot) = Slot::all().find(|slot| draft.slot_trouble(*slot).is_some()) {
        return Err(tr_f!("The {} color is not finished: write it as #rrggbb", slot.name()));
    }
    let name = clean_name(draft.name());
    // A look that is changed where it stands keeps the name of its file, and so the word that `theme = "..."` holds for it.
    let id = draft.in_place_id().map_or_else(|| id_of(&name), str::to_string);
    if by_hand::reserved(&id) {
        return Err(tr_f!("{name} is a name that Cursio keeps for a scheme of its own; add a word to it", name = name));
    }
    if draft.in_place_id().is_none() && super::find(&id).is_some() {
        return Err(tr_f!("There is already a scheme with the file name {id}; change a word of the name", id = id));
    }
    let file = format!("{id}.toml");
    if under_another_spelling(dir, &file) {
        return Err(tr_f!("There is already a scheme with the file name {id}; change a word of the name", id = id));
    }
    let there = dir.join(&file).exists();
    if !there && by_hand::files_in(dir).len() >= by_hand::MOST_FILES {
        return Err(tr_f!("Cursio reads {} schemes of your own, and there are that many; delete one first", by_hand::MOST_FILES));
    }
    let Some(kept_id) = import::register_hand_id(&id) else {
        return Err(tr!("Cursio keeps no more schemes of your own while it runs; delete one, or start it again").to_string());
    };
    let look = draft.look(kept_id, super::interned_name(&name));
    Ok(Plan { id, name, replaces: there, text: file_text(&look) })
}

/// The words of the file of a look: every colour of it, so that it stands on no other look. What `by_hand::parse` reads back is this look.
pub fn file_text(look: &Scheme) -> String {
    let tokens = Tokens::of(look);
    let family = match look.family {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    let name = look.name.replace('\\', "\\\\").replace('"', "\\\"");
    let colour = |well: Well| format!("\"{}\"", hex(tokens.get(well)));
    let ansi: Vec<String> = look.term.ansi.iter().map(|colour| format!("\"{}\"", hex(*colour))).collect();
    format!(
        "# A scheme made in the scheme editor of Cursio's settings. Edit it here or there; delete the file to take the scheme away.\n\
         # The keys are name, extends, family, background, foreground, cursor, selection, accent and ansi.\n\
         name = \"{name}\"\n\
         family = \"{family}\"\n\
         background = {}\n\
         foreground = {}\n\
         cursor = {}\n\
         selection = {}\n\
         accent = {}\n\
         ansi = [\n    {},\n    {},\n]\n",
        colour(Well::Background),
        colour(Well::Text),
        colour(Well::Cursor),
        colour(Well::Selection),
        colour(Well::Accent),
        ansi[..8].join(", "),
        ansi[8..].join(", "),
    )
}

/// Whether the folder holds a file that the system reads as `file` but that is spelled another way. Windows, and the usual volume of a Mac, take `Midnight.toml` and `midnight.toml` for one
/// file: `exists` says yes for the second, and a write to it goes into the first, under its own spelling, which the reader of looks (it takes lower-case ids and `.toml` only) leaves out, so the
/// look that was just saved would be gone from the list and the person's file would hold the words of another. A folder that cannot be listed whole is taken as it always was.
fn under_another_spelling(dir: &Path, file: &str) -> bool {
    if !dir.join(file).exists() {
        return false;
    }
    let names: std::io::Result<Vec<_>> = std::fs::read_dir(dir).and_then(|entries| entries.map(|entry| entry.map(|entry| entry.file_name())).collect());
    names.is_ok_and(|names| names.iter().all(|name| name != file))
}

/// Writes the file of a plan, whole or not at all. A file that was there is kept beside it as `ID.toml.old` first (the reader takes no file
/// that does not end in `.toml`), because a look that the person wrote by hand has words that this file does not (`extends`, a comment).
/// What is there is read as the reader of looks reads a file (`import::read_limited`: a plain file of no more than `by_hand::MOST_BYTES`): a bigger one, or one that is no plain
/// file (a link to a device never ends), is not read whole into memory to be kept, and it is not written over unread either: the sheet says why, and the person's file is as it was.
/// A file that the folder holds under another spelling of the name (`under_another_spelling`) is the same: it is neither kept nor written into.
pub fn write(dir: &Path, plan: &Plan) -> Result<PathBuf, String> {
    let name = format!("{}.toml", plan.id);
    if under_another_spelling(dir, &name) {
        return Err(tr_f!("There is already a scheme with the file name {id}; change a word of the name", id = plan.id));
    }
    let file = dir.join(&name);
    if file.exists() {
        let old = import::read_limited(&file, by_hand::MOST_BYTES)?;
        if old != plan.text.as_bytes() {
            let copy = dir.join(format!("{}.toml.old", plan.id));
            atomic_file::keep_copy(&file, &copy, &old).map_err(|error| io_words::cannot("keep", copy.display(), &error))?;
        }
    }
    atomic_file::write(&file, plan.text.as_bytes(), Mode::Usual).map_err(|error| io_words::cannot("save", file.display(), &error))?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::super::{OwnList, builtin};
    use super::*;
    use crate::theme::schemes;

    fn nord() -> Scheme {
        *schemes::find("nord").expect("Nord is built in")
    }

    /// A sheet over Nord with these colours typed and this name.
    fn sheet(name: &str, colours: &[(Well, &str)]) -> Draft {
        let mut draft = Draft::new(&nord(), false, &super::super::edit::looks_there_are());
        draft.set_name(name);
        for (well, text) in colours {
            draft.set_text(*well, text);
        }
        draft
    }

    fn colours() -> [(Well, &'static str); 5] {
        [
            (Well::Background, "#101820"),
            (Well::Text, "#e0e8f0"),
            (Well::Accent, "#ff8040"),
            (Well::Cursor, "#80ff40"),
            (Well::Selection, "#304050"),
        ]
    }

    #[test]
    fn a_name_gives_an_id_that_is_a_file_name_and_nothing_else() {
        assert_eq!(id_of("My Midnight!"), "my-midnight");
        assert_eq!(id_of("  Nord  Dark--2 "), "nord-dark-2");
        assert_eq!(id_of("../../etc/passwd"), "etc-passwd");
        assert_eq!(id_of("Imported Foo"), "my-imported-foo", "an id that begins `imported-` is read by the reader of another terminal's looks");
        let other_alphabet = id_of("\u{41f}\u{43e}\u{43b}\u{43d}\u{43e}\u{447}\u{44c}");
        assert!(other_alphabet.starts_with("look-") && other_alphabet.len() == 13, "{other_alphabet}");
        assert_eq!(other_alphabet, id_of(" \u{41f}\u{43e}\u{43b}\u{43d}\u{43e}\u{447}\u{44c} "), "one name is one id");
        assert_ne!(other_alphabet, id_of("\u{420}\u{430}\u{441}\u{441}\u{432}\u{435}\u{442}"), "two names are two ids");
        let (dashes, long) = ("a-".repeat(100), "z".repeat(1000));
        for hostile in ["", " ", "\0", "\u{1f980}", dashes.as_str(), long.as_str(), "-", "--a--", "A\u{301}", "con\u{200b}text", "imported-"] {
            let id = id_of(hostile);
            assert!(import::hand_id_ok(&id), "{hostile:?} gave {id:?}");
            assert!(!id.starts_with('-') && !id.ends_with('-') && !id.contains("--"), "{hostile:?} gave {id:?}");
            assert!(id.len() <= 43, "{hostile:?} gave {id:?}");
        }
    }

    /// Windows keeps `con`, `prn`, `aux`, `nul`, `com0` to `com9` and `lpt0` to `lpt9` for devices, with any ending after a dot: `nul.toml` is the device there, which takes what is written and
    /// keeps none of it, so a look named `Nul` was told it was saved and was gone. The id is the same on every system (the folder of looks may be shared), so no id is one.
    #[test]
    fn a_name_that_windows_keeps_for_a_device_gives_an_id_that_is_no_device_there() {
        for name in ["Con", "PRN", "aux", "Nul", "nul!", " Con ", "COM1", "com9", "com0", "LPT1", "lpt0"] {
            let id = id_of(name);
            assert!(!crate::os_fs::names_a_device(&id), "{name:?} gave {id:?}, which Windows keeps for a device");
            assert!(import::hand_id_ok(&id) && id.len() <= 43, "{name:?} gave {id:?}");
        }
        assert_eq!(id_of("Nul"), "my-nul");
        assert_eq!(id_of("Nulls"), "nulls", "a name that only begins as one is its own id");
        assert_eq!(id_of("Con Air"), "con-air", "and so is one that goes on with another word");
        assert_eq!(id_of("com10"), "com10", "COM10 is not a device name");
    }

    /// `Моя Nord` is what a new look that starts from Nord is called in Russian (`My {of}`): its letters of ours alone are `nord`, which is the id of a look of Cursio's own, so the name that the sheet
    /// itself offers was refused when it was saved ("a name that Cursio keeps"). A name that has letters of another alphabet in it besides ours is not the name that its ASCII letters alone make.
    #[test]
    fn a_name_with_letters_of_two_alphabets_is_not_the_id_of_the_letters_of_ours_alone() {
        let mine = id_of("\u{41c}\u{43e}\u{44f} Nord");
        assert_ne!(mine, "nord", "the id of the look that it starts from");
        assert!(!by_hand::reserved(&mine) && import::hand_id_ok(&mine), "{mine:?} is no id for a look of the person's own");
        assert!(mine.starts_with("nord-"), "the letters that are ours are still in it: {mine:?}");
        // Another name that has the same letters of ours is another id, and the same name written with other blanks or capitals is the same id.
        assert_ne!(mine, id_of("\u{422}\u{432}\u{43e}\u{44f} Nord"));
        assert_eq!(mine, id_of("  \u{43c}\u{43e}\u{44f}   NORD "));
        // A name of our letters alone, and one with none of them, are the ids that they were.
        assert_eq!(id_of("My Nord"), "my-nord");
        assert_eq!(id_of("Nord 2"), "nord-2");
        assert!(id_of("\u{41f}\u{43e}\u{43b}\u{43d}\u{43e}\u{447}\u{44c}").starts_with("look-"));
        // A long one is cut before its number, which stays whole.
        let long = format!("\u{41c}{}", "abcdefghij".repeat(8));
        let id = id_of(&long);
        assert!(id.len() <= MOST_ID && id.ends_with(&format!("-{:08x}", number_of(&long))) && import::hand_id_ok(&id), "{id:?}");
    }

    #[test]
    fn what_is_saved_is_read_back_as_the_look_that_was_typed_and_nothing_built_in_moves() {
        let dir = crate::testkit::import::tests_folder("save-round-trip");
        let own = OwnList::begin();
        let draft = sheet("My Midnight", &colours());
        let plan = plan(&draft, &dir).expect("a name and five colours");
        assert_eq!((plan.id.as_str(), plan.name.as_str(), plan.replaces), ("my-midnight", "My Midnight", false));
        let file = write(&dir, &plan).expect("the folder is ours");
        assert_eq!(file, dir.join("my-midnight.toml"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), plan.text);

        assert!(own.reload(&dir).is_empty(), "a file of the editor is no mistake");
        let found = *schemes::find("my-midnight").expect("the look is in the list after the built-in ones");
        assert_eq!(found, draft.look(found.id, found.name), "read back, it is what was typed");
        assert_eq!(Tokens::of(&found), draft.tokens());
        let all = schemes::all();
        // build118 t2 made Cursio's own looks 25 and b3359 made them 33; the one that was kept stands after them.
        assert_eq!(builtin::all().len(), 33);
        assert_eq!(all.len(), 34);
        assert_eq!(all[33].id, "my-midnight", "it comes after the 33 built-in ones");
        assert_eq!(format!("{:?}", &all[..33]), format!("{:?}", builtin::all()), "the built-in looks are the same, byte for byte");
        drop(own);
    }

    #[test]
    fn a_name_that_is_written_with_a_quote_and_a_slash_is_read_back_whole() {
        let dir = crate::testkit::import::tests_folder("save-name-escapes");
        let own = OwnList::begin();
        let name = "My \"Q\" \\ look";
        let plan = plan(&sheet(name, &colours()), &dir).expect("a name with a quote in it");
        write(&dir, &plan).unwrap();
        assert!(own.reload(&dir).is_empty(), "{}", plan.text);
        assert_eq!(schemes::find(&plan.id).map(|look| look.name), Some(name));
        drop(own);
    }

    #[test]
    fn an_id_that_a_built_in_look_has_is_refused_in_words_and_nothing_is_written() {
        let dir = crate::testkit::import::tests_folder("save-built-in");
        let _own = OwnList::begin();
        for name in ["Dark", "light", "Cursio-Dark", "AUTO", "Nord!"] {
            let said = plan(&sheet(name, &[]), &dir).expect_err(name);
            assert!(said.contains(name.trim_end_matches('!')) && said.contains("keeps for a scheme of its own"), "{said}");
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "a refusal writes nothing");
        // The name of a built-in look as its own name is refused by the name's own rule, first.
        assert_eq!(plan(&sheet("Nord", &[]), &dir).unwrap_err(), "There is already a scheme called Nord");
    }

    #[test]
    fn a_second_look_of_the_same_id_is_refused_and_the_first_is_untouched() {
        let dir = crate::testkit::import::tests_folder("save-duplicate");
        let own = OwnList::begin();
        let first = plan(&sheet("My Midnight", &colours()), &dir).unwrap();
        write(&dir, &first).unwrap();
        assert!(own.reload(&dir).is_empty());
        // Another name for the same file.
        let said = plan(&sheet("my-midnight", &[(Well::Accent, "#ff0000")]), &dir).expect_err("the same id");
        assert!(said.contains("my-midnight") && said.contains("already"), "{said}");
        // The same name, in other letters.
        let said = plan(&sheet(" MY  midnight ", &[]), &dir).expect_err("the same name");
        assert_eq!(said, "There is already a scheme called My Midnight");
        assert_eq!(std::fs::read_to_string(dir.join("my-midnight.toml")).unwrap(), first.text);
        drop(own);
    }

    #[test]
    fn a_look_that_is_changed_where_it_stands_keeps_its_file_and_the_old_words_are_kept_beside_it() {
        let dir = crate::testkit::import::tests_folder("save-in-place");
        // A look that a person wrote by hand: a few words, a comment, and what it extends.
        let hand_made = "# mine\nname = \"Mine A\"\nextends = \"nord\"\naccent = \"#ff8040\"\n";
        std::fs::write(dir.join("mine-a.toml"), hand_made).unwrap();
        let own = OwnList::begin();
        assert!(own.reload(&dir).is_empty());
        let mine = *schemes::find("mine-a").expect("the look of the file");
        let mut draft = Draft::new(&mine, true, &super::super::edit::looks_there_are());
        draft.set_name("Mine B");
        draft.set_text(Well::Cursor, "#00ff00");
        let plan = plan(&draft, &dir).expect("its own name and a colour");
        assert_eq!((plan.id.as_str(), plan.replaces), ("mine-a", true), "the file keeps its name when the look is given another");
        write(&dir, &plan).unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("mine-a.toml.old")).unwrap(), hand_made, "the words that were there are not lost");
        assert!(own.reload(&dir).is_empty());
        let changed = schemes::find("mine-a").expect("the same id");
        assert_eq!(changed.name, "Mine B");
        assert_eq!(Tokens::of(changed).get(Well::Cursor), super::super::edit::read_hex("#00ff00").unwrap());
        assert_eq!(Tokens::of(changed).get(Well::Accent), super::super::edit::read_hex("#ff8040").unwrap(), "what was not typed is what the look had");
        assert_eq!(schemes::all().len(), 34, "one look, not two");
        drop(own);
    }

    #[test]
    fn a_colour_that_is_not_finished_is_refused_and_so_is_a_folder_that_is_full() {
        let dir = crate::testkit::import::tests_folder("save-refusals");
        let _own = OwnList::begin();
        let said = plan(&sheet("Half", &[(Well::Cursor, "#80ff4")]), &dir).expect_err("half a colour");
        assert_eq!(said, "The cursor color is not finished: write it as #rrggbb");
        for at in 0..by_hand::MOST_FILES {
            std::fs::write(dir.join(format!("filler-{at:02}.toml")), "name = \"Filler\"\n").unwrap();
        }
        let said = plan(&sheet("One More", &[]), &dir).expect_err("the folder is full");
        assert!(said.contains("64") && said.contains("delete one"), "{said}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), by_hand::MOST_FILES);
    }

    #[test]
    fn a_folder_that_cannot_be_written_says_why_in_words() {
        let dir = crate::testkit::import::tests_folder("save-not-writable");
        let _own = OwnList::begin();
        let plan = plan(&sheet("Nowhere", &colours()), &dir).unwrap();
        // A file where the folder should be: the write cannot make the file's place.
        let blocked = dir.join("blocked");
        std::fs::write(&blocked, "a file").unwrap();
        let said = write(&blocked, &plan).expect_err("a file is no folder");
        assert!(said.starts_with("cannot save ") && !said.contains("os error"), "{said}");
    }
}

#[cfg(test)]
mod big_file_tests;
#[cfg(test)]
mod alias_tests;
#[cfg(test)]
mod alias_plan_tests;
