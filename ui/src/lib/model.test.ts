import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  type Config,
  type Folder,
  type FolderDraft,
  canRemove,
  closePolicy,
  closeScope,
  draftProblems,
  folderFromDraft,
  foldersUsing,
  iconSource,
  joinArgs,
  linkedOf,
  moveFolder,
  moveLinked,
  newId,
  removeFolder,
  restoreFolder,
  sameTarget,
  splitArgs,
  withClose,
  withMode,
  withoutApp,
  withPickedApp,
} from './model.ts';

const folder = (id: string, extra: Partial<Folder> = {}): Folder => ({
  id,
  name: id,
  mode: 'group',
  items: ['a', 'b'],
  enabled: true,
  ...extra,
});

const config = (...folders: Folder[]): Config => ({
  schemaVersion: 1,
  settings: { startWithWindows: true, closeDelayMs: 5000, language: 'system' },
  apps: [],
  folders,
});

test('ids are readable and unique', () => {
  assert.equal(newId('Développement', []), 'developpement');
  assert.equal(newId('Jeux & stream', ['jeux-stream']), 'jeux-stream-2');
  assert.equal(newId('!!!', []), 'dossier');
});

test('defaults follow the mode, like the core', () => {
  assert.equal(closePolicy({ mode: 'main' }), 'withMain');
  assert.equal(closePolicy({ mode: 'group' }), 'anyApp');
  assert.equal(closeScope({ mode: 'group' }), 'all');
  assert.equal(closeScope({ mode: 'group', closePolicy: 'lastTrigger' }), 'openedByAppLinker');
  assert.equal(closeScope({ mode: 'main' }), 'openedByAppLinker');
});

test('switching mode keeps the folder valid', () => {
  const main = withMode(folder('f', { closePolicy: 'lastTrigger' }), 'main');
  assert.equal(main.mainApp, 'a');
  assert.equal(main.closePolicy, undefined, 'policy of the other mode dropped');
  const group = withMode(main, 'group');
  assert.equal(group.mainApp, undefined);
  const never = withMode(folder('f', { closePolicy: 'never' }), 'main');
  assert.equal(never.closePolicy, 'never', 'a policy valid in both modes is kept');
});

test('default close options are not written', () => {
  const f = withClose(folder('f'), 'anyApp', 'all');
  assert.equal('closePolicy' in f, false);
  assert.equal('closeScope' in f, false);
  const g = withClose(folder('f'), 'lastTrigger', 'all');
  assert.equal(g.closePolicy, 'lastTrigger');
  assert.equal(g.closeScope, 'all');
});

test('a draft needs a name, two apps and, in main mode, a main app among them', () => {
  const draft: FolderDraft = {
    name: ' ',
    mode: 'main',
    items: ['a'],
    mainApp: 'z',
    closePolicy: 'withMain',
    closeScope: 'openedByAppLinker',
  };
  assert.deepEqual(draftProblems(draft), ['name', 'items', 'mainApp']);
  const ok = { ...draft, name: 'Dofus', items: ['a', 'b'], mainApp: 'a' };
  assert.deepEqual(draftProblems(ok), []);
  assert.deepEqual(folderFromDraft(ok, ['dofus']), {
    id: 'dofus-2',
    name: 'Dofus',
    mode: 'main',
    mainApp: 'a',
    items: ['a', 'b'],
    enabled: true,
  });
});

test('folders move within bounds', () => {
  const c = config(folder('a'), folder('b'), folder('c'));
  assert.deepEqual(moveFolder(c, 'b', -1).folders.map((f) => f.id), ['b', 'a', 'c']);
  assert.equal(moveFolder(c, 'a', -1), c);
  assert.equal(moveFolder(c, 'c', 1), c);
});

test('a deleted folder can be restored in place', () => {
  const c = config(folder('a'), folder('b'), folder('c'));
  const removed = removeFolder(c, 'b');
  assert.deepEqual(removed.config.folders.map((f) => f.id), ['a', 'c']);
  assert.ok(removed.folder);
  const back = restoreFolder(removed.config, removed.folder, removed.index);
  assert.deepEqual(back.folders.map((f) => f.id), ['a', 'b', 'c']);
});

test('une app déjà définie pour la même cible est réutilisée, sans casse sur le chemin', () => {
  const base = config();
  base.apps = [{ id: 'dofus', name: 'Dofus', launch: { exe: 'C:\\Games\\Dofus.exe' } }];
  const same = withPickedApp(base, { name: 'DOFUS', launch: { exe: 'c:\\games\\dofus.exe' } });
  assert.equal(same.id, 'dofus');
  assert.equal(same.config, base);
  const other = withPickedApp(base, { name: 'Dofus', launch: { exe: 'C:\\Games\\Dofus.exe', args: ['--beta'] } });
  assert.equal(other.id, 'dofus-2');
  assert.equal(other.config.apps.length, 2);
});

test('une app du Store ajoutée garde son processus à surveiller', () => {
  const { config: next, id } = withPickedApp(config(), {
    name: 'Spotify',
    launch: { aumid: 'SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify' },
    detect: ['Spotify.exe'],
  });
  assert.equal(id, 'spotify');
  assert.deepEqual(next.apps.at(-1), {
    id: 'spotify',
    name: 'Spotify',
    launch: { aumid: 'SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify' },
    detect: ['Spotify.exe'],
  });
  assert.equal(newId('記事', [], 'app'), 'app');
  assert.ok(sameTarget({ aumid: 'A!b' }, { aumid: 'a!B' }));
  assert.ok(!sameTarget({ aumid: 'A!b' }, { exe: 'A!b' }));
});

test('arguments découpés comme Windows et recomposés à l’identique', () => {
  assert.deepEqual(splitArgs('--processStart "Discord.exe" -a'), ['--processStart', 'Discord.exe', '-a']);
  assert.deepEqual(splitArgs('"C:\\Mes jeux\\" x'), ['C:\\Mes jeux" x']);
  assert.deepEqual(splitArgs('a\\\\"b c" d'), ['a\\b c', 'd']);
  assert.deepEqual(splitArgs('""  '), ['']);
  for (const args of [['--x', 'avec espace', ''], ['C:\\Dossier\\', 'dit "bonjour"'], []]) {
    assert.deepEqual(splitArgs(joinArgs(args)), args);
  }
  assert.equal(joinArgs(['--processStart', 'Discord.exe']), '--processStart Discord.exe');
});

test('retrait d’une app : deux au moins, jamais l’app principale', () => {
  const f = folder('f', { mode: 'main', mainApp: 'a', items: ['a', 'b', 'c'] });
  assert.ok(canRemove(f, 'b'));
  assert.ok(!canRemove(f, 'a'));
  assert.deepEqual(withoutApp(f, 'b').items, ['a', 'c']);
  assert.ok(!canRemove(withoutApp(f, 'b'), 'c'));
  const c = config(f, folder('g', { items: ['b', 'x'] }));
  assert.deepEqual(foldersUsing(c, 'b').map((x) => x.id), ['f', 'g']);
  assert.equal(iconSource({ id: 's', name: 'S', launch: { aumid: 'A!b' } }), 'shell:AppsFolder\\A!b');
  assert.equal(iconSource({ id: 'w', name: 'W', launch: { uri: 'https://x' } }), undefined);
});

test('réordonner les apps liées garde la principale en tête', () => {
  const group = folder('g', { items: ['a', 'b', 'c'] });
  assert.deepEqual(moveLinked(group, 'c', 0).items, ['c', 'a', 'b']);
  assert.deepEqual(moveLinked(group, 'a', 9).items, ['b', 'c', 'a'], 'position bornée');
  assert.deepEqual(moveLinked(group, 'a', -3).items, ['a', 'b', 'c']);
  assert.equal(moveLinked(group, 'x', 0), group, 'app absente : rien ne change');

  const main = folder('m', { mode: 'main', mainApp: 'b', items: ['a', 'b', 'c'] });
  assert.deepEqual(linkedOf(main), ['a', 'c']);
  assert.deepEqual(moveLinked(main, 'c', 0).items, ['b', 'c', 'a']);
  assert.equal(moveLinked(main, 'b', 1), main, 'la principale ne se déplace pas parmi les liées');
});
