import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";

const read = (path: string) => readFileSync(path, "utf8");

describe("macOS App Store package", () => {
  test("uses a separate public-API App Store configuration", () => {
    const config = JSON.parse(read("src-tauri/tauri.appstore.conf.json"));

    expect(config.app.macOSPrivateApi).toBe(false);
    expect(config.bundle.category).toBe("Productivity");
    expect(config.bundle.macOS.bundleVersion).toBe("5");
    expect(config.bundle.macOS.minimumSystemVersion).toBe("12.0");
    expect(config.bundle.macOS.entitlements).toBe(
      "Entitlements.appstore.plist",
    );
    expect(config.bundle.macOS.files["embedded.provisionprofile"]).toBe(
      "AudioBud_Mac_App_Store.provisionprofile",
    );
  });

  test("declares only the required App Store sandbox access", () => {
    const entitlements = read("src-tauri/Entitlements.appstore.plist");

    for (const key of [
      "com.apple.security.app-sandbox",
      "com.apple.application-identifier",
      "com.apple.developer.team-identifier",
      "com.apple.security.device.microphone",
      "com.apple.security.device.audio-input",
      "com.apple.security.network.client",
      "com.apple.security.files.user-selected.read-write",
    ]) {
      expect(entitlements).toContain(`<key>${key}</key>`);
    }

    expect(entitlements).toContain(
      "<string>5624SD289G.tech.amditis.audiobud</string>",
    );
    expect(entitlements).toContain("<string>5624SD289G</string>");
    expect(entitlements).not.toContain("get-task-allow");
    expect(entitlements).not.toContain("network.server");
    expect(entitlements).not.toContain("user-selected.read-only");
  });

  test("declares the export-compliance value", () => {
    const info = read("src-tauri/Info.plist");

    expect(info).toMatch(
      /<key>ITSAppUsesNonExemptEncryption<\/key>\s*<false\/>/,
    );
  });

  test("keeps the provisioning profile out of source control", () => {
    const gitignore = read(".gitignore");

    expect(gitignore).toContain(
      "src-tauri/AudioBud_Mac_App_Store.provisionprofile",
    );
  });

  test("resolves without private-API dependencies", () => {
    const manifest = read("src-tauri/Cargo.toml");

    expect(manifest).toMatch(/^default = \[\]$/m);
    expect(manifest).toMatch(
      /tauri-nspanel = \{ git = [^\n]*optional = true \}/,
    );
    expect(manifest).toMatch(
      /overlay-panel = \["dep:tauri-nspanel", "tauri\/macos-private-api"\]/,
    );
    expect(manifest).not.toMatch(/^tauri = \{ [^\n]*"macos-private-api"/m);
  });

  test("gates the panel overlay behind the feature", () => {
    const overlay = read("src-tauri/src/overlay.rs");

    expect(overlay).toContain(
      '#[cfg(any(not(target_os = "macos"), not(feature = "overlay-panel")))]',
    );
    expect(overlay).toContain(
      '#[cfg(all(target_os = "macos", feature = "overlay-panel"))]',
    );

    const lib = read("src-tauri/src/lib.rs");
    expect(lib).toContain(
      '#[cfg(all(target_os = "macos", feature = "overlay-panel"))]',
    );
  });

  test("fails closed on a private-API feature graph", () => {
    const script = read("scripts/build-macos-app-store.sh");

    expect(script).toContain("cargo tree --offline -e features -i tauri");
    expect(script).toContain(
      "The resolved Tauri feature graph enables macos-private-api.",
    );
    expect(script).toContain(
      "The resolved dependency graph contains tauri-nspanel.",
    );
  });

  test("keeps the bindings command working for the moved generator", () => {
    const pkg = JSON.parse(read("package.json"));

    expect(pkg.scripts["bindings:generate"]).toContain(
      "--example generate-bindings",
    );
  });

  test("keeps the no-panel overlay non-activating and Space-visible", () => {
    const overlay = read("src-tauri/src/overlay.rs");

    expect(overlay).toContain("apply_public_window_behaviors");
    expect(overlay).toContain("setStyleMask");
    expect(overlay).toContain("NONACTIVATING_PANEL");
    expect(overlay).toContain("setCollectionBehavior");
    expect(overlay).not.toContain("setActivationBehavior");
  });

  test("provides a fail-closed package command", () => {
    const script = read("scripts/build-macos-app-store.sh");

    expect(script).toContain("set -euo pipefail");
    expect(script).toContain("security cms -D");
    expect(script).toContain("codesign --verify --deep --strict");
    expect(script).toContain("pkgutil --check-signature");
    expect(script).toContain("productbuild");
    expect(script).not.toContain("--upload-app");
  });
});
