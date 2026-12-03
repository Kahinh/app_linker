# Codegraph — carte des modules

Maintenu via le skill `codegraph`. Toute PR qui ajoute un module ou une dépendance inter-module met ce fichier à jour.

## Graphe cible

```mermaid
graph TD
  app --> domain
  app --> config
  app --> tray
  app --> ui
  app --> updater
  app --> logging
  app --> platform
  platform --> domain
  config --> domain
  ui -. commandes/événements .-> app
  tray -. commandes .-> app
  updater --> logging
  platform --> logging
  config --> logging

  subgraph platform
    process_monitor
    process_controller
    autostart
    power
  end
```

## Dépendances autorisées

| Module ↓ peut dépendre de → | domain | config | platform | logging | updater | tray | ui | app |
|---|---|---|---|---|---|---|---|---|
| **domain** | — | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| **config** | ✅ (types) | — | ❌ | ✅ | ❌ | ❌ | ❌ | ❌ |
| **platform** | ✅ (types, commandes) | ❌ | — | ✅ | ❌ | ❌ | ❌ | ❌ |
| **updater** | ❌ | ❌ | ❌ | ✅ | — | ❌ | ❌ | ❌ |
| **tray** / **ui** | ✅ (types en lecture) | ❌ | ❌ | ✅ | ❌ | — | — | via API de commandes |
| **app** | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | — |

Règles : `domain` est pur ; aucun cycle ; l'UI ne touche jamais `platform` directement.

## Graphe réel

_Aucun code pour l'instant. Sera généré (`cargo modules dependencies --no-externs`, `madge`) à partir de V0.1._
