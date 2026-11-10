# The new form of the app's icon, for bundle.sh. It sources this file (nobody runs it) and calls `put_icon APP`: that puts Assets.car into
# APP/Contents/Resources and sets icon_name to the line of Info.plist that names it, or leaves icon_name empty when the old form of the icon
# is all there is. It reads icon/AppIcon.icon, so it runs in the root of the repository, where bundle.sh is.
#
# macOS 26 draws an icon in the old form (the .icns that bundle.sh copies) as it is, when the picture has its own plate; one without a
# plate it puts on a plate of its own. The new form is made in Icon Composer: icon/make_icon.py writes the package icon/AppIcon.icon, and
# actool, a tool of Xcode 26, compiles it to Assets.car, which the system draws in the Mac's own look (light, dark, tinted, clear) and
# finds by CFBundleIconName. DEVELOPER_DIR names the Xcode to take actool from, else xcrun finds one. It compiles into a folder of its
# own and only Assets.car is taken from it: actool also writes an AppIcon.icns, with four sizes, that would be put over the one drawn by
# hand; and when it cannot read the package (an Xcode older than 26) it says "warning" and still exits with 0 and no Assets.car, so
# what is looked for is the file and the warning, not the status.
# The old form stays in the bundle in every case: macOS 15 and older do not read the new one (src/dock_icon.rs gives them the dark file
# in a dark look), and with no Xcode, or one that cannot compile the package, it is all there is.
#
# The choices, in this order:
#  1. A compile by an actool that works. It is always the first, so a Mac that has Xcode 26 never takes the kept file below.
#  2. A Mac that has the Command Line Tools and no Xcode (a build machine, a runner) has no actool, and an older Xcode cannot read the
#     package. It takes the finished file that icon/make_assets_car.sh made with an Xcode 26 and that is kept in the tree,
#     release/icon/Assets.car (ICON_ASSETS_CAR names another file). The file Assets.car.made beside it holds the Xcode, the date and the
#     hash of every file of the package at that time (icon_input_hash); the file is taken only when that hash is today's.
#  3. The package has changed since the kept file was made, or there is no kept file: the old form alone, and the note says so. A kept
#     file of another package would draw an icon that is not this one, and a wrong icon is worse than the old form.

# The tool NAME of an Xcode: the one in DEVELOPER_DIR when it has it, else the one xcrun finds. Nothing is printed when there is none.
icon_tool() {
    if [ -n "${DEVELOPER_DIR:-}" ] && [ -x "$DEVELOPER_DIR/usr/bin/$1" ]; then
        echo "$DEVELOPER_DIR/usr/bin/$1"
    else
        xcrun --find "$1" 2>/dev/null || true
    fi
}

# Compiles the package icon/AppIcon.icon with the actool $1 into the folder $2, which is there: $2/Assets.car and $2/icon.plist are what
# it makes, $2/said is what it said. It succeeds when there is an Assets.car and no warning. These are the flags of the release, and
# icon/make_assets_car.sh compiles with this function too, so the kept file is made as a build makes it.
icon_compile() {
    "$1" icon/AppIcon.icon --compile "$2" \
        --output-format human-readable-text --notices --warnings --errors \
        --output-partial-info-plist "$2/icon.plist" --app-icon AppIcon \
        --include-all-app-icons --enable-on-demand-resources NO \
        --development-region en --target-device mac \
        --minimum-deployment-target 15.0 --platform macosx >"$2/said" 2>&1 \
        && [ -f "$2/Assets.car" ] && ! grep -q 'warning:' "$2/said"
}

# What a finished Assets.car was made from: one hash of every file of the package with its name, so that a changed file, a new one or a
# gone one makes another hash. icon/make_assets_car.sh writes it as the third line of Assets.car.made; put_icon compares it with today's.
# The order of the files is the byte order, whatever the language of the Mac that sorts them.
icon_input_hash() {
    find icon/AppIcon.icon -type f | LC_ALL=C sort | xargs shasum -a 256 | shasum -a 256 | cut -d' ' -f1
}

put_icon() {
    icon_app="$1"
    icon_name=""
    [ -d icon/AppIcon.icon ] || return 0
    icon_car="${ICON_ASSETS_CAR:-release/icon/Assets.car}"
    icon_actool="$(icon_tool actool)"
    if [ -z "$icon_actool" ]; then
        icon_why="no actool here"
        icon_old="no actool (Xcode) here"
    else
        icon_compiled="$(mktemp -d)"
        if icon_compile "$icon_actool" "$icon_compiled"; then
            cp "$icon_compiled/Assets.car" "$icon_app/Contents/Resources/Assets.car"
            icon_name='<key>CFBundleIconName</key><string>AppIcon</string>'
            rm -rf "$icon_compiled"
            return 0
        fi
        icon_why="icon/AppIcon.icon could not be compiled ($(grep -m1 -i -e 'warning:' -e 'error:' "$icon_compiled/said" || echo 'no Assets.car'))"
        icon_old="$icon_why"
        rm -rf "$icon_compiled"
    fi
    if [ -f "$icon_car" ]; then
        icon_want="$(sed -n 3p "$icon_car.made" 2>/dev/null | cut -d' ' -f1)"
        icon_have="$(icon_input_hash)"
        if [ -n "$icon_have" ] && [ "$icon_want" = "$icon_have" ]; then
            cp "$icon_car" "$icon_app/Contents/Resources/Assets.car"
            icon_name='<key>CFBundleIconName</key><string>AppIcon</string>'
            echo "note: $icon_why; taking the precompiled $icon_car ($(sed -n 1p "$icon_car.made" | cut -d' ' -f1,2))"
            return 0
        fi
    fi
    echo "note: $icon_old; the old form of the icon is used"
    [ ! -f "$icon_car" ] || echo "note: $icon_car is OLD (icon/AppIcon.icon changed since); the old form of the icon is used"
}
