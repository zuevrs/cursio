#!/bin/sh
# Builds a release binary and wraps it as Cursio.app next to it, so that macOS
# shows the right name in the menu bar and the Dock.
#
#   ./bundle.sh          builds target/Cursio.app
#   open target/Cursio.app
set -e
cd "$(dirname "$0")"
cargo build --release
target="${CARGO_TARGET_DIR:-target}"
app="$target/Cursio.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/release/cursio" "$app/Contents/MacOS/cursio"
# The icon is drawn by icon/make_icon.py; the result is kept next to it.
cp icon/AppIcon.icns "$app/Contents/Resources/AppIcon.icns"
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleName</key><string>Cursio</string>
    <key>CFBundleDisplayName</key><string>Cursio</string>
    <key>CFBundleIdentifier</key><string>dev.cursio.terminal</string>
    <key>CFBundleExecutable</key><string>cursio</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>13.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
    <key>NSPrincipalClass</key><string>NSApplication</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
    <key>NSMicrophoneUsageDescription</key><string>Cursio listens while you hold the dictation key, and only then, to type what you say into the terminal you are in.</string>
    <key>NSSpeechRecognitionUsageDescription</key><string>Cursio has the system turn what you say into text, to type it into the terminal you are in.</string>
</dict>
</plist>
PLIST
# Signed as a whole, so that the system sees the bundle, with its identifier
# and Info.plist, as one thing: notifications are given to the bundle, and
# need it. Ad hoc unless CURSIO_SIGN names a certificate from the keychain (a
# self-signed one will do). What the system lets an ad-hoc signed app do (the
# microphone, speech recognition) is remembered for that one build and has to
# be allowed again after the next; with a certificate it is kept.
codesign --force --sign "${CURSIO_SIGN:--}" "$app" >/dev/null 2>&1 || echo "note: the bundle could not be signed"
echo "built $app"
