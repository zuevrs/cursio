use super::*;

#[test]
fn observation_is_read_only_and_only_description_keeps_the_spoken_question() {
    let lent = host(Some(lease("view")));
    for (text, describe) in [
        ("Could you please take a look at this window?", false),
        ("Посмотри, пожалуйста, на активное окно", false),
        ("Inspect the shared window", false),
        ("Что ты видишь на экране?", true),
        ("Опиши текущее состояние окна", true),
        ("Describe the state of this window", true),
        ("What do you see in the window?", true),
    ] {
        let out = handle(&said(&lent, text));
        assert_eq!(out["request"]["op"], "preview", "{text}");
        assert_eq!(out["consume"], !describe);
        assert_eq!(out["request"]["generation"], "g1");
        assert!(out.get("authority").is_none());
        assert!(handle(&said(&host(None), text)).get("request").is_none());
    }
}

#[test]
fn interruption_and_recovery_require_a_complete_clause() {
    for (verb, phrases) in [
        ("pause", ["Hold on a moment", "Приостанови управление окном"]),
        ("stop", ["Could you release the shared window?", "Отпусти это окно"]),
        ("resume", ["Continue window control", "Возобнови показ экрана"]),
    ] {
        let mut lent = host(Some(lease("do")));
        lent["lease"]["paused"] = json!(verb == "resume");
        for text in phrases {
            assert_eq!(handle(&said(&lent, text))["request"]["op"], verb, "{text}");
            assert_eq!(interrupts_reply(text), verb != "resume");
        }
    }
    for text in ["don't release this window", "не продолжай управление", "inspect the window and click", "pause the build"] {
        assert!(handle(&said(&host(Some(lease("do"))), text)).get("request").is_none());
    }
}

#[test]
fn pointing_and_replay_cannot_press_or_confirm_a_pending_step() {
    let mut lent = host(Some(lease("view")));
    lent["seen"] = json!({"frame":"f1","tree":{"role":"alert","ref":"e8"}});
    for text in ["Please point out the error in this window", "Подсвети мне ошибку на экране"] {
        let out = handle(&said(&lent, text));
        assert_eq!(out["request"]["op"], "show");
        assert_eq!(out["request"]["selector"]["ref"], "e8");
    }
    for text in ["Repeat those steps", "Повтори последние шаги", "Replay the steps on the latest build", "Воспроизведи шаги в новой сборке"] {
        let out = handle(&said(&lent, text));
        assert_eq!(out["authority"]["given"], "on_screen");
        assert!(out.get("request").is_none());
    }
    lent["lease"]["authority"] = json!("do");
    lent["voice"] = json!({"pending":{"selector":{"role":"button","name":"Save"},"action":{"kind":"click"},"previewed":true}});
    for text in ["do it", "сделай", "approve", "yes", "repeat the steps", "повтори шаги"] {
        let out = handle(&said(&lent, text));
        assert_eq!(out["ok"], true, "{out}");
        assert!(out.get("request").is_none(), "{out}");
        assert!(out.get("approval").is_none() || out["approval"]["given"] == "on_screen");
    }
}
