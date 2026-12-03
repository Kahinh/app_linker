#!/usr/bin/env bash
# Stop : si du Rust a changé, clippy strict avant de rendre la main. Un échec est renvoyé à Claude.
input=$(cat)
# Évite la boucle : on ne relance pas après un premier blocage.
echo "$input" | grep -q '"stop_hook_active" *: *true' && exit 0
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
git status --porcelain -- '*.rs' 'Cargo.toml' '*/Cargo.toml' | grep -q . || exit 0
if ! out=$(cargo clippy --workspace --all-targets --quiet -- -D warnings 2>&1); then
  echo "clippy signale des problèmes à corriger :" >&2
  echo "$out" | tail -40 >&2
  exit 2
fi
exit 0
