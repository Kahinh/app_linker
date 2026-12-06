// Accès au processus Tauri (configuration, résident). Dans un navigateur (développement),
// une configuration d'exemple en mémoire en tient lieu.
import { invoke } from '@tauri-apps/api/core';
import { type App, type Config, type LaunchTarget, type Link, type Placement, iconSource } from './model';
import { inTauri } from './platform';

export type Phase = 'idle' | 'active' | 'pending_close' | 'closing';

export interface FolderState {
  id: string;
  phase: Phase;
  running: string[];
}

export interface ResidentState {
  paused: boolean;
  config_error: boolean;
  folders: FolderState[];
}

export type ActivityKind = 'folder_opened' | 'folder_closed' | 'launched' | 'launch_failed' | 'not_detected' | 'closed';

export interface Activity {
  /** Millisecondes depuis l'époque Unix. */
  at: number;
  what: ActivityKind;
  name: string;
  app?: string;
  reason?: string;
}

export interface SaveError {
  message: string;
  problems: string[];
  /** Fichier modifié ailleurs (menu de l'icône) depuis sa lecture : rien n'a été écrit. */
  changed?: boolean;
}

/** La configuration a changé sur le disque depuis sa lecture par l'interface. */
export async function configChanged(): Promise<boolean> {
  return inTauri ? invoke('config_changed') : false;
}

export async function loadConfig(): Promise<{ config: Config; recovered: boolean }> {
  if (!inTauri) return { config: structuredClone(demo), recovered: false };
  return invoke('load_config');
}

/** Enregistre ; le résident applique la configuration aussitôt. */
export async function saveConfig(config: Config): Promise<void> {
  if (!inTauri) {
    demo = structuredClone(config);
    return;
  }
  await invoke('save_config', { config });
}

/** `null` si le résident ne tourne pas ; rejetée s'il tourne sans répondre. */
export async function residentState(): Promise<ResidentState | null> {
  if (!inTauri) {
    return {
      paused: false,
      config_error: false,
      folders: demo.folders.map((f, i) => ({
        id: f.id,
        phase: i === 0 ? 'active' : 'idle',
        running: i === 0 ? f.items.slice(0, 2) : [],
      })),
    };
  }
  return invoke('resident_state');
}

/** Dernières actions du résident, de la plus ancienne à la plus récente. */
export async function residentActivity(): Promise<Activity[]> {
  if (inTauri) return invoke('resident_activity');
  const at = Date.now();
  return [
    { at: at - 60_000, what: 'folder_opened', name: 'Dofus' },
    { at: at - 59_000, what: 'launched', name: 'Map Traveller', app: 'map' },
    { at: at - 58_000, what: 'not_detected', name: 'Discord', app: 'discord' },
  ];
}

export async function folderAction(folder: string, open: boolean): Promise<void> {
  if (inTauri) await invoke('folder_action', { folder, open });
}

export async function about(): Promise<{ version: string }> {
  return inTauri ? invoke('about') : { version: '0.0.0-dev' };
}

/** Résultat de « Rechercher une mise à jour » (`update.rs`). */
export type UpdateStatus =
  | { state: 'upToDate' | 'notInstalled' | 'failed' }
  | { state: 'available'; version: string };

export async function checkUpdate(): Promise<UpdateStatus> {
  return inTauri ? invoke('check_update') : { state: 'notInstalled' };
}

/** Télécharge puis quitte l'interface : App Linker redémarre sur la nouvelle version. */
export async function installUpdate(): Promise<void> {
  if (inTauri) await invoke('install_update');
}

export async function openLogs(): Promise<void> {
  if (inTauri) await invoke('open_logs');
}

/** Zip de diagnostic enregistré là où l'utilisateur le choisit ; `null` si annulé. */
export async function exportDiagnostic(mask: boolean, title: string, filter: string): Promise<string | null> {
  return inTauri ? invoke('export_diagnostic', { mask, title, filter }) : null;
}

const icons = new Map<string, Promise<string | null>>();

/**
 * Icône d'une app (désignation shell) en URL `data:`, à la taille en pixels physiques de l'écran.
 * Gardée le temps de la fenêtre de l'interface ; `null` si Windows n'en fournit pas.
 */
export function shellIcon(source: string): Promise<string | null> {
  const size = Math.round(32 * (globalThis.devicePixelRatio || 1));
  const key = `${size}|${source}`;
  let found = icons.get(key);
  if (!found) {
    found = inTauri ? invoke<string | null>('app_icon', { icon: source, size }).catch(() => null) : Promise.resolve(null);
    icons.set(key, found);
  }
  return found;
}

/** Chargeur de l'icône d'une app pour `AppIcon` ; aucun pour une URI. */
export function iconLoader(app: App | undefined): (() => Promise<string | null>) | undefined {
  const source = app && iconSource(app);
  return source ? () => shellIcon(source) : undefined;
}

/** Exécutables introuvables parmi `paths` (app désinstallée ou déplacée). */
export async function missingFiles(paths: string[]): Promise<string[]> {
  if (!inTauri || !paths.length) return [];
  return invoke('missing_files', { paths });
}

export interface Browser {
  /** Clé `StartMenuInternet`, retenue par la configuration. */
  id: string;
  name: string;
  exe: string;
}

let browsers: Promise<Browser[]> | undefined;

/** Navigateurs installés, lus une fois par fenêtre. */
export function installedBrowsers(): Promise<Browser[]> {
  browsers ??= inTauri
    ? invoke<Browser[]>('installed_browsers').catch(() => [])
    : Promise.resolve([
        { id: 'FIREFOX.EXE', name: 'Firefox', exe: 'C:\\Program Files\\Mozilla Firefox\\firefox.exe' },
        { id: 'Microsoft Edge', name: 'Microsoft Edge', exe: 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe' },
      ]);
  return browsers;
}

/** Ouvre les liens comme le fera le dossier ; renvoie les navigateurs introuvables. */
export async function testLinks(links: Pick<Link, 'url' | 'browser'>[], dedicated: boolean): Promise<string[]> {
  return inTauri ? invoke('test_links', { links, dedicated }) : [];
}

/** Exécutable proposé par « Détecter le bon processus » (#117). */
export interface Candidate {
  name: string;
  path: string;
}

/** Lance l'app et observe (30 s au plus) les processus qui apparaissent ; du plus probable au moins probable. */
export async function discoverProcess(launch: LaunchTarget): Promise<Candidate[]> {
  if (inTauri) return invoke('discover_process', { launch });
  await new Promise((done) => setTimeout(done, 1500));
  return [
    { name: 'Discord.exe', path: 'C:\\Users\\Moi\\AppData\\Local\\Discord\\app-1.0.9\\Discord.exe' },
    { name: 'msedgewebview2.exe', path: 'C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application\\msedgewebview2.exe' },
  ];
}

export interface Area {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Display {
  /** Identifiant stable, retenu par la configuration. */
  id: string;
  name: string;
  primary: boolean;
  bounds: Area;
  work: Area;
}

/** Écrans branchés (pixels physiques). */
export async function displays(): Promise<Display[]> {
  if (inTauri) return invoke<Display[]>('displays').catch(() => []);
  return [
    { id: 'PRINCIPAL', name: 'Écran intégré', primary: true, bounds: { x: 0, y: 0, w: 1920, h: 1080 }, work: { x: 0, y: 0, w: 1920, h: 1032 } },
    { id: 'HAUT', name: 'Écran externe', primary: false, bounds: { x: -320, y: -1440, w: 2560, h: 1440 }, work: { x: -320, y: -1440, w: 2560, h: 1440 } },
  ];
}

export type Captured = Pick<Placement, 'display' | 'zone' | 'state'>;

/** Disposition actuelle de chaque app (ses noms d'image) ; `null` si elle n'a pas de fenêtre. */
export async function captureLayout(apps: string[][]): Promise<(Captured | null)[]> {
  return inTauri ? invoke('capture_layout', { apps }) : apps.map(() => null);
}

let demo: Config = {
  schemaVersion: 2,
  settings: { startWithWindows: true, closeDelayMs: 5000, language: 'system' },
  apps: [
    { id: 'dofus', name: 'Dofus', launch: { exe: 'C:\\Users\\Moi\\AppData\\Local\\Ankama\\Dofus\\Dofus.exe' } },
    { id: 'map', name: 'Map Traveller', launch: { exe: 'C:\\Tools\\MapTraveller.exe' } },
    { id: 'discord', name: 'Discord', launch: { exe: 'C:\\Users\\Moi\\AppData\\Local\\Discord\\Update.exe' } },
    { id: 'obs', name: 'OBS Studio', launch: { exe: 'C:\\Program Files\\obs-studio\\bin\\64bit\\obs64.exe' } },
    { id: 'spotify', name: 'Spotify', launch: { aumid: 'SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify' } },
  ],
  links: [{ id: 'encyclopedie', url: 'https://www.dofus.com/fr/mmorpg/encyclopedie', name: 'Encyclopédie', browser: 'FIREFOX.EXE' }],
  folders: [
    {
      id: 'dofus',
      name: 'Dofus',
      mode: 'main',
      mainApp: 'dofus',
      items: ['dofus', 'map', 'discord'],
      enabled: true,
      links: ['encyclopedie'],
      placements: [
        { target: { app: 'dofus' }, zone: 'full', state: 'maximized' },
        { target: { app: 'map' }, display: 'HAUT', zone: 'left' },
        { target: { app: 'discord' }, display: 'HAUT', zone: 'topRight' },
        { target: 'links', display: 'HAUT', zone: 'bottomRight' },
      ],
    },
    { id: 'stream', name: 'Stream', mode: 'group', items: ['obs', 'spotify'], enabled: true },
    { id: 'dev', name: 'Développement', mode: 'group', items: ['discord', 'spotify'], enabled: false },
  ],
};
