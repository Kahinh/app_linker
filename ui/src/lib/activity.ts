// Lecture du journal d'activité du résident (#61). Pur et testé.
import type { Activity } from './backend.ts';

/** Dernier problème d'une app, s'il n'a pas été suivi d'un lancement réussi. */
export function lastFailure(activity: Activity[], app: string): Activity | undefined {
  for (let i = activity.length - 1; i >= 0; i--) {
    const entry = activity[i];
    if (entry?.app !== app) continue;
    if (entry.what === 'launch_failed' || entry.what === 'not_detected') return entry;
    if (entry.what === 'launched') return undefined;
  }
  return undefined;
}

/** Image(s) à surveiller saisies par l'utilisateur : « Dofus.exe, Dofus-x64.exe ». */
export function parseDetect(text: string): string[] {
  return [...new Set(text.split(/[,;\n]/).map((s) => s.trim()).filter(Boolean))];
}
