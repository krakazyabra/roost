#!/bin/sh
# Renders the icons in src-tauri/icons from the drawings in assets/.
set -e
cd "$(dirname "$0")/.."
chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
render() {
    "$chrome" --headless --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
        --default-background-color=00000000 --window-size="$3,$3" \
        --screenshot="$PWD/$2" "file://$PWD/$1" >/dev/null 2>&1
}
mkdir -p src-tauri/icons
render assets/tray.svg src-tauri/icons/tray.png 72
render assets/tray-connected.svg src-tauri/icons/tray-connected.png 72
render assets/icon.svg assets/icon.png 1024
pnpm tauri icon assets/icon.png
# The app is for macOS alone.
cd src-tauri/icons
rm -rf android ios Square*.png StoreLogo.png icon.ico 64x64.png
