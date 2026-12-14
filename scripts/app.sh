#!/bin/bash
# Usage:
#   scripts/app.sh --dev                     debug build; quits the running dev app, then opens the new one (dist/Noxen.app)
#   scripts/app.sh [debug|release] --build  build dist/Noxen.app (default: debug)
#   scripts/app.sh --icon                 render icon.svg into AppIcon.icns and the TV icon (web/icon.png)
#   scripts/app.sh --check                formatting, clippy and tests

set -euo pipefail

project_dir="$(cd "$(dirname "$0")/.." && pwd)"
cd "$project_dir"

usage="Usage: scripts/app.sh --dev | [debug|release] --build | --check | --icon"
resources="$project_dir/apps/noxen-mac/resources"
app_dir="$project_dir/dist/Noxen.app"

fail() {
  echo "$1" >&2
  exit 1
}

configuration="debug"
action=""
for argument in "$@"; do
  case "$argument" in
    debug | release) configuration="$argument" ;;
    --dev) action="dev"; configuration="debug" ;;
    --build) action="build" ;;
    --check) action="check" ;;
    --icon) action="icon" ;;
    *) fail "$usage" ;;
  esac
done
[[ -n "$action" ]] || fail "$usage"
command -v cargo >/dev/null 2>&1 || fail "Rust was not found. Install the Rust toolchain and try again."

# Render icon.svg at every size macOS expects and pack it into AppIcon.icns; also write the TV app icon.
make_icon() {
  local work iconset size chrome="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
  [[ -x "$chrome" ]] || fail "Google Chrome is required to render icon.svg."
  work="$(mktemp -d)"
  iconset="$work/AppIcon.iconset"
  mkdir "$iconset"
  # Headless Chrome keeps the transparent corners (Quick Look flattens them to white). A throwaway profile keeps it
  # from attaching to a running Chrome.
  "$chrome" --headless=new --disable-gpu --user-data-dir="$work/profile" --default-background-color=00000000 \
    --window-size=1024,1024 --screenshot="$work/icon.png" "file://$resources/icon.svg" >/dev/null 2>&1
  [[ -s "$work/icon.png" ]] || fail "Chrome could not render icon.svg."
  for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$work/icon.png" --out "$iconset/icon_${size}x${size}.png" >/dev/null
    sips -z "$((size * 2))" "$((size * 2))" "$work/icon.png" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
  done
  iconutil -c icns "$iconset" -o "$resources/AppIcon.icns"
  # The TV icon is the tile alone (824 of the 1024 px, centered), 512 px.
  sips -c 824 824 "$work/icon.png" --out "$work/tile.png" >/dev/null
  sips -z 512 512 "$work/tile.png" --out "$project_dir/web/icon.png" >/dev/null
  rm -rf "$work"
  echo "Wrote $resources/AppIcon.icns and web/icon.png"
}

build_app() {
  local flags=()
  [[ "$configuration" == release ]] && flags=(--release)
  cargo build --locked -p noxen-mac ${flags[@]+"${flags[@]}"}
  rm -rf "$app_dir"
  mkdir -p "$app_dir/Contents/MacOS" "$app_dir/Contents/Resources"
  cp "$project_dir/target/$configuration/Noxen" "$app_dir/Contents/MacOS/Noxen"
  cp "$resources/Info.plist" "$app_dir/Contents/Info.plist"
  cp "$resources/AppIcon.icns" "$app_dir/Contents/Resources/AppIcon.icns"
  # A dev build gets its own identity so it can run next to a release build.
  if [[ "$configuration" == debug ]]; then
    /usr/libexec/PlistBuddy -c 'Set :CFBundleIdentifier com.cagatayldzz.noxen.dev' "$app_dir/Contents/Info.plist"
  fi
  local output
  output="$(codesign --force --sign "$(signing_identity)" "$app_dir" 2>&1)" || fail "$output"
  echo "Built $app_dir"
}

# The identity that signs local builds. macOS remembers a permission (the local network, a folder) per code signature, and an
# ad-hoc signature is different on every build, so the question would come back each time. An Apple Development certificate keeps
# the identity stable. `SIGN_IDENTITY` overrides it; with no certificate the build falls back to ad-hoc (`-`).
signing_identity() {
  local identity
  if [[ -n "${SIGN_IDENTITY:-}" ]]; then
    echo "$SIGN_IDENTITY"
    return
  fi
  identity="$(security find-identity -v -p codesigning 2>/dev/null | awk '/"Apple Development:/ { print $2; exit }' || true)"
  echo "${identity:--}"
}

# `open` only brings an already running instance forward, so the running dev app is quit first: politely, then by force.
stop_running_app() {
  local executable="$app_dir/Contents/MacOS/Noxen" attempt
  pgrep -f "$executable" >/dev/null 2>&1 || return 0
  osascript -e 'tell application id "com.cagatayldzz.noxen.dev" to quit' >/dev/null 2>&1 || true
  for attempt in 1 2 3 4 5 6 7 8 9 10; do
    pgrep -f "$executable" >/dev/null 2>&1 || return 0
    sleep 0.3
  done
  pkill -f "$executable" >/dev/null 2>&1 || true
  sleep 0.5
}

case "$action" in
  icon) make_icon ;;
  build) build_app ;;
  dev)
    # Build first: the running app stays usable until the new build is ready.
    cargo build --locked -p noxen-mac
    stop_running_app
    build_app
    open "$app_dir"
    ;;
  check)
    # CI passes extra Cargo options here; they are split on spaces, quotes kept.
    read -r -a flags <<<"${CI_CARGO_FLAGS:-}"
    cargo fmt --all -- --check
    cargo clippy --locked ${flags[@]+"${flags[@]}"} --workspace --all-targets -- -D warnings
    cargo clippy --locked ${flags[@]+"${flags[@]}"} -p noxen-tv --target wasm32-unknown-unknown -- -D warnings
    cargo test --locked ${flags[@]+"${flags[@]}"} --workspace
    command -v bun >/dev/null 2>&1 || fail "Bun was not found. Install it to run the script tests."
    bun test tests
    ;;
esac
