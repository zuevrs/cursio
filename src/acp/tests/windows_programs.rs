//! A command of a Library MCP server can start when the folders of the PATH have it by the name that a program is run by: on Windows `npx` is
//! the file `npx.cmd`, and a way that is written with no ending is the file that one of the endings makes of it.

#[cfg(windows)]
use crate::acp::tools::command_can_start;

#[cfg(windows)]
#[test]
fn a_command_is_found_on_a_windows_path_by_the_ending_that_it_is_run_with() {
    let bin = crate::testkit::scratch::fresh("acp-windows-programs");
    std::fs::write(bin.join("npx.cmd"), "@echo off\r\n").unwrap();
    std::fs::write(bin.join("tool.exe"), "MZ").unwrap();
    std::fs::write(bin.join("notes.txt"), "text").unwrap();
    let path = std::env::join_paths([&bin]).unwrap().into_string().unwrap();
    assert_eq!(command_can_start("npx", Some(&path)), Ok(()));
    assert_eq!(command_can_start("tool", Some(&path)), Ok(()));
    assert_eq!(command_can_start("notes", Some(&path)), Err("notes was not found".to_string()), "a text file is no program");
    let way = bin.join("npx").display().to_string();
    assert_eq!(command_can_start(&way, Some(&path)), Ok(()), "a way with no ending names the file that has one");
    let missing = bin.join("missing").display().to_string();
    assert_eq!(command_can_start(&missing, Some(&path)), Err(format!("{missing} was not found")));
}