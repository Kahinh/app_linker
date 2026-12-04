// Recherche du sélecteur d'apps : sans accents ni casse, sur le nom puis l'éditeur, partie
// trouvée repérée pour le surlignage. Pur et testé.
import { type App, type LaunchTarget, iconSource } from '../lib/model.ts';

/** App proposée par Windows (`picker.rs`). */
export interface PickerApp {
  name: string;
  publisher: string;
  store: boolean;
  launch: LaunchTarget;
  detect: string[];
  /** Désignation shell de l'icône. */
  icon: string;
}

export interface Match {
  app: PickerApp;
  /** Partie du nom à surligner `[début, fin[`, en indices du nom d'origine. */
  hit?: [number, number];
}

/** Texte replié (sans accents, minuscules) et, pour chaque caractère replié, son indice d'origine. */
export function fold(text: string): { folded: string; origin: number[] } {
  let folded = '';
  const origin: number[] = [];
  let index = 0;
  for (const char of text) {
    const plain = char.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
    for (const unit of plain) {
      folded += unit;
      origin.push(index);
    }
    index += char.length;
  }
  origin.push(index);
  return { folded, origin };
}

/** Rang d'une correspondance : début du nom, début d'un mot, ailleurs dans le nom, éditeur. */
function rank(app: PickerApp, query: string): { score: number; hit?: [number, number] } | undefined {
  const { folded, origin } = fold(app.name);
  const at = (i: number): [number, number] => [origin[i] ?? 0, origin[i + query.length] ?? app.name.length];
  if (folded.startsWith(query)) return { score: 0, hit: at(0) };
  const word = folded.search(new RegExp(`[^\\p{L}\\p{N}]${escape(query)}`, 'u'));
  if (word >= 0) return { score: 1, hit: at(word + 1) };
  const inside = folded.indexOf(query);
  if (inside >= 0) return { score: 2, hit: at(inside) };
  if (fold(app.publisher).folded.includes(query)) return { score: 3 };
  return undefined;
}

function escape(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/** Apps correspondant à la recherche, les meilleures d'abord ; toutes, dans l'ordre, sans recherche. */
export function search(apps: PickerApp[], query: string): Match[] {
  const wanted = fold(query.trim()).folded;
  if (!wanted) return apps.map((app) => ({ app }));
  return apps
    .map((app, order) => ({ app, order, found: rank(app, wanted) }))
    .filter((m) => m.found)
    .sort((a, b) => (a.found?.score ?? 0) - (b.found?.score ?? 0) || a.order - b.order)
    .map(({ app, found }) => ({ app, hit: found?.hit }));
}

/** Lettre d'en-tête de la liste A→Z (`#` pour les chiffres et autres écritures). */
export function letterOf(name: string): string {
  const first = fold(name).folded.charAt(0).toUpperCase();
  return /[A-Z]/.test(first) ? first : '#';
}

/** Nom de fichier d'un chemin Windows, en minuscules. */
function fileOf(path: string): string {
  return (path.split('\\').pop() ?? path).toLowerCase();
}

const LAUNCHERS = /launcher|^update\.exe$|^steam\.exe$|^battle\.net|^riotclient|^ubisoftconnect|^eadesktop|^galaxyclient/;

/** Un launcher lance le vrai programme puis se ferme : mieux vaut souvent suivre le jeu lui-même. */
export function isLauncher(app: PickerApp): boolean {
  return 'exe' in app.launch && (LAUNCHERS.test(fileOf(app.launch.exe)) || /launcher/i.test(app.name));
}

/** L'app tourne-t-elle (d'après les apps à fenêtre ouverte) ? */
export function isRunning(app: PickerApp, running: PickerApp[]): boolean {
  const images = new Set(running.flatMap((r) => ('exe' in r.launch ? [fileOf(r.launch.exe)] : [])));
  const paths = new Set(running.flatMap((r) => ('exe' in r.launch ? [r.launch.exe.toLowerCase()] : [])));
  if ('exe' in app.launch) return paths.has(app.launch.exe.toLowerCase());
  return app.detect.some((image) => images.has(image.toLowerCase()));
}

/** App déjà configurée, proposée dans l'onglet « Mes apps ». */
export function fromConfig(app: App): PickerApp {
  return {
    name: app.name,
    publisher: '',
    store: 'aumid' in app.launch,
    launch: app.launch,
    detect: app.detect ?? [],
    icon: iconSource(app) ?? '',
  };
}
