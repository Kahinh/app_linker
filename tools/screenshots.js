// Captures de l'interface pour la documentation (#43) : docs/images/*.png, clair et sombre.
// Prérequis : `(cd ui && npm ci && npm run build)`. Usage : node tools/screenshots.js
// L'interface hors de Tauri affiche la configuration de démonstration (ui/src/lib/backend.ts).
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright');

const root = path.join(__dirname, '..');
const dist = path.join(root, 'ui', 'dist');
const out = path.join(root, 'docs', 'images');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.woff2': 'font/woff2' };

const shots = [
  { file: 'dossiers-clair.png', scheme: 'light' },
  { file: 'dossiers-sombre.png', scheme: 'dark' },
  { file: 'parametres-sombre.png', scheme: 'dark', keys: 'Control+Comma' },
];

function serve() {
  const server = http.createServer((req, res) => {
    const name = decodeURIComponent(new URL(req.url, 'http://x').pathname);
    const file = path.join(dist, name === '/' ? 'index.html' : name);
    if (!file.startsWith(dist) || !fs.existsSync(file)) return res.writeHead(404).end();
    res.writeHead(200, { 'content-type': types[path.extname(file)] ?? 'application/octet-stream' });
    fs.createReadStream(file).pipe(res);
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve(server)));
}

(async () => {
  if (!fs.existsSync(path.join(dist, 'index.html'))) throw new Error('ui/dist absent : lancer `npm run build` dans ui');
  const server = await serve();
  const url = `http://127.0.0.1:${server.address().port}/`;
  const browser = await chromium.launch();
  fs.mkdirSync(out, { recursive: true });
  for (const shot of shots) {
    // Taille de la fenêtre de l'interface (ui/src-tauri/src/window.rs), en haute densité.
    const page = await browser.newPage({ viewport: { width: 960, height: 640 }, deviceScaleFactor: 2, colorScheme: shot.scheme, locale: 'fr-FR' });
    await page.goto(url);
    await page.waitForLoadState('networkidle');
    if (shot.keys) await page.keyboard.press(shot.keys);
    await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(out, shot.file) });
    await page.close();
    console.log(`docs/images/${shot.file}`);
  }
  await browser.close();
  server.close();
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
