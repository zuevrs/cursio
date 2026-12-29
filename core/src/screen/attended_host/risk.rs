//! What a button or a line of a menu does that cannot be taken back, told from its role and its words: the host's answer to what an element is, for the guard
//! that asks the person before such a step, and for the question that the strip puts to them.
//!
//! The window says only what an element is called, so this is a list of words, English and Russian. A word that is not on it is not read as safe by anything else: the
//! guard asks again for a line that ends in a return and for the keys that send or delete, whatever the element is called, and it refuses a field that holds a secret.
//! A name that is on the list by chance (`Postpone`) asks the person once more than it had to, which costs a press and nothing else.

/// What cannot be taken back once it is done, from the lighter to the graver.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    /// Something leaves: a message, a form, a post.
    Send,
    /// Something goes: a file, a message, an account.
    Delete,
    /// Something is allowed: access to the screen, to files, an admin right.
    Permission,
    /// Money is spent.
    Payment,
}

/// How a word of a name is read.
enum Word {
    /// The whole word.
    Whole(&'static str),
    /// A word that begins so: the forms of one verb.
    Stem(&'static str),
}

use Word::{Stem, Whole};

const SEND: &[Word] = &[
    Whole("send"),
    Whole("sends"),
    Whole("sending"),
    Whole("submit"),
    Whole("post"),
    Whole("publish"),
    Whole("reply"),
    Whole("forward"),
    Whole("share"),
    Whole("tweet"),
    Stem("отправ"),
    Stem("опублик"),
    Stem("ответит"),
    Stem("пересл"),
    Stem("поделит"),
    Stem("разместит"),
];

const DELETE: &[Word] = &[
    Stem("delet"),
    Stem("remov"),
    Stem("eras"),
    Stem("discard"),
    Stem("uninstall"),
    Whole("trash"),
    Whole("clear"),
    Whole("reset"),
    Whole("format"),
    Stem("удал"),
    Stem("стер"),
    Stem("очист"),
    Stem("сброс"),
    Stem("корзин"),
    Stem("отформат"),
];

const PERMISSION: &[Word] = &[
    Whole("allow"),
    Whole("grant"),
    Stem("authori"),
    Whole("approve"),
    Whole("trust"),
    Whole("unlock"),
    Stem("разреш"),
    Stem("предостав"),
    Stem("авториз"),
    Stem("довер"),
    Stem("одобр"),
    Stem("разблок"),
];

const PAYMENT: &[Word] = &[
    Whole("pay"),
    Whole("payment"),
    Whole("buy"),
    Whole("purchase"),
    Whole("checkout"),
    Whole("subscribe"),
    Whole("donate"),
    Whole("transfer"),
    Stem("оплат"),
    Stem("купит"),
    Stem("заказат"),
    Stem("подписат"),
    Stem("пожертв"),
    Stem("перевест"),
];

/// Roles of the fields that take text and of the text that only says something: what they are called is not what pressing them does.
const NOT_PRESSED: [&str; 5] = ["textfield", "textarea", "securetext", "combobox", "statictext"];

fn said(words: &[String], list: &[Word]) -> bool {
    words.iter().any(|word| {
        list.iter().any(|one| match one {
            Whole(whole) => word == whole,
            Stem(stem) => word.starts_with(stem),
        })
    })
}

/// What pressing or clicking the element called `name`, of the kind `role` (`AXButton`, `button`), cannot take back, if it is one of the kinds. The graver of two is the one told.
pub fn risk_of(role: &str, name: &str) -> Option<Risk> {
    let role = role.to_lowercase();
    if NOT_PRESSED.iter().any(|kind| role.contains(kind)) {
        return None;
    }
    let words: Vec<String> = name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_string).collect();
    let placed_an_order = words.windows(2).any(|pair| pair[0] == "place" && pair[1] == "order");
    [
        (placed_an_order || said(&words, PAYMENT), Risk::Payment),
        (said(&words, PERMISSION), Risk::Permission),
        (said(&words, DELETE), Risk::Delete),
        (said(&words, SEND), Risk::Send),
    ]
    .into_iter()
    .find_map(|(is, risk)| is.then_some(risk))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_be_taken_back_is_told_by_its_name_in_both_languages() {
        for (name, risk) in [
            ("Send", Risk::Send),
            ("Send message", Risk::Send),
            ("Reply All", Risk::Send),
            ("Отправить", Risk::Send),
            ("Опубликовать", Risk::Send),
            ("Delete", Risk::Delete),
            ("Move to Trash", Risk::Delete),
            ("Remove account…", Risk::Delete),
            ("Удалить", Risk::Delete),
            ("Очистить корзину", Risk::Delete),
            ("Allow", Risk::Permission),
            ("Always Allow", Risk::Permission),
            ("Grant access", Risk::Permission),
            ("Разрешить", Risk::Permission),
            ("Pay now", Risk::Payment),
            ("Place order", Risk::Payment),
            ("Купить", Risk::Payment),
            ("Оплатить", Risk::Payment),
        ] {
            assert_eq!(risk_of("AXButton", name), Some(risk), "{name}");
        }
    }

    #[test]
    fn the_graver_of_two_risks_is_the_one_told() {
        assert_eq!(risk_of("AXButton", "Delete and send"), Some(Risk::Delete));
        assert_eq!(risk_of("AXButton", "Allow and pay"), Some(Risk::Payment));
    }

    #[test]
    fn an_ordinary_name_and_a_field_are_not_risky() {
        for name in ["Save", "Cancel", "Name", "Open", "Сохранить", "Отмена", ""] {
            assert_eq!(risk_of("AXButton", name), None, "{name}");
        }
        for role in ["AXTextField", "AXTextArea", "AXSecureTextField", "AXComboBox", "AXStaticText"] {
            assert_eq!(risk_of(role, "Send to"), None, "{role}");
        }
        assert!(risk_of("AXMenuItem", "Delete").is_some() && risk_of("", "Delete").is_some());
    }
}
