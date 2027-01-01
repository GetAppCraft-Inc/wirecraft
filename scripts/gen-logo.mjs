// Makes every app icon from the logo artwork, assets/app-icon/wirecraft-source.png.
//   npm install --no-save sharp && node scripts/gen-logo.mjs && npx tauri icon assets/app-icon/wirecraft.png
// The artwork's tile is cut out of its background. Small icons show only the owl's face: the whole bird is a smudge there.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const sharp = createRequire(process.env.SHARP_FROM ?? import.meta.url)("sharp");
const out = join(root, "assets/app-icon");
const source = join(out, "wirecraft-source.png");

// in pixels of the artwork, a little inside the edge so that none of the background shows
const TILE = { left: 466, top: 112, width: 1538, height: 1538 };
const FACE = { left: 854, top: 284, width: 760, height: 760 };
const N = 1024;

/** A crop of the artwork with rounded, transparent corners. */
async function tile(crop, radius) {
  const mask = Buffer.from(`<svg width="${N}" height="${N}"><rect width="${N}" height="${N}" rx="${radius * N}"/></svg>`);
  return sharp(await sharp(source).extract(crop).resize(N, N).png().toBuffer())
    .ensureAlpha()
    .composite([{ input: mask, blend: "dest-in" }])
    .png()
    .toBuffer();
}

const full = await tile(TILE, 0.232);
const face = await tile(FACE, 0.22);
writeFileSync(join(out, "wirecraft.png"), full);
const at = (size) => sharp(size <= 48 ? face : full).resize(size, size, { kernel: "lanczos3" });
for (const size of [16, 24, 32, 48, 64, 128, 256, 512, 1024]) {
  const dir = join(out, `hicolor/${size}x${size}/apps`);
  mkdirSync(dir, { recursive: true });
  await at(size).png({ compressionLevel: 9 }).toFile(join(dir, "dev.wirecraft.app.png"));
}
// in the app: the face beside the wordmark, the whole owl on the splash and welcome screens
await sharp(face).resize(96, 96).webp({ quality: 92 }).toFile(join(out, "wirecraft-small.webp"));
await sharp(full).resize(320, 320).webp({ quality: 92 }).toFile(join(root, "public/icon.webp"));
// the website
await sharp(full).resize(512, 512).webp({ quality: 92 }).toFile(join(root, "site/public/img/wirecraft.webp"));
await at(32).png().toFile(join(root, "site/public/img/favicon.png"));
