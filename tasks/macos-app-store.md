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
- [x] Create and install the required Apple certificates. Both the 3rd Party
      Mac Developer Application identity and the 3rd Party Mac Developer
      Installer identity are in the login keychain as of September 15, 2026.
- [x] Create and embed the Mac App Store Connect provisioning profile. The
      profile is local and gitignored; the App Store config embeds it as
      `embedded.provisionprofile` at build time.
- [x] Build and inspect the signed app and package. Evidence is in the
      September 15 package record below.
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

### Lane state, September 15, 2026

- Fetched `origin/main` at `afed54a` and merged it into `release/v0.6.0-mas`
  as `636d34a`. The merge keeps the published v0.6.0 docs from this lane;
  `origin/main` still describes v0.6.0 as a candidate.
- App Store config tests: 10 passed. `cargo check` without `overlay-panel`
  passed. The signed package was built with the Command Line Tools SDK
  (`MacOSX 26.5`) because the full Xcode license is not accepted (`sudo
  xcodebuild -license` still required). MAS signing does not use local
  notarization; Apple notarizes after upload.
- Open App Review issue: [#325](https://github.com/jamditis/audiobud/issues/325)
  (Guideline 2.1 information request for macOS v0.6.0 build 1, submission
  `fe180562-f848-49fa-aabd-6d992ca8dd87`). Draft notes below. Do not reply
  in App Store Connect until Joe confirms.

### September 15 package record

- Branch: `release/v0.6.0-mas` at `636d34a` (merge of `origin/main` `afed54a`).
- App: `src-tauri/target/release/bundle/macos/AudioBud.app`
- Package: `artifacts/app-store/AudioBud_0.6.0_macos_app_store.pkg`
- SHA-256: `8d4cb32436056f81c15773cc27d4012f78187a68eb49fc320680d68208ef2a9a`
- App identity: `3rd Party Mac Developer Application: Joe Amditis (5624SD289G)`
- Installer identity: `3rd Party Mac Developer Installer: Joe Amditis (5624SD289G)`
- Hardened runtime: yes (`flags=0x10000`)
- Architecture: thin arm64
- Version: `0.6.0` (short), bundle version `1`
- Minimum system: macOS 12.0
- Profile: `AudioBud Mac App Store Connect`, app id
  `5624SD289G.tech.amditis.audiobud`, expires 2027-08-31
- Entitlements: sandbox, application-identifier, team-identifier,
  microphone, audio-input, network.client, user-selected.read-write.
  No `get-task-allow`.
- `spctl` rejects the app, as expected for a Mac App Store identity.
- Upload, Apple validation, and App Store Connect build status: not started.

## App Review Guideline 2.1 draft

Paste into App Store Connect after the screen recording is attached. AudioBud
has no registration, login, or account-deletion flow.

### Purpose, audience, and value

AudioBud is a local-first dictation app for people who want to enter text in
any Mac app by speaking. Press a shortcut, speak, and AudioBud inserts the
transcript into the focused text field. Speech-to-text runs on the device
with a local model. There is no AudioBud account. Optional cloud
post-processing is off unless the user configures a provider and API key.

### Setup and access

No credentials or sample files are required.

1. Install AudioBud and open it from Applications.
2. Grant Microphone and Accessibility when asked. Both are required:
   Microphone for recording, Accessibility for the global shortcut and
   inserting text in other apps.
3. Download the recommended local model (Whisper Turbo on Apple Silicon).
4. Focus a text field outside AudioBud.
5. Press the configured shortcut once to start recording, speak, then press
   it again to stop and send. The macOS default shortcut is Option+Space.
   The default is toggle mode (`push_to_talk` is off). Hold-to-talk is
   optional in settings.

### Services, tools, and platforms

- macOS Microphone, Accessibility, clipboard, and text-input facilities.
- Local transcription engines (Whisper, Parakeet, Moonshine, SenseVoice,
  GigaAM, Canary, Cohere, custom Whisper GGML) and Silero voice activity
  detection. Models download from GitHub Releases.
- Manual macOS updates via the GitHub Releases link in the app footer.
- Optional on-device Apple Intelligence post-processing on supported Apple
  Silicon Macs.
- Optional text-only post-processing providers, disabled until the user
  configures one: OpenAI, Anthropic, Z.AI, OpenRouter, Groq, Cerebras, AWS
  Bedrock via Mantle, and custom OpenAI-compatible endpoints.
- No AudioBud authentication or payment service.

### Regional behavior

The submitted build has no region-gated features or content. It operates
the same in every region.

### Regulated or restricted material

AudioBud is a general-purpose dictation utility. It does not provide
regulated services or restricted third-party material. Additional
credentials or documentation are not applicable.
