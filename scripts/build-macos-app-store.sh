#!/bin/bash

set -euo pipefail

SCRIPT_DIRECTORY=$(cd "$(dirname "$0")" && pwd)
REPOSITORY_ROOT=$(cd "$SCRIPT_DIRECTORY/.." && pwd)
PROFILE_PATH="$REPOSITORY_ROOT/src-tauri/AudioBud_Mac_App_Store.provisionprofile"
APP_PATH="$REPOSITORY_ROOT/src-tauri/target/release/bundle/macos/AudioBud.app"
OUTPUT_DIRECTORY="$REPOSITORY_ROOT/artifacts/app-store"
APP_VERSION=$(sed -n 's/^  "version": "\(.*\)",$/\1/p' "$REPOSITORY_ROOT/src-tauri/tauri.conf.json")
PACKAGE_PATH="$OUTPUT_DIRECTORY/AudioBud_${APP_VERSION}_macos_app_store.pkg"
EXPECTED_APPLICATION_IDENTIFIER="5624SD289G.tech.amditis.audiobud"
EXPECTED_TEAM_IDENTIFIER="5624SD289G"

fail() {
  echo "Error: $*" >&2
  exit 1
}

find_identity() {
  local pattern=$1
  security find-identity -v | sed -n 's/.*"\([^"]*\)".*/\1/p' | grep -E -m 1 "$pattern" || true
}

if [[ $(uname -s) != "Darwin" ]]; then
  fail "The Mac App Store package must be built on macOS."
fi

if [[ $(uname -m) != "arm64" ]]; then
  fail "This package is Apple-silicon-only and must be built on an Apple silicon Mac."
fi

[[ -n "$APP_VERSION" ]] || fail "Could not read the app version from tauri.conf.json."
command -v bun >/dev/null || fail "Bun is not installed."
xcrun --find productbuild >/dev/null || fail "Xcode productbuild is not available."
[[ -f "$PROFILE_PATH" ]] || fail "The Mac App Store Connect provisioning profile is missing at $PROFILE_PATH."

APP_SIGNING_IDENTITY=${AUDIOBUD_APP_SIGNING_IDENTITY:-}
if [[ -z "$APP_SIGNING_IDENTITY" ]]; then
  APP_SIGNING_IDENTITY=$(find_identity '^(Apple Distribution|3rd Party Mac Developer Application|Mac App Distribution):')
fi
[[ -n "$APP_SIGNING_IDENTITY" ]] || fail "No App Store application signing identity is installed."

INSTALLER_SIGNING_IDENTITY=${AUDIOBUD_INSTALLER_SIGNING_IDENTITY:-}
if [[ -z "$INSTALLER_SIGNING_IDENTITY" ]]; then
  INSTALLER_SIGNING_IDENTITY=$(find_identity '^(3rd Party Mac Developer Installer|Mac Installer Distribution):')
fi
[[ -n "$INSTALLER_SIGNING_IDENTITY" ]] || fail "No Mac Installer Distribution signing identity is installed."

PROFILE_WORK_DIRECTORY=$(mktemp -d)
PROFILE_PLIST="$PROFILE_WORK_DIRECTORY/profile.plist"
security cms -D -i "$PROFILE_PATH" > "$PROFILE_PLIST"

# Fail closed on private APIs: the App Store build must resolve without the
# overlay-panel feature, or the binary ships Tauri's private-API code paths.
RESOLVED_TAURI_FEATURES=$(cd "$REPOSITORY_ROOT/src-tauri" && cargo tree --offline -e features -i tauri 2>/dev/null) ||
  fail "Could not resolve the Tauri feature graph."
if grep -q "macos-private-api" <<<"$RESOLVED_TAURI_FEATURES"; then
  fail "The resolved Tauri feature graph enables macos-private-api."
fi
if grep -q "tauri-nspanel" <<<"$RESOLVED_TAURI_FEATURES"; then
  fail "The resolved dependency graph contains tauri-nspanel."
fi

PROFILE_APPLICATION_IDENTIFIER=$(/usr/libexec/PlistBuddy -c "Print :Entitlements:com.apple.application-identifier" "$PROFILE_PLIST")
PROFILE_TEAM_IDENTIFIER=$(/usr/libexec/PlistBuddy -c "Print :Entitlements:com.apple.developer.team-identifier" "$PROFILE_PLIST")

[[ "$PROFILE_APPLICATION_IDENTIFIER" == "$EXPECTED_APPLICATION_IDENTIFIER" ]] || fail "The provisioning profile belongs to $PROFILE_APPLICATION_IDENTIFIER, not $EXPECTED_APPLICATION_IDENTIFIER."
[[ "$PROFILE_TEAM_IDENTIFIER" == "$EXPECTED_TEAM_IDENTIFIER" ]] || fail "The provisioning profile belongs to team $PROFILE_TEAM_IDENTIFIER, not $EXPECTED_TEAM_IDENTIFIER."

mkdir -p "$OUTPUT_DIRECTORY"

cd "$REPOSITORY_ROOT"
APPLE_SIGNING_IDENTITY="$APP_SIGNING_IDENTITY" \
  bun run tauri build --bundles app --config src-tauri/tauri.appstore.conf.json --ci

[[ -d "$APP_PATH" ]] || fail "Tauri did not create $APP_PATH."

# The bundle keeps the file modes of this checkout. Apple refuses a package with
# files that only their owner can read (error 90255).
chmod -R a+rX "$APP_PATH"

codesign --verify --deep --strict --verbose=2 "$APP_PATH"

ENTITLEMENTS_WORK_DIRECTORY=$(mktemp -d)
SIGNED_ENTITLEMENTS="$ENTITLEMENTS_WORK_DIRECTORY/entitlements.plist"
codesign -d --entitlements :- "$APP_PATH" > "$SIGNED_ENTITLEMENTS"

SIGNED_SANDBOX=$(/usr/libexec/PlistBuddy -c "Print :com.apple.security.app-sandbox" "$SIGNED_ENTITLEMENTS")
SIGNED_APPLICATION_IDENTIFIER=$(/usr/libexec/PlistBuddy -c "Print :com.apple.application-identifier" "$SIGNED_ENTITLEMENTS")
SIGNED_TEAM_IDENTIFIER=$(/usr/libexec/PlistBuddy -c "Print :com.apple.developer.team-identifier" "$SIGNED_ENTITLEMENTS")

[[ "$SIGNED_SANDBOX" == "true" ]] || fail "The signed app does not enable App Sandbox."
[[ "$SIGNED_APPLICATION_IDENTIFIER" == "$EXPECTED_APPLICATION_IDENTIFIER" ]] || fail "The signed app has the wrong application identifier."
[[ "$SIGNED_TEAM_IDENTIFIER" == "$EXPECTED_TEAM_IDENTIFIER" ]] || fail "The signed app has the wrong team identifier."

xcrun productbuild \
  --sign "$INSTALLER_SIGNING_IDENTITY" \
  --component "$APP_PATH" /Applications \
  "$PACKAGE_PATH"

pkgutil --check-signature "$PACKAGE_PATH"
shasum -a 256 "$PACKAGE_PATH"

echo "Mac App Store package: $PACKAGE_PATH"
