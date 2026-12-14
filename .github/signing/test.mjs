import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import config from "../../crates/islet-app/tauri.conf.json" with { type: "json" };

function workspace(t) {
  const dir = mkdtempSync(join(tmpdir(), "islet signing "));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

test("Windows rejects unsigned files and other publishers", (t) => {
  const file = join(workspace(t), "unsigned.exe");
  writeFileSync(file, "unsigned");
  for (const path of [file, process.execPath]) {
    const result = spawnSync("pwsh", ["-NoProfile", "-File", ".github/signing/verify.ps1", path], {
      encoding: "utf8",
    });
    assert.equal(result.status, 1, result.stderr);
    assert.match(result.stderr, /Invalid Authenticode|Expected a timestamped/);
  }
});

test("the update signs only the exact MSI embedded in Setup", (t) => {
  const dir = workspace(t);
  const { version } = config;
  const name = `Islet_${version}_x64_en-US.msi`;
  const msi = join(dir, name);
  writeFileSync(msi, "before signing");
  writeFileSync(join(dir, `Islet_${version}_x64_Setup.exe`), "wrapper [after signing]");
  const key = join(dir, "test.key");
  const generate = spawnSync(process.execPath, [
    "node_modules/@tauri-apps/cli/tauri.js", "signer", "generate", "--ci", "--password=", "-w", key,
  ]);
  assert.equal(generate.status, 0, generate.stderr.toString());
  const prepare = () => spawnSync(process.execPath, [".github/signing/update.mjs", dir], {
    encoding: "utf8",
    env: { ...process.env, TAURI_SIGNING_PRIVATE_KEY: readFileSync(key, "utf8"), TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "" },
  });
  const mismatch = prepare();
  assert.equal(mismatch.status, 1);
  assert.match(mismatch.stderr, /does not contain the release MSI/);

  writeFileSync(msi, "after signing");
  const result = prepare();
  assert.equal(result.status, 0, result.stderr);
  const manifest = JSON.parse(readFileSync(join(dir, "latest.json"), "utf8"));
  assert.equal(manifest.version, version);
  const signature = readFileSync(`${msi}.sig`, "utf8").trim();
  assert.ok(Buffer.from(signature, "base64").toString().includes(`\tversion:${version}\n`));
  for (const platform of ["windows-x86_64", "windows-x86_64-msi"]) {
    assert.deepEqual(manifest.platforms[platform], {
      signature, url: `https://github.com/flxnsee/islet/releases/download/v${version}/${name}`,
    });
  }
});
