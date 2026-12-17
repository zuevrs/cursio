// Attended Fixture: a small app that belongs to nobody, built twice, to be looked at and worked by attended window control.
//
// It is the target of the proof, never a part of Cursio. It is made to be wrong in a way that can be found and mended, and to change the way a fresh
// build of a real app changes, so that a step recorded on one build has to be looked for again on the other:
//
//   build A  the Save button leaves the typed name out of the status line (the defect), in a toolbar called Main
//   build B  that is mended, but the name is gone from its field after a save (the same loss, moved); the buttons are in a group called Actions,
//            Save is called "Save changes", and it is switched off while there is no name
//
// The window is made from one table (`layout`), and `--manifest` prints that table and exits before anything is drawn, so that what the scripts
// check against `builds.json` is what is on the screen. The app quits by itself after `--ttl` seconds (300 when it is not said), so that it never
// stays behind. `--ready-file PATH` has it write its process number and its window number there when the window is up.
//
// Compile with `tools/attended/build.sh`; run it only on an isolated test Mac (`tools/attended/launch.sh`).

import AppKit

#if BUILD_B
let buildWord = "b"
#else
let buildWord = "a"
#endif

let appName = "AttendedFixture"
let windowTitle = "Attended Fixture"
let bundleId = "test.attended.fixture." + buildWord

struct Spec {
    let role: String
    let name: String
    let kind: String
    let within: [[String]]
}

#if BUILD_B
let layout: [Spec] = [
    Spec(role: "group", name: "Actions", kind: "container", within: []),
    Spec(role: "button", name: "Save changes", kind: "button", within: [["group", "Actions"]]),
    Spec(role: "button", name: "Delete", kind: "button", within: [["group", "Actions"]]),
    Spec(role: "textfield", name: "Name", kind: "field", within: []),
    Spec(role: "textfield", name: "Password", kind: "secret", within: []),
    Spec(role: "statictext", name: "Status", kind: "label", within: []),
]
let saveName = "Save changes"
let barRole = NSAccessibility.Role.group
let barName = "Actions"
#else
let layout: [Spec] = [
    Spec(role: "toolbar", name: "Main", kind: "container", within: []),
    Spec(role: "button", name: "Save", kind: "button", within: [["toolbar", "Main"]]),
    Spec(role: "button", name: "Delete", kind: "button", within: [["toolbar", "Main"]]),
    Spec(role: "textfield", name: "Name", kind: "field", within: []),
    Spec(role: "textfield", name: "Password", kind: "secret", within: []),
    Spec(role: "statictext", name: "Status", kind: "label", within: []),
]
let saveName = "Save"
let barRole = NSAccessibility.Role.toolbar
let barName = "Main"
#endif

/// What `builds.json` says of this build: the same words, in the same order.
func manifest() -> String {
    let elements: [[String: Any]] = layout.map { spec in
        ["role": spec.role, "name": spec.name, "kind": spec.kind, "within": spec.within]
    }
    let one: [String: Any] = ["bundle": bundleId, "elements": elements]
    let whole: [String: Any] = ["app": appName, "title": windowTitle, "builds": [buildWord: one]]
    let data = try! JSONSerialization.data(withJSONObject: whole, options: [.sortedKeys])
    return String(data: data, encoding: .utf8)! + "\n"
}

func option(_ word: String) -> String? {
    let arguments = CommandLine.arguments
    guard let at = arguments.firstIndex(of: word), at + 1 < arguments.count else { return nil }
    return arguments[at + 1]
}

final class Fixture: NSObject, NSApplicationDelegate {
    var window: NSWindow!
    var nameField: NSTextField!
    var statusLabel: NSTextField!
    var saveButton: NSButton!
    var ttl: Double = 300
    var readyFile: String?

    func applicationDidFinishLaunching(_ notification: Notification) {
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 420, height: 230), styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = windowTitle
        window.isReleasedWhenClosed = false
        guard let content = window.contentView else { return }

        let bar = NSView(frame: NSRect(x: 20, y: 170, width: 380, height: 40))
        bar.setAccessibilityElement(true)
        bar.setAccessibilityRole(barRole)
        bar.setAccessibilityLabel(barName)
        saveButton = button(saveName, #selector(save(_:)), x: 0)
        let deleteButton = button("Delete", #selector(remove(_:)), x: 110)
        bar.addSubview(saveButton)
        bar.addSubview(deleteButton)
        content.addSubview(bar)

        nameField = NSTextField(frame: NSRect(x: 20, y: 120, width: 380, height: 24))
        nameField.isEditable = true
        nameField.setAccessibilityLabel("Name")
        content.addSubview(nameField)

        let passwordField = NSSecureTextField(frame: NSRect(x: 20, y: 80, width: 380, height: 24))
        passwordField.setAccessibilityLabel("Password")
        content.addSubview(passwordField)

        statusLabel = NSTextField(labelWithString: "Ready")
        statusLabel.frame = NSRect(x: 20, y: 30, width: 380, height: 24)
        statusLabel.setAccessibilityLabel("Status")
        content.addSubview(statusLabel)

        // Build B switches its save off while there is no name; the field may be filled by typing or by value, so it is looked at, not listened to.
        Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { _ in self.refresh() }
        refresh()

        let menu = NSMenu()
        let appItem = NSMenuItem()
        menu.addItem(appItem)
        let appMenu = NSMenu()
        appMenu.addItem(withTitle: "Quit " + appName, action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        appItem.submenu = appMenu
        NSApp.mainMenu = menu

        window.center()
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        DispatchQueue.main.asyncAfter(deadline: .now() + ttl) { NSApp.terminate(nil) }
        if let path = readyFile {
            let line = "\(ProcessInfo.processInfo.processIdentifier) \(window.windowNumber)\n"
            try? line.write(toFile: path, atomically: true, encoding: .utf8)
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }

    func button(_ title: String, _ action: Selector, x: CGFloat) -> NSButton {
        let made = NSButton(title: title, target: self, action: action)
        made.frame = NSRect(x: x, y: 4, width: 100, height: 32)
        made.bezelStyle = .rounded
        made.setAccessibilityLabel(title)
        return made
    }

    func refresh() {
        #if BUILD_B
        saveButton.isEnabled = !nameField.stringValue.isEmpty
        #endif
    }

    @objc func save(_ sender: Any?) {
        #if BUILD_B
        statusLabel.stringValue = "Saved: " + nameField.stringValue
        nameField.stringValue = ""
        #else
        statusLabel.stringValue = "Saved: "
        #endif
        refresh()
    }

    @objc func remove(_ sender: Any?) {
        nameField.stringValue = ""
        statusLabel.stringValue = "Deleted"
        refresh()
    }
}

if CommandLine.arguments.contains("--manifest") {
    print(manifest(), terminator: "")
    exit(0)
}

let app = NSApplication.shared
let fixture = Fixture()
if let seconds = option("--ttl").flatMap(Double.init), seconds > 0 {
    fixture.ttl = seconds
}
fixture.readyFile = option("--ready-file")
app.delegate = fixture
app.setActivationPolicy(.regular)
app.run()
