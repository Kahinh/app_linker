// Raccourcis clavier de la fenêtre (skill `design-system` › Interactions signature).

export type Shortcut = 'newFolder' | 'find' | 'rename' | 'remove' | 'settings' | 'close';

type Keys = Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>;

/**
 * Raccourci désigné par une touche. Pendant la saisie (`typing`), seuls ceux avec Ctrl restent
 * actifs : Suppr, F2 et Échap appartiennent alors au champ.
 */
export function shortcutOf(keys: Keys, typing: boolean): Shortcut | null {
  if (keys.altKey || keys.metaKey) return null;
  if (keys.ctrlKey && !keys.shiftKey) {
    const ctrl: Record<string, Shortcut> = { n: 'newFolder', f: 'find', ',': 'settings' };
    return ctrl[keys.key.toLowerCase()] ?? null;
  }
  if (keys.ctrlKey || keys.shiftKey || typing) return null;
  const plain: Record<string, Shortcut> = { F2: 'rename', Delete: 'remove', Escape: 'close' };
  return plain[keys.key] ?? null;
}

/** L'élément reçoit-il du texte (champ, zone de texte, contenu éditable) ? */
export function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) {
    return true;
  }
  return target instanceof HTMLInputElement && !['checkbox', 'radio', 'button', 'submit'].includes(target.type);
}
