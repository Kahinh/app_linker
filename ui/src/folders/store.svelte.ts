// État de l'écran Dossiers : configuration enregistrée, état du résident, sélection.
// Chaque modification est enregistrée aussitôt (comme les Paramètres de Windows) ; en cas
// d'échec, l'écran revient à la dernière configuration enregistrée et l'explique.
import * as backend from '../lib/backend';
import { t } from '../lib/i18n';
import { type Config, type Folder, removeFolder, restoreFolder } from '../lib/model';

export type Notice = {
  severity: 'info' | 'warning' | 'critical' | 'success';
  message: string;
  undo?: () => void;
};

class FoldersStore {
  config: Config | null = $state(null);
  resident: backend.ResidentState | null = $state(null);
  #selected: string | null = $state(null);
  /** Page affichée à droite ; choisir un dossier ramène à `folder`. */
  page: 'folder' | 'activity' | 'settings' = $state('folder');
  /** Dernières actions du résident (relues avec son état). */
  activity: backend.Activity[] = $state([]);
  notice: Notice | null = $state(null);
  /** Configuration à charger impossible : l'écran reste vide et le dit. */
  unreadable = $state(false);

  get selected(): string | null {
    return this.#selected;
  }

  set selected(id: string | null) {
    this.#selected = id;
    this.page = 'folder';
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
    await this.refresh();
  }

  /** Relit l'état du résident (au retour du focus et après chaque action). */
  async refresh(): Promise<void> {
    [this.resident, this.activity] = await Promise.all([
      backend.residentState().catch(() => null),
      backend.residentActivity().catch(() => []),
    ]);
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
      const problems = (e as backend.SaveError | undefined)?.problems ?? [];
      const detail = problems.length ? problems.join(' ; ') : String((e as backend.SaveError)?.message ?? e);
      this.notice = { severity: 'critical', message: `${t.saveFailed} ${detail}` };
      return false;
    }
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
