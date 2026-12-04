import assert from 'node:assert/strict';
import { test } from 'node:test';
import { type PickerApp, fold, isLauncher, isRunning, letterOf, search } from './search.ts';

const app = (name: string, publisher = '', exe = `C:\\Apps\\${name}.exe`): PickerApp => ({
  name,
  publisher,
  store: false,
  launch: { exe },
  detect: [],
  icon: exe,
});

const apps = [
  app('Ankama Launcher', 'Ankama', 'C:\\Ankama\\Ankama Launcher.exe'),
  app('Discord', 'Discord Inc.'),
  app('Dofus', 'Ankama'),
  app('Écran de veille'),
  app('Tank Battle'),
];

test('recherche sans accents ni casse, début du nom en premier, puis mots, puis éditeur', () => {
  assert.deepEqual(
    search(apps, 'ank').map((m) => m.app.name),
    ['Ankama Launcher', 'Tank Battle', 'Dofus'],
  );
  assert.deepEqual(search(apps, 'ecran').map((m) => m.hit), [[0, 5]]);
  assert.deepEqual(search(apps, ' ').map((m) => m.app.name), apps.map((a) => a.name));
  assert.deepEqual(search(apps, 'veille')[0]?.hit, [9, 15]);
});

test('le surlignage suit les indices du nom d’origine', () => {
  const { folded, origin } = fold('Ébène');
  assert.equal(folded, 'ebene');
  assert.deepEqual(origin, [0, 1, 2, 3, 4, 5]);
  const [match] = search([app('Café Ébène')], 'ebe');
  assert.deepEqual(match?.hit, [5, 8]);
});

test('lettres d’en-tête et launchers', () => {
  assert.equal(letterOf('écran'), 'E');
  assert.equal(letterOf('7-Zip'), '#');
  assert.ok(isLauncher(apps[0] as PickerApp));
  assert.ok(isLauncher(app('Discord', '', 'C:\\Users\\Moi\\AppData\\Local\\Discord\\Update.exe')));
  assert.ok(!isLauncher(apps[2] as PickerApp));
});

test('une app est ouverte si son exécutable tourne (chemin, ou image surveillée pour le Store)', () => {
  const running = [app('dofus', '', 'c:\\apps\\dofus.exe'), app('Spotify', '', 'C:\\Program Files\\WindowsApps\\Spotify.exe')];
  assert.ok(isRunning(apps[2] as PickerApp, running));
  assert.ok(!isRunning(apps[1] as PickerApp, running));
  const store: PickerApp = { ...app('Spotify'), store: true, launch: { aumid: 'S!Spotify' }, detect: ['spotify.exe'] };
  assert.ok(isRunning(store, running));
});
