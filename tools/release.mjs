// Prepares a published version. Used by .github/workflows/release-desktop.yml.
//   node tools/release.mjs config 1.0.7     before building: writes release/config.json
//   node tools/release.mjs manifest 1.0.7   after building: leaves in release/ the files to upload
// UPDATE_PUBKEY is the public half of the signing key, NOTES what is new.
import { copyFileSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [, , step, version] = process.argv;
const need = (name) => process.env[name]?.trim() || (() => { throw new Error(`Missing ${name}`); })();
if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) throw new Error("The version must look like 1.0.7");
const releases = `https://github.com/${need("GITHUB_REPOSITORY")}/releases`;
mkdirSync("release", { recursive: true });

if (step === "config") {
  writeFileSync("release/config.json", JSON.stringify({
    version,
    bundle: { createUpdaterArtifacts: true },
    plugins: { updater: { pubkey: need("UPDATE_PUBKEY"), endpoints: [`${releases}/latest/download/latest.json`], requireSignedVersion: true } },
  }));
} else if (step === "manifest") {
  const folder = join(process.env.CARGO_TARGET_DIR || "src-tauri/target", "release/bundle/nsis");
  const setup = readdirSync(folder).filter((f) => f.endsWith(`_${version}_x64-setup.exe`));
  if (setup.length !== 1) throw new Error(`Expected one installer for ${version}, found ${setup.length}`);
  copyFileSync(join(folder, setup[0]), "release/CozyPomodoroSetup.exe");
  writeFileSync("release/latest.json", JSON.stringify({
    version,
    notes: (process.env.NOTES ?? "").trim(),
    pub_date: new Date().toISOString(),
    platforms: { "windows-x86_64": {
      url: `${releases}/download/v${version}/CozyPomodoroSetup.exe`, signature: readFileSync(join(folder, `${setup[0]}.sig`), "utf8"),
    } },
  }, null, 1));
} else throw new Error("Use config or manifest");
