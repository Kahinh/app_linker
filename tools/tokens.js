// Génère ui/src/lib/tokens.css et crates/platform/src/palette.rs (couleurs du mini-menu natif)
// depuis docs/design/tokens.json (source unique des valeurs).
// Usage : node tools/tokens.js [--check]   (--check : échoue si le fichier n'est pas à jour)
const fs = require('fs');
const path = require('path');

const ROOT = path.join(__dirname, '..');
const SRC = path.join(ROOT, 'docs', 'design', 'tokens.json');
const OUT = path.join(ROOT, 'ui', 'src', 'lib', 'tokens.css');
const RUST = path.join(ROOT, 'crates', 'platform', 'src', 'palette.rs');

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

/** `#RRGGBB[AA]` → [r, g, b, a]. */
function rgba(hex) {
  const n = hex.slice(1);
  const byte = (i) => parseInt(n.slice(i, i + 2), 16);
  return [byte(0), byte(2), byte(4), n.length === 8 ? byte(6) / 255 : 1];
}

/**
 * Couleurs opaques `0xRRGGBB` pour le dessin GDI, qui ignore la transparence : une couleur
 * translucide est mélangée à l'avance au fond du mini-menu (`bg-layer`).
 */
function palette(theme) {
  const group = tokens.color[theme];
  const [br, bg, bb] = rgba(group['bg-layer'].$value);
  return Object.entries(group)
    .filter(([name]) => !name.startsWith('$'))
    .map(([name, token]) => {
      const [r, g, b, a] = rgba(token.$value);
      const mix = (c, under) => Math.round(c * a + under * (1 - a));
      const hex = [mix(r, br), mix(g, bg), mix(b, bb)].map((c) => c.toString(16).padStart(2, '0')).join('');
      return `    ${name.replace(/-/g, '_')}: 0x${hex.toUpperCase()},`;
    });
}

const fields = Object.keys(tokens.color.light)
  .filter((name) => !name.startsWith('$'))
  .map((name) => `    pub ${name.replace(/-/g, '_')}: u32,`);
const rust = `// Généré par tools/tokens.js depuis docs/design/tokens.json : ne pas modifier à la main.
//! Couleurs du design system pour le dessin natif (mini-menu, #174), en \`0xRRGGBB\` opaque :
//! les couleurs translucides sont déjà mélangées au fond \`bg_layer\`.

/// Une couleur par token \`color.*\`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
${fields.join('\n')}
}

pub const LIGHT: Palette = Palette {
${palette('light').join('\n')}
};

pub const DARK: Palette = Palette {
${palette('dark').join('\n')}
};
`;

const outputs = [
  [OUT, css],
  [RUST, rust],
];

if (process.argv.includes('--check')) {
  const stale = outputs.filter(([file, text]) => (fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : '') !== text);
  if (stale.length) {
    console.error(`${stale.map(([f]) => path.relative(ROOT, f)).join(', ')} pas à jour : lancer node tools/tokens.js`);
    process.exit(1);
  }
} else {
  for (const [file, text] of outputs) {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, text);
    console.log(`écrit : ${path.relative(ROOT, file)}`);
  }
}
