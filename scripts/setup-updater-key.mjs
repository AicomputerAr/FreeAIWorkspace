// Creates the key pair that signs auto-updates and puts the public half in
// tauri.conf.json.  `--check` only verifies that a public key is configured.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const config = "src-tauri/tauri.conf.json";
const current = JSON.parse(fs.readFileSync(config, "utf8")).plugins?.updater?.pubkey;

if (process.argv.includes("--check")) {
  if (!current) {
    console.error("No updater public key in tauri.conf.json. Run: pnpm updater:setup");
    process.exit(1);
  }
  process.exit(0);
}

const keyPath = path.join(os.homedir(), ".tauri", "freeaiworkspace.key");
if (fs.existsSync(keyPath)) {
  console.error(`A key already exists at ${keyPath}. It is kept as it is.`);
  console.error(`To use it, copy the content of ${keyPath}.pub into "pubkey" in ${config}.`);
  process.exit(1);
}
fs.mkdirSync(path.dirname(keyPath), { recursive: true });

// The signer asks for a password interactively.
execFileSync("pnpm", ["exec", "tauri", "signer", "generate", "-w", keyPath], {
  stdio: "inherit",
  shell: process.platform === "win32",
});

const pubkey = fs.readFileSync(`${keyPath}.pub`, "utf8").trim();
const text = fs.readFileSync(config, "utf8");
fs.writeFileSync(config, text.replace(/("pubkey"\s*:\s*")[^"]*(")/, `$1${pubkey}$2`));

console.log(`
Public key written to ${config}. Commit that change.

Add these GitHub repository secrets (Settings > Secrets and variables > Actions):
  TAURI_SIGNING_PRIVATE_KEY           content of ${keyPath}
  TAURI_SIGNING_PRIVATE_KEY_PASSWORD  the password you just chose

Keep a backup of the private key. If it is lost, installed copies can no longer
be updated automatically.
`);
