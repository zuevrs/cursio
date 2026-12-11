//! The facts about each editor Cursio knows, one row for each, in the order that Auto takes the first that is installed: Cursor and the
//! VS Code family, then Zed, then the others. It is the order that the products that rank editors use (T3 Code, Synara and Paseo:
//! Cursor, VS Code, Zed, then Sublime and JetBrains), with Xcode last because it opens a folder only where there is a
//! project. A new editor is a new variant of `Editor` (at the end of its group in `ALL`) and a new row here at the same place: nothing
//! else changes, and `table_tests.rs` says what a row must hold.
//!
//! Where a row's launcher is looked for:
//! - `mac`: below a folder that holds apps (`/Applications`, `~/Applications`);
//! - `windows`: below a folder that holds programs (`%LOCALAPPDATA%\Programs`, `%ProgramFiles%` ...), `/` between the names;
//! - `commands`: on the `PATH` of any system, which is also where Linux has them.
//!
//! A name with a `*` in it stands for the folders it fits, the last name first (a versioned JetBrains folder: `IntelliJ IDEA*.app`).
//! A launcher that was not run on a machine that has the editor says so on its row.

use super::Editor;

/// How an editor is asked for a line and for a folder of another computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asks {
    /// `--goto path:line`, and a folder of another computer as `--folder-uri vscode-remote://ssh-remote+HOST/path`: the VS Code family
    /// whose own Remote - SSH is known to take that address (Cursor, VS Code, Insiders, Windsurf).
    Code,
    /// The same on this Mac, and no word for another computer (Kiro, Antigravity: a remote folder is not said to work for them).
    CodeLocal,
    /// `path:line`, and a folder of another computer as `ssh://user@host:port/path` (Zed).
    Zed,
    /// `path:line` (Sublime Text's `subl`), and none for another computer.
    PathLine,
    /// `--line N path` (Xcode's `xed`), and none for another computer.
    LineFlag,
    /// The same, with the project's folder before it when it is known: a JetBrains launcher that is given a file alone opens it with no
    /// project round it, and one that is given the folder first opens the project and then the file inside it. None for another computer.
    JetBrains,
    /// The path and nothing else: the program cannot be told a line (Nova).
    PathOnly,
}

/// One editor.
pub(super) struct Spec {
    pub editor: Editor,
    /// What the config's `editor` key and `state.json` say (`editor = "zed"`): lower case, and never changed once it is written anywhere.
    pub word: &'static str,
    /// What the window calls it.
    pub name: &'static str,
    /// Other words that name it, in lower case: what a person types and what the editor's own command is called. `word` and `name`
    /// (in lower case) are not listed again.
    pub also: &'static [&'static str],
    pub mac: &'static [&'static str],
    pub windows: &'static [&'static str],
    pub commands: &'static [&'static str],
    pub asks: Asks,
    /// Whether `mac` names an app folder (started by `open -a`) and not a program: Nova, whose command is not in the app.
    pub app: bool,
    /// The page to get it from.
    pub url: &'static str,
}

/// The rows, in the order of `Editor::ALL` (the row of an editor is `TABLE[editor as usize]`; a test pins it).
pub(super) static TABLE: [Spec; 25] = [
    // Cursor ships `cursor` and `code` side by side in its app. Cursor Agent's installer also puts a `cursor` on the PATH that is not this
    // one (`editor.rs`, `impostor`).
    Spec {
        editor: Editor::Cursor,
        word: "cursor",
        name: "Cursor",
        also: &[],
        mac: &["Cursor.app/Contents/Resources/app/bin/cursor", "Cursor.app/Contents/Resources/app/bin/code"],
        windows: &["cursor/resources/app/bin/cursor.cmd"],
        commands: &["cursor"],
        asks: Asks::Code,
        app: false,
        url: "https://cursor.com/download",
    },
    Spec {
        editor: Editor::VsCode,
        word: "vscode",
        name: "VS Code",
        also: &["vs-code", "code", "visual studio code"],
        mac: &["Visual Studio Code.app/Contents/Resources/app/bin/code"],
        windows: &["Microsoft VS Code/bin/code.cmd"],
        commands: &["code"],
        asks: Asks::Code,
        app: false,
        url: "https://code.visualstudio.com/download",
    },
    // The `code` inside the Insiders app is named `code` too (Orca reads it so); `code-insiders` is the one on the PATH.
    Spec {
        editor: Editor::VsCodeInsiders,
        word: "vscode-insiders",
        name: "VS Code Insiders",
        also: &["code-insiders", "code insiders", "visual studio code insiders", "visual studio code - insiders", "insiders"],
        mac: &["Visual Studio Code - Insiders.app/Contents/Resources/app/bin/code", "Visual Studio Code - Insiders.app/Contents/Resources/app/bin/code-insiders"],
        windows: &["Microsoft VS Code Insiders/bin/code-insiders.cmd"],
        commands: &["code-insiders"],
        asks: Asks::Code,
        app: false,
        url: "https://code.visualstudio.com/insiders",
    },
    Spec {
        editor: Editor::Windsurf,
        word: "windsurf",
        name: "Windsurf",
        also: &[],
        mac: &["Windsurf.app/Contents/Resources/app/bin/windsurf"],
        windows: &["Windsurf/bin/windsurf.cmd"],
        commands: &["windsurf"],
        asks: Asks::Code,
        app: false,
        url: "https://windsurf.com/download",
    },
    // On a Mac a `zed` on the PATH may be OpenZFS's event daemon: the app's own `cli` comes first, and `impostor` skips one in an `sbin`.
    // Linux packages call it `zeditor`. Windows: not run on a machine that has Zed (`bin/zed.exe` is how the installer lays it out, read
    // from Zed's docs).
    Spec {
        editor: Editor::Zed,
        word: "zed",
        name: "Zed",
        also: &["zeditor"],
        mac: &["Zed.app/Contents/MacOS/cli"],
        windows: &["Zed/bin/zed.exe"],
        commands: &["zed", "zeditor"],
        asks: Asks::Zed,
        app: false,
        url: "https://zed.dev/download",
    },
    Spec {
        editor: Editor::ZedPreview,
        word: "zed-preview",
        name: "Zed Preview",
        also: &["zed preview"],
        mac: &["Zed Preview.app/Contents/MacOS/cli"],
        windows: &["Zed Preview/bin/zed.exe"],
        commands: &["zed-preview"],
        asks: Asks::Zed,
        app: false,
        url: "https://zed.dev/releases/preview",
    },
    // Kiro's `kiro` on a PATH may be the agent's CLI (T3 Code asks that one for `ide`): only the app's own launcher is used.
    Spec {
        editor: Editor::Kiro,
        word: "kiro",
        name: "Kiro",
        also: &[],
        mac: &["Kiro.app/Contents/Resources/app/bin/kiro"],
        windows: &["Kiro/bin/kiro.cmd"],
        commands: &[],
        asks: Asks::CodeLocal,
        app: false,
        url: "https://kiro.dev/downloads/",
    },
    // The IDE's launcher is `antigravity-ide`; `agy` is the standalone agent CLI and is not taken for it.
    Spec {
        editor: Editor::Antigravity,
        word: "antigravity",
        name: "Antigravity",
        also: &["antigravity-ide", "antigravity ide"],
        mac: &["Antigravity.app/Contents/Resources/app/bin/antigravity-ide", "Antigravity.app/Contents/Resources/app/bin/antigravity"],
        windows: &["Antigravity/bin/antigravity.cmd"],
        commands: &["antigravity-ide", "antigravity"],
        asks: Asks::CodeLocal,
        app: false,
        url: "https://antigravity.google/download",
    },
    // The forks of VS Code that came after the first four. Each keeps VS Code's `--goto path:line`. None is asked for a folder of another computer: the Remote - SSH extension of VS Code is Microsoft's
    // and is not licensed for its forks, and a way of a fork's own for that, if it has one, is not known to this table. Their launchers are the names the apps and their packages are known by
    // (`codium`, `trae`, `positron`, `void`) and were not run on a machine that has the editor.
    Spec {
        editor: Editor::VsCodium,
        word: "vscodium",
        name: "VSCodium",
        also: &["codium"],
        mac: &["VSCodium.app/Contents/Resources/app/bin/codium"],
        windows: &["VSCodium/bin/codium.cmd"],
        commands: &["codium"],
        asks: Asks::CodeLocal,
        app: false,
        url: "https://vscodium.com/",
    },
    Spec {
        editor: Editor::Trae,
        word: "trae",
        name: "Trae",
        also: &[],
        mac: &["Trae.app/Contents/Resources/app/bin/trae"],
        windows: &["Trae/bin/trae.cmd"],
        commands: &["trae"],
        asks: Asks::CodeLocal,
        app: false,
        url: "https://www.trae.ai/download",
    },
    Spec {
        editor: Editor::Positron,
        word: "positron",
        name: "Positron",
        also: &[],
        mac: &["Positron.app/Contents/Resources/app/bin/positron"],
        windows: &["Positron/bin/positron.cmd"],
        commands: &["positron"],
        asks: Asks::CodeLocal,
        app: false,
        url: "https://positron.posit.co/download.html",
    },
    Spec {
        editor: Editor::Void,
        word: "void",
        name: "Void",
        also: &[],
        mac: &["Void.app/Contents/Resources/app/bin/void"],
        windows: &["Void/bin/void.cmd"],
        commands: &["void"],
        asks: Asks::CodeLocal,
        app: false,
        url: "https://voideditor.com/download-beta",
    },
    Spec {
        editor: Editor::SublimeText,
        word: "sublime",
        name: "Sublime Text",
        also: &["subl", "sublime-text", "sublime_text"],
        mac: &["Sublime Text.app/Contents/SharedSupport/bin/subl"],
        windows: &["Sublime Text/subl.exe"],
        commands: &["subl", "sublime_text"],
        asks: Asks::PathLine,
        app: false,
        url: "https://www.sublimetext.com/download",
    },
    // The JetBrains apps are named with a version or an edition on a Mac and in a Toolbox, so each is looked for by its start.
    Spec {
        editor: Editor::IntelliJIdea,
        word: "idea",
        name: "IntelliJ IDEA",
        also: &["intellij", "intellij idea", "intellij-idea"],
        mac: &["IntelliJ IDEA*.app/Contents/MacOS/idea"],
        windows: &["JetBrains/IntelliJ IDEA*/bin/idea64.exe", "IntelliJ IDEA*/bin/idea64.exe"],
        commands: &["idea"],
        asks: Asks::JetBrains,
        app: false,
        url: "https://www.jetbrains.com/idea/download/",
    },
    Spec {
        editor: Editor::WebStorm,
        word: "webstorm",
        name: "WebStorm",
        also: &[],
        mac: &["WebStorm*.app/Contents/MacOS/webstorm"],
        windows: &["JetBrains/WebStorm*/bin/webstorm64.exe", "WebStorm*/bin/webstorm64.exe"],
        commands: &["webstorm"],
        asks: Asks::JetBrains,
        app: false,
        url: "https://www.jetbrains.com/webstorm/download/",
    },
    Spec {
        editor: Editor::PyCharm,
        word: "pycharm",
        name: "PyCharm",
        also: &[],
        mac: &["PyCharm*.app/Contents/MacOS/pycharm"],
        windows: &["JetBrains/PyCharm*/bin/pycharm64.exe", "PyCharm*/bin/pycharm64.exe"],
        commands: &["pycharm"],
        asks: Asks::JetBrains,
        app: false,
        url: "https://www.jetbrains.com/pycharm/download/",
    },
    Spec {
        editor: Editor::GoLand,
        word: "goland",
        name: "GoLand",
        also: &[],
        mac: &["GoLand*.app/Contents/MacOS/goland"],
        windows: &["JetBrains/GoLand*/bin/goland64.exe", "GoLand*/bin/goland64.exe"],
        commands: &["goland"],
        asks: Asks::JetBrains,
        app: false,
        url: "https://www.jetbrains.com/go/download/",
    },
    Spec {
        editor: Editor::RustRover,
        word: "rustrover",
        name: "RustRover",
        also: &["rust rover"],
        mac: &["RustRover*.app/Contents/MacOS/rustrover"],
        windows: &["JetBrains/RustRover*/bin/rustrover64.exe", "RustRover*/bin/rustrover64.exe"],
        commands: &["rustrover"],
        asks: Asks::JetBrains,
        app: false,
        url: "https://www.jetbrains.com/rust/download/",
    },
    Spec {
        editor: Editor::CLion,
        word: "clion",
        name: "CLion",
        also: &[],
        mac: &["CLion*.app/Contents/MacOS/clion"],
        windows: &["JetBrains/CLion*/bin/clion64.exe", "CLion*/bin/clion64.exe"],
        commands: &["clion"],
        asks: Asks::JetBrains,
        app: false,
        url: "https://www.jetbrains.com/clion/download/",
    },
    Spec {
        editor: Editor::AndroidStudio,
        word: "android-studio",
        name: "Android Studio",
        also: &["android studio"],
        mac: &["Android Studio*.app/Contents/MacOS/studio"],
        windows: &["Android/Android Studio/bin/studio64.exe"],
        commands: &["android-studio"],
        asks: Asks::JetBrains,
        app: false,
        url: "https://developer.android.com/studio",
    },
    // Nova's command is not in its app, so the app is opened with `open -a` and the path (no line can be said that way).
    Spec {
        editor: Editor::Nova,
        word: "nova",
        name: "Nova",
        also: &[],
        mac: &["Nova.app"],
        windows: &[],
        commands: &[],
        asks: Asks::PathOnly,
        app: true,
        url: "https://nova.app",
    },
    // Lapce takes the paths that it is given, and a line is not said to it: none of its words for one was read. Its launcher is the program inside the app; not run on a machine that has Lapce.
    Spec {
        editor: Editor::Lapce,
        word: "lapce",
        name: "Lapce",
        also: &[],
        mac: &["Lapce.app/Contents/MacOS/lapce"],
        windows: &["Lapce/lapce.exe"],
        commands: &["lapce"],
        asks: Asks::PathOnly,
        app: false,
        url: "https://lap.dev/lapce/",
    },
    // BBEdit and TextMate have a command (`bbedit`, `mate`) that a person adds from the app's own menu, and it is not there until then: the app is opened with `open -a` and the path, as Nova is, and no
    // line can be said that way.
    Spec {
        editor: Editor::BbEdit,
        word: "bbedit",
        name: "BBEdit",
        also: &[],
        mac: &["BBEdit.app"],
        windows: &[],
        commands: &[],
        asks: Asks::PathOnly,
        app: true,
        url: "https://www.barebones.com/products/bbedit/download.html",
    },
    Spec {
        editor: Editor::TextMate,
        word: "textmate",
        name: "TextMate",
        also: &["mate"],
        mac: &["TextMate.app"],
        windows: &[],
        commands: &[],
        asks: Asks::PathOnly,
        app: true,
        url: "https://macromates.com/download",
    },
    // `xed` inside the Xcode app is the one `/usr/bin/xed` hands over to; it opens the project of a folder, and a file at a line.
    Spec {
        editor: Editor::Xcode,
        word: "xcode",
        name: "Xcode",
        also: &["xed"],
        mac: &["Xcode*.app/Contents/Developer/usr/bin/xed"],
        windows: &[],
        commands: &[],
        asks: Asks::LineFlag,
        app: false,
        url: "https://developer.apple.com/xcode/",
    },
];
