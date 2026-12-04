import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  type Config,
  type Folder,
  type FolderDraft,
  closePolicy,
  closeScope,
  draftProblems,
  folderFromDraft,
  moveFolder,
  newId,
  removeFolder,
  restoreFolder,
  withClose,
  withMode,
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
