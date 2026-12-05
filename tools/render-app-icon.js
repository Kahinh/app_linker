// Rend l'icône de l'app (docs/design/icons/app-icon.svg) : ui/src-tauri/icons/icon.png (256 px)
// et icon.ico (16 à 256 px, images PNG) pour l'interface, et la même icône pour le résident
// (crates/daemon/assets/applinker.ico, intégrée à applinker.exe par son build.rs).
// Usage : node tools/render-app-icon.js   (Playwright + Chromium requis)
const { chromium } = require('playwright');
const { pack } = require('./png-pack');
const fs = require('fs');
const path = require('path');

const ROOT = path.join(__dirname, '..');
const SVG = fs.readFileSync(path.join(ROOT, 'docs', 'design', 'icons', 'app-icon.svg'), 'utf8');
const OUT = path.join(ROOT, 'ui', 'src-tauri', 'icons');
const SIZES = [16, 20, 24, 32, 40, 48, 64, 256];
// Le résident a un budget de taille (perf-budget) : pas de 256 px, Windows agrandit le 64 px
// là où il en faudrait (grandes icônes de l'Explorateur seulement).
const RESIDENT_MAX = 64;

/** Fichier ICO dont chaque image est un PNG (format accepté depuis Windows Vista). */
function ico(images) {
  const header = Buffer.alloc(6 + 16 * images.length);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(images.length, 4);
  let offset = header.length;
  images.forEach(({ size, png }, i) => {
    const e = 6 + 16 * i;
    header.writeUInt8(size >= 256 ? 0 : size, e);
    header.writeUInt8(size >= 256 ? 0 : size, e + 1);
    header.writeUInt16LE(1, e + 4);
    header.writeUInt16LE(32, e + 6);
    header.writeUInt32LE(png.length, e + 8);
    header.writeUInt32LE(offset, e + 12);
    offset += png.length;
  });
  return Buffer.concat([header, ...images.map((i) => i.png)]);
}

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage();
  const images = [];
  for (const size of SIZES) {
    await page.setViewportSize({ width: size, height: size });
    await page.setContent(
      `<style>html,body{margin:0;background:transparent}svg{display:block;width:${size}px;height:${size}px}</style>${SVG}`,
    );
    images.push({ size, png: pack(await page.screenshot({ omitBackground: true })) });
  }
  await browser.close();
  fs.mkdirSync(OUT, { recursive: true });
  fs.writeFileSync(path.join(OUT, 'icon.ico'), ico(images));
  const resident = path.join(ROOT, 'crates', 'daemon', 'assets');
  fs.mkdirSync(resident, { recursive: true });
  fs.writeFileSync(path.join(resident, 'applinker.ico'), ico(images.filter((i) => i.size <= RESIDENT_MAX)));
  fs.writeFileSync(path.join(OUT, 'icon.png'), images[images.length - 1].png);
})();
