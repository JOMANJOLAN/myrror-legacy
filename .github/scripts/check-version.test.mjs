import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { checkVersion } from "./check-version.mjs";

function fixture(t, version = "0.1.0") {
  const root = mkdtempSync(join(tmpdir(), "myrror-version-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, "apps/desktop/src-tauri"), { recursive: true });
  for (const [path, value] of [
    ["apps/desktop/src-tauri/tauri.conf.json", { version }],
    ["apps/desktop/package.json", { version }],
    ["apps/desktop/package-lock.json", { version, packages: { "": { version } } }],
  ]) writeFileSync(join(root, path), JSON.stringify(value));
  writeFileSync(join(root, "apps/desktop/src-tauri/Cargo.toml"),
    `[package]\nname = "desktop"\nversion = "${version}"\n\n[dependencies]\n`);
  writeFileSync(join(root, "Cargo.lock"),
    `version = 4\n\n[[package]]\nname = "desktop"\nversion = "${version}"\n`);
  return root;
}

test("matching manifests accept the matching version tag", (t) => {
  assert.deepEqual(checkVersion(fixture(t), "v0.1.0"),
    { version: "0.1.0", tag: "v0.1.0", prerelease: false });
});
test("a different tag cannot publish the same application version", (t) => {
  assert.throws(() => checkVersion(fixture(t), "v0.2.0"), /Release tag must be/);
});
test("a manifest mismatch blocks release", (t) => {
  const root = fixture(t);
  writeFileSync(join(root, "apps/desktop/package.json"), JSON.stringify({ version: "0.2.0" }));
  assert.throws(() => checkVersion(root), /package.json must match/);
});
test("npm lockfile root metadata must also match", (t) => {
  const root = fixture(t);
  const path = join(root, "apps/desktop/package-lock.json");
  const lock = JSON.parse(readFileSync(path, "utf8"));
  lock.packages[""].version = "0.2.0";
  writeFileSync(path, JSON.stringify(lock));
  assert.throws(() => checkVersion(root), /root package must match/);
});
test("release candidates are prereleases", (t) => {
  assert.equal(checkVersion(fixture(t, "0.2.0-rc.1"), "v0.2.0-rc.1").prerelease, true);
});
test("build metadata does not mark a stable version as a prerelease", (t) => {
  assert.equal(checkVersion(fixture(t, "0.2.0+build-test")).prerelease, false);
});

test("the locked Rust package version must match", (t) => {
  const root = fixture(t);
  writeFileSync(join(root, "Cargo.lock"),
    'version = 4\n\n[[package]]\nname = "desktop"\nversion = "0.2.0"\n');
  assert.throws(() => checkVersion(root), /Cargo.lock Desktop package must match/);
});
