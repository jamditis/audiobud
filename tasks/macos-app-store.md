# Mac App Store release plan

## Goal

Publish AudioBud 0.6.0 for Apple-silicon Macs through the Mac App Store. Keep the direct-download DMG build unchanged.

## Store identity

- App name: AudioBud
- Bundle ID: `tech.amditis.audiobud`
- Team ID: `5624SD289G`
- App Store Connect app ID: `6807177167`
- Version: `0.6.0`
- First App Store build: `1`

## Required package properties

- Use only public macOS APIs.
- Enable App Sandbox.
- Allow microphone input, outbound network connections, and access to files that the user selects, including write access for the personalization export save destination.
- Store app data and downloaded speech models in the app container.
- Sign the app with an App Store distribution certificate.
- Embed a Mac App Store Connect provisioning profile.
- Sign the installer package with a Mac Installer Distribution certificate.
- Require macOS 12 or later for the Apple-silicon-only package.
- Do not upload from the build script. Validate the exact package before a separate upload action.

## Work checklist

- [x] Add a separate Tauri App Store configuration.
- [x] Add App Store entitlements and export-compliance metadata.
- [x] Add a fail-closed package script and tests.
- [ ] Create and install the required Apple certificates. The 3rd Party Mac
      Developer Application identity is installed. The 3rd Party Mac Developer
      Installer identity was deleted from the keychain after the August 31
      build and is being recreated in the portal.
- [x] Create and embed the Mac App Store Connect provisioning profile. The
      profile is local and gitignored; the App Store config embeds it as
      `embedded.provisionprofile` at build time.
- [ ] Build and inspect the signed app and package.
- [ ] Install the sandboxed app and test model download, microphone recording, local transcription, the global shortcut, transcript delivery, clipboard restoration, and custom-model selection.
- [ ] Validate the package with Apple.
- [ ] Upload the validated package after confirmation.
- [ ] Select the processed build and submit the completed listing after confirmation.

## Review record

### Lane state, September 10, 2026

- This lane is the branch `release/v0.6.0-mas`, based on the exact published
  `v0.6.0` tag `f3c1c31` for channel parity with the direct download. The
  branch removes the `macos-private-api` Tauri feature, so it cannot build the
  direct-download DMG. Never merge it into `main`. DMG builds stay on the
  publication lanes.
- Lane files: `src-tauri/tauri.appstore.conf.json`,
  `src-tauri/Entitlements.appstore.plist`, `scripts/build-macos-app-store.sh`,
  `scripts/macos-app-store.test.ts`,
  `scripts/create-app-store-screenshots.mjs`, the `Info.plist` microphone
  string and `ITSAppUsesNonExemptEncryption` keys, and this file.
- Entitlements match Apple's current documentation:
  `com.apple.security.device.microphone` is the documented App Sandbox key for
  Xcode's Audio Input capability. `com.apple.security.device.audio-input` is
  retained as the legacy alias that already survived signing on August 31.
- The provisioning profile `AudioBud Mac App Store Connect` expires August 31,
  2027 and carries app id `5624SD289G.tech.amditis.audiobud`.
- Verification on this lane: 552 frontend and release-contract tests pass
  across 51 files, ESLint and Prettier are clean, `cargo fmt --check` is
  clean, the rebrand and translation checks pass, and the five App Store
  config tests pass.
- The August 31 package `artifacts/app-store/AudioBud_0.6.0_macos_app_store.pkg`
  was built from the stale pre-release `main` and is superseded. Do not use it
  as candidate evidence. A new package must be built from this lane.
- Known limits to test in the sandboxed run: the recording overlay loses
  transparency because public APIs cannot use the private transparency path.
  The fallback overlay keeps the panel's non-activating behavior and its
  visibility across Spaces and full-screen apps through public AppKit
  selectors.
- Accepted for build 1, with issues to file: `tauri-plugin-single-instance`
  binds its socket under `/tmp`, which App Sandbox forbids, so CLI remote
  control (`--toggle-transcription`, `--cancel`) does not forward in the
  store build; Dock launches stay single-instance through LaunchServices.
  Autostart still configures a LaunchAgent, which cannot start a sandboxed
  app at login; the toggle must be treated as non-functional until an
  SMAppService login-item path exists.

Not complete. Record the exact package path, SHA-256, signing identities, entitlements, profile, validation result, upload delivery ID, and App Store Connect build status here.
