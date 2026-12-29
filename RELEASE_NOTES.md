# AudioBud v0.6.7 release notes

This Windows release protects your dictations from loss and makes the History
page show what is really saved.

## What is fixed

- **Your transcript is saved first.** AudioBud now writes each transcript to
  history before it sends the text to another app. If you quit or the paste
  fails, the text is still in history.
- **History shows every saved entry.** The page no longer looks empty after a
  cleanup removes the entries that were loaded.
- **Cleanup marks are correct.** The page marks the exact entries that the next
  recording will remove. Star an entry to keep it.
- **A transcription no longer unloads a model that another one is using.**
- **A slow model load is no longer reported as a failed transcription.**
- **Parakeet recovers better from repeated letters and words.**
- **Uninstalling after an update leaves nothing in the app folder.**

## What is new

- New built-in post-processing prompts appear after the update.
- A warning explains what to do when your processor cannot run Whisper on the
  graphics card.

## Download

- `AudioBud_0.6.7_x64-setup.exe` is the normal installer.
- `AudioBud_0.6.7_x64_en-US.msi` is the MSI installer.
- `AudioBud_0.6.7_x64-portable-webview-setup.exe` includes its own WebView2
  runtime.

All installers are signed, and `SHA256SUMS.txt` lists their checksums. If you
already have AudioBud from GitHub, the app can update itself. The Microsoft
Store version updates separately. This release has no Mac download.

## Known limits

Experimental output targeting remains Windows-only and off by default. Windows
can refuse to activate the selected window. If that happens, AudioBud does not
send input to a different window. The transcript stays available in history
and clipboard when copying is enabled.
