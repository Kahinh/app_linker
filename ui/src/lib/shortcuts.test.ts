import assert from 'node:assert/strict';
import { test } from 'node:test';
import { shortcutOf } from './shortcuts.ts';

const press = (key: string, mods: { ctrl?: boolean; shift?: boolean; alt?: boolean } = {}) => ({
  key,
  ctrlKey: !!mods.ctrl,
  shiftKey: !!mods.shift,
  altKey: !!mods.alt,
  metaKey: false,
});

test('raccourcis de la fenêtre', () => {
  assert.equal(shortcutOf(press('n', { ctrl: true }), false), 'newFolder');
  assert.equal(shortcutOf(press('N', { ctrl: true }), false), 'newFolder', 'verrouillage des majuscules');
  assert.equal(shortcutOf(press('f', { ctrl: true }), false), 'find');
  assert.equal(shortcutOf(press(',', { ctrl: true }), false), 'settings');
  assert.equal(shortcutOf(press('F2'), false), 'rename');
  assert.equal(shortcutOf(press('Delete'), false), 'remove');
  assert.equal(shortcutOf(press('Escape'), false), 'close');
});

test('la saisie garde ses touches', () => {
  assert.equal(shortcutOf(press('Delete'), true), null);
  assert.equal(shortcutOf(press('Escape'), true), null);
  assert.equal(shortcutOf(press('F2'), true), null);
  assert.equal(shortcutOf(press('n', { ctrl: true }), true), 'newFolder');
});

test('les autres combinaisons ne font rien', () => {
  assert.equal(shortcutOf(press('n'), false), null);
  assert.equal(shortcutOf(press('n', { ctrl: true, shift: true }), false), null);
  assert.equal(shortcutOf(press('Delete', { shift: true }), false), null);
  assert.equal(shortcutOf(press('F4', { alt: true }), false), null);
  assert.equal(shortcutOf(press('a', { ctrl: true }), false), null);
});
