import fs from "node:fs";
import path from "node:path";

const root = process.cwd();
const pkgPath = path.join(root, "package.json");
const tauriConfPath = path.join(root, "src-tauri", "tauri.conf.json");
const tauriCargoPath = path.join(root, "src-tauri", "Cargo.toml");
const rootCargoPath = path.join(root, "Cargo.toml");

const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));
const parts = String(pkg.version || "1.0.0")
  .split(".")
  .map((n) => parseInt(n, 10) || 0);

const major = parts[0] ?? 1;
const minor = parts[1] ?? 0;
const patch = (parts[2] ?? 0) + 1;
const nextVersion = `${major}.${minor}.${patch}`;

pkg.version = nextVersion;
fs.writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + "\n", "utf8");

const tauriConf = JSON.parse(fs.readFileSync(tauriConfPath, "utf8"));
tauriConf.version = nextVersion;
fs.writeFileSync(tauriConfPath, JSON.stringify(tauriConf, null, 2) + "\n", "utf8");

for (const cargoFile of [tauriCargoPath, rootCargoPath]) {
  let content = fs.readFileSync(cargoFile, "utf8");
  content = content.replace(/^version\s*=\s*"[^"]+"/m, `version = "${nextVersion}"`);
  fs.writeFileSync(cargoFile, content, "utf8");
}

console.log(`Version bumped to ${nextVersion}`);
