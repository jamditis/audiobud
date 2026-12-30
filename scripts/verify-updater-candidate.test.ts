import { afterAll, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const powershell = Bun.which("pwsh");
const guardTest = powershell ? test : test.skip;
const directory = mkdtempSync(join(tmpdir(), "audiobud-updater-guard-"));
const evidence = join(directory, "evidence");

const environments = [
  {
    name: "local",
    GITHUB_ACTIONS: "",
    RUNNER_ENVIRONMENT: "",
    RUNNER_OS: "Windows",
  },
  {
    name: "self-hosted",
    GITHUB_ACTIONS: "true",
    RUNNER_ENVIRONMENT: "self-hosted",
    RUNNER_OS: "Windows",
  },
  {
    name: "non-Windows",
    GITHUB_ACTIONS: "true",
    RUNNER_ENVIRONMENT: "github-hosted",
    RUNNER_OS: "Linux",
  },
];

const parameters = {
  TargetCommit: "149caae5df9a1ac998e2080af3cfb93a74e5bf98",
  TargetTag: "v0.6.3",
  TargetVersion: "0.6.3",
  ArchivePath: join(directory, "missing.nsis.zip"),
  SignaturePath: join(directory, "missing.sig"),
  PriorInstallerPath: join(directory, "missing.exe"),
  EvidenceDirectory: evidence,
  PriorTag: "v0.6.0",
  PriorVersion: "0.6.0",
};

const command = `
$ErrorActionPreference = 'Stop'
$request = $env:UPDATER_GUARD_REQUEST | ConvertFrom-Json -AsHashtable
$parameters = $request.parameters
$errors = @{}
foreach ($environment in $request.environments) {
  $env:GITHUB_ACTIONS = $environment.GITHUB_ACTIONS
  $env:RUNNER_ENVIRONMENT = $environment.RUNNER_ENVIRONMENT
  $env:RUNNER_OS = $environment.RUNNER_OS
  try {
    & $request.script @parameters | Out-Null
    $errors[$environment.name] = 'The script did not stop'
  } catch {
    $errors[$environment.name] = $_.Exception.Message
  }
}
$errors | ConvertTo-Json -Compress
`;

// PowerShell can take more than 5 seconds to start on a new runner. One process
// checks each environment, and it runs before the tests so that its start does
// not count against the time limit of a test.
const result = powershell
  ? spawnSync(
      powershell,
      ["-NoProfile", "-NonInteractive", "-Command", command],
      {
        encoding: "utf8",
        env: {
          ...process.env,
          NO_COLOR: "1",
          UPDATER_GUARD_REQUEST: JSON.stringify({
            script: resolve("scripts/verify-updater-candidate.ps1"),
            parameters,
            environments,
          }),
        },
      },
    )
  : undefined;

afterAll(() => rmSync(directory, { recursive: true }));

guardTest.each(environments.map(({ name }) => [name]))(
  "rejects a %s environment before certificate setup",
  (name) => {
    expect(result!.stderr).toBe("");
    expect(result!.status).toBe(0);
    expect(JSON.parse(result!.stdout)[name]).toBe(
      "Updater verification requires a disposable GitHub-hosted Windows runner",
    );
    expect(existsSync(evidence)).toBe(false);
  },
);
