//! Mini-menu de la zone de notification (#174) : ce qu'il montre et où, sans appel système.
//! Le dessin et la fenêtre sont dans `windows/flyout.rs` ; la mise en page est testée ici.

use applinker_core::FolderId;

use crate::shell::ProfileItem;

/// Lignes de dossiers affichées au plus ; au-delà, une ligne « autres dossiers » ouvre App Linker.
pub const MAX_ROWS: usize = 8;

/// Contenu du mini-menu, construit par le résident à l'ouverture et après chaque événement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlyoutView {
    pub title: String,
    pub status: String,
    pub status_tone: Tone,
    pub paused: bool,
    /// Info-bulle du bouton Suspendre, ou texte du bouton Reprendre.
    pub pause_label: String,
    /// Bandeau d'explication (suspension, configuration illisible).
    pub banner: Option<String>,
    pub section: String,
    /// Bouton « Profil : … » et ses choix ; absent avec un seul profil.
    pub profiles: Option<Profiles>,
    pub rows: Vec<FlyoutRow>,
    /// « 3 autres dossiers » quand il y en a plus que [`MAX_ROWS`].
    pub more: Option<String>,
    /// Aucun dossier activé : titre et explication.
    pub empty: Option<(String, String)>,
    /// « 1 dossier désactivé », ou vide.
    pub note: String,
    pub open_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profiles {
    pub label: String,
    pub items: Vec<ProfileItem>,
}

/// Un dossier activé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlyoutRow {
    pub folder: FolderId,
    pub name: String,
    /// Ses premières apps (trois au plus), pour la pile d'icônes.
    pub apps: Vec<AppGlyph>,
    /// Badge « manuel » (ouverture automatique désactivée, #169).
    pub badge: Option<String>,
    pub state: String,
    pub tone: Tone,
    /// Raccourci global, ou vide.
    pub hotkey: String,
    /// Aucune action pendant une ouverture ou une fermeture.
    pub action: Option<RowAction>,
    pub action_label: String,
    /// Action grisée (suspension).
    pub enabled: bool,
}

/// Icône d'une app : celle de son exécutable, sinon son initiale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppGlyph {
    pub name: String,
    pub exe: Option<String>,
}

impl AppGlyph {
    /// Lettre de repli, en majuscule.
    #[must_use]
    pub fn initial(&self) -> char {
        // ASCII seulement : les tables Unicode de casse pèseraient plus que tout le mini-menu.
        self.name
            .chars()
            .find(|c| !c.is_ascii_whitespace() && !c.is_ascii_punctuation())
            .map_or('?', |c| c.to_ascii_uppercase())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowAction {
    Open,
    Close,
}

/// Couleur d'un état : neutre, en cours, partiel, en transition, erreur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Running,
    Warning,
    Accent,
    Critical,
}

/// Ce qu'un clic ou Entrée déclenche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Pause,
    Profiles,
    Row(usize),
    OpenApp,
}

/// Styles de texte du mini-menu (taille et graisse), pour la mesure et le dessin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Font {
    /// 13 px semi-gras : titre, nom de dossier, boutons.
    Strong,
    /// 12 px : état, notes, bandeau.
    Caption,
    /// 11 px semi-gras capitales : titre de section, badge.
    Small,
    /// 11 px chasse fixe : raccourci.
    Mono,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    #[must_use]
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    #[must_use]
    pub const fn right(self) -> i32 {
        self.x + self.w
    }
    #[must_use]
    pub const fn bottom(self) -> i32 {
        self.y + self.h
    }
    #[must_use]
    pub const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

/// Position des éléments d'une ligne de dossier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowLayout {
    pub bounds: Rect,
    /// Une case par icône d'app, de gauche à droite.
    pub icons: Vec<Rect>,
    pub name: Rect,
    pub badge: Option<Rect>,
    pub chip: Rect,
    pub hotkey: Option<Rect>,
    pub action: Option<Rect>,
}

/// Mise en page en pixels physiques, pour une échelle donnée (`dpi`, 96 = 100 %).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub dpi: u32,
    pub width: i32,
    pub height: i32,
    pub logo: Rect,
    pub title: Rect,
    pub status: Rect,
    pub pause: Rect,
    pub banner: Option<Rect>,
    pub section: Rect,
    pub profiles: Option<Rect>,
    pub rows: Vec<RowLayout>,
    pub more: Option<Rect>,
    pub empty: Option<Rect>,
    pub footer: Rect,
    pub note: Rect,
    pub open: Rect,
}

// Mesures en pixels logiques (100 %), reprises de la maquette.
const WIDTH: i32 = 360;
const PAD: i32 = 14;
const HEADER: i32 = 58;
const BUTTON: i32 = 30;
const BANNER: i32 = 52;
const SECTION: i32 = 32;
const ROW: i32 = 56;
const TILE: i32 = 22;
const TILE_STEP: i32 = 16;
const TEXT_X: i32 = 82;
const MORE: i32 = 32;
const EMPTY: i32 = 76;
const FOOTER: i32 = 46;
const GAP: i32 = 8;

impl Layout {
    /// `measure` donne la largeur d'un texte en pixels physiques, dans le style demandé.
    #[must_use]
    pub fn new(view: &FlyoutView, dpi: u32, measure: &dyn Fn(&str, Font) -> i32) -> Self {
        let s = |v: i32| scale(v, dpi);
        let width = s(WIDTH);
        let pause = pause_button(view, width, dpi, measure);
        let text_x = s(PAD + 28 + 12);
        let text_w = (pause.x - s(GAP) - text_x).max(0);
        let mut y = s(HEADER);
        let banner = view.banner.as_ref().map(|_| {
            let r = Rect::new(s(12), y, width - s(24), s(BANNER));
            y += s(BANNER + 6);
            r
        });
        let section = Rect::new(s(PAD), y, width - s(2 * PAD), s(SECTION));
        let profiles = view.profiles.as_ref().map(|p| {
            let w = (measure(&p.label, Font::Caption) + s(32)).min(s(180));
            Rect::new(section.right() - w, y + s(4), w, s(24))
        });
        y += s(SECTION);
        let rows = rows_layout(view, Rect::new(s(4), y, width - s(8), s(ROW)), dpi, measure);
        y += s(ROW) * idx(rows.len());
        let more = view.more.as_ref().map(|_| {
            let r = Rect::new(s(4), y, width - s(8), s(MORE));
            y += s(MORE);
            r
        });
        let empty = (rows.is_empty() && view.empty.is_some()).then(|| {
            let r = Rect::new(s(PAD), y, width - s(2 * PAD), s(EMPTY));
            y += s(EMPTY);
            r
        });
        y += s(6);
        let footer = Rect::new(0, y, width, s(FOOTER));
        let open_w = measure(&view.open_label, Font::Strong) + s(44);
        let open = Rect::new(width - s(GAP) - open_w, y + s(GAP), open_w, s(BUTTON));
        let note = Rect::new(s(PAD), y, (open.x - s(PAD) - s(GAP)).max(0), s(FOOTER));
        Self {
            dpi,
            width,
            height: footer.bottom(),
            logo: Rect::new(s(PAD), s(15), s(28), s(28)),
            title: Rect::new(text_x, s(12), text_w, s(18)),
            status: Rect::new(text_x, s(31), text_w, s(16)),
            pause,
            banner,
            section,
            profiles,
            rows,
            more,
            empty,
            footer,
            note,
            open,
        }
    }

    /// Cibles dans l'ordre du clavier (Tab).
    #[must_use]
    pub fn targets(&self) -> Vec<(Target, Rect)> {
        let mut targets = vec![(Target::Pause, self.pause)];
        targets.extend(self.profiles.map(|r| (Target::Profiles, r)));
        targets.extend(
            self.rows
                .iter()
                .enumerate()
                .filter_map(|(i, row)| row.action.map(|r| (Target::Row(i), r))),
        );
        targets.extend(self.more.map(|r| (Target::OpenApp, r)));
        targets.push((Target::OpenApp, self.open));
        targets
    }

    /// Cible sous le pointeur.
    #[must_use]
    pub fn hit(&self, x: i32, y: i32) -> Option<Target> {
        self.targets()
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(t, _)| t)
    }

    #[must_use]
    pub fn scale(&self, v: i32) -> i32 {
        scale(v, self.dpi)
    }
}

/// Bouton de pause : icône seule, ou « Reprendre » en toutes lettres pendant la pause.
fn pause_button(
    view: &FlyoutView,
    width: i32,
    dpi: u32,
    measure: &dyn Fn(&str, Font) -> i32,
) -> Rect {
    let s = |v: i32| scale(v, dpi);
    let w = if view.paused {
        measure(&view.pause_label, Font::Strong) + s(36)
    } else {
        s(BUTTON)
    };
    Rect::new(width - s(PAD) - w, s(14), w, s(BUTTON))
}

/// Lignes de dossiers empilées à partir de `first`.
fn rows_layout(
    view: &FlyoutView,
    first: Rect,
    dpi: u32,
    measure: &dyn Fn(&str, Font) -> i32,
) -> Vec<RowLayout> {
    view.rows
        .iter()
        .take(MAX_ROWS)
        .enumerate()
        .map(|(i, row)| {
            let bounds = Rect::new(first.x, first.y + first.h * idx(i), first.w, first.h);
            row_layout(row, bounds, dpi, measure)
        })
        .collect()
}

fn row_layout(
    row: &FlyoutRow,
    bounds: Rect,
    dpi: u32,
    measure: &dyn Fn(&str, Font) -> i32,
) -> RowLayout {
    let s = |v: i32| scale(v, dpi);
    let icon_y = bounds.y + (bounds.h - s(TILE)) / 2;
    let icons = (0..idx(row.apps.len().min(3)))
        .map(|i| Rect::new(bounds.x + s(12 + TILE_STEP * i), icon_y, s(TILE), s(TILE)))
        .collect();
    let action = row.action.map(|_| {
        let w = measure(&row.action_label, Font::Strong) + s(24);
        Rect::new(
            bounds.right() - s(12) - w,
            bounds.y + (bounds.h - s(28)) / 2,
            w,
            s(28),
        )
    });
    let text_x = bounds.x + s(TEXT_X - 4);
    let text_right = action.map_or(bounds.right() - s(12), |a| a.x - s(GAP));
    let line1 = bounds.y + s(10);
    let line2 = bounds.y + s(30);
    let badge_w = row
        .badge
        .as_ref()
        .map_or(0, |b| measure(b, Font::Small) + s(12));
    let room = (text_right - text_x).max(0);
    let name_w = measure(&row.name, Font::Strong).min((room - badge_w - s(6)).max(0));
    let badge = row
        .badge
        .as_ref()
        .map(|_| Rect::new(text_x + name_w + s(6), line1 + s(1), badge_w, s(16)));
    let dot = if row.tone == Tone::Neutral { 0 } else { s(11) };
    let chip_w = (measure(&row.state, Font::Caption) + dot + s(12)).min(room);
    let chip = Rect::new(text_x, line2, chip_w, s(18));
    let hotkey = (!row.hotkey.is_empty())
        .then(|| {
            let x = chip.right() + s(GAP);
            let w = measure(&row.hotkey, Font::Mono).min(text_right - x);
            (w > 0).then(|| Rect::new(x, line2, w, s(18)))
        })
        .flatten();
    RowLayout {
        bounds,
        icons,
        name: Rect::new(text_x, line1, name_w, s(18)),
        badge,
        chip,
        hotkey,
        action,
    }
}

/// Pixels logiques vers physiques, arrondis.
#[must_use]
pub fn scale(v: i32, dpi: u32) -> i32 {
    let dpi = i32::try_from(dpi).unwrap_or(96);
    (v * dpi + 48) / 96
}

fn idx(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// Position du mini-menu : contre la zone de travail, du côté de la barre des tâches, aligné sur
/// l'icône (`anchor`) sans déborder.
#[must_use]
pub fn place(work: Rect, screen: Rect, anchor: Rect, size: (i32, i32), margin: i32) -> (i32, i32) {
    let (w, h) = size;
    let clamp_x = |x: i32| {
        x.clamp(
            work.x + margin,
            (work.right() - w - margin).max(work.x + margin),
        )
    };
    let clamp_y = |y: i32| {
        y.clamp(
            work.y + margin,
            (work.bottom() - h - margin).max(work.y + margin),
        )
    };
    if work.bottom() < screen.bottom() {
        (clamp_x(anchor.right() - w), work.bottom() - h - margin)
    } else if work.y > screen.y {
        (clamp_x(anchor.right() - w), work.y + margin)
    } else if work.x > screen.x {
        (work.x + margin, clamp_y(anchor.bottom() - h))
    } else if work.right() < screen.right() {
        (work.right() - w - margin, clamp_y(anchor.bottom() - h))
    } else {
        // Barre masquée automatiquement : coin le plus proche de l'icône.
        (clamp_x(anchor.right() - w), clamp_y(anchor.y - h - margin))
    }
}

#[cfg(test)]
mod tests;
