"""Tests de tools/changelog.py : python3 -m unittest discover -s tools -p 'test_*.py'"""
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

import changelog as cl

LOG = """Merge pull request #124 from Kahinh/claude/branch
[V0.5] Configuration : instantanés par schéma et retour arrière (#36)
--
Merge pull request #126 from Kahinh/fix/12-tray
Correctif : icône du tray floue à 150 % (#12)
--
Merge pull request #123 from Kahinh/claude/branch
[V0.4] Clôture : statut et feuille de route (#32)
--
Merge branch 'main' into feature
--
"""


class Changelog(unittest.TestCase):
    def test_merges_give_pr_and_title(self):
        self.assertEqual(
            cl.parse_merges(LOG),
            [
                (124, "[V0.5] Configuration : instantanés par schéma et retour arrière (#36)"),
                (126, "Correctif : icône du tray floue à 150 % (#12)"),
                (123, "[V0.4] Clôture : statut et feuille de route (#32)"),
            ],
        )

    def test_section_sorts_fixes_and_skips_roadmap_bookkeeping(self):
        section = cl.render_section("0.5.0", "2026-12-04", cl.parse_merges(LOG))
        self.assertEqual(
            section,
            "## [0.5.0] — 2026-12-04\n\n"
            "### Ajouté\n- Configuration : instantanés par schéma et retour arrière (#124)\n\n"
            "### Corrigé\n- Correctif : icône du tray floue à 150 % (#126)\n",
        )
        self.assertIn("Aucune modification visible.", cl.render_section("0.5.1", "d", []))

    def test_sections_are_added_on_top_and_read_back(self):
        first = cl.insert_section(cl.HEADER, cl.render_section("0.5.0", "d", [(1, "Un")]))
        both = cl.insert_section(first, cl.render_section("0.6.0", "d", [(2, "Deux")]))
        self.assertTrue(both.startswith(cl.HEADER))
        self.assertLess(both.index("[0.6.0]"), both.index("[0.5.0]"))
        self.assertEqual(cl.extract_section(both, "0.5.0"), "### Ajouté\n- Un (#1)\n")
        self.assertEqual(cl.extract_section(both, "0.6.0"), "### Ajouté\n- Deux (#2)\n")
        self.assertIsNone(cl.extract_section(both, "0.7.0"))
        with self.assertRaises(ValueError):
            cl.insert_section(both, cl.render_section("0.6.0", "d", []))

    def test_versions_are_bumped_in_place(self):
        toml = '[workspace.package]\nversion = "0.1.0"\n\n[dependencies]\nserde = { version = "1" }\n'
        pattern = re.compile(r'(?m)^(version = ")([^"]+)(")')
        text, old = cl.bump(toml, pattern, "0.5.0")
        self.assertEqual(old, "0.1.0")
        self.assertIn('version = "0.5.0"', text)
        self.assertIn('serde = { version = "1" }', text)
        self.assertTrue(cl.is_newer("0.5.0", "0.4.9"))
        self.assertTrue(cl.is_newer("1.0.0", "0.10.0"))
        self.assertFalse(cl.is_newer("0.5.0", "0.5.0"))
        self.assertTrue(cl.is_newer("1.0.0-rc.2", "1.0.0-rc.1"))
        self.assertTrue(cl.is_newer("1.0.0-rc.10", "1.0.0-rc.2"))
        self.assertTrue(cl.is_newer("1.0.0", "1.0.0-rc.2"))
        self.assertFalse(cl.is_newer("1.0.0-rc.1", "1.0.0"))
        self.assertFalse(cl.is_newer("1.0.0-rc.1", "1.0.0-rc.1"))

    def test_conventional_prefixes_are_dropped(self):
        self.assertEqual(cl.clean_title("docs: clôture de V0.1"), "Clôture de V0.1")
        self.assertEqual(cl.clean_title("fix(tray): icône floue (#3)"), "Icône floue")
        self.assertNotIn("Clôture", cl.render_section("0.2.0", "d", [(89, "docs: clôture de V0.1")]))
        self.assertIn("### Corrigé\n- Icône floue (#5)", cl.render_section("0.2.1", "d", [(5, "fix(tray): icône floue")]))

    def test_semver_tags(self):
        for ok in ["0.5.0", "1.10.3", "1.0.0-beta.1"]:
            self.assertTrue(cl.SEMVER.match(ok), ok)
        for bad in ["nightly", "0.5", "01.2.3", "v0.5.0"]:
            self.assertFalse(cl.SEMVER.match(bad), bad)

    def test_notes_file_is_utf8_whatever_the_locale(self):
        # Le runner Windows sort en cp1252 : les notes de la 1.0.0 affichaient � à chaque accent.
        version = "1.0.0"
        expected = cl.extract_section(cl.CHANGELOG.read_text(encoding="utf-8"), version)
        self.assertRegex(expected, "[éèàô]")
        env = {**os.environ, "PYTHONIOENCODING": "cp1252", "PYTHONUTF8": "0", "LC_ALL": "C"}
        with tempfile.TemporaryDirectory() as tmp:
            out = pathlib.Path(tmp, "notes.md")
            subprocess.run([sys.executable, cl.__file__, "notes", version, str(out)], check=True, env=env)
            self.assertEqual(out.read_bytes().decode("utf-8"), expected)


if __name__ == "__main__":
    unittest.main()
