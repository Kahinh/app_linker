// État de l'écran Dossiers : configuration enregistrée, état du résident, sélection.
// Chaque modification est enregistrée aussitôt (comme les Paramètres de Windows) ; en cas
// d'échec, l'écran revient à la dernière configuration enregistrée et l'explique.
import * as backend from '../lib/backend';
import { t } from '../lib/i18n';
import {
  type Config,
  type Folder,
  type Link,
  copyFolderToProfile,
  linkLabel,
  switchProfile,
  withNewProfile,
  removeFolder,
  replaceFolder,
  restoreFolder,
  withLink,
  withPickedApp,
  withoutApp,
  withoutLink,
} from '../lib/model';
import type { PickerApp } from '../picker/search';

/** Durée pendant laquelle « Annuler » reste proposé (suspendue au survol et au focus). */
const UNDO_MS = 8000;

export type Notice = {
  severity: 'info' | 'warning' | 'critical' | 'success';
  message: string;
  undo?: () => void;
};

class FoldersStore {
  config: Config | null = $state(null);
  /** `undefined` tant que l'état n'a pas été lu ; `null` si le résident ne tourne pas. */
  resident: backend.ResidentState | null | undefined = $state(undefined);
  /** Le résident tourne mais ne répond pas (pipe indisponible). */
  unreachable = $state(false);
  #selected: string | null = $state(null);
  /** Page affichée à droite ; choisir un dossier ramène à `folder`. */
  page: 'folder' | 'activity' | 'settings' = $state('folder');
  /** Dernières actions du résident (relues avec son état). */
  activity: backend.Activity[] = $state([]);
  #notice: Notice | null = $state(null);
  #expiry: ReturnType<typeof setTimeout> | undefined;
  /** Dossier visé par un glisser-déposer en cours depuis l'Explorateur. */
  dropTarget: string | null = $state(null);
  /** Configuration à charger impossible : l'écran reste vide et le dit. */
  unreadable = $state(false);

  get selected(): string | null {
    return this.#selected;
  }

  set selected(id: string | null) {
    this.#selected = id;
    this.page = 'folder';
  }

  get notice(): Notice | null {
    return this.#notice;
  }

  set notice(next: Notice | null) {
    clearTimeout(this.#expiry);
    this.#notice = next;
    this.resumeNotice();
  }

  /** Survol ou focus sur l'InfoBar : on laisse le temps de lire et d'agir. */
  holdNotice(): void {
    clearTimeout(this.#expiry);
  }

  resumeNotice(): void {
    const offered = this.#notice;
    if (!offered?.undo) return;
    clearTimeout(this.#expiry);
    this.#expiry = setTimeout(() => {
      if (this.#notice === offered) this.#notice = null;
    }, UNDO_MS);
  }

  get folder(): Folder | undefined {
    return this.config?.folders.find((f) => f.id === this.selected);
  }

  stateOf(id: string): backend.FolderState | undefined {
    return this.resident?.folders.find((f) => f.id === id);
  }

  async load(): Promise<void> {
    try {
      const { config, recovered } = await backend.loadConfig();
      this.config = config;
      this.selected = config.folders[0]?.id ?? null;
      if (recovered) this.notice = { severity: 'warning', message: t.recovered };
    } catch {
      this.unreadable = true;
      this.notice = { severity: 'critical', message: t.loadFailed };
    }
  }

  /** Au retour du focus : relit la configuration si elle a changé ailleurs (menu de l'icône). */
  async reloadIfChanged(): Promise<void> {
    if (!this.config || this.unreadable) return;
    if (await backend.configChanged().catch(() => false)) await this.reload();
  }

  /** Relit la configuration modifiée ailleurs, en gardant le dossier sélectionné s'il existe encore. */
  async reload(): Promise<void> {
    const selected = this.selected;
    await this.load();
    if (this.config?.folders.some((f) => f.id === selected)) this.selected = selected;
  }

  /** Relit l'état du résident (au retour du focus et après chaque action). */
  async refresh(): Promise<void> {
    let unreachable = false;
    const [resident, activity] = await Promise.all([
      backend.residentState().catch(() => {
        unreachable = true;
        return null;
      }),
      backend.residentActivity().catch(() => []),
    ]);
    // Affecté en une fois, et seulement si quelque chose a changé : rien ne clignote ni ne se
    // recalcule toutes les 5 s quand tout est stable.
    this.unreachable = unreachable;
    if (!same(this.resident, resident)) this.resident = resident;
    if (!same(this.activity, activity)) this.activity = activity;
  }

  /** État du résident pour le rail et la bannière ; `undefined` tant qu'il n'a pas été lu. */
  get residentStatus(): 'on' | 'paused' | 'off' | undefined {
    if (this.resident === undefined) return undefined;
    if (!this.resident || this.unreachable) return 'off';
    return this.resident.paused ? 'paused' : 'on';
  }

  /** Remplace la configuration et l'enregistre. */
  async commit(next: Config): Promise<boolean> {
    const previous = this.config;
    this.config = next;
    try {
      await backend.saveConfig($state.snapshot(next) as Config);
      await this.refresh();
      return true;
    } catch (e) {
      this.config = previous;
      if ((e as backend.SaveError | undefined)?.changed) {
        await this.reload();
        this.notice = { severity: 'warning', message: t.changedElsewhere };
        return false;
      }
      const problems = (e as backend.SaveError | undefined)?.problems ?? [];
      const detail = problems.length ? problems.join(' ; ') : String((e as backend.SaveError)?.message ?? e);
      this.notice = { severity: 'critical', message: `${t.saveFailed} ${detail}` };
      return false;
    }
  }

  /** Change de profil (#159) : rien n'est ouvert ni fermé ; le premier dossier est montré. */
  async switchProfile(id: string): Promise<void> {
    if (!this.config) return;
    const next = switchProfile(this.config, id);
    if (next !== this.config && (await this.commit(next))) this.selected = next.folders[0]?.id ?? null;
  }

  async createProfile(name: string): Promise<boolean> {
    if (!this.config) return false;
    const { config } = withNewProfile(this.config, name, t.profiles.defaultName);
    const ok = await this.commit(config);
    if (ok) this.selected = null;
    return ok;
  }

  async copyFolder(folder: Folder, profileId: string): Promise<boolean> {
    if (!this.config) return false;
    const ok = await this.commit(copyFolderToProfile(this.config, folder.id, profileId));
    const profile = this.config.profiles?.find((p) => p.id === profileId);
    if (ok && profile) this.notice = { severity: 'success', message: t.profiles.copied(folder.name, profile.name) };
    return ok;
  }

  async remove(id: string): Promise<void> {
    if (!this.config) return;
    const { config, index, folder } = removeFolder(this.config, id);
    if (!folder || !(await this.commit(config))) return;
    this.selected = config.folders[Math.min(index, config.folders.length - 1)]?.id ?? null;
    this.notice = {
      severity: 'info',
      message: t.deleted(folder.name),
      undo: () => {
        if (!this.config) return;
        void this.commit(restoreFolder(this.config, folder, index)).then((ok) => {
          if (ok) this.selected = folder.id;
        });
        this.notice = null;
      },
    };
  }

  /** Ajoute des apps à un dossier (rôle « principale » : la dernière devient l'app principale). */
  async addApps(folderId: string, picked: PickerApp[], role: 'main' | 'linked' = 'linked'): Promise<boolean> {
    let next = this.config;
    let folder = next?.folders.find((f) => f.id === folderId);
    if (!next || !folder || !picked.length) return false;
    for (const app of picked) {
      const result = withPickedApp(next, app);
      next = result.config;
      if (!folder.items.includes(result.id)) folder = { ...folder, items: [...folder.items, result.id] };
      if (role === 'main') folder = { ...folder, mainApp: result.id };
    }
    return this.commit(replaceFolder(next, folder));
  }

  /** Retire une app du dossier ; « Annuler » la remet à sa place. */
  async removeApp(folder: Folder, appId: string): Promise<void> {
    if (!this.config || !(await this.commit(replaceFolder(this.config, withoutApp(folder, appId))))) return;
    const name = this.config.apps.find((a) => a.id === appId)?.name ?? appId;
    this.notice = {
      severity: 'info',
      message: t.removed(name),
      undo: () => {
        this.notice = null;
        const current = this.config?.folders.find((f) => f.id === folder.id);
        if (!this.config || !current || current.items.includes(appId)) return;
        const items = [...current.items];
        items.splice(folder.items.indexOf(appId), 0, appId);
        void this.commit(replaceFolder(this.config, { ...current, items }));
      },
    };
  }

  async addLink(folderId: string, link: Omit<Link, 'id'>): Promise<boolean> {
    const folder = this.config?.folders.find((f) => f.id === folderId);
    return !!this.config && !!folder && this.commit(withLink(this.config, folder, link));
  }

  /** Retire un lien du dossier ; « Annuler » le remet à sa place. */
  async removeLink(folder: Folder, link: Link): Promise<void> {
    if (!this.config || !(await this.commit(withoutLink(this.config, folder, link.id)))) return;
    this.notice = {
      severity: 'info',
      message: t.links.removed(linkLabel(link)),
      undo: () => {
        this.notice = null;
        const current = this.config?.folders.find((f) => f.id === folder.id);
        if (!this.config || !current || current.links?.includes(link.id)) return;
        const ids = [...(current.links ?? [])];
        ids.splice((folder.links ?? []).indexOf(link.id), 0, link.id);
        const others = (this.config.links ?? []).filter((l) => l.id !== link.id);
        void this.commit(replaceFolder({ ...this.config, links: [...others, link] }, { ...current, links: ids }));
      },
    };
  }

  async act(id: string, open: boolean): Promise<void> {
    try {
      await backend.folderAction(id, open);
    } catch (e) {
      this.notice = { severity: 'critical', message: `${t.actionFailed} ${String(e)}` };
    }
    await this.refresh();
  }
}

export const store = new FoldersStore();

/** Petites réponses du résident : la comparaison du texte suffit. */
function same(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}
