import { readFileSync } from "node:fs";

const packageVersion = JSON.parse(readFileSync("package.json", "utf8")).version;
const tauriVersion = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")).version;
const cargo = readFileSync("src-tauri/Cargo.toml", "utf8");
const cargoVersion = cargo.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
const npmLock = JSON.parse(readFileSync("package-lock.json", "utf8"));
const cargoLockVersion = readFileSync("src-tauri/Cargo.lock", "utf8").match(
  /name = "voicemorph-studio"\r?\nversion = "([^"]+)"/,
)?.[1];
const versions = {
  packageVersion,
  tauriVersion,
  cargoVersion,
  npmLockVersion: npmLock.version,
  npmRootVersion: npmLock.packages[""].version,
  cargoLockVersion,
};

if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(packageVersion)) {
  throw new Error(`Version is not valid SemVer: ${packageVersion}`);
}
if (new Set(Object.values(versions)).size !== 1) {
  throw new Error(`Version mismatch: ${JSON.stringify(versions)}`);
}

const tag = process.env.RELEASE_TAG?.replace(/^v/, "");
if (tag && tag !== packageVersion) {
  throw new Error(`Tag ${tag} does not match application version ${packageVersion}`);
}
console.log(`Version fields are synchronized: ${packageVersion}`);
