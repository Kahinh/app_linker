# Codegraph — carte des modules

Maintenu via le skill `codegraph`. Toute PR qui ajoute un crate, un module racine ou une dépendance inter-crates met ce fichier à jour. Architecture : [ADR 0001](adr/0001-architecture.md).

## Graphe cible

```mermaid
graph TD
  daemon[applinker<br/>résident] --> core
  daemon --> config
  daemon --> ipc
  daemon --> log
  daemon --> platform
  platform --> core
  platform --> log
  config --> core
  ipc --> core
  ui[applinker-ui<br/>Tauri] --> ipc
  ui -. pipe nommé .-> daemon
```

## Dépendances autorisées (crates)

| Crate ↓ peut dépendre de → | core | config | ipc | log | platform | daemon |
|---|---|---|---|---|---|---|
| **core** | — | ❌ | ❌ | ❌ | ❌ | ❌ |
| **config** | ✅ | — | ❌ | ✅ | ❌ | ❌ |
| **ipc** | ✅ (types) | ❌ | — | ❌ | ❌ | ❌ |
| **log** | ❌ | ❌ | ❌ | — | ❌ | ❌ |
| **platform** | ✅ | ❌ | ❌ | ✅ | — | ❌ |
| **daemon** | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| **ui** (Tauri) | via `ipc` | ❌ | ✅ | ❌ | ❌ | ❌ |

Règles : `core` est pur (aucune I/O, seule dépendance externe : `serde`) ; aucun cycle ; seul `daemon` connaît tout le monde ; l'UI ne parle au résident que par `ipc`.

## Graphe réel

_Généré à partir de V0.1 (`cargo tree --workspace --depth 1 -e normal`)._
