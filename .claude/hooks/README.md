# Hooks Claude Code

Scripts prêts à l'emploi ; leur activation reste un choix du mainteneur (ils s'exécutent sur sa machine).

| Script | Événement | Effet |
|---|---|---|
| `format.sh` | `PostToolUse` sur `Edit`, `Write`, `MultiEdit` | `rustfmt` du fichier `.rs` modifié (sans compilation, quasi instantané). |
| `lint.sh` | `Stop` | Si du Rust ou un `Cargo.toml` a changé : `cargo clippy -D warnings` ; en cas d'échec, les erreurs sont renvoyées à Claude (une seule fois par tour). |

Activation : ajouter à `.claude/settings.json` (partagé) ou `.claude/settings.local.json` (personnel) :

```json
"hooks": {
  "PostToolUse": [
    { "matcher": "Edit|Write|MultiEdit",
      "hooks": [{ "type": "command", "command": "\"$CLAUDE_PROJECT_DIR\"/.claude/hooks/format.sh" }] }
  ],
  "Stop": [
    { "hooks": [{ "type": "command", "command": "\"$CLAUDE_PROJECT_DIR\"/.claude/hooks/lint.sh", "timeout": 300 }] }
  ]
}
```

Sous Windows, les hooks s'exécutent avec Git Bash ; `rustfmt` et `cargo` doivent être dans le `PATH`.
