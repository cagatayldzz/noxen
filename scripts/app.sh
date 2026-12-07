#!/bin/bash
# Usage:
#   scripts/app.sh --wizard                  debug build, then open the setup guide (dist/Noxen.app)
#   scripts/app.sh [debug|release] --build  build dist/Noxen.app (default: debug)
#   scripts/app.sh --check                formatting, clippy and tests

set -euo pipefail

project_dir="$(cd "$(dirname "$0")/.." && pwd)"
cd "$project_dir"

usage="Usage: scripts/app.sh --wizard | [debug|release] --build | --check"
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
    --wizard) action="wizard"; configuration="debug" ;;
    --build) action="build" ;;
    --check) action="check" ;;
    *) fail "$usage" ;;
  esac
done
[[ -n "$action" ]] || fail "$usage"
command -v cargo >/dev/null 2>&1 || fail "Rust was not found. Install the Rust toolchain and try again."

build_app() {
  local flags=()
  [[ "$configuration" == release ]] && flags=(--release)
  cargo build --locked -p noxen-mac ${flags[@]+"${flags[@]}"}
  rm -rf "$app_dir"
  mkdir -p "$app_dir/Contents/MacOS" "$app_dir/Contents/Resources"
  cp "$project_dir/target/$configuration/Noxen" "$app_dir/Contents/MacOS/Noxen"
  cp "$resources/Info.plist" "$app_dir/Contents/Info.plist"
  # A dev build gets its own identity so it can run next to a release build.
  if [[ "$configuration" == debug ]]; then
    /usr/libexec/PlistBuddy -c 'Set :CFBundleIdentifier com.cagatayldzz.noxen.dev' "$app_dir/Contents/Info.plist"
  fi
  codesign --force --sign - "$app_dir" >/dev/null 2>&1 || true
  echo "Built $app_dir"
}

case "$action" in
  build) build_app ;;
  wizard) build_app && open "$app_dir" ;;
  check)
    cargo fmt --all -- --check
    cargo clippy --locked --workspace --all-targets -- -D warnings
    cargo clippy --locked -p noxen-tv --target wasm32-unknown-unknown -- -D warnings
    cargo test --locked --workspace
    ;;
esac
