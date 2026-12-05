# Contribuer

1. Partir d'une issue existante (ou en créer une avec le template).
2. Une branche, une PR qui remplit le template et référence l'issue (`Closes #n`).
3. CI verte obligatoire : format, lint strict, tests, budgets de performance.

## Branche `main` protégée
Aucun push direct, administrateurs compris : tout passe par une PR, fusionnée seulement quand les six jobs de `ci.yml` sont verts et la branche à jour avec `main`. Historique linéaire : fusion par **squash** (le titre de la PR devient le message du commit, au format ci-dessous). Les branches de travail se resynchronisent en fusionnant `main`, sans réécriture.

## Commits
Format [Conventional Commits](https://www.conventionalcommits.org/fr/) en français, utilisé pour générer le changelog :
`feat(core): …`, `fix(ui): …`, `docs: …`, `perf: …`, `refactor: …`, `test: …`, `ci: …`, `chore: …`.
Portées : `core`, `platform`, `ui`, `tray`, `config`, `update`, `ci`.

## Principes
Sobriété, UX soignée, code bien factorisé : voir [`CLAUDE.md`](CLAUDE.md) et [`docs/`](docs/).

## Garde-fous de la CI

| Contrôle | Seuil | Où |
|---|---|---|
| Toolchain | Rust épinglé (même compilateur et même clippy partout), relevé dans une PR dédiée | `rust-toolchain.toml` |
| Formatage, lint | `cargo fmt`, `clippy -D warnings` (Linux et cible Windows) | `Cargo.toml` `[workspace.lints]` |
| Complexité | complexité cognitive ≤ 15, fonction ≤ 60 lignes, ≤ 5 arguments | `clippy.toml` |
| Duplication | ≤ 2 % de code dupliqué (blocs de 60 jetons) | `.jscpd.json` |
| Dépendances | licences permissives, aucune version en double, crates.io uniquement, aucune version retirée ; tout ajout listé dans le résumé de la PR | `deny.toml` |
| Taille | `applinker.exe` ≤ 640 Ko (profil release : `opt-level = "z"`, LTO, `codegen-units = 1`, `panic = "abort"`, strip) | `SIZE_BUDGET_KB` dans `ci.yml` |
| Robustesse (Windows) | scénarios bout en bout avec le vrai résident et une app factice au mauvais comportement (`crates/platform/examples/fakeapp.rs`) : app qui refuse de fermer (laissée ouverte, ou arrêtée après le délai si l'arrêt forcé est permis), plantage d'une app liée (ni relancée ni « fermée »), démarrage lent, exécutable supprimé (échec unique signalé) ; écriture de configuration impossible ou interrompue (fichier enregistré intact) | `crates/daemon/src/e2e_tests.rs`, `crates/config/tests/store.rs` |
| Repos (indicatif) | RAM privée < 20 Mo, CPU moyen < 0,1 % sur 60 s, avertissement si dépassé | `tools/measure-idle.ps1` |
| Mini-menu (banc) | 200 ouvertures et fermetures du vrai mini-menu : aucune anomalie, aucune fuite (≤ +2 objets GDI ou USER, ≤ +20 handles, ≤ +512 Ko), CPU nul une fois fermé (bloquant) ; délai d'affichage et temps processeur par ouverture relevés | `tools/bench-flyout.ps1`, `bench.yml` (à la main ou PR qui touche le banc) |
| Interface ouverte/fermée | fenêtre affichée < 500 ms à chaud (avertissement), processus terminé et aucun WebView2 résiduel à la fermeture (bloquant) ; RAM fenêtre ouverte relevée | `tools/measure-ui.ps1` |
| Interface | `npm audit --omit=dev` (aucune vulnérabilité élevée dans ce qui est livré), `svelte-check` sans avertissement, tests (`node --test`), build Vite ; tokens CSS régénérés depuis `docs/design/tokens.json` ; `clippy -D warnings` et build release de `applinker-ui.exe` sous Windows ; licences de l'arbre Tauri (`ui/src-tauri/deny.toml`, doublons signalés sans bloquer) | `ci.yml` › jobs `ui`, `ui-windows` |
| Installateur | empaquetage Velopack (`vpk` épinglé), puis installation et désinstallation **réelles** sur le runner : binaires, raccourci, entrée « Applications installées » (HKCU, sans admin), démarrage avec Windows posé puis retiré, données conservées ou supprimées selon le choix (bloquant) ; tailles relevées | `tools/package.ps1`, `tools/test-install.ps1`, `ci.yml` › job `installer` |
| Release | préversion nightly et release construites sans cache ; sur une PR qui touche la chaîne de release : build propre sans cache, budgets, empaquetage et installation réelle, à blanc ; sur un tag `vX.Y.Z` : cohérence tag / versions / `CHANGELOG.md` puis publication (skill `release-update`) | `release.yml`, `tools/changelog.py` (testé) |
| Actions | épinglées par SHA, mises à jour par Dependabot | `.github/workflows/` |

Relever un seuil se justifie dans la PR, chiffres à l'appui.
