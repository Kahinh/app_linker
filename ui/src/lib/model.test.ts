import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  type Config,
  type Folder,
  type FolderDraft,
  canRemove,
  checkUrl,
  cleanConditions,
  fromClock,
  hotkeyOf,
  toClock,
  closePolicy,
  closeScope,
  draftProblems,
  folderFromDraft,
  foldersUsing,
  iconSource,
  joinArgs,
  linkLabel,
  linkedOf,
  linksOf,
  moveFolder,
  moveLinked,
  newId,
  removeFolder,
  restoreFolder,
  sameTarget,
  splitArgs,
  withClose,
  withMode,
  withLink,
  withoutApp,
  withoutLink,
  imagesOf,
  copyFolderToProfile,
  profilesOf,
  removeProfile,
  renameProfile,
  switchProfile,
  withNewProfile,
  placementOf,
  withCaptured,
  withForeground,
  withPlacement,
  zoneFractions,
  fitScreens,
  windowArea,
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
  assert.equal(folderFromDraft({ ...ok, autoLaunch: false }, []).autoLaunch, false);
  assert.ok(!('autoLaunch' in folderFromDraft({ ...ok, autoLaunch: true }, [])));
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

test('adresses de liens : complétées, vérifiées comme à l’enregistrement', () => {
  assert.deepEqual(checkUrl('  exemple.com/tableau?x=1 '), { url: 'https://exemple.com/tableau?x=1', web: true });
  assert.deepEqual(checkUrl('HTTPS://exemple.org'), { url: 'HTTPS://exemple.org', web: true });
  assert.equal(checkUrl('').problem, 'empty');
  assert.equal(checkUrl('bonjour').problem, 'invalid');
  assert.equal(checkUrl('https://').problem, 'invalid');
  assert.equal(checkUrl('javascript:alert(1)').problem, 'refused');
  assert.equal(checkUrl('ms-msdt:/id').problem, 'refused');
  assert.deepEqual(checkUrl('steam://rungameid/440'), { url: 'steam://rungameid/440', web: false }, 'à confirmer');
  assert.equal(linkLabel({ url: 'https://www.exemple.com/a' }), 'exemple.com');
  assert.equal(linkLabel({ url: 'steam://run', name: ' Jeu ' }), 'Jeu');
});

test('liens d’un dossier : ajout, ordre, retrait sans orphelin', () => {
  let c = config(folder('f', { items: ['a'] }));
  const f = () => c.folders[0] as Folder;
  assert.ok(!canRemove(folder('g', { items: ['a', 'b'] }), 'a'), 'il reste deux éléments');
  c = withLink(c, f(), { url: 'https://exemple.com' });
  c = withLink(c, f(), { url: 'https://exemple.com/b' });
  assert.deepEqual(f().links, ['exemple-com', 'exemple-com-2']);
  assert.deepEqual(linksOf(c, f()).map((l) => l.url), ['https://exemple.com', 'https://exemple.com/b']);
  assert.ok(canRemove({ ...f(), items: ['a', 'b'] }, 'b'), 'une app et un lien suffisent');
  assert.ok(!canRemove(f(), 'a'), 'il faut une app');
  c = withoutLink(c, f(), 'exemple-com');
  assert.deepEqual(f().links, ['exemple-com-2']);
  assert.deepEqual(c.links?.map((l) => l.id), ['exemple-com-2'], 'plus utilisé : retiré');
});

test('déclenchement : raccourci saisi, heures, conditions vides omises', () => {
  const key = (code: string, mods: Partial<Record<'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey', boolean>> = {}) =>
    hotkeyOf({ code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods });
  assert.equal(key('KeyD', { ctrlKey: true, altKey: true }), 'Ctrl+Alt+D');
  assert.equal(key('F12', { metaKey: true, shiftKey: true }), 'Shift+Win+F12');
  assert.equal(key('KeyD', { shiftKey: true }), null, 'Maj seule volerait une lettre');
  assert.equal(key('ControlLeft', { ctrlKey: true }), null, 'combinaison pas encore complète');
  assert.equal(toClock(18 * 60 + 5), '18:05');
  assert.equal(fromClock('07:30'), 450);
  assert.equal(fromClock('24:00'), undefined);
  assert.equal(cleanConditions({ days: [1, 2, 3, 4, 5, 6, 7], onAcPower: false }), undefined);
  assert.deepEqual(cleanConditions({ days: [5, 1], externalDisplay: true }), { days: [1, 5], externalDisplay: true });
});

test('placement des fenêtres (#69) et premier plan (#160)', () => {
  let f = withPlacement(folder('f', { links: ['l1'] }), { app: 'a' }, { target: { app: 'a' }, zone: 'left' });
  f = withPlacement(f, 'links', { target: 'links', zone: 'right' });
  f = withForeground(f, 'a');
  assert.equal(placementOf(f, { app: 'a' })?.zone, 'left');
  assert.equal(placementOf(f, 'links')?.zone, 'right');
  assert.equal(placementOf(f, { app: 'b' }), undefined);
  const g = withoutApp({ ...f, items: ['a', 'b', 'c'] }, 'a');
  assert.equal(placementOf(g, { app: 'a' }), undefined, 'retirer une app retire son placement');
  assert.equal(g.foreground, undefined, 'et son rôle au premier plan');
  const h = withoutLink(config(f), f, 'l1').folders[0];
  assert.equal(h?.placements?.length, 1, 'plus de liens : plus de fenêtre des liens');
  assert.ok(!('foreground' in withForeground(f, undefined)));
  assert.ok(!('placements' in withPlacement(withPlacement(folder('e'), { app: 'a' }, { target: { app: 'a' }, zone: 'full' }), { app: 'a' }, undefined)));
  assert.deepEqual(zoneFractions('rightThird'), [667, 0, 333, 1000]);
  assert.deepEqual(windowArea('left', 'maximized'), [0, 0, 1000, 1000], 'agrandie : tout l’écran');
  assert.equal(windowArea('left', 'minimized'), null, 'réduite : hors de la carte');
  assert.equal(windowArea('left', 'hidden'), null, 'masquée : hors de la carte');
  assert.deepEqual(windowArea('left'), [0, 0, 500, 1000]);
  assert.deepEqual(zoneFractions({ custom: { x: 1, y: 2, w: 300, h: 400 } }), [1, 2, 300, 400]);
});

test('capture de la disposition : seules les apps qui ont une fenêtre', () => {
  assert.deepEqual(imagesOf({ id: 'a', name: 'A', launch: { exe: 'C:\\Apps\\Steam.EXE' } }), ['steam.exe']);
  assert.deepEqual(imagesOf({ id: 'b', name: 'B', launch: { uri: 'steam://run/1' }, detect: ['Game.exe'] }), ['game.exe']);
  assert.deepEqual(imagesOf({ id: 'c', name: 'C', launch: { aumid: 'X!y' } }), []);
  const before = withPlacement(folder('f'), { app: 'b' }, { target: { app: 'b' }, zone: 'left' });
  const after = withCaptured(before, [
    { app: 'a', layout: { display: 'D2', zone: 'topLeft', state: 'maximized' } },
    { app: 'b', layout: null },
  ]);
  assert.deepEqual(placementOf(after, { app: 'a' }), { target: { app: 'a' }, zone: 'topLeft', display: 'D2', state: 'maximized' });
  assert.equal(placementOf(after, { app: 'b' })?.zone, 'left', 'sans fenêtre : placement gardé');
});

test('profils (#159) : création, bascule aller-retour, renommage, suppression', () => {
  const start = { ...config(folder('f')), apps: [{ id: 'a', name: 'A', launch: { exe: 'C:\\A.exe' } }] };
  assert.deepEqual(profilesOf(start, 'Par défaut'), [{ id: '', name: 'Par défaut', active: true }]);
  const { config: two, id } = withNewProfile(start, 'Portable', 'Par défaut');
  assert.equal(id, 'portable');
  assert.deepEqual(two.folders, [], 'le nouveau profil est vide et actif');
  assert.deepEqual(profilesOf(two, 'x').map((p) => [p.name, p.active]), [['Par défaut', false], ['Portable', true]]);
  const back = switchProfile(two, 'par-defaut');
  assert.deepEqual(back.folders, start.folders);
  assert.deepEqual(back.apps, start.apps);
  assert.deepEqual(back.profiles, [{ id: 'par-defaut', name: 'Par défaut' }, { id: 'portable', name: 'Portable' }]);
  assert.equal(switchProfile(back, 'inconnu'), back);
  assert.equal(renameProfile(back, 'portable', 'Mobile').profiles?.[1]?.name, 'Mobile');
  assert.equal(removeProfile(back, 'par-defaut'), back, 'jamais le profil actif');
  const single = removeProfile(back, 'portable');
  assert.ok(!('profiles' in single) && !('activeProfile' in single), 'un seul : implicite');
});

test('copie d’un dossier vers un autre profil : apps reprises ou copiées, copie indépendante', () => {
  const a = { id: 'a', name: 'A', launch: { exe: 'C:\\A.exe' } };
  const b = { id: 'b', name: 'B', launch: { exe: 'C:\\B.exe' } };
  const f = folder('f', {
    mode: 'main', mainApp: 'b', items: ['a', 'b'], foreground: 'b', hotkey: 'Ctrl+Alt+F',
    links: ['l'], placements: [{ target: { app: 'b' }, zone: 'left' }],
  });
  const base: Config = {
    ...config(f), apps: [a, b], links: [{ id: 'l', url: 'https://x' }],
    activeProfile: 'p1',
    profiles: [
      { id: 'p1', name: 'P1' },
      { id: 'p2', name: 'P2', apps: [{ ...a, id: 'x' }, { id: 'b', name: 'Autre', launch: { exe: 'C:\\Z.exe' } }],
        folders: [folder('f', { items: ['x', 'b'], hotkey: 'Ctrl+Alt+F' })] },
    ],
  };
  const out = copyFolderToProfile(base, 'f', 'p2');
  const p2 = out.profiles?.[1];
  assert.deepEqual(p2?.apps?.map((x) => x.id), ['x', 'b', 'b-2'], 'A reprise (x), B copiée sous un nouvel id');
  const copy = p2?.folders?.[1];
  assert.equal(copy?.id, 'f-2');
  assert.deepEqual(copy?.items, ['x', 'b-2']);
  assert.equal(copy?.mainApp, 'b-2');
  assert.equal(copy?.foreground, 'b-2');
  assert.deepEqual(copy?.placements, [{ target: { app: 'b-2' }, zone: 'left' }]);
  assert.deepEqual(copy?.links, ['l']);
  assert.equal(p2?.links?.[0]?.url, 'https://x');
  assert.equal(copy?.hotkey, undefined, 'raccourci déjà pris dans ce profil');
  assert.equal(out.folders[0], f, 'l’original ne change pas');
  copy!.items.push('z');
  assert.deepEqual(f.items, ['a', 'b'], 'copie indépendante');
  assert.equal(copyFolderToProfile(base, 'f', 'p1'), base, 'pas vers le profil actif');
});

test('carte des écrans : ensemble ramené à la place disponible', () => {
  const screens = [
    { bounds: { x: 0, y: 0, w: 1920, h: 1080 } },
    { bounds: { x: 1920, y: -360, w: 2560, h: 1440 } },
  ];
  const map = fitScreens(screens, 448, 200);
  assert.equal(map.x, 0);
  assert.equal(map.y, -360);
  assert.equal(map.width, 448, 'limitée par la largeur');
  assert.ok(map.height <= 200);
  assert.equal(fitScreens([], 100, 100).scale, 0);
});
