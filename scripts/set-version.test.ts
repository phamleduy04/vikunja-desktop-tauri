import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, test } from "node:test";

const script = join(import.meta.dirname, "set-version.ts");
let dir = "";

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), "set-version-"));
  mkdirSync(join(dir, "src-tauri"));
  writeFileSync(join(dir, "package.json"), '{"name":"app","version":"0.1.0"}\n');
  writeFileSync(join(dir, "src-tauri/tauri.conf.json"), '{"productName":"App","version":"0.1.0"}\n');
  writeFileSync(
    join(dir, "src-tauri/Cargo.toml"),
    '[package]\nname = "app"\nversion = "0.1.0"\n\n[dependencies]\nserde = { version = "1" }\n',
  );
});

afterEach(() => rmSync(dir, { recursive: true, force: true }));

function run(...args: string[]) {
  return spawnSync(process.execPath, [script, ...args], { cwd: dir, encoding: "utf8" });
}

test("writes the version into package.json, tauri.conf.json and the Cargo package", () => {
  assert.equal(run("2.8.0").status, 0);
  assert.equal(JSON.parse(readFileSync(join(dir, "package.json"), "utf8")).version, "2.8.0");
  assert.equal(JSON.parse(readFileSync(join(dir, "src-tauri/tauri.conf.json"), "utf8")).version, "2.8.0");
  const cargo = readFileSync(join(dir, "src-tauri/Cargo.toml"), "utf8");
  assert.match(cargo, /\[package\]\nname = "app"\nversion = "2\.8\.0"\n/);
  assert.match(cargo, /serde = \{ version = "1" \}/);
});

test("rejects a missing or non major.minor.patch version", () => {
  assert.equal(run().status, 2);
  assert.equal(run("2.8.0-rc1").status, 2);
  assert.equal(run("v2.8.0").status, 2);
  assert.equal(JSON.parse(readFileSync(join(dir, "package.json"), "utf8")).version, "0.1.0");
});
