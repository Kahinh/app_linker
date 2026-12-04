# Feuille de route

Epic : [#1](https://github.com/Kahinh/app_linker/issues/1). Chaque version = une milestone + une issue de suivi ; chaque tâche = une sous-issue.

| Version | Suivi | Objectif | Tâches |
|---|---|---|---|
| **V0** — Cadrage ✅ | #8 | Figer le modèle métier et choisir la stack par la mesure | #2 spec dossiers/modes · #3 surveillance des processus · #4 benchmark stacks · #5 mise à jour & packaging · #6 direction artistique · #7 ADR · #50 compatibilité des apps réelles · #51 modèle de menace · #52 glossaire & nommage · #53 licence & règles du dépôt |
| **V0.1** — Squelette ✅ | #14 | App silencieuse au démarrage de Windows, dans le tray | #9 projet & CI · #10 tray & instance unique · #11 ConfigStore · #12 autostart · #13 logs · #49 garde-fous qualité/perf · #54 préversions (dogfooding) · #55 outillage Claude |
| **V0.2** — Mode Principal ✅ | #19 | Une app principale lance et ferme ses secondaires | #15 ProcessMonitor · #16 ProcessController · #17 RuleEngine mode 2 · #18 tests · #56 launchers & détection distincte |
| **V0.3** — Dossiers & Mode Groupe ✅ | #24 | Modèle complet : dossiers multiples, apps partagées | #20 dossiers N-N · #21 mode 1 · #22 refcount & cascade · #23 suspension · #57 options de lancement · #58 actions manuelles · #67 options de fermeture |
| **V0.4** — Interface ✅ | #32 | Configuration complète dans une UI moderne | #25 design system · #26 écran dossiers · #27 gestion apps · #28 paramètres · #29 cycle de vie UI · #30 tray & notifs · #31 a11y & i18n · #59 premier lancement · #60 menu tray enrichi · #61 activité & diagnostic · #62 DPI & multi-écrans · #63 interactions · #68 sélecteur d'apps installées |
| **V0.5** — Mise à jour & distribution ✅ | #37 | Installer une fois, mises à jour automatiques | #33 pipeline release · #34 installateur · #35 mise à jour automatique ([ADR 0002](adr/0002-mise-a-jour.md)) · #36 migrations & rollback |
| **V0.6** — Performance ✅ | #41 | Prouver la sobriété et la robustesse | #38 benchmark · #39 optimisations · #40 E2E · #64 diagnostic exportable |
| **V1.0** — Stable | #45 | Première release publique | #42 critères d'acceptation · #43 documentation ✅ · #44 publication *(en attente)* · audit #128 : #138–#143 ✅, #144 endurance ✅ |
| **Future** | #48 | Liens web et évolutions post-V1 | #46 liens : modèle ✅ · #47 liens : UI ✅ · ~~#65 import/export~~ (abandonnée) · #66 déclenchement avancé ✅ · #69 placement des fenêtres ✅ · #160 premier plan ✅ · #159 profils ✅ · #117 détection du processus ✅ |

## Logique d'enchaînement
1. **Spécifier avant de coder** : le modèle dossiers/modes et la stack sont tranchés en V0.
2. **Moteur avant interface** : V0.2–V0.3 sont testés avec une config JSON éditée à la main ; l'UI (V0.4) s'appuie sur un moteur stable.
3. **Mise à jour étudiée tôt, livrée tard** : le mécanisme conditionne le packaging (V0), il est livré en V0.5.
4. **La sobriété est contrôlée dès V0.1** (#49) puis prouvée en V0.6.
5. **Usage réel dès V0.1** : préversions portables (#54) pour valider moteur et conso au quotidien, bien avant l'installateur.
6. **Les apps réelles d'abord** : launchers, apps du tray, Store (#50) sont spécifiés en V0 et gérés dès V0.2 (#56).
