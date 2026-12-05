use applinker_core::FolderId;

use super::*;

/// 7 px par caractère à 100 %, comme une police de 13 px.
fn measure(dpi: u32) -> impl Fn(&str, Font) -> i32 {
    move |text: &str, _| scale(i32::try_from(text.chars().count()).unwrap_or(0) * 7, dpi)
}

fn row(name: &str, action: Option<RowAction>) -> FlyoutRow {
    FlyoutRow {
        folder: FolderId(name.to_lowercase()),
        name: name.into(),
        apps: vec![
            AppGlyph {
                name: "Dofus".into(),
                exe: None,
            },
            AppGlyph {
                name: "map".into(),
                exe: Some(r"C:\m.exe".into()),
            },
        ],
        badge: None,
        state: "3 / 3 en cours".into(),
        tone: Tone::Running,
        hotkey: "Ctrl+Alt+D".into(),
        action,
        action_label: "Fermer".into(),
        enabled: true,
    }
}

fn view(rows: Vec<FlyoutRow>) -> FlyoutView {
    FlyoutView {
        title: "App Linker".into(),
        status: "Actif · 1 dossier ouvert".into(),
        status_tone: Tone::Running,
        paused: false,
        pause_label: "Suspendre".into(),
        banner: None,
        section: "Dossiers".into(),
        profiles: None,
        rows,
        more: None,
        empty: Some(("Aucun dossier".into(), "Créez-en un.".into())),
        note: String::new(),
        open_label: "Ouvrir App Linker".into(),
    }
}

#[test]
fn rows_stack_without_overlap_inside_the_panel() {
    let v = view(vec![
        row("Dofus", Some(RowAction::Close)),
        row("Stream", None),
    ]);
    let l = Layout::new(&v, 96, &measure(96));
    assert_eq!(l.width, 360);
    assert_eq!(l.rows[1].bounds.y, l.rows[0].bounds.bottom());
    assert!(l.rows[1].bounds.bottom() <= l.footer.y);
    assert_eq!(l.height, l.footer.bottom());
    for r in &l.rows {
        assert!(r.bounds.right() <= l.width);
        assert_eq!(r.icons.len(), 2);
        if let Some(a) = r.action {
            assert!(r.name.right() <= a.x && r.chip.right() <= a.x);
        }
        if let Some(h) = r.hotkey {
            assert!(h.x >= r.chip.right());
        }
    }
    assert!(
        l.empty.is_none(),
        "pas d'état vide quand il y a des dossiers"
    );
}

#[test]
fn a_busy_row_has_no_target_and_keyboard_order_follows_the_screen() {
    let v = view(vec![
        row("Dofus", Some(RowAction::Close)),
        row("Stream", None),
    ]);
    let l = Layout::new(&v, 96, &measure(96));
    let order: Vec<_> = l.targets().into_iter().map(|(t, _)| t).collect();
    assert_eq!(order, [Target::Pause, Target::Row(0), Target::OpenApp]);
    let a = l.rows[0].action.unwrap_or_default();
    assert_eq!(l.hit(a.x + 1, a.y + 1), Some(Target::Row(0)));
    let busy = l.rows[1].bounds;
    assert_eq!(l.hit(busy.right() - 20, busy.y + busy.h / 2), None);
}

#[test]
fn long_names_are_clipped_before_the_badge_and_the_button() {
    let mut r = row(
        &"Très long nom de dossier ".repeat(4),
        Some(RowAction::Open),
    );
    r.badge = Some("manuel".into());
    let l = Layout::new(&view(vec![r]), 96, &measure(96));
    let row = &l.rows[0];
    let badge = row.badge.unwrap_or_default();
    assert!(row.name.right() < badge.x);
    assert!(badge.right() <= row.action.unwrap_or_default().x);
}

#[test]
fn scale_doubles_everything_at_200_percent() {
    let v = view(vec![row("Dofus", Some(RowAction::Close))]);
    let one = Layout::new(&v, 96, &measure(96));
    let two = Layout::new(&v, 192, &measure(192));
    assert_eq!(two.width, one.width * 2);
    assert_eq!(two.height, one.height * 2);
    assert_eq!(
        two.rows[0].action.unwrap_or_default().w,
        one.rows[0].action.unwrap_or_default().w * 2
    );
}

#[test]
fn optional_parts_take_their_place() {
    let mut v = view(Vec::new());
    let bare = Layout::new(&v, 96, &measure(96));
    assert!(bare.empty.is_some());
    v.banner = Some("En pause".into());
    v.paused = true;
    v.pause_label = "Reprendre".into();
    v.profiles = Some(Profiles {
        label: "Profil : Jeu".into(),
        items: Vec::new(),
    });
    v.more = Some("3 autres dossiers".into());
    let full = Layout::new(&v, 96, &measure(96));
    assert!(full.height > bare.height);
    assert!(
        full.pause.w > bare.pause.w,
        "« Reprendre » est un bouton texte"
    );
    assert!(full.title.right() <= full.pause.x);
    let order: Vec<_> = full.targets().into_iter().map(|(t, _)| t).collect();
    assert_eq!(
        order,
        [
            Target::Pause,
            Target::Profiles,
            Target::OpenApp,
            Target::OpenApp
        ]
    );
}

#[test]
fn initials_fall_back_on_the_first_letter() {
    let glyph = |name: &str| {
        AppGlyph {
            name: name.into(),
            exe: None,
        }
        .initial()
    };
    assert_eq!(glyph("discord"), 'D');
    assert_eq!(glyph("  (Éditeur)"), 'É');
    assert_eq!(glyph("éditeur"), 'é', "hors ASCII, la casse est gardée");
    assert_eq!(glyph(""), '?');
}

#[test]
fn the_panel_sits_against_the_taskbar_near_the_icon() {
    let screen = Rect::new(0, 0, 1920, 1080);
    let anchor = Rect::new(1700, 1050, 24, 24);
    let size = (360, 400);
    // Barre en bas.
    assert_eq!(
        place(Rect::new(0, 0, 1920, 1032), screen, anchor, size, 12),
        (1364, 620)
    );
    // Icône près du bord droit : le panneau ne déborde pas.
    let edge = Rect::new(1900, 1050, 20, 20);
    assert_eq!(
        place(Rect::new(0, 0, 1920, 1032), screen, edge, size, 12).0,
        1920 - 360 - 12
    );
    // Barre en haut, à gauche, à droite.
    let top = Rect::new(1700, 4, 24, 24);
    assert_eq!(
        place(Rect::new(0, 48, 1920, 1032), screen, top, size, 12),
        (1364, 60)
    );
    let left = Rect::new(10, 900, 24, 24);
    assert_eq!(
        place(Rect::new(48, 0, 1872, 1080), screen, left, size, 12),
        (60, 524)
    );
    let right = Rect::new(1880, 900, 24, 24);
    assert_eq!(
        place(Rect::new(0, 0, 1872, 1080), screen, right, size, 12),
        (1500, 524)
    );
}
