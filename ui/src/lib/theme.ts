// Apparence fournie par Windows : couleur d'accent et matériau de la fenêtre.

/** Accent système pour chaque thème (WinUI : AccentDark1 en clair, AccentLight2 en sombre). */
export type Accent = { light: string; dark: string };

export type Appearance = {
  accent: Accent | null;
  /** Mica appliqué par la fenêtre (Windows 11) ; sinon fond uni. */
  mica: boolean;
};

const HEX = /^#[0-9a-f]{6}$/i;

function luminance(hex: string): number {
  const channel = (i: number) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
}

/** Noir ou blanc, celui qui contraste le plus avec l'accent (l'utilisateur choisit sa couleur). */
export function textOn(accent: string): string {
  const l = luminance(accent);
  return (l + 0.05) / 0.05 > 1.05 / (l + 0.05) ? '#000000' : '#FFFFFF';
}

/** Feuille de style qui remplace l'accent des tokens ; vide si une valeur est invalide. */
export function accentCss(accent: Accent): string {
  if (!HEX.test(accent.light) || !HEX.test(accent.dark)) return '';
  const dark = `--color-accent-default: ${accent.dark}; --color-accent-fg: ${textOn(accent.dark)};`;
  return [
    `:root { --color-accent-default: ${accent.light}; --color-accent-fg: ${textOn(accent.light)}; }`,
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
