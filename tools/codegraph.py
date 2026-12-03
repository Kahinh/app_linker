#!/usr/bin/env python3
"""Graphe réel des crates (#55) : génère la table de docs/codegraph.md et refuse les dépendances interdites.

    python3 tools/codegraph.py           # met à jour docs/codegraph.md
    python3 tools/codegraph.py --check   # CI : échoue si arête interdite ou table périmée
"""
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DOC = ROOT / "docs" / "codegraph.md"
START, END = "<!-- codegraph:start -->", "<!-- codegraph:end -->"

# Miroir du tableau « Dépendances autorisées » de docs/codegraph.md.
ALLOWED = {
    "core": set(),
    "config": {"core", "log"},
    "ipc": {"core"},
    "log": set(),
    "platform": {"core", "log"},
    "daemon": {"core", "config", "ipc", "log", "platform"},
}
ORDER = list(ALLOWED)


def short(name: str) -> str:
    return "daemon" if name == "applinker" else name.removeprefix("applinker-")


def crates() -> dict:
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"],
        cwd=ROOT, check=True, capture_output=True, text=True,
    ).stdout)
    members = {p["name"] for p in meta["packages"]}
    graph = {}
    for pkg in meta["packages"]:
        internal, external = set(), set()
        for dep in pkg["dependencies"]:
            if dep["kind"] is not None:  # dev et build exclues
                continue
            if dep["name"] in members:
                internal.add(short(dep["name"]))
            else:
                only = " (Windows uniquement)" if dep.get("target") == "cfg(windows)" else ""
                external.add(dep["name"] + only)
        graph[short(pkg["name"])] = (internal, external)
    return graph


def table(graph: dict) -> str:
    rows = ["| Crate | Dépend de (workspace) | Dépendances externes |", "|---|---|---|"]
    for name in sorted(graph, key=lambda n: ORDER.index(n) if n in ORDER else len(ORDER)):
        internal, external = graph[name]
        label = "daemon (`applinker`)" if name == "daemon" else name
        fmt = lambda s, order=None: ", ".join(sorted(s, key=order)) or "—"
        rows.append(f"| {label} | {fmt(internal, ORDER.index)} | {fmt(external)} |")
    return "\n".join(rows)


def forbidden(graph: dict) -> list:
    errors = []
    for name, (internal, _) in graph.items():
        if name not in ALLOWED:
            errors.append(f"crate inconnu « {name} » : l'ajouter à ALLOWED et à docs/codegraph.md")
            continue
        errors += [f"dépendance interdite : {name} → {dep}" for dep in sorted(internal - ALLOWED[name])]
    return errors


def main() -> int:
    graph = crates()
    errors = forbidden(graph)
    doc = DOC.read_text(encoding="utf-8")
    head, rest = doc.split(START, 1)
    _, tail = rest.split(END, 1)
    updated = f"{head}{START}\n{table(graph)}\n{END}{tail}"
    if "--check" in sys.argv:
        if updated != doc:
            errors.append("docs/codegraph.md est périmé : lancer python3 tools/codegraph.py")
    elif updated != doc:
        DOC.write_text(updated, encoding="utf-8")
    for e in errors:
        print(f"::error::{e}")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
