import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { appendFileSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const repository = resolve(dirname(fileURLToPath(import.meta.url)), "../..");

export function checkVersion(root, tag) {
  const json = (path) => JSON.parse(readFileSync(resolve(root, path), "utf8"));
  const tauri = json("apps/desktop/src-tauri/tauri.conf.json");
  const frontend = json("apps/desktop/package.json");
  const lock = json("apps/desktop/package-lock.json");
  const cargo = readFileSync(resolve(root, "apps/desktop/src-tauri/Cargo.toml"), "utf8");
  const section = cargo.split(/^\[package\]\s*$/m)[1]?.split(/^\[/m)[0];
  const rustVersion = section?.match(/^version\s*=\s*"([^"]+)"\s*$/m)?.[1];
  const cargoLock = readFileSync(resolve(root, "Cargo.lock"), "utf8");
  const lockedPackage = cargoLock.split(/^\[\[package\]\]\s*$/m)
    .find((entry) => /^name\s*=\s*"desktop"\s*$/m.test(entry));
  const lockedVersion = lockedPackage?.match(/^version\s*=\s*"([^"]+)"\s*$/m)?.[1];
  const version = tauri.version;

  assert.match(version, /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/);
  for (const [name, actual] of [
    ["Desktop Cargo.toml", rustVersion],
    ["Cargo.lock Desktop package", lockedVersion],
    ["package.json", frontend.version],
    ["package-lock.json", lock.version],
    ["package-lock.json root package", lock.packages?.[""]?.version],
  ]) {
    assert.equal(actual, version, `${name} must match Tauri version ${version}`);
  }
  if (tag !== undefined) {
    assert.equal(tag, `v${version}`, `Release tag must be v${version}`);
  }
  return { version, tag: `v${version}`, prerelease: version.split("+")[0].includes("-") };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const result = checkVersion(repository, process.argv[2] ?? process.env.RELEASE_TAG);
  console.log(`Application versions match: ${result.version}`);
  if (process.env.GITHUB_OUTPUT) {
    const sha = execFileSync("git", ["rev-parse", "HEAD"], { cwd: repository, encoding: "utf8" }).trim();
    appendFileSync(process.env.GITHUB_OUTPUT,
      `version=${result.version}\ntag=${result.tag}\nprerelease=${result.prerelease}\nsha=${sha}\n`);
  }
}
