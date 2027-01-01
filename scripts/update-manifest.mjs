// The signed list of downloads that WireCraft's auto-update reads.
//
//   node scripts/update-manifest.mjs keygen <private-key-file>     once: prints the public key for updater.rs
//   node scripts/update-manifest.mjs sign <version> <folder>       writes latest.json and latest.json.sig into it
//   node scripts/update-manifest.mjs verify <folder> <public-key>  checks both, and every file they list
//
// `sign` takes the private key from UPDATE_SIGNING_KEY. One signature covers the version and the SHA-256 of every
// package, so an update is installed only if it was signed for exactly that version.
import { createHash, createPrivateKey, createPublicKey, generateKeyPairSync, sign, verify } from "node:crypto";
import { existsSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

// what the program asks for → the file that is published
const PACKAGES = {
  "windows-x64-setup": "WireCraft-windows-x64-setup.exe",
  "linux-x64-appimage": "WireCraft-linux-x64.AppImage",
  "macos-app": "WireCraft-macos-universal.app.tar.gz",
};
const sha256 = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");
// the 32 key bytes are the end of the DER encoding
const rawPublic = (key) => createPublicKey(key).export({ type: "spki", format: "der" }).subarray(-32);
const fail = (message) => {
  console.error(message);
  process.exit(1);
};

const [command, a, b] = process.argv.slice(2);
if (command === "keygen" && a) {
  const { privateKey } = generateKeyPairSync("ed25519");
  // fails rather than replace a key: losing one means installed copies can never update again
  writeFileSync(a, privateKey.export({ type: "pkcs8", format: "der" }).toString("base64"), { mode: 0o600, flag: "wx" });
  console.log(rawPublic(privateKey).toString("base64"));
} else if (command === "sign" && a && b) {
  if (!process.env.UPDATE_SIGNING_KEY) fail("UPDATE_SIGNING_KEY is not set");
  const key = createPrivateKey({ key: Buffer.from(process.env.UPDATE_SIGNING_KEY.trim(), "base64"), type: "pkcs8", format: "der" });
  const packages = {};
  for (const [id, file] of Object.entries(PACKAGES)) {
    const path = join(b, file);
    if (existsSync(path)) packages[id] = { file, size: statSync(path).size, sha256: sha256(path) };
  }
  if (!Object.keys(packages).length) fail(`No package to sign in ${b}`);
  const json = Buffer.from(JSON.stringify({ version: a.replace(/^v/, ""), packages }, null, 2) + "\n");
  writeFileSync(join(b, "latest.json"), json);
  writeFileSync(join(b, "latest.json.sig"), sign(null, json, key).toString("base64") + "\n");
  console.log(`Signed ${Object.keys(packages).join(", ")} for ${a}`);
} else if (command === "verify" && a && b) {
  const json = readFileSync(join(a, "latest.json"));
  const der = Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), Buffer.from(b, "base64")]);
  const key = createPublicKey({ key: der, type: "spki", format: "der" });
  if (!verify(null, json, key, Buffer.from(readFileSync(join(a, "latest.json.sig"), "utf8"), "base64"))) fail("Bad signature");
  for (const p of Object.values(JSON.parse(json).packages)) if (sha256(join(a, p.file)) !== p.sha256) fail(`${p.file} has changed`);
  console.log("OK");
} else {
  fail("Usage: update-manifest.mjs keygen <file> | sign <version> <folder> | verify <folder> <public-key>");
}
