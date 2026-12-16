//! `cursio screen front` takes no option: a word that looks like one is said (exit 2), where it used to be read as nothing and answered with the
//! name of the app that is in front (the audit `night_cli_contract`, the one command of `screen` that read no word at all).

use super::*;

/// A desktop with one app in front and nothing else: no command that these tests run reaches another method.
struct InFront;

impl Desktop for InFront {
    fn own_pid(&self) -> i32 {
        1
    }
    fn can_record(&self) -> bool {
        true
    }
    fn can_control(&self) -> bool {
        true
    }
    fn ask(&mut self) {}
    fn windows(&self) -> Result<Vec<Window>, String> {
        Ok(Vec::new())
    }
    fn front(&self) -> Option<Front> {
        Some(Front { name: "Safari".into(), bundle: None, pid: Some(5) })
    }
    fn note(&mut self, _what: &str) {}
    fn read_log(&self) -> Result<String, std::io::Error> {
        Ok(String::new())
    }
    fn capture(&mut self, _id: u32, _out: &Path) -> Result<(), String> {
        Err("not here".into())
    }
    fn resize(&mut self, _path: &Path, _width: u32, _height: u32) -> Result<(), String> {
        Ok(())
    }
    fn tree(&self, _window: &Window, _depth: usize) -> Result<Vec<AxNode>, String> {
        Ok(Vec::new())
    }
    fn save_tree(&mut self, _snapshot: &TreeSnapshot) -> Result<(), String> {
        Ok(())
    }
    fn load_tree(&self, _window_id: Option<u32>) -> Option<TreeSnapshot> {
        None
    }
    fn press_ax(&mut self, _window: &Window, _path: &[usize]) -> Result<(), String> {
        Ok(())
    }
    fn move_to(&mut self, _x: f64, _y: f64, _delivery: Delivery) -> Result<(), String> {
        Ok(())
    }
    fn click(&mut self, _x: f64, _y: f64, _right: bool, _clicks: u32, _delivery: Delivery) -> Result<(), String> {
        Ok(())
    }
    fn drag(&mut self, _from: (f64, f64), _to: (f64, f64), _delivery: Delivery) -> Result<(), String> {
        Ok(())
    }
    fn scroll(&mut self, _x: f64, _y: f64, _lines: i32, _delivery: Delivery) -> Result<(), String> {
        Ok(())
    }
    fn type_text(&mut self, _text: &str, _delivery: Delivery) -> Result<(), String> {
        Ok(())
    }
    fn press(&mut self, _keys: &[Key], _delivery: Delivery) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn front_names_the_app_in_front_and_says_an_option_it_has_not_got() {
    let words = |list: &[&str]| list.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    assert_eq!(dispatch(&mut InFront, "front", &[]).unwrap(), (0, "Safari\n".to_string()));
    let refused = dispatch(&mut InFront, "front", &words(&["--json"])).unwrap_err();
    assert!(refused.contains("--json") && refused.contains("is not an option of this command"), "{refused}");
    // What follows a double dash is no option.
    assert!(dispatch(&mut InFront, "front", &words(&["--", "--json"])).is_ok());
}
