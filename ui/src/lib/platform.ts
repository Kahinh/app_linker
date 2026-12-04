// Accès au processus Tauri ; absent dans un navigateur (développement, galerie).
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { applyAppearance, type Appearance } from './theme';

export const inTauri = '__TAURI_INTERNALS__' in globalThis;

/** Applique l'apparence de Windows, puis la relit au retour du focus (accent changé entre-temps). */
export async function followAppearance(doc: Document): Promise<void> {
  if (!inTauri) return;
  const refresh = async () => applyAppearance(doc, await invoke<Appearance>('appearance'));
  await refresh();
  globalThis.addEventListener('focus', () => void refresh());
}

/** La fenêtre est créée masquée : on la montre une fois la page peinte, sans éclair blanc. */
export async function showWindow(): Promise<void> {
  if (inTauri) await getCurrentWindow().show();
}
