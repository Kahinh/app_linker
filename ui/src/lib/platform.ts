// Accès au processus Tauri ; absent dans un navigateur (développement, galerie).
import { invoke } from '@tauri-apps/api/core';
import { applyAppearance, type Appearance } from './theme';

export const inTauri = '__TAURI_INTERNALS__' in globalThis;

/** Applique l'apparence de Windows, puis la relit au retour du focus (accent changé entre-temps). */
export async function followAppearance(doc: Document): Promise<void> {
  if (!inTauri) return;
  const refresh = async () => applyAppearance(doc, await invoke<Appearance>('appearance'));
  await refresh();
  globalThis.addEventListener('focus', () => void refresh());
}


/** Premier rendu, données chargées : horodaté dans le journal pour décomposer l'ouverture (#142). */
export function pageReady(): void {
  if (inTauri) void invoke('page_ready').catch((e) => console.error('page_ready', e));
}

/** Erreurs de la page vers le journal de l'interface (diagnostic sans télémétrie). */
export function reportErrors(): void {
  if (!inTauri) return;
  const send = (message: string) => void invoke('page_error', { message }).catch(() => {});
  addEventListener('error', (e) => send(`${e.message} (${e.filename}:${e.lineno})`));
  addEventListener('unhandledrejection', (e) => send(String(e.reason)));
}
