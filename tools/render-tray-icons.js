// Rend les icônes tray SVG (docs/design/icons) en PNG aux tailles 100 % à 200 %.
// Usage : node tools/render-tray-icons.js   (Playwright + Chromium requis)
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');
const { pack } = require('./png-pack');

const SRC = path.join(__dirname, '..', 'docs', 'design', 'icons');
const OUT = path.join(__dirname, '..', 'crates', 'platform', 'assets', 'tray');
const SIZES = [16, 20, 24, 32];

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage();
  for (const file of fs.readdirSync(SRC).filter((f) => f.startsWith('tray-') && f.endsWith('.svg'))) {
    const svg = fs.readFileSync(path.join(SRC, file), 'utf8');
    for (const size of SIZES) {
      await page.setViewportSize({ width: size, height: size });
      await page.setContent(
        `<style>html,body{margin:0;background:transparent}svg{display:block;width:${size}px;height:${size}px}</style>${svg}`,
      );
      const png = await page.screenshot({ omitBackground: true });
      // Intégrées au résident : au plus compact (budget de taille).
      fs.writeFileSync(path.join(OUT, `${file.slice(0, -4)}-${size}.png`), pack(png));
    }
  }
  await browser.close();
})();
