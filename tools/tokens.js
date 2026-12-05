// Génère ui/src/lib/tokens.css depuis docs/design/tokens.json (source unique des valeurs).
// Usage : node tools/tokens.js [--check]   (--check : échoue si le fichier n'est pas à jour)
const fs = require('fs');
const path = require('path');

const ROOT = path.join(__dirname, '..');
const SRC = path.join(ROOT, 'docs', 'design', 'tokens.json');
const OUT = path.join(ROOT, 'ui', 'src', 'lib', 'tokens.css');

const tokens = JSON.parse(fs.readFileSync(SRC, 'utf8'));

/** Variables `--prefix-name: value;` d'un groupe de tokens simples. */
function vars(group, prefix, format = (v) => v) {
  return Object.entries(group)
    .filter(([name]) => !name.startsWith('$'))
    .map(([name, token]) => `  --${prefix}-${name}: ${format(token.$value)};`);
}

function typography(group) {
  return Object.entries(group)
    .filter(([name, t]) => t.$type === 'typography')
    .flatMap(([name, t]) => [
      `  --type-${name}-size: ${t.$value.fontSize};`,
      `  --type-${name}-line: ${t.$value.lineHeight};`,
      `  --type-${name}-weight: ${t.$value.fontWeight};`,
    ]);
}

function motion(group) {
  return Object.entries(group).map(([name, t]) =>
    t.$type === 'cubicBezier'
      ? `  --motion-${name}: cubic-bezier(${t.$value.join(', ')});`
      : `  --motion-${name}: ${t.$value};`,
  );
}

const stack = (token) => token.$value.map((f) => (f.includes(' ') ? `"${f}"` : f)).join(', ');
const shared = [
  `  --font-family: ${stack(tokens.font.family)};`,
  `  --font-mono: ${stack(tokens.font.mono)};`,
  ...typography(tokens.font),
  ...vars(tokens.space, 'space'),
  ...vars(tokens.radius, 'radius'),
  ...vars(tokens.size, 'size'),
  ...motion(tokens.motion),
];
const light = [...vars(tokens.color.light, 'color'), ...vars(tokens.shadow.light, 'shadow')];
const dark = [...vars(tokens.color.dark, 'color'), ...vars(tokens.shadow.dark, 'shadow')];

const css = `/* Généré par tools/tokens.js depuis docs/design/tokens.json : ne pas modifier à la main. */

:root {
${shared.join('\n')}
}

:root,
:root[data-theme='light'] {
  color-scheme: light;
${light.join('\n')}
}

@media (prefers-color-scheme: dark) {
  :root:not([data-theme='light']) {
    color-scheme: dark;
${dark.map((l) => '  ' + l).join('\n')}
  }
}

:root[data-theme='dark'] {
  color-scheme: dark;
${dark.join('\n')}
}
`;

if (process.argv.includes('--check')) {
  const current = fs.existsSync(OUT) ? fs.readFileSync(OUT, 'utf8') : '';
  if (current !== css) {
    console.error('ui/src/lib/tokens.css n\'est pas à jour : lancer node tools/tokens.js');
    process.exit(1);
  }
} else {
  fs.mkdirSync(path.dirname(OUT), { recursive: true });
  fs.writeFileSync(OUT, css);
  console.log(`écrit : ${path.relative(ROOT, OUT)}`);
}
