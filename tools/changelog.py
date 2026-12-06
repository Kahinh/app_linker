#!/usr/bin/env python3
"""Versions et journal des modifications (#33), source unique pour la release.

    python3 tools/changelog.py prepare 0.5.0   # aligne les versions, ajoute la section au CHANGELOG
    python3 tools/changelog.py notes 0.5.0 [fichier]   # notes de version (corps de la GitHub Release)
    python3 tools/changelog.py check 0.5.0     # CI de release : tag, versions et section cohérents

La section est tirée des PR fusionnées depuis le dernier tag `vX.Y.Z` (titre = entrée), puis relue
et corrigée à la main dans la PR de préparation : le texte publié est celui du fichier.
"""
import datetime
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
CHANGELOG = ROOT / "CHANGELOG.md"
HEADER = """# Journal des modifications

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) ; versions [SemVer](https://semver.org/lang/fr/).
"""
SEMVER = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?$")
FIX = re.compile(r"^(correctif|corrige|corriger|fix)\b", re.IGNORECASE)
# Tenue de la feuille de route, sans effet pour l'utilisateur.
SKIP = re.compile(r"^(clôture|démarrage)\b", re.IGNORECASE)


def version_fields():
    """Fichiers portant la version, et l'expression de la ligne qui la porte."""
    return {
        ROOT / "Cargo.toml": re.compile(r'(?m)^(version = ")([^"]+)(")'),
        ROOT / "ui" / "src-tauri" / "Cargo.toml": re.compile(r'(?m)^(version = ")([^"]+)(")'),
        ROOT / "ui" / "src-tauri" / "tauri.conf.json": re.compile(r'(?m)^(  "version": ")([^"]+)(")'),
        ROOT / "ui" / "package.json": re.compile(r'(?m)^(  "version": ")([^"]+)(")'),
    }


def parse_merges(log):
    """(numéro de PR, titre) de chaque fusion d'un `git log --format=%s%n%b%n--` ."""
    entries = []
    for block in log.split("\n--\n"):
        lines = [line.strip() for line in block.strip().splitlines() if line.strip()]
        if not lines:
            continue
        merged = re.match(r"^Merge pull request #(\d+)", lines[0])
        if merged and len(lines) > 1:
            entries.append((int(merged.group(1)), lines[1]))
    return entries


def clean_title(title):
    """Titre lisible : sans le préfixe de version de la feuille de route ni l'issue en fin."""
    title = re.sub(r"^\[V[\d.]+\]\s*", "", title)
    title = re.sub(r"^(docs|chore|ci|feat|fix)(\([^)]*\))?\s*:\s*", "", title, flags=re.IGNORECASE)
    title = title[:1].upper() + title[1:]
    return re.sub(r"\s*\(#\d+\)$", "", title).strip()


def render_section(version, date, merges):
    added, fixed = [], []
    for number, title in merges:
        text = clean_title(title)
        if SKIP.match(text):
            continue
        is_fix = FIX.match(text) or FIX.match(re.sub(r"^\[V[\d.]+\]\s*", "", title))
        (fixed if is_fix else added).append(f"- {text} (#{number})")
    parts = [f"## [{version}] — {date}"]
    if added:
        parts += ["", "### Ajouté", *added]
    if fixed:
        parts += ["", "### Corrigé", *fixed]
    if not (added or fixed):
        parts += ["", "Aucune modification visible."]
    return "\n".join(parts) + "\n"


def insert_section(changelog, section):
    """Nouvelle section en tête (sous l'en-tête) ; une section de même version est refusée."""
    version = re.match(r"## \[([^\]]+)\]", section).group(1)
    if extract_section(changelog, version) is not None:
        raise ValueError(f"la version {version} figure déjà dans le journal")
    body = changelog[len(HEADER):] if changelog.startswith(HEADER) else changelog
    return HEADER + "\n" + section + ("\n" + body.lstrip("\n") if body.strip() else "")


def extract_section(changelog, version):
    """Contenu de la section d'une version, sans son titre ; None si absente."""
    match = re.search(rf"(?ms)^## \[{re.escape(version)}\][^\n]*\n(.*?)(?=^## \[|\Z)", changelog)
    return match.group(1).strip() + "\n" if match else None


def bump(text, pattern, version):
    """Remplace la première version portée par `pattern` ; (texte, ancienne version)."""
    match = pattern.search(text)
    if not match:
        raise ValueError("version introuvable")
    return text[: match.start(2)] + version + text[match.end(2):], match.group(2)


def precedence(version):
    """Ordre SemVer : une préversion (`1.0.0-rc.2`) précède sa version finale (`1.0.0`)."""
    core, _, pre = version.split("+")[0].partition("-")
    numbers = tuple(int(x) for x in core.split("."))
    if not pre:
        return numbers, (1,)
    # Identifiants numériques avant les alphanumériques, comparés entre eux comme nombres.
    fields = tuple((0, int(f), "") if f.isdigit() else (1, 0, f) for f in pre.split("."))
    return numbers, (0, fields)


def is_newer(new, old):
    return precedence(new) > precedence(old)


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def merges_since_last_tag():
    tags = [t for t in git("tag", "--list", "v*", "--sort=-v:refname").split() if SEMVER.match(t[1:])]
    revision = f"{tags[0]}..HEAD" if tags else "HEAD"
    return parse_merges(git("log", "--first-parent", "--merges", "--reverse", "--format=%s%n%b%n--", revision))


def prepare(version):
    for path, pattern in version_fields().items():
        text, old = bump(path.read_text(encoding="utf-8"), pattern, version)
        if not is_newer(version, old):
            raise SystemExit(f"{version} n'est pas plus récente que {old} ({path.relative_to(ROOT)})")
        path.write_text(text, encoding="utf-8")
    for manifest in (ROOT, ROOT / "ui" / "src-tauri"):
        subprocess.run(["cargo", "update", "--workspace", "--offline", "--quiet"], cwd=manifest, check=True)
    subprocess.run(["npm", "install", "--package-lock-only", "--ignore-scripts", "--no-audit", "--no-fund", "--silent"],
                   cwd=ROOT / "ui", check=True)
    section = render_section(version, datetime.date.today().isoformat(), merges_since_last_tag())
    current = CHANGELOG.read_text(encoding="utf-8") if CHANGELOG.exists() else HEADER
    CHANGELOG.write_text(insert_section(current, section), encoding="utf-8")
    print(f"Version {version} préparée : relisez CHANGELOG.md, puis PR « Version {version} » et tag v{version} après fusion.")


def check(version):
    problems = [] if SEMVER.match(version) else [f"« {version} » n'est pas une version SemVer"]
    for path, pattern in version_fields().items():
        match = pattern.search(path.read_text(encoding="utf-8"))
        found = match.group(2) if match else "absente"
        if found != version:
            problems.append(f"{path.relative_to(ROOT)} : version {found}, tag {version}")
    if extract_section(CHANGELOG.read_text(encoding="utf-8") if CHANGELOG.exists() else "", version) is None:
        problems.append(f"CHANGELOG.md : aucune section [{version}]")
    for problem in problems:
        print(f"::error::{problem}")
    return not problems


def write_notes(notes, path):
    # Écrire le fichier nous-mêmes : sous Windows, une redirection de `print` sort en cp1252
    # et `gh release create` affiche alors � à la place de chaque accent.
    if path is None:
        sys.stdout.reconfigure(encoding="utf-8")
        print(notes, end="")
    else:
        pathlib.Path(path).write_text(notes, encoding="utf-8", newline="\n")


def main(argv):
    if len(argv) < 3 or argv[1] not in {"prepare", "notes", "check"} or len(argv) > (4 if argv[1] == "notes" else 3):
        raise SystemExit(__doc__)
    command, version = argv[1], argv[2].removeprefix("v")
    if command == "prepare":
        prepare(version)
    elif command == "notes":
        notes = extract_section(CHANGELOG.read_text(encoding="utf-8"), version)
        if notes is None:
            raise SystemExit(f"CHANGELOG.md : aucune section [{version}]")
        write_notes(notes, argv[3] if len(argv) == 4 else None)
    elif not check(version):
        raise SystemExit(1)


if __name__ == "__main__":
    main(sys.argv)
