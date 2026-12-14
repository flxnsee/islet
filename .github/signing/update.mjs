import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { run } from "@tauri-apps/cli";
import config from "../../crates/islet-app/tauri.conf.json" with { type: "json" };

const { version } = config;
const directory = process.argv[2];
const name = `Islet_${version}_x64_en-US.msi`;
const msi = join(directory, name);
const setup = join(directory, `Islet_${version}_x64_Setup.exe`);

// Setup stores the MSI verbatim with include_bytes!. Both install paths must
// deliver the exact same package, including its Windows signature.
const payload = readFileSync(msi);
if (!payload.length || !readFileSync(setup).includes(payload)) {
  throw new Error("Setup does not contain the release MSI.");
}

// Authenticode changes the MSI bytes. Only now can Tauri sign the update.
if (!process.env.TAURI_SIGNING_PRIVATE_KEY) throw new Error("Missing TAURI_SIGNING_PRIVATE_KEY.");
await run(["signer", "sign", "--app-version", version, msi]);
const signature = readFileSync(`${msi}.sig`, "utf8").trim();
if (!signature) throw new Error("Missing updater signature.");

const repo = config.bundle.homepage;
const update = { signature, url: `${repo}/releases/download/v${version}/${name}` };
const manifest = {
  version,
  notes: `See the [changelog](${repo}/blob/v${version}/CHANGELOG.md).`,
  pub_date: new Date().toISOString(),
  platforms: { "windows-x86_64": update, "windows-x86_64-msi": update },
};
writeFileSync(join(directory, "latest.json"), JSON.stringify(manifest, null, 2) + "\n");
