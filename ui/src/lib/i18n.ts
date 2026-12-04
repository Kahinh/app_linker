// Textes de l'interface, FR et EN écrits ensemble (skill `ux-writing`, glossaire figé).
// Pluriels par Intl.PluralRules, jamais de « app(s) ».

const fr = {
  folders: 'Dossiers',
  newFolder: 'Nouveau dossier',
  noFolders: 'Vos apps, ensemble',
  noFoldersHint: 'Créez un dossier pour que vos apps s’ouvrent et se ferment ensemble.',
  modeLabel: 'Mode',
  modeGroup: 'Groupe',
  modeMain: 'App principale',
  modeGroupHint: 'Ouvrir l’une de ces apps ouvre les autres.',
  modeMainHint: (main: string) => `Ouvrir ${main} ouvre les apps liées. Les ouvrir ne lance pas ${main}.`,
  modeMainHintNone: 'L’app principale ouvre les apps liées. Pas l’inverse.',
  enabled: 'Activé',
  off: 'Désactivé',
  name: 'Nom',
  rename: 'Renommer',
  mainApp: 'App principale',
  linkedApps: 'Apps liées',
  groupApps: 'Apps du groupe',
  running: 'En cours',
  open: 'Ouvert',
  apps: (n: number) => plural(n, { one: `${n} app`, other: `${n} apps` }),
  runningCount: (n: number) => `${n} en cours`,
  onClose: 'À la fermeture',
  policy: {
    withMain: 'Fermer les apps liées avec l’app principale',
    anyApp: 'Fermer une app ferme tout le groupe',
    lastTrigger: 'Fermer le groupe quand j’ai fermé mes apps',
    never: 'Ne jamais fermer automatiquement',
  },
  policyExample: {
    withMain: (main: string) => `Quand la dernière fenêtre de ${main} se ferme.`,
    anyApp: 'Fermer l’une des apps ferme les autres.',
    lastTrigger: 'Seulement quand les apps que vous avez ouvertes sont toutes fermées.',
    never: 'Les apps restent ouvertes ; fermez le dossier quand vous voulez.',
  },
  closeAll: 'Fermer aussi les apps que j’ai ouvertes moi-même',
  closeAllHint: 'Fermeture propre, jamais forcée.',
  closeDelay: (seconds: number) => `Après ${seconds} s.`,
  openFolder: 'Ouvrir le dossier',
  closeFolder: 'Fermer le dossier',
  moveUp: 'Monter',
  moveDown: 'Descendre',
  deleteFolder: 'Supprimer le dossier',
  deleted: (name: string) => `Dossier « ${name} » supprimé.`,
  undo: 'Annuler',
  dismiss: 'Fermer',
  create: 'Créer le dossier',
  cancel: 'Annuler',
  howLinked: 'Comment ces apps sont-elles liées ?',
  chooseApps: 'Apps du dossier',
  chooseMain: 'Choisir comme app principale',
  isMain: 'Principale',
  editableLater: 'Modifiable à tout moment dans le dossier.',
  problem: {
    name: 'Donnez un nom au dossier.',
    items: 'Choisissez au moins deux apps.',
    mainApp: 'Choisissez l’app principale parmi les apps cochées.',
  },
  noAppsYet: 'Aucune app n’est encore définie. L’ajout d’apps arrive bientôt dans cette fenêtre.',
  saveFailed: 'Modification non enregistrée.',
  loadFailed: 'Configuration illisible. Corrigez le fichier ou restaurez la sauvegarde.',
  recovered: 'Le fichier de configuration était abîmé : la dernière sauvegarde a été chargée.',
  residentAbsent: 'App Linker n’est pas lancé : vos modifications s’appliqueront à son démarrage.',
  paused: 'App Linker est suspendu : les dossiers ne réagissent plus.',
  actionFailed: 'Action impossible.',
};

type Strings = typeof fr;

const en: Strings = {
  folders: 'Folders',
  newFolder: 'New folder',
  noFolders: 'Your apps, together',
  noFoldersHint: 'Create a folder so your apps open and close together.',
  modeLabel: 'Mode',
  modeGroup: 'Group',
  modeMain: 'Main app',
  modeGroupHint: 'Opening any of these apps opens the others.',
  modeMainHint: (main) => `Opening ${main} opens the linked apps. Opening them doesn't start ${main}.`,
  modeMainHintNone: 'The main app opens the linked apps. Not the other way around.',
  enabled: 'On',
  off: 'Off',
  name: 'Name',
  rename: 'Rename',
  mainApp: 'Main app',
  linkedApps: 'Linked apps',
  groupApps: 'Apps in the group',
  running: 'Running',
  open: 'Open',
  apps: (n) => plural(n, { one: `${n} app`, other: `${n} apps` }),
  runningCount: (n) => `${n} running`,
  onClose: 'When closing',
  policy: {
    withMain: 'Close linked apps with the main app',
    anyApp: 'Closing any app closes the whole group',
    lastTrigger: "Close the group when I've closed my apps",
    never: 'Never close automatically',
  },
  policyExample: {
    withMain: (main) => `When the last ${main} window closes.`,
    anyApp: 'Closing one of the apps closes the others.',
    lastTrigger: 'Only once all the apps you opened are closed.',
    never: 'Apps stay open; close the folder whenever you like.',
  },
  closeAll: 'Also close apps I opened myself',
  closeAllHint: 'Always a clean close, never forced.',
  closeDelay: (seconds) => `After ${seconds} s.`,
  openFolder: 'Open folder',
  closeFolder: 'Close folder',
  moveUp: 'Move up',
  moveDown: 'Move down',
  deleteFolder: 'Delete folder',
  deleted: (name) => `Folder "${name}" deleted.`,
  undo: 'Undo',
  dismiss: 'Dismiss',
  create: 'Create folder',
  cancel: 'Cancel',
  howLinked: 'How are these apps linked?',
  chooseApps: 'Apps in the folder',
  chooseMain: 'Set as main app',
  isMain: 'Main',
  editableLater: 'You can change this anytime in the folder.',
  problem: {
    name: 'Give the folder a name.',
    items: 'Choose at least two apps.',
    mainApp: 'Choose the main app among the checked apps.',
  },
  noAppsYet: 'No apps are defined yet. Adding apps is coming to this window soon.',
  saveFailed: "Change wasn't saved.",
  loadFailed: "Couldn't read the configuration. Fix the file or restore the backup.",
  recovered: 'The configuration file was damaged: the last backup was loaded.',
  residentAbsent: "App Linker isn't running: your changes will apply when it starts.",
  paused: 'App Linker is paused: folders no longer react.',
  actionFailed: "Couldn't do that.",
};

let lang: 'fr' | 'en' = 'fr';

function plural(n: number, forms: { one: string; other: string }): string {
  return new Intl.PluralRules(lang).select(n) === 'one' ? forms.one : forms.other;
}

/** Langue choisie dans les paramètres (`system` : celle de Windows). */
export function setLanguage(setting: string, system: string): void {
  const wanted = setting === 'system' ? system : setting;
  lang = wanted.toLowerCase().startsWith('fr') ? 'fr' : 'en';
  t = lang === 'fr' ? fr : en;
  document.documentElement.lang = lang;
}

export let t: Strings = fr;
