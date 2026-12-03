# Contribuer

1. Partir d'une issue existante (ou en créer une avec le template).
2. Une branche, une PR qui remplit le template et référence l'issue (`Closes #n`).
3. CI verte obligatoire : format, lint strict, tests, budgets de performance.

## Commits
Format [Conventional Commits](https://www.conventionalcommits.org/fr/) en français, utilisé pour générer le changelog :
`feat(core): …`, `fix(ui): …`, `docs: …`, `perf: …`, `refactor: …`, `test: …`, `ci: …`, `chore: …`.
Portées : `core`, `platform`, `ui`, `tray`, `config`, `update`, `ci`.

## Principes
Sobriété, UX soignée, code bien factorisé : voir [`CLAUDE.md`](CLAUDE.md) et [`docs/`](docs/).
