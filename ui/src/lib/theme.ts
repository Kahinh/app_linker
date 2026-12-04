// Apparence fournie par Windows : couleur d'accent et matériau de la fenêtre.

/** Accent système pour chaque thème (WinUI : AccentDark1 en clair, AccentLight2 en sombre). */
export type Accent = { light: string; dark: string };

export type Appearance = {
  accent: Accent | null;
  /** Mica appliqué par la fenêtre (Windows 11) ; sinon fond uni. */
  mica: boolean;
};

const HEX = /^#[0-9a-f]{6}$/i;

/** Feuille de style qui remplace l'accent des tokens ; vide si une valeur est invalide. */
export function accentCss(accent: Accent): string {
  if (!HEX.test(accent.light) || !HEX.test(accent.dark)) return '';
  const dark = `--color-accent-default: ${accent.dark};`;
  return [
    `:root { --color-accent-default: ${accent.light}; }`,
    `@media (prefers-color-scheme: dark) { :root:not([data-theme='light']) { ${dark} } }`,
    `:root[data-theme='dark'] { ${dark} }`,
  ].join('\n');
}

/** Applique l'apparence au document (idempotent). */
export function applyAppearance(doc: Document, appearance: Appearance): void {
  doc.documentElement.dataset.material = appearance.mica ? 'mica' : 'solid';
  let style = doc.getElementById('system-accent');
  if (!style) {
    style = doc.createElement('style');
    style.id = 'system-accent';
    doc.head.append(style);
  }
  style.textContent = appearance.accent ? accentCss(appearance.accent) : '';
}
