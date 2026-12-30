# Mac App Store release plan

## Goal

Publish AudioBud 0.6.7 for Apple-silicon Macs through the Mac App Store. Keep the direct-download DMG build unchanged.

## Store identity

- App name: AudioBud
- Bundle ID: `tech.amditis.audiobud`
- Team ID: `5624SD289G`
- App Store Connect app ID: `6807177167`
- Version: `0.6.7`
- App Store build: `6` (Apple reviewed 0.6.0 build 1, and that build has expired)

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
- [x] Install the sandboxed app and test model download, microphone recording,
      local transcription, the global shortcut, transcript delivery, and
      restoration of clipboard text.
- [x] Validate the package with Apple.
- [x] Upload the validated package after confirmation.
- [x] Select the processed build and submit the completed listing after confirmation.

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

### Lane state, December 30, 2026

- The lane is now `release/v0.6.7-mas`. It merges the tag `v0.6.7` into
  `release/v0.6.0-mas`. Never merge it into `main`.
- The Mac App Store delivers updates. The footer and the tray no longer offer
  an update action, and the updater plugin is not compiled for macOS.
- The autostart switch is hidden. App Sandbox refused the LaunchAgent file in a
  probe app with the same entitlements.
- The donation button is hidden because App Review restricts payment links.
- The microphone permission text now names the input level meter, because the
  General page opens the microphone to draw it.
- Quitting with a model in memory crashed in ggml's Metal cleanup code. The app
  now ends after its plugins save their state.
- Probe results in the sandbox: muting the system output, reading the lid state
  and finding a battery work. The single-instance socket in `/tmp` is refused,
  so the command-line remote control does not work in this build.

### December 30 package record

- Source commit: `eebf055` on `release/v0.6.7-mas`
- Package: `artifacts/app-store/AudioBud_0.6.7_macos_app_store.pkg`
- SHA-256: `0339c4b4b1c1b7fd876689d6e53b7551cd37c054239fbe5ffaa1524cd18d5c60`
- Version `0.6.7`, bundle version `6`, thin arm64, macOS 12.0 or later
- Tested on macOS 27.3.1 with a Developer ID copy of the same app that has the
  sandbox entitlements: the recording overlay, and five quits with the model
  loaded.
- Tested on build 4 and not repeated on build 6: the permission page, both
  permission grants, Whisper Turbo download, and dictation into TextEdit. Builds
  5 and 6 change only the overlay and add a Whisper license link to About.
- The overlay window draws an opaque page, because transparency needs a private
  API. The app clips the window to the pill. The corner radius in `overlay.rs`
  must match `RecordingOverlay.css`.
- Not tested: push-to-talk, post-processing, models other than Whisper Turbo, and Apple
  validation.
- Apple validation: refused the first build 6 package on December 30 (error
  90255, one file that only its owner could read). The package above has the same
  app with corrected file modes. It passed validation and was uploaded on
  December 30 (delivery `87597686-ca57-4d2a-bf67-ea2867b628f7`, state VALID).
- App Store Connect: the version record is 0.6.7 with build 6, the review notes
  and the screen recording. The release setting is AFTER_APPROVAL.
- Mainland China is off in the availability, by Joe's decision. Apple asks for
  two compliance declarations before an app can be offered there. The other 174
  territories are on.
- Submitted for review on December 30, 2026 at 5:06 PM ET. State:
  WAITING_FOR_REVIEW.

### Open points before the reply

- The app has no notice file for the downloadable speech models. Check the
  license of each model before a reply says anything about model licenses.
- A user can add a Whisper GGML file only by copying it into the models folder
  inside the app container. There is no import button, so the reply does not
  mention custom models.

## App Review Guideline 2.1 draft

Paste into App Store Connect after the screen recording is attached. AudioBud
has no registration, login, or account-deletion flow.

### Purpose, audience, and value

AudioBud is a dictation app for people who want to enter text in Mac apps by
speaking. Press a shortcut, speak, and press the shortcut again. AudioBud
inserts the transcript into the focused text field. A model on the Mac turns
the speech into text, and the audio is not uploaded. There is no AudioBud
account. Cloud post-processing of the text is optional. It is off until the
user turns it on and configures a provider.

### Setup and access

No credentials or sample files are required. The first model download needs an
internet connection.

1. Install AudioBud and open it from Applications.
2. Under Microphone access, click "Grant permission" and allow it. Under
   Accessibility access, click "Open System Settings". If AudioBud is
   in the list on the page that opens, turn it on. If it is not, click +,
   select AudioBud under "Recently Requested" and allow it. AudioBud needs
   Microphone access to record. It needs Accessibility access for the global
   shortcut and to insert text in other apps.
3. Click Whisper Turbo, which is marked Recommended. The download is 1.5 GB.
   A smaller model such as Moonshine V2 Tiny (31 MB) also works.
4. Click in a text field in another app, for example a new TextEdit document.
5. Press Option+Space to start recording, speak, then press Option+Space again
   to stop. The transcript appears in the text field. A push-to-talk switch in
   the General settings changes this to hold-to-talk.

The orange microphone indicator also appears while the General settings page is
open, because that page shows a live input level meter. The meter does not save
audio.

### Services, tools, and platforms

- macOS microphone, Accessibility, and clipboard facilities.
- Speech models that run on the Mac: Whisper (Small, Medium, Turbo, Large, and
  Breeze ASR), Parakeet, Moonshine, SenseVoice, GigaAM, Canary, and Cohere.
  Silero voice activity detection is included in the app.
- Speech models are data files. The app downloads a model from the AudioBud
  project on GitHub Releases when the user selects it.
- The Mac App Store delivers app updates. The app has no other update function.
- Optional post-processing of the transcript, off by default. The user can
  select Apple Intelligence, which runs on the Mac where macOS supports it, or
  one of these services with the user's own API key: OpenAI, Anthropic, Z.AI,
  OpenRouter, Groq, Cerebras, and AWS Bedrock (Mantle). A custom
  OpenAI-compatible address is also possible. These services receive the
  transcript text and the selected prompt. They do not receive audio.
- No AudioBud authentication or payment service.

### Regional behavior

The app has no region-gated features or content. It operates the same in every
region. The availability of Apple Intelligence and of the optional outside
services depends on their providers.

### Regulated or restricted material

AudioBud is a general-purpose dictation utility. It does not provide regulated
services. The speech models come from third parties.
