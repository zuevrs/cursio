//! What a person chose for each computer in Settings, Computers, kept in the config as lists of text with the name as it is written in the `[[machine]]` table (a computer is a table whose fields
//! are read in many places): the picture that the computer has in the lists (`computer_icons`, each entry `NAME=picture`) and whether the list of the tabs shows it (`computers_hidden`, the names that it leaves out).
//! A name that is no computer's stays in the file and means nothing until a computer is called that again.

/// The pictures to choose from, as the words that the file says: each is a picture that the window has already. A computer that was given none has the first.
pub const ICONS: [&str; 7] = ["server", "laptop", "desktop", "terminal", "globe", "bot", "zap"];

/// The picture that the list gives the computer called `name`: the word of the last entry that names it, if that is one of `ICONS`.
pub fn icon_of<'a>(list: &'a [String], name: &str) -> Option<&'a str> {
    let name = name.trim();
    list.iter()
        .rev()
        .find_map(|entry| {
            let (who, word) = entry.rsplit_once('=')?;
            (who.trim() == name).then_some(word.trim())
        })
        .filter(|word| ICONS.contains(word))
}

/// The list after the computer called `name` is given the picture `word`, or after it is given none (the first of `ICONS` again). Whatever else the list names is kept, in its order.
pub fn with_icon(list: &[String], name: &str, word: Option<&str>) -> Vec<String> {
    let name = name.trim();
    let mut kept: Vec<String> = list.iter().filter(|entry| entry.rsplit_once('=').is_none_or(|(who, _)| who.trim() != name)).cloned().collect();
    if let Some(word) = word {
        kept.push(format!("{name}={word}"));
    }
    kept
}

/// Whether the list of the tabs leaves out the computer called `name`.
pub fn is_hidden(list: &[String], name: &str) -> bool {
    let name = name.trim();
    list.iter().any(|hidden| hidden.trim() == name)
}

/// The list after the computer called `name` is left out of the list of the tabs, or put back in it.
pub fn with_hidden(list: &[String], name: &str, hidden: bool) -> Vec<String> {
    let name = name.trim();
    let mut kept: Vec<String> = list.iter().filter(|entry| entry.trim() != name).cloned().collect();
    if hidden && !name.is_empty() {
        kept.push(name.to_string());
    }
    kept
}

/// The picture of a computer in the assets: the one it was given, else the server for a computer over ssh and, for this Mac, the picture of what it is (`this_computer::picture`: the
/// laptop, or the monitor of a Mac that has no battery).
pub fn asset_for(word: Option<&str>, remote: bool) -> &'static str {
    use crate::assets;
    match word {
        Some("server") => assets::SERVER,
        Some("laptop") => assets::LAPTOP,
        Some("desktop") => assets::DESKTOP,
        Some("terminal") => assets::TERMINAL,
        Some("globe") => assets::GLOBE,
        Some("bot") => assets::BOT,
        Some("zap") => assets::ZAP,
        _ if remote => assets::SERVER,
        _ => crate::this_computer::picture(),
    }
}

/// What the picture is called, for the words that are said when it is rested on.
pub fn label(word: &str) -> &'static str {
    match word {
        "laptop" => tr!("Laptop"),
        "desktop" => tr!("Desktop"),
        "terminal" => tr!("Terminal"),
        "globe" => tr!("Globe"),
        "bot" => tr!("Bot"),
        "zap" => tr!("Bolt"),
        _ => tr!("Server"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(entries: &[&str]) -> Vec<String> {
        entries.iter().map(|entry| entry.to_string()).collect()
    }

    #[test]
    fn a_computer_has_the_picture_the_last_entry_that_names_it_gives_and_none_where_none_is_named() {
        let named = list(&["devbox=laptop", "lab=globe", "devbox=bot"]);
        assert_eq!(icon_of(&named, "devbox"), Some("bot"), "the last entry that names it");
        assert_eq!(icon_of(&named, " lab "), Some("globe"), "a name is read without the spaces round it");
        assert_eq!(icon_of(&named, "other"), None);
        assert_eq!(icon_of(&list(&["devbox=sailboat"]), "devbox"), None, "a word that is not a picture is no picture");
        assert_eq!(icon_of(&list(&["no equals sign", "=laptop"]), "no equals sign"), None);
        assert_eq!(icon_of(&list(&["a=b=zap"]), "a=b"), Some("zap"), "the last = is the one that ends the name");
    }

    #[test]
    fn giving_a_picture_replaces_that_computers_entry_and_keeps_the_others_in_their_order() {
        let before = list(&["devbox=laptop", "lab=globe"]);
        assert_eq!(with_icon(&before, "devbox", Some("zap")), list(&["lab=globe", "devbox=zap"]));
        assert_eq!(with_icon(&before, "devbox", None), list(&["lab=globe"]), "none puts the first picture back by taking the entry out");
        assert_eq!(with_icon(&before, "new", Some("bot")), list(&["devbox=laptop", "lab=globe", "new=bot"]));
        assert_eq!(with_icon(&list(&["devbox=laptop"]), "devbox", None), Vec::<String>::new(), "the last entry goes and the list is empty");
    }

    #[test]
    fn each_word_is_a_picture_of_its_own_a_computer_with_none_has_the_server_or_the_laptop_and_a_word_that_is_not_one_has_that_too() {
        let drawn: std::collections::BTreeSet<&str> = ICONS.iter().copied().map(|word| asset_for(Some(word), true)).collect();
        assert_eq!(drawn.len(), ICONS.len(), "no two words draw the same picture: {drawn:?}");
        let names: std::collections::BTreeSet<&str> = ICONS.iter().copied().map(label).collect();
        assert_eq!(names.len(), ICONS.len(), "and each is called something of its own: {names:?}");
        assert_eq!(asset_for(None, true), crate::assets::SERVER);
        assert_eq!(asset_for(None, false), crate::assets::LAPTOP);
        assert_eq!(asset_for(Some("sailboat"), true), crate::assets::SERVER, "a word that is no picture draws what none would");
    }

    #[test]
    fn the_list_of_the_tabs_leaves_out_the_computers_named_and_puts_one_back_by_taking_its_name_out() {
        let hidden = list(&["old-mac"]);
        assert!(is_hidden(&hidden, "old-mac") && is_hidden(&hidden, "  old-mac ") && !is_hidden(&hidden, "devbox"));
        assert_eq!(with_hidden(&hidden, "devbox", true), list(&["old-mac", "devbox"]));
        assert_eq!(with_hidden(&hidden, "old-mac", true), list(&["old-mac"]), "a name is in the list once");
        assert_eq!(with_hidden(&hidden, "old-mac", false), Vec::<String>::new());
        assert_eq!(with_hidden(&[], "   ", true), Vec::<String>::new(), "nothing is hidden by a blank name");
    }
}
