import { test } from 'node:test';
import assert from 'node:assert/strict';
import { accentCss, textOn } from './theme.ts';

test("l'accent système remplace celui des tokens, par thème", () => {
  const css = accentCss({ light: '#005FB8', dark: '#60CDFF' });
  assert.match(css, /:root \{ --color-accent-default: #005FB8; --color-accent-fg: #FFFFFF; \}/);
  assert.match(css, /prefers-color-scheme: dark.*#60CDFF/);
  assert.match(css, /\[data-theme='dark'\].*#60CDFF/);
});

test('une valeur invalide est ignorée (aucune injection CSS)', () => {
  assert.equal(accentCss({ light: 'red; } body { display:none', dark: '#000000' }), '');
  assert.equal(accentCss({ light: '#12345', dark: '#000000' }), '');
});

test("le texte sur l'accent reste lisible, quelle que soit la couleur choisie", () => {
  assert.equal(textOn('#005FB8'), '#FFFFFF');
  assert.equal(textOn('#60CDFF'), '#000000');
  assert.equal(textOn('#FFB900'), '#000000', 'jaune de Windows');
  assert.equal(textOn('#881798'), '#FFFFFF');
});
