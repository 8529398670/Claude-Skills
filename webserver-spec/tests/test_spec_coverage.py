"""The spec names everything the templates expose.

Coverage only, not correctness: each route in config/api.json, each key in
config/defaults.yaml, each top-level group in config/language.yaml and each
tool in config/mcp.json, in any template, has to be named in the spec
section that owns it. Standard library only, so it runs anywhere:

    cd ~/.claude/skills/webserver-spec && python3 -B -m unittest discover -s tests
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
import unittest
from pathlib import Path

SKILLS = Path(__file__).resolve().parent.parent.parent
SPEC = SKILLS / "webserver-spec" / "spec"
TEMPLATES = {
    "go": SKILLS / "go-webserver" / "assets" / "template",
    "python": SKILLS / "python-webserver" / "assets" / "template",
    "rust": SKILLS / "rust-webserver" / "assets" / "template",
}
# static/ and config/language.yaml, which both scaffolds copy in after the template.
FRONTEND = SKILLS / "webserver-frontend" / "template"
HTTP_METHODS = {"get", "post", "put", "patch", "delete", "head", "options"}


def section(name: str) -> str:
    path = SPEC / name
    return path.read_text(encoding="utf-8") if path.exists() else ""


def routes(template: Path) -> set[str]:
    document = json.loads((template / "config" / "api.json").read_text(encoding="utf-8"))
    found = set()
    for path, operations in document.get("paths", {}).items():
        for method in operations:
            if method in HTTP_METHODS:
                found.add(f"{method.upper()} {path}")
    return found


def tools(template: Path) -> set[str]:
    path = template / "config" / "mcp.json"
    if path.exists() is False:
        return set()
    document = json.loads(path.read_text(encoding="utf-8"))
    return {tool["name"] for tool in document.get("tools", [])}


KEY_LINE = re.compile(r"^(?P<indent> *)(?P<key>[A-Za-z_][A-Za-z0-9_]*):(?P<rest>.*)$")


def leaf_keys(template: Path) -> set[str]:
    """Dotted paths of every leaf key in defaults.yaml.

    A small indentation reader rather than a YAML library: the file is plain
    nested mappings, and this keeps the check free of dependencies. A key whose
    value is a list or a block counts as a leaf.
    """
    stack: list[tuple[int, str]] = []
    found: set[str] = set()
    lines = (template / "config" / "defaults.yaml").read_text(encoding="utf-8").splitlines()
    for line in lines:
        stripped = line.strip()
        if stripped == "" or stripped.startswith("#") or stripped.startswith("- "):
            continue
        match = KEY_LINE.match(line)
        if match is None:
            continue
        indent = len(match["indent"])
        while stack and stack[-1][0] >= indent:
            stack.pop()
        dotted = ".".join([name for _, name in stack] + [match["key"]])
        value = match["rest"].split(" #", 1)[0].strip()
        if value == "" or value.startswith("#"):
            stack.append((indent, match["key"]))
            found.add(dotted)
        else:
            found.add(dotted)
    # A key that turned out to have children is a mapping, not a leaf.
    parents = {key.rsplit(".", 1)[0] for key in found if "." in key}
    return {key for key in found if key not in parents}


def language_groups(template: Path) -> set[str]:
    """The template's own language.yaml if it has one, else the shared one."""
    own = template / "config" / "language.yaml"
    text = (own if own.exists() else FRONTEND / "config" / "language.yaml").read_text(encoding="utf-8")
    return set(re.findall(r"^([A-Za-z_][A-Za-z0-9_]*):", text, re.MULTILINE))


def missing(names: set[str], text: str, pattern) -> list[str]:
    return sorted(name for name in names if re.search(pattern(name), text) is None)


class SpecCoverage(unittest.TestCase):
    def check(self, what: str, file: str, collect, pattern) -> None:
        text = section(file)
        self.assertNotEqual(text, "", f"spec/{file} is missing")
        for flavour, template in TEMPLATES.items():
            gaps = missing(collect(template), text, pattern)
            with self.subTest(template=flavour):
                self.assertEqual(gaps, [], f"{what} in the {flavour} template not named in spec/{file}")

    def test_routes(self) -> None:
        self.check("routes", "05-http.md", routes, lambda name: re.escape(name) + r"(?![\w/{])")

    def test_mcp_tools(self) -> None:
        self.check("MCP tools", "04-api-keys-mcp.md", tools, lambda name: r"\b" + re.escape(name) + r"\b")

    def test_config_keys(self) -> None:
        self.check("config keys", "09-config.md", leaf_keys, lambda name: r"`" + re.escape(name) + r"`")

    def test_language_groups(self) -> None:
        self.check("language.yaml groups", "10-frontend.md", language_groups,
                   lambda name: r"`" + re.escape(name) + r"[`.]")


SUPPORT_TESTS = {"fixture_test.go", "helpers_test.go"}


def table_rows() -> list[tuple[str, str]]:
    """(Go cell, Python cell) of each row in the conformance test-suite table."""
    text = section("13-conformance.md")
    start = text.index("## What each test suite proves")
    end = text.index("## Porting checklist")
    rows = []
    for line in text[start:end].splitlines():
        cells = [cell.strip() for cell in line.split("|")]
        if len(cells) >= 6 and cells[1] not in ("Area", "") and set(cells[1]) != {"-"}:
            rows.append((cells[2], cells[3]))
    return rows


class SuiteTable(unittest.TestCase):
    """spec/13-conformance.md names each test file, and each name is real."""

    def go_named(self) -> tuple[set[Path], set[str]]:
        root = TEMPLATES["go"] / "server"
        files, globs = set(), set()
        for go, _ in table_rows():
            folder = ""
            for name in re.findall(r"`([^`]+_test\.go)`", go):
                if "/" in name:
                    folder = name.rsplit("/", 1)[0]
                else:
                    name = f"{folder}/{name}"
                if "*" in name:
                    globs.add(name)
                else:
                    files.add(root / name)
        return files, globs

    def test_go_files_exist(self) -> None:
        files, _ = self.go_named()
        gone = sorted(str(path.relative_to(TEMPLATES["go"])) for path in files if path.exists() is False)
        self.assertEqual(gone, [], "Go test files named in spec/13-conformance.md that do not exist")

    def test_every_go_test_is_named(self) -> None:
        root = TEMPLATES["go"] / "server"
        files, globs = self.go_named()
        covered = set(files)
        for pattern in globs:
            covered.update(root.glob(pattern))
        unnamed = sorted(
            str(path.relative_to(root)) for path in root.rglob("*_test.go")
            if path not in covered and path.name not in SUPPORT_TESTS
        )
        self.assertEqual(unnamed, [], "Go test files not named in spec/13-conformance.md")

    def test_python_files_exist_and_are_named(self) -> None:
        root = TEMPLATES["python"] / "app" / "tests"
        named = {name for _, py in table_rows() for name in re.findall(r"`(test_[a-z0-9_]+\.py)`", py)}
        gone = sorted(name for name in named if (root / name).exists() is False)
        unnamed = sorted(path.name for path in root.glob("test_*.py") if path.name not in named)
        self.assertEqual(gone, [], "Python test files named in spec/13-conformance.md that do not exist")
        self.assertEqual(unnamed, [], "Python test files not named in spec/13-conformance.md")


SKILL_NAMES = ("go-webserver", "python-webserver", "rust-webserver")
RULE_DEFINED = re.compile(r"\*\*([A-Z]{2,6})-(\d+)\*\*")
RULE_NAMED = re.compile(r"\b([A-Z]{2,6})-(\d+)\b")
SPEC_PATH = re.compile(r"webserver-spec/[\w./-]+\.md")


def skill_docs() -> list[Path]:
    """SKILL.md and references/*.md of every webserver skill."""
    found = []
    for name in SKILL_NAMES:
        found.append(SKILLS / name / "SKILL.md")
        found.extend(sorted((SKILLS / name / "references").glob("*.md")))
    return found


def defined_rules() -> set[str]:
    rules = set()
    for path in SPEC.glob("*.md"):
        rules.update(f"{prefix}-{number}" for prefix, number in RULE_DEFINED.findall(path.read_text(encoding="utf-8")))
    return rules


RULE_BULLET = re.compile(r"^\s*- \*\*([A-Z]{2,6}-\d+)\*\*", re.MULTILINE)


class RuleIds(unittest.TestCase):
    """Each rule ID is defined once, so a pointer to it names one rule."""

    def test_rule_ids_are_unique(self) -> None:
        seen: dict[str, list[str]] = {}
        for path in sorted(SPEC.glob("*.md")):
            text = path.read_text(encoding="utf-8")
            for match in RULE_BULLET.finditer(text):
                line = text.count("\n", 0, match.start()) + 1
                seen.setdefault(match.group(1), []).append(f"{path.name}:{line}")
        duplicates = {rule: places for rule, places in seen.items() if len(places) > 1}
        self.assertEqual(duplicates, {}, "rule IDs defined more than once")


class SkillDocs(unittest.TestCase):
    """The skills point at the spec instead of repeating it; the pointers hold."""

    def test_named_rules_exist(self) -> None:
        rules = defined_rules()
        prefixes = {rule.split("-")[0] for rule in rules}
        for path in skill_docs():
            text = path.read_text(encoding="utf-8")
            unknown = sorted({
                f"{prefix}-{number}" for prefix, number in RULE_NAMED.findall(text)
                if prefix in prefixes and f"{prefix}-{number}" not in rules
            })
            with self.subTest(file=str(path.relative_to(SKILLS))):
                self.assertEqual(unknown, [], "rule IDs named here that the spec does not define")

    def test_spec_paths_exist(self) -> None:
        for path in skill_docs():
            gone = sorted({
                name for name in SPEC_PATH.findall(path.read_text(encoding="utf-8"))
                if (SKILLS / name).exists() is False
            })
            with self.subTest(file=str(path.relative_to(SKILLS))):
                self.assertEqual(gone, [], "spec paths named here that do not exist")

    def test_deviation_entries_are_complete(self) -> None:
        for name in SKILL_NAMES:
            path = SKILLS / name / "references" / "deviations.md"
            with self.subTest(skill=name):
                self.assertTrue(path.exists(), f"{name} has no references/deviations.md")
                entries = re.split(r"^## ", path.read_text(encoding="utf-8"), flags=re.MULTILINE)[1:]
                self.assertNotEqual(entries, [], f"{name}: deviations.md has no entries")
                for entry in entries:
                    title = entry.splitlines()[0]
                    self.assertIn("- **Rule:**", entry, f"{name}: '{title}' names no rule")
                    self.assertRegex(entry, r"- \*\*Kind:\*\* (Deviation|Adaptation)", f"{name}: '{title}' has no Kind")
                    self.assertIn("- **What we do:**", entry, f"{name}: '{title}' says nothing")

    def test_by_design_rows_point_to_deviations(self) -> None:
        for path in sorted(SPEC.glob("*.md")):
            for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if "by design" in line:
                    with self.subTest(at=f"{path.name}:{number}"):
                        self.assertIn("deviations.md", line, "a by-design difference names no deviations.md entry")


class PythonStyle(unittest.TestCase):
    """The Python template is spaced like the Go one (python-webserver/scripts/restyle.py)."""

    def test_template_is_spaced(self) -> None:
        script = SKILLS / "python-webserver" / "scripts" / "restyle.py"
        done = subprocess.run([sys.executable, "-B", str(script), "--check", str(TEMPLATES["python"])], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, "not spaced -- run restyle.py on:\n" + done.stdout + done.stderr)


class SharedCopies(unittest.TestCase):
    """What both skills use, they use from one place, or carry byte for byte."""

    def test_frontend_is_only_in_the_shared_folder(self) -> None:
        self.assertTrue((FRONTEND / "static" / "index.html").is_file())
        self.assertTrue((FRONTEND / "config" / "language.yaml").is_file())
        for flavour, template in TEMPLATES.items():
            with self.subTest(template=flavour):
                own = [name for name in ("static", "config/language.yaml") if (template / name).exists()]
                self.assertEqual(own, [], "a template carries its own copy of the shared frontend")

    def test_docker_login_is_identical(self) -> None:
        name = Path("docker") / "login.sh"
        self.assertEqual((TEMPLATES["go"] / name).read_bytes(), (TEMPLATES["python"] / name).read_bytes())

    def test_shared_vectors_are_identical(self) -> None:
        """CONF-4: each template reads its own copy of every shared vector file."""
        for name in ("webhook_cases.json", "yaml_edit_cases.json", "transfer_cases.json", "crypto_cases.json"):
            copies = {flavour: list(template.rglob(name)) for flavour, template in TEMPLATES.items()}
            for flavour, found in copies.items():
                with self.subTest(file=name, template=flavour):
                    self.assertEqual(len(found), 1, "there should be one copy")
                    self.assertEqual(found[0].read_bytes(), copies["go"][0].read_bytes())

    def test_contract_files_are_identical(self) -> None:
        """Every template generates the same reference. Rust's marks two GET
        tools read-only (MCP-11), which Go's and Python's do not yet
        (OPEN-QUESTIONS.md)."""
        config = Path("config")
        for flavour in ("python", "rust"):
            for name in ("api.json", "api.md"):
                with self.subTest(file=name, template=flavour):
                    self.assertEqual((TEMPLATES[flavour] / config / name).read_bytes(), (TEMPLATES["go"] / config / name).read_bytes())
            with self.subTest(file="mcp.json", template=flavour):
                ours, canonical = (json.loads((TEMPLATES[which] / config / "mcp.json").read_text(encoding="utf-8")) for which in (flavour, "go"))
                if flavour == "rust":
                    for tool in canonical["tools"]:
                        if tool["route"].startswith("GET "):
                            tool["annotations"]["readOnlyHint"] = True
                self.assertEqual(ours, canonical)

    def test_cloudflare_stub_is_identical(self) -> None:
        name = Path("references") / "deploy-cloudflare.md"
        self.assertEqual((SKILLS / "go-webserver" / name).read_bytes(), (SKILLS / "python-webserver" / name).read_bytes())


if __name__ == "__main__":
    unittest.main()
