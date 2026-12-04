import assert from 'node:assert/strict';
import { test } from 'node:test';
import { lastFailure, parseDetect } from './activity.ts';
import type { Activity } from './backend.ts';

const entry = (what: Activity['what'], app?: string): Activity => ({ at: 0, what, name: app ?? 'Dossier', app });

test('un échec reste affiché jusqu’au prochain lancement réussi de la même app', () => {
  const failed = [entry('folder_opened'), entry('launch_failed', 'map'), entry('launched', 'discord')];
  assert.equal(lastFailure(failed, 'map')?.what, 'launch_failed');
  assert.equal(lastFailure([...failed, entry('launched', 'map')], 'map'), undefined);
  assert.equal(lastFailure([entry('not_detected', 'map'), entry('closed', 'map')], 'map')?.what, 'not_detected');
  assert.equal(lastFailure(failed, 'discord'), undefined);
});

test('processus à surveiller : liste sans doublon ni vide', () => {
  assert.deepEqual(parseDetect(' Dofus.exe, Dofus-x64.exe;;Dofus.exe\n'), ['Dofus.exe', 'Dofus-x64.exe']);
  assert.deepEqual(parseDetect(''), []);
});
