// Accès au processus Tauri (configuration, résident). Dans un navigateur (développement),
// une configuration d'exemple en mémoire en tient lieu.
import { invoke } from '@tauri-apps/api/core';
import type { Config } from './model';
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

export interface SaveError {
  message: string;
  problems: string[];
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

/** `null` si le résident ne tourne pas. */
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

export async function folderAction(folder: string, open: boolean): Promise<void> {
  if (inTauri) await invoke('folder_action', { folder, open });
}

let demo: Config = {
  schemaVersion: 1,
  settings: { startWithWindows: true, closeDelayMs: 5000, language: 'system' },
  apps: [
    { id: 'dofus', name: 'Dofus', launch: { exe: 'C:\\Users\\Moi\\AppData\\Local\\Ankama\\Dofus\\Dofus.exe' } },
    { id: 'map', name: 'Map Traveller', launch: { exe: 'C:\\Tools\\MapTraveller.exe' } },
    { id: 'discord', name: 'Discord', launch: { exe: 'C:\\Users\\Moi\\AppData\\Local\\Discord\\Update.exe' } },
    { id: 'obs', name: 'OBS Studio', launch: { exe: 'C:\\Program Files\\obs-studio\\bin\\64bit\\obs64.exe' } },
    { id: 'spotify', name: 'Spotify', launch: { aumid: 'SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify' } },
  ],
  folders: [
    { id: 'dofus', name: 'Dofus', mode: 'main', mainApp: 'dofus', items: ['dofus', 'map', 'discord'], enabled: true },
    { id: 'stream', name: 'Stream', mode: 'group', items: ['obs', 'spotify'], enabled: true },
    { id: 'dev', name: 'Développement', mode: 'group', items: ['discord', 'spotify'], enabled: false },
  ],
};
