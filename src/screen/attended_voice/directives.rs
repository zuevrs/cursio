//! Match the entire spoken clause. Unknown objects and trailing instructions
//! belong to the Thread, even when the first verb is a screen command.
use super::grammar::Intent;

pub(super) fn parse(mut words: &[&str]) -> Option<Intent> {
    loop {
        words = match words {
            ["can" | "could" | "would" | "will", "you", rest @ ..] => rest,
            ["можешь" | "можете" | "теперь" | "now", rest @ ..] => rest,
            [rest @ .., "now" | "сейчас"] => rest,
            _ => break,
        };
    }
    let (verb, object) = words.split_first()?;
    if matches!(words, ["stop" | "стоп" | "остановись" | "хватит"]) {
        return Some(Intent::Stop);
    }
    let object = match object {
        ["me" | "мне", rest @ ..] => rest,
        _ => object,
    };
    let target = |part: &[&str]| {
        let part = match part {
            ["the" | "my" | "this" | "that" | "это" | "этот" | "мой" | "мое", rest @ ..] => rest,
            _ => part,
        };
        matches!(part, ["window" | "screen" | "окно" | "экран"]
            | ["current" | "active" | "shared", "window" | "screen"]
            | ["текущее" | "активное" | "открытое", "окно"])
    };
    let control = matches!(object, ["control" | "sharing" | "управление" | "показ" | "демонстрацию"]
        | ["window" | "screen", "control" | "sharing"]
        | ["управление", "окном" | "экраном"] | ["показ" | "демонстрацию", "окна" | "экрана"]);
    match *verb {
        "release" | "detach" | "unshare" | "отпусти" | "отсоедини" if target(object) => Some(Intent::Stop),
        "stop" | "end" | "прекрати" | "останови" | "заверши" | "отключи" if control => Some(Intent::Stop),
        "stop" if matches!(object, ["sharing" | "controlling" | "showing", rest @ ..] if target(rest)) => Some(Intent::Stop),
        "hold" | "pause" | "приостанови" | "подожди" | "погоди" if control || matches!(object,
            [] | ["on"] | ["a", "second" | "moment"] | ["on", "a", "second" | "moment"] | ["секунду" | "минуту" | "немного"]) => Some(Intent::Pause),
        "поставь" if matches!(object, ["на", "паузу"] | ["управление" | "показ", "на", "паузу"]) => Some(Intent::Pause),
        "resume" | "continue" | "продолжи" | "продолжай" | "возобнови" if control || object.is_empty() => Some(Intent::Resume),
        "look" | "inspect" | "посмотри" | "взгляни" if object.is_empty() => Some(Intent::Inspect),
        "inspect" | "check" | "examine" | "осмотри" | "проверь" | "посмотри" if target(object) => Some(Intent::Inspect),
        "look" | "посмотри" | "взгляни" if matches!(object, ["at" | "на", rest @ ..] if target(rest)) => Some(Intent::Inspect),
        "take" if matches!(object, ["a", "look", "at", rest @ ..] if target(rest)) => Some(Intent::Inspect),
        "describe" | "опиши" if target(object) || matches!(object,
            ["the", "state", "of", rest @ ..] | ["the", "current", "state", "of", rest @ ..] if target(rest)) => Some(Intent::Describe),
        "what" | "whats" | "что" | "describe" | "опиши" | "расскажи" if !object.is_empty() && description(object) => Some(Intent::Describe),
        "repeat" | "replay" | "повтори" | "воспроизведи" => replay(object),
        "show" | "highlight" | "point" | "locate" | "покажи" | "подсвети" | "выдели" | "укажи" | "где" | "where" => {
            let item = match object {
                ["to" | "at" | "out" | "на" | "где" | "is", rest @ ..] => rest,
                _ => object,
            };
            let item = item.strip_prefix(&["the"]).unwrap_or(item);
            matches!(item, ["error" | "ошибка" | "ошибку", tail @ ..] if matches!(tail,
                [] | ["here" | "здесь" | "тут" | "message"] | ["в", "окне"] | ["на", "экране"]
                | ["in" | "on", "the" | "this", "window" | "screen"])).then_some(Intent::ShowError)
        }
        _ => None,
    }
}

fn description(words: &[&str]) -> bool {
    let words = words.strip_prefix(&["what"]).or_else(|| words.strip_prefix(&["что"])).unwrap_or(words);
    let location = match words {
        ["do" | "can", "you", "see", rest @ ..] | ["ты", "видишь", rest @ ..] | ["видишь", rest @ ..] => {
            if rest.is_empty() { return true }
            rest
        }
        ["сейчас" | "происходит" | "is", rest @ ..] => rest,
        ["the", "current", "window", "state"] | ["текущее", "состояние", "окна"] | ["состояние", "окна"] => return true,
        _ => words,
    };
    matches!(location, ["в", "окне"] | ["на", "экране"] | ["in", "the" | "this", "window"] | ["on", "the" | "my", "screen"])
}

fn replay(words: &[&str]) -> Option<Intent> {
    let words = match words {
        ["the" | "these" | "those" | "эти", rest @ ..] => rest,
        _ => words,
    };
    let tail = match words {
        ["steps" | "шаги" | "действия", rest @ ..]
        | ["last" | "previous" | "recorded", "steps", rest @ ..]
        | ["последние" | "предыдущие" | "записанные", "шаги" | "действия", rest @ ..] => rest,
        _ => return None,
    };
    match tail {
        [] | ["again" | "снова" | "сам"] | ["еще", "раз"] => Some(Intent::ReplayAlone),
        ["on" | "in", "the", "new" | "latest", "build"] | ["на" | "в", "новой" | "свежей", "сборке"] => Some(Intent::ReplayFresh),
        _ => None,
    }
}
