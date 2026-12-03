#!/usr/bin/env bash
# PostToolUse (Edit|Write) : formate le fichier Rust qui vient d'être modifié. Rapide, sans compilation.
file=$(grep -o '"file_path" *: *"[^"]*"' | head -1 | sed 's/.*: *"\(.*\)"/\1/')
case "$file" in
  *.rs) [ -f "$file" ] && rustfmt --edition 2024 "$file" 2>/dev/null ;;
esac
exit 0
