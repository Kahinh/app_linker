// Contrastes WCAG 2.1 AA des tokens, en clair et en sombre (#31) : 4,5:1 pour le texte,
// 3:1 pour les contours de contrôles. Les fonds translucides sont composés sur le fond de base.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

type Rgba = [number, number, number, number];
type Theme = Record<string, { $value: string }>;

const tokens = JSON.parse(readFileSync(new URL('../../../docs/design/tokens.json', import.meta.url), 'utf8'));

function parse(hex: string): Rgba {
  const h = hex.replace('#', '');
  const n = (i: number) => parseInt(h.slice(i, i + 2), 16);
  return [n(0), n(2), n(4), h.length === 8 ? n(6) / 255 : 1];
}

/** `top` posé sur `bottom` (opaque). */
function over(top: Rgba, bottom: Rgba): Rgba {
  const a = top[3];
  return [0, 1, 2].map((i) => (top[i] ?? 0) * a + (bottom[i] ?? 0) * (1 - a)).concat(1) as Rgba;
}

function luminance([r, g, b]: Rgba): number {
  const lin = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
}

function ratio(a: Rgba, b: Rgba): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}

for (const scheme of ['light', 'dark'] as const) {
  const theme: Theme = tokens.color[scheme];
  const color = (name: string) => parse(theme[name]?.$value ?? '#000');
  const base = color('bg-base');
  const surfaces: Record<string, Rgba> = {
    'bg-base': base,
    'bg-layer': over(color('bg-layer'), base),
    'bg-layer-alt': over(color('bg-layer-alt'), base),
    'bg-rail': over(color('bg-rail'), base),
    'bg-panel': over(color('bg-panel'), base),
    'bg-selected': over(color('bg-selected'), base),
    'bg-control': over(color('bg-control'), base),
    'bg-control-input': over(color('bg-control-input'), base),
  };
  const check = (fg: string, min: number, on = Object.keys(surfaces)) => {
    for (const surface of on) {
      const bg = surfaces[surface] as Rgba;
      const value = ratio(over(color(fg), bg), bg);
      assert.ok(value >= min, `${scheme} : ${fg} sur ${surface} = ${value.toFixed(2)}:1 (< ${min}:1)`);
    }
  };

  test(`${scheme} : textes principaux et secondaires lisibles (4,5:1)`, () => {
    check('fg-primary', 4.5);
    check('fg-secondary', 4.5);
  });

  test(`${scheme} : textes d'état lisibles (4,5:1)`, () => {
    for (const status of ['status-success', 'status-warning', 'status-critical']) {
      check(status, 4.5, ['bg-base', 'bg-layer', 'bg-layer-alt', 'bg-panel']);
    }
  });

  test(`${scheme} : étiquette « en cours » lisible (4,5:1)`, () => {
    for (const surface of ['bg-layer', 'bg-selected']) {
      const bg = over(color('status-running-bg'), surfaces[surface] as Rgba);
      const value = ratio(color('status-running'), bg);
      assert.ok(value >= 4.5, `${scheme} : status-running sur ${surface} = ${value.toFixed(2)}:1`);
    }
  });

  test(`${scheme} : texte sur l'accent et contours des contrôles`, () => {
    const accent = color('accent-default');
    const onAccent = ratio(over(color('accent-fg'), accent), accent);
    assert.ok(onAccent >= 4.5, `${scheme} : accent-fg sur accent-default = ${onAccent.toFixed(2)}:1`);
    check('stroke-control-strong', 3, ['bg-base', 'bg-layer', 'bg-layer-alt']);
  });
}
