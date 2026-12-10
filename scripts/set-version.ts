// Writes one version into every manifest Tauri and Cargo read, so the built app reports the release version.
// Releases pass the upstream Vikunja version the frontend was built from (the tag without its "v").
// Usage: node scripts/set-version.ts <major.minor.patch>
import { readFileSync, writeFileSync } from "node:fs";

const version = process.argv[2];
// Strict major.minor.patch: the Windows bundlers reject non-numeric prerelease suffixes.
if (!version || !/^\d+\.\d+\.\d+$/.test(version)) {
  console.error("Usage: node scripts/set-version.ts <major.minor.patch>");
  process.exit(2);
}

function setJsonVersion(path: string) {
  const json = JSON.parse(readFileSync(path, "utf8"));
  json.version = version;
  writeFileSync(path, `${JSON.stringify(json, null, 2)}\n`);
}

setJsonVersion("package.json");
setJsonVersion("src-tauri/tauri.conf.json");

const cargoPath = "src-tauri/Cargo.toml";
const cargo = readFileSync(cargoPath, "utf8");
const updated = cargo.replace(/(\[package\][^[]*?\nversion = ")[^"]*(")/, `$1${version}$2`);
if (updated === cargo && !cargo.includes(`version = "${version}"`)) throw new Error(`No [package] version in ${cargoPath}`);
writeFileSync(cargoPath, updated);

console.log(`version set to ${version}`);
