// Données du sélecteur, demandées à Windows à l'ouverture et gardées le temps de la fenêtre de
// l'interface (détruite à la fermeture : aucun coût au repos). Les apps ouvertes sont relues à
// chaque ouverture ; les icônes, une fois par app.
import { invoke } from '@tauri-apps/api/core';
import { inTauri } from '../lib/platform';
import type { PickerApp } from './search';

let installed: Promise<PickerApp[]> | undefined;
const icons = new Map<string, Promise<string | null>>();

export function installedApps(): Promise<PickerApp[]> {
  installed ??= (inTauri ? invoke<PickerApp[]>('installed_apps') : delay(demo)).catch((e: unknown) => {
    installed = undefined; // nouvel essai à la prochaine ouverture
    throw e;
  });
  return installed;
}

export function runningApps(): Promise<PickerApp[]> {
  return inTauri ? invoke('running_apps') : delay(demo.filter((_, i) => i % 3 === 0));
}

/** Icône en URL `data:` à la taille en pixels physiques de l'écran. */
export function iconOf(icon: string): Promise<string | null> {
  const size = Math.round(32 * (globalThis.devicePixelRatio || 1));
  const key = `${size}|${icon}`;
  let found = icons.get(key);
  if (!found) {
    found = inTauri ? invoke<string | null>('app_icon', { icon, size }).catch(() => null) : Promise.resolve(null);
    icons.set(key, found);
  }
  return found;
}

/** « Parcourir un fichier… » ; `null` si l'utilisateur annule. */
export function pickFile(title: string, filter: string): Promise<PickerApp | null> {
  return inTauri ? invoke('pick_file', { title, filter }) : Promise.resolve(null);
}

function delay<T>(value: T): Promise<T> {
  return new Promise((resolve) => setTimeout(() => resolve(structuredClone(value)), 150));
}

const exe = (name: string, publisher: string, path: string): PickerApp => ({
  name,
  publisher,
  store: false,
  launch: { exe: path },
  detect: [],
  icon: path,
});

const demo: PickerApp[] = [
  exe('7-Zip File Manager', 'Igor Pavlov', 'C:\\Program Files\\7-Zip\\7zFM.exe'),
  exe('Ankama Launcher', 'Ankama', 'C:\\Users\\Moi\\AppData\\Local\\Programs\\Ankama Launcher\\Ankama Launcher.exe'),
  exe('Discord', 'Discord Inc.', 'C:\\Users\\Moi\\AppData\\Local\\Discord\\Update.exe'),
  exe('Dofus', 'Ankama', 'C:\\Users\\Moi\\AppData\\Local\\Ankama\\Dofus\\Dofus.exe'),
  exe('Firefox', 'Mozilla Corporation', 'C:\\Program Files\\Mozilla Firefox\\firefox.exe'),
  exe('Map Traveller', '', 'C:\\Tools\\MapTraveller.exe'),
  exe('Notepad++', 'Don Ho', 'C:\\Program Files\\Notepad++\\notepad++.exe'),
  exe('OBS Studio', 'OBS Project', 'C:\\Program Files\\obs-studio\\bin\\64bit\\obs64.exe'),
  {
    name: 'Spotify',
    publisher: 'Spotify AB',
    store: true,
    launch: { aumid: 'SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify' },
    detect: ['Spotify.exe'],
    icon: 'shell:AppsFolder\\SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify',
  },
  exe('Steam', 'Valve Corporation', 'C:\\Program Files (x86)\\Steam\\steam.exe'),
  exe('Visual Studio Code', 'Microsoft Corporation', 'C:\\Users\\Moi\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe'),
  exe('Waven', 'Ankama', 'C:\\Users\\Moi\\AppData\\Local\\Ankama\\Waven\\Waven.exe'),
];
