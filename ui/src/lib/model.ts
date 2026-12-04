// Modèle de configuration côté interface (miroir de `crates/core/src/model.rs`, JSON camelCase)
// et opérations pures sur les dossiers. La validation qui fait foi reste celle du cœur, appliquée
// à l'enregistrement ; ici, seulement ce qu'il faut pour guider la saisie.

export type Mode = 'group' | 'main';
export type ClosePolicy = 'withMain' | 'anyApp' | 'lastTrigger' | 'never';
export type CloseScope = 'openedByAppLinker' | 'all';
export type LinksWindow = 'dedicated' | 'existing';

export type LaunchTarget =
  | { exe: string; args?: string[]; workingDir?: string }
  | { uri: string }
  | { aumid: string };

export interface App {
  id: string;
  name: string;
  launch: LaunchTarget;
  detect?: string[];
  startMinimized?: boolean;
  forceKill?: boolean;
  [field: string]: unknown;
}

export interface Folder {
  id: string;
  name: string;
  mode: Mode;
  mainApp?: string;
  items: string[];
  enabled: boolean;
  closePolicy?: ClosePolicy;
  closeScope?: CloseScope;
  closeDelayMs?: number;
  /** Liens ouverts à chaque activation, après les apps (#46). */
  links?: string[];
  /** Absent : une nouvelle fenêtre par navigateur. */
  linksWindow?: LinksWindow;
  /** Les apps ouvertes par ce dossier peuvent ouvrir d'autres dossiers (#66). */
  cascade?: boolean;
  conditions?: Conditions;
  /** Raccourci global, ex. `Ctrl+Alt+D`. */
  hotkey?: string;
}

/** Conditions pour qu'un déclencheur ouvre le dossier (#66). */
export interface Conditions {
  /** Minutes depuis minuit, fin exclue ; peut passer minuit. */
  hours?: { from: number; to: number };
  /** 1 = lundi … 7 = dimanche ; absent : tous les jours. */
  days?: number[];
  onAcPower?: boolean;
  externalDisplay?: boolean;
}

/** Conditions sans champ vide ; aucune : `undefined` (rien n'est écrit dans le fichier). */
export function cleanConditions(c: Conditions): Conditions | undefined {
  const next: Conditions = {};
  if (c.hours) next.hours = c.hours;
  if (c.days?.length && c.days.length < 7) next.days = [...c.days].sort((a, b) => a - b);
  if (c.onAcPower) next.onAcPower = true;
  if (c.externalDisplay) next.externalDisplay = true;
  return Object.keys(next).length ? next : undefined;
}

/** `HH:MM` ↔ minutes depuis minuit. */
export function toClock(minutes: number): string {
  const h = Math.floor(minutes / 60);
  return `${String(h).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`;
}
export function fromClock(text: string): number | undefined {
  const m = /^(\d{1,2}):(\d{2})$/.exec(text);
  if (!m) return undefined;
  const minutes = Number(m[1]) * 60 + Number(m[2]);
  return Number(m[1]) < 24 && Number(m[2]) < 60 ? minutes : undefined;
}

const HOTKEY_KEY = /^(?:Key([A-Z])|Digit([0-9])|(F(?:[1-9]|1[0-9]|2[0-4])))$/;

/**
 * Raccourci saisi au clavier, au format du fichier (`Ctrl+Alt+D`) ; `null` tant que la combinaison
 * n'est pas complète ou valable (il faut Ctrl, Alt ou Win, comme `Hotkey::parse`).
 */
export function hotkeyOf(e: Pick<KeyboardEvent, 'code' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>): string | null {
  const m = HOTKEY_KEY.exec(e.code);
  if (!m || !(e.ctrlKey || e.altKey || e.metaKey)) return null;
  const key = m[1] ?? m[2] ?? m[3] ?? '';
  const parts = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Win', key];
  return parts.filter(Boolean).join('+');
}

/** Site ouvert dans un navigateur : jamais déclencheur, jamais fermé. */
export interface Link {
  id: string;
  url: string;
  name?: string;
  /** Clé `StartMenuInternet` du navigateur ; absente : celui de Windows. */
  browser?: string;
}

export interface Settings {
  startWithWindows: boolean;
  closeDelayMs: number;
  language: string;
  launchOnStartupReconcile?: boolean;
  notifyErrors?: boolean;
  checkForUpdates?: boolean;
  [field: string]: unknown;
}

export interface Config {
  schemaVersion: number;
  settings: Settings;
  apps: App[];
  folders: Folder[];
  links?: Link[];
  [field: string]: unknown;
}

/** Politique appliquée quand aucune n'est choisie (`Folder::effective_close_policy`). */
export function closePolicy(folder: Pick<Folder, 'mode' | 'closePolicy'>): ClosePolicy {
  return folder.closePolicy ?? (folder.mode === 'main' ? 'withMain' : 'anyApp');
}

/** Portée appliquée quand aucune n'est choisie (`Folder::effective_close_scope`). */
export function closeScope(folder: Pick<Folder, 'mode' | 'closePolicy' | 'closeScope'>): CloseScope {
  return folder.closeScope ?? (closePolicy(folder) === 'anyApp' ? 'all' : 'openedByAppLinker');
}

export function policiesFor(mode: Mode): ClosePolicy[] {
  return mode === 'main' ? ['withMain', 'never'] : ['anyApp', 'lastTrigger', 'never'];
}

/** Change de mode en gardant un dossier cohérent : app principale et politique adaptées. */
export function withMode(folder: Folder, mode: Mode): Folder {
  if (folder.mode === mode) return folder;
  const next: Folder = { ...folder, mode };
  if (mode === 'main') next.mainApp = folder.items[0];
  else delete next.mainApp;
  if (next.closePolicy && !policiesFor(mode).includes(next.closePolicy)) delete next.closePolicy;
  return next;
}

/** Identifiant stable dérivé du nom, unique parmi `taken`. */
export function newId(name: string, taken: Iterable<string>, fallback = 'dossier'): string {
  const used = new Set(taken);
  const base =
    name
      .normalize('NFD')
      .replace(/[̀-ͯ]/g, '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-|-$/g, '') || fallback;
  let id = base;
  for (let n = 2; used.has(id); n++) id = `${base}-${n}`;
  return id;
}

export interface FolderDraft {
  name: string;
  mode: Mode;
  items: string[];
  mainApp?: string;
  closePolicy: ClosePolicy;
  closeScope: CloseScope;
}

export type DraftProblem = 'name' | 'items' | 'mainApp';

/** Ce qui empêche encore de créer le dossier (vide si tout va bien). */
export function draftProblems(draft: FolderDraft): DraftProblem[] {
  const problems: DraftProblem[] = [];
  if (!draft.name.trim()) problems.push('name');
  if (draft.items.length < 2) problems.push('items');
  if (draft.mode === 'main' && !(draft.mainApp && draft.items.includes(draft.mainApp))) {
    problems.push('mainApp');
  }
  return problems;
}

/** Dossier créé à partir d'un brouillon valide ; les choix par défaut ne sont pas écrits. */
export function folderFromDraft(draft: FolderDraft, taken: Iterable<string>): Folder {
  const folder: Folder = {
    id: newId(draft.name, taken),
    name: draft.name.trim(),
    mode: draft.mode,
    items: [...draft.items],
    enabled: true,
  };
  if (draft.mode === 'main') folder.mainApp = draft.mainApp;
  return withClose(folder, draft.closePolicy, draft.closeScope);
}

/** Options de fermeture ; une valeur égale au défaut du mode est omise du fichier. */
export function withClose(folder: Folder, policy: ClosePolicy, scope: CloseScope): Folder {
  const next: Folder = { ...folder, closePolicy: policy };
  if (policy === closePolicy({ mode: folder.mode })) delete next.closePolicy;
  next.closeScope = scope;
  if (scope === closeScope({ mode: folder.mode, closePolicy: next.closePolicy })) delete next.closeScope;
  return next;
}

export function replaceFolder(config: Config, folder: Folder): Config {
  return { ...config, folders: config.folders.map((f) => (f.id === folder.id ? folder : f)) };
}

export function moveFolder(config: Config, id: string, delta: -1 | 1): Config {
  const from = config.folders.findIndex((f) => f.id === id);
  const to = from + delta;
  const moved = config.folders[from];
  if (!moved || to < 0 || to >= config.folders.length) return config;
  const folders = config.folders.filter((f) => f.id !== id);
  folders.splice(to, 0, moved);
  return { ...config, folders };
}

/** Supprime un dossier ; ses apps restent définies (elles peuvent servir ailleurs). */
export function removeFolder(config: Config, id: string): { config: Config; index: number; folder?: Folder } {
  const index = config.folders.findIndex((f) => f.id === id);
  if (index < 0) return { config, index };
  const folders = config.folders.filter((f) => f.id !== id);
  return { config: { ...config, folders }, index, folder: config.folders[index] };
}

/** Annule une suppression : le dossier revient à sa place. */
export function restoreFolder(config: Config, folder: Folder, index: number): Config {
  const folders = [...config.folders];
  folders.splice(Math.min(index, folders.length), 0, folder);
  return { ...config, folders };
}

/** Texte secondaire d'une app : sa cible de lancement. */
export function targetOf(app: App): string {
  const launch = app.launch;
  if ('exe' in launch) return launch.exe;
  if ('uri' in launch) return launch.uri;
  return launch.aumid;
}

/** Même cible de lancement (chemins et AUMID sans casse, comme Windows). */
export function sameTarget(a: LaunchTarget, b: LaunchTarget): boolean {
  if ('exe' in a && 'exe' in b) {
    return a.exe.toLowerCase() === b.exe.toLowerCase() && (a.args ?? []).join('\0') === (b.args ?? []).join('\0');
  }
  if ('aumid' in a && 'aumid' in b) return a.aumid.toLowerCase() === b.aumid.toLowerCase();
  if ('uri' in a && 'uri' in b) return a.uri === b.uri;
  return false;
}

/** App choisie dans le sélecteur : celle déjà définie pour la même cible, sinon une nouvelle. */
export function withPickedApp(
  config: Config,
  picked: Pick<App, 'name' | 'launch'> & { detect?: string[] },
): { config: Config; id: string } {
  const existing = config.apps.find((a) => sameTarget(a.launch, picked.launch));
  if (existing) return { config, id: existing.id };
  const app: App = { id: newId(picked.name, config.apps.map((a) => a.id), 'app'), name: picked.name, launch: picked.launch };
  if (picked.detect?.length) app.detect = [...picked.detect];
  return { config: { ...config, apps: [...config.apps, app] }, id: app.id };
}

/** Désignation shell de l'icône d'une app (chemin, ou app du Store) ; aucune pour une URI. */
export function iconSource(app: App): string | undefined {
  const launch = app.launch;
  if ('exe' in launch) return launch.exe;
  if ('aumid' in launch) return `shell:AppsFolder\\${launch.aumid}`;
  return undefined;
}

export function replaceApp(config: Config, app: App): Config {
  return { ...config, apps: config.apps.map((a) => (a.id === app.id ? app : a)) };
}

/** Dossiers qui utilisent une app. */
export function foldersUsing(config: Config, appId: string): Folder[] {
  return config.folders.filter((f) => f.items.includes(appId));
}

/** Retire une app d'un dossier (l'app reste définie : elle peut servir ailleurs). */
export function withoutApp(folder: Folder, appId: string): Folder {
  return { ...folder, items: folder.items.filter((i) => i !== appId) };
}

/** Apps liées, dans l'ordre : toutes en mode Groupe, toutes sauf la principale sinon. */
export function linkedOf(folder: Folder): string[] {
  return folder.mode === 'main' ? folder.items.filter((i) => i !== folder.mainApp) : folder.items;
}

/** Place une app liée à la position `to` (bornée) parmi les apps liées ; l'ordre est celui du lancement. */
export function moveLinked(folder: Folder, appId: string, to: number): Folder {
  const linked = linkedOf(folder).filter((i) => i !== appId);
  if (linked.length === linkedOf(folder).length) return folder;
  linked.splice(Math.max(0, Math.min(linked.length, to)), 0, appId);
  const main = folder.mode === 'main' && folder.mainApp ? [folder.mainApp] : [];
  return { ...folder, items: [...main, ...linked] };
}

/** Peut-on retirer cette app du dossier ? Il reste une app et deux éléments, et l'app principale. */
export function canRemove(folder: Folder, appId: string): boolean {
  const left = folder.items.length - 1;
  return left >= 1 && left + (folder.links?.length ?? 0) >= 2 && folder.mainApp !== appId;
}

// Miroir de `validate::is_allowed_uri` (R-L1) : schémas qui ouvrent un fichier, un script ou un outil.
const DENIED_SCHEMES = ['file', 'javascript', 'data', 'vbscript', 'search', 'search-ms', 'shell', 'hcp', 'mk', 'its', 'ms-its'];
const ALLOWED_MS_SCHEMES = ['ms-settings', 'ms-windows-store'];

export type UrlCheck = { url: string; problem?: 'empty' | 'invalid' | 'refused'; web: boolean };

/**
 * Adresse saisie, complétée (`exemple.com` → `https://exemple.com`) et vérifiée comme le fera
 * l'enregistrement. `web` : page ouverte par un navigateur ; sinon, protocole d'app à confirmer.
 */
export function checkUrl(input: string): UrlCheck {
  const text = input.trim();
  if (!text) return { url: '', problem: 'empty', web: false };
  const scheme = /^([a-z][a-z0-9+.-]+):/i.exec(text)?.[1]?.toLowerCase();
  if (!scheme) {
    const url = `https://${text}`;
    const host = /^[^\s/?#]+\.[^\s/?#.]+([/?#]|$)/.test(text);
    return host ? { url, web: true } : { url: text, problem: 'invalid', web: false };
  }
  const web = scheme === 'http' || scheme === 'https';
  if (web && !/^https?:\/\/[^\s/?#]+/i.test(text)) return { url: text, problem: 'invalid', web };
  const refused = DENIED_SCHEMES.includes(scheme) || (scheme.startsWith('ms-') && !ALLOWED_MS_SCHEMES.includes(scheme));
  return refused ? { url: text, problem: 'refused', web } : { url: text, web };
}

/** Libellé d'un lien : son nom, sinon le site (sans `www.`), sinon l'adresse. */
export function linkLabel(link: Pick<Link, 'url' | 'name'>): string {
  if (link.name?.trim()) return link.name.trim();
  const host = /^https?:\/\/([^/?#:]+)/i.exec(link.url)?.[1];
  return host ? host.replace(/^www\./i, '') : link.url;
}

export function linksOf(config: Config, folder: Folder): Link[] {
  return (folder.links ?? []).flatMap((id) => config.links?.find((l) => l.id === id) ?? []);
}

/** Ajoute un lien à la fin du dossier. */
export function withLink(config: Config, folder: Folder, link: Omit<Link, 'id'>): Config {
  const links = config.links ?? [];
  const id = newId(linkLabel(link), links.map((l) => l.id), 'lien');
  const next: Folder = { ...folder, links: [...(folder.links ?? []), id] };
  return replaceFolder({ ...config, links: [...links, { ...link, id }] }, next);
}

export function replaceLink(config: Config, link: Link): Config {
  return { ...config, links: (config.links ?? []).map((l) => (l.id === link.id ? link : l)) };
}

/** Retire un lien du dossier ; il disparaît de la configuration si plus aucun dossier ne l'utilise. */
export function withoutLink(config: Config, folder: Folder, linkId: string): Config {
  const next = replaceFolder(config, { ...folder, links: (folder.links ?? []).filter((l) => l !== linkId) });
  return dropOrphanLinks(next);
}

/** Liens que plus aucun dossier n'utilise (après une suppression de dossier, par exemple). */
export function dropOrphanLinks(config: Config): Config {
  if (!config.links?.length) return config;
  const used = new Set(config.folders.flatMap((f) => f.links ?? []));
  const links = config.links.filter((l) => used.has(l.id));
  return links.length === config.links.length ? config : { ...config, links };
}

/** Découpe une ligne d'arguments selon les règles de Windows (`CommandLineToArgvW`). */
export function splitArgs(line: string): string[] {
  const args: string[] = [];
  let current = '';
  let quoted = false;
  let started = false;
  for (let i = 0; i < line.length; i++) {
    const c = line.charAt(i);
    if (c === '\\') {
      let slashes = 0;
      while (line.charAt(i) === '\\') {
        slashes++;
        i++;
      }
      if (line.charAt(i) === '"') {
        current += '\\'.repeat(Math.floor(slashes / 2));
        if (slashes % 2) current += '"';
        else i--;
      } else {
        current += '\\'.repeat(slashes);
        i--;
      }
      started = true;
    } else if (c === '"') {
      if (quoted && line.charAt(i + 1) === '"') {
        current += '"';
        i++;
      } else {
        quoted = !quoted;
      }
      started = true;
    } else if ((c === ' ' || c === '\t') && !quoted) {
      if (started) args.push(current);
      current = '';
      started = false;
    } else {
      current += c;
      started = true;
    }
  }
  if (started) args.push(current);
  return args;
}

/** Inverse de `splitArgs` : guillemets seulement quand il en faut. */
export function joinArgs(args: string[]): string {
  return args
    .map((arg) => {
      if (arg && !/[ \t"]/.test(arg)) return arg;
      const escaped = arg.replace(/(\\*)"/g, '$1$1\\"').replace(/(\\+)$/, '$1$1');
      return `"${escaped}"`;
    })
    .join(' ');
}
